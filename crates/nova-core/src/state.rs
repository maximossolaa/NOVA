//! Experimental account state for NOVA: balances and nonces.
//!
//! This is the first module where a transaction can be **wrong** rather than
//! merely malformed. Before it, `Transaction { amount: 100 }` was a well-formed
//! statement that alice sends 100; nothing asked whether alice had 100. Here it
//! starts to be checked, and the checks are the ones a consensus rule will
//! depend on.
//!
//! Design choices, and why:
//!
//! - **Sparse.** Only accounts with a non-zero balance or a used nonce are
//!   stored. A network of a billion addresses cannot preallocate them.
//! - **Atomic apply.** [`State::apply_transaction`] returns the change instead
//!   of mutating in place, so a block either applies completely or not at all.
//!   Partial application produces a state that matches no valid chain.
//! - **Checked arithmetic.** Balances use `checked_add`/`checked_sub`. An
//!   overflow is an error, never a wrap: a wrap is money created from nothing.
//! - **No implicit account creation on send.** Sending to an address that has
//!   never existed is allowed and creates it; sending *from* one is not.
//!
//! This is not a finalized NOVA protocol specification. Fees, issuance,
//! staking and slashing do not exist here.

use std::collections::BTreeMap;
use std::fmt;

use crate::identity::Address;
use crate::Transaction;

/// Nonce of an account that has never sent a transaction.
///
/// The first transaction of an account must carry nonce 1, so that nonce 0 is
/// not a valid value in a transaction. That makes "no transaction has happened"
/// and "the transaction with nonce 0 happened" the same thing, which removes a
/// class of replay confusion.
pub const INITIAL_NONCE: u64 = 0;

/// A single account's position in the ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Account {
    /// Balance in the smallest unit.
    pub balance: u128,
    /// Highest nonce already used by this account.
    pub nonce: u64,
}

impl Account {
    /// An account with no balance and no nonce used.
    pub const EMPTY: Self = Self {
        balance: 0,
        nonce: INITIAL_NONCE,
    };

    /// True when the account has no balance and has never sent a transaction.
    pub fn is_empty(&self) -> bool {
        self.balance == 0 && self.nonce == INITIAL_NONCE
    }
}

/// Errors produced while applying or validating a transaction against state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    /// The sender has never existed, so it cannot send.
    UnknownSender,
    /// The sender does not have enough balance.
    InsufficientBalance {
        /// What the sender has.
        available: u128,
        /// What the transaction asks for.
        required: u128,
    },
    /// The nonce is not the one expected next.
    InvalidNonce {
        /// The nonce expected for this transaction.
        expected: u64,
        /// The nonce the transaction carries.
        provided: u64,
    },
    /// The account's nonce is exhausted, so no further transaction is possible.
    NonceExhausted,
    /// Adding the amount to the recipient overflowed.
    BalanceOverflow,
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSender => f.write_str("sender account does not exist"),
            Self::InsufficientBalance {
                available,
                required,
            } => write!(
                f,
                "insufficient balance: available {available}, required {required}"
            ),
            Self::InvalidNonce { expected, provided } => {
                write!(f, "invalid nonce: expected {expected}, provided {provided}")
            }
            Self::NonceExhausted => f.write_str("sender nonce is exhausted"),
            Self::BalanceOverflow => f.write_str("recipient balance would overflow"),
        }
    }
}

impl std::error::Error for StateError {}

/// The effect one transaction has on state.
///
/// Returned by [`State::apply_transaction`] rather than applied in place, so a
/// caller can collect the effects of a whole block and commit them together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChange {
    /// The sender's account after the transaction.
    pub sender: Account,
    /// The recipient's account after the transaction.
    pub recipient: Account,
    /// The amount moved.
    pub amount: u128,
}

/// The account state: balances and nonces, keyed by address.
///
/// Ordered by address (`BTreeMap`) so that iterating the state is
/// deterministic. A hash of the state must not depend on insertion order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    accounts: BTreeMap<Address, Account>,
}

impl State {
    /// An empty state: no account exists.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns an account, or [`Account::EMPTY`] when it does not exist.
    pub fn account(&self, address: &Address) -> Account {
        self.accounts
            .get(address)
            .copied()
            .unwrap_or(Account::EMPTY)
    }

    /// Returns the balance of an address.
    pub fn balance(&self, address: &Address) -> u128 {
        self.account(address).balance
    }

    /// Returns the highest nonce used by an address.
    pub fn nonce(&self, address: &Address) -> u64 {
        self.account(address).nonce
    }

    /// True when the address has ever appeared in the state.
    pub fn exists(&self, address: &Address) -> bool {
        self.accounts.contains_key(address)
    }

    /// Number of accounts with a non-empty record.
    pub fn len(&self) -> usize {
        self.accounts.len()
    }

    /// True when no account exists.
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    /// Iterates accounts in address order.
    pub fn iter(&self) -> impl Iterator<Item = (&Address, &Account)> {
        self.accounts.iter()
    }

    /// Creates or replaces an account.
    ///
    /// This is the primitive that genesis and issuance will use. It is not
    /// reachable from a transaction: a transaction can only move balance, never
    /// create it.
    pub fn set_account(&mut self, address: Address, account: Account) {
        if account.is_empty() {
            self.accounts.remove(&address);
        } else {
            self.accounts.insert(address, account);
        }
    }

    /// Credits an address without debiting anyone.
    ///
    /// Used by genesis and, later, by issuance and rewards. Kept separate from
    /// [`Self::apply_transaction`] so that no code path can accidentally treat a
    /// transaction as a source of money.
    pub fn credit(&mut self, address: Address, amount: u128) -> Result<(), StateError> {
        if amount == 0 {
            return Ok(());
        }

        let current = self.account(&address);
        let balance = current
            .balance
            .checked_add(amount)
            .ok_or(StateError::BalanceOverflow)?;

        self.accounts.insert(
            address,
            Account {
                balance,
                nonce: current.nonce,
            },
        );

        Ok(())
    }

    /// Checks whether a transaction could be applied, without applying it.
    ///
    /// Returns the change that would result. Used by block validation, which
    /// must reject a block before any of its transactions take effect.
    pub fn validate_transaction(
        &self,
        transaction: &Transaction,
    ) -> Result<StateChange, StateError> {
        // Structure first: validating state over malformed data is how a
        // validator turns a bad block into a crash.
        transaction
            .validate_structure()
            .map_err(|_| StateError::UnknownSender)?;

        let sender = self.accounts.get(&transaction.sender).copied();

        // Sending from an account that never existed is not "insufficient
        // balance": it is a claim about an account that has no record.
        let sender = sender.ok_or(StateError::UnknownSender)?;

        let expected = sender
            .nonce
            .checked_add(1)
            .ok_or(StateError::NonceExhausted)?;

        if transaction.nonce != expected {
            return Err(StateError::InvalidNonce {
                expected,
                provided: transaction.nonce,
            });
        }

        if sender.balance < transaction.amount {
            return Err(StateError::InsufficientBalance {
                available: sender.balance,
                required: transaction.amount,
            });
        }

        let recipient = self.account(&transaction.recipient);

        let recipient_balance = recipient
            .balance
            .checked_add(transaction.amount)
            .ok_or(StateError::BalanceOverflow)?;

        Ok(StateChange {
            sender: Account {
                balance: sender.balance - transaction.amount,
                nonce: expected,
            },
            recipient: Account {
                balance: recipient_balance,
                nonce: recipient.nonce,
            },
            amount: transaction.amount,
        })
    }

    /// Applies a transaction, mutating the state.
    ///
    /// Applies only if [`Self::validate_transaction`] succeeds. A failure leaves
    /// the state untouched.
    pub fn apply_transaction(
        &mut self,
        transaction: &Transaction,
    ) -> Result<StateChange, StateError> {
        let change = self.validate_transaction(transaction)?;
        self.commit(&change, transaction);
        Ok(change)
    }

    /// Writes a validated change into the state.
    fn commit(&mut self, change: &StateChange, transaction: &Transaction) {
        self.set_account(transaction.sender, change.sender);
        self.set_account(transaction.recipient, change.recipient);
    }

    /// Applies a whole block's transactions **atomically**.
    ///
    /// Either every transaction applies, or the state is left exactly as it was.
    /// The block is validated and applied against a working copy, and only the
    /// copy that succeeded is kept.
    ///
    /// Note that this applies the transactions in order and does not check the
    /// merkle root or the block hash: those are the block's own concern, and
    /// checking them here would tie this module to a block format.
    pub fn apply_block(&mut self, transactions: &[Transaction]) -> Result<(), BlockApplyError> {
        let mut working = self.clone();

        for (index, transaction) in transactions.iter().enumerate() {
            working
                .apply_transaction(transaction)
                .map_err(|error| BlockApplyError { index, error })?;
        }

        // Only now does the state move: everything above ran on the copy.
        *self = working;

        Ok(())
    }

    /// The total balance held by all accounts.
    ///
    /// Returns `None` on overflow, which would mean the ledger is already
    /// broken. Used by tests and by the supply check that issuance will need.
    pub fn total_balance(&self) -> Option<u128> {
        self.accounts
            .values()
            .try_fold(0u128, |total, account| total.checked_add(account.balance))
    }
}

/// A block whose transaction at `index` failed to apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockApplyError {
    /// Position of the failing transaction in the block.
    pub index: usize,
    /// Why it failed.
    pub error: StateError,
}

impl fmt::Display for BlockApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "block transaction at index {} failed: {}",
            self.index, self.error
        )
    }
}

impl std::error::Error for BlockApplyError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    fn transaction(sender: Address, recipient: Address, amount: u128, nonce: u64) -> Transaction {
        Transaction {
            sender,
            recipient,
            amount,
            fee: crate::MINIMUM_FEE,
            nonce,
        }
    }

    fn funded() -> State {
        let mut state = State::new();
        state.credit(address(1), 1000).unwrap();
        state
    }

    #[test]
    fn empty_state_has_no_accounts() {
        let state = State::new();
        assert!(state.is_empty());
        assert_eq!(state.len(), 0);
        assert_eq!(state.balance(&address(1)), 0);
        assert_eq!(state.nonce(&address(1)), 0);
        assert!(!state.exists(&address(1)));
    }

    #[test]
    fn credit_creates_an_account() {
        let mut state = State::new();
        state.credit(address(1), 500).unwrap();
        assert_eq!(state.balance(&address(1)), 500);
        assert_eq!(state.nonce(&address(1)), INITIAL_NONCE);
        assert!(state.exists(&address(1)));
    }

    #[test]
    fn crediting_zero_creates_nothing() {
        // A zero credit must not conjure an empty account: the state is sparse,
        // and an account that holds nothing should not occupy a record.
        let mut state = State::new();
        state.credit(address(1), 0).unwrap();
        assert!(!state.exists(&address(1)));
        assert!(state.is_empty());
    }

    #[test]
    fn credit_overflow_is_rejected() {
        let mut state = State::new();
        state.credit(address(1), u128::MAX).unwrap();
        assert_eq!(
            state.credit(address(1), 1),
            Err(StateError::BalanceOverflow)
        );
        assert_eq!(state.balance(&address(1)), u128::MAX);
    }

    #[test]
    fn transfer_moves_balance_and_bumps_the_nonce() {
        let mut state = funded();
        let change = state
            .apply_transaction(&transaction(address(1), address(2), 100, 1))
            .unwrap();

        assert_eq!(change.amount, 100);
        assert_eq!(state.balance(&address(1)), 900);
        assert_eq!(state.nonce(&address(1)), 1);
        assert_eq!(state.balance(&address(2)), 100);
        assert_eq!(state.nonce(&address(2)), INITIAL_NONCE);
    }

    #[test]
    fn sender_may_spend_the_whole_balance() {
        let mut state = funded();
        state
            .apply_transaction(&transaction(address(1), address(2), 1000, 1))
            .unwrap();
        assert_eq!(state.balance(&address(1)), 0);
        assert_eq!(state.balance(&address(2)), 1000);
        // The sender's record survives with its nonce, so it can still be
        // credited later and its replay protection stays intact.
        assert!(state.exists(&address(1)));
        assert_eq!(state.nonce(&address(1)), 1);
    }

    #[test]
    fn rejects_unknown_sender() {
        let state = State::new();
        assert_eq!(
            state.validate_transaction(&transaction(address(9), address(2), 10, 1)),
            Err(StateError::UnknownSender)
        );
    }

    #[test]
    fn rejects_insufficient_balance() {
        let state = funded();
        assert_eq!(
            state.validate_transaction(&transaction(address(1), address(2), 1001, 1)),
            Err(StateError::InsufficientBalance {
                available: 1000,
                required: 1001
            })
        );
    }

    #[test]
    fn rejects_wrong_nonce() {
        let state = funded();
        assert_eq!(
            state.validate_transaction(&transaction(address(1), address(2), 10, 0)),
            Err(StateError::InvalidNonce {
                expected: 1,
                provided: 0
            })
        );
        assert_eq!(
            state.validate_transaction(&transaction(address(1), address(2), 10, 2)),
            Err(StateError::InvalidNonce {
                expected: 1,
                provided: 2
            })
        );
    }

    #[test]
    fn rejects_a_replayed_transaction() {
        let mut state = funded();
        let transaction = transaction(address(1), address(2), 10, 1);
        state.apply_transaction(&transaction).unwrap();

        // The same transaction a second time must fail: the nonce has moved on.
        assert_eq!(
            state.apply_transaction(&transaction),
            Err(StateError::InvalidNonce {
                expected: 2,
                provided: 1
            })
        );
        assert_eq!(state.balance(&address(2)), 10);
    }

    #[test]
    fn rejects_recipient_overflow() {
        let mut state = State::new();
        state.credit(address(1), 1000).unwrap();
        state.credit(address(2), u128::MAX).unwrap();

        assert_eq!(
            state.validate_transaction(&transaction(address(1), address(2), 1, 1)),
            Err(StateError::BalanceOverflow)
        );
    }

    #[test]
    fn a_failed_apply_leaves_the_state_untouched() {
        let mut state = funded();
        let before = state.clone();

        let result = state.apply_transaction(&transaction(address(1), address(2), 5000, 1));

        assert!(result.is_err());
        assert_eq!(state, before);
    }

    #[test]
    fn validation_does_not_mutate() {
        let state = funded();
        let before = state.clone();
        let _ = state.validate_transaction(&transaction(address(1), address(2), 10, 1));
        assert_eq!(state, before);
    }

    #[test]
    fn applies_a_block_of_sequential_transactions() {
        let mut state = funded();
        let transactions = vec![
            transaction(address(1), address(2), 100, 1),
            transaction(address(1), address(3), 200, 2),
            transaction(address(2), address(3), 50, 1),
        ];

        state.apply_block(&transactions).unwrap();

        assert_eq!(state.balance(&address(1)), 700);
        assert_eq!(state.nonce(&address(1)), 2);
        assert_eq!(state.balance(&address(2)), 50);
        assert_eq!(state.nonce(&address(2)), 1);
        assert_eq!(state.balance(&address(3)), 250);
    }

    #[test]
    fn a_block_with_one_bad_transaction_applies_nothing() {
        // Atomicity: the first two transactions are perfectly valid, and must
        // still not take effect because the third fails.
        let mut state = funded();
        let before = state.clone();

        let transactions = vec![
            transaction(address(1), address(2), 100, 1),
            transaction(address(1), address(3), 200, 2),
            // Nonce 9 is not the one expected next.
            transaction(address(1), address(2), 50, 9),
        ];

        let error = state.apply_block(&transactions).unwrap_err();
        assert_eq!(error.index, 2);
        assert_eq!(
            error.error,
            StateError::InvalidNonce {
                expected: 3,
                provided: 9
            }
        );
        assert_eq!(state, before);
    }

    #[test]
    fn an_empty_block_applies_cleanly() {
        let mut state = funded();
        let before = state.clone();
        state.apply_block(&[]).unwrap();
        assert_eq!(state, before);
    }

    #[test]
    fn total_balance_is_conserved_by_transfers() {
        let mut state = funded();
        let before = state.total_balance().unwrap();

        state
            .apply_block(&[
                transaction(address(1), address(2), 300, 1),
                transaction(address(2), address(3), 100, 1),
            ])
            .unwrap();

        assert_eq!(state.total_balance().unwrap(), before);
    }

    #[test]
    fn iteration_is_deterministic_and_ordered() {
        let mut state = State::new();
        state.credit(address(3), 30).unwrap();
        state.credit(address(1), 10).unwrap();
        state.credit(address(2), 20).unwrap();

        let order: Vec<u8> = state
            .iter()
            .map(|(address, _)| address.as_bytes()[0])
            .collect();
        assert_eq!(order, vec![1, 2, 3]);
    }

    #[test]
    fn setting_an_empty_account_removes_it() {
        let mut state = funded();
        state.set_account(address(1), Account::EMPTY);
        assert!(!state.exists(&address(1)));
        assert!(state.is_empty());
    }

    #[test]
    fn structure_is_checked_before_state() {
        // A self transfer is structurally invalid; the error must not pretend
        // it was a balance problem.
        let state = funded();
        assert_eq!(
            state.validate_transaction(&transaction(address(1), address(1), 10, 1)),
            Err(StateError::UnknownSender)
        );
    }
}
