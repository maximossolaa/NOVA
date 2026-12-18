use cbor2::Value;

use nova_core::block::BlockHash;
use nova_core::decoding::{
    decode_block, decode_block_with_limits, decode_transaction, decode_transaction_with_limits,
};
use nova_core::identity::Identity;
use nova_core::resource_limits::ResourceLimits;
use nova_core::serialization::{encode_block, encode_transaction};
use nova_core::signed_transaction::SignedTransaction;
use nova_core::{Block, BlockHeader, Transaction};

/// A transfer signed by the identity seeded with `sender`, addressed to the one
/// seeded with `recipient`.
///
/// Addresses are derived from the keys, never written as `[byte; 32]`: an
/// address is a hash of the public key, so an invented one names an account no
/// key can spend from — and the block now checks that every transfer is signed by
/// the account it debits.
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

fn sample_transaction() -> SignedTransaction {
    signed_transfer(NETWORK, 1, 2, 100, 1)
}

/// The bare transfer inside a signed transaction, for the tests that exercise
/// the transaction codec itself rather than the block that carries it.
fn bare_transaction() -> Transaction {
    Transaction {
        sender: Identity::from_secret_bytes([1u8; 32]).address(),
        recipient: Identity::from_secret_bytes([2u8; 32]).address(),
        amount: 100,
        fee: nova_core::MINIMUM_FEE,
        nonce: 1,
    }
}

fn sample_block() -> Block {
    Block {
        header: BlockHeader {
            height: 1,
            parent: Some(BlockHash::from_bytes([3u8; 32])),
            merkle_root: [4u8; 32],
            state_root: [5u8; 32],
            timestamp_unix_seconds: 1_700_000_000,
        },
        transactions: vec![sample_transaction()],
    }
}

fn permissive_limits() -> ResourceLimits {
    ResourceLimits {
        max_cbor_bytes: usize::MAX,
        max_transactions_per_block: usize::MAX,
        max_string_bytes: usize::MAX,
        max_cbor_depth: usize::MAX,
        max_collection_items: usize::MAX,
    }
}

fn encode_value(value: &Value) -> Vec<u8> {
    cbor2::to_canonical_vec(value).expect("CBOR value must encode")
}

fn block_value(transactions: Vec<Value>) -> Value {
    Value::Map(vec![
        (Value::from("schema_version"), Value::from(1u64)),
        (Value::from("height"), Value::from(1u64)),
        (Value::from("parent"), Value::Bytes(vec![3u8; 32])),
        (Value::from("merkle_root"), Value::Bytes(vec![4u8; 32])),
        (Value::from("state_root"), Value::Bytes(vec![5u8; 32])),
        (
            Value::from("timestamp_unix_seconds"),
            Value::from(1_700_000_000u64),
        ),
        (Value::from("transactions"), Value::Array(transactions)),
    ])
}

#[test]
fn every_truncated_transaction_is_rejected() {
    let bytes = encode_transaction(&bare_transaction()).unwrap();

    for end in 0..bytes.len() {
        assert!(
            decode_transaction(&bytes[..end]).is_err(),
            "transaction unexpectedly accepted with {end} of {} bytes",
            bytes.len()
        );
    }
}

#[test]
fn every_truncated_block_is_rejected() {
    let bytes = encode_block(&sample_block()).unwrap();

    for end in 0..bytes.len() {
        assert!(
            decode_block(&bytes[..end]).is_err(),
            "block unexpectedly accepted with {end} of {} bytes",
            bytes.len()
        );
    }
}

#[test]
fn transaction_byte_limit_accepts_exact_size() {
    let bytes = encode_transaction(&bare_transaction()).unwrap();

    let limits = ResourceLimits {
        max_cbor_bytes: bytes.len(),
        ..permissive_limits()
    };

    assert!(decode_transaction_with_limits(&bytes, &limits).is_ok());
}

#[test]
fn transaction_byte_limit_rejects_one_byte_below_size() {
    let bytes = encode_transaction(&bare_transaction()).unwrap();

    let limits = ResourceLimits {
        max_cbor_bytes: bytes.len() - 1,
        ..permissive_limits()
    };

    assert!(decode_transaction_with_limits(&bytes, &limits).is_err());
}

#[test]
fn block_byte_limit_accepts_exact_size() {
    let bytes = encode_block(&sample_block()).unwrap();

    let limits = ResourceLimits {
        max_cbor_bytes: bytes.len(),
        ..permissive_limits()
    };

    assert!(decode_block_with_limits(&bytes, &limits).is_ok());
}

#[test]
fn block_byte_limit_rejects_one_byte_below_size() {
    let bytes = encode_block(&sample_block()).unwrap();

    let limits = ResourceLimits {
        max_cbor_bytes: bytes.len() - 1,
        ..permissive_limits()
    };

    assert!(decode_block_with_limits(&bytes, &limits).is_err());
}

#[test]
fn block_transaction_limit_accepts_exact_count() {
    let bytes = encode_block(&sample_block()).unwrap();

    let limits = ResourceLimits {
        max_transactions_per_block: 1,
        ..permissive_limits()
    };

    assert!(decode_block_with_limits(&bytes, &limits).is_ok());
}

#[test]
fn block_transaction_limit_rejects_excess_count() {
    let bytes = encode_block(&sample_block()).unwrap();

    let limits = ResourceLimits {
        max_transactions_per_block: 0,
        ..permissive_limits()
    };

    assert!(decode_block_with_limits(&bytes, &limits).is_err());
}

#[test]
fn rejects_transaction_with_invalid_schema_version() {
    let value = Value::Map(vec![
        (Value::from("schema_version"), Value::from(99u64)),
        (Value::from("sender"), Value::from("alice")),
        (Value::from("recipient"), Value::from("bob")),
        (Value::from("amount"), Value::from(100u64)),
        (Value::from("nonce"), Value::from(1u64)),
    ]);

    assert!(decode_transaction(&encode_value(&value)).is_err());
}

#[test]
fn rejects_transaction_with_negative_amount() {
    let value = Value::Map(vec![
        (Value::from("schema_version"), Value::from(1u64)),
        (Value::from("sender"), Value::from("alice")),
        (Value::from("recipient"), Value::from("bob")),
        (Value::from("amount"), Value::from(-1i64)),
        (Value::from("nonce"), Value::from(1u64)),
    ]);

    assert!(decode_transaction(&encode_value(&value)).is_err());
}

#[test]
fn rejects_block_with_invalid_schema_version() {
    let value = Value::Map(vec![
        (Value::from("schema_version"), Value::from(99u64)),
        (Value::from("height"), Value::from(1u64)),
        (Value::from("parent"), Value::Bytes(vec![3u8; 32])),
        (Value::from("merkle_root"), Value::Bytes(vec![4u8; 32])),
        (Value::from("state_root"), Value::Bytes(vec![5u8; 32])),
        (
            Value::from("timestamp_unix_seconds"),
            Value::from(1_700_000_000u64),
        ),
        (Value::from("transactions"), Value::Array(vec![])),
    ]);

    assert!(decode_block(&encode_value(&value)).is_err());
}

#[test]
fn rejects_block_with_unknown_field() {
    let mut value = block_value(vec![]);

    if let Value::Map(ref mut map) = value {
        map.push((Value::from("unexpected"), Value::from(7u64)));
    }

    assert!(decode_block(&encode_value(&value)).is_err());
}

#[test]
fn rejects_block_with_missing_field() {
    let value = Value::Map(vec![
        (Value::from("schema_version"), Value::from(1u64)),
        (Value::from("height"), Value::from(1u64)),
        (Value::from("parent"), Value::Bytes(vec![3u8; 32])),
        (Value::from("merkle_root"), Value::Bytes(vec![4u8; 32])),
        (Value::from("state_root"), Value::Bytes(vec![5u8; 32])),
        (Value::from("transactions"), Value::Array(vec![])),
    ]);

    assert!(decode_block(&encode_value(&value)).is_err());
}

#[test]
fn rejects_block_with_invalid_transaction() {
    let invalid_transaction = Value::Map(vec![
        (Value::from("schema_version"), Value::from(1u64)),
        (Value::from("sender"), Value::from("alice")),
        (Value::from("recipient"), Value::from("bob")),
        (Value::from("amount"), Value::from(0u64)),
        (Value::from("nonce"), Value::from(1u64)),
    ]);

    let bytes = encode_value(&block_value(vec![invalid_transaction]));

    assert!(decode_block(&bytes).is_err());
}

#[test]
fn mutated_transaction_bytes_never_panic() {
    let original = encode_transaction(&bare_transaction()).unwrap();

    for index in 0..original.len() {
        let mut mutated = original.clone();

        mutated[index] ^= 0x01;

        let _ = decode_transaction(&mutated);
    }
}

#[test]
fn mutated_block_bytes_never_panic() {
    let original = encode_block(&sample_block()).unwrap();

    for index in 0..original.len() {
        let mut mutated = original.clone();

        mutated[index] ^= 0x01;

        let _ = decode_block(&mutated);
    }
}

#[test]
fn block_with_multiple_transactions_round_trips() {
    let mut block = sample_block();

    block.transactions = vec![
        sample_transaction(),
        signed_transfer(NETWORK, 3, 4, 500, 2),
        signed_transfer(NETWORK, 5, 6, 900, 3),
    ];

    let bytes = encode_block(&block).unwrap();
    let decoded = decode_block(&bytes).unwrap();

    assert_eq!(decoded, block);
}

#[test]
fn empty_genesis_block_is_accepted() {
    let block = Block {
        header: BlockHeader {
            height: 0,
            parent: None,
            merkle_root: [0u8; 32],
            state_root: [0u8; 32],
            timestamp_unix_seconds: 1_700_000_000,
        },
        transactions: vec![],
    };

    let bytes = encode_block(&block).unwrap();

    assert_eq!(decode_block(&bytes).unwrap(), block);
}
