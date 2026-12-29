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
use super::land_ease::PointLand;
use super::lines_tie::Tie;
use super::road_attach::Attach;
use super::road_ford::Ford;
use super::road_line::Road;
use super::road_route::RouteEnd;
use super::road_sections::RoadSection;
use super::stream::Stream;
use super::wall_attach::AttachEnd;
use serde::{Deserialize, Serialize};

/// The most points a line has.
pub const MOST_POINTS: usize = 4096;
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
/// The furthest a point of a line may lie from the stage's origin on either axis, in millimetres:
/// the stage's world box. The course holds a place in 32 bits of 1/65536 metre, so the box is a
/// little under 32 km a side half (the rest is room for what is built beside a line).
pub const MOST_DISTANCE: i32 = 32_000_000;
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

/// How far a new wall's points are taken to a ground corner, in millimetres: more than half the
/// length of a road's faces, so a point laid beside a road finds a corner. (A wall saved without a
/// reach keeps the old one.)
const NEW_WALL_REACH: i32 = 5000;

fn default_reach() -> i32 {
    super::lines_follow::DEFAULT_REACH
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
}

impl Line {
    /// What the line is called.
    pub fn label(&self) -> String {
        format!("{} line {}", self.spec.name(), self.id)
    }
}

/// Whether a point lies further from the origin than `MOST_DISTANCE`.
fn out_of_reach(p: &LinePoint) -> bool {
    p.x.unsigned_abs() > MOST_DISTANCE.unsigned_abs()
        || p.z.unsigned_abs() > MOST_DISTANCE.unsigned_abs()
}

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
