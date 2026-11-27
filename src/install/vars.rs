//! The installer's variables: the flags and counters of its run, the folder and file lists, the
//! installed record, scripts, the language list, and the pages' tables.
//!
//! The run's state and the paths are plain fields (the installer runs on one thread). The pages'
//! tables hold typed fonts and palettes. The pages' items are `rc2k_core::install::model`.

use crate::gfx::typefaces::{FontId, fonts};
use rc2k_core::install::config::Language;
use rc2k_core::install::script;
use rc2k_core::install::state::InstallState;
use std::cell::{Cell, RefCell};

/// What the drive scan found for one drive letter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DriveFound {
    /// How often the letter was found.
    pub found: u32,
    /// Its free space in KB.
    pub free_kb: u32,
}

/// The installer's flags, counters and lists. The installer runs on one thread, so these are
/// plain cells.
pub struct InstallerRun {
    /// The installation is this version.
    pub same_version: Cell<bool>,
    /// The Start menu items are to be added when the game has closed.
    pub add_items: Cell<bool>,
    /// The Start menu items are to be removed when the game has closed.
    pub remove_items: Cell<bool>,
    /// What the scan found for each drive letter from 'a'.
    pub drives: [Cell<DriveFound>; 26],
    /// The installer's memory list.
    pub buffers: crate::memory::PlainList,
    /// The progress bar's glyph table.
    pub bar_glyphs: Cell<u32>,
}

impl InstallerRun {
    /// The letters of the drives the page lists, in order: those the scan found, 'a' to 'y', at most
    /// what the drive menu holds.
    pub fn listed_drives(&self) -> Vec<u8> {
        let found: Vec<u8> = rc2k_core::install::drives::LISTED
            .filter(|&letter| self.drives[(letter - b'a') as usize].get().found != 0)
            .collect();
        rc2k_core::install::drives::kept(&found).to_vec()
    }

    /// How many drives the page lists.
    pub fn drive_count(&self) -> u32 {
        self.listed_drives().len() as u32
    }

    pub const fn new() -> Self {
        InstallerRun {
            same_version: Cell::new(false),
            add_items: Cell::new(false),
            remove_items: Cell::new(false),
            drives: [const {
                Cell::new(DriveFound {
                    found: 0,
                    free_kb: 0,
                })
            }; 26],
            buffers: crate::memory::PlainList::empty(),
            bar_glyphs: Cell::new(0),
        }
    }
}

/// The installer's fixed paths and scripts, as the game's folders name them.
pub mod fixed {
    /// The program's name.
    pub const PROGRAM: &[u8] = b"ral.exe";
    /// The readme in the language's folder; its name in the installed folder is what follows
    /// `README_FOLDERS` bytes.
    pub const README: &[u8] = b"files\\%readme\\readme.txt";
    /// The manual, likewise.
    pub const MANUAL: &[u8] = b"files\\%readme\\manual.pdf";
    /// The length of the folders in the readme's and the manual's paths.
    pub const README_FOLDERS: usize = 0xE;
    /// The glyphs of the progress bar.
    pub const INSTALLER_DATA: &[u8] = b"files\\d\\gfx\\install.bun";
    /// The installer's palette.
    pub const INSTALL_PAL: &[u8] = b"files\\d\\gfx\\install.pal";
    /// The installer's backdrop, with its NUL.
    pub const BACKDROP: [u8; 25] = *b"files\\d\\gfx\\backdrop.pcx\0";
    /// The installation's record (`var\ral.zog`).
    pub const RECORD_PATH: &[u8] = b"var\\ral.zog";
    /// The folder above the current one.
    pub const PARENT_FOLDER: &str = "..";
    /// The languages file's name.
    pub const LANG_CFG: &[u8] = b"lang.cfg";
    /// KB the installation needs.
    pub const ROOM_NEEDED_KB: u32 = 0xA_2800;
}

/// A folder's text the installer holds, in the form the system's folder rules give
/// (`install::folders`).
pub struct FolderText {
    text: RefCell<String>,
}

impl FolderText {
    pub const fn new() -> Self {
        Self {
            text: RefCell::new(String::new()),
        }
    }

    /// The text.
    pub fn text(&self) -> String {
        self.text.borrow().clone()
    }

    /// Whether the folder holds no text.
    pub fn is_empty(&self) -> bool {
        self.text.borrow().is_empty()
    }

    /// The first character if it is ASCII (a drive's letter), else 0.
    pub fn first_ascii(&self) -> u8 {
        self.text
            .borrow()
            .bytes()
            .next()
            .filter(u8::is_ascii)
            .unwrap_or(0)
    }

    /// `text` as the folder's text.
    pub fn set(&self, text: &str) {
        *self.text.borrow_mut() = text.to_string();
    }

    /// `text` as the text from character `at` on, the first `at` characters kept. A text
    /// shorter than `at` is left as it is.
    pub fn set_from(&self, at: usize, text: &str) {
        let mut kept = self.text.borrow_mut();
        if kept.chars().count() < at {
            return;
        }
        let head: String = kept.chars().take(at).collect();
        *kept = head + text;
    }

    /// The text from character `at` on (empty when it ends before).
    pub fn text_from(&self, at: usize) -> String {
        self.text.borrow().chars().skip(at).collect()
    }

    /// The drive letter and its colon as the first two characters, the rest kept.
    pub fn set_drive(&self, letter: char) {
        let mut kept = self.text.borrow_mut();
        let rest: String = kept.chars().skip(2).collect();
        *kept = format!("{letter}:{rest}");
    }
}

/// The installed record's status and source, the uninstall script's mark and the languages.
pub struct InstallerNames {
    /// Whether the game is installed (`install::installed_folder`).
    pub status: Cell<InstallState>,
    /// The folder installed from.
    pub source: FolderText,
    /// The uninstall leaves the folders of the saves and the settings.
    pub keep_saves: Cell<bool>,
    /// The languages found, in the order the language page lists them.
    languages: RefCell<Vec<Language>>,
}

impl InstallerNames {
    pub const fn new() -> Self {
        InstallerNames {
            status: Cell::new(InstallState::None),
            source: FolderText::new(),
            keep_saves: Cell::new(false),
            languages: RefCell::new(Vec::new()),
        }
    }

    /// The languages found become `languages`.
    pub fn set_languages(&self, languages: Vec<Language>) {
        *self.languages.borrow_mut() = languages;
    }

    /// How many languages were found.
    pub fn language_count(&self) -> u32 {
        self.languages.borrow().len() as u32
    }

    /// Language `index`'s (from 0) name and directory; `None` past the languages found.
    pub fn language(&self, index: usize) -> Option<Language> {
        self.languages.borrow().get(index).cloned()
    }

    /// What the uninstall removes: the game's files, and the saves' and settings' folders unless
    /// they are kept.
    pub fn uninstall_script(&self) -> Vec<script::Entry> {
        let mut entries = script::UNINSTALL_GAME.to_vec();
        if !self.keep_saves.get() {
            entries.extend_from_slice(script::UNINSTALL_SAVES);
        }
        entries
    }
}

/// A record of a drawing list on the pages (`install::draw_string_list`): the offsets (dx, dy)
/// from the list's place, the font and the text's string id.
#[derive(Clone, Copy)]
pub struct StringRecord {
    pub dx: u32,
    pub dy: u32,
    pub font: FontId,
    pub string: u32,
}

impl StringRecord {
    /// A record drawing text `string` in `font` at (dx, dy) from the list's place.
    pub const fn new(dx: u32, dy: u32, font: FontId, string: u32) -> Self {
        Self {
            dx,
            dy,
            font,
            string,
        }
    }
}

/// The palette a glyph record blits with: the only one the pages name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphPalette {
    /// The blended palette (the install bar's glyphs).
    Blended,
}

/// A record of a glyph list on the pages (`install::blit_glyph_list`): the offsets from the
/// list's place, the glyph's number and its palette.
#[derive(Clone, Copy)]
pub struct GlyphRecord {
    pub dx: u32,
    pub dy: u32,
    pub glyph: u32,
    pub palette: GlyphPalette,
}

impl GlyphRecord {
    /// A record blitting glyph `glyph` with `palette` at (dx, dy) from the list's place.
    pub const fn new(dx: u32, dy: u32, glyph: u32, palette: GlyphPalette) -> Self {
        Self {
            dx,
            dy,
            glyph,
            palette,
        }
    }
}

/// The pages' tables. Nothing writes them.
pub struct InstallerPages {
    /// The copying page's two texts.
    pub texts: [StringRecord; 2],
    /// The error message.
    pub msg_error: [StringRecord; 1],
    /// The cancel message.
    pub msg_cancel: [StringRecord; 1],
    /// The removal page's strings.
    pub remove_strings: [StringRecord; 1],
    /// The bar's glyph list.
    pub bar_glyphs_list: [GlyphRecord; 2],
    /// The bar's x, y, width, height.
    pub bar: [i32; 4],
    /// Its frame.
    pub frame: [i32; 4],
}

impl InstallerPages {
    pub const fn new() -> Self {
        InstallerPages {
            texts: [
                StringRecord::new(0x1A9, 0xAF, fonts::TITLE, 0xAF),
                StringRecord::new(0x1A9, 0xFA, fonts::CAPTION_A, 0xB0),
            ],
            msg_error: [StringRecord::new(0x1A9, 0x15E, fonts::TITLE, 0xB1)],
            msg_cancel: [StringRecord::new(0x1A9, 0x190, fonts::TITLE, 0xB3)],
            remove_strings: [StringRecord::new(0x1A9, 0x12C, fonts::TITLE, 0xBA)],
            bar_glyphs_list: [
                GlyphRecord::new(0xE1, 0x12C, 0, GlyphPalette::Blended),
                GlyphRecord::new(0x1A9, 0x12C, 1, GlyphPalette::Blended),
            ],
            bar: [0xE0, 0x12B, 0x192, 0x1F],
            frame: [0xDF, 0x12A, 0x194, 0x21],
        }
    }
}

/// The installer's paths.
pub struct InstallerPaths {
    /// The folder installed from: the CD or the download folder.
    pub game_dir: FolderText,
    /// The folder installed into.
    pub installed: FolderText,
    /// The folder typed on the page.
    pub typed: FolderText,
}

impl InstallerPaths {
    pub const fn new() -> Self {
        InstallerPaths {
            game_dir: FolderText::new(),
            installed: FolderText::new(),
            typed: FolderText::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_holds_its_text() {
        let folder = FolderText::new();
        assert!(folder.is_empty());
        folder.set("c:\\game\\");
        assert_eq!(folder.text(), "c:\\game\\");
        assert_eq!(folder.first_ascii(), b'c');
        folder.set(&"a".repeat(300));
        assert_eq!(folder.text().len(), 300);
    }

    #[test]
    fn a_folder_is_edited_from_a_character_on_and_takes_a_drive() {
        let folder = FolderText::new();
        folder.set("c:\\old");
        folder.set_from(2, "\\new\\");
        assert_eq!(folder.text(), "c:\\new\\");
        assert_eq!(folder.text_from(2), "\\new\\");
        folder.set_drive('d');
        assert_eq!(folder.text(), "d:\\new\\");
        assert!(folder.text_from(400).is_empty());
        folder.set_from(0, "\u{e7}a");
        assert_eq!(folder.first_ascii(), 0);
        // A text shorter than the place the edit starts at is not edited.
        folder.set_from(5, "zz");
        assert_eq!(folder.text(), "\u{e7}a");
    }

    #[test]
    fn the_uninstall_removes_the_saves_unless_they_are_kept() {
        let names = InstallerNames::new();
        assert_eq!(names.uninstall_script().len(), 3 + 4);
        names.keep_saves.set(true);
        assert_eq!(names.uninstall_script().len(), 3);
    }
}
