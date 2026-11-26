//! What the tests share to put the game's state back, by store name and field path rather
//! than by address: `state` (a snapshot of every store).

pub(crate) mod own;
pub(crate) mod paths;
pub(crate) mod plain_paths;
pub(crate) mod race_places;
pub(crate) mod race_vectors;
mod registry;
pub(crate) mod state;
pub(crate) mod vectors;

/// The lock of the tests that write the process-wide statics (see the foundation's).
pub use rc2k_base::test_support::{frozen, test_lock};

/// FNV-1a over `bytes`, 64 bits: the plain hasher the tests' expected values use.
pub use rc2k_core::checksum::fnv1a as hash;
