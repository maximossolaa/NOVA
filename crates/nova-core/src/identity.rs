//! Experimental cryptographic identity support for NOVA.
//!
//! This module provides:
//! - Ed25519 key generation using operating-system randomness.
//! - Public-key representation.
//! - Digital message signatures.
//! - Strict signature verification.
//! - Experimental address derivation.
//!
//! This is not yet a finalized NOVA identity or transaction protocol.

use std::fmt;

use ed25519_dalek::{Signature as DalekSignature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const SIGNATURE_DOMAIN: &[u8] = b"NOVA-IDENTITY-SIGNATURE\0";
const SIGNATURE_FORMAT_VERSION: u16 = 1;

const ADDRESS_DOMAIN: &[u8] = b"NOVA-ADDRESS\0";
const ADDRESS_FORMAT_VERSION: u8 = 1;

const SECRET_KEY_LENGTH: usize = 32;
const PUBLIC_KEY_LENGTH: usize = 32;
const SIGNATURE_LENGTH: usize = 64;

/// An identity containing a private Ed25519 signing key.
///
/// The private key is never exposed through this API.
///
/// The underlying signing key uses zeroization on drop.
pub struct Identity {
    signing_key: SigningKey,
}

impl Identity {
    /// Generates a new identity using the operating system CSPRNG.
    ///
    /// Fails closed if the operating system cannot provide secure randomness.
    pub fn generate() -> Result<Self, IdentityError> {
        let mut secret = Zeroizing::new([0u8; SECRET_KEY_LENGTH]);

        getrandom::fill(secret.as_mut()).map_err(|_| IdentityError::RandomnessUnavailable)?;

        Ok(Self::from_seed(&secret))
    }

    /// Constructs an identity from an existing 32-byte secret seed.
    ///
    /// The caller is responsible for securely obtaining and protecting
    /// the supplied secret material.
    pub fn from_secret_bytes(secret: [u8; SECRET_KEY_LENGTH]) -> Self {
        let secret = Zeroizing::new(secret);

        Self::from_seed(&secret)
    }

    fn from_seed(secret: &[u8; SECRET_KEY_LENGTH]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(secret),
        }
    }

    /// Returns the corresponding public key.
    pub fn public_key(&self) -> PublicKey {
        PublicKey(self.signing_key.verifying_key().to_bytes())
    }

    /// Derives the experimental NOVA address.
    pub fn address(&self) -> Address {
        self.public_key().address()
    }

    /// Signs a message using domain-separated Ed25519.
    ///
    /// The signature covers:
    /// - A NOVA-specific domain identifier.
    /// - A signature format version.
    /// - The message length.
    /// - The original message.
    pub fn sign_message(&self, message: &[u8]) -> Result<Signature, IdentityError> {
        let preimage = signature_preimage(message)?;

        let signature = self.signing_key.sign(&preimage);

        Ok(Signature(signature.to_bytes()))
    }
}

/// A validated Ed25519 public key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey([u8; PUBLIC_KEY_LENGTH]);

impl PublicKey {
    /// Parses and validates a public key from its 32-byte representation.
    pub fn from_bytes(bytes: [u8; PUBLIC_KEY_LENGTH]) -> Result<Self, IdentityError> {
        VerifyingKey::from_bytes(&bytes).map_err(|_| IdentityError::InvalidPublicKey)?;

        Ok(Self(bytes))
    }

    /// Returns the raw public-key bytes.
    pub fn as_bytes(&self) -> &[u8; PUBLIC_KEY_LENGTH] {
        &self.0
    }

    /// Derives the experimental NOVA address from this public key.
    pub fn address(&self) -> Address {
        let mut hasher = Sha256::new();

        hasher.update(ADDRESS_DOMAIN);
        hasher.update([ADDRESS_FORMAT_VERSION]);
        hasher.update(self.0);

        let digest = hasher.finalize();

        let mut bytes = [0u8; ADDRESS_LENGTH];
        bytes.copy_from_slice(&digest);

        Address(bytes)
    }

    /// Strictly verifies a domain-separated message signature.
    pub fn verify_message(
        &self,
        message: &[u8],
        signature: &Signature,
    ) -> Result<(), IdentityError> {
        let verifying_key =
            VerifyingKey::from_bytes(&self.0).map_err(|_| IdentityError::InvalidPublicKey)?;

        let preimage = signature_preimage(message)?;

        let signature = DalekSignature::from_bytes(&signature.0);

        verifying_key
            .verify_strict(&preimage, &signature)
            .map_err(|_| IdentityError::SignatureVerificationFailed)
    }
}

/// An Ed25519 digital signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature([u8; SIGNATURE_LENGTH]);

impl Signature {
    /// Constructs a signature from its fixed-size byte representation.
    ///
    /// Cryptographic validity is checked during verification.
    pub fn from_bytes(bytes: [u8; SIGNATURE_LENGTH]) -> Self {
        Self(bytes)
    }

    /// Returns the raw signature bytes.
    pub fn as_bytes(&self) -> &[u8; SIGNATURE_LENGTH] {
        &self.0
    }
}

/// Length of an address in bytes.
///
/// 32 bytes, not the 20 used by Bitcoin and Ethereum. Those two hashed the
/// public key to shorten it; NOVA hashes it for cryptographic agility, so the
/// address survives a change of signature scheme. ML-DSA public keys are 1312
/// bytes or more, which an address that were the raw key could not absorb.
/// With the size fixed at 32, 160-bit truncation would buy nothing.
pub const ADDRESS_LENGTH: usize = 32;

/// Textual prefix of an address.
pub const ADDRESS_PREFIX: &str = "nova:";

/// An experimental NOVA address.
///
/// The address is the 32-byte digest of the public key, held as bytes rather
/// than as text. Text is a presentation format: keeping it as the canonical
/// value would mean validating it on every use and would let two spellings of
/// the same address (uppercase, missing prefix) compare as different, which is
/// how duplicate balances are born.
///
/// This representation is not a finalized network address format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Address([u8; ADDRESS_LENGTH]);

impl Address {
    /// Builds an address from its raw bytes.
    pub const fn from_bytes(bytes: [u8; ADDRESS_LENGTH]) -> Self {
        Self(bytes)
    }

    /// Returns the raw address bytes.
    pub fn as_bytes(&self) -> &[u8; ADDRESS_LENGTH] {
        &self.0
    }

    /// Parses an address from its textual form.
    ///
    /// Accepts exactly `nova:` followed by 64 lowercase hexadecimal digits.
    /// Uppercase, a missing or wrong prefix, and any other length are rejected
    /// rather than normalised: silently accepting `NOVA:AB..` would let two
    /// inputs mean the same address while comparing as different.
    pub fn parse(text: &str) -> Result<Self, IdentityError> {
        let body = text
            .strip_prefix(ADDRESS_PREFIX)
            .ok_or(IdentityError::InvalidAddress)?;

        if body.len() != ADDRESS_LENGTH * 2 {
            return Err(IdentityError::InvalidAddress);
        }

        let mut bytes = [0u8; ADDRESS_LENGTH];

        let (pairs, _) = body.as_bytes().as_chunks::<2>();

        for (index, pair) in pairs.iter().enumerate() {
            let high = decode_hex_digit(pair[0]).ok_or(IdentityError::InvalidAddress)?;
            let low = decode_hex_digit(pair[1]).ok_or(IdentityError::InvalidAddress)?;

            bytes[index] = (high << 4) | low;
        }

        Ok(Self(bytes))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(ADDRESS_PREFIX)?;
        f.write_str(&encode_hex(&self.0))
    }
}

impl std::str::FromStr for Address {
    type Err = IdentityError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

/// Errors produced by the identity subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityError {
    RandomnessUnavailable,
    InvalidPublicKey,
    InvalidAddress,
    SignatureVerificationFailed,
    MessageTooLarge,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::RandomnessUnavailable => "operating system could not provide secure randomness",
            Self::InvalidPublicKey => "invalid Ed25519 public key",
            Self::InvalidAddress => "invalid NOVA address",
            Self::SignatureVerificationFailed => "Ed25519 signature verification failed",
            Self::MessageTooLarge => "message length cannot be represented by the signature format",
        };

        f.write_str(message)
    }
}

impl std::error::Error for IdentityError {}

fn signature_preimage(message: &[u8]) -> Result<Vec<u8>, IdentityError> {
    let message_length =
        u64::try_from(message.len()).map_err(|_| IdentityError::MessageTooLarge)?;

    let mut preimage = Vec::with_capacity(SIGNATURE_DOMAIN.len() + 2 + 8 + message.len());

    preimage.extend_from_slice(SIGNATURE_DOMAIN);

    preimage.extend_from_slice(&SIGNATURE_FORMAT_VERSION.to_be_bytes());

    preimage.extend_from_slice(&message_length.to_be_bytes());

    preimage.extend_from_slice(message);

    Ok(preimage)
}

fn decode_hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";

    let mut output = String::with_capacity(bytes.len() * 2);

    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_identity() -> Identity {
        Identity::from_secret_bytes([7u8; SECRET_KEY_LENGTH])
    }

    #[test]
    fn generates_identity_with_valid_public_key() {
        let identity = Identity::generate().unwrap();

        let public_key = identity.public_key();

        assert_eq!(public_key.as_bytes().len(), PUBLIC_KEY_LENGTH);
    }

    #[test]
    fn deterministic_secret_produces_deterministic_public_key() {
        let first = test_identity();
        let second = test_identity();

        assert_eq!(first.public_key(), second.public_key());
    }

    #[test]
    fn valid_signature_is_accepted() {
        let identity = test_identity();

        let message = b"NOVA experimental identity test";

        let signature = identity.sign_message(message).unwrap();

        assert!(identity
            .public_key()
            .verify_message(message, &signature)
            .is_ok());
    }

    #[test]
    fn modified_message_is_rejected() {
        let identity = test_identity();

        let message = b"original message";
        let modified = b"modified message";

        let signature = identity.sign_message(message).unwrap();

        assert_eq!(
            identity.public_key().verify_message(modified, &signature),
            Err(IdentityError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn signature_from_another_identity_is_rejected() {
        let first = Identity::from_secret_bytes([1u8; 32]);
        let second = Identity::from_secret_bytes([2u8; 32]);

        let message = b"NOVA signature ownership test";

        let signature = first.sign_message(message).unwrap();

        assert_eq!(
            second.public_key().verify_message(message, &signature),
            Err(IdentityError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn modified_signature_is_rejected() {
        let identity = test_identity();

        let message = b"NOVA signature mutation test";

        let signature = identity.sign_message(message).unwrap();

        let mut modified_bytes = *signature.as_bytes();
        modified_bytes[0] ^= 0x01;

        let modified_signature = Signature::from_bytes(modified_bytes);

        assert_eq!(
            identity
                .public_key()
                .verify_message(message, &modified_signature),
            Err(IdentityError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn address_is_deterministic() {
        let first = test_identity();
        let second = test_identity();

        assert_eq!(first.address(), second.address());
    }

    #[test]
    fn different_identities_produce_different_addresses() {
        let first = Identity::from_secret_bytes([1u8; 32]);
        let second = Identity::from_secret_bytes([2u8; 32]);

        assert_ne!(first.address(), second.address());
    }

    #[test]
    fn address_uses_experimental_nova_prefix() {
        let identity = test_identity();

        assert!(identity.address().to_string().starts_with("nova:"));
    }

    #[test]
    fn address_is_thirty_two_bytes() {
        let identity = test_identity();

        assert_eq!(identity.address().as_bytes().len(), ADDRESS_LENGTH);
        assert_eq!(ADDRESS_LENGTH, 32);
    }

    #[test]
    fn address_text_round_trips() {
        let identity = test_identity();
        let address = identity.address();

        let text = address.to_string();
        let parsed = Address::parse(&text).unwrap();

        assert_eq!(parsed, address);
    }

    #[test]
    fn address_text_has_expected_length() {
        let text = test_identity().address().to_string();

        assert_eq!(text.len(), ADDRESS_PREFIX.len() + ADDRESS_LENGTH * 2);
    }

    #[test]
    fn address_parser_rejects_uppercase() {
        let text = test_identity().address().to_string().to_uppercase();

        assert_eq!(Address::parse(&text), Err(IdentityError::InvalidAddress));
    }

    #[test]
    fn address_parser_rejects_uppercase_hex_body() {
        let address = test_identity().address().to_string();
        let mixed = format!(
            "{}{}",
            ADDRESS_PREFIX,
            address[ADDRESS_PREFIX.len()..].to_uppercase()
        );

        assert_eq!(Address::parse(&mixed), Err(IdentityError::InvalidAddress));
    }

    #[test]
    fn address_parser_rejects_missing_prefix() {
        let address = test_identity().address().to_string();
        let body = &address[ADDRESS_PREFIX.len()..];

        assert_eq!(Address::parse(body), Err(IdentityError::InvalidAddress));
    }

    #[test]
    fn address_parser_rejects_wrong_length() {
        for body in ["", "ab", &"a".repeat(62), &"a".repeat(66)] {
            let text = format!("{ADDRESS_PREFIX}{body}");

            assert_eq!(Address::parse(&text), Err(IdentityError::InvalidAddress));
        }
    }

    #[test]
    fn address_parser_rejects_non_hex_characters() {
        let text = format!("{ADDRESS_PREFIX}{}", "z".repeat(ADDRESS_LENGTH * 2));

        assert_eq!(Address::parse(&text), Err(IdentityError::InvalidAddress));
    }

    #[test]
    fn address_parsing_is_the_inverse_of_display() {
        // Two spellings of the same address must never compare as different, so
        // the only accepted spelling is the one display produces.
        for secret in [[0u8; 32], [1u8; 32], [255u8; 32]] {
            let address = Identity::from_secret_bytes(secret).address();
            let text = address.to_string();

            assert_eq!(Address::parse(&text).unwrap(), address);
            assert_eq!(
                Address::parse(&text.to_uppercase()),
                Err(IdentityError::InvalidAddress)
            );
        }
    }

    #[test]
    fn address_from_bytes_round_trips() {
        let address = test_identity().address();
        let restored = Address::from_bytes(*address.as_bytes());

        assert_eq!(restored, address);
    }

    #[test]
    fn addresses_are_ordered_for_use_as_map_keys() {
        let first = Identity::from_secret_bytes([1u8; 32]).address();
        let second = Identity::from_secret_bytes([2u8; 32]).address();

        let mut keys = [second, first];
        keys.sort();

        assert!(keys[0] <= keys[1]);
    }

    #[test]
    fn public_key_round_trip_preserves_bytes() {
        let identity = test_identity();

        let original = identity.public_key();

        let restored = PublicKey::from_bytes(*original.as_bytes()).unwrap();

        assert_eq!(original, restored);
    }

    #[test]
    fn empty_message_can_be_signed_and_verified() {
        let identity = test_identity();

        let signature = identity.sign_message(b"").unwrap();

        assert!(identity
            .public_key()
            .verify_message(b"", &signature)
            .is_ok());
    }
}
