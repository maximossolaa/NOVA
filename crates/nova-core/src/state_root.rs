//! Experimental commitment to the account state.
//!
//! A block commits to two things: the transactions it carries (the merkle root)
//! and the state those transactions leave behind (the state root). Without the
//! second, a node can verify every block and still not be able to tell whether
//! two nodes agree on the result — and a node rebuilding from disk cannot check
//! that the state it rebuilt is the state that was signed.
//!
//! **This is a commitment, not a proof.** It is a single hash over the whole
//! state. That makes it enough to compare two nodes and to bind the state into
//! the header; it is **not** enough to prove a single account's balance without
//! the whole state. A light client needs a proof, which needs a tree (a sparse
//! Merkle trie, as Ethereum uses). That is a later and larger change, and the
//! shape of this function is chosen so that replacing the hash with a root does
//! not change the callers.
//!
//! Encoding, all integers big-endian, accounts in address order:
//!
//! ```text
//! STATE_DOMAIN            (fixed string)
//! SCHEMA_VERSION          (u16)
//! ACCOUNT_COUNT           (u64)
//! per account:
//!   ADDRESS               (32 bytes)
//!   BALANCE               (16 bytes, u128)
//!   NONCE                 (8 bytes, u64)
//! ```
//!
//! Lengths are fixed, so no field needs a separator and no two different states
//! can produce the same preimage by shifting bytes between fields.
//!
//! Accounts with no balance and no used nonce are not in the state at all (see
//! [`crate::state::State`]), so "account absent" and "account present with zero"
//! cannot both be encoded — one state, one preimage.
//!
//! This is not a finalized NOVA protocol specification.

use crate::hashing::{hash_bytes_with_domain, HashAlgorithm, HashDomain};
use crate::state::State;

/// Domain string for the state preimage.
///
/// Separate from the numeric hash domain, for the same reason the block header
/// has its own: a state preimage must never be confused with a raw payload
/// hashed under `HashDomain::State`.
const STATE_DOMAIN: &[u8] = b"NOVA-STATE\0";

/// Schema version of the state commitment.
///
/// Bumping this changes every state root and therefore every block hash that
/// carries one.
pub const STATE_ROOT_SCHEMA_VERSION: u16 = 1;

/// Errors produced while committing to state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateRootError {
    /// The state has more accounts than a `u64` can count.
    TooManyAccounts,
    /// The underlying domain-separated hash failed.
    Hashing(String),
}

impl std::fmt::Display for StateRootError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyAccounts => f.write_str("state has more accounts than u64 can count"),
            Self::Hashing(message) => write!(f, "state hashing failed: {message}"),
        }
    }
}

impl std::error::Error for StateRootError {}

/// Builds the deterministic preimage of a state commitment.
pub fn state_preimage(state: &State) -> Result<Vec<u8>, StateRootError> {
    let count = u64::try_from(state.len()).map_err(|_| StateRootError::TooManyAccounts)?;

    // 32 bytes of fixed fields plus 56 per account; a good guess avoids most
    // reallocations without risking an overflow on the multiplication.
    let mut preimage = Vec::with_capacity(42 + state.len().saturating_mul(56));

    preimage.extend_from_slice(STATE_DOMAIN);
    preimage.extend_from_slice(&STATE_ROOT_SCHEMA_VERSION.to_be_bytes());
    preimage.extend_from_slice(&count.to_be_bytes());

    // `State::iter` is ordered by address, which is what makes this
    // deterministic: a hash of the state must not depend on insertion order.
    for (address, account) in state.iter() {
        preimage.extend_from_slice(address.as_bytes());
        preimage.extend_from_slice(&account.balance.to_be_bytes());
        preimage.extend_from_slice(&account.nonce.to_be_bytes());
    }

    Ok(preimage)
}

/// Computes the commitment to a state.
///
/// The empty state has a well-defined root rather than an error: a genesis with
/// no allocations is a state, and two nodes must agree on it.
pub fn state_root(algorithm: HashAlgorithm, state: &State) -> Result<[u8; 32], StateRootError> {
    let preimage = state_preimage(state)?;

    let hash = hash_bytes_with_domain(algorithm, HashDomain::State, &preimage)
        .map_err(StateRootError::Hashing)?;

    Ok(*hash.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Address;

    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    fn funded() -> State {
        let mut state = State::new();
        state.credit(address(1), 1_000).unwrap();
        state.credit(address(2), 500).unwrap();
        state
    }

    #[test]
    fn empty_state_has_a_root() {
        let root = state_root(ALGORITHM, &State::new()).unwrap();
        assert_eq!(root.len(), 32);
    }

    #[test]
    fn the_root_is_deterministic() {
        assert_eq!(
            state_root(ALGORITHM, &funded()).unwrap(),
            state_root(ALGORITHM, &funded()).unwrap()
        );
    }

    #[test]
    fn insertion_order_does_not_change_the_root() {
        let mut forward = State::new();
        forward.credit(address(1), 1_000).unwrap();
        forward.credit(address(2), 500).unwrap();

        let mut backward = State::new();
        backward.credit(address(2), 500).unwrap();
        backward.credit(address(1), 1_000).unwrap();

        assert_eq!(
            state_root(ALGORITHM, &forward).unwrap(),
            state_root(ALGORITHM, &backward).unwrap()
        );
    }

    #[test]
    fn a_balance_change_changes_the_root() {
        let before = state_root(ALGORITHM, &funded()).unwrap();

        let mut after_state = funded();
        after_state.credit(address(1), 1).unwrap();

        assert_ne!(before, state_root(ALGORITHM, &after_state).unwrap());
    }

    #[test]
    fn moving_balance_changes_the_root_even_when_the_total_is_the_same() {
        // The total balance is unchanged and the accounts are the same, so a
        // commitment that only summed balances would collide here.
        let before = state_root(ALGORITHM, &funded()).unwrap();

        let mut moved = State::new();
        moved.credit(address(1), 1_001).unwrap();
        moved.credit(address(2), 499).unwrap();

        assert_eq!(moved.total_balance(), funded().total_balance());
        assert_ne!(before, state_root(ALGORITHM, &moved).unwrap());
    }

    #[test]
    fn a_nonce_change_changes_the_root() {
        let before = state_root(ALGORITHM, &funded()).unwrap();

        let mut after_state = funded();
        let account = after_state.account(&address(1));
        after_state.set_account(
            address(1),
            crate::state::Account {
                balance: account.balance,
                nonce: account.nonce + 1,
            },
        );

        assert_ne!(before, state_root(ALGORITHM, &after_state).unwrap());
    }

    #[test]
    fn swapping_balances_between_accounts_changes_the_root() {
        let mut original = State::new();
        original.credit(address(1), 1_000).unwrap();
        original.credit(address(2), 500).unwrap();

        let mut swapped = State::new();
        swapped.credit(address(1), 500).unwrap();
        swapped.credit(address(2), 1_000).unwrap();

        assert_ne!(
            state_root(ALGORITHM, &original).unwrap(),
            state_root(ALGORITHM, &swapped).unwrap()
        );
    }

    #[test]
    fn different_algorithms_give_different_roots() {
        assert_ne!(
            state_root(HashAlgorithm::Blake3, &funded()).unwrap(),
            state_root(HashAlgorithm::Sha256, &funded()).unwrap()
        );
    }

    #[test]
    fn the_preimage_has_a_fixed_size_per_account() {
        let one = State::new();
        let two = funded();

        let base = state_preimage(&one).unwrap().len();
        let with_two = state_preimage(&two).unwrap().len();

        // Two accounts, 32 + 16 + 8 bytes each.
        assert_eq!(with_two - base, 2 * 56);
    }

    #[test]
    fn an_account_with_zero_balance_and_no_nonce_is_not_in_the_state() {
        // The state drops empty accounts, so "absent" and "present with zero"
        // cannot both be encoded — one state, one preimage.
        let mut state = State::new();
        state.credit(address(1), 0).unwrap();

        assert!(state.is_empty());
        assert_eq!(
            state_root(ALGORITHM, &state).unwrap(),
            state_root(ALGORITHM, &State::new()).unwrap()
        );
    }
}
