//! The list of the mods made on this machine, on the disk: `var/rc2k_own_mods.toml`
//! (`rc2k_core::mods::own_list`). Every way of making a mod puts the mod in it, the stage editor
//! puts in a mod the player chose to save into, and removing a mod takes it out.
//!
//! The file is read each time it is asked (it is a few lines, and a second copy of the game or a
//! hand may have changed it) and written whole or not at all. A file that is not a list is never
//! written over: what would change it is refused with the file's fault.

use rc2k_core::mods::id::ModId;
use rc2k_core::mods::own_list::{FILE, FILE_NAME, OwnMods};
use std::path::{Path, PathBuf};

/// The game's list file.
pub fn file() -> PathBuf {
    crate::files::host_path(FILE.as_bytes())
}

/// The list in `file`: no mods when there is no file. Refused, in words: a file that cannot be
/// read or is not a list.
pub fn read(file: &Path) -> Result<OwnMods, String> {
    match crate::files::capped_read::read_text_capped(
        file,
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => OwnMods::parse(&text).map_err(|why| {
            format!("{FILE_NAME} is not a list of mods ({why}): correct it or delete it")
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(OwnMods::default()),
        Err(e) => Err(format!("{FILE_NAME} cannot be read: {e}")),
    }
}

/// `list` written as `file`, whole or not at all; the folder it is in is made when it is missing.
fn write(file: &Path, list: &OwnMods) -> Result<(), String> {
    let written = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            crate::files::write_file::write_whole_atomic(file, list.to_text().as_bytes())
        });
    written.map_err(|e| format!("{FILE_NAME} cannot be written: {e}"))
}

/// The mod `id` put in the list of `file` (`project`: it was made with a program's project).
pub fn add(file: &Path, id: &ModId, project: bool) -> Result<(), String> {
    let mut list = read(file)?;
    let changed = list
        .add(id, project)
        .map_err(|why| format!("{FILE_NAME}: {why}"))?;
    if changed {
        write(file, &list)?;
    }
    Ok(())
}

/// The mod `id` taken out of the list of `file`; a mod that is not in it is no trouble.
pub fn remove(file: &Path, id: &str) -> Result<(), String> {
    let mut list = read(file)?;
    if list.remove(id) {
        write(file, &list)?;
    }
    Ok(())
}

/// The game's list as it is now. A file that cannot be read or is not a list is told in the
/// program's log, and no mod is then taken as listed: the stage editor asks before it saves into
/// one, and nothing is written over the file.
pub fn current() -> OwnMods {
    read(&file()).unwrap_or_else(|why| {
        crate::program_log::log(&format!("mods: {why}"));
        OwnMods::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k own list {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    #[test]
    fn mods_are_added_to_the_file_and_taken_out_of_it() {
        let dir = folder("add");
        // The folder the file is in is made with it.
        let file = dir.join("var").join("rc2k_own_mods.toml");
        assert_eq!(read(&file), Ok(OwnMods::default()));
        // Taking a mod out of no file makes no file.
        remove(&file, "night").unwrap();
        assert!(!file.exists());
        add(&file, &id("night"), true).unwrap();
        add(&file, &id("my-edits"), false).unwrap();
        let list = read(&file).unwrap();
        assert!(list.has_project("night") && list.contains("my-edits"));
        assert!(!list.has_project("my-edits"));
        remove(&file, "night").unwrap();
        let list = read(&file).unwrap();
        assert!(!list.contains("night") && list.contains("my-edits"));
        // Nothing but the list is left beside it.
        let names: Vec<_> = std::fs::read_dir(dir.join("var"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["rc2k_own_mods.toml"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_a_list_is_refused_and_left_as_it_is() {
        let dir = folder("bad");
        let file = dir.join("rc2k_own_mods.toml");
        std::fs::write(&file, "format = 7\n").unwrap();
        for why in [
            read(&file).unwrap_err(),
            add(&file, &id("night"), false).unwrap_err(),
            remove(&file, "night").unwrap_err(),
        ] {
            assert!(
                why.contains("var/rc2k_own_mods.toml is not a list of mods (format 7"),
                "{why}"
            );
            assert!(why.contains("correct it or delete it"), "{why}");
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "format = 7\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
