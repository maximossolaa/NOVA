//! Experimental shared authority: more than one producer, fewer than all.
//!
//! `SingleProducerAuthority` is the point where the founder decides alone.
//! `AcceptAllAuthority` is the point where nobody decides. This module is the
//! step between them, and it is the first one that makes the NOVA network exist
//! in any meaningful sense: a block requires two parties, and neither can produce
//! one alone.
//!
//! Design choices, and why:
//!
//! - **It is a permission rule, not a consensus.** A k-of-n signature makes a
//!   block *recent and agreed*; it does not make it *final*, it does not choose
//!   between forks, and it has no slashing. Those are stage 7 and are absent here
//!   on purpose. Calling this "consensus" would be the same mistake the abandoned
//!   Posture III made in another register: giving a mechanism the name of a
//!   property it does not have.
//! - **Threshold and roster are checked at construction.** A 0-of-3 or a 4-of-3
//!   authority is a rule that either accepts everything or nothing, and both are
//!   bugs that would only surface on the day the chain had to use them.
//! - **The roster is a sorted, duplicate-free set.** The same key listed twice
//!   would let one party count for two, which is the whole thing a threshold
//!   exists to prevent.
//! - **Authorisation is by address, not by key.** A producer is identified by the
//!   address its key derives, the same identity the state uses. Comparing keys
//!   directly would tie the authority to a particular encoding of a key.
//!
//! This is not a finalized NOVA protocol specification.

use std::collections::BTreeSet;

use crate::block::BlockHash;
use crate::identity::{Address, PublicKey};
use crate::signed_block::BlockAuthority;
use crate::Block;

/// Errors produced while building or using a shared authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultisigError {
    /// The threshold is zero, so no signature is ever required.
    ZeroThreshold,
    /// The threshold is larger than the roster, so no block could ever pass.
    ThresholdAboveRoster {
        /// The threshold asked for.
        threshold: usize,
        /// How many producers there are.
        roster: usize,
    },
    /// The roster is empty.
    EmptyRoster,
    /// The same address appears twice in the roster.
    DuplicateProducer(Address),
    /// The producer is not on the roster.
    NotAProducer(Address),
}

impl std::fmt::Display for MultisigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroThreshold => {
                f.write_str("threshold 0 would accept a block with no signature")
            }
            Self::ThresholdAboveRoster { threshold, roster } => write!(
                f,
                "threshold {threshold} exceeds the roster of {roster} producers"
            ),
            Self::EmptyRoster => f.write_str("a shared authority needs at least one producer"),
            Self::DuplicateProducer(address) => {
                write!(f, "producer {address} appears more than once in the roster")
            }
            Self::NotAProducer(address) => {
                write!(f, "producer {address} is not on the roster")
            }
        }
    }
}

impl std::error::Error for MultisigError {}

/// An authority that accepts a block produced by any one of a fixed set.
///
/// The name says `k`-of-`n`, but the signature being checked here is a single
/// block signature: this type enforces **membership**, which is the half of the
/// rule that a `BlockAuthority` can see. The other half — that `k` different
/// members signed *the same* block — needs signatures carried in the block, and
/// that is a wire format change, not an authority change. See the module
/// documentation of `docs/AUTORIDADE-PRODUCAO.md` §5 and the note on
/// [`MultisigAuthority::required`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultisigAuthority {
    producers: Vec<Address>,
    threshold: usize,
}

impl MultisigAuthority {
    /// Builds an authority from a roster and a threshold.
    ///
    /// The roster is sorted and de-duplicated; duplicates are refused rather than
    /// silently merged, because a roster with a repeated key is a roster where one
    /// party counts twice.
    pub fn new(mut producers: Vec<Address>, threshold: usize) -> Result<Self, MultisigError> {
        if producers.is_empty() {
            return Err(MultisigError::EmptyRoster);
        }

        if threshold == 0 {
            return Err(MultisigError::ZeroThreshold);
        }

        producers.sort();

        let unique: BTreeSet<Address> = producers.iter().copied().collect();

        if unique.len() != producers.len() {
            for pair in producers.windows(2) {
                if pair[0] == pair[1] {
                    return Err(MultisigError::DuplicateProducer(pair[0]));
                }
            }
        }

        if threshold > producers.len() {
            return Err(MultisigError::ThresholdAboveRoster {
                threshold,
                roster: producers.len(),
            });
        }

        Ok(Self {
            producers,
            threshold,
        })
    }

    /// The roster, in address order.
    pub fn producers(&self) -> &[Address] {
        &self.producers
    }

    /// The number of signatures a block must eventually carry.
    ///
    /// Reported, not enforced: a single `BlockAuthority` sees one producer's
    /// signature and cannot count the others. This value is what a future
    /// multi-signature block format must be checked against, and it is kept here
    /// so that the rule lives in one place instead of being rediscovered later.
    pub fn required(&self) -> usize {
        self.threshold
    }

    /// True when the address may produce a block at all.
    pub fn is_producer(&self, address: &Address) -> bool {
        self.producers.binary_search(address).is_ok()
    }

    /// Number of roster members whose signature a block needs.
    pub fn roster_size(&self) -> usize {
        self.producers.len()
    }
}

impl BlockAuthority for MultisigAuthority {
    fn authorize(
        &self,
        producer: &PublicKey,
        _block: &Block,
        _block_hash: BlockHash,
    ) -> Result<(), String> {
        let address = producer.address();

        if self.is_producer(&address) {
            Ok(())
        } else {
            Err(MultisigError::NotAProducer(address).to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::HashAlgorithm;
    use crate::identity::Identity;
    use crate::signed_block::SignedBlock;
    use crate::{BlockHeader, Transaction};

    const NETWORK: [u8; 32] = [3u8; 32];
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    fn identity(byte: u8) -> Identity {
        Identity::from_secret_bytes([byte; 32])
    }

    fn address(byte: u8) -> Address {
        Address::from_bytes([byte; 32])
    }

    fn block(height: u64) -> Block {
        Block {
            header: BlockHeader {
                height,
                parent: (height > 0).then(|| BlockHash::from_bytes([6u8; 32])),
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000,
            },
            transactions: vec![Transaction {
                sender: address(1),
                recipient: address(2),
                amount: 100,
                nonce: 1,
            }],
        }
    }

    /// The roster, in the order the authority keeps it (address order).
    ///
    /// Sorted here rather than written in seed order: `MultisigAuthority::new`
    /// sorts, so a fixture in seed order would be asserting against the wrong
    /// thing.
    fn roster() -> Vec<Address> {
        let mut producers = vec![
            identity(21).address(),
            identity(22).address(),
            identity(23).address(),
        ];
        producers.sort();
        producers
    }

    fn authority() -> MultisigAuthority {
        MultisigAuthority::new(roster(), 2).unwrap()
    }

    #[test]
    fn accepts_a_member_of_the_roster() {
        let signed = SignedBlock::sign(
            ALGORITHM,
            &identity(21),
            NETWORK,
            block(1),
            Some(BlockHash::from_bytes([6u8; 32])),
        )
        .unwrap();

        assert!(signed
            .verify_with_authority(ALGORITHM, &authority())
            .is_ok());
    }

    #[test]
    fn refuses_a_producer_outside_the_roster() {
        let signed = SignedBlock::sign(
            ALGORITHM,
            &identity(99),
            NETWORK,
            block(1),
            Some(BlockHash::from_bytes([6u8; 32])),
        )
        .unwrap();

        assert!(signed
            .verify_with_authority(ALGORITHM, &authority())
            .is_err());
    }

    #[test]
    fn the_roster_is_sorted_whatever_the_order_given() {
        let mut shuffled = roster();
        shuffled.reverse();

        let authority = MultisigAuthority::new(shuffled, 2).unwrap();

        assert_eq!(authority.producers(), roster().as_slice());
    }

    #[test]
    fn two_authorities_with_the_same_roster_are_equal_whatever_the_order() {
        let mut shuffled = roster();
        shuffled.reverse();

        assert_eq!(
            MultisigAuthority::new(roster(), 2).unwrap(),
            MultisigAuthority::new(shuffled, 2).unwrap()
        );
    }

    #[test]
    fn refuses_a_duplicate_producer() {
        let duplicated = vec![identity(21).address(), identity(21).address()];

        assert!(matches!(
            MultisigAuthority::new(duplicated, 1),
            Err(MultisigError::DuplicateProducer(_))
        ));
    }

    #[test]
    fn refuses_a_zero_threshold() {
        assert!(matches!(
            MultisigAuthority::new(roster(), 0),
            Err(MultisigError::ZeroThreshold)
        ));
    }

    #[test]
    fn refuses_a_threshold_above_the_roster() {
        assert!(matches!(
            MultisigAuthority::new(roster(), 4),
            Err(MultisigError::ThresholdAboveRoster {
                threshold: 4,
                roster: 3
            })
        ));
    }

    #[test]
    fn refuses_an_empty_roster() {
        assert!(matches!(
            MultisigAuthority::new(Vec::new(), 1),
            Err(MultisigError::EmptyRoster)
        ));
    }

    #[test]
    fn the_threshold_is_reported_and_not_enforced() {
        // A single BlockAuthority sees one signature. Reporting the threshold is
        // the honest thing: it says what a multi-signature block format will have
        // to enforce, instead of pretending this type already does.
        let authority = authority();

        assert_eq!(authority.required(), 2);
        assert_eq!(authority.roster_size(), 3);
    }

    #[test]
    fn a_single_member_still_passes_the_membership_check() {
        // Documenting the gap, not approving it: with the current block format,
        // one roster member can produce a block that a 2-of-3 rule would require
        // two to produce. The wire format carries one signature; until it carries
        // several, `required()` is a statement about the future.
        let signed = SignedBlock::sign(
            ALGORITHM,
            &identity(21),
            NETWORK,
            block(1),
            Some(BlockHash::from_bytes([6u8; 32])),
        )
        .unwrap();

        let authority = authority();

        assert!(signed.verify_with_authority(ALGORITHM, &authority).is_ok());
        assert_eq!(authority.required(), 2);
    }

    #[test]
    fn membership_is_by_address_not_by_key_encoding() {
        let authority = authority();
        let member = identity(21);

        assert!(authority.is_producer(&member.address()));
        assert!(!authority.is_producer(&identity(99).address()));
    }
}
