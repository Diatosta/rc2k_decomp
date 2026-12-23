//! Where the debug window's teleport puts the player's car: the checkpoint chosen by a click on
//! the map, a number or the stage's start. Pure choices over the checkpoints' places; the
//! race puts the car there.
//!
//! A teleport asked for waits for the car's last step before a replay frame (at most one second):
//! the frame, which keeps every car's whole state, then holds the jump, and the replay keeps where
//! the car was put (`replay_v2::TeleportRecord`), so the viewer puts it there on the same step.

use crate::drive::replay_frames::TENTHS;
use crate::stage_edit::image::UNIT;

/// Where a teleport puts the car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TeleportTo {
    /// On a checkpoint of the line (one `usable_checkpoint` gave), at rest, facing along it.
    Checkpoint(u32),
    /// At a place, at rest: x, y, z in metres and the heading in degrees.
    Place([f64; 4]),
}

/// The place `metres` (x, y, z) in the course's 16.16 units, the nearest whole one of each. None when
/// the course's numbers cannot hold it (past about 32 km from the middle, or no number at all): no
/// car can be there.
pub fn place_units(metres: [f64; 3]) -> Option<[i32; 3]> {
    let mut units = [0; 3];
    for (unit, metre) in units.iter_mut().zip(metres) {
        let at = (metre * f64::from(UNIT)).round();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&at) {
            return None;
        }
        *unit = at as i32;
    }
    Some(units)
}

/// Whether a car whose step clock is `step_clock` takes a teleport asked for on this step: its
/// last step before a replay frame, so the frame (kept at the clock's next whole hundred) holds
/// the car where it was put.
pub fn lands_on_step(step_clock: u32) -> bool {
    step_clock % TENTHS == TENTHS - 1
}

/// The checkpoints at the lines' ends the car is not put on: the car is placed between a
/// checkpoint and the next, so the last one has no next to face.
const END_MARGIN: u32 = 2;

/// The checkpoint nearest to the place `at`, of the checkpoints' `places` (any one unit, the
/// same as `at`'s); the first of equals. None without places or for a place that is not a number.
pub fn nearest_checkpoint(places: &[(f64, f64)], at: (f64, f64)) -> Option<u32> {
    if !(at.0.is_finite() && at.1.is_finite()) {
        return None;
    }
    // Squared: the order is all that matters.
    let distance = |p: &(f64, f64)| (p.0 - at.0).powi(2) + (p.1 - at.1).powi(2);
    places
        .iter()
        .enumerate()
        .filter(|(_, p)| p.0.is_finite() && p.1.is_finite())
        .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
        .map(|(n, _)| n as u32)
}

/// The checkpoint a car can be put on for the wish `wanted`, of a line of `count` checkpoints:
/// the wish held between the first and the one `END_MARGIN` before the end. None for a line too
/// short to hold a car (no checkpoints, or fewer than the margin).
pub fn usable_checkpoint(wanted: u32, count: u32) -> Option<u32> {
    let last = count.checked_sub(END_MARGIN)?;
    Some(wanted.min(last))
}

/// Whether a car can be put on checkpoint `at` of a line of `count`: one `usable_checkpoint` gives.
/// A replay's teleport may name another (a damaged file, or a stage changed since the race).
pub fn is_usable_checkpoint(at: u32, count: u32) -> bool {
    usable_checkpoint(at, count) == Some(at)
}

/// The splits a car put on a checkpoint has passed, from the checkpoint's check count (the number
/// of the split it leads to, plus one): the car carries on from there as if it had driven there, so
/// its next split is the one at the end of its stretch and the co-driver's calls follow it.
pub fn splits_passed_at(check_count: u32) -> u32 {
    check_count.saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::replay_frames::frame_and_tenth;

    #[test]
    fn a_teleport_lands_on_the_step_before_a_frame() {
        assert!(!lands_on_step(0));
        assert!(!lands_on_step(98));
        assert!(lands_on_step(99));
        assert!(!lands_on_step(100));
        assert!(lands_on_step(4199));
        // The step after it is a whole frame: the frame kept there holds the jump.
        assert_eq!(frame_and_tenth(99 + 1).1, 0);
        // It waits at most one second (a frame's steps) from any step.
        for clock in 0..1000u32 {
            let waited = (0..TENTHS).find(|k| lands_on_step(clock + k));
            assert!(waited.is_some_and(|k| k < TENTHS));
        }
    }

    #[test]
    fn the_nearest_checkpoint_is_found() {
        let places = [(0.0, 0.0), (10.0, 0.0), (20.0, 5.0)];
        assert_eq!(nearest_checkpoint(&places, (11.0, 1.0)), Some(1));
        assert_eq!(nearest_checkpoint(&places, (100.0, 100.0)), Some(2));
    }

    #[test]
    fn equal_distances_take_the_first() {
        let places = [(0.0, 0.0), (2.0, 0.0)];
        assert_eq!(nearest_checkpoint(&places, (1.0, 0.0)), Some(0));
    }

    #[test]
    fn no_places_or_no_number_give_none() {
        assert_eq!(nearest_checkpoint(&[], (0.0, 0.0)), None);
        assert_eq!(nearest_checkpoint(&[(0.0, 0.0)], (f64::NAN, 0.0)), None);
        assert_eq!(
            nearest_checkpoint(&[(f64::NAN, 0.0), (3.0, 3.0)], (0.0, 0.0)),
            Some(1)
        );
    }

    #[test]
    fn a_wish_is_held_off_the_end() {
        assert_eq!(usable_checkpoint(5, 100), Some(5));
        assert_eq!(usable_checkpoint(99, 100), Some(98));
        assert_eq!(usable_checkpoint(0, 2), Some(0));
        assert_eq!(usable_checkpoint(7, 1), None);
        assert_eq!(usable_checkpoint(0, 0), None);
    }

    #[test]
    fn a_replays_checkpoint_is_one_of_the_line_with_a_next() {
        assert!(is_usable_checkpoint(0, 2) && is_usable_checkpoint(98, 100));
        for (at, count) in [(99, 100), (100, 100), (u32::MAX, 100), (0, 1), (0, 0)] {
            assert!(!is_usable_checkpoint(at, count), "{at} of {count}");
        }
    }

    #[test]
    fn a_place_is_held_by_the_courses_numbers() {
        assert_eq!(
            place_units([1.0, -2.5, 0.0]),
            Some([UNIT, -5 * UNIT / 2, 0])
        );
        // The ends: the last whole units each way, and the first past them.
        let most = f64::from(i32::MAX) / f64::from(UNIT);
        assert_eq!(
            place_units([most, -32768.0, 0.0]),
            Some([i32::MAX, i32::MIN, 0])
        );
        for bad in [
            32768.0,
            -32768.1,
            1e300,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            for axis in 0..3 {
                let mut place = [0.0; 3];
                place[axis] = bad;
                assert_eq!(place_units(place), None, "{bad} on axis {axis}");
            }
        }
    }

    #[test]
    fn a_car_put_in_a_stretch_has_passed_the_splits_before_it() {
        // The first stretch's checkpoints have a count of 1 and no split passed.
        assert_eq!(splits_passed_at(1), 0);
        assert_eq!(splits_passed_at(13), 12);
        assert_eq!(splits_passed_at(0), 0);
    }
}
