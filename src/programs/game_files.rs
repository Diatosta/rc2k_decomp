//! The game's files as a program's host reads them: the same as the game would open them, a mod's
//! file in force before the game's own (`files::resolve_for_read`), read whole from the disk or out
//! of the mod's archive. Only the host's allow-list decides which keys come here.

use rc2k_core::programs::host::{FileError, Files};

/// The files of the game and of the mods in force.
pub struct GameFiles;

impl Files for GameFiles {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        let game_path = key.replace('/', "\\");
        let resolved = crate::files::resolve_path::resolve_for_read(game_path.as_bytes())
            .map_err(|_| FileError::NotFound)?;
        // A file on the disk is measured before it is read.
        if !crate::mods::read_archived_is(&resolved) {
            let meta = std::fs::metadata(crate::files::host_path(&resolved))
                .map_err(|_| FileError::NotFound)?;
            if !meta.is_file() {
                return Err(FileError::NotFound);
            }
            if meta.len() > most {
                return Err(FileError::TooBig);
            }
        }
        let bytes = crate::files::read_game_file(&resolved).map_err(|_| FileError::NotFound)?;
        if bytes.len() as u64 > most {
            return Err(FileError::TooBig);
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::mods::id::ModId;
    use rc2k_core::mods::overlay::Overlay;

    const KEY: &str = "files/levels/level41/localdat";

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
        write("mods/demo/files/levels/level41/localdat", b"the mod's");
        let base = format!("{}/", root.display());
        let before = crate::files::state::directory_text(0, "test").unwrap();
        crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
        let demo = ModId::new("demo").unwrap();
        let held = [KEY.to_owned()];
        crate::files::mod_overlay::set(Overlay::new([(&demo, false, &held[..])]));

        let mut files = GameFiles;
        let mine = files.load(KEY, 1 << 20);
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
    }
}
