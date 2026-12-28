//! The windscreen of a car with a model of its own (`[model.windscreen]`): where the rain and the snow
//! gather in the driver's and the interior view, and the plane the inside wipers turn in.
//!
//! ```toml
//! [model.windscreen]             # metres: x sideways, y above the ground, z forward
//! top = [0.52, 1.27, 0.23]       # the glass's top right corner
//! bottom = [0.66, 0.88, 0.81]    # its bottom right corner; the left ones mirror them
//! ```

use serde::Deserialize;

/// The mask of a windscreen: a byte a cell, 0 where drops may be.
pub const MASK_WIDTH: usize = 256;
pub const MASK_HEIGHT: usize = 128;
/// The rows of the mask the glass takes; those under it, where the bonnet begins, have no drops.
const GLASS_ROWS: usize = 121;
/// A cell of the mask with no glass.
const NO_GLASS: u8 = 0xFF;
/// How far from the car's middle a corner may be, in metres.
const FARTHEST_M: f64 = 5.0;
/// The least the glass's half width and its height are, in metres.
const LEAST_M: f64 = 0.1;

/// The section as it is read.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawWindscreen {
    top: [f64; 3],
    bottom: [f64; 3],
}

/// A windscreen's top and bottom right corners, in millimetres: half its width there, the height above
/// the ground, the place ahead of the car's middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Windscreen {
    pub top: [i32; 3],
    pub bottom: [i32; 3],
}

/// The box the wipers' sweep is measured in, in 1/65536 of a metre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindscreenBox {
    pub left: i32,
    pub right: i32,
    pub low: i32,
    pub high: i32,
}

impl Windscreen {
    /// The section checked: corners on the right side and near the car, glass with a width and a height,
    /// upright or leaning back.
    pub(super) fn from_raw(raw: RawWindscreen) -> Result<Windscreen, String> {
        let corners = [("top", raw.top), ("bottom", raw.bottom)];
        for (name, corner) in corners {
            for v in corner {
                super::car_model::finite_in(
                    &format!("model.windscreen.{name}"),
                    v,
                    -FARTHEST_M,
                    FARTHEST_M,
                )?;
            }
            if corner[0] < LEAST_M {
                return Err(format!(
                    "model.windscreen.{name}: the corner is {} m to the right; it must be the right one, at least {LEAST_M} m from the middle",
                    corner[0]
                ));
            }
        }
        if raw.top[1] - raw.bottom[1] < LEAST_M {
            return Err(format!(
                "model.windscreen: the top is not at least {LEAST_M} m above the bottom"
            ));
        }
        if raw.top[2] > raw.bottom[2] {
            return Err("model.windscreen: the top is ahead of the bottom".into());
        }
        let millimetres = |corner: [f64; 3]| corner.map(super::car_model::millimetres);
        Ok(Windscreen {
            top: millimetres(raw.top),
            bottom: millimetres(raw.bottom),
        })
    }

    /// The corners as a light record has them.
    pub fn record_words(&self) -> [[u32; 3]; 2] {
        [self.top, self.bottom].map(|corner| corner.map(|v| v as u32))
    }

    /// How far the glass leans back from upright, in degrees.
    pub fn lean_degrees(&self) -> f32 {
        let height = f64::from(self.top[1] - self.bottom[1]);
        let depth = f64::from(self.bottom[2] - self.top[2]);
        crate::math::portable::atan2(depth, height).to_degrees() as f32
    }

    fn widest(&self) -> i32 {
        self.top[0].max(self.bottom[0])
    }

    /// The box round the glass.
    pub fn bounds(&self) -> WindscreenBox {
        let units = |mm: i32| (i64::from(mm) * 65536 / 1000) as i32;
        WindscreenBox {
            left: units(-self.widest()),
            right: units(self.widest()),
            low: units(self.bottom[1]),
            high: units(self.top[1]),
        }
    }

    /// Where drops may be, row by row from the glass's top: the glass between its two slanting sides.
    pub fn mask(&self) -> Box<[u8; MASK_WIDTH * MASK_HEIGHT]> {
        let mut mask = Box::new([NO_GLASS; MASK_WIDTH * MASK_HEIGHT]);
        let middle = MASK_WIDTH as f64 / 2.0;
        let [top, bottom] =
            [self.top, self.bottom].map(|c| f64::from(c[0]) / f64::from(self.widest()) * middle);
        for (row, cells) in mask
            .as_chunks_mut::<MASK_WIDTH>()
            .0
            .iter_mut()
            .take(GLASS_ROWS)
            .enumerate()
        {
            let down = row as f64 / (GLASS_ROWS - 1) as f64;
            let half = top + (bottom - top) * down;
            for (column, cell) in cells.iter_mut().enumerate() {
                if (column as f64 + 0.5 - middle).abs() <= half {
                    *cell = 0;
                }
            }
        }
        mask
    }
}

/// An inside wiper as it rests: how far to the right of the car's middle its pivot (its lowest point)
/// and the middle of its points are, in one unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WiperAtRest {
    pub pivot: i32,
    pub middle: i32,
}

/// The sweep of the wiper with its pivot nearest the car's middle, and of the other one, in degrees, as
/// most of the game's cars have them.
const SWEEPS: [f32; 2] = [90.0, 80.0];

/// How far each of a model's two inside wipers turns from its rest, in degrees: up from the side it lies
/// to, to the left (negative) for one lying to the right of its pivot. The game's cars give theirs in a
/// table; this makes the same of their shapes.
pub fn wiper_sweeps(wipers: [Option<WiperAtRest>; 2]) -> [f32; 2] {
    let from_middle = |n: usize| wipers[n].map_or(i32::MAX, |w| w.pivot.saturating_abs());
    core::array::from_fn(|n| {
        let Some(wiper) = wipers[n] else {
            return 0.0;
        };
        let sweep = SWEEPS[usize::from(from_middle(n) > from_middle(1 - n))];
        if wiper.middle > wiper.pivot {
            -sweep
        } else {
            sweep
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipers_sweep_up_as_the_games_do() {
        let wiper = |pivot, middle| Some(WiperAtRest { pivot, middle });
        // The Megane's, and the Impreza's with the wipers the other way round.
        assert_eq!(
            wiper_sweeps([wiper(-3, 23), wiper(-53, -27)]),
            [-90.0, -80.0]
        );
        assert_eq!(wiper_sweeps([wiper(49, 23), wiper(-1, -27)]), [80.0, 90.0]);
        // One wiper alone, and none.
        assert_eq!(wiper_sweeps([None, wiper(-40, 10)]), [0.0, -90.0]);
        assert_eq!(wiper_sweeps([None, None]), [0.0; 2]);
    }

    fn windscreen(text: &str) -> Result<Windscreen, String> {
        Windscreen::from_raw(toml::from_str(text).unwrap())
    }

    /// The Megane's.
    const TEXT: &str = "top = [0.518, 1.273, 0.228]\nbottom = [0.656, 0.883, 0.809]";

    #[test]
    fn a_game_cars_corners_give_its_lean_and_its_box() {
        let glass = windscreen(TEXT).unwrap();
        assert_eq!(glass.record_words(), [[518, 1273, 228], [656, 883, 809]]);
        // The game's table has 33.8 degrees from flat for the car.
        assert!((90.0 - glass.lean_degrees() - 33.8).abs() < 0.2);
        let bounds = glass.bounds();
        assert_eq!((bounds.left, bounds.right), (-42991, 42991));
        assert_eq!((bounds.low, bounds.high), (57868, 83427));
    }

    #[test]
    fn drops_are_on_the_glass_only() {
        let mask = windscreen(TEXT).unwrap().mask();
        let glass = |row: usize| {
            let cells = &mask[row * MASK_WIDTH..][..MASK_WIDTH];
            cells.iter().filter(|c| **c == 0).count()
        };
        assert_eq!(glass(0), 202); // 518 / 656 of the width
        assert_eq!(glass(GLASS_ROWS - 1), MASK_WIDTH);
        assert_eq!(glass(GLASS_ROWS), 0);
        assert!(mask[0] == NO_GLASS && mask[128] == 0 && mask[255] == NO_GLASS);
    }

    #[test]
    fn glass_that_cannot_be_is_refused_with_the_reason() {
        for (text, why) in [
            (
                "top = [-0.5, 1.2, 0.2]\nbottom = [0.6, 0.9, 0.8]",
                "right one",
            ),
            (
                "top = [0.5, 0.9, 0.2]\nbottom = [0.6, 0.9, 0.8]",
                "above the bottom",
            ),
            (
                "top = [0.5, 1.2, 0.9]\nbottom = [0.6, 0.9, 0.8]",
                "ahead of the bottom",
            ),
            (
                "top = [0.5, 1.2, 0.2]\nbottom = [0.6, 0.9, 8.0]",
                "model.windscreen.bottom",
            ),
        ] {
            let found = windscreen(text).unwrap_err();
            assert!(found.contains(why), "{found}");
        }
        assert!(toml::from_str::<RawWindscreen>("top = [0.5, 1.2, 0.2]").is_err());
    }
}
