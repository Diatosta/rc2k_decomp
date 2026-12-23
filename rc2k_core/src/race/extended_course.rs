//! The extended course file: a stage with more than 256 textures.
//!
//! A face's texture is a byte in the game's own course file, and the stage's texture table lists
//! 256 kinds. A stage that needs more is kept in this container instead (the same file name, told
//! apart by its first four bytes):
//!
//! ```text
//! "RC2X"  section count (u32)  then each section: tag (4 bytes), length (u32), bytes
//! "COUR"  the course, in the game's own layout; each drawn face's byte `HIGH_TEXTURES_AT` holds the
//!         high four bits of its two texture numbers (`faces::set_textures`)
//! "TKND"  (optional) the kinds of textures 256 and on, dwords in order (as the stage's `localdat`
//!         lists the first 256)
//! "PICS"  (optional) the pictures the stage loads besides those its settings list: a u32 count and
//!         that many picture numbers
//! "TINF"  (optional) the info records of the textures whose kind the game's own texture info has no
//!         record for (a picture of the stage's own): a u32 count, then for each the texture's place
//!         in the list of `TKND` (u32) and its `RECORD_BYTES` bytes
//! "TANI"  (optional) what the textures past 255 are like to draw: a u32 count (that of `TKND`), then
//!         for each a tint (u32), a speed (u16, 0 for a texture that does not animate) and the
//!         eight frames of its animation (u16 each)
//! "OBJS"  (optional) the stage's object slots set beyond its settings' table: a u32 count and for each
//!         the slot (u32, `OBJECT_SLOTS`) and the object kind (u32) it holds
//! "SKIN"  (optional) pictures put in places of the settings' picture lists that the stage leaves empty
//!         (the pictures its added objects are drawn with): a u32 count and for each the kind the
//!         place is of (u32, as `SKIN_KINDS`) and the picture's number (u32)
//! "FPIC"  (optional) the faces that carry picture corners of their own: a u32 count and for each the
//!         face's number in the course (u32, rising, a drawn face; with `OVER_PICTURE`, bit 31, the
//!         corners of its picture over its own) and its four corners' picture coordinates (u, v as
//!         u32 each, corner by corner: see `FacePicture`)
//! "AIDS"  (optional) the ids (`mod/name`) of the models and pictures mods add that the entries above name:
//!         a u32 count and for each a byte length and the id's bytes. An entry of "OBJS" (its kind),
//!         "SKIN" (its picture) or "PICS" names one by `ASSET_FLAG` or its place in this list. The
//!         game's numbers for added assets are never written (see `mods::added`).
//! ```
//!
//! The course is the game's own layout so that everything that reads a face finds its texture in
//! the face; the byte it uses is one that none of the game's drawn faces uses. A course whose
//! textures fit a byte is kept in the plain format, which this container never replaces.

use super::faces::{BYTE_TEXTURES, FACE_BYTES, MOST_FACES, MOST_TEXTURES};
use crate::Invalid;
use crate::mods::added::Assets;
use crate::stage_edit::image::{HEADER, RECORD, is_drawn_kind};

/// The container's first four bytes.
pub const MAGIC: [u8; 4] = *b"RC2X";
/// The course section's tag.
const COURSE: [u8; 4] = *b"COUR";
/// The extra texture kinds' tag.
const KINDS: [u8; 4] = *b"TKND";
/// The extra pictures' tag.
const PICTURES: [u8; 4] = *b"PICS";
/// The texture info records' tag.
const RECORDS: [u8; 4] = *b"TINF";
/// The animations' and tints' tag.
const TRAITS: [u8; 4] = *b"TANI";
/// The object slots' tag, and the skins' tag.
const OBJECTS: [u8; 4] = *b"OBJS";
const SKINS: [u8; 4] = *b"SKIN";
/// The faces' own picture corners' tag.
const FACE_PICTURES: [u8; 4] = *b"FPIC";
/// The added assets' ids' tag.
const ASSET_IDS: [u8; 4] = *b"AIDS";
/// An entry's value with this bit set names an added asset: its place in `Extras::asset_ids` is in the
/// low bits.
pub const ASSET_FLAG: u32 = 0x8000_0000;
/// The most ids (and the longest) a container may carry.
pub const MOST_ASSET_IDS: usize = 2 * MOST_OBJECT_ENTRIES;
const MOST_ID_BYTES: usize = 100;
/// The bytes before the first section.
const HEAD: usize = 8;
/// The most extra textures.
pub const MOST_EXTRA: usize = MOST_TEXTURES - BYTE_TEXTURES;
/// The bytes of a texture's info record (those of a texture kind in the game's texture info).
pub const RECORD_BYTES: usize = 0x80;
/// The most pictures a stage's extended course adds to its settings' lists.
pub const MOST_PICTURES: usize = 60;
/// The highest picture number a texture's place can be (the game's texture places are below 0xFA0).
pub const LAST_PICTURE: u32 = 0xF9F;
/// The bytes of a texture's traits in the `TANI` section.
const TRAITS_BYTES: usize = 4 + 2 + 2 * FRAMES;
/// The fastest speed (the game's table of speeds has 256 entries).
pub const MOST_SPEED: u16 = 255;
/// The frames of an animation.
pub const FRAMES: usize = 8;
/// The slots a stage's table of objects holds that the objects standing on the course may name.
pub const OBJECT_SLOTS: std::ops::RangeInclusive<u8> = 2..=0x37;
/// The highest object kind a model file's name can hold (four digits).
pub const MOST_OBJECT_KIND: u32 = 9999;
/// The texture kinds whose pictures the stage's settings list: the ranges of kinds the three picture
/// lists give a place each (the first list, the second and the third).
pub const SKIN_KINDS: [std::ops::Range<u16>; 3] = [0..0x34, 0x40..0x70, 0x80..0x88];
/// The most object slots and skins a container may carry.
pub const MOST_OBJECT_ENTRIES: usize = 256;
/// The bytes of a face's entry in the `FPIC` section: its number and its eight coordinates.
const FACE_PICTURE_BYTES: usize = 4 + 8 * 4;
/// The coordinate of a picture's far edge: one whole page of the picture's texture (a texel is
/// `PAGE / 256`), as the polygon drawer takes coordinates. A coordinate is a whole number of
/// 2^-24 pages, so a window is told to a 65536th of a texel, and the coordinates run to 255
/// pages, enough for a picture repeated that many times across one face.
pub const PAGE: u32 = 1 << 24;

/// A face's own picture corners: where each of its four corners lies on its picture, as (u, v) in
/// 2^-24 pages (`PAGE` is one whole page), corner by corner in the face's own order (corner 0 to 3,
/// as the face record lists them). A face without them is laid by its texture's record, its
/// order and the texture's place.
pub type PictureCorners = [[u32; 2]; 4];

/// The bit of a face picture's face number (an `FPIC` entry's, a key of `CourseImage::pictures`)
/// that makes it the corners of the face's picture over its own (its second picture). Without
/// such an entry the picture over a face is laid by the face's own picture corners when it has
/// them, else by its texture.
pub const OVER_PICTURE: u32 = rc2k_program::built::OVER_PICTURE;

/// The face a face picture's number is of, without `OVER_PICTURE`.
pub const fn picture_face(number: u32) -> u32 {
    number & !OVER_PICTURE
}

/// A face that carries its own picture corners instead of its texture's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacePicture {
    /// The face's number in the course (with `OVER_PICTURE`: the corners are those of its picture
    /// over its own).
    pub face: u32,
    pub corners: PictureCorners,
}

/// How a texture past 255 is drawn: its tint, and its animation (the textures it shows in turn).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traits {
    /// The tint a face of this texture is drawn with (0 for none).
    pub tint: u32,
    /// How fast the texture animates, an index of the game's table of speeds; 0 for a texture that
    /// does not.
    pub speed: u16,
    /// The textures shown in turn, by number (any of the stage's, past 255 or not).
    pub frames: [u16; FRAMES],
}

/// A texture past the first 256.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtraTexture {
    /// What its picture and part of the picture are (a texture number of the game's table).
    pub kind: u32,
    /// Its own info record, for a kind the game's texture info has no record for.
    pub record: Option<Box<[u8; RECORD_BYTES]>>,
    pub traits: Traits,
}

/// What a container carries besides the course: the textures past the first 256 and the pictures
/// the stage loads for them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Extras {
    pub textures: Vec<ExtraTexture>,
    pub pictures: Vec<u32>,
    /// Object slots (slot, kind) the stage's table of objects gets: each makes the slot hold the kind.
    pub object_slots: Vec<(u8, u32)>,
    /// Pictures (kind, picture) put into places of the stage's picture lists that it leaves empty.
    pub skins: Vec<(u16, u32)>,
    /// The faces with picture corners of their own, by face number, rising. These are the file's
    /// numbers: an editor keeps them with its faces (`CourseImage::pictures`) and turns them into
    /// these when it writes the course.
    pub face_pictures: Vec<FacePicture>,
    /// The ids of added assets the slots' kinds, the skins' pictures and the pictures name by
    /// `ASSET_FLAG` and their place here (instead of a game number: see `named` and `resolved`).
    pub asset_ids: Vec<String>,
}

impl Extras {
    /// The textures' kinds, in order.
    pub fn kinds(&self) -> Vec<u32> {
        self.textures.iter().map(|t| t.kind).collect()
    }

    /// Whether there is nothing.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
            && self.pictures.is_empty()
            && self.object_slots.is_empty()
            && self.skins.is_empty()
            && self.face_pictures.is_empty()
    }

    /// Whether `value` names an id of this list.
    fn names_id(&self, value: u32) -> bool {
        value & ASSET_FLAG != 0 && ((value & !ASSET_FLAG) as usize) < self.asset_ids.len()
    }

    /// The game numbers of added assets turned into their ids (what is written to a file): `assets`
    /// says which number is which. Refused, with the reason: an added number no mod in force holds.
    pub fn named(&mut self, assets: &crate::mods::added::Assets) -> Result<(), String> {
        use crate::mods::added::Kind;
        let put = |ids: &mut Vec<String>, kind: Kind, value: &mut u32| -> Result<(), String> {
            if let Some(id) = assets.id_of(kind, *value)? {
                let at = match ids.iter().position(|i| i == id) {
                    Some(at) => at,
                    None => {
                        ids.push(id.to_owned());
                        ids.len() - 1
                    }
                };
                *value = ASSET_FLAG | at as u32;
            }
            Ok(())
        };
        let mut ids = std::mem::take(&mut self.asset_ids);
        for (_, kind) in &mut self.object_slots {
            put(&mut ids, Kind::Model, kind)?;
        }
        for (_, picture) in &mut self.skins {
            put(&mut ids, Kind::Picture, picture)?;
        }
        for picture in &mut self.pictures {
            put(&mut ids, Kind::Picture, picture)?;
        }
        self.asset_ids = ids;
        Ok(())
    }

    /// The ids turned into the game numbers `assets` gives them now. Refused, with the id named, an
    /// id no mod in force holds.
    pub fn resolved(&mut self, assets: &crate::mods::added::Assets) -> Result<(), String> {
        use crate::mods::added::Kind;
        let ids = std::mem::take(&mut self.asset_ids);
        let get = |kind: Kind, value: &mut u32| -> Result<(), String> {
            if value.checked_shr(31) == Some(1) {
                let id = ids
                    .get((*value & !ASSET_FLAG) as usize)
                    .ok_or("a stage's asset id that is not in its list")?;
                *value = assets.number_of(kind, id)?;
            }
            Ok(())
        };
        for (_, kind) in &mut self.object_slots {
            get(Kind::Model, kind)?;
        }
        for (_, picture) in &mut self.skins {
            get(Kind::Picture, picture)?;
        }
        for picture in &mut self.pictures {
            get(Kind::Picture, picture)?;
        }
        Ok(())
    }

    /// The pictures the textures' kinds name, each once, in the order of the textures. A kind
    /// below 16 is a part of the game's own texture sheet (picture 0), which no stage lists.
    pub fn pictures_of_kinds(&self) -> Vec<u32> {
        let mut pictures: Vec<u32> = Vec::new();
        for texture in self.textures.iter().filter(|t| t.kind >= 1 << 4) {
            let picture = texture.kind >> 4;
            if !pictures.contains(&picture) {
                pictures.push(picture);
            }
        }
        pictures
    }

    /// The first `n` textures, with the listed pictures their kinds name.
    pub fn first(&self, n: usize) -> Extras {
        let textures: Vec<ExtraTexture> = self.textures.iter().take(n).cloned().collect();
        let mut kept = Extras {
            textures,
            pictures: Vec::new(),
            ..Extras::default()
        };
        let named = kept.pictures_of_kinds();
        // A picture no texture names is one an object needs: it stays.
        let all_named = self.pictures_of_kinds();
        kept.pictures = self
            .pictures
            .iter()
            .copied()
            .filter(|p| named.contains(p) || !all_named.contains(p))
            .collect();
        kept.object_slots.clone_from(&self.object_slots);
        kept.skins.clone_from(&self.skins);
        kept.face_pictures.clone_from(&self.face_pictures);
        kept.asset_ids.clone_from(&self.asset_ids);
        kept
    }

    /// How many of the textures a stage whose faces use `used` textures (the highest number one
    /// less) must keep: those that many reach past 255, and the frames of the animations among them.
    pub fn reach(&self, used: usize) -> usize {
        let mut needed = used.saturating_sub(BYTE_TEXTURES).min(self.textures.len());
        loop {
            let frames = self.textures[..needed]
                .iter()
                .filter(|t| t.traits.speed != 0)
                .flat_map(|t| t.traits.frames)
                .map(|f| usize::from(f) + 1)
                .max()
                .unwrap_or(0);
            let more = frames
                .saturating_sub(BYTE_TEXTURES)
                .min(self.textures.len());
            if more <= needed {
                return needed;
            }
            needed = more;
        }
    }

    /// The reason these are not what a stage can have, if they are not.
    pub fn problem(&self) -> Option<&'static str> {
        if self.textures.len() > MOST_EXTRA {
            return Some("more textures than a stage can have");
        }
        if self.pictures.len() > MOST_PICTURES {
            return Some("more pictures than a stage's extended course can add");
        }
        for (n, picture) in self.pictures.iter().enumerate() {
            if !is_picture(*picture) && !self.names_id(*picture) {
                return Some("a picture number the game has no texture place for");
            }
            if self.pictures[..n].contains(picture) {
                return Some("a picture listed twice");
            }
        }
        if self.object_slots.len() > MOST_OBJECT_ENTRIES || self.skins.len() > MOST_OBJECT_ENTRIES {
            return Some("more object slots or skins than a stage's extended course can carry");
        }
        for (n, &(slot, kind)) in self.object_slots.iter().enumerate() {
            if !OBJECT_SLOTS.contains(&slot)
                || !((1..=MOST_OBJECT_KIND).contains(&kind) || self.names_id(kind))
            {
                return Some("an object slot or kind the game has none of");
            }
            if self.object_slots[..n].iter().any(|&(s, _)| s == slot) {
                return Some("an object slot set twice");
            }
        }
        for (n, &(kind, picture)) in self.skins.iter().enumerate() {
            if !SKIN_KINDS.iter().any(|r| r.contains(&kind))
                || !(is_picture(picture) || self.names_id(picture))
            {
                return Some("a skin for a kind or a picture the game has no place for");
            }
            if self.skins[..n].iter().any(|&(k, _)| k == kind) {
                return Some("a skin for one kind twice");
            }
        }
        if self.face_pictures.len() > MOST_FACES as usize {
            return Some("more faces with picture corners than a course can have");
        }
        if self
            .face_pictures
            .windows(2)
            .any(|w| w[0].face >= w[1].face)
        {
            return Some("faces with picture corners not in rising order of face number");
        }
        if self.asset_ids.len() > MOST_ASSET_IDS
            || self
                .asset_ids
                .iter()
                .any(|id| id.len() > MOST_ID_BYTES || crate::mods::added::check_id(id).is_err())
        {
            return Some("an asset id that is no id, or more ids than a stage can carry");
        }
        let wide = BYTE_TEXTURES + self.textures.len();
        for texture in &self.textures {
            let t = &texture.traits;
            if t.speed > MOST_SPEED {
                return Some("an animation speed past the game's table of speeds");
            }
            if t.speed != 0 && t.frames.iter().any(|&f| usize::from(f) >= wide) {
                return Some("an animation frame that is not a texture of the stage");
            }
        }
        None
    }
}

fn is_picture(picture: u32) -> bool {
    (1..=LAST_PICTURE).contains(&picture)
}

/// The highest texture kind of the game's own: the last place of its last picture.
pub const LAST_GAME_KIND: u32 = LAST_PICTURE * 16 + 15;

/// Whether a texture kind is one of the game's own: not 0 (no picture), not past the game's
/// last picture (the kind's upper bits are the picture's number), and so with no mark of an
/// added asset.
pub fn texture_kind_is_game(kind: u32) -> bool {
    (1..=LAST_GAME_KIND).contains(&kind)
}

/// What a course file holds: the course in the game's layout and what the extended format adds
/// (nothing for a plain file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts<'a> {
    pub course: &'a [u8],
    pub extras: Extras,
    /// Whether the file was a container.
    pub extended: bool,
}

/// Whether `file` is a container.
pub fn is_extended(file: &[u8]) -> bool {
    file.starts_with(&MAGIC)
}

fn dword(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// The sections of a container, each once: the course and the optional ones.
#[derive(Default)]
struct Sections<'a> {
    course: Option<&'a [u8]>,
    kinds: Option<&'a [u8]>,
    pictures: Option<&'a [u8]>,
    records: Option<&'a [u8]>,
    traits: Option<&'a [u8]>,
    objects: Option<&'a [u8]>,
    skins: Option<&'a [u8]>,
    face_pictures: Option<&'a [u8]>,
    ids: Option<&'a [u8]>,
}

/// The sections of a container.
fn sections(file: &[u8]) -> Result<Sections<'_>, Invalid> {
    let count = dword(file, 4).ok_or(Invalid("an extended course cut short in its head"))?;
    let (mut at, mut found) = (HEAD, Sections::default());
    for _ in 0..count {
        let tag: [u8; 4] = file
            .get(at..at + 4)
            .and_then(|t| t.try_into().ok())
            .ok_or(Invalid("an extended course cut short in a section's tag"))?;
        let length = dword(file, at + 4).ok_or(Invalid(
            "an extended course cut short in a section's length",
        ))? as usize;
        let body = file
            .get(at + 8..)
            .and_then(|rest| rest.get(..length))
            .ok_or(Invalid("an extended course's section runs past its end"))?;
        at += 8 + length;
        let slot = match tag {
            COURSE => &mut found.course,
            KINDS => &mut found.kinds,
            PICTURES => &mut found.pictures,
            RECORDS => &mut found.records,
            TRAITS => &mut found.traits,
            OBJECTS => &mut found.objects,
            SKINS => &mut found.skins,
            FACE_PICTURES => &mut found.face_pictures,
            ASSET_IDS => &mut found.ids,
            _ => {
                return Err(Invalid(
                    "an extended course with a section this program does not know",
                ));
            }
        };
        if slot.replace(body).is_some() {
            return Err(Invalid("an extended course with a section twice"));
        }
    }
    if at != file.len() {
        return Err(Invalid(
            "an extended course with bytes after its last section",
        ));
    }
    Ok(found)
}

/// The count at the start of a section's body and the entries after it, each `size` bytes: refused
/// when the body is not exactly that.
fn entries<'a>(
    body: &'a [u8],
    size: usize,
    what: &'static str,
) -> Result<(usize, &'a [u8]), Invalid> {
    let n = dword(body, 0).ok_or(Invalid(what))? as usize;
    let rest = &body[4..];
    if n.checked_mul(size) != Some(rest.len()) {
        return Err(Invalid(what));
    }
    Ok((n, rest))
}

/// A course file taken apart: a plain one is all course. Refused: a
/// section cut short, one met twice or not known, no course, or more textures, pictures or
/// records than a stage has room for or that do not belong together.
pub fn split(file: &[u8]) -> Result<Parts<'_>, Invalid> {
    if !is_extended(file) {
        return Ok(Parts {
            course: file,
            extras: Extras::default(),
            extended: false,
        });
    }
    let found = sections(file)?;
    let course = found
        .course
        .ok_or(Invalid("an extended course without its course section"))?;
    let mut extras = Extras::default();
    if let Some(body) = found.kinds {
        let what = "the extended course's kinds do not fill their section";
        let (n, rest) = entries(body, 4, what)?;
        if n > MOST_EXTRA {
            return Err(Invalid(
                "an extended course with more textures than a stage can have",
            ));
        }
        extras.textures = rest
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| ExtraTexture {
                kind: u32::from_le_bytes(*c),
                ..ExtraTexture::default()
            })
            .collect();
    }
    if let Some(body) = found.pictures {
        let what = "the extended course's pictures do not fill their section";
        let (n, rest) = entries(body, 4, what)?;
        if n > MOST_PICTURES {
            return Err(Invalid("an extended course with too many pictures"));
        }
        extras.pictures = rest
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
    }
    if let Some(body) = found.records {
        let what = "the extended course's texture records do not fill their section";
        let (n, rest) = entries(body, 4 + RECORD_BYTES, what)?;
        let mut last = None;
        for entry in rest.as_chunks::<{ 4 + RECORD_BYTES }>().0.iter().take(n) {
            let at = dword(entry, 0).unwrap_or(u32::MAX) as usize;
            if at >= extras.textures.len() || last.is_some_and(|l| at <= l) {
                return Err(Invalid(
                    "the extended course's texture records are not of its textures, in order",
                ));
            }
            last = Some(at);
            let mut record = Box::new([0u8; RECORD_BYTES]);
            record.copy_from_slice(&entry[4..]);
            extras.textures[at].record = Some(record);
        }
    }
    if let Some(body) = found.traits {
        let what = "the extended course's animations do not fill their section";
        let (n, rest) = entries(body, TRAITS_BYTES, what)?;
        if n != extras.textures.len() {
            return Err(Invalid(
                "the extended course's animations are not of its textures",
            ));
        }
        for (texture, entry) in extras
            .textures
            .iter_mut()
            .zip(rest.as_chunks::<TRAITS_BYTES>().0)
        {
            texture.traits = Traits {
                tint: dword(entry, 0).unwrap_or(0),
                speed: word(entry, 4),
                frames: std::array::from_fn(|k| word(entry, 6 + 2 * k)),
            };
        }
    }
    if let Some(body) = found.objects {
        let what = "the extended course's object slots do not fill their section";
        let (n, rest) = entries(body, 8, what)?;
        if n > MOST_OBJECT_ENTRIES {
            return Err(Invalid("an extended course with too many object slots"));
        }
        extras.object_slots = rest
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                let slot = dword(c, 0).unwrap_or(u32::MAX);
                (
                    u8::try_from(slot).unwrap_or(u8::MAX),
                    dword(c, 4).unwrap_or(0),
                )
            })
            .collect();
    }
    if let Some(body) = found.skins {
        let what = "the extended course's skins do not fill their section";
        let (n, rest) = entries(body, 8, what)?;
        if n > MOST_OBJECT_ENTRIES {
            return Err(Invalid("an extended course with too many skins"));
        }
        extras.skins = rest
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                let kind = dword(c, 0).unwrap_or(u32::MAX);
                (
                    u16::try_from(kind).unwrap_or(u16::MAX),
                    dword(c, 4).unwrap_or(0),
                )
            })
            .collect();
    }
    if let Some(body) = found.face_pictures {
        let what = "the extended course's face pictures do not fill their section";
        let (n, rest) = entries(body, FACE_PICTURE_BYTES, what)?;
        if n > MOST_FACES as usize {
            return Err(Invalid("an extended course with too many face pictures"));
        }
        extras.face_pictures = rest
            .as_chunks::<FACE_PICTURE_BYTES>()
            .0
            .iter()
            .map(|c| FacePicture {
                face: dword(c, 0).unwrap_or(u32::MAX),
                corners: std::array::from_fn(|k| {
                    [
                        dword(c, 4 + 8 * k).unwrap_or(0),
                        dword(c, 8 + 8 * k).unwrap_or(0),
                    ]
                }),
            })
            .collect();
    }
    if let Some(body) = found.ids {
        let what = "the extended course's asset ids do not fill their section";
        let n = dword(body, 0).ok_or(Invalid(what))? as usize;
        if n > MOST_ASSET_IDS {
            return Err(Invalid("an extended course with too many asset ids"));
        }
        let mut at = 4;
        for _ in 0..n {
            let len = usize::from(*body.get(at).ok_or(Invalid(what))?);
            let id = body.get(at + 1..at + 1 + len).ok_or(Invalid(what))?;
            extras
                .asset_ids
                .push(String::from_utf8(id.to_vec()).map_err(|_| Invalid(what))?);
            at += 1 + len;
        }
        if at != body.len() {
            return Err(Invalid(what));
        }
    }
    if let Some(why) = extras.problem() {
        return Err(Invalid(why));
    }
    check_face_pictures(course, &extras.face_pictures)?;
    Ok(Parts {
        course,
        extras,
        extended: true,
    })
}

/// Refused: a face with picture corners that the course has no drawn face of that number for.
fn check_face_pictures(course: &[u8], pictures: &[FacePicture]) -> Result<(), Invalid> {
    let Some(last) = pictures.last() else {
        return Ok(());
    };
    let wrong = Invalid("a face with picture corners that is not a drawn face of the course");
    let records = dword(course, 4).ok_or(wrong)? as usize;
    let faces = dword(course, 8).ok_or(wrong)?;
    let faces_at = records
        .checked_mul(RECORD)
        .and_then(|n| n.checked_add(HEADER))
        .ok_or(wrong)?;
    let _ = last;
    for picture in pictures {
        let face = picture_face(picture.face);
        if face >= faces {
            return Err(wrong);
        }
        let at = faces_at + face as usize * FACE_BYTES;
        let kind = *course.get(at).ok_or(wrong)?;
        if !is_drawn_kind(kind) {
            return Err(wrong);
        }
    }
    Ok(())
}

fn section(file: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    file.extend_from_slice(tag);
    file.extend_from_slice(&(body.len() as u32).to_le_bytes());
    file.extend_from_slice(body);
}

/// The container of `course` (whose drawn faces carry their high texture bits) and `extras`.
/// Refused: more textures or pictures than a stage has room for.
pub fn join(course: &[u8], extras: &Extras) -> Result<Vec<u8>, Invalid> {
    if let Some(why) = extras.problem() {
        return Err(Invalid(why));
    }
    let raw_model = extras
        .object_slots
        .iter()
        .any(|&(_, kind)| kind & ASSET_FLAG == 0 && Assets::is_model_kind(kind));
    let raw_picture = extras
        .skins
        .iter()
        .map(|&(_, picture)| picture)
        .chain(extras.pictures.iter().copied())
        .any(|n| n & ASSET_FLAG == 0 && Assets::is_picture_number(n));
    if raw_model || raw_picture {
        return Err(Invalid(
            "a number of an added model or picture written to a course: it is named by its id",
        ));
    }
    let mut body: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    if !extras.textures.is_empty() {
        let mut kinds = (extras.textures.len() as u32).to_le_bytes().to_vec();
        for texture in &extras.textures {
            kinds.extend_from_slice(&texture.kind.to_le_bytes());
        }
        body.push((KINDS, kinds));
    }
    if !extras.pictures.is_empty() {
        let mut pictures = (extras.pictures.len() as u32).to_le_bytes().to_vec();
        for picture in &extras.pictures {
            pictures.extend_from_slice(&picture.to_le_bytes());
        }
        body.push((PICTURES, pictures));
    }
    let with_record: Vec<(usize, &[u8; RECORD_BYTES])> = extras
        .textures
        .iter()
        .enumerate()
        .filter_map(|(n, t)| Some((n, t.record.as_deref()?)))
        .collect();
    if !with_record.is_empty() {
        let mut records = (with_record.len() as u32).to_le_bytes().to_vec();
        for (n, record) in with_record {
            records.extend_from_slice(&(n as u32).to_le_bytes());
            records.extend_from_slice(record);
        }
        body.push((RECORDS, records));
    }
    if extras
        .textures
        .iter()
        .any(|t| t.traits != Traits::default())
    {
        let mut traits = (extras.textures.len() as u32).to_le_bytes().to_vec();
        for texture in &extras.textures {
            let t = &texture.traits;
            traits.extend_from_slice(&t.tint.to_le_bytes());
            traits.extend_from_slice(&t.speed.to_le_bytes());
            for frame in t.frames {
                traits.extend_from_slice(&frame.to_le_bytes());
            }
        }
        body.push((TRAITS, traits));
    }
    if !extras.object_slots.is_empty() {
        let mut slots = (extras.object_slots.len() as u32).to_le_bytes().to_vec();
        for &(slot, kind) in &extras.object_slots {
            slots.extend_from_slice(&u32::from(slot).to_le_bytes());
            slots.extend_from_slice(&kind.to_le_bytes());
        }
        body.push((OBJECTS, slots));
    }
    if !extras.skins.is_empty() {
        let mut skins = (extras.skins.len() as u32).to_le_bytes().to_vec();
        for &(kind, picture) in &extras.skins {
            skins.extend_from_slice(&u32::from(kind).to_le_bytes());
            skins.extend_from_slice(&picture.to_le_bytes());
        }
        body.push((SKINS, skins));
    }
    if !extras.face_pictures.is_empty() {
        check_face_pictures(course, &extras.face_pictures)?;
        let mut pictures = (extras.face_pictures.len() as u32).to_le_bytes().to_vec();
        for picture in &extras.face_pictures {
            pictures.extend_from_slice(&picture.face.to_le_bytes());
            for [u, v] in picture.corners {
                pictures.extend_from_slice(&u.to_le_bytes());
                pictures.extend_from_slice(&v.to_le_bytes());
            }
        }
        body.push((FACE_PICTURES, pictures));
    }
    if !extras.asset_ids.is_empty() {
        let mut ids = (extras.asset_ids.len() as u32).to_le_bytes().to_vec();
        for id in &extras.asset_ids {
            ids.push(id.len() as u8);
            ids.extend_from_slice(id.as_bytes());
        }
        body.push((ASSET_IDS, ids));
    }
    let mut file = Vec::with_capacity(
        HEAD + 8 + course.len() + body.iter().map(|(_, b)| 8 + b.len()).sum::<usize>(),
    );
    file.extend_from_slice(&MAGIC);
    file.extend_from_slice(&(1 + body.len() as u32).to_le_bytes());
    section(&mut file, &COURSE, course);
    for (tag, bytes) in &body {
        section(&mut file, tag, bytes);
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(kinds: &[u32]) -> Extras {
        Extras {
            textures: kinds
                .iter()
                .map(|&kind| ExtraTexture {
                    kind,
                    ..ExtraTexture::default()
                })
                .collect(),
            ..Extras::default()
        }
    }

    fn full() -> Extras {
        let mut extras = kinds(&[0x2F82, 0x3900, 0x1005]);
        extras.pictures = vec![0x2F8, 0x390];
        extras.textures[1].record = Some(Box::new([7; RECORD_BYTES]));
        extras.textures[2].record = Some(Box::new([9; RECORD_BYTES]));
        extras.textures[0].traits = Traits {
            tint: 0x80_80_80,
            speed: 3,
            frames: [256, 257, 258, 256, 257, 258, 256, 0],
        };
        extras.textures[2].traits.tint = 0x11;
        extras
    }

    #[test]
    fn a_container_comes_apart_as_it_was_joined() {
        let course = [7u8, 8, 9, 10, 11];
        let file = join(&course, &full()).unwrap();
        assert!(is_extended(&file));
        let parts = split(&file).unwrap();
        assert_eq!(parts.course, course);
        assert_eq!(parts.extras, full());
        assert!(parts.extended);
        let only_kinds = join(&course, &kinds(&[0x2F82, 0x1000, 5])).unwrap();
        assert_eq!(only_kinds.len(), HEAD + 8 + 5 + 8 + 4 + 12);
        assert_eq!(
            split(&only_kinds).unwrap().extras.kinds(),
            [0x2F82, 0x1000, 5]
        );
        let plain_join = join(&course, &Extras::default()).unwrap();
        let without = split(&plain_join).unwrap();
        assert_eq!(
            (without.course, without.extras.textures.len()),
            (&course[..], 0)
        );
    }

    #[test]
    fn added_assets_travel_by_their_ids_and_never_by_number() {
        let assets = crate::mods::added::Assets::build(&[(
            &"zed".parse().unwrap(),
            &crate::mods::added::Added::parse(
                &"zed".parse().unwrap(),
                "[[model]]\nname = \"m\"\nfile = \"a.ro3\"\n[[picture]]\nname = \"p\"\nfile = \"b.pcx\"\n",
                &["a.ro3", "b.pcx"],
            )
            .unwrap(),
        )])
        .unwrap();
        let mut extras = Extras {
            object_slots: vec![(5, 800), (6, 42)],
            skins: vec![(0x10, 3000)],
            pictures: vec![3000, 77],
            ..Extras::default()
        };
        assert!(join(&[1], &extras).is_err(), "numbers are not written");
        extras.named(&assets).unwrap();
        assert_eq!(extras.asset_ids, ["zed/m", "zed/p"]);
        let file = join(&[1, 2, 3], &extras).unwrap();
        let mut back = split(&file).unwrap().extras;
        assert_eq!(back, extras);
        back.resolved(&assets).unwrap();
        assert_eq!(back.object_slots, [(5, 800), (6, 42)]);
        assert_eq!(back.skins, [(0x10, 3000)]);
        assert_eq!(back.pictures, [3000, 77]);
        let mut gone = split(&file).unwrap().extras;
        let e = gone
            .resolved(&crate::mods::added::Assets::default())
            .unwrap_err();
        assert!(e.contains("zed/m"), "{e}");
        let mut unknown = Extras {
            object_slots: vec![(5, 801)],
            ..Extras::default()
        };
        assert!(unknown.named(&assets).is_err());
    }

    #[test]
    fn object_slots_and_skins_travel_in_the_container() {
        let extras = Extras {
            object_slots: vec![(5, 42), (0x37, 700)],
            skins: vec![(0x10, 300), (0x80, 2999)],
            ..Extras::default()
        };
        assert!(!extras.is_empty());
        let file = join(&[1, 2, 3], &extras).unwrap();
        let parts = split(&file).unwrap();
        assert_eq!(parts.extras, extras);
        assert!(parts.extended);
        // The cut keeps them whatever textures it keeps.
        assert_eq!(extras.first(0).object_slots, extras.object_slots);
        for bad in [
            Extras {
                object_slots: vec![(1, 5)],
                ..Extras::default()
            },
            Extras {
                object_slots: vec![(8, 0)],
                ..Extras::default()
            },
            Extras {
                object_slots: vec![(8, 5), (8, 6)],
                ..Extras::default()
            },
            Extras {
                skins: vec![(0x34, 5)],
                ..Extras::default()
            },
            Extras {
                skins: vec![(0x10, 0)],
                ..Extras::default()
            },
            Extras {
                skins: vec![(0x10, 5), (0x10, 6)],
                ..Extras::default()
            },
        ] {
            assert!(bad.problem().is_some(), "{bad:?}");
            assert!(join(&[1], &bad).is_err());
        }
    }

    #[test]
    fn a_plain_file_is_all_course() {
        let plain = [0u8, 1, 2, 3, 4, 5];
        let parts = split(&plain).unwrap();
        assert_eq!((parts.course, parts.extended), (&plain[..], false));
        assert!(parts.extras.is_empty());
    }

    #[test]
    fn a_bad_container_is_refused() {
        let good = join(&[1, 2, 3], &full()).unwrap();
        for len in 4..good.len() {
            assert!(split(&good[..len]).is_err(), "cut at {len}");
        }
        let mut unknown = good.clone();
        unknown[HEAD..HEAD + 4].copy_from_slice(b"XXXX");
        assert!(split(&unknown).is_err());
        let mut twice = good.clone();
        twice[HEAD + 8 + 3..][..4].copy_from_slice(b"COUR");
        assert!(split(&twice).is_err());
        let mut after = good.clone();
        after.push(0);
        assert!(split(&after).is_err());
        let mut short = join(&[1], &kinds(&[9, 9])).unwrap();
        let at = short.len() - 12;
        short[at..at + 4].copy_from_slice(&3u32.to_le_bytes());
        assert!(split(&short).is_err());
        assert!(join(&[1], &kinds(&vec![1; MOST_EXTRA + 1])).is_err());
    }

    #[test]
    fn a_game_texture_kind_has_a_picture_of_the_game_and_no_asset_mark() {
        assert!(texture_kind_is_game(1));
        assert!(texture_kind_is_game(LAST_GAME_KIND));
        for bad in [0, LAST_GAME_KIND + 1, ASSET_FLAG | 1, 4_000_000_000] {
            assert!(!texture_kind_is_game(bad), "{bad}");
        }
    }

    #[test]
    fn what_does_not_belong_together_is_refused() {
        let mut extras = kinds(&[5, 6]);
        for bad in [vec![3, 3], vec![0], vec![LAST_PICTURE + 1]] {
            extras.pictures = bad;
            assert!(join(&[1], &extras).is_err());
        }
        extras.pictures = (1..=MOST_PICTURES as u32 + 1).collect();
        assert!(join(&[1], &extras).is_err());
        extras.pictures.clear();
        extras.textures[0].traits = Traits {
            tint: 0,
            speed: 1,
            frames: [256, 257, 258, 0, 0, 0, 0, 0],
        };
        assert!(join(&[1], &extras).is_err());
        extras.textures[0].traits.frames[2] = 257;
        assert!(join(&[1], &extras).is_ok());
    }

    #[test]
    fn the_records_and_animations_must_be_of_the_textures() {
        let file = join(&[1], &full()).unwrap();
        let mut bad = file.clone();
        let at = bad.len() - (4 + 3 * TRAITS_BYTES);
        bad[at..at + 4].copy_from_slice(&2u32.to_le_bytes());
        assert!(split(&bad).is_err());
        let mut bad = file;
        let records = bad
            .windows(4)
            .position(|w| w == RECORDS)
            .expect("the records' tag");
        bad[records + 12..records + 16].copy_from_slice(&9u32.to_le_bytes());
        assert!(split(&bad).is_err());
    }

    #[test]
    fn the_textures_a_stage_keeps_reach_to_the_frames_of_its_animations() {
        let mut extras = kinds(&[1, 2, 3, 4]);
        extras.textures[0].traits = Traits {
            tint: 0,
            speed: 2,
            frames: [258, 259, 258, 259, 258, 259, 258, 259],
        };
        assert_eq!(extras.reach(BYTE_TEXTURES), 0);
        assert_eq!(extras.reach(BYTE_TEXTURES + 1), 4);
        assert_eq!(extras.reach(BYTE_TEXTURES + 3), 4);
        let mut named = kinds(&[0x50, 0x60]);
        named.pictures = vec![5, 6, 7];
        // Picture 7 is named by no texture (an object needs it), so it stays with any prefix.
        assert_eq!(named.first(1).pictures, [5, 7]);
        assert_eq!(named.pictures_of_kinds(), [5, 6]);
    }

    #[test]
    fn a_kind_of_the_games_own_sheet_names_no_picture_a_stage_lists() {
        let mut extras = kinds(&[2, 0x50, 0x52, 0]);
        assert_eq!(extras.pictures_of_kinds(), [5]);
        extras.pictures = extras.pictures_of_kinds();
        assert_eq!(extras.problem(), None);
    }
}
