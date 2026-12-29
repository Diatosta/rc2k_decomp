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
