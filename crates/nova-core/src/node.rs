//! Experimental node: the one place where validation, storage and the chain meet.
//!
//! Every piece built so far can be called by anyone with anything. That is a
//! problem: a validator that nobody is obliged to call protects nothing, and a
//! store that accepts whatever it is handed records claims rather than facts.
//! This module is the seam where the obligation lives — a block enters the node
//! through [`Node::accept_block`] and there is no other way in.
//!
//! The invariant it enforces:
//!
//! > A block is in the store if and only if it passed validation against the
//! > state this node would have after the chain up to its parent.
//!
//! Nothing here decides which chain is *right*. That is consensus, stage 7, and
//! it does not exist yet. This node follows the chain it was given: it accepts a
//! block that extends its tip, and refuses one that does not. A node with a
//! `FollowTip` policy and no fork choice is a node that can be handed a bad chain
//! by whoever gets to it first — the honest statement of where the prototype is.
//!
//! This is not a finalized NOVA protocol specification.

use std::fmt;

use crate::block::BlockHash;
use crate::genesis::{Genesis, GenesisError};
use crate::hashing::HashAlgorithm;
use crate::signed_block::{BlockAuthority, SignedBlock};
use crate::state::State;
use crate::store::{BlockStore, StoreError};
use crate::validation::{validate_block, BlockValidationError, ValidatedBlock};

/// What the node does with a block that does not extend its tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForkPolicy {
    /// Refuse anything that is not the direct child of the current tip.
    ///
    /// The safe default for a prototype: with no fork choice, following a second
    /// chain would mean choosing between two tips with no rule, and a node that
    /// chooses by arrival order is a node whose chain depends on its network
    /// timing. Refusing is honest about the absence of consensus.
    Refuse,
}

/// Errors produced when a node is asked to accept a block.
#[derive(Debug)]
pub enum NodeError {
    /// The block was already known.
    ///
    /// Not an error in the network sense — a peer that sends a duplicate is
    /// normal — but the caller needs to be able to tell it apart from an
    /// acceptance, because only an acceptance is news worth propagating.
    AlreadyKnown {
        /// The block's hash.
        hash: BlockHash,
    },
    /// The block does not extend the current tip.
    NotTheTip {
        /// The tip the node holds.
        tip: Option<BlockHash>,
        /// The parent the block claims.
        claimed: Option<BlockHash>,
    },
    /// The block failed validation.
    Invalid(BlockValidationError),
    /// The store failed.
    Store(StoreError),
    /// The chain on disk is inconsistent with itself.
    CorruptChain {
        /// What is wrong.
        reason: String,
    },
    /// The genesis block was refused, so there is no chain to start.
    Genesis(GenesisError),
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyKnown { hash } => write!(f, "block {hash} is already known"),
            Self::Genesis(error) => write!(f, "genesis refused: {error}"),
            Self::NotTheTip { tip, claimed } => write!(
                f,
                "block claims parent {claimed:?}, but the tip is {tip:?}",
                claimed = claimed.map(|hash| hash.to_hex()),
                tip = tip.map(|hash| hash.to_hex())
            ),
            Self::Invalid(error) => write!(f, "invalid block: {error}"),
            Self::Store(error) => write!(f, "store error: {error}"),
            Self::CorruptChain { reason } => write!(f, "stored chain is inconsistent: {reason}"),
        }
    }
}

impl std::error::Error for NodeError {}

impl From<StoreError> for NodeError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<crate::signed_block::SignedBlockError> for NodeError {
    fn from(error: crate::signed_block::SignedBlockError) -> Self {
        Self::Invalid(BlockValidationError::Signature(error))
    }
}

impl From<BlockValidationError> for NodeError {
    fn from(error: BlockValidationError) -> Self {
        Self::Invalid(error)
    }
}

/// What happened to a block that was offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accepted {
    /// The block extended the chain and was stored.
    Extended {
        /// The new tip.
        tip: BlockHash,
    },
    /// The block was a genesis and became the chain.
    Started {
        /// The genesis hash.
        genesis: BlockHash,
    },
}

/// A node: a chain, the state at its tip, and the store behind both.
///
/// The chain and state are held in memory and rebuilt from the store on
/// construction. Rebuilding rather than trusting a cached snapshot is slower and
/// is the reason a corrupt store is caught at startup instead of halfway through
/// a request.
pub struct Node<S: BlockStoreLike, A: BlockAuthority> {
    store: S,
    authority: A,
    algorithm: HashAlgorithm,
    network_id: [u8; 32],
    fork_policy: ForkPolicy,
    /// The cap a genesis allocation is checked against.
    ///
    /// `u128::MAX` until a supply decision is made: no cap is invented here, and
    /// the sum is still checked for overflow.
    genesis_cap: u128,
    tip: Option<BlockHash>,
    /// The height of the tip block, or `None` before a genesis.
    ///
    /// Kept beside the tip rather than derived from `chain`, because `chain` is a
    /// convenience index while this is what `validate_block` needs: a block is
    /// accepted or refused on the height of the block it extends, and that height
    /// has to be the one this node actually holds.
    tip_height: Option<u64>,
    /// Hash and height of every block in the chain, in order.
    chain: Vec<(BlockHash, u64)>,
    state: State,
}

/// The storage operations a node needs.
///
/// A trait rather than the concrete [`BlockStore`] so that a node can be tested
/// against a store that fails on purpose — the crash paths are the ones worth
/// testing, and they are the ones a real filesystem will not produce on request.
pub trait BlockStoreLike {
    /// Stores a block under its hash and records it at its height.
    fn append(&self, hash: BlockHash, signed: &SignedBlock, height: u64) -> Result<(), StoreError>;

    /// True when the block is already stored.
    fn contains(&self, hash: &BlockHash) -> bool;

    /// Reads a block by hash.
    fn get(&self, hash: &BlockHash) -> Result<Option<SignedBlock>, StoreError>;

    /// Returns the hash at a height.
    fn hash_at_height(&self, height: u64) -> Result<Option<BlockHash>, StoreError>;

    /// Records the genesis hash.
    fn set_genesis(&self, hash: BlockHash) -> Result<(), StoreError>;

    /// Number of stored blocks that no height names, or `None` when the store
    /// cannot tell.
    ///
    /// A block can reach the disk without its index entry: the store writes the
    /// block durably first, precisely so a crash leaves an orphan rather than a
    /// dangling index. On a rebuild that orphan is invisible to the walk — it is
    /// a block the node holds and the chain does not reach. Stores that can count
    /// their blocks report it; a store that cannot says so instead of guessing.
    fn unindexed_blocks(&self, indexed: usize) -> Result<Option<usize>, StoreError>;
}

impl BlockStoreLike for BlockStore {
    fn append(&self, hash: BlockHash, signed: &SignedBlock, height: u64) -> Result<(), StoreError> {
        BlockStore::append(self, hash, signed, height)
    }

    fn contains(&self, hash: &BlockHash) -> bool {
        BlockStore::contains(self, hash)
    }

    fn get(&self, hash: &BlockHash) -> Result<Option<SignedBlock>, StoreError> {
        BlockStore::get(self, hash)
    }

    fn hash_at_height(&self, height: u64) -> Result<Option<BlockHash>, StoreError> {
        BlockStore::hash_at_height(self, height)
    }

    fn set_genesis(&self, hash: BlockHash) -> Result<(), StoreError> {
        BlockStore::set_genesis(self, hash)
    }

    fn unindexed_blocks(&self, indexed: usize) -> Result<Option<usize>, StoreError> {
        let stored = BlockStore::block_count(self)?;

        Ok(stored.checked_sub(indexed))
    }
}

impl<S: BlockStoreLike, A: BlockAuthority> Node<S, A> {
    /// Builds a node over an empty store.
    pub fn new(store: S, authority: A, algorithm: HashAlgorithm, network_id: [u8; 32]) -> Self {
        Self {
            store,
            authority,
            algorithm,
            network_id,
            fork_policy: ForkPolicy::Refuse,
            genesis_cap: u128::MAX,
            tip: None,
            tip_height: None,
            chain: Vec::new(),
            state: State::new(),
        }
    }

    /// Sets the cap genesis allocations are checked against.
    ///
    /// Set before any block is accepted. Whether NOVA has a supply cap, and what
    /// it is, is not decided by this module; a node that has been given one
    /// enforces it.
    pub fn with_genesis_cap(mut self, cap: u128) -> Self {
        self.genesis_cap = cap;
        self
    }

    /// The cap genesis allocations are checked against.
    pub fn genesis_cap(&self) -> u128 {
        self.genesis_cap
    }

    /// The hash algorithm this node uses.
    pub fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }

    /// The store behind this node.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// The store behind this node, mutably.
    ///
    /// Exposed for tests that need a store that fails on purpose. A caller using
    /// this to write blocks directly would bypass every check this module exists
    /// for, so it is not the way to add a block: [`Self::accept_block`] is.
    pub fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    /// The current tip.
    pub fn tip(&self) -> Option<BlockHash> {
        self.tip
    }

    /// The state at the tip.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Number of blocks in the chain.
    pub fn height(&self) -> u64 {
        self.chain.len() as u64
    }

    /// The hash at a height, if the chain reaches that far.
    pub fn hash_at(&self, height: u64) -> Option<BlockHash> {
        self.chain
            .get(usize::try_from(height).ok()?)
            .map(|(hash, _)| *hash)
    }

    /// Offers a block to the node.
    ///
    /// The order is: already known, extends the tip, valid, then stored. Known is
    /// checked first because it is a directory lookup and duplicate blocks are the
    /// most common thing a peer sends; the tip check comes before validation
    /// because a block that does not extend the tip cannot be added whatever its
    /// contents, and validating it would spend the expensive work on a block that
    /// is going to be refused anyway.
    /// The address this node's authority names as producer.
    ///
    /// Reported so an operator can see what the node will accept, and so a second
    /// node can be pointed at the same producer. It is not a permission the node
    /// grants itself: the authority is what decides.
    pub fn authority(&self) -> &A {
        &self.authority
    }

    /// Validates a block against this node's chain state, changing nothing.
    ///
    /// The same checks `accept_block` runs, minus the store: a block that passes
    /// here is one this node would take, unless the store fails on it. Separate
    /// from `accept_block` because a node that answers "would I accept this" has
    /// to answer it without writing.
    pub fn preview(&self, signed: &SignedBlock) -> Result<ValidatedBlock, BlockValidationError> {
        validate_block(
            self.algorithm,
            &self.network_id,
            &self.state,
            signed,
            self.tip,
            self.tip_height,
            &self.authority,
        )
    }

    pub fn accept_block(&mut self, signed: SignedBlock) -> Result<Accepted, NodeError> {
        let hash = signed.block_hash(self.algorithm)?;

        if self.store.contains(&hash) {
            return Err(NodeError::AlreadyKnown { hash });
        }

        let parent = signed.block.header.parent;

        // A genesis is the one block whose body is an allocation rather than a
        // list of transfers, so it is checked as one. Doing this before the tip
        // check and before validation means a genesis that allocates something
        // other than what its header says never reaches the store.
        if is_genesis(&signed.block) {
            check_genesis(&signed, self.algorithm, self.genesis_cap).map_err(NodeError::Genesis)?;
        }

        if self.fork_policy == ForkPolicy::Refuse && parent != self.tip {
            return Err(NodeError::NotTheTip {
                tip: self.tip,
                claimed: parent,
            });
        }

        // Validate against the state at the tip. On a genesis this is the empty
        // state, which is what a genesis has to be valid against.
        let validated = validate_block(
            self.algorithm,
            &self.network_id,
            &self.state,
            &signed,
            self.tip,
            self.tip_height,
            &self.authority,
        )?;

        let height = signed.block.header.height;

        self.store.append(hash, &signed, height)?;

        if parent.is_none() {
            self.store.set_genesis(hash)?;
        }

        self.tip = Some(hash);
        self.tip_height = Some(height);
        self.chain.push((hash, height));
        self.state = validated.state;

        Ok(if parent.is_none() {
            Accepted::Started { genesis: hash }
        } else {
            Accepted::Extended { tip: hash }
        })
    }

    /// Rebuilds the chain and state from the store.
    ///
    /// Walks the index from height zero while the hashes are present and
    /// contiguous. A gap stops the rebuild: a chain with a hole is not a shorter
    /// chain, it is a broken one, and pretending otherwise would let the node
    /// accept a block on top of a state it cannot justify.
    pub fn load(
        store: S,
        authority: A,
        algorithm: HashAlgorithm,
        network_id: [u8; 32],
    ) -> Result<Self, NodeError> {
        let mut node = Self::new(store, authority, algorithm, network_id);

        let mut height = 0u64;
        let mut state = State::new();
        let mut parent: Option<BlockHash> = None;
        let mut parent_height: Option<u64> = None;
        let mut stored_blocks = 0usize;

        while let Some(hash) = node.store.hash_at_height(height)? {
            stored_blocks += 1;

            let Some(signed) = node.store.get(&hash)? else {
                return Err(NodeError::CorruptChain {
                    reason: format!("index at height {height} names {hash}, which is not stored"),
                });
            };

            if signed.block.header.height != height {
                return Err(NodeError::CorruptChain {
                    reason: format!(
                        "block {hash} is stored at height {height} but claims height {}",
                        signed.block.header.height
                    ),
                });
            }

            if signed.block.header.parent != parent {
                return Err(NodeError::CorruptChain {
                    reason: format!("block {hash} does not link to its parent at height {height}"),
                });
            }

            // The genesis is where the initial balance comes from. Checking its
            // allocation here is what lets the rebuild start from a funded state
            // instead of inventing one: the state is derived from the block, and
            // the block's own state root is then compared against it by
            // `validate_block` like any other.
            if parent.is_none() {
                check_genesis(&signed, algorithm, node.genesis_cap).map_err(|error| {
                    NodeError::CorruptChain {
                        reason: format!("stored genesis {hash} is not a valid genesis: {error}"),
                    }
                })?;

                state =
                    genesis_state(&signed, algorithm).map_err(|error| NodeError::CorruptChain {
                        reason: format!("stored genesis {hash} cannot be rebuilt: {error}"),
                    })?;
            }

            let validated = validate_block(
                algorithm,
                &network_id,
                &state,
                &signed,
                parent,
                parent_height,
                &node.authority,
            )
            .map_err(|error| NodeError::CorruptChain {
                reason: format!("stored block {hash} does not validate: {error}"),
            })?;

            state = validated.state;
            parent = Some(hash);
            parent_height = Some(height);
            node.chain.push((hash, height));

            height += 1;
        }

        // A hole in the middle is caught by the loop, which stops at the first
        // missing height. A block the index never names is the other half of the
        // same problem and the loop cannot see it: it is a block the store holds
        // and the chain does not reach, so it is reported rather than ignored.
        if let Some(orphans) = node.store.unindexed_blocks(stored_blocks)? {
            if orphans != 0 {
                return Err(NodeError::CorruptChain {
                    reason: format!("{orphans} stored blocks are not named by any height"),
                });
            }
        }

        node.tip = parent;
        node.state = state;

        Ok(node)
    }
}

/// Reads the allocation a genesis block carries.
///
/// The body of a genesis is its allocation, one entry per "transaction" the
/// block carries: the block format already has a list, a merkle root over it and
/// a wire encoding for it, and giving the first block a second shape would mean
/// a block whose meaning depends on its height.
///
/// This is a reading, not a decision. Who is allocated what is nobody's answer
/// yet; this only says that whatever a genesis carries is the thing the chain
/// starts from, and that it must match the state root in the genesis header.
/// True when the block is the genesis.
///
/// The single place that answers it. The rule used to be written in three
/// modules with two different tests — `height == 0` here, `parent.is_none()` in
/// `validation.rs` — and two spellings of one rule are two rules that will
/// disagree the first time someone adds a way to build a block.
pub fn is_genesis(block: &crate::Block) -> bool {
    block.header.parent.is_none()
}

fn genesis_allocation(signed: &SignedBlock) -> Result<Genesis, GenesisError> {
    let allocations = signed
        .block
        .transactions
        .iter()
        .map(|transaction| crate::genesis::GenesisAllocation {
            address: transaction.transaction.recipient,
            balance: transaction.transaction.amount,
        })
        .collect();

    Genesis::new(allocations)
}

/// The state a genesis block allocates.
fn genesis_state(signed: &SignedBlock, algorithm: HashAlgorithm) -> Result<State, GenesisError> {
    let genesis = genesis_allocation(signed)?;
    let state = genesis.state()?;

    // The header must commit to the state the allocation produces. Without this
    // a genesis could allocate one thing and sign another.
    let expected = genesis.state_root(algorithm)?;

    if expected != signed.block.header.state_root {
        return Err(GenesisError::HeaderMismatch {
            claimed: signed.block.header.state_root,
            actual: expected,
        });
    }

    Ok(state)
}

/// Checks that a genesis block carries a usable allocation within the cap.
fn check_genesis(
    signed: &SignedBlock,
    algorithm: HashAlgorithm,
    cap: u128,
) -> Result<(), GenesisError> {
    let genesis = genesis_allocation(signed)?;
    genesis.validate(cap)?;
    genesis_state(signed, algorithm)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{Address, Identity};
    use crate::merkle::merkle_root;
    use crate::signed_block::SingleProducerAuthority;
    use crate::state::State;
    use crate::state_root::state_root;
    use crate::store::StoreError;
    use crate::{Block, BlockHeader};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const NETWORK: [u8; 32] = crate::test_support::TEST_NETWORK;
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn identity() -> Identity {
        Identity::from_secret_bytes([51u8; 32])
    }

    /// The address of the test identity seeded with `byte`.
    ///
    /// Derived from the key, not written as `[byte; 32]`: an address is a hash of
    /// the public key, so a fixture that invents one produces a funded account
    /// that no key can spend from — which is exactly what a genesis allocation
    /// must not look like once transactions are signed.
    fn address(byte: u8) -> Address {
        crate::test_support::address_of(byte)
    }

    fn block(
        height: u64,
        parent: Option<BlockHash>,
        transactions: Vec<crate::signed_transaction::SignedTransaction>,
    ) -> Block {
        let mut block = Block {
            header: BlockHeader {
                height,
                parent,
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000 + height,
            },
            transactions,
        };
        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();
        block.header.state_root = state_root(ALGORITHM, &State::new()).unwrap();
        block
    }

    /// The state a test chain starts from: one account, credited from outside.
    ///
    /// The funding is a genesis allocation, carried in the genesis block itself
    /// — not a helper a node is handed. That is the difference the genesis module
    /// makes: a node can rebuild this chain from its store alone.
    fn genesis_state() -> State {
        let mut state = State::new();
        state.credit(address(1), 1_000_000).unwrap();
        state
    }

    /// A block whose header commits to the state it actually produces.
    ///
    /// Builds the header from the state the block leaves behind, rather than
    /// from a guess: the state root is the thing being tested, so a fixture that
    /// hard-codes it would test nothing.
    fn block_after(
        height: u64,
        parent: Option<BlockHash>,
        state_before: &State,
        transactions: Vec<crate::signed_transaction::SignedTransaction>,
    ) -> Block {
        let mut next = state_before.clone();

        for transaction in &transactions {
            next.apply_transaction(&transaction.transaction).unwrap();
        }

        let mut candidate = block(height, parent, transactions);
        candidate.header.state_root = state_root(ALGORITHM, &next).unwrap();

        candidate
    }

    /// A genesis whose body allocates one account and whose header commits to
    /// the state that allocation produces.
    fn genesis() -> SignedBlock {
        let mut candidate = block(
            0,
            None,
            // The allocation, written as the block's body: recipient is who gets
            // it, amount is how much. The sender field is not read on a genesis.
            vec![crate::test_support::allocation(1, 1_000_000)],
        );

        candidate.header.state_root = state_root(ALGORITHM, &genesis_state()).unwrap();

        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, candidate, None).unwrap()
    }

    /// A node with no chain yet. It starts empty; the genesis brings the funding.
    fn empty_node() -> Node<MemoryStore, SingleProducerAuthority> {
        Node::new(MemoryStore::new(), authority(), ALGORITHM, NETWORK)
    }

    fn child(
        parent: BlockHash,
        height: u64,
        transactions: Vec<crate::signed_transaction::SignedTransaction>,
    ) -> SignedBlock {
        SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            block(height, Some(parent), transactions),
            Some(parent),
        )
        .unwrap()
    }

    /// A child of `parent` that commits to the state it produces, starting from
    /// the state `state_before`.
    fn child_after(
        parent: BlockHash,
        height: u64,
        state_before: &State,
        transactions: Vec<crate::signed_transaction::SignedTransaction>,
    ) -> SignedBlock {
        SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            block_after(height, Some(parent), state_before, transactions),
            Some(parent),
        )
        .unwrap()
    }

    fn authority() -> SingleProducerAuthority {
        SingleProducerAuthority {
            producer_address: identity().address(),
        }
    }

    /// An in-memory store that can be told to fail.
    #[derive(Default)]
    struct MemoryStore {
        blocks: RefCell<HashMap<BlockHash, SignedBlock>>,
        heights: RefCell<HashMap<u64, BlockHash>>,
        genesis: RefCell<Option<BlockHash>>,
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

        fn set_genesis(&self, hash: BlockHash) -> Result<(), StoreError> {
            *self.genesis.borrow_mut() = Some(hash);
            Ok(())
        }

        fn unindexed_blocks(&self, indexed: usize) -> Result<Option<usize>, StoreError> {
            Ok(self.blocks.borrow().len().checked_sub(indexed))
        }
    }

    fn node() -> Node<MemoryStore, SingleProducerAuthority> {
        Node::new(MemoryStore::new(), authority(), ALGORITHM, NETWORK)
    }

    #[test]
    fn a_fresh_node_has_no_tip() {
        let node = node();
        assert_eq!(node.tip(), None);
        assert_eq!(node.height(), 0);
    }

    #[test]
    fn accepts_a_genesis() {
        let mut node = empty_node();
        let genesis = genesis();
        let hash = genesis.block_hash(ALGORITHM).unwrap();

        assert_eq!(
            node.accept_block(genesis).unwrap(),
            Accepted::Started { genesis: hash }
        );
        assert_eq!(node.tip(), Some(hash));
        assert_eq!(node.height(), 1);
        // The balance came from the genesis block itself, not from the node.
        assert_eq!(node.state().balance(&address(1)), 1_000_000);
        assert_eq!(node.state().len(), 1);
    }

    #[test]
    fn refuses_a_duplicate_before_doing_any_work() {
        let mut node = empty_node();
        let genesis = genesis();
        let hash = genesis.block_hash(ALGORITHM).unwrap();

        node.accept_block(genesis.clone()).unwrap();

        assert!(matches!(
            node.accept_block(genesis),
            Err(NodeError::AlreadyKnown { hash: reported }) if reported == hash
        ));
    }

    #[test]
    fn accepts_a_child_of_the_tip() {
        let mut node = empty_node();
        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.accept_block(genesis).unwrap();

        let second = child_after(
            genesis_hash,
            1,
            node.state(),
            vec![crate::test_support::signed_transfer_on(
                NETWORK, 1, 3, 400, 1,
            )],
        );
        let second_hash = second.block_hash(ALGORITHM).unwrap();

        assert_eq!(
            node.accept_block(second).unwrap(),
            Accepted::Extended { tip: second_hash }
        );
        assert_eq!(node.height(), 2);
        assert_eq!(node.state().balance(&address(3)), 400);
    }

    #[test]
    fn refuses_a_block_that_does_not_extend_the_tip() {
        let mut node = empty_node();
        let first = genesis();
        let genesis_hash = first.block_hash(ALGORITHM).unwrap();
        node.accept_block(first).unwrap();

        // A different genesis at height zero: the tip check refuses it before
        // validation, and `AlreadyKnown` cannot be what refuses it because the
        // hash is not the one already stored.
        let other = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            {
                let mut candidate = block(0, None, vec![crate::test_support::allocation(4, 7)]);
                let mut state = State::new();
                state.credit(address(4), 7).unwrap();
                candidate.header.state_root = state_root(ALGORITHM, &state).unwrap();
                candidate
            },
            None,
        )
        .unwrap();
        assert_ne!(other.block_hash(ALGORITHM).unwrap(), genesis_hash);

        assert!(matches!(
            node.accept_block(other),
            Err(NodeError::NotTheTip {
                tip: Some(_),
                claimed: None
            })
        ));
        assert_eq!(node.tip(), Some(genesis_hash));
    }

    #[test]
    fn refuses_an_invalid_block_and_keeps_the_tip() {
        let mut node = empty_node();
        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.accept_block(genesis).unwrap();

        // The header commits to a state this block does not produce: the state
        // root is the root of the state *before* it, not after.
        let mut bad = child(
            genesis_hash,
            1,
            vec![crate::test_support::signed_transfer_on(
                NETWORK, 1, 3, 400, 1,
            )],
        );
        bad.block.header.state_root = state_root(ALGORITHM, node.state()).unwrap();
        bad = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            bad.block,
            Some(genesis_hash),
        )
        .unwrap();

        assert!(matches!(
            node.accept_block(bad),
            Err(NodeError::Invalid(
                BlockValidationError::StateRootMismatch { .. }
            ))
        ));
        assert_eq!(node.tip(), Some(genesis_hash));
        assert_eq!(node.height(), 1);
    }

    #[test]
    fn a_store_failure_does_not_advance_the_chain() {
        // The ordering that matters: if the write fails, nothing may claim the
        // block is part of the chain.
        let store = MemoryStore::new();
        store.fail_next_append();

        let mut node = Node::new(store, authority(), ALGORITHM, NETWORK);
        node.state.credit(address(1), 1_000_000).unwrap();
        let genesis = genesis();

        assert!(matches!(
            node.accept_block(genesis),
            Err(NodeError::Store(_))
        ));
        assert_eq!(node.tip(), None);
        assert_eq!(node.height(), 0);
        assert_eq!(node.state().balance(&address(2)), 0);
    }

    #[test]
    fn rebuilds_the_chain_from_the_store() {
        let mut node = empty_node();

        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.accept_block(genesis).unwrap();

        let second = child_after(
            genesis_hash,
            1,
            node.state(),
            vec![crate::test_support::signed_transfer_on(
                NETWORK, 1, 3, 400, 1,
            )],
        );
        let second_hash = second.block_hash(ALGORITHM).unwrap();
        node.accept_block(second).unwrap();

        // Drop the node and rebuild it over the same store.
        //
        // The rebuild replays from an empty state, and the genesis is what puts
        // the initial balance there: the allocation is in the genesis block, its
        // header commits to the state it produces, and the rebuild checks that
        // commitment like any other. A node that could not do this would either
        // have to be handed the funding or invent it.
        let store = std::mem::take(&mut node.store);

        let rebuilt = Node::load(store, authority(), ALGORITHM, NETWORK).unwrap();

        assert_eq!(rebuilt.tip(), Some(second_hash));
        assert_eq!(rebuilt.height(), 2);
        assert_eq!(rebuilt.state().balance(&address(1)), 1_000_000 - 400);
        assert_eq!(rebuilt.state().balance(&address(3)), 400);
        assert_eq!(rebuilt.state(), node.state());
    }

    #[test]
    fn rebuilding_detects_a_gap_in_the_chain() {
        let mut node = empty_node();

        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.accept_block(genesis).unwrap();

        // A block at height 2 with nothing at height 1.
        let orphan = child_after(
            genesis_hash,
            2,
            node.state(),
            vec![crate::test_support::signed_transfer_on(NETWORK, 1, 3, 1, 1)],
        );
        let orphan_hash = orphan.block_hash(ALGORITHM).unwrap();
        // Only the block is written, not the index entry at height 2: the node
        // would refuse a block that does not extend its tip, and the point here
        // is a store that already contains a block nothing links to.
        node.store
            .blocks
            .borrow_mut()
            .insert(orphan_hash, orphan.clone());
        assert!(node.store.contains(&orphan_hash));
        assert_eq!(node.store.hash_at_height(2).unwrap(), None);
        assert_eq!(node.store.hash_at_height(1).unwrap(), None);

        let store = std::mem::take(&mut node.store);

        // The rebuild refuses rather than inventing a chain. It stops at the
        // gap: height 1 is missing, so there is nothing to walk from the genesis
        // to height 2, and a chain with a hole is not a shorter chain.
        assert!(matches!(
            Node::load(store, authority(), ALGORITHM, NETWORK),
            Err(NodeError::CorruptChain { .. })
        ));
    }

    #[test]
    fn refuses_a_genesis_that_allocates_more_than_the_cap() {
        let mut node = empty_node().with_genesis_cap(999_999);

        assert!(matches!(
            node.accept_block(genesis()),
            Err(NodeError::Genesis(GenesisError::ExceedsCap { .. }))
        ));
        assert_eq!(node.tip(), None);
    }

    #[test]
    fn refuses_a_genesis_whose_header_commits_to_another_state() {
        let mut node = empty_node();

        // The header says the state is empty; the body allocates a million.
        let mut candidate = block(0, None, vec![crate::test_support::allocation(1, 1_000_000)]);
        candidate.header.state_root = state_root(ALGORITHM, &State::new()).unwrap();
        let lying = SignedBlock::sign(ALGORITHM, &identity(), NETWORK, candidate, None).unwrap();

        assert!(matches!(
            node.accept_block(lying),
            Err(NodeError::Genesis(GenesisError::HeaderMismatch { .. }))
        ));
        assert_eq!(node.tip(), None);
        assert!(node.state().is_empty());
    }

    #[test]
    fn accepts_a_genesis_that_allocates_nothing() {
        // The decided shape of NOVA's genesis: no allocation, because the supply
        // comes from issuance. See `docs/PARAMETROS-ECONOMICOS-2026-12-18.md` §1.
        let empty = Block {
            header: BlockHeader {
                height: 0,
                parent: None,
                merkle_root: [0u8; 32],
                // The empty state still has a root, and the genesis commits to it.
                state_root: crate::state_root::state_root(ALGORITHM, &crate::state::State::new())
                    .unwrap(),
                timestamp_unix_seconds: 1_700_000_000,
            },
            transactions: Vec::new(),
        };

        let signed = SignedBlock::sign(ALGORITHM, &identity(), NETWORK, empty, None)
            .expect("an empty genesis is signable");

        let mut node = empty_node();

        node.accept_block(signed)
            .expect("an empty genesis is accepted");

        assert!(node.state().is_empty());
        assert!(node.tip().is_some());
    }

    #[test]
    fn a_genesis_allocation_survives_a_rebuild_without_being_told() {
        // The whole point of the module: the node that rebuilds is handed a
        // store and nothing else. The funding is in the chain, not in a caller.
        let mut node = empty_node();
        node.accept_block(genesis()).unwrap();

        let store = std::mem::take(&mut node.store);
        let rebuilt = Node::load(store, authority(), ALGORITHM, NETWORK).unwrap();

        assert_eq!(rebuilt.state(), node.state());
        assert_eq!(rebuilt.state().balance(&address(1)), 1_000_000);
        assert_eq!(rebuilt.genesis_cap(), u128::MAX);
    }

    #[test]
    fn rebuilding_detects_a_block_that_does_not_validate() {
        // The store holds a block that is well-formed bytes but invalid against
        // the state before it. A node that trusted the store would run on it.
        let mut node = empty_node();

        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.accept_block(genesis).unwrap();

        // A block whose header commits to a state it does not produce.
        let mut bad = child(
            genesis_hash,
            1,
            vec![crate::test_support::signed_transfer_on(NETWORK, 1, 3, 1, 1)],
        );
        bad.block.header.state_root = state_root(ALGORITHM, node.state()).unwrap();
        bad = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            bad.block,
            Some(genesis_hash),
        )
        .unwrap();
        let bad_hash = bad.block_hash(ALGORITHM).unwrap();
        node.store.append(bad_hash, &bad, 1).unwrap();

        let store = std::mem::take(&mut node.store);

        assert!(matches!(
            Node::load(store, authority(), ALGORITHM, NETWORK),
            Err(NodeError::CorruptChain { .. })
        ));
    }

    #[test]
    fn rebuilding_detects_a_height_that_disagrees_with_the_index() {
        let mut node = empty_node();

        let genesis = genesis();
        node.accept_block(genesis.clone()).unwrap();

        // Store the genesis block again, but under height 1.
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.store.append(genesis_hash, &genesis, 1).unwrap();

        let store = std::mem::take(&mut node.store);

        assert!(matches!(
            Node::load(store, authority(), ALGORITHM, NETWORK),
            Err(NodeError::CorruptChain { .. })
        ));
    }

    #[test]
    fn a_node_built_over_the_real_store_round_trips() {
        // The trait must not hide a difference from the real implementation.
        let path = std::env::temp_dir().join("nova-node-real-store-test");
        let _ = std::fs::remove_dir_all(&path);

        let store = BlockStore::open(&path).unwrap();
        let mut node = Node::new(store, authority(), ALGORITHM, NETWORK);

        let genesis = genesis();
        let genesis_hash = genesis.block_hash(ALGORITHM).unwrap();
        node.accept_block(genesis).unwrap();

        // The block survives the round trip, and so does the state it allocated:
        // a node opened over this store rebuilds the same balance without being
        // told what it was.
        let store = BlockStore::open(&path).unwrap();

        assert!(store.get(&genesis_hash).unwrap().is_some());

        let rebuilt = Node::load(store, authority(), ALGORITHM, NETWORK).unwrap();

        assert_eq!(rebuilt.tip(), Some(genesis_hash));
        assert_eq!(rebuilt.height(), 1);
        assert_eq!(rebuilt.state().balance(&address(1)), 1_000_000);

        let _ = std::fs::remove_dir_all(&path);
    }
}
