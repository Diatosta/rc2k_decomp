//! Adding a mod to the `mods` folder and removing one, for the mods page: what a player picked is
//! checked as a mod of the folder would be (`scan::assess_picked`), then copied as it is (an
//! archive keeps being one, a folder is copied whole) under the id its manifest gives, and what
//! the player removes is deleted. The rules around it are `rc2k_core::mods::install`; putting the
//! list and the files in force is `mods::rescan`.

use rc2k_core::mods::assess::{Accepted, is_clutter};
use rc2k_core::mods::id::ModId;
use rc2k_core::mods::install::{archive_name, is_archive_name};
use rc2k_core::mods::overlay::FOLDER;
use std::path::{Path, PathBuf};

/// How deep the folders of a mod being copied go (`scan` refuses deeper ones already).
const MOST_DEPTH: usize = 16;

/// The `mods` folder on the disk.
pub fn root() -> Result<PathBuf, String> {
    let known = |e: crate::errors::BadInput| format!("the mods folder is not known: {}", e.0);
    let root = crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes()).map_err(known)?;
    Ok(crate::files::host_path(&root))
}

/// The mod at `path` (a `.zip`, or with `folder` a folder) checked as a mod of the `mods` folder.
pub fn check(path: &Path, folder: bool) -> Result<Accepted, String> {
    let base = crate::files::resolve_path::resolve_unmodded(b"")
        .map_err(|e| format!("the game's folder is not known: {}", e.0))?;
    super::scan::assess_picked(path, folder, base.len())
}

/// The mods of the list that pass their checks, with their versions.
pub fn installed_versions() -> Vec<(String, rc2k_core::mods::manifest::Version)> {
    super::installed()
        .into_iter()
        .map(|r| (r.id.to_string(), r.version))
        .collect()
}

/// The mod put into the `mods` folder: the archive or folder at `from` (`moved`: it is a copy made
/// for this and is moved, not copied), replacing the files that hold the mod `id` now.
pub fn put_in(from: &Path, folder: bool, moved: bool, id: &ModId) -> Result<(), String> {
    let root = root()?;
    std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    // A name with a dot first is no mod to the scan: nothing half copied is ever read as one.
    let part = root.join(format!(".adding-{id}"));
    remove_path(&part)?;
    let copied = if folder {
        copy_tree(from, &part, 0)
    } else if moved {
        std::fs::rename(from, &part).map_err(|e| e.to_string())
    } else {
        std::fs::copy(from, &part)
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    if let Err(why) = copied {
        let _ = remove_path(&part);
        return Err(format!("copying into {} failed: {why}", root.display()));
    }
    remove_files(&root, id.as_str())?;
    let target = if folder {
        root.join(id.as_str())
    } else {
        root.join(archive_name(id))
    };
    std::fs::rename(&part, &target).map_err(|e| {
        let _ = remove_path(&part);
        format!("{}: {e}", target.display())
    })
}

/// The files and folders of the mod `id` deleted from the `mods` folder (its folder, its archive).
/// Nothing there is no trouble: a mod that is only on the list has no files.
pub fn remove(id: &str) -> Result<(), String> {
    remove_files(&root()?, id)
}

fn remove_files(root: &Path, id: &str) -> Result<(), String> {
    let listing = match std::fs::read_dir(root) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", root.display())),
    };
    for entry in listing.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_clutter(&name) {
            continue;
        }
        let holds = if entry.path().is_dir() {
            name == id
        } else {
            is_archive_name(&name) && name[..name.len() - ".zip".len()] == *id
        };
        if holds {
            remove_path(&entry.path())?;
        }
    }
    Ok(())
}

/// A file, a link or a folder with what is in it deleted; nothing there is no trouble.
fn remove_path(path: &Path) -> Result<(), String> {
    let result = match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => Err(e),
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
    };
    result.map_err(|e| format!("{}: {e}", path.display()))
}

/// The folder `from` copied to `to`, the litter left out.
fn copy_tree(from: &Path, to: &Path, depth: usize) -> Result<(), String> {
    if depth > MOST_DEPTH {
        return Err("folders too deep".to_owned());
    }
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = entry.file_name();
        if is_clutter(&name.to_string_lossy()) {
            continue;
        }
        let target = to.join(&name);
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target, depth + 1)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_install_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_folder_is_copied_without_the_litter() {
        let dir = scratch("copy");
        let from = dir.join("from");
        std::fs::create_dir_all(from.join("files/d")).unwrap();
        std::fs::write(from.join("mod.toml"), "x").unwrap();
        std::fs::write(from.join("files/d/a.txt"), "a").unwrap();
        std::fs::write(from.join(".DS_Store"), "junk").unwrap();
        copy_tree(&from, &dir.join("to"), 0).unwrap();
        assert!(dir.join("to/files/d/a.txt").is_file());
        assert!(!dir.join("to/.DS_Store").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mod_is_removed_as_folder_and_as_archive_and_only_it() {
        let dir = scratch("remove");
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::write(dir.join("a/mod.toml"), "x").unwrap();
        std::fs::write(dir.join("a.ZIP"), "z").unwrap();
        std::fs::write(dir.join("ab.zip"), "z").unwrap();
        std::fs::create_dir_all(dir.join("b")).unwrap();
        remove_files(&dir, "a").unwrap();
        assert!(!dir.join("a").exists() && !dir.join("a.ZIP").exists());
        assert!(dir.join("ab.zip").exists() && dir.join("b").exists());
        // Nothing to remove, or no folder at all, is no trouble.
        remove_files(&dir, "a").unwrap();
        remove_files(&dir.join("none"), "a").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
