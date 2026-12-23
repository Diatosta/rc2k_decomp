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
use super::land_ease::{SideLand, SideLandAt};
use super::look::Look;
use super::road_blend::{self, Ahead, PictureBlend};
use super::road_line::Road;
use super::road_looks::{PictureTurn, PictureTurns};
use super::road_over::{DEFAULT_KERB_ANGLE, Fade, Fades};
use serde::{Deserialize, Serialize};

/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// The side of a section on the right of a driver going along the road from its first point
/// towards its last (the section's own numbering: `walk`, `land`, `Sides::has`).
pub const RIGHT: usize = 0;
/// The side of a section on that driver's left.
pub const LEFT: usize = 1;

/// The cross-section's side (`Cross`, numbered by its offsets) of the section's side `side`, and
/// the other way round. The course has x to the right and z ahead, and the positive offsets lie a
/// quarter turn anticlockwise from the way on the plan (`road_line::side_of`): on the driver's
/// left. So the cross-section's side 0 is the section's `LEFT` and its side 1 the `RIGHT`.
pub const fn by_offsets(side: usize) -> usize {
    1 - side
}

/// The metres over which a section's measures ease in from the section before it, at the most.
pub const EASE: f64 = 12.0;
/// How near a way is to a section's start to be the same place, in metres.
const ABRUPT_START: f64 = 1.0e-3;
/// The cuts across the road an ease has, at least.
const EASE_CUTS: f64 = 4.0;
/// The pictures a new sidewalk starts with, as Port Soderick's town has them: picture 542 in the
/// kind that is the sidewalk's top (place 4, the stage's texture 82) and in the kind of the kerb's
/// face (place 8, texture 81).
pub const SIDEWALK_KIND: u32 = 0x21e4;
pub const KERB_KIND: u32 = 0x21e8;
/// A game stage that has both, and the slots of its table they are brought from: (stage, kerb face,
/// sidewalk top).
pub const PICTURES_FROM: (u32, usize, usize) = (21, 81, 82);
/// The picture the same town lays over its sidewalks and verges (grass), as the stage's table's slot
/// in the same game stage.
pub const OVER_FROM: usize = 39;
/// The widths the flat ground beside the verge may have, in millimetres, and what a road has unless
/// a section says otherwise.
pub const GROUNDS: std::ops::RangeInclusive<i32> = 0..=48_000;
pub const DEFAULT_GROUND: i32 = 32_000;
/// The road's half width and the verge's width a new road line has, in millimetres.
pub const DEFAULT_HALF_WIDTH: i32 = 4000;
pub const DEFAULT_VERGE_WIDTH: i32 = 4000;
/// The kerb heights a sidewalk may have, and its widths, in millimetres.
pub const KERBS: std::ops::RangeInclusive<i32> = 20..=400;
pub const SIDEWALKS: std::ops::RangeInclusive<i32> = 500..=8000;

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

    /// The run of `textures` in order (the first is the road's own), as a first and the rest.
    pub fn of_textures(textures: &[u16]) -> Result<(u16, Self), String> {
        let Some((&first, more)) = textures.split_first() else {
            return Err("a road's run has at least one picture".to_owned());
        };
        Ok((first, Self::new(more)?))
    }

    /// The run of the pictures after the first, and the first: the road's own look is the first.
    pub fn of_textures_run(textures: &[u16]) -> (u16, RoadRun) {
        Self::of_textures(textures).unwrap_or((0, Self::default()))
    }

    /// The pictures after the first.
    pub fn more(&self) -> &[u16] {
        &self.more[..usize::from(self.count)]
    }

    /// Whether the run has nothing after the road's own picture.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The pictures of the run, `first` (the road's own) and those after it.
    pub fn textures(&self, first: u16) -> Vec<u16> {
        std::iter::once(first)
            .chain(self.more().iter().copied())
            .collect()
    }

    /// Picture `k` of the run, counted from `first` and round again after the last.
    pub fn texture_at(&self, first: u16, k: usize) -> u16 {
        match k % (usize::from(self.count) + 1) {
            0 => first,
            n => self.more[n - 1],
        }
    }

    /// The run with each picture after the first changed by `f`.
    pub fn map(mut self, mut f: impl FnMut(u16) -> u16) -> Self {
        for t in &mut self.more[..usize::from(self.count)] {
            *t = f(*t);
        }
        self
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

impl Sides {
    pub const ALL: [Sides; 4] = [Sides::None, Sides::Left, Sides::Right, Sides::Both];

    pub fn name(self) -> &'static str {
        match self {
            Sides::None => "none",
            Sides::Left => "left",
            Sides::Right => "right",
            Sides::Both => "both",
        }
    }

    /// Whether the side (`RIGHT` or `LEFT`, as the driver has them) has a sidewalk.
    pub fn has(self, side: usize) -> bool {
        matches!(
            (self, side),
            (Sides::Both, _) | (Sides::Right, 0) | (Sides::Left, 1)
        )
    }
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

impl SideWalk {
    /// The look of the kerb's face.
    pub fn kerb_face(&self) -> Look {
        self.kerb_look.unwrap_or(self.look)
    }

    /// The same with the looks of both pictures changed by `f`.
    pub fn map_looks(self, mut f: impl FnMut(Look) -> Look) -> Self {
        Self {
            look: f(self.look),
            kerb_look: self.kerb_look.map(f),
            ..self
        }
    }
}

fn default_kerb_angle() -> i32 {
    DEFAULT_KERB_ANGLE
}

impl Sidewalks {
    /// The look of the kerb's face.
    pub fn kerb_face(&self) -> Look {
        self.kerb_look.unwrap_or(self.look)
    }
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

impl RoadSection {
    /// True when the section has sidewalks whose top is the very picture of its verge: the verge
    /// then reads as one more sidewalk.
    pub fn verge_looks_like_sidewalk(&self) -> bool {
        self.sidewalks.sides != Sides::None
            && self.verge.texture != 0
            && (0..2).any(|n| {
                self.sidewalks.sides.has(n) && self.verge.texture == self.walk(n).look.texture
            })
    }

    /// The sidewalk of `side` (0 the driver's right, 1 the left): its own when the sides differ,
    /// else the one the section has for both.
    pub fn walk(&self, side: usize) -> SideWalk {
        let shared = SideWalk {
            kerb: self.sidewalks.kerb,
            kerb_angle: self.sidewalks.kerb_angle,
            width: self.sidewalks.width,
            look: self.sidewalks.look,
            kerb_look: self.sidewalks.kerb_look,
            fade: self.fades.sidewalk,
            turn: self.turns.sidewalk,
            kerb_turn: self.turns.kerb,
        };
        if side == 1 {
            self.sidewalks.left.unwrap_or(shared)
        } else {
            shared
        }
    }

    /// The land of `side` (0 the driver's right, 1 the left).
    pub fn land(&self, side: usize) -> SideLand {
        if side == 1 {
            self.land_left
        } else {
            self.land_right
        }
        .unwrap_or_default()
    }

    /// The land of `side` set to `land` (kept as none where it is the default: the land follows the
    /// road, as wide as the default).
    pub fn set_land(&mut self, side: usize, land: SideLand) {
        let kept = (land != SideLand::default()).then_some(land);
        if side == 1 {
            self.land_left = kept;
        } else {
            self.land_right = kept;
        }
    }

    /// Whether the two sides have sidewalks of their own.
    pub fn sides_differ(&self) -> bool {
        self.sidewalks.left.is_some()
    }

    /// `walk` given to `side`: the left side's own block when the sides differ (else the left is
    /// the right, so the one block); the right side's is the section's own fields.
    pub fn set_walk(&mut self, side: usize, walk: SideWalk) {
        if side == 1 {
            if self.sides_differ() {
                self.sidewalks.left = Some(walk);
            } else {
                self.put_shared(walk);
            }
        } else {
            self.put_shared(walk);
        }
    }

    fn put_shared(&mut self, walk: SideWalk) {
        self.sidewalks.kerb = walk.kerb;
        self.sidewalks.kerb_angle = walk.kerb_angle;
        self.sidewalks.width = walk.width;
        self.sidewalks.look = walk.look;
        self.sidewalks.kerb_look = walk.kerb_look;
        self.fades.sidewalk = walk.fade;
        self.turns.sidewalk = walk.turn;
        self.turns.kerb = walk.kerb_turn;
    }

    /// The sides made to differ (the left starts as a copy of the right) or alike again (the left's
    /// own is dropped: both have the right's).
    pub fn set_sides_differ(&mut self, differ: bool) {
        self.sidewalks.left = differ.then(|| self.walk(0));
    }

    /// The section as a driver going the other way along the road has it: what was the right side's
    /// sidewalk is the left's, and the other way round.
    pub fn swap_sides(&mut self) {
        let (right, left) = (self.walk(0), self.walk(1));
        let differ = self.sides_differ();
        self.put_shared(left);
        self.sidewalks.left = differ.then_some(right);
        std::mem::swap(&mut self.land_right, &mut self.land_left);
    }

    /// Why the section cannot be built, if it cannot (`label` names the section).
    pub fn problem(&self, label: &str) -> Option<String> {
        for (name, look) in [("road", self.road), ("verge", self.verge)] {
            if look.texture == 0 {
                return Some(format!("{label}: choose the {name}'s picture first"));
            }
        }
        if self.run.more().contains(&0) {
            return Some(format!(
                "{label}: choose every picture of the road's run first"
            ));
        }
        if !super::road_line::HALF_WIDTHS.contains(&self.half_width) {
            return Some(format!(
                "{label}: the road's half width is {} mm, it must be {} to {}",
                self.half_width,
                super::road_line::HALF_WIDTHS.start(),
                super::road_line::HALF_WIDTHS.end()
            ));
        }
        if let Some(problem) = self.blend.problem(label) {
            return Some(problem);
        }
        if !super::road_line::VERGES.contains(&self.verge_width) {
            return Some(format!(
                "{label}: the verge is {} mm wide, it must be {} to {}",
                self.verge_width,
                super::road_line::VERGES.start(),
                super::road_line::VERGES.end()
            ));
        }
        for (name, width) in [("right", self.ground_right), ("left", self.ground_left)] {
            if !GROUNDS.contains(&width) {
                return Some(format!(
                    "{label}: the ground on the {name} is {width} mm wide, it must be {} to {}",
                    GROUNDS.start(),
                    GROUNDS.end()
                ));
            }
        }
        for (name, side) in [("right", 0), ("left", 1)] {
            if let Some(why) = self.land(side).problem() {
                return Some(format!("{label}: on the {name}, {why}"));
            }
        }
        if self.sidewalks.sides != Sides::None {
            for side in 0..2 {
                if !self.sidewalks.sides.has(side) {
                    continue;
                }
                let walks = self.walk(side);
                // The sides are named only when they differ.
                let label = if self.sides_differ() {
                    format!(
                        "{label}, {} sidewalk",
                        if side == 0 { "right" } else { "left" }
                    )
                } else {
                    label.to_owned()
                };
                if let Some(why) = walks.problem(&label) {
                    return Some(why);
                }
            }
        }
        None
    }
}

impl SideWalk {
    /// Why the sidewalk cannot be built, if it cannot (`label` names it).
    fn problem(&self, label: &str) -> Option<String> {
        if self.look.texture == 0 {
            return Some(format!("{label}: choose the sidewalk's picture first"));
        }
        if self.kerb_look.is_some_and(|k| k.texture == 0) {
            return Some(format!("{label}: choose the kerb's picture first"));
        }
        if !KERBS.contains(&self.kerb) {
            return Some(format!(
                "{label}: the kerb is {} mm high, it must be {} to {}",
                self.kerb,
                KERBS.start(),
                KERBS.end()
            ));
        }
        if !super::road_over::KERB_ANGLES.contains(&self.kerb_angle) {
            return Some(format!(
                "{label}: the kerb's angle is {} degrees, it must be {} to {}",
                self.kerb_angle,
                super::road_over::KERB_ANGLES.start(),
                super::road_over::KERB_ANGLES.end()
            ));
        }
        if !SIDEWALKS.contains(&self.width) {
            return Some(format!(
                "{label}: the sidewalk is {} mm wide, it must be {} to {}",
                self.width,
                SIDEWALKS.start(),
                SIDEWALKS.end()
            ));
        }
        None
    }
}

/// One side of the road at a place: whether the layout has a sidewalk there, and its measures in
/// metres (all nothing at the start of a ramp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideCross {
    pub present: bool,
    pub kerb: f64,
    /// The angle between the road's surface and the kerb's face, in degrees.
    pub angle: i32,
    pub width: f64,
    /// The sidewalk's top and the kerb's face.
    pub look: Look,
    pub kerb_look: Look,
    /// The fade of the picture over the top, and the turns of the top's and the kerb's pictures.
    pub fade: Fade,
    pub turn: PictureTurn,
    pub kerb_turn: PictureTurn,
}

/// The road's cross-section at a place: the looks and the measures in metres. Its sides are
/// numbered by the offsets: 0 the positive ones, on the driver's left, 1 the negative ones, on the
/// right (`by_offsets` gives the section's side of each).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cross {
    pub road: Look,
    /// The pictures after the road's own that its faces take in turn, and the way the section they
    /// are the run of starts at (the count of faces starts anew there).
    pub run: RoadRun,
    pub run_from: f64,
    /// The edges drawn in those pictures.
    pub drawn_edges: DrawnEdges,
    pub verge: Look,
    pub half: f64,
    pub verge_width: f64,
    /// The width of the flat ground beyond the verge, each side.
    pub ground: [f64; 2],
    /// The land beyond the verge, each side: the section's and the one's before it, and how far
    /// the ease between them has come.
    pub land: [SideLandAt; 2],
    pub sides: [SideCross; 2],
    /// How the pictures beside the road are turned against it.
    pub turns: PictureTurns,
    /// How the pictures over the road's strips fade.
    pub fades: Fades,
    /// The pictures the road blends towards where a section ahead changes them (`road_blend`).
    pub ahead: Option<Ahead>,
}

/// A section's place along the road and how far its ease runs.
#[derive(Clone, Copy, Debug)]
struct Start {
    way: f64,
    section: RoadSection,
    ease: f64,
}

/// The sections of a road along its way.
#[derive(Clone, Debug)]
pub struct Along {
    /// What the road is from its first point to the next section: the line's first section.
    base: RoadSection,
    starts: Vec<Start>,
}

/// The share of the way through an ease: smooth, level at both ends.
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Along {
    /// The sections of a road whose own settings are `road`, its first section and then `found`, as
    /// `(way, section)` ascending along the road (sections at one place keep the last; one at the
    /// first point's way takes the first's place).
    pub fn new(road: &Road, found: &[(f64, RoadSection)]) -> Self {
        let mut base = road.first;
        let mut list: Vec<(f64, RoadSection)> = Vec::new();
        for &(way, section) in found {
            match list.last_mut() {
                Some(last) if way - last.0 < 1.0e-6 => last.1 = section,
                _ => list.push((way, section)),
            }
        }
        if let Some(&(way, section)) = list.first()
            && way < 1.0e-6
        {
            base = section;
            list.remove(0);
        }
        let starts = (0..list.len())
            .map(|k| Start {
                way: list[k].0,
                section: list[k].1,
                ease: list
                    .get(k + 1)
                    .map_or(EASE, |next| (next.0 - list[k].0).min(EASE)),
            })
            .collect();
        Self { base, starts }
    }

    /// These sections with the ease of every section that starts within a hair of one of `ways`
    /// taken away: the road takes its measures in full from there. A junction's corner is such a
    /// place: the junction's middle piece lays what the corner turns into (a sidewalk that ends there is brought down
    /// round it), and an ease on the leg beyond it would taper the sidewalk a second time along the
    /// leg's edge.
    pub fn with_abrupt_starts_at(mut self, ways: &[f64]) -> Self {
        for start in &mut self.starts {
            if ways.iter().any(|w| (w - start.way).abs() < ABRUPT_START) {
                start.ease = 0.0;
            }
        }
        self
    }

    /// Whether there is no section at all (the road is what the line's settings make).
    pub fn is_plain(&self) -> bool {
        self.starts.is_empty() && self.base.sidewalks.sides == Sides::None
    }

    /// The first place where the road is narrower than `half_width` (mm), as the way along the road
    /// where that section starts (metres) and its half width.
    pub fn first_narrower(&self, half_width: i32) -> Option<(f64, i32)> {
        std::iter::once((0.0, &self.base))
            .chain(self.starts.iter().map(|st| (st.way, &st.section)))
            .find(|(_, section)| section.half_width < half_width)
            .map(|(way, section)| (way, section.half_width))
    }

    /// Whether the road has sidewalks anywhere.
    pub fn has_sidewalks(&self) -> bool {
        self.base.sidewalks.sides != Sides::None
            || self
                .starts
                .iter()
                .any(|st| st.section.sidewalks.sides != Sides::None)
    }

    /// The most a cut across the road may be from the next where `s` is within a section's ease (a
    /// few cuts to a ease, so that a ramp is not a step), if it is.
    pub fn ease_step(&self, s: f64) -> Option<f64> {
        self.starts
            .iter()
            .find(|st| st.ease > 0.0 && s >= st.way - 1.0e-9 && s < st.way + st.ease - 1.0e-9)
            .map(|st| st.ease / EASE_CUTS)
    }

    /// The widest the road's ground reaches from the centre line anywhere in the stretch from the
    /// way `from` to the way `to` (the sections in force there, and the one an ease is leaving), in
    /// metres: the half width, the verge, the widest sidewalk and the ground beyond.
    pub fn widest_reach(&self, from: f64, to: f64) -> f64 {
        let mut widest = 0.0f64;
        let mut count = |section: &RoadSection| {
            let walk = (0..2)
                .filter(|&n| section.sidewalks.sides.has(n))
                .map(|n| f64::from(section.walk(n).width))
                .fold(0.0, f64::max);
            let reach = f64::from(
                section.half_width
                    + section.verge_width
                    + section.ground_right.max(section.ground_left),
            ) + walk;
            widest = widest.max(reach / MM);
        };
        let first_end = self.starts.first().map(|st| st.way + st.ease);
        if first_end.is_none_or(|end| end > from) {
            count(&self.base);
        }
        for (k, st) in self.starts.iter().enumerate() {
            let end = self
                .starts
                .get(k + 1)
                .map_or(f64::INFINITY, |next| next.way + next.ease);
            if st.way < to && end > from {
                count(&st.section);
            }
        }
        widest
    }

    /// The ways the road changes at, ascending: where each section starts and where its ease ends.
    /// A cut across the road is laid at each of them.
    pub fn breaks(&self) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for start in &self.starts {
            out.push(start.way);
            if start.ease > 0.0 {
                out.push(start.way + start.ease);
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < 1.0e-6);
        out
    }

    /// The section in force before the section that starts at `starts[k]`.
    fn section_before(&self, k: usize) -> &RoadSection {
        if k == 0 {
            &self.base
        } else {
            &self.starts[k - 1].section
        }
    }

    /// The blend towards the section that starts at `starts[k]`: where it begins and the pictures
    /// it changes (none if the blend is off or the section keeps every picture).
    fn blend_towards(&self, k: usize) -> Option<(f64, Ahead)> {
        let next = self.starts.get(k)?;
        let blend = next.section.blend.metres();
        if blend <= 0.0 {
            return None;
        }
        let (was, now) = (self.section_before(k), &next.section);
        let sidewalk = |n: usize| {
            if was.sidewalks.sides.has(n) && now.sidewalks.sides.has(n) {
                road_blend::changed(was.walk(n).look.texture, now.walk(n).look.texture)
            } else {
                None
            }
        };
        let ahead = Ahead {
            amount: 0,
            road: road_blend::changed(was.road.texture, now.road.texture),
            verge: road_blend::changed(was.verge.texture, now.verge.texture),
            sidewalk: [0, 1].map(|n| sidewalk(by_offsets(n))),
        };
        if ahead.road.is_none() && ahead.verge.is_none() && ahead.sidewalk == [None, None] {
            return None;
        }
        let from = road_blend::blend_start(
            blend,
            k.checked_sub(1).map(|j| self.starts[j].way),
            next.way,
        );
        Some((from, ahead))
    }

    /// The ways a cut across the road is laid at for the blends (where each begins).
    pub fn blend_cuts(&self) -> Vec<f64> {
        (0..self.starts.len())
            .filter_map(|k| self.blend_towards(k).map(|(from, _)| from))
            .collect()
    }

    /// The road at the way `s` as it is in the stretch whose middle is `piece_mid` (the same way at
    /// a break is the end of one stretch and the start of the next, with their own looks).
    pub fn at(&self, s: f64, piece_mid: f64) -> Cross {
        let k = self.starts.partition_point(|st| st.way <= piece_mid);
        let (before, now, ease_from) = match k {
            0 => (self.base, self.base, f64::NEG_INFINITY),
            _ => {
                let st = &self.starts[k - 1];
                let before = if k == 1 {
                    self.base
                } else {
                    self.starts[k - 2].section
                };
                (before, st.section, st.way)
            }
        };
        let ease = if k == 0 { 0.0 } else { self.starts[k - 1].ease };
        let t = if ease > 0.0 {
            smooth(((s - ease_from) / ease).clamp(0.0, 1.0))
        } else {
            1.0
        };
        let easing = k > 0 && piece_mid < ease_from + ease;
        let side = |n: usize| -> SideCross {
            let (a, b) = (before.walk(n), now.walk(n));
            let (has_a, has_b) = (before.sidewalks.sides.has(n), now.sidewalks.sides.has(n));
            let measure = |w: &SideWalk, has: bool| {
                if has {
                    (f64::from(w.kerb) / MM, f64::from(w.width) / MM)
                } else {
                    (0.0, 0.0)
                }
            };
            let (ka, wa) = measure(&a, has_a);
            let (kb, wb) = measure(&b, has_b);
            let shown = if has_b { b } else { a };
            SideCross {
                present: has_b || (easing && has_a),
                kerb: mix(ka, kb, t),
                // The kerb's angle eases with the measures when the sidewalk goes on through the
                // section's start; a sidewalk that starts or ends has the angle it has.
                angle: if has_a && has_b {
                    mix(f64::from(a.kerb_angle), f64::from(b.kerb_angle), t).round() as i32
                } else {
                    shown.kerb_angle
                },
                width: mix(wa, wb, t),
                look: shown.look,
                kerb_look: shown.kerb_face(),
                fade: shown.fade,
                turn: shown.turn,
                kerb_turn: shown.kerb_turn,
            }
        };
        let ahead = self.blend_towards(k).and_then(|(from, ahead)| {
            let amount = road_blend::amount_at(s, from, self.starts[k].way)?;
            Some(Ahead { amount, ..ahead })
        });
        Cross {
            road: now.road,
            run: now.run,
            run_from: ease_from,
            drawn_edges: now.drawn_edges.unwrap_or_default(),
            verge: now.verge,
            half: mix(
                f64::from(before.half_width) / MM,
                f64::from(now.half_width) / MM,
                t,
            ),
            verge_width: mix(
                f64::from(before.verge_width) / MM,
                f64::from(now.verge_width) / MM,
                t,
            ),
            ground: [0, 1].map(|n| {
                let ground = |s: &RoadSection| {
                    f64::from(if by_offsets(n) == RIGHT {
                        s.ground_right
                    } else {
                        s.ground_left
                    }) / MM
                };
                mix(ground(&before), ground(&now), t)
            }),
            land: [0, 1].map(|n| SideLandAt {
                before: before.land(by_offsets(n)),
                now: now.land(by_offsets(n)),
                t,
            }),
            sides: [0, 1].map(|n| side(by_offsets(n))),
            turns: now.turns,
            fades: now.fades,
            ahead,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    #[test]
    fn a_verge_with_the_sidewalk_picture_is_noticed() {
        let mut section = road().first;
        section.verge = look(7);
        section.sidewalks.look = look(7);
        section.sidewalks.sides = Sides::None;
        assert!(!section.verge_looks_like_sidewalk());
        section.sidewalks.sides = Sides::Both;
        assert!(section.verge_looks_like_sidewalk());
        section.sidewalks.look = look(8);
        assert!(!section.verge_looks_like_sidewalk());
    }

    fn road() -> Road {
        Road {
            first: RoadSection {
                road: look(1),
                verge: look(2),
                half_width: 4000,
                verge_width: 3000,
                ..RoadSection::default()
            },
            ground: look(3),
            split_every: 240_000,
            main: true,
            gates: true,
            ..Road::default()
        }
    }

    fn town() -> RoadSection {
        RoadSection {
            drawn_edges: None,
            run: Default::default(),
            blend: Default::default(),
            road: look(10),
            verge: look(11),
            half_width: 5000,
            verge_width: 1000,
            sidewalks: Sidewalks {
                sides: Sides::Both,
                kerb: 150,
                kerb_angle: 90,
                width: 2000,
                look: look(12),
                kerb_look: None,
                left: None,
            },
            ground_right: DEFAULT_GROUND,
            ground_left: DEFAULT_GROUND,
            land_right: None,
            land_left: None,
            turns: PictureTurns::default(),
            fades: Fades::default(),
        }
    }

    #[test]
    fn a_sections_picture_turns_hold_from_its_start_to_the_next_section() {
        use super::super::road_looks::PictureTurn;
        let mut r = road();
        r.first.turns.ground = PictureTurn::AlongMirrored;
        let mut across = town();
        across.turns.verge = PictureTurn::Across;
        let along = Along::new(&r, &[(100.0, across), (200.0, town())]);
        assert_eq!(along.at(50.0, 50.0).turns, r.first.turns);
        assert_eq!(along.at(150.0, 150.0).turns.verge, PictureTurn::Across);
        assert_eq!(along.at(250.0, 250.0).turns, PictureTurns::default());
    }

    #[test]
    fn sides_that_differ_each_take_their_own_sidewalk_looks() {
        use super::super::road_looks::PictureTurn;
        let mut section = town();
        // Alike: both sides read the one block.
        assert!(!section.sides_differ());
        assert_eq!(section.walk(0), section.walk(1));
        section.set_sides_differ(true);
        assert_eq!(section.walk(0), section.walk(1), "starts as a copy");
        let mut left = section.walk(1);
        left.look = look(21);
        left.kerb_look = Some(look(22));
        left.width = 3000;
        left.kerb = 200;
        left.fade = Fade {
            inner: 10,
            outer: 20,
        };
        left.turn = PictureTurn::Across;
        left.kerb_turn = PictureTurn::AlongMirrored;
        section.set_walk(1, left);
        assert_eq!(section.walk(0).look, look(12), "the right keeps its own");
        let at = Along::new(&road(), &[(0.0, section)]).at(50.0, 50.0);
        let (right, left_side) = (at.sides[by_offsets(RIGHT)], at.sides[by_offsets(LEFT)]);
        assert_eq!((right.look, right.kerb_look), (look(12), look(12)));
        assert_eq!((left_side.look, left_side.kerb_look), (look(21), look(22)));
        assert_eq!((right.width, left_side.width), (2.0, 3.0));
        assert_eq!((right.kerb, left_side.kerb), (0.15, 0.2));
        assert_eq!(right.turn, PictureTurn::Along);
        assert_eq!(
            (left_side.fade, left_side.turn, left_side.kerb_turn),
            (
                Fade {
                    inner: 10,
                    outer: 20
                },
                PictureTurn::Across,
                PictureTurn::AlongMirrored
            )
        );
        // Alike again: the left is the right.
        section.set_sides_differ(false);
        assert_eq!(section.walk(1), section.walk(0));
    }

    #[test]
    fn a_section_edited_while_the_sides_are_alike_changes_both_sides() {
        let mut section = town();
        let mut walk = section.walk(0);
        walk.look = look(30);
        section.set_walk(1, walk);
        assert_eq!(
            (section.walk(0).look, section.walk(1).look),
            (look(30), look(30))
        );
    }

    #[test]
    fn turning_the_road_round_swaps_the_sides_blocks() {
        let mut section = town();
        section.set_sides_differ(true);
        let mut left = section.walk(1);
        left.look = look(21);
        section.set_walk(1, left);
        let (right_before, left_before) = (section.walk(0), section.walk(1));
        section.swap_sides();
        assert_eq!(
            (section.walk(0), section.walk(1)),
            (left_before, right_before)
        );
        section.swap_sides();
        assert_eq!(
            (section.walk(0), section.walk(1)),
            (right_before, left_before)
        );
        // Alike: nothing to swap.
        let mut same = town();
        let before = same;
        same.swap_sides();
        assert_eq!(same, before);
    }

    #[test]
    fn a_missing_left_block_means_the_sides_are_alike() {
        let text = toml::to_string(&town()).unwrap();
        assert!(!text.contains("sidewalks.left"), "{text}");
        let back: RoadSection = toml::from_str(&text).unwrap();
        assert_eq!(back, town());
        let mut differ = town();
        differ.set_sides_differ(true);
        let text = toml::to_string(&differ).unwrap();
        assert!(text.contains("sidewalks.left"), "{text}");
        assert_eq!(toml::from_str::<RoadSection>(&text).unwrap(), differ);
    }

    #[test]
    fn each_sides_sidewalk_is_checked_when_the_sides_differ() {
        let mut section = town();
        section.set_sides_differ(true);
        assert_eq!(section.problem("s"), None);
        let mut left = section.walk(1);
        left.width = 100;
        section.set_walk(1, left);
        let why = section.problem("s").unwrap();
        assert!(why.contains("left sidewalk"), "{why}");
        // A side with no sidewalk is not asked for one.
        section.sidewalks.sides = Sides::Right;
        assert_eq!(section.problem("s"), None);
    }

    #[test]
    fn without_sections_the_road_is_the_lines() {
        let along = Along::new(&road(), &[]);
        assert!(along.is_plain());
        assert!(along.breaks().is_empty());
        let c = along.at(123.0, 123.0);
        assert_eq!((c.road, c.verge), (look(1), look(2)));
        assert_eq!((c.half, c.verge_width), (4.0, 3.0));
        assert!(!c.sides[0].present && !c.sides[1].present);
    }

    #[test]
    fn a_section_changes_the_looks_at_its_cut_and_eases_the_measures() {
        let along = Along::new(&road(), &[(100.0, town())]);
        assert_eq!(along.breaks(), vec![100.0, 100.0 + EASE]);
        // Before it: the line's own.
        let before = along.at(100.0, 99.0);
        assert_eq!((before.road, before.half), (look(1), 4.0));
        assert!(!before.sides[0].present);
        // At its start the looks are the section's and the measures the old ones, with the
        // sidewalks present and nothing of them yet.
        let start = along.at(100.0, 101.0);
        assert_eq!((start.road, start.verge), (look(10), look(11)));
        assert_eq!((start.half, start.verge_width), (4.0, 3.0));
        for s in start.sides {
            assert!(s.present && s.kerb == 0.0 && s.width == 0.0);
            assert_eq!(s.look, look(12));
        }
        // Half way: between; after the ease: the section's own.
        let half = along.at(100.0 + EASE / 2.0, 101.0);
        assert_eq!(half.half, 4.5);
        assert_eq!(half.sides[0].kerb, 0.075);
        let after = along.at(100.0 + EASE, 100.0 + EASE + 1.0);
        assert_eq!((after.half, after.verge_width), (5.0, 1.0));
        assert_eq!((after.sides[1].kerb, after.sides[1].width), (0.15, 2.0));
    }

    #[test]
    fn a_kerb_ends_with_a_ramp_and_keeps_its_picture_while_it_does() {
        let plain = road().first;
        let along = Along::new(&road(), &[(100.0, town()), (300.0, plain)]);
        let in_ease = along.at(306.0, 301.0);
        assert!(in_ease.sides[0].present);
        assert_eq!(in_ease.sides[0].kerb, 0.075);
        assert_eq!(
            in_ease.sides[0].look,
            look(12),
            "the old picture shrinks away"
        );
        assert_eq!(in_ease.road, look(1), "the road's look changed at the cut");
        let after = along.at(330.0, 320.0);
        assert!(!after.sides[0].present && !after.sides[1].present);
    }

    #[test]
    fn sides_are_the_drivers() {
        let one = |sides| RoadSection {
            run: Default::default(),
            sidewalks: Sidewalks {
                sides,
                ..town().sidewalks
            },
            ..town()
        };
        // The cross-section counts its sides by the offsets: the positive ones (0) are the
        // driver's left.
        assert_eq!((by_offsets(LEFT), by_offsets(RIGHT)), (0, 1));
        let right = Along::new(&road(), &[(0.0, one(Sides::Right))]).at(50.0, 50.0);
        assert!(!right.sides[0].present && right.sides[1].present);
        let left = Along::new(&road(), &[(0.0, one(Sides::Left))]).at(50.0, 50.0);
        assert!(left.sides[0].present && !left.sides[1].present);
    }

    #[test]
    fn a_section_on_the_first_point_is_what_the_run_up_has_too() {
        let along = Along::new(&road(), &[(0.0, town())]);
        assert!(along.breaks().is_empty());
        let c = along.at(-50.0, -50.0);
        assert_eq!((c.road, c.half), (look(10), 5.0));
        assert!(c.sides[0].present);
        assert_eq!((c.sides[0].kerb, c.sides[0].width), (0.15, 2.0));
    }

    #[test]
    fn sections_close_together_ease_over_the_gap_and_one_place_keeps_the_last() {
        let along = Along::new(&road(), &[(100.0, town()), (104.0, road().first)]);
        assert_eq!(along.breaks(), vec![100.0, 104.0, 116.0]);
        let same = Along::new(&road(), &[(100.0, road().first), (100.0, town())]);
        assert_eq!(same.at(200.0, 200.0).road, look(10));
    }

    #[test]
    fn a_section_must_make_a_road() {
        assert_eq!(town().problem("s"), None);
        let mut s = town();
        s.sidewalks.kerb = 5;
        assert!(s.problem("s").unwrap().contains("kerb"));
        s = town();
        s.sidewalks.look.texture = 0;
        assert!(s.problem("s").unwrap().contains("sidewalk's picture"));
        s = town();
        s.half_width = 100;
        assert!(s.problem("s").unwrap().contains("half width"));
        // Without sidewalks their measures do not matter.
        s = town();
        s.sidewalks = Sidewalks::default();
        assert_eq!(s.problem("s"), None);
    }

    #[test]
    fn the_kerb_has_the_sidewalks_picture_until_it_has_its_own() {
        let mut section = town();
        assert_eq!(section.sidewalks.kerb_face(), section.sidewalks.look);
        section.sidewalks.kerb_look = Some(look(77));
        let along = Along::new(&road(), &[(0.0, section)]);
        let side = along.at(50.0, 50.0).sides[0];
        assert_eq!(side.look, section.sidewalks.look);
        assert_eq!(side.kerb_look.texture, 77);
        section.sidewalks.kerb_look = Some(look(0));
        assert!(section.problem("s").unwrap().contains("kerb's picture"));
    }

    #[test]
    fn the_ground_beside_the_verge_eases_to_the_sections_widths() {
        let mut section = town();
        section.ground_right = 0;
        section.ground_left = 10_000;
        let along = Along::new(&road(), &[(100.0, section)]);
        let before = along.at(50.0, 50.0);
        assert_eq!(before.ground, [32.0, 32.0]);
        let half = along.at(100.0 + EASE / 2.0, 101.0);
        let right = half.ground[by_offsets(RIGHT)];
        assert!(right < 32.0 && right > 0.0);
        let after = along.at(100.0 + EASE, 100.0 + EASE + 1.0);
        // (The cross-section's sides: the driver's left first.)
        assert_eq!(after.ground, [10.0, 0.0]);
        section.ground_left = 49_000;
        assert!(section.problem("s").unwrap().contains("ground"));
    }

    #[test]
    fn the_kerbs_angle_eases_with_the_measures_where_the_sidewalk_goes_on() {
        let mut section = town();
        section.sidewalks.kerb_angle = 60;
        let mut first = town();
        first.sidewalks.kerb_angle = 90;
        let along = Along::new(&road(), &[(0.0, first), (100.0, section)]);
        assert_eq!(along.at(50.0, 50.0).sides[0].angle, 90);
        let half = along.at(100.0 + EASE / 2.0, 101.0).sides[0].angle;
        assert!(half < 90 && half > 60, "{half}");
        assert_eq!(
            along.at(100.0 + EASE, 100.0 + EASE + 1.0).sides[0].angle,
            60
        );
        // A sidewalk that starts has its own angle from the first cut.
        let mut bare = town();
        bare.sidewalks.sides = Sides::None;
        let along = Along::new(&road(), &[(0.0, bare), (100.0, section)]);
        assert_eq!(along.at(100.0, 101.0).sides[0].angle, 60);
    }

    #[test]
    fn the_widest_reach_is_of_the_sections_in_force() {
        let mut wide = town();
        wide.ground_right = 48_000;
        let along = Along::new(&road(), &[(100.0, wide), (300.0, town())]);
        // The road's own: 4 + 3 + 32; the town: 5 + 1 + 2 + 32; the wide one: 5 + 1 + 2 + 48.
        assert_eq!(along.widest_reach(0.0, 50.0), 39.0);
        assert_eq!(along.widest_reach(150.0, 200.0), 56.0);
        assert_eq!(along.widest_reach(350.0, 400.0), 40.0);
        // The ease out of a section still has some of it.
        assert_eq!(along.widest_reach(300.0 + 1.0, 301.0), 56.0);
    }

    #[test]
    fn a_new_sidewalk_starts_with_port_sodericks_pictures_the_top_and_the_kerb_not_swapped() {
        // Measured on stage 21's faces: the sidewalk's top faces (29590, 29592, ...) have texture 82,
        // whose kind is 8676 (picture 542, place 4); the kerb faces (29611 to 29615, ...) have
        // texture 81, kind 8680 (place 8).
        assert_eq!((SIDEWALK_KIND, KERB_KIND), (8676, 8680));
        let (stage, kerb_slot, top_slot) = PICTURES_FROM;
        assert_eq!((stage, kerb_slot, top_slot), (21, 81, 82));
    }
}
