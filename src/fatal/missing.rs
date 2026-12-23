//! A trouble that is a missing file of the game, in the player's words.

use crate::errors::Recover;
use crate::files::search;
use rc2k_core::fatal::missing_file::missing_file;
use rc2k_core::strings::own::id;

/// What the player is told when the error `code` is about a file that is not there: which one,
/// and what to do. `None` for any other error.
pub(super) fn told(code: u32) -> Option<String> {
    let last_file = crate::files::state::last_file_path();
    let path = missing_file(code, last_file.as_deref(), is_there)?;
    // The language's own files may be what is missing: the texts are then not loaded yet, and
    // are chosen here from what there is (English without any).
    crate::error_dialog::choose_language();
    Some(text(path))
}

/// What the game goes back to the main menu with when a file it has just asked for could not be
/// read: the missing file and what to do when it is not there, else `unread`.
pub fn or_missing(unread: Recover) -> Recover {
    match crate::files::state::last_file_path() {
        Some(path) if !path.is_empty() => or_missing_file(&path, unread),
        _ => unread,
    }
}

/// `or_missing` for the file `path` (resolved), whichever was asked for last.
pub fn or_missing_file(path: &[u8], unread: Recover) -> Recover {
    if is_there(path) {
        return unread;
    }
    // Kept for the rest of the run, as every such reason is; a player meets few of them.
    Recover(Box::leak(text(path).into_boxed_str()))
}

/// The player's text for the missing file `path` (resolved); the log has it too.
fn text(path: &[u8]) -> String {
    let shown = crate::files::shown_path(path);
    crate::program_log::log(&format!("files: a file of the game is missing: {shown}"));
    crate::notices::text_with(id::MISSING_FILE, &shown)
}

/// Whether a file answers to `path` (resolved; it may have wildcards).
fn is_there(path: &[u8]) -> bool {
    let found = crate::mods::read_archived_is(path) || search::first(path, search::DIRECTORY);
    search::close();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_LANGUAGE: u32 = 0x80E3_8381;

    #[test]
    fn a_missing_file_is_named_and_one_that_is_there_is_not() {
        let _lock = crate::test_support::test_lock();
        let kept = crate::files::state::last_file_path();
        let dir = std::env::temp_dir().join(format!("rc2k_missing_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut pattern = crate::files::ansi_bytes(&dir.to_string_lossy());
        pattern.extend(b"\\*.loc");
        crate::files::state::set_last_file_path(Some(&pattern));
        let text = told(NO_LANGUAGE).expect("no file answers to the pattern");
        assert!(text.contains("*.loc") && !text.contains("{}"), "{text}");
        let unread = Recover("could not be read");
        assert_eq!(or_missing(unread).0, text);
        std::fs::write(dir.join("ENGLISH.LOC"), b"x").unwrap();
        assert_eq!(told(NO_LANGUAGE), None);
        assert_eq!(or_missing(unread), unread);
        crate::files::state::set_last_file_path(kept.as_deref());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
