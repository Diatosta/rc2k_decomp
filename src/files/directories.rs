//! The game's folder primitives: `set_current_directory` and `make_directory` give back the
//! system's error when they fail; `remove_directory` (the uninstaller's) and `delete_file` whether
//! they worked.

// Plain `std::fs` / `std::env` calls: a folder already there, one not empty and a read-only file
// fail, as the game expects.

/// The current folder set: why it did not work, if it did not.
pub fn set_current_directory(path: &std::path::Path) -> std::io::Result<()> {
    std::env::set_current_dir(path)
}

/// A folder made: why it did not work, if it did not.
pub fn make_directory(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(path)
}

/// Whether the empty folder was removed.
pub fn remove_directory(path: &std::path::Path) -> bool {
    std::fs::remove_dir(path).is_ok()
}

/// Whether the file was deleted.
pub fn delete_file(path: &std::path::Path) -> bool {
    std::fs::remove_file(path).is_ok()
}
