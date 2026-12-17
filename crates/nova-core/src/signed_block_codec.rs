//! Experimental deterministic-CBOR codec for signed blocks.
//!
//! A signed block has to be storable and transportable as bytes, and those bytes
//! have to decode to exactly the block that was signed. This module is the only
//! place that knows the wire shape, so a change to it is a change of format and
//! belongs in its own commit with its own version.
//!
//! Every byte string is encoded with `serialize_bytes`, never as a sequence of
//! integers: serde would render a `&[u8]` as an array, which is both larger and
//! a different type to a reader expecting a byte string.
//!
//! This is not a finalized NOVA protocol specification.

use std::collections::BTreeMap;

use cbor2::Value;
use serde::{Serialize, Serializer};

use crate::block::BlockHash;
use crate::decoding::decode_block_with_limits;
use crate::identity::{PublicKey, Signature};
use crate::resource_limits::ResourceLimits;
use crate::serialization::decode_deterministic_cbor_with_limits;
use crate::signed_block::SignedBlock;

/// Schema version of the signed block wire format.
pub const SIGNED_BLOCK_WIRE_VERSION: u64 = 1;

/// Absolute safety ceiling for a signed block document.
const ABSOLUTE_MAX_CBOR_BYTES: usize = 16 * 1024 * 1024;

/// Absolute ceiling for transactions in a stored block.
const ABSOLUTE_MAX_TRANSACTIONS_PER_BLOCK: usize = 100_000;

/// Absolute ceiling for a text string inside a signed block document.
const ABSOLUTE_MAX_STRING_BYTES: usize = 64 * 1024;

/// Absolute ceiling for CBOR nesting depth.
const ABSOLUTE_MAX_CBOR_DEPTH: usize = 64;

/// Absolute ceiling for collection items across the document.
const ABSOLUTE_MAX_COLLECTION_ITEMS: usize = 1_000_000;

/// A byte slice that serialises as a CBOR byte string.
struct ByteString<'a>(&'a [u8]);

impl Serialize for ByteString<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0)
    }
}

#[derive(Serialize)]
struct SignedBlockWire<'a> {
    schema_version: u64,
    network_id: ByteString<'a>,
    producer: ByteString<'a>,
    signature: ByteString<'a>,
    parent: Option<ByteString<'a>>,
    block: BlockWire<'a>,
}

/// The block as it appears inside a signed block.
///
/// Mirrors the flat field layout of the block wire format, rather than
/// serialising `Block` directly or nesting a `header` map: a nested map would be
/// a second block format, and two formats for one object is two chances to
/// disagree about what a block is. The round-trip tests enforce that this stays
/// in step with [`crate::serialization::encode_block`].
#[derive(Serialize)]
struct BlockWire<'a> {
    schema_version: u64,
    height: u64,
    parent: Option<ByteString<'a>>,
    merkle_root: ByteString<'a>,
    state_root: ByteString<'a>,
    timestamp_unix_seconds: u64,
    transactions: Vec<TransactionWire<'a>>,
}

#[derive(Serialize)]
struct TransactionWire<'a> {
    schema_version: u64,
    sender: ByteString<'a>,
    recipient: ByteString<'a>,
    amount: u128,
    nonce: u64,
}

fn limits() -> ResourceLimits {
    ResourceLimits {
        max_cbor_bytes: ABSOLUTE_MAX_CBOR_BYTES,
        max_transactions_per_block: ABSOLUTE_MAX_TRANSACTIONS_PER_BLOCK,
        max_string_bytes: ABSOLUTE_MAX_STRING_BYTES,
        max_cbor_depth: ABSOLUTE_MAX_CBOR_DEPTH,
        max_collection_items: ABSOLUTE_MAX_COLLECTION_ITEMS,
    }
}

fn codec_error(message: impl ToString) -> String {
    message.to_string()
}

/// Encodes a signed block into deterministic CBOR.
pub fn encode_signed_block(signed: &SignedBlock) -> Result<Vec<u8>, String> {
    let wire = SignedBlockWire {
        schema_version: SIGNED_BLOCK_WIRE_VERSION,
        network_id: ByteString(&signed.network_id),
        producer: ByteString(signed.producer.as_bytes()),
        signature: ByteString(signed.signature.as_bytes()),
        parent: signed
            .parent
            .as_ref()
            .map(|hash| ByteString(hash.as_bytes())),
        block: BlockWire {
            schema_version: crate::serialization::SCHEMA_VERSION,
            height: signed.block.header.height,
            parent: signed
                .block
                .header
                .parent
                .as_ref()
                .map(|hash| ByteString(hash.as_bytes())),
            merkle_root: ByteString(&signed.block.header.merkle_root),
            state_root: ByteString(&signed.block.header.state_root),
            timestamp_unix_seconds: signed.block.header.timestamp_unix_seconds,
            transactions: signed
                .block
                .transactions
                .iter()
                .map(|transaction| TransactionWire {
                    schema_version: crate::serialization::SCHEMA_VERSION,
                    sender: ByteString(transaction.sender.as_bytes()),
                    recipient: ByteString(transaction.recipient.as_bytes()),
                    amount: transaction.amount,
                    nonce: transaction.nonce,
                })
                .collect(),
        },
    };

    cbor2::to_canonical_vec(&wire).map_err(codec_error)
}

/// Decodes a signed block from deterministic CBOR.
///
/// The result is verified before it is returned: a decoded block whose signature
/// does not hold is not a block, and handing one back would push the check onto
/// every caller.
pub fn decode_signed_block(bytes: &[u8]) -> Result<SignedBlock, String> {
    decode_signed_block_with_limits(bytes, &limits())
}

/// Decodes a signed block under limits chosen by the caller.
///
/// The limits a store uses when reading its own disk and the limits a peer is
/// allowed when sending a block are not the same thing: a node should keep its
/// own blocks whatever size it once accepted, and should not let a stranger
/// dictate how much memory to spend. The format is identical; only the budget
/// differs, which is why this is a parameter and not a second decoder.
pub fn decode_signed_block_with_limits(
    bytes: &[u8],
    limits: &ResourceLimits,
) -> Result<SignedBlock, String> {
    let value: Value = decode_deterministic_cbor_with_limits(bytes, limits)?;

    let fields = extract_fields(&value)?;

    let schema_version = decode_u64_field(&fields, "schema_version")?;

    if schema_version != SIGNED_BLOCK_WIRE_VERSION {
        return Err(format!(
            "unsupported signed block schema version {schema_version}"
        ));
    }

    let network_id = decode_fixed::<32>(&fields, "network_id")?;

    let producer = PublicKey::from_bytes(decode_fixed::<32>(&fields, "producer")?)
        .map_err(|error| error.to_string())?;

    let signature = Signature::from_bytes(decode_fixed::<64>(&fields, "signature")?);

    let parent = match fields.get("parent") {
        Some(Value::Null) | None => None,
        Some(Value::Bytes(_)) => Some(BlockHash::from_bytes(decode_fixed::<32>(
            &fields, "parent",
        )?)),
        Some(_) => return Err("field 'parent' must be a 32-byte byte string or null".to_string()),
    };

    let block_value = fields
        .get("block")
        .ok_or_else(|| "missing field 'block'".to_string())?;

    // The block is re-encoded and handed to the block decoder so that the block
    // has exactly one decoder. Two decoders for one format is two chances to
    // disagree about what a block is.
    let block_bytes = cbor2::to_canonical_vec(block_value).map_err(codec_error)?;
    let block = decode_block_with_limits(&block_bytes, limits).map_err(codec_error)?;

    let signed = SignedBlock {
        block,
        network_id,
        producer,
        signature,
        parent,
    };

    // The two parent fields must agree before anything is verified: a stored
    // block that names two ancestries is not a block this node can reason about.
    if signed.block.header.parent != signed.parent {
        return Err(format!(
            "header parent {:?} disagrees with the signed parent {parent:?}",
            signed.block.header.parent
        ));
    }

    signed
        .verify_signature(crate::hashing::HashAlgorithm::Blake3)
        .map_err(|error| error.to_string())?;

    Ok(signed)
}

fn extract_fields(value: &Value) -> Result<BTreeMap<String, &Value>, String> {
    let entries = match value {
        Value::Map(entries) => entries,
        _ => return Err("signed block must be a CBOR map".to_string()),
    };

    let expected = [
        "schema_version",
        "network_id",
        "producer",
        "signature",
        "parent",
        "block",
    ];

    let mut fields = BTreeMap::new();

    for (key, value) in entries {
        let key = match key {
            Value::Text(text) => text.clone(),
            _ => return Err("signed block map keys must be text".to_string()),
        };

        if !expected.contains(&key.as_str()) {
            return Err(format!("unexpected field '{key}'"));
        }

        if fields.insert(key.clone(), value).is_some() {
            return Err(format!("duplicate field '{key}'"));
        }
    }

    for name in expected {
        if !fields.contains_key(name) {
            return Err(format!("missing field '{name}'"));
        }
    }

    Ok(fields)
}

fn decode_u64_field(fields: &BTreeMap<String, &Value>, name: &str) -> Result<u64, String> {
    let value = fields
        .get(name)
        .ok_or_else(|| format!("missing field '{name}'"))?;

    let integer = value
        .as_integer()
        .ok_or_else(|| format!("field '{name}' must be an unsigned integer"))?;

    u64::try_from(integer).map_err(|_| format!("field '{name}' is outside the u64 range"))
}

fn decode_fixed<const N: usize>(
    fields: &BTreeMap<String, &Value>,
    name: &str,
) -> Result<[u8; N], String> {
    let value = fields
        .get(name)
        .ok_or_else(|| format!("missing field '{name}'"))?;

    let bytes = value
        .as_bytes()
        .ok_or_else(|| format!("field '{name}' must be a byte string"))?;

    bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("field '{name}' must be exactly {N} bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::HashAlgorithm;
    use crate::identity::{Address, Identity};
    use crate::merkle::merkle_root;
    use crate::state::State;
    use crate::state_root::state_root;
    use crate::{Block, BlockHeader, Transaction};

    const NETWORK: [u8; 32] = [8u8; 32];
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn identity() -> Identity {
        Identity::from_secret_bytes([41u8; 32])
    }

    fn signed_block(height: u64, amount: u128) -> SignedBlock {
        let mut block = Block {
            header: BlockHeader {
                height,
                parent: (height > 0).then(|| BlockHash::from_bytes([6u8; 32])),
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000 + height,
            },
            transactions: vec![Transaction {
                sender: Address::from_bytes([1u8; 32]),
                recipient: Address::from_bytes([2u8; 32]),
                amount,
                nonce: height + 1,
            }],
        };

        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();
        block.header.state_root = state_root(ALGORITHM, &State::new()).unwrap();

        let parent = block.header.parent;
        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block, parent).unwrap()
    }

    #[test]
    fn round_trips() {
        let original = signed_block(0, 100);
        let bytes = encode_signed_block(&original).unwrap();
        let decoded = decode_signed_block(&bytes).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn round_trips_a_block_with_a_parent() {
        let mut block = Block {
            header: BlockHeader {
                height: 1,
                parent: Some(BlockHash::from_bytes([5u8; 32])),
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_001,
            },
            transactions: vec![Transaction {
                sender: Address::from_bytes([1u8; 32]),
                recipient: Address::from_bytes([2u8; 32]),
                amount: 50,
                nonce: 1,
            }],
        };
        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();

        let original = SignedBlock::sign(
            ALGORITHM,
            &identity(),
            NETWORK,
            block,
            Some(BlockHash::from_bytes([5u8; 32])),
        )
        .unwrap();

        let bytes = encode_signed_block(&original).unwrap();
        let decoded = decode_signed_block(&bytes).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn encoding_is_deterministic() {
        let original = signed_block(0, 100);
        assert_eq!(
            encode_signed_block(&original).unwrap(),
            encode_signed_block(&original).unwrap()
        );
    }

    #[test]
    fn addresses_are_byte_strings_not_integer_arrays() {
        // serde renders `&[u8]` as an array of integers by default, which is
        // larger and a different CBOR type. The newtype exists to prevent it.
        let original = signed_block(0, 100);
        let bytes = encode_signed_block(&original).unwrap();
        let value: Value = decode_deterministic_cbor_with_limits(&bytes, &limits()).unwrap();

        let Value::Map(entries) = value else {
            panic!("signed block must encode as a map");
        };

        let producer = entries
            .iter()
            .find(|(key, _)| key == &Value::from("producer"))
            .map(|(_, value)| value)
            .expect("producer field");

        assert!(
            matches!(producer, Value::Bytes(_)),
            "producer must be a byte string"
        );
    }

    #[test]
    fn rejects_a_tampered_signature() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            for (key, entry) in entries.iter_mut() {
                if key == &Value::from("signature") {
                    if let Value::Bytes(ref mut bytes) = entry {
                        bytes[0] ^= 0xFF;
                    }
                }
            }
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }

    #[test]
    fn rejects_a_tampered_block_body() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            for (key, entry) in entries.iter_mut() {
                if key == &Value::from("block") {
                    if let Value::Map(ref mut block_fields) = entry {
                        for (block_key, block_entry) in block_fields.iter_mut() {
                            if block_key == &Value::from("height") {
                                *block_entry = Value::from(7u64);
                            }
                        }
                    }
                }
            }
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }

    #[test]
    fn rejects_an_unknown_field() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            entries.push((Value::from("extra"), Value::from(1u64)));
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }

    #[test]
    fn rejects_a_missing_field() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            entries.retain(|(key, _)| key != &Value::from("parent"));
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }

    #[test]
    fn rejects_a_wrong_schema_version() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            for (key, entry) in entries.iter_mut() {
                if key == &Value::from("schema_version") {
                    *entry = Value::from(99u64);
                }
            }
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }

    #[test]
    fn rejects_a_block_whose_two_parents_disagree() {
        let original = signed_block(1, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            for (key, entry) in entries.iter_mut() {
                if key == &Value::from("parent") {
                    *entry = Value::Bytes(vec![7u8; 32]);
                }
            }
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }

    #[test]
    fn rejects_a_truncated_document() {
        let bytes = encode_signed_block(&signed_block(0, 100)).unwrap();

        for length in [0, 1, bytes.len() / 2] {
            assert!(decode_signed_block(&bytes[..length]).is_err());
        }
    }

    #[test]
    fn rejects_a_producer_of_the_wrong_length() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original).unwrap(),
            &limits(),
        )
        .unwrap();

        if let Value::Map(ref mut entries) = value {
            for (key, entry) in entries.iter_mut() {
                if key == &Value::from("producer") {
                    *entry = Value::Bytes(vec![1u8; 31]);
                }
            }
        }

        let bytes = cbor2::to_canonical_vec(&value).unwrap();
        assert!(decode_signed_block(&bytes).is_err());
    }
}
