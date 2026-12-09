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

/// The most characters of a refused path a message quotes: longer than any path the game's own
/// buffer takes.
const MOST_PATH_QUOTED: usize = 300;

impl std::fmt::Display for BadPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The path is a mod's own text (a file's name can hold a line break): quoted escaped.
        let (BadPath::Character(path) | BadPath::Kept(path)) = self;
        let path = super::clip_to(path, MOST_PATH_QUOTED);
        match self {
            BadPath::Character(_) => write!(
                f,
                "the file {path} has a character a game file name cannot have \
                 (letters, digits, space and ._-+=,()[]!#$&'@~ only)"
            ),
            BadPath::Kept(_) => write!(
                f,
                "the file {path} is in a folder of the player's own saves and settings, \
                 which a mod cannot replace"
            ),
        }
    }
}

/// Windows' device names that are whole words: the console, the printer, the auxiliary device,
/// the null device, and the console's input and output.
const DEVICE_WORDS: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];

/// Windows' device names that take a digit after them (`com0` to `com9`, `lpt0` to `lpt9`).
const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];

/// Whether a file name (or a folder's) is one of Windows' device names, with or without an
/// extension (`con`, `nul.txt`, `COM1`, `conout$`): writing such a file there writes to the
/// device. Windows drops the spaces between such a name and its extension (`nul .txt`), and
/// counts `com0` and `lpt0` among them.
pub fn is_device_name(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_lowercase();
    DEVICE_WORDS.contains(&stem.as_str())
        || NUMBERED_DEVICES.iter().any(|device| {
            stem.strip_prefix(device)
                .is_some_and(|rest| matches!(rest.as_bytes(), [b'0'..=b'9']))
        })
}

/// The name a path is looked up by: ASCII lower case, `/` for `\`. `None` for a name with
/// anything the game cannot ask for: a non-ASCII or control character, one of Windows' `: * ? " < > |`,
/// an empty part, `.` or `..`, a Windows device name.
pub fn key(path: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(path.len());
    for part in path.split(|&b| b == b'\\' || b == b'/') {
        if part.is_empty() || part == b"." || part == b".." {
            return None;
        }
        if std::str::from_utf8(part).is_ok_and(is_device_name) {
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

/// A mod as the overlay takes it.
pub struct Held<'a> {
    pub id: &'a ModId,
    /// Whether the mod is an archive.
    pub archive: bool,
    /// The keys of its files.
    pub keys: &'a [String],
    /// The files that stand in for others while a setting has a value: the key each stands for
    /// and the folder it is in (a key, `variants/night`); the file is `<folder>/<key>`. They
    /// are looked at before the mod's own files of the same keys.
    pub variants: Vec<(String, &'a str)>,
    /// The game's files the mod's added models and pictures stand for: the key the game asks
    /// for and the key of the mod's file that is read instead (`mods::added::Assets::aliases_of`).
    pub aliases: Vec<(String, String)>,
    /// The folder of the mods folder the mod's own folder is in, `/` between its parts: none
    /// for a mod of the player's own (`mods\<id>`), `.received/<host>` for one a host sent for
    /// a network game.
    pub under: &'a str,
}

impl<'a> Held<'a> {
    /// A mod whose files all stand for themselves.
    pub fn plain(id: &'a ModId, archive: bool, keys: &'a [String]) -> Held<'a> {
        Held {
            id,
            archive,
            keys,
            variants: Vec::new(),
            aliases: Vec::new(),
            under: "",
        }
    }
}

/// The files of the mods in force, by key, each with the mod that holds it.
#[derive(Clone, Debug, Default)]
pub struct Overlay {
    /// Each mod, whether it is an archive and the folder it is in (`Held::under`).
    mods: Vec<(ModId, bool, String)>,
    /// The folders files of the mods stand in instead of the mod's own: the first is none.
    folders: Vec<String>,
    /// The mod (a place in `mods`) and folder (a place in `folders`) of each key.
    files: HashMap<String, (usize, usize)>,
    /// The key of the mod's own file read for a key the game asks for (an added model or picture).
    aliases: HashMap<String, String>,
}

impl Overlay {
    /// The overlay of `mods` in order, each with whether it is an archive and the keys of its
    /// files.
    pub fn new<'a>(mods: impl IntoIterator<Item = (&'a ModId, bool, &'a [String])>) -> Overlay {
        Overlay::with_variants(
            mods.into_iter()
                .map(|(id, archive, keys)| Held::plain(id, archive, keys)),
        )
    }

    /// The overlay of `mods` in order. Of two files for a key the first counts: a mod's variants
    /// before its own files, an earlier mod before a later one.
    pub fn with_variants<'a>(mods: impl IntoIterator<Item = Held<'a>>) -> Overlay {
        let mut overlay = Overlay {
            folders: vec![String::new()],
            ..Overlay::default()
        };
        for (n, held) in mods.into_iter().enumerate() {
            overlay
                .mods
                .push((held.id.clone(), held.archive, held.under.to_owned()));
            for (key, folder) in &held.variants {
                let place = match overlay.folders.iter().position(|f| f == folder) {
                    Some(place) => place,
                    None => {
                        overlay.folders.push((*folder).to_owned());
                        overlay.folders.len() - 1
                    }
                };
                overlay.files.entry(key.clone()).or_insert((n, place));
            }
            for key in held.keys {
                overlay.files.entry(key.clone()).or_insert((n, 0));
            }
            for (asked, target) in &held.aliases {
                overlay.files.entry(asked.clone()).or_insert((n, 0));
                overlay.aliases.insert(asked.clone(), target.clone());
            }
        }
        overlay
    }

    /// The folders (`mod_path`) of the mods in force that are folders on the disk and not
    /// archives, in the order of the mods.
    pub fn loose_folders(&self) -> Vec<String> {
        self.mods
            .iter()
            .filter(|(_, archive, _)| !archive)
            .map(|(id, archive, under)| mod_path(under, id.as_str(), *archive))
            .collect()
    }

    /// Whether no file is replaced (the usual case, which asks nothing of a lookup).
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The mod whose file stands for the game's `path`, if one does.
    pub fn holder(&self, path: &[u8]) -> Option<&ModId> {
        self.held(path).map(|(id, _, _)| id)
    }

    /// The place in the order of the mods of the mod that holds `path` (0 is the first, which
    /// wins over the later ones); `None` when no mod holds it, so the game's own file stands.
    pub fn rank(&self, path: &[u8]) -> Option<usize> {
        let (n, _) = self.files.get(&key(path)?)?;
        Some(*n)
    }

    fn held(&self, path: &[u8]) -> Option<(&ModId, bool, &str)> {
        let (id, archive, folder, _) = self.held_in(path)?;
        Some((id, archive, folder))
    }

    fn held_in(&self, path: &[u8]) -> Option<(&ModId, bool, &str, &str)> {
        if self.files.is_empty() {
            return None;
        }
        let (n, folder) = self.files.get(&key(path)?)?;
        let (id, archive, under) = self.mods.get(*n)?;
        Some((id, *archive, self.folders.get(*folder)?, under))
    }

    /// The path as the game asks for it, moved into the folder of the mod that holds it
    /// (`files\a\b` -> `mods\<id>\files\a\b`; a file of a variant: `mods\<id>\<folder>\files\a\b`),
    /// or into the archive's name, which is no folder
    /// on the disk (`mods\<id>.zip\files\a\b`: `archive_entry` reads it); `None` when no mod
    /// holds it. The separators the game used stay.
    pub fn moved(&self, path: &[u8]) -> Option<Vec<u8>> {
        let (holder, archive, folder, under) = self.held_in(path)?;
        let mut out = mod_path(under, holder.as_str(), archive).into_bytes();
        if !folder.is_empty() {
            out.extend(folder.replace('/', "\\").bytes());
            out.push(b'\\');
        }
        match self.aliases.get(&key(path)?) {
            Some(target) => out.extend(target.replace('/', "\\").bytes()),
            None => out.extend_from_slice(path),
        }
        Some(out)
    }
}

/// Where a mod is, as a path from the game's folder ending with `\`: `mods\<id>\`, with its
/// folder (`under`, `/` between its parts) before the id and the archive's ending after it.
pub fn mod_path(under: &str, id: &str, archive: bool) -> String {
    let ending = if archive { ARCHIVE_ENDING } else { "" };
    let under = if under.is_empty() {
        String::new()
    } else {
        format!("{}\\", under.replace('/', "\\"))
    };
    format!("{FOLDER}\\{under}{id}{ending}\\")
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
    fn windows_device_names_are_not_file_names() {
        for bad in [
            "files/con",
            "files/NUL.txt",
            "aux",
            "files\\com1.pcx",
            "files/Lpt9",
            "prn.a.b",
            "files/con .txt",
            "files/nul  .x",
            "files/CONIN$",
            "files/conout$.txt",
            "files/com0",
            "files/lpt0.pcx",
            "aux .a",
            "files/nul .txt",
            "files/con  .a.b",
            "files/LPT0.pcx",
            "files/conin$",
            "files/CONOUT$.txt",
            "con /x.pcx",
        ] {
            assert_eq!(key(bad.as_bytes()), None, "{bad}");
        }
        for good in [
            "files/com",
            "files/com10",
            "files/con x.pcx",
            "files/conin",
            "files/console.pcx",
            "files/xcon",
            "com",
        ] {
            assert!(key(good.as_bytes()).is_some(), "{good}");
        }
    }

    #[test]
    fn a_files_rank_is_its_mods_place() {
        let (ia, ib) = (ModId::new("a").unwrap(), ModId::new("b").unwrap());
        let a = vec!["files/x.pcx".to_owned()];
        let b = vec!["files/x.pcx".to_owned(), "files/y.png".to_owned()];
        let overlay = Overlay::new([(&ia, false, a.as_slice()), (&ib, false, b.as_slice())]);
        assert_eq!(overlay.rank(b"files\\X.pcx"), Some(0));
        assert_eq!(overlay.rank(b"files\\y.png"), Some(1));
        assert_eq!(overlay.rank(b"files\\z.png"), None);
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
    fn a_mod_a_host_sent_is_in_the_folder_of_that_host() {
        let keys = vec!["files/x.pcx".to_owned(), "files/y.pcx".to_owned()];
        let m = id("m");
        let overlay = Overlay::with_variants([Held {
            under: ".received/h0123",
            variants: vec![("files/y.pcx".to_owned(), "v/night")],
            ..Held::plain(&m, false, keys.as_slice())
        }]);
        assert_eq!(
            overlay.moved(b"files\\x.pcx").unwrap(),
            b"mods\\.received\\h0123\\m\\files\\x.pcx"
        );
        assert_eq!(
            overlay.moved(b"files\\y.pcx").unwrap(),
            b"mods\\.received\\h0123\\m\\v\\night\\files\\y.pcx"
        );
    }

    #[test]
    fn an_alias_reads_the_mods_own_file_for_a_game_key() {
        let m = id("m");
        let keys = vec!["models/post.ro3".to_owned()];
        let overlay = Overlay::with_variants([Held {
            id: &m,
            archive: false,
            keys: keys.as_slice(),
            variants: Vec::new(),
            aliases: vec![(
                "files/s/extr/obj0800.ro3".to_owned(),
                "models/post.ro3".to_owned(),
            )],
            under: "",
        }]);
        assert_eq!(
            overlay.moved(b"Files\\S\\Extr\\OBJ0800.RO3").unwrap(),
            b"mods\\m\\models\\post.ro3"
        );
        assert_eq!(overlay.holder(b"files\\s\\extr\\obj0800.ro3"), Some(&m));
        assert_eq!(overlay.moved(b"files\\s\\extr\\obj0801.ro3"), None);
    }

    #[test]
    fn a_variants_file_stands_in_for_the_mods_own_and_moves_into_its_folder() {
        let keys = vec!["files/x.pcx".to_owned(), "files/y.pcx".to_owned()];
        let (m, other) = (id("m"), id("other"));
        let theirs = vec!["files/x.pcx".to_owned()];
        let held = || {
            [
                Held {
                    id: &m,
                    archive: false,
                    keys: keys.as_slice(),
                    variants: vec![("files/x.pcx".to_owned(), "v/night")],
                    aliases: Vec::new(),
                    under: "",
                },
                Held::plain(&other, false, theirs.as_slice()),
            ]
        };
        let overlay = Overlay::with_variants(held());
        assert_eq!(
            overlay.moved(b"Files\\X.pcx").unwrap(),
            b"mods\\m\\v\\night\\Files\\X.pcx"
        );
        // A key the variant does not hold is the mod's own.
        assert_eq!(
            overlay.moved(b"files\\y.pcx").unwrap(),
            b"mods\\m\\files\\y.pcx"
        );
        assert_eq!(overlay.holder(b"files\\x.pcx"), Some(&m));
        // With none in force the mod's own file is the one.
        let plain = Overlay::with_variants([Held::plain(&m, false, keys.as_slice())]);
        assert_eq!(
            plain.moved(b"files\\x.pcx").unwrap(),
            b"mods\\m\\files\\x.pcx"
        );
        // In an archive the folder is inside it.
        let zipped = Overlay::with_variants([Held {
            archive: true,
            ..held().into_iter().next().unwrap()
        }]);
        let moved = zipped.moved(b"files\\x.pcx").unwrap();
        assert_eq!(
            archive_entry(&moved),
            Some(("m", &b"v\\night\\files\\x.pcx"[..]))
        );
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
