//! The game's files as a program's host reads them: the same as the game would open them, a mod's
//! file in force before the game's own (`files::resolve_for_read`), read whole from the disk or out
//! of the mod's archive. Only the host's allow-list decides which keys come here.

use rc2k_core::files::packed;
use rc2k_core::programs::host::{FileError, Files};

/// The files of the game and of the mods in force.
pub struct GameFiles;

impl Files for GameFiles {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        match load_whole(key, most) {
            // A stage's course that is not in a source folder is the game's packed copy, as the
            // loader finds it.
            Err(FileError::NotFound) => match packed_copy(key) {
                Some(packed) => load_unpacked(&packed, most),
                None => Err(FileError::NotFound),
            },
            other => other,
        }
    }
}

/// The files a mod's interface program reads: its own `programs/` files from its own mod only, any
/// other allowed key as the game would open it.
pub struct ModFiles {
    own: crate::mods::OwnReader,
}

impl ModFiles {
    pub fn new(own: crate::mods::OwnReader) -> Self {
        Self { own }
    }
}

impl Files for ModFiles {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if !key.starts_with(OWN_FOLDER) {
            return GameFiles.load(key, most);
        }
        let bytes = (self.own)(key).map_err(own_error)?;
        if bytes.len() as u64 > most {
            return Err(FileError::TooBig);
        }
        Ok(bytes)
    }
}

/// A failed read of a mod's own file as the program's host takes it: only a file the mod does not
/// have is "not found"; any other failure keeps its reason and ends the program's call.
pub(crate) fn own_error(e: crate::mods::OwnError) -> FileError {
    match e {
        crate::mods::OwnError::NotThere => FileError::NotFound,
        crate::mods::OwnError::Failed(why) => FileError::Failed(why),
    }
}

/// The folder of a mod's own program files.
pub const OWN_FOLDER: &str = "programs/";

/// The whole file the game would open as `key`. Only a path no file answers to is "not found"; a
/// file that is there and cannot be read fails with its reason.
fn load_whole(key: &str, most: u64) -> Result<Vec<u8>, FileError> {
    let game_path = key.replace('/', "\\");
    let resolved = crate::files::resolve_path::resolve_for_read(game_path.as_bytes())
        .map_err(|e| FileError::Failed(e.0.to_owned()))?;
    let failed = |why: &dyn std::fmt::Display| {
        FileError::Failed(format!("{}: {why}", crate::files::shown_path(&resolved)))
    };
    // A file on the disk is measured before it is read.
    if !crate::mods::read_archived_is(&resolved) {
        let meta = match std::fs::metadata(crate::files::host_path(&resolved)) {
            Ok(meta) => meta,
            Err(e) if crate::files::is_no_such_file(&e) => return Err(FileError::NotFound),
            Err(e) => return Err(failed(&e)),
        };
        if !meta.is_file() {
            return Err(FileError::NotFound);
        }
        if meta.len() > most {
            return Err(FileError::TooBig);
        }
    }
    let bytes = crate::files::read_game_file(&resolved).map_err(|e| failed(&e))?;
    if bytes.len() as u64 > most {
        return Err(FileError::TooBig);
    }
    Ok(bytes)
}

/// The key of the packed copy of a stage's course in the source folder (`srclvls/level41/cdat00c`):
/// the game's own file under `files/levels`.
fn packed_copy(key: &str) -> Option<String> {
    let rest = key.strip_prefix("srclvls/")?;
    rest.ends_with("/cdat00c")
        .then(|| format!("files/levels/{rest}.sq"))
}

/// The packed file `key` unpacked. The packed file says how many dwords it unpacks to, which is
/// checked against `most` before the room for them is made.
fn load_unpacked(key: &str, most: u64) -> Result<Vec<u8>, FileError> {
    unpacked(&load_whole(key, most)?, key, most)
}

/// The packed file `packed` (read from `key`) unpacked, as `load_unpacked` does it: at most
/// `most` bytes.
pub fn unpacked(packed: &[u8], key: &str, most: u64) -> Result<Vec<u8>, FileError> {
    let corrupt = |e: rc2k_core::Invalid| {
        FileError::Failed(format!("the packed file {key} is damaged: {}", e.0))
    };
    let header = packed.get(..0x10).ok_or(FileError::NotFound)?;
    if u32::from_le_bytes([header[0], header[1], header[2], header[3]]) != packed::MAGIC {
        return Err(FileError::NotFound);
    }
    let dwords = u64::from(u32::from_le_bytes([
        header[0xC],
        header[0xD],
        header[0xE],
        header[0xF],
    ]));
    let unpacked = dwords * 4 + (packed.len() as u64 & 3);
    if unpacked > most {
        return Err(FileError::TooBig);
    }
    // Room for the output and, after it, the packed stream the unpacking moves to the end.
    let room = usize::try_from(unpacked)
        .ok()
        .and_then(|n| n.checked_add(packed.len()))
        .and_then(|n| n.checked_add(0x10))
        .ok_or(FileError::TooBig)?;
    let mut buffer = vec![0u8; room];
    buffer[..packed.len()].copy_from_slice(packed);
    let written = packed::unpack(&mut buffer, packed.len()).map_err(corrupt)?;
    buffer.truncate(written);
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program's own `programs/` files come from its own mod's reader, measured against what it
    /// may read, and never from the game's files in force.
    #[test]
    fn a_programs_own_files_come_from_its_own_reader() {
        let mut files = ModFiles::new(Box::new(|key| {
            if key == "programs/data" {
                Ok(vec![1, 2, 3])
            } else {
                Err(crate::mods::OwnError::NotThere)
            }
        }));
        assert_eq!(files.load("programs/data", 10), Ok(vec![1, 2, 3]));
        assert_eq!(files.load("programs/data", 2), Err(FileError::TooBig));
        assert_eq!(files.load("programs/other", 10), Err(FileError::NotFound));
    }

    /// A failed read of the program's own file keeps its reason: it is never "not found".
    #[test]
    fn an_own_file_that_cannot_be_read_fails_with_its_reason() {
        let mut files = ModFiles::new(Box::new(|_| {
            Err(crate::mods::OwnError::Failed("joins.toml: no leave".into()))
        }));
        assert_eq!(
            files.load("programs/joins.toml", 10),
            Err(FileError::Failed("joins.toml: no leave".into()))
        );
    }
    use rc2k_core::mods::id::ModId;
    use rc2k_core::mods::overlay::Overlay;

    const KEY: &str = "files/levels/level41/localdat";

    /// A packed file ("SQSL") of one dword: the code 1111 and the 32 bits of `value`.
    fn packed_dword(value: u32) -> Vec<u8> {
        let mut file = Vec::new();
        for word in [packed::MAGIC, 0, 0, 1] {
            file.extend_from_slice(&word.to_le_bytes());
        }
        file.extend_from_slice(&(0xF000_0000 | value >> 4).to_le_bytes());
        file.extend_from_slice(&((value & 0xF) << 28).to_le_bytes());
        file
    }

    /// A game folder of two stages and a mod that holds one of them, in the files layer's own
    /// state; the layer is put back as it was.
    #[test]
    fn a_mod_file_stands_before_the_games_own_and_a_missing_one_is_not_found() {
        let _lock = crate::test_support::test_lock();
        let root = std::env::current_exe()
            .unwrap()
            .ancestors()
            .nth(3)
            .unwrap()
            .join("programs_game_files");
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, bytes: &[u8]| {
            let at = root.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, bytes).unwrap();
        };
        write(KEY, b"game's own");
        write("files/levels/level42/localdat", b"also the game's");
        write(
            "files/levels/level42/cdat00c.sq",
            &packed_dword(0xDEAD_BEEF),
        );
        write("files/levels/level43/cdat00c.sq", &packed_dword(1));
        write("srclvls/level43/cdat00c", b"the source folder's");
        write("mods/demo/files/levels/level41/localdat", b"the mod's");
        let base = format!("{}/", root.display());
        let before = crate::files::state::directory_text(0, "test").unwrap();
        crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
        let demo = ModId::new("demo").unwrap();
        let held = [KEY.to_owned()];
        crate::files::mod_overlay::set(Overlay::new([(&demo, false, &held[..])]));

        let mut files = GameFiles;
        let mine = files.load(KEY, 1 << 20);
        let packed_only = files.load("srclvls/level42/cdat00c", 1 << 20);
        let packed_too_big = files.load("srclvls/level42/cdat00c", 3);
        let plain_beats_packed = files.load("srclvls/level43/cdat00c", 1 << 20);
        let no_packed_for_prefs = files.load("srclvls/level42/localdat", 1 << 20);
        let theirs = files.load("files/levels/level42/localdat", 1 << 20);
        let none = files.load("files/levels/level43/localdat", 1 << 20);
        let long = files.load(KEY, 4);

        crate::files::mod_overlay::set(Overlay::new([]));
        crate::files::state::write_directory(0, &before, true, "test").unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(mine, Ok(b"the mod's".to_vec()));
        assert_eq!(theirs, Ok(b"also the game's".to_vec()));
        assert_eq!(none, Err(FileError::NotFound));
        assert_eq!(long, Err(FileError::TooBig));
        assert_eq!(packed_only, Ok(0xDEAD_BEEFu32.to_le_bytes().to_vec()));
        assert_eq!(packed_too_big, Err(FileError::TooBig));
        assert_eq!(plain_beats_packed, Ok(b"the source folder's".to_vec()));
        assert_eq!(no_packed_for_prefs, Err(FileError::NotFound));
    }
}
