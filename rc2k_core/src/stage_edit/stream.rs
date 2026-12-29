//! Streams: a line of points whose channel is cut into the ground and laid with the stage's water
//! picture, as the game's own stages have their streams: flat faces at the water's level with no
//! picture of their own and a water picture over them (as a ford's water is), above a bed the wheels
//! take as a wet surface (`switch::WET`, so the game's splash, sound and slowing happen by its own
//! rules) and dimly lit as the game's beds are (the water's picture washes a brightly lit bed out
//! to white), with banks that rise from the water's edge to the ground beside it.
//!
//! The channel is laid along the line from cross-sections every `STEP` metres. A cross-section is
//! six points: the ground's own height at each outer edge of the banks, the water's edge each side
//! at the water's level, and the bed's two corners below it (the sides slope down to the bed at
//! `BED_SLOPE`). The ground the channel covers is taken away (`lines_cut::cut_out`): the faces it
//! reaches are cut along the channel's edge and what lies outside is made again, so there is no gap
//! and nothing lies twice.
//!
//! The water's level follows the ground: under the lowest ground of a stretch of the channel by the
//! stream's `sink`, smoothed along the line so that the water falls and rises gently. At each end of
//! the line the channel closes by tapering to the ground's own height over `TAPER` metres, so that
//! nothing is left open there.
//!
//! Where the line comes near a road line's road it must pass at the road's ford (`road_ford`): the
//! road's water takes the stream's place there, and the channel stops short of the ford's banks at its
//! full width, walled up. Where a road has no ford (and no bridge) the stretch of the stream near it is
//! left out, and a warning names the place.
//!
//! Everything is worked out with the four basic operations and the square root only, so the same
//! line makes the same faces on every machine.

use super::look::Look;
use super::road_sections::RoadRun;
use super::stream_bridge::Bridge;
use serde::{Deserialize, Serialize};

/// The widths of the water, in millimetres.
pub const WIDTHS: std::ops::RangeInclusive<i32> = 300..=30_000;
/// The depths of the bed below the water's level, in millimetres.
pub const DEPTHS: std::ops::RangeInclusive<i32> = 100..=3000;
/// The widths of the bank from the water's edge to where it meets the ground, in millimetres (none
/// is an upright side).
pub const BANKS: std::ops::RangeInclusive<i32> = 0..=30_000;
/// How far below the lowest ground beside it the water lies, in millimetres.
pub const SINKS: std::ops::RangeInclusive<i32> = 50..=2000;
/// What a stream line makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    /// The width of the water, in millimetres.
    pub width: i32,
    /// How far the bed lies below the water's level, in millimetres.
    pub depth: i32,
    /// The width of the bank each side, from the water's edge to where it meets the ground, in
    /// millimetres.
    pub bank: i32,
    /// How far the water lies below the lowest ground beside it, in millimetres.
    pub sink: i32,
    /// The water's picture (the picture over the water face; its kind turns it).
    pub water: Look,
    /// The picture of the bed; none (texture 0) takes the picture of the ground it lies on.
    pub bed: Look,
    /// The picture of the banks; none (`None`) takes the bed's (what a stream made before the banks
    /// had a picture of their own has), texture 0 the picture of the ground each lies on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banks: Option<Look>,
    /// The pictures of the water after its first (the look's own), laid in turn along the stream and
    /// round again, as a road's run is (`RoadRun`).
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub water_run: RoadRun,
    /// The same for the bed.
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub bed_run: RoadRun,
    /// The same for the banks.
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub banks_run: RoadRun,
    /// Where the line passes under a road, a small bridge carries the road over the channel; none
    /// asks for a ford there (a road with neither refuses the stream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<Bridge>,
}

impl Default for Stream {
    fn default() -> Self {
        Self {
            width: 4000,
            depth: 600,
            bank: 4000,
            sink: 300,
            water: Look::default(),
            bed: Look::default(),
            banks: Some(Look::default()),
            water_run: RoadRun::default(),
            bed_run: RoadRun::default(),
            banks_run: RoadRun::default(),
            bridge: None,
        }
    }
}

impl Stream {
    /// Why the stream's numbers are past what a stream may have, if they are (the picture is not
    /// looked at: a stream that has none yet is a good line, and neither is whether the bed fits the
    /// water: a file holding such a stream is read, and its Apply refuses).
    pub fn limit_problem(&self, label: &str) -> Option<String> {
        for (name, value, range) in [
            ("width", self.width, &WIDTHS),
            ("depth", self.depth, &DEPTHS),
            ("bank", self.bank, &BANKS),
            ("sink", self.sink, &SINKS),
        ] {
            if !range.contains(&value) {
                return Some(format!(
                    "{label}: the {name} is {value} mm, it must be {} to {}",
                    range.start(),
                    range.end()
                ));
            }
        }
        if let Some(why) = self.bridge.and_then(|b| b.limit_problem(label)) {
            return Some(why);
        }
        None
    }
}
