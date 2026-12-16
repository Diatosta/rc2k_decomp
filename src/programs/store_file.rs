//! The file of a mod program's own store (`rc2k_core::programs::store`): `var\mods\<mod id>\
//! program.rc2m`, written whole or not at all, and never named by the program. A file that does
//! not read back is refused with its reason and left as it is: the program is not started on an
//! empty store in its place.

use rc2k_core::mods::id::ModId;
use rc2k_core::programs::store::{Claim, MAX_FILE_BYTES, ModStore, SharedStore};
use std::path::PathBuf;

/// The folder of the mods' own data, as the game's path to it.
const FOLDER: &str = "var\\mods";
/// The store's file name.
const FILE: &str = "program.rc2m";

/// Where the store of one mod is kept.
pub(crate) struct StoreFile {
    path: PathBuf,
    /// Whether the store is written back. A run that only checks a mod reads the store, so the
    /// program starts on what it kept, and leaves the file as it is.
    written: bool,
}

impl StoreFile {
    /// The store file of the mod `mod_id` in the game's folders.
    pub(crate) fn of(mod_id: &str) -> Result<Self, String> {
        let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
        let mut path = crate::files::host_path(FOLDER.as_bytes());
        path.push(id.to_string());
        path.push(FILE);
        Ok(Self {
            path,
            written: true,
        })
    }

    /// The same store, read and never written back.
    pub(crate) fn never_written(mut self) -> Self {
        self.written = false;
        self
    }

    /// The store at `path` (tests).
    #[cfg(test)]
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            path,
            written: true,
        }
    }

    /// The store the file holds for the mod called `mod_name`: empty when there is no file, and
    /// with whether another mod's name is in it (see `ModStore::claim`; the store is used all the
    /// same, an update that renames the mod keeps its data). Refused, with the reason and the
    /// file's name, when it cannot be read or is not a store.
    pub(crate) fn open(&self, mod_name: &str) -> Result<(SharedStore, Claim), String> {
        let mut store = match crate::files::capped_read::read_capped(&self.path, MAX_FILE_BYTES) {
            Ok(bytes) => ModStore::from_bytes(&bytes).map_err(|why| {
                format!(
                    "its saved data ({}) cannot be used: {why}. The file is left as it is; take it away to start the mod's data afresh",
                    self.path.display()
                )
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => ModStore::new(),
            Err(e) => return Err(format!("{}: {e}", self.path.display())),
        };
        let claim = store.claim(mod_name);
        Ok((SharedStore::new(store), claim))
    }

    /// The store written, when the file is behind it.
    pub(crate) fn save(&self, store: &SharedStore) -> Result<(), String> {
        if !self.written {
            return Ok(());
        }
        let bytes = {
            let mut store = store.lock();
            if !store.is_unsaved() {
                return Ok(());
            }
            store.saved();
            store.to_bytes()
        };
        let written = self
            .path
            .parent()
            .ok_or_else(|| "the store file has no folder".to_owned())
            .and_then(|folder| {
                std::fs::create_dir_all(folder)
                    .and_then(|()| crate::files::write_file::write_whole_atomic(&self.path, &bytes))
                    .map_err(|e| format!("{}: {e}", self.path.display()))
            });
        if written.is_err() {
            // Still behind the store: it is tried again.
            store.lock().mark_unsaved();
        }
        written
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
        assert!(file.open("Mod").unwrap().0.lock().is_empty());
        let shared = SharedStore::new(ModStore::new());
        {
            let mut store = shared.lock();
            store.begin_call();
            store.put(b"score", b"20000").unwrap();
            store.commit();
        }
        file.save(&shared).unwrap();
        let (back, _) = file.open("Mod").unwrap();
        assert_eq!(back.lock().get(b"score"), Ok(&b"20000"[..]));
        // Damaged: refused, and left as it is.
        let mut bytes = std::fs::read(&file.path).unwrap();
        bytes[13] ^= 1;
        std::fs::write(&file.path, &bytes).unwrap();
        let why = file.open("Mod").unwrap_err();
        assert!(why.contains("damaged") && why.contains(FILE), "{why}");
        assert_eq!(std::fs::read(&file.path).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_store_of_another_mod_of_the_same_id_is_told_once_and_its_data_kept() {
        let dir = folder("foreign");
        let file = StoreFile::at(dir.join("mod").join(FILE));
        let (shared, claim) = file.open("Alpha").unwrap();
        assert_eq!(claim, Claim::Own);
        {
            let mut store = shared.lock();
            store.begin_call();
            store.put(b"score", b"20000").unwrap();
            store.commit();
        }
        file.save(&shared).unwrap();
        let (_, claim) = file.open("Alpha").unwrap();
        assert_eq!(claim, Claim::Own);
        let (shared, claim) = file.open("Other mod").unwrap();
        assert_eq!(claim, Claim::Foreign("Alpha".into()));
        assert_eq!(shared.lock().get(b"score"), Ok(&b"20000"[..]));
        file.save(&shared).unwrap();
        let (_, claim) = file.open("Other mod").unwrap();
        assert_eq!(claim, Claim::Own);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_store_file_past_the_largest_store_is_refused_unread() {
        let dir = folder("cap");
        std::fs::create_dir_all(&dir).unwrap();
        let file = StoreFile::at(dir.join(FILE));
        std::fs::write(&file.path, vec![0u8; MAX_FILE_BYTES as usize + 1]).unwrap();
        let why = file.open("Mod").unwrap_err();
        assert!(why.contains("longer"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_cannot_be_made_leaves_the_store_to_be_saved_again() {
        let dir = folder("nofolder");
        std::fs::create_dir_all(&dir).unwrap();
        // A file where the folder should be.
        std::fs::write(dir.join("mod"), b"x").unwrap();
        let file = StoreFile::at(dir.join("mod").join(FILE));
        let shared = SharedStore::new(ModStore::new());
        {
            let mut store = shared.lock();
            store.begin_call();
            store.put(b"k", b"v").unwrap();
            store.commit();
        }
        assert!(file.save(&shared).is_err());
        assert!(shared.lock().is_unsaved());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mod_name_that_is_not_one_has_no_store() {
        assert!(StoreFile::of("../x").is_err());
    }
}
