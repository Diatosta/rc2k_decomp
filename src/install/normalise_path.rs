//! A directory's path in the installer's one form: the case as typed, `\` for every `/`, and a `\` at
//! the end. An empty path stands for the current directory. Otherwise it must start with `\\` or
//! `//`, or with a drive letter and `:` (after which a `\` is put if there is none); anything
//! else is not written. Refuses a path of 0xF8 bytes or more, and a current directory that does
//! not fit 0xFF bytes.

use crate::errors::BadInput;
use crate::install::folders::{Folders, Native};

/// The current directory, or None if it cannot be had.
pub(super) fn current_directory() -> Result<Option<String>, BadInput> {
    // The game's place for it is 0x100 bytes, 0xFF asked for.
    match crate::platform::os::current_folder() {
        None => Ok(None),
        Some(folder) if folder.len() >= 0xFF => {
            Err(BadInput("a current directory longer than the place for it"))
        }
        Some(folder) => Ok(Some(crate::files::ansi_text(&folder))),
    }
}

/// The path as it is written, in the system's one form of a folder; None if it is not one that
/// is taken. `current` is the current directory, asked for only if the path is empty.
pub(super) fn normalised(
    path: &str,
    current: &mut dyn FnMut() -> Result<Option<String>, BadInput>,
) -> Result<Option<String>, BadInput> {
    <Native as Folders>::normalised(path, current)
}
