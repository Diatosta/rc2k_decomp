//! Native Unix folders: absolute paths as the system names them (a `/` at the end, no case
//! change), shown whole, typed whole or with `~` for the home folder; by default the user's data
//! folder (`$XDG_DATA_HOME`, `~/.local/share`) + `rally-championship`; on macOS
//! `~/Library/Application Support/Rally Championship`. The installer's file lists name their
//! files with `\` (`files\d\..`): `files::host_path` reads those as `/`.

use super::{Current, Folders, Room};
use crate::errors::BadInput;
use crate::install::install_error::InstallError;
use std::path::Path;

pub struct Unix;

/// The folder's name in the user's data folder.
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
const NAME: &str = "rally-championship";
/// The folder's name in the user's Application Support folder (macOS names these as the
/// application is named).
#[cfg(target_os = "macos")]
const MAC_NAME: &str = "Rally Championship";

fn home() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .filter(|h| h.starts_with('/'))
        .map(|h| h.trim_end_matches('/').to_string())
}

/// A typed or recorded path made absolute (`~` the home folder, relative from `cwd`, `.`
/// and `..` resolved), without its last `/`; None for a drive path (`c:..`), a control
/// byte, or `~` with no home folder.
fn absolute(text: &str, cwd: &str, home: Option<&str>) -> Option<String> {
    let text = text.trim();
    let b = text.as_bytes();
    if text.chars().any(char::is_control)
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
    {
        return None;
    }
    let full = if text == "~" {
        home?.to_string()
    } else if let Some(rest) = text.strip_prefix("~/") {
        format!("{}/{rest}", home?)
    } else if text.starts_with('/') {
        text.to_string()
    } else {
        format!("{cwd}/{text}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in full.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

impl Folders for Unix {
    const DRIVES: bool = false;

    #[cfg(target_os = "macos")]
    fn first_folder() -> Option<String> {
        // macOS keeps an application's data in the user's Application Support folder;
        // without a home folder (none set): the name alone, in the current folder.
        let shown = match home() {
            Some(h) => format!("{h}/Library/Application Support/{MAC_NAME}"),
            None => MAC_NAME.to_string(),
        };
        Some(shown)
    }

    #[cfg(target_os = "ios")]
    fn first_folder() -> Option<String> {
        // The app's Documents folder, the one the Files app shows (`platform::os::enter_documents`).
        let shown = match home() {
            Some(h) => format!("{h}/Documents/Rally Championship"),
            None => "Rally Championship".to_string(),
        };
        Some(shown)
    }

    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    fn first_folder() -> Option<String> {
        // Without a home folder (none set): the name alone, in the current folder.
        let shown = match (std::env::var("XDG_DATA_HOME"), home()) {
            (Ok(d), _) if d.starts_with('/') => format!("{}/{NAME}", d.trim_end_matches('/')),
            (_, Some(h)) => format!("{h}/.local/share/{NAME}"),
            _ => NAME.to_string(),
        };
        Some(shown)
    }

    fn normalised(path: &str, current: Current) -> Result<Option<String>, BadInput> {
        let Some(cwd) = current()? else {
            return Ok(None);
        };
        let text = if path.trim().is_empty() { &cwd } else { path };
        let Some(mut full) = absolute(text, cwd.trim_end_matches('/'), home().as_deref()) else {
            return Ok(None);
        };
        if !full.ends_with('/') {
            full.push('/');
        }
        Ok(Some(full))
    }

    fn bad_name(folder: &str) -> Result<bool, BadInput> {
        // A `\` would be read as a separator (`files::host_path`); an empty name is `//`.
        let inner = folder.strip_suffix('/').unwrap_or(folder);
        Ok(!folder.starts_with('/')
            || folder
                .chars()
                .any(|c| u32::from(c) < 0x20 || c == '\\' || c == '\u{7F}')
            || inner.contains("//"))
    }

    fn make(at: &str) -> Result<(), InstallError> {
        std::fs::create_dir_all(crate::files::host_path_text(at))
            .map_err(|reason| InstallError::folder(at, reason))
    }

    fn room(folder: &str, _system: &crate::system::owner::System) -> Room {
        let full = crate::files::host_path_text(folder);
        let mut at: &Path = &full;
        while !at.is_dir() {
            match at.parent() {
                Some(p) => at = p,
                None => return Room::Unreadable,
            }
        }
        match crate::platform::os::free_kb_at(at) {
            Some(kb) => Room::Kb(kb),
            None => Room::Unreadable,
        }
    }

    fn shown(folder: &str) -> String {
        let full = folder.trim_end_matches('/');
        if full.is_empty() { "/" } else { full }.to_string()
    }

    fn field_most(_record_most: u8) -> u8 {
        // A whole path: a long home folder is not cut.
        200
    }

    fn field_width(_record_width: u16) -> u16 {
        // Whole paths (`/home/me/.local/share/..`): nearly the 800-pixel screen.
        760
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_folders() {
        let home = Some("/home/me");
        let abs = |t| absolute(t, "/tmp", home);
        assert_eq!(
            abs("~/Games/Rally/").as_deref(),
            Some("/home/me/Games/Rally")
        );
        assert_eq!(abs("a/../b/./c").as_deref(), Some("/tmp/b/c"));
        assert_eq!(abs("/../x").as_deref(), Some("/x"));
        assert_eq!(abs("c:\\x"), None);
        assert_eq!(absolute("~/x", "/tmp", None), None);
        let mut cwd = || Ok(Some("/tmp".to_string()));
        let n = Unix::normalised("/opt/Rally Championship", &mut cwd).unwrap();
        assert_eq!(n.as_deref(), Some("/opt/Rally Championship/"));
        let n = Unix::normalised("", &mut cwd).unwrap();
        assert_eq!(n.as_deref(), Some("/tmp/"));
        assert!(!Unix::bad_name("/opt/Rally Championship/").unwrap());
        assert!(Unix::bad_name("/opt/a\\b/").unwrap());
        assert!(Unix::bad_name("opt/").unwrap());
        assert!(Unix::bad_name("/opt//a/").unwrap());
        assert_eq!(Unix::shown("/opt/x/"), "/opt/x");
        assert_eq!(Unix::shown("/"), "/");
        assert!(matches!(
            Unix::room(
                "/no/such/folder/at/all/",
                crate::test_support::own::system()
            ),
            Room::Kb(_)
        ));
    }
}
