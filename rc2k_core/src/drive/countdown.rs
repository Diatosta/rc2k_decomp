//! The start's count down: a car's second of the count down and when its beep is cued; the beep
//! played for a listed car; a hold counted down after the start.

use crate::audio::voices::codriver_copy;
use crate::race::cars::DriverKind;

/// The count down's length in hundredths (held there) and the seconds it shows.
pub(crate) const LENGTH: u32 = 1500;
pub const SECONDS: u32 = 6;

/// What the count down does for one car this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beep {
    /// Finished, or not running: nothing.
    Idle,
    /// Before the count down's start: the time since it (below 0).
    Before(u32),
    /// The car's second (none from 6 on) and the hundredths past it; on a whole second that is
    /// not none the second's sound is cued (`Beep::cued_second`).
    At { second: Option<u32>, remainder: u32 },
}

/// For a car not finished and running, the time since the count down's start (`elapsed`, asked
/// only then), held at `LENGTH`, in seconds and hundredths.
pub fn countdown_beep(finished: u32, driver: DriverKind, elapsed: impl FnOnce() -> u32) -> Beep {
    if finished != 0 || driver == DriverKind::Empty {
        return Beep::Idle;
    }
    let mut t = elapsed();
    if (t as i32) < 0 {
        return Beep::Before(t);
    }
    if (t.wrapping_sub(LENGTH) as i32) >= 0 {
        t = LENGTH;
    }
    let (second, remainder) = (t / 100, t % 100);
    Beep::At {
        second: (second < SECONDS).then_some(second),
        remainder,
    }
}

impl Beep {
    /// The second whose sound is cued: a whole second that is not none.
    pub fn cued_second(self) -> Option<u32> {
        match self {
            Beep::At {
                second,
                remainder: 0,
            } => second,
            _ => None,
        }
    }
}

/// How the beep is played (the sound and its volume).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeepSound {
    /// The car's sound slot plus the beep.
    pub sound: u32,
    /// `BEEP_VOLUME` (-0x6F).
    pub volume: u32,
}

/// The beeps' volume.
pub(crate) const BEEP_VOLUME: u32 = 0xFFFF_FF91;

/// The beep for a listed car's sound slot (unsigned), played on its channel: the first two
/// players' are a pair of records, the split screen's third and fourth (slots 2 and 3, when
/// `players` says they speak) the pair's copies; none for other slots.
pub fn beep_sound(slot: u32, sound: u32, players: u32) -> Option<BeepSound> {
    let sound = match slot {
        0 | 1 => slot.wrapping_add(sound),
        2 | 3 if slot < players => codriver_copy(sound.wrapping_add(slot & 1))?,
        _ => return None,
    };
    Some(BeepSound {
        sound,
        volume: BEEP_VOLUME,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beeps() {
        assert_eq!(
            countdown_beep(1, DriverKind::Player, || unreachable!()),
            Beep::Idle
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Empty, || unreachable!()),
            Beep::Idle
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || u32::MAX),
            Beep::Before(u32::MAX)
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || 300),
            Beep::At {
                second: Some(3),
                remainder: 0,
            }
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || 300).cued_second(),
            Some(3)
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || 599),
            Beep::At {
                second: Some(5),
                remainder: 99,
            }
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || 599).cued_second(),
            None
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || 0x7FFF_FFFF),
            Beep::At {
                second: None,
                remainder: 0,
            }
        );
        assert_eq!(
            countdown_beep(0, DriverKind::Player, || 0x7FFF_FFFF).cued_second(),
            None
        );
    }

    #[test]
    fn beep_sounds() {
        use crate::audio::voices::{CODRIVER_COPIES, CODRIVER_FIRST};
        assert_eq!(beep_sound(2, 5, 2), None);
        assert_eq!(beep_sound(u32::MAX, 5, 2), None);
        // The third and fourth players' beeps are the voices' copies.
        assert_eq!(beep_sound(2, CODRIVER_FIRST + 8, 2), None);
        assert_eq!(beep_sound(2, 5, 4), None);
        assert_eq!(
            beep_sound(3, CODRIVER_FIRST + 8, 4),
            Some(BeepSound {
                sound: CODRIVER_COPIES + 9,
                volume: BEEP_VOLUME
            })
        );
        assert_eq!(
            beep_sound(1, 5, 2),
            Some(BeepSound {
                sound: 6,
                volume: BEEP_VOLUME
            })
        );
    }
}
