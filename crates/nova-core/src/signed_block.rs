//! Experimental signed blocks and block authority for NOVA.
//!
//! A signed block proves **who produced** a block. It does **not** prove that
//! the producer was **entitled** to produce it — that is a consensus question,
//! and this module keeps the two apart on purpose:
//!
//! - [`SignedBlock`] carries an Ed25519 signature over the block hash.
//! - [`BlockAuthority`] answers "was this producer allowed to produce this
//!   block?" and is a trait, so the consensus rule can be plugged in later
//!   without touching this module.
//! - [`AcceptAllAuthority`] is the provisional rule for testnet. It accepts
//!   every producer and says so in its name, in its type, and in its docs.
//!
//! Mixing the two would mean a testnet shortcut silently becoming a consensus
//! rule, which is how a chain ends up with no security while looking finished.
//!
//! This is not a finalized NOVA protocol specification.

use std::fmt;

use crate::block::{block_hash_from_body, BlockHash, BlockHashError};
use crate::hashing::HashAlgorithm;
use crate::identity::{Identity, IdentityError, PublicKey, Signature};
use crate::Block;

/// Domain string for the block signature preimage.
const SIGNED_BLOCK_DOMAIN: &[u8] = b"NOVA-SIGNED-BLOCK\0";

/// Signed block schema version.
///
/// Bumping this changes what a block signature covers, and therefore invalidates
/// every existing block signature.
pub const SIGNED_BLOCK_SCHEMA_VERSION: u16 = 1;

/// Errors produced by signed block operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedBlockError {
    /// The block could not be hashed.
    BlockHash(BlockHashError),
    /// The block's own structure is invalid.
    InvalidBlock(String),
    /// The producer's key does not derive the claimed address.
    ProducerKeyMismatch,
    /// The signature does not verify against the block hash.
    SignatureVerificationFailed,
    /// The signature verifies, but the authority does not accept the producer.
    NotAuthorized(String),
    /// The block claims a parent that does not match the one supplied.
    ParentMismatch,
    /// The underlying identity operation failed.
    Identity(IdentityError),
    /// The signature preimage would exceed the supported size.
    MessageTooLarge,
}

impl fmt::Display for SignedBlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlockHash(error) => write!(f, "block hashing failed: {error}"),
            Self::InvalidBlock(message) => write!(f, "invalid block: {message}"),
            Self::ProducerKeyMismatch => {
                f.write_str("block producer key does not derive the claimed producer address")
            }
            Self::SignatureVerificationFailed => {
                f.write_str("block signature does not verify against the block hash")
            }
            Self::NotAuthorized(message) => {
                write!(f, "block producer is not authorized: {message}")
            }
            Self::ParentMismatch => {
                f.write_str("block parent does not match the parent supplied for verification")
            }
            Self::Identity(error) => write!(f, "identity error: {error}"),
            Self::MessageTooLarge => f.write_str("block signature preimage exceeds supported size"),
        }
    }
}

impl std::error::Error for SignedBlockError {}

impl From<BlockHashError> for SignedBlockError {
    fn from(error: BlockHashError) -> Self {
        Self::BlockHash(error)
    }
}

impl From<IdentityError> for SignedBlockError {
    fn from(error: IdentityError) -> Self {
        Self::Identity(error)
    }
}

/// A block together with proof of who produced it.
///
/// The signature covers the block hash, which in turn covers the network
/// identifier, the height, the parent, the merkle root, the timestamp and the
/// transaction count. Changing any of those invalidates the signature.
///
/// The producer's public key is carried, not inferred: a verifier that had to
/// guess which key signed would be verifying the wrong thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedBlock {
    /// The block itself.
    pub block: Block,
    /// The network this block belongs to. Must match the one used for hashing.
    pub network_id: [u8; 32],
    /// The producer's public key.
    pub producer: PublicKey,
    /// The signature over the block hash.
    pub signature: Signature,
    /// The parent hash the producer committed to.
    ///
    /// Carried explicitly rather than read from the block header, because the
    /// header's parent field is a display string in the current data model. When
    /// the header carries a `BlockHash` this field becomes redundant — and it
    /// stays, because redundancy here is what lets an old node verify a block
    /// without reinterpreting an old header.
    pub parent: Option<BlockHash>,
}

impl SignedBlock {
    /// Produces and signs a block.
    ///
    /// The block's structure is validated first: signing a malformed block would
    /// give the signature an air of legitimacy it does not deserve.
    pub fn sign(
        algorithm: HashAlgorithm,
        identity: &Identity,
        network_id: [u8; 32],
        block: Block,
        parent: Option<BlockHash>,
    ) -> Result<Self, SignedBlockError> {
        block
            .validate_structure()
            .map_err(|error| SignedBlockError::InvalidBlock(error.to_string()))?;

        let block_hash = block_hash_from_body(algorithm, &network_id, &block, parent)?;

        let producer = identity.public_key();

        let message = block_signing_message(algorithm, &network_id, &block_hash)?;
        let signature = identity.sign_message(&message)?;

        Ok(Self {
            block,
            network_id,
            producer,
            signature,
            parent,
        })
    }

    /// Recomputes this block's hash.
    pub fn block_hash(&self, algorithm: HashAlgorithm) -> Result<BlockHash, SignedBlockError> {
        Ok(block_hash_from_body(
            algorithm,
            &self.network_id,
            &self.block,
            self.parent,
        )?)
    }

    /// Verifies structure, hash, and signature — **without** any authority rule.
    ///
    /// This answers "did this producer sign this exact block?". It deliberately
    /// does not answer "was this producer allowed to?". Use
    /// [`Self::verify_with_authority`] for that.
    pub fn verify_signature(
        &self,
        algorithm: HashAlgorithm,
    ) -> Result<BlockHash, SignedBlockError> {
        self.block
            .validate_structure()
            .map_err(|error| SignedBlockError::InvalidBlock(error.to_string()))?;

        let block_hash = self.block_hash(algorithm)?;

        let message = block_signing_message(algorithm, &self.network_id, &block_hash)?;

        self.producer
            .verify_message(&message, &self.signature)
            .map_err(|_| SignedBlockError::SignatureVerificationFailed)?;

        Ok(block_hash)
    }

    /// Verifies the signature **and** asks the authority whether the producer
    /// was entitled to produce this block.
    ///
    /// The order matters: the authority is consulted only after the signature
    /// verifies, so a forged block cannot be used to probe the authority rule.
    pub fn verify_with_authority<A: BlockAuthority>(
        &self,
        algorithm: HashAlgorithm,
        authority: &A,
    ) -> Result<BlockHash, SignedBlockError> {
        let block_hash = self.verify_signature(algorithm)?;

        authority
            .authorize(&self.producer, &self.block, block_hash)
            .map_err(SignedBlockError::NotAuthorized)?;

        Ok(block_hash)
    }
}

/// Builds the deterministic message covered by a block signature.
///
/// Layout, all integers big-endian:
///
/// ```text
/// SIGNED_BLOCK_DOMAIN      (18 bytes, fixed string)
/// SCHEMA_VERSION           (u16)
/// HASH_ALGORITHM           (u8)
/// NETWORK_ID               (32 bytes)
/// BLOCK_HASH               (32 bytes)
/// ```
///
/// The hash algorithm is inside the preimage. Without it, a block hashed under
/// one algorithm and signed could be re-verified under another, and the two
/// hashes would not be distinguished by the signature.
fn block_signing_message(
    algorithm: HashAlgorithm,
    network_id: &[u8; 32],
    block_hash: &BlockHash,
) -> Result<Vec<u8>, SignedBlockError> {
    let total_length = SIGNED_BLOCK_DOMAIN.len() + 2 + 1 + 32 + 32;

    // The length is a constant: this check exists so that adding a variable
    // field later cannot silently overflow without a compile-time reminder.
    if total_length > 4096 {
        return Err(SignedBlockError::MessageTooLarge);
    }

    let mut message = Vec::with_capacity(total_length);

    message.extend_from_slice(SIGNED_BLOCK_DOMAIN);
    message.extend_from_slice(&SIGNED_BLOCK_SCHEMA_VERSION.to_be_bytes());
    message.push(hash_algorithm_tag(algorithm));
    message.extend_from_slice(network_id);
    message.extend_from_slice(block_hash.as_bytes());

    Ok(message)
}

/// Stable tag for a hash algorithm.
///
/// Written as an explicit match rather than a cast, so that adding an algorithm
/// forces a decision about its number instead of silently inheriting one.
fn hash_algorithm_tag(algorithm: HashAlgorithm) -> u8 {
    match algorithm {
        HashAlgorithm::Sha256 => 1,
        HashAlgorithm::Blake3 => 2,
    }
}

/// Answers whether a producer was entitled to produce a block.
///
/// This is the seam where the consensus rule plugs in. It is a trait because the
/// rule is not decided: the approved consensus (Gasper) still has open
/// parameters, and a node must be able to run without them during development.
///
/// An implementation must not assume the signature has already been verified
/// when it is called from outside; [`SignedBlock::verify_with_authority`] does
/// verify first, but the trait is public.
pub trait BlockAuthority {
    /// Returns `Ok(())` when `producer` may produce `block`, or a reason why not.
    ///
    /// The `block_hash` is passed so that an implementation can make the
    /// decision depend on the block itself (its height, its slot, its parent)
    /// rather than on the producer alone.
    fn authorize(
        &self,
        producer: &PublicKey,
        block: &Block,
        block_hash: BlockHash,
    ) -> Result<(), String>;
}

/// The provisional testnet rule: every producer is accepted.
///
/// **This provides no security.** Its name says so, and every node that uses it
/// must present it as provisional in its version string and logs. It exists so
/// that blocks, state and P2P can be built and tested before the consensus
/// parameters are decided.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AcceptAllAuthority;

impl BlockAuthority for AcceptAllAuthority {
    fn authorize(
        &self,
        _producer: &PublicKey,
        _block: &Block,
        _block_hash: BlockHash,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// An authority that accepts exactly one producer.
///
/// Useful for a single-producer development chain, and as the simplest thing
/// that can actually reject something — which makes it the natural test subject
/// for [`SignedBlock::verify_with_authority`].
///
/// Like [`AcceptAllAuthority`], this is **not** a consensus rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SingleProducerAuthority {
    /// The only address allowed to produce blocks.
    pub producer_address: crate::identity::Address,
}

impl BlockAuthority for SingleProducerAuthority {
    fn authorize(
        &self,
        producer: &PublicKey,
        _block: &Block,
        _block_hash: BlockHash,
    ) -> Result<(), String> {
        if producer.address() == self.producer_address {
            Ok(())
        } else {
            Err("not the designated producer".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Address;
    use crate::{BlockHeader, Transaction};

    const NETWORK: [u8; 32] = [3u8; 32];
    const OTHER_NETWORK: [u8; 32] = [4u8; 32];
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn identity() -> Identity {
        Identity::from_secret_bytes([11u8; 32])
    }

    fn other_identity() -> Identity {
        Identity::from_secret_bytes([12u8; 32])
    }

    fn block(height: u64, timestamp: u64) -> Block {
        Block {
            header: BlockHeader {
                height,
                // The structure validator still requires a non-empty parent id
                // for any height above zero. The hash uses the `BlockHash`
                // passed to `sign`, not this string.
                previous_block_id: (height > 0).then(|| "parent".to_string()),
                timestamp_unix_seconds: timestamp,
            },
            transactions: vec![Transaction {
                sender: Address::from_bytes([1u8; 32]),
                recipient: Address::from_bytes([2u8; 32]),
                amount: 100,
                nonce: 0,
            }],
        }
    }

    fn signed() -> SignedBlock {
        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block(1, 1000), None).unwrap()
    }

    #[test]
    fn signs_and_verifies() {
        let candidate = signed();
        assert!(candidate.verify_signature(ALGORITHM).is_ok());
    }

    #[test]
    fn block_hash_matches_the_block_module() {
        // The signed block must hash exactly like a bare block does, otherwise
        // two components would disagree about the identity of the same block.
        let candidate = signed();
        let direct = block_hash_from_body(ALGORITHM, &NETWORK, &candidate.block, None).unwrap();
        assert_eq!(candidate.block_hash(ALGORITHM).unwrap(), direct);
    }

    #[test]
    fn changing_an_amount_invalidates_the_signature() {
        let mut candidate = signed();
        candidate.block.transactions[0].amount += 1;
        assert_eq!(
            candidate.verify_signature(ALGORITHM),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn changing_the_timestamp_invalidates_the_signature() {
        let mut candidate = signed();
        candidate.block.header.timestamp_unix_seconds += 1;
        assert_eq!(
            candidate.verify_signature(ALGORITHM),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn changing_the_height_invalidates_the_signature() {
        let mut candidate = signed();
        candidate.block.header.height = 2;
        assert_eq!(
            candidate.verify_signature(ALGORITHM),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn changing_the_parent_invalidates_the_signature() {
        let mut candidate = signed();
        candidate.parent = Some(BlockHash::from_bytes([9u8; 32]));
        assert_eq!(
            candidate.verify_signature(ALGORITHM),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn changing_the_network_invalidates_the_signature() {
        // The network id is inside the block hash, so a block signed for one
        // network cannot be replayed on another.
        let mut candidate = signed();
        candidate.network_id = OTHER_NETWORK;
        assert_eq!(
            candidate.verify_signature(ALGORITHM),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn verifying_under_a_different_algorithm_fails() {
        // The algorithm is inside the signature preimage, so a signature made
        // over a BLAKE3 hash does not verify against a SHA-256 hash.
        let candidate = signed();
        assert!(candidate.verify_signature(HashAlgorithm::Sha256).is_err());
    }

    #[test]
    fn a_different_producer_cannot_reuse_the_signature() {
        let candidate = signed();
        let mut impostor = candidate.clone();
        impostor.producer = other_identity().public_key();
        assert_eq!(
            impostor.verify_signature(ALGORITHM),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn signing_rejects_an_invalid_block() {
        // A block whose only transaction is a self transfer is structurally
        // invalid; signing it must fail before a signature exists.
        let mut invalid = block(1, 1000);
        invalid.transactions[0].recipient = invalid.transactions[0].sender;

        assert!(matches!(
            SignedBlock::sign(ALGORITHM, &identity(), NETWORK, invalid, None),
            Err(SignedBlockError::InvalidBlock(_))
        ));
    }

    #[test]
    fn signing_rejects_an_empty_body() {
        // No transactions means no merkle root, so there is no block hash to
        // sign. Rejecting here keeps an uncommittable block out of the chain.
        let mut empty = block(1, 1000);
        empty.transactions.clear();

        assert!(matches!(
            SignedBlock::sign(ALGORITHM, &identity(), NETWORK, empty, None),
            Err(SignedBlockError::BlockHash(_))
        ));
    }

    #[test]
    fn accept_all_authority_accepts_anyone() {
        let candidate = signed();
        assert!(candidate
            .verify_with_authority(ALGORITHM, &AcceptAllAuthority)
            .is_ok());
    }

    #[test]
    fn single_producer_authority_accepts_the_designated_producer() {
        let candidate = signed();
        let authority = SingleProducerAuthority {
            producer_address: identity().address(),
        };
        assert!(candidate
            .verify_with_authority(ALGORITHM, &authority)
            .is_ok());
    }

    #[test]
    fn single_producer_authority_rejects_another_producer() {
        let candidate = signed();
        let authority = SingleProducerAuthority {
            producer_address: other_identity().address(),
        };

        assert!(matches!(
            candidate.verify_with_authority(ALGORITHM, &authority),
            Err(SignedBlockError::NotAuthorized(_))
        ));
    }

    #[test]
    fn authority_is_not_consulted_before_the_signature_verifies() {
        // A forged block must not be able to probe the authority rule: the
        // signature is checked first, so the error is about the signature.
        let mut candidate = signed();
        candidate.block.transactions[0].amount += 1;

        let authority = SingleProducerAuthority {
            producer_address: other_identity().address(),
        };

        assert_eq!(
            candidate.verify_with_authority(ALGORITHM, &authority),
            Err(SignedBlockError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn signature_is_deterministic_for_ed25519() {
        // Ed25519 is deterministic, so signing the same block twice must give
        // the same bytes. This is what makes a signed block reproducible.
        let first = signed();
        let second = signed();
        assert_eq!(first.signature, second.signature);
        assert_eq!(
            first.block_hash(ALGORITHM).unwrap(),
            second.block_hash(ALGORITHM).unwrap()
        );
    }

    #[test]
    fn genesis_can_be_signed() {
        let genesis = SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block(0, 1000), None);
        assert!(genesis.is_ok());
        assert!(genesis.unwrap().verify_signature(ALGORITHM).is_ok());
    }

    #[test]
    fn genesis_with_a_parent_is_rejected() {
        let result = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            block(0, 1000),
            Some(BlockHash::from_bytes([1u8; 32])),
        );
        assert!(matches!(result, Err(SignedBlockError::BlockHash(_))));
    }
}
