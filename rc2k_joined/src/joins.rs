//! The joins file: what is fixed by hand at a join between a stage and a road where the builder's
//! rules do not do it. It holds no game data: only the places the builder leaves wrong, named by
//! the stages' own face numbers and measured in metres from the join.
//!
//! The file is TOML, one `[[join]]` per road, named by the two stages' numbers (`stages`). A join
//! may carry `ease` (the metres the stage's wall and ground take to turn into the road's: one for
//! each end, `from` and `to`, 80 by default), and lists of:
//!
//! - `cut`: a face of a stage the builder keeps, taken away (`stage`, `face`, and its `kind`, the
//!   face's type byte, which must match: it is how the file refuses a stage it was not written for);
//! - `keep`: a face of a stage the builder's rules take away, kept;
//! - `run`: a wall or fence run laid beside the road (`stage` whose end it is at, `side`, `from` and
//!   `to` metres along the road from that end, `height`, the `distance` from the road's middle, and
//!   the `picture`: `"barrier"` the stage's own barrier there (the default), `"wall"`, `"terrain"`,
//!   or a texture number of the stage's own table);
//! - `extend`: the stage's own barrier at the join carried on for `length` metres past where the
//!   stage's faces end (a `run` with the barrier's own distance, height and picture);
//! - `cut_faces`: the faces `first` to `last` of a stage (numbers in its course file; those the
//!   stage holds), each of the type byte `kind`, taken away like `cut`;
//! - `ground`: the road's land beside a stretch (`stage`, `side`, `from`, `to`: metres along the
//!   road from that stage's end, as in `run`) `widen`ed by metres (0 to 60) and `lower`ed by
//!   metres (-20 to 20, negative raises), the change easing in and out over `EASE_SPAN` metres;
//! - `tree_wall`: the road's wall of trees and the backdrops behind it along a stretch (the same
//!   `stage`, `side`, `from`, `to`): `action = "drop"` leaves out the `part` (`"wall"`,
//!   `"backdrop"` or `"both"`, the default) there, `action = "move"` stands the wall (and the
//!   backdrops with it) `distance` metres from the road's middle;
//! - `light`: the baked light (0 to 255) of the road's land along a stretch, set to `value`,
//!   easing in and out as `ground` does;
//! - `start_line`: the road's end at a stage (`stage`) shifted: `heading` degrees added to the
//!   direction it leaves or arrives in (positive turns toward the road's left), `height` metres
//!   added to its level, easing away over `over` metres (60 by default).
//!
//! - `hide`, `corner`, `quad`, `texture`, `merge`: edits of the finished course's faces, written by the debug
//!   window's join editor (`join_edit`): a face taken away; a corner moved by metres; a face laid
//!   between the corners of others (in the picture of one); a face's picture taken from another
//!   face; corners of two or more faces brought together (a list of `corner` tables, each a face's
//!   name and its `corner`; `place` is `"middle"`, the centre of them, `"first"` or `"last"`). A face is named by its stage and number (`stage`, `face`) or, where the builder made it,
//!   by its place on the road (`at` metres from the first stage's end, `side`, `out` metres to
//!   that side, `up` metres high), with the picture byte `kind`.
//!
//! The file may begin with `version = 1`, the one version there is (another is refused), and
//! `road_calls`: whether the co-driver calls the roads' bends, `"shape"` (the default: the calls
//! the road kit's finder suggests from each road's shape) or `"none"` (silent between a stage's
//! finish and the next stage's start).
//!
//! `face` is the face's number in the stage's own course file. The text comes with the stages' files.
//!
//! A join's entries apply to the join named by `ends` (`finish_start`, `start_finish`,
//! `finish_finish` or `start_start`: the end the first stage is left at, then the end the second is
//! entered at), or, with no `ends`, to the join of the direction named by `direction` (`"forward"`
//! by default: `finish_start`; `"backward"` for the reversed rally: `start_finish`). A join comes at
//! each place the course has its two stages side by side with those ends (a course may take a stage
//! more than once, and each stage goes its own way: `course_joins`), and what the join says is done at each
//! of them (`Course`). Everything is applied after the builder's own rules and
//! is deterministic. A file that does not fit the stage it names is refused with the join and the
//! file's line.

use serde::{Deserialize, Serialize};
use toml::Spanned;

use super::course_joins::{self, Ends, ends_from_word};
use super::join_edit::{self, PlanEdit};
use super::{
    BuildError, Direction,
    course::{self, CourseImage},
};

/// The version of the file's format.
pub const VERSION: u32 = 1;

/// The metres a `ground`, `tree_wall` or `light` entry takes to ease in at the start of its
/// stretch and out at its end.
pub const EASE_SPAN: f64 = 6.0;

/// The metres a `start_line` takes to ease its height away when `over` is not given.
const START_OVER: f64 = 60.0;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct FileText {
    version: Option<u32>,
    /// Whether the roads have calls of their own: `"shape"` (the default) or `"none"`.
    road_calls: Option<RoadCallsText>,
    #[serde(default)]
    join: Vec<Spanned<JoinText>>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct JoinText {
    stages: [u32; 2],
    #[serde(default)]
    direction: DirectionText,
    /// The ends the join leaves the first stage at and enters the second at (`finish_start`):
    /// where it is given the join is that one (the stages driven the ways that make those ends);
    /// where it is not, the ends `direction` makes.
    ends: Option<String>,
    ease: Option<EaseText>,
    #[serde(default)]
    cut: Vec<Spanned<FaceText>>,
    #[serde(default)]
    keep: Vec<Spanned<FaceText>>,
    #[serde(default)]
    run: Vec<Spanned<RunText>>,
    #[serde(default)]
    extend: Vec<Spanned<ExtendText>>,
    #[serde(default)]
    cut_faces: Vec<Spanned<RangeText>>,
    #[serde(default)]
    ground: Vec<Spanned<GroundText>>,
    #[serde(default)]
    tree_wall: Vec<Spanned<TreeWallText>>,
    #[serde(default)]
    light: Vec<Spanned<LightText>>,
    #[serde(default)]
    start_line: Vec<Spanned<StartText>>,
    #[serde(default)]
    hide: Vec<Spanned<join_edit::HideText>>,
    #[serde(default)]
    hide_faces: Vec<Spanned<join_edit::HideFacesText>>,
    #[serde(default)]
    move_corners: Vec<Spanned<join_edit::MoveCornersText>>,
    #[serde(default)]
    knife: Vec<Spanned<join_edit::CutText>>,
    #[serde(default)]
    split: Vec<Spanned<join_edit::SplitText>>,
    #[serde(default)]
    corner: Vec<Spanned<join_edit::CornerText>>,
    #[serde(default)]
    stance: Vec<Spanned<join_edit::StanceText>>,
    #[serde(default)]
    quad: Vec<Spanned<join_edit::QuadText>>,
    #[serde(default)]
    texture: Vec<Spanned<join_edit::TextureText>>,
    #[serde(default)]
    merge: Vec<Spanned<join_edit::MergeText>>,
    #[serde(default)]
    corner_light: Vec<Spanned<join_edit::CornerLightText>>,
    #[serde(default)]
    faces_texture: Vec<Spanned<join_edit::FacesTextureText>>,
    #[serde(default)]
    faces_switches: Vec<Spanned<join_edit::FacesSwitchesText>>,
    #[serde(default)]
    faces_over: Vec<Spanned<join_edit::FacesOverText>>,
    #[serde(default)]
    faces_look: Vec<Spanned<join_edit::FacesLookText>>,
    #[serde(default)]
    corner_opacity: Vec<Spanned<join_edit::CornerLightText>>,
    #[serde(default)]
    corner_lamp: Vec<Spanned<join_edit::CornerLightText>>,
    #[serde(default)]
    object: Vec<Spanned<ObjectText>>,
    #[serde(default)]
    lay: Vec<Spanned<join_edit::LayText>>,
    #[serde(default)]
    sculpt: Vec<Spanned<join_edit::SculptText>>,
    #[serde(default)]
    texture_add: Vec<Spanned<join_edit::TextureAddText>>,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum RoadCallsText {
    Shape,
    None,
}

#[derive(Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum DirectionText {
    #[default]
    Forward,
    Backward,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct EaseText {
    from: Option<f64>,
    to: Option<f64>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct FaceText {
    stage: u32,
    face: usize,
    kind: u8,
}

#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SideText {
    Left,
    Right,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum PictureText {
    Named(String),
    Texture(u8),
}

/// A `run` entry.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RunText {
    pub stage: u32,
    pub side: SideText,
    pub from: f64,
    pub to: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<PictureText>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct ExtendText {
    stage: u32,
    side: SideText,
    length: f64,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct RangeText {
    stage: u32,
    first: usize,
    last: usize,
    kind: u8,
}

/// A `ground` entry.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GroundText {
    pub stage: u32,
    pub side: SideText,
    pub from: f64,
    pub to: f64,
    #[serde(default)]
    pub widen: f64,
    #[serde(default)]
    pub lower: f64,
}

/// A `tree_wall` entry.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TreeWallText {
    pub stage: u32,
    pub side: SideText,
    pub from: f64,
    pub to: f64,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,
}

/// A `light` entry.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LightText {
    pub stage: u32,
    pub side: SideText,
    pub from: f64,
    pub to: f64,
    pub value: u8,
}

/// The most pictures an `object` entry puts in the picture lists.
pub const MOST_SKINS: usize = 32;
/// How far from the origin an `object` stands, in metres (a point is 16.16 fixed point).
pub const MOST_OBJECT_PLACE: f64 = 30_000.0;
/// The highest object kind a model file's name can hold, and the highest picture a texture place can.
const MOST_OBJECT_KIND: u32 = 9999;
const LAST_PICTURE: u32 = 0xF9F;
/// The texture kinds whose pictures a stage's lists give (the first, second and third list).
pub const SKIN_KINDS: [std::ops::Range<u32>; 3] = [0..0x34, 0x40..0x70, 0x80..0x87];

/// An `object` entry: an object of any kind of the game put on the finished course.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ObjectText {
    /// The object kind (which model).
    pub kind: u32,
    /// Where it stands in the finished course, in metres (x, y up, z): on the ground under it.
    pub at: [f64; 3],
    /// The way it is turned, in degrees.
    #[serde(default)]
    pub turn: f64,
    /// The record of an object of this kind standing in a stage, 64 bytes in hexadecimal: the
    /// builder sets its slot, place, turn and ground. Left out: the record of one of the kind in
    /// the course, or a plain one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
    /// Pictures the object is drawn with, as (texture kind, picture): put in the places of the
    /// first stage's picture lists that it leaves empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skins: Vec<[u32; 2]>,
    /// Pictures the model names outright (`TXnnnn`), loaded with the course when it does not
    /// load them already.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<u32>,
}

impl ObjectText {
    /// Whether the entry is one the builder can place. Refused with the reason.
    pub fn check(&self) -> Result<(), String> {
        if !(1..=MOST_OBJECT_KIND).contains(&self.kind) {
            return Err(format!("object kind {} is none the game has", self.kind));
        }
        if self
            .at
            .iter()
            .any(|v| !v.is_finite() || v.abs() > MOST_OBJECT_PLACE)
            || !self.turn.is_finite()
        {
            return Err(
                "an object stands at a place or turns by an angle that is no number".into(),
            );
        }
        if self.record.is_some() && self.record_bytes().is_none() {
            return Err("an object's record is 128 hexadecimal digits".into());
        }
        if self.skins.len() > MOST_SKINS {
            return Err(format!("an object has at most {MOST_SKINS} pictures"));
        }
        if self.pictures.len() > MOST_SKINS
            || self
                .pictures
                .iter()
                .any(|p| !(1..=LAST_PICTURE).contains(p))
        {
            return Err(format!(
                "an object has at most {MOST_SKINS} pictures, numbered 1 to {LAST_PICTURE}"
            ));
        }
        for &[kind, picture] in &self.skins {
            if !SKIN_KINDS.iter().any(|r| r.contains(&kind))
                || !(1..=LAST_PICTURE).contains(&picture)
            {
                return Err(format!(
                    "an object's picture {picture} for texture kind {kind} is none the game has a place for"
                ));
            }
        }
        Ok(())
    }

    /// The record's bytes, if there is a record and it is well made.
    pub fn record_bytes(&self) -> Option<[u8; course::FACE]> {
        let text = self.record.as_deref()?;
        if text.len() != 2 * course::FACE || !text.is_ascii() {
            return None;
        }
        rc2k_program::hex::hex_to_array(text)
    }

    /// The turn as a record's byte (a full turn is 256).
    pub fn yaw(&self) -> u8 {
        (self.turn.rem_euclid(360.0) / 360.0 * 256.0).round() as i64 as u8
    }
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct StartText {
    stage: u32,
    #[serde(default)]
    heading: f64,
    #[serde(default)]
    height: f64,
    over: Option<f64>,
}

/// The picture of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The stage's own barrier at the join.
    Barrier,
    /// The stage's wall.
    Wall,
    /// The stage's ground.
    Terrain,
    /// A texture number of the stage's own table.
    Texture(u8),
}

/// A wall or fence run laid beside a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Whether the run is at the road's first end (the earlier stage's finish) or its last (the
    /// later stage's start); `from` and `to` are metres from that end.
    pub at_first_end: bool,
    pub left: bool,
    pub from: f64,
    pub to: f64,
    pub height: Option<f64>,
    pub distance: Option<f64>,
    pub picture: Picture,
    /// The stage whose table a numbered picture belongs to.
    pub stage: u32,
}

/// A stretch of the road beside one side, in metres along the road from one of its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Whether the metres count from the road's first end (the earlier stage's finish) or from its
    /// last (the later stage's start, backwards).
    pub at_first_end: bool,
    pub left: bool,
    pub from: f64,
    pub to: f64,
}

/// The ease of 0 to 1 over `t` of 0 to 1.
fn eased(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Span {
    /// The stretch as metres from the road's first end, on a road `total` metres long.
    pub fn along(&self, total: f64) -> (f64, f64) {
        if self.at_first_end {
            (self.from, self.to)
        } else {
            (total - self.to, total - self.from)
        }
    }

    /// How much of its change the stretch has at `along` metres from the road's first end: 0
    /// outside it, easing up to 1 over `EASE_SPAN` metres from either of its ends.
    pub fn weight(&self, total: f64, along: f64) -> f64 {
        let (from, to) = self.along(total);
        if along <= from || along >= to {
            return 0.0;
        }
        let ramp = EASE_SPAN.min((to - from) / 2.0);
        eased((along - from) / ramp).min(eased((to - along) / ramp))
    }

    /// Whether the stretch holds `along` (metres from the road's first end) and lies on the side.
    pub fn holds(&self, total: f64, along: f64, left: bool) -> bool {
        let (from, to) = self.along(total);
        self.left == left && along >= from && along < to
    }
}

/// Which of the road's trees a `tree_wall` entry dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallPart {
    Wall,
    Backdrop,
    Both,
}

/// What a `tree_wall` entry does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallAction {
    /// Leaves out the part.
    Drop(WallPart),
    /// Stands the wall, with its backdrops, this far from the road's middle.
    Move(f64),
}

/// The correction of the road's land beside a stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundFix {
    pub span: Span,
    pub widen: f64,
    pub lower: f64,
}

/// The correction of the road's tree wall beside a stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallFix {
    pub span: Span,
    pub action: WallAction,
}

/// The land's light along a stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightFix {
    pub span: Span,
    pub value: u8,
}

/// The shift of the road's line at one end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartFix {
    pub at_first_end: bool,
    /// Radians added to the heading there.
    pub heading: f64,
    /// Metres added to the level there.
    pub height: f64,
    /// The metres over which the height eases away.
    pub over: f64,
}

/// What the file corrects of one road, beyond the stages' faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fixes {
    pub ground: Vec<GroundFix>,
    pub walls: Vec<WallFix>,
    pub lights: Vec<LightFix>,
    pub starts: Vec<StartFix>,
}

impl Fixes {
    /// The land's extra width and its lowering on a side at `along` metres from the road's first end.
    pub fn land(&self, total: f64, along: f64, left: bool) -> (f64, f64) {
        self.ground
            .iter()
            .filter(|g| g.span.left == left)
            .fold((0.0, 0.0), |(widen, lower), g| {
                let w = g.span.weight(total, along);
                (widen + g.widen * w, lower + g.lower * w)
            })
    }

    /// The wall's moved distance from the road's middle on a side at `along`, and how far (0 to 1)
    /// the move has come, of the last entry that holds there.
    pub fn moved_wall(&self, total: f64, along: f64, left: bool) -> Option<(f64, f64)> {
        self.walls
            .iter()
            .filter(|f| f.span.left == left)
            .filter_map(|f| match f.action {
                WallAction::Move(distance) => {
                    Some((distance, f.span.weight(total, along))).filter(|m| m.1 > 0.0)
                }
                WallAction::Drop(_) => None,
            })
            .next_back()
    }

    /// Whether a wall's (or its backdrop's) face on a side at `along` is dropped.
    pub fn dropped(&self, total: f64, along: f64, left: bool, backdrop: bool) -> bool {
        self.walls.iter().any(|f| match f.action {
            WallAction::Drop(part) => {
                f.span.holds(total, along, left)
                    && match part {
                        WallPart::Both => true,
                        WallPart::Wall => !backdrop,
                        WallPart::Backdrop => backdrop,
                    }
            }
            WallAction::Move(_) => false,
        })
    }

    /// The light the land of a side is set to at `along` where an entry holds, and the share
    /// (0 to 1) of the set light in the result.
    pub fn light(&self, total: f64, along: f64, left: bool) -> Option<(u8, f64)> {
        self.lights
            .iter()
            .filter(|f| f.span.left == left)
            .filter_map(|f| Some((f.value, f.span.weight(total, along))).filter(|m| m.1 > 0.0))
            .next_back()
    }

    /// The heading added at an end of the road (radians).
    pub fn heading(&self, first: bool) -> f64 {
        self.starts
            .iter()
            .filter(|s| s.at_first_end == first)
            .map(|s| s.heading)
            .sum()
    }

    /// The level added at `along` metres from the road's first end on a road `total` long.
    pub fn level(&self, total: f64, along: f64) -> f64 {
        self.starts
            .iter()
            .map(|s| {
                let metres = if s.at_first_end { along } else { total - along };
                s.height * (1.0 - eased(metres / s.over))
            })
            .sum()
    }
}

/// What one join takes from the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JoinPlan {
    /// The metres of easing at the road's first and last end.
    pub ease: [Option<f64>; 2],
    pub runs: Vec<Run>,
    pub fixes: Fixes,
}

/// What the file does to the rally being built.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Stage faces to take away: (stage index in the rally, face).
    pub cut: Vec<(usize, usize)>,
    /// Stage faces to keep.
    pub keep: Vec<(usize, usize)>,
    /// Per road (road `i` runs from stage `i` to `i + 1`).
    pub roads: Vec<JoinPlan>,
    /// The edits of the finished course's faces (`join_edit`), in the file's order.
    pub edits: Vec<PlanEdit>,
    /// The objects put on the finished course, in the file's order.
    pub objects: Vec<ObjectText>,
    /// The line of the file each object is at.
    pub object_lines: Vec<usize>,
    /// Whether the roads have calls of their own.
    pub road_calls: super::RoadCallsChoice,
}

/// The ends a join names with `ends`, if it does. Refused: words that are not a pair of ends, or
/// ends together with a `direction`.
fn join_ends(join: &JoinText) -> Result<Option<Ends>, String> {
    let Some(text) = &join.ends else {
        return Ok(None);
    };
    if join.direction != DirectionText::Forward {
        return Err("a join has `ends` or a `direction`, not both".to_owned());
    }
    ends_from_word(text).map(Some).ok_or_else(|| {
        format!("`ends` {text:?} is none of finish_start, start_finish, finish_finish, start_start")
    })
}

/// The stages of the course a joins file is read for, in the order driven.
#[derive(Clone, Debug)]
pub struct Course {
    /// Each stage's tag (`course_joins::tags_of`): what its faces' origins name it by.
    pub tags: Vec<u32>,
    /// The way each stage is driven.
    pub ways: Vec<Direction>,
    /// For each join (join `n` is between stages `n` and `n + 1`): how far the join lies from the
    /// first place in the course that is the same join, in metres (x, up, z), for what the file
    /// names by a place of the course (`layout::shifts_of`).
    pub shifts: Vec<[f64; 3]>,
}

/// The line of a span's start (from 1).
fn line_of(source: &str, at: usize) -> usize {
    1 + source[..at.min(source.len())].matches('\n').count()
}

/// Reads `source` and finds what it asks of a course (the stages of `course`, in the order built)
/// whose images are `images`. Joins of other courses are left alone; one of this course that does
/// not fit is refused. A join the file names (by its two stages and its ends) is done at each
/// place the course has it.
pub fn plan(source: &str, images: &[CourseImage], course: &Course) -> Result<Plan, BuildError> {
    let file: FileText =
        toml::from_str(source).map_err(|e| BuildError::new(format!("the joins file: {e}")))?;
    if let Some(version) = file.version.filter(|&v| v != VERSION) {
        return Err(BuildError::new(format!(
            "the joins file is of version {version}; this game reads version {VERSION}"
        )));
    }
    let numbers = &course.tags;
    let ids: Vec<u32> = numbers
        .iter()
        .map(|&n| course_joins::identity_of(n))
        .collect();
    let course_joins = course_joins::joins_of(&ids, &course.ways);
    let mut out = Plan {
        roads: vec![JoinPlan::default(); numbers.len().saturating_sub(1)],
        road_calls: match file.road_calls {
            None | Some(RoadCallsText::Shape) => super::RoadCallsChoice::Shape,
            Some(RoadCallsText::None) => super::RoadCallsChoice::None,
        },
        ..Plan::default()
    };
    for join in &file.join {
        let line = line_of(source, join.span().start);
        let here = format!(
            "the joins file, join {:?} at line {line}",
            join.get_ref().stages
        );
        let join = join.get_ref();
        let [a, b] = join.stages;
        let wanted = join_ends(join)
            .map_err(|why| BuildError::new(format!("{here}: {why}")))?
            .unwrap_or_else(|| {
                course_joins::plain_ends(match join.direction {
                    DirectionText::Forward => Direction::Forward,
                    DirectionText::Backward => Direction::Backward,
                })
            });
        if !ids.contains(&a) || !ids.contains(&b) {
            // The file serves every course: a join whose stages are not both in this one is
            // another course's (a course may take stage `a` and not the stage after it in the
            // file's rally).
            continue;
        }
        let places: Vec<usize> = course_joins
            .iter()
            .enumerate()
            .filter(|(_, j)| j.stages == [a, b])
            .map(|(n, _)| n)
            .collect();
        if places.is_empty() {
            // Both stages are here but not side by side: a mistake.
            return Err(BuildError::new(format!(
                "{here}: stages {a} and {b} are not neighbours in this rally"
            )));
        }
        for first in places
            .into_iter()
            .filter(|&n| course_joins[n].ends == wanted)
        {
            let Some(&shift) = course.shifts.get(first) else {
                return Err(BuildError::new(format!(
                    "{here}: the course has no shift for its join {}: the builder's own list is short",
                    first + 1
                )));
            };
            let at = |n: u32, what: &str, l: usize| -> Result<usize, BuildError> {
                // A stage is named by its own number or by its tag (the editor names the faces of a
                // stage that comes again by the tag its faces carry there).
                let n = course_joins::identity_of(n);
                if n == a {
                    Ok(first)
                } else if n == b {
                    Ok(first + 1)
                } else {
                    Err(BuildError::new(format!(
                        "{here}: {what} at line {l} names stage {n}, which is not one of the join's"
                    )))
                }
            };
            let road = &mut out.roads[first];
            if let Some(ease) = &join.ease {
                for (k, v) in [ease.from, ease.to].into_iter().enumerate() {
                    if let Some(v) = v {
                        if !(1.0..=400.0).contains(&v) {
                            return Err(BuildError::new(format!(
                                "{here}: an ease of {v} m is outside 1 to 400"
                            )));
                        }
                        road.ease[k] = Some(v);
                    }
                }
            }
            let faces = |list: &[Spanned<FaceText>],
                         what: &str|
             -> Result<Vec<(usize, usize)>, BuildError> {
                list.iter()
                .map(|f| {
                    let l = line_of(source, f.span().start);
                    let f = f.get_ref();
                    let stage = at(f.stage, what, l)?;
                    let index = u32::try_from(f.face)
                        .ok()
                        .and_then(|n| images[stage].face_from(numbers[stage], n))
                        .ok_or_else(|| {
                            BuildError::new(format!(
                                "{here}: {what} at line {l}: stage {} has no face {}",
                                f.stage, f.face
                            ))
                        })?;
                    let face = &images[stage].faces[index];
                    if face[1] != f.kind {
                        return Err(BuildError::new(format!(
                            "{here}: {what} at line {l}: face {} of stage {} is of kind {}, not {}",
                            f.face, f.stage, face[1], f.kind
                        )));
                    }
                    Ok((stage, index))
                })
                .collect()
            };
            out.cut.extend(faces(&join.cut, "a cut")?);
            out.keep.extend(faces(&join.keep, "a keep")?);
            let run = |stage: u32,
                       l: usize,
                       side: SideText,
                       from: f64,
                       to: f64|
             -> Result<(bool, bool), BuildError> {
                let s = at(stage, "a run", l)?;
                if !(from >= 0.0 && to > from && to <= 2000.0) {
                    return Err(BuildError::new(format!(
                        "{here}: a run at line {l} from {from} to {to} m is not a stretch of 0 to 2000 m"
                    )));
                }
                Ok((s == first, side == SideText::Left))
            };
            for r in &join.run {
                let l = line_of(source, r.span().start);
                let r = r.get_ref();
                let (at_first_end, left) = run(r.stage, l, r.side, r.from, r.to)?;
                let picture = match &r.picture {
                    None => Picture::Barrier,
                    Some(PictureText::Texture(t)) => Picture::Texture(*t),
                    Some(PictureText::Named(n)) => match n.as_str() {
                        "barrier" => Picture::Barrier,
                        "wall" => Picture::Wall,
                        "terrain" => Picture::Terrain,
                        other => {
                            return Err(BuildError::new(format!(
                                "{here}: a run at line {l}: picture {other:?} is not barrier, wall, terrain or a texture number"
                            )));
                        }
                    },
                };
                if r.height.is_some_and(|h| !(0.2..=40.0).contains(&h))
                    || r.distance.is_some_and(|d| !(1.0..=200.0).contains(&d))
                {
                    return Err(BuildError::new(format!(
                        "{here}: a run at line {l} has a height outside 0.2 to 40 m or a distance outside 1 to 200 m"
                    )));
                }
                road.runs.push(Run {
                    at_first_end,
                    left,
                    from: r.from,
                    to: r.to,
                    height: r.height,
                    distance: r.distance,
                    picture,
                    stage: r.stage,
                });
            }
            for e in &join.extend {
                let l = line_of(source, e.span().start);
                let e = e.get_ref();
                let (at_first_end, left) = run(e.stage, l, e.side, 0.0, e.length)?;
                road.runs.push(Run {
                    at_first_end,
                    left,
                    from: 0.0,
                    to: e.length,
                    height: None,
                    distance: None,
                    picture: Picture::Barrier,
                    stage: e.stage,
                });
            }
            for r in &join.cut_faces {
                let l = line_of(source, r.span().start);
                let r = r.get_ref();
                let stage = at(r.stage, "a cut_faces", l)?;
                if r.last < r.first || r.last - r.first > MOST_RANGE {
                    return Err(BuildError::new(format!(
                        "{here}: a cut_faces at line {l}: faces {} to {} are not a range of at most {} faces",
                        r.first,
                        r.last,
                        MOST_RANGE + 1
                    )));
                }
                let mut found = 0;
                for n in r.first..=r.last {
                    let Some(index) = u32::try_from(n)
                        .ok()
                        .and_then(|n| images[stage].face_from(numbers[stage], n))
                    else {
                        continue;
                    };
                    let kind = images[stage].faces[index][1];
                    if kind != r.kind {
                        return Err(BuildError::new(format!(
                            "{here}: a cut_faces at line {l}: face {n} of stage {} is of kind {kind}, not {}",
                            r.stage, r.kind
                        )));
                    }
                    out.cut.push((stage, index));
                    found += 1;
                }
                if found == 0 {
                    return Err(BuildError::new(format!(
                        "{here}: a cut_faces at line {l}: stage {} has no face from {} to {}",
                        r.stage, r.first, r.last
                    )));
                }
            }
            let span = |stage: u32,
                        what: &str,
                        l: usize,
                        side: SideText,
                        from: f64,
                        to: f64|
             -> Result<Span, BuildError> {
                let (at_first_end, left) = run(stage, l, side, from, to)
                    .map_err(|e| BuildError::new(e.0.replace("a run", what)))?;
                Ok(Span {
                    at_first_end,
                    left,
                    from,
                    to,
                })
            };
            for g in &join.ground {
                let l = line_of(source, g.span().start);
                let g = g.get_ref();
                let span = span(g.stage, "a ground", l, g.side, g.from, g.to)?;
                if !(0.0..=MOST_WIDEN).contains(&g.widen) || g.lower.abs() > MOST_LOWER {
                    return Err(BuildError::new(format!(
                        "{here}: a ground at line {l} widens by {} m or lowers by {} m, outside 0 to {MOST_WIDEN} and -{MOST_LOWER} to {MOST_LOWER}",
                        g.widen, g.lower
                    )));
                }
                road.fixes.ground.push(GroundFix {
                    span,
                    widen: g.widen,
                    lower: g.lower,
                });
            }
            for w in &join.tree_wall {
                let l = line_of(source, w.span().start);
                let w = w.get_ref();
                let span = span(w.stage, "a tree_wall", l, w.side, w.from, w.to)?;
                let action = match (w.action.as_str(), w.distance, w.part.as_deref()) {
                    ("drop", None, None | Some("both")) => WallAction::Drop(WallPart::Both),
                    ("drop", None, Some("wall")) => WallAction::Drop(WallPart::Wall),
                    ("drop", None, Some("backdrop")) => WallAction::Drop(WallPart::Backdrop),
                    ("move", Some(d), None) if (1.0..=200.0).contains(&d) => WallAction::Move(d),
                    _ => {
                        return Err(BuildError::new(format!(
                            "{here}: a tree_wall at line {l} must be action = \"drop\" (with an optional part of \"wall\", \"backdrop\" or \"both\") or action = \"move\" with a distance of 1 to 200 m"
                        )));
                    }
                };
                road.fixes.walls.push(WallFix { span, action });
            }
            for f in &join.light {
                let l = line_of(source, f.span().start);
                let f = f.get_ref();
                let span = span(f.stage, "a light", l, f.side, f.from, f.to)?;
                road.fixes.lights.push(LightFix {
                    span,
                    value: f.value,
                });
            }
            let edit = |line: usize, edit: Result<join_edit::Edit, String>| {
                edit.map(|edit| PlanEdit {
                    road: first,
                    join: [a, b],
                    line,
                    edit: edit.placed([(a, numbers[first]), (b, numbers[first + 1])], shift),
                })
                .map_err(|why| BuildError::new(format!("{here}: an entry at line {line}: {why}")))
            };
            for o in &join.object {
                let l = line_of(source, o.span().start);
                o.get_ref().check().map_err(|why| {
                    BuildError::new(format!("{here}: an object at line {l}: {why}"))
                })?;
                let mut object = o.get_ref().clone();
                for k in 0..3 {
                    object.at[k] += shift[k];
                }
                out.objects.push(object);
                out.object_lines.push(l);
            }
            for h in &join.hide {
                let l = line_of(source, h.span().start);
                out.edits
                    .push(edit(l, h.get_ref().key().map(join_edit::Edit::Hide))?);
            }
            for h in &join.hide_faces {
                let l = line_of(source, h.span().start);
                out.edits.push(edit(l, h.get_ref().edit())?);
            }
            for m in &join.move_corners {
                let l = line_of(source, m.span().start);
                out.edits.push(edit(l, m.get_ref().edit())?);
            }
            for f in &join.split {
                let l = line_of(source, f.span().start);
                out.edits.push(edit(l, f.get_ref().edit())?);
            }
            for c in &join.knife {
                let l = line_of(source, c.span().start);
                out.edits.push(edit(l, c.get_ref().edit())?);
            }
            for c in &join.corner {
                let l = line_of(source, c.span().start);
                out.edits.push(edit(l, c.get_ref().edit())?);
            }
            for c in &join.stance {
                let l = line_of(source, c.span().start);
                out.edits.push(edit(l, c.get_ref().edit())?);
            }
            for q in &join.quad {
                let l = line_of(source, q.span().start);
                out.edits.push(edit(l, q.get_ref().edit())?);
            }
            for t in &join.texture {
                let l = line_of(source, t.span().start);
                out.edits.push(edit(l, t.get_ref().edit())?);
            }
            for m in &join.merge {
                let l = line_of(source, m.span().start);
                out.edits.push(edit(l, m.get_ref().edit())?);
            }
            for c in &join.corner_light {
                let l = line_of(source, c.span().start);
                out.edits.push(edit(l, c.get_ref().edit())?);
            }
            for t in &join.faces_texture {
                let l = line_of(source, t.span().start);
                out.edits.push(edit(l, t.get_ref().edit())?);
            }
            for f in &join.faces_switches {
                let l = line_of(source, f.span().start);
                out.edits.push(edit(l, f.get_ref().edit())?);
            }
            for o in &join.faces_over {
                let l = line_of(source, o.span().start);
                out.edits.push(edit(l, o.get_ref().edit())?);
            }
            for f in &join.faces_look {
                let l = line_of(source, f.span().start);
                out.edits.push(edit(l, f.get_ref().edit())?);
            }
            for c in &join.corner_opacity {
                let l = line_of(source, c.span().start);
                out.edits.push(edit(l, c.get_ref().opacity_edit())?);
            }
            for c in &join.corner_lamp {
                let l = line_of(source, c.span().start);
                out.edits.push(edit(l, c.get_ref().lamp_edit())?);
            }
            for t in &join.lay {
                let l = line_of(source, t.span().start);
                out.edits.push(edit(l, t.get_ref().edit())?);
            }
            for t in &join.sculpt {
                let l = line_of(source, t.span().start);
                out.edits.push(edit(l, t.get_ref().edit())?);
            }
            for t in &join.texture_add {
                let l = line_of(source, t.span().start);
                out.edits.push(edit(l, t.get_ref().edit())?);
            }
            for s in &join.start_line {
                let l = line_of(source, s.span().start);
                let s = s.get_ref();
                let stage = at(s.stage, "a start_line", l)?;
                let over = s.over.unwrap_or(START_OVER);
                if s.heading.abs() > MOST_HEADING
                    || s.height.abs() > MOST_HEIGHT
                    || !(1.0..=400.0).contains(&over)
                {
                    return Err(BuildError::new(format!(
                        "{here}: a start_line at line {l} is outside a heading of -{MOST_HEADING} to {MOST_HEADING} degrees, a height of -{MOST_HEIGHT} to {MOST_HEIGHT} m or an over of 1 to 400 m"
                    )));
                }
                road.fixes.starts.push(StartFix {
                    at_first_end: stage == first,
                    heading: s.heading.to_radians(),
                    height: s.height,
                    over,
                });
            }
        }
        // A join met at many places of a course lays its objects and edits at each of them.
        if out.objects.len() > MOST_OBJECTS || out.edits.len() > MOST_EDITS {
            return Err(BuildError::new(format!(
                "{here}: with the places it is met at, the course has {} objects and {} edits, more than the {MOST_OBJECTS} and {MOST_EDITS} a build takes",
                out.objects.len(),
                out.edits.len()
            )));
        }
    }
    // The edits are applied in the file's order, whatever their kinds: each was made in the course
    // the edits before it left, and names its faces as they were then (a face the builder made by
    // its centre and its picture, which a move, a merge or a change of texture before it changed).
    // The sort is stable, so a join met at several places keeps its places' order for each line.
    out.edits.sort_by_key(|e| e.line);
    Ok(out)
}

/// The most objects a build lays, with a join's objects counted once for each place it is met at.
pub const MOST_OBJECTS: usize = 8192;
/// The most edits a build applies, counted the same way.
pub const MOST_EDITS: usize = 32_768;
/// The most faces a `cut_faces` range holds, less one.
const MOST_RANGE: usize = 999;
/// The most metres a `ground` entry widens the land by.
const MOST_WIDEN: f64 = 60.0;
/// The most metres a `ground` entry lowers (or raises) the land by.
const MOST_LOWER: f64 = 20.0;
/// The most degrees a `start_line` entry turns the road's end by.
const MOST_HEADING: f64 = 30.0;
/// The most metres a `start_line` entry moves the road's end up or down.
const MOST_HEIGHT: f64 = 20.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::tests::straight;

    fn kind_of(image: &CourseImage, face: usize) -> u8 {
        image.faces[face][1]
    }

    #[test]
    fn a_stretch_counts_from_either_end_and_eases_in_and_out() {
        let span = |at_first_end| Span {
            at_first_end,
            left: true,
            from: 10.0,
            to: 50.0,
        };
        // On a road 300 m long: from the first end 10 to 50, from the last 250 to 290.
        assert_eq!(span(true).along(300.0), (10.0, 50.0));
        assert_eq!(span(false).along(300.0), (250.0, 290.0));
        let first = span(true);
        assert_eq!(first.weight(300.0, 5.0), 0.0);
        assert_eq!(first.weight(300.0, 60.0), 0.0);
        assert!(first.weight(300.0, 11.0) < 0.1);
        assert_eq!(first.weight(300.0, 30.0), 1.0);
        assert!(first.weight(300.0, 49.0) < 0.1);
        assert!(first.holds(300.0, 10.0, true) && !first.holds(300.0, 50.0, true));
        assert!(!first.holds(300.0, 20.0, false));
    }

    #[test]
    fn the_fixes_add_up_where_their_stretches_meet() {
        let ground = |from, to, widen| GroundFix {
            span: Span {
                at_first_end: true,
                left: true,
                from,
                to,
            },
            widen,
            lower: widen / 2.0,
        };
        let fixes = Fixes {
            ground: vec![ground(0.0, 100.0, 4.0), ground(20.0, 100.0, 2.0)],
            starts: vec![StartFix {
                at_first_end: false,
                heading: 0.1,
                height: 3.0,
                over: 60.0,
            }],
            lights: vec![LightFix {
                span: Span {
                    at_first_end: true,
                    left: false,
                    from: 0.0,
                    to: 100.0,
                },
                value: 40,
            }],
            ..Fixes::default()
        };
        assert_eq!(fixes.land(300.0, 50.0, true), (6.0, 3.0));
        assert_eq!(fixes.land(300.0, 50.0, false), (0.0, 0.0));
        assert_eq!(fixes.land(300.0, 150.0, true), (0.0, 0.0));
        // The last end's start line: all of the height at the end, none past `over` metres.
        assert_eq!(fixes.level(300.0, 300.0), 3.0);
        assert_eq!(fixes.level(300.0, 100.0), 0.0);
        assert!((fixes.level(300.0, 270.0) - 1.5).abs() < 1e-9);
        assert_eq!((fixes.heading(true), fixes.heading(false)), (0.0, 0.1));
        assert_eq!(fixes.light(300.0, 50.0, false), Some((40, 1.0)));
        assert_eq!(fixes.light(300.0, 50.0, true), None);
        assert_eq!(fixes.light(300.0, 200.0, false), None);
    }

    /// The images of a course of the stages `ids` (41 and 42 over again), each tagged as the
    /// builder tags them.
    fn course_images(ids: &[u32]) -> (Vec<CourseImage>, Vec<u32>) {
        let tags = crate::course_joins::tags_of(ids);
        let images = tags
            .iter()
            .map(|&tag| {
                let mut image = straight(300, 0, 0);
                image.tag_origin(tag);
                image
            })
            .collect();
        (images, tags)
    }

    #[test]
    fn a_join_that_occurs_again_is_done_at_each_place_with_its_stages_tags_and_places_shifted() {
        use crate::join_edit::{Edit, FaceKey};
        let (images, tags) = course_images(&[41, 42, 41, 42]);
        let course = Course {
            tags,
            ways: vec![Direction::Forward; 4],
            shifts: vec![[0.0; 3], [0.0; 3], [64.0, 3.0, -32.0]],
        };
        let kind = kind_of(&images[0], 3);
        let text = format!(
            "[[join]]\nstages = [41, 42]\n\
             [[join.hide]]\nstage = 41\nface = 3\nkind = {kind}\n\
             [[join.hide]]\ncentre = [10.0, 5.0, 20.0]\nkind = 3\n"
        );
        let plan = plan(&text, &images, &course).unwrap();
        // 41 -> 42 occurs at the first place and at the third: two edits at each, in the file's
        // order (each entry at the first place, then at the third).
        let roads: Vec<usize> = plan.edits.iter().map(|e| e.road).collect();
        assert_eq!(roads, [0, 2, 0, 2]);
        let stage_of = |n: usize| match &plan.edits[n].edit {
            Edit::Hide(FaceKey::Stage { stage, .. }) => *stage,
            other => panic!("{other:?}"),
        };
        assert_eq!((stage_of(0), stage_of(1)), (41, 1041));
        let centre_of = |n: usize| match &plan.edits[n].edit {
            Edit::Hide(FaceKey::Centre { at, .. }) => *at,
            other => panic!("{other:?}"),
        };
        assert_eq!(centre_of(2), [10.0, 5.0, 20.0]);
        assert_eq!(centre_of(3), [74.0, 8.0, -12.0]);
        // The second join, 42 -> 41, is not this one.
        assert!(plan.edits.iter().all(|e| e.join == [41, 42]));
    }

    #[test]
    fn a_join_is_named_by_its_ends_and_a_file_that_names_none_means_the_ends_of_its_direction() {
        let (images, tags) = course_images(&[41, 42, 41, 42]);
        let ways = vec![
            Direction::Forward,
            Direction::Forward,
            Direction::Backward,
            Direction::Forward,
        ];
        let course = Course {
            tags,
            ways,
            shifts: vec![[0.0; 3]; 3],
        };
        let roads = |text: &str| -> Vec<usize> {
            let text = format!(
                "[[join]]\nstages = [41, 42]\n{text}[[join.hide]]\nstage = 41\nface = 3\nkind = {}\n",
                kind_of(&images[0], 3)
            );
            plan(&text, &images, &course)
                .unwrap()
                .edits
                .iter()
                .map(|e| e.road)
                .collect()
        };
        // 41 finish -> 42 start is the first join; 41 start -> 42 start the third.
        assert_eq!(roads(""), [0]);
        assert_eq!(roads("ends = \"finish_start\"\n"), [0]);
        assert_eq!(roads("ends = \"start_start\"\n"), [2]);
        assert_eq!(roads("ends = \"start_finish\"\n"), Vec::<usize>::new());
        assert_eq!(roads("direction = \"backward\"\n"), Vec::<usize>::new());
        // Not both.
        let both =
            "[[join]]\nstages = [41, 42]\nends = \"start_start\"\ndirection = \"backward\"\n";
        assert!(plan(both, &images, &course).is_err());
        let wrong = "[[join]]\nstages = [41, 42]\nends = \"middle_start\"\n";
        let e = plan(wrong, &images, &course).unwrap_err();
        assert!(e.0.contains("finish_start"), "{e}");
    }
}
