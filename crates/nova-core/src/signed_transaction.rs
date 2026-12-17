//! Experimental signed transactions for NOVA.
//!
//! This module provides Ed25519-authenticated transactions with
//! network-specific domain separation.
//!
//! This is not a finalized NOVA transaction protocol.

use std::fmt;

use crate::identity::{Identity, IdentityError, PublicKey, Signature};
use crate::resource_limits::{ResourceLimitError, ResourceLimits};
use crate::Transaction;

const SIGNED_TRANSACTION_DOMAIN: &[u8] = b"NOVA-SIGNED-TRANSACTION\0";
const SIGNED_TRANSACTION_SCHEMA_VERSION: u16 = 1;

const MAX_TRANSACTION_STRING_BYTES: usize = 64 * 1024;
const MAX_TRANSACTION_MESSAGE_BYTES: usize = 4 * 1024 * 1024;

/// An experimentally signed NOVA transaction.
///
/// The network identifier is fixed at 32 bytes to prevent ambiguity
/// between different network identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedTransaction {
    pub network_id: [u8; 32],
    pub transaction: Transaction,
    pub public_key: PublicKey,
    pub signature: Signature,
}

/// Errors produced by signed transaction operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedTransactionError {
    InvalidTransaction(String),
    ResourceLimit(ResourceLimitError),
    Identity(IdentityError),
    SenderPublicKeyMismatch,
    MessageTooLarge,
}

impl fmt::Display for SignedTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransaction(message) => {
                write!(f, "invalid transaction: {message}")
            }
            Self::ResourceLimit(error) => {
                write!(f, "transaction resource limit: {error:?}")
            }
            Self::Identity(error) => {
                write!(f, "identity error: {error}")
            }
            Self::SenderPublicKeyMismatch => {
                write!(f, "transaction sender does not match public key address")
            }
            Self::MessageTooLarge => {
                write!(f, "signed transaction message exceeds supported size")
            }
        }
    }
}

impl std::error::Error for SignedTransactionError {}

impl From<IdentityError> for SignedTransactionError {
    fn from(error: IdentityError) -> Self {
        Self::Identity(error)
    }
}

impl From<ResourceLimitError> for SignedTransactionError {
    fn from(error: ResourceLimitError) -> Self {
        Self::ResourceLimit(error)
    }
}

impl SignedTransaction {
    /// Creates and signs a transaction using an identity.
    ///
    /// The transaction sender must match the identity address.
    pub fn sign(
        identity: &Identity,
        network_id: [u8; 32],
        transaction: Transaction,
    ) -> Result<Self, SignedTransactionError> {
        let limits = default_limits();

        Self::sign_with_limits(identity, network_id, transaction, &limits)
    }

    /// Creates and signs a transaction using caller-defined resource limits.
    pub fn sign_with_limits(
        identity: &Identity,
        network_id: [u8; 32],
        transaction: Transaction,
        limits: &ResourceLimits,
    ) -> Result<Self, SignedTransactionError> {
        transaction
            .validate_structure()
            .map_err(|error| SignedTransactionError::InvalidTransaction(error.to_string()))?;

        limits.validate_transaction(&transaction)?;

        let public_key = identity.public_key();

        if transaction.sender != public_key.address().to_string() {
            return Err(SignedTransactionError::SenderPublicKeyMismatch);
        }

        let message = transaction_signing_message(&network_id, &transaction)?;

        let signature = identity.sign_message(&message)?;

        Ok(Self {
            network_id,
            transaction,
            public_key,
            signature,
        })
    }

    /// Verifies transaction structure, sender ownership and signature.
    pub fn verify(&self) -> Result<(), SignedTransactionError> {
        let limits = default_limits();

        self.verify_with_limits(&limits)
    }

    /// Verifies the transaction using caller-defined resource limits.
    pub fn verify_with_limits(
        &self,
        limits: &ResourceLimits,
    ) -> Result<(), SignedTransactionError> {
        self.transaction
            .validate_structure()
            .map_err(|error| SignedTransactionError::InvalidTransaction(error.to_string()))?;

        limits.validate_transaction(&self.transaction)?;

        if self.transaction.sender != self.public_key.address().to_string() {
            return Err(SignedTransactionError::SenderPublicKeyMismatch);
        }

        let message = transaction_signing_message(&self.network_id, &self.transaction)?;

        self.public_key.verify_message(&message, &self.signature)?;

        Ok(())
    }
}

/// Creates the deterministic message covered by the transaction signature.
///
/// The encoding uses fixed-width integers and length-prefixed strings.
///
/// Covered fields:
/// - Transaction-specific domain.
/// - Signed transaction schema version.
/// - Network identifier.
/// - Sender.
/// - Recipient.
/// - Amount.
/// - Nonce.
fn transaction_signing_message(
    network_id: &[u8; 32],
    transaction: &Transaction,
) -> Result<Vec<u8>, SignedTransactionError> {
    let sender_length = u64::try_from(transaction.sender.len())
        .map_err(|_| SignedTransactionError::MessageTooLarge)?;

    let recipient_length = u64::try_from(transaction.recipient.len())
        .map_err(|_| SignedTransactionError::MessageTooLarge)?;

    let total_length = SIGNED_TRANSACTION_DOMAIN
        .len()
        .checked_add(2)
        .and_then(|value| value.checked_add(32))
        .and_then(|value| value.checked_add(8))
        .and_then(|value| value.checked_add(transaction.sender.len()))
        .and_then(|value| value.checked_add(8))
        .and_then(|value| value.checked_add(transaction.recipient.len()))
        .and_then(|value| value.checked_add(16))
        .and_then(|value| value.checked_add(8))
        .ok_or(SignedTransactionError::MessageTooLarge)?;

    if total_length > MAX_TRANSACTION_MESSAGE_BYTES {
        return Err(SignedTransactionError::MessageTooLarge);
    }

    let mut message = Vec::with_capacity(total_length);

    message.extend_from_slice(SIGNED_TRANSACTION_DOMAIN);

    message.extend_from_slice(&SIGNED_TRANSACTION_SCHEMA_VERSION.to_be_bytes());

    message.extend_from_slice(network_id);

    message.extend_from_slice(&sender_length.to_be_bytes());
    message.extend_from_slice(transaction.sender.as_bytes());

    message.extend_from_slice(&recipient_length.to_be_bytes());
    message.extend_from_slice(transaction.recipient.as_bytes());

    message.extend_from_slice(&transaction.amount.to_be_bytes());

    message.extend_from_slice(&transaction.nonce.to_be_bytes());

    Ok(message)
}

/// Default resource limits for signed transactions.
///
/// These are implementation safeguards, not finalized protocol parameters.
fn default_limits() -> ResourceLimits {
    ResourceLimits {
        max_cbor_bytes: MAX_TRANSACTION_MESSAGE_BYTES,
        max_transactions_per_block: 0,
        max_string_bytes: MAX_TRANSACTION_STRING_BYTES,
        max_cbor_depth: 64,
        max_collection_items: 100_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_identity() -> Identity {
        Identity::from_secret_bytes([7u8; 32])
    }

    fn test_network() -> [u8; 32] {
        [1u8; 32]
    }

    fn test_transaction(identity: &Identity) -> Transaction {
        Transaction {
            sender: identity.address().to_string(),
            recipient: "nova:recipient".to_owned(),
            amount: 100,
            nonce: 1,
        }
    }

    fn signed_transaction() -> SignedTransaction {
        let identity = test_identity();

        SignedTransaction::sign(&identity, test_network(), test_transaction(&identity)).unwrap()
    }

    #[test]
    fn creates_and_verifies_signed_transaction() {
        let signed = signed_transaction();

        assert!(signed.verify().is_ok());
    }

    #[test]
    fn rejects_modified_amount() {
        let mut signed = signed_transaction();

        signed.transaction.amount += 1;

        assert!(signed.verify().is_err());
    }

    #[test]
    fn rejects_modified_recipient() {
        let mut signed = signed_transaction();

        signed.transaction.recipient = "nova:attacker".to_owned();

        assert!(signed.verify().is_err());
    }

    #[test]
    fn rejects_modified_nonce() {
        let mut signed = signed_transaction();

        signed.transaction.nonce += 1;

        assert!(signed.verify().is_err());
    }

    #[test]
    fn rejects_modified_network_id() {
        let mut signed = signed_transaction();

        signed.network_id = [2u8; 32];

        assert!(signed.verify().is_err());
    }

    #[test]
    fn rejects_modified_sender() {
        let mut signed = signed_transaction();

        signed.transaction.sender = "nova:attacker".to_owned();

        assert_eq!(
            signed.verify(),
            Err(SignedTransactionError::SenderPublicKeyMismatch)
        );
    }

    #[test]
    fn rejects_zero_amount() {
        let identity = test_identity();

        let transaction = Transaction {
            amount: 0,
            ..test_transaction(&identity)
        };

        assert!(SignedTransaction::sign(&identity, test_network(), transaction).is_err());
    }

    #[test]
    fn rejects_sender_from_another_identity() {
        let first = Identity::from_secret_bytes([1u8; 32]);
        let second = Identity::from_secret_bytes([2u8; 32]);

        let transaction = test_transaction(&first);

        assert_eq!(
            SignedTransaction::sign(&second, test_network(), transaction).unwrap_err(),
            SignedTransactionError::SenderPublicKeyMismatch
        );
    }

    #[test]
    fn different_networks_produce_different_signatures() {
        let identity = test_identity();
        let transaction = test_transaction(&identity);

        let first = SignedTransaction::sign(&identity, [1u8; 32], transaction.clone()).unwrap();

        let second = SignedTransaction::sign(&identity, [2u8; 32], transaction).unwrap();

        assert_ne!(first.signature, second.signature);

        assert!(first.verify().is_ok());
        assert!(second.verify().is_ok());
    }

    #[test]
    fn rejects_transaction_above_string_limit() {
        let identity = test_identity();

        let transaction = Transaction {
            recipient: "a".repeat(MAX_TRANSACTION_STRING_BYTES + 1),
            ..test_transaction(&identity)
        };

        assert!(SignedTransaction::sign(&identity, test_network(), transaction).is_err());
    }
}
