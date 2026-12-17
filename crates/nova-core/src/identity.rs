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

    /// Derives an experimental NOVA address from this public key.
    pub fn address(&self) -> Address {
        let mut hasher = Sha256::new();

        hasher.update(ADDRESS_DOMAIN);
        hasher.update([ADDRESS_FORMAT_VERSION]);
        hasher.update(self.0);

        let digest = hasher.finalize();

        Address(format!("nova:{}", encode_hex(&digest)))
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

/// An experimental NOVA address.
///
/// This representation is not a finalized network address format.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Address(String);

impl Address {
    /// Returns the textual address representation.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Errors produced by the identity subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityError {
    RandomnessUnavailable,
    InvalidPublicKey,
    SignatureVerificationFailed,
    MessageTooLarge,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::RandomnessUnavailable => "operating system could not provide secure randomness",
            Self::InvalidPublicKey => "invalid Ed25519 public key",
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

        assert!(identity.address().as_str().starts_with("nova:"));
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
