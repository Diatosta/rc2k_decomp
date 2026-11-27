//! The Windows folder rules.

use super::{Current, Folders, Room};
use crate::errors::BadInput;
use crate::files::{ansi_bytes, ansi_text};
use crate::install::install_error::InstallError;

pub struct Windows;

impl Folders for Windows {
    const DRIVES: bool = true;

    fn first_folder() -> Option<String> {
        None
    }

    fn normalised(path: &str, current: Current) -> Result<Option<String>, BadInput> {
        // The rules read the game's bytes; the text is theirs as Windows-1252.
        let normalised = rc2k_core::install::paths::normalise(&ansi_bytes(path), || {
            Ok::<_, BadInput>(current()?.map(|folder| ansi_bytes(&folder)))
        })?;
        Ok(normalised.map(|bytes| {
            let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            ansi_text(&bytes[..end])
        }))
    }

    fn bad_name(folder: &str) -> Result<bool, BadInput> {
        // The rules read the text with its NUL; zeros up to its third byte stand for the bytes
        // past a shorter text.
        let mut text = ansi_bytes(folder);
        text.push(0);
        if text.len() < 3 {
            text.resize(3, 0);
        }
        Ok(rc2k_core::install::paths::bad_folder_name(text.as_slice())?)
    }

    fn make(at: &str) -> Result<(), InstallError> {
        crate::install::make_folders::walk(&ansi_bytes(at))
    }

    fn room(folder: &str, system: &crate::system::owner::System) -> Room {
        if folder.starts_with("\\\\") {
            return Room::Unmeasured;
        }
        let letter = ansi_bytes(folder).first().copied().unwrap_or(0) as u32;
        match crate::files::drive_free_space_kb::drive_free_space_kb(&system.work().files, letter) {
            Some(kb) => Room::Kb(kb),
            None => Room::Unreadable,
        }
    }

    fn shown(folder: &str) -> String {
        folder.to_string()
    }

    fn field_most(record_most: u8) -> u8 {
        record_most
    }

    fn field_width(record_width: u16) -> u16 {
        record_width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_read_without_their_nul() {
        assert_eq!(Windows::bad_name("c:\\games\\rally\\"), Ok(false));
        assert_eq!(Windows::bad_name("c:\\games\\\\rally\\"), Ok(true));
        assert_eq!(Windows::bad_name("c:\\ga?mes\\"), Ok(true));
        assert_eq!(Windows::bad_name("c"), Ok(false));
        assert_eq!(Windows::bad_name(""), Ok(false));
    }
}
