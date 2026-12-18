//! Property tests for account state.
//!
//! The unit tests in `state.rs` check the cases someone thought of. These check
//! the invariants that must hold for **every** sequence of transactions, which
//! is what a consensus rule actually needs.

use nova_core::identity::Address;
use nova_core::state::{State, StateError};
use nova_core::Transaction;
use proptest::prelude::*;

fn address_strategy() -> impl Strategy<Value = Address> {
    prop::array::uniform32(any::<u8>()).prop_map(Address::from_bytes)
}

/// A transaction built from small numbers, so that overflow is rare and the
/// interesting cases (insufficient balance, wrong nonce) are frequent.
fn transaction_strategy() -> impl Strategy<Value = Transaction> {
    (
        address_strategy(),
        address_strategy(),
        1u128..1_000,
        0u64..8,
    )
        .prop_map(|(sender, recipient, amount, nonce)| Transaction {
            sender,
            recipient,
            amount,
            fee: nova_core::MINIMUM_FEE,
            nonce,
        })
        // A self transfer is structurally invalid, so it never reaches state.
        .prop_filter("self transfer is not a state concern", |t| {
            t.sender != t.recipient
        })
}

fn state_strategy() -> impl Strategy<Value = State> {
    prop::collection::vec((address_strategy(), 0u128..10_000), 0..6).prop_map(|entries| {
        let mut state = State::new();
        for (address, amount) in entries {
            // Credits can overflow when the same address repeats; the test is
            // about invariants, not about constructing impossible ledgers.
            let _ = state.credit(address, amount);
        }
        state
    })
}

proptest! {
    /// A failed transaction never changes the state.
    ///
    /// This is the property that makes `apply_transaction` safe to call
    /// speculatively: a rejection is indistinguishable from not having called it.
    #[test]
    fn rejected_transactions_do_not_mutate(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let before = state.clone();
        let mut after = state;

        if after.apply_transaction(&transaction).is_err() {
            prop_assert_eq!(after, before);
        }
    }

    /// A successful transaction always moves exactly the amount claimed.
    #[test]
    fn successful_transfers_move_exactly_the_amount(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let sender_before = state.balance(&transaction.sender);
        let recipient_before = state.balance(&transaction.recipient);
        let mut after = state;

        if after.apply_transaction(&transaction).is_ok() {
            prop_assert_eq!(
                after.balance(&transaction.sender),
                sender_before - transaction.amount
            );
            prop_assert_eq!(
                after.balance(&transaction.recipient),
                recipient_before + transaction.amount
            );
        }
    }

    /// A block either applies entirely or not at all.
    ///
    /// No partially applied state may ever escape `apply_block`.
    #[test]
    fn blocks_are_atomic(
        state in state_strategy(),
        transactions in prop::collection::vec(transaction_strategy(), 0..8),
    ) {
        let before = state.clone();
        let mut after = state;

        match after.apply_block(&transactions) {
            Ok(()) => {
                // Applied: replaying it must fail, since nonces have moved.
                if !transactions.is_empty() {
                    prop_assert!(after.apply_block(&transactions).is_err());
                }
            }
            Err(_) => prop_assert_eq!(after, before),
        }
    }

    /// Transfers conserve total supply.
    ///
    /// The only thing that may change total balance is `credit`, which no
    /// transaction can reach.
    #[test]
    fn transfers_conserve_supply(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let before = state.total_balance().unwrap();
        let mut after = state;

        if after.apply_transaction(&transaction).is_ok() {
            prop_assert_eq!(after.total_balance().unwrap(), before);
        }
    }

    /// Applying the same transaction twice is always rejected.
    #[test]
    fn replay_is_always_rejected(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let mut after = state;

        if after.apply_transaction(&transaction).is_ok() {
            let replay = after.apply_transaction(&transaction);
            prop_assert!(matches!(replay, Err(StateError::InvalidNonce { .. })), "replay was accepted: {:?}", replay);
        }
    }

    /// Nonces only ever move forward, and only by one per applied transaction.
    #[test]
    fn nonces_move_forward_by_one(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let nonce_before = state.nonce(&transaction.sender);
        let mut after = state;

        if after.apply_transaction(&transaction).is_ok() {
            prop_assert_eq!(after.nonce(&transaction.sender), nonce_before + 1);
        } else {
            prop_assert_eq!(after.nonce(&transaction.sender), nonce_before);
        }
    }

    /// Validating never has an effect on the state.
    #[test]
    fn validation_is_pure(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let before = state.clone();
        let _ = state.validate_transaction(&transaction);
        prop_assert_eq!(state, before);
    }

    /// Validation and application always agree about whether a transaction
    /// is acceptable. A validator that disagrees with the applier would accept
    /// blocks it cannot apply.
    #[test]
    fn validation_agrees_with_application(
        state in state_strategy(),
        transaction in transaction_strategy(),
    ) {
        let validation = state.validate_transaction(&transaction);
        let mut copy = state.clone();
        let application = copy.apply_transaction(&transaction);

        prop_assert_eq!(validation.is_ok(), application.is_ok());
    }
}
