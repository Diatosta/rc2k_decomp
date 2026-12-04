//! Why a network call failed. The numbers are DirectPlay's results, which the protocol carries
//! when a host refuses a machine or an op, so they must not change.

use std::fmt;

/// A network call's failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetError {
    /// Only the session's host may do it.
    AccessDenied,
    AlreadyInitialized,
    /// A session could not be hosted (its port is held, or no connection can listen).
    CantCreateSession,
    /// The session takes no more players or groups, or the one asked for does not fit.
    CantAddPlayer,
    InvalidGroup,
    InvalidParams,
    /// The host is locked by a password and the proof of it was wrong or missing.
    InvalidPassword,
    InvalidPlayer,
    NoConnection,
    /// The session takes no new players.
    NoNewPlayers,
    /// The session to join is not among those found.
    NoSessions,
    SessionLost,
    Timeout,
    /// The call needs the connection (or the session) it has not got.
    Uninitialized,
    /// The other machine runs another version of the protocol.
    Version,
    /// A result another machine sent that this one has no name for.
    Other(u32),
}

impl NetError {
    /// The result number that stands for the failure on the wire.
    pub const fn code(self) -> u32 {
        match self {
            NetError::AccessDenied => 0x8877_000A,
            NetError::AlreadyInitialized => 0x8877_0005,
            NetError::CantCreateSession => 0x8877_0046,
            NetError::CantAddPlayer => 0x8877_0028,
            NetError::InvalidGroup => 0x8877_009B,
            NetError::InvalidParams => 0x8007_0057,
            NetError::InvalidPassword => 0x8877_00E1,
            NetError::InvalidPlayer => 0x8877_0096,
            NetError::NoConnection => 0x8877_00AA,
            NetError::NoNewPlayers => 0x8877_014A,
            NetError::NoSessions => 0x8877_00DC,
            NetError::SessionLost => 0x8877_0136,
            NetError::Timeout => 0x8877_00F0,
            NetError::Uninitialized => 0x8877_0140,
            NetError::Version => 0x8877_00E0,
            NetError::Other(code) => code,
        }
    }

    /// The failure a result number stands for.
    pub const fn from_code(code: u32) -> NetError {
        match code {
            0x8877_000A => NetError::AccessDenied,
            0x8877_0005 => NetError::AlreadyInitialized,
            0x8877_0046 => NetError::CantCreateSession,
            0x8877_0028 => NetError::CantAddPlayer,
            0x8877_009B => NetError::InvalidGroup,
            0x8007_0057 => NetError::InvalidParams,
            0x8877_00E1 => NetError::InvalidPassword,
            0x8877_0096 => NetError::InvalidPlayer,
            0x8877_00AA => NetError::NoConnection,
            0x8877_014A => NetError::NoNewPlayers,
            0x8877_00DC => NetError::NoSessions,
            0x8877_0136 => NetError::SessionLost,
            0x8877_00F0 => NetError::Timeout,
            0x8877_0140 => NetError::Uninitialized,
            0x8877_00E0 => NetError::Version,
            other => NetError::Other(other),
        }
    }
}

/// The result number of an outcome (0 for success), as the wire and the log carry it.
pub const fn result_code<T>(outcome: &Result<T, NetError>) -> u32 {
    match outcome {
        Ok(_) => 0,
        Err(e) => e.code(),
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self {
            NetError::AccessDenied => "only the host may do that",
            NetError::AlreadyInitialized => "the connection is already set",
            NetError::CantCreateSession => "the session could not be hosted",
            NetError::CantAddPlayer => "the session takes no more players",
            NetError::InvalidGroup => "no such group",
            NetError::InvalidParams => "the call's parameters are not valid",
            NetError::InvalidPassword => "the password is wrong",
            NetError::InvalidPlayer => "no such player",
            NetError::NoConnection => "no connection to the host",
            NetError::NoNewPlayers => "the session takes no new players",
            NetError::NoSessions => "the session is not among those found",
            NetError::SessionLost => "the session is lost",
            NetError::Timeout => "the host did not answer in time",
            NetError::Uninitialized => "no connection or session yet",
            NetError::Version => "the other machine runs another version",
            NetError::Other(code) => return write!(f, "error {code:#x}"),
        };
        f.write_str(what)
    }
}

impl std::error::Error for NetError {}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMED: [NetError; 15] = [
        NetError::AccessDenied,
        NetError::AlreadyInitialized,
        NetError::CantCreateSession,
        NetError::CantAddPlayer,
        NetError::InvalidGroup,
        NetError::InvalidParams,
        NetError::InvalidPassword,
        NetError::InvalidPlayer,
        NetError::NoConnection,
        NetError::NoNewPlayers,
        NetError::NoSessions,
        NetError::SessionLost,
        NetError::Timeout,
        NetError::Uninitialized,
        NetError::Version,
    ];

    /// Every failure reads back from its number, and a number with no name keeps itself.
    #[test]
    fn a_failure_round_trips_through_its_number() {
        for e in NAMED {
            assert_eq!(NetError::from_code(e.code()), e);
        }
        assert_eq!(NetError::from_code(0x1234), NetError::Other(0x1234));
        assert_eq!(NetError::Other(0x1234).code(), 0x1234);
    }

    /// The numbers the protocol's refusals carry (DirectPlay's, and two of the protocol's own).
    #[test]
    fn the_wire_numbers_are_kept() {
        assert_eq!(NetError::Version.code(), 0x8877_00E0);
        assert_eq!(NetError::InvalidPassword.code(), 0x8877_00E1);
        assert_eq!(NetError::NoNewPlayers.code(), 0x8877_014A);
        assert_eq!(NetError::InvalidPlayer.code(), 0x8877_0096);
        assert_eq!(NetError::SessionLost.code(), 0x8877_0136);
    }

    #[test]
    fn an_outcome_has_its_number() {
        assert_eq!(result_code(&Ok::<_, NetError>(5)), 0);
        assert_eq!(result_code::<()>(&Err(NetError::Timeout)), 0x8877_00F0);
    }
}
