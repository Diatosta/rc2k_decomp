//! An install script (`rc2k_core::install::script`) walked into the installer's tables: each
//! folder goes to the folders' table (script opcode 1), each file pattern's files to the files'
//! table (opcode 3), each folder tree's folders and files to both (`list_folder_tree`).
//! More than 0x10000 bytes of folder names is fatal error 0x80AF2205, more than 0x40000 bytes of
//! file names 0x80AF2206.

use crate::errors::Refused;
use crate::files::resolve_path::resolve;
use crate::files::search::DIRECTORY;
use crate::install::installer::fatal;
use crate::install::name_tables::found_name;
use crate::race::find_snapshot_number::{find_first, find_next_wanted};
use rc2k_core::install::script::{self, Entry, Visit};

pub(super) fn run_script(
    install: &'static crate::install::owner::Install,
    entries: &[Entry],
) -> Result<(), Refused> {
    script::walk(entries, &mut |visit| match visit {
        Visit::Folder(path) => list_folder(install, &path),
        Visit::Files(path) => list_files(install, &path),
        Visit::Tree(path) => crate::install::list_folder_tree::list_folder_tree(install, &path),
    })
}

/// The folder `path` added to the folders' table: resolved and appended.
fn list_folder(install: &crate::install::owner::Install, path: &[u8]) -> Result<(), Refused> {
    let path = resolve(path)?;
    let used = install.folders.with(|t| t.push(path))?;
    script::room_left(used, script::FOLDERS_ROOM, script::FOLDERS_FULL).map_err(fatal)?;
    Ok(())
}

/// The files of `pattern` added to the files' table: each found name is appended behind its
/// folder.
fn list_files(install: &crate::install::owner::Install, pattern: &[u8]) -> Result<(), Refused> {
    let pattern = resolve(pattern)?;
    if find_first(&pattern, DIRECTORY) {
        loop {
            // The name of the pattern's folder with the name found (`files::search`) behind it.
            let name = found_name(&pattern, &crate::files::search::found_name())?;
            let used = install.files.with(|t| t.push(name))?;
            script::room_left(used, script::FILES_ROOM, script::FILES_FULL).map_err(fatal)?;
            if !find_next_wanted(DIRECTORY) {
                break;
            }
        }
    }
    crate::files::search::close();
    Ok(())
}
