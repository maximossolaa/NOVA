//! Experimental hashing module for NOVA.
//!
//! This module compares SHA-256 and BLAKE3.
//!
//! IMPORTANT:
//! - No hashing algorithm has been selected as the final NOVA standard.
//! - This module hashes raw bytes only.
//! - Canonical serialization and domain separation must be specified
//!   before hashes are used as protocol identifiers.

use sha2::{Digest, Sha256};

/// Experimental hashing algorithms under evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha256,
    Blake3,
}

/// Fixed-size 256-bit hash output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hash256(pub [u8; 32]);

impl Hash256 {
    /// Returns the hash as a byte array.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Converts the hash into lowercase hexadecimal.
    pub fn to_hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

impl std::fmt::Display for Hash256 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// Calculates SHA-256 over raw input bytes.
pub fn sha256(input: &[u8]) -> Hash256 {
    let digest = Sha256::digest(input);

    let mut output = [0u8; 32];
    output.copy_from_slice(&digest);

    Hash256(output)
}

/// Calculates BLAKE3 over raw input bytes.
///
/// The default BLAKE3 hash mode produces a 256-bit digest.
pub fn blake3_hash(input: &[u8]) -> Hash256 {
    let digest = blake3::hash(input);

    Hash256(*digest.as_bytes())
}

/// Calculates a hash using the selected experimental algorithm.
pub fn hash_bytes(algorithm: HashAlgorithm, input: &[u8]) -> Hash256 {
    match algorithm {
        HashAlgorithm::Sha256 => sha256(input),
        HashAlgorithm::Blake3 => blake3_hash(input),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_empty_input_matches_known_vector() {
        let result = sha256(b"");

        assert_eq!(
            result.to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb924\
             27ae41e4649b934ca495991b7852b855"
                .replace(' ', "")
        );
    }

    #[test]
    fn sha256_abc_matches_known_vector() {
        let result = sha256(b"abc");

        assert_eq!(
            result.to_hex(),
            "ba7816bf8f01cfea414140de5dae2223\
             b00361a396177a9cb410ff61f20015ad"
                .replace(' ', "")
        );
    }

    #[test]
    fn blake3_empty_input_matches_known_vector() {
        let result = blake3_hash(b"");

        assert_eq!(
            result.to_hex(),
            "af1349b9f5f9a1a6a0404dea36dcc949\
             9bcb25c9adc112b7cc9a93cae41f3262"
                .replace(' ', "")
        );
    }

    #[test]
    fn blake3_abc_matches_known_vector() {
        let result = blake3_hash(b"abc");

        assert_eq!(
            result.to_hex(),
            "6437b3ac38465133ffb63b75273a8db5\
             48c558465d79db03fd359c6cd5bd9d85"
                .replace(' ', "")
        );
    }

    #[test]
    fn both_algorithms_produce_256_bit_hashes() {
        let sha = sha256(b"NOVA");
        let blake = blake3_hash(b"NOVA");

        assert_eq!(sha.as_bytes().len(), 32);
        assert_eq!(blake.as_bytes().len(), 32);
    }

    #[test]
    fn algorithm_selector_uses_correct_implementation() {
        let input = b"NOVA experimental hashing";

        assert_eq!(hash_bytes(HashAlgorithm::Sha256, input), sha256(input));

        assert_eq!(hash_bytes(HashAlgorithm::Blake3, input), blake3_hash(input));
    }

    #[test]
    fn different_algorithms_produce_different_outputs() {
        let input = b"NOVA";

        assert_ne!(sha256(input), blake3_hash(input));
    }

    #[test]
    fn identical_input_produces_identical_hashes() {
        let input = b"NOVA deterministic test";

        assert_eq!(sha256(input), sha256(input));
        assert_eq!(blake3_hash(input), blake3_hash(input));
    }
}
