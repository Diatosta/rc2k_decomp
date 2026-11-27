//! The install scripts: the folders and files to copy (and to remove again), as trees of entries.
//! Walking a tree gives each folder, file pattern and folder tree in order, with the path it is
//! in; the installer lists them on disk into a `Plan` (`install::plan`), which the copy and the
//! removal then go through.

use std::convert::Infallible;

/// One entry of a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The files matching a pattern, in the folder the entry is in.
    Files(&'static [u8]),
    /// A folder and everything under it.
    Tree(&'static [u8]),
    /// A folder, listed itself, with its entries.
    Folder(&'static [u8], &'static [Entry]),
}

/// What a walk visits, with the path it is at: the folders entered are joined with `\`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Visit {
    /// A folder (its path without a closing `\`).
    Folder(Vec<u8>),
    /// A file pattern (the folder's path, `\`, the pattern).
    Files(Vec<u8>),
    /// A folder tree (the folder's path, `\`, the tree's name).
    Tree(Vec<u8>),
}

/// The files and folders an installation is made of. The installed folder keeps the program,
/// the texts, the game's files, and the folders of the saves and the settings.
pub const INSTALL: &[Entry] = &[
    Entry::Files(b"ral.exe"),
    Entry::Files(b"*.txt"),
    Entry::Files(b"*.pdf"),
    Entry::Folder(
        b"files",
        &[
            Entry::Tree(b"a"),
            Entry::Tree(b"b"),
            Entry::Tree(b"d"),
            Entry::Tree(b"fmv"),
            Entry::Folder(
                b"g",
                &[
                    Entry::Tree(b"frnt"),
                    Entry::Tree(b"graphics"),
                    Entry::Tree(b"slides"),
                ],
            ),
            Entry::Tree(b"levels"),
            Entry::Tree(b"%locale"),
            Entry::Tree(b"m"),
            Entry::Tree(b"maps"),
            Entry::Tree(b"music"),
            Entry::Tree(b"replay"),
            Entry::Tree(b"s"),
            Entry::Folder(
                b"%speech",
                &[
                    Entry::Tree(b"m"),
                    Entry::Tree(b"f"),
                    Entry::Tree(b"cars"),
                    Entry::Tree(b"rally"),
                ],
            ),
        ],
    ),
    Entry::Folder(
        b"savedata",
        &[
            Entry::Folder(b"carsetup", &[]),
            Entry::Folder(b"replay", &[]),
            Entry::Folder(b"savegame", &[]),
            Entry::Folder(b"snapshot", &[]),
        ],
    ),
    Entry::Folder(b"var", &[Entry::Files(b"ral.cfg")]),
];

/// What an uninstall removes of the installed folder: the files in it and the game's files.
pub const UNINSTALL_GAME: &[Entry] = &[
    Entry::Files(b"*.*"),
    Entry::Folder(b"files", &[]),
    Entry::Tree(b"files"),
];

/// What an uninstall removes besides, unless the saves and settings are kept.
pub const UNINSTALL_SAVES: &[Entry] = &[
    Entry::Folder(b"savedata", &[]),
    Entry::Tree(b"savedata"),
    Entry::Folder(b"var", &[]),
    Entry::Tree(b"var"),
];

/// `entries` walked in order from the installed folder: `visit` is called for each folder, file
/// pattern and folder tree with the path it is at, and its error ends the walk.
pub fn walk<E>(entries: &[Entry], visit: &mut impl FnMut(Visit) -> Result<(), E>) -> Result<(), E> {
    walk_in(entries, &mut Vec::new(), visit)
}

fn walk_in<E>(
    entries: &[Entry],
    path: &mut Vec<u8>,
    visit: &mut impl FnMut(Visit) -> Result<(), E>,
) -> Result<(), E> {
    for entry in entries {
        match *entry {
            Entry::Files(pattern) => visit(Visit::Files(joined(path, pattern)))?,
            Entry::Tree(name) => visit(Visit::Tree(joined(path, name)))?,
            Entry::Folder(name, inside) => {
                let outer = path.len();
                path.extend_from_slice(name);
                visit(Visit::Folder(path.clone()))?;
                path.push(b'\\');
                walk_in(inside, path, visit)?;
                path.truncate(outer);
            }
        }
    }
    Ok(())
}

fn joined(path: &[u8], name: &[u8]) -> Vec<u8> {
    [path, name].concat()
}

/// Every visit of `entries`, in order.
pub fn visits(entries: &[Entry]) -> Vec<Visit> {
    let mut all = Vec::new();
    let Ok(()) = walk::<Infallible>(entries, &mut |visit| {
        all.push(visit);
        Ok(())
    });
    all
}

/// The folders an installation makes for the saves and the settings (those an uninstall keeps
/// when asked), in the order made, with `\`: where the game is played without the installer,
/// these are made for it.
pub fn player_folders() -> Vec<Vec<u8>> {
    let kept: Vec<Vec<u8>> = visits(UNINSTALL_SAVES)
        .into_iter()
        .filter_map(|visit| match visit {
            Visit::Folder(path) => Some(path),
            _ => None,
        })
        .collect();
    visits(INSTALL)
        .into_iter()
        .filter_map(|visit| match visit {
            Visit::Folder(path)
                if kept.iter().any(|top| {
                    path == *top || (path.starts_with(top) && path.get(top.len()) == Some(&b'\\'))
                }) =>
            {
                Some(path)
            }
            _ => None,
        })
        .collect()
}

/// What a script lists on disk: its folders and its files, each as a path from the folder the
/// script was run in (`\`-separated, as the script's own paths are), in the order listed. A
/// folder comes before the folders and files in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub folders: Vec<String>,
    pub files: Vec<String>,
}

/// The path of `name` in `folder` (a path from the same root; empty for the root itself).
pub fn joined_path(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}\\{name}")
    }
}

/// Whether the file at `path` of an install plan is not copied: the CD's `ral.exe` (the 1999
/// program, which this one replaces) and, when only the game's folders go into the application
/// (`only_game_folders`), every file outside them (the readmes and the manual).
pub fn left_out(path: &str, only_game_folders: bool) -> bool {
    let top_level = !path.contains(['\\', '/']);
    top_level && (only_game_folders || path.eq_ignore_ascii_case("ral.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(visit: &Visit) -> String {
        match visit {
            Visit::Folder(p) => format!("dir {}", String::from_utf8_lossy(p)),
            Visit::Files(p) => format!("files {}", String::from_utf8_lossy(p)),
            Visit::Tree(p) => format!("tree {}", String::from_utf8_lossy(p)),
        }
    }

    #[test]
    fn paths_are_joined_below_their_folder() {
        assert_eq!(joined_path("", "ral.exe"), "ral.exe");
        assert_eq!(joined_path("files\\a", "x.dat"), "files\\a\\x.dat");
    }

    #[test]
    fn the_cds_program_and_the_top_level_files_of_a_bundle_are_left_out() {
        assert!(left_out("RAL.EXE", false));
        assert!(!left_out("readme.txt", false));
        assert!(!left_out("files\\ral.exe", false));
        assert!(left_out("readme.txt", true));
        assert!(!left_out("files\\a\\x.dat", true));
        assert!(!left_out("a/ral.exe", false));
    }

    #[test]
    fn a_walk_names_each_entry_with_its_path() {
        let all: Vec<String> = visits(INSTALL).iter().map(text).collect();
        assert_eq!(
            all[..4],
            ["files ral.exe", "files *.txt", "files *.pdf", "dir files"]
        );
        assert_eq!(
            all[4..8],
            [
                "tree files\\a",
                "tree files\\b",
                "tree files\\d",
                "tree files\\fmv"
            ]
        );
        assert_eq!(
            all[8..12],
            [
                "dir files\\g",
                "tree files\\g\\frnt",
                "tree files\\g\\graphics",
                "tree files\\g\\slides"
            ]
        );
        // After the speech folder the saves' folders and the settings.
        let speech = all.iter().position(|t| t == "dir files\\%speech").unwrap();
        assert_eq!(
            all[speech..],
            [
                "dir files\\%speech",
                "tree files\\%speech\\m",
                "tree files\\%speech\\f",
                "tree files\\%speech\\cars",
                "tree files\\%speech\\rally",
                "dir savedata",
                "dir savedata\\carsetup",
                "dir savedata\\replay",
                "dir savedata\\savegame",
                "dir savedata\\snapshot",
                "dir var",
                "files var\\ral.cfg",
            ]
        );
        assert_eq!(all.len(), 3 + 1 + 4 + 4 + 7 + 5 + 5 + 2);
    }

    #[test]
    fn the_player_folders_are_the_saves_and_settings_folders_an_install_makes() {
        let folders: Vec<String> = player_folders()
            .iter()
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect();
        assert_eq!(
            folders,
            [
                "savedata",
                "savedata\\carsetup",
                "savedata\\replay",
                "savedata\\savegame",
                "savedata\\snapshot",
                "var",
            ]
        );
    }

    #[test]
    fn an_uninstall_removes_the_saves_too_unless_they_are_kept() {
        let game: Vec<String> = visits(UNINSTALL_GAME).iter().map(text).collect();
        assert_eq!(game, ["files *.*", "dir files", "tree files"]);
        let saves: Vec<String> = visits(UNINSTALL_SAVES).iter().map(text).collect();
        assert_eq!(
            saves,
            ["dir savedata", "tree savedata", "dir var", "tree var"]
        );
    }

    #[test]
    fn a_walk_ends_at_the_first_error() {
        let mut seen = 0;
        let ended = walk(INSTALL, &mut |_| {
            seen += 1;
            if seen == 5 { Err("full") } else { Ok(()) }
        });
        assert_eq!((ended, seen), (Err("full"), 5));
    }
}
