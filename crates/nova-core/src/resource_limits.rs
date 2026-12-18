//! Experimental resource limits for the NOVA core.
//!
//! These limits are configurable and are not finalized protocol parameters.

use crate::{Block, Transaction};

/// Absolute safety ceiling for recursive CBOR scanning.
///
/// This is an implementation safeguard, not a protocol parameter.
const MAX_CBOR_NESTING_DEPTH: usize = 64;

/// Maximum byte length for a CBOR positive bignum representing u128.
const MAX_BIGNUM_BYTES: u64 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLimits {
    pub max_cbor_bytes: usize,
    pub max_transactions_per_block: usize,
    /// Maximum byte length of a text string in a CBOR document.
    ///
    /// No current NOVA wire object carries free-form text — addresses, hashes
    /// and keys are all fixed-width byte strings — but the deterministic CBOR
    /// scanner still enforces this on any text it encounters, so a future field
    /// cannot arrive without a bound.
    pub max_string_bytes: usize,
    pub max_cbor_depth: usize,

    /// Maximum aggregate number of array elements and map entries
    /// (map keys plus values) across the entire CBOR document.
    pub max_collection_items: usize,
}

impl ResourceLimits {
    /// The budget a peer's message gets.
    ///
    /// Deliberately far below what this node accepts from its own disk: a
    /// stranger's block is not worth the memory this node would spend on its own.
    /// Small enough that a hundred peers sending at once still fit, large enough
    /// for a block with a few thousand transactions.
    pub fn for_peer() -> Self {
        Self {
            max_cbor_bytes: 4 * 1024 * 1024,
            max_transactions_per_block: 16_384,
            max_string_bytes: 64 * 1024,
            max_cbor_depth: 32,
            max_collection_items: 200_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceLimitError {
    CborTooLarge {
        actual: usize,
        maximum: usize,
    },
    TooManyTransactions {
        actual: usize,
        maximum: usize,
    },
    /// A text string exceeded [`ResourceLimits::max_string_bytes`].
    StringTooLarge {
        actual: usize,
        maximum: usize,
    },
    CborTooDeep {
        actual: usize,
        maximum: usize,
    },
    CollectionTooLarge {
        actual: u64,
        maximum: usize,
    },
    InvalidCborStructure,
}

impl ResourceLimits {
    pub fn validate_cbor_size(&self, bytes: &[u8]) -> Result<(), ResourceLimitError> {
        if bytes.len() > self.max_cbor_bytes {
            return Err(ResourceLimitError::CborTooLarge {
                actual: bytes.len(),
                maximum: self.max_cbor_bytes,
            });
        }

        Ok(())
    }

    /// Validate CBOR nesting depth, aggregate collection items and payload sizes.
    ///
    /// This structural scan also enforces the experimental NOVA CBOR profile:
    /// - only tag 2 is accepted;
    /// - tag 2 must contain a minimal positive bignum of 9 to 16 bytes;
    /// - only false, true and null are accepted as simple values;
    /// - floating-point values and indefinite-length items are rejected.
    ///
    /// This scan runs before CBOR decoding.
    pub fn validate_cbor_structure(&self, bytes: &[u8]) -> Result<(), ResourceLimitError> {
        self.validate_cbor_size(bytes)?;

        let mut position = 0;
        let mut items_seen = 0u64;

        scan_item(bytes, &mut position, 0, &mut items_seen, self)?;

        if position != bytes.len() {
            return Err(ResourceLimitError::InvalidCborStructure);
        }

        Ok(())
    }

    pub fn validate_transaction(
        &self,
        _transaction: &Transaction,
    ) -> Result<(), ResourceLimitError> {
        // Addresses are fixed-width byte arrays, so there is no length to
        // enforce here: the type is the bound. The string budget still applies
        // to the block's parent reference, which remains text.
        Ok(())
    }

    pub fn validate_block(&self, block: &Block) -> Result<(), ResourceLimitError> {
        if block.transactions.len() > self.max_transactions_per_block {
            return Err(ResourceLimitError::TooManyTransactions {
                actual: block.transactions.len(),
                maximum: self.max_transactions_per_block,
            });
        }

        for transaction in &block.transactions {
            self.validate_transaction(&transaction.transaction)?;
        }

        Ok(())
    }
}

/// Read a CBOR argument following its initial byte.
fn read_argument(
    bytes: &[u8],
    position: &mut usize,
    additional: u8,
) -> Result<u64, ResourceLimitError> {
    let length = match additional {
        0..=23 => return Ok(additional as u64),
        24 => 1,
        25 => 2,
        26 => 4,
        27 => 8,
        _ => return Err(ResourceLimitError::InvalidCborStructure),
    };

    let end = position
        .checked_add(length)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    let slice = bytes
        .get(*position..end)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    *position = end;

    let mut value = 0u64;

    for byte in slice {
        value = (value << 8) | (*byte as u64);
    }

    Ok(value)
}

/// Skip a byte or text string payload after checking its size.
///
/// `max_string_bytes` bounds both: a byte string is not more trustworthy than a
/// text string just because it is bytes.
fn skip_payload(
    bytes: &[u8],
    position: &mut usize,
    length: u64,
    limits: &ResourceLimits,
) -> Result<(), ResourceLimitError> {
    let length = match usize::try_from(length) {
        Ok(length) => length,
        Err(_) => {
            return Err(ResourceLimitError::StringTooLarge {
                actual: usize::MAX,
                maximum: limits.max_string_bytes,
            });
        }
    };

    if length > limits.max_string_bytes {
        return Err(ResourceLimitError::StringTooLarge {
            actual: length,
            maximum: limits.max_string_bytes,
        });
    }

    let end = position
        .checked_add(length)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    if end > bytes.len() {
        return Err(ResourceLimitError::InvalidCborStructure);
    }

    *position = end;

    Ok(())
}

/// Validate a CBOR positive bignum (tag 2).
///
/// The NOVA experimental profile accepts only values that:
/// - use a byte string;
/// - contain between 9 and 16 bytes;
/// - have no leading zero byte.
///
/// A 9-byte minimum ensures the value exceeds u64::MAX.
/// A 16-byte maximum ensures it fits in u128.
fn scan_positive_bignum(bytes: &[u8], position: &mut usize) -> Result<(), ResourceLimitError> {
    let initial = *bytes
        .get(*position)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    *position = position
        .checked_add(1)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    let major = initial >> 5;
    let additional = initial & 0x1f;

    if major != 2 {
        return Err(ResourceLimitError::InvalidCborStructure);
    }

    let length = read_argument(bytes, position, additional)?;

    if !(9..=MAX_BIGNUM_BYTES).contains(&length) {
        return Err(ResourceLimitError::InvalidCborStructure);
    }

    let length_usize =
        usize::try_from(length).map_err(|_| ResourceLimitError::InvalidCborStructure)?;

    let end = position
        .checked_add(length_usize)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    let payload = bytes
        .get(*position..end)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    if payload.first() == Some(&0) {
        return Err(ResourceLimitError::InvalidCborStructure);
    }

    *position = end;

    Ok(())
}

/// Check a new nesting level against configured and absolute limits.
fn validate_depth(depth: usize, limits: &ResourceLimits) -> Result<(), ResourceLimitError> {
    let maximum = limits.max_cbor_depth.min(MAX_CBOR_NESTING_DEPTH);

    if depth > maximum {
        return Err(ResourceLimitError::CborTooDeep {
            actual: depth,
            maximum,
        });
    }

    Ok(())
}

/// Check an individual CBOR collection size.
fn validate_collection_size(count: u64, limits: &ResourceLimits) -> Result<(), ResourceLimitError> {
    if let Ok(maximum_as_u64) = u64::try_from(limits.max_collection_items) {
        if count > maximum_as_u64 {
            return Err(ResourceLimitError::CollectionTooLarge {
                actual: count,
                maximum: limits.max_collection_items,
            });
        }
    }

    Ok(())
}

/// Add collection entries to the document-wide resource budget.
///
/// Arrays contribute one item per element.
/// Maps contribute two items per pair: one key and one value.
fn account_collection_items(
    count: u64,
    multiplier: u64,
    items_seen: &mut u64,
    limits: &ResourceLimits,
) -> Result<(), ResourceLimitError> {
    let added = count
        .checked_mul(multiplier)
        .ok_or(ResourceLimitError::CollectionTooLarge {
            actual: u64::MAX,
            maximum: limits.max_collection_items,
        })?;

    let total = items_seen
        .checked_add(added)
        .ok_or(ResourceLimitError::CollectionTooLarge {
            actual: u64::MAX,
            maximum: limits.max_collection_items,
        })?;

    if let Ok(maximum_as_u64) = u64::try_from(limits.max_collection_items) {
        if total > maximum_as_u64 {
            return Err(ResourceLimitError::CollectionTooLarge {
                actual: total,
                maximum: limits.max_collection_items,
            });
        }
    }

    *items_seen = total;

    Ok(())
}

/// Scan one CBOR item and enforce nesting and aggregate collection limits.
fn scan_item(
    bytes: &[u8],
    position: &mut usize,
    depth: usize,
    items_seen: &mut u64,
    limits: &ResourceLimits,
) -> Result<(), ResourceLimitError> {
    let initial = *bytes
        .get(*position)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    *position = position
        .checked_add(1)
        .ok_or(ResourceLimitError::InvalidCborStructure)?;

    let major = initial >> 5;
    let additional = initial & 0x1f;

    match major {
        // Unsigned and negative integers.
        0 | 1 => {
            read_argument(bytes, position, additional)?;
        }

        // Byte strings and text strings.
        2 | 3 => {
            let length = read_argument(bytes, position, additional)?;

            skip_payload(bytes, position, length, limits)?;
        }

        // Arrays.
        4 => {
            let count = read_argument(bytes, position, additional)?;

            validate_collection_size(count, limits)?;

            account_collection_items(count, 1, items_seen, limits)?;

            let next_depth = depth
                .checked_add(1)
                .ok_or(ResourceLimitError::InvalidCborStructure)?;

            validate_depth(next_depth, limits)?;

            for _ in 0..count {
                scan_item(bytes, position, next_depth, items_seen, limits)?;
            }
        }

        // Maps.
        5 => {
            let count = read_argument(bytes, position, additional)?;

            validate_collection_size(count, limits)?;

            account_collection_items(count, 2, items_seen, limits)?;

            let next_depth = depth
                .checked_add(1)
                .ok_or(ResourceLimitError::InvalidCborStructure)?;

            validate_depth(next_depth, limits)?;

            for _ in 0..count {
                scan_item(bytes, position, next_depth, items_seen, limits)?;
                scan_item(bytes, position, next_depth, items_seen, limits)?;
            }
        }

        // Tags.
        6 => {
            let tag = read_argument(bytes, position, additional)?;

            if tag != 2 {
                return Err(ResourceLimitError::InvalidCborStructure);
            }

            let next_depth = depth
                .checked_add(1)
                .ok_or(ResourceLimitError::InvalidCborStructure)?;

            validate_depth(next_depth, limits)?;

            scan_positive_bignum(bytes, position)?;
        }

        // Simple values.
        // Only false, true and null are permitted.
        7 => match additional {
            20..=22 => {}

            // Unassigned values, undefined, floats, reserved values
            // and additional-byte simple values are rejected.
            _ => return Err(ResourceLimitError::InvalidCborStructure),
        },

        _ => return Err(ResourceLimitError::InvalidCborStructure),
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Address;
    use crate::{BlockHeader, Transaction};

    fn test_limits() -> ResourceLimits {
        ResourceLimits {
            max_cbor_bytes: 100,
            max_transactions_per_block: 2,
            max_string_bytes: 20,
            max_cbor_depth: 3,
            max_collection_items: 2,
        }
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
            transactions: vec![sample_signed_transaction()],
        }
    }

    #[test]
    fn accepts_cbor_within_size_limit() {
        assert!(test_limits().validate_cbor_size(&[0; 100]).is_ok());
    }

    #[test]
    fn rejects_cbor_above_size_limit() {
        assert!(test_limits().validate_cbor_size(&[0; 101]).is_err());
    }

    #[test]
    fn accepts_block_within_transaction_limit() {
        assert!(test_limits().validate_block(&sample_block()).is_ok());
    }

    #[test]
    fn rejects_block_above_transaction_limit() {
        let mut block = sample_block();

        block.transactions.push(sample_signed_transaction());
        block.transactions.push(sample_signed_transaction());

        assert!(test_limits().validate_block(&block).is_err());
    }

    #[test]
    fn addresses_are_not_bounded_by_the_string_budget() {
        // The address is a fixed-width array, so the string budget no longer
        // applies to it. The limit still applies to the parent reference.
        let limits = ResourceLimits {
            max_string_bytes: 0,
            ..test_limits()
        };

        assert!(limits.validate_transaction(&sample_transaction()).is_ok());
    }

    #[test]
    fn accepts_cbor_within_depth_limit() {
        let bytes = [0x81, 0x81, 0x01];

        assert!(test_limits().validate_cbor_structure(&bytes).is_ok());
    }

    #[test]
    fn rejects_cbor_above_depth_limit() {
        let bytes = [0x81, 0x81, 0x81, 0x81, 0x01];

        let mut limits = test_limits();
        limits.max_collection_items = 10;

        assert!(matches!(
            limits.validate_cbor_structure(&bytes),
            Err(ResourceLimitError::CborTooDeep { .. })
        ));
    }

    #[test]
    fn accepts_collection_within_item_limit() {
        let bytes = [0x82, 0x01, 0x02];

        assert!(test_limits().validate_cbor_structure(&bytes).is_ok());
    }

    #[test]
    fn rejects_collection_above_item_limit() {
        let bytes = [0x83, 0x01, 0x02, 0x03];

        assert!(matches!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::CollectionTooLarge { .. })
        ));
    }

    #[test]
    fn rejects_nested_collections_above_aggregate_limit() {
        let bytes = [0x82, 0x81, 0x01, 0x81, 0x02];

        assert!(matches!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::CollectionTooLarge {
                actual: 3,
                maximum: 2
            })
        ));
    }

    #[test]
    fn accepts_nested_collections_at_aggregate_limit() {
        let bytes = [0x82, 0x81, 0x01, 0x81, 0x02];

        let mut limits = test_limits();
        limits.max_collection_items = 4;

        assert!(limits.validate_cbor_structure(&bytes).is_ok());
    }

    #[test]
    fn map_counts_keys_and_values_toward_aggregate_limit() {
        let bytes = [0xa1, 0x01, 0x02];

        assert!(test_limits().validate_cbor_structure(&bytes).is_ok());
    }

    #[test]
    fn rejects_nested_collection_inside_map_when_aggregate_exceeds_limit() {
        let bytes = [0xa1, 0x01, 0x81, 0x02];

        assert!(matches!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::CollectionTooLarge {
                actual: 3,
                maximum: 2
            })
        ));
    }

    #[test]
    fn rejects_truncated_cbor_structure() {
        let bytes = [0x82, 0x01];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_oversized_cbor_string() {
        let mut bytes = vec![0x61 + 20];

        bytes.extend_from_slice(b"abcdefghijklmnopqrstu");

        assert!(matches!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::StringTooLarge { .. })
        ));
    }

    #[test]
    fn rejects_floating_point_values() {
        let bytes = [0xfa, 0x3f, 0x80, 0x00, 0x00];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_indefinite_length_arrays() {
        let bytes = [0x9f, 0x01, 0x02, 0xff];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_trailing_bytes_after_valid_item() {
        let bytes = [0x01, 0x02];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_truncated_text_payload() {
        let bytes = [0x63, b'a', b'b'];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_truncated_integer_argument() {
        let bytes = [0x1b, 0x00, 0x00];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn accepts_false_true_and_null() {
        for bytes in [&[0xf4][..], &[0xf5][..], &[0xf6][..]] {
            assert!(test_limits().validate_cbor_structure(bytes).is_ok());
        }
    }

    #[test]
    fn rejects_undefined_simple_value() {
        assert_eq!(
            test_limits().validate_cbor_structure(&[0xf7]),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_unassigned_simple_value() {
        assert_eq!(
            test_limits().validate_cbor_structure(&[0xf0]),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_additional_byte_simple_value() {
        assert_eq!(
            test_limits().validate_cbor_structure(&[0xf8, 0x20]),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_unknown_cbor_tag() {
        assert_eq!(
            test_limits().validate_cbor_structure(&[0xc1, 0x00]),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn accepts_minimal_positive_bignum() {
        let bytes = [
            0xc2, 0x49, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];

        assert!(test_limits().validate_cbor_structure(&bytes).is_ok());
    }

    #[test]
    fn accepts_maximum_width_positive_bignum() {
        let mut bytes = vec![0xc2, 0x50];
        bytes.push(0x01);
        bytes.extend_from_slice(&[0xff; 15]);

        assert!(test_limits().validate_cbor_structure(&bytes).is_ok());
    }

    #[test]
    fn rejects_bignum_that_fits_in_u64() {
        let bytes = [0xc2, 0x41, 0x01];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_bignum_with_leading_zero() {
        let bytes = [
            0xc2, 0x49, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_bignum_above_u128_width() {
        let mut bytes = vec![0xc2, 0x51];
        bytes.push(0x01);
        bytes.extend_from_slice(&[0x00; 16]);

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_bignum_with_non_byte_string_payload() {
        let bytes = [0xc2, 0x01];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }

    #[test]
    fn rejects_truncated_bignum_payload() {
        let bytes = [0xc2, 0x49, 0x01, 0x02];

        assert_eq!(
            test_limits().validate_cbor_structure(&bytes),
            Err(ResourceLimitError::InvalidCborStructure)
        );
    }
}
