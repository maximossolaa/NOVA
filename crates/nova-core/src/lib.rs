//! Experimental foundational types for NOVA.
//!
//! This crate provides foundational data structures,
//! experimental cryptographic hashing, deterministic serialization,
//! decoding, Ed25519 identity support and signed transactions.
//!
//! Balances, networking, mining, staking, and consensus
//! are not implemented.
//!
//! Cryptographic hashing, identity, signed transactions and
//! serialization are experimental and are not yet part of
//! a finalized NOVA protocol specification.

pub mod block;
pub mod decoding;
pub mod hashing;
pub mod identity;
pub mod resource_limits;
pub mod serialization;
pub mod signed_transaction;
pub mod signed_transaction_codec;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub sender: String,
    pub recipient: String,
    pub amount: u128,
    pub nonce: u64,
}

impl Transaction {
    pub fn validate_structure(&self) -> Result<(), ValidationError> {
        if self.sender.trim().is_empty() {
            return Err(ValidationError::EmptySender);
        }

        if self.recipient.trim().is_empty() {
            return Err(ValidationError::EmptyRecipient);
        }

        if self.sender == self.recipient {
            return Err(ValidationError::SelfTransfer);
        }

        if self.amount == 0 {
            return Err(ValidationError::ZeroAmount);
        }

        Ok(())
    }
}

/// Opaque parent reference; it is not a cryptographic hash yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockHeader {
    pub height: u64,
    pub previous_block_id: Option<String>,
    pub timestamp_unix_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub header: BlockHeader,
    pub transactions: Vec<Transaction>,
}

impl Block {
    pub fn validate_structure(&self) -> Result<(), ValidationError> {
        match (self.header.height, &self.header.previous_block_id) {
            (0, None) => {}
            (0, Some(_)) => return Err(ValidationError::GenesisHasParent),
            (_, None) => return Err(ValidationError::MissingParent),
            (_, Some(parent)) if parent.trim().is_empty() => {
                return Err(ValidationError::EmptyParentId);
            }
            _ => {}
        }

        for transaction in &self.transactions {
            transaction.validate_structure()?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    EmptySender,
    EmptyRecipient,
    SelfTransfer,
    ZeroAmount,
    GenesisHasParent,
    MissingParent,
    EmptyParentId,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptySender => "transaction sender cannot be empty",
            Self::EmptyRecipient => "transaction recipient cannot be empty",
            Self::SelfTransfer => "sender and recipient must be different",
            Self::ZeroAmount => "transaction amount must be greater than zero",
            Self::GenesisHasParent => "genesis block cannot have a parent",
            Self::MissingParent => "non-genesis block must reference a parent",
            Self::EmptyParentId => "parent block reference cannot be empty",
        };

        f.write_str(message)
    }
}

impl std::error::Error for ValidationError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_well_formed_transaction() {
        let transaction = Transaction {
            sender: "alice".to_owned(),
            recipient: "bob".to_owned(),
            amount: 100,
            nonce: 1,
        };

        assert!(transaction.validate_structure().is_ok());
    }

    #[test]
    fn rejects_zero_amount() {
        let transaction = Transaction {
            sender: "alice".to_owned(),
            recipient: "bob".to_owned(),
            amount: 0,
            nonce: 1,
        };

        assert_eq!(
            transaction.validate_structure(),
            Err(ValidationError::ZeroAmount)
        );
    }

    #[test]
    fn rejects_self_transfer() {
        let transaction = Transaction {
            sender: "alice".to_owned(),
            recipient: "alice".to_owned(),
            amount: 100,
            nonce: 1,
        };

        assert_eq!(
            transaction.validate_structure(),
            Err(ValidationError::SelfTransfer)
        );
    }

    #[test]
    fn accepts_genesis_block_without_parent() {
        let block = Block {
            header: BlockHeader {
                height: 0,
                previous_block_id: None,
                timestamp_unix_seconds: 1,
            },
            transactions: vec![],
        };

        assert!(block.validate_structure().is_ok());
    }

    #[test]
    fn rejects_non_genesis_block_without_parent() {
        let block = Block {
            header: BlockHeader {
                height: 1,
                previous_block_id: None,
                timestamp_unix_seconds: 2,
            },
            transactions: vec![],
        };

        assert_eq!(
            block.validate_structure(),
            Err(ValidationError::MissingParent)
        );
    }
}
