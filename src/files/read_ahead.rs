//! Files read ahead: a thread other than the game's reads the files the game is about to open, and
//! the game's own opens of them find the bytes in memory (`files::handle`), so the game's thread does
//! not wait for a disk or for a mod's archive to be unpacked.
//!
//! One reader's files are held at a time: whoever asked for them lets them go (`let_go`) once the game
//! has read them, or when they are not wanted after all.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// Files' bytes by the path the game opens them by (resolved).
type Files = HashMap<Vec<u8>, Arc<[u8]>>;

/// The files held.
static HELD: Mutex<Option<Files>> = Mutex::new(None);

thread_local! {
    /// Whether this thread reads ahead (`as_reader`).
    static READER: Cell<bool> = const { Cell::new(false) };
}

fn files() -> MutexGuard<'static, Option<Files>> {
    HELD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs `work` as a reader: the game's last file path (a fatal error's report names it) is not
/// touched by the files `work` opens.
pub fn as_reader<R>(work: impl FnOnce() -> R) -> R {
    let was = READER.replace(true);
    let result = work();
    READER.set(was);
    result
}

/// Whether this thread is running `as_reader`.
pub fn is_reader() -> bool {
    READER.get()
}

/// Reads the file the game would open for `path` and holds its bytes; `Ok(None)` when there is no
/// such file. Any thread may ask.
pub fn read(path: &[u8]) -> Result<Option<Arc<[u8]>>, String> {
    let resolved =
        crate::files::resolve_path::resolve_for_read(path).map_err(|why| why.0.to_owned())?;
    if let Some(held) = held(&resolved) {
        return Ok(Some(held));
    }
    let bytes: Arc<[u8]> = match crate::mods::read_archived(&resolved) {
        Some(archived) => archived?.into(),
        None => match std::fs::read(crate::files::host_path(&resolved)) {
            Ok(bytes) => bytes.into(),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(why.to_string()),
        },
    };
    files()
        .get_or_insert_default()
        .insert(resolved, bytes.clone());
    Ok(Some(bytes))
}

/// The bytes held for the resolved path `resolved`.
pub fn held(resolved: &[u8]) -> Option<Arc<[u8]>> {
    files().as_ref()?.get(resolved).cloned()
}

/// A file inside a mod's archive, when `resolved` names one: the bytes held for it, else unpacked now.
pub fn archived(resolved: &[u8]) -> Option<Result<Vec<u8>, String>> {
    if !crate::mods::read_archived_is(resolved) {
        return None;
    }
    match held(resolved) {
        Some(bytes) => Some(Ok(bytes.to_vec())),
        None => crate::mods::read_archived(resolved),
    }
}

/// Every file held is let go.
pub fn let_go() {
    *files() = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_is_one_only_while_its_work_runs() {
        assert!(!is_reader());
        assert!(as_reader(is_reader));
        assert!(!is_reader());
    }
}
