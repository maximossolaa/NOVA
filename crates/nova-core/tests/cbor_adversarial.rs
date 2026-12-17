use nova_core::serialization::validate_deterministic_cbor;

fn valid_bignum_payload() -> [u8; 9] {
    [1, 0, 0, 0, 0, 0, 0, 0, 0]
}

#[test]
fn accepts_canonical_bignum_encoding() {
    let mut bytes = vec![0xc2, 0x49];
    bytes.extend_from_slice(&valid_bignum_payload());

    assert!(validate_deterministic_cbor(&bytes).is_ok());
}

#[test]
fn rejects_non_minimal_bignum_byte_string_length() {
    // 9 bytes encoded with additional-length form 24.
    // Canonical encoding should use the direct length byte 0x49.
    let mut bytes = vec![0xc2, 0x58, 0x09];
    bytes.extend_from_slice(&valid_bignum_payload());

    assert!(
        validate_deterministic_cbor(&bytes).is_err(),
        "non-minimal bignum byte-string length must be rejected"
    );
}

#[test]
fn rejects_non_minimal_bignum_tag_encoding() {
    // Tag 2 encoded using an unnecessarily extended representation.
    // Canonical encoding should use 0xc2.
    let mut bytes = vec![0xd8, 0x02, 0x49];
    bytes.extend_from_slice(&valid_bignum_payload());

    assert!(
        validate_deterministic_cbor(&bytes).is_err(),
        "non-minimal tag encoding must be rejected"
    );
}
