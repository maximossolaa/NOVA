//! Experimental deterministic CBOR serialization for NOVA.
//!
//! This is a prototyping profile, not a finalized wire protocol.
//! It uses RFC 8949 core deterministic encoding and an explicit schema version.
//! Floats, maps supplied by callers, and indefinite-length items are not part
//! of the NOVA data model in this module.

use serde::{Serialize, Serializer};

use crate::hashing::{hash_bytes_with_domain, Hash256, HashAlgorithm, HashDomain};
use crate::resource_limits::ResourceLimits;
use crate::{Block, Transaction};

/// Schema version of the block and transaction wire format.
///
/// Public because other codecs embed a block inside their own document and must
/// state the same version, rather than keeping a second copy of the number that
/// can drift.
pub const SCHEMA_VERSION: u64 = 1;

/// Validate deterministic CBOR and return its decoded value.
///
/// Resource and structural limits are enforced before decoding.
/// The returned value has already passed deterministic canonicalization.
///
/// This is an internal helper intended for trusted NOVA decoding paths.
/// External callers should use the public validation functions.
pub(crate) fn decode_deterministic_cbor_with_limits(
    bytes: &[u8],
    limits: &ResourceLimits,
) -> Result<cbor2::Value, String> {
    limits
        .validate_cbor_size(bytes)
        .map_err(|error| format!("{error:?}"))?;

    limits
        .validate_cbor_structure(bytes)
        .map_err(|error| format!("{error:?}"))?;

    cbor2::validate_slice(bytes).map_err(|error| error.to_string())?;

    let mut value: cbor2::Value = cbor2::from_slice(bytes).map_err(|error| error.to_string())?;

    value.canonicalize().map_err(|error| error.to_string())?;

    let canonical = cbor2::to_canonical_vec(&value).map_err(|error| error.to_string())?;

    if canonical != bytes {
        return Err("CBOR input is not in deterministic form".to_owned());
    }

    Ok(value)
}

/// Validate that input is exactly one deterministic CBOR item.
///
/// Rejects malformed data, trailing bytes, duplicate map keys,
/// floating-point values, and non-deterministic representations.
///
/// This function enforces the experimental NOVA CBOR profile and an
/// absolute nesting-depth ceiling, but does not enforce caller-configured
/// byte, string, or collection budgets.
///
/// For caller-configured resource limits, use
/// `validate_deterministic_cbor_with_limits`.
pub fn validate_deterministic_cbor(bytes: &[u8]) -> Result<(), String> {
    let profile_limits = ResourceLimits {
        max_cbor_bytes: usize::MAX,
        max_transactions_per_block: usize::MAX,
        max_string_bytes: usize::MAX,
        max_cbor_depth: 64,
        max_collection_items: usize::MAX,
    };

    decode_deterministic_cbor_with_limits(bytes, &profile_limits).map(|_| ())
}

/// Validate deterministic CBOR while enforcing configured resource limits.
///
/// Size and structural checks happen before CBOR decoding.
pub fn validate_deterministic_cbor_with_limits(
    bytes: &[u8],
    limits: &ResourceLimits,
) -> Result<(), String> {
    decode_deterministic_cbor_with_limits(bytes, limits).map(|_| ())
}

/// Encode a transaction using the experimental NOVA deterministic-CBOR profile.
pub fn encode_transaction(transaction: &Transaction) -> Result<Vec<u8>, String> {
    let wire = TransactionWire {
        schema_version: SCHEMA_VERSION,
        sender: ByteString(transaction.sender.as_bytes()),
        recipient: ByteString(transaction.recipient.as_bytes()),
        amount: transaction.amount,
        fee: transaction.fee,
        nonce: transaction.nonce,
    };

    cbor2::to_canonical_vec(&wire).map_err(|error| error.to_string())
}

/// Encode a block using the experimental NOVA deterministic-CBOR profile.
pub fn encode_block(block: &Block) -> Result<Vec<u8>, String> {
    let transactions = block
        .transactions
        .iter()
        .map(SignedTransactionWire::from)
        .collect();

    let wire = BlockWire {
        schema_version: SCHEMA_VERSION,
        height: block.header.height,
        parent: block
            .header
            .parent
            .as_ref()
            .map(|hash| ByteString(hash.as_bytes())),
        merkle_root: ByteString(&block.header.merkle_root),
        state_root: ByteString(&block.header.state_root),
        timestamp_unix_seconds: block.header.timestamp_unix_seconds,
        transactions,
    };

    cbor2::to_canonical_vec(&wire).map_err(|error| error.to_string())
}

/// Experimentally hash the deterministic CBOR representation of a transaction.
///
/// The transaction uses its own experimental cryptographic domain.
///
/// This is not yet an official NOVA transaction identifier.
pub fn hash_transaction_cbor(
    transaction: &Transaction,
    algorithm: HashAlgorithm,
) -> Result<Hash256, String> {
    let bytes = encode_transaction(transaction)?;

    validate_deterministic_cbor(&bytes)?;

    hash_bytes_with_domain(algorithm, HashDomain::Transaction, &bytes)
}

/// Experimentally hash the deterministic CBOR representation of a block.
///
/// The block uses a separate experimental cryptographic domain.
///
/// This is not yet an official NOVA block identifier.
pub fn hash_block_cbor(block: &Block, algorithm: HashAlgorithm) -> Result<Hash256, String> {
    let bytes = encode_block(block)?;

    validate_deterministic_cbor(&bytes)?;

    hash_bytes_with_domain(algorithm, HashDomain::Block, &bytes)
}

/// Hash a transaction after validating its structure and configured limits.
///
/// Object-level limits are checked before serialization.
/// Encoded CBOR size and structure are checked before hashing.
///
/// Note: the CBOR encoder currently allocates its output before the final
/// encoded-size check. This is an incremental safeguard, not a strict
/// allocation-bounded encoder.
pub fn hash_transaction_cbor_with_limits(
    transaction: &Transaction,
    algorithm: HashAlgorithm,
    limits: &ResourceLimits,
) -> Result<Hash256, String> {
    limits
        .validate_transaction(transaction)
        .map_err(|error| format!("{error:?}"))?;

    transaction
        .validate_structure()
        .map_err(|error| error.to_string())?;

    let bytes = encode_transaction(transaction)?;

    validate_deterministic_cbor_with_limits(&bytes, limits)?;

    hash_bytes_with_domain(algorithm, HashDomain::Transaction, &bytes)
}

/// Hash a block after validating its structure and configured limits.
///
/// Transaction count and string limits are checked before serialization.
/// Encoded CBOR size and structure are checked before hashing.
///
/// Note: the CBOR encoder currently allocates its output before the final
/// encoded-size check. This is an incremental safeguard, not a strict
/// allocation-bounded encoder.
pub fn hash_block_cbor_with_limits(
    block: &Block,
    algorithm: HashAlgorithm,
    limits: &ResourceLimits,
) -> Result<Hash256, String> {
    limits
        .validate_block(block)
        .map_err(|error| format!("{error:?}"))?;

    block
        .validate_structure()
        .map_err(|error| error.to_string())?;

    let bytes = encode_block(block)?;

    validate_deterministic_cbor_with_limits(&bytes, limits)?;

    hash_bytes_with_domain(algorithm, HashDomain::Block, &bytes)
}

/// A byte string on the wire.
///
/// `serde` derives render a `&[u8]` as a sequence of integers, not as CBOR
/// bytes, so the field would cost 33 bytes of header per address and decode as
/// an array. This newtype calls `serialize_bytes`, which is what produces the
/// `5820...` byte string the decoder expects.
struct ByteString<'a>(&'a [u8]);

impl Serialize for ByteString<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0)
    }
}

#[derive(Serialize)]
pub(crate) struct TransactionWire<'a> {
    schema_version: u64,
    // Raw 32-byte addresses, not text: fixed width, no spelling ambiguity, and
    // smaller than the `nova:...` form they used to be written as.
    sender: ByteString<'a>,
    recipient: ByteString<'a>,
    amount: u128,
    /// The fee paid to the block's producer. Inside the signed body, so a
    /// producer cannot raise it after the sender agreed to it.
    fee: u128,
    nonce: u64,
}

/// One transaction as it travels inside a block: the transfer, the key that
/// signed it, and the signature.
///
/// The key is carried rather than looked up from the sender address, because an
/// address is a hash and a hash cannot be turned back into a key. Verification
/// then needs one comparison (`public_key.address() == sender`), which is what
/// makes the address in the transaction a claim the signature backs.
#[derive(Serialize)]
pub(crate) struct SignedTransactionWire<'a> {
    schema_version: u64,
    transaction: TransactionWire<'a>,
    public_key: ByteString<'a>,
    signature: ByteString<'a>,
}

impl<'a> From<&'a crate::signed_transaction::SignedTransaction> for SignedTransactionWire<'a> {
    fn from(signed: &'a crate::signed_transaction::SignedTransaction) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            transaction: TransactionWire {
                schema_version: SCHEMA_VERSION,
                sender: ByteString(signed.transaction.sender.as_bytes()),
                recipient: ByteString(signed.transaction.recipient.as_bytes()),
                amount: signed.transaction.amount,
                fee: signed.transaction.fee,
                nonce: signed.transaction.nonce,
            },
            public_key: ByteString(signed.public_key.as_bytes()),
            signature: ByteString(signed.signature.as_bytes()),
        }
    }
}

#[derive(Serialize)]
struct BlockWire<'a> {
    schema_version: u64,
    height: u64,
    // Raw 32-byte hash or null, never text: a parent is a hash, and a block that
    // could carry any string as its parent could claim any ancestry.
    parent: Option<ByteString<'a>>,
    merkle_root: ByteString<'a>,
    state_root: ByteString<'a>,
    timestamp_unix_seconds: u64,
    transactions: Vec<SignedTransactionWire<'a>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::hashing::{blake3_hash, hash_bytes_with_domain, sha256};
    use crate::identity::Address;
    use crate::resource_limits::ResourceLimitError;
    use crate::{BlockHeader, Transaction};

    // The fixed CBOR vectors below carry the addresses as raw bytes: sender is
    // 32 bytes of 0x01, recipient is 32 bytes of 0x02, each prefixed by the CBOR
    // byte-string header 5820 (major type 2, length 32).

    fn sample_transaction() -> Transaction {
        Transaction {
            sender: Address::from_bytes([1u8; 32]),
            recipient: Address::from_bytes([2u8; 32]),
            amount: 100,
            fee: crate::MINIMUM_FEE,
            nonce: 7,
        }
    }

    fn sample_signed_transaction() -> crate::signed_transaction::SignedTransaction {
        crate::test_support::signed_transfer(1, 2, 100, 1)
    }

    fn sample_block() -> Block {
        Block {
            header: BlockHeader {
                height: 0,
                parent: None,
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1,
            },
            // A height-0 block with no parent is a genesis, and a genesis body is
            // the initial allocation, not a transfer.
            transactions: vec![crate::test_support::allocation(2, 100)],
        }
    }

    fn test_limits(max_cbor_bytes: usize) -> ResourceLimits {
        ResourceLimits {
            max_cbor_bytes,
            max_transactions_per_block: 2,
            // 32 bytes covered an address; a signature is 64, so the string
            // budget has to cover the largest fixed-width field a block carries.
            max_string_bytes: 64,
            // A block holds a signed transaction, which is a map inside a map:
            // block -> transaction -> transfer. Three levels are no longer enough.
            max_cbor_depth: 4,
            // Test fixture budget for complete nested transaction and block CBOR.
            max_collection_items: 100,
        }
    }

    #[test]
    fn deterministic_decoder_returns_validated_value() {
        let bytes = [0x01];
        let limits = test_limits(10);

        let value = decode_deterministic_cbor_with_limits(&bytes, &limits).unwrap();

        let canonical = cbor2::to_canonical_vec(&value).unwrap();

        assert_eq!(canonical, bytes);
    }

    #[test]
    fn deterministic_decoder_rejects_input_above_size_limit() {
        let bytes = [0x01, 0x02];
        let limits = test_limits(1);

        assert!(decode_deterministic_cbor_with_limits(&bytes, &limits).is_err());
    }

    #[test]
    fn deterministic_decoder_rejects_non_deterministic_input() {
        let bytes = [0x18, 0x01];
        let limits = test_limits(10);

        assert!(decode_deterministic_cbor_with_limits(&bytes, &limits).is_err());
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
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        assert_eq!(bytes, encode_block(&block).unwrap());
        assert!(cbor2::validate_slice(&bytes).is_ok());
    }

    #[test]
    fn transaction_matches_fixed_deterministic_cbor_vector() {
        // Addresses are byte strings (major type 2) of 32 bytes, so the CBOR
        // header 5820 precedes each one. They used to be text (`nova:...`).
        let tx = sample_transaction();
        let bytes = encode_transaction(&tx).unwrap();

        let actual = bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        let expected = concat!(
            // The map now carries one more entry: the fee, inside the signed body.
            "a6",
            "63666565",
            "01",
            "656e6f6e6365",
            "07",
            "66616d6f756e74",
            "1864",
            "6673656e646572",
            "58200101010101010101010101010101010101010101010101010101010101010101",
            "69726563697069656e74",
            "58200202020202020202020202020202020202020202020202020202020202020202",
            "6e736368656d615f76657273696f6e",
            "01"
        );

        assert_eq!(actual, expected);
    }

    #[test]
    fn block_matches_fixed_deterministic_cbor_vector() {
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        let actual = bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        // The header carries the parent as a typed hash or null, the merkle root
        // and state root as byte strings, and each transaction now carries its
        // own key and signature: a block commits to the proof, not only to the
        // transfer. Map keys are in canonical order (length first, then
        // bytewise), which is why `parent` sorts before `state_root`.
        //
        // Regenerated when transactions became signed. The old vector described
        // a format that could carry an unsigned transfer, and keeping it would
        // have pinned the wire to the shape the review found unsafe.
        let expected = concat!(
            "a7666865696768740066706172656e74f66a73746174655f726f6f7458200000",
            "0000000000000000000000000000000000000000000000000000000000006b6d",
            "65726b6c655f726f6f7458200000000000000000000000000000000000000000",
            "0000000000000000000000006c7472616e73616374696f6e7381a4697369676e",
            "61747572655840b12c91e603c3b9ba11f7ab3a0a30366decda1dde49e3305050",
            "89075752b332958e06d3eb0aeba4dd70fe7871a701014df7fe917c8b74cfbbb6",
            "2dc975c92521096a7075626c69635f6b657958208139770ea87d175f56a35466",
            "c34c7ecccb8d8a91b4ee37a25df60f5b8fc9b3946b7472616e73616374696f6e",
            "a66366656500656e6f6e63650166616d6f756e7418646673656e6465725820c7",
            "51de9c465208c97d916e20ef38d8e823e8c73cecf5d980c4af1d7fc07d71b769",
            "726563697069656e745820c751de9c465208c97d916e20ef38d8e823e8c73cec",
            "f5d980c4af1d7fc07d71b76e736368656d615f76657273696f6e016e73636865",
            "6d615f76657273696f6e016e736368656d615f76657273696f6e017674696d65",
            "7374616d705f756e69785f7365636f6e647301",
        );

        assert_eq!(actual, expected);
    }

    #[test]
    fn amount_at_u64_max_uses_valid_deterministic_encoding() {
        let mut tx = sample_transaction();
        tx.amount = u64::MAX as u128;

        let bytes = encode_transaction(&tx).unwrap();

        assert!(validate_deterministic_cbor(&bytes).is_ok());
        assert!(!bytes.windows(2).any(|window| window == [0xc2, 0x49]));
    }

    #[test]
    fn amount_above_u64_uses_profile_valid_bignum_encoding() {
        let mut tx = sample_transaction();
        tx.amount = u64::MAX as u128 + 1;

        let bytes = encode_transaction(&tx).unwrap();
        let expected_bignum = [
            0xc2, 0x49, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];

        assert!(cbor2::validate_slice(&bytes).is_ok());
        assert!(validate_deterministic_cbor(&bytes).is_ok());
        assert!(bytes
            .windows(expected_bignum.len())
            .any(|window| window == expected_bignum.as_slice()));
    }

    #[test]
    fn u128_max_uses_profile_valid_sixteen_byte_bignum() {
        let mut tx = sample_transaction();
        tx.amount = u128::MAX;

        let bytes = encode_transaction(&tx).unwrap();
        let mut expected_bignum = vec![0xc2, 0x50];
        expected_bignum.extend_from_slice(&[0xff; 16]);

        assert!(validate_deterministic_cbor(&bytes).is_ok());
        assert!(bytes
            .windows(expected_bignum.len())
            .any(|window| window == expected_bignum.as_slice()));
    }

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
    fn deterministic_cbor_rejects_unknown_tag_without_limits() {
        assert!(validate_deterministic_cbor(&[0xc1, 0x00]).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_undefined_without_limits() {
        assert!(validate_deterministic_cbor(&[0xf7]).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_float_without_limits() {
        assert!(validate_deterministic_cbor(&[0xfa, 0x3f, 0x80, 0x00, 0x00]).is_err());
    }

    #[test]
    fn deterministic_cbor_rejects_nesting_above_absolute_ceiling_without_limits() {
        let mut bytes = vec![0x81; 65];
        bytes.push(0x01);

        assert!(validate_deterministic_cbor(&bytes).is_err());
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
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        assert!(validate_deterministic_cbor(&bytes).is_ok());
    }

    #[test]
    fn limited_validation_accepts_input_within_size_limit() {
        let bytes = [0x01];
        let limits = test_limits(1);

        assert!(validate_deterministic_cbor_with_limits(&bytes, &limits).is_ok());
    }

    #[test]
    fn limited_validation_accepts_input_at_exact_size_limit() {
        let bytes = [0x01];
        let limits = test_limits(bytes.len());

        assert!(validate_deterministic_cbor_with_limits(&bytes, &limits).is_ok());
    }

    #[test]
    fn limited_validation_rejects_input_above_size_limit() {
        let bytes = [0x01, 0x02];
        let limits = test_limits(1);

        let result = validate_deterministic_cbor_with_limits(&bytes, &limits);

        assert_eq!(
            result,
            Err(format!(
                "{:?}",
                ResourceLimitError::CborTooLarge {
                    actual: 2,
                    maximum: 1,
                }
            ))
        );
    }

    #[test]
    fn limited_validation_still_rejects_non_deterministic_cbor() {
        let bytes = [0x18, 0x01];
        let limits = test_limits(10);

        assert!(validate_deterministic_cbor_with_limits(&bytes, &limits).is_err());
    }

    #[test]
    fn limited_validation_rejects_excessive_depth() {
        // One array deeper than the budget allows. The budget moved from 3 to 4
        // when a block started carrying signed transactions, so the sample has to
        // move with it; what is being tested is the limit, not the number.
        let bytes = [0x81, 0x81, 0x81, 0x81, 0x81, 0x01];
        let limits = test_limits(100);

        assert!(validate_deterministic_cbor_with_limits(&bytes, &limits).is_err());
    }

    #[test]
    fn limited_validation_rejects_excessive_collection_size() {
        let bytes = [0x83, 0x01, 0x02, 0x03];
        let mut limits = test_limits(100);
        limits.max_collection_items = 2;

        let result = validate_deterministic_cbor_with_limits(&bytes, &limits);

        assert!(result.is_err());
    }

    #[test]
    fn limited_validation_accepts_collection_at_limit() {
        let bytes = [0x82, 0x01, 0x02];
        let limits = test_limits(100);

        assert!(validate_deterministic_cbor_with_limits(&bytes, &limits).is_ok());
    }

    #[test]
    fn limited_validation_rejects_floating_point_values() {
        let bytes = [0xfa, 0x3f, 0x80, 0x00, 0x00];
        let limits = test_limits(100);

        assert!(validate_deterministic_cbor_with_limits(&bytes, &limits).is_err());
    }

    // ---------------------------------------------------------
    // EXPERIMENTAL CBOR + DOMAIN-SEPARATED HASHING
    // ---------------------------------------------------------

    #[test]
    fn transaction_sha256_matches_domain_separated_hash() {
        let tx = sample_transaction();
        let bytes = encode_transaction(&tx).unwrap();

        let integrated_hash = hash_transaction_cbor(&tx, HashAlgorithm::Sha256).unwrap();

        let expected =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, &bytes).unwrap();

        assert_eq!(integrated_hash, expected);
    }

    #[test]
    fn transaction_blake3_matches_domain_separated_hash() {
        let tx = sample_transaction();
        let bytes = encode_transaction(&tx).unwrap();

        let integrated_hash = hash_transaction_cbor(&tx, HashAlgorithm::Blake3).unwrap();

        let expected =
            hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Transaction, &bytes).unwrap();

        assert_eq!(integrated_hash, expected);
    }

    #[test]
    fn block_sha256_matches_domain_separated_hash() {
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        let integrated_hash = hash_block_cbor(&block, HashAlgorithm::Sha256).unwrap();

        let expected =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Block, &bytes).unwrap();

        assert_eq!(integrated_hash, expected);
    }

    #[test]
    fn block_blake3_matches_domain_separated_hash() {
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        let integrated_hash = hash_block_cbor(&block, HashAlgorithm::Blake3).unwrap();

        let expected =
            hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Block, &bytes).unwrap();

        assert_eq!(integrated_hash, expected);
    }

    #[test]
    fn transaction_hash_changes_when_transaction_changes() {
        let tx = sample_transaction();

        let original = hash_transaction_cbor(&tx, HashAlgorithm::Sha256).unwrap();

        let mut changed = tx;
        changed.amount += 1;

        let modified = hash_transaction_cbor(&changed, HashAlgorithm::Sha256).unwrap();

        assert_ne!(original, modified);
    }

    #[test]
    fn block_hash_changes_when_block_changes() {
        let block = sample_block();

        let original = hash_block_cbor(&block, HashAlgorithm::Blake3).unwrap();

        let mut changed = block;
        changed.header.timestamp_unix_seconds += 1;

        let modified = hash_block_cbor(&changed, HashAlgorithm::Blake3).unwrap();

        assert_ne!(original, modified);
    }

    #[test]
    fn transaction_hash_is_repeatable() {
        let tx = sample_transaction();

        let first = hash_transaction_cbor(&tx, HashAlgorithm::Sha256).unwrap();

        let second = hash_transaction_cbor(&tx, HashAlgorithm::Sha256).unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn block_hash_is_repeatable() {
        let block = sample_block();

        let first = hash_block_cbor(&block, HashAlgorithm::Blake3).unwrap();

        let second = hash_block_cbor(&block, HashAlgorithm::Blake3).unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn transaction_and_block_domains_are_distinct() {
        let payload = b"same experimental payload";

        let transaction_hash =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, payload)
                .unwrap();

        let block_hash =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Block, payload).unwrap();

        assert_ne!(transaction_hash, block_hash);
    }

    #[test]
    fn transaction_hash_does_not_equal_raw_cbor_hash() {
        let tx = sample_transaction();
        let bytes = encode_transaction(&tx).unwrap();

        let domain_hash = hash_transaction_cbor(&tx, HashAlgorithm::Sha256).unwrap();

        let raw_hash = sha256(&bytes);

        assert_ne!(domain_hash, raw_hash);
    }

    #[test]
    fn block_hash_does_not_equal_raw_cbor_hash() {
        let block = sample_block();
        let bytes = encode_block(&block).unwrap();

        let domain_hash = hash_block_cbor(&block, HashAlgorithm::Blake3).unwrap();

        let raw_hash = blake3_hash(&bytes);

        assert_ne!(domain_hash, raw_hash);
    }

    // ---------------------------------------------------------
    // EXPERIMENTAL RESOURCE-LIMITED HASHING
    // ---------------------------------------------------------

    #[test]
    fn limited_transaction_hash_accepts_valid_transaction() {
        let tx = sample_transaction();
        let limits = test_limits(1_000);

        let result = hash_transaction_cbor_with_limits(&tx, HashAlgorithm::Sha256, &limits);

        assert!(result.is_ok());
    }

    #[test]
    fn encoded_transaction_has_fixed_width_addresses() {
        // 32 bytes each, not the 69-character `nova:...` spelling.
        let tx = sample_transaction();
        let without_addresses = encode_transaction(&Transaction {
            sender: Address::from_bytes([0u8; 32]),
            recipient: Address::from_bytes([0u8; 32]),
            ..tx.clone()
        })
        .unwrap();
        let with_addresses = encode_transaction(&tx).unwrap();

        assert_eq!(with_addresses.len(), without_addresses.len());
    }

    #[test]
    fn limited_transaction_hash_rejects_invalid_structure() {
        let mut tx = sample_transaction();
        tx.amount = 0;

        let limits = test_limits(1_000);

        let result = hash_transaction_cbor_with_limits(&tx, HashAlgorithm::Sha256, &limits);

        assert!(result.unwrap_err().contains("amount"));
    }

    #[test]
    fn limited_transaction_hash_rejects_encoded_cbor_above_limit() {
        let tx = sample_transaction();
        let limits = test_limits(1);

        let result = hash_transaction_cbor_with_limits(&tx, HashAlgorithm::Sha256, &limits);

        assert!(result.unwrap_err().contains("CborTooLarge"));
    }

    #[test]
    fn limited_block_hash_accepts_valid_block() {
        let block = sample_block();
        // A signed transaction is larger than a bare transfer by a key and a
        // signature, so the fixture budget has to cover the real wire size.
        let limits = test_limits(2_048);

        let result = hash_block_cbor_with_limits(&block, HashAlgorithm::Blake3, &limits);

        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn limited_block_hash_rejects_too_many_transactions() {
        let mut block = sample_block();
        block.transactions.push(sample_signed_transaction());
        block.transactions.push(sample_signed_transaction());

        let limits = test_limits(10_000);

        let result = hash_block_cbor_with_limits(&block, HashAlgorithm::Blake3, &limits);

        assert!(result.unwrap_err().contains("TooManyTransactions"));
    }

    #[test]
    fn limited_block_hash_rejects_invalid_structure() {
        // A block above height zero with no parent is not a block: there is
        // nothing for it to extend, and the type says so.
        let mut block = sample_block();
        block.header.height = 1;
        block.header.parent = None;

        let limits = test_limits(10_000);

        let result = hash_block_cbor_with_limits(&block, HashAlgorithm::Blake3, &limits);

        assert!(result.unwrap_err().contains("parent"));
    }

    #[test]
    fn limited_block_hash_rejects_encoded_cbor_above_limit() {
        let block = sample_block();
        let limits = test_limits(1);

        let result = hash_block_cbor_with_limits(&block, HashAlgorithm::Blake3, &limits);

        // Either budget can refuse first now that a block carries signatures: a
        // signature is 64 bytes, so a one-byte budget is exceeded by the size
        // check and a small-but-nonzero one by the string check. Both are the
        // limit doing its job.
        let error = result.unwrap_err();
        assert!(
            error.contains("CborTooLarge") || error.contains("StringTooLarge"),
            "{error}"
        );
    }

    #[test]
    fn limited_hash_matches_unlimited_hash_with_same_parameters() {
        let tx = sample_transaction();
        let limits = test_limits(1_000);

        let normal = hash_transaction_cbor(&tx, HashAlgorithm::Sha256).unwrap();

        let limited =
            hash_transaction_cbor_with_limits(&tx, HashAlgorithm::Sha256, &limits).unwrap();

        assert_eq!(normal, limited);
    }
}
