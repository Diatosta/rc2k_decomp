//! Ghost mode: the cars of a race pass through each other (walls, objects and the ground stay
//! solid), and a car near the one a view follows is drawn see-through, the more the nearer, so
//! that the road ahead is seen through a car driven into.

/// One metre in the cars' places (16.16 fixed point).
const METRE: i64 = 0x1_0000;
/// Within this of the view's car another car is as see-through as it gets.
const NEAREST: i64 = 3 * METRE;
/// From this far another car is drawn solid.
const FARTHEST: i64 = 14 * METRE;
/// How solid a car at `NEAREST` or nearer is drawn, of `SOLID`.
const LEAST_AMOUNT: u32 = 0x48;
/// The amount of a face that is not see-through.
const SOLID: u32 = 0x100;

/// How solid a car is drawn in ghost mode at `distance` from the car its view follows (in the
/// cars' places' units): none for a car far enough to be drawn as always, else the amount of
/// its faces, from `LEAST_AMOUNT` at `NEAREST` up to just under solid at `FARTHEST`.
pub fn see_through(distance: i64) -> Option<u32> {
    if distance >= FARTHEST {
        return None;
    }
    let past = (distance - NEAREST).clamp(0, FARTHEST - NEAREST);
    let range = i64::from(SOLID - 1 - LEAST_AMOUNT);
    Some(LEAST_AMOUNT + (past * range / (FARTHEST - NEAREST)) as u32)
}

/// The distance between two places, each three 16.16 coordinates.
pub fn distance(a: [i32; 3], b: [i32; 3]) -> i64 {
    let squares: f64 = (0..3)
        .map(|k| {
            let d = f64::from(a[k]) - f64::from(b[k]);
            d * d
        })
        .sum();
    squares.sqrt() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_near_car_is_see_through_and_a_far_one_solid() {
        assert_eq!(see_through(0), Some(LEAST_AMOUNT));
        assert_eq!(see_through(NEAREST), Some(LEAST_AMOUNT));
        assert_eq!(see_through(FARTHEST), None);
        assert_eq!(see_through(100 * METRE), None);
        let just_inside = see_through(FARTHEST - 1).expect("see-through");
        assert!(just_inside < SOLID && just_inside >= SOLID - 2);
    }

    #[test]
    fn the_nearer_the_more_see_through() {
        let mut last = 0;
        for metres in 0..14 {
            let amount = see_through(metres * METRE).expect("see-through");
            assert!(amount >= last && amount > 0 && amount < SOLID);
            last = amount;
        }
        assert!(see_through(8 * METRE) > see_through(4 * METRE));
    }

    #[test]
    fn the_distance_is_the_straight_line() {
        let m = METRE as i32;
        assert_eq!(distance([0, 0, 0], [3 * m, 4 * m, 0]), 5 * METRE);
        assert_eq!(distance([m, m, m], [m, m, m]), 0);
        // Places far apart do not overflow.
        assert!(distance([i32::MIN, 0, 0], [i32::MAX, 0, 0]) > i64::from(u32::MAX) - 2);
    }
}
