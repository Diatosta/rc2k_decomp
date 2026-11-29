//! The reference vectors (`rc2k_base::test_support::vectors`), with the race block's places
//! given by the game's registry of stores (`race_places`).

pub use rc2k_base::test_support::vectors::*;

/// Blocks over the race block's places and buffers of the test's own.
pub mod block_vectors {
    pub use rc2k_base::test_support::vectors::block_vectors::{
        Block, In, LAID_ROOM, Operand, Out, RaceBlockPlaces, at,
    };

    /// The race block of the game's stores, by offset.
    struct StoreRaceBlock;

    impl RaceBlockPlaces for StoreRaceBlock {
        fn read(&self, off: usize, len: usize) -> Vec<u8> {
            crate::test_support::race_places::read(off, len)
        }

        fn write(&self, off: usize, bytes: &[u8]) {
            crate::test_support::race_places::write(off, bytes);
        }
    }

    /// Replays the vectors `name` over `blocks` (see the foundation's `sparse`).
    pub fn sparse(name: &str, blocks: &[Block], cases: u32, seed: u64) {
        rc2k_base::test_support::vectors::block_vectors::sparse(
            &StoreRaceBlock,
            name,
            blocks,
            cases,
            seed,
        );
    }

    /// `sparse` at the control words `words` only.
    pub fn sparse_at(name: &str, blocks: &[Block], cases: u32, seed: u64, words: &[u16]) {
        rc2k_base::test_support::vectors::block_vectors::sparse_at(
            &StoreRaceBlock,
            name,
            blocks,
            cases,
            seed,
            words,
        );
    }
}
