//! Experimental relay: the seam where a peer's block becomes the node's block.
//!
//! [`Node`] decides what is true for this node. [`p2p`](crate::p2p) decides what a
//! stranger is allowed to say. Neither of them answers the question this module
//! exists for:
//!
//! > What does this node send on to its other peers?
//!
//! The naive answer — "whatever arrived" — makes a node an amplifier: one invalid
//! block in, N invalid blocks out, and the node's own bandwidth and credibility
//! pay for it. So the relay is not a convenience here. It is the rule:
//!
//! > A block is relayed only if this node accepted it.
//!
//! Design choices, and why:
//!
//! - **Relay is driven by what was stored, not by what was received.** The
//!   `Accepted` value comes back from [`Node::accept_block`]; anything else is
//!   dropped without a trace in the outbound set.
//! - **A block this node already had is not relayed again.** Duplicates are the
//!   normal case in a gossip network, and re-announcing them is how a network
//!   spends its bandwidth saying nothing. The announcement set is what makes the
//!   second arrival free.
//! - **A fork is reported, not punished.** A block that is valid but does not
//!   extend this node's tip is a fork, and this node cannot handle forks yet
//!   (stage 7). Blaming the peer for the missing piece would make every honest
//!   peer a suspect the first time the network splits.
//!
//! This is not a finalized NOVA protocol specification.

use std::collections::HashSet;

use crate::block::BlockHash;
use crate::node::BlockStoreLike;
use crate::node::{Accepted, Node, NodeError};
use crate::p2p::{classify_refusal, Refusal};
use crate::signed_block::{BlockAuthority, SignedBlock};
use crate::validation::BlockValidationError;

/// What the relay did with a block a peer sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayOutcome {
    /// The block extended the chain and is owed to the other peers.
    Relayed {
        /// The block's hash.
        hash: BlockHash,
    },
    /// The block was a genesis and became the chain.
    Started {
        /// The genesis hash.
        genesis: BlockHash,
    },
    /// The node already had this block.
    ///
    /// Not an error and not news: the peer is not at fault, and nothing is
    /// re-announced.
    Duplicate {
        /// The block's hash.
        hash: BlockHash,
    },
    /// The block is valid on its own but does not extend this node's tip.
    ///
    /// A fork, seen from a node with no fork choice. `Refusal::NotTheirFault`
    /// means the peer keeps its good standing; the missing piece is stage 7.
    Fork {
        /// The block's hash.
        hash: BlockHash,
    },
    /// The peer sent something invalid.
    Rejected {
        /// The block's hash, when it could be computed.
        hash: Option<BlockHash>,
        /// Why it was refused.
        reason: BlockValidationError,
    },
    /// This node could not store a block that may well be valid.
    ///
    /// Kept apart from [`Self::Rejected`] because the fault is this node's, not
    /// the peer's: a full disk says nothing about the block. Collapsing the two
    /// would make every honest peer a suspect the first time this node's disk
    /// filled.
    StoreFailed {
        /// The block's hash, when it could be computed.
        hash: Option<BlockHash>,
        /// Why the store refused it.
        reason: String,
    },
}

/// A node plus the set of blocks it has announced.
///
/// The set is not the store: the store answers "do I have this block", the set
/// answers "have I told anyone about it". They start equal and diverge on
/// purpose — a block read from disk was never announced, and a node that
/// restarts must be able to tell the difference if it ever wants to gossip what
/// it already had.
pub struct Relay<S: BlockStoreLike, A: BlockAuthority> {
    node: Node<S, A>,
    announced: HashSet<BlockHash>,
}

impl<S: BlockStoreLike, A: BlockAuthority> Relay<S, A> {
    /// Wraps a node.
    pub fn new(node: Node<S, A>) -> Self {
        Self {
            node,
            announced: HashSet::new(),
        }
    }

    /// The node behind the relay.
    pub fn node(&self) -> &Node<S, A> {
        &self.node
    }

    /// The node behind the relay, mutably.
    pub fn node_mut(&mut self) -> &mut Node<S, A> {
        &mut self.node
    }

    /// How many blocks this relay has announced.
    pub fn announced_count(&self) -> usize {
        self.announced.len()
    }

    /// True when the block has already been announced by this node.
    pub fn was_announced(&self, hash: &BlockHash) -> bool {
        self.announced.contains(hash)
    }

    /// Takes a block from a peer.
    ///
    /// The order is: the node decides, then the relay decides whether to say so.
    /// Reversing it would announce a block before knowing whether it is valid,
    /// which is exactly the amplifier this module refuses to be.
    pub fn receive(&mut self, signed: SignedBlock) -> RelayOutcome {
        let hash = signed.block_hash(self.node.algorithm()).ok();

        match self.node.accept_block(signed) {
            Ok(Accepted::Extended { tip }) => {
                self.announced.insert(tip);
                RelayOutcome::Relayed { hash: tip }
            }
            Ok(Accepted::Started { genesis }) => {
                self.announced.insert(genesis);
                RelayOutcome::Started { genesis }
            }
            Err(NodeError::AlreadyKnown { hash }) => RelayOutcome::Duplicate { hash },
            Err(NodeError::NotTheTip { .. }) => match hash {
                Some(hash) => RelayOutcome::Fork { hash },
                None => RelayOutcome::Rejected {
                    hash: None,
                    reason: BlockValidationError::InvalidStructure(
                        "block has no computable hash".to_string(),
                    ),
                },
            },
            Err(NodeError::Invalid(reason)) => RelayOutcome::Rejected { hash, reason },
            Err(NodeError::Genesis(error)) => RelayOutcome::Rejected {
                hash,
                reason: BlockValidationError::Genesis(error),
            },
            // A store failure is this node's problem, not the peer's: the block
            // may be perfectly valid, and nothing was accepted.
            Err(NodeError::Store(error)) => RelayOutcome::StoreFailed {
                hash,
                reason: error.to_string(),
            },
            Err(NodeError::CorruptChain { reason }) => RelayOutcome::Rejected {
                hash,
                reason: BlockValidationError::InvalidStructure(format!(
                    "chain is inconsistent: {reason}"
                )),
            },
        }
    }
}

/// Whether a rejection should cost the peer its good standing.
///
/// Free rather than a method because the answer depends only on the outcome, not
/// on which node produced it — and a method would make every caller spell out the
/// store type to ask a question about a value.
pub fn is_peer_fault(outcome: &RelayOutcome) -> bool {
    match outcome {
        RelayOutcome::Rejected { reason, .. } => classify_refusal(reason) == Refusal::PeerFault,
        RelayOutcome::Relayed { .. }
        | RelayOutcome::Started { .. }
        | RelayOutcome::Duplicate { .. }
        | RelayOutcome::Fork { .. }
        | RelayOutcome::StoreFailed { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::HashAlgorithm;
    use crate::identity::{Address, Identity};
    use crate::merkle::merkle_root;
    use crate::node::Node;
    use crate::signed_block::SingleProducerAuthority;
    use crate::state::State;
    use crate::state_root::state_root;
    use crate::store::{BlockStore, StoreError};
    use crate::{Block, BlockHeader, Transaction};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const NETWORK: [u8; 32] = [11u8; 32];
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn identity() -> Identity {
        Identity::from_secret_bytes([33u8; 32])
    }

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    #[derive(Default)]
    struct MemoryStore {
        blocks: RefCell<HashMap<BlockHash, SignedBlock>>,
        heights: RefCell<HashMap<u64, BlockHash>>,
        fail_append: RefCell<bool>,
    }

    impl MemoryStore {
        fn new() -> Self {
            Self::default()
        }

        fn fail_next_append(&self) {
            *self.fail_append.borrow_mut() = true;
        }
    }

    impl BlockStoreLike for MemoryStore {
        fn append(
            &self,
            hash: BlockHash,
            signed: &SignedBlock,
            height: u64,
        ) -> Result<(), StoreError> {
            if *self.fail_append.borrow() {
                *self.fail_append.borrow_mut() = false;
                return Err(StoreError::Io {
                    operation: "test failure",
                    path: PathBuf::from("memory"),
                    source: std::io::Error::other("injected"),
                });
            }

            self.blocks.borrow_mut().insert(hash, signed.clone());
            self.heights.borrow_mut().insert(height, hash);

            Ok(())
        }

        fn contains(&self, hash: &BlockHash) -> bool {
            self.blocks.borrow().contains_key(hash)
        }

        fn get(&self, hash: &BlockHash) -> Result<Option<SignedBlock>, StoreError> {
            Ok(self.blocks.borrow().get(hash).cloned())
        }

        fn hash_at_height(&self, height: u64) -> Result<Option<BlockHash>, StoreError> {
            Ok(self.heights.borrow().get(&height).copied())
        }

        fn set_genesis(&self, _hash: BlockHash) -> Result<(), StoreError> {
            Ok(())
        }

        fn unindexed_blocks(&self, indexed: usize) -> Result<Option<usize>, StoreError> {
            Ok(self.blocks.borrow().len().checked_sub(indexed))
        }
    }

    fn authority() -> SingleProducerAuthority {
        SingleProducerAuthority {
            producer_address: identity().address(),
        }
    }

    fn relay() -> Relay<MemoryStore, SingleProducerAuthority> {
        Relay::new(Node::new(
            MemoryStore::new(),
            authority(),
            ALGORITHM,
            NETWORK,
        ))
    }

    fn genesis_state() -> State {
        let mut state = State::new();
        state.credit(address(1), 1_000_000).unwrap();
        state
    }

    fn block(height: u64, parent: Option<BlockHash>, transactions: Vec<Transaction>) -> Block {
        Block {
            header: BlockHeader {
                height,
                parent,
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000 + height,
            },
            transactions,
        }
    }

    fn genesis() -> SignedBlock {
        let mut candidate = block(
            0,
            None,
            vec![Transaction {
                sender: address(0),
                recipient: address(1),
                amount: 1_000_000,
                nonce: 1,
            }],
        );
        candidate.header.merkle_root = merkle_root(ALGORITHM, &candidate.transactions).unwrap();
        candidate.header.state_root = state_root(ALGORITHM, &genesis_state()).unwrap();

        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, candidate, None).unwrap()
    }

    fn child_after(
        parent: BlockHash,
        height: u64,
        state_before: &State,
        transactions: Vec<Transaction>,
    ) -> SignedBlock {
        let mut next = state_before.clone();
        next.apply_block(&transactions).unwrap();

        let mut candidate = block(height, Some(parent), transactions);
        candidate.header.merkle_root = merkle_root(ALGORITHM, &candidate.transactions).unwrap();
        candidate.header.state_root = state_root(ALGORITHM, &next).unwrap();

        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, candidate, Some(parent)).unwrap()
    }

    fn transfer(sender: u8, recipient: u8, amount: u128) -> Transaction {
        Transaction {
            sender: address(sender),
            recipient: address(recipient),
            amount,
            nonce: 1,
        }
    }

    #[test]
    fn a_genesis_is_announced() {
        let mut relay = relay();
        let genesis = genesis();
        let expected = genesis.block_hash(ALGORITHM).unwrap();

        assert_eq!(
            relay.receive(genesis),
            RelayOutcome::Started { genesis: expected }
        );
        assert!(relay.was_announced(&expected));
        assert_eq!(relay.announced_count(), 1);
    }

    #[test]
    fn a_child_that_extends_the_tip_is_announced() {
        let mut relay = relay();
        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        relay.receive(genesis);

        let second = child_after(
            genesis_hash,
            1,
            relay.node().state(),
            vec![transfer(1, 2, 400)],
        );
        let second_hash = second.block_hash(ALGORITHM).unwrap();

        assert_eq!(
            relay.receive(second),
            RelayOutcome::Relayed { hash: second_hash }
        );
        assert!(relay.was_announced(&second_hash));
    }

    #[test]
    fn a_duplicate_is_not_announced_again() {
        let mut relay = relay();
        let genesis = genesis();
        let expected = genesis.block_hash(ALGORITHM).unwrap();

        relay.receive(genesis.clone());

        assert_eq!(
            relay.receive(genesis),
            RelayOutcome::Duplicate { hash: expected }
        );
        // Still one: the second arrival said nothing new, so it is not relayed.
        assert_eq!(relay.announced_count(), 1);
        assert!(!is_peer_fault(&RelayOutcome::Duplicate { hash: expected }));
    }

    #[test]
    fn an_invalid_block_is_never_announced() {
        let mut relay = relay();
        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        relay.receive(genesis);

        // Header commits to a state the block does not produce.
        let mut bad = child_after(
            genesis_hash,
            1,
            relay.node().state(),
            vec![transfer(1, 2, 400)],
        );
        bad.block.header.state_root = state_root(ALGORITHM, relay.node().state()).unwrap();
        bad = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            bad.block,
            Some(genesis_hash),
        )
        .unwrap();

        let outcome = relay.receive(bad);

        assert!(matches!(outcome, RelayOutcome::Rejected { .. }));
        assert_eq!(relay.announced_count(), 1);
        assert!(is_peer_fault(&outcome));
    }

    #[test]
    fn a_fork_is_not_announced_and_not_the_peers_fault() {
        let mut relay = relay();
        relay.receive(genesis());

        // A valid block on another parent: same height as the one this node
        // would accept, different ancestry. This is what a fork looks like.
        let other_parent = BlockHash::from_bytes([42u8; 32]);
        let fork = child_after(
            other_parent,
            1,
            relay.node().state(),
            vec![transfer(1, 2, 1)],
        );

        let outcome = relay.receive(fork);

        assert!(matches!(outcome, RelayOutcome::Fork { .. }));
        assert!(!is_peer_fault(&outcome));
        assert_eq!(relay.announced_count(), 1);
    }

    #[test]
    fn a_store_failure_is_not_the_peers_fault() {
        let mut relay = relay();
        relay.node_mut().store_mut().fail_next_append();

        let outcome = relay.receive(genesis());

        assert!(matches!(outcome, RelayOutcome::StoreFailed { .. }));
        assert!(!is_peer_fault(&outcome));
        assert_eq!(relay.announced_count(), 0);
    }

    #[test]
    fn the_announced_set_starts_empty() {
        let relay = relay();
        assert_eq!(relay.announced_count(), 0);
    }

    #[test]
    fn a_real_store_relay_round_trips() {
        // The trait must not hide a difference from the real implementation.
        let path = std::env::temp_dir().join("nova-relay-real-store-test");
        let _ = std::fs::remove_dir_all(&path);

        let store = BlockStore::open(&path).unwrap();
        let node = Node::new(store, authority(), ALGORITHM, NETWORK);
        let mut relay = Relay::new(node);

        let genesis = genesis();
        let expected = genesis.block_hash(ALGORITHM).unwrap();

        assert_eq!(
            relay.receive(genesis),
            RelayOutcome::Started { genesis: expected }
        );
        assert!(relay.node().store().contains(&expected));

        let _ = std::fs::remove_dir_all(&path);
    }
}
