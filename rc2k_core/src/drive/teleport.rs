//! Where the debug window's teleport puts the player's car: the checkpoint chosen by a click on
//! the map, a number or the stage's start. Pure choices over the checkpoints' places; the
//! race puts the car there.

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

/// The splits a car put on a checkpoint has passed, from the checkpoint's check count (the number
/// of the split it leads to, plus one): the car carries on from there as if it had driven there, so
/// its next split is the one at the end of its stretch and the co-driver's calls follow it.
pub fn splits_passed_at(check_count: u32) -> u32 {
    check_count.saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_car_put_in_a_stretch_has_passed_the_splits_before_it() {
        // The first stretch's checkpoints have a count of 1 and no split passed.
        assert_eq!(splits_passed_at(1), 0);
        assert_eq!(splits_passed_at(13), 12);
        assert_eq!(splits_passed_at(0), 0);
    }
}
