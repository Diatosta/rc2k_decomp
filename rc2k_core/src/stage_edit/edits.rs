//! The edit list a mod keeps for one stage: what is taken away from the stage's own course file
//! and which of its points are moved. It holds no game data, only numbers of the stage's file:
//! each face with its type byte (its first byte), each point with the place it has in the file,
//! which is how the list refuses a file it was not written for.
//!
//! The file is TOML (places are whole numbers of 16.16 fixed point: 65536 is one unit of length;
//! y is up):
//!
//! ```toml
//! format = 1         # 2 when an added face keeps the rest of its record (`AddedFace::rest`)
//! stage = 41
//!
//! [[remove]]
//! face = 1234
//! kind = 3
//!
//! [[move]]
//! point = 5678
//! from = [2097152, 3276800, 4194304]
//! to = [2097152, 3342336, 4194304]
//!
//! [[change]]            # a face's look, checked by the look the file has
//! face = 99
//! from = { kind = 0, texture = 4, switches = 0, second_kind = 0, second_texture = 0 }
//! to = { kind = 0, texture = 9, switches = 1024, second_kind = 0, second_texture = 0 }
//!
//! [[light]]             # a face's four corner lights, checked by the lights the file has
//! face = 99
//! from = [255, 255, 255, 255]
//! to = [255, 120, 255, 255]
//!
//! [[opacity]]           # a face's second picture's opacity at its four corners (0 clear .. 255
//! face = 99             # full), checked by the opacity the file has; the picture itself is a
//! from = [0, 0, 0, 0]   # change of the look (`second_texture`)
//! to = [0, 0, 255, 255]
//! ```
//!
//! A list may add: `file_faces` and `file_points` say how many faces and points the stage's file has
//! (a list that adds is for that file only), each `[[add_point]]` (`place = [x, y, z]`) is appended
//! after the file's points and each `[[add_face]]` (a look, four corner point numbers, the light
//! bytes) after the file's faces, so that the first added point has the number `file_points`.
//! Corners name the file's points or the added ones.
//!
//! A list may also give the stage's table of objects more: each `[[object_slot]]` (`slot`, `kind`)
//! makes an object slot of the stage's table hold an object kind, and each `[[object_skin]]`
//! (`texture_kind`, `picture`) puts a picture into a place of the stage's picture lists that the stage
//! leaves empty, so that objects of kinds from other stages can stand in this one; the stage then
//! loads from an extended course file (`extended_course`) made with them.
//!
//! It lives in the mod at `srclvls/levelNN/cdat00c.edit.toml` (`file_name`), beside where the
//! stage's own course file would be, and is applied when the stage loads. Face and point numbers
//! are those of the course file as the mod or the game holds it. The course's points are shared by
//! the faces that meet at them, so a moved point moves every face that uses it.

use super::EditError;
use super::image::{
    CourseImage, DRAWN_BELOW, FIRST_OBJECT, FaceBytes, LAST_OBJECT, MARKER, Point, dword, is_drawn,
};
use super::look::{AddedFace, Look, is_object, lights_of, put_lights};
use super::over::{opacity_of, put_opacity};
use crate::mods::added::{Assets, Kind};
use crate::race::extended_course::{
    self, ExtraTexture, Extras, MOST_OBJECT_ENTRIES, RECORD_BYTES, Traits,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file's format number: format 2 holds the rest of an added face's record (the bytes no field
/// of it holds, `AddedFace::rest`). A list none of whose added faces has a rest is written in
/// format 1, as before; both are read.
pub const FORMAT: u32 = 2;

/// The format a list with no added face's rest is written in.
pub const FORMAT_WITHOUT_RESTS: u32 = 1;

/// The most faces a list may name (a stage's own faces are under 0x100000).
pub const MOST_REMOVALS: usize = 0x10_0000;

/// The most points a list may move.
pub const MOST_MOVES: usize = 0x10_0000;

/// The most faces and the most points a list may add.
pub const MOST_ADDED: usize = 0x1_0000;

/// The most faces a list may change.
pub const MOST_CHANGES: usize = 0x10_0000;

/// The most bytes a list's file may have.
pub const MOST_BYTES: usize = 1 << 24;

/// The path of a stage's edit list under a mod's folder, with the stage's number in two digits.
pub fn file_name(stage: u32) -> String {
    format!("srclvls/level{stage:02}/cdat00c.edit.toml")
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    stage: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    remove: Vec<RemoveText>,
    #[serde(default, rename = "move", skip_serializing_if = "Vec::is_empty")]
    moves: Vec<MoveText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file_faces: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file_points: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    add_point: Vec<AddPointText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    add_face: Vec<AddedFace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    change: Vec<ChangeText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    object_slot: Vec<ObjectSlotText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    object_skin: Vec<ObjectSkinText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    object_picture: Vec<ObjectPictureText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    texture: Vec<TextureText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    light: Vec<LightText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    opacity: Vec<LightText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    line: Vec<super::lines::LineText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    junction: Vec<JunctionText>,
}

/// A place where roads meet that was told which road runs through it (`PlaceOverride`).
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct JunctionText {
    /// The lowest line number of the roads at the place, and the way along that road in millimetres.
    road: u32,
    way_mm: i32,
    runs_through: u32,
}

/// An entry names the game's own object kind by number, or an added model by its id (`model`).
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct ObjectSlotText {
    slot: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
}

/// A picture by the game's number, or an added picture by its id (`asset`).
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct ObjectSkinText {
    texture_kind: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asset: Option<String>,
}

/// A texture of the stage's own, past the first 256 (numbered 256, 257 ... in the order of the
/// entries): the texture kind of the game it shows (which picture and part of it) and its info
/// record in hexadecimal, a copy of the kind's with the picture laid another way.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct TextureText {
    kind: u32,
    record: String,
}

impl TextureText {
    fn of(texture: &ExtraTexture) -> Self {
        let record = texture
            .record
            .as_deref()
            .map(|r| r.iter().map(|b| format!("{b:02x}")).collect())
            .unwrap_or_default();
        Self {
            kind: texture.kind,
            record,
        }
    }

    fn into_texture(self) -> Result<ExtraTexture, EditError> {
        let digits = RECORD_BYTES * 2;
        if self.record.len() != digits || !self.record.is_ascii() {
            return Err(EditError::new(format!(
                "a texture's record in the edit list is {digits} hexadecimal digits"
            )));
        }
        let record = rc2k_program::hex::hex_to_array(&self.record).ok_or_else(|| {
            EditError::new("a texture's record in the edit list has a non-hexadecimal digit")
        })?;
        let record = Box::new(record);
        Ok(ExtraTexture {
            kind: self.kind,
            record: Some(record),
            traits: Traits::default(),
        })
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct ObjectPictureText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asset: Option<String>,
}

/// The game's number an entry names, by number (a game's own) or by an added asset's id.
fn read_number(
    kind: Kind,
    number: Option<u32>,
    id: Option<&str>,
    assets: &Assets,
) -> Result<u32, EditError> {
    match (number, id) {
        (Some(_), Some(_)) => Err(EditError::new(
            "an entry of the edit list names a model or picture by number and by id",
        )),
        (None, None) => Err(EditError::new(
            "an entry of the edit list names no model or picture",
        )),
        (Some(n), None) if is_added(kind, n) => Err(EditError::new(format!(
            "the edit list names the number {n}, which is one of an added {}: name it by its id",
            kind.word()
        ))),
        (Some(n), None) => Ok(n),
        (None, Some(id)) => assets.number_of(kind, id).map_err(EditError::new),
    }
}

fn is_added(kind: Kind, number: u32) -> bool {
    match kind {
        Kind::Model => Assets::is_model_kind(number),
        Kind::Picture => Assets::is_picture_number(number),
    }
}

/// How an entry is written: the game's own number, or the id of the added asset the number is.
fn write_number(
    kind: Kind,
    number: u32,
    assets: &Assets,
) -> Result<(Option<u32>, Option<String>), EditError> {
    if !is_added(kind, number) {
        return Ok((Some(number), None));
    }
    match assets.id_of(kind, number).map_err(EditError::new)? {
        Some(id) => Ok((None, Some(id.to_owned()))),
        None => Ok((Some(number), None)),
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct LightText {
    face: u32,
    from: [u8; 4],
    to: [u8; 4],
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct AddPointText {
    place: Point,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct ChangeText {
    face: u32,
    from: Look,
    to: Look,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct MoveText {
    point: u32,
    from: Point,
    to: Point,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct RemoveText {
    face: u32,
    kind: u8,
    /// A marker's second byte (which object it stands for): only for a marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    object: Option<u8>,
}

/// What a face taken away is checked by: its type byte, and for a marker (an object standing on the
/// course) the object it stands for in the high byte.
pub fn removal_key(face: &FaceBytes) -> u16 {
    u16::from(face[0])
        | if face[0] == MARKER {
            u16::from(face[1]) << 8
        } else {
            0
        }
}

/// Whether a face can be taken away: a drawn face or the marker of an object.
pub fn can_remove(face: &FaceBytes) -> bool {
    is_drawn(face) || (face[0] == MARKER && (FIRST_OBJECT..=LAST_OBJECT).contains(&face[1]))
}

/// A point moved: where the stage's file has it and where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointMove {
    pub from: Point,
    pub to: Point,
}

/// A face's look changed: what the file has and what the list makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookChange {
    pub from: Look,
    pub to: Look,
}

/// A face's corner lights changed: what the file has and what the list makes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightChange {
    pub from: [u8; 4],
    pub to: [u8; 4],
}

/// A face's second picture's opacity at its four corners changed: what the file has and what the
/// list makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpacityChange {
    pub from: [u8; 4],
    pub to: [u8; 4],
}

/// How many faces and points a stage's own course file has: what a list that adds is written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Base {
    pub faces: u32,
    pub points: u32,
}

impl Base {
    pub fn of(image: &CourseImage) -> Self {
        Self {
            faces: image.faces.len() as u32,
            points: image.points.len() as u32,
        }
    }
}

/// A thing two edit lists both change, so that they cannot both apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    Face(u32),
    Point(u32),
    /// Both change the look of a face.
    Look(u32),
    /// Both change the corner lights of a face.
    Light(u32),
    /// Both change the opacity of a face's second picture.
    Opacity(u32),
    /// Both set an object slot, to different kinds.
    ObjectSlot(u8),
    /// Both put a picture in the same place of the picture lists, different pictures.
    Skin(u16),
    /// Both add faces or points (the added ones are numbered after the file's own, so two lists
    /// that add would number them alike).
    Added,
}

impl std::fmt::Display for Overlap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Overlap::Face(n) => write!(f, "both take away face {n}"),
            Overlap::Point(n) => write!(f, "both move point {n}"),
            Overlap::Look(n) => write!(f, "both change the look of face {n}"),
            Overlap::Light(n) => write!(f, "both change the corner lights of face {n}"),
            Overlap::Opacity(n) => {
                write!(f, "both change the opacity of face {n}'s second picture")
            }
            Overlap::ObjectSlot(n) => {
                write!(f, "both make object slot {n} hold a kind, different ones")
            }
            Overlap::Skin(n) => write!(
                f,
                "both put different pictures in the picture lists' place of kind {n}"
            ),
            Overlap::Added => f.write_str("both add faces, points or textures"),
        }
    }
}

/// The edits of one stage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditList {
    pub stage: u32,
    /// The faces taken away, each with what it is checked by (`removal_key`), by face number.
    pub removed: BTreeMap<u32, u16>,
    /// The points moved, by point number.
    pub moved: BTreeMap<u32, PointMove>,
    /// The faces whose look changes, by face number (the file's own faces).
    pub changed: BTreeMap<u32, LookChange>,
    /// The faces whose corner lights change, by face number (the file's own faces).
    pub lit: BTreeMap<u32, LightChange>,
    /// The faces whose second picture's opacity changes, by face number (the file's own faces).
    pub opacity: BTreeMap<u32, OpacityChange>,
    /// The file the added things are numbered after: kept with them.
    pub base: Option<Base>,
    /// The points added, numbered from `base.points`.
    pub added_points: Vec<Point>,
    /// The faces added, numbered from `base.faces`.
    pub added_faces: Vec<AddedFace>,
    /// The object slots of the stage's table made to hold a kind, by slot.
    pub object_slots: BTreeMap<u8, u32>,
    /// The pictures put in the picture lists' empty places, by the texture kind the place is of.
    pub object_skins: BTreeMap<u16, u32>,
    /// The pictures the stage loads besides its own, for the objects added.
    pub object_pictures: std::collections::BTreeSet<u32>,
    /// The textures of the stage's own the faces' looks name (numbered from 256, in this order): a
    /// kind of the game with a record that lays its picture another way (`placement`).
    pub textures: Vec<ExtraTexture>,
    /// The lines of the stage (fences and rows of objects built along points), with the faces each
    /// made, numbered as the added faces are.
    pub lines: Vec<super::lines::Line>,
    /// The places where roads meet that were told which road runs through them.
    pub junctions: Vec<super::road_network::PlaceOverride>,
    /// What reading the file found to tell (lines written in an older shape, read as the new one
    /// and written in it at the next save). Never written.
    pub read_notes: Vec<super::road_file::ReadNote>,
}

/// The ids of the lines of an edit list's text with a point whose land settings have the retired
/// key `ease` (read and passed over: `land_ease::PointLand`), to be told of.
fn lines_with_point_ease(text: &str) -> Vec<u32> {
    if !text.contains("ease") {
        return Vec::new();
    }
    let Ok(file) = toml::from_str::<toml::Table>(text) else {
        return Vec::new();
    };
    let Some(toml::Value::Array(lines)) = file.get("line") else {
        return Vec::new();
    };
    lines
        .iter()
        .filter_map(|line| {
            let points = line.get("points")?.as_array()?;
            points
                .iter()
                .any(|p| p.get("land").and_then(|l| l.get("ease")).is_some())
                .then(|| line.get("id")?.as_integer()?.try_into().ok())?
        })
        .collect()
}

impl EditList {
    /// About the bytes the list holds: the items of its tables and lists by their size, each entry
    /// of a table with its key, and its lines (`Line::bytes`).
    pub fn bytes(&self) -> usize {
        fn table<K, V>(map: &BTreeMap<K, V>) -> usize {
            map.len() * (std::mem::size_of::<K>() + std::mem::size_of::<V>())
        }
        std::mem::size_of::<EditList>()
            + table(&self.removed)
            + table(&self.moved)
            + table(&self.changed)
            + table(&self.lit)
            + table(&self.opacity)
            + std::mem::size_of_val(self.added_points.as_slice())
            + std::mem::size_of_val(self.added_faces.as_slice())
            + table(&self.object_slots)
            + table(&self.object_skins)
            + self.object_pictures.len() * 4
            + self
                .textures
                .iter()
                .map(|t| std::mem::size_of_val(t) + t.record.as_ref().map_or(0, |r| r.len()))
                .sum::<usize>()
            + self
                .lines
                .iter()
                .map(super::lines::Line::bytes)
                .sum::<usize>()
            + std::mem::size_of_val(self.junctions.as_slice())
    }

    /// One more than the highest texture any of the lines names (0 when they name none): the
    /// stage must list that many textures to be able to build them.
    pub fn textures_named_by_lines(&self) -> usize {
        self.lines
            .iter()
            .map(super::lines::Line::textures_named)
            .max()
            .unwrap_or(0)
    }

    pub fn new(stage: u32) -> Self {
        Self {
            stage,
            removed: BTreeMap::new(),
            moved: BTreeMap::new(),
            changed: BTreeMap::new(),
            lit: BTreeMap::new(),
            opacity: BTreeMap::new(),
            base: None,
            added_points: Vec::new(),
            added_faces: Vec::new(),
            object_slots: BTreeMap::new(),
            object_skins: BTreeMap::new(),
            object_pictures: std::collections::BTreeSet::new(),
            textures: Vec::new(),
            lines: Vec::new(),
            junctions: Vec::new(),
            read_notes: Vec::new(),
        }
    }

    /// Takes over what `old` holds that is in no course: the lines (their points and settings) and
    /// the roads the junctions were told. A course a mod's program builds from its document is made
    /// again at every change, and the list of what that made holds none of them.
    pub fn carry_lines(&mut self, old: &EditList) {
        self.lines.clone_from(&old.lines);
        self.junctions.clone_from(&old.junctions);
    }

    pub fn is_empty(&self) -> bool {
        self.object_slots.is_empty()
            && self.object_skins.is_empty()
            && self.object_pictures.is_empty()
            && self.textures.is_empty()
            && self.removed.is_empty()
            && self.moved.is_empty()
            && self.changed.is_empty()
            && self.lit.is_empty()
            && self.opacity.is_empty()
            && self.lines.is_empty()
            && self.junctions.is_empty()
            && !self.adds()
    }

    /// Whether the list adds faces or points.
    pub fn adds(&self) -> bool {
        !self.added_points.is_empty() || !self.added_faces.is_empty()
    }

    /// The first thing this list and `other` both change, if there is one: a face both take away
    /// or a point both move. Lists that overlap in nothing apply in either order to the same
    /// result (every number is the stage's file's own).
    pub fn overlap(&self, other: &EditList) -> Option<Overlap> {
        let face = self
            .removed
            .keys()
            .find(|f| other.removed.contains_key(f))
            .map(|&f| Overlap::Face(f));
        face.or_else(|| {
            self.moved
                .keys()
                .find(|p| other.moved.contains_key(p))
                .map(|&p| Overlap::Point(p))
        })
        .or_else(|| {
            self.changed
                .keys()
                .find(|f| other.changed.contains_key(f))
                .map(|&f| Overlap::Look(f))
        })
        .or_else(|| {
            self.lit
                .keys()
                .find(|f| other.lit.contains_key(f))
                .map(|&f| Overlap::Light(f))
        })
        .or_else(|| {
            self.opacity
                .keys()
                .find(|f| other.opacity.contains_key(f))
                .map(|&f| Overlap::Opacity(f))
        })
        .or_else(|| {
            self.object_slots
                .iter()
                .find(|(slot, kind)| other.object_slots.get(slot).is_some_and(|k| k != *kind))
                .map(|(&slot, _)| Overlap::ObjectSlot(slot))
        })
        .or_else(|| {
            self.object_skins
                .iter()
                .find(|(kind, picture)| other.object_skins.get(kind).is_some_and(|p| p != *picture))
                .map(|(&kind, _)| Overlap::Skin(kind))
        })
        .or_else(|| {
            let numbers_faces =
                |l: &EditList| l.adds() || !l.lines.is_empty() || !l.textures.is_empty();
            (numbers_faces(self) && numbers_faces(other)).then_some(Overlap::Added)
        })
    }

    /// `other`'s edits added to this list's (they must not overlap: the first of an overlap stays).
    pub fn absorb(&mut self, other: &EditList) {
        for (&face, &kind) in &other.removed {
            self.removed.entry(face).or_insert(kind);
        }
        for (&point, &moved) in &other.moved {
            self.moved.entry(point).or_insert(moved);
        }
        for (&face, &change) in &other.changed {
            self.changed.entry(face).or_insert(change);
        }
        for (&face, &change) in &other.lit {
            self.lit.entry(face).or_insert(change);
        }
        for (&face, &change) in &other.opacity {
            self.opacity.entry(face).or_insert(change);
        }
        for (&slot, &kind) in &other.object_slots {
            self.object_slots.entry(slot).or_insert(kind);
        }
        for (&kind, &picture) in &other.object_skins {
            self.object_skins.entry(kind).or_insert(picture);
        }
        self.object_pictures
            .extend(other.object_pictures.iter().copied());
        if self.textures.is_empty() {
            self.textures.clone_from(&other.textures);
        }
        if (other.adds() || !other.lines.is_empty()) && !self.adds() && self.lines.is_empty() {
            self.base = other.base;
            self.added_points.clone_from(&other.added_points);
            self.added_faces.clone_from(&other.added_faces);
            self.lines.clone_from(&other.lines);
            self.junctions.clone_from(&other.junctions);
        }
    }

    /// The list read from a file's text. Refused: text that is not the format, another format
    /// number, a face named twice.
    pub fn parse(text: &str) -> Result<Self, EditError> {
        Self::parse_with(text, &Assets::default())
    }

    /// The list read from a file's text, with the ids of added models and pictures it names turned
    /// into the numbers `assets` gives them. Refused, as `parse` does, and an id no mod in force holds,
    /// or the number of an added asset (a file names those by id).
    pub fn parse_with(text: &str, assets: &Assets) -> Result<Self, EditError> {
        crate::mods::check_text_size(text, crate::mods::MOST_EDIT_TEXT_BYTES, "the edit list")
            .map_err(EditError::new)?;
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the edit list: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT && file.format != FORMAT_WITHOUT_RESTS {
            return Err(EditError::new(format!(
                "the edit list is of format {}, this program reads formats \
                 {FORMAT_WITHOUT_RESTS} and {FORMAT}",
                file.format
            )));
        }
        if file.remove.len() > MOST_REMOVALS
            || file.moves.len() > MOST_MOVES
            || file.change.len() > MOST_CHANGES
            || file.light.len() > MOST_CHANGES
            || file.opacity.len() > MOST_CHANGES
            || file.add_point.len() > MOST_ADDED
            || file.add_face.len() > MOST_ADDED
            || file.object_slot.len() > MOST_OBJECT_ENTRIES
            || file.object_skin.len() > MOST_OBJECT_ENTRIES
            || file.object_picture.len() > MOST_OBJECT_ENTRIES
            || file.texture.len() > extended_course::MOST_EXTRA
        {
            return Err(EditError::new(
                "the edit list names too many faces or points",
            ));
        }
        let mut list = Self::new(file.stage);
        match (file.file_faces, file.file_points) {
            (Some(faces), Some(points)) => list.base = Some(Base { faces, points }),
            (None, None) if file.add_point.is_empty() && file.add_face.is_empty() => {}
            _ => {
                return Err(EditError::new(
                    "an edit list that adds says how many faces and points the stage's file has \
                     (file_faces and file_points), and one that does not add leaves them out",
                ));
            }
        }
        list.added_points = file.add_point.into_iter().map(|p| p.place).collect();
        for (n, face) in file.add_face.iter().enumerate() {
            if let Some(why) = face.rest_problem() {
                return Err(EditError::new(format!(
                    "the edit list's added face {n}: {why}"
                )));
            }
            if face.needs_rest() && file.format == FORMAT_WITHOUT_RESTS {
                return Err(EditError::new(format!(
                    "the edit list's added face {n} has a rest, which a list of format \
                     {FORMAT_WITHOUT_RESTS} does not hold"
                )));
            }
        }
        list.added_faces = file.add_face;
        for o in file.object_slot {
            let kind = read_number(Kind::Model, o.kind, o.model.as_deref(), assets)?;
            if list.object_slots.insert(o.slot, kind).is_some() {
                return Err(EditError::new(format!(
                    "the edit list sets object slot {} twice",
                    o.slot
                )));
            }
        }
        for o in file.object_skin {
            let picture = read_number(Kind::Picture, o.picture, o.asset.as_deref(), assets)?;
            if list.object_skins.insert(o.texture_kind, picture).is_some() {
                return Err(EditError::new(format!(
                    "the edit list gives texture kind {} a picture twice",
                    o.texture_kind
                )));
            }
        }
        for o in file.object_picture {
            let picture = read_number(Kind::Picture, o.picture, o.asset.as_deref(), assets)?;
            if !list.object_pictures.insert(picture) {
                return Err(EditError::new(format!(
                    "the edit list loads picture {picture} twice"
                )));
            }
        }
        for text in file.texture {
            list.textures.push(text.into_texture()?);
        }
        if let Some(why) = list.extras().problem() {
            return Err(EditError::new(format!("the edit list's objects: {why}")));
        }
        if file.line.len() > super::lines::MOST_LINES {
            return Err(EditError::new("the edit list has too many lines"));
        }
        let first = list.base.map_or(0, |b| b.faces);
        let added_end = u32::try_from(list.added_faces.len())
            .ok()
            .and_then(|n| first.checked_add(n))
            .ok_or_else(|| EditError::new("the edit list's faces are more than a stage has"))?;
        let added = first..added_end;
        let point_ease = lines_with_point_ease(text);
        for text in file.line {
            let id = text.id;
            if list.lines.iter().any(|l| l.id == id) {
                return Err(EditError::new(format!("the edit list has line {id} twice")));
            }
            let line = text.into_line_noting(added.clone(), &mut list.read_notes)?;
            if point_ease.contains(&id) {
                list.read_notes.push(super::road_file::ReadNote {
                    line: line.label(),
                    upgrade: super::road_file::Upgrade::PointEase,
                });
            }
            list.lines.push(line);
        }
        for j in file.junction {
            let at = super::road_network::PlaceKey {
                road: j.road,
                way_mm: j.way_mm,
            };
            if list.junctions.iter().any(|o| o.at == at) {
                return Err(EditError::new(format!(
                    "the edit list tells the place at road {}, {} mm along it, twice",
                    j.road, j.way_mm
                )));
            }
            list.junctions.push(super::road_network::PlaceOverride {
                at,
                runs_through: j.runs_through,
            });
        }
        for c in file.change {
            if c.from == c.to {
                return Err(EditError::new(format!(
                    "the edit list changes face {} to the look it has",
                    c.face
                )));
            }
            let change = LookChange {
                from: c.from,
                to: c.to,
            };
            if list.changed.insert(c.face, change).is_some() {
                return Err(EditError::new(format!(
                    "the edit list changes face {} twice",
                    c.face
                )));
            }
        }
        for l in file.light {
            if l.from == l.to {
                return Err(EditError::new(format!(
                    "the edit list lights face {} as it is",
                    l.face
                )));
            }
            let change = LightChange {
                from: l.from,
                to: l.to,
            };
            if list.lit.insert(l.face, change).is_some() {
                return Err(EditError::new(format!(
                    "the edit list lights face {} twice",
                    l.face
                )));
            }
        }
        for o in file.opacity {
            if o.from == o.to {
                return Err(EditError::new(format!(
                    "the edit list gives face {} the opacity it has",
                    o.face
                )));
            }
            let change = OpacityChange {
                from: o.from,
                to: o.to,
            };
            if list.opacity.insert(o.face, change).is_some() {
                return Err(EditError::new(format!(
                    "the edit list sets the opacity of face {} twice",
                    o.face
                )));
            }
        }
        for r in file.remove {
            let key = u16::from(r.kind) | r.object.map_or(0, |o| u16::from(o) << 8);
            if list.removed.insert(r.face, key).is_some() {
                return Err(EditError::new(format!(
                    "the edit list removes face {} twice",
                    r.face
                )));
            }
        }
        for m in file.moves {
            if m.from == m.to {
                return Err(EditError::new(format!(
                    "the edit list moves point {} to the place it has",
                    m.point
                )));
            }
            let moved = PointMove {
                from: m.from,
                to: m.to,
            };
            if list.moved.insert(m.point, moved).is_some() {
                return Err(EditError::new(format!(
                    "the edit list moves point {} twice",
                    m.point
                )));
            }
        }
        Ok(list)
    }

    /// The object slots and skins the list sets, as an extended course carries them.
    pub fn extras(&self) -> Extras {
        let mut extras = Extras {
            textures: self.textures.clone(),
            object_slots: self.object_slots.iter().map(|(&s, &k)| (s, k)).collect(),
            skins: self.object_skins.iter().map(|(&k, &p)| (k, p)).collect(),
            pictures: self.object_pictures.iter().copied().collect(),
            ..Extras::default()
        };
        // The pictures of the textures' kinds are loaded with the stage (a picture it lists
        // already is not listed twice).
        for picture in extras.pictures_of_kinds() {
            if !extras.pictures.contains(&picture) {
                extras.pictures.push(picture);
            }
        }
        extras
    }

    /// The list without the points it adds that no face it adds uses, the others numbered anew
    /// (and the faces' corners with them): a face deleted after it was made leaves no point behind.
    pub fn without_unused_points(&self) -> EditList {
        let Some(base) = self.base else {
            return self.clone();
        };
        let first = base.points;
        let named = |face: &AddedFace| -> Vec<u32> { face.points[..face.corners()].to_vec() };
        let mut used = vec![false; self.added_points.len()];
        for face in &self.added_faces {
            for p in named(face) {
                if let Some(k) = p.checked_sub(first).filter(|&k| (k as usize) < used.len()) {
                    used[k as usize] = true;
                }
            }
        }
        // Each kept point's new number: the base's, then the kept in order.
        let mut next = first;
        let new_number: Vec<Option<u32>> = used
            .iter()
            .map(|&u| {
                u.then(|| {
                    next += 1;
                    next - 1
                })
            })
            .collect();
        let renumber = |p: u32| match p.checked_sub(first) {
            Some(k) => new_number.get(k as usize).copied().flatten().unwrap_or(p),
            None => p,
        };
        let mut list = self.clone();
        list.added_points = self
            .added_points
            .iter()
            .zip(&used)
            .filter(|(_, u)| **u)
            .map(|(p, _)| *p)
            .collect();
        for face in &mut list.added_faces {
            let triangle = face.is_triangle();
            face.points = face.points.map(renumber);
            if triangle {
                face.points[3] = face.points[2];
            }
            // An object's record names its point too.
            if let Some(record) = &mut face.marker {
                record[4..8].copy_from_slice(&face.points[0].to_le_bytes());
            }
        }
        list
    }

    /// The first added or re-textured face that uses a texture the stage's table (`localdat`'s 256
    /// texture numbers) has no entry for.
    pub fn check_textures(&self, table: &[u32]) -> Result<(), EditError> {
        let table: Vec<u32> = table
            .iter()
            .copied()
            .chain(self.textures.iter().map(|t| t.kind))
            .collect();
        let looks = self
            .added_faces
            .iter()
            .enumerate()
            .map(|(n, f)| (format!("added face {n}"), f.look))
            .chain(
                self.changed
                    .iter()
                    .map(|(face, c)| (format!("face {face}, changed,"), c.to)),
            );
        for (what, look) in looks {
            for texture in [look.texture, look.second_texture] {
                if let Some(why) = super::check::texture_problem_of(&table, texture) {
                    return Err(EditError::new(format!(
                        "the edit list for stage {}: {what} uses {why}",
                        self.stage
                    )));
                }
            }
        }
        Ok(())
    }

    /// The list as its file's text (faces and points in order).
    pub fn to_text(&self) -> String {
        self.to_text_with(&Assets::default())
            .expect("a list that names added models or pictures is written with `to_text_with`")
    }

    /// The list as its file's text, the added models and pictures it names written by their ids
    /// (as `assets` says which number is which). Refused: a number of an added asset no mod holds.
    pub fn to_text_with(&self, assets: &Assets) -> Result<String, EditError> {
        let mut slots = Vec::new();
        for (&slot, &number) in &self.object_slots {
            let (kind, model) = write_number(Kind::Model, number, assets)?;
            slots.push(ObjectSlotText { slot, kind, model });
        }
        let mut pictures = Vec::new();
        for &number in &self.object_pictures {
            let (picture, asset) = write_number(Kind::Picture, number, assets)?;
            pictures.push(ObjectPictureText { picture, asset });
        }
        let mut skins = Vec::new();
        for (&texture_kind, &number) in &self.object_skins {
            let (picture, asset) = write_number(Kind::Picture, number, assets)?;
            skins.push(ObjectSkinText {
                texture_kind,
                picture,
                asset,
            });
        }
        let file = FileText {
            format: if self.added_faces.iter().any(AddedFace::needs_rest) {
                FORMAT
            } else {
                FORMAT_WITHOUT_RESTS
            },
            stage: self.stage,
            remove: self
                .removed
                .iter()
                .map(|(&face, &key)| RemoveText {
                    face,
                    kind: key as u8,
                    object: (key >> 8 != 0).then_some((key >> 8) as u8),
                })
                .collect(),
            moves: self
                .moved
                .iter()
                .map(|(&point, m)| MoveText {
                    point,
                    from: m.from,
                    to: m.to,
                })
                .collect(),
            file_faces: self.base.filter(|_| self.adds()).map(|b| b.faces),
            file_points: self.base.filter(|_| self.adds()).map(|b| b.points),
            add_point: self
                .added_points
                .iter()
                .map(|&place| AddPointText { place })
                .collect(),
            add_face: self.added_faces.clone(),
            object_slot: slots,
            object_picture: pictures,
            texture: self.textures.iter().map(TextureText::of).collect(),
            object_skin: skins,
            change: self
                .changed
                .iter()
                .map(|(&face, c)| ChangeText {
                    face,
                    from: c.from,
                    to: c.to,
                })
                .collect(),
            light: self
                .lit
                .iter()
                .map(|(&face, c)| LightText {
                    face,
                    from: c.from,
                    to: c.to,
                })
                .collect(),
            opacity: self
                .opacity
                .iter()
                .map(|(&face, c)| LightText {
                    face,
                    from: c.from,
                    to: c.to,
                })
                .collect(),
            line: self.lines.iter().map(super::lines::LineText::of).collect(),
            junction: self
                .junctions
                .iter()
                .map(|o| JunctionText {
                    road: o.at.road,
                    way_mm: o.at.way_mm,
                    runs_through: o.runs_through,
                })
                .collect(),
        };
        let mut text = String::from(
            "# A stage edit list (the stage editor writes it): faces of the stage's own course\n\
             # file taken away, each checked by its type byte, points moved, each checked by the\n\
             # place it has in the file (16.16 fixed point: 65536 is one unit; y is up), faces\n\
             # whose look changes (checked by the look the file has), and faces and points added\n\
             # after the file's own.\n",
        );
        text.push_str(
            &toml::to_string(&file)
                .map_err(|e| EditError::new(format!("the edit list cannot be written: {e}")))?,
        );
        Ok(text)
    }

    /// The list applied to `image`, the course file's lists, for a race: faces and points added,
    /// looks changed, points moved, faces taken away (gone from the lists). Refused, with nothing
    /// changed, where the list is not for this course file: counts that differ from the ones it
    /// says it adds to, a face that is not there or whose type byte or look is not the one the list
    /// names, a face that is not a drawn one, a point that is not there or not where the list says,
    /// an added face that names a point that is not there.
    pub fn apply(&self, image: &mut CourseImage) -> Result<(), EditError> {
        self.apply_as(image, true)
    }

    /// The list applied as `apply` does but the faces taken away stay in the lists (the editor shows
    /// them as taken away).
    pub fn apply_keeping_removed(&self, image: &mut CourseImage) -> Result<(), EditError> {
        self.apply_as(image, false)
    }

    fn apply_as(&self, image: &mut CourseImage, drop_removed: bool) -> Result<(), EditError> {
        let stage = self.stage;
        if let Some(base) = self.base {
            let have = Base::of(image);
            if have != base {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} adds to a course file of {} faces and {} points, \
                     but the course has {} faces and {} points",
                    base.faces, base.points, have.faces, have.points
                )));
            }
        } else if self.adds() {
            return Err(EditError::new(format!(
                "the edit list for stage {stage} adds without saying which course file it is for"
            )));
        }
        for (&point, m) in &self.moved {
            let Some(found) = image.points.get(point as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} moves point {point}, but the course has only {} points",
                    image.points.len()
                )));
            };
            if *found != m.from {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} moves point {point} from {:?}, but the course has it at {found:?}",
                    m.from
                )));
            }
        }
        for (&face, &key) in &self.removed {
            let Some(found) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} removes face {face}, but the course has only {} faces",
                    image.faces.len()
                )));
            };
            if removal_key(found) != key {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} removes face {face} as {key:#06x}, but the course's face is {:#06x}",
                    removal_key(found)
                )));
            }
            if !can_remove(found) {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} removes face {face}, which is neither a drawn face nor an object"
                )));
            }
        }
        for (&face, change) in &self.changed {
            let Some(found) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} changes face {face}, but the course has only {} faces",
                    image.faces.len()
                )));
            };
            if !is_drawn(found) || Look::of(found) != change.from {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} changes face {face} from {:?}, but the course's face is {:?}",
                    change.from,
                    Look::of(found)
                )));
            }
            if change.to.kind >= DRAWN_BELOW {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} makes face {face} of type {}, which is not a drawn face",
                    change.to.kind
                )));
            }
        }
        for (&face, change) in &self.lit {
            let Some(found) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} lights face {face}, but the course has only {} faces",
                    image.faces.len()
                )));
            };
            if !is_drawn(found) || lights_of(found) != change.from {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} lights face {face} from {:?}, but the course's face has {:?}",
                    change.from,
                    lights_of(found)
                )));
            }
        }
        for (&face, change) in &self.opacity {
            let Some(found) = image.faces.get(face as usize) else {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} sets the opacity of face {face}, but the course has only {} faces",
                    image.faces.len()
                )));
            };
            if !is_drawn(found) || opacity_of(found) != change.from {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} sets the opacity of face {face} from {:?}, but the course's face has {:?}",
                    change.from,
                    opacity_of(found)
                )));
            }
        }
        let total_points = image.points.len() + self.added_points.len();
        for (n, face) in self.added_faces.iter().enumerate() {
            if let Some(record) = &face.marker {
                if !is_object(record) || face.points[0] != dword(record, 4) {
                    return Err(EditError::new(format!(
                        "the edit list for stage {stage} adds face {n} as an object, but its record is not an object's or stands at another point"
                    )));
                }
            } else if face.look.kind >= DRAWN_BELOW {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} adds face {n} of type {}, which is not a drawn face",
                    face.look.kind
                )));
            }
            let corners = face.corners();
            let named = &face.points[..corners];
            if named.iter().any(|&p| p as usize >= total_points) {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} adds face {n} with a corner that names a point that is not there"
                )));
            }
            if corners > 1 && (named[0] == named[1] || named[0] == named[2] || named[1] == named[2])
            {
                return Err(EditError::new(format!(
                    "the edit list for stage {stage} adds face {n} with two corners at one point"
                )));
            }
        }
        image.points.extend_from_slice(&self.added_points);
        let first = image.faces.len() as u32;
        image
            .faces
            .extend(self.added_faces.iter().map(AddedFace::to_bytes));
        for (n, face) in self.added_faces.iter().enumerate() {
            let key = first + n as u32;
            if let Some(corners) = face.picture {
                image.pictures.insert(key, corners);
            }
            if let Some(corners) = face.over_picture {
                image
                    .pictures
                    .insert(key | crate::race::extended_course::OVER_PICTURE, corners);
            }
        }
        for (&face, change) in &self.changed {
            change.to.put(&mut image.faces[face as usize]);
        }
        for (&face, change) in &self.lit {
            put_lights(&mut image.faces[face as usize], change.to);
        }
        for (&face, change) in &self.opacity {
            put_opacity(&mut image.faces[face as usize], change.to);
        }
        for (&point, m) in &self.moved {
            image.points[point as usize] = m.to;
        }
        if drop_removed {
            image.retain_faces(|n, _| !self.removed.contains_key(&(n as u32)));
        }
        Ok(())
    }

    /// A course file with the list applied: the file as it is when the list is empty.
    pub fn apply_to_file(&self, file: &[u8]) -> Result<Vec<u8>, EditError> {
        self.apply_to_file_with(file, &Assets::default())
    }

    /// `apply_to_file`, the added models and pictures the list names (by the numbers `assets`
    /// gives them) carried in the file by their ids.
    pub fn apply_to_file_with(&self, file: &[u8], assets: &Assets) -> Result<Vec<u8>, EditError> {
        if self.is_empty() {
            return Ok(file.to_vec());
        }
        let mut image = CourseImage::parse(file)?;
        self.apply(&mut image)?;
        let packed = image.pack_mapped();
        let mut extras = self.extras();
        extras.named(assets).map_err(EditError::new)?;
        let extras = image.carrying_pictures(&extras, |face| Some(packed.faces[face as usize]));
        // The game's format unless something needs the extended one (`format_reasons`).
        CourseImage::wrapped(
            packed.file,
            image.textures_used().max(self.textures_named_by_lines()),
            &extras,
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    /// A lines file the editor wrote (a road with sections, sidewalks and fades) is read whole, and
    /// written again it is read as the same lines.
    #[test]
    fn a_lines_file_the_editor_wrote_is_read() {
        let text = include_str!("testdata/amazing_stage_lines.toml");
        let list = EditList::parse(text).unwrap();
        assert!(!list.lines.is_empty());
        let again = EditList::parse(&list.to_text()).unwrap();
        assert_eq!(again.lines, list.lines);
    }

    use super::super::image::tests::straight;
    use super::super::image::{UNIT, dword};
    use super::*;

    #[test]
    fn a_list_made_again_carries_the_lines_and_the_junctions_and_no_edits() {
        use super::super::lines::{Line, Spec, Wall};
        use super::super::road_network::{PlaceKey, PlaceOverride};
        let mut old = EditList::new(41);
        old.lines = vec![
            Line::new(1, Spec::Wall(Wall::default())),
            Line::new(3, Spec::Wall(Wall::default())),
        ];
        old.junctions = vec![PlaceOverride {
            at: PlaceKey { road: 3, way_mm: 0 },
            runs_through: 3,
        }];
        old.removed.insert(2, 7);
        // The list of a course made again whole has none of the old one's edits, and its lines.
        let mut list = EditList::new(41);
        list.carry_lines(&old);
        assert_eq!(list.lines, old.lines);
        assert_eq!(list.junctions, old.junctions);
        assert!(list.removed.is_empty());
        // Lines taken away meanwhile do not stay.
        old.lines.truncate(1);
        list.carry_lines(&old);
        assert_eq!(list.lines.len(), 1);
    }

    #[test]
    fn a_text_longer_than_a_file_may_be_is_refused_unread() {
        let long = "#".repeat(crate::mods::MOST_EDIT_TEXT_BYTES + 1);
        assert!(EditList::parse(&long).unwrap_err().0.contains("longer"));
        assert!(crate::stage_edit::lines_file::read(&long, &Assets::default()).is_err());
    }

    #[test]
    fn opacity_changes_round_trip_apply_and_are_checked_against_the_file() {
        let mut image = straight(4, 10, 10);
        let mut list = EditList::new(41);
        list.opacity.insert(
            2,
            OpacityChange {
                from: [0; 4],
                to: [0, 40, 255, 0xF9],
            },
        );
        assert!(list.to_text().contains("[[opacity]]"));
        assert_eq!(EditList::parse(&list.to_text()).unwrap(), list);
        assert!(!list.is_empty());
        let mut other = EditList::new(41);
        other.opacity.insert(2, list.opacity[&2]);
        assert_eq!(list.overlap(&other), Some(Overlap::Opacity(2)));
        let mut file = image.clone();
        list.apply(&mut file).unwrap();
        assert_eq!(opacity_of(&file.faces[2]), [0, 40, 255, 0xF9]);
        // A face that is not as the list says refuses the list.
        put_opacity(&mut image.faces[2], [9, 0, 0, 0]);
        assert!(list.apply(&mut image).is_err());
    }

    #[test]
    fn a_list_round_trips_through_its_text() {
        let mut list = EditList::new(41);
        list.removed.insert(1234, 3);
        list.removed.insert(7, 0);
        let again = EditList::parse(&list.to_text()).unwrap();
        assert_eq!(again, list);
        assert!(list.to_text().contains("stage = 41"));
    }

    #[test]
    fn the_file_is_named_by_the_stage() {
        assert_eq!(file_name(7), "srclvls/level07/cdat00c.edit.toml");
        assert_eq!(file_name(41), "srclvls/level41/cdat00c.edit.toml");
    }

    #[test]
    fn a_wrong_file_is_refused() {
        for text in [
            "format = 3\nstage = 1\n",
            "format = 1\n",
            "format = 1\nstage = 1\nodd = 2\n",
            "format = 1\nstage = 1\n[[remove]]\nface = 3\nkind = 0\n[[remove]]\nface = 3\nkind = 0\n",
            "format = 1\nstage = 1\n[[remove]]\nface = 3\n",
            "not toml at all =",
        ] {
            assert!(EditList::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn faces_are_taken_out_and_checked_by_their_type() {
        let image = straight(10, 0, 0);
        let file = image.pack();
        let packed = CourseImage::parse(&file).unwrap();
        // Face numbers are the file's: find a quad and the marker beyond.
        let quad = packed.faces.iter().position(|f| f[0] == 0).unwrap() as u32;
        let mut list = EditList::new(1);
        list.removed.insert(quad, 0);
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.faces.len(), packed.faces.len() - 1);
        // The wrong type byte, a face past the end and a marker are refused.
        for (face, kind) in [(quad, 5), (9999, 0)] {
            let mut bad = EditList::new(1);
            bad.removed.insert(face, kind);
            assert!(bad.apply_to_file(&file).is_err());
        }
        let marker = packed.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        let mut bad = EditList::new(1);
        bad.removed.insert(marker, 0xFF);
        assert!(bad.apply_to_file(&file).is_err());
    }

    fn moved(from: Point, to: Point) -> PointMove {
        PointMove { from, to }
    }

    #[test]
    fn moves_round_trip_through_the_text() {
        let mut list = EditList::new(41);
        list.removed.insert(3, 0);
        list.moved.insert(9, moved([1, 2, 3], [1, 2 * UNIT, 3]));
        list.moved.insert(2, moved([0, 0, 0], [-5, 1, 6]));
        let text = list.to_text();
        assert!(text.contains("[[move]]"), "{text}");
        assert_eq!(EditList::parse(&text).unwrap(), list);
        assert!(!list.is_empty());
        // A list with only moves, or only faces taken away, writes only that.
        let mut only = EditList::new(2);
        only.moved.insert(1, moved([1, 1, 1], [2, 2, 2]));
        assert!(!only.to_text().contains("[[remove]]"));
        let mut only = EditList::new(2);
        only.removed.insert(1, 0);
        assert!(!only.to_text().contains("[[move]]"));
        assert!(
            !EditList::parse(
                "format = 1\nstage = 2\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,4]\n"
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn a_wrong_move_is_refused() {
        for text in [
            // To where it is.
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,3]\n",
            // Twice.
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,4]\n[[move]]\npoint = 1\nfrom = [1,2,3]\nto = [1,2,5]\n",
            // Missing a place.
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2]\nto = [1,2,4]\n",
            "format = 1\nstage = 1\n[[move]]\npoint = 1\nfrom = [1,2,3]\n",
        ] {
            assert!(EditList::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn points_are_moved_and_checked_by_their_place() {
        let image = straight(4, 0, 0);
        let file = image.pack();
        let packed = CourseImage::parse(&file).unwrap();
        let from = packed.points[1];
        let to = [from[0], from[1] + 3 * UNIT, from[2]];
        let mut list = EditList::new(1);
        list.moved.insert(1, moved(from, to));
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        // Packing may renumber points: the moved place is there once and the faces keep their corners.
        assert_eq!(edited.points.len(), packed.points.len());
        assert_eq!(edited.points.iter().filter(|p| **p == to).count(), 1);
        // (Other points of the course may stand at the old place too.)
        let at = |image: &CourseImage, p: Point| image.points.iter().filter(|q| **q == p).count();
        assert_eq!(at(&edited, from) + 1, at(&packed, from));
        assert_eq!(edited.faces.len(), packed.faces.len());
        // A place the file does not have it at, a point past the end: refused, nothing changed.
        let mut elsewhere = EditList::new(1);
        elsewhere.moved.insert(1, moved([7, 7, 7], [8, 8, 8]));
        assert!(elsewhere.apply_to_file(&file).is_err());
        let mut past = EditList::new(1);
        past.moved.insert(99_999, moved(from, to));
        assert!(past.apply_to_file(&file).is_err());
        let mut before = packed.clone();
        assert!(elsewhere.apply(&mut before).is_err());
        assert_eq!(before, packed);
    }

    #[test]
    fn a_point_moved_into_another_cell_is_regrouped() {
        let image = straight(2, 0, 0);
        let file = image.pack();
        let packed = CourseImage::parse(&file).unwrap();
        // The first corner of the first quad, sent a whole cell (32 units) along x.
        let face = packed.faces.iter().find(|f| f[0] == 0).unwrap();
        let corner = dword(face, 4);
        let from = packed.points[corner as usize];
        let to = [from[0] + 40 * UNIT, from[1], from[2]];
        let mut list = EditList::new(1);
        list.moved.insert(corner, moved(from, to));
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.points.iter().filter(|p| **p == to).count(), 1);
        assert_eq!(edited.faces.len(), packed.faces.len());
        // Every face still names points that are there, and the moved place is one of a face's corners.
        let uses = edited
            .faces
            .iter()
            .filter(|f| f[0] == 0)
            .any(|f| edited.corners(f).contains(&to));
        assert!(uses);
    }

    #[test]
    fn lists_overlap_where_they_change_the_same_thing() {
        let mut a = EditList::new(1);
        a.removed.insert(5, 0);
        a.moved.insert(7, moved([1, 1, 1], [2, 2, 2]));
        let mut b = EditList::new(1);
        b.removed.insert(6, 0);
        b.moved.insert(8, moved([1, 1, 1], [3, 3, 3]));
        assert_eq!(a.overlap(&b), None);
        let mut both = a.clone();
        both.absorb(&b);
        assert_eq!(both.removed.len(), 2);
        assert_eq!(both.moved.len(), 2);
        let mut c = EditList::new(1);
        c.removed.insert(5, 0);
        assert_eq!(a.overlap(&c), Some(Overlap::Face(5)));
        let mut d = EditList::new(1);
        d.moved.insert(7, moved([1, 1, 1], [9, 9, 9]));
        assert_eq!(both.overlap(&d), Some(Overlap::Point(7)));
        assert!(Overlap::Point(7).to_string().contains("point 7"));
    }

    #[test]
    fn an_empty_list_leaves_the_file_as_it_is() {
        let file = straight(3, 0, 0).pack();
        assert_eq!(EditList::new(1).apply_to_file(&file).unwrap(), file);
    }

    fn course() -> (Vec<u8>, CourseImage) {
        let file = straight(4, 0, 0).pack();
        let image = CourseImage::parse(&file).unwrap();
        (file, image)
    }

    fn added(image: &CourseImage) -> EditList {
        let n = image.points.len() as u32;
        let mut list = EditList::new(1);
        list.base = Some(Base::of(image));
        list.added_points = vec![
            [0, 90 * UNIT, 0],
            [UNIT, 90 * UNIT, 0],
            [0, 90 * UNIT, UNIT],
        ];
        list.added_faces = vec![AddedFace::new(
            Look {
                kind: 8,
                texture: 4,
                switches: 0x80,
                ..Look::default()
            },
            [n, n + 1, n + 2, n + 2],
            None,
        )];
        list
    }

    #[test]
    fn adds_and_looks_round_trip_through_the_text() {
        let (_, image) = course();
        let mut list = added(&image);
        let from = Look::of(&image.faces[1]);
        list.changed.insert(
            1,
            LookChange {
                from,
                to: from.with_texture(9),
            },
        );
        list.removed.insert(0, 0);
        let text = list.to_text();
        assert!(
            text.contains("[[add_face]]") && text.contains("[[add_point]]"),
            "{text}"
        );
        assert!(
            text.contains("file_faces") && text.contains("[[change]]"),
            "{text}"
        );
        assert_eq!(EditList::parse(&text).unwrap(), list);
        assert!(!list.is_empty());
        // A list that does not add does not name counts.
        assert!(!EditList::new(1).to_text().contains("file_faces"));
    }

    #[test]
    fn an_added_face_s_rest_is_written_in_format_2_and_lists_without_rests_stay_format_1() {
        let (_, image) = course();
        let mut list = added(&image);
        let old = list.to_text();
        assert!(
            old.contains("\nformat = 1\n") && !old.contains("rest = "),
            "{old}"
        );
        assert_eq!(EditList::parse(&old).unwrap(), list);
        // A face carrying a byte beside its fog, as a wall copied from a stage does.
        let mut record = list.added_faces[0].to_bytes();
        record[0x27] = 4;
        list.added_faces[0] = AddedFace::whole(&record);
        let text = list.to_text();
        assert!(
            text.contains("\nformat = 2\n") && text.contains("rest = "),
            "{text}"
        );
        let back = EditList::parse(&text).unwrap();
        assert_eq!(back, list);
        assert_eq!(back.added_faces[0].to_bytes(), record);
        // A list of format 1 does not hold a rest.
        assert!(EditList::parse(&text.replacen("\nformat = 2\n", "\nformat = 1\n", 1)).is_err());
    }

    #[test]
    fn the_points_no_added_face_uses_are_left_out_and_the_rest_numbered_anew() {
        let (_, image) = course();
        let n = image.points.len() as u32;
        let mut list = added(&image);
        // Nothing unused: the list is the same.
        assert_eq!(list.without_unused_points(), list);
        // A point in front of the used ones, and one after, that no face uses (a face made
        // there was deleted): the used three follow each other from the file's last.
        list.added_points.insert(0, [5 * UNIT, 90 * UNIT, 0]);
        list.added_points.push([6 * UNIT, 90 * UNIT, 0]);
        let corners = [n + 1, n + 2, n + 3, n + 3];
        list.added_faces[0].points = corners;
        let pruned = list.without_unused_points();
        assert_eq!(pruned.added_points, added(&image).added_points);
        assert_eq!(pruned.added_faces, added(&image).added_faces);
        // A quad keeps its fourth corner; a list that adds nothing is untouched.
        list.added_points.push([7 * UNIT, 90 * UNIT, 0]);
        list.added_faces[0].points = [n + 1, n + 2, n + 3, n + 5];
        let quad = list.without_unused_points();
        assert_eq!(quad.added_points.len(), 4);
        assert_eq!(quad.added_faces[0].points, [n, n + 1, n + 2, n + 3]);
        let none = EditList::new(1);
        assert_eq!(none.without_unused_points(), none);
    }

    #[test]
    fn added_and_changed_looks_use_only_textures_the_stage_lists() {
        let (_, image) = course();
        let mut list = added(&image);
        let mut table = [0u32; super::super::check::TEXTURES];
        let e = list.check_textures(&table).unwrap_err().0;
        assert!(e.contains("added face 0") && e.contains("texture 4"), "{e}");
        table[4] = 0x40;
        assert!(list.check_textures(&table).is_ok());
        let from = Look::of(&image.faces[1]);
        list.changed.insert(
            1,
            LookChange {
                from,
                to: from.with_texture(9),
            },
        );
        let e = list.check_textures(&table).unwrap_err().0;
        assert!(
            e.contains("face 1, changed") && e.contains("texture 9"),
            "{e}"
        );
        table[9] = 0x90;
        assert!(list.check_textures(&table).is_ok());
    }

    #[test]
    fn a_list_that_adds_names_the_file_it_adds_to() {
        let (_, image) = course();
        let mut list = added(&image);
        let text = list.to_text();
        assert!(EditList::parse(&text.replace("file_faces", "other")).is_err());
        let without = text
            .lines()
            .filter(|l| !l.starts_with("file_points"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(EditList::parse(&without).is_err());
        // Only one of the counts is refused.
        assert!(EditList::parse("format = 1\nstage = 1\nfile_faces = 3\n").is_err());
        // The counts are checked against the file.
        let mut other = course().1;
        other.faces.pop();
        assert!(list.apply(&mut other).is_err());
        list.base = None;
        assert!(list.apply(&mut course().1).is_err());
    }

    #[test]
    fn added_faces_and_points_are_numbered_after_the_files_and_packed() {
        let (file, image) = course();
        let list = added(&image);
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.faces.len(), image.faces.len() + 1);
        assert_eq!(edited.points.len(), image.points.len() + 3);
        // The new triangle is in the file with its texture and its three corners at their places.
        let triangle = edited
            .faces
            .iter()
            .find(|f| f[0] == 8 && f[1] == 4)
            .unwrap();
        let corners = edited.corners(triangle);
        assert_eq!(corners.len(), 3);
        assert!(corners.iter().all(|p| p[1] == 90 * UNIT));
        // Kept in the editor's lists the added faces stay at the end, numbered after the file's.
        let mut shown = image.clone();
        list.apply_keeping_removed(&mut shown).unwrap();
        assert_eq!(shown.faces.len(), image.faces.len() + 1);
        assert_eq!(shown.faces.last().unwrap()[1], 4);
    }

    #[test]
    fn an_added_face_that_is_wrong_is_refused() {
        let (file, image) = course();
        let n = image.points.len() as u32;
        for change in [
            // A corner at a point that is not there.
            |l: &mut EditList, n: u32| l.added_faces[0].points[0] = n + 50,
            // Two corners at one point.
            |l: &mut EditList, n: u32| l.added_faces[0].points[1] = n,
            // Not a drawn face.
            |l: &mut EditList, _| l.added_faces[0].look.kind = 0xFF,
        ] {
            let mut list = added(&image);
            change(&mut list, n);
            assert!(list.apply_to_file(&file).is_err());
        }
    }

    #[test]
    fn a_look_is_changed_where_the_file_has_the_look_the_list_names() {
        let (file, image) = course();
        let quad = image.faces.iter().position(|f| f[0] == 0).unwrap();
        let from = Look::of(&image.faces[quad]);
        let to = from.with_texture(33).with_switches(0x400, 0);
        let mut list = EditList::new(1);
        list.changed.insert(quad as u32, LookChange { from, to });
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.faces.iter().filter(|f| Look::of(f) == to).count(), 1);
        // Another file (the look is not the one named), a face past the end, a marker, a type that is
        // not drawn: refused.
        let mut wrong = list.clone();
        wrong.changed.get_mut(&(quad as u32)).unwrap().from.texture = 99;
        assert!(wrong.apply_to_file(&file).is_err());
        let mut past = list.clone();
        past.changed.insert(9999, LookChange { from, to });
        assert!(past.apply_to_file(&file).is_err());
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap() as u32;
        let mut on_marker = EditList::new(1);
        on_marker.changed.insert(marker, LookChange { from, to });
        assert!(on_marker.apply_to_file(&file).is_err());
        let mut undrawn = list.clone();
        undrawn.changed.get_mut(&(quad as u32)).unwrap().to.kind = 0x20;
        assert!(undrawn.apply_to_file(&file).is_err());
        // The same look twice, a change to the look it has: refused when read.
        assert!(EditList::parse("format = 1\nstage = 1\n[[change]]\nface = 1\nfrom = {kind=0,texture=1,switches=0,second_kind=0,second_texture=0}\nto = {kind=0,texture=1,switches=0,second_kind=0,second_texture=0}\n").is_err());
    }

    #[test]
    fn an_object_marker_is_taken_away_and_checked_by_the_object_it_is() {
        let (file, image) = course();
        let tree = image
            .faces
            .iter()
            .position(|f| f[0] == 0xFF && f[1] == 5)
            .unwrap() as u32;
        let mut list = EditList::new(1);
        list.removed
            .insert(tree, removal_key(&image.faces[tree as usize]));
        let edited = CourseImage::parse(&list.apply_to_file(&file).unwrap()).unwrap();
        assert_eq!(edited.faces.len(), image.faces.len() - 1);
        assert!(!edited.faces.iter().any(|f| f[0] == 0xFF && f[1] == 5));
        assert_eq!(EditList::parse(&list.to_text()).unwrap(), list);
        assert!(list.to_text().contains("object = 5"));
        // Another object kind at the face, or a route marker: refused.
        let mut other = list.clone();
        other.removed.insert(tree, 0x06FF);
        assert!(other.apply_to_file(&file).is_err());
        let route = image
            .faces
            .iter()
            .position(|f| f[0] == 0xFF && f[1] == 0x3E)
            .unwrap() as u32;
        let mut chain = EditList::new(1);
        chain
            .removed
            .insert(route, removal_key(&image.faces[route as usize]));
        assert!(chain.apply_to_file(&file).is_err());
    }

    #[test]
    fn lists_that_add_or_change_the_same_thing_overlap() {
        let (_, image) = course();
        let (a, b) = (added(&image), added(&image));
        assert_eq!(a.overlap(&b), Some(Overlap::Added));
        assert!(Overlap::Added.to_string().contains("add"));
        let mut c = EditList::new(1);
        let from = Look::of(&image.faces[0]);
        c.changed.insert(
            0,
            LookChange {
                from,
                to: from.with_texture(3),
            },
        );
        let mut d = c.clone();
        assert_eq!(c.overlap(&d), Some(Overlap::Look(0)));
        d.changed.clear();
        // A list that adds and one that only changes apply together.
        assert_eq!(a.overlap(&c), None);
        let mut both = c.clone();
        both.absorb(&a);
        assert!(both.adds() && !both.changed.is_empty());
    }

    fn zed_assets() -> Assets {
        let id: crate::mods::id::ModId = "zed".parse().unwrap();
        let added = crate::mods::added::Added::parse(
            &id,
            "[[model]]\nname = \"m\"\nfile = \"a.ro3\"\n[[picture]]\nname = \"p\"\nfile = \"b.pcx\"\n",
            &["a.ro3", "b.pcx"],
        )
        .unwrap();
        Assets::build(&[(&id, &added)]).unwrap()
    }

    #[test]
    fn added_models_and_pictures_are_written_by_id_and_never_by_number() {
        let assets = zed_assets();
        let mut list = EditList::new(41);
        list.object_slots.insert(5, 800);
        list.object_slots.insert(6, 42);
        list.object_skins.insert(0x84, 3000);
        list.object_pictures.insert(3000);
        let text = list.to_text_with(&assets).unwrap();
        assert!(text.contains("model = \"zed/m\"") && text.contains("asset = \"zed/p\""));
        assert!(!text.contains("800") && !text.contains("3000"), "{text}");
        assert_eq!(
            EditList::parse_with(&text, &assets).unwrap().object_slots,
            list.object_slots
        );
        let back = EditList::parse_with(&text, &assets).unwrap();
        assert_eq!(
            (back.object_skins, back.object_pictures),
            (list.object_skins.clone(), list.object_pictures.clone())
        );
        // The numbers move with the mods in force: the file still names the same assets.
        let e = EditList::parse_with(&text, &Assets::default())
            .unwrap_err()
            .0;
        assert!(e.contains("zed/m") && e.contains("not held"), "{e}");
        let raw = "format = 1\nstage = 41\n[[object_slot]]\nslot = 5\nkind = 800\n";
        assert!(EditList::parse_with(raw, &assets).is_err());
        assert!(list.to_text_with(&Assets::default()).is_err());
        // The container made from the list carries the ids.
        let mut extras = list.extras();
        extras.named(&assets).unwrap();
        assert_eq!(extras.asset_ids, ["zed/m", "zed/p"]);
    }

    #[test]
    fn textures_of_the_stages_own_are_written_read_and_checked() {
        let mut list = EditList::new(41);
        let from = Look::of(&course().1.faces[0]);
        list.textures.push(ExtraTexture {
            kind: 10020,
            record: Some(Box::new([0xAB; RECORD_BYTES])),
            ..ExtraTexture::default()
        });
        let text = list.to_text();
        assert!(
            text.contains("[[texture]]") && text.contains("kind = 10020"),
            "{text}"
        );
        let back = EditList::parse(&text).unwrap();
        assert_eq!(back.textures, list.textures);
        assert!(!back.is_empty());
        // The container carries the texture and the picture its kind names.
        let extras = back.extras();
        assert_eq!(extras.kinds(), [10020]);
        assert_eq!(extras.pictures, [626]);
        // A look may name it (texture 256), and only while the list has it.
        let mut changed = list.clone();
        changed.changed.insert(
            0,
            LookChange {
                from,
                to: from.with_texture(256),
            },
        );
        let table = [1u32; 256];
        assert!(changed.check_textures(&table).is_ok());
        changed.textures.clear();
        assert!(changed.check_textures(&table).is_err());
        // A record of the wrong length is refused.
        let bad = text.replace(&"ab".repeat(RECORD_BYTES), "abab");
        assert!(EditList::parse(&bad).is_err());
        // Two lists that each have textures overlap.
        assert_eq!(list.overlap(&list.clone()), Some(Overlap::Added));
    }

    #[test]
    fn a_list_with_textures_makes_the_extended_course_that_carries_them() {
        let (file, image) = course();
        let mut list = EditList::new(41);
        let from = Look::of(&image.faces[0]);
        list.textures.push(ExtraTexture {
            kind: 10020,
            record: Some(Box::new([0x5A; RECORD_BYTES])),
            ..ExtraTexture::default()
        });
        list.changed.insert(
            0,
            LookChange {
                from,
                to: from.with_texture(256),
            },
        );
        let edited = list.apply_to_file(&file).unwrap();
        let (back, extras) = CourseImage::parse_file(&edited).unwrap();
        assert_eq!(Look::of(&back.faces[0]).texture, 256);
        assert_eq!(extras.textures, list.textures);
        // The picture the kind names is loaded with the stage.
        assert_eq!(extras.pictures, [626]);
    }
}
