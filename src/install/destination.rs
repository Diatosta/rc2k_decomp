//! What is in the folder the player chose to install into, looked at before a byte is written
//! (the rule: `rc2k_core::install::destination`).

use crate::errors::Refused;
use crate::files::host_path_text;
use crate::install::plan::list;
use crate::install::record::{FILE, InstallRecord};
use crate::install::vars::fixed;
use rc2k_core::install::destination::{Destination, Found, destination};
use rc2k_core::install::script::INSTALL;
use rc2k_core::install::state::InstallState;
use std::io;
use std::path::Path;

/// What is in the folder at `at`, by name; a folder that is not there holds nothing. The error:
/// it is there and cannot be read, or is no folder.
fn found_in(at: &Path) -> io::Result<Vec<Found>> {
    let entries = match std::fs::read_dir(at) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    entries
        .map(|entry| {
            let entry = entry?;
            Ok(Found {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_folder: entry.path().is_dir(),
            })
        })
        .collect()
}

/// The names of the files an installation from `source` puts in the installation's folder itself:
/// those of the install script, and the readme and the manual of the language.
fn copied_names(source: &str) -> Result<Vec<String>, Refused> {
    let plan = list(source, INSTALL)?.without_unreadable()?;
    let mut names: Vec<String> = plan
        .files
        .into_iter()
        .filter(|file| !file.contains(['\\', '/']))
        .collect();
    names.extend(
        [fixed::README, fixed::MANUAL]
            .map(|full| crate::files::ansi_text(&full[fixed::README_FOLDERS..])),
    );
    Ok(names)
}

/// What `folder` is to an installation from `source` (both in the system's one form of a folder);
/// the inner error: the folder cannot be read.
pub(super) fn look(folder: &str, source: &str) -> Result<io::Result<Destination>, Refused> {
    let found = match found_in(&host_path_text(folder)) {
        Ok(found) => found,
        Err(e) => return Ok(Err(e)),
    };
    let record = InstallRecord::load(&host_path_text(&format!("{folder}{FILE}")))
        .map(|record| InstallState::from_record(record.status));
    // The names only matter beside a record: without one every file is the player's.
    let copied = match record {
        Some(_) => copied_names(source)?,
        None => Vec::new(),
    };
    let is = destination(&found, record, &copied);
    crate::program_log::log(&format!(
        "install: \"{folder}\" holds {} names, its record: {record:?}: {is:?}",
        found.len()
    ));
    Ok(Ok(is))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder through its life: not there, empty, an installation under way, an installed game,
    /// and with something of the player's in it.
    #[test]
    fn a_folder_is_looked_at_on_disk() {
        let _lock = crate::test_support::test_lock();
        let dir = std::env::temp_dir().join(format!("rc2k_destination_{}", std::process::id()));
        let source = dir.join("cd");
        std::fs::create_dir_all(source.join("files")).unwrap();
        std::fs::write(source.join("notes.txt"), b"x").unwrap();
        let text = |at: &Path| format!("{}/", at.to_string_lossy());
        let source = text(&source);
        let into = dir.join("game");
        let look_at = || look(&text(&into), &source).unwrap().unwrap();

        assert_eq!(look_at(), Destination::Empty);
        std::fs::create_dir_all(&into).unwrap();
        assert_eq!(look_at(), Destination::Empty);

        crate::install::record::mark_begun(&text(&into)).unwrap();
        std::fs::create_dir_all(into.join("files")).unwrap();
        std::fs::write(into.join("notes.txt"), b"x").unwrap();
        std::fs::write(into.join("readme.txt"), b"x").unwrap();
        assert_eq!(look_at(), Destination::Leftovers);

        let record = into.join("var").join("install.cfg");
        InstallRecord { status: 1 }.save(&record).unwrap();
        assert_eq!(look_at(), Destination::Taken);

        InstallRecord { status: 0x80 }.save(&record).unwrap();
        std::fs::write(into.join("mine.txt"), b"x").unwrap();
        assert_eq!(look_at(), Destination::Taken);

        // A file where the folder should go is no folder.
        let file = dir.join("a_file");
        std::fs::write(&file, b"x").unwrap();
        assert!(look(&text(&file), &source).unwrap().is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
