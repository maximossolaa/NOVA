//! Experimental peer messages: what one node says to another, and what it refuses.
//!
//! This is the first module in which a NOVA node talks to something it does not
//! control. Everything before it was a pure function of data the node already
//! trusted — its own store, its own state, its own clock. Here the input is a
//! stranger's bytes, and the design rule changes with it:
//!
//! > Nothing a peer sends is trusted, and nothing is propagated before it
//! > validates.
//!
//! That rule is the whole reason this module exists separately from [`Node`].
//! A node that validated and stored blocks but relayed whatever it received
//! would be an amplifier: one bad block in, N bad blocks out. So the relay is
//! not a convenience here, it is the thing being built, and it only ever carries
//! blocks the node accepted.
//!
//! Design choices, and why:
//!
//! - **The handshake binds the network before anything else.** A peer from
//!   another network is refused at the first message, not at the first block: by
//!   the time a block arrives, the connection has already been allowed to spend
//!   work.
//! - **Every message is length-prefixed and bounded.** A peer that announces a
//!   gigabyte is refused on the announcement, before a byte is read. The limit is
//!   a peer limit, not the node's own: what this node keeps on its disk is not
//!   what it accepts from a stranger.
//! - **A block is announced by hash, then requested.** Sending every block to
//!   every peer is how a network becomes a broadcast storm; announcing costs 32
//!   bytes and lets the receiver ask only for what it does not have.
//! - **A bad block costs the peer, and the penalty is explicit.** Not a silent
//!   disconnect: a counter the caller can see, so "why was this peer dropped" has
//!   an answer.
//!
//! What this module deliberately does **not** do:
//!
//! - It does not open sockets. [`PeerConnection`] is a state machine over bytes;
//!   the transport that carries those bytes is a later decision (TCP, QUIC, and
//!   whether transport encryption exists at all).
//! - It does not discover peers. No bootstrap list, no DHT.
//! - It does not choose a chain. A peer can send a valid fork; the node refuses
//!   it (`ForkPolicy::Refuse`) and this module reports that as a refusal, not a
//!   fault — the absence of fork choice is stage 7's problem, not a peer's.
//!
//! This is not a finalized NOVA protocol specification.

use std::fmt;

use crate::block::BlockHash;
use crate::hashing::HashAlgorithm;
use crate::resource_limits::ResourceLimits;
use crate::signed_block::SignedBlock;
use crate::signed_block_codec::{decode_signed_block_with_limits, encode_signed_block};
use crate::validation::BlockValidationError;

/// Protocol version spoken by this implementation.
pub const P2P_PROTOCOL_VERSION: u32 = 1;

/// Largest frame this node accepts from a peer, in bytes.
///
/// Checked against the declared length before reading, so a peer cannot make the
/// node allocate by announcing a large frame.
pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

/// Largest number of hashes in one inventory message.
///
/// A peer that wants to announce more than this sends more messages; the cap is
/// there so one message cannot cost unbounded work.
pub const MAX_INVENTORY_ITEMS: usize = 5_000;

/// Most blocks a peer may send before the connection is considered abusive.
///
/// This is not a rate limit — there is no clock here, and a limit without a clock
/// is a limit a caller can defeat. It is a budget per connection, which is the
/// part that can be enforced without one.
pub const MAX_BLOCKS_PER_CONNECTION: u32 = 10_000;

/// What one peer said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// First message: who the peer is and which network it speaks for.
    Version {
        /// Protocol version the peer speaks.
        protocol_version: u32,
        /// The network the peer believes it is on.
        network_id: [u8; 32],
        /// The peer's current tip, if it has one.
        tip: Option<BlockHash>,
        /// The peer's chain height.
        height: u64,
    },
    /// Answer to [`Message::Version`].
    Verack,
    /// "I have these blocks."
    ///
    /// Announcement only: a hash is a claim, not a block, and nothing is stored
    /// until the block itself arrives and validates.
    Inventory {
        /// The hashes the peer claims to have.
        hashes: Vec<BlockHash>,
    },
    /// "Send me these blocks."
    GetData {
        /// The hashes the sender wants.
        hashes: Vec<BlockHash>,
    },
    /// A block, in full.
    Block(Box<SignedBlock>),
}

/// Reasons a message is refused before it reaches the node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// The frame is longer than this node accepts.
    FrameTooLarge {
        /// The length the peer declared.
        declared: usize,
        /// The largest frame this node accepts.
        limit: usize,
    },
    /// The frame ended before the declared length.
    TruncatedFrame {
        /// Bytes the frame needed.
        expected: usize,
        /// Bytes that arrived.
        actual: usize,
    },
    /// The frame's tag is not a message this node knows.
    UnknownMessage {
        /// The tag the peer used.
        tag: u8,
    },
    /// A message arrived before the handshake completed.
    HandshakeRequired,
    /// The handshake was already done and the peer sent another one.
    HandshakeRepeated,
    /// The peer speaks a protocol version this node does not.
    UnsupportedProtocolVersion {
        /// The version the peer spoke.
        theirs: u32,
        /// The version this node speaks.
        ours: u32,
    },
    /// The peer is on another network.
    WrongNetwork {
        /// This node's network.
        expected: [u8; 32],
        /// The peer's network.
        theirs: [u8; 32],
    },
    /// A message that should carry hashes carried too many.
    TooManyHashes {
        /// How many the peer sent.
        count: usize,
        /// How many fit.
        limit: usize,
    },
    /// A message that should carry hashes carried none.
    EmptyRequest,
    /// The block's bytes could not be decoded.
    UndecodableBlock(String),
    /// The peer sent more blocks than one connection is allowed.
    BlockBudgetExhausted {
        /// The budget.
        limit: u32,
    },
    /// The block decoded but the node refused it.
    BlockRefused(String),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooLarge { declared, limit } => {
                write!(
                    f,
                    "frame of {declared} bytes exceeds the {limit}-byte limit"
                )
            }
            Self::TruncatedFrame { expected, actual } => {
                write!(f, "frame needs {expected} bytes but only {actual} arrived")
            }
            Self::UnknownMessage { tag } => write!(f, "unknown message tag {tag}"),
            Self::HandshakeRequired => f.write_str("handshake has not been completed"),
            Self::HandshakeRepeated => f.write_str("handshake was already completed"),
            Self::UnsupportedProtocolVersion { theirs, ours } => {
                write!(f, "peer speaks protocol {theirs}, this node speaks {ours}")
            }
            Self::WrongNetwork { .. } => f.write_str("peer is on a different network"),
            Self::TooManyHashes { count, limit } => {
                write!(f, "{count} hashes exceed the limit of {limit}")
            }
            Self::EmptyRequest => f.write_str("message carries no hashes"),
            Self::UndecodableBlock(reason) => write!(f, "block could not be decoded: {reason}"),
            Self::BlockBudgetExhausted { limit } => {
                write!(f, "peer exhausted its budget of {limit} blocks")
            }
            Self::BlockRefused(reason) => write!(f, "block refused: {reason}"),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// The frame tags of the wire format.
///
/// Numbers, not strings: a tag is one byte and a string is a length plus bytes
/// that every peer has to agree on.
mod tag {
    pub const VERSION: u8 = 1;
    pub const VERACK: u8 = 2;
    pub const INVENTORY: u8 = 3;
    pub const GET_DATA: u8 = 4;
    pub const BLOCK: u8 = 5;
}

/// Encodes a message as a length-prefixed frame.
///
/// The length is the payload length as a big-endian `u32`, written before the
/// tag. A reader can therefore refuse an oversized frame without reading it,
/// which is the only way a length limit is worth anything.
pub fn encode_message(message: &Message) -> Result<Vec<u8>, String> {
    let payload = encode_payload(message)?;

    let length =
        u32::try_from(payload.len()).map_err(|_| "message too long to encode".to_string())?;

    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(&payload);

    Ok(frame)
}

fn encode_payload(message: &Message) -> Result<Vec<u8>, String> {
    let mut payload = Vec::new();

    match message {
        Message::Version {
            protocol_version,
            network_id,
            tip,
            height,
        } => {
            payload.push(tag::VERSION);
            payload.extend_from_slice(&protocol_version.to_be_bytes());
            payload.extend_from_slice(network_id);
            payload.push(u8::from(tip.is_some()));

            if let Some(tip) = tip {
                payload.extend_from_slice(tip.as_bytes());
            }

            payload.extend_from_slice(&height.to_be_bytes());
        }
        Message::Verack => payload.push(tag::VERACK),
        Message::Inventory { hashes } | Message::GetData { hashes } => {
            payload.push(match message {
                Message::Inventory { .. } => tag::INVENTORY,
                _ => tag::GET_DATA,
            });

            let count =
                u32::try_from(hashes.len()).map_err(|_| "too many hashes to encode".to_string())?;
            payload.extend_from_slice(&count.to_be_bytes());

            for hash in hashes {
                payload.extend_from_slice(hash.as_bytes());
            }
        }
        Message::Block(signed) => {
            payload.push(tag::BLOCK);

            let bytes = encode_signed_block(signed)?;
            let length =
                u32::try_from(bytes.len()).map_err(|_| "block too long to encode".to_string())?;

            payload.extend_from_slice(&length.to_be_bytes());
            payload.extend_from_slice(&bytes);
        }
    }

    Ok(payload)
}

/// Decodes one frame, refusing anything this node will not read.
pub fn decode_message(
    frame: &[u8],
    network_id: &[u8; 32],
    limits: &ResourceLimits,
) -> Result<Message, ProtocolError> {
    if frame.len() < 4 {
        return Err(ProtocolError::TruncatedFrame {
            expected: 4,
            actual: frame.len(),
        });
    }

    let declared = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;

    if declared > MAX_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            declared,
            limit: MAX_FRAME_BYTES,
        });
    }

    let payload = &frame[4..];

    if payload.len() < declared {
        return Err(ProtocolError::TruncatedFrame {
            expected: declared,
            actual: payload.len(),
        });
    }

    // A frame longer than it declared is refused rather than trimmed: trailing
    // bytes after a message are either a bug or an attempt to smuggle a second
    // message past a reader that stops at the first.
    if payload.len() > declared {
        return Err(ProtocolError::TruncatedFrame {
            expected: declared,
            actual: payload.len(),
        });
    }

    decode_payload(payload, network_id, limits)
}

fn decode_payload(
    payload: &[u8],
    network_id: &[u8; 32],
    limits: &ResourceLimits,
) -> Result<Message, ProtocolError> {
    let Some((&first, rest)) = payload.split_first() else {
        return Err(ProtocolError::TruncatedFrame {
            expected: 1,
            actual: 0,
        });
    };

    match first {
        tag::VERSION => {
            let mut cursor = Cursor::new(rest);
            let protocol_version = cursor.u32()?;
            let theirs = cursor.array32()?;
            let has_tip = cursor.u8()?;
            let tip = match has_tip {
                0 => None,
                1 => Some(BlockHash::from_bytes(cursor.array32()?)),
                other => {
                    return Err(ProtocolError::UndecodableBlock(format!(
                        "version flag {other} is not 0 or 1"
                    )))
                }
            };
            let height = cursor.u64()?;

            if protocol_version != P2P_PROTOCOL_VERSION {
                return Err(ProtocolError::UnsupportedProtocolVersion {
                    theirs: protocol_version,
                    ours: P2P_PROTOCOL_VERSION,
                });
            }

            if theirs != *network_id {
                return Err(ProtocolError::WrongNetwork {
                    expected: *network_id,
                    theirs,
                });
            }

            Ok(Message::Version {
                protocol_version,
                network_id: theirs,
                tip,
                height,
            })
        }
        tag::VERACK => Ok(Message::Verack),
        tag::INVENTORY | tag::GET_DATA => {
            let mut cursor = Cursor::new(rest);
            let count = cursor.u32()? as usize;

            if count > MAX_INVENTORY_ITEMS {
                return Err(ProtocolError::TooManyHashes {
                    count,
                    limit: MAX_INVENTORY_ITEMS,
                });
            }

            if count == 0 {
                return Err(ProtocolError::EmptyRequest);
            }

            let mut hashes = Vec::with_capacity(count.min(64));

            for _ in 0..count {
                hashes.push(BlockHash::from_bytes(cursor.array32()?));
            }

            Ok(if first == tag::INVENTORY {
                Message::Inventory { hashes }
            } else {
                Message::GetData { hashes }
            })
        }
        tag::BLOCK => {
            let mut cursor = Cursor::new(rest);
            let length = cursor.u32()? as usize;

            if length > MAX_FRAME_BYTES {
                return Err(ProtocolError::FrameTooLarge {
                    declared: length,
                    limit: MAX_FRAME_BYTES,
                });
            }

            let bytes = cursor.take(length)?;

            let signed = decode_signed_block_with_limits(bytes, limits)
                .map_err(ProtocolError::UndecodableBlock)?;

            Ok(Message::Block(Box::new(signed)))
        }
        other => Err(ProtocolError::UnknownMessage { tag: other }),
    }
}

/// A bounds-checked reader over a frame.
struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], ProtocolError> {
        let end = self
            .offset
            .checked_add(count)
            .ok_or(ProtocolError::TruncatedFrame {
                expected: usize::MAX,
                actual: self.bytes.len(),
            })?;

        if end > self.bytes.len() {
            return Err(ProtocolError::TruncatedFrame {
                expected: end,
                actual: self.bytes.len(),
            });
        }

        let slice = &self.bytes[self.offset..end];
        self.offset = end;

        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, ProtocolError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, ProtocolError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn u64(&mut self) -> Result<u64, ProtocolError> {
        let bytes = self.take(8)?;
        let mut array = [0u8; 8];
        array.copy_from_slice(bytes);
        Ok(u64::from_be_bytes(array))
    }

    fn array32(&mut self) -> Result<[u8; 32], ProtocolError> {
        let bytes = self.take(32)?;
        let mut array = [0u8; 32];
        array.copy_from_slice(bytes);
        Ok(array)
    }
}

/// The state of one connection, from the bytes' point of view.
///
/// A state machine, not a socket: it is handed frames and says what happened.
/// Keeping it apart from the transport is what lets the handshake, the budget and
/// the refusal rules be tested without a network, and those are the parts that
/// decide whether a node is safe to connect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerState {
    /// Nothing heard yet.
    AwaitingVersion,
    /// The peer's version arrived; this node has answered.
    Handshaken,
    /// The peer broke a rule and this connection is over.
    Failed,
}

/// What a connection did with a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The peer's version was accepted and a `verack` is owed.
    AcceptedVersion {
        /// The tip the peer claims.
        tip: Option<BlockHash>,
        /// The height the peer claims.
        height: u64,
    },
    /// The handshake is complete.
    Handshaken,
    /// The peer announced blocks.
    Announced {
        /// The hashes it claims to have.
        hashes: Vec<BlockHash>,
    },
    /// The peer asked for blocks.
    Requested {
        /// The hashes it wants.
        hashes: Vec<BlockHash>,
    },
    /// The peer sent a block, and the node's answer to it.
    Block {
        /// The block's hash.
        hash: BlockHash,
        /// Whether the node accepted it.
        accepted: bool,
    },
}

/// A connection's protocol state.
#[derive(Debug, Clone)]
pub struct PeerConnection {
    state: PeerState,
    blocks_received: u32,
    violations: u32,
    limits: ResourceLimits,
}

impl PeerConnection {
    /// A connection that has heard nothing.
    pub fn new() -> Self {
        Self {
            state: PeerState::AwaitingVersion,
            blocks_received: 0,
            violations: 0,
            limits: ResourceLimits::for_peer(),
        }
    }

    /// The current state.
    pub fn state(&self) -> PeerState {
        self.state
    }

    /// How many blocks this peer has sent.
    pub fn blocks_received(&self) -> u32 {
        self.blocks_received
    }

    /// How many rules this peer has broken.
    pub fn violations(&self) -> u32 {
        self.violations
    }

    /// Records a frame this node refused, and returns the error.
    ///
    /// The counter is the point: a peer that breaks one rule is a bug or a
    /// mistake, a peer that breaks many is hostile, and the caller needs the
    /// difference. This module does not decide when to disconnect — it makes the
    /// count visible and lets the policy live where the connection is managed.
    pub fn record_violation(&mut self, error: ProtocolError) -> ProtocolError {
        self.violations = self.violations.saturating_add(1);
        self.state = PeerState::Failed;
        error
    }

    /// Hands a frame to the connection.
    ///
    /// The order is: handshake, then decode, then the message's own rules. A
    /// message that arrives before the handshake is refused without being
    /// decoded, so a stranger cannot make this node parse anything before it has
    /// said which network it is on.
    pub fn receive(
        &mut self,
        frame: &[u8],
        network_id: &[u8; 32],
    ) -> Result<Outcome, ProtocolError> {
        if self.state == PeerState::Failed {
            return Err(ProtocolError::HandshakeRequired);
        }

        if frame.len() < 4 {
            return Err(ProtocolError::TruncatedFrame {
                expected: 4,
                actual: frame.len(),
            });
        }

        let declared = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;

        if declared > MAX_FRAME_BYTES {
            let error = ProtocolError::FrameTooLarge {
                declared,
                limit: MAX_FRAME_BYTES,
            };
            return Err(self.record_violation(error));
        }

        let payload = &frame[4..];
        let first = payload.first().copied();

        if self.state == PeerState::AwaitingVersion && first != Some(tag::VERSION) {
            return Err(self.record_violation(ProtocolError::HandshakeRequired));
        }

        let message = decode_message(frame, network_id, &self.limits)
            .map_err(|error| self.record_violation(error))?;

        match message {
            Message::Version {
                tip,
                height,
                network_id: theirs,
                ..
            } => {
                if self.state != PeerState::AwaitingVersion {
                    return Err(self.record_violation(ProtocolError::HandshakeRepeated));
                }

                // `decode_message` already checked the network, but the check is
                // repeated here on purpose: this is the branch that decides to
                // keep talking, and a rule enforced only in a decoder is a rule
                // that disappears the day someone adds a second decoder.
                if theirs != *network_id {
                    return Err(self.record_violation(ProtocolError::WrongNetwork {
                        expected: *network_id,
                        theirs,
                    }));
                }

                self.state = PeerState::Handshaken;

                Ok(Outcome::AcceptedVersion { tip, height })
            }
            Message::Verack => Ok(Outcome::Handshaken),
            Message::Inventory { hashes } => Ok(Outcome::Announced { hashes }),
            Message::GetData { hashes } => Ok(Outcome::Requested { hashes }),
            Message::Block(signed) => {
                self.blocks_received = self.blocks_received.saturating_add(1);

                if self.blocks_received > MAX_BLOCKS_PER_CONNECTION {
                    return Err(self.record_violation(ProtocolError::BlockBudgetExhausted {
                        limit: MAX_BLOCKS_PER_CONNECTION,
                    }));
                }

                let hash = signed.block_hash(HashAlgorithm::Blake3).map_err(|error| {
                    self.record_violation(ProtocolError::BlockRefused(error.to_string()))
                })?;

                Ok(Outcome::Block {
                    hash,
                    accepted: false,
                })
            }
        }
    }
}

impl Default for PeerConnection {
    fn default() -> Self {
        Self::new()
    }
}

/// Turns a validation error into the protocol error a peer's fault deserves.
///
/// The distinction matters for the caller: a block that fails validation is the
/// peer's fault and costs it a violation; a block that is valid but does not
/// extend the tip is not the peer's fault at all, and disconnecting over it would
/// punish an honest peer for a fork this node cannot handle yet.
pub fn classify_refusal(error: &BlockValidationError) -> Refusal {
    match error {
        BlockValidationError::WrongNetwork { .. } => Refusal::PeerFault,
        BlockValidationError::Signature(_) => Refusal::PeerFault,
        BlockValidationError::MerkleRootMismatch => Refusal::PeerFault,
        BlockValidationError::StateRootMismatch { .. } => Refusal::PeerFault,
        BlockValidationError::InvalidStructure(_) => Refusal::PeerFault,
        BlockValidationError::Genesis(_) => Refusal::PeerFault,
        BlockValidationError::State(_) => Refusal::PeerFault,
        BlockValidationError::BlockHash(_) => Refusal::PeerFault,
        BlockValidationError::Merkle(_) => Refusal::PeerFault,
        BlockValidationError::StateRoot(_) => Refusal::PeerFault,
        BlockValidationError::HeightMismatch { .. } => Refusal::PeerFault,
        BlockValidationError::ParentMismatch { .. } => Refusal::NotTheirFault,
    }
}

/// Whether a refused block is the sender's fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The peer sent something invalid. It costs a violation.
    PeerFault,
    /// The block is valid on its own but does not extend this node's tip.
    ///
    /// This is what a fork looks like from a node with no fork choice. The peer
    /// may be entirely honest; the missing piece is stage 7.
    NotTheirFault,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{Address, Identity};
    use crate::merkle::merkle_root;
    use crate::state::State;
    use crate::state_root::state_root;
    use crate::{Block, BlockHeader, Transaction};

    const NETWORK: [u8; 32] = [3u8; 32];
    const OTHER_NETWORK: [u8; 32] = [4u8; 32];
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn identity() -> Identity {
        Identity::from_secret_bytes([77u8; 32])
    }

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    fn genesis() -> SignedBlock {
        let mut state = State::new();
        state.credit(address(1), 1_000).unwrap();

        let mut block = Block {
            header: BlockHeader {
                height: 0,
                parent: None,
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000,
            },
            transactions: vec![Transaction {
                sender: address(0),
                recipient: address(1),
                amount: 1_000,
                nonce: 1,
            }],
        };

        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();
        block.header.state_root = state_root(ALGORITHM, &state).unwrap();

        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block, None).unwrap()
    }

    fn version(network_id: [u8; 32]) -> Message {
        Message::Version {
            protocol_version: P2P_PROTOCOL_VERSION,
            network_id,
            tip: Some(BlockHash::from_bytes([5u8; 32])),
            height: 7,
        }
    }

    fn frame(message: &Message) -> Vec<u8> {
        encode_message(message).unwrap()
    }

    fn handshaken() -> PeerConnection {
        let mut peer = PeerConnection::new();
        peer.receive(&frame(&version(NETWORK)), &NETWORK).unwrap();
        peer
    }

    #[test]
    fn a_version_frame_round_trips() {
        let message = version(NETWORK);
        let decoded =
            decode_message(&frame(&message), &NETWORK, &ResourceLimits::for_peer()).unwrap();

        assert_eq!(decoded, message);
    }

    #[test]
    fn every_message_round_trips() {
        let hashes = vec![
            BlockHash::from_bytes([1u8; 32]),
            BlockHash::from_bytes([2u8; 32]),
        ];

        for message in [
            Message::Verack,
            Message::Inventory {
                hashes: hashes.clone(),
            },
            Message::GetData { hashes },
            Message::Block(Box::new(genesis())),
        ] {
            let decoded =
                decode_message(&frame(&message), &NETWORK, &ResourceLimits::for_peer()).unwrap();
            assert_eq!(decoded, message);
        }
    }

    #[test]
    fn a_version_from_another_network_is_refused_at_the_first_message() {
        let mut peer = PeerConnection::new();
        let error = peer
            .receive(&frame(&version(OTHER_NETWORK)), &NETWORK)
            .unwrap_err();

        assert!(matches!(error, ProtocolError::WrongNetwork { .. }));
        assert_eq!(peer.state(), PeerState::Failed);
        assert_eq!(peer.violations(), 1);
    }

    #[test]
    fn a_peer_that_skips_the_handshake_is_refused_before_anything_is_decoded() {
        let mut peer = PeerConnection::new();
        let error = peer
            .receive(&frame(&Message::Verack), &NETWORK)
            .unwrap_err();

        assert!(matches!(error, ProtocolError::HandshakeRequired));
        assert_eq!(peer.state(), PeerState::Failed);
    }

    #[test]
    fn a_block_before_the_handshake_is_refused_even_if_it_is_valid() {
        let mut peer = PeerConnection::new();
        let error = peer
            .receive(&frame(&Message::Block(Box::new(genesis()))), &NETWORK)
            .unwrap_err();

        assert!(matches!(error, ProtocolError::HandshakeRequired));
        assert_eq!(peer.blocks_received(), 0);
    }

    #[test]
    fn a_second_version_is_refused() {
        let mut peer = handshaken();
        let error = peer
            .receive(&frame(&version(NETWORK)), &NETWORK)
            .unwrap_err();

        assert!(matches!(error, ProtocolError::HandshakeRepeated));
    }

    #[test]
    fn a_frame_that_declares_more_than_it_carries_is_refused() {
        let mut bytes = frame(&Message::Verack);
        bytes[3] = 200;

        let error = decode_message(&bytes, &NETWORK, &ResourceLimits::for_peer()).unwrap_err();

        assert!(matches!(error, ProtocolError::TruncatedFrame { .. }));
    }

    #[test]
    fn a_frame_that_carries_more_than_it_declares_is_refused() {
        let mut bytes = frame(&Message::Verack);
        bytes.extend_from_slice(b"extra");

        let error = decode_message(&bytes, &NETWORK, &ResourceLimits::for_peer()).unwrap_err();

        assert!(matches!(error, ProtocolError::TruncatedFrame { .. }));
    }

    #[test]
    fn a_huge_declared_length_is_refused_without_reading_the_frame() {
        // Four bytes of length, and nothing else: the node must refuse on the
        // declaration alone, or a peer could make it allocate by asking.
        let declared = (MAX_FRAME_BYTES as u32 + 1).to_be_bytes();
        let bytes = declared.to_vec();

        let error = decode_message(&bytes, &NETWORK, &ResourceLimits::for_peer()).unwrap_err();

        assert!(matches!(error, ProtocolError::FrameTooLarge { .. }));
    }

    #[test]
    fn an_unknown_tag_is_refused() {
        let mut payload = vec![200u8];
        payload.extend_from_slice(b"whatever");

        let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(&payload);

        let error = decode_message(&bytes, &NETWORK, &ResourceLimits::for_peer()).unwrap_err();

        assert!(matches!(error, ProtocolError::UnknownMessage { tag: 200 }));
    }

    #[test]
    fn an_inventory_larger_than_the_limit_is_refused() {
        let count = (MAX_INVENTORY_ITEMS + 1) as u32;
        let mut payload = vec![tag::INVENTORY];
        payload.extend_from_slice(&count.to_be_bytes());

        let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(&payload);

        let error = decode_message(&bytes, &NETWORK, &ResourceLimits::for_peer()).unwrap_err();

        assert!(matches!(error, ProtocolError::TooManyHashes { .. }));
    }

    #[test]
    fn an_empty_inventory_is_refused() {
        let error = decode_message(
            &frame(&Message::Inventory { hashes: Vec::new() }),
            &NETWORK,
            &ResourceLimits::for_peer(),
        )
        .unwrap_err();

        assert!(matches!(error, ProtocolError::EmptyRequest));
    }

    #[test]
    fn a_peer_speaking_another_protocol_version_is_refused() {
        let mut message = version(NETWORK);

        if let Message::Version {
            ref mut protocol_version,
            ..
        } = message
        {
            *protocol_version = P2P_PROTOCOL_VERSION + 1;
        }

        let error =
            decode_message(&frame(&message), &NETWORK, &ResourceLimits::for_peer()).unwrap_err();

        assert!(matches!(
            error,
            ProtocolError::UnsupportedProtocolVersion { .. }
        ));
    }

    #[test]
    fn a_block_announcement_costs_the_sender_no_violation() {
        let mut peer = handshaken();
        let hashes = vec![BlockHash::from_bytes([8u8; 32])];

        let outcome = peer
            .receive(&frame(&Message::Inventory { hashes }), &NETWORK)
            .unwrap();

        assert!(matches!(outcome, Outcome::Announced { .. }));
        assert_eq!(peer.violations(), 0);
        assert_eq!(peer.state(), PeerState::Handshaken);
    }

    #[test]
    fn a_block_is_counted_against_the_peer_budget() {
        let mut peer = handshaken();
        let message = Message::Block(Box::new(genesis()));

        for _ in 0..3 {
            peer.receive(&frame(&message), &NETWORK).unwrap();
        }

        assert_eq!(peer.blocks_received(), 3);
    }

    #[test]
    fn a_block_that_cannot_be_decoded_costs_a_violation() {
        let mut peer = handshaken();

        // A block message whose inner block is not a valid document.
        let inner = b"not a block";
        let mut payload = vec![tag::BLOCK];
        payload.extend_from_slice(&(inner.len() as u32).to_be_bytes());
        payload.extend_from_slice(inner);

        let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(&payload);

        let error = peer.receive(&bytes, &NETWORK).unwrap_err();

        assert!(matches!(error, ProtocolError::UndecodableBlock(_)));
        assert_eq!(peer.violations(), 1);
        assert_eq!(peer.state(), PeerState::Failed);
    }

    #[test]
    fn a_valid_block_decodes_and_reports_its_hash() {
        let mut peer = handshaken();
        let block = genesis();
        let expected = block.block_hash(ALGORITHM).unwrap();

        let outcome = peer
            .receive(&frame(&Message::Block(Box::new(block))), &NETWORK)
            .unwrap();

        match outcome {
            Outcome::Block { hash, accepted } => {
                assert_eq!(hash, expected);
                // Announcing a block is not accepting it: acceptance is the
                // node's decision, and this module does not make it.
                assert!(!accepted);
            }
            other => panic!("unexpected outcome {other:?}"),
        }
    }

    #[test]
    fn a_fork_is_not_the_peers_fault() {
        assert_eq!(
            classify_refusal(&BlockValidationError::ParentMismatch {
                expected: Some(BlockHash::from_bytes([1u8; 32])),
                claimed: Some(BlockHash::from_bytes([2u8; 32])),
            }),
            Refusal::NotTheirFault
        );
    }

    #[test]
    fn an_invalid_block_is_the_peers_fault() {
        assert_eq!(
            classify_refusal(&BlockValidationError::MerkleRootMismatch),
            Refusal::PeerFault
        );
        assert_eq!(
            classify_refusal(&BlockValidationError::WrongNetwork {
                expected: NETWORK,
                claimed: OTHER_NETWORK,
            }),
            Refusal::PeerFault
        );
    }

    #[test]
    fn a_failed_connection_stays_failed() {
        let mut peer = PeerConnection::new();
        peer.receive(&frame(&Message::Verack), &NETWORK)
            .unwrap_err();

        let error = peer
            .receive(&frame(&version(NETWORK)), &NETWORK)
            .unwrap_err();

        assert!(matches!(error, ProtocolError::HandshakeRequired));
        assert_eq!(peer.state(), PeerState::Failed);
    }

    #[test]
    fn the_peer_limits_are_below_the_nodes_own() {
        let peer = ResourceLimits::for_peer();

        assert!(peer.max_cbor_bytes < 16 * 1024 * 1024);
        assert!(peer.max_transactions_per_block < 100_000);
    }
}
