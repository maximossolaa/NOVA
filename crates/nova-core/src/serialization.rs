//! Experimental deterministic CBOR serialization for NOVA.
//!
//! This is a prototyping profile, not a finalized wire protocol.
//! It uses RFC 8949 core deterministic encoding and an explicit schema version.
//! Floats, maps supplied by callers, and indefinite-length items are not part
//! of the NOVA data model in this module.

use serde::Serialize;

use crate::{Block, Transaction};

const SCHEMA_VERSION: u64 = 1;

/// Validate that input is exactly one deterministic CBOR item.
///
/// Rejects malformed data, trailing bytes, duplicate map keys,
/// and non-deterministic representations.
pub fn validate_deterministic_cbor(bytes: &[u8]) -> Result<(), String> {
    // Validate that the input contains exactly one well-formed CBOR item.
    cbor2::validate_slice(bytes).map_err(|error| error.to_string())?;

    // Decode while preserving the CBOR structure.
    let mut value: cbor2::Value = cbor2::from_slice(bytes).map_err(|error| error.to_string())?;

    // Canonicalize and validate map keys.
    value.canonicalize().map_err(|error| error.to_string())?;

    // Re-encode using deterministic CBOR.
    let canonical = cbor2::to_canonical_vec(&value).map_err(|error| error.to_string())?;

    // Reject representations that differ from deterministic encoding.
    if canonical != bytes {
        return Err("CBOR input is not in deterministic form".to_owned());
    }

    Ok(())
}

/// Encode a transaction using the experimental NOVA deterministic-CBOR profile.
pub fn encode_transaction(transaction: &Transaction) -> Result<Vec<u8>, String> {
    let wire = TransactionWire {
        schema_version: SCHEMA_VERSION,
        sender: &transaction.sender,
        recipient: &transaction.recipient,
        amount: transaction.amount,
        nonce: transaction.nonce,
    };

    cbor2::to_canonical_vec(&wire).map_err(|error| error.to_string())
}

/// Encode a block using the experimental NOVA deterministic-CBOR profile.
pub fn encode_block(block: &Block) -> Result<Vec<u8>, String> {
    let transactions = block
        .transactions
        .iter()
        .map(|transaction| TransactionWire {
            schema_version: SCHEMA_VERSION,
            sender: &transaction.sender,
            recipient: &transaction.recipient,
            amount: transaction.amount,
            nonce: transaction.nonce,
        })
        .collect();

    let wire = BlockWire {
        schema_version: SCHEMA_VERSION,
        height: block.header.height,
        previous_block_id: &block.header.previous_block_id,
        timestamp_unix_seconds: block.header.timestamp_unix_seconds,
        transactions,
    };

    cbor2::to_canonical_vec(&wire).map_err(|error| error.to_string())
}

#[derive(Serialize)]
struct TransactionWire<'a> {
    schema_version: u64,
    sender: &'a str,
    recipient: &'a str,
    amount: u128,
    nonce: u64,
}

#[derive(Serialize)]
struct BlockWire<'a> {
    schema_version: u64,
    height: u64,
    previous_block_id: &'a Option<String>,
    timestamp_unix_seconds: u64,
    transactions: Vec<TransactionWire<'a>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockHeader, Transaction};

    fn sample_transaction() -> Transaction {
        Transaction {
            sender: "nova1sender".into(),
            recipient: "nova1recipient".into(),
            amount: 100,
            nonce: 7,
        }
    }

    #[test]
    fn transaction_encoding_is_repeatable_and_valid_cbor() {
        let tx = sample_transaction();

        let first = encode_transaction(&tx).unwrap();
        let second = encode_transaction(&tx).unwrap();

        assert_eq!(first, second);
        assert!(cbor2::validate_slice(&first).is_ok());
    }

    #[test]
    fn transaction_encoding_changes_when_data_changes() {
        let tx = sample_transaction();
        let original = encode_transaction(&tx).unwrap();

        let mut changed = tx;
        changed.amount += 1;

        assert_ne!(original, encode_transaction(&changed).unwrap());
    }

    #[test]
    fn block_encoding_is_repeatable_and_valid_cbor() {
        let block = Block {
            header: BlockHeader {
                height: 0,
                previous_block_id: None,
                timestamp_unix_seconds: 1,
            },
            transactions: vec![sample_transaction()],
        };

        let bytes = encode_block(&block).unwrap();

        assert_eq!(bytes, encode_block(&block).unwrap());
        assert!(cbor2::validate_slice(&bytes).is_ok());
    }

    #[test]
    fn transaction_matches_fixed_deterministic_cbor_vector() {
        let tx = sample_transaction();
        let bytes = encode_transaction(&tx).unwrap();

        let actual = bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        let expected = concat!(
            "a5",
            "656e6f6e6365",
            "07",
            "66616d6f756e74",
            "1864",
            "6673656e646572",
            "6b6e6f76613173656e646572",
            "69726563697069656e74",
            "6e6e6f766131726563697069656e74",
            "6e736368656d615f76657273696f6e",
            "01"
        );

        assert_eq!(actual, expected);
    }

    #[test]
    fn block_matches_fixed_deterministic_cbor_vector() {
        let block = Block {
            header: BlockHeader {
                height: 0,
                previous_block_id: None,
                timestamp_unix_seconds: 1,
            },
            transactions: vec![sample_transaction()],
        };

        let bytes = encode_block(&block).unwrap();

        let actual = bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        let expected = concat!(
            "a5",
            "66686569676874",
            "00",
            "6c7472616e73616374696f6e73",
            "81",
            "a5",
            "656e6f6e6365",
            "07",
            "66616d6f756e74",
            "1864",
            "6673656e646572",
            "6b6e6f76613173656e646572",
            "69726563697069656e74",
            "6e6e6f766131726563697069656e74",
            "6e736368656d615f76657273696f6e",
            "01",
            "6e736368656d615f76657273696f6e",
            "01",
            "7170726576696f75735f626c6f636b5f6964",
            "f6",
            "7674696d657374616d705f756e69785f7365636f6e6473",
            "01"
        );

        assert_eq!(actual, expected);
    }

    #[test]
    fn amount_above_u64_is_supported_by_cbor_bignum() {
        let mut tx = sample_transaction();
        tx.amount = u64::MAX as u128 + 1;

        let bytes = encode_transaction(&tx).unwrap();

        assert!(cbor2::validate_slice(&bytes).is_ok());
    }

    // Deterministic CBOR validation tests.

    #[test]
    fn deterministic_cbor_accepts_canonical_item() {
        assert!(validate_deterministic_cbor(&[0x01]).is_ok());
    }

    #[test]
    fn deterministic_cbor_accepts_canonical_map() {
        let bytes = [0xa2, 0x61, b'a', 0x02, 0x61, b'b', 0x01];

        assert!(validate_deterministic_cbor(&bytes).is_ok());
    }

    #[test]
    fn deterministic_cbor_rejects_truncated_item() {
        assert!(validate_deterministic_cbor(&[0x82, 0x01]).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_trailing_item() {
        assert!(validate_deterministic_cbor(&[0x01, 0x02]).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_non_minimal_integer() {
        assert!(validate_deterministic_cbor(&[0x18, 0x01]).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_unsorted_map_keys() {
        let bytes = [0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02];

        assert!(validate_deterministic_cbor(&bytes).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_duplicate_map_keys() {
        let bytes = [0xa2, 0x61, b'a', 0x01, 0x61, b'a', 0x02];

        assert!(validate_deterministic_cbor(&bytes).is_err());
    }

    #[test]
    fn encoded_transaction_passes_deterministic_validation() {
        let tx = sample_transaction();
        let bytes = encode_transaction(&tx).unwrap();

        assert!(validate_deterministic_cbor(&bytes).is_ok());
    }

    #[test]
    fn encoded_block_passes_deterministic_validation() {
        let block = Block {
            header: BlockHeader {
                height: 0,
                previous_block_id: None,
                timestamp_unix_seconds: 1,
            },
            transactions: vec![sample_transaction()],
        };

        let bytes = encode_block(&block).unwrap();

        assert!(validate_deterministic_cbor(&bytes).is_ok());
    }
}
