//! An install script (`rc2k_core::install::script`) listed on disk into a `Plan`: the folders it
//! names, the files its patterns match, and every folder and file under the folder trees it
//! names. The install copies the plan from the folder the game is installed from; the uninstall
//! removes the plan's files and folders from the installed folder.

use crate::errors::Refused;
use crate::files::resolve_path::resolve;
use crate::files::search::{self, Found};
use crate::install::install_error::InstallError;
use crate::install::tree_walk::{self, Kind, Links, Unreadable};
use rc2k_core::install::script::{self, Entry, Plan, Visit, joined_path};

/// What a script lists: the plan, and the folders under its trees that could not be read (their
/// content is not in the plan).
pub(super) struct Listing {
    pub plan: Plan,
    pub unreadable: Vec<InstallError>,
}

impl Listing {
    /// The plan of an install, which needs every folder: the first folder that could not be
    /// read is the error.
    pub fn whole(self) -> Result<Plan, InstallError> {
        match self.unreadable.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(self.plan),
        }
    }

    /// The plan of an uninstall, which removes what it can: each folder that could not be read
    /// is logged (its content stays) and the rest of the plan is the result.
    pub fn without_unreadable(self) -> Result<Plan, Refused> {
        for error in self.unreadable {
            error.log_or_refuse()?;
        }
        Ok(self.plan)
    }
}

/// What `entries` list under `root` (a folder in the system's one form, ending in its
/// separator). A folder that is not there still lists; a pattern or tree with nothing there
/// lists nothing.
pub(super) fn list(root: &str, entries: &[Entry]) -> Result<Listing, Refused> {
    let mut listing = Listing {
        plan: Plan::default(),
        unreadable: Vec::new(),
    };
    script::walk(entries, &mut |visit| match visit {
        Visit::Folder(path) => {
            listing.plan.folders.push(resolved(&path)?);
            Ok(())
        }
        Visit::Files(pattern) => list_files(root, &pattern, &mut listing.plan),
        Visit::Tree(path) => list_tree(root, &path, &mut listing),
    })?;
    Ok(listing)
}

/// The script path of a folder or name found under a tree's folder.
fn script_path(folder: &str, found: &std::path::Path) -> String {
    let name = found
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("\\");
    joined_path(folder, &name)
}

/// A script path with the locale's text in place of each `%`.
fn resolved(path: &[u8]) -> Result<String, Refused> {
    Ok(crate::files::ansi_text(&resolve(path)?))
}

/// `relative` under `root`, as the system's path (`files::host_path`: each name found whatever
/// its case).
pub(super) fn host_path_in(root: &str, relative: &str) -> std::path::PathBuf {
    crate::files::host_path_text(&format!("{root}{relative}"))
}

/// The files `pattern` matches, in the folder of the pattern, added to `plan`.
fn list_files(root: &str, pattern: &[u8], plan: &mut Plan) -> Result<(), Refused> {
    let pattern = resolve(pattern)?;
    let mut search_path = crate::files::ansi_bytes(root);
    search_path.extend_from_slice(&pattern);
    let folder = rc2k_core::files::paths::directory(&pattern).unwrap_or_default();
    let found = search::list(&search_path).unwrap_or_default();
    for Found { name, .. } in found.into_iter().filter(|found| !found.is_directory()) {
        let mut path = folder.to_vec();
        path.extend_from_slice(&name);
        plan.files.push(crate::files::ansi_text(&path));
    }
    Ok(())
}

/// The folder `path` and everything under it added to the plan; the folders that could not be
/// read are put in `unreadable`. A tree that is not there lists nothing.
fn list_tree(root: &str, path: &[u8], listing: &mut Listing) -> Result<(), Refused> {
    let folder = resolved(path)?;
    let walked = tree_walk::walk(&host_path_in(root, &folder), Links::Follow);
    listing.plan.folders.push(folder.clone());
    for Unreadable { folder: at, reason } in walked.unreadable {
        let missing_tree =
            at.as_os_str().is_empty() && reason.kind() == std::io::ErrorKind::NotFound;
        if !missing_tree {
            listing
                .unreadable
                .push(InstallError::folder(&script_path(&folder, &at), reason));
        }
    }
    for node in walked.nodes {
        let path = script_path(&folder, &node.path);
        match node.kind {
            Kind::Folder => listing.plan.folders.push(path),
            Kind::File | Kind::Link(_) => listing.plan.files.push(path),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_listed_from_disk() {
        let _lock = crate::test_support::test_lock();
        let dir = std::env::temp_dir().join(format!("rc2k_plan_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("files").join("a").join("b")).unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in [
            "RAL.EXE",
            "notes.TXT",
            "manual.pdf",
            "keep.dat",
            "files/a/x.dat",
            "files/a/b/y.dat",
            "sub/inner.txt",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let root = format!("{}/", dir.to_string_lossy());
        const SCRIPT: &[Entry] = &[
            Entry::Files(b"ral.exe"),
            Entry::Files(b"*.txt"),
            Entry::Files(b"*.pdf"),
            Entry::Folder(b"files", &[Entry::Tree(b"a"), Entry::Tree(b"missing")]),
            Entry::Folder(b"var", &[Entry::Files(b"ral.cfg")]),
        ];
        let Listing { plan, unreadable } = list(&root, SCRIPT).unwrap();
        assert!(unreadable.is_empty());
        assert_eq!(
            plan,
            Plan {
                folders: ["files", "files\\a", "files\\a\\b", "files\\missing", "var"]
                    .map(String::from)
                    .to_vec(),
                files: [
                    "RAL.EXE",
                    "notes.TXT",
                    "manual.pdf",
                    "files\\a\\x.dat",
                    "files\\a\\b\\y.dat"
                ]
                .map(String::from)
                .to_vec(),
            }
        );
        // `*.*` takes the files of the folder, not its folders.
        let all = list(&root, &[Entry::Files(b"*.*")]).unwrap().plan;
        assert_eq!(all.files.len(), 4);
        assert!(all.folders.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_is_reported_and_the_rest_listed() {
        use std::os::unix::fs::PermissionsExt;
        let _lock = crate::test_support::test_lock();
        let dir = std::env::temp_dir().join(format!("rc2k_plan_locked_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a").join("locked")).unwrap();
        std::fs::write(dir.join("a/x.dat"), b"x").unwrap();
        let locked = dir.join("a").join("locked");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let root = format!("{}/", dir.to_string_lossy());
        let listed = list(&root, &[Entry::Tree(b"a")]).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        // A privileged user reads it anyway: nothing to check then.
        if listed.unreadable.is_empty() {
            return;
        }
        assert_eq!(listed.unreadable.len(), 1);
        assert!(
            matches!(&listed.unreadable[0], InstallError::Folder { path, .. } if path == "a\\locked")
        );
        assert_eq!(listed.plan.files, ["a\\x.dat"]);
        assert_eq!(listed.plan.folders, ["a", "a\\locked"]);
        // The install stops at the folder; the uninstall goes on with the rest.
        let again = Listing {
            plan: listed.plan.clone(),
            unreadable: vec![InstallError::folder("a\\locked", "denied")],
        };
        assert!(
            matches!(again.whole(), Err(InstallError::Folder { path, .. }) if path == "a\\locked")
        );
        assert_eq!(listed.without_unreadable().unwrap().files, ["a\\x.dat"]);
    }

    #[test]
    fn a_tree_that_is_not_there_lists_nothing_and_is_not_an_error() {
        let _lock = crate::test_support::test_lock();
        let root = format!(
            "{}/rc2k_no_such_{}/",
            std::env::temp_dir().to_string_lossy(),
            std::process::id()
        );
        let listed = list(&root, &[Entry::Tree(b"a")]).unwrap();
        assert!(listed.unreadable.is_empty());
        assert_eq!(listed.plan.folders, ["a"]);
    }
}
