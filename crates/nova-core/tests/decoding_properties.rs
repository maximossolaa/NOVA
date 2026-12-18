use nova_core::block::BlockHash;
use nova_core::decoding::{
    decode_block, decode_block_with_limits, decode_transaction, decode_transaction_with_limits,
};
use nova_core::identity::{Address, Identity};
use nova_core::resource_limits::ResourceLimits;
use nova_core::serialization::{encode_block, encode_transaction};
use nova_core::signed_transaction::SignedTransaction;
use nova_core::{Block, BlockHeader, Transaction};

use proptest::prelude::*;

fn address_strategy() -> impl Strategy<Value = Address> {
    any::<[u8; 32]>().prop_map(Address::from_bytes)
}

/// A transfer signed by the identity seeded with `sender`, addressed to the one
/// seeded with `recipient`.
///
/// The block now checks that every transfer is signed by the account it debits,
/// so a property over blocks has to generate signed transfers. Addresses are
/// derived from the keys, never invented.
fn signed_transfer(
    network_id: [u8; 32],
    sender: u8,
    recipient: u8,
    amount: u128,
    nonce: u64,
) -> SignedTransaction {
    let identity = Identity::from_secret_bytes([sender; 32]);

    SignedTransaction::sign(
        &identity,
        network_id,
        Transaction {
            sender: identity.address(),
            recipient: Identity::from_secret_bytes([recipient; 32]).address(),
            amount,
            fee: nova_core::MINIMUM_FEE,
            nonce,
        },
    )
    .expect("test transaction must sign")
}

/// The network every fixture block and every transfer inside it declares.
const NETWORK: [u8; 32] = [0u8; 32];

fn signed_transaction_strategy() -> impl Strategy<Value = SignedTransaction> {
    (any::<u8>(), any::<u8>(), any::<u128>(), any::<u64>()).prop_map(
        |(sender, recipient, amount, nonce)| {
            // Two different seed bytes always give two different addresses, so a
            // self transfer (which the transfer rule refuses) cannot be generated.
            let recipient = if recipient == sender {
                sender.wrapping_add(1)
            } else {
                recipient
            };

            signed_transfer(NETWORK, sender, recipient, amount.max(1), nonce)
        },
    )
}

fn transaction_strategy() -> impl Strategy<Value = Transaction> {
    (
        address_strategy(),
        address_strategy(),
        any::<u128>(),
        any::<u64>(),
    )
        .prop_filter(
            "sender and recipient must be different",
            |(sender, recipient, _, _)| sender != recipient,
        )
        .prop_map(|(sender, recipient, amount, nonce)| Transaction {
            sender,
            recipient,
            amount: amount.max(1),
            fee: nova_core::MINIMUM_FEE,
            nonce,
        })
}

fn block_strategy() -> impl Strategy<Value = Block> {
    (
        any::<u64>(),
        prop::array::uniform32(any::<u8>()),
        prop::array::uniform32(any::<u8>()),
        any::<u64>(),
        prop::collection::vec(signed_transaction_strategy(), 0..8),
    )
        .prop_map(
            |(height, parent, merkle_root, timestamp, transactions)| Block {
                header: BlockHeader {
                    height: height.max(1),
                    parent: Some(BlockHash::from_bytes(parent)),
                    merkle_root,
                    state_root: merkle_root,
                    timestamp_unix_seconds: timestamp,
                },
                transactions,
            },
        )
}

fn test_limits() -> ResourceLimits {
    ResourceLimits {
        max_cbor_bytes: 1024 * 1024,
        max_transactions_per_block: 100,
        max_string_bytes: 1024,
        max_cbor_depth: 64,
        max_collection_items: 10_000,
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        max_shrink_iters: 4096,
        .. ProptestConfig::default()
    })]

    /// Arbitrary bytes must never cause transaction decoder panics.
    #[test]
    fn arbitrary_bytes_never_panic_transaction_decoder(
        bytes in prop::collection::vec(any::<u8>(), 0..4096)
    ) {
        let _ = decode_transaction(&bytes);
    }

    /// Arbitrary bytes must never cause block decoder panics.
    #[test]
    fn arbitrary_bytes_never_panic_block_decoder(
        bytes in prop::collection::vec(any::<u8>(), 0..4096)
    ) {
        let _ = decode_block(&bytes);
    }

    /// Transaction encoding and decoding must preserve all fields.
    #[test]
    fn transaction_round_trip_preserves_data(
        transaction in transaction_strategy()
    ) {
        let encoded = encode_transaction(&transaction)
            .expect("valid transaction must encode");

        let decoded = decode_transaction(&encoded)
            .expect("encoded transaction must decode");

        prop_assert_eq!(decoded, transaction);
    }

    /// Block encoding and decoding must preserve all fields.
    #[test]
    fn block_round_trip_preserves_data(
        block in block_strategy()
    ) {
        let encoded = encode_block(&block)
            .expect("valid block must encode");

        let decoded = decode_block(&encoded)
            .expect("encoded block must decode");

        prop_assert_eq!(decoded, block);
    }

    /// Limited transaction decoding must preserve valid transactions.
    #[test]
    fn transaction_round_trip_with_limits(
        transaction in transaction_strategy()
    ) {
        let limits = test_limits();

        let encoded = encode_transaction(&transaction)
            .expect("valid transaction must encode");

        let decoded = decode_transaction_with_limits(&encoded, &limits)
            .expect("transaction must decode within limits");

        prop_assert_eq!(decoded, transaction);
    }

    /// Limited block decoding must preserve valid blocks.
    #[test]
    fn block_round_trip_with_limits(
        block in block_strategy()
    ) {
        let limits = test_limits();

        let encoded = encode_block(&block)
            .expect("valid block must encode");

        let decoded = decode_block_with_limits(&encoded, &limits)
            .expect("block must decode within limits");

        prop_assert_eq!(decoded, block);
    }

    /// Arbitrary bytes must never cause panics in limited transaction decoding.
    #[test]
    fn arbitrary_bytes_never_panic_limited_transaction_decoder(
        bytes in prop::collection::vec(any::<u8>(), 0..4096)
    ) {
        let limits = test_limits();

        let _ = decode_transaction_with_limits(&bytes, &limits);
    }

    /// Arbitrary bytes must never cause panics in limited block decoding.
    #[test]
    fn arbitrary_bytes_never_panic_limited_block_decoder(
        bytes in prop::collection::vec(any::<u8>(), 0..4096)
    ) {
        let limits = test_limits();

        let _ = decode_block_with_limits(&bytes, &limits);
    }
}
