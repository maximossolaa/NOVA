//! Experimental foundational types for NOVA.
//!
//! This crate provides foundational data structures, experimental cryptographic
//! hashing, deterministic serialization and decoding, Ed25519 identity, signed
//! transactions, account state, persistent block storage, block validation, a
//! minimal node, peer messages and a TCP transport.
//!
//! **What is not implemented:** consensus (no fork choice, no finality, no
//! staking), peer discovery, fees, and issuance.
//!
//! **One gap is a security gap, not a missing feature.** `Block.transactions`
//! carries unsigned [`Transaction`] values: a block's producer can move any
//! balance without the owner signing anything. [`signed_transaction`] exists and
//! is tested, but is not yet carried in a block. Until it is, the only thing
//! protecting a balance is the honesty of the producer. See
//! `docs/REVISAO-PROFUNDA-2026-12-17b.md` §2.
//!
//! Everything here is experimental and is not part of a finalized NOVA protocol
//! specification.

pub mod block;
pub mod decoding;
pub mod genesis;
pub mod hashing;
pub mod identity;
pub mod merkle;
pub mod multisig;
pub mod node;
pub mod p2p;
pub mod relay;
pub mod resource_limits;
pub mod serialization;
pub mod signed_block;
pub mod signed_block_codec;
pub mod signed_transaction;
pub mod signed_transaction_codec;
pub mod state;
pub mod state_root;
pub mod store;
pub mod transport;
pub mod validation;

use std::fmt;

use crate::block::BlockHash;
use crate::identity::Address;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub sender: Address,
    pub recipient: Address,
    pub amount: u128,
    pub nonce: u64,
}

impl Transaction {
    pub fn validate_structure(&self) -> Result<(), ValidationError> {
        if self.sender == self.recipient {
            return Err(ValidationError::SelfTransfer);
        }

        if self.amount == 0 {
            return Err(ValidationError::ZeroAmount);
        }

        Ok(())
    }
}

/// A block header.
///
/// Every field here is committed to by the block hash, and the parent and the
/// merkle root are typed rather than free-form: a header that carried its parent
/// as a display string could claim to extend a block it does not extend, and one
/// that carried no root could commit to a body it does not describe.
///
/// The presence of the parent is the presence of the value: a genesis block has
/// `None`, and any block above height zero must have `Some`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockHeader {
    pub height: u64,
    pub parent: Option<BlockHash>,
    pub merkle_root: [u8; 32],
    /// Commitment to the account state **after** this block is applied.
    pub state_root: [u8; 32],
    pub timestamp_unix_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub header: BlockHeader,
    pub transactions: Vec<Transaction>,
}

impl Block {
    pub fn validate_structure(&self) -> Result<(), ValidationError> {
        match (self.header.height, self.header.parent) {
            (0, None) => {}
            (0, Some(_)) => return Err(ValidationError::GenesisHasParent),
            (_, None) => return Err(ValidationError::MissingParent),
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
    SelfTransfer,
    ZeroAmount,
    GenesisHasParent,
    MissingParent,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::SelfTransfer => "sender and recipient must be different",
            Self::ZeroAmount => "transaction amount must be greater than zero",
            Self::GenesisHasParent => "genesis block cannot have a parent",
            Self::MissingParent => "non-genesis block must reference a parent",
        };

        f.write_str(message)
    }
}

impl std::error::Error for ValidationError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    #[test]
    fn accepts_well_formed_transaction() {
        let transaction = Transaction {
            sender: address(1),
            recipient: address(2),
            amount: 100,
            nonce: 1,
        };

        assert!(transaction.validate_structure().is_ok());
    }

    #[test]
    fn rejects_zero_amount() {
        let transaction = Transaction {
            sender: address(1),
            recipient: address(2),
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
            sender: address(1),
            recipient: address(1),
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
                parent: None,
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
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
                parent: None,
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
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
