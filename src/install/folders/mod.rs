//! How the installer names, checks, makes and measures folders on each system, chosen at build
//! time as `Native` through `Folders`: `windows` (`c:\..\` lower case, its bad characters, the
//! drive's room, the drive page) and `unix` (native paths shown whole, `~` may be typed for the
//! home folder, no drive page, the room of the folder's file system). macOS takes the `unix`
//! rules with its own first folder. A new system is one more implementation and its line in
//! `Native`. A folder is text in the system's one form (`normalised`); where a system's rules
//! read the game's own bytes (Windows), the conversion is that system's.

use crate::errors::BadInput;
use crate::install::install_error::InstallError;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

/// The room where a folder would go.
pub enum Room {
    /// So many KB.
    Kb(u32),
    /// Not measured (a network path's).
    #[cfg_attr(not(windows), allow(dead_code))] // reason: only the Windows rules have one
    Unmeasured,
    /// It could not be read (the path is refused).
    Unreadable,
}

/// The current folder, asked for only when a path is empty.
pub type Current<'a> = &'a mut dyn FnMut() -> Result<Option<String>, BadInput>;

pub trait Folders {
    /// Whether a drive is chosen before the folder (the Windows drive page).
    const DRIVES: bool;

    /// The folder page's first text; None for the default (strings 0x9F, 0xA0).
    fn first_folder() -> Option<String>;

    /// A path (as typed or recorded) in the installer's one form of a folder: ending in its
    /// separator; None if the path is not taken. Empty: the current folder.
    fn normalised(path: &str, current: Current) -> Result<Option<String>, BadInput>;

    /// Whether a folder in that form has a name the system refuses.
    fn bad_name(folder: &str) -> Result<bool, BadInput>;

    /// The folder at `at` (that form) and those above it made; the folder that could not be,
    /// if there is one.
    fn make(at: &str) -> Result<(), InstallError>;

    /// The room where the folder (that form) would go.
    fn room(folder: &str, system: &crate::system::owner::System) -> Room;

    /// A folder in that form as the folder page shows it.
    fn shown(folder: &str) -> String;

    /// The folder field's width in pixels, given the field record's own width (its +6).
    fn field_width(record_width: u16) -> u16;

    /// The folder field's most bytes, given the field record's own most (its +1). The buffers hold
    /// 256, with the game's folders still to go after it.
    fn field_most(record_most: u8) -> u8;
}

#[cfg(windows)]
pub type Native = windows::Windows;
#[cfg(unix)]
pub type Native = unix::Unix;
