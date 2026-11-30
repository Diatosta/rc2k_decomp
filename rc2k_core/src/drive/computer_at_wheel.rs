//! The computer driver at a player's wheel (the debug window's "computer drives"): what the
//! driver's controls become as the input words a player's device gives (the words a replay's tape
//! keeps, so that the race replays as it was driven), and whether a race still counts for the
//! records after it.

use crate::drive::controls::RESET_KEY;
use crate::drive::inputs::{pack_inputs, unpack_inputs};
use crate::input::devices::HAT_CENTRED;

/// A pedal's word holds nine bits, the steering's ten (signed): the largest of each.
const PEDAL_MAX: u32 = 0x1FF;
const STEER_MAX: i32 = 0x1FF;
const STEER_MIN: i32 = -0x200;

/// The keys word's bits for a gear change up and down.
const GEAR_UP_KEY: u32 = 1;
const GEAR_DOWN_KEY: u32 = 2;

/// What the computer driver asked of the car in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DriverControls {
    pub throttle: u32,
    pub brake: u32,
    pub steering: u32,
    pub gear_up: bool,
    pub gear_down: bool,
    /// The reset key held (a stalled car asking to be put back).
    pub reset: bool,
}

/// The four input words (throttle, keys, steering, brake) for `controls`, as the tape keeps them
/// (the words a replay gives back). The reset key is held with the car off the throttle, on the
/// brake and straight, as a player would hold it: the reset needs the car slow throughout. The
/// computer's handbrake has no word of a device's: it is left out. The keys word carries the
/// device's hat centred, as a device gives it: no gear asked for by the hat. A gear change is a key
/// newly pressed, so it is asked for only where the keys held the step before (`held_before`)
/// had not got it: a change the computer asks for every step is pressed every other step.
pub fn input_words(controls: DriverControls, held_before: u32) -> [u32; 4] {
    let (throttle, brake, steering) = if controls.reset {
        (0, 0x100, 0)
    } else {
        (controls.throttle, controls.brake, controls.steering)
    };
    let steering = (steering as i32).clamp(STEER_MIN, STEER_MAX) as u32;
    let mut keys = HAT_CENTRED;
    if controls.gear_up && held_before & GEAR_UP_KEY == 0 {
        keys |= GEAR_UP_KEY;
    }
    if controls.gear_down && held_before & GEAR_DOWN_KEY == 0 {
        keys |= GEAR_DOWN_KEY;
    }
    if controls.reset {
        keys |= RESET_KEY;
    }
    let packed = pack_inputs(
        throttle.min(PEDAL_MAX),
        steering & 0x3FF,
        brake.min(PEDAL_MAX),
    );
    let [throttle, steering, brake] = unpack_inputs(packed);
    [throttle, keys, steering, brake]
}

/// The cars a race has (the car tables').
const CARS: u32 = 8;

/// The cars the computer drove at any moment of a race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrivenCars(u32);

impl DrivenCars {
    pub const NONE: Self = Self(0);

    /// Car `car` driven by the computer this step.
    pub fn note(&mut self, car: u32) {
        if car < CARS {
            self.0 |= 1 << car;
        }
    }

    /// Whether car `car`'s race counts for the records, the times and the splits kept: only if
    /// the computer never drove it.
    pub fn counts(&self, car: u32) -> bool {
        car >= CARS || self.0 & (1 << car) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_what_a_tape_gives_back() {
        let controls = DriverControls {
            throttle: 0x100,
            brake: 0,
            steering: (-37i32) as u32,
            gear_up: true,
            ..DriverControls::default()
        };
        let words = input_words(controls, 0);
        assert_eq!(words, [0x100, HAT_CENTRED | 1, (-37i32) as u32, 0]);
        // Asked again at once, it is pressed again only after a step with the key up.
        assert_eq!(input_words(controls, 1)[1], HAT_CENTRED);
        // Packed and taken apart again they are the same.
        let [a, c, d] = unpack_inputs(pack_inputs(words[0], words[2] & 0x3FF, words[3]));
        assert_eq!([a, words[1], c, d], words);
    }

    #[test]
    fn a_steering_past_the_words_holds_to_the_largest() {
        let words = |steering: i32| {
            input_words(
                DriverControls {
                    steering: steering as u32,
                    ..DriverControls::default()
                },
                0,
            )[2]
        };
        assert_eq!(words(5000) as i32, 0x1FF);
        assert_eq!(words(-5000) as i32, -0x200);
        assert_eq!(words(-300) as i32, -300);
    }

    #[test]
    fn the_reset_key_is_held_on_the_brake() {
        let words = input_words(
            DriverControls {
                throttle: 0x100,
                steering: 90,
                reset: true,
                ..DriverControls::default()
            },
            0,
        );
        assert_eq!(words, [0, HAT_CENTRED | RESET_KEY, 0, 0x100]);
    }

    #[test]
    fn a_race_the_computer_drove_does_not_count() {
        let mut driven = DrivenCars::NONE;
        assert!(driven.counts(0) && driven.counts(1));
        driven.note(1);
        assert!(driven.counts(0));
        assert!(!driven.counts(1));
        driven.note(1);
        assert!(!driven.counts(1));
        // A car the tables do not have is never marked.
        driven.note(40);
        assert!(driven.counts(40));
    }
}
