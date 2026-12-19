//! Where the game keeps what it knows about mods: the folder `var\mods`, with two files for all
//! the mods and a folder for each mod, named by the mod's id.
//!
//! ```text
//! var/mods/
//!   records.toml       the records of the mods' rallies and stages
//!   own.toml           the mods made on this machine
//!   <mod id>/
//!     settings.toml    the player's values of the mod's settings
//!     hud.toml         the player's choices for the mod's HUD pieces
//!     store.rc2m       what the mod's program keeps
//!     best_scores.toml the best scores of the mod's series
//!     documents/       what the editor saved for a mod that is an archive
//! ```
//!
//! A mod's id has no dot, so no mod's folder has the name of one of the two files; the editor's
//! documents are in a folder of their own, so no document has the name of one of the game's
//! files of the mod. Removing a mod takes its folder away whole; the two files stay.

use super::id::ModId;

/// The folder, as a path from the game's folder.
pub const FOLDER: &str = "var\\mods";

/// The records of the mods' rallies and stages, as a path from the game's folder.
pub const RECORDS: &str = "var\\mods\\records.toml";
/// The records file as messages name it.
pub const RECORDS_NAME: &str = "var/mods/records.toml";

/// The list of the mods made on this machine, as a path from the game's folder.
pub const OWN_LIST: &str = "var\\mods\\own.toml";
/// The list file as messages name it.
pub const OWN_LIST_NAME: &str = "var/mods/own.toml";

/// The folder, in a mod's folder, of the documents the editor saved for it.
pub const DOCUMENTS: &str = "documents";

/// The format the game's files of a mod are written in and read back: a file of another is not
/// read.
pub const FORMAT: u32 = 1;

/// A file the game keeps for one mod.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModFile {
    /// The player's values of the mod's settings.
    Settings,
    /// The player's choices for the mod's HUD pieces.
    Hud,
    /// What the mod's program keeps.
    Store,
    /// The best scores of the mod's series (`series_scores`).
    BestScores,
}

impl ModFile {
    pub const ALL: [ModFile; 4] = [
        ModFile::Settings,
        ModFile::Hud,
        ModFile::Store,
        ModFile::BestScores,
    ];

    /// The file's name in the mod's folder.
    pub const fn name(self) -> &'static str {
        match self {
            ModFile::Settings => "settings.toml",
            ModFile::Hud => "hud.toml",
            ModFile::Store => "store.rc2m",
            ModFile::BestScores => "best_scores.toml",
        }
    }
}

/// The id `text` is, or why no folder is named by it: only a mod's id names a folder here, so
/// nothing a file or a program says can name a place outside it.
pub fn checked_id(text: &str) -> Result<ModId, String> {
    ModId::new(text).map_err(|e| format!("`{}` is not a mod's id: {e}", super::clip(text)))
}

/// The folder of the mod `id`, as a path from the game's folder.
pub fn mod_folder(id: &ModId) -> String {
    format!("{FOLDER}\\{id}")
}

/// The file `file` of the mod `id`, as a path from the game's folder.
pub fn mod_file(id: &ModId, file: ModFile) -> String {
    format!("{FOLDER}\\{id}\\{}", file.name())
}

/// The file `file` of the mod `id` as messages name it.
pub fn mod_file_name(id: &str, file: ModFile) -> String {
    format!("var/mods/{id}/{}", file.name())
}

/// The folder of the documents the editor saved for the mod `id`, as a path from the game's
/// folder.
pub fn documents_folder(id: &ModId) -> String {
    format!("{FOLDER}\\{id}\\{DOCUMENTS}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    #[test]
    fn a_mods_files_are_in_the_folder_of_its_id() {
        let night = id("night-stages");
        assert_eq!(mod_folder(&night), "var\\mods\\night-stages");
        assert_eq!(
            mod_file(&night, ModFile::Settings),
            "var\\mods\\night-stages\\settings.toml"
        );
        assert_eq!(
            mod_file(&night, ModFile::Hud),
            "var\\mods\\night-stages\\hud.toml"
        );
        assert_eq!(
            mod_file(&night, ModFile::Store),
            "var\\mods\\night-stages\\store.rc2m"
        );
        assert_eq!(
            documents_folder(&night),
            "var\\mods\\night-stages\\documents"
        );
        assert_eq!(
            mod_file_name("night-stages", ModFile::Hud),
            "var/mods/night-stages/hud.toml"
        );
    }

    #[test]
    fn the_names_messages_give_are_the_paths_with_slashes() {
        assert_eq!(RECORDS.replace('\\', "/"), RECORDS_NAME);
        assert_eq!(OWN_LIST.replace('\\', "/"), OWN_LIST_NAME);
        assert!(RECORDS.starts_with(FOLDER) && OWN_LIST.starts_with(FOLDER));
    }

    #[test]
    fn no_mods_folder_has_the_name_of_a_file_of_all_the_mods() {
        // The two files' names are not ids (an id has no dot), so `var\mods\<id>` is never one
        // of them, whatever the mod is called.
        for file in [RECORDS, OWN_LIST] {
            let name = file.rsplit('\\').next().unwrap();
            assert!(checked_id(name).is_err(), "{name}");
            // The mod called like the file without its ending has its own folder beside it.
            let stem = id(name.trim_end_matches(".toml"));
            assert_ne!(mod_folder(&stem), file);
        }
    }

    #[test]
    fn the_documents_folder_is_none_of_the_mods_files() {
        for file in ModFile::ALL {
            assert_ne!(file.name(), DOCUMENTS);
            assert!(file.name().contains('.'));
        }
        assert!(!DOCUMENTS.contains('.'));
        let names: std::collections::BTreeSet<_> = ModFile::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(names.len(), ModFile::ALL.len());
    }

    #[test]
    fn only_an_id_names_a_folder() {
        for bad in [
            "",
            "..",
            ".",
            "../x",
            "a/b",
            "a\\b",
            "Night",
            "a b",
            "a.b",
            "con",
            "records.toml",
            "c:",
            "a\0b",
        ] {
            let why = checked_id(bad).unwrap_err();
            assert!(why.contains("is not a mod's id"), "{bad:?}: {why}");
        }
        assert_eq!(checked_id("night_2-b").unwrap().as_str(), "night_2-b");
    }
}
