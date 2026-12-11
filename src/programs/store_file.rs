//! The file of a mod program's own store (`rc2k_core::programs::store`): `var\mods\<mod id>\
//! program.rc2m`, written whole or not at all, and never named by the program. A file that does
//! not read back is refused with its reason and left as it is: the program is not started on an
//! empty store in its place.

use rc2k_core::mods::id::ModId;
use rc2k_core::programs::store::{ModStore, SharedStore};
use std::path::PathBuf;

/// The folder of the mods' own data, as the game's path to it.
const FOLDER: &str = "var\\mods";
/// The store's file name.
const FILE: &str = "program.rc2m";

/// Where the store of one mod is kept.
pub(crate) struct StoreFile {
    path: PathBuf,
}

impl StoreFile {
    /// The store file of the mod `mod_id` in the game's folders.
    pub(crate) fn of(mod_id: &str) -> Result<Self, String> {
        let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
        let mut path = crate::files::host_path(FOLDER.as_bytes());
        path.push(id.to_string());
        path.push(FILE);
        Ok(Self { path })
    }

    /// The store at `path` (tests).
    #[cfg(test)]
    pub(crate) fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// The store the file holds: empty when there is no file. Refused, with the reason and the
    /// file's name, when it cannot be read or is not a store.
    pub(crate) fn open(&self) -> Result<SharedStore, String> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(SharedStore::new(ModStore::new()));
            }
            Err(e) => return Err(format!("{}: {e}", self.path.display())),
        };
        ModStore::from_bytes(&bytes)
            .map(SharedStore::new)
            .map_err(|why| {
                format!(
                    "its saved data ({}) cannot be used: {why}. The file is left as it is; take it away to start the mod's data afresh",
                    self.path.display()
                )
            })
    }

    /// The store written, when the file is behind it.
    pub(crate) fn save(&self, store: &SharedStore) -> Result<(), String> {
        let bytes = {
            let mut store = store.lock();
            if !store.is_unsaved() {
                return Ok(());
            }
            store.saved();
            store.to_bytes()
        };
        let fail = |e: std::io::Error| format!("{}: {e}", self.path.display());
        let folder = self.path.parent().ok_or("the store file has no folder")?;
        std::fs::create_dir_all(folder).map_err(fail)?;
        crate::files::write_file::write_whole_atomic(&self.path, &bytes).map_err(|e| {
            // Still behind the store: the next call tries again.
            store.lock().mark_unsaved();
            fail(e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_store_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_store_is_written_read_back_and_a_damaged_file_is_refused() {
        let dir = folder("file");
        let file = StoreFile::at(dir.join("mod").join(FILE));
        assert!(file.open().unwrap().lock().is_empty());
        let shared = SharedStore::new(ModStore::new());
        {
            let mut store = shared.lock();
            store.begin_call();
            store.put(b"money", b"20000").unwrap();
            store.commit();
        }
        file.save(&shared).unwrap();
        let back = file.open().unwrap();
        assert_eq!(back.lock().get(b"money"), Ok(&b"20000"[..]));
        // Damaged: refused, and left as it is.
        let mut bytes = std::fs::read(&file.path).unwrap();
        bytes[13] ^= 1;
        std::fs::write(&file.path, &bytes).unwrap();
        let why = file.open().unwrap_err();
        assert!(why.contains("damaged") && why.contains(FILE), "{why}");
        assert_eq!(std::fs::read(&file.path).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mod_name_that_is_not_one_has_no_store() {
        assert!(StoreFile::of("../x").is_err());
    }
}
