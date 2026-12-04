//! Why a PCX picture was not read: the failures a file can have, apart from the data the
//! readers refuse (which ends the picture's load as damaged, see `read_picture_file`).

use crate::errors::BadInput;

/// What went wrong with a picture file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFailure {
    /// The file could not be opened (there is none).
    Missing,
    /// The header could not be read whole.
    HeaderUnreadable,
    /// The header says a number of planes the readers do not decode.
    UnsupportedPlanes,
    /// The palette at the end of the file could not be read.
    PaletteUnreadable,
    /// The file was decoded but closing it failed.
    CloseFailed,
}

impl PictureFailure {
    /// The reason as the log says it.
    pub fn why(self) -> &'static str {
        match self {
            PictureFailure::Missing => "the file could not be opened",
            PictureFailure::HeaderUnreadable => "the header could not be read",
            PictureFailure::UnsupportedPlanes => "the number of planes is not one the game reads",
            PictureFailure::PaletteUnreadable => "the palette could not be read",
            PictureFailure::CloseFailed => "the file could not be closed",
        }
    }
}

/// Why a picture read did not give a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureError {
    /// The file is missing or cannot be read as a picture of the kinds there are.
    Failed(PictureFailure),
    /// The file's data is refused.
    Refused(BadInput),
}

impl From<BadInput> for PictureError {
    fn from(refused: BadInput) -> Self {
        PictureError::Refused(refused)
    }
}

impl From<PictureFailure> for PictureError {
    fn from(failure: PictureFailure) -> Self {
        PictureError::Failed(failure)
    }
}

/// A picture read as the callers that ask "was one read" take it: a refusal is theirs to
/// handle, a failure is no picture, and any but a missing file is logged with its reason (a
/// missing file is how the callers try another name).
pub fn was_read(read: Result<(), PictureError>, path: &[u8]) -> Result<bool, BadInput> {
    match read {
        Ok(()) => Ok(true),
        Err(PictureError::Refused(refused)) => Err(refused),
        Err(PictureError::Failed(PictureFailure::Missing)) => Ok(false),
        Err(PictureError::Failed(failure)) => {
            crate::program_log::log(&format!(
                "gfx: the picture {} was not read: {}",
                String::from_utf8_lossy(path),
                failure.why()
            ));
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a refusal is passed on; a failure is no picture, and a read is a picture.
    #[test]
    fn a_read_answers_yes_no_or_refuses() {
        let path = b"files\\d\\gfx\\x.pcx";
        assert_eq!(was_read(Ok(()), path), Ok(true));
        assert_eq!(
            was_read(Err(PictureFailure::Missing.into()), path),
            Ok(false)
        );
        assert_eq!(
            was_read(Err(PictureFailure::CloseFailed.into()), path),
            Ok(false)
        );
        assert_eq!(
            was_read(Err(BadInput("past").into()), path),
            Err(BadInput("past"))
        );
    }
}
