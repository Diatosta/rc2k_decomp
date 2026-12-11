//! Fords of a road line: a point of the line may make a ford, a stretch of the road that dips under
//! water. The game's own fords (Isle of Man, Scotland, Japan: the stages' faces were surveyed) are made
//! of three things, and so is this one:
//!
//! - the road's bed dips below the water, eased in and out;
//! - the faces under the water have the switches bit that makes the wheels take them as a wet
//!   surface (`switch::WET`), whatever their picture, so the game's own splash, sound and slowing
//!   happen by its own rules;
//! - the water itself is a flat face laid at the water's level over the road and a width beyond it,
//!   with no picture of its own, only a picture over it (a water picture), shown whole, and the
//!   switches bit of a face the car does not drive on.
//!
//! The water's level is the road's height (without the dip) at the ford's middle. The bed is
//! flat for `bottom` metres and eases up to the road's own height over a ramp each side that is
//! no steeper than `RAMP_GRADE` on average. The ground beside the road is laid as it always is, but
//! with a bank from the verge's edge up to the ground's own height (or the water's level, where that
//! is higher: a ford on a raised road has a bank to keep its water) within `bank` metres.
//!
//! The way along is the road's own (metres from its first point); everything is worked out with the
//! four basic operations, so the same line makes the same bytes everywhere.

use super::look::Look;
use serde::{Deserialize, Serialize};

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// The depths a ford has (the bed below the water's level at the deepest), in millimetres.
pub const DEPTHS: std::ops::RangeInclusive<i32> = 200..=2000;
/// The lengths of the flat bottom, in millimetres.
pub const BOTTOMS: std::ops::RangeInclusive<i32> = 2000..=60_000;
/// The widths of the bank between the verge's edge and the top of the bank (the water's edge
/// beyond the verge), in millimetres.
pub const BANKS: std::ops::RangeInclusive<i32> = 1000..=10_000;
/// The average grade of the ramp that takes the bed down to its depth (the game's fords drop about
/// this much).
pub const RAMP_GRADE: f64 = 0.10;
/// The depth of water, in metres, below which the bed counts as dry (no water is laid there, and
/// the faces there are not wet).
pub const WET_FROM: f64 = 0.02;
/// The most the road's height at the ford may differ from the flat ground's, in metres, so that the
/// bank has the water's level to rise to without a wall: the bank's top is lifted to the water by at
/// most this much.
pub const MOST_LIFT: f64 = 0.6;

/// The opacity of the water's picture over its face: it shows whole.
pub(super) const OPAQUE: u8 = 0xFF;

/// The light of a water face's corners: the game shades its water to about a third (the water pictures
/// are pale, made to be dimmed), where the ground and the roads a new stage makes are lit in full.
pub(super) const WATER_LIGHT: u8 = 0x50;

/// The light of the corners of a face under water: the game's fords have their beds dimly lit, and the
/// water's picture, which washes a bright bed out to white, shows its ripples over it.
pub(super) const BED_LIGHT: u8 = 0x40;

/// The share of the way through an ease: smooth, level at both ends.
pub(super) fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// A ford a point of a road line makes: it is centred on the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ford {
    /// The length of the flat bottom, in millimetres (the water is longer by the two ramps).
    pub bottom: i32,
    /// How far the bed is below the water's level at the deepest, in millimetres.
    pub depth: i32,
    /// The width of the bank beyond the verge's edge up to the water's edge, in millimetres.
    pub bank: i32,
    /// The water's picture (the picture over the water face; its kind turns it).
    pub water: Look,
}

impl Default for Ford {
    fn default() -> Self {
        Self {
            bottom: 8000,
            depth: 800,
            bank: 3000,
            water: Look::default(),
        }
    }
}

impl Ford {
    /// Why the ford cannot be made, if it cannot (`label` names it).
    pub fn problem(&self, label: &str) -> Option<String> {
        if self.water.texture == 0 {
            return Some(format!("{label}: choose the water's picture first"));
        }
        if !DEPTHS.contains(&self.depth) {
            return Some(format!(
                "{label}: the ford is {} mm deep, it must be {} to {} (a deeper one is too deep for a car to drive out of)",
                self.depth,
                DEPTHS.start(),
                DEPTHS.end()
            ));
        }
        if !BOTTOMS.contains(&self.bottom) {
            return Some(format!(
                "{label}: the ford's bottom is {} mm long, it must be {} to {}",
                self.bottom,
                BOTTOMS.start(),
                BOTTOMS.end()
            ));
        }
        if !BANKS.contains(&self.bank) {
            return Some(format!(
                "{label}: the ford's bank is {} mm wide, it must be {} to {}",
                self.bank,
                BANKS.start(),
                BANKS.end()
            ));
        }
        None
    }

    /// The length of the ramp each side of the bottom, in metres.
    pub fn ramp(&self) -> f64 {
        f64::from(self.depth) / MM / RAMP_GRADE
    }

    /// The length of the whole ford, ramps and bottom, in metres.
    pub fn reach(&self) -> f64 {
        f64::from(self.bottom) / MM + 2.0 * self.ramp()
    }
}

/// A dip of the road's bed: where it is, how long its bottom is and its ramps, how deep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dip {
    /// The way along the road of the middle, in metres.
    pub middle: f64,
    /// Half the flat bottom's length.
    pub half: f64,
    pub ramp: f64,
    pub depth: f64,
}

impl Dip {
    /// The share of the way down the bed is at the way `s` (1 on the bottom, 0 past the ramps).
    pub fn weight(&self, s: f64) -> f64 {
        let t = (((s - self.middle).abs() - self.half) / self.ramp).clamp(0.0, 1.0);
        1.0 - smooth(t)
    }

    /// How far the bed is below the road's own height at `s`.
    pub fn drop(&self, s: f64) -> f64 {
        self.depth * self.weight(s)
    }

    /// The change of the drop a metre along, at `s`.
    pub fn slope(&self, s: f64) -> f64 {
        let off = s - self.middle;
        let t = ((off.abs() - self.half) / self.ramp).clamp(0.0, 1.0);
        if t <= 0.0 || t >= 1.0 {
            return 0.0;
        }
        -self.depth * 6.0 * t * (1.0 - t) * off.signum() / self.ramp
    }

    /// The least and the greatest way along the dip changes the road at.
    pub fn span(&self) -> (f64, f64) {
        let reach = self.half + self.ramp;
        (self.middle - reach, self.middle + reach)
    }
}

/// A ford ready to be laid: the dip, the water's level (the road's height there without the dip,
/// in metres above nothing: the same measure as the stage's flat ground), the bank's width and the
/// water's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FordPlan {
    pub dip: Dip,
    pub level: f64,
    pub bank: f64,
    pub water: Look,
}

impl FordPlan {
    pub fn new(ford: &Ford, way: f64, level: f64) -> Self {
        Self {
            dip: Dip {
                middle: way,
                half: f64::from(ford.bottom) / MM / 2.0,
                ramp: ford.ramp(),
                depth: f64::from(ford.depth) / MM,
            },
            level,
            bank: f64::from(ford.bank) / MM,
            water: ford.water,
        }
    }
}

/// The water's look from the ford's picture: no picture of its own, the water's over it, and the car
/// does not drive on it.
pub(super) fn water_look(water: Look) -> Look {
    Look {
        texture: 0,
        switches: super::look::switch::NO_DRIVE,
        ..water.with_second(water.texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> FordPlan {
        FordPlan::new(&Ford::default(), 100.0, 0.0)
    }

    #[test]
    fn the_bed_is_down_on_the_bottom_and_up_past_the_ramps() {
        let p = plan();
        assert_eq!(p.dip.drop(100.0), 0.8);
        assert_eq!(p.dip.drop(104.0), 0.8);
        let (from, to) = p.dip.span();
        assert_eq!(p.dip.drop(from), 0.0);
        assert_eq!(p.dip.drop(to), 0.0);
        assert_eq!(p.dip.drop(from - 5.0), 0.0);
        assert!(p.dip.drop(104.0 + p.dip.ramp / 2.0) > 0.0);
    }

    #[test]
    fn the_ramp_is_no_steeper_than_a_game_ford() {
        let p = plan();
        let (from, _) = p.dip.span();
        let mut steepest = 0.0f64;
        let mut s = from;
        while s < 100.0 {
            steepest = steepest.max(p.dip.slope(s).abs());
            s += 0.05;
        }
        // A smooth ease is at most one and a half times as steep as its average.
        assert!(steepest <= 1.5 * RAMP_GRADE + 1.0e-9, "{steepest}");
        assert!(steepest > RAMP_GRADE);
    }

    #[test]
    fn the_slope_is_the_drops_change() {
        let p = plan();
        for s in [92.0, 94.5, 97.0, 103.0, 106.0, 110.0] {
            let step = 1.0e-5;
            let numeric = (p.dip.drop(s + step) - p.dip.drop(s - step)) / (2.0 * step);
            assert!((numeric - p.dip.slope(s)).abs() < 1.0e-6, "{s}");
        }
    }

    #[test]
    fn a_ford_asks_for_a_picture_and_measures_in_range() {
        let mut ford = Ford::default();
        assert!(ford.problem("ford").unwrap().contains("water's picture"));
        ford.water.texture = 5;
        assert_eq!(ford.problem("ford"), None);
        ford.depth = 3000;
        assert!(ford.problem("ford").unwrap().contains("too deep"));
        ford.depth = 800;
        ford.bank = 100;
        assert!(ford.problem("ford").is_some());
    }

    #[test]
    fn the_water_has_only_a_picture_over_it_and_is_not_driven_on() {
        let look = water_look(Look {
            kind: 4,
            texture: 9,
            ..Look::default()
        });
        assert_eq!(look.texture, 0);
        assert_eq!(look.second_texture, 9);
        assert_eq!(look.second_kind, 4);
        assert_eq!(look.switches, super::super::look::switch::NO_DRIVE);
    }
}
