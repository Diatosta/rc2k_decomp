//! The overlay: which file of which mod stands for a file the game asks for. The game names a
//! file by a path from its folder (`files\d\gfx\x.pcx`); a mod's folder (`mods\<id>\`) holds
//! the same tree, and a file of it with the same name (whatever its case, `\` or `/`) is read
//! instead. Of two mods holding the same name the first in the player's order wins; no file
//! of any mod is asked for under a name the game does not use.

use super::id::ModId;
use std::collections::HashMap;

/// The folder of the mods, from the game's folder.
pub const FOLDER: &str = "mods";

/// What an archive's name ends with (`mods\<id>.zip`).
pub const ARCHIVE_ENDING: &str = ".zip";

/// The game's first folder names no mod can replace a file of: the player's own saves and
/// settings.
const KEPT: [&str; 2] = ["var", "savedata"];

/// Why a path in a mod's folder cannot be a file the game asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadPath {
    /// A character the game's file names cannot hold (the game reads names as Windows
    /// 1252 text, and Windows has its own rules).
    Character(String),
    /// A folder the player's saves and settings live in.
    Kept(String),
}

impl std::fmt::Display for BadPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BadPath::Character(path) => write!(
                f,
                "the file {path} has a character a game file name cannot have \
                 (letters, digits, space and ._-+=,()[]!#$&'@~ only)"
            ),
            BadPath::Kept(path) => write!(
                f,
                "the file {path} is in a folder of the player's own saves and settings, \
                 which a mod cannot replace"
            ),
        }
    }
}

/// The name a path is looked up by: ASCII lower case, `/` for `\`. `None` for a name with
/// anything the game cannot ask for: a non-ASCII or control character, one of Windows' `: * ? " < > |`,
/// an empty part, `.` or `..`.
pub fn key(path: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(path.len());
    for part in path.split(|&b| b == b'\\' || b == b'/') {
        if part.is_empty() || part == b"." || part == b".." {
            return None;
        }
        let allowed = |b: u8| b.is_ascii_alphanumeric() || b" ._-+=,()[]!#$&'@~".contains(&b);
        // A part may not start or end with a space, nor end with a dot (Windows drops them).
        if !part.iter().all(|&b| allowed(b))
            || part.first() == Some(&b' ')
            || matches!(part.last(), Some(b' ' | b'.'))
        {
            return None;
        }
        if !out.is_empty() {
            out.push('/');
        }
        out.extend(part.iter().map(|b| char::from(b.to_ascii_lowercase())));
    }
    (!out.is_empty()).then_some(out)
}

/// The key of a file found in a mod's folder, or why it cannot be one.
pub fn checked_key(path: &str) -> Result<String, BadPath> {
    let key = key(path.as_bytes()).ok_or_else(|| BadPath::Character(path.to_owned()))?;
    let first = key.split('/').next().unwrap_or_default();
    if KEPT.contains(&first) {
        return Err(BadPath::Kept(path.to_owned()));
    }
    Ok(key)
}

/// The files of the mods in force, by key, each with the mod that holds it.
#[derive(Clone, Debug, Default)]
pub struct Overlay {
    /// Each mod and whether it is an archive.
    mods: Vec<(ModId, bool)>,
    files: HashMap<String, usize>,
}

impl Overlay {
    /// The overlay of `mods` in order, each with whether it is an archive and the keys of its
    /// files.
    pub fn new<'a>(mods: impl IntoIterator<Item = (&'a ModId, bool, &'a [String])>) -> Overlay {
        let mut overlay = Overlay::default();
        for (n, (id, archive, keys)) in mods.into_iter().enumerate() {
            overlay.mods.push((id.clone(), archive));
            for key in keys {
                overlay.files.entry(key.clone()).or_insert(n);
            }
        }
        overlay
    }

    /// Whether no file is replaced (the usual case, which asks nothing of a lookup).
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The mod whose file stands for the game's `path`, if one does.
    pub fn holder(&self, path: &[u8]) -> Option<&ModId> {
        self.held(path).map(|(id, _)| id)
    }

    fn held(&self, path: &[u8]) -> Option<(&ModId, bool)> {
        if self.files.is_empty() {
            return None;
        }
        let found = self.files.get(&key(path)?)?;
        self.mods.get(*found).map(|(id, archive)| (id, *archive))
    }

    /// The path as the game asks for it, moved into the folder of the mod that holds it
    /// (`files\a\b` -> `mods\<id>\files\a\b`), or into the archive's name, which is no folder
    /// on the disk (`mods\<id>.zip\files\a\b`: `archive_entry` reads it); `None` when no mod
    /// holds it. The separators the game used stay.
    pub fn moved(&self, path: &[u8]) -> Option<Vec<u8>> {
        let (holder, archive) = self.held(path)?;
        let ending = if archive { ARCHIVE_ENDING } else { "" };
        let mut out = format!("{FOLDER}\\{holder}{ending}\\").into_bytes();
        out.extend_from_slice(path);
        Some(out)
    }
}

/// The mod and the file inside it of a path that `Overlay::moved` put in an archive,
/// `mods\<id>.zip\<path>` (a path of any other kind is `None`).
pub fn archive_entry(moved: &[u8]) -> Option<(&str, &[u8])> {
    let rest = moved.strip_prefix(format!("{FOLDER}\\").as_bytes())?;
    let end = rest.windows(ARCHIVE_ENDING.len() + 1).position(|w| {
        w[..ARCHIVE_ENDING.len()] == *ARCHIVE_ENDING.as_bytes() && w[ARCHIVE_ENDING.len()] == b'\\'
    })?;
    let id = std::str::from_utf8(&rest[..end]).ok()?;
    ModId::new(id).ok()?;
    Some((id, &rest[end + ARCHIVE_ENDING.len() + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    #[test]
    fn a_key_ignores_case_and_the_kind_of_slash() {
        assert_eq!(key(b"Files\\D/Gfx\\X.PCX").unwrap(), "files/d/gfx/x.pcx");
        assert_eq!(key(b"files\\a b\\x(1).pcx").unwrap(), "files/a b/x(1).pcx");
    }

    #[test]
    fn a_key_refuses_what_the_game_cannot_ask_for() {
        for bad in [
            &b""[..],
            b"\\a",
            b"a\\\\b",
            b"a\\..\\b",
            b"./a",
            b"a:b",
            b"a*b",
            b"a?b",
            b"a|b",
            b"a\"b",
            b"a<b",
            b"caf\xE9",
            b"a\x07",
            b"dir \\x",
            b"x.",
            b" x",
        ] {
            assert!(key(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn a_mod_cannot_hold_the_players_saves() {
        assert_eq!(checked_key("Files/A/x.pcx").unwrap(), "files/a/x.pcx");
        assert!(matches!(
            checked_key("var/rc2k.toml"),
            Err(BadPath::Kept(_))
        ));
        assert!(matches!(
            checked_key("SaveData/replay/r"),
            Err(BadPath::Kept(_))
        ));
        assert!(matches!(
            checked_key("files/a:b"),
            Err(BadPath::Character(_))
        ));
        // Only the first folder counts.
        assert!(checked_key("files/var/x").is_ok());
        assert!(checked_key("variety/x").is_ok());
    }

    #[test]
    fn the_first_mod_in_order_holds_a_file() {
        let a = vec!["files/x.pcx".to_owned(), "files/only_a.pcx".to_owned()];
        let b = vec!["files/x.pcx".to_owned(), "files/only_b.pcx".to_owned()];
        let (ia, ib) = (id("a"), id("b"));
        let overlay = Overlay::new([(&ia, false, a.as_slice()), (&ib, false, b.as_slice())]);
        assert_eq!(overlay.holder(b"FILES\\X.PCX"), Some(&ia));
        assert_eq!(overlay.holder(b"files\\only_b.pcx"), Some(&ib));
        assert_eq!(overlay.holder(b"files\\other.pcx"), None);
        let swapped = Overlay::new([(&ib, false, b.as_slice()), (&ia, false, a.as_slice())]);
        assert_eq!(swapped.holder(b"files\\x.pcx"), Some(&ib));
    }

    #[test]
    fn a_path_moves_into_its_mods_folder() {
        let keys = vec!["files/x.pcx".to_owned()];
        let m = id("m");
        let overlay = Overlay::new([(&m, false, keys.as_slice())]);
        assert_eq!(
            overlay.moved(b"Files\\X.pcx").unwrap(),
            b"mods\\m\\Files\\X.pcx"
        );
        assert_eq!(overlay.moved(b"files\\y.pcx"), None);
        assert!(!overlay.is_empty());
    }

    #[test]
    fn an_archives_file_moves_into_its_archive() {
        let keys = vec!["files/x.pcx".to_owned()];
        let m = id("m");
        let overlay = Overlay::new([(&m, true, keys.as_slice())]);
        let moved = overlay.moved(b"Files\\X.pcx").unwrap();
        assert_eq!(moved, b"mods\\m.zip\\Files\\X.pcx");
        assert_eq!(archive_entry(&moved), Some(("m", &b"Files\\X.pcx"[..])));
    }

    #[test]
    fn only_a_moved_path_is_an_archives() {
        assert_eq!(archive_entry(b"mods\\m\\files\\x"), None);
        assert_eq!(archive_entry(b"files\\x.zip\\y"), None);
        assert_eq!(archive_entry(b"mods\\M.zip\\files"), None);
        assert_eq!(archive_entry(b"mods\\.zip\\files"), None);
        assert_eq!(archive_entry(b"mods\\m.zip"), None);
    }

    #[test]
    fn no_mods_replace_nothing() {
        let overlay = Overlay::default();
        assert!(overlay.is_empty());
        assert_eq!(overlay.moved(b"files\\x"), None);
    }
}
