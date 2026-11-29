//! What each page does at its start and at its end besides its items (the answers' way on is
//! `rc2k_core::install::flow`; the items and their marks are `rc2k_core::install::model`):
//! - language: at the end with a language answered the language is chosen and loaded;
//! - drive: at the start the highlight is on the item of the typed drive letter; at the end the
//!   typed letter becomes the highlighted drive's and `path_problem` is 0;
//! - folder: at the start the first edit item is begun; at the end `path_problem` is 0;
//! - no room: at the start the lack of room is no longer ignored;
//! - removal: left with "keep the saves and settings", the uninstall script is marked to end
//!   before those folders.

use crate::errors::{BadInput, Refused};
use crate::install::installer::load_language;
use crate::install::owner::Install;
use rc2k_core::Invalid;
use rc2k_core::install::flow::{Answer, Page};
use rc2k_core::install::model::{PageDef, PathProblem};
use rc2k_core::install::{drives, pages};

const PAST_DRIVE_ROWS: BadInput = BadInput("a drive text past the drive rows");

/// The drive letter of row `row` of the drive page (only the rows of the listed drives are
/// read).
fn drive_letter(install: &Install, row: usize) -> Option<u8> {
    install
        .drive_rows
        .letter(row)
        .filter(|_| row < drives::LISTED.count())
}

/// The highlight the page starts with: `highlight`, moved on the drive page to the row of the
/// typed drive letter, and on the folder page to the first edit item, which begins to be edited.
pub(super) fn start(
    install: &Install,
    page: Page,
    def: &mut PageDef,
    highlight: usize,
) -> Result<usize, BadInput> {
    Ok(match page {
        Page::Drive => {
            let letter = crate::strings::same_text::lower(install.paths.typed.first_ascii());
            pages::drive_highlight(letter, |row| drive_letter(install, row), def.items.len())
                .map_err(|Invalid(reason)| BadInput(reason))?
                .unwrap_or(highlight)
        }
        // The highlight moves on to the first edit item, which begins to be edited; none before
        // the list's end: the highlight back to 0.
        Page::Folder => match def.next_edit(highlight) {
            Some(item) => {
                def.start_edit(item);
                item
            }
            None => 0,
        },
        Page::NoRoom => {
            install.flags.ignore_room.set(false);
            highlight
        }
        Page::Language | Page::Main | Page::Removal => highlight,
    })
}

/// The page at its end.
pub(super) fn end(
    install: &'static Install,
    o: crate::owners::Owners<'static>,
    page: Page,
    answer: Option<Answer>,
    highlight: usize,
    path_problem: &mut PathProblem,
) -> Result<(), Refused> {
    match page {
        Page::Language => {
            if let Some(Answer::Language(number)) = answer {
                crate::install::config_files::choose_language(install, u32::from(number))?;
                load_language(o)?;
            }
        }
        Page::Drive => {
            if let Some(row) = pages::chosen_drive(highlight) {
                let letter = drive_letter(install, row).ok_or(PAST_DRIVE_ROWS)?;
                install.paths.typed.set_drive(char::from(letter));
                *path_problem = PathProblem::None;
            }
        }
        Page::Folder => *path_problem = PathProblem::None,
        Page::Removal => {
            if answer == Some(Answer::KeepSaves) {
                install.names.keep_saves.set(true);
            }
        }
        Page::Main | Page::NoRoom => {}
    }
    Ok(())
}
