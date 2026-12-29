//! Reading and writing files. The game names its files as a 1999 Windows program does, with
//! backslashes and without regard to case; this module turns such a name into a real path on the
//! system it runs on (`resolve_path`) and offers the ways the game reads a file: whole, packed
//! (`read_packed_file`), or through a small buffered stream.

pub(crate) mod capped_read;
pub(crate) mod close_stream;
pub(crate) mod copy_file;
pub(crate) mod damaged_data;
pub(crate) mod directories;
pub(crate) mod drive_free_space_kb;
pub(crate) mod drive_type;
pub(crate) mod file_exists;
pub(crate) mod file_size;
pub(crate) mod handle;
pub(crate) mod instance;
pub(crate) mod mod_overlay;
pub(crate) mod numbered_path;
pub(crate) mod open_stream;
pub(crate) mod read_ahead;
pub(crate) mod read_file;
pub(crate) mod read_first_match;
pub(crate) mod read_level_file;
mod read_packed_file;
pub(crate) mod read_stream_block;
pub(crate) mod read_stream_byte;
pub(crate) mod read_whole_file;
#[cfg(unix)]
pub(crate) mod redirect;
pub(crate) mod resolve_path;
pub(crate) mod scratch;
pub(crate) mod search;
pub(crate) mod stream;
pub(crate) mod swap_missing_extension;
pub(crate) mod write_file;

pub(crate) mod write_stream_block;

pub use rc2k_core::files::ansi::{ansi_bytes, ansi_text};

/// A failed file job in the log: what the game was doing (`job`), the file (`path`, without its
/// NUL) and the step and the system's reason it stopped at.
pub fn log_failure(job: &str, path: &[u8], failure: &rc2k_core::files::io::IoFailure) {
    crate::program_log::log(&format!("files: {job} \"{}\": {failure}", ansi_text(path)));
}

/// The text in `bytes` up to its NUL (not included); a text with no NUL in them is refused.
pub fn cstring_in(bytes: &[u8]) -> Result<Vec<u8>, crate::errors::BadInput> {
    match bytes.iter().position(|&b| b == 0) {
        Some(end) => Ok(bytes[..end].to_vec()),
        None => Err(crate::errors::BadInput(
            "a text with no end in its allocation",
        )),
    }
}

/// A path in the game's bytes (no NUL) as a `PathBuf`: the one place a game path becomes the
/// system's. A numbered instance (`--instance`) finds its `var` and `savedata` folders under
/// `instances/<n>/` (`instance::path`).
pub fn host_path(path: &[u8]) -> std::path::PathBuf {
    match instance::path(path) {
        Some(own) => host_path_of(&own),
        None => host_path_of(path),
    }
}

/// The whole file the game opens as `resolved` (a path from `resolve_path`, without its NUL):
/// out of the mod's archive when a mod in force holds it there, else from the disk.
pub fn read_game_file(resolved: &[u8]) -> Result<Vec<u8>, String> {
    match crate::mods::read_archived(resolved) {
        Some(inside) => inside,
        None => std::fs::read(host_path(resolved)).map_err(|e| e.to_string()),
    }
}

/// Whether `e` says that no file answers to the path (none of that name, or a part of the path
/// that is no folder), as against a file that is there and could not be opened or read.
pub fn is_no_such_file(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

/// Where `resolved` is, for a log line or a message: the disk path, or the archive's path
/// inside it for a file in a mod's archive.
pub fn shown_path(resolved: &[u8]) -> String {
    if crate::mods::read_archived_is(resolved) {
        ansi_text(resolved)
    } else {
        host_path(resolved).to_string_lossy().into_owned()
    }
}

/// `host_path` for a path held as text (the installer's): the same conversion.
pub fn host_path_text(path: &str) -> std::path::PathBuf {
    host_path(&ansi_bytes(path))
}

/// `host_path` for a path the instance does not redirect (the folder's own).
pub fn shared_host_path(path: &[u8]) -> std::path::PathBuf {
    host_path_of(path)
}

/// A path in the game's bytes as the system's, as read on Windows.
#[cfg(windows)]
fn host_path_of(path: &[u8]) -> std::path::PathBuf {
    std::path::PathBuf::from(ansi_text(path))
}

/// A path in the game's bytes (no NUL) as a `PathBuf`: the one place a game path becomes
/// the system's. On Unix as Windows read it: `\` a separator as `/` is, a drive
/// letter (`c:`) the root, and each name found in its folder without regard to case (the
/// game's files are named in any case); a name that is not there (a file to be made) is
/// kept as written.
#[cfg(unix)]
fn host_path_of(path: &[u8]) -> std::path::PathBuf {
    use std::path::PathBuf;
    let text = redirect::apply(ansi_text(path).replace('\\', "/"));
    let bytes = text.as_bytes();
    let text = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        format!("/{}", text[2..].trim_start_matches('/'))
    } else {
        text
    };
    let mut at = if text.starts_with('/') {
        PathBuf::from("/")
    } else {
        PathBuf::new()
    };
    for name in text.split('/').filter(|n| !n.is_empty()) {
        at = find_in(&at, name);
    }
    if text.ends_with('/') {
        at.push("");
    }
    at
}

/// `name` in `folder` as the disk spells it, without regard to case: the path of the entry that
/// is there, else `name` as written (a file to be made). `.` and `..` are kept.
#[cfg(unix)]
pub fn find_in(folder: &std::path::Path, name: &str) -> std::path::PathBuf {
    if name == "." || name == ".." {
        return folder.join(name);
    }
    // A name the folder's listing already holds is taken from it: one lookup for every later
    // file of the folder (a listing and a stat each cost far more than the lookup on the
    // browser's file storage).
    if let Some(real) = folder_names::known(folder, name) {
        return folder.join(real);
    }
    let exact = folder.join(name);
    if exact.symlink_metadata().is_ok() {
        return exact;
    }
    match folder_names::found_in(folder, name) {
        Some(real) => folder.join(real),
        None => exact,
    }
}

/// `name` in `folder`: where the system's names do not depend on case, as written.
#[cfg(windows)]
pub fn find_in(folder: &std::path::Path, name: &str) -> std::path::PathBuf {
    folder.join(name)
}

/// The names of the folders the game's paths went through, as they are written on the disk, for
/// finding a name without regard to its case. A folder is listed when a name is not found as
/// written, and the names of its listing are found without touching the disk again. A name
/// made after the listing is not in it: it is found as written, or, in another case, by
/// listing the folder again.
#[cfg(unix)]
mod folder_names {
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// Each listed folder: its names by their lower-case spelling.
    static LISTED: Mutex<Option<HashMap<PathBuf, HashMap<String, OsString>>>> = Mutex::new(None);

    fn listed()
    -> std::sync::MutexGuard<'static, Option<HashMap<PathBuf, HashMap<String, OsString>>>> {
        LISTED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The name in `folder` that is `name` in any case, if the folder was listed and holds it.
    pub fn known(folder: &Path, name: &str) -> Option<OsString> {
        listed()
            .as_ref()?
            .get(folder)?
            .get(&name.to_lowercase())
            .cloned()
    }

    /// The name in `folder` that is `name` in any case, the folder listed again for it.
    pub fn found_in(folder: &Path, name: &str) -> Option<OsString> {
        let list = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let mut names = HashMap::new();
        for entry in std::fs::read_dir(list).ok()?.flatten() {
            let n = entry.file_name();
            if let Some(text) = n.to_str() {
                names.entry(text.to_lowercase()).or_insert(n);
            }
        }
        let found = names.get(&name.to_lowercase()).cloned();
        listed()
            .get_or_insert_default()
            .insert(folder.to_path_buf(), names);
        found
    }
}

#[cfg(test)]
mod ansi_tests {
    #[cfg(unix)]
    #[test]
    fn host_paths_are_found_without_regard_to_case() {
        let dir = std::env::temp_dir().join(format!("rc2k_paths_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Files/B")).unwrap();
        std::fs::write(dir.join("Files/B/TX1822.PCX"), b"x").unwrap();
        let game = |p: &str| super::ansi_bytes(&format!("{}\\{p}", dir.display()));
        assert_eq!(
            super::host_path(&game("files\\b\\tx1822.pcx")),
            dir.join("Files/B/TX1822.PCX")
        );
        assert_eq!(
            super::host_path(&game("files\\new.txt")),
            dir.join("Files/new.txt")
        );
        // Made after the folder was listed, then asked for in another case.
        std::fs::write(dir.join("Files/B/Late.PCX"), b"x").unwrap();
        assert_eq!(
            super::host_path(&game("files\\b\\late.pcx")),
            dir.join("Files/B/Late.PCX")
        );
        assert_eq!(
            super::host_path(&game("files\\b\\tx1822.pcx")),
            dir.join("Files/B/TX1822.PCX")
        );
        assert_eq!(
            super::host_path(b"c:\\tmp"),
            std::path::PathBuf::from("/tmp")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

pub mod state {

    /// The path of the last file opened or searched for, or none (the fatal-error report names
    /// it).
    static LAST_FILE_PATH: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

    /// Set to `path` (without its NUL), or to none. A thread that reads ahead leaves it alone: the
    /// path is the game's own last file.
    pub fn set_last_file_path(path: Option<&[u8]>) {
        if crate::files::read_ahead::is_reader() {
            return;
        }
        *LAST_FILE_PATH
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = path.map(<[u8]>::to_vec);
    }

    pub fn last_file_path() -> Option<Vec<u8>> {
        LAST_FILE_PATH
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    /// How the game is installed (0 .. 3), as the installer's record says; `resolve_path` looks at
    /// it.
    pub static MEDIA_MODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    /// The base directory (0x100 bytes) and, after it, the locale directory (0x100 bytes):
    /// strings, empty at the start.
    pub const DIRECTORIES_LEN: usize = 0x200;
    pub static DIRECTORIES: crate::memory::session::Bytes<DIRECTORIES_LEN> =
        crate::memory::session::Bytes::new([0; DIRECTORIES_LEN]);
    /// The second base directory: an empty text, never written (the installer's calls borrow it
    /// for as long as they run).
    pub static SECOND_BASE: crate::memory::session::Bytes<1> =
        crate::memory::session::Bytes::new(*b"\0");
    /// The room of the packed copy's path.
    pub const PACKED_PATH_LEN: usize = 0x103;
    /// The numbered paths (0x100 bytes) and, after them, the resolved paths of a thread without a
    /// slot (0x100 bytes).
    pub const PATHS_LEN: usize = 0x200;
    pub static PATHS: crate::memory::session::Bytes<PATHS_LEN> =
        crate::memory::session::Bytes::new([0; PATHS_LEN]);

    /// A directory's room (`DIRECTORIES` holds the two).
    pub const DIRECTORY_LEN: u32 = 0x100;

    /// Directory `n`'s first byte (0 base, 1 locale).
    pub fn directory_byte(n: usize) -> u8 {
        DIRECTORIES.get(n * DIRECTORY_LEN as usize)
    }

    /// Whether directory `n` holds a text (its first byte is not the NUL).
    pub fn directory_is_set(n: usize) -> bool {
        directory_byte(n) != 0
    }

    pub fn set_directory_byte(n: usize, byte: u8) {
        DIRECTORIES.set(n * DIRECTORY_LEN as usize, byte);
    }

    /// Writes `text` from the start of directory `n` (and a NUL after it when `nul`); a text
    /// that does not fit in the room is refused.
    pub fn write_directory(
        n: usize,
        text: &[u8],
        nul: bool,
        what: &str,
    ) -> Result<(), crate::errors::BadInput> {
        let room = DIRECTORY_LEN as usize;
        if text.len() + usize::from(nul) > room {
            return Err(crate::errors::BadInput("a directory text past its room"));
        }
        DIRECTORIES.write_at(n * room, text, what)?;
        if nul {
            DIRECTORIES.write_at(n * room + text.len(), &[0], what)?;
        }
        Ok(())
    }

    /// Directory `n`'s text (0 base, 1 locale), up to its NUL (a text with no NUL in its room is
    /// refused).
    pub fn directory_text(n: usize, what: &str) -> Result<Vec<u8>, crate::errors::BadInput> {
        let room = DIRECTORY_LEN as usize;
        let bytes = DIRECTORIES.read_at(n * room, room, what)?;
        let end = bytes
            .iter()
            .position(|&b| b == 0)
            .ok_or(crate::errors::BadInput(
                "a directory without its end in its room",
            ))?;
        Ok(bytes[..end].to_vec())
    }
}
