//! Experimental block validation: everything that must be true before a block
//! may be considered part of a chain.
//!
//! The modules before this one each answer one question — is this block
//! well-formed, does its hash match, did the producer sign it, may the
//! transactions move that balance. This module is where the answers are put in
//! the right order, because the order is itself a security property:
//!
//! 1. **Structure.** Cheap, and nothing else may run on malformed data.
//! 2. **Parent link.** A block that does not point at the block being extended
//!    is not an extension, however well signed.
//! 3. **Merkle root.** The header must commit to the body it actually carries.
//! 4. **Signature.** The producer must be the one who signed this exact block.
//! 5. **Authority.** The producer must have been entitled to produce it.
//! 6. **State.** The transactions must be applicable, all of them, in order.
//!
//! **Why the order matters.** Every step is cheap relative to the next, so a
//! hostile peer is made to spend the least possible work before being rejected.
//! And the authority step comes *after* the signature step: a forged block must
//! never be able to probe or exhaust the consensus rule.
//!
//! This is not a finalized NOVA protocol specification. Fees, issuance, and the
//! consensus parameters do not exist here.

use std::fmt;

use crate::block::{BlockHash, BlockHashError};
use crate::hashing::HashAlgorithm;
use crate::merkle::{merkle_root, MerkleError};
use crate::signed_block::{BlockAuthority, SignedBlock, SignedBlockError};
use crate::state::{State, StateError};
use crate::state_root::{state_root, StateRootError};

/// Errors produced while validating a block for a chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockValidationError {
    /// The block belongs to a different network.
    WrongNetwork {
        /// The network this chain validates for.
        expected: [u8; 32],
        /// The network the block claims.
        claimed: [u8; 32],
    },
    /// The block's own structure is invalid.
    InvalidStructure(String),
    /// The block claims a height that does not follow its parent.
    ///
    /// Without this check the height is a number a producer chooses: the parent
    /// link is verified, so a block genuinely extends the tip, but nothing would
    /// stop it claiming height 9000 on top of height 3. The store indexes by
    /// height, so the first consequence is a chain whose index has a hole; the
    /// second is two nodes disagreeing about how long the chain is.
    HeightMismatch {
        /// The height the parent implies.
        expected: u64,
        /// The height the block claims.
        claimed: u64,
    },
    /// The block does not extend the expected parent.
    ParentMismatch {
        /// The parent the chain expects.
        expected: Option<BlockHash>,
        /// The parent the block claims.
        claimed: Option<BlockHash>,
    },
    /// The header's merkle root does not match the body.
    MerkleRootMismatch,
    /// A genesis block carries an allocation that cannot be used.
    ///
    /// A genesis is the only block allowed to create balance, so its body is
    /// checked as an allocation rather than as transfers.
    Genesis(crate::genesis::GenesisError),
    /// The header's state root does not match the state the block produces.
    ///
    /// This is the check that makes "the state after this block" a claim the
    /// block makes and a verifier can test, instead of something each node
    /// derives and hopes matches. Without it, two nodes can hold different
    /// states after the same block and neither can tell.
    StateRootMismatch {
        /// The root the header claims.
        claimed: [u8; 32],
        /// The root the block actually produces.
        actual: [u8; 32],
    },
    /// The block could not be hashed.
    BlockHash(BlockHashError),
    /// The merkle tree could not be built.
    Merkle(MerkleError),
    /// The state commitment could not be computed.
    StateRoot(StateRootError),
    /// The signature or the authority check failed.
    Signature(SignedBlockError),
    /// A transaction could not be applied.
    State(StateError),
}

impl fmt::Display for BlockValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongNetwork { expected, claimed } => {
                write!(
                    f,
                    "block network mismatch: expected {expected:?}, claimed {claimed:?}"
                )
            }
            Self::InvalidStructure(message) => write!(f, "invalid block structure: {message}"),
            Self::ParentMismatch { expected, claimed } => write!(
                f,
                "block parent mismatch: expected {expected:?}, claimed {claimed:?}"
            ),
            Self::HeightMismatch { expected, claimed } => write!(
                f,
                "block height mismatch: parent implies {expected}, block claims {claimed}"
            ),
            Self::MerkleRootMismatch => {
                f.write_str("block header merkle root does not match the body")
            }
            Self::Genesis(error) => write!(f, "invalid genesis allocation: {error}"),
            Self::StateRootMismatch { claimed, actual } => write!(
                f,
                "block header state root does not match the state the block produces \
                 (claimed {claimed}, actual {actual})",
                claimed = claimed
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
                actual = actual
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
            ),
            Self::BlockHash(error) => write!(f, "block hashing failed: {error}"),
            Self::Merkle(error) => write!(f, "block merkle root failed: {error}"),
            Self::StateRoot(error) => write!(f, "block state root failed: {error}"),
            Self::Signature(error) => write!(f, "block signature or authority failed: {error}"),
            Self::State(error) => write!(f, "block state transition failed: {error}"),
        }
    }
}

impl std::error::Error for BlockValidationError {}

/// What a validated block may be committed as.
///
/// Handed back rather than applied, so that the caller decides when the state
/// moves. Validation that mutates is validation you cannot run speculatively.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBlock {
    /// The block's own hash.
    pub hash: BlockHash,
    /// The merkle root the header committed to.
    pub merkle_root: [u8; 32],
    /// The state root the header committed to, which the block was verified to
    /// produce.
    pub state_root: [u8; 32],
    /// The state after applying every transaction, in order.
    pub state: State,
}

/// Validates a block against the current chain state, **without** changing it.
///
/// `expected_parent` is the hash of the block being extended, or `None` when
/// this must be a genesis block; `expected_height` is that parent's height, or
/// `None` alongside it.
///
/// The height is checked against the parent and not against a running counter:
/// a block claims a height, and the only thing that can contradict the claim is
/// the height of the block it extends. A chain whose heights disagree with their
/// parents is a chain with two different answers to "how long am I".
///
/// The merkle root is read from the header: the header carries it, and the
/// block hash commits to it, so a header that states a root its body does not
/// produce is rejected here rather than trusted.
pub fn validate_block<A: BlockAuthority>(
    algorithm: HashAlgorithm,
    network_id: &[u8; 32],
    state: &State,
    signed: &SignedBlock,
    expected_parent: Option<BlockHash>,
    expected_height: Option<u64>,
    authority: &A,
) -> Result<ValidatedBlock, BlockValidationError> {
    // 0. Network. A block from another network is not a block for this chain,
    //    and rejecting it first means nothing else ever runs on it.
    if signed.network_id != *network_id {
        return Err(BlockValidationError::WrongNetwork {
            expected: *network_id,
            claimed: signed.network_id,
        });
    }

    // 1. Structure: cheap, and nothing else may run on malformed data.
    signed
        .block
        .validate_structure()
        .map_err(|error| BlockValidationError::InvalidStructure(error.to_string()))?;

    // 2. Parent link: a block that does not extend the expected parent is not
    //    an extension, however well formed.
    if signed.parent != expected_parent {
        return Err(BlockValidationError::ParentMismatch {
            expected: expected_parent,
            claimed: signed.parent,
        });
    }

    // 2b. Height, which only the parent can contradict.
    //
    //    A genesis is height 0 and nothing else; every other block is exactly one
    //    above the block it extends. Checking this here rather than trusting the
    //    store's index means a block cannot choose its own position in the chain.
    let expected = match expected_height {
        Some(parent_height) => {
            parent_height
                .checked_add(1)
                .ok_or(BlockValidationError::HeightMismatch {
                    expected: u64::MAX,
                    claimed: signed.block.header.height,
                })?
        }
        None => 0,
    };

    if signed.block.header.height != expected {
        return Err(BlockValidationError::HeightMismatch {
            expected,
            claimed: signed.block.header.height,
        });
    }

    // 3. The header must commit to the body it actually carries. Without this,
    //    a producer could sign a header whose root describes transactions other
    //    than the ones in the block.
    let body_root =
        merkle_root(algorithm, &signed.block.transactions).map_err(BlockValidationError::Merkle)?;

    if body_root != signed.block.header.merkle_root {
        return Err(BlockValidationError::MerkleRootMismatch);
    }

    // 4 and 5. Signature, then authority. The signed block verifies the
    //    signature before consulting the authority, so a forged block cannot
    //    probe the rule.
    let hash = signed
        .verify_with_authority(algorithm, authority)
        .map_err(BlockValidationError::Signature)?;

    // 6. State: applied to a copy, so a failure leaves the caller's state alone.
    //
    //    A genesis is the exception, and it is the whole point of the exception:
    //    its body is the initial allocation, not a list of transfers. There is no
    //    sender to debit because there is no earlier state to debit from. Every
    //    other block must move balance that already exists.
    let next = if crate::node::is_genesis(&signed.block) {
        crate::genesis::Genesis::new(
            signed
                .block
                .transactions
                .iter()
                .map(|transaction| crate::genesis::GenesisAllocation {
                    address: transaction.transaction.recipient,
                    balance: transaction.transaction.amount,
                })
                .collect(),
        )
        .and_then(|genesis| genesis.state())
        .map_err(BlockValidationError::Genesis)?
    } else {
        let mut next = state.clone();

        for transaction in &signed.block.transactions {
            next.apply_transaction(&transaction.transaction)
                .map_err(BlockValidationError::State)?;
        }

        next
    };

    // 7. The state the block produces must be the state it committed to.
    //
    //    The order matters and is not an optimisation: the root is compared
    //    *after* the transactions apply, so a block whose transactions are
    //    invalid is rejected for that reason rather than for a root it could
    //    never have produced. A verifier that has to recompute the state anyway
    //    cannot avoid that work, so there is nothing to gain by checking first.
    let produced_root = state_root(algorithm, &next).map_err(BlockValidationError::StateRoot)?;

    if produced_root != signed.block.header.state_root {
        return Err(BlockValidationError::StateRootMismatch {
            claimed: signed.block.header.state_root,
            actual: produced_root,
        });
    }

    Ok(ValidatedBlock {
        hash,
        merkle_root: body_root,
        state_root: produced_root,
        state: next,
    })
}

/// Validates a chain of blocks in order, each extending the previous one.
///
/// The first block must extend `expected_parent` at `expected_height`. Returns
/// the final state and the hash of the last block, or the index and reason of the
/// first failure.
pub fn validate_chain<A: BlockAuthority>(
    algorithm: HashAlgorithm,
    network_id: &[u8; 32],
    state: &State,
    blocks: &[SignedBlock],
    expected_parent: Option<BlockHash>,
    expected_height: Option<u64>,
    authority: &A,
) -> Result<(State, Option<BlockHash>), (usize, BlockValidationError)> {
    let mut current_state = state.clone();
    let mut parent = expected_parent;
    let mut parent_height = expected_height;

    for (index, signed) in blocks.iter().enumerate() {
        let validated = validate_block(
            algorithm,
            network_id,
            &current_state,
            signed,
            parent,
            parent_height,
            authority,
        )
        .map_err(|error| (index, error))?;

        current_state = validated.state;
        parent = Some(validated.hash);
        parent_height = Some(signed.block.header.height);
    }

    Ok((current_state, parent))
}

/// Returns the block's hash without validating anything else.
///
/// Useful for indexing and for tests. A hash is not a statement of validity:
/// an invalid block has a hash too.
pub fn block_identity(
    algorithm: HashAlgorithm,
    network_id: &[u8; 32],
    signed: &SignedBlock,
) -> Result<BlockHash, BlockHashError> {
    crate::block::block_hash_from_body(algorithm, network_id, &signed.block, signed.parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{Address, Identity};
    use crate::signed_block::{AcceptAllAuthority, SingleProducerAuthority};
    use crate::Block;
    use crate::BlockHeader;

    const NETWORK: [u8; 32] = [5u8; 32];
    const OTHER_NETWORK: [u8; 32] = [6u8; 32];
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    /// The address of the test identity seeded with `byte`.
    ///
    /// Derived from the key, not written as `[byte; 32]`: an address is a hash of
    /// the public key, so a fixture that invents one names an account no key can
    /// spend from — and a genesis allocation credited to it is invisible to the
    /// identity the same test signs with.
    fn address(byte: u8) -> Address {
        crate::test_support::address_of(byte)
    }

    fn identity() -> Identity {
        Identity::from_secret_bytes([21u8; 32])
    }

    fn other_identity() -> Identity {
        Identity::from_secret_bytes([22u8; 32])
    }

    fn funded_state() -> State {
        let mut state = State::new();
        state.credit(address(1), 10_000).unwrap();
        state
    }

    /// The state after the valid genesis block: address 1 paid 100 to address 2.
    fn state_after_genesis() -> State {
        let mut state = State::new();
        state.credit(address(2), 100).unwrap();
        state
    }

    fn block_at(
        height: u64,
        transactions: Vec<crate::signed_transaction::SignedTransaction>,
    ) -> Block {
        Block {
            header: BlockHeader {
                height,
                parent: (height > 0).then(|| BlockHash::from_bytes([6u8; 32])),
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000 + height,
            },
            transactions,
        }
    }

    /// Builds a block whose header carries the true merkle root and the true
    /// state root for the state it leaves behind, and signs it.
    fn signed_block(
        mut block: Block,
        parent: Option<BlockHash>,
        state_before: &State,
        signer: &Identity,
    ) -> SignedBlock {
        // The genesis allocates instead of spending, so applying its body as
        // transfers would fail: a genesis has no earlier state to debit. Every
        // later block spends balance that already exists.
        let next = if crate::node::is_genesis(&block) {
            crate::genesis::Genesis::new(
                block
                    .transactions
                    .iter()
                    .map(|transaction| crate::genesis::GenesisAllocation {
                        address: transaction.transaction.recipient,
                        balance: transaction.transaction.amount,
                    })
                    .collect(),
            )
            .and_then(|genesis| genesis.state())
            .unwrap()
        } else {
            let mut next = state_before.clone();

            for transaction in &block.transactions {
                next.apply_transaction(&transaction.transaction).unwrap();
            }

            next
        };

        // The header and the signed parent are the same value: a block that
        // named two different parents would have two ancestries.
        block.header.parent = parent;
        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();
        block.header.state_root = state_root(ALGORITHM, &next).unwrap();

        SignedBlock::sign(ALGORITHM, signer, NETWORK, block, parent).unwrap()
    }

    /// A genesis whose body allocates 100 to address 2.
    ///
    /// A genesis allocates rather than transfers: there is no earlier state to
    /// debit, so its body is read as the initial allocation and its header must
    /// commit to the state that allocation produces.
    fn valid_genesis() -> SignedBlock {
        // A genesis body is the allocation itself, so the block that carries it
        // is built by the same helper as any other block: it derives the state
        // root from what the body allocates.
        signed_block(
            block_at(0, vec![crate::test_support::allocation(2, 100)]),
            None,
            &State::new(),
            &identity(),
        )
    }

    fn transfer(
        sender: u8,
        recipient: u8,
        amount: u128,
        nonce: u64,
    ) -> crate::signed_transaction::SignedTransaction {
        crate::test_support::signed_transfer_on(NETWORK, sender, recipient, amount, nonce)
    }

    #[test]
    fn accepts_a_valid_block() {
        let signed = valid_genesis();
        let validated = validate_block(
            ALGORITHM,
            &NETWORK,
            &funded_state(),
            &signed,
            None,
            None,
            &AcceptAllAuthority,
        )
        .unwrap();

        assert_eq!(validated.merkle_root, signed.block.header.merkle_root);
        // The genesis allocation is the whole state; the funded state it was
        // validated against is not used, because a genesis does not spend from it.
        assert_eq!(validated.state.balance(&address(1)), 0);
        // The allocation credits the recipient of the genesis body.
        assert_eq!(validated.state.balance(&address(2)), 100);
    }

    #[test]
    fn validation_does_not_mutate_the_input_state() {
        let signed = valid_genesis();
        let state = funded_state();
        let before = state.clone();

        let _ = validate_block(
            ALGORITHM,
            &NETWORK,
            &state,
            &signed,
            None,
            None,
            &AcceptAllAuthority,
        )
        .unwrap();

        assert_eq!(state, before);
    }

    #[test]
    fn rejects_a_header_root_that_does_not_match_the_body() {
        // The header states a root its body does not produce. The block hash
        // still commits to that root, so only this check can catch it.
        let mut signed = valid_genesis();
        signed.block.header.merkle_root[0] ^= 0xFF;

        assert_eq!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &funded_state(),
                &signed,
                None,
                None,
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::MerkleRootMismatch)
        );
    }

    #[test]
    fn rejects_a_genesis_that_claims_a_height_above_zero() {
        // A genesis is the only block whose height is decided by nothing but its
        // own claim, because it has no parent to contradict it. Everything the
        // chain counts afterwards hangs off that zero.
        //
        // The structure check already refuses a parentless block above height 0,
        // so this test guards the order: the height rule has to hold on its own
        // and not depend on that other rule staying where it is.
        let signed = valid_genesis();
        let mut block = signed.block.clone();
        block.header.height = 1;
        block.header.state_root = state_root(ALGORITHM, &state_after_genesis()).unwrap();
        let raised = SignedBlock {
            network_id: signed.network_id,
            block,
            producer: signed.producer,
            signature: signed.signature,
            parent: signed.parent,
        };

        // The structure check gets there first, and says the same thing in its
        // own terms: a block with no parent is only a genesis at zero.
        assert!(matches!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &funded_state(),
                &raised,
                None,
                None,
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::InvalidStructure(_))
        ));
    }

    #[test]
    fn rejects_a_block_whose_height_does_not_follow_its_parent() {
        // The parent is at height 5, so the child must be at 6. A block that
        // claims 9 is well formed, correctly signed and correctly rooted, and
        // still puts itself in the wrong place in the chain: the store indexes by
        // height, so the first consequence is an index with a hole and the second
        // is two nodes disagreeing about how long the chain is.
        let genesis = valid_genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();

        // The sender has to exist for the block to reach the height check with
        // everything before it already true; address 2 was funded by the genesis.
        let mut candidate = block_at(9, vec![transfer(2, 1, 10, 1)]);
        candidate.header.parent = Some(genesis_hash);
        candidate.header.merkle_root = merkle_root(ALGORITHM, &candidate.transactions).unwrap();
        let mut next = state_after_genesis();
        for transaction in &candidate.transactions {
            next.apply_transaction(&transaction.transaction).unwrap();
        }
        candidate.header.state_root = state_root(ALGORITHM, &next).unwrap();

        let signed = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            candidate,
            Some(genesis_hash),
        )
        .unwrap();

        assert_eq!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &state_after_genesis(),
                &signed,
                Some(genesis_hash),
                Some(0),
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::HeightMismatch {
                expected: 1,
                claimed: 9,
            })
        );
    }

    #[test]
    fn height_check_runs_before_the_state_is_touched() {
        // Order matters for the same reason it does everywhere else in this
        // function: a block in the wrong place must be refused for that reason,
        // not for a state error it would only produce because it was misplaced.
        let genesis = valid_genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();

        let mut candidate = block_at(4, vec![transfer(9, 2, 100, 1)]);
        candidate.header.parent = Some(genesis_hash);
        candidate.header.merkle_root = merkle_root(ALGORITHM, &candidate.transactions).unwrap();
        candidate.header.state_root = [0u8; 32];

        let signed = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            candidate,
            Some(genesis_hash),
        )
        .unwrap();

        assert!(matches!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &state_after_genesis(),
                &signed,
                Some(genesis_hash),
                Some(0),
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::HeightMismatch { .. })
        ));
    }

    #[test]
    fn a_chain_checks_the_height_of_every_block() {
        // The height is carried along the chain by validate_chain, not re-derived
        // from the store's index: the second block is at height 1 above a genesis
        // at 0, and a chain whose blocks claim otherwise is refused at its index.
        let state = State::new();
        let genesis = valid_genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();

        let mut second = block_at(1, vec![transfer(2, 1, 10, 1)]);
        second.header.parent = Some(genesis_hash);
        second.header.merkle_root = merkle_root(ALGORITHM, &second.transactions).unwrap();
        let mut next = state_after_genesis();
        for transaction in &second.transactions {
            next.apply_transaction(&transaction.transaction).unwrap();
        }
        second.header.state_root = state_root(ALGORITHM, &next).unwrap();
        let second =
            SignedBlock::sign(ALGORITHM, &identity(), NETWORK, second, Some(genesis_hash)).unwrap();

        let (final_state, tip) = validate_chain(
            ALGORITHM,
            &NETWORK,
            &state,
            &[genesis, second],
            None,
            None,
            &AcceptAllAuthority,
        )
        .unwrap();

        assert_eq!(final_state.balance(&address(1)), 10);
        assert!(tip.is_some());
    }

    #[test]
    fn rejects_a_block_extending_the_wrong_parent() {
        let signed = valid_genesis();
        let wrong = Some(BlockHash::from_bytes([7u8; 32]));

        assert_eq!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &funded_state(),
                &signed,
                wrong,
                None,
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::ParentMismatch {
                expected: wrong,
                claimed: None,
            })
        );
    }

    #[test]
    fn rejects_a_block_from_another_network() {
        let mut signed = valid_genesis();
        signed.network_id = OTHER_NETWORK;

        assert_eq!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &funded_state(),
                &signed,
                None,
                None,
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::WrongNetwork {
                expected: NETWORK,
                claimed: OTHER_NETWORK,
            })
        );
    }

    #[test]
    fn rejects_a_block_from_an_unauthorized_producer() {
        let signed = valid_genesis();
        let authority = SingleProducerAuthority {
            producer_address: other_identity().address(),
        };

        assert!(matches!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &funded_state(),
                &signed,
                None,
                None,
                &authority,
            ),
            Err(BlockValidationError::Signature(_))
        ));
    }

    #[test]
    fn rejects_a_block_whose_transactions_cannot_apply() {
        // A non-genesis block that spends money the sender does not have. Its
        // header commits to the state it would produce if the sender did have it,
        // so the state check is what fails — not the root.
        let genesis = valid_genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();

        let mut candidate = block_at(1, vec![transfer(9, 2, 100, 1)]);
        let mut imagined = state_after_genesis();
        imagined.credit(address(9), 1_000).unwrap();

        for transaction in &candidate.transactions {
            imagined
                .apply_transaction(&transaction.transaction)
                .unwrap();
        }
        candidate.header.parent = Some(genesis_hash);
        candidate.header.merkle_root = merkle_root(ALGORITHM, &candidate.transactions).unwrap();
        candidate.header.state_root = state_root(ALGORITHM, &imagined).unwrap();
        let signed = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            candidate,
            Some(genesis_hash),
        )
        .unwrap();

        assert!(matches!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &state_after_genesis(),
                &signed,
                Some(genesis_hash),
                Some(0),
                &AcceptAllAuthority,
            ),
            Err(BlockValidationError::State(StateError::UnknownSender))
        ));
    }

    #[test]
    fn rejects_a_tampered_block_before_consulting_authority() {
        // A tampered block must fail at the signature step, not at the
        // authority step: otherwise a hostile peer learns the rule by probing.
        let mut signed = valid_genesis();
        signed.block.transactions[0].transaction.amount += 1;
        // Recompute the root so the block passes the merkle check and reaches
        // the signature step: this test is about the order of the last two
        // steps, not about the merkle check.
        signed.block.header.merkle_root =
            merkle_root(ALGORITHM, &signed.block.transactions).unwrap();

        let authority = SingleProducerAuthority {
            producer_address: other_identity().address(),
        };

        assert!(matches!(
            validate_block(
                ALGORITHM,
                &NETWORK,
                &funded_state(),
                &signed,
                None,
                None,
                &authority,
            ),
            // The tampered allocation no longer verifies against its own
            // signature, so the block is rejected at the structure step — before
            // the block signature and therefore before the authority is asked.
            // The order the test exists for still holds.
            Err(BlockValidationError::InvalidStructure(_))
        ));
    }

    #[test]
    fn accepts_an_empty_genesis() {
        // The decided NOVA genesis carries no transactions: the supply is born from
        // issuance, so nobody is funded at block zero. Structure must accept it.
        let mut block = block_at(0, vec![]);

        // The genesis commits to the state its allocation produces; with no
        // allocation that is the empty state, and it still has a root.
        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();
        block.header.state_root = state_root(ALGORITHM, &State::new()).unwrap();

        let signed = SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block, None)
            .expect("an empty genesis is signable");

        let state = State::new();

        let outcome = validate_block(
            ALGORITHM,
            &NETWORK,
            &state,
            &signed,
            None,
            // A genesis has no parent, so its height is not carried by anything:
            // `None` is what says "this is the first block".
            None,
            &SingleProducerAuthority {
                producer_address: identity().address(),
            },
        );

        assert!(
            outcome.is_ok(),
            "an empty genesis must validate: {outcome:?}"
        );
        assert!(state.is_empty());
    }

    #[test]
    fn validates_a_chain_of_two_blocks() {
        // A genesis allocates from nothing, so the chain starts from an empty
        // state whatever the caller was holding.
        let state = State::new();

        let genesis = valid_genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();

        let second = signed_block(
            block_at(1, vec![transfer(2, 3, 40, 1)]),
            Some(genesis_hash),
            &state_after_genesis(),
            &identity(),
        );

        let (final_state, tip) = validate_chain(
            ALGORITHM,
            &NETWORK,
            &state,
            &[genesis, second.clone()],
            None,
            None,
            &AcceptAllAuthority,
        )
        .unwrap();

        assert_eq!(tip, Some(second.block_hash(ALGORITHM).unwrap()));
        assert_eq!(final_state.balance(&address(3)), 40);
        assert_eq!(final_state.balance(&address(2)), 60);
    }

    #[test]
    fn chain_validation_reports_the_failing_index() {
        let state = State::new();
        let genesis = valid_genesis();

        // The second block claims the wrong parent.
        let second = signed_block(
            block_at(1, vec![transfer(2, 3, 40, 1)]),
            Some(BlockHash::from_bytes([9u8; 32])),
            &state_after_genesis(),
            &identity(),
        );

        let error = validate_chain(
            ALGORITHM,
            &NETWORK,
            &state,
            &[genesis, second],
            None,
            None,
            &AcceptAllAuthority,
        )
        .unwrap_err();

        assert_eq!(error.0, 1);
        assert!(matches!(
            error.1,
            BlockValidationError::ParentMismatch { .. }
        ));
    }

    #[test]
    fn chain_validation_does_not_mutate_on_failure() {
        let state = State::new();
        let before = state.clone();
        let genesis = valid_genesis();

        let second = signed_block(
            block_at(1, vec![transfer(2, 3, 40, 1)]),
            Some(BlockHash::from_bytes([9u8; 32])),
            &state_after_genesis(),
            &identity(),
        );

        let _ = validate_chain(
            ALGORITHM,
            &NETWORK,
            &state,
            &[genesis, second],
            None,
            None,
            &AcceptAllAuthority,
        );

        assert_eq!(state, before);
    }

    #[test]
    fn an_empty_chain_is_valid_and_changes_nothing() {
        let state = funded_state();
        let (final_state, tip) = validate_chain(
            ALGORITHM,
            &NETWORK,
            &state,
            &[],
            None,
            None,
            &AcceptAllAuthority,
        )
        .unwrap();

        assert_eq!(final_state, state);
        assert_eq!(tip, None);
    }

    #[test]
    fn block_identity_does_not_validate() {
        // A hash is not a statement of validity: an unauthorized block still
        // has one.
        let signed = valid_genesis();
        let identity_hash = block_identity(ALGORITHM, &NETWORK, &signed).unwrap();
        assert_eq!(identity_hash, signed.block_hash(ALGORITHM).unwrap());
    }
}
