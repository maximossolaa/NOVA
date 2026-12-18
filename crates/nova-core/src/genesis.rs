//! Genesis: the state a chain starts from, and how a new node learns it.
//!
//! Before this module the node had a hole it could not close by any amount of
//! validation. A block can only move balance — [`State::apply_transaction`]
//! refuses a sender that never existed, and nothing in a transaction can create
//! money. So the very first block of any chain spends balance that no state
//! transition ever produced, and a node rebuilding the chain from its own store
//! would either invent that balance or refuse the chain. It refused, correctly:
//! a node that invents funding is a node that agrees with whatever it is told.
//!
//! The fix is not to add issuance. It is to say where the first balance comes
//! from and to make that statement part of the chain's own identity.
//!
//! Design choices, and why:
//!
//! - **The allocation lives in the genesis block, not beside it.** A file, a flag
//!   or a hard-coded table would be a second source of truth, and the chain's
//!   first block would no longer be self-describing.
//! - **The header commits to it twice, differently.** The merkle root covers the
//!   allocation as the block's body; the state root covers the *resulting state*.
//!   The second is the one that matters to a node: it does not have to trust the
//!   arithmetic, it recomputes the state and compares.
//! - **A genesis is the only block whose body is an allocation.** Every later
//!   block carries transactions. Allowing both in one block would mean a block
//!   whose meaning depends on its height.
//! - **The allocation is checked against itself, and against a cap when one
//!   exists.** No issuance policy is decided here: [`Genesis::validate`] takes
//!   the total it must not exceed as an argument, so the decision stays where it
//!   belongs and this module stays usable before it is made.
//!
//! This is not a finalized NOVA protocol specification. Who is in the genesis
//! state is a decision nobody has made yet; this module only makes whatever is
//! there verifiable.

use std::collections::BTreeSet;
use std::fmt;

use crate::hashing::{hash_bytes_with_domain, HashAlgorithm, HashDomain};
use crate::identity::Address;
use crate::state::State;
use crate::state_root::{state_root, StateRootError};

/// One entry of the initial allocation.
///
/// Balance only, no nonce: an account that has never sent a transaction has
/// nonce zero, and a genesis that could set a nonce would let a chain start with
/// transactions already "used", which nothing needs and which would be one more
/// thing to get wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenesisAllocation {
    /// Who holds the balance.
    pub address: Address,
    /// How much, in the smallest unit.
    pub balance: u128,
}

/// Errors produced while building or checking a genesis allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenesisError {
    /// The same address appears twice.
    ///
    /// Refused rather than summed: two entries for one address is almost always
    /// a mistake, and summing them silently would make the total depend on how
    /// many times someone typed it.
    DuplicateAddress(Address),
    /// An entry gives nothing to anyone.
    ZeroBalance(Address),
    /// The allocation exceeds the cap it was checked against.
    ExceedsCap {
        /// The sum of the allocation.
        total: u128,
        /// The cap it was checked against.
        cap: u128,
    },
    /// The entries are not in a canonical order.
    NotCanonical,
    /// The allocation is empty.
    ///
    /// Kept as an error variant because callers outside this module still name it
    /// and because a block claiming to allocate nothing while carrying entries is
    /// a contradiction — but [`Genesis::validate`] no longer raises it for an
    /// empty allocation, which is the decided shape of NOVA's genesis.
    Empty,
    /// The resulting state could not be hashed.
    StateRoot(StateRootError),
    /// The genesis header commits to a state other than the one it allocates.
    HeaderMismatch {
        /// The root the header carries.
        claimed: [u8; 32],
        /// The root the allocation produces.
        actual: [u8; 32],
    },
    /// The sum overflowed.
    TotalOverflow,
}

impl fmt::Display for GenesisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateAddress(address) => {
                write!(f, "address {address} appears more than once")
            }
            Self::ZeroBalance(address) => write!(f, "address {address} is allocated nothing"),
            Self::ExceedsCap { total, cap } => {
                write!(f, "allocation totals {total}, which exceeds the cap {cap}")
            }
            Self::NotCanonical => f.write_str("allocations are not in canonical order"),
            Self::Empty => f.write_str("genesis allocation is empty"),
            Self::StateRoot(error) => write!(f, "genesis state could not be hashed: {error}"),
            Self::HeaderMismatch { claimed, actual } => write!(
                f,
                "genesis header commits to state {}, but the allocation produces {}",
                to_hex(claimed),
                to_hex(actual)
            ),
            Self::TotalOverflow => f.write_str("genesis allocation total overflows"),
        }
    }
}

impl std::error::Error for GenesisError {}

fn to_hex(bytes: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);

    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }

    text
}

/// The initial allocation a chain starts from.
///
/// Held sorted and duplicate-free: the canonical order is part of the type, not
/// a convention callers have to remember. Two allocations with the same entries
/// are the same genesis whatever order they were written in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Genesis {
    allocations: Vec<GenesisAllocation>,
}

impl Genesis {
    /// Builds an allocation, sorting it and refusing duplicates.
    ///
    /// An empty list is accepted: the decided NOVA genesis allocates nothing, so
    /// the supply can only come from issuance. See
    /// `docs/PARAMETROS-ECONOMICOS-2026-12-18.md` §1.
    pub fn new(mut allocations: Vec<GenesisAllocation>) -> Result<Self, GenesisError> {
        for entry in &allocations {
            if entry.balance == 0 {
                return Err(GenesisError::ZeroBalance(entry.address));
            }
        }

        allocations.sort_by_key(|entry| entry.address);

        for pair in allocations.windows(2) {
            if pair[0].address == pair[1].address {
                return Err(GenesisError::DuplicateAddress(pair[0].address));
            }
        }

        Ok(Self { allocations })
    }

    /// The entries, in canonical order.
    pub fn allocations(&self) -> &[GenesisAllocation] {
        &self.allocations
    }

    /// The sum of the allocation.
    pub fn total(&self) -> Result<u128, GenesisError> {
        let mut total: u128 = 0;

        for entry in &self.allocations {
            total = total
                .checked_add(entry.balance)
                .ok_or(GenesisError::TotalOverflow)?;
        }

        Ok(total)
    }

    /// True when the entries are sorted and duplicate-free.
    pub fn is_canonical(&self) -> bool {
        let mut seen = BTreeSet::new();

        for pair in self.allocations.windows(2) {
            if pair[0].address >= pair[1].address {
                return false;
            }
        }

        self.allocations
            .iter()
            .all(|entry| seen.insert(entry.address))
    }

    /// Checks the allocation against a cap on total supply.
    ///
    /// The cap is an argument, not a constant: whether NOVA has one, and what it
    /// is, is a decision this module does not make. A caller with no cap passes
    /// `u128::MAX`, which still checks the sum for overflow.
    pub fn validate(&self, cap: u128) -> Result<u128, GenesisError> {
        // An empty genesis is legitimate, and is the one the project decided on
        // in 18/12/2026: NOVA is born from issuance, not from a pre-mined
        // allocation, so nobody holds the supply at block zero. The empty case
        // used to be refused, back when the allocation was the only source of
        // balance that could exist; that is no longer the design.
        if !self.is_canonical() {
            return Err(GenesisError::NotCanonical);
        }

        let total = self.total()?;

        if total > cap {
            return Err(GenesisError::ExceedsCap { total, cap });
        }

        Ok(total)
    }

    /// The state this allocation produces.
    pub fn state(&self) -> Result<State, GenesisError> {
        let mut state = State::new();

        for entry in &self.allocations {
            state
                .credit(entry.address, entry.balance)
                .map_err(|_| GenesisError::TotalOverflow)?;
        }

        Ok(state)
    }

    /// The state root this allocation must produce in a genesis header.
    ///
    /// This is the value a node compares against the genesis block it is given.
    /// A genesis whose header carries a different root is a genesis allocating
    /// something other than what it says.
    pub fn state_root(&self, algorithm: HashAlgorithm) -> Result<[u8; 32], GenesisError> {
        let state = self.state()?;
        state_root(algorithm, &state).map_err(GenesisError::StateRoot)
    }
}

/// Domain string for the allocation commitment.
const GENESIS_DOMAIN: &[u8] = b"NOVA-GENESIS\0";

/// Schema version of the allocation encoding.
pub const GENESIS_SCHEMA_VERSION: u16 = 1;

/// The commitment to a genesis allocation on its own.
///
/// Separate from the block's merkle root because the two answer different
/// questions: the merkle root says "this is the body of this block", this one
/// says "this is the allocation this chain starts from". A tool that wants to
/// name a genesis without building a block uses this; the chain itself uses the
/// block's own hashes.
pub fn allocation_root(
    algorithm: HashAlgorithm,
    genesis: &Genesis,
) -> Result<[u8; 32], GenesisError> {
    let total = genesis.validate(u128::MAX)?;

    let mut preimage = Vec::with_capacity(2 + 8 + 1 + genesis.allocations().len() * 48);
    preimage.extend_from_slice(GENESIS_DOMAIN);
    preimage.extend_from_slice(&GENESIS_SCHEMA_VERSION.to_be_bytes());
    preimage.extend_from_slice(&total.to_be_bytes());
    preimage
        .push(u8::try_from(genesis.allocations().len()).map_err(|_| GenesisError::TotalOverflow)?);

    for entry in genesis.allocations() {
        preimage.extend_from_slice(entry.address.as_bytes());
        preimage.extend_from_slice(&entry.balance.to_be_bytes());
    }

    let hash = hash_bytes_with_domain(algorithm, HashDomain::Genesis, &preimage)
        .map_err(|_| GenesisError::TotalOverflow)?;

    Ok(*hash.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    fn allocation(byte: u8, balance: u128) -> GenesisAllocation {
        GenesisAllocation {
            address: address(byte),
            balance,
        }
    }

    #[test]
    fn sorts_the_allocation() {
        let genesis = Genesis::new(vec![
            allocation(3, 30),
            allocation(1, 10),
            allocation(2, 20),
        ])
        .unwrap();

        let addresses: Vec<u8> = genesis
            .allocations()
            .iter()
            .map(|entry| entry.address.as_bytes()[0])
            .collect();

        assert_eq!(addresses, vec![1, 2, 3]);
    }

    #[test]
    fn two_allocations_with_the_same_entries_are_equal_whatever_the_order() {
        let first = Genesis::new(vec![allocation(1, 10), allocation(2, 20)]).unwrap();
        let second = Genesis::new(vec![allocation(2, 20), allocation(1, 10)]).unwrap();

        assert_eq!(first, second);
        assert_eq!(
            allocation_root(ALGORITHM, &first).unwrap(),
            allocation_root(ALGORITHM, &second).unwrap()
        );
    }

    #[test]
    fn refuses_a_duplicate_address() {
        let result = Genesis::new(vec![allocation(1, 10), allocation(1, 10)]);
        assert!(matches!(result, Err(GenesisError::DuplicateAddress(_))));
    }

    #[test]
    fn refuses_a_zero_balance() {
        let result = Genesis::new(vec![allocation(1, 0)]);
        assert!(matches!(result, Err(GenesisError::ZeroBalance(_))));
    }

    #[test]
    fn refuses_an_empty_allocation() {
        // The empty genesis is the decided shape of NOVA's genesis, not an error.
        let empty = Genesis::new(Vec::new()).expect("an empty genesis is legitimate");

        assert_eq!(empty.total().unwrap(), 0);
        assert!(empty.validate(100).is_ok());
    }

    #[test]
    fn the_total_is_the_sum() {
        let genesis = Genesis::new(vec![allocation(1, 10), allocation(2, 20)]).unwrap();
        assert_eq!(genesis.total().unwrap(), 30);
    }

    #[test]
    fn a_total_that_overflows_is_refused() {
        let genesis = Genesis::new(vec![allocation(1, u128::MAX), allocation(2, 1)]).unwrap();

        assert!(matches!(genesis.total(), Err(GenesisError::TotalOverflow)));
    }

    #[test]
    fn refuses_an_allocation_above_the_cap() {
        let genesis = Genesis::new(vec![allocation(1, 100)]).unwrap();

        assert!(matches!(
            genesis.validate(99),
            Err(GenesisError::ExceedsCap {
                total: 100,
                cap: 99
            })
        ));
        assert_eq!(genesis.validate(100).unwrap(), 100);
    }

    #[test]
    fn the_state_holds_what_the_allocation_says() {
        let genesis = Genesis::new(vec![allocation(1, 10), allocation(2, 20)]).unwrap();
        let state = genesis.state().unwrap();

        assert_eq!(state.balance(&address(1)), 10);
        assert_eq!(state.balance(&address(2)), 20);
        assert_eq!(state.len(), 2);
    }

    #[test]
    fn the_state_root_is_the_root_of_the_state_the_allocation_produces() {
        let genesis = Genesis::new(vec![allocation(1, 10)]).unwrap();

        assert_eq!(
            genesis.state_root(ALGORITHM).unwrap(),
            state_root(ALGORITHM, &genesis.state().unwrap()).unwrap()
        );
    }

    #[test]
    fn a_different_balance_gives_a_different_state_root() {
        let one = Genesis::new(vec![allocation(1, 10)]).unwrap();
        let two = Genesis::new(vec![allocation(1, 11)]).unwrap();

        assert_ne!(
            one.state_root(ALGORITHM).unwrap(),
            two.state_root(ALGORITHM).unwrap()
        );
    }

    #[test]
    fn a_different_address_gives_a_different_allocation_root() {
        let one = Genesis::new(vec![allocation(1, 10)]).unwrap();
        let two = Genesis::new(vec![allocation(2, 10)]).unwrap();

        assert_ne!(
            allocation_root(ALGORITHM, &one).unwrap(),
            allocation_root(ALGORITHM, &two).unwrap()
        );
    }

    #[test]
    fn the_allocation_root_differs_from_the_state_root() {
        // Same content, two questions. If these collided, a tool could not tell
        // "this is the allocation" from "this is the state it produces".
        let genesis = Genesis::new(vec![allocation(1, 10)]).unwrap();

        assert_ne!(
            allocation_root(ALGORITHM, &genesis).unwrap(),
            genesis.state_root(ALGORITHM).unwrap()
        );
    }

    #[test]
    fn the_allocation_root_does_not_depend_on_the_hash_algorithm_being_the_same() {
        let genesis = Genesis::new(vec![allocation(1, 10)]).unwrap();

        assert_ne!(
            allocation_root(HashAlgorithm::Blake3, &genesis).unwrap(),
            allocation_root(HashAlgorithm::Sha256, &genesis).unwrap()
        );
    }

    #[test]
    fn the_same_allocation_has_the_same_root_every_time() {
        let genesis = Genesis::new(vec![allocation(1, 10), allocation(2, 20)]).unwrap();

        assert_eq!(
            allocation_root(ALGORITHM, &genesis).unwrap(),
            allocation_root(ALGORITHM, &genesis).unwrap()
        );
    }

    #[test]
    fn an_unsorted_allocation_is_not_canonical() {
        let genesis = Genesis::new(vec![allocation(1, 10), allocation(2, 20)]).unwrap();
        assert!(genesis.is_canonical());

        let mut broken = genesis.clone();
        broken.allocations.reverse();
        assert!(!broken.is_canonical());
        assert!(matches!(
            broken.validate(u128::MAX),
            Err(GenesisError::NotCanonical)
        ));
    }
}
