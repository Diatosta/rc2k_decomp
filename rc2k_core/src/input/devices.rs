//! A player's input device: what a reading is, the device kinds, the device command's steps.
//! The reading itself is `input::profile::readings`.

use crate::Invalid;
use crate::system::time::Millis;

/// All of a reading: left (whose axis is negated), and the others.
pub(crate) const FULL_LEFT: u32 = 0xFFFF_FF00;
pub const FULL: u32 = 0x100;

/// The bits a reading has with the hat centred.
pub const HAT_CENTRED: u32 = 0xE00;

/// The key table the bindings' keys index (256 bytes).
pub type KeyTable = [u8; 0x100];
/// The device's state (DirectInput's `DIJOYSTATE`, 0x50 bytes).
pub type State = [u8; 0x50];

/// The bit of a reading whose steering is a key's or a button's: all of it or none.
pub const STEERED_BY_BUTTON: u32 = 0x1000;

/// A reading of a device: steering, brake, throttle and the bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Readings {
    pub steering: u32,
    pub brake: u32,
    pub throttle: u32,
    pub bits: u32,
}

impl Readings {
    /// A device with nothing read: no axes, the hat centred.
    pub const CLEARED: Self = Self {
        steering: 0,
        brake: 0,
        throttle: 0,
        bits: HAT_CENTRED,
    };

    /// Whether a key or a button steers, not an axis.
    pub fn steered_by_button(&self) -> bool {
        self.bits & STEERED_BY_BUTTON != 0
    }
}

/// One player on two devices: the second's three readings added to the first's, and of its bits
/// those of 0x70FF.
pub fn merge_readings(first: &mut Readings, second: &Readings) {
    first.steering = first.steering.wrapping_add(second.steering);
    first.brake = first.brake.wrapping_add(second.brake);
    first.throttle = first.throttle.wrapping_add(second.throttle);
    first.bits |= second.bits & 0x70FF;
}

/// How a device's axes are used: 1 digital (every reading all or nothing), 2 one axis for
/// throttle and brake, 3 an axis each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Digital,
    Combined,
    Separate,
}

impl DeviceKind {
    /// The kind a settings word names (1 ..= 3); `None` for any other word.
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Digital),
            2 => Some(Self::Combined),
            3 => Some(Self::Separate),
            _ => None,
        }
    }

    /// The word the kind is kept as (in the logs and the saved controls).
    pub fn code(self) -> u32 {
        match self {
            Self::Digital => 1,
            Self::Combined => 2,
            Self::Separate => 3,
        }
    }

    /// The device's kind from the controls' sensitivity level (0 gives `Combined`); refused: a
    /// level past 3.
    pub fn from_level(level: u32) -> Result<Self, Invalid> {
        if level == 0 {
            return Ok(Self::Combined);
        }
        Self::from_code(level).ok_or(Invalid("a controller sensitivity level past 3"))
    }

    /// Whether a device of this kind reads two axes of the state (all but the third kind).
    pub fn reads_two_axes(self) -> bool {
        self != Self::Separate
    }
}

/// The twelve bindings of a device's record, in the record's order: each (the player's controls'
/// key byte, the controls' word).
pub const DEVICE_BINDINGS: [(usize, usize); 12] = [
    (0x54, 0x2C),
    (0x55, 0x30),
    (0x56, 0x24),
    (0x57, 0x28),
    (0x59, 0x34),
    (0x5A, 0x38),
    (0x58, 0x3C),
    (0x5B, 0x4C),
    (0x5C, 0x48),
    (0x5D, 0x40),
    (0x5E, 0x44),
    (0x5F, 0x50),
];

/// A step of the input thread's device command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandStep {
    /// The force feedback's race-on flag, the effects' switch.
    EffectsOn(bool),
    Release(usize),
    Acquire(usize),
    EndEffects,
    Tick,
    /// Device `device` set up from player `device`'s controls.
    SetUp(usize),
    /// The device's read flag set to the value given.
    Reading(usize, bool),
    /// Player 2's controller made none when it is player 1's.
    SecondApart,
    /// Player `n`'s (3 or 4) controller made none when an earlier player has it.
    ApartFrom(usize),
    BeginEffects,
}

/// What the game's thread asks the input thread to do with the devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceCommand {
    /// Give device `device` back and acquire it again with its record's new settings.
    Reacquire { device: usize },
    /// The race's end: the effects off and ended, both devices (and the third's and fourth's)
    /// given back and no longer read.
    EndRace,
    /// The race's start: the devices set up from the players' controls and read, the effects
    /// begun.
    StartRace,
    /// Player 1's device changed during a race (a phone's touch pad and a controller changing
    /// places): set up again for the controls it has now.
    SwitchPlayerOne,
}

impl DeviceCommand {
    /// The command as one word for a mailbox: the kind in the low byte, the device in the next;
    /// never 0.
    pub fn to_word(self) -> u32 {
        match self {
            DeviceCommand::Reacquire { device } => 1 | (device as u32) << 8,
            DeviceCommand::EndRace => 2,
            DeviceCommand::StartRace => 3,
            DeviceCommand::SwitchPlayerOne => 4,
        }
    }

    /// The command a mailbox word holds; `Ok(None)` for 0 (no command).
    pub fn from_word(word: u32) -> Result<Option<Self>, Invalid> {
        Ok(Some(match word & 0xFF {
            0 if word == 0 => return Ok(None),
            1 => DeviceCommand::Reacquire {
                device: (word >> 8) as usize,
            },
            2 => DeviceCommand::EndRace,
            3 => DeviceCommand::StartRace,
            4 => DeviceCommand::SwitchPlayerOne,
            _ => return Err(Invalid("an input command that is none of the four")),
        }))
    }
}

/// The steps of a device command: `Reacquire` gives the device back and acquires it again;
/// `EndRace` turns the effects off and ends them, waits a tick, gives the devices back and stops
/// reading them; `StartRace` sets up and reads device 0, device 1 too unless one player is on
/// one device, begins the effects, waits a tick and turns them on. Refused: a device past 1 for
/// `Reacquire` (past 3 with `players` of more than two). `players` is the race's players: the
/// third and fourth (a larger split screen) have devices 2 and 3, set up and given back like the
/// others.
pub fn command_steps(
    command: DeviceCommand,
    two_devices: bool,
    one_player: bool,
    players: u32,
) -> Result<Vec<CommandStep>, Invalid> {
    use CommandStep::*;
    Ok(match command {
        DeviceCommand::Reacquire { device } => {
            let last = if players > 2 { 3 } else { 1 };
            if device > last {
                return Err(Invalid("a device past the race's players"));
            }
            vec![Release(device), Acquire(device)]
        }
        DeviceCommand::EndRace => {
            let mut v = vec![
                EffectsOn(false),
                EndEffects,
                Tick,
                Release(0),
                Reading(0, false),
                Release(1),
                Reading(1, false),
            ];
            for n in 2..players.min(4) as usize {
                v.extend([Release(n), Reading(n, false)]);
            }
            v
        }
        DeviceCommand::StartRace => {
            let mut v = vec![SetUp(0), Reading(0, true)];
            if two_devices || !one_player {
                v.extend([SecondApart, SetUp(1), Reading(1, true)]);
            }
            for n in 2..players.min(4) as usize {
                v.extend([ApartFrom(n), SetUp(n), Reading(n, true)]);
            }
            v.extend([BeginEffects, Tick, EffectsOn(true)]);
            v
        }
        // The effects ended, the device given back and set up for the controls it has now, the
        // effects begun again.
        DeviceCommand::SwitchPlayerOne => vec![
            EffectsOn(false),
            EndEffects,
            Tick,
            Release(0),
            Reading(0, false),
            SetUp(0),
            Reading(0, true),
            BeginEffects,
            Tick,
            EffectsOn(true),
        ],
    })
}

/// The controller page's learning of a control: when it began (the 5 s start) and which control
/// (1 ..= 11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Learning {
    pub started: Millis,
    pub control: u32,
}

impl Learning {
    /// `menu::learn_binding_n`: control `control` learns from `now`.
    pub fn start(control: u32, now: Millis) -> Self {
        Learning {
            started: now,
            control,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        use DeviceCommand::*;
        let steps = |c, two, one, players| command_steps(c, two, one, players);
        assert!(steps(Reacquire { device: 2 }, false, false, 2).is_err());
        assert!(steps(Reacquire { device: 2 }, false, false, 3).is_ok());
        assert!(steps(Reacquire { device: 4 }, false, false, 4).is_err());
        assert_eq!(steps(StartRace, false, true, 1).unwrap().len(), 5);
        assert_eq!(steps(StartRace, true, true, 2).unwrap().len(), 8);
        // Players 3 and 4: each apart from the earlier ones, set up and read.
        assert_eq!(steps(StartRace, true, false, 4).unwrap().len(), 8 + 6);
        assert_eq!(steps(EndRace, false, false, 4).unwrap().len(), 7 + 4);
        assert_eq!(steps(SwitchPlayerOne, false, true, 1).unwrap().len(), 10);
    }

    /// A command goes through a mailbox word and back; 0 is none, a kind past 4 is refused.
    #[test]
    fn commands_make_words() {
        use DeviceCommand::*;
        for command in [
            Reacquire { device: 0 },
            Reacquire { device: 3 },
            EndRace,
            StartRace,
            SwitchPlayerOne,
        ] {
            assert_ne!(command.to_word(), 0);
            assert_eq!(
                DeviceCommand::from_word(command.to_word()),
                Ok(Some(command))
            );
        }
        assert_eq!(DeviceCommand::from_word(0), Ok(None));
        assert!(DeviceCommand::from_word(9).is_err());
        assert!(DeviceCommand::from_word(0x300).is_err());
    }

    #[test]
    fn merges() {
        let mut a = Readings {
            steering: 1,
            brake: 2,
            throttle: 3,
            bits: 0x8000,
        };
        let b = Readings {
            steering: 1,
            brake: 1,
            throttle: 1,
            bits: 0xFFFF,
        };
        merge_readings(&mut a, &b);
        assert_eq!(
            a,
            Readings {
                steering: 2,
                brake: 3,
                throttle: 4,
                bits: 0xF0FF
            }
        );
    }

    #[test]
    fn kinds() {
        assert_eq!(DeviceKind::from_level(0), Ok(DeviceKind::Combined));
        assert_eq!(DeviceKind::from_level(3), Ok(DeviceKind::Separate));
        assert!(DeviceKind::from_level(4).is_err());
        assert!(DeviceKind::Digital.reads_two_axes());
        assert!(!DeviceKind::Separate.reads_two_axes());
        assert_eq!(DeviceKind::from_code(2).map(DeviceKind::code), Some(2));
    }
}
