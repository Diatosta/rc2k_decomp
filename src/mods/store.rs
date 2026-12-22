//! The player's store of a mod's documents (`var/mods/<mod id>/documents/<file>`): where the editor saves
//! the documents of a mod that is an archive (a mod in a folder is saved into its folder, which is
//! its author's), and what a build of that mod reads first, before the mod's own file of the same
//! name. A mod only names a file of its own data area, never a path: the game puts it in the store
//! under the mod's id, after checking the name and the size, and a store file is written whole or not
//! at all.

use std::path::PathBuf;

/// The largest file the store holds.
pub const MOST_BYTES: u64 = 1 << 20;

/// The file names a store file may have: the mod's data area's plain relative paths of text.
fn check_relative(relative: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c);
    let parts: Vec<&str> = relative.split('/').collect();
    if relative.is_empty()
        || relative.len() > 128
        || parts.len() > 6
        || parts
            .iter()
            .any(|p| p.is_empty() || p.starts_with('.') || !p.chars().all(plain))
        || ![".toml", ".txt", ".json"]
            .iter()
            .any(|e| relative.ends_with(e))
    {
        return Err(format!(
            "`{relative}` is not a plain name of a mod's text file"
        ));
    }
    Ok(())
}

/// The store file of the mod `mod_id` named `relative` (`/` between its parts).
pub fn path(mod_id: &str, relative: &str) -> Result<PathBuf, String> {
    check_relative(relative)?;
    let mut path = super::var_files::documents_of(mod_id)?;
    path.extend(relative.split('/'));
    Ok(path)
}

/// The store file's bytes, or `None` when there is none. Refused: a name that is not allowed, a file
/// that cannot be read or is larger than the store holds.
pub fn read(mod_id: &str, relative: &str) -> Result<Option<Vec<u8>>, String> {
    let path = path(mod_id, relative)?;
    match std::fs::metadata(&path) {
        Ok(meta) if meta.len() > MOST_BYTES => Err(format!(
            "{} is {} bytes, more than the {MOST_BYTES} the store holds",
            path.display(),
            meta.len()
        )),
        Ok(_) => std::fs::read(&path)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Takes the store file away; whether there was one.
#[cfg(debug_ui)]
pub fn remove(mod_id: &str, relative: &str) -> Result<bool, String> {
    let path = path(mod_id, relative)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// `bytes` written as the store file (the old one kept as `.bak`): to a file beside it first, then
/// moved into place. Refused: a name that is not allowed, more bytes than the store holds.
#[cfg(debug_ui)]
pub fn write(mod_id: &str, relative: &str, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() as u64 > MOST_BYTES {
        return Err(format!(
            "{relative} is {} bytes, more than the {MOST_BYTES} the store holds",
            bytes.len()
        ));
    }
    let path = path(mod_id, relative)?;
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let beside = |suffix: &str| {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        path.with_file_name(name)
    };
    std::fs::create_dir_all(path.parent().ok_or("the store file has no folder")?).map_err(fail)?;
    if path.exists() {
        std::fs::copy(&path, beside(".bak")).map_err(fail)?;
    }
    crate::files::write_file::write_whole_atomic(&path, bytes).map_err(fail)
}

/// Whether the store is passed over: while a network game's course is built, every machine reads
/// the mod's own files only, which the session's fingerprints cover and the host sends; what the
/// player saved over an archive is neither, so it would make each machine's course its own.
static SESSION_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The store is passed over (`true`) or read again (`false`).
pub fn set_session_only(on: bool) {
    SESSION_ONLY.store(on, std::sync::atomic::Ordering::Release);
}

/// Whether the store is passed over now.
pub fn session_only() -> bool {
    SESSION_ONLY.load(std::sync::atomic::Ordering::Acquire)
}

/// A read of the mod's file `relative` while the store is passed over: written to the log when
/// the player has a saved file of that name, which the build leaves out.
pub fn note_passed_over(mod_id: &str, relative: &str) {
    if path(mod_id, relative).is_ok_and(|p| p.is_file()) {
        crate::program_log::log(&format!(
            "mods: {mod_id}: the saved {relative} is not read in a network game (the mod's own is)"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_of_text_files_are_store_files() {
        for good in ["programs/joins/wales_fwd.toml", "a.txt", "x/y-1.json"] {
            assert!(check_relative(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "../a.toml",
            "a/../b.toml",
            "/a.toml",
            "a//b.toml",
            ".hidden.toml",
            "A.toml",
            "a.wasm",
            "a b.toml",
            "a\\b.toml",
            "a/b/c/d/e/f/g.toml",
        ] {
            assert!(check_relative(bad).is_err(), "{bad}");
        }
        assert!(path("../x", "a.toml").is_err());
    }
}
