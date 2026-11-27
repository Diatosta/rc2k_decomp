//! The installer and uninstaller, and what the game knows about its installation. Started among
//! the files of the game's CD (or its download folder) with no installation present, the program
//! runs the installer's pages (`run_installer`) instead of the game. The module also reads and
//! writes the installation's records (`var\ral.zog`, `var\install.cfg`), the languages file
//! `lang.cfg`, makes the menu shortcuts, and removes the game again.

pub(crate) mod config_files;
#[cfg(unix)]
pub(crate) mod mac_bundle;
pub(crate) mod owner;
pub(crate) mod record;
pub(crate) mod run_after_exit;
pub(crate) mod run_flags;
pub(crate) mod start_checks;

// The installer (`install::run_installer` and its tree). Helpers:
mod installer;
// The list-menu pages:
mod backdrop;
mod blit_glyph_list;
mod draw_pieces;
mod draw_string_list;
mod folders;
mod install_error;
mod install_files;
mod install_frames;
mod installed_folder;
mod list_drives;
mod list_folder_tree;
mod made_texts;
mod make_folders;
mod name_tables;
mod open_installer;
mod page_actions;
pub(crate) mod page_fonts;
mod page_key;
mod page_pieces;
mod page_state;
pub(crate) mod run_installer;
mod run_page;
mod run_pages;
mod run_script;
mod shortcuts;
mod store;
mod uninstall;
mod vars;
pub use vars::fixed::LANG_CFG;
