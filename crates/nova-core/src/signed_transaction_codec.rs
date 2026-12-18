//! Experimental deterministic CBOR codec for signed NOVA transactions.
//!
//! This module provides encoding, decoding and hashing for SignedTransaction.
//!
//! The wire format is experimental and is not yet part of a finalized
//! NOVA protocol specification.

use std::collections::BTreeMap;

use cbor2::Value;

use crate::decoding::decode_transaction_with_limits;
use crate::hashing::{hash_bytes_with_domain, Hash256, HashAlgorithm, HashDomain};
use crate::identity::{PublicKey, Signature};
use crate::resource_limits::{ResourceLimitError, ResourceLimits};
use crate::serialization::decode_deterministic_cbor_with_limits;
use crate::signed_transaction::{SignedTransaction, SignedTransactionError};
use crate::Transaction;

const SIGNED_TRANSACTION_SCHEMA_VERSION: u64 = 1;

const ABSOLUTE_MAX_CBOR_BYTES: usize = 4 * 1024 * 1024;
const ABSOLUTE_MAX_TRANSACTIONS_PER_BLOCK: usize = 10_000;
const ABSOLUTE_MAX_STRING_BYTES: usize = 64 * 1024;
const ABSOLUTE_MAX_CBOR_DEPTH: usize = 64;
const ABSOLUTE_MAX_COLLECTION_ITEMS: usize = 100_000;

fn effective_limits(caller_limits: &ResourceLimits) -> ResourceLimits {
    ResourceLimits {
        max_cbor_bytes: caller_limits.max_cbor_bytes.min(ABSOLUTE_MAX_CBOR_BYTES),
        max_transactions_per_block: caller_limits
            .max_transactions_per_block
            .min(ABSOLUTE_MAX_TRANSACTIONS_PER_BLOCK),
        max_string_bytes: caller_limits
            .max_string_bytes
            .min(ABSOLUTE_MAX_STRING_BYTES),
        max_cbor_depth: caller_limits.max_cbor_depth.min(ABSOLUTE_MAX_CBOR_DEPTH),
        max_collection_items: caller_limits
            .max_collection_items
            .min(ABSOLUTE_MAX_COLLECTION_ITEMS),
    }
}

fn default_limits() -> ResourceLimits {
    ResourceLimits {
        max_cbor_bytes: ABSOLUTE_MAX_CBOR_BYTES,
        max_transactions_per_block: ABSOLUTE_MAX_TRANSACTIONS_PER_BLOCK,
        max_string_bytes: ABSOLUTE_MAX_STRING_BYTES,
        max_cbor_depth: ABSOLUTE_MAX_CBOR_DEPTH,
        max_collection_items: ABSOLUTE_MAX_COLLECTION_ITEMS,
    }
}

fn codec_error(message: impl ToString) -> SignedTransactionError {
    SignedTransactionError::InvalidTransaction(message.to_string())
}

/// Encodes a signed transaction into deterministic CBOR.
pub fn encode_signed_transaction(
    signed_transaction: &SignedTransaction,
) -> Result<Vec<u8>, SignedTransactionError> {
    encode_signed_transaction_with_limits(signed_transaction, &default_limits())
}

/// Encodes a signed transaction using caller-provided resource limits.
pub fn encode_signed_transaction_with_limits(
    signed_transaction: &SignedTransaction,
    caller_limits: &ResourceLimits,
) -> Result<Vec<u8>, SignedTransactionError> {
    let limits = effective_limits(caller_limits);

    signed_transaction.verify_with_limits(&limits)?;

    let transaction_bytes =
        crate::serialization::encode_transaction(&signed_transaction.transaction)
            .map_err(codec_error)?;

    let transaction_value: Value = cbor2::from_slice(&transaction_bytes).map_err(codec_error)?;

    let value = Value::Map(vec![
        (
            Value::from("schema_version"),
            Value::from(SIGNED_TRANSACTION_SCHEMA_VERSION),
        ),
        (
            Value::from("network_id"),
            Value::Bytes(signed_transaction.network_id.to_vec()),
        ),
        (Value::from("transaction"), transaction_value),
        (
            Value::from("public_key"),
            Value::Bytes(signed_transaction.public_key.as_bytes().to_vec()),
        ),
        (
            Value::from("signature"),
            Value::Bytes(signed_transaction.signature.as_bytes().to_vec()),
        ),
    ]);

    let encoded_size = cbor2::serialized_size(&value).map_err(codec_error)?;
    let actual_size = usize::try_from(encoded_size).map_err(codec_error)?;

    if actual_size > limits.max_cbor_bytes {
        return Err(SignedTransactionError::ResourceLimit(
            ResourceLimitError::CborTooLarge {
                actual: actual_size,
                maximum: limits.max_cbor_bytes,
            },
        ));
    }

    let encoded = cbor2::to_canonical_vec(&value).map_err(codec_error)?;

    crate::serialization::validate_deterministic_cbor_with_limits(&encoded, &limits)
        .map_err(codec_error)?;

    Ok(encoded)
}

/// Decodes a deterministic CBOR signed transaction.
pub fn decode_signed_transaction(
    bytes: &[u8],
) -> Result<SignedTransaction, SignedTransactionError> {
    decode_signed_transaction_with_limits(bytes, &default_limits())
}

/// Decodes a signed transaction using caller-provided resource limits.
pub fn decode_signed_transaction_with_limits(
    bytes: &[u8],
    caller_limits: &ResourceLimits,
) -> Result<SignedTransaction, SignedTransactionError> {
    let limits = effective_limits(caller_limits);

    let value = decode_deterministic_cbor_with_limits(bytes, &limits).map_err(codec_error)?;

    let fields = extract_fields(&value)?;

    let schema_version = decode_u64_field(&fields, "schema_version")?;

    if schema_version != SIGNED_TRANSACTION_SCHEMA_VERSION {
        return Err(codec_error("unsupported signed transaction schema version"));
    }

    let network_id_bytes = decode_bytes_field(&fields, "network_id")?;

    let network_id: [u8; 32] = network_id_bytes
        .as_slice()
        .try_into()
        .map_err(|_| codec_error("network_id must contain exactly 32 bytes"))?;

    let public_key_bytes = decode_bytes_field(&fields, "public_key")?;

    let public_key_array: [u8; 32] = public_key_bytes
        .as_slice()
        .try_into()
        .map_err(|_| codec_error("public_key must contain exactly 32 bytes"))?;

    let public_key =
        PublicKey::from_bytes(public_key_array).map_err(SignedTransactionError::Identity)?;

    let signature_bytes = decode_bytes_field(&fields, "signature")?;

    let signature_array: [u8; 64] = signature_bytes
        .as_slice()
        .try_into()
        .map_err(|_| codec_error("signature must contain exactly 64 bytes"))?;

    let signature = Signature::from_bytes(signature_array);

    let transaction_value = fields
        .get("transaction")
        .ok_or_else(|| codec_error("missing transaction field"))?;

    let transaction_bytes = cbor2::to_canonical_vec(transaction_value).map_err(codec_error)?;

    let transaction: Transaction =
        decode_transaction_with_limits(&transaction_bytes, &limits).map_err(codec_error)?;

    let signed_transaction = SignedTransaction {
        network_id,
        transaction,
        public_key,
        signature,
    };

    signed_transaction.verify_with_limits(&limits)?;

    Ok(signed_transaction)
}

fn extract_fields(value: &Value) -> Result<BTreeMap<String, &Value>, SignedTransactionError> {
    let entries = match value {
        Value::Map(entries) => entries,
        _ => return Err(codec_error("signed transaction must be a CBOR map")),
    };

    let expected_fields = [
        "schema_version",
        "network_id",
        "transaction",
        "public_key",
        "signature",
    ];

    let mut fields = BTreeMap::new();

    for (key, value) in entries {
        let key = key
            .as_text()
            .ok_or_else(|| codec_error("signed transaction map keys must be text"))?;

        if !expected_fields.contains(&key) {
            return Err(codec_error(format!(
                "unknown signed transaction field: {key}"
            )));
        }

        if fields.insert(key.to_owned(), value).is_some() {
            return Err(codec_error(format!(
                "duplicate signed transaction field: {key}"
            )));
        }
    }

    for expected in expected_fields {
        if !fields.contains_key(expected) {
            return Err(codec_error(format!(
                "missing signed transaction field: {expected}"
            )));
        }
    }

    Ok(fields)
}

fn decode_u64_field(
    fields: &BTreeMap<String, &Value>,
    name: &str,
) -> Result<u64, SignedTransactionError> {
    let value = fields
        .get(name)
        .ok_or_else(|| codec_error(format!("missing field: {name}")))?;

    let integer = value
        .as_integer()
        .ok_or_else(|| codec_error(format!("field {name} must be an integer")))?;

    u64::try_from(integer)
        .map_err(|_| codec_error(format!("field {name} is outside the u64 range")))
}

fn decode_bytes_field(
    fields: &BTreeMap<String, &Value>,
    name: &str,
) -> Result<Vec<u8>, SignedTransactionError> {
    let value = fields
        .get(name)
        .ok_or_else(|| codec_error(format!("missing field: {name}")))?;

    value
        .as_bytes()
        .cloned()
        .ok_or_else(|| codec_error(format!("field {name} must be a CBOR byte string")))
}

/// Calculates a domain-separated hash of a signed transaction.
pub fn hash_signed_transaction_cbor(
    algorithm: HashAlgorithm,
    signed_transaction: &SignedTransaction,
) -> Result<Hash256, SignedTransactionError> {
    hash_signed_transaction_cbor_with_limits(algorithm, signed_transaction, &default_limits())
}

/// Calculates a domain-separated signed transaction hash with resource limits.
pub fn hash_signed_transaction_cbor_with_limits(
    algorithm: HashAlgorithm,
    signed_transaction: &SignedTransaction,
    limits: &ResourceLimits,
) -> Result<Hash256, SignedTransactionError> {
    let encoded = encode_signed_transaction_with_limits(signed_transaction, limits)?;

    hash_bytes_with_domain(algorithm, HashDomain::SignedTransaction, &encoded).map_err(codec_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::identity::Identity;

    fn sample_signed_transaction() -> SignedTransaction {
        let identity = Identity::from_secret_bytes([7u8; 32]);

        let transaction = Transaction {
            sender: identity.address(),
            recipient: crate::identity::Address::from_bytes([9u8; 32]),
            amount: 100,
            fee: crate::MINIMUM_FEE,
            nonce: 1,
        };

        SignedTransaction::sign(&identity, [1u8; 32], transaction).unwrap()
    }

    #[test]
    fn signed_transaction_round_trip_preserves_data() {
        let original = sample_signed_transaction();

        let encoded = encode_signed_transaction(&original).unwrap();
        let decoded = decode_signed_transaction(&encoded).unwrap();

        assert_eq!(decoded, original);
    }

    #[test]
    fn encoded_signed_transaction_is_deterministic() {
        let signed = sample_signed_transaction();

        let first = encode_signed_transaction(&signed).unwrap();
        let second = encode_signed_transaction(&signed).unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn decoder_rejects_truncated_input() {
        let signed = sample_signed_transaction();
        let mut encoded = encode_signed_transaction(&signed).unwrap();

        encoded.pop();

        assert!(decode_signed_transaction(&encoded).is_err());
    }

    #[test]
    fn decoder_rejects_empty_input() {
        assert!(decode_signed_transaction(&[]).is_err());
    }

    #[test]
    fn decoder_rejects_invalid_signature() {
        let signed = sample_signed_transaction();

        let mut value: Value =
            cbor2::from_slice(&encode_signed_transaction(&signed).unwrap()).unwrap();

        if let Value::Map(entries) = &mut value {
            for (key, field_value) in entries {
                if key.as_text() == Some("signature") {
                    *field_value = Value::Bytes(vec![0u8; 64]);
                }
            }
        }

        let encoded = cbor2::to_canonical_vec(&value).unwrap();

        assert!(decode_signed_transaction(&encoded).is_err());
    }

    #[test]
    fn decoder_rejects_invalid_network_id_length() {
        let signed = sample_signed_transaction();

        let mut value: Value =
            cbor2::from_slice(&encode_signed_transaction(&signed).unwrap()).unwrap();

        if let Value::Map(entries) = &mut value {
            for (key, field_value) in entries {
                if key.as_text() == Some("network_id") {
                    *field_value = Value::Bytes(vec![0u8; 31]);
                }
            }
        }

        let encoded = cbor2::to_canonical_vec(&value).unwrap();

        assert!(decode_signed_transaction(&encoded).is_err());
    }

    #[test]
    fn decoder_rejects_unknown_schema_version() {
        let signed = sample_signed_transaction();

        let mut value: Value =
            cbor2::from_slice(&encode_signed_transaction(&signed).unwrap()).unwrap();

        if let Value::Map(entries) = &mut value {
            for (key, field_value) in entries {
                if key.as_text() == Some("schema_version") {
                    *field_value = Value::from(999u64);
                }
            }
        }

        let encoded = cbor2::to_canonical_vec(&value).unwrap();

        assert!(decode_signed_transaction(&encoded).is_err());
    }

    #[test]
    fn encoder_rejects_invalid_signature_relationship() {
        let signed = sample_signed_transaction();
        let mut invalid = signed.clone();

        invalid.transaction.amount += 1;

        assert!(encode_signed_transaction(&invalid).is_err());
    }

    #[test]
    fn signed_transaction_hash_is_repeatable() {
        let signed = sample_signed_transaction();

        let first = hash_signed_transaction_cbor(HashAlgorithm::Sha256, &signed).unwrap();

        let second = hash_signed_transaction_cbor(HashAlgorithm::Sha256, &signed).unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn signed_transaction_hash_changes_when_network_changes() {
        let identity = Identity::from_secret_bytes([7u8; 32]);

        let transaction = Transaction {
            sender: identity.address(),
            recipient: crate::identity::Address::from_bytes([9u8; 32]),
            amount: 100,
            fee: crate::MINIMUM_FEE,
            nonce: 1,
        };

        let first_signed =
            SignedTransaction::sign(&identity, [1u8; 32], transaction.clone()).unwrap();

        let second_signed = SignedTransaction::sign(&identity, [2u8; 32], transaction).unwrap();

        let first = hash_signed_transaction_cbor(HashAlgorithm::Sha256, &first_signed).unwrap();

        let second = hash_signed_transaction_cbor(HashAlgorithm::Sha256, &second_signed).unwrap();

        assert_ne!(first, second);
    }

    #[test]
    fn decoder_respects_caller_cbor_limit() {
        let signed = sample_signed_transaction();
        let encoded = encode_signed_transaction(&signed).unwrap();

        let limits = ResourceLimits {
            max_cbor_bytes: encoded.len().saturating_sub(1),
            max_transactions_per_block: 10_000,
            max_string_bytes: 64 * 1024,
            max_cbor_depth: 64,
            max_collection_items: 100_000,
        };

        assert!(decode_signed_transaction_with_limits(&encoded, &limits).is_err());
    }
}
