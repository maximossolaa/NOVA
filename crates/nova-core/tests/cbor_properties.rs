use nova_core::serialization::validate_deterministic_cbor;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 2048,
        max_shrink_iters: 4096,
        .. ProptestConfig::default()
    })]

    /// Arbitrary byte sequences must never cause a panic.
    #[test]
    fn arbitrary_bytes_never_panic(
        bytes in prop::collection::vec(any::<u8>(), 0..4096)
    ) {
        let _ = validate_deterministic_cbor(&bytes);
    }

    /// Validation must produce a consistent result for identical input.
    #[test]
    fn validation_is_repeatable(
        bytes in prop::collection::vec(any::<u8>(), 0..4096)
    ) {
        let first = validate_deterministic_cbor(&bytes).is_ok();
        let second = validate_deterministic_cbor(&bytes).is_ok();

        prop_assert_eq!(first, second);
    }

    /// Canonically encoded unsigned integers must be accepted.
    #[test]
    fn accepts_canonical_unsigned_integers(
        value in any::<u64>()
    ) {
        let encoded = encode_unsigned_integer(value);

        prop_assert!(
            validate_deterministic_cbor(&encoded).is_ok()
        );
    }

    /// Appending another CBOR item must invalidate a single-item document.
    #[test]
    fn rejects_trailing_data_after_unsigned_integer(
        value in any::<u64>()
    ) {
        let mut encoded = encode_unsigned_integer(value);

        // A second valid CBOR integer.
        encoded.push(0x00);

        prop_assert!(
            validate_deterministic_cbor(&encoded).is_err()
        );
    }
}

/// Encodes a u64 using its shortest canonical CBOR representation.
fn encode_unsigned_integer(value: u64) -> Vec<u8> {
    match value {
        0..=23 => vec![value as u8],

        24..=0xff => vec![0x18, value as u8],

        0x100..=0xffff => {
            let mut output = vec![0x19];
            output.extend_from_slice(&(value as u16).to_be_bytes());
            output
        }

        0x1_0000..=0xffff_ffff => {
            let mut output = vec![0x1a];
            output.extend_from_slice(&(value as u32).to_be_bytes());
            output
        }

        _ => {
            let mut output = vec![0x1b];
            output.extend_from_slice(&value.to_be_bytes());
            output
        }
    }
}
