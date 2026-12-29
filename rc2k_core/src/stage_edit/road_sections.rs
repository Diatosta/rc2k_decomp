//! Sections of a road line: a point of the line may start a section that sets, from there on, the
//! road's look, the verge's look, the road's half width, the verge's width and the sidewalks (none,
//! the left, the right or both sides, with a kerb height, a sidewalk width and a look). Every road
//! line has a first section, at its first point (`Road::first`), and points with no section keep the
//! section before them; the first section is what the run-up before the first point has too.
//!
//! Between two sections the measures (the widths, the kerb and the sidewalk) ease over a short run
//! that begins where the later section does (`EASE` metres, or less where the next section begins
//! sooner); the looks change in one cut across the road where the later section begins. A kerb and
//! its sidewalk grow from nothing over that run and shrink to nothing over the next, so a kerb starts
//! and ends with a ramp.
//!
//! The way along is the road's own (metres from its first point); everything is worked out with the
//! four basic operations, so the same line makes the same bytes everywhere.

use super::drawn_edges::DrawnEdges;
use super::land_ease::SideLand;
use super::look::Look;
use super::road_blend::PictureBlend;
use super::road_looks::{PictureTurn, PictureTurns};
use super::road_over::{DEFAULT_KERB_ANGLE, Fade, Fades};
use serde::{Deserialize, Serialize};

/// The widths the flat ground beside the verge may have, in millimetres, and what a road has unless
/// a section says otherwise.
pub const GROUNDS: std::ops::RangeInclusive<i32> = 0..=48_000;
pub const DEFAULT_GROUND: i32 = 32_000;
/// The road's half width and the verge's width a new road line has, in millimetres.
pub const DEFAULT_HALF_WIDTH: i32 = 4000;
pub const DEFAULT_VERGE_WIDTH: i32 = 4000;
/// The most pictures a road's run has (the road's own and those after it): enough for the longest
/// repeating pattern the game's stages lay on a road (a dirt road's of five pictures) with room to
/// spare, and small enough to keep a section's settings a few bytes.
pub const MOST_RUN: usize = 8;

/// The pictures of a road's run after the first (the road's own look has that), in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<u16>", into = "Vec<u16>")]
pub struct RoadRun {
    count: u8,
    more: [u16; MOST_RUN - 1],
}

impl RoadRun {
    /// The run that continues a road's own picture with `more` (at most `MOST_RUN - 1`).
    pub fn new(more: &[u16]) -> Result<Self, String> {
        if more.len() >= MOST_RUN {
            return Err(format!(
                "a road's run has {MOST_RUN} pictures at the most, the road's own and {} more",
                MOST_RUN - 1
            ));
        }
        let mut run = Self::default();
        run.more[..more.len()].copy_from_slice(more);
        run.count = more.len() as u8;
        Ok(run)
    }

    /// The pictures after the first.
    pub fn more(&self) -> &[u16] {
        &self.more[..usize::from(self.count)]
    }

    /// Whether the run has nothing after the road's own picture.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl TryFrom<Vec<u16>> for RoadRun {
    type Error = String;

    fn try_from(more: Vec<u16>) -> Result<Self, String> {
        Self::new(&more)
    }
}

impl From<RoadRun> for Vec<u16> {
    fn from(run: RoadRun) -> Self {
        run.more().to_vec()
    }
}

/// The sides of the road a sidewalk is on, as a driver along the road sees them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sides {
    #[default]
    None,
    Left,
    Right,
    Both,
}

/// The sidewalks of a section: where, how high the kerb is, how much its face leans out (the angle
/// in degrees between the road and the kerb's face), how wide the sidewalk is (millimetres) and what
/// it looks like (its top, and the kerb's face if it is not the same).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidewalks {
    pub sides: Sides,
    pub kerb: i32,
    /// The angle between the road's surface and the kerb's face, in degrees (`KERB_ANGLES`).
    #[serde(default = "default_kerb_angle")]
    pub kerb_angle: i32,
    pub width: i32,
    /// The sidewalk's top.
    pub look: Look,
    /// The kerb's upright face: the sidewalk's own picture until one is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerb_look: Option<Look>,
    /// The left side's own sidewalk when the two sides differ: the fields above (with the section's
    /// fade and turns of the sidewalk) are then the right side's. `None`: both sides are alike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<SideWalk>,
}

/// One side's sidewalk: what the section's `Sidewalks` (with the fade and the turns of the sidewalk
/// the section holds) say for both sides, or for the right one when the sides differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideWalk {
    pub kerb: i32,
    pub kerb_angle: i32,
    pub width: i32,
    /// The sidewalk's top, with the picture over it.
    pub look: Look,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerb_look: Option<Look>,
    /// How the picture over the top fades.
    pub fade: Fade,
    /// How the top's and the kerb's pictures are turned against the road.
    pub turn: PictureTurn,
    pub kerb_turn: PictureTurn,
}

fn default_kerb_angle() -> i32 {
    DEFAULT_KERB_ANGLE
}

impl Default for Sidewalks {
    fn default() -> Self {
        Self {
            sides: Sides::None,
            kerb: 150,
            kerb_angle: DEFAULT_KERB_ANGLE,
            width: 2000,
            look: Look::default(),
            kerb_look: None,
            left: None,
        }
    }
}

/// What a section sets from its point on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadSection {
    pub road: Look,
    pub verge: Look,
    /// The pictures laid one after another along the road after the road's own: the road's face
    /// `k` from the section's start (counting the faces of the road only) has picture `k` of the
    /// run (the road's own first, these after it), round again after the last. Empty: every face
    /// has the road's own, as a section without a run always did.
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub run: RoadRun,
    pub half_width: i32,
    pub verge_width: i32,
    pub sidewalks: Sidewalks,
    /// The width in millimetres of the flat ground beyond the verge, on the driver's right and on
    /// the left (0 is none).
    pub ground_right: i32,
    pub ground_left: i32,
    /// The land beyond the verge on the driver's right and on the left (`land_ease`): none follows
    /// the road, its land as wide as the default (`RoadSection::land`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_right: Option<SideLand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_left: Option<SideLand>,
    /// How the pictures of the verge, the sidewalks and the ground are turned against the road from
    /// here on.
    #[serde(default, skip_serializing_if = "PictureTurns::is_default")]
    pub turns: PictureTurns,
    /// How the pictures over the road, the verge, the sidewalk's top and the ground fade.
    #[serde(default, skip_serializing_if = "Fades::is_default")]
    pub fades: Fades,
    /// Whether the pictures blend into this section's where the section before it changes them,
    /// and over how far back from this section's start. (The line's first section has nothing
    /// before it, so its blend is not used.)
    #[serde(default, skip_serializing_if = "PictureBlend::is_default")]
    pub blend: PictureBlend,
    /// The edges drawn in the road's pictures (its own and its run's), measured when they are
    /// chosen or typed; none until then, and laid as no drawn edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_edges: Option<DrawnEdges>,
}

/// The section a road line starts with before its pictures are chosen: no pictures yet, a road 8 m
/// wide, verges of 4 m, no sidewalks, the usual ground each side.
impl Default for RoadSection {
    fn default() -> Self {
        Self {
            road: Look::default(),
            verge: Look::default(),
            run: RoadRun::default(),
            half_width: DEFAULT_HALF_WIDTH,
            verge_width: DEFAULT_VERGE_WIDTH,
            sidewalks: Sidewalks::default(),
            ground_right: DEFAULT_GROUND,
            ground_left: DEFAULT_GROUND,
            land_right: None,
            land_left: None,
            turns: PictureTurns::default(),
            fades: Fades::default(),
            blend: PictureBlend::default(),
            drawn_edges: None,
        }
    }
}
