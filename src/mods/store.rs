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

/// Whether `relative` is a name a store file may have: no other name is ever saved there.
pub fn may_hold(relative: &str) -> bool {
    check_relative(relative).is_ok()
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

/// Every store file of the mod `mod_id` that a build would read (its name is one the store
/// allows), by its path from the mod's root with `/`, with its length, sorted by path: none when
/// the player saved nothing. Refused: a store folder that cannot be listed, a store file larger
/// than the store holds (a build would be refused reading it).
pub fn saved_files(mod_id: &str) -> Result<Vec<(String, u64)>, String> {
    saved_files_in(&super::var_files::documents_of(mod_id)?)
}

/// `saved_files` of the store folder `root` (none when it is not there).
fn saved_files_in(root: &std::path::Path) -> Result<Vec<(String, u64)>, String> {
    let mut found = Vec::new();
    list_under(root, root, 0, &mut found)?;
    found.sort();
    Ok(found)
}

/// The deepest a store file lies (`check_relative`'s parts, less the file's own).
const MOST_DEPTH: usize = 5;

fn list_under(
    root: &std::path::Path,
    dir: &std::path::Path,
    depth: usize,
    out: &mut Vec<(String, u64)>,
) -> Result<(), String> {
    let listing = match std::fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    for entry in listing {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.is_dir() {
            if depth < MOST_DEPTH {
                list_under(root, &path, depth + 1, out)?;
            }
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let parts: Vec<String> = relative
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let relative = parts.join("/");
        // A name the store does not allow (the `.bak` of a save among them) is never read.
        if !meta.is_file() || check_relative(&relative).is_err() {
            continue;
        }
        if meta.len() > MOST_BYTES {
            return Err(format!(
                "{} is {} bytes, more than the {MOST_BYTES} the store holds",
                path.display(),
                meta.len()
            ));
        }
        out.push((relative, meta.len()));
    }
    Ok(())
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

    /// The files a build would read are listed, sorted, with their lengths; a save's `.bak` and a
    /// name the store does not allow are not; a missing store has none; a file too large refuses.
    #[test]
    fn the_saved_files_are_those_a_build_reads() {
        let dir = crate::test_support::scratch_dir("rc2k_store", "saved_files");
        assert_eq!(saved_files_in(&dir.join("none")), Ok(Vec::new()));
        let put = |relative: &str, len: usize| {
            let path = dir.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![b'x'; len]).unwrap();
        };
        put("programs/joins/wales_fwd.toml", 7);
        put("programs/joins/wales_fwd.toml.bak", 5);
        put("programs/lines/a.toml", 3);
        put("Odd Name.toml", 2);
        assert_eq!(
            saved_files_in(&dir),
            Ok(vec![
                ("programs/joins/wales_fwd.toml".to_owned(), 7),
                ("programs/lines/a.toml".to_owned(), 3),
            ])
        );
        put("big.toml", MOST_BYTES as usize + 1);
        assert!(saved_files_in(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
