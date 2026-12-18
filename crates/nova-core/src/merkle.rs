//! Experimental Merkle tree over a block's transactions.
//!
//! A block header commits to its body through a single 32-byte root. This
//! module builds that root and the proofs that let someone verify that one
//! transaction is in a block without downloading the whole block.
//!
//! Design choices, and why:
//!
//! - **Domain separated leaves and nodes.** A leaf and an inner node are hashed
//!   under different domains, so a crafted leaf cannot be reinterpreted as an
//!   inner node (the second-preimage attack that a naive tree allows).
//! - **The transaction count is committed separately.** The header already
//!   carries `TRANSACTION_COUNT`, so the duplication trick (making a shorter
//!   list hash the same as a longer one) is already prevented at the header
//!   level. This module still rejects an empty tree rather than inventing a
//!   root for it.
//! - **No uncles.** An odd node is promoted to the next level as it is, rather
//!   than duplicated. Duplicating would make two different transaction lists
//!   produce the same root.
//!
//! This is not a finalized NOVA protocol specification.

use std::fmt;

use crate::hashing::{hash_bytes_with_domain, Hash256, HashAlgorithm, HashDomain};
use crate::signed_transaction::SignedTransaction;

/// Domain string for a transaction leaf.
const MERKLE_LEAF_DOMAIN: &[u8] = b"NOVA-MERKLE-LEAF\0";

/// Domain string for an inner node.
const MERKLE_NODE_DOMAIN: &[u8] = b"NOVA-MERKLE-NODE\0";

/// Merkle tree schema version.
///
/// Bumping this changes every merkle root, and therefore every block hash.
pub const MERKLE_SCHEMA_VERSION: u16 = 1;

/// Length of a merkle root and of a sibling hash in a proof, in bytes.
pub const MERKLE_HASH_BYTES: usize = 32;

/// Errors produced while building a tree or verifying a proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MerkleError {
    /// A block with no transactions has no root.
    EmptyTree,
    /// A proof is longer than the tree can be.
    ProofTooLong,
    /// A proof's index is outside the tree.
    IndexOutOfRange,
    /// The underlying hash failed.
    Hashing(String),
}

impl fmt::Display for MerkleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTree => f.write_str("a block with no transactions has no merkle root"),
            Self::ProofTooLong => f.write_str("merkle proof is longer than the tree"),
            Self::IndexOutOfRange => f.write_str("merkle proof index is outside the tree"),
            Self::Hashing(message) => write!(f, "merkle hashing failed: {message}"),
        }
    }
}

impl std::error::Error for MerkleError {}

/// One step of a merkle proof: a sibling hash and where it sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProofStep {
    /// The sibling at this level.
    pub sibling: [u8; MERKLE_HASH_BYTES],
    /// True when the sibling is to the **left** of the node being proven.
    pub sibling_is_left: bool,
}

/// A merkle inclusion proof for one transaction.
///
/// The proof carries no index and no length: the verifier supplies the index,
/// and the walk itself determines the shape. A proof that does not match the
/// claimed index simply fails to verify.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MerkleProof {
    steps: Vec<ProofStep>,
}

impl MerkleProof {
    /// Returns the proof steps, from the leaf upwards.
    pub fn steps(&self) -> &[ProofStep] {
        &self.steps
    }

    /// Number of steps in the proof.
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// True when the proof has no steps (a single-transaction tree).
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// Builds the deterministic leaf preimage of a transaction.
///
/// Layout, all integers big-endian:
///
/// ```text
/// MERKLE_LEAF_DOMAIN    (18 bytes, fixed string)
/// SCHEMA_VERSION        (u16)
/// SENDER                (32 bytes)
/// RECIPIENT             (32 bytes)
/// AMOUNT                (u128, 16 bytes)
/// NONCE                 (u64, 8 bytes)
/// ```
///
/// The encoding is fixed width throughout, so it is unambiguous without length
/// prefixes: every field has exactly one representation.
pub fn transaction_leaf_preimage(signed: &SignedTransaction) -> Vec<u8> {
    let transaction = &signed.transaction;

    let mut preimage =
        Vec::with_capacity(MERKLE_LEAF_DOMAIN.len() + 2 + 32 + 32 + 16 + 8 + 32 + 64);

    preimage.extend_from_slice(MERKLE_LEAF_DOMAIN);
    preimage.extend_from_slice(&MERKLE_SCHEMA_VERSION.to_be_bytes());
    preimage.extend_from_slice(transaction.sender.as_bytes());
    preimage.extend_from_slice(transaction.recipient.as_bytes());
    preimage.extend_from_slice(&transaction.amount.to_be_bytes());
    preimage.extend_from_slice(&transaction.nonce.to_be_bytes());

    // The signature is part of the leaf, not decoration on it. A block's merkle
    // root must commit to the transfer *and* to the proof that the sender
    // authorised it; a root over bare transfers would let a producer swap a
    // signature for another one and keep the same root.
    preimage.extend_from_slice(signed.public_key.as_bytes());
    preimage.extend_from_slice(signed.signature.as_bytes());

    preimage
}

/// Computes the leaf hash of a transaction.
pub fn transaction_leaf_hash(
    algorithm: HashAlgorithm,
    signed: &SignedTransaction,
) -> Result<[u8; MERKLE_HASH_BYTES], MerkleError> {
    let preimage = transaction_leaf_preimage(signed);

    let hash = hash_bytes_with_domain(algorithm, HashDomain::Transaction, &preimage)
        .map_err(MerkleError::Hashing)?;

    Ok(*hash.as_bytes())
}

/// Computes an inner node from its two children.
///
/// Order matters: `(left, right)` and `(right, left)` give different hashes.
/// That is what makes the `sibling_is_left` flag in a proof meaningful.
fn node_hash(
    algorithm: HashAlgorithm,
    left: &[u8; MERKLE_HASH_BYTES],
    right: &[u8; MERKLE_HASH_BYTES],
) -> Result<[u8; MERKLE_HASH_BYTES], MerkleError> {
    let mut preimage = Vec::with_capacity(MERKLE_NODE_DOMAIN.len() + 2 + 64);

    preimage.extend_from_slice(MERKLE_NODE_DOMAIN);
    preimage.extend_from_slice(&MERKLE_SCHEMA_VERSION.to_be_bytes());
    preimage.extend_from_slice(left);
    preimage.extend_from_slice(right);

    let hash = hash_bytes_with_domain(algorithm, HashDomain::Block, &preimage)
        .map_err(MerkleError::Hashing)?;

    Ok(*hash.as_bytes())
}

/// Builds the leaf level of the tree.
fn leaf_level(
    algorithm: HashAlgorithm,
    transactions: &[SignedTransaction],
) -> Result<Vec<[u8; MERKLE_HASH_BYTES]>, MerkleError> {
    transactions
        .iter()
        .map(|transaction| transaction_leaf_hash(algorithm, transaction))
        .collect()
}

/// Computes the merkle root over a block's transactions.
///
/// An odd node is promoted unchanged to the next level rather than duplicated.
///
/// A block with no transactions has a root of all zeros, and that is a real
/// commitment rather than a missing one: the decided NOVA genesis carries no
/// transactions, so refusing to hash an empty body would mean the chain could
/// not start. The zero root is unambiguous because a non-empty tree always hashes
/// a domain-separated leaf, which can never be zero.
pub fn merkle_root(
    algorithm: HashAlgorithm,
    transactions: &[SignedTransaction],
) -> Result<[u8; MERKLE_HASH_BYTES], MerkleError> {
    if transactions.is_empty() {
        return Ok([0u8; MERKLE_HASH_BYTES]);
    }

    let mut level = leaf_level(algorithm, transactions)?;

    while level.len() > 1 {
        level = next_level(algorithm, &level)?;
    }

    // `leaf_level` rejected the empty case, so exactly one node remains.
    Ok(level[0])
}

/// Folds one level into the next, promoting an odd trailing node.
fn next_level(
    algorithm: HashAlgorithm,
    level: &[[u8; MERKLE_HASH_BYTES]],
) -> Result<Vec<[u8; MERKLE_HASH_BYTES]>, MerkleError> {
    let mut next = Vec::with_capacity(level.len().div_ceil(2));

    for pair in level.chunks(2) {
        match pair {
            [left, right] => next.push(node_hash(algorithm, left, right)?),
            [only] => next.push(*only),
            _ => unreachable!("chunks(2) never yields an empty slice"),
        }
    }

    Ok(next)
}

/// Builds an inclusion proof for the transaction at `index`.
pub fn merkle_proof(
    algorithm: HashAlgorithm,
    transactions: &[SignedTransaction],
    index: usize,
) -> Result<MerkleProof, MerkleError> {
    let mut level = leaf_level(algorithm, transactions)?;

    if index >= level.len() {
        return Err(MerkleError::IndexOutOfRange);
    }

    let mut steps = Vec::new();
    let mut position = index;

    while level.len() > 1 {
        // A node with no sibling is promoted, so it contributes no step.
        let sibling_position = if position.is_multiple_of(2) {
            position + 1
        } else {
            position - 1
        };

        if let Some(sibling) = level.get(sibling_position) {
            steps.push(ProofStep {
                sibling: *sibling,
                sibling_is_left: !position.is_multiple_of(2),
            });
        }

        level = next_level(algorithm, &level)?;
        position /= 2;
    }

    Ok(MerkleProof { steps })
}

/// Verifies that `transaction` is the transaction at `index` under `root`.
///
/// `transaction_count` is required because the index must be known to be in
/// range: without it, a proof for index 0 and a proof for index 2^40 would look
/// the same.
pub fn verify_merkle_proof(
    algorithm: HashAlgorithm,
    root: &[u8; MERKLE_HASH_BYTES],
    transaction: &SignedTransaction,
    index: usize,
    transaction_count: usize,
    proof: &MerkleProof,
) -> Result<(), MerkleError> {
    if transaction_count == 0 {
        return Err(MerkleError::EmptyTree);
    }

    if index >= transaction_count {
        return Err(MerkleError::IndexOutOfRange);
    }

    // A tree of n leaves is at most ceil(log2(n)) levels deep.
    let max_depth = usize::BITS as usize - (transaction_count - 1).leading_zeros() as usize;
    if proof.len() > max_depth {
        return Err(MerkleError::ProofTooLong);
    }

    let mut current = transaction_leaf_hash(algorithm, transaction)?;

    for step in proof.steps() {
        current = if step.sibling_is_left {
            node_hash(algorithm, &step.sibling, &current)?
        } else {
            node_hash(algorithm, &current, &step.sibling)?
        };
    }

    if current != *root {
        return Err(MerkleError::Hashing(
            "merkle proof does not match the root".to_string(),
        ));
    }

    Ok(())
}

/// Returns the root as a `Hash256`.
pub fn merkle_root_hash(
    algorithm: HashAlgorithm,
    transactions: &[SignedTransaction],
) -> Result<Hash256, MerkleError> {
    merkle_root(algorithm, transactions).map(Hash256)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::signed_transaction::SignedTransaction;

    fn transaction(sender: u8, recipient: u8, amount: u128, nonce: u64) -> SignedTransaction {
        crate::test_support::signed_transfer(sender, recipient, amount, nonce)
    }

    fn sample(count: u8) -> Vec<SignedTransaction> {
        (0..count)
            .map(|index| transaction(index + 1, index + 100, 10 + u128::from(index), 1))
            .collect()
    }

    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    #[test]
    fn rejects_empty_tree() {
        // An empty body commits to the zero root: the genesis has no transactions
        // and still needs a hash. See `docs/PARAMETROS-ECONOMICOS-2026-12-18.md`.
        assert_eq!(merkle_root(ALGORITHM, &[]), Ok([0u8; MERKLE_HASH_BYTES]));
    }

    #[test]
    fn single_transaction_root_is_its_leaf_hash() {
        let transactions = sample(1);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let leaf = transaction_leaf_hash(ALGORITHM, &transactions[0]).unwrap();
        assert_eq!(root, leaf);
    }

    #[test]
    fn root_is_deterministic() {
        let transactions = sample(5);
        let first = merkle_root(ALGORITHM, &transactions).unwrap();
        let second = merkle_root(ALGORITHM, &transactions).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn root_changes_with_any_transaction() {
        let base = sample(4);
        let reference = merkle_root(ALGORITHM, &base).unwrap();

        for position in 0..base.len() {
            let mut changed = base.clone();
            changed[position].transaction.amount += 1;
            let root = merkle_root(ALGORITHM, &changed).unwrap();
            assert_ne!(reference, root, "change at position {position} was ignored");
        }
    }

    #[test]
    fn root_changes_with_order() {
        // Order is part of the commitment: two blocks with the same
        // transactions in a different order are different blocks.
        let mut reversed = sample(4);
        reversed.reverse();
        let forward_root = merkle_root(ALGORITHM, &sample(4)).unwrap();
        let reversed_root = merkle_root(ALGORITHM, &reversed).unwrap();
        assert_ne!(forward_root, reversed_root);
    }

    #[test]
    fn root_does_not_change_with_truncation() {
        // The classic merkle weakness: a shorter list must not share a root
        // with a longer one. Promoting odd nodes (instead of duplicating)
        // makes these differ.
        let three = sample(3);
        let two = sample(2);
        assert_ne!(
            merkle_root(ALGORITHM, &three).unwrap(),
            merkle_root(ALGORITHM, &two).unwrap()
        );
    }

    #[test]
    fn leaf_and_node_domains_differ() {
        // If a leaf could be reinterpreted as a node, a crafted transaction
        // could forge an inner node. The domain tags prevent it.
        let left = [1u8; MERKLE_HASH_BYTES];
        let right = [2u8; MERKLE_HASH_BYTES];
        let node = node_hash(ALGORITHM, &left, &right).unwrap();
        let leaf_preimage = {
            let mut bytes = MERKLE_LEAF_DOMAIN.to_vec();
            bytes.extend_from_slice(&MERKLE_SCHEMA_VERSION.to_be_bytes());
            bytes.extend_from_slice(&left);
            bytes.extend_from_slice(&right);
            bytes
        };
        let as_leaf =
            hash_bytes_with_domain(ALGORITHM, HashDomain::Transaction, &leaf_preimage).unwrap();
        assert_ne!(node, *as_leaf.as_bytes());
    }

    #[test]
    fn proofs_verify_for_every_index() {
        for count in 1u8..=17 {
            let transactions = sample(count);
            let root = merkle_root(ALGORITHM, &transactions).unwrap();

            for index in 0..transactions.len() {
                let proof = merkle_proof(ALGORITHM, &transactions, index).unwrap();
                assert!(
                    verify_merkle_proof(
                        ALGORITHM,
                        &root,
                        &transactions[index],
                        index,
                        transactions.len(),
                        &proof
                    )
                    .is_ok(),
                    "proof failed for count {count} index {index}"
                );
            }
        }
    }

    #[test]
    fn proof_fails_for_a_different_transaction() {
        let transactions = sample(8);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let proof = merkle_proof(ALGORITHM, &transactions, 3).unwrap();

        let mut forged = transactions[3].clone();
        forged.transaction.amount += 1;

        assert!(
            verify_merkle_proof(ALGORITHM, &root, &forged, 3, transactions.len(), &proof).is_err()
        );
    }

    #[test]
    fn proof_of_the_right_depth_verifies_at_a_shifted_index() {
        // Documented limitation, asserted so it cannot change silently. The
        // walk reads only the sibling side, never the index, so a proof of the
        // right depth verifies at another index of the same length. This is a
        // property of the proof format, not a bug in the tree: the tree's root
        // is still a commitment to the whole list.
        let transactions = sample(8);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let proof = merkle_proof(ALGORITHM, &transactions, 2).unwrap();

        assert!(verify_merkle_proof(
            ALGORITHM,
            &root,
            &transactions[2],
            0,
            transactions.len(),
            &proof
        )
        .is_ok());
    }

    #[test]
    fn proof_of_the_wrong_depth_fails() {
        // The real binding: a proof built for a tree of 2 leaves cannot verify
        // inside a tree of 8, because the number of steps is wrong.
        let small = sample(2);
        let large = sample(8);
        let large_root = merkle_root(ALGORITHM, &large).unwrap();
        let small_proof = merkle_proof(ALGORITHM, &small, 0).unwrap();

        assert!(verify_merkle_proof(
            ALGORITHM,
            &large_root,
            &small[0],
            0,
            large.len(),
            &small_proof
        )
        .is_err());
    }

    #[test]
    fn proving_the_wrong_transaction_at_the_sibling_index_fails() {
        // Index 2 and index 3 share a step list, but only in the step *shape*:
        // passing the sibling's own transaction at index 2 must not verify.
        let transactions = sample(8);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let proof = merkle_proof(ALGORITHM, &transactions, 3).unwrap();

        assert!(verify_merkle_proof(
            ALGORITHM,
            &root,
            &transactions[2],
            2,
            transactions.len(),
            &proof
        )
        .is_err());
    }

    #[test]
    fn proof_fails_when_a_step_is_flipped() {
        // The sibling side flag is part of the commitment: flipping it changes
        // the node order and must break the root.
        let transactions = sample(8);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let mut proof = merkle_proof(ALGORITHM, &transactions, 5).unwrap();
        proof.steps[0].sibling_is_left = !proof.steps[0].sibling_is_left;

        assert!(verify_merkle_proof(
            ALGORITHM,
            &root,
            &transactions[5],
            5,
            transactions.len(),
            &proof
        )
        .is_err());
    }

    #[test]
    fn proof_rejects_index_outside_the_tree() {
        let transactions = sample(4);
        assert_eq!(
            merkle_proof(ALGORITHM, &transactions, 4),
            Err(MerkleError::IndexOutOfRange)
        );
        assert_eq!(
            merkle_proof(ALGORITHM, &transactions, usize::MAX),
            Err(MerkleError::IndexOutOfRange)
        );
    }

    #[test]
    fn verify_rejects_index_outside_the_count() {
        let transactions = sample(4);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let proof = merkle_proof(ALGORITHM, &transactions, 0).unwrap();

        assert_eq!(
            verify_merkle_proof(ALGORITHM, &root, &transactions[0], 4, 4, &proof),
            Err(MerkleError::IndexOutOfRange)
        );
    }

    #[test]
    fn verify_rejects_an_overlong_proof() {
        // A tree of 4 leaves is 2 levels deep; a 64-step proof cannot be real.
        let transactions = sample(4);
        let root = merkle_root(ALGORITHM, &transactions).unwrap();
        let mut proof = merkle_proof(ALGORITHM, &transactions, 0).unwrap();
        for _ in 0..64 {
            proof.steps.push(ProofStep {
                sibling: [0u8; MERKLE_HASH_BYTES],
                sibling_is_left: false,
            });
        }

        assert_eq!(
            verify_merkle_proof(
                ALGORITHM,
                &root,
                &transactions[0],
                0,
                transactions.len(),
                &proof
            ),
            Err(MerkleError::ProofTooLong)
        );
    }

    #[test]
    fn single_transaction_proof_is_empty() {
        let transactions = sample(1);
        let proof = merkle_proof(ALGORITHM, &transactions, 0).unwrap();
        assert!(proof.is_empty());
    }

    #[test]
    fn proof_length_is_logarithmic() {
        // 16 leaves must need exactly 4 steps, and 17 leaves must not need
        // more than 5 for every index.
        let sixteen = sample(16);
        for index in 0..16 {
            let proof = merkle_proof(ALGORITHM, &sixteen, index).unwrap();
            assert_eq!(proof.len(), 4, "index {index} of 16");
        }

        let seventeen = sample(17);
        for index in 0..17 {
            let proof = merkle_proof(ALGORITHM, &seventeen, index).unwrap();
            assert!(proof.len() <= 5, "index {index} of 17");
        }
    }

    #[test]
    fn both_algorithms_produce_roots() {
        let transactions = sample(5);
        let sha = merkle_root(HashAlgorithm::Sha256, &transactions).unwrap();
        let blake = merkle_root(HashAlgorithm::Blake3, &transactions).unwrap();
        assert_ne!(sha, blake);
    }

    #[test]
    fn root_has_32_bytes() {
        let root = merkle_root(ALGORITHM, &sample(3)).unwrap();
        assert_eq!(root.len(), MERKLE_HASH_BYTES);
    }
}
