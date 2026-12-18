//! Experimental signed transactions for NOVA.
//!
//! This module provides Ed25519-authenticated transactions with
//! network-specific domain separation.
//!
//! This is not a finalized NOVA transaction protocol.

use std::fmt;

use crate::identity::{Address, Identity, IdentityError, PublicKey, Signature, ADDRESS_LENGTH};
use crate::resource_limits::{ResourceLimitError, ResourceLimits};
use crate::Transaction;

const SIGNED_TRANSACTION_DOMAIN: &[u8] = b"NOVA-SIGNED-TRANSACTION\0";

/// Domain of the signature over a genesis allocation.
///
/// Separate from the transfer domain because the two say different things: a
/// transfer debits an account that exists, an allocation creates one. One domain
/// for both would let a signed allocation be replayed as a transfer, or the
/// reverse.
const ALLOCATION_DOMAIN: &[u8] = b"NOVA-GENESIS-ALLOCATION\0";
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
    /// A genesis allocation that is not signed by the account it credits.
    AllocationNotSignedByRecipient,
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
            Self::AllocationNotSignedByRecipient => {
                write!(
                    f,
                    "a genesis allocation must be signed by the account it credits"
                )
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

        if transaction.sender != public_key.address() {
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

    /// Signs a genesis allocation.
    ///
    /// A genesis body is not a list of transfers: it is the initial allocation,
    /// and there is no earlier state to debit. The transfer rule (sender and
    /// recipient differ) therefore does not apply, but the statement is still
    /// signed — by the account it credits — so that the allocation cannot be
    /// rewritten by whoever produces the block that carries it.
    pub fn sign_allocation(
        identity: &Identity,
        network_id: [u8; 32],
        recipient: Address,
        amount: u128,
        nonce: u64,
    ) -> Result<Self, SignedTransactionError> {
        if recipient != identity.address() {
            return Err(SignedTransactionError::AllocationNotSignedByRecipient);
        }

        let message = allocation_signing_message(&network_id, &recipient, amount, nonce);

        let signature = identity.sign_message(&message)?;

        Ok(Self {
            network_id,
            transaction: Transaction {
                sender: recipient,
                recipient,
                amount,
                // An allocation is not a payment and rewards no producer: the
                // genesis has no sender to charge and no block to be paid for. The
                // floor applies to transfers, which is where a block could
                // otherwise be filled for free.
                fee: 0,
                nonce,
            },
            public_key: identity.public_key(),
            signature,
        })
    }

    /// Verifies a genesis allocation.
    ///
    /// The signature must be the recipient's over the allocation itself. The
    /// transfer rule is not applied, because an allocation is not a transfer.
    /// Reads a signed transaction that was signed as an allocation, for the
    /// genesis body.
    ///
    /// Exists because the two kinds are signed over different preimages: an
    /// allocation's signature is the recipient's over the allocation, and a
    /// transfer's is the sender's over the transfer. A reader that treats every
    /// genesis entry as a transfer therefore rejects an honest genesis.
    pub fn as_allocation(self) -> Result<Self, SignedTransactionError> {
        self.verify_allocation()?;
        Ok(self)
    }

    pub fn verify_allocation(&self) -> Result<(), SignedTransactionError> {
        if self.transaction.sender != self.transaction.recipient {
            return Err(SignedTransactionError::InvalidTransaction(
                "a genesis allocation must credit its own sender".to_string(),
            ));
        }

        if self.public_key.address() != self.transaction.recipient {
            return Err(SignedTransactionError::AllocationNotSignedByRecipient);
        }

        let message = allocation_signing_message(
            &self.network_id,
            &self.transaction.recipient,
            self.transaction.amount,
            self.transaction.nonce,
        );

        self.public_key.verify_message(&message, &self.signature)?;

        Ok(())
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

        if self.transaction.sender != self.public_key.address() {
            return Err(SignedTransactionError::SenderPublicKeyMismatch);
        }

        let message = transaction_signing_message(&self.network_id, &self.transaction)?;

        self.public_key.verify_message(&message, &self.signature)?;

        Ok(())
    }
}

/// Creates the deterministic message covered by an allocation signature.
///
/// Covered fields: allocation domain, schema version, network identifier,
/// recipient, amount, nonce. The sender is not covered because on an allocation
/// the sender *is* the recipient.
fn allocation_signing_message(
    network_id: &[u8; 32],
    recipient: &Address,
    amount: u128,
    nonce: u64,
) -> Vec<u8> {
    let mut message = Vec::with_capacity(ALLOCATION_DOMAIN.len() + 2 + 32 + 32 + 16 + 8);

    message.extend_from_slice(ALLOCATION_DOMAIN);
    message.extend_from_slice(&SIGNED_TRANSACTION_SCHEMA_VERSION.to_be_bytes());
    message.extend_from_slice(network_id);
    message.extend_from_slice(recipient.as_bytes());
    message.extend_from_slice(&amount.to_be_bytes());
    message.extend_from_slice(&nonce.to_be_bytes());

    message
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
    // Addresses are fixed-width, so the signed message has a fixed length: no
    // length prefixes are needed and there is nothing to overflow. Encoding
    // them with prefixes would still be unambiguous, but the prefixes would
    // always carry the same value.
    let total_length = SIGNED_TRANSACTION_DOMAIN
        .len()
        .checked_add(2)
        .and_then(|value| value.checked_add(32))
        .and_then(|value| value.checked_add(ADDRESS_LENGTH))
        .and_then(|value| value.checked_add(ADDRESS_LENGTH))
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

    message.extend_from_slice(transaction.sender.as_bytes());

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
    use crate::identity::Address;

    fn test_identity() -> Identity {
        Identity::from_secret_bytes([7u8; 32])
    }

    fn test_network() -> [u8; 32] {
        [1u8; 32]
    }

    fn test_transaction(identity: &Identity) -> Transaction {
        Transaction {
            sender: identity.address(),
            recipient: Address::from_bytes([9u8; 32]),
            amount: 100,
            fee: crate::MINIMUM_FEE,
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

        signed.transaction.recipient = Address::from_bytes([8u8; 32]);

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

        signed.transaction.sender = Address::from_bytes([8u8; 32]);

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
            fee: crate::MINIMUM_FEE,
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
    fn rejects_self_transfer_before_signing() {
        let identity = test_identity();

        // A recipient that is the sender must be refused before anything is
        // signed: structural validation runs first.
        let transaction = Transaction {
            recipient: identity.address(),
            ..test_transaction(&identity)
        };

        assert!(SignedTransaction::sign(&identity, test_network(), transaction).is_err());
    }
}
