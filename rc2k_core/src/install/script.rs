//! The install scripts: the folders and files to copy (and to remove again), as trees of entries.
//! Walking a tree gives each folder, file pattern and folder tree in order, with the path it is
//! in; the installer lists them into its two tables (`install::list_folder`,
//! `install::list_files`, `install::list_folder_tree`), which the copy and the removal then go
//! through. Running past a table's room is a fatal error.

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

/// The folders' table's room and the fatal error past it.
pub const FOLDERS_ROOM: u32 = 0x10000;
pub const FOLDERS_FULL: u32 = 0x80AF_2205;
/// The files' table's room and the fatal error past it.
pub const FILES_ROOM: u32 = 0x40000;
pub const FILES_FULL: u32 = 0x80AF_2206;

/// A table's bytes used (the cursor less the table, unsigned) checked against its room:
/// the fatal error when not below it.
pub fn room_left(used: u32, room: u32, full: u32) -> Result<(), u32> {
    if used >= room { Err(full) } else { Ok(()) }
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
    fn rooms() {
        assert_eq!(room_left(0xFFFF, FOLDERS_ROOM, FOLDERS_FULL), Ok(()));
        assert_eq!(
            room_left(0x10000, FOLDERS_ROOM, FOLDERS_FULL),
            Err(0x80AF_2205)
        );
        assert_eq!(room_left(0x40000, FILES_ROOM, FILES_FULL), Err(0x80AF_2206));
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
