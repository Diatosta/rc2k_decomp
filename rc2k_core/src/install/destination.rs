//! Whether the game may be installed into a folder: only into one that holds nothing of the
//! player's, because removing the installation removes the folder with everything in it. A folder
//! that is not there or is empty is free, and so is one that holds only what an installation or a
//! removal of the game itself left there: a copy that was cancelled or failed, the saves and
//! settings a removal kept, the folder of an application that was put in the Bin (macOS). Such a
//! folder is told by its installation record; without one nothing in it is taken for the game's.

use super::state::InstallState;

/// Something in the folder, by its name there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub is_folder: bool,
}

/// What the folder is to a new installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    /// Nothing is in it.
    Empty,
    /// Only what the game's own installer, removal or program left in it.
    Leftovers,
    /// An installed game, or anything that is not the game's.
    Taken,
}

/// The folder of the game's files, which an installed game has.
const GAME_FILES: &str = "files";

/// The name the game's files have until they are all there, when they are copied out of an older
/// version's application (macOS).
pub const FILES_COMING: &str = "files.part";

/// The folders of an installation.
const GAME_FOLDERS: [&str; 5] = [GAME_FILES, FILES_COMING, "savedata", "var", "mods"];

/// The program and the libraries beside it.
const PROGRAM_FILES: [&str; 7] = [
    "rc2k",
    "rc2k.exe",
    "SDL3.dll",
    "steam_api.dll",
    "steam_api64.dll",
    "libsteam_api.so",
    "libsteam_api.dylib",
];

/// The files a system's file manager puts in a folder it shows: a folder with only these is empty
/// to the player.
const FILE_MANAGER_FILES: [&str; 4] = [".DS_Store", "desktop.ini", "Thumbs.db", ".directory"];

fn is_one_of(name: &str, names: &[&str]) -> bool {
    names.iter().any(|known| known.eq_ignore_ascii_case(name))
}

/// Whether `name` is a log (`rc2k.log`, `rc2k-2.log`) or a lock (`rc2k.lock`, `rc2k.lock.2`) of the
/// running program.
fn is_log_or_lock(name: &str) -> bool {
    let numbered = |rest: &str, mark: char| {
        rest.is_empty()
            || rest
                .strip_prefix(mark)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let name = name.to_ascii_lowercase();
    name.strip_prefix("rc2k.lock")
        .is_some_and(|rest| numbered(rest, '.'))
        || name
            .strip_prefix("rc2k")
            .and_then(|rest| rest.strip_suffix(".log"))
            .is_some_and(|rest| numbered(rest, '-'))
}

/// What a folder holding `found` is to a new installation. `record`: what the installation record
/// in it says, if it has one. `copied`: the names of the files an installation puts in the folder
/// itself.
pub fn destination(
    found: &[Found],
    record: Option<InstallState>,
    copied: &[String],
) -> Destination {
    let mut found = found
        .iter()
        .filter(|f| f.is_folder || !is_one_of(&f.name, &FILE_MANAGER_FILES))
        .peekable();
    if found.peek().is_none() {
        return Destination::Empty;
    }
    let Some(state) = record else {
        return Destination::Taken;
    };
    let whole = state == InstallState::Installed;
    let left_by_the_game = |f: &Found| {
        if f.is_folder {
            is_one_of(&f.name, &GAME_FOLDERS) && !(whole && f.name.eq_ignore_ascii_case(GAME_FILES))
        } else {
            is_one_of(&f.name, &PROGRAM_FILES)
                || is_log_or_lock(&f.name)
                || copied.iter().any(|name| name.eq_ignore_ascii_case(&f.name))
        }
    };
    if found.all(left_by_the_game) {
        Destination::Leftovers
    } else {
        Destination::Taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(names: &[&str]) -> Vec<Found> {
        found(names, true)
    }

    fn files(names: &[&str]) -> Vec<Found> {
        found(names, false)
    }

    fn found(names: &[&str], is_folder: bool) -> Vec<Found> {
        names
            .iter()
            .map(|name| Found {
                name: (*name).to_owned(),
                is_folder,
            })
            .collect()
    }

    fn copied() -> Vec<String> {
        ["README.TXT", "manual.pdf"].map(String::from).to_vec()
    }

    #[test]
    fn an_empty_folder_is_free_and_one_with_anything_of_the_players_is_not() {
        assert_eq!(destination(&[], None, &[]), Destination::Empty);
        for taken in [
            files(&["notes.txt"]),
            folders(&["Photos"]),
            files(&[".hidden"]),
        ] {
            assert_eq!(destination(&taken, None, &copied()), Destination::Taken);
        }
        // Without a record not even the game's own names are taken for leftovers.
        let game = folders(&["files", "var", "savedata"]);
        assert_eq!(destination(&game, None, &copied()), Destination::Taken);
    }

    #[test]
    fn what_a_file_manager_leaves_is_nothing() {
        let shown = files(&[".DS_Store", "Desktop.ini"]);
        assert_eq!(destination(&shown, None, &[]), Destination::Empty);
        // A folder of such a name is the player's.
        assert_eq!(
            destination(&folders(&[".DS_Store"]), None, &[]),
            Destination::Taken
        );
    }

    #[test]
    fn a_copy_that_was_stopped_can_be_begun_again() {
        let left = [
            folders(&["files", "savedata", "var"]),
            files(&["readme.txt", "MANUAL.PDF"]),
        ]
        .concat();
        let working = Some(InstallState::Working);
        assert_eq!(
            destination(&left, working, &copied()),
            Destination::Leftovers
        );
        // Something of the player's put there since.
        let mixed = [left, files(&["holiday.jpg"])].concat();
        assert_eq!(destination(&mixed, working, &copied()), Destination::Taken);
    }

    #[test]
    fn the_saves_a_removal_kept_can_be_installed_over() {
        let kept = [
            folders(&["savedata", "var", "mods"]),
            files(&[
                "rc2k.exe",
                "SDL3.dll",
                "rc2k.log",
                "rc2k-2.log",
                "rc2k.lock.3",
            ]),
        ]
        .concat();
        assert_eq!(
            destination(&kept, Some(InstallState::Working), &[]),
            Destination::Leftovers
        );
    }

    #[test]
    fn an_installed_game_is_not_installed_over() {
        let installed = [
            folders(&["files", "savedata", "var"]),
            files(&["rc2k", "rc2k.log"]),
        ]
        .concat();
        let whole = Some(InstallState::Installed);
        assert_eq!(destination(&installed, whole, &[]), Destination::Taken);
        // The saves of a game whose files were in an older version's application (macOS), now
        // removed.
        let saves = [
            folders(&["savedata", "var", FILES_COMING]),
            files(&["rc2k.log"]),
        ]
        .concat();
        assert_eq!(destination(&saves, whole, &[]), Destination::Leftovers);
    }

    #[test]
    fn only_the_programs_own_logs_and_locks_are_its() {
        for own in ["rc2k.log", "RC2K-12.log", "rc2k.lock", "rc2k.lock.2"] {
            assert!(is_log_or_lock(own), "{own}");
        }
        for other in [
            "rc2k-.log",
            "rc2k-old.log",
            "my rc2k.log",
            "rc2k.lock.",
            "rc2k.lock.x",
        ] {
            assert!(!is_log_or_lock(other), "{other}");
        }
    }
}
