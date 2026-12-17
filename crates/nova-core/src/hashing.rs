//! Experimental hashing module for NOVA.
//!
//! This module compares SHA-256 and BLAKE3.
//!
//! Domain separation is experimental and is not yet a finalized
//! NOVA protocol specification.

use sha2::{Digest, Sha256};

/// Experimental hashing algorithms under evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha256,
    Blake3,
}

/// Experimental object domains.
///
/// Numeric identifiers are provisional and must not be treated
/// as finalized protocol constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum HashDomain {
    Transaction = 1,
    Block = 2,
    SignedTransaction = 3,
    /// Account state commitment.
    ///
    /// Its own domain so that a state root can never be confused with a merkle
    /// root or a block hash, even though all three are 32 bytes.
    State = 4,
    /// Genesis allocation commitment.
    ///
    /// Distinct from `State` because the two commit to different things: the
    /// allocation as written, and the state it produces. They must not collide,
    /// or a tool could not tell which one it is holding.
    Genesis = 5,
}

/// Experimental domain separation format version.
pub const DOMAIN_FORMAT_VERSION: u16 = 1;

/// Fixed-size 256-bit hash output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

/// Fixed-size header used by the experimental domain separation format.
///
/// Layout:
///
/// MAGIC           = b"NOVA-HASH\0" (10 bytes)
/// FORMAT_VERSION  = u16 big-endian (2 bytes)
/// DOMAIN_ID       = u16 big-endian (2 bytes)
/// PAYLOAD_LENGTH  = u64 big-endian (8 bytes)
///
/// Total: 22 bytes.
fn build_domain_header(domain: HashDomain, payload_length: u64) -> [u8; 22] {
    let mut header = [0u8; 22];

    header[0..10].copy_from_slice(b"NOVA-HASH\0");
    header[10..12].copy_from_slice(&DOMAIN_FORMAT_VERSION.to_be_bytes());
    header[12..14].copy_from_slice(&(domain as u16).to_be_bytes());
    header[14..22].copy_from_slice(&payload_length.to_be_bytes());

    header
}

/// Builds the experimental domain-separated preimage.
///
/// Format:
///
/// MAGIC                  = b"NOVA-HASH\0"
/// FORMAT_VERSION        = u16 big-endian
/// DOMAIN_ID             = u16 big-endian
/// PAYLOAD_LENGTH        = u64 big-endian
/// PAYLOAD               = exact payload bytes
///
/// The explicit payload length makes the encoding unambiguous.
pub fn build_domain_preimage(domain: HashDomain, payload: &[u8]) -> Result<Vec<u8>, String> {
    let payload_length =
        u64::try_from(payload.len()).map_err(|_| "payload length exceeds u64".to_owned())?;

    let total_length = 22usize
        .checked_add(payload.len())
        .ok_or_else(|| "preimage length overflow".to_owned())?;

    let header = build_domain_header(domain, payload_length);

    let mut preimage = Vec::new();

    preimage
        .try_reserve_exact(total_length)
        .map_err(|error| format!("unable to reserve preimage memory: {error}"))?;

    preimage.extend_from_slice(&header);
    preimage.extend_from_slice(payload);

    Ok(preimage)
}

/// Calculates a domain-separated hash incrementally.
///
/// The hash input is exactly:
///
/// MAGIC || FORMAT_VERSION || DOMAIN_ID || PAYLOAD_LENGTH || PAYLOAD
///
/// Unlike building a complete preimage, this function feeds the
/// header and payload directly into the selected hashing algorithm.
///
/// This avoids allocating and copying a second buffer containing
/// the complete payload.
pub fn hash_bytes_with_domain(
    algorithm: HashAlgorithm,
    domain: HashDomain,
    payload: &[u8],
) -> Result<Hash256, String> {
    let payload_length =
        u64::try_from(payload.len()).map_err(|_| "payload length exceeds u64".to_owned())?;

    let header = build_domain_header(domain, payload_length);

    let result = match algorithm {
        HashAlgorithm::Sha256 => {
            let mut hasher = Sha256::new();

            hasher.update(header);
            hasher.update(payload);

            let digest = hasher.finalize();

            let mut output = [0u8; 32];
            output.copy_from_slice(&digest);

            Hash256(output)
        }

        HashAlgorithm::Blake3 => {
            let mut hasher = blake3::Hasher::new();

            hasher.update(&header);
            hasher.update(payload);

            Hash256(*hasher.finalize().as_bytes())
        }
    };

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_empty_input_matches_known_vector() {
        assert_eq!(
            sha256(b"").to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb924\
             27ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha256_abc_matches_known_vector() {
        assert_eq!(
            sha256(b"abc").to_hex(),
            "ba7816bf8f01cfea414140de5dae2223\
             b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn blake3_empty_input_matches_known_vector() {
        assert_eq!(
            blake3_hash(b"").to_hex(),
            "af1349b9f5f9a1a6a0404dea36dcc949\
             9bcb25c9adc112b7cc9a93cae41f3262"
        );
    }

    #[test]
    fn blake3_abc_matches_known_vector() {
        assert_eq!(
            blake3_hash(b"abc").to_hex(),
            "6437b3ac38465133ffb63b75273a8db5\
             48c558465d79db03fd359c6cd5bd9d85"
        );
    }

    #[test]
    fn both_algorithms_produce_256_bit_hashes() {
        assert_eq!(sha256(b"NOVA").as_bytes().len(), 32);
        assert_eq!(blake3_hash(b"NOVA").as_bytes().len(), 32);
    }

    #[test]
    fn algorithm_selector_uses_correct_implementation() {
        let input = b"NOVA experimental hashing";

        assert_eq!(hash_bytes(HashAlgorithm::Sha256, input), sha256(input));
        assert_eq!(hash_bytes(HashAlgorithm::Blake3, input), blake3_hash(input));
    }

    #[test]
    fn different_algorithms_produce_different_outputs() {
        assert_ne!(sha256(b"NOVA"), blake3_hash(b"NOVA"));
    }

    #[test]
    fn identical_input_produces_identical_hashes() {
        let input = b"NOVA deterministic test";

        assert_eq!(sha256(input), sha256(input));
        assert_eq!(blake3_hash(input), blake3_hash(input));
    }

    #[test]
    fn domain_header_has_expected_structure() {
        let header = build_domain_header(HashDomain::Transaction, 3);

        let expected = [
            0x4e, 0x4f, 0x56, 0x41, 0x2d, 0x48, 0x41, 0x53, 0x48, 0x00, 0x00, 0x01, 0x00, 0x01,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
        ];

        assert_eq!(header, expected);
    }

    #[test]
    fn signed_transaction_domain_uses_identifier_three() {
        assert_eq!(HashDomain::Transaction as u16, 1);
        assert_eq!(HashDomain::Block as u16, 2);
        assert_eq!(HashDomain::SignedTransaction as u16, 3);
    }

    #[test]
    fn domain_preimage_has_expected_structure() {
        let preimage = build_domain_preimage(HashDomain::Transaction, b"abc").unwrap();

        let expected = concat!(
            "4e4f56412d4841534800",
            "0001",
            "0001",
            "0000000000000003",
            "616263"
        );

        let actual = preimage
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        assert_eq!(actual, expected);
    }

    #[test]
    fn sha256_domain_separation_matches_fixed_vector() {
        let result =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, b"abc").unwrap();

        assert_eq!(
            result.to_hex(),
            "ecaab92cbb0d372b77de85abe931a0a2\
             dcf0d8261b959c3d4a9850d29368170d"
        );
    }

    #[test]
    fn incremental_sha256_matches_preimage_hash() {
        let payload = b"NOVA incremental hashing test";

        let preimage = build_domain_preimage(HashDomain::Transaction, payload).unwrap();

        let expected = sha256(&preimage);

        let actual =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, payload)
                .unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn incremental_blake3_matches_preimage_hash() {
        let payload = b"NOVA incremental hashing test";

        let preimage = build_domain_preimage(HashDomain::Block, payload).unwrap();

        let expected = blake3_hash(&preimage);

        let actual =
            hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Block, payload).unwrap();

        assert_eq!(actual, expected);
    }

    #[test]
    fn different_domains_produce_different_preimages() {
        let transaction = build_domain_preimage(HashDomain::Transaction, b"same").unwrap();

        let block = build_domain_preimage(HashDomain::Block, b"same").unwrap();

        assert_ne!(transaction, block);
    }

    #[test]
    fn signed_transaction_domain_differs_from_transaction_domain() {
        let transaction = build_domain_preimage(HashDomain::Transaction, b"same").unwrap();

        let signed_transaction =
            build_domain_preimage(HashDomain::SignedTransaction, b"same").unwrap();

        assert_ne!(transaction, signed_transaction);
    }

    #[test]
    fn different_domains_produce_different_sha256_hashes() {
        let transaction =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, b"same")
                .unwrap();

        let block =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Block, b"same").unwrap();

        assert_ne!(transaction, block);
    }

    #[test]
    fn different_domains_produce_different_blake3_hashes() {
        let transaction =
            hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Transaction, b"same")
                .unwrap();

        let block =
            hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Block, b"same").unwrap();

        assert_ne!(transaction, block);
    }

    #[test]
    fn domain_hashing_is_repeatable() {
        let first = hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Transaction, b"NOVA")
            .unwrap();

        let second =
            hash_bytes_with_domain(HashAlgorithm::Blake3, HashDomain::Transaction, b"NOVA")
                .unwrap();

        assert_eq!(first, second);
    }

    #[test]
    fn domain_hash_changes_when_payload_changes() {
        let first = hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, b"NOVA")
            .unwrap();

        let second =
            hash_bytes_with_domain(HashAlgorithm::Sha256, HashDomain::Transaction, b"NOVA2")
                .unwrap();

        assert_ne!(first, second);
    }
}
