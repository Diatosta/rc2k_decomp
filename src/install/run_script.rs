//! An install script (`rc2k_core::install::script`) walked into the installer's tables: each
//! folder goes to the folders' table, each file pattern's files to the files' table, each
//! folder tree's folders and files to both.

use crate::errors::Refused;
use rc2k_core::install::script::{self, Entry, Visit};

pub(super) fn run_script(
    install: &'static crate::install::owner::Install,
    entries: &[Entry],
) -> Result<(), Refused> {
    use crate::install as i;
    script::walk(entries, &mut |visit| match visit {
        Visit::Folder(path) => i::list_folder::list_folder(install, &path),
        Visit::Files(path) => i::list_files::list_files(install, &path),
        Visit::Tree(path) => i::list_folder_tree::list_folder_tree(install, &path),
    })
}
