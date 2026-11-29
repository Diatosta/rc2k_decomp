//! What stops the installer's work on the disk: the folder, the copy or the record that failed,
//! with the system's reason. The player sees one message page for all of them; the log says which.

use crate::errors::{BadInput, Refused};
use rc2k_core::files::io::IoFailure;

/// A step of the install that did not work, or the refusal that ends the program.
#[derive(Debug)]
pub enum InstallError {
    /// A folder that could not be entered or made.
    Folder { path: String, reason: String },
    /// A file that could not be copied.
    Copy {
        from: String,
        to: String,
        failure: IoFailure,
    },
    /// The installation's record that could not be written.
    Record { path: String, reason: String },
    /// The application's bundle that could not be made.
    #[cfg(target_os = "macos")]
    Application { reason: String },
    /// Not a failure of the disk: the program refuses and ends.
    Refused(Refused),
}

impl From<Refused> for InstallError {
    fn from(refused: Refused) -> Self {
        InstallError::Refused(refused)
    }
}

impl From<BadInput> for InstallError {
    fn from(refused: BadInput) -> Self {
        InstallError::Refused(refused.into())
    }
}

impl InstallError {
    /// The error with the folder `path` and the system's `reason`.
    pub fn folder(path: &str, reason: impl ToString) -> Self {
        InstallError::Folder {
            path: path.to_string(),
            reason: reason.to_string(),
        }
    }

    /// A failure logged, a refusal handed on: the way the install treats an error that is only
    /// told to the player.
    pub fn log_or_refuse(self) -> Result<(), Refused> {
        if let InstallError::Refused(refused) = self {
            return Err(refused);
        }
        crate::program_log::log(&format!("install: {self}"));
        Ok(())
    }
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstallError::Folder { path, reason } => {
                write!(f, "the folder \"{path}\": {reason}")
            }
            InstallError::Copy { from, to, failure } => {
                write!(f, "copying \"{from}\" to \"{to}\": {failure}")
            }
            InstallError::Record { path, reason } => {
                write!(f, "the record \"{path}\": {reason}")
            }
            #[cfg(target_os = "macos")]
            InstallError::Application { reason } => write!(f, "the application: {reason}"),
            InstallError::Refused(refused) => write!(f, "refused: {refused:?}"),
        }
    }
}
