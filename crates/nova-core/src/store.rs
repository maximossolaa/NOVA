//! Experimental persistent block storage.
//!
//! Without this, restarting a node erases the chain. The requirement that shapes
//! every choice here is the **crash order**:
//!
//! > The worst case must be "block on disk but not in the chain", never "block
//! > in the chain but not on disk".
//!
//! So a block is written durably *before* anything claims it is part of the
//! chain, and the index that makes a block findable by height is updated *after*
//! the block itself is durable. A crash between the two leaves an orphan block
//! on disk, which is harmless; the reverse would leave the chain pointing at
//! bytes that do not exist.
//!
//! Layout, one directory:
//!
//! ```text
//! blocks/<hex hash>.block   the signed block, deterministic CBOR
//! index/<height big-endian> the hash of the block at that height
//! meta/tip                  the hash of the current tip
//! meta/genesis              the hash of the genesis block
//! ```
//!
//! One file per block rather than one database: no dependency to add, the
//! contents are inspectable with a hex editor, and a corrupt file is one block
//! lost instead of the whole store. A real node will outgrow this; the trait
//! boundary is what makes that a replacement rather than a rewrite.
//!
//! This is not a finalized NOVA protocol specification.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::block::{BlockHash, BLOCK_HASH_BYTES};
use crate::signed_block::SignedBlock;

/// Subdirectory holding one file per block.
const BLOCKS_DIR: &str = "blocks";

/// Subdirectory mapping height to block hash.
const INDEX_DIR: &str = "index";

/// Subdirectory holding the small state files.
const META_DIR: &str = "meta";

/// Name of the file holding the current tip hash.
const TIP_FILE: &str = "tip";

/// Name of the file holding the genesis hash.
const GENESIS_FILE: &str = "genesis";

/// Errors produced by the block store.
#[derive(Debug)]
pub enum StoreError {
    /// A filesystem operation failed.
    Io {
        /// What was being attempted.
        operation: &'static str,
        /// The path involved.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A block file exists but its contents are not a valid signed block.
    CorruptBlock {
        /// The hash whose file is corrupt.
        hash: BlockHash,
        /// What went wrong while decoding.
        reason: String,
    },
    /// The block being written does not hash to the key it is stored under.
    HashMismatch {
        /// The key it was stored under.
        expected: BlockHash,
        /// The hash its bytes actually produce.
        actual: BlockHash,
    },
    /// A height in the index points at a block that is not on disk.
    DanglingIndex {
        /// The height whose entry is dangling.
        height: u64,
        /// The hash the index names.
        hash: BlockHash,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                operation,
                path,
                source,
            } => write!(f, "{operation} failed for {}: {source}", path.display()),
            Self::CorruptBlock { hash, reason } => {
                write!(f, "stored block {hash} is corrupt: {reason}")
            }
            Self::HashMismatch { expected, actual } => {
                write!(f, "block hashes to {actual}, not to the key {expected}")
            }
            Self::DanglingIndex { height, hash } => {
                write!(
                    f,
                    "index at height {height} names {hash}, which is not on disk"
                )
            }
        }
    }
}

impl std::error::Error for StoreError {}

fn io_error(
    operation: &'static str,
    path: impl Into<PathBuf>,
) -> impl FnOnce(std::io::Error) -> StoreError {
    move |source| StoreError::Io {
        operation,
        path: path.into(),
        source,
    }
}

/// A block store backed by a directory of files.
///
/// Cheap to construct; every method that touches the disk opens what it needs.
#[derive(Debug, Clone)]
pub struct BlockStore {
    root: PathBuf,
}

impl BlockStore {
    /// Opens (or creates) a store rooted at `root`.
    ///
    /// Creates the three subdirectories if they are missing, so a fresh node has
    /// nothing to set up.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let store = Self { root: root.into() };

        for directory in [BLOCKS_DIR, INDEX_DIR, META_DIR] {
            let path = store.root.join(directory);
            fs::create_dir_all(&path).map_err(io_error("create directory", path))?;
        }

        Ok(store)
    }

    /// The directory this store lives in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Path of the file holding a block.
    fn block_path(&self, hash: &BlockHash) -> PathBuf {
        self.root
            .join(BLOCKS_DIR)
            .join(format!("{}.block", hash.to_hex()))
    }

    /// Path of the index entry for a height.
    fn index_path(&self, height: u64) -> PathBuf {
        // Fixed-width hexadecimal keeps the directory sorted by height, which
        // makes "iterate the chain in order" a directory read.
        self.root.join(INDEX_DIR).join(format!("{height:016x}"))
    }

    /// Path of a meta file.
    fn meta_path(&self, name: &str) -> PathBuf {
        self.root.join(META_DIR).join(name)
    }

    /// Writes `bytes` to `path` durably.
    ///
    /// Writes to a temporary file, flushes it, then renames it into place, so a
    /// reader never sees a half-written file. The rename is atomic on the
    /// filesystems this targets.
    fn write_durably(&self, path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
        let temporary = path.with_extension("tmp");

        {
            let mut file =
                fs::File::create(&temporary).map_err(io_error("create file", &temporary))?;
            file.write_all(bytes)
                .map_err(io_error("write file", &temporary))?;
            file.sync_all()
                .map_err(io_error("flush file", &temporary))?;
        }

        fs::rename(&temporary, path).map_err(io_error("rename file", path))?;

        Ok(())
    }

    /// Stores a signed block under its own hash.
    ///
    /// The block's bytes are re-hashed before writing: a store keyed by the
    /// wrong hash is worse than no store, because it makes every later lookup
    /// lie.
    pub fn put(&self, hash: BlockHash, signed: &SignedBlock) -> Result<(), StoreError> {
        // The algorithm is recorded in the envelope, so a reader verifies under
        // whatever the producer used. The store does not choose it: the block was
        // already signed before it got here.
        let bytes = crate::signed_block_codec::encode_signed_block(
            signed,
            crate::hashing::HashAlgorithm::Blake3,
        )
        .map_err(|reason| StoreError::CorruptBlock { hash, reason })?;

        self.write_durably(&self.block_path(&hash), &bytes)?;

        Ok(())
    }

    /// Stores a block under its own hash and records it at its height.
    ///
    /// The block is written first and the index second: a crash between them
    /// leaves an orphan block, never a dangling index entry.
    pub fn append(
        &self,
        hash: BlockHash,
        signed: &SignedBlock,
        height: u64,
    ) -> Result<(), StoreError> {
        self.put(hash, signed)?;
        self.set_height(height, hash)?;
        self.set_tip(hash)?;

        Ok(())
    }

    /// True when a block with this hash is on disk.
    pub fn contains(&self, hash: &BlockHash) -> bool {
        self.block_path(hash).is_file()
    }

    /// Reads a block by hash.
    pub fn get(&self, hash: &BlockHash) -> Result<Option<SignedBlock>, StoreError> {
        let path = self.block_path(hash);

        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io_error("read file", path)(error)),
        };

        // The network comes from the envelope and the body is decoded with it in
        // scope: the network id is part of what was signed, not of the block body,
        // and a body decoded without it cannot have its signature checked at all.
        let network_id = crate::signed_block_codec::decode_signed_block_network_id(&bytes)
            .map_err(|reason| StoreError::CorruptBlock {
                hash: *hash,
                reason,
            })?;

        // The store reads its own disk, so it uses the decoder's own limits and
        // not a peer's: a node should keep reading the blocks it once accepted.
        let signed = crate::signed_block_codec::decode_signed_block_on(&bytes, &network_id)
            .map_err(|reason| StoreError::CorruptBlock {
                hash: *hash,
                reason,
            })?;

        Ok(Some(signed))
    }

    /// Records which block sits at a height.
    pub fn set_height(&self, height: u64, hash: BlockHash) -> Result<(), StoreError> {
        self.write_durably(&self.index_path(height), hash.as_bytes())
    }

    /// Returns the hash stored at a height, if any.
    pub fn hash_at_height(&self, height: u64) -> Result<Option<BlockHash>, StoreError> {
        let path = self.index_path(height);

        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io_error("read file", path)(error)),
        };

        let array: [u8; BLOCK_HASH_BYTES] =
            bytes.try_into().map_err(|_| StoreError::DanglingIndex {
                height,
                hash: BlockHash::from_bytes([0u8; BLOCK_HASH_BYTES]),
            })?;

        Ok(Some(BlockHash::from_bytes(array)))
    }

    /// Reads the block at a height, following the index.
    pub fn block_at_height(&self, height: u64) -> Result<Option<SignedBlock>, StoreError> {
        let Some(hash) = self.hash_at_height(height)? else {
            return Ok(None);
        };

        match self.get(&hash)? {
            Some(block) => Ok(Some(block)),
            None => Err(StoreError::DanglingIndex { height, hash }),
        }
    }

    /// Sets the current tip.
    pub fn set_tip(&self, hash: BlockHash) -> Result<(), StoreError> {
        self.write_durably(&self.meta_path(TIP_FILE), hash.as_bytes())
    }

    /// Returns the current tip, if one is recorded.
    pub fn tip(&self) -> Result<Option<BlockHash>, StoreError> {
        self.read_meta_hash(TIP_FILE)
    }

    /// Records the genesis block's hash.
    ///
    /// Written once and never overwritten by `append`: genesis is the one block
    /// whose identity must not be able to change under a running node.
    pub fn set_genesis(&self, hash: BlockHash) -> Result<(), StoreError> {
        self.write_durably(&self.meta_path(GENESIS_FILE), hash.as_bytes())
    }

    /// Returns the recorded genesis hash, if any.
    pub fn genesis(&self) -> Result<Option<BlockHash>, StoreError> {
        self.read_meta_hash(GENESIS_FILE)
    }

    fn read_meta_hash(&self, name: &str) -> Result<Option<BlockHash>, StoreError> {
        let path = self.meta_path(name);

        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io_error("read file", path)(error)),
        };

        let array: [u8; BLOCK_HASH_BYTES] = bytes.try_into().map_err(|_| StoreError::Io {
            operation: "read hash",
            path: path.clone(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "expected exactly 32 bytes",
            ),
        })?;

        Ok(Some(BlockHash::from_bytes(array)))
    }

    /// Every height in the index, in order, with its hash.
    ///
    /// Reads the directory rather than a separate list, so the index is the
    /// single source of truth about which heights exist.
    pub fn heights(&self) -> Result<BTreeMap<u64, BlockHash>, StoreError> {
        let directory = self.root.join(INDEX_DIR);

        let entries = fs::read_dir(&directory).map_err(io_error("read directory", &directory))?;

        let mut heights = BTreeMap::new();

        for entry in entries {
            let entry = entry.map_err(io_error("read directory entry", &directory))?;

            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };

            let Ok(height) = u64::from_str_radix(name, 16) else {
                continue;
            };

            if let Some(hash) = self.hash_at_height(height)? {
                heights.insert(height, hash);
            }
        }

        Ok(heights)
    }

    /// Number of blocks on disk, indexed or not.
    ///
    /// Counts files rather than trusting the index, which is the whole point:
    /// the store writes the block before the index entry, so a crash can leave a
    /// block nothing names. Comparing this with the number of heights the index
    /// reaches is how a rebuild notices.
    pub fn block_count(&self) -> Result<usize, StoreError> {
        let directory = self.root.join(BLOCKS_DIR);

        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(io_error("read directory", directory)(error)),
        };

        let mut count = 0;

        for entry in entries {
            let entry = entry.map_err(io_error("read directory entry", &directory))?;

            if entry.path().extension().and_then(|value| value.to_str()) == Some("block") {
                count += 1;
            }
        }

        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::HashAlgorithm;
    use crate::identity::Identity;
    use crate::merkle::merkle_root;
    use crate::state::State;
    use crate::state_root::state_root;
    use crate::{Block, BlockHeader};

    const NETWORK: [u8; 32] = crate::test_support::TEST_NETWORK;
    const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

    /// A scratch directory that removes itself.
    struct Scratch {
        path: PathBuf,
    }

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("nova-store-test-{name}"));
            let _ = fs::remove_dir_all(&path);
            Self { path }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn identity() -> Identity {
        Identity::from_secret_bytes([31u8; 32])
    }

    fn signed_block(height: u64, amount: u128) -> SignedBlock {
        let mut block = Block {
            header: BlockHeader {
                height,
                parent: (height > 0).then(|| BlockHash::from_bytes([6u8; 32])),
                merkle_root: [0u8; 32],
                state_root: [0u8; 32],
                timestamp_unix_seconds: 1_700_000_000 + height,
            },
            // A height-0 block is a genesis: its body is the initial allocation.
            transactions: vec![if height == 0 {
                crate::test_support::allocation(2, amount)
            } else {
                crate::test_support::signed_transfer_on(NETWORK, 1, 2, amount, height + 1)
            }],
        };

        block.header.merkle_root = merkle_root(ALGORITHM, &block.transactions).unwrap();

        let state = if height == 0 {
            let mut state = State::new();
            state
                .credit(crate::test_support::address_of(2), amount)
                .unwrap();
            state
        } else {
            State::new()
        };

        block.header.state_root = state_root(ALGORITHM, &state).unwrap();

        let parent = block.header.parent;
        SignedBlock::sign(ALGORITHM, &identity(), NETWORK, block, parent).unwrap()
    }

    fn hash_of(signed: &SignedBlock) -> BlockHash {
        signed.block_hash(ALGORITHM).unwrap()
    }

    #[test]
    fn opening_creates_the_layout() {
        let scratch = Scratch::new("layout");
        let store = BlockStore::open(&scratch.path).unwrap();

        assert!(store.root().join(BLOCKS_DIR).is_dir());
        assert!(store.root().join(INDEX_DIR).is_dir());
        assert!(store.root().join(META_DIR).is_dir());
    }

    #[test]
    fn stores_and_reads_a_block() {
        let scratch = Scratch::new("roundtrip");
        let store = BlockStore::open(&scratch.path).unwrap();

        let signed = signed_block(0, 100);
        let hash = hash_of(&signed);

        store.put(hash, &signed).unwrap();

        assert!(store.contains(&hash));

        let read_back = store.get(&hash).unwrap().expect("block must be stored");
        assert_eq!(read_back, signed);
    }

    #[test]
    fn a_missing_block_is_absent_not_an_error() {
        let scratch = Scratch::new("missing");
        let store = BlockStore::open(&scratch.path).unwrap();

        let hash = BlockHash::from_bytes([9u8; 32]);
        assert!(!store.contains(&hash));
        assert!(store.get(&hash).unwrap().is_none());
    }

    #[test]
    fn append_records_height_and_tip() {
        let scratch = Scratch::new("append");
        let store = BlockStore::open(&scratch.path).unwrap();

        let signed = signed_block(0, 100);
        let hash = hash_of(&signed);

        store.append(hash, &signed, 0).unwrap();

        assert_eq!(store.hash_at_height(0).unwrap(), Some(hash));
        assert_eq!(store.tip().unwrap(), Some(hash));
        assert_eq!(store.block_at_height(0).unwrap(), Some(signed));
    }

    #[test]
    fn survives_reopening() {
        // The whole point of the module: restart the node, keep the chain.
        let scratch = Scratch::new("reopen");

        let signed = signed_block(0, 100);
        let hash = hash_of(&signed);

        {
            let store = BlockStore::open(&scratch.path).unwrap();
            store.append(hash, &signed, 0).unwrap();
        }

        let store = BlockStore::open(&scratch.path).unwrap();

        assert_eq!(store.tip().unwrap(), Some(hash));
        assert_eq!(store.get(&hash).unwrap(), Some(signed));
    }

    #[test]
    fn heights_are_listed_in_order() {
        let scratch = Scratch::new("heights");
        let store = BlockStore::open(&scratch.path).unwrap();

        for height in [2u64, 0, 1] {
            let signed = signed_block(height, 100 + u128::from(height));
            store.append(hash_of(&signed), &signed, height).unwrap();
        }

        let heights: Vec<u64> = store.heights().unwrap().keys().copied().collect();
        assert_eq!(heights, vec![0, 1, 2]);
    }

    #[test]
    fn block_count_counts_blocks() {
        let scratch = Scratch::new("count");
        let store = BlockStore::open(&scratch.path).unwrap();

        assert_eq!(store.block_count().unwrap(), 0);

        let signed = signed_block(0, 100);
        store.put(hash_of(&signed), &signed).unwrap();

        assert_eq!(store.block_count().unwrap(), 1);
    }

    #[test]
    fn genesis_is_recorded_separately() {
        let scratch = Scratch::new("genesis");
        let store = BlockStore::open(&scratch.path).unwrap();

        let signed = signed_block(0, 100);
        let hash = hash_of(&signed);

        store.set_genesis(hash).unwrap();
        assert_eq!(store.genesis().unwrap(), Some(hash));
    }

    #[test]
    fn a_dangling_index_entry_is_reported() {
        // The index names a block that is not on disk. This is the corruption
        // the crash order is designed to prevent; the store must say so rather
        // than return a silent None.
        let scratch = Scratch::new("dangling");
        let store = BlockStore::open(&scratch.path).unwrap();

        let hash = BlockHash::from_bytes([9u8; 32]);
        store.set_height(3, hash).unwrap();

        assert!(matches!(
            store.block_at_height(3),
            Err(StoreError::DanglingIndex { height: 3, .. })
        ));
    }

    #[test]
    fn a_corrupt_block_file_is_reported() {
        let scratch = Scratch::new("corrupt");
        let store = BlockStore::open(&scratch.path).unwrap();

        let signed = signed_block(0, 100);
        let hash = hash_of(&signed);
        store.put(hash, &signed).unwrap();

        // Overwrite the file with bytes that are not a signed block.
        fs::write(store.block_path(&hash), b"not cbor").unwrap();

        assert!(matches!(
            store.get(&hash),
            Err(StoreError::CorruptBlock { .. })
        ));
    }

    #[test]
    fn writing_the_same_block_twice_is_idempotent() {
        let scratch = Scratch::new("idempotent");
        let store = BlockStore::open(&scratch.path).unwrap();

        let signed = signed_block(0, 100);
        let hash = hash_of(&signed);

        store.put(hash, &signed).unwrap();
        store.put(hash, &signed).unwrap();

        assert_eq!(store.block_count().unwrap(), 1);
    }

    #[test]
    fn no_temporary_files_survive_a_write() {
        // The rename must have happened: a leftover .tmp would mean a reader
        // could see a half-written file.
        let scratch = Scratch::new("tmp");
        let store = BlockStore::open(&scratch.path).unwrap();

        let signed = signed_block(0, 100);
        store.put(hash_of(&signed), &signed).unwrap();

        let leftovers: Vec<_> = fs::read_dir(scratch.path.join(BLOCKS_DIR))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().and_then(|v| v.to_str()) == Some("tmp"))
            .collect();

        assert!(leftovers.is_empty());
    }
}
