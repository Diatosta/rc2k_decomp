//! What the installer's pages are made from and what they keep between visits: the facts
//! `rc2k_core::install::model::build` takes, the highlight each list keeps, and the folder text
//! shared with the rest of the installer (`InstallerPaths::typed`).

use crate::errors::Refused;
use crate::install::folders::{Folders, Native};
use crate::install::owner::Install;
use rc2k_core::install::flow::Page;
use rc2k_core::install::model::{EditHost, Facts, PathProblem};
use std::cell::Cell;

/// The item each page had highlighted when it was left.
pub struct Highlights {
    language: Cell<usize>,
    main: Cell<usize>,
    drive: Cell<usize>,
    folder: Cell<usize>,
    no_room: Cell<usize>,
    removal: Cell<usize>,
}

impl Highlights {
    /// Every page on the item it first shows highlighted.
    pub const fn new() -> Self {
        Self {
            language: Cell::new(Page::Language.first_highlight()),
            main: Cell::new(Page::Main.first_highlight()),
            drive: Cell::new(Page::Drive.first_highlight()),
            folder: Cell::new(Page::Folder.first_highlight()),
            no_room: Cell::new(Page::NoRoom.first_highlight()),
            removal: Cell::new(Page::Removal.first_highlight()),
        }
    }

    fn of(&self, page: Page) -> &Cell<usize> {
        match page {
            Page::Language => &self.language,
            Page::Main => &self.main,
            Page::Drive => &self.drive,
            Page::Folder => &self.folder,
            Page::NoRoom => &self.no_room,
            Page::Removal => &self.removal,
        }
    }

    pub fn get(&self, page: Page) -> usize {
        self.of(page).get()
    }

    pub fn set(&self, page: Page, highlight: usize) {
        self.of(page).set(highlight);
    }
}

/// What the pages depend on, as the installer is now.
pub(super) fn facts(install: &Install, path_problem: PathProblem) -> Facts {
    Facts {
        same_version: install.run.same_version.get(),
        installed: install.names.status.get().is_recorded(),
        languages: install.names.language_count(),
        drives: install.run.drive_count(),
        path_problem,
        folder_most: <Native as Folders>::field_most(FOLDER_MOST),
        folder_width: <Native as Folders>::field_width(FOLDER_WIDTH),
    }
}

/// The folder field's most bytes and widest text before the system's rules.
const FOLDER_MOST: u8 = 0x7C;
const FOLDER_WIDTH: u16 = 0x2E9;

/// Where the folder field's text starts in the folder typed: past the drive's `c:` on Windows,
/// at its start where there are no drives.
pub(super) const TEXT_AT: usize = if <Native as Folders>::DRIVES { 2 } else { 0 };

/// The folder field's text: the folder typed from `TEXT_AT` to its NUL.
pub(super) fn typed_text(install: &Install) -> Vec<u8> {
    crate::files::ansi_bytes(&install.paths.typed.text_from(TEXT_AT))
}

/// `text` as the folder field's text (cut to its place).
pub(super) fn store_typed_text(install: &Install, text: &[u8]) {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    install
        .paths
        .typed
        .set_from(TEXT_AT, &crate::files::ansi_text(&text[..end]));
}

/// What the folder field's keys ask of the installer: the width of a text in the field's font,
/// the strings, the system's first folder.
pub(super) struct FolderHost {
    pub so: crate::strings::append_string_by_id::StringOwners<'static>,
    pub gfx: &'static crate::gfx::owner::Gfx,
    pub most: u8,
}

impl EditHost for FolderHost {
    type Error = Refused;

    fn text_width(&mut self, text: &[u8]) -> Result<u32, Refused> {
        let mut measured = text.to_vec();
        measured.push(0);
        // The measure takes the text's last place as its limit.
        let limit = u32::from(self.most)
            .wrapping_add(TEXT_AT as u32)
            .wrapping_add(1);
        let font = crate::install::page_fonts::MEASURING_FONT;
        let (width, _) = crate::install::installer::measure_text(font, &measured, limit, self.gfx)?;
        Ok(width)
    }

    fn string(&mut self, id: u16) -> Vec<u8> {
        let mut text = Vec::new();
        crate::install::installer::push_string_by_id(self.so, &mut text, u32::from(id));
        text
    }

    fn first_folder(&mut self) -> Option<Vec<u8>> {
        // The folder typed holds it as the field's text, whole when the field starts at its start.
        <Native as Folders>::first_folder()
            .filter(|_| TEXT_AT == 0)
            .map(|first| {
                let mut first = crate::files::ansi_bytes(&first);
                first.truncate(255);
                first
            })
    }
}
