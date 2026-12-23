//! The game's files about mods on the disk (`rc2k_core::mods::var_files`): `var/mods`, with a
//! folder for each mod named by its id. A mod's file is read with a size cap, written whole or
//! not at all (its folder made when it is missing), and taken away when nothing is kept in it.
//! Removing a mod clears its folder with all it holds.
//!
//! Only a mod's id names a folder here: every path is made from an id that passed the id's check,
//! and a text that is not an id is refused in words.

use rc2k_core::mods::var_files::{self as layout, ModFile};
use std::path::{Path, PathBuf};

/// The most mods' folders a reading looks into: far more than anyone has, and a bound on what is
/// read.
const MOST_FOLDERS: usize = 4096;

/// The game's folder of the mods' files.
fn root() -> PathBuf {
    crate::files::host_path(layout::FOLDER.as_bytes())
}

/// The folder of the mod `id` under `root`; refused when `id` is not a mod's id.
fn folder_in(root: &Path, id: &str) -> Result<PathBuf, String> {
    Ok(root.join(layout::checked_id(id)?.as_str()))
}

/// The game's folder of the mod `id`; refused when `id` is not a mod's id.
pub fn folder_of(id: &str) -> Result<PathBuf, String> {
    folder_in(&root(), id)
}

/// The game's file `file` of the mod `id`; refused when `id` is not a mod's id.
pub fn file_of(id: &str, file: ModFile) -> Result<PathBuf, String> {
    Ok(folder_of(id)?.join(file.name()))
}

/// The folder of the documents the editor saved for the mod `id`; refused when `id` is not a
/// mod's id.
pub fn documents_of(id: &str) -> Result<PathBuf, String> {
    Ok(folder_of(id)?.join(layout::DOCUMENTS))
}

/// `bytes` written as `path`, whole or not at all; the folders it is in are made when they are
/// missing.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    crate::files::write_file::write_whole_atomic(path, bytes)
}

/// The file `file` of every mod that has one under `root`, read with `parse`: the mod's id and
/// what its file holds, in the order of the ids. Folders that are not named by an id are not
/// looked into, and a link is not followed. A file that cannot be read or that `parse` refuses is
/// told to `log` and left out (the mod has its defaults); the refused one is kept beside it as
/// `.bad`, since the next change writes a new file.
fn read_all_in<T>(
    root: &Path,
    file: ModFile,
    parse: impl Fn(&str) -> Result<T, String>,
    log: &mut dyn FnMut(String),
) -> Vec<(String, T)> {
    let listing = match std::fs::read_dir(root) {
        Ok(listing) => listing,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log(format!("{} is not read: {e}", root.display()));
            }
            return Vec::new();
        }
    };
    let mut ids: Vec<String> = listing
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| layout::checked_id(name).is_ok())
        .take(MOST_FOLDERS)
        .collect();
    ids.sort();
    let mut found = Vec::new();
    for id in ids {
        let path = root.join(&id).join(file.name());
        let name = layout::mod_file_name(&id, file);
        let text = match crate::files::capped_read::read_text_capped(
            &path,
            crate::files::capped_read::MOST_SETTINGS_BYTES,
        ) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                log(format!(
                    "{name} is not read ({e}); the mod has its defaults"
                ));
                continue;
            }
        };
        match parse(&text) {
            Ok(content) => found.push((id, content)),
            Err(why) => {
                let bad = path.with_file_name(format!("{}.bad", file.name()));
                let kept = match std::fs::copy(&path, &bad) {
                    Ok(_) => format!("kept as {name}.bad"),
                    Err(e) => format!("and could not be kept: {e}"),
                };
                log(format!(
                    "{name} is not read ({why}); the mod has its defaults ({kept})"
                ));
            }
        }
    }
    found
}

/// The file `file` of every mod that has one, read with `parse` (see `read_all_in`); what is
/// left out is told in the program's log.
pub fn read_all<T>(file: ModFile, parse: impl Fn(&str) -> Result<T, String>) -> Vec<(String, T)> {
    read_all_in(&root(), file, parse, &mut |line| {
        crate::program_log::log(&format!("mods: {line}"));
    })
}

/// The file `file` of the mod `id` under `root` made to hold `text`, written whole or not at
/// all; with no text (nothing is kept) the file is taken away. The reason when it could not be.
fn keep_in(root: &Path, id: &str, file: ModFile, text: Option<&str>) -> Result<(), String> {
    let path = folder_in(root, id)?.join(file.name());
    let name = layout::mod_file_name(id, file);
    match text {
        Some(text) => write_whole(&path, text.as_bytes())
            .map_err(|e| format!("{name} could not be written: {e}")),
        None => match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{name} could not be taken away: {e}")),
        },
    }
}

/// The game's file `file` of the mod `id` made to hold `text` (see `keep_in`); a failure is told
/// in the program's log, and what the player chose counts for this run all the same.
pub fn keep(id: &str, file: ModFile, text: Option<&str>) {
    if let Err(why) = keep_in(&root(), id, file, text) {
        crate::program_log::log(&format!("mods: {why}"));
    }
}

/// The folder of the mod `id` under `root` taken away with all it holds: its settings' values,
/// its HUD choices, what its program kept and the documents the editor saved for it. No folder
/// is no trouble; a link in its place is removed as a link, never followed.
fn clear_in(root: &Path, id: &str) -> Result<(), String> {
    super::install::remove_path(&folder_in(root, id)?)
}

/// The game's folder of the mod `id` taken away with all it holds (see `clear_in`).
pub fn clear(id: &str) -> Result<(), String> {
    clear_in(&root(), id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rc2k var files {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A parser that takes any text but `bad`.
    fn plain(text: &str) -> Result<String, String> {
        if text == "bad" {
            Err("it is bad".to_owned())
        } else {
            Ok(text.to_owned())
        }
    }

    fn read(root: &Path, file: ModFile) -> (Vec<(String, String)>, Vec<String>) {
        let mut lines = Vec::new();
        let found = read_all_in(root, file, plain, &mut |line| lines.push(line));
        (found, lines)
    }

    #[test]
    fn a_mods_file_is_written_in_its_folder_and_read_back_by_its_id() {
        let dir = folder("kept");
        let root = dir.join("var").join("mods");
        // Nothing yet: no folder, nothing read, nothing told.
        assert_eq!(read(&root, ModFile::Settings), (Vec::new(), Vec::new()));
        keep_in(&root, "night", ModFile::Settings, Some("n")).unwrap();
        keep_in(&root, "day", ModFile::Settings, Some("d")).unwrap();
        keep_in(&root, "day", ModFile::Hud, Some("h")).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("night").join("settings.toml")).unwrap(),
            "n"
        );
        let (found, lines) = read(&root, ModFile::Settings);
        assert_eq!(
            found,
            [
                ("day".to_owned(), "d".to_owned()),
                ("night".to_owned(), "n".to_owned())
            ]
        );
        assert!(lines.is_empty(), "{lines:?}");
        assert_eq!(
            read(&root, ModFile::Hud).0,
            [("day".to_owned(), "h".to_owned())]
        );
        // Written whole: nothing but the files is left in the folder.
        let mut names: Vec<_> = std::fs::read_dir(root.join("day"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["hud.toml", "settings.toml"]);
        // Nothing kept: the file goes, and a file that is not there is no trouble.
        keep_in(&root, "day", ModFile::Hud, None).unwrap();
        keep_in(&root, "day", ModFile::Hud, None).unwrap();
        keep_in(&root, "absent", ModFile::Hud, None).unwrap();
        assert!(!root.join("day").join("hud.toml").exists());
        assert!(!root.join("absent").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_file_is_put_aside_and_the_other_mods_are_read() {
        let dir = folder("refused");
        let root = dir.join("mods");
        keep_in(&root, "a", ModFile::Settings, Some("bad")).unwrap();
        keep_in(&root, "b", ModFile::Settings, Some("good")).unwrap();
        let (found, lines) = read(&root, ModFile::Settings);
        assert_eq!(found, [("b".to_owned(), "good".to_owned())]);
        assert_eq!(lines.len(), 1);
        assert!(
            lines[0].contains("var/mods/a/settings.toml is not read (it is bad)")
                && lines[0].contains("kept as var/mods/a/settings.toml.bad"),
            "{lines:?}"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("a").join("settings.toml.bad")).unwrap(),
            "bad"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_folders_named_by_an_id_are_looked_into() {
        let dir = folder("names");
        let root = dir.join("mods");
        for name in ["Night", "a.b", "with space"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("settings.toml"), "x").unwrap();
        }
        // The files of all the mods, and a file with an id's name, are not folders.
        std::fs::write(root.join("records.toml"), "x").unwrap();
        std::fs::write(root.join("plain"), "x").unwrap();
        keep_in(&root, "good", ModFile::Settings, Some("g")).unwrap();
        #[cfg(unix)]
        {
            // A link to a mod's folder is not that mod under another name.
            std::os::unix::fs::symlink(root.join("good"), root.join("linked")).unwrap();
        }
        let (found, lines) = read(&root, ModFile::Settings);
        assert_eq!(found, [("good".to_owned(), "g".to_owned())]);
        assert!(lines.is_empty(), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_not_an_id_names_no_folder() {
        let dir = folder("ids");
        let root = dir.join("mods");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(dir.join("outside.txt"), "kept").unwrap();
        for bad in ["", "..", "../outside.txt", "a/b", "a\\b", "Night", "con"] {
            for result in [
                keep_in(&root, bad, ModFile::Settings, Some("x")),
                keep_in(&root, bad, ModFile::Settings, None),
                clear_in(&root, bad),
            ] {
                let why = result.unwrap_err();
                assert!(why.contains("is not a mod's id"), "{bad:?}: {why}");
            }
        }
        assert_eq!(
            std::fs::read_to_string(dir.join("outside.txt")).unwrap(),
            "kept"
        );
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        assert!(folder_of("../x").is_err());
        assert!(file_of("a/b", ModFile::Store).is_err());
        assert!(documents_of("").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clearing_a_mod_takes_its_folder_and_nothing_else() {
        let dir = folder("clear");
        let root = dir.join("mods");
        for file in ModFile::ALL {
            keep_in(&root, "night", file, Some("x")).unwrap();
        }
        let document = root.join("night").join("documents").join("stages");
        std::fs::create_dir_all(&document).unwrap();
        std::fs::write(document.join("edits.toml"), "x").unwrap();
        keep_in(&root, "night-2", ModFile::Settings, Some("other")).unwrap();
        std::fs::write(root.join("records.toml"), "records").unwrap();
        std::fs::write(root.join("own.toml"), "own").unwrap();
        clear_in(&root, "night").unwrap();
        // Nothing there is no trouble.
        clear_in(&root, "night").unwrap();
        let mut names: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["night-2", "own.toml", "records.toml"]);
        assert_eq!(
            std::fs::read_to_string(root.join("night-2").join("settings.toml")).unwrap(),
            "other"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_a_mods_place_is_removed_as_a_link() {
        let dir = folder("link");
        let root = dir.join("mods");
        let elsewhere = dir.join("elsewhere");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("kept.txt"), "kept").unwrap();
        std::os::unix::fs::symlink(&elsewhere, root.join("night")).unwrap();
        clear_in(&root, "night").unwrap();
        assert!(std::fs::symlink_metadata(root.join("night")).is_err());
        assert_eq!(
            std::fs::read_to_string(elsewhere.join("kept.txt")).unwrap(),
            "kept"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
