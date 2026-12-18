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
use crate::identity::{PublicKey, Signature};
use crate::resource_limits::ResourceLimits;
use crate::serialization::{decode_deterministic_cbor_with_limits, SignedTransactionWire};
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
    /// The hash algorithm the signature covers.
    ///
    /// Without it, a reader has to guess, and a reader that guesses wrong refuses
    /// every honest block produced under the other algorithm. The algorithm is
    /// inside the signing preimage, so naming it here does not weaken anything:
    /// changing it breaks the signature.
    hash_algorithm: u64,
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
    transactions: Vec<SignedTransactionWire<'a>>,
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

/// Encodes a signed block into deterministic CBOR under `algorithm`.
///
/// The algorithm is a parameter because it is what the signature covers, and the
/// signature does not name it: a block signed under one algorithm and encoded as
/// another would be a block whose signature nothing can verify.
pub fn encode_signed_block(
    signed: &SignedBlock,
    algorithm: crate::hashing::HashAlgorithm,
) -> Result<Vec<u8>, String> {
    let wire = SignedBlockWire {
        schema_version: SIGNED_BLOCK_WIRE_VERSION,
        hash_algorithm: algorithm_tag(algorithm),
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
                .map(SignedTransactionWire::from)
                .collect(),
        },
    };

    cbor2::to_canonical_vec(&wire).map_err(codec_error)
}

/// Reads the network id a stored block was signed for, without validating it.
///
/// The network id lives in the signed envelope, not in the block body, so a reader
/// that decodes only the body cannot check a signature. This is what the store uses
/// to read back a block it wrote: the envelope carries the network, and the body is
/// decoded with that network in scope.
pub fn decode_signed_block_algorithm(
    bytes: &[u8],
) -> Result<crate::hashing::HashAlgorithm, String> {
    let value: Value = cbor2::from_slice(bytes).map_err(codec_error)?;

    let fields = extract_fields(&value)?;

    match decode_u64_field(&fields, "hash_algorithm")? {
        1 => Ok(crate::hashing::HashAlgorithm::Sha256),
        2 => Ok(crate::hashing::HashAlgorithm::Blake3),
        other => Err(format!("unsupported hash algorithm tag {other}")),
    }
}

pub fn decode_signed_block_network_id(bytes: &[u8]) -> Result<[u8; 32], String> {
    let value: Value = cbor2::from_slice(bytes).map_err(codec_error)?;

    let fields = extract_fields(&value)?;

    let schema_version = decode_u64_field(&fields, "schema_version")?;

    if schema_version != SIGNED_BLOCK_WIRE_VERSION {
        return Err(format!(
            "unsupported signed block schema version {schema_version}"
        ));
    }

    decode_fixed::<32>(&fields, "network_id")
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
    let network_id = decode_signed_block_network_id(bytes)?;

    decode_signed_block_on_with_limits(bytes, &network_id, limits)
}

/// Decodes a signed block that belongs to `network_id`.
///
/// The caller supplies the network because a body cannot be read without it: an
/// allocation signature covers the network id, and the id is in the envelope, not
/// in the body. Passing the envelope's own id is what `decode_signed_block` does.
pub fn decode_signed_block_on(bytes: &[u8], network_id: &[u8; 32]) -> Result<SignedBlock, String> {
    decode_signed_block_on_with_limits(bytes, network_id, &limits())
}

/// Decodes a signed block that belongs to `network_id`, under caller-chosen limits.
pub fn decode_signed_block_on_with_limits(
    bytes: &[u8],
    network_id: &[u8; 32],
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

    let producer = PublicKey::from_bytes(decode_fixed::<32>(&fields, "producer")?)
        .map_err(|error| error.to_string())?;

    let signature = Signature::from_bytes(decode_fixed::<64>(&fields, "signature")?);

    let algorithm_tag = decode_u64_field(&fields, "hash_algorithm")?;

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
    let block = crate::decoding::decode_block_value_on(block_value, limits, network_id)
        .map_err(codec_error)?;

    let signed = SignedBlock {
        block,
        network_id: *network_id,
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

    // The algorithm the signature covers is the one the producer used, not the one
    // this reader happens to prefer: a node that verified under its own choice
    // would refuse every block produced under another. The envelope names it.
    let algorithm = match algorithm_tag {
        1 => crate::hashing::HashAlgorithm::Sha256,
        2 => crate::hashing::HashAlgorithm::Blake3,
        other => return Err(format!("unsupported hash algorithm tag {other}")),
    };

    signed
        .verify_signature_on(algorithm, network_id)
        .map_err(|error| error.to_string())?;

    Ok(signed)
}

/// Stable number for a hash algorithm, matching the signing preimage's tag.
fn algorithm_tag(algorithm: crate::hashing::HashAlgorithm) -> u64 {
    match algorithm {
        crate::hashing::HashAlgorithm::Sha256 => 1,
        crate::hashing::HashAlgorithm::Blake3 => 2,
    }
}

fn extract_fields(value: &Value) -> Result<BTreeMap<String, &Value>, String> {
    let entries = match value {
        Value::Map(entries) => entries,
        _ => return Err("signed block must be a CBOR map".to_string()),
    };

    let expected = [
        "schema_version",
        "hash_algorithm",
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
    use crate::identity::Identity;
    use crate::merkle::merkle_root;
    use crate::state::State;
    use crate::state_root::state_root;
    use crate::{Block, BlockHeader};

    const NETWORK: [u8; 32] = crate::test_support::TEST_NETWORK;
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
            // A height-0 block is a genesis, and a genesis body is the initial
            // allocation rather than a transfer.
            transactions: vec![if height == 0 {
                crate::test_support::allocation(2, amount)
            } else {
                crate::test_support::signed_transfer_on(NETWORK, 1, 2, amount, height + 1)
            }],
        };

        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();

        // A genesis commits to the state its allocation produces; any later block
        // commits to whatever state the test gives it.
        let state = if height == 0 {
            let mut state = State::new();
            state
                .credit(crate::test_support::address_of(2), amount)
                .unwrap();
            state
        } else {
            State::new()
        };

        block.header.state_root = state_root(ALGORITHM, &state).unwrap();

        let parent = block.header.parent;
        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block, parent).unwrap()
    }

    #[test]
    fn round_trips() {
        let original = signed_block(0, 100);
        let bytes = encode_signed_block(&original, ALGORITHM).unwrap();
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
            transactions: vec![crate::test_support::signed_transfer_on(
                NETWORK, 1, 2, 50, 1,
            )],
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

        let bytes = encode_signed_block(&original, ALGORITHM).unwrap();
        let decoded = decode_signed_block(&bytes).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn encoding_is_deterministic() {
        let original = signed_block(0, 100);
        assert_eq!(
            encode_signed_block(&original, ALGORITHM).unwrap(),
            encode_signed_block(&original, ALGORITHM).unwrap()
        );
    }

    #[test]
    fn addresses_are_byte_strings_not_integer_arrays() {
        // serde renders `&[u8]` as an array of integers by default, which is
        // larger and a different CBOR type. The newtype exists to prevent it.
        let original = signed_block(0, 100);
        let bytes = encode_signed_block(&original, ALGORITHM).unwrap();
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
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
        let bytes = encode_signed_block(&signed_block(0, 100), ALGORITHM).unwrap();

        for length in [0, 1, bytes.len() / 2] {
            assert!(decode_signed_block(&bytes[..length]).is_err());
        }
    }

    #[test]
    fn rejects_a_producer_of_the_wrong_length() {
        let original = signed_block(0, 100);
        let mut value: Value = decode_deterministic_cbor_with_limits(
            &encode_signed_block(&original, ALGORITHM).unwrap(),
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
