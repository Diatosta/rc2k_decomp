//! The folders of a path made, segment by segment: a drive path first changes to the drive's root,
//! a UNC path skips the server and share; then each `\`-separated segment is entered
//! (`files::set_current_directory`) and, where that fails, made (`files::make_directory`). A failed
//! change or make ends it. A path without its closing `\` has its last folder made at its NUL.
//! Refuses a scan of 0x400 bytes from the path's start and a UNC path without its share's `\`.

use crate::errors::BadInput;
use crate::files::directories::{make_directory, set_current_directory};
use crate::files::{ansi_text, host_path};
use crate::install::install_error::InstallError;

const LIMIT: usize = 0x400;

/// A path that does not end in `\\`: the walk looks for the next one past its end.
const PAST_END: BadInput =
    BadInput("a path that does not end in \\ (the original reads past its end)");

/// The folders of `path` gone into, made where missing; the folder that could not be, if there
/// is one.
pub fn make_folders(path: &str) -> Result<(), InstallError> {
    use crate::install::folders::{Folders, Native};
    <Native as Folders>::make(path)
}

/// `folder` (the text up to where it is cut) gone into.
fn enter(folder: &[u8]) -> Result<(), InstallError> {
    set_current_directory(&host_path(folder))
        .map_err(|reason| InstallError::folder(&ansi_text(folder), reason))
}

/// `folder` gone into, made first where it is not there.
fn enter_or_make(folder: &[u8]) -> Result<(), InstallError> {
    if set_current_directory(&host_path(folder)).is_ok() {
        return Ok(());
    }
    make_directory(&host_path(folder))
        .map_err(|reason| InstallError::folder(&ansi_text(folder), reason))?;
    enter(folder)
}

/// The Windows walk (`install::folders`' rules) over the path's text; `at` the byte the walk is
/// on.
#[cfg_attr(not(windows), allow(dead_code))] // reason: the Windows rules' and the tests'
pub fn walk(path: &[u8]) -> Result<(), InstallError> {
    // The text ends at its NUL: every byte past it reads as 0.
    let byte = |n: usize| path.get(n).copied().unwrap_or(0);
    // The path cut before byte `n`, as the folder calls take it.
    let cut_at = |n: usize| &path[..n.min(path.len())];
    let mut at = 0usize;
    if byte(1) == b':' {
        at += 2;
        enter(cut_at(at + 1))?;
    } else if byte(0) == b'\\' && byte(1) == b'\\' {
        at += 1;
        for _ in 0..2 {
            loop {
                at += 1;
                match byte(at) {
                    b'\\' => break,
                    0 => return Err(PAST_END.into()),
                    _ => {}
                }
            }
        }
        enter(cut_at(at))?;
    }
    // Bounded: 0x400 bytes from the path's start.
    while byte(at + 1) != 0 {
        loop {
            at += 1;
            if at > LIMIT {
                return Err(BadInput("a path with no end in 0x400 bytes").into());
            }
            match byte(at) {
                b'\\' => break,
                // The path's end without its closing `\`: the last folder is gone into or made
                // at the end, without reading past the path's own buffer.
                0 => return enter_or_make(path),
                _ => {}
            }
        }
        // Each call with the path cut before the `\\`.
        enter_or_make(cut_at(at))?;
    }
    Ok(())
}
