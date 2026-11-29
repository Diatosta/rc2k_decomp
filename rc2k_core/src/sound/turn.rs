//! The race's sound turn: when one is due, which cars are heard.

/// The ms of the scene clock between two sound turns.
const TURN_GAP: u32 = 20;

/// `sound::race_sound_tick`: a turn is due once 20 ms of the scene clock have gone
/// since the last (unsigned, so a clock gone back counts as far on).
pub fn tick_due(clock: u32, last: u32) -> bool {
    clock.wrapping_sub(last) >= TURN_GAP
}

/// `sound::play_cue_queues`: the cars whose spoken cues are played, the first player's
/// and, unless there is one player (`one_player`), the second's (asked only then).
pub fn cue_cars(first: u32, second: impl FnOnce() -> u32, one_player: bool) -> Vec<u32> {
    let mut cars = vec![first];
    if !one_player {
        cars.push(second());
    }
    cars
}

/// A float's +infinity: the starting distance.
pub(crate) const FAR: u32 = 0x7F80_0000;
/// The marks the two computer cars' objects carry (+0) while their sounds are made: the nearest -2,
/// the next -1.
pub const NEAREST_MARK: u32 = 0xFFFF_FFFE;
pub const NEXT_MARK: u32 = 0xFFFF_FFFF;

/// `sound::car_sounds_all`'s choice of the two computer's cars nearest the listener: the
/// squared distances are compared as integers (signed: the bits of a float that is not
/// negative).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nearest {
    /// The nearest car (none: no car yet).
    pub first: Option<u32>,
    pub second: Option<u32>,
    pub first_distance: u32,
    pub second_distance: u32,
}

impl Default for Nearest {
    fn default() -> Self {
        Nearest {
            first: None,
            second: None,
            first_distance: FAR,
            second_distance: FAR,
        }
    }
}

impl Nearest {
    /// Car `n` at squared distance `d` (compared as the float's bits are, as signed integers).
    pub fn consider(&mut self, n: u32, d: f32) {
        let d = d.to_bits();
        if self.first_distance as i32 > d as i32 {
            self.second_distance = self.first_distance;
            self.second = self.first;
            self.first_distance = d;
            self.first = Some(n);
        } else if self.second_distance as i32 > d as i32 {
            self.second_distance = d;
            self.second = Some(n);
        }
    }

    /// The nearest and the next for this turn: swapped when the nearest was last turn's
    /// next or the next last turn's nearest, so that each keeps its voice.
    pub fn kept(
        &self,
        last_nearest: Option<u32>,
        last_next: Option<u32>,
    ) -> (Option<u32>, Option<u32>) {
        if self.first == last_next || self.second == last_nearest {
            (self.second, self.first)
        } else {
            (self.first, self.second)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_and_cues() {
        assert!(!tick_due(119, 100));
        assert!(tick_due(120, 100));
        assert!(tick_due(5, 100));
        assert_eq!(cue_cars(2, || unreachable!(), true), vec![2]);
        assert_eq!(cue_cars(2, || 3, false), vec![2, 3]);
    }

    #[test]
    fn nearest() {
        let mut n = Nearest::default();
        n.consider(4, 2.0);
        n.consider(5, 0.5);
        n.consider(6, 8.0);
        n.consider(7, 1.0);
        assert_eq!((n.first, n.second), (Some(5), Some(7)));
        assert_eq!(n.kept(Some(1), Some(2)), (Some(5), Some(7)));
        assert_eq!(n.kept(Some(7), Some(2)), (Some(7), Some(5)));
        assert_eq!(n.kept(Some(1), Some(5)), (Some(7), Some(5)));
    }
}
