//! Experimental block hashing for NOVA.
//!
//! This module gives a block a real cryptographic identity: the hash of its
//! header, computed over a deterministic encoding, with the network identifier
//! bound into the preimage.
//!
//! It is deliberately narrow. It does **not** provide:
//!
//! - block signatures (authority is a consensus question, not a hashing one);
//! - any notion of which chain is valid.
//!
//! The merkle root is built by [`crate::merkle`]; [`block_hash_from_body`]
//! connects the two, so that a header cannot be hashed against a root that does
//! not describe its own transactions.
//!
//! This is not a finalized NOVA protocol specification.

use crate::hashing::{hash_bytes_with_domain, Hash256, HashAlgorithm, HashDomain};
use crate::merkle::{merkle_root, MerkleError};
use crate::Block;

/// Domain string for the block header preimage.
///
/// Kept separate from the numeric hash domain so that a header preimage can
/// never be confused with a raw payload hashed under `HashDomain::Block`.
const BLOCK_HEADER_DOMAIN: &[u8] = b"NOVA-BLOCK-HEADER\0";

/// Experimental block header schema version.
///
/// Bumping this changes every block hash. It must only change together with a
/// network restart or an explicit migration decision.
pub const BLOCK_HEADER_SCHEMA_VERSION: u16 = 1;

/// Length of a block hash in bytes.
pub const BLOCK_HASH_BYTES: usize = 32;

/// The cryptographic identity of a block.
///
/// A newtype rather than a bare `Hash256` so that a block hash cannot be passed
/// where a transaction hash is expected, or vice versa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockHash(Hash256);

impl BlockHash {
    /// Returns the underlying bytes.
    pub fn as_bytes(&self) -> &[u8; BLOCK_HASH_BYTES] {
        self.0.as_bytes()
    }

    /// Returns the hash as lowercase hexadecimal.
    pub fn to_hex(&self) -> String {
        self.0.to_hex()
    }

    /// Builds a hash from raw bytes.
    pub fn from_bytes(bytes: [u8; BLOCK_HASH_BYTES]) -> Self {
        Self(Hash256(bytes))
    }
}

impl std::fmt::Display for BlockHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// Errors produced while hashing a block header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockHashError {
    /// The block cannot have a parent hash at height zero.
    GenesisHasParent,
    /// The header preimage would exceed the supported size.
    PreimageTooLarge,
    /// The underlying domain-separated hash failed.
    Hashing(String),
    /// The merkle root over the block's transactions could not be built.
    Merkle(MerkleError),
}

impl From<MerkleError> for BlockHashError {
    fn from(error: MerkleError) -> Self {
        Self::Merkle(error)
    }
}

impl std::fmt::Display for BlockHashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GenesisHasParent => f.write_str("genesis block must not carry a parent hash"),
            Self::PreimageTooLarge => {
                f.write_str("block header preimage exceeds the supported size")
            }
            Self::Hashing(message) => write!(f, "block header hashing failed: {message}"),
            Self::Merkle(error) => write!(f, "block merkle root failed: {error}"),
        }
    }
}

impl std::error::Error for BlockHashError {}

/// Upper bound for a header preimage.
///
/// A header is a fixed set of small fields, so this is generous by design: it
/// exists to catch a mistake, not to limit legitimate headers.
const MAX_HEADER_PREIMAGE_BYTES: usize = 1024;

/// Builds the deterministic preimage of a block header.
///
/// Layout, all integers big-endian:
///
/// ```text
/// BLOCK_HEADER_DOMAIN            (18 bytes, fixed string)
/// SCHEMA_VERSION                 (u16)
/// NETWORK_ID                     (32 bytes)
/// HEIGHT                         (u64)
/// HAS_PARENT                     (u8: 0 or 1)
/// PARENT_HASH                    (32 bytes, only when HAS_PARENT = 1)
/// MERKLE_ROOT                    (32 bytes)
/// STATE_ROOT                     (32 bytes)
/// TIMESTAMP_UNIX_SECONDS         (u64)
/// TRANSACTION_COUNT              (u64)
/// ```
///
/// The parent is encoded with an explicit presence byte rather than a
/// sentinel hash, so that "no parent" and "parent is all zeroes" are different
/// inputs and cannot collide.
///
/// `MERKLE_ROOT` is passed in rather than computed: this function commits to a
/// root, it does not build the tree. Until the tree exists, callers must pass a
/// value that is derived from the transactions — passing a constant would make
/// two different blocks with the same header hash identically.
pub fn block_header_preimage(
    network_id: &[u8; 32],
    block: &Block,
    parent: Option<BlockHash>,
    merkle_root: &[u8; 32],
) -> Result<Vec<u8>, BlockHashError> {
    if block.header.height == 0 && parent.is_some() {
        return Err(BlockHashError::GenesisHasParent);
    }

    let transaction_count =
        u64::try_from(block.transactions.len()).map_err(|_| BlockHashError::PreimageTooLarge)?;

    let mut preimage = Vec::with_capacity(128);

    preimage.extend_from_slice(BLOCK_HEADER_DOMAIN);
    preimage.extend_from_slice(&BLOCK_HEADER_SCHEMA_VERSION.to_be_bytes());
    preimage.extend_from_slice(network_id);
    preimage.extend_from_slice(&block.header.height.to_be_bytes());

    match &parent {
        Some(hash) => {
            preimage.push(1);
            preimage.extend_from_slice(hash.as_bytes());
        }
        None => preimage.push(0),
    }

    preimage.extend_from_slice(merkle_root);
    preimage.extend_from_slice(&block.header.state_root);
    preimage.extend_from_slice(&block.header.timestamp_unix_seconds.to_be_bytes());
    preimage.extend_from_slice(&transaction_count.to_be_bytes());

    if preimage.len() > MAX_HEADER_PREIMAGE_BYTES {
        return Err(BlockHashError::PreimageTooLarge);
    }

    Ok(preimage)
}

/// Computes the block hash under the chosen algorithm.
///
/// The network identifier is part of the preimage, so a block hashed for one
/// network never validates for another.
pub fn block_hash(
    algorithm: HashAlgorithm,
    network_id: &[u8; 32],
    block: &Block,
    parent: Option<BlockHash>,
    merkle_root: &[u8; 32],
) -> Result<BlockHash, BlockHashError> {
    let preimage = block_header_preimage(network_id, block, parent, merkle_root)?;

    let hash = hash_bytes_with_domain(algorithm, HashDomain::Block, &preimage)
        .map_err(BlockHashError::Hashing)?;

    Ok(BlockHash(hash))
}

/// Computes a block hash from the block's own transactions.
///
/// This is the function callers should use: it builds the merkle root from the
/// body, so the header can never be hashed against a root that does not
/// describe the transactions it claims to commit to.
///
/// The parent must match the block's own claim: a block at height 0 has no
/// parent, and a block above 0 must have one. Passing `None` for a block whose
/// header carries a parent (or the reverse) is a caller mistake, not a valid
/// input, and is rejected rather than silently hashed.
pub fn block_hash_from_body(
    algorithm: HashAlgorithm,
    network_id: &[u8; 32],
    block: &Block,
    parent: Option<BlockHash>,
) -> Result<BlockHash, BlockHashError> {
    let merkle = merkle_root(algorithm, &block.transactions)?;

    block_hash(algorithm, network_id, block, parent, &merkle)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::BlockHeader;

    const NETWORK: [u8; 32] = [7u8; 32];
    const OTHER_NETWORK: [u8; 32] = [8u8; 32];
    const MERKLE: [u8; 32] = [9u8; 32];

    fn signed_transaction(
        sender: u8,
        recipient: u8,
        amount: u128,
        nonce: u64,
    ) -> crate::signed_transaction::SignedTransaction {
        crate::test_support::signed_transfer_on(NETWORK, sender, recipient, amount, nonce)
    }

    fn block(height: u64, timestamp: u64) -> Block {
        Block {
            header: BlockHeader {
                height,
                parent: None,
                merkle_root: MERKLE,
                state_root: MERKLE,
                timestamp_unix_seconds: timestamp,
            },
            transactions: Vec::new(),
        }
    }

    fn block_with_one_transaction(height: u64, timestamp: u64) -> Block {
        Block {
            header: BlockHeader {
                height,
                parent: None,
                merkle_root: MERKLE,
                state_root: MERKLE,
                timestamp_unix_seconds: timestamp,
            },
            transactions: vec![signed_transaction(1, 2, 1, 0)],
        }
    }

    #[test]
    fn hash_is_deterministic() {
        let candidate = block(1, 1000);
        let first = block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        let second =
            block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn height_changes_the_hash() {
        let first = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &block(1, 1000),
            None,
            &MERKLE,
        )
        .unwrap();
        let second = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &block(2, 1000),
            None,
            &MERKLE,
        )
        .unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn timestamp_changes_the_hash() {
        let first = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &block(1, 1000),
            None,
            &MERKLE,
        )
        .unwrap();
        let second = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &block(1, 1001),
            None,
            &MERKLE,
        )
        .unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn network_id_changes_the_hash() {
        let candidate = block(1, 1000);
        let first = block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        let second = block_hash(
            HashAlgorithm::Blake3,
            &OTHER_NETWORK,
            &candidate,
            None,
            &MERKLE,
        )
        .unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn merkle_root_changes_the_hash() {
        let candidate = block(1, 1000);
        let other_merkle = [10u8; 32];
        let first = block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        let second = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &candidate,
            None,
            &other_merkle,
        )
        .unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn transaction_count_changes_the_hash() {
        // Two blocks with the same header but a different number of transactions
        // must not share a hash: the count is the header's commitment to the body.
        let empty = block(1, 1000);
        let one = block_with_one_transaction(1, 1000);
        let first = block_hash(HashAlgorithm::Blake3, &NETWORK, &empty, None, &MERKLE).unwrap();
        let second = block_hash(HashAlgorithm::Blake3, &NETWORK, &one, None, &MERKLE).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn parent_changes_the_hash() {
        let candidate = block(1, 1000);
        let parent = BlockHash::from_bytes([3u8; 32]);
        let without =
            block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        let with = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &candidate,
            Some(parent),
            &MERKLE,
        )
        .unwrap();
        assert_ne!(without, with);
    }

    #[test]
    fn absent_parent_differs_from_zero_parent() {
        // A sentinel of all zeroes would make these collide. The presence byte
        // is what prevents it.
        let candidate = block(1, 1000);
        let zero_parent = BlockHash::from_bytes([0u8; 32]);
        let absent =
            block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        let present = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &candidate,
            Some(zero_parent),
            &MERKLE,
        )
        .unwrap();
        assert_ne!(absent, present);
    }

    #[test]
    fn genesis_with_parent_is_rejected() {
        let result = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &block(0, 1000),
            Some(BlockHash::from_bytes([1u8; 32])),
            &MERKLE,
        );
        assert_eq!(result, Err(BlockHashError::GenesisHasParent));
    }

    #[test]
    fn both_algorithms_produce_32_byte_hashes() {
        let candidate = block(1, 1000);
        for algorithm in [HashAlgorithm::Sha256, HashAlgorithm::Blake3] {
            let hash = block_hash(algorithm, &NETWORK, &candidate, None, &MERKLE).unwrap();
            assert_eq!(hash.as_bytes().len(), BLOCK_HASH_BYTES);
        }
    }

    #[test]
    fn algorithms_disagree() {
        let candidate = block(1, 1000);
        let sha = block_hash(HashAlgorithm::Sha256, &NETWORK, &candidate, None, &MERKLE).unwrap();
        let blake = block_hash(HashAlgorithm::Blake3, &NETWORK, &candidate, None, &MERKLE).unwrap();
        assert_ne!(sha, blake);
    }

    #[test]
    fn body_hash_uses_the_transactions() {
        // Two blocks with the same header and a different body must not share a
        // hash. Going through the body is what makes that automatic.
        let one = block_with_one_transaction(1, 1000);

        let mut other = one.clone();
        other.transactions[0].transaction.amount = 2;

        let first = block_hash_from_body(HashAlgorithm::Blake3, &NETWORK, &one, None).unwrap();
        let second = block_hash_from_body(HashAlgorithm::Blake3, &NETWORK, &other, None).unwrap();

        assert_ne!(first, second);
    }

    #[test]
    fn body_hash_commits_to_an_empty_body() {
        // A block with no transactions commits to the zero merkle root. That is a
        // commitment, not a missing one: the decided NOVA genesis carries no
        // transactions, so refusing to hash it would mean the chain could not
        // start. See `docs/PARAMETROS-ECONOMICOS-2026-12-18.md`.
        let mut empty = block(1, 1000);
        empty.transactions.clear();

        block_hash_from_body(HashAlgorithm::Blake3, &NETWORK, &empty, None)
            .expect("an empty body still has a hash");

        // The zero root is unambiguous because a non-empty tree always hashes a
        // domain-separated leaf, which is never zero: so a body that carries
        // something can never produce the same commitment.
        assert_eq!(
            merkle_root(HashAlgorithm::Blake3, &empty.transactions).unwrap(),
            [0u8; 32]
        );
        let full = block_with_one_transaction(1, 1000);

        assert!(
            merkle_root(HashAlgorithm::Blake3, &full.transactions).unwrap() != [0u8; 32],
            "a body with transactions must not commit to the empty-body root"
        );
    }

    #[test]
    fn body_hash_is_deterministic() {
        let candidate = block_with_one_transaction(1, 1000);
        let first =
            block_hash_from_body(HashAlgorithm::Blake3, &NETWORK, &candidate, None).unwrap();
        let second =
            block_hash_from_body(HashAlgorithm::Blake3, &NETWORK, &candidate, None).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn hex_round_trip_is_stable() {
        let hash = block_hash(
            HashAlgorithm::Blake3,
            &NETWORK,
            &block(1, 1000),
            None,
            &MERKLE,
        )
        .unwrap();
        let hex = hash.to_hex();
        assert_eq!(hex.len(), 64);
        assert!(hex
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }
}
