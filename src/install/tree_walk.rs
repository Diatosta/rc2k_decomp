//! A folder's tree listed breadth first: every folder, file and (when asked) link under a root,
//! as paths from the root, a folder's names in the order NTFS lists them. The install script's
//! folder trees and the macOS bundle's copy both walk this way.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// What a listed name is.
#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// A symbolic link and where it points (only when links are kept).
    Link(PathBuf),
}

/// One name of the tree.
#[derive(Debug, PartialEq, Eq)]
pub struct Node {
    /// From the root.
    pub path: PathBuf,
    pub kind: Kind,
}

/// What a walk does with a symbolic link.
#[derive(Clone, Copy)]
pub enum Links {
    /// It is what it points to: a folder is walked into, anything else is a file.
    Follow,
    /// It is a link of its own.
    #[cfg_attr(not(unix), allow(dead_code))]
    // reason: only the macOS bundle's copy keeps links
    Keep,
}

/// A folder (or link) of the tree that could not be read, and why.
#[derive(Debug)]
pub struct Unreadable {
    /// From the root; empty for the root itself.
    pub folder: PathBuf,
    pub reason: std::io::Error,
}

/// What a walk found: the names it could list and the folders it could not read (their content
/// is not in `nodes`; the rest of the tree is).
#[derive(Debug, Default)]
pub struct Walked {
    pub nodes: Vec<Node>,
    pub unreadable: Vec<Unreadable>,
}

/// The names in `folder` of `root` with their kinds, in NTFS order.
fn read_folder(
    root: &Path,
    folder: &Path,
) -> std::io::Result<Vec<(std::ffi::OsString, std::fs::FileType)>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(root.join(folder))? {
        let entry = entry?;
        names.push((entry.file_name(), entry.file_type()?));
    }
    names.sort_by(|(a, _), (b, _)| {
        rc2k_core::files::wildcard::name_order(
            &crate::files::ansi_bytes(&a.to_string_lossy()),
            &crate::files::ansi_bytes(&b.to_string_lossy()),
        )
    });
    Ok(names)
}

/// The names under `root`, a folder before what it holds and the folders of one level before
/// those of the next. A folder that cannot be read is named in `unreadable` and the walk goes on
/// with the others.
pub fn walk(root: &Path, links: Links) -> Walked {
    let mut walked = Walked::default();
    let mut waiting = VecDeque::from([PathBuf::new()]);
    while let Some(folder) = waiting.pop_front() {
        let names = match read_folder(root, &folder) {
            Ok(names) => names,
            Err(reason) => {
                walked.unreadable.push(Unreadable { folder, reason });
                continue;
            }
        };
        for (name, file_type) in names {
            let path = folder.join(&name);
            let kind = match links {
                Links::Keep if file_type.is_symlink() => match std::fs::read_link(root.join(&path))
                {
                    Ok(destination) => Kind::Link(destination),
                    Err(reason) => {
                        walked.unreadable.push(Unreadable {
                            folder: path,
                            reason,
                        });
                        continue;
                    }
                },
                // A link followed is looked at as what it points to; one that points nowhere
                // is a file (its copy fails).
                _ if std::fs::metadata(root.join(&path)).is_ok_and(|m| m.is_dir()) => Kind::Folder,
                _ => Kind::File,
            };
            if kind == Kind::Folder {
                waiting.push_back(path.clone());
            }
            walked.nodes.push(Node { path, kind });
        }
    }
    walked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_is_listed_level_by_level_in_name_order() {
        let root = std::env::temp_dir().join(format!("rc2k_walk_{}", std::process::id()));
        std::fs::create_dir_all(root.join("b").join("deep")).unwrap();
        std::fs::create_dir_all(root.join("A")).unwrap();
        for file in ["z.txt", "b/y.txt", "A/x.txt", "b/deep/w.txt"] {
            std::fs::write(root.join(file), b"x").unwrap();
        }
        let listed: Vec<(String, bool)> = walk(&root, Links::Follow)
            .nodes
            .iter()
            .map(|n| {
                (
                    n.path.to_string_lossy().replace('\\', "/"),
                    n.kind == Kind::Folder,
                )
            })
            .collect();
        let want = [
            ("A", true),
            ("b", true),
            ("z.txt", false),
            ("A/x.txt", false),
            ("b/deep", true),
            ("b/y.txt", false),
            ("b/deep/w.txt", false),
        ];
        assert_eq!(
            listed,
            want.map(|(path, folder)| (path.to_string(), folder))
        );
        let missing = walk(&root.join("missing"), Links::Follow);
        assert!(missing.nodes.is_empty());
        assert_eq!(missing.unreadable.len(), 1);
        assert!(missing.unreadable[0].folder.as_os_str().is_empty());
        assert_eq!(
            missing.unreadable[0].reason.kind(),
            std::io::ErrorKind::NotFound
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_kept_or_followed() {
        let root = std::env::temp_dir().join(format!("rc2k_walk_links_{}", std::process::id()));
        std::fs::create_dir_all(root.join("real")).unwrap();
        std::fs::write(root.join("real/f"), b"x").unwrap();
        std::os::unix::fs::symlink("real", root.join("link")).unwrap();
        let kept = walk(&root, Links::Keep).nodes;
        assert!(kept.contains(&Node {
            path: PathBuf::from("link"),
            kind: Kind::Link(PathBuf::from("real")),
        }));
        assert!(!kept.iter().any(|n| n.path == Path::new("link/f")));
        let followed = walk(&root, Links::Follow).nodes;
        assert!(followed.iter().any(|n| n.path == Path::new("link/f")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_is_named_and_the_rest_is_listed() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("rc2k_walk_locked_{}", std::process::id()));
        std::fs::create_dir_all(root.join("ok")).unwrap();
        std::fs::create_dir_all(root.join("locked")).unwrap();
        std::fs::write(root.join("ok/f"), b"x").unwrap();
        std::fs::set_permissions(root.join("locked"), std::fs::Permissions::from_mode(0o000))
            .unwrap();
        let walked = walk(&root, Links::Follow);
        std::fs::set_permissions(root.join("locked"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        // A privileged user reads it anyway: nothing to check then.
        if walked.unreadable.is_empty() {
            return;
        }
        assert_eq!(walked.unreadable.len(), 1);
        assert_eq!(walked.unreadable[0].folder, Path::new("locked"));
        assert!(walked.nodes.iter().any(|n| n.path == Path::new("ok/f")));
    }
}
