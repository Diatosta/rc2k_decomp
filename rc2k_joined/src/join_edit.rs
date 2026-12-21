//! The join editor's edits of a built course's faces, as the joins file holds them: a face taken
//! away (`hide`), a corner of a face moved (`corner`), a face made between corners of others
//! (`quad`), a face's picture changed (`texture`) and two corners of two faces brought together
//! (`merge`), the light of faces' corners set or stepped (`corner_light`), and several faces given a
//! texture of the course's table (`faces_texture`) or switch bits put on or taken off (`faces_switches`),
//! and the picture over a face's own put on faces or taken off them (`faces_over`) and its opacity at corners
//! set or stepped (`corner_opacity`), and the stage's lamp light at corners set or stepped
//! (`corner_lamp`).
//! Each is applied to the finished course, after every rule of the builder, so what the editor shows is what is changed.
//!
//! A face is named so that a rebuilt course finds it again: a face of a stage's own file by the
//! stage and its number in the file (and its picture byte, which must match), a face the builder
//! made by where it is: metres along the join's road from the first stage's end (`at`), the side
//! of the route (`side`), the metres out to that side (`out`), the height (`up`) and its picture
//! byte (`kind`), found within `FIND_WITHIN` metres.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use serde::{Deserialize, Serialize};

use super::course::{
    CourseImage, FACE, FaceBytes, LAMP_LIT_BIT, MADE_STAGE, OVER_PICTURE, Origin, UNIT, WAY_BITS,
    dword, is_geometry, is_object, second_texture_of, set_dword, set_second_opacity, set_textures,
    switches, texture_of,
};
use super::inspect::{face_corners, ground_under};
use super::join_frame::RouteFrame;
use super::lamp_fade;
use super::profile::TWO_SIDED;
use super::sculpt_edit::{self, SculptMove};
use rc2k_program::knife;

/// The farthest a made face's centre may lie from where its name says, in metres.
pub const FIND_WITHIN: f64 = 0.6;

/// The farthest a made face's centre may lie from where its name says when the face is not of the
/// picture the name gives (its texture changed after the name was written; the centre does not
/// change with it), in metres: names hold the centre to a centimetre.
const SAME_CENTRE: f64 = 0.05;

/// The farthest a made face's corner may lie from the place a merge's other corners are at, for the
/// corner to be taken for the merge's own when the face it was named by is no longer made, in
/// metres.
pub const CORNER_WITHIN: f64 = 0.3;

/// The `kind` that stands for any picture: a stage face named so is found by its number alone (the
/// check that the file is the one the name was made for is the namer's to do without).
pub const ANY_KIND: u16 = u16::MAX;

/// The `kind` of a name that is of an object standing on the course (a marker) by its place: the
/// object whose point is nearest the name's `centre`, within `OBJECT_WITHIN`. A stage's own object
/// may also be named by its stage and number, as any face of a stage is.
pub const OBJECT_KIND: u16 = u16::MAX - 1;

/// The farthest an object's place may lie from the one its name says, in metres (a document keeps
/// places in whole millimetres).
pub const OBJECT_WITHIN: f64 = 0.01;

/// Where an object's record keeps its turn (a turn is 256) and the ground face it stands on.
const OBJECT_YAW: usize = 8;
const OBJECT_GROUND: usize = 0x3C;
/// Where an object's record keeps how far it leans and the heading of the line it leans about
/// (a turn is 256; a record of no lean leaves both 0), and its size (sixteenths of its model).
const OBJECT_LEAN: usize = 0xC;
const OBJECT_LEAN_HEADING: usize = 0x10;
const OBJECT_SIZE: usize = 0x18;
/// The most lean an object's stance gives, in degrees (upside down), and its size's bounds.
pub const MOST_LEAN: f64 = 180.0;
pub const SIZES: std::ops::RangeInclusive<u8> = 1..=255;
/// Where the four corner lights of a face's record begin.
const LIGHTS_AT: usize = 0x14;
/// Where a face keeps the opacity of its second picture at its four corners.
const OPACITY_AT: usize = 0x22;

/// The most lines of notes about edits a report holds.
const MOST_NOTE_LINES: usize = 100;

/// The most a corner may be moved by one entry, in metres.
pub const MOST_MOVE: f64 = 200.0;

/// The side of the route.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

/// A face named so that a rebuilt course finds it again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceKey {
    /// A face of a stage's own file.
    Stage { stage: u32, face: u32, kind: u16 },
    /// A face the builder made.
    Piece {
        at: f64,
        side: Side,
        out: f64,
        up: f64,
        kind: u16,
    },
    /// A face the builder made, by where its centre is in the course (metres).
    Centre { at: [f64; 3], kind: u16 },
}

/// A face's name as the file spells it: the fields of one of the two kinds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceRef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub up: Option<f64>,
    /// Where the centre of a made face is in the course, in metres, instead of its place on the road.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub centre: Option<[f64; 3]>,
    pub kind: u16,
}

impl FaceRef {
    /// The name read. Refused: fields that are neither a stage's face (`stage`, `face`) nor a
    /// made face's place (`at`, `side`, `out`, `up`).
    pub fn key(&self) -> Result<FaceKey, String> {
        match (
            self.stage,
            self.face,
            self.at,
            self.side,
            self.out,
            self.up,
            self.centre,
        ) {
            (Some(stage), Some(face), None, None, None, None, None) => Ok(FaceKey::Stage {
                stage,
                face,
                kind: self.kind,
            }),
            (None, None, Some(at), Some(side), Some(out), Some(up), None) => Ok(FaceKey::Piece {
                at,
                side,
                out,
                up,
                kind: self.kind,
            }),
            (None, None, None, None, None, None, Some(at)) => Ok(FaceKey::Centre {
                at,
                kind: self.kind,
            }),
            _ => Err(
                "a face is named by `stage` and `face`, by `at`, `side`, `out` and `up`, or by its `centre` (and its `kind`)"
                    .to_owned(),
            ),
        }
    }

    /// The fields of a name.
    pub fn of(key: &FaceKey) -> Self {
        match *key {
            FaceKey::Stage { stage, face, kind } => Self {
                stage: Some(stage),
                face: Some(face),
                kind,
                ..Self::default()
            },
            FaceKey::Piece {
                at,
                side,
                out,
                up,
                kind,
            } => Self {
                at: Some(at),
                side: Some(side),
                out: Some(out),
                up: Some(up),
                kind,
                ..Self::default()
            },
            FaceKey::Centre { at, kind } => Self {
                centre: Some(at),
                kind,
                ..Self::default()
            },
        }
    }
}

/// A corner of a face, moved by `by` metres: where a made face's corner is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub face: FaceKey,
    pub corner: usize,
    pub by: [f64; 3],
}

/// An edit of the course.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// The face taken away.
    Hide(FaceKey),
    /// The faces taken away: a whole selection in one edit.
    HideFaces(Vec<FaceKey>),
    /// A corner of each of many faces moved by the same metres, as `Corner` moves one (the names
    /// are all found before any corner moves, so each is of the course as the edit finds it).
    MoveCorners {
        corners: Vec<CornerKey>,
        by: [f64; 3],
    },
    /// A corner of the face moved by metres (the face gets a point of its own there; the faces it
    /// shared the corner with stay).
    Corner {
        face: FaceKey,
        corner: usize,
        by: [f64; 3],
        /// For an object (its name is of `OBJECT_KIND`, or of a stage's object): the way it
        /// turns to afterwards, in degrees.
        turn: Option<f64>,
    },
    /// A face laid between corners, listed round its outline (three make a triangle), in the picture
    /// and light of `like`. `flip` turns it over; `shape` replaces the shape byte (how the picture
    /// lies on the corners).
    Quad {
        like: FaceKey,
        corners: Vec<Anchor>,
        flip: bool,
        shape: Option<u8>,
    },
    /// The face's picture and second picture those of `from`.
    Texture { face: FaceKey, from: FaceKey },
    /// A corner of each of two or more faces moved to one place (each face gets a point of its own
    /// there).
    Merge {
        corners: Vec<MergeCorner>,
        place: MergeAt,
    },
    /// The light of corners of faces (each face's own corner, not the faces that share its point)
    /// set to a value or stepped.
    CornerLight {
        corners: Vec<CornerKey>,
        light: LightBy,
    },
    /// The faces given the texture of the course's table that is of this kind (the first such
    /// entry; a face with a second texture of its own gets it too); kind 0 is none (the face's own
    /// picture only is taken off).
    FacesTexture {
        faces: Vec<FaceKey>,
        kind: u32,
        first_only: bool,
        /// The corner orders the faces' pictures are laid with (the type byte's low three bits) when
        /// they are given: the first picture's and the one over it.
        orders: [Option<u8>; 2],
        /// The kind's record changed to lay its picture another way: the faces get the table's entry
        /// of the kind with this record (one the course has from an earlier entry or this one makes).
        record: Option<Box<[u8; RECORD_BYTES]>>,
    },
    /// A texture added to the course's table: a kind of the game's, with a record of its own or not.
    TextureAdd {
        kind: u32,
        record: Option<Box<[u8; RECORD_BYTES]>>,
    },
    /// The switch bits `set` put on the faces and `clear` taken off them (a bit in both is set).
    FacesSwitches {
        faces: Vec<FaceKey>,
        set: u16,
        clear: u16,
    },
    /// The faces given the picture over their own (the second picture, laid as the first is) of the
    /// table's texture of this kind, or, with none, rid of it. A face that showed none of it (its
    /// four opacities 0) shows it whole.
    FacesOver {
        faces: Vec<FaceKey>,
        kind: Option<u32>,
    },
    /// The faces given a whole look, as the editor gives one in a step (its light shaft): `look`'s
    /// type bytes, textures, switches and the opacity of the picture over at the four corners.
    FacesLook { faces: Vec<FaceKey>, look: FaceLook },
    /// The opacity (0 clear .. 255 full) of the picture over the face's own at corners of faces
    /// (each face's own corner) set to a value or stepped.
    CornerOpacity {
        corners: Vec<CornerKey>,
        opacity: LightBy,
    },
    /// The lamp light (0 none .. 255 full: how much of the stage's lamp colour is added to the
    /// corner's light at night) at corners of faces (each face's own corner) set to a
    /// value or stepped. A face with lamp light at any corner is lamp lit, one with none at all is
    /// not (`lamp_fade`).
    CornerLamp {
        corners: Vec<CornerKey>,
        lamp: LightBy,
    },
    /// A face the editor's tools made, laid where it was drawn: `record` is its record (its light,
    /// switches and the way its picture lies; the pictures and corners are put here), `corners`
    /// its corners in the engine's order (a triangle has three) in metres, `texture` and `over`
    /// the kinds of the pictures of the course's table it is given (0 none).
    Lay {
        corners: Vec<[f64; 3]>,
        record: FaceBytes,
        texture: u32,
        over: u32,
    },
    /// Ground raised or lowered by the Sculpt tool: every point at each place goes up or down.
    Sculpt { moves: Vec<SculptMove> },
    /// The faces cut in two along a plane (the line the editor's knife drew): the plane through
    /// `at` square to `across` (metres; `across` of any length but none). Each face the plane
    /// crosses is laid again as its pieces (`rc2k_program::knife`), which show their parts of its
    /// picture, light and opacity; a face beside one cut, sharing the edge the cut crosses, gets the
    /// new corner on that edge too. `exact_look`: each face cut as its two triangles, its look kept
    /// exactly; else into the simplest pieces where its look stays.
    Cut {
        faces: Vec<FaceKey>,
        at: [f64; 3],
        across: [f64; 3],
        exact_look: bool,
    },
    /// The faces split off the faces they share corners with (the editor's Split): each corner they
    /// share with a face that is not one of them becomes a point of their own, so that moving them
    /// leaves the others where they are.
    Split(Vec<FaceKey>),
    /// An object stood in a pose (the editor's lean and size): turned to `turn` degrees about the
    /// vertical, then leant `lean` degrees about the level line of heading `heading` degrees
    /// (0: the course's x axis), drawn `size` sixteenths of its model.
    Stance {
        face: FaceKey,
        turn: f64,
        lean: f64,
        heading: f64,
        size: u8,
    },
}

impl Edit {
    /// The names of the faces the edit is about.
    pub fn faces(&self) -> Vec<&FaceKey> {
        match self {
            Edit::Hide(face) | Edit::Corner { face, .. } | Edit::Stance { face, .. } => {
                vec![face]
            }
            Edit::Lay { .. } | Edit::Sculpt { .. } | Edit::TextureAdd { .. } => Vec::new(),
            Edit::Quad { like, corners, .. } => std::iter::once(like)
                .chain(corners.iter().map(|a| &a.face))
                .collect(),
            Edit::Texture { face, from } => vec![face, from],
            Edit::Merge { corners, .. } => corners.iter().map(|c| &c.corner.face).collect(),
            Edit::MoveCorners { corners, .. }
            | Edit::CornerLight { corners, .. }
            | Edit::CornerOpacity { corners, .. }
            | Edit::CornerLamp { corners, .. } => corners.iter().map(|c| &c.face).collect(),
            Edit::HideFaces(faces)
            | Edit::FacesTexture { faces, .. }
            | Edit::FacesSwitches { faces, .. }
            | Edit::FacesOver { faces, .. }
            | Edit::FacesLook { faces, .. }
            | Edit::Cut { faces, .. }
            | Edit::Split(faces) => faces.iter().collect(),
        }
    }

    /// The edit as it is done at one place of a course that has the join it is written for more
    /// than once: a name of a stage's face (`stages` pairs each of the join's two stages' own
    /// numbers, which a document names it by, with its tag at this place) goes to that place's
    /// stage, and a place of the course (a face named by its centre, a face laid, a place
    /// sculpted) moves by `shift` metres (x, up, z).
    pub fn placed(mut self, stages: [(u32, u32); 2], shift: [f64; 3]) -> Edit {
        let key = |key: &mut FaceKey| match key {
            FaceKey::Stage { stage, .. } => {
                if let Some(&(_, tag)) = stages
                    .iter()
                    .find(|(id, _)| *id == crate::course_joins::identity_of(*stage))
                {
                    *stage = tag;
                }
            }
            FaceKey::Centre { at, .. } => {
                for k in 0..3 {
                    at[k] += shift[k];
                }
            }
            FaceKey::Piece { .. } => {}
        };
        match &mut self {
            Edit::Hide(face) | Edit::Corner { face, .. } | Edit::Stance { face, .. } => key(face),
            Edit::Quad { like, corners, .. } => {
                key(like);
                corners.iter_mut().for_each(|a| key(&mut a.face));
            }
            Edit::Texture { face, from } => {
                key(face);
                key(from);
            }
            Edit::Merge { corners, .. } => {
                for c in corners {
                    key(&mut c.corner.face);
                    if let Some(place) = &mut c.place {
                        for k in 0..3 {
                            place[k] += shift[k];
                        }
                    }
                }
            }
            Edit::MoveCorners { corners, .. }
            | Edit::CornerLight { corners, .. }
            | Edit::CornerOpacity { corners, .. }
            | Edit::CornerLamp { corners, .. } => {
                corners.iter_mut().for_each(|c| key(&mut c.face));
            }
            Edit::HideFaces(faces)
            | Edit::FacesTexture { faces, .. }
            | Edit::FacesSwitches { faces, .. }
            | Edit::FacesOver { faces, .. }
            | Edit::FacesLook { faces, .. } => faces.iter_mut().for_each(key),
            Edit::Lay { corners, .. } => {
                for c in corners {
                    for k in 0..3 {
                        c[k] += shift[k];
                    }
                }
            }
            Edit::Sculpt { moves } => {
                for m in moves {
                    for k in 0..3 {
                        m.key[k] += (shift[k] * 100.0).round() as i32;
                    }
                }
            }
            Edit::TextureAdd { .. } => {}
            Edit::Split(faces) => faces.iter_mut().for_each(key),
            Edit::Cut { faces, at, .. } => {
                faces.iter_mut().for_each(key);
                for k in 0..3 {
                    at[k] += shift[k];
                }
            }
        }
        self
    }

    /// Whether the edit names an object by its place: such an edit is applied where the entries
    /// that came before it have put or moved the object, so the entries go in their order.
    pub fn names_object(&self) -> bool {
        self.faces().into_iter().any(|key| {
            matches!(
                key,
                FaceKey::Centre {
                    kind: OBJECT_KIND,
                    ..
                }
            )
        })
    }

    /// The stages whose faces the edit names by their own picture (not as any picture): the
    /// pictures those stages' files have are what the names are checked against.
    pub fn stages_by_picture(&self) -> Vec<u32> {
        self.faces()
            .into_iter()
            .filter_map(|key| match *key {
                FaceKey::Stage { stage, kind, .. } if kind != ANY_KIND => Some(stage),
                _ => None,
            })
            .collect()
    }
}

/// What a `corner_light` entry does to the light of its corners (0 dark .. 255 full).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightBy {
    /// Every corner gets this light.
    To(u8),
    /// Every corner's light goes up (positive) or down by this much, kept within 0..=255.
    Step(i16),
}

impl LightBy {
    /// The light a corner of light `old` gets.
    pub fn apply(self, old: u8) -> u8 {
        match self {
            LightBy::To(value) => value,
            LightBy::Step(by) => (i16::from(old) + by).clamp(0, 255) as u8,
        }
    }
}

/// A corner of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerKey {
    pub face: FaceKey,
    pub corner: usize,
}

/// A corner a merge brings to the meeting place, and where the corner was when the entry was
/// written (metres, to a millimetre) when the entry says. Faces the builder made can lie on one
/// another (a face and its twin, two slivers between the same two places) and so have one name:
/// the place tells which of them the entry means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MergeCorner {
    pub corner: CornerKey,
    pub place: Option<[f64; 3]>,
}

/// Where merged corners meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MergeAt {
    /// The centre of them.
    #[default]
    Middle,
    /// Where the first one is.
    First,
    /// Where the last one is.
    Last,
}

impl MergeAt {
    /// The place the corners meet, from where they were (at least one).
    pub fn place(self, at: &[[f64; 3]]) -> [f64; 3] {
        match self {
            MergeAt::Middle => {
                let count = at.len().max(1) as f64;
                std::array::from_fn(|k| at.iter().map(|p| p[k]).sum::<f64>() / count)
            }
            MergeAt::First => at.first().copied().unwrap_or_default(),
            MergeAt::Last => at.last().copied().unwrap_or_default(),
        }
    }
}

/// An edit with what the refusal names: the road (the index of its first stage), the join's
/// stages and the file's line.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanEdit {
    pub road: usize,
    pub join: [u32; 2],
    pub line: usize,
    pub edit: Edit,
}

/// A `hide` entry is a name alone.
pub type HideText = FaceRef;

/// The most runs (`face_runs`) an entry holds: the documents' kinds have that many fields for
/// them.
pub const MOST_RUNS: usize = 12;

/// The faces `faces` (each named on its own) and `runs` hold together. Refused: none at all, more
/// than `MOST_FACES` named on their own or `MOST_RUNS` runs, a name or a run that does not read.
fn face_keys(faces: &[FaceRef], runs: &[String], what: &str) -> Result<Vec<FaceKey>, String> {
    if faces.is_empty() && runs.is_empty() {
        return Err(format!("{what} names a face at least"));
    }
    if faces.len() > MOST_FACES {
        return Err(format!(
            "{what} names {MOST_FACES} faces at most on their own (more go in `runs`)"
        ));
    }
    if runs.len() > MOST_RUNS {
        return Err(format!("{what} has {MOST_RUNS} runs at most"));
    }
    let mut keys = faces
        .iter()
        .map(FaceRef::key)
        .collect::<Result<Vec<_>, _>>()?;
    for run in runs {
        keys.extend(crate::face_runs::unpack_faces(run)?);
    }
    Ok(keys)
}

/// The corners `corners` (each named on its own) and `runs` hold together, as `face_keys` reads
/// faces; a corner is 0 to 3.
fn corner_keys(
    corners: &[CornerRefText],
    runs: &[String],
    what: &str,
) -> Result<Vec<CornerKey>, String> {
    if corners.is_empty() && runs.is_empty() {
        return Err(format!("{what} names a corner at least"));
    }
    if runs.len() > MOST_RUNS {
        return Err(format!("{what} has {MOST_RUNS} runs at most"));
    }
    let mut keys = corners
        .iter()
        .map(|c| {
            if c.corner > 3 {
                return Err(format!("corner {} is not 0 to 3", c.corner));
            }
            if c.place.is_some() {
                return Err(format!(
                    "{what} names corners without their places: only a merge's corners have one"
                ));
            }
            Ok(CornerKey {
                face: c.face.key()?,
                corner: c.corner,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    for run in runs {
        keys.extend(crate::face_runs::unpack_corners(run)?);
    }
    Ok(keys)
}

/// A `hide_faces` entry: many faces taken away, each named on its own (a list of `face` tables)
/// or in `runs` (`face_runs`: a whole selection in a few texts).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HideFacesText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
}

impl HideFacesText {
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::HideFaces(face_keys(
            &self.faces,
            &self.runs,
            "a hide of faces",
        )?))
    }
}

/// A `knife` entry: faces cut in two along the plane through `at` square to `across` (metres), each
/// face named on its own (a list of `face` tables) or in `runs`; `exact_look` keeps the faces' exact
/// look (each cut as its two triangles; else into the simplest pieces where their look stays).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    pub at: [f64; 3],
    pub across: [f64; 3],
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact_look: bool,
}

impl CutText {
    pub fn edit(&self) -> Result<Edit, String> {
        if self
            .at
            .iter()
            .any(|v| !v.is_finite() || v.abs() > MOST_PLACE)
        {
            return Err(format!(
                "a cut's place is within {MOST_PLACE} m of the middle"
            ));
        }
        if self.across.iter().any(|v| !v.is_finite()) || self.across == [0.0; 3] {
            return Err("a cut's `across` is a direction".to_owned());
        }
        Ok(Edit::Cut {
            faces: face_keys(&self.faces, &self.runs, "a cut")?,
            at: self.at,
            across: self.across,
            exact_look: self.exact_look,
        })
    }
}

/// A `split` entry: faces split off the faces they share corners with, each named on its own (a list
/// of `face` tables) or in `runs`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
}

impl SplitText {
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::Split(face_keys(&self.faces, &self.runs, "a split")?))
    }
}

/// A `move_corners` entry: corners of many faces (a list of `corner` tables, or `runs` of
/// corners) all moved by the same metres.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveCornersText {
    #[serde(rename = "corner", default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<CornerRefText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    pub by: [f64; 3],
}

impl MoveCornersText {
    pub fn edit(&self) -> Result<Edit, String> {
        if self
            .by
            .iter()
            .any(|v| !v.is_finite() || v.abs() > MOST_MOVE)
        {
            return Err(format!("a corner moves {MOST_MOVE} m at most"));
        }
        if self.by == [0.0; 3] {
            return Err("a move of corners moves them by something".to_owned());
        }
        Ok(Edit::MoveCorners {
            corners: corner_keys(&self.corners, &self.runs, "a move of corners")?,
            by: self.by,
        })
    }
}

/// A `corner` entry: the face's name, the corner (0 to 3) and the move in metres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CornerText {
    #[serde(flatten)]
    pub face: FaceRef,
    pub corner: usize,
    pub by: [f64; 3],
    /// For an object: the way it turns to, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<f64>,
}

/// A corner of a `quad` entry: a face's name, its corner and the move in metres from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnchorText {
    #[serde(flatten)]
    pub face: FaceRef,
    pub corner: usize,
    #[serde(default)]
    pub by: [f64; 3],
}

/// A `quad` entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuadText {
    pub like: FaceRef,
    #[serde(default)]
    pub flip: bool,
    pub shape: Option<u8>,
    pub corner: Vec<AnchorText>,
}

/// A `texture` entry: the face's name and the face whose picture it takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureText {
    #[serde(flatten)]
    pub face: FaceRef,
    pub from: FaceRef,
}

/// A corner of a face as the file spells it. A merge's corner of a face the builder made may also
/// say where the corner was when the entry was written (`place`, metres): see `MergeCorner`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CornerRefText {
    #[serde(flatten)]
    pub face: FaceRef,
    pub corner: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<[f64; 3]>,
}

/// A `merge` entry: the corners of two or more faces (a list of `corner` tables) and where they
/// meet (`place`, the middle by default).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MergeText {
    #[serde(rename = "corner")]
    pub corners: Vec<CornerRefText>,
    #[serde(default)]
    pub place: MergeAt,
}

/// A `corner_light` entry: the corners (a list of `corner` tables) and the light they get, either
/// `to` a value or `step`ped by an amount (one of the two).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CornerLightText {
    #[serde(rename = "corner", default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<CornerRefText>,
    /// More corners, in runs (`face_runs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<i16>,
}

impl CornerLightText {
    /// What the entry does to the light: `to` or `step`, not both and not neither.
    pub fn light(&self) -> Result<LightBy, String> {
        match (self.to, self.step) {
            (Some(to), None) => Ok(LightBy::To(to)),
            (None, Some(step)) if step != 0 && step.abs() <= 255 => Ok(LightBy::Step(step)),
            (None, Some(_)) => Err("a light step is -255 to 255, not 0".to_owned()),
            _ => Err(
                "a corner light has `to` (a light) or `step` (an amount), one of them".to_owned(),
            ),
        }
    }

    pub fn edit(&self) -> Result<Edit, String> {
        let corners = corner_keys(&self.corners, &self.runs, "a corner light")?;
        Ok(Edit::CornerLight {
            corners,
            light: self.light()?,
        })
    }
}

/// The most faces a `faces_texture`, `faces_switches`, `faces_over` or `hide_faces` entry names
/// each on its own (its `runs` hold many more).
pub const MOST_FACES: usize = 12;

/// A `faces_texture` entry: the faces (a list of `face` tables) and the kind of the texture they
/// are given (the course's table is searched for it, since the numbers of its entries change when
/// the course is built again).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacesTextureText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    /// More faces, in runs (`face_runs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    pub texture: u32,
    /// Only the faces' own picture is given it: a picture over it stays (without this, a face with
    /// a second picture of its own gets the texture on both, as entries always did).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_only: bool,
    /// The corner order of the faces' own picture (0 to 7), and of the picture over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_order: Option<u8>,
    /// The record of the kind laying its picture another way, in hexadecimal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
}

/// A `texture_add` entry: a texture of the game's table put in the course's, with its own record
/// (a picture laid another way) or not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureAddText {
    pub texture: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
}

/// The bytes of a texture's info record.
pub const RECORD_BYTES: usize = 0x80;

/// A record read from its hexadecimal text.
pub fn record_of(text: &str) -> Result<Box<[u8; RECORD_BYTES]>, String> {
    if text.len() != RECORD_BYTES * 2 || !text.is_ascii() {
        return Err(format!(
            "a texture's record is {} hexadecimal digits",
            RECORD_BYTES * 2
        ));
    }
    rc2k_program::hex::hex_to_array(text)
        .map(Box::new)
        .ok_or_else(|| "a texture's record has a non-hexadecimal digit".to_owned())
}

/// A record as hexadecimal text.
pub fn record_text(record: &[u8; RECORD_BYTES]) -> String {
    record.iter().map(|b| format!("{b:02x}")).collect()
}

/// A `faces_switches` entry: the faces and the switch bits put on (`set`) and taken off (`clear`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacesSwitchesText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    /// More faces, in runs (`face_runs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    #[serde(default)]
    pub set: u16,
    #[serde(default)]
    pub clear: u16,
}

/// A `faces_over` entry: the faces and the kind of the texture they are given as the picture over
/// their own (none: the picture over their own is taken off).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacesOverText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    /// More faces, in runs (`face_runs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<u32>,
}

impl FacesTextureText {
    pub fn edit(&self) -> Result<Edit, String> {
        if self.order.is_some_and(|o| o > 7) || self.second_order.is_some_and(|o| o > 7) {
            return Err("a corner order is 0 to 7".to_owned());
        }
        Ok(Edit::FacesTexture {
            faces: face_keys(&self.faces, &self.runs, "a faces texture")?,
            kind: self.texture,
            first_only: self.first_only,
            orders: [self.order, self.second_order],
            record: self.record.as_deref().map(record_of).transpose()?,
        })
    }
}

impl TextureAddText {
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::TextureAdd {
            kind: self.texture,
            record: self.record.as_deref().map(record_of).transpose()?,
        })
    }
}

/// The course's table of textures as the edits see it: the kinds of its entries, and the entries
/// (past the first 256) that lay their kind's picture another way by a record of their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextureTable {
    pub kinds: Vec<u32>,
    pub owned: Vec<(usize, Box<[u8; RECORD_BYTES]>)>,
    /// The game's records of the kinds (its course info), for the entries with no record of their
    /// own: how a piece of a cut face shows its part of the picture.
    pub game: Vec<(u32, Box<[u8; RECORD_BYTES]>)>,
}

/// The most entries a table has.
const MOST_ENTRIES: usize = 1024;
/// The entries the stage's own table has: a texture added goes after them.
const FIRST_ADDED: usize = 256;

impl TextureTable {
    pub fn of(kinds: &[u32]) -> Self {
        Self {
            kinds: kinds.to_vec(),
            owned: Vec::new(),
            game: Vec::new(),
        }
    }

    /// The info record entry `at` lays its picture by: its own, else the game's of its kind.
    pub fn record(&self, at: usize) -> Option<&[u8; RECORD_BYTES]> {
        if let Some((_, own)) = self.owned.iter().find(|(n, _)| *n == at) {
            return Some(own);
        }
        let kind = *self.kinds.get(at)?;
        self.game
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, record)| &**record)
    }

    /// The first entry of `kind` that has `record` (none: one with no record of its own).
    pub fn find(&self, kind: u32, record: Option<&[u8; RECORD_BYTES]>) -> Option<usize> {
        let own = |at: usize| self.owned.iter().find(|(n, _)| *n == at).map(|(_, r)| &**r);
        self.kinds
            .iter()
            .enumerate()
            .skip(1)
            .find(|&(at, &k)| k == kind && own(at) == record)
            .map(|(at, _)| at)
    }

    /// The entry of `kind` with `record`, made after the stage's own 256 when there is none.
    pub fn add(&mut self, kind: u32, record: Option<&[u8; RECORD_BYTES]>) -> Result<usize, String> {
        if let Some(at) = self.find(kind, record) {
            return Ok(at);
        }
        let at = self.kinds.len().max(FIRST_ADDED);
        if at >= MOST_ENTRIES {
            return Err(format!(
                "the course's table has room for {MOST_ENTRIES} textures"
            ));
        }
        self.kinds.resize(at, 0);
        self.kinds.push(kind);
        if let Some(record) = record {
            self.owned.push((at, Box::new(*record)));
        }
        Ok(at)
    }

    /// The textures the entries `edits` add put in the table (those it has already change nothing).
    /// An entry that cannot be added is left to `apply` to refuse.
    pub fn grow_for(&mut self, edits: &[PlanEdit]) {
        for e in edits {
            match &e.edit {
                Edit::TextureAdd { kind, record } => {
                    let _ = self.add(*kind, record.as_deref());
                }
                Edit::FacesTexture {
                    kind,
                    record: Some(record),
                    ..
                } if *kind != 0 => {
                    let _ = self.add(*kind, Some(record));
                }
                _ => {}
            }
        }
    }
}

impl FacesOverText {
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::FacesOver {
            faces: face_keys(&self.faces, &self.runs, "a faces over entry")?,
            kind: self.texture,
        })
    }
}

/// A look a `faces_look` entry gives faces whole: the type byte of the face's own picture (its
/// corner order in the low three bits, how it is drawn in the others), the kind of its texture (0:
/// no picture of its own), the type byte and kind of the picture over it (0: none), the switches
/// word, and the opacity of the picture over at the face's four corners (0 clear .. 255 full).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceLook {
    pub type_byte: u8,
    pub texture: u32,
    pub over_type_byte: u8,
    pub over_texture: u32,
    pub switches: u16,
    pub opacity: [u8; 4],
}

/// A `faces_look` entry: the faces, and the look each of them is given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacesLookText {
    #[serde(rename = "face", default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<FaceRef>,
    /// More faces, in runs (`face_runs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    #[serde(flatten)]
    pub look: FaceLook,
}

impl FacesLookText {
    /// Refused: no faces.
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::FacesLook {
            faces: face_keys(&self.faces, &self.runs, "a faces look entry")?,
            look: self.look,
        })
    }
}

impl CornerLightText {
    /// The entry as an opacity edit (a `corner_opacity` entry has the fields of a corner light:
    /// the opacity is `to` a value or `step`ped).
    pub fn opacity_edit(&self) -> Result<Edit, String> {
        match self.edit()? {
            Edit::CornerLight { corners, light } => Ok(Edit::CornerOpacity {
                corners,
                opacity: light,
            }),
            _ => Err("a corner opacity names a corner at least".to_owned()),
        }
    }

    /// The entry as a lamp light edit (a `corner_lamp` entry has the fields of a corner light:
    /// the lamp light is `to` a value or `step`ped).
    pub fn lamp_edit(&self) -> Result<Edit, String> {
        match self.edit()? {
            Edit::CornerLight { corners, light } => Ok(Edit::CornerLamp {
                corners,
                lamp: light,
            }),
            _ => Err("a corner lamp names a corner at least".to_owned()),
        }
    }
}

impl FacesSwitchesText {
    pub fn edit(&self) -> Result<Edit, String> {
        if self.set == 0 && self.clear == 0 {
            return Err("a faces switches entry sets or clears a bit".to_owned());
        }
        Ok(Edit::FacesSwitches {
            faces: face_keys(&self.faces, &self.runs, "a faces switches entry")?,
            set: self.set,
            clear: self.clear,
        })
    }
}

impl MergeText {
    pub fn edit(&self) -> Result<Edit, String> {
        if self.corners.len() < 2 {
            return Err("a merge joins corners of two or more faces".to_owned());
        }
        let corners = self
            .corners
            .iter()
            .map(|c| {
                let face = c.face.key()?;
                if let Some(place) = c.place {
                    if matches!(face, FaceKey::Stage { .. }) {
                        return Err(
                            "a stage's face is found by its number: its corner is named without a place"
                                .to_owned(),
                        );
                    }
                    if place.iter().any(|v| !v.is_finite()) {
                        return Err("a corner's place is not a number".to_owned());
                    }
                }
                Ok(MergeCorner {
                    corner: CornerKey {
                        face,
                        corner: c.corner,
                    },
                    place: c.place,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Edit::Merge {
            corners,
            place: self.place,
        })
    }
}

/// A `stance` entry: an object's name, its turn, lean and lean heading in degrees and its size in
/// sixteenths of its model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StanceText {
    #[serde(flatten)]
    pub face: FaceRef,
    #[serde(default)]
    pub turn: f64,
    #[serde(default)]
    pub lean: f64,
    #[serde(default)]
    pub heading: f64,
    pub size: u8,
}

impl StanceText {
    /// Refused: an angle that is no number, a lean past upside down, a size of nothing.
    pub fn edit(&self) -> Result<Edit, String> {
        if ![self.turn, self.lean, self.heading]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err("an object's stance has an angle that is no number".to_owned());
        }
        if !(0.0..=MOST_LEAN).contains(&self.lean) {
            return Err(format!("an object leans 0 to {MOST_LEAN} degrees"));
        }
        if !SIZES.contains(&self.size) {
            return Err(format!(
                "an object's size is {} to {} sixteenths of its model",
                SIZES.start(),
                SIZES.end()
            ));
        }
        Ok(Edit::Stance {
            face: self.face.key()?,
            turn: self.turn,
            lean: self.lean,
            heading: self.heading,
            size: self.size,
        })
    }
}

impl CornerText {
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::Corner {
            face: self.face.key()?,
            corner: self.corner,
            by: self.by,
            turn: self.turn.filter(|t| t.is_finite()),
        })
    }
}

/// A `lay` entry: a face an editor's tool made, its corners in the engine's order (metres), the
/// record it is made from in hexadecimal (128 digits) and the kinds of its pictures.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayText {
    pub corner: Vec<[f64; 3]>,
    pub record: String,
    #[serde(default)]
    pub texture: u32,
    #[serde(default)]
    pub over: u32,
}

impl LayText {
    /// The record's bytes, if it is well made.
    pub fn record_bytes(&self) -> Option<FaceBytes> {
        let text = self.record.as_str();
        if text.len() != 2 * FACE || !text.is_ascii() {
            return None;
        }
        rc2k_program::hex::hex_to_array(text)
    }

    pub fn edit(&self) -> Result<Edit, String> {
        if !(3..=4).contains(&self.corner.len()) {
            return Err("a face laid has three or four corners".to_owned());
        }
        if self
            .corner
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > MOST_PLACE)
        {
            return Err("a corner of a face laid is no place in the course".to_owned());
        }
        let record = self
            .record_bytes()
            .ok_or("a face laid has a record of 128 hexadecimal digits")?;
        if record[0] >= 0x10 {
            return Err("the record of a face laid is a drawn face's".to_owned());
        }
        Ok(Edit::Lay {
            corners: self.corner.clone(),
            record,
            texture: self.texture,
            over: self.over,
        })
    }
}

/// A `sculpt` entry: the ground a stroke of the Sculpt tool moved, as the text `sculpt_edit::encode`
/// makes of the places it moved and how far.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SculptText {
    pub data: String,
}

impl SculptText {
    pub fn edit(&self) -> Result<Edit, String> {
        let moves = sculpt_edit::decode(&self.data)?;
        if moves.is_empty() {
            return Err("a sculpt entry moves a place at least".to_owned());
        }
        Ok(Edit::Sculpt { moves })
    }
}

/// How far from the origin a face laid may be, in metres (a point is 16.16 fixed point).
pub const MOST_PLACE: f64 = 30_000.0;

impl QuadText {
    pub fn edit(&self) -> Result<Edit, String> {
        let corners = self
            .corner
            .iter()
            .map(|a| {
                Ok(Anchor {
                    face: a.face.key()?,
                    corner: a.corner,
                    by: a.by,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if !(3..=4).contains(&corners.len()) {
            return Err("a quad has three or four corners".to_owned());
        }
        Ok(Edit::Quad {
            like: self.like.key()?,
            corners,
            flip: self.flip,
            shape: self.shape,
        })
    }
}

impl TextureText {
    pub fn edit(&self) -> Result<Edit, String> {
        Ok(Edit::Texture {
            face: self.face.key()?,
            from: self.from.key()?,
        })
    }
}

/// An end edge of an upright face: its corners (engine numbers, the lower first) and its middle.
type EndEdge = ([usize; 2], [f64; 3]);

/// How two upright faces (fences, walls) meet end to end: the corners (by their number in each
/// face, as the engine names them) to merge: the tops together, then the feet together. The end
/// edges are the sides of a quad that are not its top or its foot; the pair of them nearest each
/// other is the one that is joined. Refused: a face that is not a quad standing upright.
pub fn join_ends(first: &[[f64; 3]], second: &[[f64; 3]]) -> Result<[(usize, usize); 2], String> {
    // The end edges' corners (engine numbers) and their middle, the lower corner first.
    let ends = |c: &[[f64; 3]]| -> Result<Vec<EndEdge>, String> {
        if c.len() != 4 {
            return Err("only a quad has ends to join".to_owned());
        }
        // The ring runs 0, 1, 3, 2; the edges between neighbours.
        let ring = [0usize, 1, 3, 2];
        let edges: Vec<[usize; 2]> = (0..4).map(|k| [ring[k], ring[(k + 1) % 4]]).collect();
        let plan = |e: &[usize; 2]| {
            let (dx, dz) = (c[e[1]][0] - c[e[0]][0], c[e[1]][2] - c[e[0]][2]);
            (dx * dx + dz * dz).sqrt()
        };
        let level = |e: &[usize; 2]| (c[e[0]][1] + c[e[1]][1]) / 2.0;
        // The top and the foot: the highest and lowest edges that run along the plan.
        let mut running: Vec<usize> = (0..4).filter(|&k| plan(&edges[k]) > 0.5).collect();
        running.sort_by(|&a, &b| level(&edges[a]).total_cmp(&level(&edges[b])));
        if running.len() != 2 {
            return Err("only an upright quad (a fence or a wall) has ends to join".to_owned());
        }
        Ok((0..4)
            .filter(|k| !running.contains(k))
            .map(|k| {
                let mut e = edges[k];
                if c[e[0]][1] > c[e[1]][1] {
                    e.swap(0, 1);
                }
                let mid = std::array::from_fn(|i| (c[e[0]][i] + c[e[1]][i]) / 2.0);
                (e, mid)
            })
            .collect())
    };
    let (a, b) = (ends(first)?, ends(second)?);
    let apart = |p: &[f64; 3], q: &[f64; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>();
    let (ea, eb) = a
        .iter()
        .flat_map(|x| b.iter().map(move |y| (x, y)))
        .min_by(|p, q| apart(&p.0.1, &p.1.1).total_cmp(&apart(&q.0.1, &q.1.1)))
        .map(|(x, y)| (x.0, y.0))
        .ok_or_else(|| "the faces have no ends".to_owned())?;
    // Each end's lower corner is first: the tops meet, then the feet.
    Ok([(ea[1], eb[1]), (ea[0], eb[0])])
}

fn metres(units: i32) -> f64 {
    f64::from(units) / f64::from(UNIT)
}

/// The face's centre, in metres.
fn centre_of(image: &CourseImage, face: &FaceBytes) -> Option<[f64; 3]> {
    // The face's corners as `face_corners` has them, with no list made: the centre of every face a
    // course has is looked for, and there are more than a hundred thousand.
    let mut sum = [0.0; 3];
    let mut named = [0usize; 4];
    let mut count = 0;
    for k in 0..4 {
        let n = dword(face, 4 + 4 * k) as usize;
        if n < image.points.len() && !(k == 3 && named[..count].contains(&n)) {
            named[count] = n;
            count += 1;
            let p = image.points[n];
            for (total, v) in sum.iter_mut().zip(p) {
                *total += metres(v);
            }
        }
    }
    (count > 0).then(|| sum.map(|s| s / count as f64))
}

/// The key of a face in a built course: by its place in the stage's file for a stage's face, else
/// by where it is on the road (`frame` measures it). `None` for a face that is no geometry or lies
/// where no join is.
pub fn key_of(image: &CourseImage, frame: &RouteFrame, index: usize) -> Option<(FaceKey, usize)> {
    let face = image.faces.get(index).filter(|f| is_geometry(f))?;
    let centre = centre_of(image, face)?;
    let place = frame.locate((centre[0], centre[2]))?;
    let key = match image
        .origin
        .get(index)
        .copied()
        .flatten()
        .filter(|o| o.stage != MADE_STAGE)
    {
        Some(Origin {
            stage,
            face: n,
            kind,
        }) => FaceKey::Stage {
            stage,
            face: n,
            kind: u16::from(kind),
        },
        None => FaceKey::Piece {
            at: round2(place.at),
            side: if place.left() {
                Side::Left
            } else {
                Side::Right
            },
            out: round2(place.side.abs()),
            up: round2(centre[1]),
            kind: texture_of(face),
        },
    };
    Some((key, place.join))
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// A cell of the grid the made faces' centres are kept in.
const GRID: f64 = 8.0;

/// The made faces' centres by the cell of the plan they are in.
type MadeCells = HashMap<(i32, i32), Vec<(usize, [f64; 3])>, BuildHasherDefault<Cheap>>;

/// Faces by where they came from.
type ByOrigin = HashMap<(u32, u32), usize, BuildHasherDefault<Cheap>>;

/// A hash of a few small numbers, quick and the same on every run (a course has more than a hundred
/// thousand faces, and the program runs where each step is dear).
#[derive(Default)]
struct Cheap(u64);

impl Cheap {
    const FACTOR: u64 = 0x517c_c1b7_2722_0a95;

    fn put(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(Self::FACTOR);
    }
}

impl Hasher for Cheap {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.put(u64::from(b));
        }
    }

    fn write_u32(&mut self, v: u32) {
        self.put(u64::from(v));
    }

    fn write_i32(&mut self, v: i32) {
        self.put(u64::from(v as u32));
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// What finds faces by their names in a course that changes as the edits are applied: a made face
/// is found by where its centre is now, and by the picture it had when the name was written (a
/// name says the picture the face had then, and an entry before may have changed it since). What
/// it finds them in is made when a name first needs it (an entry that names a stage's face has no
/// use for the made faces' cells, and a course has more than a hundred thousand faces to look
/// through).
struct Finder<'a> {
    frame: &'a RouteFrame,
    by_origin: OnceCell<ByOrigin>,
    made: OnceCell<MadeCells>,
    /// The pictures (table entries) a face had before an entry of the document changed its own
    /// picture, by face number: a name written before that change still says one of them.
    former: HashMap<usize, Vec<u16>>,
    /// The objects of the course (the markers), by face number, and those taken away since.
    objects: OnceCell<Vec<usize>>,
    gone: Vec<usize>,
}

impl<'a> Finder<'a> {
    fn new(frame: &'a RouteFrame) -> Self {
        Self {
            frame,
            by_origin: OnceCell::new(),
            made: OnceCell::new(),
            former: HashMap::new(),
            objects: OnceCell::new(),
            gone: Vec::new(),
        }
    }

    /// Face `n` was of picture `was` before an entry changed its own picture: the names that are
    /// still to be read and say `was` mean it, not a face of that picture lying beside it (the two
    /// faces of a thin wall, a road's ground and the land under it).
    fn retextured(&mut self, n: usize, was: u16) {
        let list = self.former.entry(n).or_default();
        if !list.contains(&was) {
            list.push(was);
        }
    }

    /// Whether the name's picture `kind` is face `n`'s: its own, or one it had before an entry of
    /// the document changed it.
    fn has_picture(&self, image: &CourseImage, n: usize, kind: u16) -> bool {
        texture_of(&image.faces[n]) == kind
            || self.former.get(&n).is_some_and(|l| l.contains(&kind))
    }

    /// The object whose place is nearest `at` (metres), within `OBJECT_WITHIN`, not one taken away.
    fn object_near(&self, image: &CourseImage, at: [f64; 3]) -> Option<usize> {
        let objects = self.objects.get_or_init(|| {
            (0..image.faces.len())
                .filter(|&n| is_object(&image.faces[n]))
                .collect()
        });
        let mut best: Option<(f64, usize)> = None;
        for &n in objects {
            if self.gone.contains(&n) || !is_object(&image.faces[n]) {
                continue;
            }
            let Some(p) = image.points.get(dword(&image.faces[n], 4) as usize) else {
                continue;
            };
            let d = (0..3)
                .map(|k| (metres(p[k]) - at[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            if d <= OBJECT_WITHIN && best.is_none_or(|b| d < b.0) {
                best = Some((d, n));
            }
        }
        best.map(|b| b.1)
    }

    /// The ground moved: the faces the builder made are found by their centres as they are now.
    fn forget_made(&mut self) {
        self.made = OnceCell::new();
    }

    /// Object `n` is taken away (or put elsewhere as a copy): it is not found again.
    fn took_away(&mut self, n: usize) {
        self.gone.push(n);
    }

    /// The faces of the stages' own files, by their stage and number there.
    fn by_origin(&self, image: &CourseImage) -> &ByOrigin {
        self.by_origin.get_or_init(|| {
            let mut by_origin = ByOrigin::with_capacity_and_hasher(
                image.faces.len(),
                BuildHasherDefault::default(),
            );
            for (n, origin) in image.origin.iter().enumerate() {
                if let Some(origin) = origin.filter(|o| o.stage != MADE_STAGE) {
                    by_origin.insert((origin.stage, origin.face), n);
                }
            }
            by_origin
        })
    }

    /// The faces the builder made, by the cell of their centres.
    fn made(&self, image: &CourseImage) -> &MadeCells {
        self.made.get_or_init(|| {
            let mut made = MadeCells::default();
            for (n, face) in image.faces.iter().enumerate() {
                let own = image
                    .origin
                    .get(n)
                    .copied()
                    .flatten()
                    .is_some_and(|o| o.stage != MADE_STAGE);
                if !own
                    && is_geometry(face)
                    && let Some(c) = centre_of(image, face)
                {
                    made.entry(cell(c[0], c[2])).or_default().push((n, c));
                }
            }
            made
        })
    }

    /// Face `n` of `image` has moved a corner, its centre having been at `was`: a face the builder
    /// made is found by its new centre from now on.
    fn moved(&mut self, image: &CourseImage, n: usize, was: Option<[f64; 3]>) {
        // Cells not made yet are made from the course as it is by then.
        let Some(made) = self.made.get_mut() else {
            return;
        };
        let Some(was) = was else { return };
        let Some(here) = made.get_mut(&cell(was[0], was[2])) else {
            return;
        };
        let before = here.len();
        here.retain(|(m, _)| *m != n);
        if here.len() != before {
            self.add(image, n);
        }
    }

    /// Face `n` of `image`, a made one, is found from now on.
    fn add(&mut self, image: &CourseImage, n: usize) {
        let Some(made) = self.made.get_mut() else {
            return;
        };
        if let Some(c) = centre_of(image, &image.faces[n]) {
            made.entry(cell(c[0], c[2])).or_default().push((n, c));
        }
    }

    /// The face a name means in the road of join `join`.
    fn find(&self, image: &CourseImage, key: &FaceKey, join: usize) -> Result<usize, String> {
        self.find_choosing(image, key, join, |near| {
            // The nearest; of faces as near, the first the cells hold.
            let mut best: Option<(f64, usize)> = None;
            for &(d, n) in near {
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, n));
                }
            }
            best.map(|b| b.1)
        })
    }

    /// The face a merge's corner names, its corner `k` having been at `place` (metres) when the
    /// entry was written: of the faces the name finds (as `find` does), not one of `taken`, the one
    /// whose corner `k` lies nearest `place` (to a millimetre), then the one nearest the name. Faces
    /// that lie on one another have one name; their corners tell them apart.
    fn find_corner(
        &self,
        image: &CourseImage,
        key: &FaceKey,
        join: usize,
        k: usize,
        place: [f64; 3],
        taken: &[usize],
    ) -> Result<usize, String> {
        self.find_choosing(image, key, join, |near| {
            let mut best: Option<(i64, f64, usize)> = None;
            for &(d, n) in near {
                if taken.contains(&n) {
                    continue;
                }
                let Some(p) = corner_place(image, &image.faces[n], k) else {
                    continue;
                };
                let off = (0..3)
                    .map(|i| (p[i] - place[i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let off = (off * 1000.0).round() as i64;
                if best.is_none_or(|b| off < b.0 || (off == b.0 && d < b.1)) {
                    best = Some((off, d, n));
                }
            }
            best.map(|b| b.2)
        })
    }

    /// The face a name means in the road of join `join`, `choose` taking one of the faces the
    /// builder made that lie near where the name says (each with how far its centre is, `near`).
    fn find_choosing(
        &self,
        image: &CourseImage,
        key: &FaceKey,
        join: usize,
        choose: impl Fn(&[(f64, usize)]) -> Option<usize>,
    ) -> Result<usize, String> {
        match *key {
            FaceKey::Stage { stage, face, kind } => {
                let n = *self.by_origin(image).get(&(stage, face)).ok_or_else(|| {
                    format!("stage {stage} has no face {face} in the built course")
                })?;
                let found = image.origin[n].map_or(0, |o| u16::from(o.kind));
                if kind != ANY_KIND && found != kind {
                    return Err(format!(
                        "face {face} of stage {stage} is of picture {found}, not {kind}"
                    ));
                }
                Ok(n)
            }
            FaceKey::Piece {
                at,
                side,
                out,
                up,
                kind,
            } => {
                let (centre, _, left) = self
                    .frame
                    .point_at(join, at)
                    .ok_or_else(|| format!("no place {at} m along the road"))?;
                let sign = if side == Side::Left { 1.0 } else { -1.0 };
                let want = [
                    centre.0 + left.0 * sign * out,
                    up,
                    centre.1 + left.1 * sign * out,
                ];
                choose(&self.near(image, want, kind)).ok_or_else(|| {
                    format!(
                        "no face of picture {kind} made by the builder at {at} m, {out} m to the {} of the route, {up} m high (within {FIND_WITHIN} m)",
                        if side == Side::Left { "left" } else { "right" }
                    )
                })
            }
            FaceKey::Centre {
                at,
                kind: OBJECT_KIND,
            } => self.object_near(image, at).ok_or_else(|| {
                format!(
                    "no object standing at ({}, {}, {}) m (within {OBJECT_WITHIN} m)",
                    at[0], at[1], at[2]
                )
            }),
            FaceKey::Centre { at, kind } => choose(&self.near(image, at, kind)).ok_or_else(|| {
                format!(
                    "no face of picture {kind} made by the builder with its centre at ({}, {}, {}) m (within {FIND_WITHIN} m)",
                    at[0], at[1], at[2]
                )
            }),
        }
    }

    /// The faces the builder made whose centres lie within `FIND_WITHIN` of `want` (metres), of
    /// picture `kind`, each with how far its centre is; with none of that picture, the faces with
    /// their centres where the name says (within `SAME_CENTRE`): a face keeps its name when its
    /// texture is changed.
    fn near(&self, image: &CourseImage, want: [f64; 3], kind: u16) -> Vec<(f64, usize)> {
        let (cx, cz) = cell(want[0], want[2]);
        let mut of_kind = Vec::new();
        let mut any = Vec::new();
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                for &(n, c) in self.made(image).get(&(x, z)).into_iter().flatten() {
                    let d = ((c[0] - want[0]).powi(2)
                        + (c[1] - want[1]).powi(2)
                        + (c[2] - want[2]).powi(2))
                    .sqrt();
                    if d > FIND_WITHIN {
                        continue;
                    }
                    if self.has_picture(image, n, kind) {
                        of_kind.push((d, n));
                    } else if d <= SAME_CENTRE {
                        any.push((d, n));
                    }
                }
            }
        }
        if of_kind.is_empty() { any } else { of_kind }
    }
}

impl Finder<'_> {
    /// The corner (face, corner number) of a face the builder made, of picture `kind`, that lies
    /// nearest one of `anchors` and within `CORNER_WITHIN` of it, the face not one of `taken`. Of
    /// corners that lie as near (to a millimetre), the one numbered `prefer`.
    fn corner_near(
        &self,
        image: &CourseImage,
        anchors: &[[f64; 3]],
        kind: u16,
        prefer: usize,
        taken: &[usize],
    ) -> Option<(usize, usize)> {
        // The nearest (to a millimetre), then the corner the entry named, then the lowest face and
        // corner number: the choice does not depend on the order the table holds the faces in.
        let mut best: Option<(i64, bool, usize, usize)> = None;
        for &(n, _) in self.made(image).values().flatten() {
            if taken.contains(&n) || texture_of(&image.faces[n]) != kind {
                continue;
            }
            for k in 0..face_corners(image, &image.faces[n]).len() {
                let Some(p) = corner_place(image, &image.faces[n], k) else {
                    continue;
                };
                for a in anchors {
                    let d = ((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2) + (p[2] - a[2]).powi(2))
                        .sqrt();
                    if d <= CORNER_WITHIN {
                        let rank = ((d * 1000.0).round() as i64, k != prefer, n, k);
                        if best.is_none_or(|b| rank < b) {
                            best = Some(rank);
                        }
                    }
                }
            }
        }
        best.map(|(_, _, n, k)| (n, k))
    }
}

fn cell(x: f64, z: f64) -> (i32, i32) {
    ((x / GRID).floor() as i32, (z / GRID).floor() as i32)
}

/// The corner slots of a face that are corner `k`: itself and the slots that name the same point (a
/// triangle's fourth corner repeats its third, and the second triangle of the face is drawn with
/// that slot's light and opacity, so a corner's light must reach both).
fn slots_at_corner(face: &FaceBytes, k: usize) -> Vec<usize> {
    let point = dword(face, 4 + 4 * k);
    (0..4)
        .filter(|&j| j == k || dword(face, 4 + 4 * j) == point)
        .collect()
}

/// Corner `k` of a face (one sided) given lamp light as `lamp` says: the amount of the stage's
/// first lamp colour there (the game's lamp-lit faces have the second at none, or next to none).
/// A face that was not lamp lit has none of either at its other corners (the bytes held whatever
/// its copy left there); one left with none at any corner is not lamp lit.
fn lamp_corner(face: &mut FaceBytes, k: usize, lamp: LightBy) {
    let (a, b) = (lamp_fade::LAMP_A_AT, lamp_fade::LAMP_B_AT);
    if !lamp_fade::is_lamp_lit(face) {
        face[a..b + 4].fill(0);
    }
    for slot in slots_at_corner(face, k) {
        face[a + slot] = lamp.apply(face[a + slot]);
    }
    let lit = face[a..b + 4].iter().any(|&v| v != 0);
    let bits = if lit {
        switches(face) | LAMP_LIT_BIT
    } else {
        switches(face) & !LAMP_LIT_BIT
    };
    face[2..4].copy_from_slice(&bits.to_le_bytes());
}

/// A face's corner `k` (its `k`th named point) in metres.
fn corner_place(image: &CourseImage, face: &FaceBytes, k: usize) -> Option<[f64; 3]> {
    if k >= face_corners(image, face).len() {
        return None;
    }
    let p = *image.points.get(dword(face, 4 + 4 * k) as usize)?;
    Some(p.map(metres))
}

fn units(m: f64) -> i32 {
    (m * f64::from(UNIT)).round() as i32
}

/// The share of the normal of the corners (in the engine's order) that points up, signed: positive
/// where the face looks up.
fn up_share(c: &[[f64; 3]; 4]) -> f64 {
    let (u, w) = (
        [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]],
        [c[2][0] - c[0][0], c[2][1] - c[0][1], c[2][2] - c[0][2]],
    );
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l > 0.0 { n[1] / l } else { 0.0 }
}

/// What is done with a face an edit hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hiding {
    /// The face is taken away and the faces after it numbered on.
    Remove,
    /// The face keeps its number and is given this type byte, which nothing draws: every other face
    /// keeps its number too, so the course is the edit list's over the course before it.
    Mark(u8),
}

/// An edit that did not apply, and why: the build leaves it out and goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedEdit {
    /// The line of the edit in the joins text.
    pub line: usize,
    /// The edit's place in the list (from 1).
    pub index: usize,
    pub reason: String,
}

/// What `apply` did with the edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// How many edits were applied.
    pub applied: usize,
    /// The edits that could not be, in their order.
    pub skipped: Vec<SkippedEdit>,
    /// What the report says of how names were matched: a line for each edit that found a face of
    /// its merge other than by the name it holds (`line`, how).
    pub notes: Vec<(usize, usize, String)>,
}

impl Applied {
    /// What the edits that were left out and the ones that found their faces another way say, as
    /// lines for a report, the edits named by their place in the list (a build from a document and
    /// one from the same tables of a joins file say the same).
    pub fn notes_lines(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .skipped
            .iter()
            .map(|s| format!("edit {} was left out: {}", s.index, s.reason))
            .collect();
        out.extend(
            self.notes
                .iter()
                .map(|(_, index, how)| format!("edit {index}: {how}")),
        );
        if out.len() > MOST_NOTE_LINES {
            let more = out.len() - MOST_NOTE_LINES;
            out.truncate(MOST_NOTE_LINES);
            out.push(format!("and {more} more"));
        }
        out
    }
}

/// Applies the edits to the finished course `image`, taking hidden faces away. `frame` measures the
/// made faces' names. An edit that cannot be applied (a name that finds no face, a corner a face does
/// not have, a marker, a move of more than `MOST_MOVE` metres) is left out and listed, and the rest
/// are applied: a document written for an older builder still builds.
pub fn apply(
    image: &mut CourseImage,
    edits: &[PlanEdit],
    frame: &RouteFrame,
    textures: &[u32],
) -> Applied {
    apply_hiding(image, edits, frame, textures, Hiding::Remove)
}

/// `apply` with a table that has the textures the edits add (`TextureTable::grow_for`).
pub fn apply_with(
    image: &mut CourseImage,
    edits: &[PlanEdit],
    frame: &RouteFrame,
    table: &TextureTable,
) -> Applied {
    apply_hiding_with(image, edits, frame, table, Hiding::Remove)
}

/// `apply`, with the way hidden faces are left said.
pub fn apply_hiding(
    image: &mut CourseImage,
    edits: &[PlanEdit],
    frame: &RouteFrame,
    textures: &[u32],
    hiding: Hiding,
) -> Applied {
    apply_hiding_with(image, edits, frame, &TextureTable::of(textures), hiding)
}

/// `apply_hiding` with a table that has the textures the edits add.
pub fn apply_hiding_with(
    image: &mut CourseImage,
    edits: &[PlanEdit],
    frame: &RouteFrame,
    table: &TextureTable,
    hiding: Hiding,
) -> Applied {
    let mut done = Applied::default();
    if edits.is_empty() {
        return done;
    }
    // The edits are applied in their order, each found and measured in the course the edits before
    // it left: a face the editor names is named as the editor shows it, and the editor shows the
    // course with every entry before the new one applied.
    let mut finder = Finder::new(frame);
    let mut hidden: Vec<usize> = Vec::new();
    for (index, e) in edits.iter().enumerate() {
        let mut note = None;
        match apply_one(image, &mut finder, &mut hidden, table, e, &mut note) {
            Ok(()) => {
                done.applied += 1;
                if let Some(how) = note {
                    done.notes.push((e.line, index + 1, how));
                }
            }
            Err(reason) => done.skipped.push(SkippedEdit {
                line: e.line,
                index: index + 1,
                reason,
            }),
        }
    }
    if !hidden.is_empty() {
        hidden.sort_unstable();
        hidden.dedup();
        match hiding {
            Hiding::Remove => image.retain_faces(|n, _| hidden.binary_search(&n).is_err()),
            Hiding::Mark(kind) => {
                for &n in &hidden {
                    image.faces[n][0] = kind;
                }
            }
        }
    }
    done
}

/// Face `n`'s own picture and its second set (table entries), the finder told when the first
/// changed: names written before that still say the old one.
fn set_pictures(image: &mut CourseImage, finder: &mut Finder, n: usize, first: u16, second: u16) {
    let was = texture_of(&image.faces[n]);
    set_textures(&mut image.faces[n], first, second);
    if was != first {
        finder.retextured(n, was);
    }
}

/// The faces `keys` name, all found before any is changed (one that is not there refuses the whole
/// entry), each once.
fn find_all(
    image: &CourseImage,
    finder: &Finder,
    keys: &[FaceKey],
    find: &dyn Fn(&CourseImage, &Finder, &FaceKey) -> Result<usize, String>,
) -> Result<Vec<usize>, String> {
    let mut found = Vec::with_capacity(keys.len());
    let mut seen = std::collections::HashSet::with_capacity(keys.len());
    for key in keys {
        let n = find(image, finder, key)?;
        if seen.insert(n) {
            found.push(n);
        }
    }
    Ok(found)
}

/// One edit applied to `image`. Nothing of the course is changed when it is refused. `note` is set to
/// how a merge found its corners when it was not by their names.
fn apply_one(
    image: &mut CourseImage,
    finder: &mut Finder,
    hidden: &mut Vec<usize>,
    table: &TextureTable,
    e: &PlanEdit,
    note: &mut Option<String>,
) -> Result<(), String> {
    let textures: &[u32] = &table.kinds;
    let find = |image: &CourseImage, finder: &Finder, key: &FaceKey| -> Result<usize, String> {
        let n = finder.find(image, key, e.road)?;
        if !is_geometry(&image.faces[n]) {
            return Err("the face named is not a drawn face".to_owned());
        }
        Ok(n)
    };
    let corner = |image: &CourseImage, face: usize, k: usize, by: [f64; 3]| {
        if by.iter().any(|v| !v.is_finite() || v.abs() > MOST_MOVE) {
            return Err(format!("a move of more than {MOST_MOVE} m"));
        }
        let p = corner_place(image, &image.faces[face], k)
            .ok_or_else(|| format!("face has no corner {k}"))?;
        Ok([
            units(p[0] + by[0]),
            units(p[1] + by[1]),
            units(p[2] + by[2]),
        ])
    };
    // A name that is of an object (a marker) finds it; every other edit is of drawn faces.
    let find_or_object = |image: &CourseImage,
                          finder: &Finder,
                          key: &FaceKey|
     -> Result<usize, String> {
        let n = finder.find(image, key, e.road)?;
        if is_object(&image.faces[n]) {
            if finder.gone.contains(&n) {
                return Err("the object is gone: an entry before this one took it away".to_owned());
            }
        } else if !is_geometry(&image.faces[n]) {
            return Err("the face named is not a drawn face".to_owned());
        }
        Ok(n)
    };
    match &e.edit {
        Edit::Hide(key) => {
            let n = find_or_object(image, finder, key)?;
            if is_object(&image.faces[n]) {
                finder.took_away(n);
            }
            hidden.push(n);
        }
        Edit::HideFaces(keys) => {
            // Found all before any is taken away: one that is not there refuses the entry whole.
            let found = find_all(image, finder, keys, &find_or_object)?;
            for n in found {
                if is_object(&image.faces[n]) {
                    finder.took_away(n);
                }
                hidden.push(n);
            }
        }
        Edit::MoveCorners { corners, by } => {
            // Found all, and where each goes, before any moves: a face named by its centre is
            // elsewhere once a corner of it has moved.
            let mut moves = Vec::with_capacity(corners.len());
            for c in corners {
                let n = find(image, finder, &c.face)?;
                moves.push((n, c.corner, corner(image, n, c.corner, *by)?));
            }
            for (n, k, to) in moves {
                move_corner(image, finder, n, k, to);
            }
        }
        Edit::Corner {
            face,
            corner: k,
            by,
            turn,
        } => {
            let n = find_or_object(image, finder, face)?;
            if is_object(&image.faces[n]) {
                move_object(image, n, *by, *turn)?;
            } else {
                if turn.is_some() {
                    return Err("only an object turns".to_owned());
                }
                let to = corner(image, n, *k, *by)?;
                move_corner(image, finder, n, *k, to);
            }
        }
        Edit::Stance {
            face,
            turn,
            lean,
            heading,
            size,
        } => {
            let n = find_or_object(image, finder, face)?;
            if !is_object(&image.faces[n]) {
                return Err("only an object has a stance".to_owned());
            }
            stand_object(&mut image.faces[n], *turn, *lean, *heading, *size);
        }
        Edit::Lay {
            corners,
            record,
            texture,
            over,
        } => {
            let slot = |kind: u32| -> Result<u16, String> {
                if kind == 0 {
                    return Ok(0);
                }
                let at = textures
                    .iter()
                    .skip(1)
                    .position(|k| *k == kind)
                    .map(|at| at + 1)
                    .ok_or_else(|| format!("the course's textures have none of kind {kind}"))?;
                u16::try_from(at).map_err(|_| "texture entry out of range".to_owned())
            };
            let mut template = *record;
            set_textures(&mut template, slot(*texture)?, slot(*over)?);
            let places: Vec<[i32; 3]> = corners.iter().map(|c| c.map(units)).collect();
            let made = laid_face(image, template, &places);
            image.origin.resize(image.faces.len(), None);
            image.faces.push(made);
            image.origin.push(None);
            finder.add(image, image.faces.len() - 1);
        }
        Edit::Split(keys) => {
            let found = find_all(image, finder, keys, &find)?;
            split(image, hidden, &found)?;
        }
        Edit::Cut {
            faces,
            at,
            across,
            exact_look,
        } => {
            let plane = knife::Plane {
                at: at.map(|v| v * f64::from(UNIT)),
                across: *across,
            };
            cut(
                image,
                finder,
                hidden,
                table,
                faces,
                plane,
                *exact_look,
                &find,
            )?;
        }
        Edit::Sculpt { moves } => {
            if sculpt_edit::apply(image, moves) == 0 {
                return Err("no point of the course lies where the stroke moved ground".to_owned());
            }
            finder.forget_made();
        }
        Edit::Merge { corners, place } => {
            let mut found: Vec<Option<(usize, usize)>> = Vec::with_capacity(corners.len());
            let mut why: Vec<Option<String>> = Vec::with_capacity(corners.len());
            for c in corners {
                // A corner named with its place is of the face, among those the name finds, whose
                // corner lies there; a face the entry has found already is not found again.
                let got = match c.place {
                    Some(place) => {
                        let taken: Vec<usize> = found.iter().flatten().map(|f| f.0).collect();
                        finder
                            .find_corner(
                                image,
                                &c.corner.face,
                                e.road,
                                c.corner.corner,
                                place,
                                &taken,
                            )
                            .and_then(|n| {
                                if is_geometry(&image.faces[n]) {
                                    Ok(n)
                                } else {
                                    Err("the face named is not a drawn face".to_owned())
                                }
                            })
                    }
                    None => find(image, finder, &c.corner.face),
                };
                match got {
                    Ok(n) if found.iter().flatten().any(|f| f.0 == n) => {
                        // Two names that find one face (it was made as two): the later corner
                        // is looked for by its place, as one whose face is gone.
                        found.push(None);
                        why.push(Some("a merge joins corners of different faces".to_owned()));
                    }
                    Ok(n) => {
                        found.push(Some((n, c.corner.corner)));
                        why.push(None);
                    }
                    Err(w) => {
                        found.push(None);
                        why.push(Some(w));
                    }
                }
            }
            if found.iter().any(Option::is_none) {
                // A made face the builder no longer makes: its corner is still a place the
                // others meet at, so the corner of a made face that lies there is the one.
                let mut anchors = Vec::new();
                for &(n, k) in found.iter().flatten() {
                    let p = corner_place(image, &image.faces[n], k)
                        .ok_or_else(|| format!("face has no corner {k}"))?;
                    anchors.push(p);
                }
                if anchors.is_empty() {
                    return Err(why.into_iter().flatten().next().unwrap_or_default());
                }
                let mut ways = Vec::new();
                for (i, c) in corners.iter().enumerate() {
                    if found[i].is_some() {
                        continue;
                    }
                    let kind = match c.corner.face {
                        FaceKey::Centre { kind, .. } | FaceKey::Piece { kind, .. } => kind,
                        FaceKey::Stage { .. } => {
                            return Err(why[i].take().unwrap_or_default());
                        }
                    };
                    let taken: Vec<usize> = found.iter().flatten().map(|f| f.0).collect();
                    let Some(at) =
                        finder.corner_near(image, &anchors, kind, c.corner.corner, &taken)
                    else {
                        return Err(format!(
                            "{}; no corner of a face of picture {kind} lies within {CORNER_WITHIN} m of the other corners",
                            why[i].take().unwrap_or_default()
                        ));
                    };
                    found[i] = Some(at);
                    ways.push(format!("corner{}", i + 1));
                }
                *note = Some(format!(
                    "{} of the merge found by the corners' places, not by the face's centre",
                    ways.join(", ")
                ));
            }
            let found: Vec<(usize, usize)> = found.into_iter().flatten().collect();
            let mut faces = Vec::with_capacity(found.len());
            let mut here = Vec::with_capacity(found.len());
            for &(n, k) in &found {
                if faces.contains(&n) {
                    return Err("a merge joins corners of different faces".to_owned());
                }
                faces.push(n);
                here.push(corner(image, n, k, [0.0; 3])?);
            }
            if faces.len() < 2 {
                return Err("a merge joins corners of two or more faces".to_owned());
            }
            let at: Vec<[f64; 3]> = here.iter().map(|p| p.map(metres)).collect();
            let to = place.place(&at).map(units);
            // A merge that moves nothing says so: the corners it found are not the ones meant
            // (a name that two faces lying on one another share finds the other), or are met.
            if here.iter().all(|p| *p == to) {
                return Err(
                    "the corners it finds are at one place already: the merge moves none of them"
                        .to_owned(),
                );
            }
            for &(n, k) in &found {
                move_corner(image, finder, n, k, to);
            }
        }
        Edit::CornerLight { corners, light } => {
            // Found all before any is lit: one that is not there refuses the entry whole.
            let mut found = Vec::with_capacity(corners.len());
            for c in corners {
                if c.corner > 3 {
                    return Err(format!("face has no corner {}", c.corner));
                }
                found.push((find(image, finder, &c.face)?, c.corner));
            }
            for (n, k) in found {
                for slot in slots_at_corner(&image.faces[n], k) {
                    let at = LIGHTS_AT + slot;
                    image.faces[n][at] = light.apply(image.faces[n][at]);
                }
            }
        }
        Edit::TextureAdd { kind, record } => {
            // Made before the edits are applied (`TextureTable::grow_for`): refused here when it is not.
            table
                .find(*kind, record.as_deref())
                .ok_or_else(|| format!("the course's table has no room for kind {kind}"))?;
        }
        Edit::FacesTexture {
            faces,
            kind,
            first_only,
            orders,
            record,
        } => {
            // The first entry of the table of that kind. Kind 0 is none: the faces' own picture is
            // taken off and only the picture over it is drawn, as the game's water faces are.
            let slot = if *kind == 0 {
                0
            } else if let Some(record) = record {
                table
                    .find(*kind, Some(record))
                    .ok_or_else(|| format!("the course's table has no room for kind {kind}"))?
            } else {
                textures
                    .iter()
                    .skip(1)
                    .position(|k| k == kind)
                    .map(|at| at + 1)
                    .ok_or_else(|| format!("the course's textures have none of kind {kind}"))?
            };
            let slot = u16::try_from(slot).map_err(|_| "texture entry out of range".to_owned())?;
            let found = find_all(image, finder, faces, &find)?;
            for n in found {
                // As the editor's own texture change: both triangles take it when the face has a
                // second texture of its own.
                let second = second_texture_of(&image.faces[n]);
                set_pictures(
                    image,
                    finder,
                    n,
                    slot,
                    if second == 0 || *first_only || slot == 0 {
                        second
                    } else {
                        slot
                    },
                );
                // The corner orders (the type bytes' low three bits) when the entry gives them.
                if let Some(order) = orders[0] {
                    let face = &mut image.faces[n];
                    face[0] = (face[0] & !7) | order;
                }
                if let Some(order) = orders[1] {
                    let face = &mut image.faces[n];
                    face[0x20] = (face[0x20] & !7) | order;
                }
            }
        }
        Edit::CornerOpacity { corners, opacity } => {
            let mut found = Vec::with_capacity(corners.len());
            for c in corners {
                if c.corner > 3 {
                    return Err(format!("face has no corner {}", c.corner));
                }
                found.push((find(image, finder, &c.face)?, c.corner));
            }
            for (n, k) in found {
                let face = &mut image.faces[n];
                let mut now: [u8; 4] = std::array::from_fn(|i| face[OPACITY_AT + i]);
                for slot in slots_at_corner(face, k) {
                    now[slot] = opacity.apply(now[slot]);
                }
                set_second_opacity(face, now);
            }
        }
        Edit::CornerLamp { corners, lamp } => {
            let mut found = Vec::with_capacity(corners.len());
            for c in corners {
                if c.corner > 3 {
                    return Err(format!("face has no corner {}", c.corner));
                }
                let n = find(image, finder, &c.face)?;
                if image.faces[n][0] & TWO_SIDED != 0 {
                    return Err(
                        "a face drawn from both sides keeps its back's light where lamp light would be"
                            .to_owned(),
                    );
                }
                found.push((n, c.corner));
            }
            for (n, k) in found {
                lamp_corner(&mut image.faces[n], k, *lamp);
            }
        }
        Edit::FacesOver { faces, kind } => {
            let slot = match kind {
                None => None,
                Some(kind) => {
                    let slot = textures
                        .iter()
                        .skip(1)
                        .position(|k| k == kind)
                        .map(|at| at + 1)
                        .ok_or_else(|| format!("the course's textures have none of kind {kind}"))?;
                    Some(u16::try_from(slot).map_err(|_| "texture entry out of range".to_owned())?)
                }
            };
            let found = find_all(image, finder, faces, &find)?;
            for n in found {
                let face = &mut image.faces[n];
                match slot {
                    Some(slot) => {
                        // Laid as the face's own picture is; shown whole where it showed none.
                        face[0x20] = face[0] & 7;
                        let first = texture_of(face);
                        set_textures(face, first, slot);
                        let shown = (0..4).any(|k| {
                            let byte = face[OPACITY_AT + k];
                            (if k == 3 { byte & !WAY_BITS } else { byte }) != 0
                        });
                        if !shown {
                            set_second_opacity(face, [0xFF; 4]);
                        }
                    }
                    None => {
                        face[0x20] = 0;
                        let first = texture_of(face);
                        set_textures(face, first, 0);
                        set_second_opacity(face, [0; 4]);
                    }
                }
            }
        }
        Edit::FacesLook { faces, look } => {
            let slot = |kind: u32| -> Result<u16, String> {
                if kind == 0 {
                    return Ok(0);
                }
                let at = textures
                    .iter()
                    .skip(1)
                    .position(|&k| k == kind)
                    .ok_or_else(|| format!("the course's textures have none of kind {kind}"))?;
                u16::try_from(at + 1).map_err(|_| "texture entry out of range".to_owned())
            };
            let (first, second) = (slot(look.texture)?, slot(look.over_texture)?);
            let found = find_all(image, finder, faces, &find)?;
            for n in found {
                set_pictures(image, finder, n, first, second);
                let face = &mut image.faces[n];
                face[0] = look.type_byte;
                face[2..4].copy_from_slice(&look.switches.to_le_bytes());
                face[0x20] = look.over_type_byte;
                set_second_opacity(face, look.opacity);
            }
        }
        Edit::FacesSwitches { faces, set, clear } => {
            let found = find_all(image, finder, faces, &find)?;
            for n in found {
                let face = &mut image.faces[n];
                let word = (switches(face) & !clear) | set;
                face[2..4].copy_from_slice(&word.to_le_bytes());
            }
        }
        Edit::Texture { face, from } => {
            let (n, f) = (find(image, finder, face)?, find(image, finder, from)?);
            let (texture, second) = (
                texture_of(&image.faces[f]),
                second_texture_of(&image.faces[f]),
            );
            set_pictures(image, finder, n, texture, second);
        }
        Edit::Quad {
            like,
            corners,
            flip,
            shape,
        } => {
            if !(3..=4).contains(&corners.len()) {
                return Err("a quad has three or four corners".to_owned());
            }
            let mut template = image.faces[find(image, finder, like)?];
            if let Some(s) = shape {
                if *s >= 0x10 {
                    return Err("a shape is a number below 16".to_owned());
                }
                template[0] = *s;
            }
            let places = corners
                .iter()
                .map(|a| corner(image, find(image, finder, &a.face)?, a.corner, a.by))
                .collect::<Result<Vec<_>, _>>()?;
            let made = quad_face(image, template, &places, *flip);
            image.origin.resize(image.faces.len(), None);
            image.faces.push(made);
            image.origin.push(None);
            finder.add(image, image.faces.len() - 1);
        }
    }
    Ok(())
}

/// A face of `template`'s record over `places` (the engine's corner order; a triangle has three),
/// each corner a new point.
fn laid_face(image: &mut CourseImage, template: FaceBytes, places: &[[i32; 3]]) -> FaceBytes {
    let mut face = template;
    let mut last = 0u32;
    for k in 0..4 {
        let n = match places.get(k) {
            Some(p) => {
                let n = image.points.len() as u32;
                image.points.push(*p);
                n
            }
            None => last,
        };
        last = n;
        set_dword(&mut face, 4 + 4 * k, n);
    }
    face
}

/// The faces `found` split off the others: each of their corners that a face not among them (and
/// not taken away) also has, as the same point or at the same place, gets a point of its own, which
/// the faces among them that share it use. The new point stands the least step the course holds
/// (a 65536th of a metre on each axis) toward the middle of those faces, so that the editor, which
/// joins corners by their places, keeps them apart from the others' when either is moved; no gap
/// shows. The faces keep their numbers. Refused: faces that share no corner with others.
fn split(image: &mut CourseImage, hidden: &[usize], found: &[usize]) -> Result<(), String> {
    let set: std::collections::HashSet<usize> = found.iter().copied().collect();
    let corners: Vec<Vec<u32>> = found
        .iter()
        .map(|&n| corner_numbers(image, &image.faces[n]))
        .collect();
    let mut points_outside: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut places_outside: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
    for (n, face) in image.faces.iter().enumerate() {
        if set.contains(&n) || hidden.contains(&n) {
            continue;
        }
        let used = if is_geometry(face) {
            corner_numbers(image, face)
        } else if is_object(face) {
            vec![dword(face, 4)]
        } else {
            continue;
        };
        for p in used {
            points_outside.insert(p);
            if let Some(&place) = image.points.get(p as usize) {
                places_outside.insert(place);
            }
        }
    }
    let shared = rc2k_program::face_copy::split_points(&corners, |p| {
        points_outside.contains(&p)
            || image
                .points
                .get(p as usize)
                .is_some_and(|place| places_outside.contains(place))
    });
    if shared.is_empty() {
        return Err("the faces share no corner with others".to_owned());
    }
    // Each copy a step toward the middle of the faces among them that use the point.
    let first = image.points.len() as u32;
    for &p in &shared {
        let place = image.points[p as usize];
        let users: Vec<[f64; 3]> = found
            .iter()
            .zip(&corners)
            .filter(|(_, c)| c.contains(&p))
            .filter_map(|(&n, _)| centre_of(image, &image.faces[n]))
            .collect();
        let toward: [f64; 3] = std::array::from_fn(|k| {
            users.iter().map(|c| c[k]).sum::<f64>() / users.len().max(1) as f64
        });
        let step = |k: usize| {
            let d = toward[k] * f64::from(UNIT) - f64::from(place[k]);
            if d > 0.5 {
                1
            } else if d < -0.5 {
                -1
            } else {
                0
            }
        };
        image
            .points
            .push(std::array::from_fn(|k| place[k].saturating_add(step(k))));
    }
    for &n in found {
        for k in 0..4 {
            let p = dword(&image.faces[n], 4 + 4 * k);
            if let Some(at) = shared.iter().position(|&s| s == p) {
                set_dword(&mut image.faces[n], 4 + 4 * k, first + at as u32);
            }
        }
    }
    Ok(())
}

/// The bytes of a face's record that it keeps per corner: the lights, the opacities of the picture
/// over its own, and the back's two.
const CORNER_BYTES: [usize; 4] = [LIGHTS_AT, OPACITY_AT, 0x28, 0x2C];

/// A face's corner points in its order (three for a triangle, whose fourth names its third).
fn corner_numbers(image: &CourseImage, face: &FaceBytes) -> Vec<u32> {
    let named = |k: usize| dword(face, 4 + 4 * k);
    let count = if named(3) == named(2) || named(3) as usize >= image.points.len() {
        3
    } else {
        4
    };
    (0..count).map(named).collect()
}

/// How face `n`'s own picture and the one over it are laid (`knife::Laying`): by the face's own
/// picture corners where it has them, else by its textures' records (the course table's own, else
/// the game's record of the kind). Refused: a texture whose record is not known.
fn pictures_of(
    image: &CourseImage,
    table: &TextureTable,
    n: usize,
) -> Result<(knife::Laying, knife::Laying), String> {
    let face = &image.faces[n];
    let laid = |texture: u16, order: u8| -> Result<knife::Laying, String> {
        if texture == 0 {
            return Ok(knife::Laying::None);
        }
        let at = usize::from(texture);
        let record = table
            .record(at)
            .ok_or_else(|| format!("the record of texture {texture} is not known"))?;
        let kind = table.kinds.get(at).copied().unwrap_or(0);
        knife::Laying::of_record(record, order, kind)
            .ok_or_else(|| format!("the record of texture {texture} is cut short"))
    };
    let key = n as u32;
    let own = image.pictures.get(&key).copied();
    let own_over = image.pictures.get(&(key | OVER_PICTURE)).copied();
    let first = match own {
        Some(corners) => knife::Laying::Corners(corners),
        None => laid(texture_of(face), face[0] & 7)?,
    };
    let over = if second_texture_of(face) == 0 {
        knife::Laying::None
    } else {
        match (own_over, own) {
            (Some(corners), _) | (None, Some(corners)) => knife::Laying::Corners(corners),
            (None, None) => laid(second_texture_of(face), face[0x20] & 7)?,
        }
    };
    Ok((first, over))
}

/// The faces `keys` cut along `plane` (course units): each is laid again as its pieces at the end of
/// the course (the face itself taken away), and so is each face beside one, sharing the edge the cut
/// crosses (with the new corner on that edge). `exact_look`: each face cut as its two triangles,
/// else into the simplest pieces where `knife::evenly_laid` says its look stays. Refused: a name
/// that finds no face, a line that crosses none of them, a face the knife cannot cut.
#[allow(clippy::too_many_arguments)] // The apply's own state, as each kind of edit is given it.
fn cut(
    image: &mut CourseImage,
    finder: &mut Finder,
    hidden: &mut Vec<usize>,
    table: &TextureTable,
    keys: &[FaceKey],
    plane: knife::Plane,
    exact_look: bool,
    find: &dyn Fn(&CourseImage, &Finder, &FaceKey) -> Result<usize, String>,
) -> Result<(), String> {
    let found = find_all(image, finder, keys, find)?;
    let shape = |image: &CourseImage, n: usize| knife::Face {
        number: n as u32,
        corners: corner_numbers(image, &image.faces[n])
            .into_iter()
            .map(|p| image.points[p as usize])
            .collect(),
        simplest: false,
    };
    // A face whose pictures cannot be told is cut as its triangles (refused below if it is cut).
    let faces: Vec<knife::Face> = found
        .iter()
        .filter(|n| !hidden.contains(n))
        .map(|&n| {
            let face = shape(image, n);
            let simplest = !exact_look
                && pictures_of(image, table, n)
                    .is_ok_and(|(first, over)| knife::evenly_laid(&face.corners, &[first, over]));
            knife::Face { simplest, ..face }
        })
        .collect();
    // The faces with a corner where a face cut has one: those that may share an edge it crosses.
    let reach = knife::SAME_PLACE.max(1);
    let key = |p: [i32; 3]| p.map(|v| i64::from(v).div_euclid(reach));
    let mut places: std::collections::HashSet<[i64; 3]> = std::collections::HashSet::new();
    for face in &faces {
        for &p in &face.corners {
            let c = key(p);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        places.insert([c[0] + dx, c[1] + dy, c[2] + dz]);
                    }
                }
            }
        }
    }
    let beside: Vec<knife::Face> = (0..image.faces.len())
        .filter(|&n| is_geometry(&image.faces[n]) && !hidden.contains(&n))
        .filter(|&n| {
            corner_numbers(image, &image.faces[n])
                .iter()
                .any(|&p| places.contains(&key(image.points[p as usize])))
        })
        .map(|n| shape(image, n))
        .collect();
    let plan = knife::plan(&faces, &beside, plane)?;
    if !plan.faces.iter().any(|f| f.cut) {
        return Err("the cut's line crosses none of its faces".to_owned());
    }
    // Each face's picture worked out before anything changes: one that cannot be cut refuses the
    // entry whole.
    let pictures = plan
        .faces
        .iter()
        .map(|f| pictures_of(image, table, f.face as usize))
        .collect::<Result<Vec<_>, _>>()?;
    let first_point = image.points.len() as u32;
    image.points.extend_from_slice(&plan.points);
    image.origin.resize(image.faces.len(), None);
    for (cut, (first, over)) in plan.faces.iter().zip(pictures) {
        let n = cut.face as usize;
        let old = image.faces[n];
        hidden.push(n);
        for piece in &cut.pieces {
            let mut record = old;
            let count = piece.corners.len();
            for k in 0..4 {
                // A triangle's fourth corner is its third.
                let corner = &piece.corners[k.min(count - 1)];
                let point = match *corner {
                    knife::PieceCorner::Own(c) => dword(&old, 4 + 4 * c),
                    knife::PieceCorner::Edge { point, .. } => first_point + point as u32,
                };
                set_dword(&mut record, 4 + 4 * k, point);
                for at in CORNER_BYTES {
                    let values = [old[at], old[at + 1], old[at + 2], old[at + 3]];
                    record[at + k] = knife::mixed(values, corner);
                }
            }
            let places: Vec<[i32; 3]> = (0..count)
                .map(|k| image.points[dword(&record, 4 + 4 * k) as usize])
                .collect();
            let (own, own_over) = knife::piece_pictures(&first, &over, &piece.corners, &places);
            let made = image.faces.len() as u32;
            image.faces.push(record);
            image.origin.push(None);
            if let Some(corners) = own {
                image.pictures.insert(made, corners);
            }
            if let Some(corners) = own_over {
                image.pictures.insert(made | OVER_PICTURE, corners);
            }
            let made = made as usize;
            finder.add(image, made);
        }
    }
    Ok(())
}

/// The object `n` moved by `by` metres and turned to `turn` degrees: its record stands on a point
/// of its own at the new place (the old point is left, unused), on the ground under it (the ground
/// it stood on when there is none). The object keeps its face number, so the editor shows the move
/// in the scene as it is.
fn move_object(
    image: &mut CourseImage,
    n: usize,
    by: [f64; 3],
    turn: Option<f64>,
) -> Result<(), String> {
    if by.iter().any(|v| !v.is_finite() || v.abs() > MOST_MOVE) {
        return Err(format!("a move of more than {MOST_MOVE} m"));
    }
    let mut record = image.faces[n];
    let now = *image
        .points
        .get(dword(&record, 4) as usize)
        .ok_or("the object has no place")?;
    let to = [
        units(metres(now[0]) + by[0]),
        units(metres(now[1]) + by[1]),
        units(metres(now[2]) + by[2]),
    ];
    let point = image.points.len() as u32;
    image.points.push(to);
    set_dword(&mut record, 4, point);
    if let Some(degrees) = turn {
        record[OBJECT_YAW] = angle_byte(degrees);
    }
    let above = to.map(metres);
    let among: Vec<usize> = (0..image.faces.len()).collect();
    if let Some((_, ground)) = ground_under(image, &among, above, None) {
        set_dword(&mut record, OBJECT_GROUND, ground as u32);
    }
    image.faces[n] = record;
    Ok(())
}

/// An angle byte (a turn is 256) of `degrees`.
fn angle_byte(degrees: f64) -> u8 {
    ((degrees / 360.0 * 256.0).round() as i64).rem_euclid(256) as u8
}

/// The object's record turned to `turn` degrees, leant `lean` about the level line of heading
/// `heading` and drawn `size` sixteenths of its model; its place and ground stay, so its name
/// still finds it.
fn stand_object(record: &mut FaceBytes, turn: f64, lean: f64, heading: f64, size: u8) {
    record[OBJECT_YAW] = angle_byte(turn);
    let lean = angle_byte(lean);
    record[OBJECT_LEAN] = lean;
    record[OBJECT_LEAN_HEADING] = if lean == 0 { 0 } else { angle_byte(heading) };
    record[OBJECT_SIZE] = size;
}

/// Face `n`'s corner `k` goes to `to`: the corner is a point of its own (the faces that shared the
/// old one keep it) and a face the builder made is found by its centre as it now is.
fn move_corner(image: &mut CourseImage, finder: &mut Finder, n: usize, k: usize, to: [i32; 3]) {
    let was = centre_of(image, &image.faces[n]);
    let point = image.points.len() as u32;
    image.points.push(to);
    // A triangle's fourth corner repeats its third: the copy follows.
    let triangle = dword(&image.faces[n], 16) == dword(&image.faces[n], 12);
    set_dword(&mut image.faces[n], 4 + 4 * k, point);
    if k == 2 && triangle {
        set_dword(&mut image.faces[n], 16, point);
    }
    finder.moved(image, n, was);
}

/// A face of `template`'s picture, light and switches over `ring_places` (listed round the
/// outline), its corners as new points. A flat face looks up unless `flip`.
fn quad_face(
    image: &mut CourseImage,
    template: FaceBytes,
    ring_places: &[[i32; 3]],
    flip: bool,
) -> FaceBytes {
    // The engine's corner order is 0, 1, 2, 3 with the triangles 0, 1, 2 and 3, 2, 1: a quad's ring
    // runs 0, 1, 3, 2; a triangle repeats its third corner as its fourth.
    let mut engine: [[i32; 3]; 4] = if ring_places.len() == 4 {
        [
            ring_places[0],
            ring_places[1],
            ring_places[3],
            ring_places[2],
        ]
    } else {
        [
            ring_places[0],
            ring_places[1],
            ring_places[2],
            ring_places[2],
        ]
    };
    let metres_of = |c: &[[i32; 3]; 4]| c.map(|p| p.map(metres));
    let template_flat = {
        // Flat when the template's own normal is mostly vertical.
        let t = face_corners(image, &template);
        t.len() >= 3 && {
            let tc = if t.len() == 4 {
                [t[0], t[1], t[2], t[3]]
            } else {
                [t[0], t[1], t[2], t[2]]
            };
            up_share(&tc).abs() > 0.7
        }
    };
    let up = up_share(&metres_of(&engine));
    let turn = if template_flat { up < 0.0 } else { false } != flip;
    if turn {
        // Reversed: 0 and 1 swap, 2 and 3 swap.
        engine = if ring_places.len() == 4 {
            [engine[1], engine[0], engine[3], engine[2]]
        } else {
            [engine[1], engine[0], engine[2], engine[2]]
        };
    }
    let mut face = template;
    // What the file holds only for the game to work out: the normals.
    face[0x18..0x20].fill(0);
    face[0x30..0x40].fill(0);
    let mut last = 0u32;
    for (k, p) in engine.iter().enumerate() {
        let n = if k == 3 && ring_places.len() == 3 {
            last
        } else {
            let n = image.points.len() as u32;
            image.points.push(*p);
            n
        };
        last = n;
        set_dword(&mut face, 4 + 4 * k, n);
    }
    face
}

#[cfg(test)]
mod tests {

    /// Merge corners named without their places.
    fn merging(keys: Vec<CornerKey>) -> Vec<MergeCorner> {
        keys.into_iter()
            .map(|corner| MergeCorner {
                corner,
                place: None,
            })
            .collect()
    }
    use super::super::course::tests::straight;
    use super::super::join_frame::StageSpan;
    use super::*;

    #[test]
    fn the_stages_an_edit_names_faces_of_by_their_pictures_are_listed() {
        let any = |stage| FaceKey::Stage {
            stage,
            face: 5,
            kind: ANY_KIND,
        };
        let by_picture = |stage| FaceKey::Stage {
            stage,
            face: 6,
            kind: 3,
        };
        let piece = FaceKey::Centre {
            at: [0.0; 3],
            kind: 3,
        };
        assert!(Edit::Hide(any(41)).stages_by_picture().is_empty());
        assert!(Edit::Hide(piece).stages_by_picture().is_empty());
        assert_eq!(Edit::Hide(by_picture(42)).stages_by_picture(), [42]);
        // Every face the edit names is looked at: the corners of a merge, the faces of a texture.
        let merge = Edit::Merge {
            corners: merging(vec![
                CornerKey {
                    face: any(41),
                    corner: 0,
                },
                CornerKey {
                    face: by_picture(43),
                    corner: 1,
                },
            ]),
            place: MergeAt::Middle,
        };
        assert_eq!(merge.stages_by_picture(), [43]);
        let texture = Edit::Texture {
            face: any(41),
            from: by_picture(44),
        };
        assert_eq!(texture.stages_by_picture(), [44]);
        let faces = Edit::FacesSwitches {
            faces: vec![by_picture(45), any(41), by_picture(46)],
            set: 1,
            clear: 0,
        };
        assert_eq!(faces.stages_by_picture(), [45, 46]);
    }

    /// A frame for `straight` courses: checkpoints along x at 8 m, the join between two
    /// stages over the first 3 and last 3.
    fn frame(n: usize) -> RouteFrame {
        let route: Vec<(f64, f64)> = (0..n).map(|i| (i as f64 * 8.0, 0.0)).collect();
        RouteFrame::new(
            route,
            vec![
                StageSpan {
                    number: 41,
                    first: 0,
                    last: 2,
                },
                StageSpan {
                    number: 42,
                    first: n - 3,
                    last: n - 1,
                },
            ],
        )
        .unwrap()
    }

    /// A course's texture table, as the kinds of its entries (the first is the empty one).
    const TABLE: [u32; 5] = [0, 100, 200, 32193, 300];

    /// `apply`, every edit applied: the number of them.
    fn applied(image: &mut CourseImage, edits: &[PlanEdit], frame: &RouteFrame) -> usize {
        let done = apply(image, edits, frame, &TABLE);
        assert_eq!(done.skipped, []);
        done.applied
    }

    /// `apply` of one edit that cannot be applied: why, and the line it was at.
    fn refused(image: &mut CourseImage, edit: PlanEdit, frame: &RouteFrame) -> (String, usize) {
        let done = apply(image, &[edit], frame, &TABLE);
        assert_eq!(done.applied, 0);
        let [skipped] = <[SkippedEdit; 1]>::try_from(done.skipped).unwrap();
        (skipped.reason, skipped.line)
    }

    fn tagged(n: usize) -> CourseImage {
        let mut image = straight(n, 0, 0);
        image.tag_origin(41);
        image
    }

    fn edit(edit: Edit) -> PlanEdit {
        PlanEdit {
            road: 0,
            join: [41, 42],
            line: 7,
            edit,
        }
    }

    fn stage_face(face: u32) -> FaceKey {
        FaceKey::Stage {
            stage: 41,
            face,
            kind: 3,
        }
    }

    #[test]
    fn a_face_is_hidden_and_the_ones_after_it_are_numbered_on() {
        let mut image = tagged(8);
        let frame = frame(8);
        let before = image.faces.len();
        let n = applied(&mut image, &[edit(Edit::Hide(stage_face(2)))], &frame);
        assert_eq!(n, 1);
        assert_eq!(image.faces.len(), before - 1);
        assert!(
            image
                .origin
                .iter()
                .all(|o| o.is_none_or(|o| (o.stage, o.face) != (41, 2)))
        );
        // The route is still one chain.
        assert!(image.chain().is_ok());
    }

    #[test]
    fn a_knife_cut_lays_a_face_again_as_pieces_that_show_their_parts_of_its_picture() {
        let mut image = tagged(8);
        let frame = frame(8);
        let before = image.faces.len();
        // The texture's record lays the page's first quarter on the corners.
        let mut record = [0u8; RECORD_BYTES];
        for c in 0..4usize {
            let (u, v) = (0x3F00 * (c as u16 & 1), 0x3F00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut table = TextureTable::of(&TABLE);
        table.game = vec![(32193, Box::new(record))];
        // Stage face 2 spans x 16 to 24 m: cut across x at 18 m.
        let cut = edit(Edit::Cut {
            faces: vec![stage_face(2)],
            at: [18.0, 0.0, 0.0],
            across: [1.0, 0.0, 0.0],
            exact_look: true,
        });
        let done = apply_with(&mut image, &[cut], &frame, &table);
        assert_eq!((done.applied, done.skipped.len()), (1, 0));
        // The face is gone and its pieces (each of its two triangles in two) are at the end, each
        // with its part of the picture.
        assert_eq!(image.faces.len(), before + 3);
        assert_eq!(image.pictures.len(), 4);
        let quarter = (0x3F00u32 << 8) / 4;
        for (&face, corners) in &image.pictures {
            let face = &image.faces[face as usize];
            for k in 0..4 {
                let p = image.points[dword(face, 4 + 4 * k) as usize];
                if p[0] == 18 * UNIT {
                    assert_eq!(corners[k][0], quarter);
                }
            }
        }
        // Cut into the simplest pieces: two quads (the face itself gone), each with its part of the
        // picture.
        let mut simplest = tagged(8);
        let cut = edit(Edit::Cut {
            faces: vec![stage_face(2)],
            at: [18.0, 0.0, 0.0],
            across: [1.0, 0.0, 0.0],
            exact_look: false,
        });
        let done = apply_with(&mut simplest, &[cut], &frame, &table);
        assert_eq!((done.applied, done.skipped.len()), (1, 0));
        assert_eq!(simplest.faces.len(), before + 1);
        assert_eq!(simplest.pictures.len(), 2);
        for (&face, corners) in &simplest.pictures {
            let face = &simplest.faces[face as usize];
            assert_ne!(dword(face, 4 + 4 * 3), dword(face, 4 + 4 * 2), "a quad");
            for k in 0..4 {
                let p = simplest.points[dword(face, 4 + 4 * k) as usize];
                if p[0] == 18 * UNIT {
                    assert_eq!(corners[k][0], quarter);
                }
            }
        }
        // The course's bit for the picture over a face's own is the interface's.
        assert_eq!(OVER_PICTURE, rc2k_program::built::OVER_PICTURE);
        // A cut whose line crosses none of its faces is left out.
        let mut image = tagged(8);
        let missed = edit(Edit::Cut {
            faces: vec![stage_face(2)],
            at: [100.0, 0.0, 0.0],
            across: [1.0, 0.0, 0.0],
            exact_look: false,
        });
        let done = apply_with(&mut image, &[missed], &frame, &table);
        assert_eq!(done.skipped.len(), 1);
        // A face whose texture's record is not known is not cut.
        let unknown = edit(Edit::Cut {
            faces: vec![stage_face(2)],
            at: [18.0, 0.0, 0.0],
            across: [1.0, 0.0, 0.0],
            exact_look: false,
        });
        let done = apply(&mut image, &[unknown], &frame, &TABLE);
        assert!(
            done.skipped[0].reason.contains("record"),
            "{:?}",
            done.skipped
        );
        // The entry's text reads back as it was written.
        let text = CutText {
            faces: vec![FaceRef::of(&stage_face(2))],
            runs: Vec::new(),
            at: [18.0, 1.5, -2.0],
            across: [0.0, 0.0, 1.0],
            exact_look: true,
        };
        assert_eq!(
            toml::from_str::<CutText>(&toml::to_string(&text).unwrap()).unwrap(),
            text
        );
        assert!(text.edit().is_ok());
        let flat = CutText {
            across: [0.0; 3],
            ..text
        };
        assert!(flat.edit().is_err());
    }

    #[test]
    fn faces_split_off_get_points_of_their_own_where_they_met_others() {
        let mut image = tagged(8);
        let frame = frame(8);
        // Stage face 2 shares its corners' places with faces 1 and 3 (`straight` gives every face
        // points of its own); its corner 0 is welded to face 1's corner 1 as well.
        let f1 = image
            .origin
            .iter()
            .position(|o| o.is_some_and(|o| (o.stage, o.face) == (41, 1)))
            .unwrap();
        let f2 = image
            .origin
            .iter()
            .position(|o| o.is_some_and(|o| (o.stage, o.face) == (41, 2)))
            .unwrap();
        let shared = dword(&image.faces[f1], 8);
        set_dword(&mut image.faces[f2], 4, shared);
        let points = image.points.len();
        let n = applied(
            &mut image,
            &[edit(Edit::Split(vec![stage_face(2)]))],
            &frame,
        );
        assert_eq!(n, 1);
        // Every corner of face 2 met another face (the welded one by its point, the rest by their
        // places): four copies, which face 2 uses; face 1 keeps the point.
        assert_eq!(image.points.len(), points + 4);
        assert_eq!(dword(&image.faces[f2], 4) as usize, points);
        assert_eq!(dword(&image.faces[f1], 8), shared);
        // The copy is the least step toward the face's middle: no gap shows, and the places differ.
        let (copy, was) = (image.points[points], image.points[shared as usize]);
        assert_ne!(copy, was);
        assert!((0..3).all(|k| (copy[k] - was[k]).abs() <= 1));
        // Split again: its corners now stand apart from the others': left out.
        let (why, _) = refused(&mut image, edit(Edit::Split(vec![stage_face(2)])), &frame);
        assert!(why.contains("share no corner"), "{why}");
    }

    #[test]
    fn many_faces_are_hidden_by_one_edit_or_none_of_them_is() {
        let mut image = tagged(8);
        let frame = frame(8);
        let before = image.faces.len();
        // A face named twice goes once.
        let keys = vec![stage_face(1), stage_face(5), stage_face(2), stage_face(5)];
        let n = applied(&mut image, &[edit(Edit::HideFaces(keys))], &frame);
        assert_eq!(n, 1);
        assert_eq!(image.faces.len(), before - 3);
        for gone in [1, 2, 5] {
            assert!(image.face_from(41, gone).is_none(), "{gone}");
        }
        assert!(image.face_from(41, 3).is_some());
        assert!(image.chain().is_ok());
        // One that is not there refuses the whole entry: the others stay.
        let left = image.faces.len();
        let (why, _) = refused(
            &mut image,
            edit(Edit::HideFaces(vec![stage_face(3), stage_face(99)])),
            &frame,
        );
        assert!(!why.is_empty());
        assert_eq!(image.faces.len(), left);
        assert!(image.face_from(41, 3).is_some());
    }

    #[test]
    fn the_corners_of_many_faces_move_together_as_they_were_named_before_any_moved() {
        let frame = frame(8);
        let mut image = tagged(8);
        let corners_of = |image: &CourseImage, face: u32| {
            face_corners(image, &image.faces[image.face_from(41, face).unwrap()])
        };
        let before = [corners_of(&image, 2), corners_of(&image, 3)];
        let corner = |face, corner| CornerKey {
            face: stage_face(face),
            corner,
        };
        let by = [0.0, 1.5, 0.0];
        // Two corners of one face and one of its neighbour, by the same edit.
        let moved = Edit::MoveCorners {
            corners: vec![corner(2, 1), corner(2, 3), corner(3, 0)],
            by,
        };
        applied(&mut image, &[edit(moved)], &frame);
        for (face, was, lifted) in [(2, &before[0], vec![1, 3]), (3, &before[1], vec![0])] {
            let now = corners_of(&image, face);
            for k in 0..4 {
                let mut want = was[k];
                if lifted.contains(&k) {
                    want[1] += 1.5;
                }
                assert_eq!(now[k], want, "face {face} corner {k}");
            }
        }
        // A corner of a face that is not there refuses the entry, and nothing moves.
        let four = corners_of(&image, 4);
        let (_, _) = refused(
            &mut image,
            edit(Edit::MoveCorners {
                corners: vec![corner(4, 0), corner(99, 0)],
                by,
            }),
            &frame,
        );
        assert_eq!(corners_of(&image, 4), four);
    }

    #[test]
    fn an_entry_of_many_faces_reads_those_named_on_their_own_and_those_of_its_runs() {
        let names: Vec<FaceRef> = (0..300).map(|n| FaceRef::of(&stage_face(n))).collect();
        let runs = crate::face_runs::pack_faces(&names[1..], 250).unwrap();
        assert!(runs.len() <= MOST_RUNS);
        let hide = HideFacesText {
            faces: vec![names[0].clone()],
            runs: runs.clone(),
        };
        let Ok(Edit::HideFaces(keys)) = hide.edit() else {
            panic!("the entry does not read");
        };
        assert_eq!(keys.len(), 300);
        assert_eq!(keys[0], stage_face(0));
        // The text of the joins file holds the runs as they are.
        let text = toml::to_string(&hide).unwrap();
        assert_eq!(toml::from_str::<HideFacesText>(&text).unwrap(), hide);
        assert!(HideFacesText::default().edit().is_err());
        let too_many = HideFacesText {
            faces: names[..MOST_FACES + 1].to_vec(),
            runs: Vec::new(),
        };
        assert!(too_many.edit().is_err());
        let bad = HideFacesText {
            faces: Vec::new(),
            runs: vec!["made faces !".to_owned()],
        };
        assert!(bad.edit().is_err());
        // Corners: a run of them, and the move they are given.
        let corners: Vec<(FaceRef, usize)> = names
            .iter()
            .take(40)
            .flat_map(|n| [(n.clone(), 0), (n.clone(), 2)])
            .collect();
        let moved = MoveCornersText {
            corners: Vec::new(),
            runs: crate::face_runs::pack_corners(&corners, 250).unwrap(),
            by: [0.0, -2.0, 0.5],
        };
        let Ok(Edit::MoveCorners { corners: keys, by }) = moved.edit() else {
            panic!("the move does not read");
        };
        assert_eq!((keys.len(), by), (80, [0.0, -2.0, 0.5]));
        assert!(
            MoveCornersText {
                by: [0.0; 3],
                ..moved.clone()
            }
            .edit()
            .is_err()
        );
        assert!(
            MoveCornersText {
                by: [0.0, MOST_MOVE + 1.0, 0.0],
                ..moved
            }
            .edit()
            .is_err()
        );
    }

    #[test]
    fn a_corner_moves_alone_and_a_face_that_shared_it_stays() {
        let mut image = tagged(8);
        let frame = frame(8);
        // Faces 2 and 3 are side by side: face 3's corner 0 is at x = 24, face 2's corner 1 too.
        let before_two = face_corners(&image, &image.faces[2]);
        let moved = Edit::Corner {
            face: stage_face(3),
            corner: 0,
            by: [0.0, 1.5, 0.0],
            turn: None,
        };
        applied(&mut image, &[edit(moved)], &frame);
        let three = image.faces[image.face_from(41, 3).unwrap()];
        let at = face_corners(&image, &three)[0];
        assert!((at[1] - 51.5).abs() < 1e-9 && (at[0] - 24.0).abs() < 1e-9);
        assert_eq!(
            face_corners(&image, &image.faces[image.face_from(41, 2).unwrap()]),
            before_two
        );
    }

    #[test]
    fn a_quad_is_laid_between_corners_and_looks_up() {
        let mut image = tagged(8);
        let frame = frame(8);
        let before = image.faces.len();
        // The ring of corners round a gap below faces 2 and 3, given clockwise: it still looks up.
        let anchors = |list: &[(u32, usize)]| -> Vec<Anchor> {
            list.iter()
                .map(|&(face, corner)| Anchor {
                    face: stage_face(face),
                    corner,
                    by: [0.0, -0.5, 0.0],
                })
                .collect()
        };
        let quad = Edit::Quad {
            like: stage_face(2),
            corners: anchors(&[(2, 0), (2, 2), (3, 3), (3, 1)]),
            flip: false,
            shape: None,
        };
        applied(&mut image, &[edit(quad)], &frame);
        assert_eq!(image.faces.len(), before + 1);
        let made = *image.faces.last().unwrap();
        let c = face_corners(&image, &made);
        assert_eq!(c.len(), 4);
        assert!(c.iter().all(|p| (p[1] - 49.5).abs() < 1e-9));
        assert!(up_share(&[c[0], c[1], c[2], c[3]]) > 0.0, "{c:?}");
        // It takes the template's picture and is a face the builder made.
        assert_eq!(made[1], 3);
        assert_eq!(*image.origin.last().unwrap(), None);
        // Turned over on request.
        let mut image = tagged(8);
        let flipped = Edit::Quad {
            like: stage_face(2),
            corners: anchors(&[(2, 0), (2, 2), (3, 3), (3, 1)]),
            flip: true,
            shape: None,
        };
        applied(&mut image, &[edit(flipped)], &frame);
        let c = face_corners(&image, image.faces.last().unwrap());
        assert!(up_share(&[c[0], c[1], c[2], c[3]]) < 0.0);
    }

    #[test]
    fn a_triangle_repeats_its_third_corner() {
        let mut image = tagged(8);
        let frame = frame(8);
        let tri = Edit::Quad {
            like: stage_face(2),
            corners: [(2, 0), (2, 1), (2, 2)]
                .iter()
                .map(|&(face, corner)| Anchor {
                    face: stage_face(face),
                    corner,
                    by: [0.0, 0.0, 0.0],
                })
                .collect(),
            flip: false,
            shape: Some(4),
        };
        applied(&mut image, &[edit(tri)], &frame);
        let made = image.faces.last().unwrap();
        assert_eq!(made[0], 4);
        assert_eq!(dword(made, 12), dword(made, 16));
        assert_eq!(face_corners(&image, made).len(), 3);
    }

    #[test]
    fn any_number_of_corners_meet_at_the_middle_of_all() {
        let frame = frame(8);
        for n in [2usize, 5, 7] {
            let mut image = tagged(8);
            let keys: Vec<CornerKey> = (1..=n as u32)
                .map(|f| CornerKey {
                    face: stage_face(f),
                    corner: 0,
                })
                .collect();
            let at = |image: &CourseImage, face: u32| {
                face_corners(image, &image.faces[image.face_from(41, face).unwrap()])[0]
            };
            let before: Vec<f64> = (1..=n as u32).map(|f| at(&image, f)[0]).collect();
            let mid = before.iter().sum::<f64>() / n as f64;
            let merge = Edit::Merge {
                corners: merging(keys),
                place: MergeAt::Middle,
            };
            applied(&mut image, &[edit(merge)], &frame);
            for f in 1..=n as u32 {
                assert!(
                    (at(&image, f)[0] - mid).abs() < 1e-6,
                    "{n} corners, face {f}"
                );
            }
        }
    }

    /// The owner's fence at Clocaenog: two made faces lie on one another between the same two
    /// places (slivers, each corner on one of the two), the second's corner 2 a centimetre and a
    /// half off the first place. Their centres are under 4 mm apart, so they have one name.
    /// Returns the course, the name, the faces' numbers, the first place and the corner's place.
    fn slivers_on_one_another() -> (CourseImage, FaceKey, [usize; 2], [i32; 3], [i32; 3]) {
        let mut image = straight(8, 0, 0);
        // Face 2's corner 0 is the first place; the second is a metre up and 8 m to the side.
        let first = image.points[dword(&image.faces[2], 4) as usize];
        let second = [first[0], first[1] + UNIT, first[2] - 8 * UNIT];
        let off = [first[0], first[1] - 832, first[2] - 334];
        let mut faces = [0; 2];
        for (i, corners) in [[first, second, first, second], [first, second, off, second]]
            .into_iter()
            .enumerate()
        {
            let mut face = image.faces[2];
            for (k, p) in corners.into_iter().enumerate() {
                set_dword(&mut face, 4 + 4 * k, image.points.len() as u32);
                image.points.push(p);
            }
            image.faces.push(face);
            faces[i] = image.faces.len() - 1;
        }
        // The editor names a made face by its centre to the centimetre.
        let centre = centre_of(&image, &image.faces[faces[1]])
            .unwrap()
            .map(|v| (v * 100.0).round() / 100.0);
        let named = FaceKey::Centre {
            at: centre,
            kind: texture_of(&image.faces[faces[1]]),
        };
        let units_of = |n: usize| centre_of(&image, &image.faces[n]).unwrap();
        assert!((0..3).all(|k| (units_of(faces[0])[k] - units_of(faces[1])[k]).abs() < 0.004));
        (image, named, faces, first, off)
    }

    /// The merge the editor writes for the owner's two places: face 2's corner 0 and the second
    /// sliver's corner 2, which is off the place.
    fn merge_of_the_slivers(image: &CourseImage, named: FaceKey, place: Option<[f64; 3]>) -> Edit {
        let face_two = FaceKey::Centre {
            at: centre_of(image, &image.faces[2]).unwrap(),
            kind: texture_of(&image.faces[2]),
        };
        Edit::Merge {
            corners: vec![
                MergeCorner {
                    corner: CornerKey {
                        face: face_two,
                        corner: 0,
                    },
                    place: None,
                },
                MergeCorner {
                    corner: CornerKey {
                        face: named,
                        corner: 2,
                    },
                    place,
                },
            ],
            place: MergeAt::First,
        }
    }

    #[test]
    fn a_merge_names_the_face_whose_corner_is_at_its_place_among_faces_of_one_name() {
        let frame = frame(8);
        let (mut image, named, [one, two], first, off) = slivers_on_one_another();
        let place = Some(off.map(|v| (metres(v) * 1000.0).round() / 1000.0));
        let merge = merge_of_the_slivers(&image, named, place);
        applied(&mut image, &[edit(merge)], &frame);
        let at = |n: usize, k: usize| image.points[dword(&image.faces[n], 4 + 4 * k) as usize];
        // The corner off the place is the one moved: the two slivers meet at the first place.
        assert_eq!(at(two, 2), first);
        assert_eq!(at(one, 2), first);
        assert_eq!(at(2, 0), first);
    }

    /// A made face and a copy of it `UNIT * 3 / 10` (0.3 m) above, as a thin wall's two faces
    /// lie: both of picture 1, their light 100 at each corner. Returns the course and the two
    /// faces' numbers.
    fn two_faces_of_one_picture_a_hand_apart() -> (CourseImage, [usize; 2]) {
        let mut image = straight(8, 0, 0);
        let front = 2;
        set_textures(&mut image.faces[front], 1, 0);
        image.faces[front][LIGHTS_AT..LIGHTS_AT + 4].fill(100);
        let mut behind = image.faces[front];
        for k in 0..4 {
            let point = image.points[dword(&image.faces[front], 4 + 4 * k) as usize];
            set_dword(&mut behind, 4 + 4 * k, image.points.len() as u32);
            image
                .points
                .push([point[0], point[1] + UNIT * 3 / 10, point[2]]);
        }
        image.faces.push(behind);
        let behind = image.faces.len() - 1;
        (image, [front, behind])
    }

    #[test]
    fn a_look_given_in_steps_reaches_the_face_named_and_not_the_one_beside_it_of_the_old_picture() {
        let frame = frame(8);
        let (mut image, [front, behind]) = two_faces_of_one_picture_a_hand_apart();
        // The editor names the face it gives a look to as it is when the player clicks: its
        // centre to the centimetre and its picture, 1. Every step of the gift names it so, the
        // picture's own entry being the first of them.
        let centre = centre_of(&image, &image.faces[front])
            .unwrap()
            .map(|v| (v * 100.0).round() / 100.0);
        let named = FaceKey::Centre {
            at: centre,
            kind: 1,
        };
        let texture = Edit::FacesTexture {
            faces: vec![named.clone()],
            kind: 200,
            first_only: true,
            orders: [None; 2],
            record: None,
        };
        let light = Edit::CornerLight {
            corners: vec![CornerKey {
                face: named,
                corner: 0,
            }],
            light: LightBy::To(7),
        };
        applied(&mut image, &[edit(texture), edit(light)], &frame);
        // Entry 2 of the table is kind 200.
        assert_eq!(texture_of(&image.faces[front]), 2);
        assert_eq!(texture_of(&image.faces[behind]), 1);
        assert_eq!(
            image.faces[front][LIGHTS_AT..LIGHTS_AT + 4],
            [7, 100, 100, 100]
        );
        assert_eq!(
            image.faces[behind][LIGHTS_AT..LIGHTS_AT + 4],
            [100; 4],
            "the face beside it was not given the light"
        );
    }

    #[test]
    fn a_merge_that_moves_no_corner_is_refused_with_its_reason() {
        let frame = frame(8);
        let (mut image, named, [_, two], _, off) = slivers_on_one_another();
        // Named without the place (as older entries are), the name finds the first sliver, whose
        // corner 2 is at the meeting place already: the entry says so instead of passing.
        let merge = merge_of_the_slivers(&image, named, None);
        let (why, line) = refused(&mut image, edit(merge), &frame);
        assert!(why.contains("at one place already"), "{why}");
        assert_eq!(line, 7);
        assert_eq!(
            image.points[dword(&image.faces[two], 12) as usize],
            off,
            "nothing moved"
        );
    }

    #[test]
    fn a_stage_face_is_named_without_its_corners_place() {
        let text = MergeText {
            corners: vec![
                CornerRefText {
                    face: FaceRef {
                        stage: Some(41),
                        face: Some(2),
                        kind: ANY_KIND,
                        ..FaceRef::default()
                    },
                    corner: 0,
                    place: Some([1.0, 2.0, 3.0]),
                },
                CornerRefText {
                    face: FaceRef {
                        stage: Some(41),
                        face: Some(3),
                        kind: ANY_KIND,
                        ..FaceRef::default()
                    },
                    corner: 0,
                    place: None,
                },
            ],
            place: MergeAt::First,
        };
        let why = text.edit().unwrap_err();
        assert!(why.contains("without a place"), "{why}");
    }

    #[test]
    fn merged_corners_meet_at_the_middle_the_first_or_the_second() {
        let frame = frame(8);
        for place in [MergeAt::Middle, MergeAt::First, MergeAt::Last] {
            let mut image = tagged(8);
            let merge = Edit::Merge {
                corners: merging(vec![
                    CornerKey {
                        face: stage_face(1),
                        corner: 0,
                    },
                    CornerKey {
                        face: stage_face(2),
                        corner: 1,
                    },
                ]),
                place,
            };
            applied(&mut image, &[edit(merge)], &frame);
            let at = |face: u32, k: usize| {
                face_corners(&image, &image.faces[image.face_from(41, face).unwrap()])[k]
            };
            // Face 1 corner 0 was at x = 8; face 2 corner 1 at x = 24.
            let want = match place {
                MergeAt::Middle => 16.0,
                MergeAt::First => 8.0,
                MergeAt::Last => 24.0,
            };
            assert!((at(1, 0)[0] - want).abs() < 1e-9, "{place:?}");
            assert!((at(2, 1)[0] - want).abs() < 1e-9, "{place:?}");
            // The other corners stay.
            assert!((at(1, 1)[0] - 16.0).abs() < 1e-9);
        }
        let same = Edit::Merge {
            corners: merging(vec![
                CornerKey {
                    face: stage_face(1),
                    corner: 0,
                },
                CornerKey {
                    face: stage_face(1),
                    corner: 1,
                },
            ]),
            place: MergeAt::Middle,
        };
        let done = apply(&mut tagged(8), &[edit(same)], &frame, &TABLE);
        assert_eq!(done.applied, 0);
        assert_eq!(done.skipped.len(), 1);
        assert!(
            done.skipped[0].reason.contains("different faces"),
            "{}",
            done.skipped[0].reason
        );
    }

    #[test]
    fn a_made_face_is_named_by_its_centre_in_the_course_the_entries_before_it_left() {
        let frame = frame(8);
        // The faces of the straight course are the builder's own: named by their centres.
        let mut image = straight(8, 0, 0);
        let named = |image: &CourseImage, n: usize| {
            let face = &image.faces[n];
            FaceKey::Centre {
                at: centre_of(image, face).unwrap(),
                kind: texture_of(face),
            }
        };
        let (one, two) = (named(&image, 1), named(&image, 2));
        let merge = Edit::Merge {
            corners: merging(vec![
                CornerKey {
                    face: one,
                    corner: 0,
                },
                CornerKey {
                    face: two,
                    corner: 1,
                },
            ]),
            place: MergeAt::First,
        };
        // Face 2, as the merge leaves it, is named as the editor shows it.
        let mut merged = image.clone();
        applied(&mut merged, &[edit(merge.clone())], &frame);
        let moved_two = named(&merged, 2);
        assert_ne!(moved_two, two);
        let lift = Edit::Corner {
            face: moved_two,
            corner: 0,
            by: [0.0, 2.0, 0.0],
            turn: None,
        };
        let before = face_corners(&merged, &merged.faces[2])[0][1];
        applied(&mut image, &[edit(merge), edit(lift)], &frame);
        let after = face_corners(&image, &image.faces[2]);
        assert!((after[0][1] - before - 2.0).abs() < 1e-9, "{after:?}");
        // The merge's own move stands.
        assert!((after[1][0] - 8.0).abs() < 1e-9);
    }

    #[test]
    fn edits_of_one_made_face_each_named_as_the_last_left_it_all_apply() {
        let frame = frame(8);
        let named = |image: &CourseImage, n: usize| {
            let face = &image.faces[n];
            FaceKey::Centre {
                at: centre_of(image, face).unwrap(),
                kind: texture_of(face),
            }
        };
        // A merge, two moves and a delete of face 2, each named in the course the ones before it
        // left (the editor names a face as it shows it).
        let mut shown = straight(8, 0, 0);
        let mut edits = Vec::new();
        let mut make = |shown: &mut CourseImage, next: Edit| {
            edits.push(edit(next));
            *shown = straight(8, 0, 0);
            assert_eq!(
                apply_hiding(shown, &edits, &frame, &[], Hiding::Mark(0x80)).skipped,
                []
            );
        };
        let merge = Edit::Merge {
            corners: merging(vec![
                CornerKey {
                    face: named(&shown, 1),
                    corner: 0,
                },
                CornerKey {
                    face: named(&shown, 2),
                    corner: 1,
                },
            ]),
            place: MergeAt::First,
        };
        make(&mut shown, merge);
        for corner in [0, 2] {
            let lift = Edit::Corner {
                face: named(&shown, 2),
                corner,
                by: [0.0, 3.0, 0.0],
                turn: None,
            };
            make(&mut shown, lift);
        }
        let gone = Edit::Hide(named(&shown, 2));
        make(&mut shown, gone);
        assert_eq!(shown.faces[2][0], 0x80);
        assert_eq!(edits.len(), 4);
        // Applied by their kinds instead (the delete and the moves before the merge that their
        // names follow), the later entries find no face.
        let by_kind = [
            edits[3].clone(),
            edits[1].clone(),
            edits[2].clone(),
            edits[0].clone(),
        ];
        let mut image = straight(8, 0, 0);
        assert!(!apply(&mut image, &by_kind, &frame, &[]).skipped.is_empty());
    }

    #[test]
    fn three_corners_meet_at_the_first_the_last_or_the_centre() {
        let frame = frame(8);
        let corners = [(1, 0), (2, 1), (3, 0)];
        let x_of = |image: &CourseImage, face: u32, k: usize| {
            face_corners(image, &image.faces[image.face_from(41, face).unwrap()])[k][0]
        };
        let start = tagged(8);
        let xs = corners.map(|(face, k)| x_of(&start, face, k));
        for place in [MergeAt::First, MergeAt::Last, MergeAt::Middle] {
            let mut image = tagged(8);
            let merge = Edit::Merge {
                corners: merging(
                    corners
                        .iter()
                        .map(|&(face, corner)| CornerKey {
                            face: stage_face(face),
                            corner,
                        })
                        .collect(),
                ),
                place,
            };
            applied(&mut image, &[edit(merge)], &frame);
            let at = |face: u32, k: usize| {
                face_corners(&image, &image.faces[image.face_from(41, face).unwrap()])[k]
            };
            let want = match place {
                MergeAt::First => xs[0],
                MergeAt::Last => xs[2],
                MergeAt::Middle => (xs[0] + xs[1] + xs[2]) / 3.0,
            };
            for &(face, corner) in &corners {
                assert!(
                    (at(face, corner)[0] - want).abs() < 1e-3,
                    "{place:?} {xs:?}"
                );
            }
        }
    }

    #[test]
    fn a_merge_is_read_as_a_list_of_two_or_more_corners() {
        let list: MergeText = toml::from_str(
            "place = \"last\"\n[[corner]]\nstage = 41\nface = 1\nkind = 3\ncorner = 0\n\
             [[corner]]\nstage = 41\nface = 2\nkind = 3\ncorner = 1\n\
             [[corner]]\nstage = 41\nface = 3\nkind = 3\ncorner = 2\n",
        )
        .unwrap();
        assert_eq!(list.corners.len(), 3);
        assert_eq!(list.place, MergeAt::Last);
        // One corner alone is no merge.
        let one: MergeText =
            toml::from_str("[[corner]]\nstage = 41\nface = 1\nkind = 3\ncorner = 0\n").unwrap();
        assert!(one.edit().is_err());
        assert!(list.edit().is_ok());
    }

    #[test]
    fn the_ends_of_two_fences_pair_top_with_top_and_foot_with_foot() {
        // A fence along x from 0 to 10 and another from 11 to 20, in the engine's corner order
        // (0 and 1 at one z... here: 0 foot start, 1 foot end, 2 top start, 3 top end).
        let fence = |x0: f64, x1: f64| {
            [
                [x0, 0.0, 0.0],
                [x1, 0.0, 0.0],
                [x0, 4.0, 0.0],
                [x1, 4.0, 0.0],
            ]
        };
        let (a, b) = (fence(0.0, 10.0), fence(11.0, 20.0));
        // The near ends: a's end at x = 10 (corners 1 foot, 3 top), b's at x = 11 (0 foot, 2 top).
        assert_eq!(join_ends(&a, &b).unwrap(), [(3, 2), (1, 0)]);
        // The other way round the nearest ends are the same, mirrored.
        assert_eq!(join_ends(&b, &a).unwrap(), [(2, 3), (0, 1)]);
        // A flat quad has no ends, a triangle neither.
        let flat = [
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [0.0, 0.0, 8.0],
            [8.0, 0.0, 8.0],
        ];
        assert!(join_ends(&flat, &b).is_err());
        assert!(join_ends(&a[..3], &b).is_err());
    }

    #[test]
    fn a_picture_is_copied_from_another_face() {
        let mut image = tagged(8);
        let frame = frame(8);
        let n = image.face_from(41, 4).unwrap();
        image.faces[n][1] = 9;
        image.faces[n][0x21] = 5;
        image.tag_origin(41);
        let target = image.face_from(41, 1).unwrap();
        let texture = Edit::Texture {
            face: stage_face(1),
            from: FaceKey::Stage {
                stage: 41,
                face: 4,
                kind: 9,
            },
        };
        applied(&mut image, &[edit(texture)], &frame);
        assert_eq!((image.faces[target][1], image.faces[target][0x21]), (9, 5));
    }

    #[test]
    fn the_light_of_a_triangles_third_corner_reaches_its_repeat() {
        let frame = frame(8);
        let mut image = tagged(8);
        let a = image.face_from(41, 1).unwrap();
        // A triangle: the fourth corner names the third's point.
        let third = dword(&image.faces[a], 12);
        set_dword(&mut image.faces[a], 16, third);
        image.faces[a][0x14..0x18].copy_from_slice(&[100, 100, 100, 100]);
        let lit = Edit::CornerLight {
            corners: vec![CornerKey {
                face: stage_face(1),
                corner: 2,
            }],
            light: LightBy::To(7),
        };
        applied(&mut image, &[edit(lit)], &frame);
        assert_eq!(image.faces[a][0x14..0x18], [100, 100, 7, 7]);
    }

    #[test]
    fn lamp_light_makes_a_face_lamp_lit_and_clearing_it_all_makes_it_not() {
        let frame = frame(8);
        let mut image = tagged(8);
        let a = image.face_from(41, 1).unwrap();
        // What a copy left where the lamp amounts go counts for nothing.
        image.faces[a][0x28..0x30].fill(90);
        let lamp = |corner: usize, to: u8| Edit::CornerLamp {
            corners: vec![CornerKey {
                face: stage_face(1),
                corner,
            }],
            lamp: LightBy::To(to),
        };
        applied(&mut image, &[edit(lamp(1, 150))], &frame);
        assert!(lamp_fade::is_lamp_lit(&image.faces[a]));
        assert_eq!(image.faces[a][0x28..0x30], [0, 150, 0, 0, 0, 0, 0, 0]);
        applied(&mut image, &[edit(lamp(2, 40))], &frame);
        assert_eq!(image.faces[a][0x28..0x2C], [0, 150, 40, 0]);
        applied(&mut image, &[edit(lamp(1, 0))], &frame);
        assert!(lamp_fade::is_lamp_lit(&image.faces[a]));
        applied(&mut image, &[edit(lamp(2, 0))], &frame);
        assert!(!lamp_fade::is_lamp_lit(&image.faces[a]));
        // A face drawn from both sides keeps its back's light there: refused.
        image.faces[a][0] |= TWO_SIDED;
        refused(&mut image, edit(lamp(1, 150)), &frame);
        assert_eq!(image.faces[a][0x28..0x2C], [0; 4]);
    }

    #[test]
    fn corner_lights_are_set_or_stepped_in_the_corners_named_only() {
        let frame = frame(8);
        let mut image = tagged(8);
        let (a, b) = (
            image.face_from(41, 1).unwrap(),
            image.face_from(41, 2).unwrap(),
        );
        image.faces[a][0x14..0x18].copy_from_slice(&[100, 100, 100, 100]);
        image.faces[b][0x14..0x18].copy_from_slice(&[250, 10, 10, 10]);
        let corners = vec![
            CornerKey {
                face: stage_face(1),
                corner: 1,
            },
            CornerKey {
                face: stage_face(2),
                corner: 0,
            },
        ];
        let step = Edit::CornerLight {
            corners: corners.clone(),
            light: LightBy::Step(20),
        };
        applied(&mut image, &[edit(step)], &frame);
        assert_eq!(image.faces[a][0x14..0x18], [100, 120, 100, 100]);
        assert_eq!(image.faces[b][0x14..0x18], [255, 10, 10, 10]);
        let set = Edit::CornerLight {
            corners,
            light: LightBy::To(7),
        };
        applied(&mut image, &[edit(set)], &frame);
        assert_eq!(image.faces[a][0x14..0x18], [100, 7, 100, 100]);
        assert_eq!(image.faces[b][0x14..0x18], [7, 10, 10, 10]);
        // A face that is not there refuses the whole entry: nothing is lit.
        let gone = Edit::CornerLight {
            corners: vec![
                CornerKey {
                    face: stage_face(1),
                    corner: 0,
                },
                CornerKey {
                    face: stage_face(99),
                    corner: 0,
                },
            ],
            light: LightBy::To(0),
        };
        refused(&mut image, edit(gone), &frame);
        assert_eq!(image.faces[a][0x14], 100);
    }

    #[test]
    fn faces_are_given_the_table_entry_of_a_kind_and_their_second_pictures_follow() {
        let frame = frame(8);
        let mut image = tagged(8);
        let (a, b, c) = (
            image.face_from(41, 1).unwrap(),
            image.face_from(41, 2).unwrap(),
            image.face_from(41, 3).unwrap(),
        );
        set_textures(&mut image.faces[a], 1, 0);
        set_textures(&mut image.faces[b], 1, 2);
        set_textures(&mut image.faces[c], 1, 0);
        let give = |kind, faces: &[u32]| {
            edit(Edit::FacesTexture {
                faces: faces.iter().map(|&f| stage_face(f)).collect(),
                kind,
                first_only: false,
                orders: [None; 2],
                record: None,
            })
        };
        applied(&mut image, &[give(32193, &[1, 2, 2])], &frame);
        // Entry 3 of the table; the face that has a second picture of its own takes it for both.
        assert_eq!(
            (
                texture_of(&image.faces[a]),
                second_texture_of(&image.faces[a])
            ),
            (3, 0)
        );
        assert_eq!(
            (
                texture_of(&image.faces[b]),
                second_texture_of(&image.faces[b])
            ),
            (3, 3)
        );
        assert_eq!(texture_of(&image.faces[c]), 1);
        // A kind the table has not is refused (kind 0 is none: the own picture is taken off); so is
        // a face not there, and then no face is changed.
        let (why, _) = refused(&mut image, give(555, &[3]), &frame);
        assert!(why.contains("none of kind 555"), "{why}");
        let (_, _) = refused(&mut image, give(200, &[3, 99]), &frame);
        assert_eq!(texture_of(&image.faces[c]), 1);
    }

    #[test]
    fn a_face_is_given_a_whole_look_its_way_bits_kept_and_a_kind_not_in_the_table_refused() {
        let frame = frame(8);
        let mut image = tagged(8);
        let (a, b) = (
            image.face_from(41, 1).unwrap(),
            image.face_from(41, 2).unwrap(),
        );
        set_textures(&mut image.faces[a], 1, 0);
        image.faces[a][0x25] = 0x04;
        let shaft = FaceLook {
            type_byte: 0x0B,
            texture: 0,
            over_type_byte: 3,
            over_texture: 32193,
            switches: 0xC2,
            opacity: [0, 0, 153, 153],
        };
        let give = |look: FaceLook| {
            edit(Edit::FacesLook {
                faces: vec![stage_face(1), stage_face(2)],
                look,
            })
        };
        applied(&mut image, &[give(shaft)], &frame);
        for n in [a, b] {
            let face = &image.faces[n];
            // No picture of its own, entry 3 of the table over it, the type bytes and switches as
            // given.
            assert_eq!((texture_of(face), second_texture_of(face)), (0, 3));
            assert_eq!((face[0], face[0x20]), (0x0B, 3));
            assert_eq!(switches(face), 0xC2);
            assert_eq!(face[0x22..0x25], [0, 0, 153]);
        }
        // The fourth corner's opacity shares its byte with the face's direction flags: they stay.
        assert_eq!(image.faces[a][0x25] & 0x06, 0x04);
        assert_eq!(image.faces[a][0x25] & !0x06, 153 & !0x06);
        // A kind the course's table has not is refused, and no face is changed.
        let (why, _) = refused(
            &mut image,
            give(FaceLook {
                over_texture: 555,
                ..shaft
            }),
            &frame,
        );
        assert!(why.contains("none of kind 555"), "{why}");
        // The entry's text names its faces and gives the look whole; with no face it is refused.
        let text = FacesLookText {
            faces: Vec::new(),
            runs: Vec::new(),
            look: shaft,
        };
        assert!(text.edit().is_err());
    }

    #[test]
    fn a_picture_over_the_face_is_given_shown_whole_faded_by_corner_and_taken_off() {
        let frame = frame(8);
        let mut image = tagged(8);
        let (a, b) = (
            image.face_from(41, 1).unwrap(),
            image.face_from(41, 2).unwrap(),
        );
        set_textures(&mut image.faces[a], 1, 0);
        set_textures(&mut image.faces[b], 1, 0);
        image.faces[a][0x25] = 0x04;
        let over = |texture| {
            edit(Edit::FacesOver {
                faces: vec![stage_face(1), stage_face(2), stage_face(1)],
                kind: texture,
            })
        };
        applied(&mut image, &[over(Some(32193))], &frame);
        for n in [a, b] {
            // Entry 3 of the table, laid as the face's own is, shown whole.
            assert_eq!(
                (
                    texture_of(&image.faces[n]),
                    second_texture_of(&image.faces[n])
                ),
                (1, 3)
            );
            assert_eq!(image.faces[n][0x20], image.faces[n][0] & 7);
            assert_eq!(image.faces[n][0x22..0x25], [0xFF; 3]);
        }
        // The face's direction flags stay with the fourth corner's opacity.
        assert_eq!(image.faces[a][0x25] & 0x06, 0x04);
        let fade = Edit::CornerOpacity {
            corners: vec![
                CornerKey {
                    face: stage_face(1),
                    corner: 1,
                },
                CornerKey {
                    face: stage_face(2),
                    corner: 3,
                },
            ],
            opacity: LightBy::To(40),
        };
        applied(&mut image, &[edit(fade)], &frame);
        assert_eq!(image.faces[a][0x22..0x25], [0xFF, 40, 0xFF]);
        assert_eq!(image.faces[b][0x22..0x25], [0xFF; 3]);
        assert_eq!(image.faces[b][0x25] & !0x06, 40 & !0x06);
        let step = Edit::CornerOpacity {
            corners: vec![CornerKey {
                face: stage_face(1),
                corner: 1,
            }],
            opacity: LightBy::Step(-100),
        };
        applied(&mut image, &[edit(step)], &frame);
        assert_eq!(image.faces[a][0x23], 0);
        // A picture over taken off leaves the face's own and no opacity.
        applied(&mut image, &[over(None)], &frame);
        for n in [a, b] {
            assert_eq!(second_texture_of(&image.faces[n]), 0);
            assert_eq!(image.faces[n][0x20], 0);
            assert_eq!(image.faces[n][0x22..0x25], [0; 3]);
            assert_eq!(texture_of(&image.faces[n]), 1);
        }
        assert_eq!(image.faces[a][0x25] & 0x06, 0x04);
        let (why, _) = refused(&mut image, over(Some(555)), &frame);
        assert!(why.contains("none of kind 555"), "{why}");
    }

    #[test]
    fn faces_texture_kind_zero_takes_the_own_picture_off_and_keeps_the_second() {
        let frame = frame(8);
        let mut image = tagged(8);
        let a = image.face_from(41, 1).unwrap();
        set_textures(&mut image.faces[a], 1, 2);
        applied(
            &mut image,
            &[edit(Edit::FacesTexture {
                faces: vec![stage_face(1)],
                kind: 0,
                first_only: false,
                orders: [None; 2],
                record: None,
            })],
            &frame,
        );
        assert_eq!(
            (
                texture_of(&image.faces[a]),
                second_texture_of(&image.faces[a])
            ),
            (0, 2)
        );
    }

    #[test]
    fn faces_texture_first_only_keeps_a_second_picture() {
        let frame = frame(8);
        let mut image = tagged(8);
        let a = image.face_from(41, 1).unwrap();
        set_textures(&mut image.faces[a], 1, 2);
        let give = |first_only| {
            edit(Edit::FacesTexture {
                faces: vec![stage_face(1)],
                kind: 32193,
                first_only,
                orders: [None; 2],
                record: None,
            })
        };
        applied(&mut image, &[give(true)], &frame);
        assert_eq!(
            (
                texture_of(&image.faces[a]),
                second_texture_of(&image.faces[a])
            ),
            (3, 2)
        );
        applied(&mut image, &[give(false)], &frame);
        assert_eq!(
            (
                texture_of(&image.faces[a]),
                second_texture_of(&image.faces[a])
            ),
            (3, 3)
        );
    }

    #[test]
    fn faces_switches_are_put_on_and_taken_off_in_every_face() {
        let frame = frame(8);
        let mut image = tagged(8);
        let (a, b) = (
            image.face_from(41, 1).unwrap(),
            image.face_from(41, 2).unwrap(),
        );
        image.faces[a][2..4].copy_from_slice(&0x0081u16.to_le_bytes());
        image.faces[b][2..4].copy_from_slice(&0x1000u16.to_le_bytes());
        let change = |set, clear| {
            edit(Edit::FacesSwitches {
                faces: vec![stage_face(1), stage_face(2)],
                set,
                clear,
            })
        };
        applied(&mut image, &[change(0x0C00, 0x0080)], &frame);
        assert_eq!(switches(&image.faces[a]), 0x0C01);
        assert_eq!(switches(&image.faces[b]), 0x1C00);
        applied(&mut image, &[change(0, 0x1000)], &frame);
        assert_eq!(switches(&image.faces[b]), 0x0C00);
        let (_, _) = refused(
            &mut image,
            edit(Edit::FacesSwitches {
                faces: vec![stage_face(1), stage_face(99)],
                set: 0x80,
                clear: 0,
            }),
            &frame,
        );
        assert_eq!(switches(&image.faces[a]), 0x0C01);
    }

    #[test]
    fn the_entries_of_several_faces_are_read_and_refuse_what_they_cannot_do() {
        let face = "[[face]]\nstage = 41\nface = 1\nkind = 3\n";
        let texture: FacesTextureText =
            toml::from_str(&format!("texture = 32193\n{face}")).unwrap();
        assert!(matches!(
            texture.edit(),
            Ok(Edit::FacesTexture {
                kind: 32193,
                first_only: false,
                ..
            })
        ));
        let switch: FacesSwitchesText = toml::from_str(&format!("set = 3072\n{face}")).unwrap();
        assert!(matches!(
            switch.edit(),
            Ok(Edit::FacesSwitches {
                set: 0xC00,
                clear: 0,
                ..
            })
        ));
        let nothing: FacesSwitchesText = toml::from_str(face).unwrap();
        assert!(nothing.edit().is_err());
        let none: FacesTextureText = toml::from_str("texture = 5\nface = []\n").unwrap();
        assert!(none.edit().is_err());
        let many = face.repeat(MOST_FACES + 1);
        let many: FacesSwitchesText = toml::from_str(&format!("set = 1\n{many}")).unwrap();
        assert!(many.edit().is_err());
    }

    #[test]
    fn a_corner_light_entry_has_a_value_or_a_step() {
        let text = |body: &str| -> Result<CornerLightText, _> {
            toml::from_str(&format!(
                "{body}\n[[corner]]\nstage = 41\nface = 1\nkind = 3\ncorner = 0\n"
            ))
        };
        assert_eq!(text("to = 5").unwrap().light(), Ok(LightBy::To(5)));
        assert_eq!(text("step = -30").unwrap().light(), Ok(LightBy::Step(-30)));
        assert!(text("").unwrap().light().is_err());
        assert!(text("to = 5\nstep = 3").unwrap().light().is_err());
        assert!(text("step = 0").unwrap().light().is_err());
        assert!(text("step = 300").unwrap().light().is_err());
    }

    #[test]
    fn a_made_face_is_found_by_where_it_is_and_a_face_not_there_is_refused() {
        let mut image = tagged(8);
        let frame = frame(8);
        // Face 3 as a face the builder made.
        let n = image.face_from(41, 3).unwrap();
        image.origin[n] = None;
        // Lying 3 m to the route's left.
        for k in 0..4 {
            let p = dword(&image.faces[n], 4 + 4 * k) as usize;
            image.points[p][2] += 3 * UNIT;
        }
        let (key, join) = key_of(&image, &frame, n).unwrap();
        assert_eq!(join, 0);
        let FaceKey::Piece {
            at,
            side,
            out,
            up,
            kind,
        } = key
        else {
            panic!("{key:?}");
        };
        assert_eq!((kind, side), (3, Side::Left));
        assert!(
            (up - 50.0).abs() < 1e-9 && (out - 3.0).abs() < 1e-9 && at > 0.0,
            "{key:?}"
        );
        applied(&mut image, &[edit(Edit::Hide(key))], &frame);
        assert_eq!(image.faces.len(), 8 + 8 + 1 - 1);
        // The same name in a course that has no such face is refused with the join and the line.
        let mut other = tagged(8);
        let (why, line) = refused(&mut other, edit(Edit::Hide(key)), &frame);
        assert_eq!(line, 7);
        assert!(why.contains("no face of picture"), "{why}");
        let (missing, _) = refused(&mut tagged(8), edit(Edit::Hide(stage_face(99))), &frame);
        assert!(missing.contains("no face 99"), "{missing}");
        let (wrong, _) = refused(
            &mut tagged(8),
            edit(Edit::Hide(FaceKey::Stage {
                stage: 41,
                face: 2,
                kind: 4,
            })),
            &frame,
        );
        assert!(wrong.contains("picture"), "{wrong}");
    }

    #[test]
    fn a_marker_a_missing_corner_and_a_far_move_are_left_out() {
        let frame = frame(8);
        let mut image = tagged(8);
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap();
        let kind = u16::from(image.faces[marker][1]);
        let (why, _) = refused(
            &mut image,
            edit(Edit::Hide(FaceKey::Stage {
                stage: 41,
                face: marker as u32,
                kind,
            })),
            &frame,
        );
        assert!(why.contains("not a drawn face"), "{why}");
        let (why, _) = refused(
            &mut tagged(8),
            edit(Edit::Corner {
                face: stage_face(1),
                corner: 4,
                by: [0.0; 3],
                turn: None,
            }),
            &frame,
        );
        assert!(why.contains("no corner 4"), "{why}");
        let (why, _) = refused(
            &mut tagged(8),
            edit(Edit::Corner {
                face: stage_face(1),
                corner: 0,
                by: [0.0, 500.0, 0.0],
                turn: None,
            }),
            &frame,
        );
        assert!(why.contains("more than"), "{why}");
    }

    #[test]
    fn an_edit_that_does_not_apply_is_left_out_and_the_rest_apply() {
        let frame = frame(8);
        let mut image = tagged(8);
        let before = image.faces.len();
        let mut bad = edit(Edit::Hide(stage_face(99)));
        bad.line = 3;
        let edits = [bad, edit(Edit::Hide(stage_face(2)))];
        let done = apply(&mut image, &edits, &frame, &TABLE);
        assert_eq!(done.applied, 1);
        assert_eq!(done.skipped.len(), 1);
        assert_eq!(done.skipped[0].line, 3);
        assert_eq!(image.faces.len(), before - 1);
        assert!(done.notes_lines()[0].contains("edit 1 was left out"));
    }

    #[test]
    fn a_made_face_that_is_gone_is_found_by_the_places_the_merge_meets_at() {
        let frame = frame(8);
        let mut image = straight(8, 0, 0);
        // Face 3's corner 0 a few centimetres off face 2's corner 1, so the merge has a move to make.
        let off = dword(&image.faces[3], 4) as usize;
        image.points[off][1] += UNIT / 20;
        let image = image;
        let named = |image: &CourseImage, n: usize| {
            let face = &image.faces[n];
            FaceKey::Centre {
                at: centre_of(image, face).unwrap(),
                kind: texture_of(face),
            }
        };
        let (two, three) = (named(&image, 2), named(&image, 3));
        // Face 3's centre has changed since the entry was written, so no face is there; its corner 0
        // lies where face 2's corner 1 is.
        let FaceKey::Centre { at, kind } = three else {
            unreachable!()
        };
        let gone = FaceKey::Centre {
            at: [at[0] + 5.0, at[1], at[2]],
            kind,
        };
        let merge = |second: FaceKey| {
            edit(Edit::Merge {
                corners: merging(vec![
                    CornerKey {
                        face: two,
                        corner: 1,
                    },
                    CornerKey {
                        face: second,
                        corner: 0,
                    },
                ]),
                place: MergeAt::First,
            })
        };
        let mut found = image.clone();
        let done = apply(&mut found, &[merge(gone)], &frame, &TABLE);
        assert_eq!((done.applied, done.skipped.len()), (1, 0));
        assert_eq!(done.notes.len(), 1);
        assert!(done.notes[0].2.contains("places"), "{:?}", done.notes);
        // Face 3's corner 0 is a point of its own now, where face 2's corner 1 is.
        assert_ne!(dword(&found.faces[3], 4), dword(&image.faces[3], 4));
        let (a, b) = (
            face_corners(&found, &found.faces[2])[1],
            face_corners(&found, &found.faces[3])[0],
        );
        assert_eq!(a, b);
        // With no corner of the merge found, nothing is guessed.
        let nowhere = |key: FaceKey| match key {
            FaceKey::Centre { at, kind } => FaceKey::Centre {
                at: [at[0] + 5.0, at[1], at[2]],
                kind,
            },
            other => other,
        };
        let both = edit(Edit::Merge {
            corners: merging(vec![
                CornerKey {
                    face: nowhere(two),
                    corner: 1,
                },
                CornerKey {
                    face: gone,
                    corner: 0,
                },
            ]),
            place: MergeAt::First,
        });
        let (why, _) = refused(&mut image.clone(), both, &frame);
        assert!(why.contains("no face of picture"), "{why}");
        // A corner of another picture is not taken for it.
        let FaceKey::Centre { at, .. } = gone else {
            unreachable!()
        };
        let other = FaceKey::Centre { at, kind: 250 };
        let (why, _) = refused(&mut image.clone(), merge(other), &frame);
        assert!(why.contains("no corner of a face of picture 250"), "{why}");
    }

    #[test]
    fn a_made_face_is_found_by_its_centre_after_its_texture_changed() {
        let frame = frame(8);
        let mut image = straight(8, 0, 0);
        let face = &image.faces[3];
        let key = FaceKey::Centre {
            at: centre_of(&image, face).unwrap(),
            kind: texture_of(face),
        };
        let FaceKey::Centre { at, kind } = key else {
            unreachable!()
        };
        // The name says the old picture; the face has another now.
        set_textures(&mut image.faces[3], kind + 1, 0);
        let finder = Finder::new(&frame);
        assert_eq!(finder.find(&image, &key, 0), Ok(3));
        // A centre that is not where the name says is no match for another picture.
        let off = FaceKey::Centre {
            at: [at[0] + 0.3, at[1], at[2]],
            kind,
        };
        assert!(finder.find(&image, &off, 0).is_err());
    }

    #[test]
    fn a_name_reads_back_into_the_same_key() {
        let keys = [
            stage_face(5),
            FaceKey::Piece {
                at: 12.5,
                side: Side::Right,
                out: 3.25,
                up: 40.0,
                kind: 7,
            },
        ];
        for key in keys {
            assert_eq!(FaceRef::of(&key).key().unwrap(), key);
        }
        assert!(
            FaceRef {
                stage: Some(1),
                kind: 1,
                ..FaceRef::default()
            }
            .key()
            .is_err()
        );
        assert!(
            FaceRef {
                at: Some(1.0),
                kind: 1,
                ..FaceRef::default()
            }
            .key()
            .is_err()
        );
    }

    /// An object of slot 5 standing at `at` metres on a tagged course: its face number.
    fn stand(image: &mut CourseImage, at: [f64; 3]) -> usize {
        use crate::course::{FACE, MARKER};
        let point = image.points.len() as u32;
        image.points.push(at.map(units));
        let mut record = [0u8; FACE];
        record[0] = MARKER;
        record[1] = 5;
        set_dword(&mut record, 4, point);
        record[OBJECT_YAW] = 64;
        image.faces.push(record);
        image.origin.resize(image.faces.len(), None);
        image.faces.len() - 1
    }

    fn object_at(at: [f64; 3]) -> FaceKey {
        FaceKey::Centre {
            at,
            kind: OBJECT_KIND,
        }
    }

    #[test]
    fn an_object_is_taken_away_by_the_place_it_stands_at() {
        let mut image = tagged(8);
        let frame = frame(8);
        let (near, far) = (
            stand(&mut image, [3.0, 50.0, 1.0]),
            stand(&mut image, [9.0, 50.0, 1.0]),
        );
        let n = applied(
            &mut image,
            &[edit(Edit::Hide(object_at([3.0, 50.0, 1.0])))],
            &frame,
        );
        assert_eq!(n, 1);
        // Only the object there is gone; the others are numbered on.
        let (here, there) = (image.faces.len() - 1, image.faces.len());
        assert_eq!(there, far);
        assert_eq!(here, near);
        assert_eq!(
            image.points[dword(&image.faces[here], 4) as usize],
            [9.0, 50.0, 1.0].map(units)
        );
        // No object stands where the name says: the edit is left out, with the reason.
        let (why, _) = refused(
            &mut image,
            edit(Edit::Hide(object_at([30.0, 50.0, 1.0]))),
            &frame,
        );
        assert!(why.contains("no object standing"), "{why}");
    }

    /// The places the objects of `image` stand at.
    fn standing(image: &CourseImage) -> Vec<[i32; 3]> {
        image
            .faces
            .iter()
            .filter(|f| is_object(f))
            .map(|f| image.points[dword(f, 4) as usize])
            .collect()
    }

    #[test]
    fn many_objects_are_taken_away_by_one_entry_each_and_all_of_them_go() {
        let frame = frame(8);
        let places = [
            [3.0, 50.0, 1.0],
            [9.0, 50.0, 1.0],
            [9.004, 50.0, 1.0],
            [20.0, 50.0, 7.0],
            [20.0, 50.0, 7.0],
            [1400.5, 52.0, 900.25],
        ];
        let keep = [4.0, 50.0, 1.0];
        let hides: Vec<PlanEdit> = places
            .iter()
            .map(|&at| edit(Edit::Hide(object_at(at))))
            .collect();
        for hiding in [Hiding::Remove, Hiding::Mark(0x80)] {
            let mut image = tagged(8);
            let before = standing(&image);
            let objects = places.map(|at| stand(&mut image, at));
            let kept = stand(&mut image, keep);
            let done = apply_hiding(&mut image, &hides, &frame, &TABLE, hiding);
            assert_eq!(done.skipped, []);
            assert_eq!(done.applied, places.len());
            match hiding {
                Hiding::Remove => {
                    // Only the object nobody named is left standing, with the ones the course had.
                    let mut want = before.clone();
                    want.push(keep.map(units));
                    assert_eq!(standing(&image), want);
                }
                Hiding::Mark(kind) => {
                    for n in objects {
                        assert_eq!(image.faces[n][0], kind, "object {n} left standing");
                    }
                    assert!(is_object(&image.faces[kept]));
                }
            }
        }
    }

    #[test]
    fn an_object_is_moved_and_turned_in_place_and_found_again_where_it_stands_now() {
        let mut image = tagged(8);
        let frame = frame(8);
        let first = stand(&mut image, [3.0, 50.0, 1.0]);
        let faces = image.faces.len();
        let move_it = |by: [f64; 3], turn: Option<f64>, from: [f64; 3]| {
            edit(Edit::Corner {
                face: object_at(from),
                corner: 0,
                by,
                turn,
            })
        };
        let done = apply_hiding(
            &mut image,
            &[
                move_it([2.0, 0.0, 0.5], Some(90.0), [3.0, 50.0, 1.0]),
                // A second move names the object where the first left it.
                move_it([0.0, 0.0, 1.0], None, [5.0, 50.0, 1.5]),
            ],
            &frame,
            &TABLE,
            Hiding::Mark(0x80),
        );
        assert_eq!(done.skipped, []);
        // The object keeps its face number and stands on a point of its own: no face is added.
        assert_eq!(image.faces.len(), faces);
        let moved = image.faces[first];
        assert_eq!(moved[0], crate::course::MARKER);
        assert_eq!(
            image.points[dword(&moved, 4) as usize],
            [5.0, 50.0, 2.5].map(units)
        );
        // The turn is the first move's: 90 degrees is a quarter of 256, and the second move keeps it.
        assert_eq!(moved[OBJECT_YAW], 64);
    }

    #[test]
    fn an_object_is_leant_and_sized_in_place_and_still_found_where_it_stands() {
        let mut image = tagged(8);
        let frame = frame(8);
        let first = stand(&mut image, [3.0, 50.0, 1.0]);
        let stance = |turn: f64, lean: f64, heading: f64, size: u8| {
            edit(Edit::Stance {
                face: object_at([3.0, 50.0, 1.0]),
                turn,
                lean,
                heading,
                size,
            })
        };
        let faces = image.faces.len();
        let n = applied(&mut image, &[stance(45.0, 30.0, 90.0, 24)], &frame);
        assert_eq!(n, 1);
        assert_eq!(image.faces.len(), faces);
        let stood = image.faces[first];
        assert_eq!(
            [
                stood[OBJECT_YAW],
                stood[OBJECT_LEAN],
                stood[OBJECT_LEAN_HEADING],
                stood[OBJECT_SIZE]
            ],
            [32, 21, 64, 24]
        );
        // Stood upright again: no lean keeps the heading 0. Found by the same name.
        applied(&mut image, &[stance(0.0, 0.0, 90.0, 16)], &frame);
        let stood = image.faces[first];
        assert_eq!(
            [
                stood[OBJECT_LEAN],
                stood[OBJECT_LEAN_HEADING],
                stood[OBJECT_SIZE]
            ],
            [0, 0, 16]
        );
        // A face that is not an object has no stance; a lean past upside down is refused.
        let (why, _) = refused(
            &mut image,
            edit(Edit::Stance {
                face: object_at([30.0, 50.0, 1.0]),
                turn: 0.0,
                lean: 0.0,
                heading: 0.0,
                size: 16,
            }),
            &frame,
        );
        assert!(why.contains("no object standing"), "{why}");
        let text = StanceText {
            face: FaceRef {
                centre: Some([3.0, 50.0, 1.0]),
                kind: OBJECT_KIND,
                ..FaceRef::default()
            },
            turn: 0.0,
            lean: 190.0,
            heading: 0.0,
            size: 16,
        };
        assert!(text.edit().is_err());
        assert!(
            StanceText {
                size: 0,
                ..text.clone()
            }
            .edit()
            .is_err()
        );
        assert!(StanceText { lean: 10.0, ..text }.edit().is_ok());
    }

    #[test]
    fn a_face_laid_has_its_corners_and_the_pictures_of_its_kinds() {
        let mut image = tagged(8);
        let frame = frame(8);
        let (faces, points) = (image.faces.len(), image.points.len());
        let mut record = [0u8; crate::course::FACE];
        record[0] = 3;
        record[2] = 0x80;
        record[0x14..0x18].fill(0xFF);
        let lay = |corners: Vec<[f64; 3]>| {
            edit(Edit::Lay {
                corners,
                record,
                texture: 200,
                over: 32193,
            })
        };
        let quad = vec![
            [0.0, 1.0, 0.0],
            [4.0, 1.0, 0.0],
            [0.0, 1.0, 4.0],
            [4.0, 1.0, 4.0],
        ];
        let triangle = vec![[0.0, 2.0, 0.0], [4.0, 2.0, 0.0], [0.0, 2.0, 4.0]];
        applied(&mut image, &[lay(quad), lay(triangle)], &frame);
        assert_eq!(
            (image.faces.len(), image.points.len()),
            (faces + 2, points + 4 + 3)
        );
        let made = image.faces[faces];
        // The kinds 200 and 32193 are the table's entries 2 and 3.
        assert_eq!((texture_of(&made), second_texture_of(&made)), (2, 3));
        assert_eq!(made[2], 0x80);
        assert_eq!(&made[0x14..0x18], [0xFF; 4]);
        assert_eq!(
            image.points[dword(&made, 4 + 4 * 3) as usize],
            [4.0, 1.0, 4.0].map(units)
        );
        // A triangle's fourth corner is its third.
        let tri = image.faces[faces + 1];
        assert_eq!(dword(&tri, 16), dword(&tri, 12));
        assert_eq!(image.origin.len(), image.faces.len());
        // A picture the course's table has no kind of refuses the face.
        let (why, _) = refused(
            &mut image,
            edit(Edit::Lay {
                corners: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
                record,
                texture: 777,
                over: 0,
            }),
            &frame,
        );
        assert!(why.contains("none of kind 777"), "{why}");
    }

    #[test]
    fn edits_that_name_an_object_or_lay_a_face_are_applied_in_their_order() {
        let move_it = join_edit_test_edit();
        assert!(move_it.names_object());
        assert!(
            !Edit::Hide(FaceKey::Stage {
                stage: 41,
                face: 1,
                kind: 3
            })
            .names_object()
        );
    }

    fn join_edit_test_edit() -> Edit {
        Edit::Corner {
            face: object_at([1.0, 2.0, 3.0]),
            corner: 0,
            by: [0.0; 3],
            turn: None,
        }
    }

    #[test]
    fn a_table_grows_past_the_stages_own_256_and_shares_equal_entries() {
        let mut table = TextureTable::of(&[0, 5, 6]);
        // A kind the table has is found, not added.
        assert_eq!(table.add(6, None), Ok(2));
        let first = table.add(9, None).unwrap();
        assert_eq!(first, FIRST_ADDED);
        assert_eq!(table.kinds.len(), FIRST_ADDED + 1);
        assert_eq!(table.add(9, None), Ok(first));
        // The same kind with a record of its own is another entry, shared by the same record.
        let record = [7u8; RECORD_BYTES];
        let own = table.add(6, Some(&record)).unwrap();
        assert_eq!(own, first + 1);
        assert_eq!(table.add(6, Some(&record)), Ok(own));
        assert_eq!(table.find(6, None), Some(2));
        assert_eq!(table.find(6, Some(&record)), Some(own));
        let other = [8u8; RECORD_BYTES];
        assert_ne!(table.add(6, Some(&other)).unwrap(), own);
        table.kinds.resize(MOST_ENTRIES, 1);
        assert!(table.add(77, None).is_err());
    }

    #[test]
    fn the_entries_that_place_pictures_are_read_with_their_orders_and_records() {
        let record = "ab".repeat(RECORD_BYTES);
        let face = "[[face]]\nstage = 41\nface = 1\nkind = 3\n";
        let text: FacesTextureText = toml::from_str(&format!(
            "texture = 3125\nfirst_only = true\norder = 5\nsecond_order = 2\nrecord = \"{record}\"\n{face}"
        ))
        .unwrap();
        let Ok(Edit::FacesTexture {
            kind,
            orders,
            record: Some(own),
            ..
        }) = text.edit()
        else {
            panic!("the entry is read");
        };
        assert_eq!((kind, orders), (3125, [Some(5), Some(2)]));
        assert_eq!(own[0], 0xAB);
        let bad: FacesTextureText =
            toml::from_str(&format!("texture = 1\norder = 8\n{face}")).unwrap();
        assert!(bad.edit().is_err());
        let short: FacesTextureText =
            toml::from_str(&format!("texture = 1\nrecord = \"ab\"\n{face}")).unwrap();
        assert!(short.edit().is_err());
        let add: TextureAddText = toml::from_str("texture = 5808\n").unwrap();
        assert!(matches!(
            add.edit(),
            Ok(Edit::TextureAdd {
                kind: 5808,
                record: None
            })
        ));
        // The edits grow the table in their order, once for equal entries.
        let edits = [
            add.edit().unwrap(),
            text.edit().unwrap(),
            add.edit().unwrap(),
        ]
        .map(|edit| PlanEdit {
            road: 0,
            join: [0, 0],
            line: 1,
            edit,
        });
        let mut table = TextureTable::of(&[0, 1]);
        table.grow_for(&edits);
        assert_eq!(table.kinds.len(), FIRST_ADDED + 2);
        assert_eq!(table.owned.len(), 1);
    }
}
