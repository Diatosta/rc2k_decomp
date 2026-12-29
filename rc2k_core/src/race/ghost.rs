//! Ghost mode: the cars of a race pass through each other (walls, objects and the ground stay
//! solid), and a car near the one a view follows is drawn see-through, the more the nearer, so
//! that the road ahead is seen through a car driven into; one that stands on it is not drawn. The
//! players all start on one place (`race::start::StartOf`), so none is ahead of the others.

/// One metre in the cars' places (16.16 fixed point).
const METRE: i64 = 0x1_0000;
/// Within this of the view's car another car is not drawn: the two are one in the other.
const ON_IT: i64 = METRE;
/// From here down to `ON_IT` a car fades from `LEAST_AMOUNT` away.
const NEAREST: i64 = 3 * METRE;
/// From this far another car is drawn solid.
const FARTHEST: i64 = 14 * METRE;
/// How solid a car at `NEAREST` is drawn, of `SOLID`.
const LEAST_AMOUNT: u32 = 0x48;
/// The amount of a face that is not see-through.
const SOLID: u32 = 0x100;

/// How a car is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// As outside ghost mode.
    Solid,
    /// See-through, its faces of this amount (1 to just under `SOLID`).
    SeeThrough(u32),
    /// Not at all.
    Hidden,
}

/// How a car is drawn in ghost mode at `distance` from the car its view follows (in the cars'
/// places' units): not at all on it, then fading in to `LEAST_AMOUNT` at `NEAREST` and on to just
/// under solid at `FARTHEST`, from where it is drawn as always.
pub fn look(distance: i64) -> Look {
    let between = |from: i64, to: i64, low: u32, high: u32| {
        let range = i64::from(high - low);
        low + ((distance - from) * range / (to - from)) as u32
    };
    if distance <= ON_IT {
        Look::Hidden
    } else if distance < NEAREST {
        Look::SeeThrough(between(ON_IT, NEAREST, 1, LEAST_AMOUNT))
    } else if distance < FARTHEST {
        Look::SeeThrough(between(NEAREST, FARTHEST, LEAST_AMOUNT, SOLID - 1))
    } else {
        Look::Solid
    }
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
        assert_eq!(look(0), Look::Hidden);
        assert_eq!(look(ON_IT), Look::Hidden);
        assert_eq!(look(ON_IT + 1), Look::SeeThrough(1));
        assert_eq!(look(NEAREST), Look::SeeThrough(LEAST_AMOUNT));
        assert_eq!(look(FARTHEST), Look::Solid);
        assert_eq!(look(100 * METRE), Look::Solid);
        let Look::SeeThrough(just_inside) = look(FARTHEST - 1) else {
            panic!("not see-through");
        };
        assert!((SOLID - 2..SOLID).contains(&just_inside));
    }

    #[test]
    fn the_nearer_the_more_see_through() {
        let mut last = 0;
        for half_metres in 3..28 {
            let Look::SeeThrough(amount) = look(half_metres * METRE / 2) else {
                panic!("not see-through at {half_metres} half metres");
            };
            assert!(amount > last && amount < SOLID);
            last = amount;
        }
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
