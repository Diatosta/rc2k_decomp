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

/// A scratch folder's path for a test: not created, never shared with another test of this
/// process (a counter) or of another process running at the same time (the process id), and
/// empty if it exists from an earlier run.
pub(crate) fn scratch_dir(prefix: &str, name: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "{prefix}_{name}_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
