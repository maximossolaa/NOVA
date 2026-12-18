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
use crate::signed_transaction::SignedTransaction;

/// The smallest fee a transfer may carry.
///
/// A floor, not a rate: it is what makes a block of free transactions impossible
/// without pricing a real payment out of reach. With 8 decimal places (decided
/// 18/12/2026) one unit is the smallest amount that exists, so no honest payment
/// is made expensive by it. See `docs/PARAMETROS-ECONOMICOS-2026-12-18.md` §9.
pub const MINIMUM_FEE: u128 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub sender: Address,
    pub recipient: Address,
    pub amount: u128,
    /// The fee paid to the producer of the block that carries this transaction.
    ///
    /// Decided in 18/12/2026: proportional to the transaction's own size, with a
    /// floor of [`MINIMUM_FEE`], and paid to the producer. Proportional to size
    /// because the cost a transaction imposes is the space it occupies, not the
    /// value it moves. The fee is inside the signed body, so a producer cannot
    /// raise it after the fact.
    pub fee: u128,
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

        if self.fee < MINIMUM_FEE {
            return Err(ValidationError::FeeBelowMinimum {
                fee: self.fee,
                minimum: MINIMUM_FEE,
            });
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
    /// The transactions, each carrying the signature of the account it spends.
    ///
    /// This is `SignedTransaction`, not `Transaction`, and that is the point: a
    /// block used to carry bare transfers, so a producer could move any balance
    /// without the owner signing anything. The signature is the only thing that
    /// makes a transfer a statement by the account it debits.
    pub transactions: Vec<SignedTransaction>,
}

impl Block {
    pub fn validate_structure(&self) -> Result<(), ValidationError> {
        match (self.header.height, self.header.parent) {
            (0, None) => {}
            (0, Some(_)) => return Err(ValidationError::GenesisHasParent),
            (_, None) => return Err(ValidationError::MissingParent),
            _ => {}
        }

        // Each signed transaction checks itself: the transfer's structure and
        // the signature over it. A block is not well formed if one of the
        // statements inside it is not.
        //
        // A genesis is the exception, and it is the only one: its body is the
        // initial allocation, not a list of transfers, so each entry is verified
        // as an allocation instead of as a transfer.
        let genesis = matches!((self.header.height, &self.header.parent), (0, None));

        for (index, transaction) in self.transactions.iter().enumerate() {
            let result = if genesis {
                transaction.verify_allocation()
            } else {
                transaction.verify()
            };

            result.map_err(|_| {
                // The index, because "some transaction in this block" is not a
                // diagnosis: a block can carry many, and the caller has to know
                // which one to look at.
                ValidationError::UnsignedTransaction { index }
            })?;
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
    /// A transaction's fee is below the floor, so a block of free transactions
    /// would be possible.
    FeeBelowMinimum {
        /// The fee the transaction carries.
        fee: u128,
        /// The smallest fee the network accepts.
        minimum: u128,
    },
    /// A transaction in the block is not correctly signed by its sender.
    UnsignedTransaction {
        /// Position of the offending transaction in the block body.
        index: usize,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::SelfTransfer => "sender and recipient must be different",
            Self::ZeroAmount => "transaction amount must be greater than zero",
            Self::GenesisHasParent => "genesis block cannot have a parent",
            Self::FeeBelowMinimum { fee, minimum } => {
                return write!(f, "transaction fee {fee} is below the minimum of {minimum}");
            }
            Self::MissingParent => "non-genesis block must reference a parent",
            Self::UnsignedTransaction { index } => {
                return write!(
                    f,
                    "transaction {index} in the block is not signed by the account it debits"
                )
            }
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
            fee: crate::MINIMUM_FEE,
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
            fee: crate::MINIMUM_FEE,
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
            fee: crate::MINIMUM_FEE,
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

/// Helpers for the crate's own tests.
///
/// A transaction in a block must be signed, so every test that only cares about
/// something else still needs a signature. Writing that fixture once is the
/// difference between a test suite that reads as its subject and one that reads
/// as setup.
#[cfg(test)]
pub(crate) mod test_support {
    use crate::identity::{Address, Identity};
    use crate::signed_transaction::SignedTransaction;

    /// The network id used by test fixtures.
    pub(crate) const TEST_NETWORK: [u8; 32] = [0u8; 32];

    /// The address of the test identity seeded with `byte`.
    ///
    /// Derived, never assumed: an address is a hash of the key, so it is not the
    /// seed byte. Writing `Address::from_bytes([byte; 32])` as the sender is the
    /// mistake this function exists to prevent — it produces a transaction whose
    /// signature belongs to a different account.
    pub(crate) fn address_of(byte: u8) -> Address {
        Identity::from_secret_bytes([byte; 32]).address()
    }

    /// A transfer from `sender` to `recipient`, signed by `sender`'s key.
    pub(crate) fn signed_transfer(
        sender: u8,
        recipient: u8,
        amount: u128,
        nonce: u64,
    ) -> SignedTransaction {
        signed_transfer_on(TEST_NETWORK, sender, recipient, amount, nonce)
    }

    /// A genesis allocation: a body entry whose recipient and amount are read
    /// and whose sender is not.
    ///
    /// A genesis has no earlier state to debit, so its body is not a transfer and
    /// the transfer rule (sender != recipient) does not apply to it. It is still
    /// a signed statement over the allocation itself, and
    /// [`crate::signed_transaction::SignedTransaction::verify_allocation`] is what
    /// checks it.
    pub(crate) fn allocation(recipient: u8, amount: u128) -> SignedTransaction {
        let identity = Identity::from_secret_bytes([recipient; 32]);

        SignedTransaction::sign_allocation(&identity, TEST_NETWORK, identity.address(), amount, 1)
            .expect("test allocation must sign")
    }

    /// A transfer signed for a specific network.
    pub(crate) fn signed_transfer_on(
        network_id: [u8; 32],
        sender: u8,
        recipient: u8,
        amount: u128,
        nonce: u64,
    ) -> SignedTransaction {
        let identity = Identity::from_secret_bytes([sender; 32]);

        SignedTransaction::sign(
            &identity,
            network_id,
            crate::Transaction {
                sender: identity.address(),
                recipient: Identity::from_secret_bytes([recipient; 32]).address(),
                amount,
                fee: crate::MINIMUM_FEE,
                nonce,
            },
        )
        .expect("test transaction must sign")
    }
}
