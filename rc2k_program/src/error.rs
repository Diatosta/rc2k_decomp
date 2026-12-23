//! Why a call to one of the game's functions failed.
//!
//! Every function of [`guest`](crate::guest) that asks the game something answers
//! `Result<_, Error>`. Each function's own docs list the errors it gives and when; the variants
//! here say the same from the other side. A handler usually passes an error on with `?`: an
//! [`Error`] becomes the handler's [`Failure`](crate::guest::Failure), whose text the player
//! and the game's log read.

use crate::api::HostError;
use core::fmt;

/// Why a call to the game failed. Its text (by `Display`) is a short phrase in plain words that
/// is true of every function that gives the error (`nothing of that name` for
/// [`Error::NotFound`], whether a file or a query's item was asked for): a handler that passes
/// the error on says what it was asking for (`map_err`), or the player reads the phrase alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Error {
    /// A path the function does not take: for [`read_file`](crate::guest::read_file) and the
    /// other reads, not a game path (empty, absolute, with `..`, a character a game path cannot
    /// hold, longer than [`MAX_PATH_BYTES`](crate::limits::MAX_PATH_BYTES)); for
    /// [`read_picture`](crate::guest::read_picture) and
    /// [`text_pixels`](crate::guest::text_pixels), not a picture or font file of the mod's
    /// `programs/` folder.
    BadPath,
    /// No file answers to the path (the reads, the pictures, the fonts), or a query names an
    /// item the game has none of ([`query`](crate::guest::query)).
    NotFound,
    /// The function is not for this program or this moment: a file the program may not read
    /// (or any file, in `init`), a query its handler may not ask, the store or the pictures
    /// asked by a course builder.
    NotAllowed,
    /// More than the function may take or give: a file larger than
    /// [`MAX_FILE_BYTES`](crate::limits::MAX_FILE_BYTES), a read past the read limits, an
    /// answer larger than the room the program gave, a value or a store larger than the
    /// store's limits, a picture or font file over its limits.
    TooBig,
    /// One call of the program has used up what a call may do of this function (reads, queries,
    /// writes to the store), or the program holds as many of a thing as it may (pictures, font
    /// files). The count of a call starts again at the next call.
    QuotaUsed,
    /// The player cancelled the course build ([`progress`](crate::guest::progress)): the
    /// builder should return at once, with any `Err`.
    Cancelled,
    /// An argument the function does not take: a store key with a character a key may not
    /// have, a query's arguments its topic does not take, a picture of a size outside the
    /// limits, a `done` larger than the `total` of [`progress`](crate::guest::progress).
    BadArgument,
    /// A pointer and length outside the program's memory. The crate's functions never give
    /// one; it is here for the code it stands for ([`HostError::BadRange`]).
    BadRange,
    /// Something the game does not have now: the championship's standings when the game has none
    /// to read, a picture id the program does not hold.
    NotKept,
    /// An answer this crate does not understand: a code the game's functions do not give, or
    /// an answer that does not read as what was asked. A game newer than the crate may give it.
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
            Some(HostError::QuotaUsed) => Error::QuotaUsed,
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
            Error::BadPath => "not a path the game takes",
            Error::NotFound => "nothing of that name",
            Error::NotAllowed => "not allowed to this program now",
            Error::TooBig => "more than the game takes or gives at once",
            Error::QuotaUsed => "more of these than a program may make or hold",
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
