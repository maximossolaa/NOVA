//! Experimental NOVA CBOR schema decoder.
//!
//! This module decodes experimental schema version 1.
//! It is not a finalized wire-protocol implementation.

use cbor2::Value;

use crate::block::BlockHash;
use crate::identity::{Address, PublicKey, Signature, ADDRESS_LENGTH};
use crate::resource_limits::ResourceLimits;
use crate::serialization::decode_deterministic_cbor_with_limits;
use crate::{Block, BlockHeader, Transaction};

const SCHEMA_VERSION: u64 = 1;

const MAX_DECODE_CBOR_BYTES: usize = 4 * 1024 * 1024;
const MAX_DECODE_TRANSACTIONS: usize = 10_000;
const MAX_DECODE_STRING_BYTES: usize = 64 * 1024;
const MAX_DECODE_NESTING_DEPTH: usize = 64;
const MAX_DECODE_COLLECTION_ITEMS: usize = 100_000;

const TRANSACTION_FIELDS: &[&str] = &[
    "schema_version",
    "sender",
    "recipient",
    "amount",
    "fee",
    "nonce",
];

const SIGNED_TRANSACTION_FIELDS: &[&str] =
    &["schema_version", "transaction", "public_key", "signature"];

const BLOCK_FIELDS: &[&str] = &[
    "schema_version",
    "height",
    "parent",
    "merkle_root",
    "state_root",
    "timestamp_unix_seconds",
    "transactions",
];

fn effective_limits(caller_limits: Option<&ResourceLimits>) -> ResourceLimits {
    let absolute = ResourceLimits {
        max_cbor_bytes: MAX_DECODE_CBOR_BYTES,
        max_transactions_per_block: MAX_DECODE_TRANSACTIONS,
        max_string_bytes: MAX_DECODE_STRING_BYTES,
        max_cbor_depth: MAX_DECODE_NESTING_DEPTH,
        max_collection_items: MAX_DECODE_COLLECTION_ITEMS,
    };

    match caller_limits {
        Some(caller) => ResourceLimits {
            max_cbor_bytes: caller.max_cbor_bytes.min(absolute.max_cbor_bytes),
            max_transactions_per_block: caller
                .max_transactions_per_block
                .min(absolute.max_transactions_per_block),
            max_string_bytes: caller.max_string_bytes.min(absolute.max_string_bytes),
            max_cbor_depth: caller.max_cbor_depth.min(absolute.max_cbor_depth),
            max_collection_items: caller
                .max_collection_items
                .min(absolute.max_collection_items),
        },
        None => absolute,
    }
}

fn read_argument(bytes: &[u8], position: &mut usize, additional: u8) -> Result<u64, String> {
    match additional {
        value @ 0..=23 => Ok(u64::from(value)),

        24 => {
            let byte = *bytes
                .get(*position)
                .ok_or_else(|| "truncated CBOR argument".to_owned())?;

            *position += 1;

            Ok(u64::from(byte))
        }

        25 => {
            let end = (*position)
                .checked_add(2)
                .ok_or_else(|| "CBOR position overflow".to_owned())?;

            let slice = bytes
                .get(*position..end)
                .ok_or_else(|| "truncated CBOR argument".to_owned())?;

            *position = end;

            Ok(u64::from(u16::from_be_bytes([slice[0], slice[1]])))
        }

        26 => {
            let end = (*position)
                .checked_add(4)
                .ok_or_else(|| "CBOR position overflow".to_owned())?;

            let slice = bytes
                .get(*position..end)
                .ok_or_else(|| "truncated CBOR argument".to_owned())?;

            *position = end;

            Ok(u64::from(u32::from_be_bytes([
                slice[0], slice[1], slice[2], slice[3],
            ])))
        }

        27 => {
            let end = (*position)
                .checked_add(8)
                .ok_or_else(|| "CBOR position overflow".to_owned())?;

            let slice = bytes
                .get(*position..end)
                .ok_or_else(|| "truncated CBOR argument".to_owned())?;

            *position = end;

            Ok(u64::from_be_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]))
        }

        _ => Err("indefinite or reserved CBOR argument".to_owned()),
    }
}

fn read_head(bytes: &[u8], position: &mut usize) -> Result<(u8, u64), String> {
    let initial = *bytes
        .get(*position)
        .ok_or_else(|| "unexpected end of CBOR input".to_owned())?;

    *position += 1;

    let major = initial >> 5;
    let additional = initial & 0x1f;

    let argument = read_argument(bytes, position, additional)?;

    Ok((major, argument))
}

fn checked_length(value: u64) -> Result<usize, String> {
    usize::try_from(value).map_err(|_| "CBOR length exceeds platform limits".to_owned())
}

fn skip_item_after_head(
    bytes: &[u8],
    position: &mut usize,
    major: u8,
    argument: u64,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_DECODE_NESTING_DEPTH {
        return Err("CBOR nesting depth exceeded".to_owned());
    }

    match major {
        0 | 1 => Ok(()),

        2 | 3 => {
            let length = checked_length(argument)?;

            let end = (*position)
                .checked_add(length)
                .ok_or_else(|| "CBOR position overflow".to_owned())?;

            if end > bytes.len() {
                return Err("truncated CBOR string".to_owned());
            }

            *position = end;

            Ok(())
        }

        4 => {
            let count = checked_length(argument)?;

            for _ in 0..count {
                skip_item(bytes, position, depth + 1)?;
            }

            Ok(())
        }

        5 => {
            let count = checked_length(argument)?;

            for _ in 0..count {
                skip_item(bytes, position, depth + 1)?;
                skip_item(bytes, position, depth + 1)?;
            }

            Ok(())
        }

        6 => skip_item(bytes, position, depth + 1),

        7 => Ok(()),

        _ => Err("invalid CBOR major type".to_owned()),
    }
}

fn skip_item(bytes: &[u8], position: &mut usize, depth: usize) -> Result<(), String> {
    let (major, argument) = read_head(bytes, position)?;

    skip_item_after_head(bytes, position, major, argument, depth)
}

/// Read a text map key.
///
/// The block schema requires text keys. Non-text keys are rejected.
fn read_map_key<'a>(bytes: &'a [u8], position: &mut usize) -> Result<&'a [u8], String> {
    let (major, argument) = read_head(bytes, position)?;

    if major != 3 {
        return Err("block schema map keys must be text strings".to_owned());
    }

    let length = checked_length(argument)?;

    let end = (*position)
        .checked_add(length)
        .ok_or_else(|| "CBOR position overflow".to_owned())?;

    let value = bytes
        .get(*position..end)
        .ok_or_else(|| "truncated CBOR map key".to_owned())?;

    *position = end;

    Ok(value)
}

/// Pre-scan a block's top-level map before invoking the CBOR decoder.
///
/// This identifies the transactions array length without constructing
/// a Value tree or allocating a transaction collection.
///
/// It also rejects duplicate transactions fields, non-text map keys,
/// and trailing bytes.
fn precheck_block_transaction_count(bytes: &[u8], limits: &ResourceLimits) -> Result<(), String> {
    if bytes.len() > limits.max_cbor_bytes {
        return Err("CBOR input exceeds configured byte limit".to_owned());
    }

    let mut position = 0;

    let (major, map_length) = read_head(bytes, &mut position)?;

    if major != 5 {
        return Err("expected a CBOR map for block".to_owned());
    }

    let map_length = checked_length(map_length)?;

    let mut transactions_found = false;

    for _ in 0..map_length {
        let key = read_map_key(bytes, &mut position)?;

        if key == b"transactions" {
            if transactions_found {
                return Err("duplicate schema field: transactions".to_owned());
            }

            transactions_found = true;

            let (value_major, value_argument) = read_head(bytes, &mut position)?;

            if value_major != 4 {
                return Err("field 'transactions' must be a CBOR array".to_owned());
            }

            let transaction_count = checked_length(value_argument)?;

            if transaction_count > limits.max_transactions_per_block {
                return Err("block exceeds configured transaction limit".to_owned());
            }

            skip_item_after_head(bytes, &mut position, value_major, value_argument, 1)?;
        } else {
            skip_item(bytes, &mut position, 1)?;
        }
    }

    if position != bytes.len() {
        return Err("trailing bytes after CBOR block".to_owned());
    }

    if !transactions_found {
        return Err("missing schema field: transactions".to_owned());
    }

    Ok(())
}

/// Decode a transaction using absolute experimental resource limits.
///
/// The returned Value has already passed structural and deterministic
/// CBOR validation. No second CBOR parse is performed.
pub fn decode_transaction(bytes: &[u8]) -> Result<Transaction, String> {
    let limits = effective_limits(None);

    let value: Value = decode_deterministic_cbor_with_limits(bytes, &limits)?;

    decode_transaction_value(&value)
}

/// Decode a block using absolute experimental resource limits.
///
/// The transaction count is checked before constructing the CBOR Value tree.
pub fn decode_block(bytes: &[u8]) -> Result<Block, String> {
    let limits = effective_limits(None);

    precheck_block_transaction_count(bytes, &limits)?;

    let value: Value = decode_deterministic_cbor_with_limits(bytes, &limits)?;

    decode_block_value(&value, &limits)
}

/// Decode a transaction using the caller's limits, capped by absolute limits.
pub fn decode_transaction_with_limits(
    bytes: &[u8],
    caller_limits: &ResourceLimits,
) -> Result<Transaction, String> {
    let limits = effective_limits(Some(caller_limits));

    let value: Value = decode_deterministic_cbor_with_limits(bytes, &limits)?;

    decode_transaction_value(&value)
}

/// Decode a block using the caller's limits, capped by absolute limits.
pub fn decode_block_with_limits(
    bytes: &[u8],
    caller_limits: &ResourceLimits,
) -> Result<Block, String> {
    let limits = effective_limits(Some(caller_limits));

    precheck_block_transaction_count(bytes, &limits)?;

    let value: Value = decode_deterministic_cbor_with_limits(bytes, &limits)?;

    decode_block_value(&value, &limits)
}

fn extract_fields<'a>(
    value: &'a Value,
    expected_fields: &[&str],
) -> Result<Vec<&'a Value>, String> {
    let map = value
        .as_map()
        .ok_or_else(|| "expected a CBOR map".to_owned())?;

    let mut fields: Vec<Option<&Value>> = vec![None; expected_fields.len()];

    for (key, field_value) in map {
        let key = key
            .as_text()
            .ok_or_else(|| "schema map keys must be text strings".to_owned())?;

        let position = expected_fields
            .iter()
            .position(|expected| *expected == key)
            .ok_or_else(|| format!("unknown schema field: {key}"))?;

        if fields[position].is_some() {
            return Err(format!("duplicate schema field: {key}"));
        }

        fields[position] = Some(field_value);
    }

    fields
        .into_iter()
        .zip(expected_fields.iter())
        .map(|(value, field_name)| {
            value.ok_or_else(|| format!("missing schema field: {field_name}"))
        })
        .collect()
}

fn decode_schema_version(value: &Value) -> Result<(), String> {
    let version = decode_u64(value, "schema_version")?;

    if version != SCHEMA_VERSION {
        return Err(format!("unsupported schema version: {version}"));
    }

    Ok(())
}

/// Decodes a fixed-width 32-byte address.
///
/// A byte string of any other length is rejected rather than padded or
/// truncated: an address of the wrong size is not a shorter or longer address,
/// it is a different value.
fn decode_address(value: &Value, field: &str) -> Result<Address, String> {
    let bytes = value
        .as_bytes()
        .ok_or_else(|| format!("field '{field}' must be a byte string"))?;

    let array: [u8; ADDRESS_LENGTH] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("field '{field}' must be exactly {ADDRESS_LENGTH} bytes"))?;

    Ok(Address::from_bytes(array))
}

/// Decodes a 32-byte hash field, rejecting any other length.
///
/// Same reasoning as [`decode_address`]: a hash of the wrong size is a
/// different value, not a shorter or longer one.
fn decode_hash_bytes(value: &Value, field: &str) -> Result<[u8; 32], String> {
    let bytes = value
        .as_bytes()
        .ok_or_else(|| format!("field '{field}' must be a byte string"))?;

    bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("field '{field}' must be exactly 32 bytes"))
}

/// Decodes the optional parent hash.
///
/// `null` means "no parent", which is only valid for a genesis block; the block
/// structure check enforces that. Text is rejected: a parent is a hash, and a
/// block that could carry any string as its parent could claim any ancestry.
fn decode_parent(value: &Value) -> Result<Option<BlockHash>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Bytes(_) => {
            decode_hash_bytes(value, "parent").map(|bytes| Some(BlockHash::from_bytes(bytes)))
        }
        _ => Err("field 'parent' must be a 32-byte byte string or null".to_owned()),
    }
}

fn decode_u64(value: &Value, field: &str) -> Result<u64, String> {
    let integer = value
        .as_integer()
        .ok_or_else(|| format!("field '{field}' must be an unsigned integer"))?;

    u64::try_from(integer).map_err(|_| format!("field '{field}' is outside the u64 range"))
}

fn decode_u128(value: &Value, field: &str) -> Result<u128, String> {
    u128::try_from(value.clone()).map_err(|_| format!("field '{field}' must be a valid u128"))
}

fn decode_transaction_value(value: &Value) -> Result<Transaction, String> {
    decode_transaction_value_with_kind(value, true)
}

/// Decodes a transaction, optionally applying the transfer rule.
///
/// The transfer rule (sender and recipient differ) is a statement about
/// transfers, not about the shape of the object. A genesis body is an
/// allocation, which credits its own sender, so the rule is applied where the
/// kind of entry is known instead of inside the decoder — a decoder that refuses
/// a shape cannot be used to read the allocation that starts a chain.
fn decode_transaction_value_with_kind(
    value: &Value,
    is_transfer: bool,
) -> Result<Transaction, String> {
    let fields = extract_fields(value, TRANSACTION_FIELDS)?;

    decode_schema_version(fields[0])?;

    let transaction = Transaction {
        sender: decode_address(fields[1], "sender")?,
        recipient: decode_address(fields[2], "recipient")?,
        amount: decode_u128(fields[3], "amount")?,
        fee: decode_u128(fields[4], "fee")?,
        nonce: decode_u64(fields[5], "nonce")?,
    };

    if is_transfer {
        transaction
            .validate_structure()
            .map_err(|error| error.to_string())?;
    }

    Ok(transaction)
}

/// Decodes a byte string of exactly `N` bytes.
fn decode_bytes_fixed<const N: usize>(value: &Value, field: &str) -> Result<[u8; N], String> {
    let bytes = value
        .as_bytes()
        .ok_or_else(|| format!("field '{field}' must be a byte string"))?;

    bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("field '{field}' must be exactly {N} bytes"))
}

fn decode_signed_transaction_value(
    value: &Value,
) -> Result<crate::signed_transaction::SignedTransaction, String> {
    let fields = extract_fields(value, SIGNED_TRANSACTION_FIELDS)?;

    decode_schema_version(fields[0])?;

    // Shape only: whether this entry is a transfer or a genesis allocation is
    // decided by the block that carries it, not by the entry alone.
    let transaction = decode_transaction_value_with_kind(fields[1], false)?;

    let public_key = PublicKey::from_bytes(decode_bytes_fixed(fields[2], "public_key")?)
        .map_err(|error| error.to_string())?;

    let signature = Signature::from_bytes(decode_bytes_fixed(fields[3], "signature")?);

    let signed = crate::signed_transaction::SignedTransaction {
        network_id: [0u8; 32],
        transaction,
        public_key,
        signature,
    };

    Ok(signed)
}

fn decode_block_value(value: &Value, limits: &ResourceLimits) -> Result<Block, String> {
    decode_block_value_on(value, limits, &[0u8; 32])
}

/// Decodes a block body whose transactions were signed for `network_id`.
///
/// The network id is not in the body — it is in the signature that carries it —
/// but an allocation signature is computed over it, so a genesis cannot be read
/// without knowing which chain it belongs to.
pub(crate) fn decode_block_value_on(
    value: &Value,
    limits: &ResourceLimits,
    network_id: &[u8; 32],
) -> Result<Block, String> {
    let fields = extract_fields(value, BLOCK_FIELDS)?;

    decode_schema_version(fields[0])?;

    let height = decode_u64(fields[1], "height")?;

    let parent = decode_parent(fields[2])?;

    let merkle_root = decode_hash_bytes(fields[3], "merkle_root")?;

    let state_root = decode_hash_bytes(fields[4], "state_root")?;

    let timestamp_unix_seconds = decode_u64(fields[5], "timestamp_unix_seconds")?;

    let transaction_values = fields[6]
        .as_array()
        .ok_or_else(|| "field 'transactions' must be a CBOR array".to_owned())?;

    if transaction_values.len() > limits.max_transactions_per_block {
        return Err("block exceeds configured transaction limit".to_owned());
    }

    let mut transactions = Vec::with_capacity(transaction_values.len());

    // A genesis body is signed as an allocation and every other body as a
    // transfer, so the reader has to know which body it is reading. The decoder
    // decides the shape and this decides the rule: leaving every entry as a
    // transfer would make an honest genesis unreadable by the node that wrote it.
    let genesis = height == 0 && parent.is_none();

    for transaction_value in transaction_values {
        let mut signed = decode_signed_transaction_value(transaction_value)?;
        signed.network_id = *network_id;

        transactions.push(if genesis {
            signed.as_allocation().map_err(|error| error.to_string())?
        } else {
            signed
        });
    }

    let block = Block {
        header: BlockHeader {
            height,
            parent,
            merkle_root,
            state_root,
            timestamp_unix_seconds,
        },
        transactions,
    };

    block
        .validate_structure()
        .map_err(|error| error.to_string())?;

    Ok(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::serialization::{encode_block, encode_transaction};

    fn sample_signed_transaction() -> crate::signed_transaction::SignedTransaction {
        crate::test_support::signed_transfer(1, 2, 100, 1)
    }

    fn sample_transaction() -> Transaction {
        Transaction {
            sender: Address::from_bytes([1u8; 32]),
            recipient: Address::from_bytes([2u8; 32]),
            amount: 100,
            fee: crate::MINIMUM_FEE,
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
            transactions: vec![sample_signed_transaction()],
        }
    }

    fn encode_value(value: &Value) -> Vec<u8> {
        cbor2::to_canonical_vec(value).unwrap()
    }

    fn permissive_caller_limits() -> ResourceLimits {
        ResourceLimits {
            max_cbor_bytes: usize::MAX,
            max_transactions_per_block: usize::MAX,
            max_string_bytes: usize::MAX,
            max_cbor_depth: usize::MAX,
            max_collection_items: usize::MAX,
        }
    }

    fn block_value_with_transactions(transactions: Vec<Value>) -> Value {
        Value::Map(vec![
            (Value::from("schema_version"), Value::from(1u64)),
            (Value::from("height"), Value::from(1u64)),
            (Value::from("parent"), Value::Null),
            (Value::from("merkle_root"), Value::Bytes(vec![4u8; 32])),
            (
                Value::from("timestamp_unix_seconds"),
                Value::from(1_700_000_000u64),
            ),
            (Value::from("transactions"), Value::Array(transactions)),
        ])
    }

    fn transaction_value() -> Value {
        Value::Map(vec![
            (Value::from("schema_version"), Value::from(1u64)),
            (
                Value::from("sender"),
                Value::from(vec![1u8; ADDRESS_LENGTH]),
            ),
            (
                Value::from("recipient"),
                Value::from(vec![2u8; ADDRESS_LENGTH]),
            ),
            (Value::from("amount"), Value::from(100u64)),
            (Value::from("nonce"), Value::from(1u64)),
        ])
    }

    #[test]
    fn decodes_transaction_round_trip() {
        let transaction = sample_transaction();
        let bytes = encode_transaction(&transaction).unwrap();

        assert_eq!(decode_transaction(&bytes).unwrap(), transaction);
    }

    #[test]
    fn decodes_block_round_trip() {
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        assert_eq!(decode_block(&bytes).unwrap(), block);
    }

    #[test]
    fn rejects_transaction_with_unknown_field() {
        let mut value = transaction_value();

        if let Value::Map(ref mut map) = value {
            map.push((Value::from("unexpected"), Value::from(7u64)));
        }

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_transaction_with_missing_field() {
        let value = Value::Map(vec![
            (Value::from("schema_version"), Value::from(1u64)),
            (
                Value::from("sender"),
                Value::from(vec![1u8; ADDRESS_LENGTH]),
            ),
            (
                Value::from("recipient"),
                Value::from(vec![2u8; ADDRESS_LENGTH]),
            ),
            (Value::from("amount"), Value::from(100u64)),
        ]);

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_transaction_with_duplicate_field() {
        let value = Value::Map(vec![
            (Value::from("schema_version"), Value::from(1u64)),
            (
                Value::from("sender"),
                Value::from(vec![1u8; ADDRESS_LENGTH]),
            ),
            (
                Value::from("recipient"),
                Value::from(vec![2u8; ADDRESS_LENGTH]),
            ),
            (Value::from("amount"), Value::from(100u64)),
            (Value::from("nonce"), Value::from(1u64)),
            (Value::from("nonce"), Value::from(2u64)),
        ]);

        assert!(decode_transaction(&cbor2::to_vec(&value).unwrap()).is_err());
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let mut value = transaction_value();

        if let Value::Map(ref mut map) = value {
            map[0].1 = Value::from(2u64);
        }

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_wrong_field_type() {
        let mut value = transaction_value();

        if let Value::Map(ref mut map) = value {
            map[1].1 = Value::from(123u64);
        }

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn decodes_u128_maximum_amount() {
        let transaction = Transaction {
            amount: u128::MAX,
            fee: crate::MINIMUM_FEE,
            ..sample_transaction()
        };

        let bytes = encode_transaction(&transaction).unwrap();

        assert_eq!(decode_transaction(&bytes).unwrap().amount, u128::MAX);
    }

    #[test]
    fn rejects_zero_amount() {
        let mut value = transaction_value();

        if let Value::Map(ref mut map) = value {
            map[3].1 = Value::from(0u64);
        }

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_block_with_wrong_transactions_type() {
        let value = Value::Map(vec![
            (Value::from("schema_version"), Value::from(1u64)),
            (Value::from("height"), Value::from(1u64)),
            (Value::from("parent"), Value::Bytes(vec![3u8; 32])),
            (Value::from("merkle_root"), Value::Bytes(vec![4u8; 32])),
            (
                Value::from("timestamp_unix_seconds"),
                Value::from(1_700_000_000u64),
            ),
            (Value::from("transactions"), Value::from("not-an-array")),
        ]);

        assert!(decode_block(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_input_above_absolute_byte_limit() {
        let bytes = vec![0u8; MAX_DECODE_CBOR_BYTES + 1];

        assert!(decode_transaction(&bytes).is_err());
    }

    #[test]
    fn caller_cannot_raise_absolute_byte_limit() {
        let bytes = vec![0u8; MAX_DECODE_CBOR_BYTES + 1];

        assert!(decode_transaction_with_limits(&bytes, &permissive_caller_limits()).is_err());
    }

    #[test]
    fn caller_can_apply_stricter_byte_limit() {
        let bytes = encode_transaction(&sample_transaction()).unwrap();

        let limits = ResourceLimits {
            max_cbor_bytes: 1,
            ..permissive_caller_limits()
        };

        assert!(decode_transaction_with_limits(&bytes, &limits).is_err());
    }

    #[test]
    fn effective_limits_never_exceed_absolute_limits() {
        let limits = effective_limits(Some(&permissive_caller_limits()));

        assert_eq!(limits.max_cbor_bytes, MAX_DECODE_CBOR_BYTES);
        assert_eq!(limits.max_transactions_per_block, MAX_DECODE_TRANSACTIONS);
        assert_eq!(limits.max_string_bytes, MAX_DECODE_STRING_BYTES);
        assert_eq!(limits.max_cbor_depth, MAX_DECODE_NESTING_DEPTH);
        assert_eq!(limits.max_collection_items, MAX_DECODE_COLLECTION_ITEMS);
    }

    #[test]
    fn effective_limits_preserve_stricter_caller_limits() {
        let caller = ResourceLimits {
            max_cbor_bytes: 1024,
            max_transactions_per_block: 100,
            max_string_bytes: 512,
            max_cbor_depth: 16,
            max_collection_items: 500,
        };

        let limits = effective_limits(Some(&caller));

        assert_eq!(limits.max_cbor_bytes, 1024);
        assert_eq!(limits.max_transactions_per_block, 100);
        assert_eq!(limits.max_string_bytes, 512);
        assert_eq!(limits.max_cbor_depth, 16);
        assert_eq!(limits.max_collection_items, 500);
    }

    #[test]
    fn precheck_rejects_transaction_count_above_caller_limit() {
        let bytes = encode_value(&block_value_with_transactions(vec![
            transaction_value(),
            transaction_value(),
        ]));

        let limits = ResourceLimits {
            max_transactions_per_block: 1,
            ..permissive_caller_limits()
        };

        assert!(
            precheck_block_transaction_count(&bytes, &effective_limits(Some(&limits))).is_err()
        );
    }

    #[test]
    fn precheck_accepts_transaction_count_at_caller_limit() {
        let bytes = encode_value(&block_value_with_transactions(vec![transaction_value()]));

        let limits = ResourceLimits {
            max_transactions_per_block: 1,
            ..permissive_caller_limits()
        };

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(Some(&limits))).is_ok());
    }

    #[test]
    fn rejects_address_of_wrong_length() {
        // A 31-byte sender must be refused rather than padded to 32: a short
        // address is a different value, not a prefix of a longer one.
        let mut value = transaction_value();

        if let Value::Map(fields) = &mut value {
            for (key, field_value) in fields.iter_mut() {
                if key.as_text() == Some("sender") {
                    *field_value = Value::from(vec![7u8; ADDRESS_LENGTH - 1]);
                }
            }
        }

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_address_as_text() {
        // The wire format is bytes. Accepting the `nova:...` spelling here would
        // reintroduce two encodings of the same address.
        let mut value = transaction_value();

        if let Value::Map(fields) = &mut value {
            for (key, field_value) in fields.iter_mut() {
                if key.as_text() == Some("sender") {
                    *field_value = Value::from("nova:alice");
                }
            }
        }

        assert!(decode_transaction(&encode_value(&value)).is_err());
    }

    #[test]
    fn rejects_block_above_absolute_transaction_limit() {
        let transactions = vec![transaction_value(); MAX_DECODE_TRANSACTIONS + 1];

        let bytes = encode_value(&block_value_with_transactions(transactions));

        assert!(decode_block(&bytes).is_err());
    }

    #[test]
    fn rejects_truncated_precheck_input() {
        let bytes = [
            0xa1, 0x6b, b't', b'r', b'a', b'n', b's', b'a', b'c', b't', b'i', b'o', b'n', b's',
        ];

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());
    }

    #[test]
    fn precheck_rejects_duplicate_transactions_field() {
        let value = Value::Map(vec![
            (Value::from("transactions"), Value::Array(vec![])),
            (Value::from("transactions"), Value::Array(vec![])),
        ]);

        let bytes = cbor2::to_vec(&value).unwrap();

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());
    }

    #[test]
    fn precheck_rejects_non_text_map_key() {
        let value = Value::Map(vec![(Value::from(1u64), Value::Array(vec![]))]);

        let bytes = cbor2::to_vec(&value).unwrap();

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());
    }

    #[test]
    fn precheck_rejects_trailing_bytes() {
        let mut bytes = encode_block(&sample_block()).unwrap();

        bytes.push(0x00);

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());

        assert!(decode_block(&bytes).is_err());
    }

    #[test]
    fn precheck_rejects_truncated_array() {
        let bytes = [
            0xa1, 0x6b, b't', b'r', b'a', b'n', b's', b'a', b'c', b't', b'i', b'o', b'n', b's',
            0x81,
        ];

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());
    }

    #[test]
    fn precheck_rejects_truncated_map_value() {
        let bytes = [0xa1, 0x64, b't', b'e', b's', b't'];

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());
    }

    #[test]
    fn precheck_rejects_excessive_nesting() {
        let mut bytes = vec![0xa1];

        bytes.extend_from_slice(&[0x61, b'x']);

        bytes.extend(std::iter::repeat_n(0x81, MAX_DECODE_NESTING_DEPTH + 2));

        bytes.push(0x00);

        assert!(precheck_block_transaction_count(&bytes, &effective_limits(None)).is_err());
    }
}
