//! The installer's owner: its state in one struct, handed by reference to the code that runs it.

use crate::install::run_flags::RunFlags;
use crate::install::store::{DriveRows, InstallVars};
use crate::install::vars::{InstallerNames, InstallerPages, InstallerPaths, InstallerRun};

/// The installation's state.
pub struct Install {
    pub vars: InstallVars,
    /// The drive page's rows (`install::store`).
    pub drive_rows: DriveRows,
    pub run: InstallerRun,
    pub flags: RunFlags,
    pub names: InstallerNames,
    pub pages: InstallerPages,
    /// The item each page's list had highlighted when it was left.
    pub highlights: crate::install::page_state::Highlights,
    pub paths: InstallerPaths,
}

impl Install {
    /// The state at start-up: every store in its first state.
    pub const fn new() -> Self {
        Self {
            vars: InstallVars::new(),
            drive_rows: DriveRows::new(),
            run: InstallerRun::new(),
            flags: RunFlags::new(),
            names: InstallerNames::new(),
            pages: InstallerPages::new(),
            highlights: crate::install::page_state::Highlights::new(),
            paths: InstallerPaths::new(),
        }
    }
}
