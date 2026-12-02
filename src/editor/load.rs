//! A stage's edit list applied as the stage loads (`race::course_data::load_level`): the file
//! `srclvls\levelNN\cdat00c.edit.toml` beside the course file, found through the mods like any
//! file of the game's. A stage with no such file loads as the game has it. The stage editor
//! asks for the course as the file holds it (`hold_raw`), with the edits left for it to show,
//! and keeps the bytes it was given (`take_raw`).

use crate::errors::{Recover, Refused};
use rc2k_core::stage_edit::edits::{EditList, MOST_BYTES};
#[cfg(debug_ui)]
use std::sync::Mutex;
#[cfg(debug_ui)]
use std::sync::atomic::{AtomicBool, Ordering};

/// The suffix of the edit list's name after the course file's.
const SUFFIX: &[u8] = b".edit.toml";

/// What the player is told when a stage's edit list cannot be applied.
const NOT_APPLIED: Recover =
    Recover("The edit list of the stage does not fit its course file (see rc2k.log).");

/// The editor is open: courses load as their files hold them.
#[cfg(debug_ui)]
static RAW: AtomicBool = AtomicBool::new(false);

/// The course file last loaded while `RAW` was on.
#[cfg(debug_ui)]
static LOADED: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// The courses load as their files hold them (the editor is open), or as the game plays them.
#[cfg(debug_ui)]
pub fn hold_raw(on: bool) {
    RAW.store(on, Ordering::Relaxed);
    if !on {
        *LOADED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

/// The course file last loaded as it is (once).
#[cfg(debug_ui)]
pub fn take_raw() -> Option<Vec<u8>> {
    LOADED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// The path of the edit list of the course at `course_path` (the game's own style of path).
pub fn list_path(course_path: &[u8]) -> Vec<u8> {
    [course_path, SUFFIX].concat()
}

/// Reads the edit list at `path`: `None` where there is no file.
pub fn read_list(path: &[u8]) -> Result<Option<EditList>, Refused> {
    if !crate::files::file_exists::file_exists(path)? {
        return Ok(None);
    }
    let mut bytes = vec![0u8; MOST_BYTES];
    let read = crate::files::read_file::read_file_into(path, &mut bytes, 0)?;
    let (true, Some(count)) = (read.ok, read.bytes_read) else {
        return Err(refuse(path, "it cannot be read"));
    };
    if count as usize >= MOST_BYTES {
        return Err(refuse(path, "it is too large"));
    }
    let text = std::str::from_utf8(&bytes[..count as usize])
        .map_err(|_| refuse(path, "it is not UTF-8 text"))?;
    EditList::parse(text)
        .map(Some)
        .map_err(|e| refuse(path, &e.0))
}

fn refuse(path: &[u8], why: &str) -> Refused {
    crate::program_log::log(&format!(
        "editor: the edit list {}: {why}",
        String::from_utf8_lossy(path)
    ));
    NOT_APPLIED.into()
}

/// The course file in `file[..length]` with its stage's edit list applied, if it has one: the
/// file is changed in place and its new length given. Refused (the stage does not load): a list
/// that cannot be read or does not fit the course, or the edited file not fitting `file`.
pub fn apply(course_path: &[u8], file: &mut [u8], length: usize) -> Result<usize, Refused> {
    #[cfg(debug_ui)]
    if RAW.load(Ordering::Relaxed) {
        *LOADED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(file[..length].to_vec());
        return Ok(length);
    }
    let path = list_path(course_path);
    let Some(list) = read_list(&path)? else {
        return Ok(length);
    };
    let edited = list
        .apply_to_file(&file[..length])
        .map_err(|e| refuse(&path, &e.0))?;
    if edited.len() > file.len() {
        return Err(refuse(
            &path,
            "the edited course is larger than the course's room",
        ));
    }
    crate::program_log::log(&format!(
        "editor: stage {}: {} face(s) taken away by {}",
        list.stage,
        list.removed.len(),
        String::from_utf8_lossy(&path)
    ));
    file.fill(0);
    file[..edited.len()].copy_from_slice(&edited);
    Ok(edited.len())
}
