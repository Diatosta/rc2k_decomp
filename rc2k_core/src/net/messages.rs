//! The messages the receiving thread takes, by their first byte: a chat line, the host's two calls
//! to wait for everyone (with the round) and the other machines' answers to them, and
//! the race's messages (top bit set) that go into the sender's inbox.

use crate::net::ids::PlayerId;
#[cfg(test)]
use crate::net::inbox::LONGEST;
use crate::net::players::State;

/// A chat line: the text follows the byte.
pub(crate) const CHAT: u8 = 0x22;
/// A chat line as the host orders it: the host's number for the line, the author's player id
/// (4 bytes each, little-endian) and the text follow the byte. Every machine, the author's too,
/// shows the lines the host sends.
pub(crate) const CHAT_RELAYED: u8 = 0x23;
/// The host's call: everyone ready for the race (answered `READY_ANSWER`).
pub(crate) const ALL_READY: u8 = 0x40;
pub const READY_ANSWER: u8 = 0x41;
/// The host's call: everyone done with the race (answered `DONE_ANSWER`).
pub(crate) const ALL_DONE: u8 = 0x50;
pub const DONE_ANSWER: u8 = 0x51;
/// A machine's loading progress: the byte, then the percentage (0 ..= 100).
pub const LOADING: u8 = 0x60;
/// A machine's progress through the stage it is racing: the byte, then the percentage
/// (0 ..= 100). A copy that does not know the byte drops the message.
pub const PROGRESS: u8 = 0x61;
/// A bot's race message, sent by the host for a computer driver's car: the byte, the car's number,
/// then the sequence byte (top bit set) and the payload as a race message has them.
pub(crate) const BOT_RACE: u8 = 0x62;
/// A machine's course, built for a network race on a course a program builds: the byte, then the
/// course's 32-byte hash (`net::course`). A copy that does not know the byte drops the message.
pub const COURSE_BUILT: u8 = 0x63;
/// The host's call that the race will not start: a machine built another course. The byte, then
/// the reason's text (`net::course`).
pub const COURSE_REFUSED: u8 = 0x64;
/// A race message's bit.
pub(crate) const RACE_BIT: u8 = 0x80;

/// A message's kind, by its first byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chat,
    /// `ALL_READY` / `ALL_DONE`, answered with `reply`; `ready` for the first.
    Call {
        reply: u8,
        ready: bool,
    },
    /// `READY_ANSWER` / `DONE_ANSWER`.
    Answer,
    Race,
    Other,
}

impl Kind {
    pub fn of(first: u8) -> Kind {
        match first {
            CHAT => Kind::Chat,
            ALL_READY => Kind::Call {
                reply: READY_ANSWER,
                ready: true,
            },
            ALL_DONE => Kind::Call {
                reply: DONE_ANSWER,
                ready: false,
            },
            READY_ANSWER | DONE_ANSWER => Kind::Answer,
            b if b & RACE_BIT != 0 => Kind::Race,
            _ => Kind::Other,
        }
    }
}

/// Whether a call or an answer (`length` bytes) is of this round: two bytes, the second
/// the round (`round_and_sync`, asked only then: the second byte, the round now).
pub fn this_round(length: u32, round_and_sync: impl FnOnce() -> (u8, u8)) -> bool {
    length == 2 && {
        let (round, sync) = round_and_sync();
        round == sync
    }
}

/// Whether a call is answered: of this round, on a machine not the host (`own_state` its
/// record's state).
/// Whether a message of the host's kind (the calls, the host's order for a chat line, the
/// bots' race messages) came from the session's host: its sender is the host's player. A
/// sender's own player data says whether it is the host, and any machine can claim that.
pub fn from_host(sender: PlayerId, host: Option<PlayerId>) -> bool {
    host == Some(sender)
}

pub fn answers_call(this_round: bool, own_state: State) -> bool {
    this_round && !own_state.is_host()
}

/// Whether an answer is noted: of this round, on the host.
pub fn notes_answer(this_round: bool, own_state: State) -> bool {
    this_round && own_state.is_host()
}

/// A call's answer as sent: the reply byte, then the round.
pub fn answer(reply: u8, sync: u8) -> u16 {
    (sync as u16) << 8 | reply as u16
}

#[cfg(test)]
/// Whether a race message's bytes after its first (`length`, unsigned: none wraps) fit the
/// inbox's record.
pub(crate) fn race_fits(length: u32) -> bool {
    length <= LONGEST
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_hosts_player_is_the_host() {
        let id = |n| PlayerId::new(n).unwrap();
        assert!(super::from_host(id(5), Some(id(5))));
        assert!(!super::from_host(id(6), Some(id(5))));
        assert!(!super::from_host(id(5), None));
    }

    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(Kind::of(0x22), Kind::Chat);
        assert_eq!(
            Kind::of(0x50),
            Kind::Call {
                reply: 0x51,
                ready: false
            }
        );
        assert_eq!(Kind::of(0x41), Kind::Answer);
        assert_eq!(Kind::of(0x81), Kind::Race);
        assert_eq!(Kind::of(0x7F), Kind::Other);
        assert!(this_round(2, || (5, 5)));
        assert!(!this_round(3, || unreachable!()));
        assert!(!this_round(2, || (4, 5)));
        assert!(answers_call(true, State::default()) && !answers_call(true, State::HOST));
        assert!(notes_answer(true, State::HOST) && !notes_answer(false, State::HOST));
        assert_eq!(answer(0x41, 7), 0x0741);
        assert!(race_fits(0xFE) && !race_fits(0xFF) && !race_fits(u32::MAX));
    }
}
