//! The error a program sees when a game function does not do what it asked: one enum, so a
//! program's author reads names and never codes.

use crate::api::HostError;
use core::fmt;

/// Why a call to the game failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Error {
    /// Not a game path (empty, absolute, `..`, too long, not text).
    BadPath,
    /// No game file answers to the path.
    NotFound,
    /// A file this kind of program may not read.
    NotAllowed,
    /// More than one call or the run may take.
    TooBig,
    /// More calls than the run may make.
    QuotaUsed,
    /// The player cancelled: the program should return.
    Cancelled,
    /// An argument the function does not take.
    BadArgument,
    /// A pointer and length outside the program's memory (a wrapper never makes one).
    BadRange,
    /// Something the game does not keep now.
    NotKept,
    /// An answer this version of the game does not define.
    Unexpected,
    /// No game runs the program: it was built for the developer's machine (a test, an example),
    /// where the game's functions have nothing to answer with.
    NoGame,
}

/// What the game's functions answer on the developer's machine, where no game runs: not one of
/// the game's own codes.
#[cfg(feature = "guest")]
pub(crate) const NO_GAME_CODE: i32 = i32::MIN;

impl Error {
    /// The error a negative code stands for.
    #[doc(hidden)]
    pub fn from_code(code: i32) -> Error {
        #[cfg(feature = "guest")]
        if code == NO_GAME_CODE {
            return Error::NoGame;
        }
        match HostError::from_code(code) {
            Some(HostError::BadRange) => Error::BadRange,
            Some(HostError::BadPath) => Error::BadPath,
            Some(HostError::NotFound) => Error::NotFound,
            Some(HostError::NotAllowed) => Error::NotAllowed,
            Some(HostError::TooBig) => Error::TooBig,
            Some(HostError::Quota) => Error::QuotaUsed,
            Some(HostError::BadArgument) => Error::BadArgument,
            Some(HostError::NotKept) => Error::NotKept,
            None => Error::Unexpected,
        }
    }

    /// A function's answer that is a count: the count, or the error a negative one is.
    #[doc(hidden)]
    pub fn count(answer: i32) -> Result<usize, Error> {
        usize::try_from(answer).map_err(|_| Error::from_code(answer))
    }

    /// A function's answer that is a size.
    #[doc(hidden)]
    pub fn size(answer: i64) -> Result<u64, Error> {
        u64::try_from(answer)
            .map_err(|_| i32::try_from(answer).map_or(Error::Unexpected, Error::from_code))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::BadPath => "not a game path",
            Error::NotFound => "no such game file",
            Error::NotAllowed => "a file this kind of program may not read",
            Error::TooBig => "more than one call or the run may take",
            Error::QuotaUsed => "more calls than the run may make",
            Error::Cancelled => "the player cancelled",
            Error::BadArgument => "an argument the function does not take",
            Error::BadRange => "a range outside the program's memory",
            Error::NotKept => "something the game does not keep now",
            Error::Unexpected => "an answer this game does not define",
            Error::NoGame => "no game runs the program",
        })
    }
}

#[cfg(feature = "guest")]
impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_host_error_has_its_own_name() {
        let mut seen = alloc::vec::Vec::new();
        for e in HostError::ALL {
            let err = Error::from_code(e.code());
            assert!(!seen.contains(&err));
            seen.push(err);
        }
        assert_eq!(Error::from_code(-99), Error::Unexpected);
    }

    #[test]
    fn counts_and_sizes_are_told_from_errors() {
        assert_eq!(Error::count(12), Ok(12));
        assert_eq!(Error::count(0), Ok(0));
        assert_eq!(
            Error::count(HostError::NotFound.code()),
            Err(Error::NotFound)
        );
        assert_eq!(Error::size(1 << 40), Ok(1 << 40));
        assert_eq!(Error::size(-4), Err(Error::NotAllowed));
        assert_eq!(Error::size(i64::MIN), Err(Error::Unexpected));
    }
}
