//! Lines in the stage editor: a line of points laid on the ground that a fence or a row of objects
//! (poles) is built along. The editor keeps the lines with the stage's edits; what a line makes is
//! ordinary added faces and object markers that the line owns, so that building the line again
//! replaces only those.
//!
//! A line's points are whole millimetres in x and z; its height follows the ground under it unless a
//! point fixes it. Between the points the line is a centripetal Catmull-Rom curve (a sharp point is
//! a corner), worked out with the four basic operations and the square root only, which every
//! machine does the same, so that a line builds the same faces everywhere.
//!
//! The ownership of faces is by number, with a check number of each face as the line made it: a face
//! whose check number differs now has been edited by hand, and building the line again keeps it
//! (and says so) instead of replacing it.

use super::EditError;
use super::build::TWO_SIDED;
use super::image::{CourseImage, FACE, FaceBytes, Point, UNIT, dword, is_drawn};
use super::land_ease::PointLand;
use super::lines_follow::{CornerGraph, LEAST_REACH, MOST_REACH};
use super::lines_tie::Tie;
use super::look::{AddedFace, Look, NO_LIGHT, NOT_DRIVEN_ON};
use super::road_attach::Attach;
use super::road_ford::Ford;
use super::road_height;
use super::road_line::{self, Road};
use super::road_route::RouteEnd;
use super::road_sections::RoadSection;
use super::stream::Stream;
use super::wall_attach::{self, AttachEnd};
use crate::math::portable;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Millimetres in a metre (a unit of the course is a metre).
const MM: f64 = 1000.0;
/// The most points a line has.
pub const MOST_POINTS: usize = 4096;
/// The fewest points a line of any kind is built from: a road, a wall, a row of poles and a stream
/// all run between two points at least.
pub const LEAST_POINTS: usize = 2;
/// The most lines a stage has.
pub const MOST_LINES: usize = 256;
/// The highest number a line of a file may have (new lines are numbered one past the highest, so
/// a number must leave room).
pub const MOST_ID: u32 = 1 << 24;
/// The least and the most spacing of posts or poles, in millimetres.
pub const LEAST_SPACING: i32 = 500;
pub const MOST_SPACING: i32 = 200_000;
/// The most height of a fence, in millimetres.
pub const MOST_HEIGHT: i32 = 60_000;
/// The most a pole may stand off the line, in millimetres.
pub const MOST_OFFSET: i32 = 100_000;
/// The most samples (posts, poles) a line may make.
pub const MOST_SAMPLES: usize = 60_000;
/// The furthest a point of a line may lie from the stage's origin on either axis, in millimetres:
/// the stage's world box. The course holds a place in 32 bits of 1/65536 metre, so the box is a
/// little under 32 km a side half (the rest is room for what is built beside a line).
pub const MOST_DISTANCE: i32 = 32_000_000;
/// The most samples the curve makes along one segment or arc (a longer one is sampled more coarsely).
const MOST_SEGMENT_STEPS: usize = 4096;
/// How far apart the curve is first sampled, in metres.
const CURVE_STEP: f64 = 0.25;
/// How far apart the line is sampled for cutting the ground, in metres.
const CUT_STEP: f64 = 2.0;
/// The cell of the ground index, in metres.
const CELL: f64 = 16.0;
/// The share of a face's normal that has to point up for it to be ground.
const GROUND_SHARE: f64 = 0.3;

/// A point of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinePoint {
    /// The place on the ground, in whole millimetres.
    pub x: i32,
    pub z: i32,
    /// The height in millimetres when the point fixes it; the ground's height otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
    /// For a road line's point with a fixed height: the height is a bump (it eases back to the
    /// height the road would have without it, over `reach_before` and `reach_after`; consecutive
    /// bump points make one stretch) and not a slope (the road runs smoothly on to the next
    /// points that fix a height).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bump: bool,
    /// A bump's reach before and after it in millimetres (a stretch of bump points has its first
    /// point's before and its last point's after); none is `road_height::DEFAULT_REACH`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_before: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_after: Option<i32>,
    /// Whether the line curves through the point (else it is a corner).
    #[serde(default)]
    pub smooth: bool,
    /// For a road line: the section that starts at this point (its looks, widths and sidewalks
    /// from here on; `road_sections`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<RoadSection>,
    /// For a road line: the ford the road makes at this point (centred on it; `road_ford`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ford: Option<Ford>,
    /// The radius in millimetres of the bend the line makes through this point: it runs straight to
    /// where the arc of this radius touches both its legs, round the arc, and on straight (a
    /// fillet; the legs are the lines to the points either side). None: the line curves through
    /// the point as a spline does (or is a corner when `smooth` is not set). Not on a line's ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<i32>,
    /// For a road line: this point is a square junction corner (a T), not a rounded bend. The road's
    /// strips run straight to it and meet at a mitre (the outer corner is square); the route takes
    /// a small arc of its own. The value is the radius in millimetres of the kerb that rounds the
    /// corner's inside (0 for none). On a side road's first point it is the radius of the kerbs at
    /// its mouth. Not with `radius`, not on a line's ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<i32>,
    /// For the first or last point of a road line: the metres, in millimetres, over which the road
    /// eases between a junction's straight run and its drawn curve at that end
    /// (`road_line::BLEND_LENGTHS`); none is `road_line::DEFAULT_BLEND_LENGTH`. Each end has its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub junction_blend: Option<i32>,
    /// Whether the line is cut before this point: it does not run from the point before it to this
    /// one (a line tied to a road is cut at the road's junctions and fords; `lines_tie`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gap: bool,
    /// For the main road: this point is a split (a timed place of the stage), kept besides the ones
    /// the road's spacing makes (`Road::split_every`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub split: bool,
    /// For the main road whose ends are at its points: the start line or the finish line is at this
    /// point (else a run-up's length after the first point, a run-out's before the last;
    /// `road_route`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_end: Option<RouteEnd>,
    /// For the first or last point of a road line: the road it is attached to. The point stays on
    /// that road's middle at that way along it, at the road's height there (`road_attach`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach: Option<Attach>,
    /// For the first or last point of a wall line: the end of another wall line it is attached to.
    /// The point stands where that end stands (`wall_attach`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach_end: Option<AttachEnd>,
    /// For a wall line that snaps to the ground's corners: this point is not taken to a corner but
    /// stays where it is, and the stretches to and from it are laid as a wall that does not snap
    /// (straight, cutting the faces they cross; `lines_follow`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    /// For a road line: how the land beside the road looks from this point on (`land_ease`); none
    /// follows the points around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land: Option<PointLand>,
    /// For the first or last point of a secondary road that ends on another road: the road is
    /// closed to cars there by a barrier across it (`road_closed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<super::road_closed::Closed>,
}

impl LinePoint {
    pub fn new(x: i32, z: i32) -> Self {
        Self {
            x,
            z,
            height: None,
            bump: false,
            reach_before: None,
            reach_after: None,
            smooth: true,
            section: None,
            ford: None,
            radius: None,
            corner: None,
            junction_blend: None,
            gap: false,
            split: false,
            route_end: None,
            attach: None,
            attach_end: None,
            free: false,
            land: None,
            closed: None,
        }
    }

    pub fn metres(&self) -> [f64; 2] {
        [f64::from(self.x) / MM, f64::from(self.z) / MM]
    }

    /// Whether a wall that snaps to the ground's corners leaves the point where it is: it is free,
    /// or it stands at another wall's end.
    pub fn stays(&self) -> bool {
        self.free || self.attach_end.is_some()
    }
}

/// What a fence line makes: upright two-sided faces a post spacing long, and (with `solid`) a cut of
/// the ground faces it crosses along the line, so that the car meets a wall there.
/// How many bands a fence may have above its first one.
pub const MORE_BANDS: usize = 3;

/// A band of a fence above the first: its height in millimetres (0 is no band) and its texture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallBand {
    pub height: i32,
    pub texture: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wall {
    /// The picture: a texture of the stage's table.
    pub texture: u16,
    /// The height, in millimetres.
    pub height: i32,
    /// The length of a piece between posts, in millimetres.
    pub spacing: i32,
    pub solid: bool,
    /// Whether the line's points are taken to the ground's corners and the line follows the
    /// ground's edges between them (`lines_follow`), so that the wall divides no face.
    #[serde(default)]
    pub snap: bool,
    /// How far, in millimetres, a point is taken to a corner.
    #[serde(default = "default_reach")]
    pub reach: i32,
    /// The thickness, in millimetres: 0 makes upright two-sided faces, above 0 a block along the
    /// line (`thick_wall`).
    #[serde(default)]
    pub thickness: i32,
    /// The texture of a block's top; 0 is the fence's own.
    #[serde(default)]
    pub top_texture: u16,
    /// Where a block stands in relation to the line.
    #[serde(default)]
    pub stands: super::thick_wall::Stands,
    /// Whether a thin wall's faces are drawn from one side only, as the game's own walls are (one
    /// face towards the road, nothing behind), instead of from both. A block has no such choice.
    #[serde(default)]
    pub one_sided: bool,
    /// Which side a one-sided wall is seen from: by default the right-hand side of the way the
    /// line runs, turned the left-hand side.
    #[serde(default)]
    pub turned: bool,
    /// The bands above the first (which is `height` high with `texture`), from the ground up, like
    /// the game's tree walls; the first with no height ends the list.
    #[serde(default)]
    pub more: [WallBand; MORE_BANDS],
    /// The pictures that follow the first column's along the wall, and how each is laid
    /// (`wall_pattern`).
    #[serde(
        default,
        skip_serializing_if = "super::wall_pattern::Pattern::is_plain"
    )]
    pub pattern: super::wall_pattern::Pattern,
    /// One board on a block's top, on its far edge (`wall_board`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<super::wall_board::WallBoard>,
}

impl Wall {
    /// The bands above the first, as the wall builder takes them.
    pub fn more_bands(&self) -> Vec<super::thick_wall::Band> {
        self.more
            .iter()
            .take_while(|b| b.height > 0)
            .map(|b| super::thick_wall::Band {
                height: f64::from(b.height) / MM,
                texture: b.texture,
            })
            .collect()
    }
}

/// How far a new wall's points are taken to a ground corner, in millimetres: more than half the
/// length of a road's faces, so a point laid beside a road finds a corner. (A wall saved without a
/// reach keeps the old one.)
const NEW_WALL_REACH: i32 = 5000;

fn default_reach() -> i32 {
    super::lines_follow::DEFAULT_REACH
}

/// The reach a new wall's points are taken to a ground corner within, in millimetres: on land the
/// editor's road lines lay (`new_land`) the size of its largest faces, so a point anywhere on it
/// finds a corner; on a stage of the game `NEW_WALL_REACH`.
pub fn new_wall_reach(new_land: bool) -> i32 {
    if new_land {
        super::land_grain::DEFAULT_LAND_STEP.clamp(
            super::lines_follow::LEAST_REACH,
            super::lines_follow::MOST_REACH,
        )
    } else {
        NEW_WALL_REACH
    }
}

impl Default for Wall {
    fn default() -> Self {
        Self {
            texture: 0,
            height: 1500,
            spacing: 4000,
            solid: true,
            snap: true,
            reach: NEW_WALL_REACH,
            thickness: 0,
            top_texture: 0,
            stands: super::thick_wall::Stands::Centred,
            one_sided: false,
            turned: false,
            more: [WallBand::default(); MORE_BANDS],
            pattern: super::wall_pattern::Pattern::default(),
            board: None,
        }
    }
}

/// The kinds of wall the Lines panel starts a wall line from: each sets the size and the make of
/// the wall (what the picture is, whether the car meets it and how it snaps stay as they were).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallPreset {
    /// A thin fence: one face seen from both sides, 1.5 m high.
    Fence,
    /// A thick wall: a block 2 m high and 0.4 m thick, centred on the line.
    Wall,
    /// Stands: a tall block 3 m high and 4 m thick that stands all to the right of the line.
    Stands,
    /// A tree wall: thin, the layers piled from the ground up like the game's tree walls.
    TreeWall,
}

/// How high each layer of a tree wall is, in millimetres, and how many layers it has most.
pub const TREE_LAYER: i32 = 3000;

impl WallPreset {
    pub const ALL: [WallPreset; 4] = [
        WallPreset::Fence,
        WallPreset::Wall,
        WallPreset::Stands,
        WallPreset::TreeWall,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WallPreset::Fence => "Fence",
            WallPreset::Wall => "Wall",
            WallPreset::Stands => "Stands",
            WallPreset::TreeWall => "Tree wall",
        }
    }
}

impl Wall {
    /// The wall with the make `preset` gives; the picture, the top picture, the solidity and the
    /// snapping are kept. A tree wall has its layers from `trees` (textures of the Trees list): the
    /// first is the wall's picture, the others the layers above it; refused when there are none.
    pub fn with_preset(self, preset: WallPreset, trees: &[u16]) -> Result<Self, EditError> {
        let thin = Self {
            height: 1500,
            thickness: 0,
            stands: super::thick_wall::Stands::Centred,
            more: [WallBand::default(); MORE_BANDS],
            pattern: super::wall_pattern::Pattern::default(),
            ..self
        };
        Ok(match preset {
            WallPreset::Fence => thin,
            WallPreset::Wall => Self {
                height: 2000,
                thickness: 400,
                ..thin
            },
            WallPreset::Stands => Self {
                height: 3000,
                thickness: 4000,
                stands: super::thick_wall::Stands::Right,
                ..thin
            },
            WallPreset::TreeWall => {
                let Some((&first, rest)) = trees.split_first() else {
                    return Err(EditError::new(
                        "no texture of the Trees list is in this stage's table: add one from the browser's Trees list first",
                    ));
                };
                let mut more = [WallBand::default(); MORE_BANDS];
                for (slot, &texture) in more.iter_mut().zip(rest) {
                    *slot = WallBand {
                        height: TREE_LAYER,
                        texture,
                    };
                }
                Self {
                    texture: first,
                    height: TREE_LAYER,
                    more,
                    ..thin
                }
            }
        })
    }
}

/// What a pole line makes: an object every `spacing`, beside the line by `offset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Poles {
    /// The object kind (which model).
    #[serde(rename = "object")]
    pub kind: u32,
    pub spacing: i32,
    /// How far to the left of the way the line goes (negative: to the right), in millimetres.
    pub offset: i32,
    /// The turn added to the way the line goes, in degrees.
    pub turn: i32,
    /// The object faces across the line (a quarter turn more) rather than along it.
    pub across: bool,
}

impl Default for Poles {
    fn default() -> Self {
        Self {
            kind: 0,
            spacing: 30_000,
            offset: 0,
            turn: 0,
            across: false,
        }
    }
}

/// What a line is (the file writes it as `road_file::SpecText`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spec {
    Wall(Wall),
    Poles(Poles),
    /// The road of a stage made by the editor (`road_line`): the line is the road's centre.
    Road(Road),
    /// A stream: a channel cut into the ground along the line and laid with water (`stream`).
    Stream(Stream),
}

impl Spec {
    /// The fewest points a line of this kind is built from.
    pub fn least_points(&self) -> usize {
        match self {
            Spec::Wall(_) | Spec::Poles(_) | Spec::Road(_) | Spec::Stream(_) => LEAST_POINTS,
        }
    }

    /// The spacing of posts or poles, for the lines that have one.
    pub fn spacing(&self) -> Option<i32> {
        match self {
            Spec::Wall(f) => Some(f.spacing),
            Spec::Poles(p) => Some(p.spacing),
            Spec::Road(_) | Spec::Stream(_) => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Spec::Wall(_) => "Wall",
            Spec::Poles(_) => "Poles",
            Spec::Road(r) if r.main => "Road",
            Spec::Road(_) => "Secondary road",
            Spec::Stream(_) => "Stream",
        }
    }
}

/// A face (or object) a line made, with the check number it had as made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owned {
    pub face: u32,
    pub hash: u32,
    /// The face was edited by hand when the line was last built: it was kept, and is flagged.
    pub kept: bool,
    /// The face of the course (one of the line's `replaced`) this face is a piece of, for a piece
    /// of ground the line cut. `None` for what the line built itself, and for every face of a line
    /// read from a file written before pieces were named.
    pub of: Option<u32>,
}

/// What a road line's stage was last made from: the points and the settings. Kept so that the
/// ground sculpted since can be told from the heights the road itself gave it. The file writes it as
/// a line's (`road_file::RoadMadeText`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadMade {
    pub points: Vec<LinePoint>,
    pub road: Road,
}

/// A line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: u32,
    pub points: Vec<LinePoint>,
    pub spec: Spec,
    /// What it made, by face number, in order.
    pub owned: Vec<Owned>,
    /// What the points and settings were when it last made them (`fingerprint`).
    pub made_for: Option<u32>,
    /// The faces of the course it took away (cut into pieces), by number, ascending.
    pub replaced: Vec<u32>,
    /// For a road line: what its stage was last made from.
    pub built_from: Option<RoadMade>,
    /// For a wall or a pole line: the road line it is tied to. Its points are what the tie works
    /// out from the road (`lines_tie`).
    pub tie: Option<Tie>,
}

/// The check number of a line's points, settings and tie as the lines file writes them
/// (`Line::fingerprint`; `road_file` also takes it of a line in an older shape).
pub(super) fn fingerprint_of(
    points: &[LinePoint],
    spec: &super::road_file::SpecText,
    tie: &Option<Tie>,
) -> u32 {
    #[derive(Serialize)]
    struct MadeFrom<'a> {
        points: &'a [LinePoint],
        spec: &'a super::road_file::SpecText,
        tie: &'a Option<Tie>,
    }
    let text = toml::to_string(&MadeFrom { points, spec, tie })
        // Plain numbers and words always serialize; were it to fail, the text of the failure is
        // what is hashed, which no line made earlier matches, so the line reads as not built.
        .unwrap_or_else(|e| e.to_string());
    let mut h = Fnv::new();
    for byte in text.bytes() {
        h.byte(byte);
    }
    h.0
}

/// The check number of a stream of numbers (FNV-1a).
struct Fnv(u32);

impl Fnv {
    fn new() -> Self {
        Fnv(0x811C_9DC5)
    }

    fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }

    fn int(&mut self, v: i64) {
        for b in v.to_le_bytes() {
            self.byte(b);
        }
    }
}

impl Line {
    /// About the bytes the line holds: its record and the items of its lists by their size (what
    /// those items hold in turn, a point's text or lists, is not counted).
    pub fn bytes(&self) -> usize {
        let points = |p: &[LinePoint]| std::mem::size_of_val(p);
        std::mem::size_of::<Line>()
            + points(&self.points)
            + std::mem::size_of_val(self.owned.as_slice())
            + std::mem::size_of_val(self.replaced.as_slice())
            + self.built_from.as_ref().map_or(0, |b| points(&b.points))
    }

    /// The section a road line's point `k` lies in: the last section that starts at that point or
    /// before it, the road's first section at the least (none: not a road line).
    pub fn section_at(&self, k: usize) -> Option<RoadSection> {
        let Spec::Road(road) = self.spec else {
            return None;
        };
        let later = self
            .points
            .iter()
            .take(k.saturating_add(1))
            .skip(1)
            .rev()
            .find_map(|p| p.section);
        Some(later.unwrap_or(road.first))
    }

    /// The section that starts at point `k` of a road line: the road's first section at its first
    /// point, a point's own after it (none: no section starts there, or not a road line).
    pub fn section_from(&self, k: usize) -> Option<RoadSection> {
        match self.spec {
            Spec::Road(road) if k == 0 => Some(road.first),
            Spec::Road(_) => self.points.get(k).and_then(|p| p.section),
            _ => None,
        }
    }

    /// `section_from`, to change it.
    pub fn section_from_mut(&mut self, k: usize) -> Option<&mut RoadSection> {
        match &mut self.spec {
            Spec::Road(road) if k == 0 => Some(&mut road.first),
            Spec::Road(_) => self.points.get_mut(k).and_then(|p| p.section.as_mut()),
            _ => None,
        }
    }

    /// A road line's first point holds no section of its own: one that a change left there (the
    /// points turned round, the first taken away, a line joined in front) is the road's first
    /// section from now on, as a section at the first point always was what the road started with.
    pub fn settle_first_section(&mut self) {
        if let Spec::Road(road) = &mut self.spec
            && let Some(section) = self.points.first_mut().and_then(|p| p.section.take())
        {
            road.first = section;
        }
    }

    pub fn new(id: u32, spec: Spec) -> Self {
        Self {
            id,
            points: Vec::new(),
            spec,
            owned: Vec::new(),
            made_for: None,
            replaced: Vec::new(),
            built_from: None,
            tie: None,
        }
    }

    /// What the line is called.
    pub fn label(&self) -> String {
        format!("{} line {}", self.spec.name(), self.id)
    }

    /// A number for the points and settings, to tell whether what the line made is of them: the
    /// check number of everything the line is made from (its points with all they set, its kind's
    /// settings and its tie), as the lines file writes it, so that a setting added later is in it
    /// without a line here.
    pub fn fingerprint(&self) -> u32 {
        let (spec, points) = super::road_file::spec_text(&self.spec, &self.points);
        fingerprint_of(&points, &spec, &self.tie)
    }

    /// Whether what the line made is of its present points and settings.
    pub fn is_built(&self) -> bool {
        self.made_for == Some(self.fingerprint())
    }

    /// Why the start and finish marks of road line `self` (with the settings `road`) cannot be: on a
    /// secondary road, twice, or on a split.
    fn route_end_problem(&self, road: Road) -> Option<String> {
        for end in [RouteEnd::Start, RouteEnd::Finish] {
            let marked: Vec<usize> = (0..self.points.len())
                .filter(|&k| self.points[k].route_end == Some(end))
                .collect();
            match marked[..] {
                [] => {}
                [n, ..] if !road.main => {
                    return Some(format!(
                        "{}, point {}: a {} mark is on a secondary road, and only the main road has a route (take the mark off, or make this the main road)",
                        self.label(),
                        n + 1,
                        end.name()
                    ));
                }
                [n] if self.points[n].split => {
                    return Some(format!(
                        "{}, point {}: the point is both a split and the {} (take one off)",
                        self.label(),
                        n + 1,
                        end.name()
                    ));
                }
                [_] => {}
                [a, b, ..] => {
                    return Some(format!(
                        "{}: points {} and {} are both marked as the {}, a road has one (take one mark off)",
                        self.label(),
                        a + 1,
                        b + 1,
                        end.name()
                    ));
                }
            }
        }
        None
    }

    /// Whether the line is still being laid: it has fewer points than its kind is built from. It
    /// cannot be built yet, but that is the state of every line just begun, not a fault.
    pub fn begun(&self) -> bool {
        self.points.len() < self.spec.least_points()
    }

    /// Why the line cannot be built, if it cannot.
    pub fn problem(&self) -> Option<String> {
        if self.begun() {
            return Some(format!(
                "{} has {} point(s), it needs {}",
                self.label(),
                self.points.len(),
                self.spec.least_points()
            ));
        }
        if self.points.len() > MOST_POINTS {
            return Some(format!(
                "{} has more than {MOST_POINTS} points",
                self.label()
            ));
        }
        if let Some(p) = self.points.iter().find(|p| out_of_reach(p)) {
            return Some(format!(
                "{}: the point at {} mm, {} mm is outside the stage's world box ({MOST_DISTANCE} mm from the origin at the most, on either axis)",
                self.label(),
                p.x,
                p.z
            ));
        }
        if let Some(spacing) = self.spec.spacing()
            && !(LEAST_SPACING..=MOST_SPACING).contains(&spacing)
        {
            return Some(format!(
                "{}: the spacing is {spacing} mm, it must be {LEAST_SPACING} to {MOST_SPACING}",
                self.label()
            ));
        }
        if let Some(tie) = self.tie {
            if matches!(self.spec, Spec::Road(_) | Spec::Stream(_)) {
                return Some(format!(
                    "{}: a {} line cannot be tied to a road",
                    self.label(),
                    if matches!(self.spec, Spec::Road(_)) {
                        "road"
                    } else {
                        "stream"
                    }
                ));
            }
            if let Some(why) = tie.problem(&self.label()) {
                return Some(why);
            }
        }
        if let Some(why) = wall_attach::misplaced(self) {
            return Some(why);
        }
        match self.spec {
            Spec::Wall(f) => {
                if f.texture == 0 {
                    return Some(format!(
                        "{}: it has no picture (take the layers from a picked wall, or pick a texture for it)",
                        self.label()
                    ));
                }
                if f.snap && !(LEAST_REACH..=MOST_REACH).contains(&f.reach) {
                    return Some(format!(
                        "{}: the snap reach is {} mm, it must be {LEAST_REACH} to {MOST_REACH}",
                        self.label(),
                        f.reach
                    ));
                }
                if !(1..=MOST_HEIGHT).contains(&f.height) {
                    return Some(format!(
                        "{}: the height is {} mm, it must be 1 to {MOST_HEIGHT}",
                        self.label(),
                        f.height
                    ));
                }
            }
            Spec::Poles(p) => {
                if p.kind == 0 {
                    return Some(format!("{}: choose the object first", self.label()));
                }
                if p.offset.unsigned_abs() > MOST_OFFSET.unsigned_abs() {
                    return Some(format!(
                        "{}: the offset is over {MOST_OFFSET} mm",
                        self.label()
                    ));
                }
            }
            Spec::Stream(t) => {
                if let Some(why) = t.problem(&self.label()) {
                    return Some(why);
                }
                if let Some(n) = self.points.iter().position(|p| p.height.is_some()) {
                    return Some(format!(
                        "{}: point {} has a height, but a stream's water follows the ground (clear the height)",
                        self.label(),
                        n + 1
                    ));
                }
                if self.points.iter().any(|p| p.gap) {
                    return Some(format!("{} has a gap, a stream is one piece", self.label()));
                }
            }
            Spec::Road(r) => {
                if let Some(km) = road_line::chords_too_long(&self.points) {
                    return Some(format!(
                        "{} is at least {km:.1} km long between its points: it needs more cuts across it than a road has (it can be about {:.0} km)",
                        self.label(),
                        road_line::MOST_ROAD_KM
                    ));
                }
                if let Some(why) = r.problem(&self.label()) {
                    return Some(why);
                }
                if let Some(why) = r
                    .first
                    .problem(&format!("{}, the section at point 1", self.label()))
                {
                    return Some(why);
                }
                // The timed places are the main road's: a split mark on a secondary road would
                // never be used.
                if !r.main
                    && let Some(n) = self.points.iter().position(|p| p.split)
                {
                    return Some(format!(
                        "{}, point {}: a split mark is on a secondary road, and only the main road has splits (take the mark off, or make this the main road)",
                        self.label(),
                        n + 1
                    ));
                }
                if let Some(why) = self.route_end_problem(r) {
                    return Some(why);
                }
                for (n, p) in self.points.iter().enumerate() {
                    if let Some(why) = p.section.and_then(|s| {
                        s.problem(&format!("{}, the section at point {}", self.label(), n + 1))
                    }) {
                        return Some(why);
                    }
                    if let Some(why) = p.ford.and_then(|f| {
                        f.problem(&format!("{}, the ford at point {}", self.label(), n + 1))
                    }) {
                        return Some(why);
                    }
                }
                for (n, p) in self.points.iter().enumerate() {
                    if let Some(mm) = p.radius {
                        let metres = f64::from(mm) / MM;
                        if !(1.0e-3..=road_line::MOST_RADIUS).contains(&metres) {
                            return Some(format!(
                                "{}, point {}: the bend's radius is {metres:.1} m, it must be more than 0 and at most {:.0} m",
                                self.label(),
                                n + 1,
                                road_line::MOST_RADIUS
                            ));
                        }
                    }
                }
                for (n, p) in self.points.iter().enumerate() {
                    if let Some(why) = p.land.and_then(|land| land.problem()) {
                        return Some(format!("{}, point {}: {why}", self.label(), n + 1));
                    }
                    for (what, reach) in [("before", p.reach_before), ("after", p.reach_after)] {
                        if let Some(mm) = reach
                            && !road_height::REACHES.contains(&mm)
                        {
                            return Some(format!(
                                "{}, point {}: the bump's reach {what} it is {:.1} m, it must be {:.0} to {:.0} m",
                                self.label(),
                                n + 1,
                                f64::from(mm) / MM,
                                f64::from(*road_height::REACHES.start()) / MM,
                                f64::from(*road_height::REACHES.end()) / MM
                            ));
                        }
                    }
                    if let Some(mm) = p.junction_blend
                        && !road_line::BLEND_LENGTHS.contains(&mm)
                    {
                        return Some(format!(
                            "{}, point {}: the junction blend is {mm} mm, it must be {} to {}",
                            self.label(),
                            n + 1,
                            road_line::BLEND_LENGTHS.start(),
                            road_line::BLEND_LENGTHS.end()
                        ));
                    }
                    let Some(mm) = p.corner else { continue };
                    let metres = f64::from(mm) / MM;
                    if !(0.0..=road_line::MOST_RADIUS).contains(&metres) {
                        return Some(format!(
                            "{}, point {}: the junction corner's kerb radius is {metres:.1} m, it must be 0 to {:.0} m",
                            self.label(),
                            n + 1,
                            road_line::MOST_RADIUS
                        ));
                    }
                    if p.radius.is_some() {
                        return Some(format!(
                            "{}, point {}: a point is a junction corner or a bend with a radius, not both",
                            self.label(),
                            n + 1
                        ));
                    }
                }
                if let Some(short) = bend_faults(&self.points).first() {
                    return Some(format!(
                        "{}, point {}: a bend of radius {:.1} m needs {:.1} m of straight each side of the point, and the point has {:.1} m: move the points either side away or make the radius smaller",
                        self.label(),
                        short.n + 1,
                        short.radius,
                        short.need,
                        short.have
                    ));
                }
                if let Some((n, h)) = self.points.iter().enumerate().find_map(|(n, p)| {
                    p.height
                        .filter(|h| !road_line::HEIGHTS.contains(h))
                        .map(|h| (n, h))
                }) {
                    return Some(format!(
                        "{}: point {} is {h} mm high, a road's heights are {} to {} mm",
                        self.label(),
                        n + 1,
                        road_line::HEIGHTS.start(),
                        road_line::HEIGHTS.end()
                    ));
                }
            }
        }
        None
    }

    /// The line with the faces `deleted` (sorted, numbers before the deletion) gone: the faces it
    /// owned among them are not its any more, the others are numbered anew.
    pub fn after_deleting(&self, deleted: &[u32]) -> Line {
        let mut line = self.clone();
        line.owned = self
            .owned
            .iter()
            .filter(|o| deleted.binary_search(&o.face).is_err())
            .map(|o| Owned {
                face: o.face - deleted.partition_point(|&d| d < o.face) as u32,
                ..*o
            })
            .collect();
        line
    }

    /// The length of the smoothed line, in metres.
    pub fn path_length(&self) -> f64 {
        curve(&self.points)
            .windows(2)
            .map(|p| distance(p[0], p[1]))
            .sum()
    }

    /// The smoothed path of the line, a sample every `step` metres (and the last point).
    pub fn path(&self, step: f64) -> Vec<[f64; 2]> {
        let poly = curve(&self.points);
        // A corner point is a place of the path itself (a post, a bend of the wall), not cut off.
        let n = self.points.len();
        let corners: Vec<[f64; 2]> = self
            .points
            .iter()
            .enumerate()
            .filter(|(k, p)| !p.smooth && *k > 0 && *k + 1 < n)
            .map(|(_, p)| p.metres())
            .collect();
        let keep: Vec<bool> = poly.iter().map(|v| corners.contains(v)).collect();
        resample_keeping(&poly, step, &keep)
    }
}

/// The check number of a face's record, its corners taken by the place of their points (so that
/// numbering the points anew does not change it), and for an object its ground face left out.
pub fn face_hash(face: &FaceBytes, point_at: &dyn Fn(u32) -> Option<Point>) -> u32 {
    let mut h = Fnv::new();
    let marker = !is_drawn(face);
    let corners = if marker { 1 } else { 4 };
    for (at, byte) in face.iter().enumerate() {
        let in_corner = (4..4 + 4 * corners).contains(&at);
        let in_ground = marker && (0x3C..0x40).contains(&at);
        if in_corner || in_ground {
            continue;
        }
        h.byte(*byte);
    }
    for k in 0..corners {
        let n = dword(face, 4 + 4 * k);
        match point_at(n) {
            Some(p) => p.iter().for_each(|&v| h.int(i64::from(v))),
            None => h.int(i64::from(n) + (1 << 40)),
        }
    }
    h.0
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
}

fn mix(a: [f64; 2], b: [f64; 2], wa: f64, wb: f64) -> [f64; 2] {
    [a[0] * wa + b[0] * wb, a[1] * wa + b[1] * wb]
}

/// A point of the centripetal Catmull-Rom curve between `p1` and `p2` (Barry and Goldman's
/// pyramid), `s` in 0..=1 along it.
fn catmull(p: [[f64; 2]; 4], s: f64) -> [f64; 2] {
    let knot = |a: [f64; 2], b: [f64; 2]| distance(a, b).sqrt();
    let t1 = knot(p[0], p[1]);
    let t2 = t1 + knot(p[1], p[2]);
    let t3 = t2 + knot(p[2], p[3]);
    let t0 = 0.0;
    let t = t1 + (t2 - t1) * s;
    let a1 = mix(p[0], p[1], (t1 - t) / (t1 - t0), (t - t0) / (t1 - t0));
    let a2 = mix(p[1], p[2], (t2 - t) / (t2 - t1), (t - t1) / (t2 - t1));
    let a3 = mix(p[2], p[3], (t3 - t) / (t3 - t2), (t - t2) / (t3 - t2));
    let b1 = mix(a1, a2, (t2 - t) / (t2 - t0), (t - t0) / (t2 - t0));
    let b2 = mix(a2, a3, (t3 - t) / (t3 - t1), (t - t1) / (t3 - t1));
    mix(b1, b2, (t2 - t) / (t2 - t1), (t - t1) / (t2 - t1))
}

/// A coordinate of a line's point, in millimetres, kept inside the stage's world box (what the
/// editor's panel does with a place a click or a drag gives).
pub fn in_world_box(mm: i32) -> i32 {
    mm.clamp(-MOST_DISTANCE, MOST_DISTANCE)
}

/// Whether a point lies further from the origin than `MOST_DISTANCE`.
fn out_of_reach(p: &LinePoint) -> bool {
    p.x.unsigned_abs() > MOST_DISTANCE.unsigned_abs()
        || p.z.unsigned_abs() > MOST_DISTANCE.unsigned_abs()
}

/// The points of a line as a fine polyline: straight between corners, curved through smooth points.
/// Points on top of each other count once.
pub fn curve(points: &[LinePoint]) -> Vec<[f64; 2]> {
    curve_tagged(points).0
}

/// The curve and, for each of its vertices, the control segment it lies on (the number of the
/// segment's first point).
pub fn curve_tagged(points: &[LinePoint]) -> (Vec<[f64; 2]>, Vec<usize>) {
    let places = places_of(points);
    if places.len() < 2 {
        let tags = vec![0; places.len()];
        return (places.into_iter().map(|p| p.at).collect(), tags);
    }
    let places = with_fillets(&places);
    let mut out = vec![places[0].at];
    let mut tags = vec![places[0].n];
    for i in 0..places.len() - 1 {
        let (p1, s1, n1) = (places[i].at, places[i].smooth, places[i].n);
        let (p2, s2) = (places[i + 1].at, places[i + 1].smooth);
        let p0 = if i > 0 && s1 {
            places[i - 1].at
        } else {
            mix(p1, p2, 2.0, -1.0)
        };
        let p3 = if i + 2 < places.len() && s2 {
            places[i + 2].at
        } else {
            mix(p2, p1, 2.0, -1.0)
        };
        let chord = distance(p1, p2);
        let steps = ((chord / CURVE_STEP).ceil() as usize).clamp(1, MOST_SEGMENT_STEPS);
        for k in 1..steps {
            out.push(catmull([p0, p1, p2, p3], k as f64 / steps as f64));
            tags.push(n1);
        }
        out.push(p2);
        tags.push(n1);
    }
    (out, tags)
}

/// A place of the line for `curve_tagged`: where, whether the line curves through it, the point's
/// number, and the radius of its bend (metres).
#[derive(Clone, Copy, Debug)]
struct Place {
    at: [f64; 2],
    smooth: bool,
    n: usize,
    radius: Option<f64>,
}

/// The places of the points, those on top of each other once.
fn places_of(points: &[LinePoint]) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::new();
    for (n, p) in points.iter().enumerate() {
        if places.last().is_some_and(|l| l.at == p.metres()) {
            continue;
        }
        places.push(Place {
            at: p.metres(),
            smooth: p.smooth && p.corner.is_none(),
            n,
            radius: p.radius.map(|r| f64::from(r) / MM),
        });
    }
    places
}

/// The arc that rounds a bend of the line: where it leaves the first leg and where it joins the
/// second, its centre, and the turn it makes (radians, positive to the left).
#[derive(Clone, Copy, Debug)]
struct Fillet {
    from: [f64; 2],
    to: [f64; 2],
    centre: [f64; 2],
    radius: f64,
    sweep: f64,
}

/// The least turn, in radians, that is a bend at all (less is a straight line).
const LEAST_TURN: f64 = 1.0e-4;

/// A bend whose legs are shorter than its arc needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooShort {
    /// The point's number.
    pub n: usize,
    pub radius: f64,
    /// The metres of leg the arc needs each side of the point, and the metres there are.
    pub need: f64,
    pub have: f64,
}

/// The fillet of each place (none where there is no radius, at an end, or the turn is none), or
/// what stops it.
fn fillet_plan(places: &[Place]) -> Vec<Result<Option<Fillet>, TooShort>> {
    let mut out: Vec<Result<Option<Fillet>, TooShort>> = vec![Ok(None); places.len()];
    let mut used_before = 0.0;
    for i in 1..places.len().saturating_sub(1) {
        let Some(radius) = places[i].radius.filter(|&r| r > 0.0) else {
            used_before = 0.0;
            continue;
        };
        let (a, p, b) = (places[i - 1].at, places[i].at, places[i + 1].at);
        let (leg1, leg2) = (distance(a, p), distance(p, b));
        let (u1, u2) = (
            [(p[0] - a[0]) / leg1, (p[1] - a[1]) / leg1],
            [(b[0] - p[0]) / leg2, (b[1] - p[1]) / leg2],
        );
        let cross = u1[0] * u2[1] - u1[1] * u2[0];
        let turn = portable::atan2(cross.abs(), u1[0] * u2[0] + u1[1] * u2[1]);
        if turn < LEAST_TURN {
            used_before = 0.0;
            continue;
        }
        let reach = radius * portable::tan(turn / 2.0);
        let have = (leg1 - used_before).min(leg2);
        if reach > have {
            out[i] = Err(TooShort {
                n: places[i].n,
                radius,
                need: reach,
                have: have.max(0.0),
            });
            used_before = 0.0;
            continue;
        }
        let side = cross.signum();
        let from = [p[0] - u1[0] * reach, p[1] - u1[1] * reach];
        let to = [p[0] + u2[0] * reach, p[1] + u2[1] * reach];
        let centre = [
            from[0] - side * u1[1] * radius,
            from[1] + side * u1[0] * radius,
        ];
        out[i] = Ok(Some(Fillet {
            from,
            to,
            centre,
            radius,
            sweep: side * turn,
        }));
        used_before = reach;
    }
    out
}

/// The places with each bend that has a radius replaced by the arc that rounds it: its two ends and
/// the vertices between, none of them smooth (the legs stay straight up to the arc).
fn with_fillets(places: &[Place]) -> Vec<Place> {
    let plan = fillet_plan(places);
    let mut out = Vec::with_capacity(places.len());
    for (place, fillet) in places.iter().zip(&plan) {
        let Ok(Some(f)) = fillet else {
            out.push(*place);
            continue;
        };
        let first = portable::atan2(f.from[1] - f.centre[1], f.from[0] - f.centre[0]);
        let steps =
            ((f.radius * f.sweep.abs() / CURVE_STEP).ceil() as usize).clamp(2, MOST_SEGMENT_STEPS);
        for k in 0..=steps {
            let at = if k == 0 {
                f.from
            } else if k == steps {
                f.to
            } else {
                let angle = first + f.sweep * k as f64 / steps as f64;
                [
                    f.centre[0] + f.radius * portable::cos(angle),
                    f.centre[1] + f.radius * portable::sin(angle),
                ]
            };
            out.push(Place {
                at,
                smooth: false,
                n: place.n,
                radius: None,
            });
        }
    }
    out
}

/// A bend of a line that has a radius, as the curve makes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// The number of the point the bend is at, and where that point is (the corner the arc rounds).
    pub n: usize,
    pub at: [f64; 2],
    /// Where the arc leaves the first leg and joins the second, in metres.
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub centre: [f64; 2],
    pub radius: f64,
    /// The turn, in radians, positive to the left.
    pub sweep: f64,
}

impl Bend {
    /// The middle of the arc.
    pub fn middle(&self) -> [f64; 2] {
        let first = portable::atan2(self.from[1] - self.centre[1], self.from[0] - self.centre[0]);
        let angle = first + self.sweep / 2.0;
        [
            self.centre[0] + self.radius * portable::cos(angle),
            self.centre[1] + self.radius * portable::sin(angle),
        ]
    }
}

/// The bends that have a radius, in order along the line.
pub fn bends(points: &[LinePoint]) -> Vec<Bend> {
    let places = places_of(points);
    fillet_plan(&places)
        .into_iter()
        .zip(&places)
        .filter_map(|(f, place)| {
            let f = f.ok().flatten()?;
            Some(Bend {
                n: place.n,
                at: place.at,
                from: f.from,
                to: f.to,
                centre: f.centre,
                radius: f.radius,
                sweep: f.sweep,
            })
        })
        .collect()
}

/// The bends of a line whose radius its legs have no room for.
pub fn bend_faults(points: &[LinePoint]) -> Vec<TooShort> {
    fillet_plan(&places_of(points))
        .into_iter()
        .filter_map(Result::err)
        .collect()
}

/// The control segment of the line nearest to a place (metres), and how far from the curve it is:
/// where a point inserted at the place goes (after the segment's first point).
pub fn nearest_segment(points: &[LinePoint], at: [f64; 2]) -> Option<(usize, f64)> {
    let (poly, tags) = curve_tagged(points);
    let mut best: Option<(usize, f64)> = None;
    for (k, pair) in poly.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let length2 = d[0] * d[0] + d[1] * d[1];
        let t = if length2 == 0.0 {
            0.0
        } else {
            (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0)
        };
        let near = distance(at, [a[0] + d[0] * t, a[1] + d[1] * t]);
        if best.is_none_or(|b| near < b.1) {
            best = Some((tags[k], near));
        }
    }
    best
}

/// The polyline sampled every `step` metres of its length, from its first point, with its last point
/// as the end (a short last piece is merged into the one before).
pub fn resample(poly: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    resample_keeping(poly, step, &vec![false; poly.len()])
}

/// As `resample`, with the vertices `keep` is true of (not the first or the last) among the
/// samples, the spacing begun again from each.
pub fn resample_keeping(poly: &[[f64; 2]], step: f64, keep: &[bool]) -> Vec<[f64; 2]> {
    let Some(&first) = poly.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let mut kept = vec![false];
    let mut since = 0.0;
    for (j, pair) in poly.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let length = distance(a, b);
        let mut at = 0.0;
        while length - at >= step - since && length > 0.0 {
            at += step - since;
            since = 0.0;
            let t = at / length;
            out.push(mix(a, b, 1.0 - t, t));
            kept.push(false);
        }
        since += length - at;
        if keep.get(j + 1) == Some(&true) && j + 2 < poly.len() {
            // A sample just before the corner gives way to it.
            if since < step * 0.25 && out.len() > 1 && !kept[kept.len() - 1] {
                out.pop();
                kept.pop();
            }
            if out.last() != Some(&b) {
                out.push(b);
                kept.push(true);
            }
            since = 0.0;
        }
    }
    let last = poly[poly.len() - 1];
    if out.last() != Some(&last) {
        if since < step * 0.3 && out.len() > 1 && !kept[kept.len() - 1] {
            out.pop();
        }
        out.push(last);
    }
    out
}

/// The direction of travel at each sample (unit vectors).
fn tangents(path: &[[f64; 2]]) -> Vec<[f64; 2]> {
    (0..path.len())
        .map(|i| {
            let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let n = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if n == 0.0 {
                [1.0, 0.0]
            } else {
                [d[0] / n, d[1] / n]
            }
        })
        .collect()
}

struct Tri {
    face: u32,
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
}

/// The ground of a stage: its faces that face up, found by place.
pub struct Ground {
    tris: Vec<Tri>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    /// The height, in metres, a line is taken to stand at where there is no ground under it.
    floor: f64,
}

fn cell_of(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

impl Ground {
    /// The ground with `floor` metres as the height of a place that has no ground.
    pub fn with_floor(mut self, floor: f64) -> Self {
        self.floor = floor;
        self
    }

    /// The height of a place that has no ground, in metres.
    pub fn floor(&self) -> f64 {
        self.floor
    }

    /// The ground of `image`, of the drawn faces `wanted` is true of.
    pub fn new(image: &CourseImage, wanted: impl Fn(u32) -> bool) -> Self {
        let mut ground = Ground {
            tris: Vec::new(),
            grid: HashMap::new(),
            floor: 0.0,
        };
        let unit = f64::from(UNIT);
        for (n, face) in image.faces.iter().enumerate() {
            if !is_drawn(face) || !wanted(n as u32) {
                continue;
            }
            let c: Vec<[f64; 3]> = image
                .corners(face)
                .into_iter()
                .map(|p| p.map(|v| f64::from(v) / unit))
                .collect();
            let mut triangles = Vec::new();
            if c.len() >= 3 {
                triangles.push([c[0], c[1], c[2]]);
            }
            if c.len() == 4 {
                triangles.push([c[3], c[2], c[1]]);
            }
            for [a, b, cc] in triangles {
                let (u, w) = (
                    [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                    [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]],
                );
                let normal = [
                    u[1] * w[2] - u[2] * w[1],
                    u[2] * w[0] - u[0] * w[2],
                    u[0] * w[1] - u[1] * w[0],
                ];
                let length =
                    (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                if length == 0.0 || normal[1].abs() / length < GROUND_SHARE {
                    continue;
                }
                let at = ground.tris.len() as u32;
                let xs = [a[0], b[0], cc[0]];
                let zs = [a[2], b[2], cc[2]];
                let (x0, x1) = (
                    cell_of(xs.iter().copied().fold(f64::MAX, f64::min)),
                    cell_of(xs.iter().copied().fold(f64::MIN, f64::max)),
                );
                let (z0, z1) = (
                    cell_of(zs.iter().copied().fold(f64::MAX, f64::min)),
                    cell_of(zs.iter().copied().fold(f64::MIN, f64::max)),
                );
                // A triangle over a huge area (a sky face) is left out of the index.
                if (x1 - x0 + 1) * (z1 - z0 + 1) > 4096 {
                    continue;
                }
                ground.tris.push(Tri {
                    face: n as u32,
                    a,
                    b,
                    c: cc,
                });
                for x in x0..=x1 {
                    for z in z0..=z1 {
                        ground.grid.entry((x, z)).or_default().push(at);
                    }
                }
            }
        }
        ground
    }

    /// The faces of the ground in the cell of the place (metres) and the eight round it.
    pub fn near(&self, x: f64, z: f64) -> Vec<u32> {
        let (cx, cz) = (cell_of(x), cell_of(z));
        let mut faces = Vec::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &t in self.grid.get(&(cx + dx, cz + dz)).into_iter().flatten() {
                    faces.push(self.tris[t as usize].face);
                }
            }
        }
        faces
    }

    /// How far along the stretch from `a` to `b` (metres on the plan; 0 at `a`, 1 at `b`, in order)
    /// it crosses an edge of a ground triangle: the places the ground can bend under it.
    fn crossings(&self, a: [f64; 2], b: [f64; 2]) -> Vec<f64> {
        let length = distance(a, b);
        let steps = ((length / (CELL / 4.0)).ceil() as usize).max(1);
        let mut cells: Vec<(i32, i32)> = (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                (
                    cell_of(a[0] + (b[0] - a[0]) * t),
                    cell_of(a[1] + (b[1] - a[1]) * t),
                )
            })
            .collect();
        cells.dedup();
        let mut triangles: Vec<u32> = cells
            .iter()
            .filter_map(|c| self.grid.get(c))
            .flatten()
            .copied()
            .collect();
        triangles.sort_unstable();
        triangles.dedup();
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let mut found = Vec::new();
        for t in triangles {
            let t = &self.tris[t as usize];
            for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                let (ex, ez) = (q[0] - p[0], q[2] - p[2]);
                let cross = dx * ez - dz * ex;
                if cross.abs() < 1.0e-12 {
                    continue;
                }
                let (fx, fz) = (p[0] - a[0], p[2] - a[1]);
                let along = (fx * ez - fz * ex) / cross;
                let on_edge = (fx * dz - fz * dx) / cross;
                if (0.0..=1.0).contains(&on_edge) && along > 0.0 && along < 1.0 {
                    found.push(along);
                }
            }
        }
        found.sort_by(f64::total_cmp);
        found
    }

    /// The highest ground at the place (metres): its height and the face.
    pub fn at(&self, x: f64, z: f64) -> Option<(f64, u32)> {
        let mut best: Option<(f64, u32)> = None;
        for &t in self.grid.get(&(cell_of(x), cell_of(z)))? {
            let t = &self.tris[t as usize];
            let d = (t.b[2] - t.c[2]) * (t.a[0] - t.c[0]) + (t.c[0] - t.b[0]) * (t.a[2] - t.c[2]);
            if d == 0.0 {
                continue;
            }
            let l1 = ((t.b[2] - t.c[2]) * (x - t.c[0]) + (t.c[0] - t.b[0]) * (z - t.c[2])) / d;
            let l2 = ((t.c[2] - t.a[2]) * (x - t.c[0]) + (t.a[0] - t.c[0]) * (z - t.c[2])) / d;
            let l3 = 1.0 - l1 - l2;
            // A place rounded to a millimetre may lie a hair outside the triangle it is a corner of (a
            // corner on the ground's boundary), or a wall's foot along a ground edge a few of them:
            // within `EDGE` metres of an edge counts as inside (the distance to an edge is the
            // coordinate times the triangle's height over it).
            const EDGE: f64 = 0.003;
            let size = d.abs();
            let length =
                |p: [f64; 3], q: [f64; 3]| ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            let inside = |l: f64, p: [f64; 3], q: [f64; 3]| {
                let edge = length(p, q);
                edge == 0.0 || l * size / edge >= -EDGE
            };
            if !(inside(l1, t.b, t.c) && inside(l2, t.c, t.a) && inside(l3, t.a, t.b)) {
                continue;
            }
            let y = l1 * t.a[1] + l2 * t.b[1] + l3 * t.c[1];
            if best.is_none_or(|(by, bf)| y > by || (y == by && t.face < bf)) {
                best = Some((y, t.face));
            }
        }
        best
    }
}

/// How much lower, in metres, a corner of an upright face is than another for that one to be on
/// its top.
const TOP_ABOVE: f64 = 0.001;

/// The faces of `image` that are the tops of blocks (a thick wall's, a closed road's bar): faces
/// flat enough to be ground (`Ground`), not driven on, each of whose corners tops an upright face
/// (the upright has a corner lower). A line's foot stands on the land under a block, not on its
/// top: a wall that meets a block or crosses it goes on along the land (the game's own ground
/// that is not driven on is not on top of upright faces).
pub fn block_tops(image: &CourseImage) -> std::collections::HashSet<u32> {
    let unit = f64::from(UNIT);
    let share = |c: &[[f64; 3]]| -> Option<f64> {
        let (a, b, d) = (c.first()?, c.get(1)?, c.get(2)?);
        let (u, w) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [d[0] - a[0], d[1] - a[1], d[2] - a[2]],
        );
        let n = [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        (length > 0.0).then(|| n[1].abs() / length)
    };
    let mut tops: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut flat: Vec<u32> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_drawn(face) {
            continue;
        }
        let numbers = image.corner_numbers(face);
        let c: Vec<[f64; 3]> = numbers
            .iter()
            .map(|&p| image.points[p as usize].map(|v| f64::from(v) / unit))
            .collect();
        let Some(share) = share(&c) else {
            continue;
        };
        if share >= GROUND_SHARE {
            if Look::of(face).switches & NOT_DRIVEN_ON != 0 {
                flat.push(n as u32);
            }
            continue;
        }
        let lowest = c.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        for (&p, at) in numbers.iter().zip(&c) {
            if at[1] > lowest + TOP_ABOVE {
                tops.insert(p);
            }
        }
    }
    flat.into_iter()
        .filter(|&n| {
            image
                .corner_numbers(&image.faces[n as usize])
                .iter()
                .all(|p| tops.contains(p))
        })
        .collect()
}

/// What building a line makes: new points, then the faces over them (numbered from the course's
/// point count) and what is to be told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub points: Vec<Point>,
    pub faces: Vec<AddedFace>,
    pub notes: Vec<String>,
    /// What the line was built with that may look or drive wrong, each with its place.
    pub warnings: Vec<super::trouble::Warning>,
    /// The faces of the course that were cut: they are taken away, their pieces are in `faces`.
    pub replaces: Vec<u32>,
    /// The pieces among `faces`: (the piece's place in `faces`, the face of `replaces` it is a
    /// piece of), so that taking the line away later knows which ground a piece edited by hand
    /// stands for.
    pub cut_from: Vec<(u32, u32)>,
}

fn fixed(metres: f64) -> i32 {
    (metres * f64::from(UNIT)).round() as i32
}

fn point_height(line: &Line, ground: &Ground, p: &LinePoint) -> Result<f64, EditError> {
    match p.height {
        Some(h) => Ok(f64::from(h) / MM),
        None => ground
            .at(f64::from(p.x) / MM, f64::from(p.z) / MM)
            .map(|g| g.0)
            .ok_or_else(|| {
                EditError::new(format!(
                    "{}: no ground under its point at {:.2}, {:.2}",
                    line.label(),
                    f64::from(p.x) / MM,
                    f64::from(p.z) / MM
                ))
            }),
    }
}

/// How far, in metres, a foot may lie off the ground between two of its samples before another
/// sample is put where the ground bends.
const FOOT_TOLERANCE: f64 = 0.02;

/// The samples of `path` with more between them where the ground bends under a stretch, so that
/// a foot made straight from sample to sample stays on the ground (within `FOOT_TOLERANCE`) and not
/// across a dip or a ridge.
pub fn follow_ground(ground: &Ground, path: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(path.len());
    for (k, pair) in path.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        if k == 0 {
            out.push(a);
        }
        let place = |t: f64| mix(a, b, 1.0 - t, t);
        // The stretch's ends and the crossings of the ground's edges, with the ground's height there.
        let mut knots: Vec<(f64, f64)> = Vec::new();
        for t in std::iter::once(0.0)
            .chain(ground.crossings(a, b))
            .chain(std::iter::once(1.0))
        {
            let at = place(t);
            if let Some((height, _)) = ground.at(at[0], at[1]) {
                knots.push((t, height));
            }
        }
        // A stretch with no ground under it anywhere has nothing to follow: it is as it was (a
        // point of it off the ground is refused where its height is asked).
        if knots.is_empty() {
            out.push(b);
            continue;
        }
        // Those the straight foot misses by more than the tolerance are kept (the greatest miss first).
        let mut keep = vec![false; knots.len()];
        let mut spans = vec![(0, knots.len().saturating_sub(1))];
        while let Some((from, to)) = spans.pop() {
            let ((t0, h0), (t1, h1)) = (knots[from], knots[to]);
            let miss = |k: usize| {
                let (t, h) = knots[k];
                let along = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
                (h - (h0 + (h1 - h0) * along)).abs()
            };
            if let Some(worst) = (from + 1..to).max_by(|&i, &j| miss(i).total_cmp(&miss(j)))
                && miss(worst) > FOOT_TOLERANCE
            {
                keep[worst] = true;
                spans.push((from, worst));
                spans.push((worst, to));
            }
        }
        out.extend(
            knots
                .iter()
                .zip(&keep)
                .filter(|(_, kept)| **kept)
                .map(|(knot, _)| place(knot.0)),
        );
        out.push(b);
    }
    if out.is_empty() {
        out.extend_from_slice(path);
    }
    out
}

/// The height a line has at sample `i` of `path`: the ground's, unless the points around it fix a
/// height (between two fixed points it is the mix of them by the way along). An end attached to
/// another wall's end has its foot at that one's height, or on the ground: it fixes that height for
/// the mix where the line has fixed heights of its own, and only its own foot where it has none.
fn sample_heights(
    line: &Line,
    ground: &Ground,
    path: &[[f64; 2]],
) -> Result<Vec<(f64, u32)>, EditError> {
    // Where the line's own points are along the path, for the fixed heights between them.
    let own_heights = wall_attach::has_own_heights(&line.points);
    let attached_foot = |p: &LinePoint| -> Option<f64> {
        let at = p.metres();
        p.height
            .map(|h| f64::from(h) / MM)
            .or_else(|| ground.at(at[0], at[1]).map(|g| g.0))
    };
    let fixed_points: Vec<(f64, f64)> = {
        let mut along = vec![0.0];
        for pair in path.windows(2) {
            along.push(along[along.len() - 1] + distance(pair[0], pair[1]));
        }
        line.points
            .iter()
            .filter_map(|p| {
                let h = match p.attach_end {
                    Some(_) if own_heights => attached_foot(p)?,
                    Some(_) => return None,
                    None => f64::from(p.height?) / MM,
                };
                let at = path
                    .iter()
                    .enumerate()
                    .min_by(|a, b| {
                        distance(*a.1, p.metres()).total_cmp(&distance(*b.1, p.metres()))
                    })
                    .map(|(i, _)| along[i])?;
                Some((at, h))
            })
            .collect()
    };
    let mut along = 0.0;
    let mut out = Vec::with_capacity(path.len());
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            along += distance(path[i - 1], *p);
        }
        let under = ground.at(p[0], p[1]);
        let height = match fixed_points.as_slice() {
            [] => under.map(|g| g.0),
            list => {
                let before = list.iter().rev().find(|f| f.0 <= along);
                let after = list.iter().find(|f| f.0 >= along);
                match (before, after) {
                    (Some(b), Some(a)) if a.0 > b.0 => {
                        let t = (along - b.0) / (a.0 - b.0);
                        Some(b.1 * (1.0 - t) + a.1 * t)
                    }
                    (Some(f), _) | (_, Some(f)) => Some(f.1),
                    _ => under.map(|g| g.0),
                }
            }
        };
        let height = height.ok_or_else(|| {
            EditError::new(format!(
                "{}: no ground under the line at {:.2}, {:.2}",
                line.label(),
                p[0],
                p[1]
            ))
        })?;
        out.push((height, under.map_or(0, |g| g.1)));
    }
    // (Two posts at the least: the first is the line's first point, the last its last.)
    if let ([first, .., last], [a, .., b]) = (out.as_mut_slice(), line.points.as_slice()) {
        for (foot, p) in [(first, a), (last, b)] {
            if p.attach_end.is_some()
                && let Some(height) = attached_foot(p)
            {
                foot.0 = height;
            }
        }
    }
    Ok(out)
}

/// The fence line `line` with its points taken to the ground's corners and the ways along the
/// ground's edges between them (`graph` is the ground's, found with the faces the fence may cut).
/// A point the line leaves where it is (`LinePoint::stays`) stays there.
pub fn wall_follow(
    line: &Line,
    fence: &Wall,
    graph: &CornerGraph,
) -> super::lines_follow::Followed {
    let points: Vec<[f64; 2]> = line.points.iter().map(LinePoint::metres).collect();
    let free: Vec<bool> = line.points.iter().map(LinePoint::stays).collect();
    graph.follow_with_free(&points, &free, f64::from(fence.reach) / MM)
}

/// The posts of a followed line: the ground's corners it runs over, one post at each (none for a
/// spacing, and the foot is always on an edge between two of them). A stretch to or from a free
/// point is laid as a wall that does not snap: a post every `spacing` metres, and with `ground`
/// (the foot standing on it) one where the ground bends under it.
pub fn follow_posts(
    followed: &super::lines_follow::Followed,
    spacing: f64,
    ground: Option<&Ground>,
) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(followed.places.len());
    for (k, place) in followed.places.iter().enumerate() {
        let Some(before) = k.checked_sub(1).map(|j| followed.places[j].1) else {
            out.push(place.1);
            continue;
        };
        if followed.free.get(k).copied().unwrap_or(false) {
            let spaced = resample(&[before, place.1], spacing);
            let stretch = match ground {
                Some(ground) => follow_ground(ground, &spaced),
                None => spaced,
            };
            out.extend(stretch.into_iter().skip(1));
        } else {
            out.push(place.1);
        }
    }
    out
}

/// The stretches of a followed line to or from a free point, joined where they meet: each a path
/// laid as a wall that does not snap (cut through the faces it crosses).
pub fn free_runs(followed: &super::lines_follow::Followed) -> Vec<Vec<[f64; 2]>> {
    let mut runs: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut open = false;
    for (k, place) in followed.places.iter().enumerate().skip(1) {
        if followed.free.get(k).copied().unwrap_or(false) {
            if !open {
                runs.push(vec![followed.places[k - 1].1]);
                open = true;
            }
            if let Some(run) = runs.last_mut() {
                run.push(place.1);
            }
        } else {
            open = false;
        }
    }
    runs
}

/// How far, in metres, a bar's skirt reaches below the lowest ground under it.
const SINK_MARGIN: f64 = 0.2;
/// How far apart, in metres, the ground under a bar is looked at for its skirt.
const SINK_SAMPLE: f64 = 0.25;
/// How far in from a bar's ends, in metres, the ground is looked at: an end against another wall's
/// face would find that wall's top.
const SINK_INSET: f64 = 0.01;

/// Whether `fence` is a bar: a block with a board on it (`Wall::board`), as a Road Closed barrier.
pub fn is_bar(fence: &Wall) -> bool {
    fence.thickness > 0 && fence.board.is_some()
}

/// How far below a bar's feet its skirt goes: the bar stands from `ends[0]` (its foot at the height
/// `feet[0]`) straight to `ends[1]` (`feet[1]`), and the skirt reaches `SINK_MARGIN` below the
/// lowest the ground under it falls from that line, so no gap shows under the bar where the ground
/// falls away. Refused where there is no ground under the bar.
pub fn bar_sink(ends: [[f64; 2]; 2], feet: [f64; 2], ground: &Ground) -> Result<f64, EditError> {
    let length = distance(ends[0], ends[1]);
    let inset = SINK_INSET.min(length / 2.0);
    let count = ((length / SINK_SAMPLE).ceil() as usize).max(1);
    let mut deepest = 0.0f64;
    for k in 0..=count {
        let along = (length * k as f64 / count as f64).clamp(inset, length - inset);
        let t = if length > 0.0 { along / length } else { 0.0 };
        let at = [
            ends[0][0] + (ends[1][0] - ends[0][0]) * t,
            ends[0][1] + (ends[1][1] - ends[0][1]) * t,
        ];
        let Some((height, _)) = ground.at(at[0], at[1]) else {
            return Err(EditError::new(format!(
                "no ground under the bar at {:.2}, {:.2}",
                at[0], at[1]
            )));
        };
        let foot = feet[0] + (feet[1] - feet[0]) * t;
        deepest = deepest.max(foot - height);
    }
    Ok(deepest + SINK_MARGIN)
}

/// A bar (`is_bar`): one straight block from the line's first point to its last (the points between
/// are passed over), its foot a straight line between the heights there (the points' own, or the
/// ground's), the board on its top. Under it a skirt of its first picture goes down below the ground
/// (`bar_sink`), so the bar sinks into whatever is below it and its pictures keep their size. The
/// ground is cut along the bar's foot only when it is `solid` (the skirt never is).
fn build_bar(
    line: &Line,
    fence: &Wall,
    ground: &Ground,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
    named: &std::collections::HashSet<u32>,
) -> Result<Made, EditError> {
    if let Some(why) = line.problem() {
        return Err(EditError::new(why));
    }
    let (Some(first), Some(last)) = (line.points.first(), line.points.last()) else {
        return Err(EditError::new(format!("{} has no points", line.label())));
    };
    let ends = [first.metres(), last.metres()];
    let feet = [
        point_height(line, ground, first)?,
        point_height(line, ground, last)?,
    ];
    let sink = bar_sink(ends, feet, ground)
        .map_err(|e| EditError::new(format!("{}: {}", line.label(), e.0)))?;
    let straight = |feet: [f64; 2]| Line {
        points: ends
            .iter()
            .zip(feet)
            .map(|(at, foot)| LinePoint {
                height: Some((foot * MM).round() as i32),
                smooth: false,
                ..LinePoint::new((at[0] * MM).round() as i32, (at[1] * MM).round() as i32)
            })
            .collect(),
        tie: None,
        ..line.clone()
    };
    let bar = Wall {
        snap: false,
        ..*fence
    };
    let mut made = build_wall_body(&straight(feet), &bar, ground, image, cuttable, named)?;
    let skirt = Wall {
        height: (sink * MM).round() as i32,
        solid: false,
        snap: false,
        more: [WallBand::default(); MORE_BANDS],
        board: None,
        ..*fence
    };
    let under = build_wall_body(
        &straight([feet[0] - sink, feet[1] - sink]),
        &skirt,
        ground,
        image,
        &|_| false,
        named,
    )?;
    join(image.points.len() as u32, &mut made, under);
    Ok(made)
}

/// A run of a wall line: a bar (`build_bar`) or a fence (`build_wall_body`).
fn build_wall_run(
    line: &Line,
    fence: &Wall,
    ground: &Ground,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
    named: &std::collections::HashSet<u32>,
) -> Result<Made, EditError> {
    if is_bar(fence) {
        build_bar(line, fence, ground, image, cuttable, named)
    } else {
        build_wall_body(line, fence, ground, image, cuttable, named)
    }
}

/// A fence line `line` taken to the ground's corners (`wall_follow`) when it snaps; a line tied to a
/// road is worked out from the road's own edge and does not. Refused where it cannot follow.
fn followed_of(
    line: &Line,
    fence: &Wall,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
) -> Result<Option<super::lines_follow::Followed>, EditError> {
    let followed = (fence.snap && line.tie.is_none())
        .then(|| wall_follow(line, fence, &CornerGraph::new(image, cuttable)));
    if let Some(f) = &followed
        && !f.refused.is_empty()
    {
        let why: Vec<String> = f
            .refused
            .iter()
            .map(super::lines_follow::Refused::message)
            .collect();
        return Err(EditError::new(format!(
            "{}: {}",
            line.label(),
            why.join("; ")
        )));
    }
    Ok(followed)
}

/// The ways on the plan (metres) the faces of wall line `line` (`wall` its settings) are laid along
/// on `image` by `build_wall` (with the same `cuttable`): one for each run, from post to post, the
/// path snapped to the ground's corners where the line snaps, smoothed as the build smooths it where
/// it does not; a bar from its first point to its last. Refused as the build refuses to follow.
pub fn wall_ways(
    line: &Line,
    wall: &Wall,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
) -> Result<Vec<Vec<[f64; 2]>>, EditError> {
    let mut ways = Vec::new();
    let all = if line.points.iter().any(|p| p.gap) {
        runs(line)
    } else {
        vec![line.clone()]
    };
    for run in &all {
        let (Some(first), Some(last)) = (run.points.first(), run.points.last()) else {
            continue;
        };
        if is_bar(wall) {
            ways.push(vec![first.metres(), last.metres()]);
            continue;
        }
        let spacing = f64::from(wall.spacing) / MM;
        // The posts the ground's bends add lie on the way between two others: left out.
        ways.push(match followed_of(run, wall, image, cuttable)? {
            Some(f) => follow_posts(&f, spacing, None),
            None => run.path(spacing),
        });
    }
    Ok(ways)
}

/// The faces of a fence line: for each piece between two posts an upright two-sided face (the
/// picture) from the ground up by the height, and with `solid` a wall for the car: the ground faces
/// beside the edges the line runs along get the wall bits, and the faces it crosses elsewhere are cut
/// along it (`lines_cut`). `cuttable` says which faces of
/// the course may be cut, `named` holds the faces the markers name as their ground.
fn build_wall_body(
    line: &Line,
    fence: &Wall,
    ground: &Ground,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
    named: &std::collections::HashSet<u32>,
) -> Result<Made, EditError> {
    if let Some(why) = line.problem() {
        return Err(EditError::new(why));
    }
    let followed = followed_of(line, fence, image, cuttable)?;
    // A foot that stands on the ground (no point of its own gives a height) follows its bends
    // between posts.
    let on_ground = !wall_attach::has_own_heights(&line.points);
    let path = match &followed {
        Some(f) => follow_posts(
            f,
            f64::from(fence.spacing) / MM,
            on_ground.then_some(ground),
        ),
        None => line.path(f64::from(fence.spacing) / MM),
    };
    if path.len() < 2 || path.len() > MOST_SAMPLES {
        return Err(EditError::new(format!(
            "{} makes {} posts, it may make 2 to {MOST_SAMPLES}",
            line.label(),
            path.len()
        )));
    }
    for p in &line.points {
        point_height(line, ground, p)?;
    }
    // A snapped line's posts are the ground's corners it runs over (no post for the spacing; its
    // free stretches have theirs already).
    let path = match &followed {
        _ if !on_ground => path,
        Some(_) => path,
        None => follow_ground(ground, &path),
    };
    if path.len() > MOST_SAMPLES {
        return Err(EditError::new(format!(
            "{} makes {} posts with the ground's bends, it may make 2 to {MOST_SAMPLES}",
            line.label(),
            path.len()
        )));
    }
    let heights = sample_heights(line, ground, &path)?;
    let first = image.points.len() as u32;
    let mut made = Made::default();
    let add = |made: &mut Made, p: Point| -> u32 {
        made.points.push(p);
        first + made.points.len() as u32 - 1
    };
    let bands = super::thick_wall::bands(
        f64::from(fence.height) / MM,
        fence.texture,
        &fence.more_bands(),
    )
    .map_err(|e| EditError::new(format!("{}: {}", line.label(), e.0)))?;
    fence
        .check_pattern()
        .map_err(|e| EditError::new(format!("{}: {}", line.label(), e.0)))?;
    // The look of `layer`'s picture on piece `piece` of the path: the pattern's column that piece
    // takes, the picture laid in the order the column asks.
    let piece_look = |look: Look, layer: usize, piece: usize| {
        let column = fence.pattern.column_of(piece);
        Look {
            kind: look.kind | fence.order_at(layer, column),
            texture: fence.texture_at(layer, column),
            ..look
        }
    };
    // A thin wall seen from one side only has its faces without the two-sided mark; a block's faces
    // are always seen from both.
    let one_sided = fence.one_sided && fence.thickness == 0;
    let look = Look {
        kind: if one_sided { 0 } else { TWO_SIDED },
        texture: fence.texture,
        switches: NOT_DRIVEN_ON,
        ..Look::default()
    };
    let unlit = |look: Look, points: [u32; 4]| AddedFace {
        lights: [NO_LIGHT; 4],
        back_lights: [NO_LIGHT; 4],
        fog: [0; 4],
        back_fog: [0; 4],
        ..AddedFace::new(look, points, None)
    };
    // A block's foot, the ring the car meets it at (metres); none for a thin wall.
    let mut footprint: Option<Vec<[f64; 2]>> = None;
    if fence.thickness > 0 {
        let feet: Vec<Point> = path
            .iter()
            .zip(&heights)
            .map(|(p, h)| [fixed(p[0]), fixed(h.0), fixed(p[1])])
            .collect();
        let block = super::thick_wall::block(
            &feet,
            &bands.tops,
            f64::from(fence.thickness) / MM,
            fence.stands,
        )
        .map_err(|e| EditError::new(format!("{}: {}", line.label(), e.0)))?;
        made.points.extend_from_slice(&block.points);
        let metres = |v: i32| f64::from(v) / f64::from(UNIT);
        footprint = Some(
            block
                .footprint
                .iter()
                .map(|p| [metres(p[0]), metres(p[2])])
                .collect(),
        );
        let top_look = Look {
            texture: if fence.top_texture == 0 {
                fence.texture
            } else {
                fence.top_texture
            },
            ..look
        };
        for ((corners, part), &piece) in block.faces.iter().zip(&block.pieces) {
            let n = corners.map(|c| first + c as u32);
            let look = match part {
                super::thick_wall::Part::Top => top_look,
                super::thick_wall::Part::Side(b) | super::thick_wall::Part::Cap(b) => {
                    piece_look(look, *b, piece)
                }
            };
            made.faces.push(unlit(look, n));
        }
        if let Some(board) = fence.board {
            lay_board(
                &block,
                bands.tops.len(),
                fence.turned,
                &board,
                first,
                &mut made,
                unlit,
            )
            .map_err(|e| EditError::new(format!("{}: {}", line.label(), e.0)))?;
        }
    } else {
        // The feet, then each band's top, as one row of points each.
        let mut rows: Vec<Vec<u32>> = vec![
            path.iter()
                .zip(&heights)
                .map(|(p, h)| add(&mut made, [fixed(p[0]), fixed(h.0), fixed(p[1])]))
                .collect(),
        ];
        for &top in &bands.tops {
            let row: Vec<u32> = path
                .iter()
                .zip(&heights)
                .map(|(p, h)| {
                    add(
                        &mut made,
                        [fixed(p[0]), fixed(h.0).saturating_add(top), fixed(p[1])],
                    )
                })
                .collect();
            rows.push(row);
        }
        for k in 0..path.len() - 1 {
            for b in 0..bands.textures.len() {
                // The corners listed top left, top right, bottom left, bottom right as seen from
                // the side the face is drawn from: a one-sided face is seen from the right of the
                // way the line runs, or the left when turned.
                let (from, to) = if one_sided && fence.turned {
                    (k + 1, k)
                } else {
                    (k, k + 1)
                };
                made.faces.push(unlit(
                    piece_look(look, b, k),
                    [
                        rows[b + 1][from],
                        rows[b + 1][to],
                        rows[b][from],
                        rows[b][to],
                    ],
                ));
            }
        }
    }
    if fence.solid
        && let Some(ring) = &footprint
    {
        // A block is met at its own faces: the ground is cut along its foot, not along the line.
        let mut around = ring.clone();
        around.extend(ring.first().copied());
        let mut candidates: Vec<u32> = resample(&around, CUT_STEP)
            .iter()
            .flat_map(|p| ground.near(p[0], p[1]))
            .filter(|&f| cuttable(f))
            .collect();
        candidates.sort_unstable();
        candidates.dedup();
        let cut =
            super::lines_cut::cut_footprint(ring, &candidates, image, named, first, &mut made);
        tell_cut(line, cut, &mut made);
    } else if fence.solid {
        let cut_path = match &followed {
            Some(f) => {
                let places: Vec<[f64; 2]> = f.places.iter().map(|p| p.1).collect();
                resample_keeping(&places, CUT_STEP, &vec![true; places.len()])
            }
            None => line.path(CUT_STEP),
        };
        let mut candidates: Vec<u32> = cut_path
            .iter()
            .flat_map(|p| ground.near(p[0], p[1]))
            .filter(|&f| cuttable(f))
            .collect();
        candidates.sort_unstable();
        candidates.dedup();
        let free = followed.as_ref().map(free_runs).unwrap_or_default();
        let cut = super::lines_cut::cut_ground(
            &cut_path,
            followed.as_ref().map(|f| super::lines_cut::Route {
                places: &f.places,
                free: &free,
            }),
            &candidates,
            image,
            named,
            first,
            &mut made,
        );
        tell_cut(line, cut, &mut made);
    }
    Ok(made)
}

/// The one board (`wall_board`) on `block`'s top, on its far edge: the left side's when the wall is read
/// from the right of the way its line runs, the right side's when `turned`. The board is two faces
/// of its own, the front read from the near side and the back from the far side, so that neither
/// picture is ever seen mirrored. `bands` is the block's count of bands; the points are
/// numbered from `first`.
fn lay_board(
    block: &super::thick_wall::Block,
    bands: usize,
    turned: bool,
    board: &super::wall_board::WallBoard,
    first: u32,
    made: &mut Made,
    face: impl Fn(Look, [u32; 4]) -> AddedFace,
) -> Result<(), EditError> {
    if board.height <= 0 || board.length <= 0 {
        return Err(EditError::new("a wall's board is above 0 high and long"));
    }
    // The points of each foot: the left side's from the foot up, then the right side's.
    let stride = 2 * (bands + 1);
    let feet = block.points.len() / stride;
    let top = if turned { 2 * bands + 1 } else { bands };
    let unit = f64::from(UNIT);
    let far: Vec<[f64; 3]> = (0..feet)
        .map(|k| {
            let p = block.points[stride * k + top];
            [
                f64::from(p[0]) / unit,
                f64::from(p[1]) / unit,
                f64::from(p[2]) / unit,
            ]
        })
        .collect();
    let high = f64::from(board.height) / MM;
    let look = Look {
        kind: board.order,
        switches: NOT_DRIVEN_ON,
        ..Look::default()
    };
    let at = board.at.map(|mm| f64::from(mm) / MM);
    if let Some((a, b)) = super::wall_board::ends(&far, f64::from(board.length) / MM, at) {
        let base = first + made.points.len() as u32;
        for p in [a, b] {
            made.points.push([fixed(p[0]), fixed(p[1]), fixed(p[2])]);
            made.points
                .push([fixed(p[0]), fixed(p[1] + high), fixed(p[2])]);
        }
        let (foot_a, top_a, foot_b, top_b) = (base, base + 1, base + 2, base + 3);
        // Corners listed top left, top right, bottom left, bottom right as seen from the side the
        // face is drawn from: walking from a to b, the right-hand side.
        let (front, back) = (
            [top_a, top_b, foot_a, foot_b],
            [top_b, top_a, foot_b, foot_a],
        );
        let (front, back) = if turned { (back, front) } else { (front, back) };
        made.faces.push(face(
            Look {
                texture: board.front,
                ..look
            },
            front,
        ));
        made.faces.push(face(
            Look {
                texture: board.back,
                ..look
            },
            back,
        ));
    }
    Ok(())
}

/// What is to be told of the ground a solid wall line cut: nothing cut (the wall is not solid), or
/// the markers whose ground was made again.
fn tell_cut(line: &Line, cut: super::lines_cut::Cut, made: &mut Made) {
    if cut.faces == 0 {
        made.notes.push(format!(
            "{} crosses no ground face it may cut, so it is not solid",
            line.label()
        ));
    }
    if cut.faces > 0 && cut.named > 0 {
        made.notes.push(format!(
            "{} face(s) of the ground were made again for the wall; {} marker(s) stood on them and now stand on the course's first face",
            cut.faces, cut.named
        ));
    }
}

/// The objects of a pole line: a marker at each sample, off the line by the offset, standing on the
/// ground there, turned along the line (or across it) and by the turn. `record` is a marker record
/// of the object with its slot set.
fn build_poles_run(
    line: &Line,
    poles: &Poles,
    ground: &Ground,
    image: &CourseImage,
    record: &FaceBytes,
) -> Result<Made, EditError> {
    if let Some(why) = line.problem() {
        return Err(EditError::new(why));
    }
    let path = line.path(f64::from(poles.spacing) / MM);
    if path.is_empty() || path.len() > MOST_SAMPLES {
        return Err(EditError::new(format!(
            "{} makes {} objects, it may make 1 to {MOST_SAMPLES}",
            line.label(),
            path.len()
        )));
    }
    let way = tangents(&path);
    let first = image.points.len() as u32;
    let mut made = Made::default();
    let offset = f64::from(poles.offset) / MM;
    let mut missed = 0;
    for (p, t) in path.iter().zip(&way) {
        let q = [p[0] - t[1] * offset, p[1] + t[0] * offset];
        let Some((y, face)) = ground.at(q[0], q[1]) else {
            missed += 1;
            continue;
        };
        let heading = portable::atan2(t[1], t[0]).to_degrees()
            + f64::from(poles.turn)
            + if poles.across { 90.0 } else { 0.0 };
        let yaw = ((heading / 360.0 * 256.0).round() as i64).rem_euclid(256) as u8;
        made.points.push([fixed(q[0]), fixed(y), fixed(q[1])]);
        made.faces.push(AddedFace::object(
            record,
            first + made.points.len() as u32 - 1,
            yaw,
            face,
        ));
    }
    if made.faces.is_empty() {
        return Err(EditError::new(format!(
            "{}: no ground under any of its objects",
            line.label()
        )));
    }
    if missed > 0 {
        made.notes.push(format!(
            "{missed} place(s) of the {} have no ground and got no object",
            line.label()
        ));
    }
    Ok(made)
}

/// The runs of a line: its points cut before each point with a gap, each run a line of its own.
pub fn runs(line: &Line) -> Vec<Line> {
    let mut out: Vec<Vec<LinePoint>> = vec![Vec::new()];
    for p in &line.points {
        if p.gap && out.last().is_some_and(|run| !run.is_empty()) {
            out.push(Vec::new());
        }
        if let Some(run) = out.last_mut() {
            run.push(LinePoint { gap: false, ..*p });
        }
    }
    out.into_iter()
        .map(|points| Line {
            points,
            ..line.clone()
        })
        .collect()
}

/// `made` with what `next` made after it: `next`'s new points (from number `first`, the course's
/// point count) are numbered after `made`'s.
fn join(first: u32, made: &mut Made, mut next: Made) {
    let shift = made.points.len() as u32;
    for face in &mut next.faces {
        for p in &mut face.points {
            if *p >= first {
                *p += shift;
            }
        }
    }
    let shift_faces = made.faces.len() as u32;
    made.cut_from.extend(
        next.cut_from
            .iter()
            .map(|&(piece, face)| (piece + shift_faces, face)),
    );
    made.points.append(&mut next.points);
    made.faces.append(&mut next.faces);
    made.notes.append(&mut next.notes);
    made.replaces.append(&mut next.replaces);
}

/// The faces of a wall line (see `build_wall_run`): a line with gaps (a line tied to a road is cut at
/// its junctions and fords) is built run by run. A ground face one run cut is not cut again by the
/// next (the later run's wall is not solid there, and says so).
pub fn build_wall(
    line: &Line,
    wall: &Wall,
    ground: &Ground,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
    named: &std::collections::HashSet<u32>,
) -> Result<Made, EditError> {
    if !line.points.iter().any(|p| p.gap) {
        return build_wall_run(line, wall, ground, image, cuttable, named);
    }
    let first = image.points.len() as u32;
    let mut made = Made::default();
    for run in runs(line) {
        let taken: std::collections::HashSet<u32> = made.replaces.iter().copied().collect();
        let next = build_wall_run(
            &run,
            wall,
            ground,
            image,
            &|f| cuttable(f) && !taken.contains(&f),
            named,
        )?;
        join(first, &mut made, next);
    }
    made.replaces.sort_unstable();
    made.replaces.dedup();
    Ok(made)
}

/// The objects of a pole line (see `build_poles_run`), run by run when the line has gaps.
pub fn build_poles(
    line: &Line,
    poles: &Poles,
    ground: &Ground,
    image: &CourseImage,
    record: &FaceBytes,
) -> Result<Made, EditError> {
    if !line.points.iter().any(|p| p.gap) {
        return build_poles_run(line, poles, ground, image, record);
    }
    let first = image.points.len() as u32;
    let mut made = Made::default();
    for run in runs(line) {
        join(
            first,
            &mut made,
            build_poles_run(&run, poles, ground, image, record)?,
        );
    }
    Ok(made)
}

/// `corners` (places in metres) strung into one run: places within a millimetre of each other count
/// once; the run starts at the one farthest from the middle of them all and goes on to the nearest
/// one not taken yet, so that the corners of a row of faces come out in the order along the row.
pub fn run_through(corners: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut left: Vec<[f64; 2]> = Vec::new();
    for &c in corners {
        if !left.iter().any(|&o| distance(o, c) < 1.0 / MM) {
            left.push(c);
        }
    }
    if left.is_empty() {
        return left;
    }
    let n = left.len() as f64;
    let middle = [
        left.iter().map(|c| c[0]).sum::<f64>() / n,
        left.iter().map(|c| c[1]).sum::<f64>() / n,
    ];
    let first = (0..left.len())
        .max_by(|&a, &b| distance(left[a], middle).total_cmp(&distance(left[b], middle)))
        .unwrap_or(0);
    let mut run = vec![left.remove(first)];
    while !left.is_empty() {
        let last = run[run.len() - 1];
        let next = (0..left.len())
            .min_by(|&a, &b| distance(left[a], last).total_cmp(&distance(left[b], last)))
            .unwrap_or(0);
        run.push(left.remove(next));
    }
    run
}

/// The face records' size, for the check numbers of faces of an image.
pub const RECORD: usize = FACE;

// ------------------------------------------------------------------------------------------
// The file's text of a line.

/// A line as the edit list's file has it.
#[derive(Serialize, Deserialize, Debug)]
pub struct LineText {
    pub id: u32,
    #[serde(flatten)]
    pub spec: super::road_file::SpecText,
    pub points: Vec<LinePoint>,
    /// The faces made, as runs of numbers: (first, count).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owned: Vec<(u32, u32)>,
    /// The check number of each face made, in order, eight hexadecimal digits each.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hashes: String,
    /// The faces made that were edited by hand and kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_for: Option<u32>,
    /// The faces of the course it cut and took away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced: Vec<u32>,
    /// For a road line: what its stage was last made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_from: Option<super::road_file::RoadMadeText>,
    /// For a wall or a pole line: the road it is tied to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<Tie>,
    /// The faces made that are pieces of ground it cut: (the face made, the face of `replaced` it
    /// is a piece of).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<(u32, u32)>,
}

impl LineText {
    pub fn of(line: &Line) -> Self {
        let mut owned: Vec<(u32, u32)> = Vec::new();
        for o in &line.owned {
            match owned.last_mut() {
                Some(run) if run.0 + run.1 == o.face => run.1 += 1,
                _ => owned.push((o.face, 1)),
            }
        }
        let (spec, points) = super::road_file::spec_text(&line.spec, &line.points);
        Self {
            id: line.id,
            spec,
            points,
            owned,
            hashes: line
                .owned
                .iter()
                .map(|o| format!("{:08x}", o.hash))
                .collect(),
            kept: line
                .owned
                .iter()
                .filter(|o| o.kept)
                .map(|o| o.face)
                .collect(),
            made_for: line.made_for,
            replaced: line.replaced.clone(),
            built_from: line
                .built_from
                .as_ref()
                .map(super::road_file::RoadMadeText::of),
            tie: line.tie,
            pieces: line
                .owned
                .iter()
                .filter_map(|o| Some((o.face, o.of?)))
                .collect(),
        }
    }

    /// The line this is (`into_line_noting`, what there is to tell let go).
    pub fn into_line(self, added: std::ops::Range<u32>) -> Result<Line, EditError> {
        self.into_line_noting(added, &mut Vec::new())
    }

    /// The line this is, with what there is to tell of it put on `notes` (a road line in an older
    /// shape, `road_file::Upgrade`). Refused: faces and check numbers that do not match, a face past
    /// the `faces` the list has.
    pub fn into_line_noting(
        self,
        added: std::ops::Range<u32>,
        notes: &mut Vec<super::road_file::ReadNote>,
    ) -> Result<Line, EditError> {
        if self.id > MOST_ID {
            return Err(EditError::new(format!(
                "the edit list's line {} has a number past the most a line may have ({MOST_ID})",
                self.id
            )));
        }
        if let Some(face) = self.replaced.iter().find(|&&f| f >= added.start) {
            return Err(EditError::new(format!(
                "the edit list's line {} cut face {face}, which is not a face of the stage's file",
                self.id
            )));
        }
        let count: u64 = self.owned.iter().map(|r| u64::from(r.1)).sum();
        if self.hashes.len() as u64 != count * 8 || !self.hashes.is_ascii() {
            return Err(EditError::new(format!(
                "the edit list's line {} names {count} face(s) and has {} check number digit(s)",
                self.id,
                self.hashes.len()
            )));
        }
        let kept: std::collections::HashSet<u32> = self.kept.iter().copied().collect();
        let mut pieces: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        for &(face, of) in &self.pieces {
            if !self.replaced.contains(&of) {
                return Err(EditError::new(format!(
                    "the edit list's line {} names face {face} a piece of face {of}, which it did not cut",
                    self.id
                )));
            }
            if pieces.insert(face, of).is_some() {
                return Err(EditError::new(format!(
                    "the edit list's line {} names face {face} a piece twice",
                    self.id
                )));
            }
        }
        let mut owned = Vec::with_capacity(count as usize);
        let mut digits = self.hashes.as_bytes().chunks(8);
        for &(first, n) in &self.owned {
            for face in first..first.saturating_add(n) {
                if !added.contains(&face) {
                    return Err(EditError::new(format!(
                        "the edit list's line {} owns face {face}, which the list does not add",
                        self.id
                    )));
                }
                let digits = digits.next().unwrap_or_default();
                let hash = std::str::from_utf8(digits)
                    .ok()
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
                    .ok_or_else(|| {
                        EditError::new(format!(
                            "the edit list's line {} has a bad check number",
                            self.id
                        ))
                    })?;
                owned.push(Owned {
                    face,
                    hash,
                    kept: kept.contains(&face),
                    of: pieces.remove(&face),
                });
            }
        }
        if let Some((face, _)) = pieces.into_iter().next() {
            return Err(EditError::new(format!(
                "the edit list's line {} names face {face} a piece, which it does not own",
                self.id
            )));
        }
        if self.points.len() > MOST_POINTS {
            return Err(EditError::new(format!(
                "the edit list's line {} has more than {MOST_POINTS} points",
                self.id
            )));
        }
        if self.points.iter().any(out_of_reach) {
            return Err(EditError::new(format!(
                "the edit list's line {} has a point outside the stage's world box ({MOST_DISTANCE} mm from the origin at the most)",
                self.id
            )));
        }
        let label = format!("the edit list's line {}", self.id);
        let read =
            super::road_file::read(&label, self.spec, self.points, self.made_for, &self.tie)?;
        let built_from = match self.built_from {
            Some(made) => Some(made.into_made(&label)?),
            None => None,
        };
        let line = Line {
            id: self.id,
            points: read.points,
            spec: read.spec,
            owned,
            made_for: read.made_for,
            replaced: self.replaced,
            built_from,
            tie: self.tie,
        };
        if let Some(upgrade) = read.upgrade {
            notes.push(super::road_file::ReadNote {
                line: line.label(),
                upgrade,
            });
        }
        if read.retired_land {
            notes.push(super::road_file::ReadNote {
                line: line.label(),
                upgrade: super::road_file::Upgrade::LandKey,
            });
        }
        if read.retired_junctions {
            notes.push(super::road_file::ReadNote {
                line: line.label(),
                upgrade: super::road_file::Upgrade::JunctionKeys,
            });
        }
        if read.moved_settings {
            notes.push(super::road_file::ReadNote {
                line: line.label(),
                upgrade: super::road_file::Upgrade::SettingsMoved,
            });
        }
        match line.beyond_limits() {
            Some(why) => Err(EditError::new(format!("the edit list's line: {why}"))),
            None => Ok(line),
        }
    }
}

impl Line {
    /// Why the line's numbers are past what a line may have, if any is. The editor's panel clamps
    /// to the same limits (`lines_limits`), so only a file written by other hands has them; checked
    /// when a file is read.
    pub fn beyond_limits(&self) -> Option<String> {
        super::lines_limits::beyond(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::look::{WALL_A, WALL_B};
    use super::*;

    fn line(points: &[(i32, i32)]) -> Line {
        let mut line = Line::new(
            1,
            Spec::Wall(Wall {
                texture: 3,
                ..Wall::default()
            }),
        );
        line.points = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        line
    }

    /// Every setting of a line is in its check number: a changed bend radius, corner, turn, gate
    /// flag or ground width makes what the line made out of date.
    #[test]
    fn every_setting_of_a_line_changes_its_fingerprint() {
        let mut road = line(&[(0, 0), (20_000, 0), (40_000, 0)]);
        road.spec = Spec::Road(Road::default());
        let plain = road.fingerprint();
        assert_eq!(plain, road.fingerprint());
        let mut radius = road.clone();
        radius.points[1].radius = Some(20_000);
        let mut wider = radius.clone();
        wider.points[1].radius = Some(40_000);
        assert_ne!(plain, radius.fingerprint());
        assert_ne!(radius.fingerprint(), wider.fingerprint());
        let mut corner = road.clone();
        corner.points[1].corner = Some(3000);
        assert_ne!(plain, corner.fingerprint());
        let mut gates = road.clone();
        if let Spec::Road(r) = &mut gates.spec {
            r.gates = false;
        }
        assert_ne!(plain, gates.fingerprint());
        let mut turned = road.clone();
        if let Spec::Road(r) = &mut turned.spec {
            r.first.turns.ground = crate::stage_edit::road_looks::PictureTurn::Across;
        }
        assert_ne!(plain, turned.fingerprint());
    }

    #[test]
    fn a_coordinate_is_kept_inside_the_world_box() {
        assert_eq!(in_world_box(i32::MAX), MOST_DISTANCE);
        assert_eq!(in_world_box(i32::MIN), -MOST_DISTANCE);
        assert_eq!(in_world_box(-5), -5);
        let edge = line(&[(0, 0), (MOST_DISTANCE, -MOST_DISTANCE)]);
        assert!(edge.problem().is_none());
        let past = line(&[(0, 0), (MOST_DISTANCE + 1, 0)]);
        assert!(past.problem().unwrap().contains("world box"));
    }

    #[test]
    fn a_new_wall_reaches_as_far_as_new_land_faces_are_wide() {
        // On new land a point anywhere on a face finds one of its corners.
        let new_land = new_wall_reach(true);
        assert_eq!(new_land, super::super::land_grain::DEFAULT_LAND_STEP);
        assert!(
            (super::super::lines_follow::LEAST_REACH..=super::super::lines_follow::MOST_REACH)
                .contains(&new_land)
        );
        assert_eq!(new_wall_reach(false), NEW_WALL_REACH);
        // A wall read from a file keeps its own reach; Wall::default is the game stage's.
        assert_eq!(Wall::default().reach, NEW_WALL_REACH);
    }

    #[test]
    fn a_far_point_is_refused_and_a_long_segment_samples_coarsely() {
        let far = line(&[(0, 0), (i32::MAX, i32::MAX)]);
        assert!(far.problem().unwrap().contains("world box"));
        let mut ok = line(&[(0, 0), (MOST_DISTANCE, MOST_DISTANCE)]);
        assert!(ok.problem().is_none());
        // 70 km at a step of 0.25 m would be 280 000 samples; the segment is capped.
        assert!(curve(&ok.points).len() <= MOST_SEGMENT_STEPS + 1);
        ok.points[1].smooth = true;
        assert!(curve(&ok.points).len() <= MOST_SEGMENT_STEPS + 1);
    }

    #[test]
    fn the_curve_goes_through_its_points_and_a_corner_stays_a_corner() {
        let mut l = line(&[(0, 0), (10_000, 0), (10_000, 10_000)]);
        let smooth = curve(&l.points);
        assert!(smooth.contains(&[10.0, 0.0]));
        assert_eq!(smooth.first(), Some(&[0.0, 0.0]));
        assert_eq!(smooth.last(), Some(&[10.0, 10.0]));
        // Smooth at the middle point: the curve rounds the corner, so it leaves the straight way.
        assert!(smooth.iter().any(|p| p[0] < 9.9 && p[1].abs() > 0.05));
        l.points[1].smooth = false;
        let sharp = curve(&l.points);
        assert!(
            sharp
                .iter()
                .all(|p| p[1].abs() < 1.0e-9 || (p[0] - 10.0).abs() < 1.0e-9)
        );
        // Same input, same numbers.
        assert_eq!(curve(&l.points), sharp);
    }

    #[test]
    fn a_place_near_the_line_finds_the_segment_it_is_on() {
        let mut l = line(&[(0, 0), (10_000, 0), (10_000, 10_000), (0, 10_000)]);
        l.points.iter_mut().for_each(|p| p.smooth = false);
        let (segment, far) = nearest_segment(&l.points, [10.0, 6.0]).unwrap();
        assert_eq!(segment, 1);
        assert!(far < 1.0);
        assert_eq!(nearest_segment(&l.points, [5.0, 0.1]).unwrap().0, 0);
        assert_eq!(nearest_segment(&l.points, [5.0, 9.9]).unwrap().0, 2);
    }

    #[test]
    fn a_path_is_sampled_evenly_and_ends_on_the_last_point() {
        let l = line(&[(0, 0), (10_000, 0)]);
        let path = l.path(4.0);
        assert_eq!(path, vec![[0.0, 0.0], [4.0, 0.0], [8.0, 0.0], [10.0, 0.0]]);
        let short = line(&[(0, 0), (8_500, 0)]).path(4.0);
        assert_eq!(short.last(), Some(&[8.5, 0.0]));
        assert_eq!(short.len(), 3);
    }

    #[test]
    fn the_ground_is_the_highest_face_that_faces_up() {
        let image = straight(2, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let low = image.points.iter().map(|p| p[0]).min().unwrap();
        let x = f64::from(low) / f64::from(UNIT) + 1.0;
        assert!(ground.at(x, 0.5).is_some() || ground.at(x, 1.5).is_some());
        assert!(ground.at(1.0e6, 0.0).is_none());
    }

    #[test]
    fn a_corner_of_the_ground_rounded_to_a_millimetre_is_still_on_the_ground() {
        let image = straight(2, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let unit = f64::from(UNIT);
        let far = image.points.iter().map(|p| p[0]).max().unwrap();
        let z = image.points[0][2];
        // On the ground's outer edge, a millimetre out of the corner's place.
        let x = f64::from(far) / unit + 0.0004;
        let at = [x, f64::from(z) / unit];
        assert!(ground.at(at[0], at[1]).is_some());
        // A metre out is no ground.
        assert!(ground.at(x + 1.0, at[1]).is_none());
    }

    fn all(_: u32) -> bool {
        true
    }

    #[test]
    fn a_wall_line_with_a_gap_is_built_run_by_run_with_its_points_numbered_after_each_other() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let none = std::collections::HashSet::new();
        let mut l = line(&[(10_000, 100), (14_000, 100), (24_000, 100), (30_000, 100)]);
        l.points[2].gap = true;
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        let f = Wall {
            snap: false,
            solid: false,
            ..f
        };
        let made = build_wall(&l, &f, &ground, &image, &all, &none).unwrap();
        let (a, b) = (
            build_wall(
                &line(&[(10_000, 100), (14_000, 100)]),
                &f,
                &ground,
                &image,
                &all,
                &none,
            )
            .unwrap(),
            build_wall(
                &line(&[(24_000, 100), (30_000, 100)]),
                &f,
                &ground,
                &image,
                &all,
                &none,
            )
            .unwrap(),
        );
        assert_eq!(made.faces.len(), a.faces.len() + b.faces.len());
        assert_eq!(made.points.len(), a.points.len() + b.points.len());
        // The second run's own points come after the first's, the course's stay as they are.
        let first = image.points.len() as u32;
        let own = |f: &AddedFace| f.points.iter().all(|&p| p >= first);
        assert!(made.faces.iter().all(own));
        let top = made.faces.iter().flat_map(|f| f.points).max().unwrap();
        assert_eq!(top, first + made.points.len() as u32 - 1);
        // Nothing is made across the gap (the line has no piece from x 14 to x 24).
        let across = made.points.iter().any(|p| {
            let x = f64::from(p[0]) / f64::from(UNIT);
            x > 14.5 && x < 23.5
        });
        assert!(!across);
    }

    /// A ground of two quads 10 m long each, from x 0 to 20 and z -5 to 5, a ridge `ridge` metres
    /// high along x 10 (the ends at height 0).
    fn ridge_ground(ridge: f64) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; super::super::image::HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        let at = |x: f64, y: f64, z: f64| -> Point {
            [
                (x * f64::from(UNIT)) as i32,
                (y * f64::from(UNIT)) as i32,
                (z * f64::from(UNIT)) as i32,
            ]
        };
        for (x, y) in [(0.0, 0.0), (10.0, ridge), (20.0, 0.0)] {
            image.points.extend([at(x, y, -5.0), at(x, y, 5.0)]);
        }
        for i in 0..2u32 {
            let mut quad = [0u8; FACE];
            quad[1] = 3;
            for (k, p) in [2 * i, 2 * i + 2, 2 * i + 1, 2 * i + 3]
                .into_iter()
                .enumerate()
            {
                super::super::image::set_dword(&mut quad, 4 + 4 * k, p);
            }
            image.faces.push(quad);
        }
        image
    }

    #[test]
    fn a_place_a_few_millimetres_off_the_grounds_edge_is_still_on_it() {
        let image = ridge_ground(0.0);
        let ground = Ground::new(&image, |_| true);
        // Along the ground's outer edge (z 5) and past it.
        assert!(ground.at(5.0, 5.002).is_some());
        assert!(ground.at(5.0, 5.02).is_none());
        assert!(ground.at(5.0, 4.998).is_some());
    }

    #[test]
    fn a_foot_follows_the_ground_where_it_bends_between_its_posts() {
        let image = ridge_ground(5.0);
        let ground = Ground::new(&image, |_| true);
        let path = [[1.0, 0.0], [19.0, 0.0]];
        let followed = follow_ground(&ground, &path);
        assert_eq!(followed.len(), 3, "{followed:?}");
        assert!((followed[1][0] - 10.0).abs() < 1.0e-6);
        // A flat stretch needs no more posts than it has.
        let flat = ridge_ground(0.0);
        let level = Ground::new(&flat, |_| true);
        assert_eq!(follow_ground(&level, &path), path.to_vec());
        // A stretch with no ground under it at all is as it was.
        let away = [[1.0, 500.0], [19.0, 500.0], [30.0, 500.0]];
        assert!(level.at(1.0, 500.0).is_none());
        assert_eq!(follow_ground(&level, &away), away.to_vec());
    }

    #[test]
    fn a_wall_built_over_a_ridge_stands_on_its_top() {
        let image = ridge_ground(5.0);
        let ground = Ground::new(&image, |_| true);
        let none = std::collections::HashSet::new();
        let mut l = line(&[(1000, 0), (19_000, 0)]);
        for p in &mut l.points {
            p.smooth = false;
        }
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        let f = Wall {
            snap: false,
            solid: false,
            spacing: 40_000,
            ..f
        };
        let made = build_wall(&l, &f, &ground, &image, &all, &none).unwrap();
        let top = made.points.iter().map(|p| p[1]).max().unwrap();
        let foot = made.points.iter().map(|p| p[1]).min().unwrap();
        let unit = f64::from(UNIT);
        // The posts at x 1 and 19 stand on the slope, half a metre up.
        assert!((f64::from(foot) / unit - 0.5).abs() < 0.1);
        // The wall's highest point is the ridge's 5 m plus the wall's height.
        assert!((f64::from(top) / unit - (5.0 + f64::from(f.height) / 1000.0)).abs() < 0.1);
        let ridge_foot = made
            .points
            .iter()
            .filter(|p| (f64::from(p[0]) / unit - 10.0).abs() < 0.01)
            .map(|p| p[1])
            .min();
        assert_eq!(ridge_foot.map(|h| (f64::from(h) / unit).round()), Some(5.0));
    }

    #[test]
    fn a_wall_with_columns_lays_its_pictures_in_turn_along_it_each_with_its_order() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let none = std::collections::HashSet::new();
        let mut l = line(&[(10_000, 100), (30_000, 100)]);
        for p in &mut l.points {
            p.smooth = false;
        }
        let mut wall = Wall {
            texture: 3,
            height: 3000,
            spacing: 4000,
            snap: false,
            solid: false,
            ..Wall::default()
        };
        wall.more[0] = WallBand {
            height: 2000,
            texture: 4,
        };
        let wall = wall
            .with_columns(2)
            .with_texture_at(0, 1, 5)
            .with_texture_at(1, 1, 6);
        let mut wall = wall;
        wall.pattern.orders[1][0] = 5;
        let made = build_wall(&l, &wall, &ground, &image, &all, &none).unwrap();
        // Five pieces of two layers, in order: piece, then layer from the ground up.
        let looks: Vec<(u16, u8)> = made
            .faces
            .iter()
            .map(|f| (f.look.texture, f.look.kind & 7))
            .collect();
        assert_eq!(looks.len(), 10);
        let want = [(3, 0), (4, 0), (5, 5), (6, 0)];
        for (n, look) in looks.iter().enumerate() {
            assert_eq!(*look, want[(n / 2 % 2) * 2 + n % 2], "face {n}");
        }
        // A column left without a texture is refused with its place.
        let bad = wall.with_texture_at(1, 1, 0);
        let why = build_wall(&l, &bad, &ground, &image, &all, &none).unwrap_err();
        assert!(
            why.0.contains("column 2 has no texture in layer 2"),
            "{}",
            why.0
        );
    }

    #[test]
    fn the_presets_set_the_wall_and_keep_its_picture() {
        let base = Wall {
            texture: 7,
            top_texture: 4,
            solid: false,
            ..Wall::default()
        };
        let fence = base.with_preset(WallPreset::Fence, &[]).unwrap();
        assert_eq!((fence.thickness, fence.height, fence.texture), (0, 1500, 7));
        let thick = base.with_preset(WallPreset::Wall, &[]).unwrap();
        assert!(thick.thickness > 0 && !thick.solid && thick.top_texture == 4);
        let stands = base.with_preset(WallPreset::Stands, &[]).unwrap();
        assert!(stands.thickness > thick.thickness && stands.height > thick.height);
        assert_eq!(stands.stands, super::super::thick_wall::Stands::Right);
        // Going back to a fence drops the block's side and layers.
        assert_eq!(
            stands.with_preset(WallPreset::Fence, &[]).unwrap().stands,
            Default::default()
        );
        let trees = base
            .with_preset(WallPreset::TreeWall, &[20, 21, 22])
            .unwrap();
        assert_eq!(
            (trees.texture, trees.thickness, trees.height),
            (20, 0, TREE_LAYER)
        );
        assert_eq!(trees.more_bands().len(), 2);
        assert_eq!(trees.more[1].texture, 22);
        assert!(base.with_preset(WallPreset::TreeWall, &[]).is_err());
    }

    #[test]
    fn corners_of_a_row_of_faces_are_strung_in_order_along_it() {
        let corners = [
            [10.0, 0.0],
            [0.0, 0.0],
            [5.0, 0.0],
            [10.0, 0.0],
            [15.0, 0.0],
            [5.0, 0.0],
            [20.0, 0.0],
        ];
        let run = run_through(&corners);
        let xs: Vec<f64> = run.iter().map(|c| c[0]).collect();
        let ascending = xs.windows(2).all(|w| w[0] < w[1]);
        let descending = xs.windows(2).all(|w| w[0] > w[1]);
        assert!(ascending || descending, "{xs:?}");
        assert_eq!(xs.len(), 5);
    }

    #[test]
    fn a_tie_and_a_gap_round_trip_through_the_text() {
        let mut l = line(&[(0, 0), (10_000, 0), (20_000, 0)]);
        l.points[1].gap = true;
        l.tie = Some(Tie::along_all(
            2,
            super::super::road_line::RoadSide::Left,
            50.0,
            3000,
        ));
        let text = LineText::of(&l);
        let back = toml::to_string(&text).unwrap();
        assert!(back.contains("gap = true"));
        let parsed: LineText = toml::from_str(&back).unwrap();
        let again = parsed.into_line(0..0).unwrap();
        assert_eq!(again.tie, l.tie);
        assert!(again.points[1].gap && !again.points[0].gap);
        assert_ne!(
            again.fingerprint(),
            Line {
                tie: None,
                ..again.clone()
            }
            .fingerprint()
        );
    }

    #[test]
    fn a_block_s_top_is_not_ground_for_a_line_s_foot() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let l = line(&[(10_000, 100), (30_000, 100)]);
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        let block = Wall {
            snap: false,
            thickness: 2_000,
            top_texture: 9,
            ..f
        };
        let none = std::collections::HashSet::new();
        let made = build_wall(&l, &block, &ground, &image, &all, &none).unwrap();
        let mut with = image.clone();
        with.points.extend(made.points.iter().copied());
        with.faces
            .extend(made.faces.iter().map(AddedFace::to_bytes));
        let tops = block_tops(&with);
        let of_top: std::collections::HashSet<u32> = (0..with.faces.len() as u32)
            .filter(|&n| {
                let face = &with.faces[n as usize];
                is_drawn(face) && Look::of(face).texture == 9
            })
            .collect();
        assert!(!of_top.is_empty());
        // The block's top, and nothing of the ground (not even where it is not driven on).
        assert_eq!(tops, of_top);
        let mut off_road = image.clone();
        for face in &mut off_road.faces {
            let mut look = Look::of(face);
            look.switches |= NOT_DRIVEN_ON;
            look.put(face);
        }
        assert!(block_tops(&off_road).is_empty());
    }

    #[test]
    fn a_thick_fence_is_a_block_with_its_own_top() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let l = line(&[(10_000, 100), (30_000, 100)]);
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        let f = Wall { snap: false, ..f };
        let none = std::collections::HashSet::new();
        let thin = build_wall(&l, &f, &ground, &image, &all, &none).unwrap();
        let thick = Wall {
            thickness: 2_000,
            top_texture: 9,
            ..f
        };
        let made = build_wall(&l, &thick, &ground, &image, &all, &none).unwrap();
        let fence_faces = |m: &Made, texture: u16| {
            m.faces
                .iter()
                .filter(|f| f.look.texture == texture && f.look.kind & TWO_SIDED != 0)
                .count()
        };
        let pieces = fence_faces(&thin, 3);
        assert!(pieces > 0);
        // Per piece two sides and a top (the top's own texture), and two ends.
        assert_eq!(fence_faces(&made, 9), pieces);
        assert_eq!(fence_faces(&made, 3), 2 * pieces + 2);
        assert_eq!(made.replaces.len(), thin.replaces.len());
        // The ground under the block carries one wall bit and the ground outside it the other: the
        // car meets the block at its faces, a metre each side of the line, not at the line.
        let at = |n: u32| -> Point {
            image
                .points
                .get(n as usize)
                .copied()
                .unwrap_or_else(|| made.points[n as usize - image.points.len()])
        };
        let middle = |f: &AddedFace| -> [f64; 2] {
            let sum = |i: usize| -> f64 {
                f.points[..3]
                    .iter()
                    .map(|&p| f64::from(at(p)[i]) / f64::from(UNIT))
                    .sum::<f64>()
                    / 3.0
            };
            [sum(0), sum(2)]
        };
        let ground = |bit: u16| -> Vec<[f64; 2]> {
            made.faces
                .iter()
                .filter(|f| {
                    f.look.kind & TWO_SIDED == 0 && f.look.switches & (WALL_A | WALL_B) == bit
                })
                .map(middle)
                .collect()
        };
        // The block stands from x 10 to x 30, a metre each side of z 0.1.
        let under_block = |p: &[f64; 2]| (10.0..=30.0).contains(&p[0]) && (p[1] - 0.1).abs() < 1.0;
        let (under, outside) = (ground(WALL_B), ground(WALL_A));
        assert!(!under.is_empty() && !outside.is_empty());
        assert!(under.iter().all(under_block), "{under:?}");
        assert!(!outside.iter().any(under_block), "{outside:?}");
    }

    #[test]
    fn a_one_sided_wall_is_seen_from_the_right_of_its_line_or_the_left_when_turned() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let mut l = line(&[(5_000, 100), (30_000, 100)]);
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        let f = Wall {
            snap: false,
            solid: false,
            ..f
        };
        l.spec = Spec::Wall(f);
        let none = std::collections::HashSet::new();
        let built = |wall: Wall| build_wall(&l, &wall, &ground, &image, &all, &none).unwrap();
        // The line runs along +x, so its right is -z. A face is seen from the side its first
        // triangle's normal points to; the normal's z share is x1*y2 - y1*x2 of two edges.
        let normal_z = |made: &Made, face: &AddedFace| -> f64 {
            let c: Vec<Point> = face.points[..3]
                .iter()
                .map(|&p| made.points[p as usize - image.points.len()])
                .collect();
            let v = |b: usize, k: usize| f64::from(c[b][k]) - f64::from(c[0][k]);
            v(1, 0) * v(2, 1) - v(1, 1) * v(2, 0)
        };
        let both = built(f);
        assert!(both.faces.iter().all(|f| f.look.kind & TWO_SIDED != 0));
        let one = Wall {
            one_sided: true,
            ..f
        };
        let right = built(one);
        let left = built(Wall {
            turned: true,
            ..one
        });
        assert_eq!(right.faces.len(), both.faces.len());
        for (made, towards_right) in [(&right, true), (&left, false)] {
            assert!(!made.faces.is_empty());
            for face in &made.faces {
                assert_eq!(face.look.kind & TWO_SIDED, 0);
                assert_eq!(normal_z(made, face) < 0.0, towards_right);
            }
        }
        // A block has no one-sided choice: its faces stay seen from both sides.
        let block = built(Wall {
            thickness: 2_000,
            ..one
        });
        assert!(block.faces.iter().all(|f| f.look.kind & TWO_SIDED != 0));
    }

    #[test]
    fn a_fence_makes_a_face_a_piece_and_cuts_the_ground_it_crosses() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        // The ground's quads are 8 units each from x 0, z -4 .. 4: the line runs across two of them.
        let mut l = line(&[(10_000, -2_000), (10_000, 2_000)]);
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        // The cut is what is tested: the points stay where they are.
        let f = Wall { snap: false, ..f };
        let none = std::collections::HashSet::new();
        let made = build_wall(&l, &f, &ground, &image, &all, &none).unwrap();
        // The line lies inside one quad and cuts it, and no other.
        assert_eq!(made.replaces.len(), 1);
        // Along the quads: x 5 .. 30 m crosses four of them.
        l.points = vec![LinePoint::new(5_000, 100), LinePoint::new(30_000, 100)];
        let made = build_wall(&l, &f, &ground, &image, &all, &none).unwrap();
        assert!(
            !made.replaces.is_empty(),
            "the faces the line crosses are replaced"
        );
        let bits: Vec<u16> = made
            .faces
            .iter()
            .map(|f| f.look.switches & (WALL_A | WALL_B))
            .collect();
        assert!(bits.contains(&WALL_A) && bits.contains(&WALL_B));
        // The pieces cover what they replace.
        let area = |face: &AddedFace, points: &dyn Fn(u32) -> Point| -> f64 {
            let c: Vec<Point> = face.points[..3].iter().map(|&p| points(p)).collect();
            let u = |k: usize| f64::from(c[k][0]) / f64::from(UNIT);
            let w = |k: usize| f64::from(c[k][2]) / f64::from(UNIT);
            ((u(1) - u(0)) * (w(2) - w(0)) - (u(2) - u(0)) * (w(1) - w(0))).abs() / 2.0
        };
        let points = |n: u32| -> Point {
            image
                .points
                .get(n as usize)
                .copied()
                .unwrap_or_else(|| made.points[n as usize - image.points.len()])
        };
        let pieces: f64 = made
            .faces
            .iter()
            .filter(|f| f.look.kind & 8 == 0)
            .map(|f| area(f, &points))
            .sum();
        let cut: f64 = made
            .replaces
            .iter()
            .map(|&n| {
                let bytes = &image.faces[n as usize];
                let face = AddedFace::of(bytes);
                let c = image.corners(bytes);
                let tri = |a: usize, b: usize, cc: usize| -> f64 {
                    let u = |k: usize| f64::from(c[k][0]) / f64::from(UNIT);
                    let w = |k: usize| f64::from(c[k][2]) / f64::from(UNIT);
                    ((u(b) - u(a)) * (w(cc) - w(a)) - (u(cc) - u(a)) * (w(b) - w(a))).abs() / 2.0
                };
                let _ = face;
                tri(0, 1, 2) + tri(3, 2, 1)
            })
            .sum();
        assert!((pieces - cut).abs() < 1.0e-3, "{pieces} against {cut}");
        // Off the ground it is refused with the place.
        let off = line(&[(31_000_000, 0), (31_008_000, 0)]);
        assert!(
            build_wall(&off, &f, &ground, &image, &all, &none)
                .unwrap_err()
                .0
                .contains("no ground")
        );
        // Not solid: no cut.
        let plain = Wall { solid: false, ..f };
        l.spec = Spec::Wall(plain);
        let made = build_wall(&l, &plain, &ground, &image, &all, &none).unwrap();
        assert!(made.replaces.is_empty());
    }

    #[test]
    fn a_snapped_solid_wall_never_cuts_the_ground_whatever_the_reach() {
        let image = ridge_ground(0.0);
        let ground = Ground::new(&image, |_| true);
        let none = std::collections::HashSet::new();
        let Spec::Wall(base) = line(&[(0, 0)]).spec else {
            unreachable!()
        };
        let wall = Wall {
            snap: true,
            solid: true,
            ..base
        };
        // Corner to corner across the faces with no edge near (Reach 0.1 m): the corridor is
        // widened until edges lie in it, the wall follows them and nothing is cut: the faces made
        // again are the ones beside the edges, the same but for the wall bits.
        let narrow = Wall { reach: 100, ..wall };
        let mut across = line(&[(0, -5000), (20_000, 5000)]);
        across.spec = Spec::Wall(narrow);
        let made = build_wall(&across, &narrow, &ground, &image, &all, &none).unwrap();
        let laid = made.faces.iter().filter(|f| f.look.kind & 8 == 0).count();
        assert_eq!(laid, made.replaces.len(), "{made:?}");
        // The same with Snap off cuts the ground.
        let loose = Wall {
            snap: false,
            ..wall
        };
        across.spec = Spec::Wall(loose);
        let made = build_wall(&across, &loose, &ground, &image, &all, &none).unwrap();
        assert!(!made.replaces.is_empty());
        // Along the edge two faces share: they are made again the same, with the wall bits only.
        let mut along = line(&[(10_000, -4000), (10_000, 4000)]);
        along.spec = Spec::Wall(wall);
        let made = build_wall(&along, &wall, &ground, &image, &all, &none).unwrap();
        assert_eq!(made.replaces.len(), 2);
        for &old in &made.replaces {
            let corners: [u32; 4] = std::array::from_fn(|k| {
                super::super::image::dword(&image.faces[old as usize], 4 + 4 * k)
            });
            assert!(
                made.faces.iter().any(|f| f.points == corners),
                "face {old} is not laid again with its own points"
            );
        }
    }

    #[test]
    fn a_snapped_wall_with_a_free_point_cuts_only_its_free_stretch() {
        let image = ridge_ground(0.0);
        let ground = Ground::new(&image, |_| true);
        let none = std::collections::HashSet::new();
        let Spec::Wall(base) = line(&[(0, 0)]).spec else {
            unreachable!()
        };
        let wall = Wall {
            snap: true,
            solid: true,
            reach: 100,
            ..base
        };
        // From the middle of the first face (no corner within reach) to the edge the two faces
        // share, and along it.
        let mut l = line(&[(3000, 0), (10_000, 5000), (10_000, -5000)]);
        l.spec = Spec::Wall(wall);
        // No corner within reach: the point is laid where it is, as a free one is.
        let laid = build_wall(&l, &wall, &ground, &image, &all, &none).unwrap();
        l.points[0].free = true;
        let made = build_wall(&l, &wall, &ground, &image, &all, &none).unwrap();
        assert_eq!(laid, made);
        // The free stretch (8.6 m) has posts at most 4 m apart (two pieces of 4.3 m); the edge's
        // stretch is one piece.
        let pieces = made.faces.iter().filter(|f| f.look.kind & 8 != 0).count();
        assert_eq!(pieces, 3, "{made:?}");
        // The first face is cut by the free stretch (more pieces than the face had), the second is
        // beside the edge only.
        assert_eq!(made.replaces.len(), 2, "{:?}", made.replaces);
        let ground_pieces = made.faces.iter().filter(|f| f.look.kind & 8 == 0).count();
        assert!(ground_pieces > 2, "{made:?}");
        // The free point is kept in the lines file; a snapped one says nothing of it.
        let text = toml::to_string(&LineText::of(&l)).unwrap();
        assert_eq!(text.matches("free = true").count(), 1, "{text}");
        assert!(!text.contains("free = false"), "{text}");
        let parsed: LineText = toml::from_str(&text).unwrap();
        let again = parsed.into_line(0..0).unwrap();
        assert_eq!(again.points, l.points);
        // Freeing a point makes what the line made out of date.
        let mut snapped = l.clone();
        snapped.points[0].free = false;
        assert_ne!(snapped.fingerprint(), l.fingerprint());
    }

    /// The switches of the face of the ground made by `made` over `image` that has the place
    /// (metres): the pieces, else a face of the course that was not cut.
    fn switches_at(image: &CourseImage, made: &Made, x: f64, z: f64) -> Option<u16> {
        let unit = f64::from(UNIT);
        let at = |n: u32| -> [f64; 2] {
            let p = image
                .points
                .get(n as usize)
                .copied()
                .unwrap_or_else(|| made.points[n as usize - image.points.len()]);
            [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
        };
        let inside = |c: [[f64; 2]; 3]| -> bool {
            let side =
                |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let s = [side(c[0], c[1]), side(c[1], c[2]), side(c[2], c[0])];
            s.iter().all(|&v| v >= -1.0e-6) || s.iter().all(|&v| v <= 1.0e-6)
        };
        for face in &made.faces {
            if face.look.kind & 8 == 0
                && inside([at(face.points[0]), at(face.points[1]), at(face.points[2])])
            {
                return Some(face.look.switches);
            }
        }
        for (n, bytes) in image.faces.iter().enumerate() {
            if is_drawn(bytes) && !made.replaces.contains(&(n as u32)) {
                let c: Vec<[f64; 2]> = image
                    .corners(bytes)
                    .iter()
                    .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                    .collect();
                if (c.len() >= 3 && inside([c[0], c[1], c[2]]))
                    || (c.len() == 4 && inside([c[3], c[2], c[1]]))
                {
                    return Some(Look::of(bytes).switches);
                }
            }
        }
        None
    }

    #[test]
    fn a_sharp_corner_has_a_wall_on_both_its_segments_up_to_the_corner() {
        let image = straight(8, 0, 0);
        let ground = Ground::new(&image, |_| true);
        let mut l = line(&[(5_000, -2_000), (30_000, -2_000), (30_000, 3_000)]);
        l.points[1].smooth = false;
        let Spec::Wall(f) = l.spec else {
            unreachable!()
        };
        // The cut is what is tested: the points stay where they are.
        let f = Wall { snap: false, ..f };
        let none = std::collections::HashSet::new();
        let made = build_wall(&l, &f, &ground, &image, &all, &none).unwrap();
        // The corner is a place of the wall.
        assert!(l.path(2.0).contains(&[30.0, -2.0]));
        let both = WALL_A | WALL_B;
        let meets = |a: [f64; 2], b: [f64; 2]| -> bool {
            let (sa, sb) = (
                switches_at(&image, &made, a[0], a[1]).unwrap(),
                switches_at(&image, &made, b[0], b[1]).unwrap(),
            );
            (sa | sb) & both == both
        };
        // Steps across the first segment, from 0.01 m short of the corner to its start, and across
        // the second, from the corner on: each meets the wall; steps beside it do not.
        for k in 0..=50 {
            let t = f64::from(k) / 50.0;
            let x = 5.0 + (30.0 - 5.0) * t;
            let x = if k == 50 {
                29.99
            } else if k == 0 {
                5.02
            } else {
                x
            };
            assert!(meets([x, -2.3], [x, -1.7]), "first segment at {x}");
            let z = -2.0 + 5.0 * t;
            let z = if k == 0 { -1.99 } else { z };
            assert!(meets([29.7, z], [30.3, z]), "second segment at {z}");
        }
        // Along the wall, or past its end, nothing is met.
        assert!(!meets([10.0, -2.3], [12.0, -2.3]));
        assert!(!meets([10.0, -1.7], [12.0, -1.7]));
        assert!(!meets([2.0, -2.3], [2.0, -1.7]));
        assert!(!meets([30.3, 3.5], [29.7, 3.5]));
    }

    #[test]
    fn a_line_with_no_picture_or_one_point_is_refused() {
        let mut l = line(&[(0, 0)]);
        assert!(l.begun());
        assert!(l.problem().unwrap().contains("needs 2"));
        l.points.push(LinePoint::new(5000, 0));
        assert!(!l.begun());
        assert_eq!(l.problem(), None);
        l.spec = Spec::Wall(Wall::default());
        assert!(l.problem().unwrap().contains("picture"));
    }

    #[test]
    fn faces_deleted_before_the_owned_ones_number_them_anew() {
        let mut l = line(&[(0, 0), (1000, 0)]);
        l.owned = (10..14)
            .map(|face| Owned {
                face,
                hash: face,
                kept: false,
                of: None,
            })
            .collect();
        let after = l.after_deleting(&[3, 11, 20]);
        let faces: Vec<u32> = after.owned.iter().map(|o| o.face).collect();
        assert_eq!(faces, vec![9, 10, 11]);
        assert_eq!(after.owned[1].hash, 12);
    }

    #[test]
    fn the_text_round_trips_with_its_runs_and_check_numbers() {
        let mut l = line(&[(0, 0), (1000, 0)]);
        l.owned = [5, 6, 9]
            .map(|face| Owned {
                face,
                hash: 0xDEAD_0000 + face,
                kept: face == 6,
                of: None,
            })
            .to_vec();
        l.made_for = Some(l.fingerprint());
        let text = toml::to_string(&LineText::of(&l)).unwrap();
        let back: LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..20).unwrap(), l);
        let bad: LineText = toml::from_str(&text).unwrap();
        assert!(bad.into_line(0..8).is_err());
    }

    #[test]
    fn a_sections_picture_blend_round_trips_through_the_text_at_any_setting() {
        use super::super::road_blend::{DEFAULT_BLEND_LENGTH, PictureBlend};
        for blend in [
            PictureBlend {
                on: true,
                length: DEFAULT_BLEND_LENGTH,
            },
            PictureBlend {
                on: true,
                length: 3000,
            },
            PictureBlend {
                on: false,
                length: 3000,
            },
            PictureBlend {
                on: false,
                length: DEFAULT_BLEND_LENGTH,
            },
        ] {
            let mut l = line(&[(0, 0), (1000, 0), (2000, 0)]);
            l.spec = Spec::Road(Road::default());
            l.points[1].section = Some(RoadSection {
                blend,
                ..RoadSection::default()
            });
            let text = toml::to_string(&LineText::of(&l)).unwrap();
            let back: LineText = toml::from_str(&text).unwrap();
            let back = back.into_line(0..20).unwrap();
            assert_eq!(
                back.points[1].section.map(|s| s.blend),
                Some(blend),
                "{text}"
            );
        }
    }

    #[test]
    fn a_line_number_past_the_most_is_refused_when_read() {
        let mut text = LineText::of(&line(&[(0, 0), (1000, 0)]));
        text.id = MOST_ID;
        assert!(text.into_line(0..0).is_ok());
        let mut text = LineText::of(&line(&[(0, 0), (1000, 0)]));
        text.id = u32::MAX;
        let why = text.into_line(0..0).unwrap_err().to_string();
        assert!(why.contains("past the most"), "{why}");
    }

    /// A wall line of a file whose snap reach is past the limits is refused when it is read,
    /// with the number and the limit: the editor uses it on every frame once the line is chosen.
    #[test]
    fn a_line_read_with_a_reach_past_the_limits_is_refused() {
        let read = |change: &dyn Fn(&mut Wall)| {
            let mut l = line(&[(0, 0), (1000, 0)]);
            if let Spec::Wall(w) = &mut l.spec {
                change(w);
            }
            LineText::of(&l)
                .into_line(0..0)
                .map(|_| ())
                .map_err(|why| why.to_string())
        };
        assert_eq!(read(&|_| {}), Ok(()));
        assert_eq!(read(&|w| w.snap = true), Ok(()));
        // An unfinished line (no picture yet) is still read.
        assert_eq!(read(&|w| w.texture = 0), Ok(()));
        let why = read(&|w| {
            w.snap = true;
            w.reach = 2_000_000_000;
        })
        .unwrap_err();
        assert!(why.contains("snap reach is 2000000000 mm"), "{why}");
        assert!(
            read(&|w| {
                w.snap = true;
                w.reach = -5;
            })
            .is_err()
        );
    }

    #[test]
    fn a_face_check_number_follows_the_place_of_its_points_not_their_numbers() {
        let mut face = [0u8; FACE];
        face[4..8].copy_from_slice(&1u32.to_le_bytes());
        let one = |n: u32| (n == 1).then_some([5, 6, 7]);
        let two = |n: u32| (n == 1).then_some([5, 6, 8]);
        let a = face_hash(&face, &one);
        assert_eq!(a, face_hash(&face, &one));
        assert_ne!(a, face_hash(&face, &two));
    }
}
