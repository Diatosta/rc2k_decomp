//! The objects of the game for the stage editors' New object tool: which kinds of object the game's
//! stages stand on their courses (each with a copy of a marker record to put another by, and the
//! pictures the stage it is from draws it with), a model's shape read from its file, a small
//! picture of a model, and the plan of putting one on a stage: which slot of the stage's table of
//! objects it takes, and the table's slots and picture places that must be set for the stage to
//! draw it.
//!
//! A stage's table (`localdat`) names the kind each of its object slots holds, and its markers name
//! a slot. A model's faces name pictures by a texture kind, and the stage's picture lists give each
//! kind its picture, so what an object looks like is the model and the stage's pictures together.
//! Putting an object of another stage's kind in a stage takes a slot for the kind and fills the
//! places of the picture lists the model names that the stage leaves empty, with the pictures of
//! the stage the object is from; a place the stage has a picture in keeps it (the object is
//! drawn in that stage's look).

use super::EditError;
use super::image::{CourseImage, FACE, FaceBytes, Point, is_drawn};
use super::look::{
    AddedFace, OBJECT_LEAN, OBJECT_LEAN_HEADING, OBJECT_SHIFT, OBJECT_SIZE, OBJECT_YAW, is_object,
};
use crate::gfx::big_picture::BigPicture;
use crate::math::portable;
use crate::race::extended_course::{Extras, OBJECT_SLOTS, SKIN_KINDS};
use crate::race::stage_files::StagePrefsFile;
use crate::race::stage_objects::FIXED_PICTURES;
use std::collections::BTreeMap;

/// The most points, faces and bytes a model file has.
const MOST_PARTS: usize = 0x1000;
const MOST_MODEL_BYTES: usize = 0x4_0000;
/// The most corners a face of a model has.
const MOST_CORNERS: usize = 64;
/// The kinds of the cars (the files of another folder): they are modelled lying along another axis
/// and turned when the game loads them.
const TURNED_KINDS: std::ops::Range<u32> = 0x190..0x258;
/// How far the game lowers the points of a turned kind (the cars' kinds), in fixed-point units: the
/// car's models are modelled with their middle where the car's place is, above the ground.
const TURNED_DROP: f32 = 0xB333 as f32;
/// A model's points are in 16.16 fixed point: this many to a metre.
const UNIT: f32 = 65536.0;
/// A face's variants that are drawn in a picture of the model (0 the ordinary look, 1 another that
/// scenery uses alone).
const DRAWN_VARIANTS: [u8; 2] = [0, 1];

/// What the tool needs of one stage of the game to offer its objects.
pub struct StageObjects {
    pub stage: u32,
    /// The stage's settings (its table of objects and its picture lists).
    pub prefs: StagePrefsFile,
    /// The records of the objects standing on its course.
    pub markers: Vec<FaceBytes>,
}

/// A stage an object is in, with what it draws the object with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub stage: u32,
    /// The pictures of the stage's picture lists (texture kind, picture), the empty places left out.
    pub pictures: Vec<(u16, u32)>,
}

/// A kind of object the game's stages have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectChoice {
    /// The object kind: which model file.
    pub kind: u32,
    /// The record a new one starts from (`new_record`; its place, turn and ground are replaced).
    pub record: FaceBytes,
    /// The stages that have it, in the order the game numbers them.
    pub sources: Vec<Source>,
}

/// The objects the stages have, one choice a kind (the lowest kinds first). A kind is the one a
/// stage's table gives an object marker's slot; a marker whose slot has no kind is not one. A
/// choice's record is a new one (`new_record`) of the size the game's stages draw the kind at most
/// often (`usual_size`), made from the first of their records.
pub fn catalogue(stages: &[StageObjects]) -> Vec<ObjectChoice> {
    let mut found: BTreeMap<u32, ObjectChoice> = BTreeMap::new();
    let mut sizes: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    for stage in stages {
        let mut pictures: Option<Vec<(u16, u32)>> = None;
        for record in stage.markers.iter().filter(|r| is_object(r)) {
            let Some(kind) = stage.prefs.slot_kind(record[1]).filter(|&k| k != 0) else {
                continue;
            };
            sizes.entry(kind).or_default().push(record[OBJECT_SIZE]);
            let choice = found.entry(kind).or_insert_with(|| ObjectChoice {
                kind,
                record: *record,
                sources: Vec::new(),
            });
            if choice.sources.last().is_none_or(|s| s.stage != stage.stage) {
                let list = pictures.get_or_insert_with(|| picture_places(&stage.prefs));
                choice.sources.push(Source {
                    stage: stage.stage,
                    pictures: list.clone(),
                });
            }
        }
    }
    for (kind, choice) in &mut found {
        let size = sizes.get(kind).map_or(NATURAL_SIZE, |s| usual_size(s));
        choice.record = new_record(&choice.record, size);
    }
    found.into_values().collect()
}

/// The size most of `sizes` (an object kind's records' sizes) have; of equals, the one nearest
/// the model's own size, the smaller of two as near. None: the model's own.
pub fn usual_size(sizes: &[u8]) -> u8 {
    let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
    for &size in sizes {
        *counts.entry(size).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by_key(|&(size, count)| {
            (
                count,
                std::cmp::Reverse(size.abs_diff(NATURAL_SIZE)),
                std::cmp::Reverse(size),
            )
        })
        .map_or(NATURAL_SIZE, |(size, _)| size)
}

/// The folders of the models' files, by the object kinds' ranges: a kind below the first end is in
/// the first folder, and so on (the last folder takes the rest).
const MODEL_FOLDER_ENDS: [u32; 3] = [0x190, 0x258, 0x320];
const MODEL_FOLDERS: [&str; 4] = ["files/a/", "files/b/", "files/g/frnt/", "files/s/extr/"];

/// The game file (as the overlay names it) of the model of object kind `kind`.
pub fn model_file(kind: u32) -> String {
    let folder = MODEL_FOLDER_ENDS
        .iter()
        .position(|&end| kind < end)
        .unwrap_or(MODEL_FOLDER_ENDS.len());
    format!("{}obj{kind:04}.ro3", MODEL_FOLDERS[folder])
}

/// The pictures a stage's lists give the kinds that have a place in them.
pub fn picture_places(prefs: &StagePrefsFile) -> Vec<(u16, u32)> {
    SKIN_KINDS
        .iter()
        .flat_map(Clone::clone)
        .filter_map(|kind| Some((kind, prefs.skin(kind).filter(|&p| p != 0)?)))
        .collect()
}

/// The texture kinds a model's faces name.
pub fn model_words(model: &Model) -> Vec<u16> {
    let mut words: Vec<u16> = model
        .faces
        .iter()
        .filter(|f| f.texture >> PLACE_SHIFT == 0)
        .map(|f| f.texture as u16)
        .collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// The pictures a model's faces name outright (a texture word with the face's flag set is a picture's
/// number, `TXnnnn`, as it is; the other faces take theirs from the stage's lists by texture kind).
pub fn model_pictures(model: &Model) -> Vec<u32> {
    let mut pictures: Vec<u32> = model
        .faces
        .iter()
        .filter(|f| f.texture >> PLACE_SHIFT != 0)
        .map(|f| f.texture & 0xFFFF)
        .collect();
    pictures.sort_unstable();
    pictures.dedup();
    pictures
}

/// The pictures a game model's plain texture words name by their numbers: a word that has no fixed
/// picture and no picture in the lists of the stage that draws the model (`given`: the kinds that
/// stage's lists give a picture) is drawn with the picture of the same number (a lorry's `TX0144`),
/// which the stage must load.
pub fn numbered_pictures(words: &[u16], given: &[(u16, u32)]) -> Vec<u32> {
    words
        .iter()
        .filter(|&&w| {
            !FIXED_PICTURES.iter().any(|&(k, _)| k == usize::from(w))
                && !given.iter().any(|&(k, _)| k == w)
        })
        .map(|&w| u32::from(w))
        .collect()
}

/// The key a thumbnail's picture lookup takes for a face that names picture `number` outright.
pub fn by_picture(number: u32) -> u32 {
    1 << PLACE_SHIFT | number
}

/// Where a texture word's flag is: set, the low half is a picture's number.
const PLACE_SHIFT: u32 = 16;

impl ObjectChoice {
    /// The stage whose pictures draw the object best for a model naming `words`: the one whose
    /// lists give the most of them a picture (the first of equals), with the (kind, picture) pairs
    /// among `words` it gives. The kinds with a fixed picture (the same in every stage) are not
    /// among them.
    pub fn best_source(&self, words: &[u16]) -> Option<(&Source, Vec<(u16, u32)>)> {
        let given = |source: &Source| -> Vec<(u16, u32)> {
            source
                .pictures
                .iter()
                .copied()
                .filter(|(kind, _)| words.contains(kind))
                .collect()
        };
        self.sources
            .iter()
            .map(|source| (source, given(source)))
            .reduce(|best, next| {
                if next.1.len() > best.1.len() {
                    next
                } else {
                    best
                }
            })
    }
}

/// The picture a texture kind has in a stage whose lists give `pictures`: the fixed picture of the
/// kinds that have one, else the list's.
pub fn picture_of(kind: u16, pictures: &[(u16, u32)]) -> Option<u32> {
    FIXED_PICTURES
        .iter()
        .find(|&&(k, _)| k == usize::from(kind))
        .map(|&(_, p)| p)
        .or_else(|| pictures.iter().find(|&&(k, _)| k == kind).map(|&(_, p)| p))
}

/// One face of a model: the texture kind it names and its corners (a point of the model, and the
/// place in the picture in pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelFace {
    /// The texture word: the low half is a texture kind, or, with the bit above it set (`PLACE_SHIFT`),
    /// a picture's number.
    pub texture: u32,
    pub corners: Vec<(usize, [f32; 2])>,
}

/// A model read from its file: the points in metres (y up), and the faces drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub points: Vec<[f32; 3]>,
    pub faces: Vec<ModelFace>,
}

impl Model {
    /// The model in an object file (`kind` tells whether it is one of the turned kinds). Refused: a
    /// file that is not a model (too large, counts past what a model has, faces running past its
    /// end, a corner at a point that is not there).
    pub fn parse(file: &[u8], kind: u32) -> Result<Self, EditError> {
        let bad = |why: &str| EditError::new(format!("an object file {why}"));
        let word = |at: usize| -> Option<u32> {
            Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?))
        };
        if file.len() > MOST_MODEL_BYTES {
            return Err(bad("larger than the game's room for one"));
        }
        let (count, faces) = (
            word(4).ok_or_else(|| bad("cut short"))? as usize,
            word(8).ok_or_else(|| bad("cut short"))? as usize,
        );
        if count > MOST_PARTS || faces > MOST_PARTS {
            return Err(bad("with more points or faces than the game's room"));
        }
        let turned = TURNED_KINDS.contains(&kind);
        let mut points = Vec::with_capacity(count);
        for n in 0..count {
            let at = 0x2C + 12 * n;
            let get = |k: usize| word(at + 4 * k).map(|w| w as i32 as f32 / UNIT);
            let (x, y, z) = (
                get(0).ok_or_else(|| bad("cut short in its points"))?,
                get(1).ok_or_else(|| bad("cut short in its points"))?,
                get(2).ok_or_else(|| bad("cut short in its points"))?,
            );
            // The cars' kinds are modelled lying along another axis and standing higher: the game
            // turns them a quarter and sets them down by the car's drop.
            points.push(if turned {
                [z, y - TURNED_DROP / UNIT, -x]
            } else {
                [x, y, z]
            });
        }
        let mut at = 0x2C + 12 * count;
        let mut out = Vec::new();
        for _ in 0..faces {
            let corners = word(at).ok_or_else(|| bad("cut short in its faces"))? as usize;
            let texture = word(at + 4).ok_or_else(|| bad("cut short in its faces"))?;
            if corners > MOST_CORNERS {
                return Err(bad("with a face of too many corners"));
            }
            let variant = (texture >> 16) as u8;
            let mut face = ModelFace {
                texture: texture & 0x1_FFFF,
                corners: Vec::with_capacity(corners),
            };
            for k in 0..corners {
                let base = at + 0x10 + 0x10 * k;
                let point = word(base).ok_or_else(|| bad("cut short in its faces"))? as usize;
                let (u, v) = (
                    word(base + 4).ok_or_else(|| bad("cut short in its faces"))? as i32,
                    word(base + 8).ok_or_else(|| bad("cut short in its faces"))? as i32,
                );
                if point >= count {
                    return Err(bad("with a corner at a point that is not there"));
                }
                face.corners
                    .push((point, [u as f32 / UNIT, v as f32 / UNIT]));
            }
            at += 0x10 + 0x10 * corners;
            if corners >= 3 && DRAWN_VARIANTS.contains(&variant) {
                out.push(face);
            }
        }
        Ok(Self { points, faces: out })
    }

    /// The model's points as an object of `stance` standing at `at` (the course's fixed point,
    /// `UNIT` to a metre) has them where a race draws it: turned about the vertical, leant, sized
    /// and shifted as `Stance::turn` and `Stance::shift` say.
    pub fn placed(&self, at: [i32; 3], stance: &Stance) -> Vec<[i32; 3]> {
        self.placed_by(at, stance, &stance.turn())
    }

    /// `placed`, for an object of `facing` seen looking along `toward` (any length): one that
    /// turns to the view is turned to it (sized by its stance, its turn and lean left aside).
    pub fn placed_facing(
        &self,
        at: [i32; 3],
        stance: &Stance,
        facing: Facing,
        toward: [f64; 3],
    ) -> Vec<[i32; 3]> {
        let turn = match facing {
            Facing::Stance => None,
            Facing::View => Turn::toward(toward, false),
            Facing::UprightToView => Turn::toward(toward, true),
        };
        match turn {
            Some(turn) => self.placed_by(at, stance, &turn.scaled(stance.scale())),
            None => self.placed(at, stance),
        }
    }

    /// The model's points turned by `turn` and placed at `at` with the stance's shift.
    fn placed_by(&self, at: [i32; 3], stance: &Stance, turn: &Turn) -> Vec<[i32; 3]> {
        let shift = stance.shift.map(i64::from);
        self.points
            .iter()
            .map(|&p| {
                let turned = turn.apply(p);
                std::array::from_fn(|k| {
                    let moved = i64::from(at[k])
                        + shift[k]
                        + (f64::from(turned[k]) * f64::from(UNIT)).round() as i64;
                    moved.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
                })
            })
            .collect()
    }

    /// The least and the most of each coordinate.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut low = [f32::MAX; 3];
        let mut high = [f32::MIN; 3];
        for p in &self.points {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        (low, high)
    }

    /// How much space the model fills as an object of `stance` is drawn, in metres: across and
    /// high (`size` times the stance's scale).
    pub fn drawn_size(&self, stance: &Stance) -> (f32, f32) {
        let (across, high) = self.size();
        (across * stance.scale(), high * stance.scale())
    }

    /// How much space the model fills, in metres: across (the longer way along the ground) and
    /// high.
    pub fn size(&self) -> (f32, f32) {
        let (low, high) = self.bounds();
        ((high[0] - low[0]).max(high[2] - low[2]), high[1] - low[1])
    }
}

/// How a race turns an object's model as it draws it, by the material of its kind (the byte
/// `kind_records::MATERIAL_AT` of the kind's record).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    /// As its record stands it: turned, leant and sized.
    #[default]
    Stance,
    /// Turned whole to the view (a picture always seen face on); its record's turn and lean do not
    /// count, its size does.
    View,
    /// Turned about the vertical to the view (a picture standing upright that turns to the eye).
    UprightToView,
}

/// The materials of the kinds a race turns whole to the view.
const MATERIALS_FACING_THE_VIEW: [u8; 2] = [1, 2];
/// The material of the kinds a race turns about the vertical to the view.
const MATERIAL_TURNING_TO_THE_VIEW: u8 = 5;

impl Facing {
    /// The facing of the kinds of `material`.
    pub fn of_material(material: u8) -> Self {
        if MATERIALS_FACING_THE_VIEW.contains(&material) {
            Self::View
        } else if material == MATERIAL_TURNING_TO_THE_VIEW {
            Self::UprightToView
        } else {
            Self::Stance
        }
    }

    /// Whether the model is drawn as it stands, so that its faces are seen from their drawn side
    /// only from where they face (one turned to the view always shows that side).
    pub fn as_it_stands(self) -> bool {
        self == Self::Stance
    }
}

/// How an object's record stands its model where its point is, as a race draws it: the turn about
/// the vertical, the lean (how far, about a level line of which heading), the size in sixteenths of
/// the model as it is modelled, and the shift from the point (what a knock in a race gives; the
/// game's stages leave it 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stance {
    pub yaw: u8,
    pub lean: u8,
    pub lean_heading: u8,
    pub size: u8,
    pub shift: [i32; 3],
}

/// The size byte of an object drawn as large as its model is modelled.
pub const NATURAL_SIZE: u8 = 16;

impl Stance {
    /// The stance an object's record gives.
    pub fn of(record: &FaceBytes) -> Self {
        let word = |at: usize| {
            i32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
        };
        Self {
            yaw: record[OBJECT_YAW],
            lean: record[OBJECT_LEAN],
            lean_heading: record[OBJECT_LEAN_HEADING],
            size: record[OBJECT_SIZE],
            shift: [
                word(OBJECT_SHIFT),
                word(OBJECT_SHIFT + 4),
                word(OBJECT_SHIFT + 8),
            ],
        }
    }

    /// The same stance turned `yaw` instead.
    pub fn turned(self, yaw: u8) -> Self {
        Self { yaw, ..self }
    }

    /// How many times the model as it is modelled the object is drawn.
    pub fn scale(&self) -> f32 {
        f32::from(self.size) / f32::from(NATURAL_SIZE)
    }

    /// The turn a race gives the model's points (rows, a point times it): turned about the
    /// vertical by the yaw's opposite, then, when it leans, about the vertical by the lean
    /// heading's opposite, about the level x axis by the lean's opposite and back about the vertical
    /// by the lean heading; all times the scale.
    pub fn turn(&self) -> Turn {
        let mut turn = Turn::about_y(-angle(self.yaw));
        if self.lean != 0 {
            let heading = angle(self.lean_heading);
            turn = turn
                .then(&Turn::about_y(-heading))
                .then(&Turn::about_x(-angle(self.lean)))
                .then(&Turn::about_y(heading));
        }
        turn.scaled(self.scale())
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` made one long, if it has a length.
fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (length > f64::EPSILON).then(|| v.map(|c| c / length))
}

/// A record's byte angle (a turn is 256) in radians.
fn angle(byte: u8) -> f32 {
    f32::from(byte) / 256.0 * std::f32::consts::TAU
}

/// A turn of three rows: a point (a row) times it, as the game's matrices turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn([[f32; 3]; 3]);

impl Turn {
    /// About the vertical (y) by `radians`, as the game's turn about y is made.
    fn about_y(radians: f32) -> Self {
        let (s, c) = (portable::sinf(radians), portable::cosf(radians));
        Self([[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]])
    }

    /// About the level x axis by `radians`, as the game's turn about x is made.
    fn about_x(radians: f32) -> Self {
        let (s, c) = (portable::sinf(radians), portable::cosf(radians));
        Self([[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]])
    }

    /// The model's axes laid along a view looking along `toward`: x to the view's right, y up the
    /// view, z along it away from the eye; `upright`: turned about the vertical only (y stays
    /// up). None when `toward` gives no way (nought, or straight up or down while upright).
    fn toward(toward: [f64; 3], upright: bool) -> Option<Self> {
        let along = if upright {
            [toward[0], 0.0, toward[2]]
        } else {
            toward
        };
        let along = unit(along)?;
        // Looking along +z, +x is to the right: the right is up across the way looked.
        let right = unit(cross([0.0, 1.0, 0.0], along)).unwrap_or([1.0, 0.0, 0.0]);
        let up = cross(along, right);
        let row = |v: [f64; 3]| v.map(|c| c as f32);
        Some(Self([row(right), row(up), row(along)]))
    }

    /// This turn, then `next`.
    fn then(&self, next: &Self) -> Self {
        Self(std::array::from_fn(|r| {
            std::array::from_fn(|c| (0..3).map(|k| self.0[r][k] * next.0[k][c]).sum())
        }))
    }

    /// Every cell times `by`.
    fn scaled(&self, by: f32) -> Self {
        Self(self.0.map(|row| row.map(|v| v * by)))
    }

    /// The point `p` turned.
    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|c| (0..3).map(|k| p[k] * self.0[k][c]).sum())
    }
}

/// The record a new object of a kind starts from, made from `like` (a record of an object of the
/// game): standing upright (no lean, as every object put stands), at its point (no shift) and
/// `size` large.
pub fn new_record(like: &FaceBytes, size: u8) -> FaceBytes {
    let mut record = *like;
    record[OBJECT_LEAN] = 0;
    record[OBJECT_LEAN_HEADING] = 0;
    record[OBJECT_SIZE] = size;
    record[OBJECT_SHIFT..OBJECT_SHIFT + 12].fill(0);
    record
}

/// The side of a model's picture.
pub const PICTURE_SIDE: usize = 64;
/// The way the model is turned for its picture (from the front, a little to one side) and the
/// tilt of the view down on it.
const TURN: f32 = 0.6;
const TILT: f32 = 0.35;
/// The share of the picture a model's longest way fills.
const FILL: f32 = 0.9;
/// The colour of a face that has no picture (0xAARRGGBB).
const PLAIN: u32 = 0xFFB4_B4B4;
/// How dark a face turned from the light is (of full).
const LEAST_LIGHT: f32 = 0.55;

/// A small picture of `model` as red, green, blue and alpha bytes, `PICTURE_SIDE` square, seen from
/// a little above and to one side; `picture(kind)` gives the picture a face's texture kind is
/// drawn with (a face with none is left out). Transparent where nothing is drawn.
pub fn render<'a>(model: &Model, picture: impl Fn(u32) -> Option<&'a BigPicture>) -> Vec<u8> {
    let side = PICTURE_SIDE;
    let mut out = vec![0u8; side * side * 4];
    if model.points.is_empty() {
        return out;
    }
    let (sin, cos) = (portable::sinf(TURN), portable::cosf(TURN));
    let (tilt_sin, tilt_cos) = (portable::sinf(TILT), portable::cosf(TILT));
    // Turned about the vertical, then tilted: x right, y up the picture, depth away.
    let view = |p: [f32; 3]| -> [f32; 3] {
        let (x, z) = (p[0] * cos + p[2] * sin, -p[0] * sin + p[2] * cos);
        [
            x,
            p[1] * tilt_cos - z * tilt_sin,
            p[1] * tilt_sin + z * tilt_cos,
        ]
    };
    let seen: Vec<[f32; 3]> = model.points.iter().map(|&p| view(p)).collect();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in &seen {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    let span = (high[0] - low[0]).max(high[1] - low[1]).max(1e-3);
    let scale = side as f32 * FILL / span;
    let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let to_pixel = |p: [f32; 3]| -> [f32; 3] {
        [
            side as f32 / 2.0 + (p[0] - middle[0]) * scale,
            side as f32 / 2.0 - (p[1] - middle[1]) * scale,
            p[2],
        ]
    };
    let mut depth = vec![f32::MAX; side * side];
    for face in &model.faces {
        // A face whose texture kind has no picture is drawn plain grey: the shape still shows.
        let picture = picture(face.texture).filter(|p| p.width != 0 && p.height != 0);
        let corners: Vec<([f32; 3], [f32; 2])> = face
            .corners
            .iter()
            .map(|&(point, uv)| (to_pixel(seen[point]), uv))
            .collect();
        // The light on the face: how much its normal (turned) faces the viewer's right and up.
        let shade = face_shade(
            &face
                .corners
                .iter()
                .map(|&(p, _)| seen[p])
                .collect::<Vec<_>>(),
        );
        for k in 1..corners.len() - 1 {
            fill(
                [corners[0], corners[k], corners[k + 1]],
                picture,
                shade,
                &mut depth,
                &mut out,
            );
        }
    }
    out
}

/// How lit a face of the view's points is: a light from above and the left of the view.
fn face_shade(points: &[[f32; 3]]) -> f32 {
    let [a, b, c] = [points[0], points[1], points[2]];
    let (u, v) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    let light = [-0.4f32, 0.7, -0.6];
    let dot = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / length;
    // A face is lit from either side.
    LEAST_LIGHT + (1.0 - LEAST_LIGHT) * dot.abs().min(1.0)
}

/// One triangle (pixel place and depth, and the place in the picture in pixels of each corner)
/// drawn into the picture where it is nearer than what is there.
fn fill(
    triangle: [([f32; 3], [f32; 2]); 3],
    picture: Option<&BigPicture>,
    shade: f32,
    depth: &mut [f32],
    out: &mut [u8],
) {
    let side = PICTURE_SIDE as i32;
    let [(a, ua), (b, ub), (c, uc)] = triangle;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if area.abs() < 1e-6 {
        return;
    }
    let low = [
        a[0].min(b[0]).min(c[0]).floor().max(0.0) as i32,
        a[1].min(b[1]).min(c[1]).floor().max(0.0) as i32,
    ];
    let high = [
        (a[0].max(b[0]).max(c[0]).ceil() as i32).min(side - 1),
        (a[1].max(b[1]).max(c[1]).ceil() as i32).min(side - 1),
    ];
    // A picture that is not a game picture's size (a replacement) is scaled to by its size.
    let scale = picture.map_or([1.0, 1.0], |p| {
        [p.width as f32 / 256.0, p.height as f32 / 256.0]
    });
    for y in low[1]..=high[1] {
        for x in low[0]..=high[0] {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let w0 = ((b[0] - p[0]) * (c[1] - p[1]) - (c[0] - p[0]) * (b[1] - p[1])) / area;
            let w1 = ((c[0] - p[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (c[1] - p[1])) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
            let at = (y * side + x) as usize;
            if z >= depth[at] {
                continue;
            }
            let u = (w0 * ua[0] + w1 * ub[0] + w2 * uc[0]) * scale[0];
            let v = (w0 * ua[1] + w1 * ub[1] + w2 * uc[1]) * scale[1];
            let texel = match picture {
                Some(picture) => {
                    let (tx, ty) = (
                        (u as i32).clamp(0, picture.width as i32 - 1) as usize,
                        (v as i32).clamp(0, picture.height as i32 - 1) as usize,
                    );
                    picture.pixels[ty * picture.width as usize + tx]
                }
                None => PLAIN,
            };
            if texel >> 24 == 0 {
                continue;
            }
            depth[at] = z;
            let lit = |shift: u32| (((texel >> shift) & 0xFF) as f32 * shade) as u8;
            out[at * 4..at * 4 + 4].copy_from_slice(&[lit(16), lit(8), lit(0), 255]);
        }
    }
}

/// What putting an object on a stage makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectPlan {
    /// The slot of the stage's table the object takes.
    pub slot: u8,
    /// The new point and the object's record.
    pub point: Point,
    pub face: AddedFace,
    /// The slot and the picture places that are set for it (empty when the stage draws the kind).
    pub tables: Extras,
    /// What the player is told about it (the pictures the stage keeps, a slot taken).
    pub notes: Vec<String>,
}

/// The plan of putting an object of `choice` at `at`, on the drawn face `ground`, turned `yaw` (a
/// turn is 256) on the stage `image` is of, whose settings (as they will be, with its edits'
/// tables) are `prefs`. `skins` are the pictures the model needs (`ObjectChoice::best_source`).
/// Refused: a ground that is not a drawn face of the course, and a stage whose table has no slot
/// to give (every one holds a kind that objects stand on the course as).
#[allow(clippy::too_many_arguments)] // the choice's parts, where and how it stands: one plan
pub fn plan(
    image: &CourseImage,
    prefs: &StagePrefsFile,
    choice: &ObjectChoice,
    skins: &[(u16, u32)],
    pictures: &[u32],
    at: Point,
    yaw: u8,
    ground: u32,
) -> Result<ObjectPlan, EditError> {
    if !image.faces.get(ground as usize).is_some_and(is_drawn) {
        return Err(EditError::new(format!(
            "face {ground} is not a drawn face of the course to stand on"
        )));
    }
    let mut tables = Extras::default();
    let mut notes = Vec::new();
    let held = OBJECT_SLOTS
        .clone()
        .find(|&s| prefs.slot_kind(s) == Some(choice.kind));
    let slot = match held {
        Some(slot) => slot,
        None => {
            let slot = free_slot(image, prefs).ok_or_else(|| {
                EditError::new(format!(
                    "the stage's table of objects has {} slots and objects stand on the course as all of them: take away the objects of one kind first",
                    OBJECT_SLOTS.end() - OBJECT_SLOTS.start() + 1
                ))
            })?;
            tables.object_slots.push((slot, choice.kind));
            notes.push(format!(
                "object kind {} takes slot {slot} of the stage's table",
                choice.kind
            ));
            slot
        }
    };
    for &(kind, picture) in skins {
        match prefs.skin(kind) {
            Some(0) => tables.skins.push((kind, picture)),
            Some(have) if have != picture => notes.push(format!(
                "texture kind {kind} stays picture {have} (the stage's own), not picture {picture}"
            )),
            _ => {}
        }
    }
    // The pictures the model names outright are loaded with the stage's.
    let loaded = prefs.pictures();
    for &picture in pictures {
        if !loaded.contains(&picture) && !tables.pictures.contains(&picture) {
            tables.pictures.push(picture);
        }
    }
    let mut record = choice.record;
    debug_assert_eq!(record.len(), FACE);
    record[1] = slot;
    let point = image.points.len() as u32;
    Ok(ObjectPlan {
        slot,
        point: at,
        face: AddedFace::object(&record, point, yaw, ground),
        tables,
        notes,
    })
}

/// A slot of the table no object on the course stands as: the first that holds no kind, else the
/// first of the others.
fn free_slot(image: &CourseImage, prefs: &StagePrefsFile) -> Option<u8> {
    let used = |slot: u8| image.faces.iter().any(|f| is_object(f) && f[1] == slot);
    let free = || OBJECT_SLOTS.clone().filter(|&s| !used(s));
    free()
        .find(|&s| prefs.slot_kind(s) == Some(0))
        .or_else(|| free().next())
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    fn prefs_with(slots: &[(u8, u32)], skins: &[(u16, u32)]) -> StagePrefsFile {
        let mut prefs =
            StagePrefsFile::from_held(&vec![0; crate::race::stage_files::PREFS_SIZE]).unwrap();
        for &(slot, kind) in slots {
            prefs.set_slot_kind(slot, kind).unwrap();
        }
        for &(kind, picture) in skins {
            prefs.put_skin(kind, picture).unwrap();
        }
        prefs
    }

    fn marker(slot: u8) -> FaceBytes {
        let mut record = [0u8; FACE];
        record[0] = 0xFF;
        record[1] = slot;
        record[8] = 77;
        record[OBJECT_SIZE] = NATURAL_SIZE;
        record
    }

    fn objects(stage: u32, slots: &[(u8, u32)], skins: &[(u16, u32)]) -> StageObjects {
        StageObjects {
            stage,
            prefs: prefs_with(slots, skins),
            markers: slots.iter().map(|&(s, _)| marker(s)).collect(),
        }
    }

    #[test]
    fn the_catalogue_has_each_kind_once_with_the_stages_that_have_it() {
        let stages = [
            objects(1, &[(3, 50), (4, 60)], &[(5, 300)]),
            objects(2, &[(9, 50)], &[(5, 310)]),
            // A marker whose slot holds no kind is no object.
            StageObjects {
                stage: 3,
                prefs: prefs_with(&[], &[]),
                markers: vec![marker(6)],
            },
        ];
        let mut stages = stages;
        // Stage 2 draws kind 50 larger, twice, and one of them leaning.
        let mut large = marker(9);
        large[OBJECT_SIZE] = 22;
        stages[1].markers = vec![large, large];
        stages[1].markers[1][OBJECT_LEAN] = 3;
        stages[0].markers[0][OBJECT_LEAN] = 5;
        let all = catalogue(&stages);
        assert_eq!(all.iter().map(|c| c.kind).collect::<Vec<_>>(), [50, 60]);
        assert_eq!(
            all[0].sources.iter().map(|s| s.stage).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(all[0].sources[1].pictures, [(5, 310)]);
        assert_eq!(all[0].record[1], 3);
        // The record a new one starts from is the first one's, at the size most of the kind's
        // are, upright.
        assert_eq!(all[0].record[8], 77);
        assert_eq!(Stance::of(&all[0].record).size, 22);
        assert_eq!(Stance::of(&all[0].record).lean, 0);
        assert_eq!(Stance::of(&all[1].record).size, NATURAL_SIZE);
        // The stage whose lists give the model's kinds the most pictures draws it.
        let (best, given) = all[0].best_source(&[5, 6]).unwrap();
        assert_eq!((best.stage, given), (1, vec![(5, 300)]));
        let (best, _) = all[1].best_source(&[]).unwrap();
        assert_eq!(best.stage, 1);
    }

    #[test]
    fn a_model_is_in_the_folder_its_kind_belongs_to() {
        assert_eq!(model_file(1), "files/a/obj0001.ro3");
        assert_eq!(model_file(0x18F), "files/a/obj0399.ro3");
        assert_eq!(model_file(0x190), "files/b/obj0400.ro3");
        assert_eq!(model_file(700), "files/g/frnt/obj0700.ro3");
        assert_eq!(model_file(800), "files/s/extr/obj0800.ro3");
    }

    #[test]
    fn a_fixed_picture_is_the_same_in_every_stage() {
        let (kind, picture) = FIXED_PICTURES[0];
        assert_eq!(picture_of(kind as u16, &[(kind as u16, 5)]), Some(picture));
        assert_eq!(picture_of(7, &[(7, 5)]), Some(5));
        assert_eq!(picture_of(8, &[(7, 5)]), None);
    }

    #[test]
    fn a_kind_no_list_gives_a_picture_is_drawn_with_the_picture_of_its_number() {
        // A lorry's kind 144 has no picture in the stage's lists and no fixed picture: picture 144.
        assert_eq!(numbered_pictures(&[144], &[]), [144]);
        // A kind the stage's lists give a picture, or with a fixed one, names none.
        assert!(numbered_pictures(&[7], &[(7, 300)]).is_empty());
        assert!(numbered_pictures(&[FIXED_PICTURES[0].0 as u16], &[]).is_empty());
        // A kind the lists have a place for but leave empty is drawn so as well (a house's kind 107).
        assert_eq!(numbered_pictures(&[7, 107], &[(7, 300)]), [107]);
    }

    /// A model file of one quad naming texture kind `texture` (with `variant` in the face's high
    /// word), the points at the corners of a unit square standing upright.
    fn quad_file(texture: u32, variant: u32) -> Vec<u8> {
        let mut file = vec![0u8; 0x2C];
        file[4..8].copy_from_slice(&4u32.to_le_bytes());
        file[8..12].copy_from_slice(&1u32.to_le_bytes());
        for (x, y) in [(-1i32, 0i32), (1, 0), (1, 2), (-1, 2)] {
            for v in [x * 65536, y * 65536, 0] {
                file.extend_from_slice(&v.to_le_bytes());
            }
        }
        file.extend_from_slice(&4u32.to_le_bytes());
        file.extend_from_slice(&(texture | variant << 16).to_le_bytes());
        file.extend_from_slice(&[0; 8]);
        for (n, (u, v)) in [(0i32, 255i32), (255, 255), (255, 0), (0, 0)]
            .into_iter()
            .enumerate()
        {
            file.extend_from_slice(&(n as u32).to_le_bytes());
            file.extend_from_slice(&(u << 16).to_le_bytes());
            file.extend_from_slice(&(v << 16).to_le_bytes());
            file.extend_from_slice(&[0; 4]);
        }
        file
    }

    /// A stance of no lean, no shift and the model's own size, turned `yaw`.
    fn upright(yaw: u8) -> Stance {
        Stance {
            yaw,
            lean: 0,
            lean_heading: 0,
            size: NATURAL_SIZE,
            shift: [0; 3],
        }
    }

    #[test]
    fn a_model_is_placed_turned_about_the_vertical_at_a_place() {
        let model = Model::parse(&quad_file(0x7D, 0), 5).unwrap();
        let at = [10 * 65536, 3 * 65536, -4 * 65536];
        // Not turned: the points where the file has them, moved to the place.
        let plain = model.placed(at, &upright(0));
        assert_eq!(plain[0], [9 * 65536, 3 * 65536, -4 * 65536]);
        assert_eq!(plain[2], [11 * 65536, 5 * 65536, -4 * 65536]);
        // A quarter turn (64) takes the model's x to the course's z, and its z to -x: height stays.
        let quarter = model.placed(at, &upright(64));
        assert_eq!(quarter[0][1], 3 * 65536);
        assert_eq!(quarter[2][1], 5 * 65536);
        assert_eq!(quarter[0][0], 10 * 65536);
        assert_eq!(quarter[0][2], -4 * 65536 - 65536);
    }

    #[test]
    fn a_model_is_drawn_at_its_records_size_and_shift() {
        let model = Model::parse(&quad_file(0x7D, 0), 5).unwrap();
        let at = [10 * 65536, 3 * 65536, -4 * 65536];
        // Size 32 is twice the model about its own place (its foot stays where it stands).
        let twice = model.placed(
            at,
            &Stance {
                size: 32,
                ..upright(0)
            },
        );
        assert_eq!(twice[0], [8 * 65536, 3 * 65536, -4 * 65536]);
        assert_eq!(twice[2], [12 * 65536, 7 * 65536, -4 * 65536]);
        // A shift moves every point by it.
        let shifted = model.placed(
            at,
            &Stance {
                shift: [0, 65536 / 2, 0],
                ..upright(0)
            },
        );
        assert_eq!(shifted[2], [11 * 65536, 5 * 65536 + 65536 / 2, -4 * 65536]);
    }

    #[test]
    fn a_leaning_record_tips_its_model_over_a_level_line() {
        let model = Model::parse(&quad_file(0x7D, 0), 5).unwrap();
        let at = [0; 3];
        // The quad stands in x and y; a quarter lean about the level line along x lays it flat:
        // every point at the height of its foot, its top now along -z.
        let laid = model.placed(
            at,
            &Stance {
                lean: 64,
                ..upright(0)
            },
        );
        for p in &laid {
            assert!(p[1].abs() <= 1, "{p:?}");
        }
        assert_eq!(laid[2], [65536, 0, -2 * 65536]);
        // About the level line along z (heading a quarter round) it tips over in its own plane:
        // its top goes to -x and its width stands upright.
        let across = model.placed(
            at,
            &Stance {
                lean: 64,
                lean_heading: 64,
                ..upright(0)
            },
        );
        assert_eq!(across[2], [-2 * 65536, 65536, 0]);
        // A lean of none leaves the model upright whatever the heading.
        assert_eq!(
            model.placed(
                at,
                &Stance {
                    lean_heading: 99,
                    ..upright(0)
                }
            ),
            model.placed(at, &upright(0))
        );
    }

    #[test]
    fn a_stance_is_read_from_a_record_and_a_new_record_stands_upright() {
        let mut like = [0u8; FACE];
        like[OBJECT_YAW] = 7;
        like[OBJECT_LEAN] = 250;
        like[OBJECT_LEAN_HEADING] = 3;
        like[OBJECT_SIZE] = 22;
        like[OBJECT_SHIFT + 4..OBJECT_SHIFT + 8].copy_from_slice(&(-5i32).to_le_bytes());
        like[0x14] = 0x55;
        let stance = Stance::of(&like);
        assert_eq!(
            stance,
            Stance {
                yaw: 7,
                lean: 250,
                lean_heading: 3,
                size: 22,
                shift: [0, -5, 0],
            }
        );
        assert_eq!(stance.turned(9).yaw, 9);
        let new = new_record(&like, 30);
        assert_eq!(
            Stance::of(&new),
            Stance {
                yaw: 7,
                lean: 0,
                lean_heading: 0,
                size: 30,
                shift: [0; 3],
            }
        );
        // The rest of the record (its light, its kind's slot) is the record it is made from.
        assert_eq!(new[0x14], 0x55);
    }

    #[test]
    fn the_usual_size_is_the_most_common_then_the_nearest_the_models_own() {
        assert_eq!(usual_size(&[]), NATURAL_SIZE);
        assert_eq!(usual_size(&[22, 16, 22, 30]), 22);
        // Two as common: the nearer the model's own size; of two as near, the smaller.
        assert_eq!(usual_size(&[30, 20, 30, 20]), 20);
        assert_eq!(usual_size(&[12, 20]), 12);
    }

    #[test]
    fn a_model_is_read_from_its_file() {
        let model = Model::parse(&quad_file(0x7D, 1), 5).unwrap();
        assert_eq!(model.points.len(), 4);
        assert_eq!(model.faces.len(), 1);
        // The face's flag (the variant 1) makes the word a picture's number.
        assert_eq!(model.faces[0].texture, 0x1_007D);
        assert!(model_words(&model).is_empty());
        assert_eq!(model_pictures(&model), [0x7D]);
        assert_eq!(model.faces[0].corners[1], (1, [255.0, 255.0]));
        assert_eq!(model.size(), (2.0, 2.0));
        let large = Stance {
            yaw: 0,
            lean: 0,
            lean_heading: 0,
            size: 24,
            shift: [0; 3],
        };
        assert_eq!(model.drawn_size(&large), (3.0, 3.0));
        // A face of another variant is not drawn; a car's model is turned.
        assert!(
            Model::parse(&quad_file(0x7D, 5), 5)
                .unwrap()
                .faces
                .is_empty()
        );
        let turned = Model::parse(&quad_file(0x7D, 0), 0x190).unwrap();
        // ... and set down by the car's drop, as the game's loader does (0.7 m).
        let [x, y, z] = turned.points[1];
        assert_eq!((x, z), (0.0, -1.0));
        assert!((y + 0.7).abs() < 1e-4, "{y}");
        assert_eq!(
            model.points[1][1], 0.0,
            "a model that is not turned stays up"
        );
    }

    #[test]
    fn a_file_that_is_not_a_model_is_refused() {
        let good = quad_file(1, 0);
        for len in [0, 10, 0x2C, good.len() - 8] {
            assert!(Model::parse(&good[..len], 5).is_err(), "{len}");
        }
        let mut far = good.clone();
        // A corner at a point that is not there.
        let at = 0x2C + 48 + 0x10;
        far[at..at + 4].copy_from_slice(&9u32.to_le_bytes());
        assert!(Model::parse(&far, 5).is_err());
        let mut many = good;
        many[4..8].copy_from_slice(&0x2000u32.to_le_bytes());
        assert!(Model::parse(&many, 5).is_err());
    }

    #[test]
    fn a_model_is_drawn_with_its_picture_and_left_blank_without() {
        let model = Model::parse(&quad_file(0x7D, 0), 5).unwrap();
        let red = BigPicture {
            width: 256,
            height: 256,
            pixels: vec![0xFFFF_0000; 256 * 256],
        };
        let drawn = render(&model, |_| Some(&red));
        let covered = drawn.chunks(4).filter(|p| p[3] == 255).count();
        assert!(covered > 200, "{covered}");
        assert!(drawn.chunks(4).filter(|p| p[3] == 255).all(|p| p[0] > p[1]));
        // With no picture the faces are plain grey.
        let plain = render(&model, |_| None);
        assert!(plain.chunks(4).any(|p| p[3] == 255 && p[0] == p[1]));
        // Transparent texels are not drawn.
        let clear = BigPicture {
            pixels: vec![0; 256 * 256],
            ..red
        };
        assert!(render(&model, |_| Some(&clear)).iter().all(|&b| b == 0));
    }

    fn choice(kind: u32) -> ObjectChoice {
        ObjectChoice {
            kind,
            record: marker(3),
            sources: Vec::new(),
        }
    }

    #[test]
    fn a_kind_the_stage_holds_is_put_by_its_slot_and_a_new_kind_takes_a_free_slot() {
        let image = straight(2, 0, 0);
        let at = [3 * super::super::image::UNIT, 0, 0];
        let prefs = prefs_with(&[(5, 40), (6, 41)], &[(9, 300)]);
        // The slot the table has.
        let held = plan(&image, &prefs, &choice(41), &[], &[], at, 20, 1).unwrap();
        assert_eq!(held.slot, 6);
        assert!(held.tables.is_empty());
        assert_eq!(held.face.to_bytes()[1], 6);
        // Another kind takes the first slot with no kind that nothing stands as.
        let new = plan(
            &image,
            &prefs,
            &choice(99),
            &[(9, 500), (10, 501)],
            &[77],
            at,
            20,
            1,
        )
        .unwrap();
        assert_eq!(new.tables.object_slots, [(2, 99)]);
        assert_eq!(new.face.to_bytes()[1], 2);
        // The place the stage has a picture in keeps it; the empty one takes the object's.
        assert_eq!(new.tables.skins, [(10, 501)]);
        assert_eq!(new.tables.pictures, [77]);
        assert!(new.notes.iter().any(|n| n.contains("stays picture 300")));
    }

    #[test]
    fn a_stage_with_no_free_slot_refuses_with_the_reason() {
        let mut image = straight(2, 0, 0);
        let slots: Vec<(u8, u32)> = OBJECT_SLOTS.map(|s| (s, 100 + u32::from(s))).collect();
        for &(slot, _) in &slots {
            image.faces.push(marker(slot));
        }
        let prefs = prefs_with(&slots, &[]);
        let why = plan(&image, &prefs, &choice(7), &[], &[], [0; 3], 0, 1)
            .unwrap_err()
            .0;
        assert!(why.contains("54 slots"), "{why}");
        // A kind it holds is still put.
        assert!(plan(&image, &prefs, &choice(105), &[], &[], [0; 3], 0, 1).is_ok());
    }

    #[test]
    fn a_ground_that_is_not_drawn_is_refused() {
        let image = straight(2, 0, 0);
        let marker_face = image.faces.len() as u32 - 1;
        let prefs = prefs_with(&[(5, 40)], &[]);
        assert!(
            plan(
                &image,
                &prefs,
                &choice(40),
                &[],
                &[],
                [0; 3],
                0,
                marker_face
            )
            .is_err()
        );
    }
}
