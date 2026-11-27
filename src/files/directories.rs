//! The game's folder primitives: `set_current_directory` and `make_directory` give back the
//! system's error when they fail; `remove_directory` (the uninstaller's) and `delete_file` whether
//! they worked.

// `std::fs` / `std::env` stand in for the Win32 calls (`SetCurrentDirectoryA`,
// `CreateDirectoryA`, `RemoveDirectoryA`, `DeleteFileA`): the same cases fail (a folder
// already there, one not empty, a read-only file), the answer 1 or 0 as the BOOL was.

/// `SetCurrentDirectoryA`: why it did not work, if it did not.
pub fn set_current_directory(path: &std::path::Path) -> std::io::Result<()> {
    std::env::set_current_dir(path)
}

/// `CreateDirectoryA`: why it did not work, if it did not.
pub fn make_directory(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir(path)
}

pub fn remove_directory(path: &std::path::Path) -> bool {
    std::fs::remove_dir(path).is_ok()
}

pub fn delete_file(path: &std::path::Path) -> bool {
    std::fs::remove_file(path).is_ok()
}
