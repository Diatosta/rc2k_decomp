//! A player's inspection figures from its car's table: each part's value by its wear, the parts'
//! limits, the weights of the inspected parts and the penalties of those at or past their limits.
//!
//! Each figure's float steps (a division, then a multiplication) are kept in `f64` and rounded
//! once to a whole number: at the x87's double precision each step rounds as an `f64` step does,
//! so the results are the same; at extended precision a result at a rounding edge may differ by
//! one.

use crate::math::geometry::fistp64;
use crate::menu::inspection::INSPECTED;

/// The parts of a car.
pub const PARTS: usize = 14;

/// The limit a part gets when its fitting is not all there, and part 1's in the log.
pub(crate) const SHORT_LIMIT: u32 = 0xA;

/// The part whose log line and penalty are always held to `SHORT_LIMIT`.
pub(crate) const PART_HELD_SHORT: usize = 1;

/// The bits of the player's `state_flags` parts 1 and 13 need for the table's limit.
pub(crate) const PART_1_FITTED: u32 = 0x1E0;
pub(crate) const PART_13_FITTED: u32 = 0x1E;

/// What is read from the car's table (`CarTable.cars[0]`, entry `car`'s row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    /// Each part's (low, high): the pairs in the row's first half for even k, in the second for odd k (`pair_at`).
    pub pairs: [(u32, u32); PARTS],
    /// Each part's limit.
    pub limits: [u32; PARTS],
    /// Four more figures of the row.
    pub extra: [u32; 4],
}

impl Table {
    /// Where part `k`'s pair starts.
    pub(crate) fn pair_at(k: usize) -> usize {
        8 * (k / 2) + if k % 2 == 1 { 0x38 } else { 0 }
    }

    /// The table read through `word` (a dword at an offset).
    pub fn read(word: impl Fn(usize) -> u32) -> Table {
        Table {
            pairs: std::array::from_fn(|k| (word(Self::pair_at(k)), word(Self::pair_at(k) + 4))),
            limits: std::array::from_fn(|k| word(0x78 + 4 * k)),
            extra: [word(0x30), word(0x68), word(0x70), word(0x74)],
        }
    }
}

/// What is read from the player's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Car {
    /// Each part's wear (the player's `damage`).
    pub wear: [u32; PARTS],
    /// The car's state bits (`state_flags`).
    pub fitted: u32,
    /// The ride height and the suspension stiffness.
    pub setup: [u32; 2],
}

/// A part's span is cut in this many steps of wear.
pub(crate) const WEAR_STEPS: f32 = 99.0;
/// The weights' and penalties' scale.
pub(crate) const SCALE: f32 = 100.0;

/// An inspected part's log line: its wear and the limit it is held to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Logged {
    pub wear: u32,
    pub limit: u32,
}

/// A player's inspection figures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figures {
    /// The fourteen values, then (over 12 and 13 and past them) the
    /// table's four extra figures.
    pub values: [u32; 16],
    /// Each part's high end.
    pub highs: [u32; PARTS],
    /// Each part's limit.
    pub limits: [u32; PARTS],
    /// The inspected parts' weights.
    pub weights: [Option<u32>; PARTS],
    /// The penalties of the inspected parts at or past their limits.
    pub penalties: [Option<u32>; PARTS],
    /// The inspected parts' high ends added.
    pub total: u32,
    /// `Service::setups[2].chosen`, `ACAC`, `ACB4`, `ACB8`: the player's ride
    /// height twice, suspension stiffness twice.
    pub kept: [u32; 4],
    /// The last step's figure.
    pub figure: u32,
    /// The last span used, if any.
    pub span: Option<u32>,
    /// The log lines, by inspected part.
    pub logged: [Logged; 13],
}

/// `span / steps * n`, rounded to a whole number: a part's share of its span by its wear.
pub(crate) fn wear_share(span: u32, steps: f32, n: u32) -> u32 {
    fistp64(span as i32 as f64 / steps as f64 * n as i32 as f64) as u32
}

/// A part's weight: `high / total * scale`, rounded to a whole number.
pub fn weight(high: u32, total: u32, scale: f32) -> u32 {
    fistp64(high as i32 as f64 / total as i32 as f64 * scale as f64) as u32
}

/// A part's penalty: `wear / scale * weight`, rounded to a whole number.
pub fn penalty(wear: u32, scale: f32, weight: u32) -> u32 {
    fistp64(wear as i32 as f64 / scale as f64 * weight as i32 as f64) as u32
}

/// `menu::driver_stats`' figures for a car.
pub fn figures(t: &Table, car: &Car) -> Figures {
    figures_with(t, car, WEAR_STEPS, SCALE)
}

/// `figures` with the steps of wear and the scale given (the tests use small ones).
fn figures_with(t: &Table, car: &Car, wear_steps: f32, scale: f32) -> Figures {
    let mut f = Figures {
        values: [0; 16],
        highs: [0; PARTS],
        limits: [0; PARTS],
        weights: [None; PARTS],
        penalties: [None; PARTS],
        total: 0,
        kept: [0; 4],
        figure: 0,
        span: None,
        logged: [Logged { wear: 0, limit: 0 }; 13],
    };
    for k in 0..PARTS {
        let (low, high) = t.pairs[k];
        let wear = car.wear[k];
        f.figure = wear;
        f.values[k] = if wear == 0 {
            0
        } else {
            f.figure = wear.wrapping_sub(1);
            let span = high.wrapping_sub(low);
            if span == 0 {
                low
            } else {
                f.span = Some(span);
                f.figure = wear_share(span, wear_steps, wear.wrapping_sub(1));
                low.wrapping_add(f.figure)
            }
        };
        f.highs[k] = high;
        let wanted = match k {
            1 => Some(PART_1_FITTED),
            13 => Some(PART_13_FITTED),
            _ => None,
        };
        f.limits[k] = match wanted {
            Some(bits) if car.fitted & bits != bits => SHORT_LIMIT,
            _ => t.limits[k],
        };
    }
    f.total = INSPECTED
        .iter()
        .fold(0u32, |s, &k| s.wrapping_add(f.highs[k]));
    f.values[14] = t.extra[2];
    f.values[15] = t.extra[3];
    f.values[12] = t.extra[0];
    f.values[13] = t.extra[1];
    f.kept = [car.setup[0], car.setup[0], car.setup[1], car.setup[1]];
    for (slot, &k) in INSPECTED.iter().enumerate() {
        let w = weight(f.highs[k], f.total, scale);
        f.figure = w;
        f.weights[k] = Some(w);
        let limit = if k == PART_HELD_SHORT {
            SHORT_LIMIT
        } else {
            f.limits[k]
        };
        let wear = car.wear[k];
        f.logged[slot] = Logged { wear, limit };
        if wear as i32 >= limit as i32 {
            let p = penalty(wear, scale, w);
            f.figure = p;
            f.penalties[k] = Some(p);
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        Table {
            pairs: std::array::from_fn(|k| {
                (10 * k as u32, 10 * k as u32 + if k == 2 { 0 } else { 40 })
            }),
            limits: std::array::from_fn(|k| 20 + k as u32),
            extra: [0x30, 0x68, 0x70, 0x74],
        }
    }

    #[test]
    fn steps() {
        assert_eq!(wear_share(40, 8.0, 3), 15);
        assert_eq!(weight(1, 4, 100.0), 25);
        assert_eq!(weight(1, 0, 100.0), 0x8000_0000);
        assert_eq!(penalty(30, 10.0, 7), 21);
        assert_eq!(Table::pair_at(0), 0);
        assert_eq!(Table::pair_at(1), 0x38);
        assert_eq!(Table::pair_at(5), 0x48);
    }

    #[test]
    fn figures_of_a_car() {
        let mut wear = [0u32; PARTS];
        wear[0] = 5;
        wear[2] = 3;
        wear[5] = 30;
        let car = Car {
            wear,
            fitted: 0x1E0,
            setup: [7, 9],
        };
        let f = figures_with(&table(), &car, 8.0, 10.0);
        // Part 0: span 40, (40 / 8) * 4 = 20 over its low end 0.
        assert_eq!(f.values[0], 20);
        // Part 2: a flat pair: its low end.
        assert_eq!(f.values[2], 20);
        assert_eq!(f.values[1], 0);
        assert_eq!(f.span, Some(40));
        assert_eq!(f.limits[1], 21);
        assert_eq!(f.limits[13], SHORT_LIMIT);
        assert_eq!(f.values[12..], [0x30, 0x68, 0x70, 0x74]);
        assert_eq!(f.kept, [7, 7, 9, 9]);
        assert_eq!(f.weights[4], None);
        assert!(f.weights[0].is_some());
        // Part 1 is logged against the short limit whatever its own; part 5 against its own.
        let slot = |part| INSPECTED.iter().position(|&k| k == part).unwrap();
        assert_eq!(f.logged[slot(1)].limit, SHORT_LIMIT);
        assert_eq!(
            f.logged[slot(5)],
            Logged {
                wear: 30,
                limit: f.limits[5]
            }
        );
        assert!(f.penalties[5].is_some() && f.penalties[0].is_none());
        let total: u32 = INSPECTED.iter().map(|&k| f.highs[k]).sum();
        assert_eq!(f.total, total);
        assert_eq!(f.figure, f.weights[13].unwrap());
    }
}
