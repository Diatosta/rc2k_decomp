//! The game's folder primitives: `set_current_directory` and `make_directory` give back the
//! system's error when they fail; `remove_directory` (the uninstaller's) and `delete_file` whether
//! they worked.

// `std::fs` / `std::env` stand in for the Win32 calls (`SetCurrentDirectoryA`,
// `CreateDirectoryA`, `RemoveDirectoryA`, `DeleteFileA`): the same cases fail (a folder
// already there, one not empty, a read-only file), the answer 1 or 0 as the BOOL was.

/// `SetCurrentDirectoryA`: why it did not work, if it did not.
pub fn set_current_directory(path: &[u8]) -> std::io::Result<()> {
    std::env::set_current_dir(crate::files::host_path(path))
}

/// `CreateDirectoryA`: why it did not work, if it did not.
pub fn make_directory(path: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir(crate::files::host_path(path))
}

pub fn remove_directory(path: &[u8]) -> bool {
    std::fs::remove_dir(crate::files::host_path(path)).is_ok()
}

pub fn delete_file(path: &[u8]) -> bool {
    std::fs::remove_file(crate::files::host_path(path)).is_ok()
}
