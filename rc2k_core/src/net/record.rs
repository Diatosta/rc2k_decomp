//! A player's record, the 20 bytes of player data each machine keeps for its player: +0 the state
//! (`crate::net::players`' bits), +1 the opponents' settings (the host's: how many different cars
//! the computer drivers have and which, `crate::race::opponents::Rules::byte`), +2 its
//! colours, +3 the nationality, +4 the stage, +5 its direction, +6 the race number, +7 a random byte,
//! +8 the race's time, +0xC the total, +0x10 the car, a dword (mods add any number of cars); and what
//! a race is set up from it.

use crate::Invalid;
use crate::net::players::State;
use crate::race::outcome::RaceOutcome;

pub const STATE: usize = 0;
/// The opponents' settings, read from the host's record.
pub const OPPONENTS: usize = 1;
pub const COLOURS: usize = 2;
pub(crate) const NATIONALITY: usize = 3;
pub const STAGE: usize = 4;
pub const DIRECTION: usize = 5;
pub(crate) const RACE_NUMBER: usize = 6;
pub const RANDOM: usize = 7;
/// The car's number, a little-endian dword after the original record's 16 bytes.
pub const CAR: usize = 16;
/// The record's length in bytes.
pub const LEN: usize = CAR + 4;

/// A player's record as it travels: the `LEN` bytes of player data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub state: State,
    /// The opponents' settings as `crate::race::opponents::Rules::byte` packs them.
    pub opponents: u8,
    pub car: u32,
    pub colours: u8,
    pub nationality: u8,
    pub stage: u8,
    pub direction: u8,
    pub race_number: u8,
    pub random: u8,
    /// The race's time (`NO_TIME` before one).
    pub race_time: u32,
    pub total: u32,
}

/// The nationalities a record may name (the flags the lobby has sprites for).
pub const NATIONALITIES: u8 = 40;

impl Record {
    /// The record with what no honest machine sends put right, so that the lobby and the race
    /// set-up never index past their tables: a car past the `cars` in force becomes car 0, a
    /// nationality past the flags nationality 0, opponents' settings that name none the
    /// original's. Returns the record and whether it changed.
    pub fn sanitised(mut self, cars: usize) -> (Record, bool) {
        let mut changed = false;
        if self.car as usize >= cars {
            self.car = 0;
            changed = true;
        }
        if self.nationality >= NATIONALITIES {
            self.nationality = 0;
            changed = true;
        }
        if crate::race::opponents::Rules::from_byte(self.opponents).is_none() {
            self.opponents = crate::race::opponents::Rules::default().byte();
            changed = true;
        }
        (self, changed)
    }

    /// The record of a player who is not the session's host, with the host's mark taken off: the
    /// mark is the player's own word, and whoever carries it sets the stage, the direction and
    /// the opponents for everybody. Returns the record and whether it changed.
    pub fn as_guest(mut self) -> (Record, bool) {
        let marked = self.state.byte() & State::HOST.byte() != 0;
        self.state = State::from_byte(self.state.byte() & !State::HOST.byte());
        (self, marked)
    }

    /// The record's bytes: the single bytes in order, then the three little-endian dwords.
    pub fn to_bytes(&self) -> [u8; LEN] {
        let mut b = [0u8; LEN];
        b[STATE] = self.state.byte();
        b[OPPONENTS] = self.opponents;
        b[COLOURS] = self.colours;
        b[NATIONALITY] = self.nationality;
        b[STAGE] = self.stage;
        b[DIRECTION] = self.direction;
        b[RACE_NUMBER] = self.race_number;
        b[RANDOM] = self.random;
        b[8..12].copy_from_slice(&self.race_time.to_le_bytes());
        b[12..CAR].copy_from_slice(&self.total.to_le_bytes());
        b[CAR..].copy_from_slice(&self.car.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8; LEN]) -> Record {
        Record {
            state: State::from_byte(b[STATE]),
            opponents: b[OPPONENTS],
            car: u32::from_le_bytes([b[CAR], b[CAR + 1], b[CAR + 2], b[CAR + 3]]),
            colours: b[COLOURS],
            nationality: b[NATIONALITY],
            stage: b[STAGE],
            direction: b[DIRECTION],
            race_number: b[RACE_NUMBER],
            random: b[RANDOM],
            race_time: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            total: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        }
    }
}

/// The stage a record names when none was chosen (the chosen stage 0), with direction 0.
pub(crate) const DEFAULT_STAGE: u8 = 0x29;

/// This machine's player as its record starts (`fill_own_player`): what the record's
/// first seven bytes become, the state 0; the random byte and the car go in after.
pub fn own_record(
    colours: u8,
    nationality: u8,
    stage: u8,
    direction: u8,
    race_number: u8,
) -> [u8; RANDOM] {
    let (stage, direction) = if stage == 0 {
        (DEFAULT_STAGE, 0)
    } else {
        (stage, direction)
    };
    let mut out = [0u8; RANDOM];
    out[COLOURS] = colours;
    out[NATIONALITY] = nationality;
    out[STAGE] = stage;
    out[DIRECTION] = direction;
    out[RACE_NUMBER] = race_number;
    out
}

/// The most players a race's tables hold.
pub(crate) const RACE_PLAYERS: u32 = 8;

/// A race's players: refused, none or more than the tables' eight.
pub fn race_players(players: u32) -> Result<u32, Invalid> {
    if players == 0 || players > RACE_PLAYERS {
        return Err(Invalid("no players, or more than eight"));
    }
    Ok(players)
}

/// A player's place in the race, from its record (`byte`, asked of the offsets read, the
/// direction only for the host).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub car: u32,
    pub colours: u32,
    pub race_number: u32,
    /// The host's stage (low seven bits) and direction (bit 0).
    pub stage: Option<(u32, u32)>,
}

pub fn seat(byte: impl Fn(usize) -> u8) -> Seat {
    let car = u32::from_le_bytes([byte(CAR), byte(CAR + 1), byte(CAR + 2), byte(CAR + 3)]);
    let colours = byte(COLOURS) as u32;
    let race_number = byte(RACE_NUMBER) as u32;
    let stage = byte(STAGE) as u32;
    let stage = State::from_byte(byte(STATE))
        .is_host()
        .then(|| (stage & 0x7F, byte(DIRECTION) as u32 & 1));
    Seat {
        car,
        colours,
        race_number,
        stage,
    }
}

/// The first player that is not the host among `count` (`state_of` each in turn; the first
/// looked at even with none), or `None`.
pub fn first_not_host(count: u32, state_of: impl Fn(u32) -> State) -> Option<u32> {
    let mut n = 0u32;
    loop {
        if !state_of(n).is_host() {
            return Some(n);
        }
        n = n.wrapping_add(1);
        if n >= count {
            return None;
        }
    }
}

/// Whether a car's outcome says its race was not finished (no result).
pub fn not_finished(outcome: RaceOutcome) -> bool {
    outcome == RaceOutcome::NoResult
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_cannot_carry_the_hosts_mark() {
        let honest = Record {
            state: State::READY,
            ..Record::default()
        };
        assert_eq!(honest.as_guest(), (honest, false));
        let (fixed, changed) = Record {
            state: State::HOST.with(State::READY),
            stage: 7,
            ..Record::default()
        }
        .as_guest();
        assert!(changed);
        assert_eq!((fixed.state, fixed.stage), (State::READY, 7));
    }

    #[test]
    fn a_car_or_flag_past_the_tables_is_put_back_to_the_first() {
        let honest = Record {
            car: 0x2F,
            nationality: NATIONALITIES - 1,
            ..Record::default()
        };
        assert_eq!(honest.sanitised(0x30), (honest, false));
        let bad = Record {
            car: 0x30,
            nationality: NATIONALITIES,
            colours: 9,
            ..Record::default()
        };
        let (fixed, changed) = bad.sanitised(0x30);
        assert!(changed);
        assert_eq!((fixed.car, fixed.nationality, fixed.colours), (0, 0, 9));
    }

    #[test]
    fn opponents_settings_that_name_none_become_the_originals() {
        use crate::race::opponents::{Rules, Which};
        let five_any = Rules::held(5, Which::Any).byte();
        let honest = Record {
            opponents: five_any,
            ..Record::default()
        };
        assert_eq!(honest.sanitised(0x30), (honest, false));
        assert_eq!(honest.to_bytes()[OPPONENTS], five_any);
        let bad = Record {
            opponents: 0xFF,
            ..Record::default()
        };
        let (fixed, changed) = bad.sanitised(0x30);
        assert!(changed);
        assert_eq!(Rules::from_byte(fixed.opponents), Some(Rules::default()));
    }

    #[test]
    fn records() {
        assert_eq!(own_record(4, 5, 7, 1, 9), [0, 0, 4, 5, 7, 1, 9]);
        assert_eq!(own_record(4, 5, 0, 1, 9), [0, 0, 4, 5, 0x29, 0, 9]);
        assert!(State::from_byte(0x11).is_host() && !State::from_byte(0x01).is_host());
        assert!(race_players(0).is_err());
        assert!(race_players(9).is_err());
        assert_eq!(race_players(8), Ok(8));
        let mut host = [0u8; LEN];
        host[..8].copy_from_slice(&[0x10, 0, 6, 0, 0x85, 3, 7, 0]);
        host[CAR] = 5;
        assert_eq!(
            seat(|n| host[n]),
            Seat {
                car: 5,
                colours: 6,
                race_number: 7,
                stage: Some((5, 1))
            }
        );
        let mut other = [0u8; LEN];
        other[..8].copy_from_slice(&[0, 0, 6, 0, 0x85, 3, 7, 0]);
        assert_eq!(seat(|n| other[n]).stage, None);
        let states = [0x10u8, 0x10, 1].map(State::from_byte);
        assert_eq!(first_not_host(3, |n| states[n as usize]), Some(2));
        assert_eq!(first_not_host(2, |n| states[n as usize]), None);
        assert_eq!(first_not_host(0, |n| states[n as usize]), None);
        assert_eq!(first_not_host(0, |_| State::default()), Some(0));
        assert!(not_finished(RaceOutcome::NoResult));
        assert!(!not_finished(RaceOutcome::Finished(3)));
        assert!(!not_finished(RaceOutcome::Left));
    }

    #[test]
    fn record_round_trips_in_every_state() {
        let states = [
            State::default(),
            State::READY,
            State::WAITING,
            State::RACED,
            State::HOST,
            State::HOST.with(State::READY),
            State::RACED.with(State::HOST),
            State::LEFT_OUT.with(State::WAITING),
            State::from_byte(0xFF),
        ];
        for state in states {
            let record = Record {
                state,
                opponents: 0b1101,
                car: 0x0B,
                colours: 0x22,
                nationality: 0x33,
                stage: DEFAULT_STAGE,
                direction: 1,
                race_number: 0x0C,
                random: 0x5A,
                race_time: 0x0102_0304,
                total: u32::MAX,
            };
            let bytes = record.to_bytes();
            assert_eq!(bytes[STATE], state.byte());
            assert_eq!(&bytes[8..CAR], [4, 3, 2, 1, 255, 255, 255, 255]);
            assert_eq!(&bytes[CAR..], record.car.to_le_bytes());
            assert_eq!(Record::from_bytes(&bytes), record);
        }
        let own = own_record(2, 3, 4, 1, 5);
        let mut bytes = [0u8; LEN];
        bytes[..RANDOM].copy_from_slice(&own);
        assert_eq!(Record::from_bytes(&bytes).stage, 4);
        assert_eq!(Record::from_bytes(&bytes).state, State::default());
    }
}
