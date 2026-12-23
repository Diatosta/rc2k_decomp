//! The parts of a built course beyond its course file, banks, sections and timed lines
//! ([`Course::parts`](crate::builder::Course::parts)): what a course made of several stages
//! needs.
//!
//! A course that is one stage's file needs none of this: [`Parts::new`] is empty. A course joined
//! from several stages may need one texture table for all its faces, object slots and pictures
//! beyond its first stage's, the pictures the game mixes for the road where two looks meet (fade
//! sheets), the route's map, the stage each timed place belongs to, and, in the stage editor,
//! where each face came from and which entries of the document could not be applied.
//!
//! The game checks every part against the course before any of it is used, and refuses the course
//! (the race does not start, and the player reads why) for a number that names nothing (a texture,
//! a picture, a checkpoint, a face), a list longer than its limit, or a value out of its range.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::course_builder as tag;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

/// The most entries of a course's texture table ([`Parts::textures`]).
pub const MOST_TEXTURES: usize = 1024;
/// The entries of a course's texture table that faces of a stage's own course file can name
/// (their texture is one byte); the entries past them are named by the extended course file.
pub const BYTE_TEXTURES: usize = 256;
/// The frames of a texture's animation ([`TextureEntry::frames`]).
pub const FRAMES: usize = 8;
// The bytes of a texture entry: its kind, tint, speed and frames.
const TEXTURE_BYTES: usize = 4 + 4 + 2 + 2 * FRAMES;
/// The fastest animation a texture may have ([`TextureEntry::speed`]).
pub const MOST_TEXTURE_SPEED: u16 = 255;
/// The most object slots a course names ([`Parts::slots`]): a slot is 0 to `MOST_SLOTS - 1`.
pub const MOST_SLOTS: usize = 256;
/// The most extra pictures a course loads ([`Parts::pictures`]).
pub const MOST_PICTURES: usize = 0xC0;
/// The highest number of a picture the game can load.
pub const LAST_PICTURE: u32 = 0xF9F;
/// The picture numbers the game makes fade sheets in ([`Sheet::picture`]): one sheet each, so at
/// most 48 sheets.
pub const SHEET_PICTURES: Range<u32> = 2000..2048;
/// The most fade sheets ([`Parts::sheets`]): one for each of [`SHEET_PICTURES`].
pub const MOST_SHEETS: usize = (SHEET_PICTURES.end - SHEET_PICTURES.start) as usize;
/// The most rows of one fade sheet ([`Sheet::parts`]).
pub const MOST_PARTS: usize = 4096;
/// A fade sheet's width and height, in pixels.
pub const SHEET_SIDE: usize = 256;
/// The texture kinds of one picture: kind `k` is of picture `k / KINDS_PER_PICTURE`.
pub const KINDS_PER_PICTURE: u32 = 16;
/// The bytes of a texture's info record ([`InfoRecord`], [`TextureRecord`]).
pub const INFO_RECORD_BYTES: usize = 0x80;
/// The most texture info records ([`Parts::info_records`]).
pub const MOST_INFO_RECORDS: usize = MOST_TEXTURES;
/// The most tiles along a side of the route's map ([`Map`]).
pub const MOST_MAP_SIDE: u32 = 1023;
/// The pixels of one tile of the route's map: 16 by 16.
pub const TILE_PIXELS: usize = 16 * 16;
/// The bytes of one pixel of the route's map: red, green and blue.
pub const PIXEL_BYTES: usize = 3;
/// The most checkpoints with a place on the route's map ([`Map::places`]).
pub const MOST_MAP_PLACES: usize = 1 << 16;
/// The most timed places ([`Parts::timed`]).
pub const MOST_TIMED: usize = 256;

/// The info record of an entry of the course's texture table past the first [`BYTE_TEXTURES`]: its
/// kind's own record, changed to lay its picture another way ([`Parts::texture_records`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TextureRecord {
    /// The entry's place in [`Parts::textures`], [`BYTE_TEXTURES`] or more; once in the list.
    pub entry: u32,
    /// The record, as the game's texture info keeps one.
    pub record: [u8; INFO_RECORD_BYTES],
}

impl TextureRecord {
    /// The record `record` of the table's entry `entry`.
    pub fn new(entry: u32, record: [u8; INFO_RECORD_BYTES]) -> TextureRecord {
        TextureRecord { entry, record }
    }
}

/// The most faces of a course that carry picture corners of their own ([`Parts::face_pictures`]).
pub const MOST_FACE_PICTURES: usize = 1 << 20;

/// The bit of a [`FacePicture`]'s face number that makes it the corners of the face's picture over
/// its own (its second picture), which is otherwise laid by the face's own picture corners when it
/// has them, else by its texture.
pub const OVER_PICTURE: u32 = 1 << 31;

/// A face that carries picture corners of its own ([`Parts::face_pictures`]): where each of its
/// corners lies on its picture, instead of where its texture's record lays them (a piece of a face
/// the editor's knife cut shows its part of the face's picture).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct FacePicture {
    /// The face's number in the course file; with [`OVER_PICTURE`] the corners are those of its
    /// picture over its own.
    pub face: u32,
    /// (u, v) of each of its four corners, in the face's order, in 2^-24 of a page (a page is the
    /// picture's whole 256 pixels; a coordinate past a page repeats it).
    pub corners: [[u32; 2]; 4],
}

impl FacePicture {
    /// Face `face`'s picture corners `corners`.
    pub fn new(face: u32, corners: [[u32; 2]; 4]) -> FacePicture {
        FacePicture { face, corners }
    }
}

/// An entry of the course's texture table ([`Parts::textures`]): which texture, its tint, and how
/// it animates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TextureEntry {
    /// The texture's kind: its number in the game's table of textures (0 for the empty entry).
    pub kind: u32,
    /// The texture's tint, as a stage's texture table keeps it.
    pub tint: u32,
    /// How fast it animates, 0 (still) to [`MOST_TEXTURE_SPEED`].
    pub speed: u16,
    /// The entries of the table it shows in turn when it animates; each less than the table's
    /// length. Not read when `speed` is 0.
    pub frames: [u16; FRAMES],
}

impl TextureEntry {
    /// The entry of `kind`, tinted `tint`, animating at `speed` through `frames`.
    pub fn new(kind: u32, tint: u32, speed: u16, frames: [u16; FRAMES]) -> TextureEntry {
        TextureEntry {
            kind,
            tint,
            speed,
            frames,
        }
    }
}

/// A texture of a picture as a fade sheet's row takes it: the picture, and the part of it the
/// texture is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SheetTexture {
    /// The picture's number, 1 to [`LAST_PICTURE`].
    pub picture: u32,
    /// Where the texture starts in the picture, across, in 65 536ths of the picture's width.
    /// `u0`, `v0`, `du` and `dv` are each within 65 535 either way.
    pub u0: i32,
    /// Where it starts down, in 65 536ths of the picture's height.
    pub v0: i32,
    /// How wide it is, in 65 536ths of the picture's width (negative: mirrored); not 0. Its
    /// width on the sheet is this in pixels (256 to a whole picture), rounded up to an even
    /// number, at least 2.
    pub du: i32,
    /// How high it is, as `du`; not 0.
    pub dv: i32,
    /// Whether across and down are swapped (the texture lies on its side).
    pub swap: bool,
}

impl SheetTexture {
    /// The part of `picture` from (`u0`, `v0`), `du` across and `dv` down, on its side when `swap`.
    pub fn new(picture: u32, u0: i32, v0: i32, du: i32, dv: i32, swap: bool) -> SheetTexture {
        SheetTexture {
            picture,
            u0,
            v0,
            du,
            dv,
            swap,
        }
    }
}

/// One row of a fade sheet: a texture mixed with a second, put at a place of the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SheetPart {
    /// The texture faded from.
    pub first: SheetTexture,
    /// The texture faded to.
    pub second: SheetTexture,
    /// Which corner of `second` lies at each corner of `first`: 0, 1, 2 and 3, each once.
    pub turn: [u8; 4],
    /// Where the row's top left corner is on the sheet, in pixels; the row lies inside the
    /// sheet's [`SHEET_SIDE`] by [`SHEET_SIDE`].
    pub at: [u32; 2],
}

impl SheetPart {
    /// The row that mixes `first` with `second` turned by `turn`, at `at` on the sheet.
    pub fn new(
        first: SheetTexture,
        second: SheetTexture,
        turn: [u8; 4],
        at: [u32; 2],
    ) -> SheetPart {
        SheetPart {
            first,
            second,
            turn,
            at,
        }
    }
}

/// A fade sheet: a picture the game makes when the race loads, by mixing the textures of its
/// rows, for the road where two looks of the course meet ([`Parts::sheets`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Sheet {
    /// The picture the sheet is: one of [`SHEET_PICTURES`], once among the sheets, and listed
    /// among [`Parts::pictures`].
    pub picture: u32,
    /// The second texture's share of each mix, 0 to 256 (256ths).
    pub weight: u32,
    /// The rows, 1 to [`MOST_PARTS`].
    pub parts: Vec<SheetPart>,
}

impl Sheet {
    /// The sheet `picture` of these rows, mixed at `weight`.
    pub fn new(picture: u32, weight: u32, parts: Vec<SheetPart>) -> Sheet {
        Sheet {
            picture,
            weight,
            parts,
        }
    }
}

/// A picture the course loads beyond its first stage's ([`Parts::pictures`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ExtraPicture {
    /// The picture's number, 1 to [`LAST_PICTURE`], once in the list.
    pub picture: u32,
    /// What it is for: 0 an object's picture, 1 a face's, 2 a sky's.
    pub list: u8,
}

impl ExtraPicture {
    /// The picture `picture` for the list `list`.
    pub fn new(picture: u32, list: u8) -> ExtraPicture {
        ExtraPicture { picture, list }
    }
}

/// The info record of a texture kind of a fade sheet's picture, which the game's texture info has
/// none of ([`Parts::info_records`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct InfoRecord {
    /// The texture kind: one of a picture of [`SHEET_PICTURES`] (kind / [`KINDS_PER_PICTURE`]),
    /// once in the list.
    pub texture: u32,
    /// The record, as the game's texture info keeps one.
    pub record: [u8; INFO_RECORD_BYTES],
}

impl InfoRecord {
    /// The record `record` of the texture kind `texture`.
    pub fn new(texture: u32, record: [u8; INFO_RECORD_BYTES]) -> InfoRecord {
        InfoRecord { texture, record }
    }
}

/// A checkpoint's place on the route's map ([`Map::places`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct MapPlace {
    /// The checkpoint, counted along the road from 0.
    pub checkpoint: u32,
    /// Its place on the map, in the map's pixels across.
    pub x: u16,
    /// Its place down.
    pub y: u16,
}

impl MapPlace {
    /// The checkpoint `checkpoint` at the map's pixel (`x`, `y`).
    pub fn new(checkpoint: u32, x: u16, y: u16) -> MapPlace {
        MapPlace { checkpoint, x, y }
    }
}

/// The route's map, as the race's map shows it ([`Parts::map`]): a table of tiles of 16 by 16
/// pixels, of which only the tiles the route crosses are kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Map {
    /// The table's width, in tiles, 1 to [`MOST_MAP_SIDE`].
    pub width: u32,
    /// Its height, in tiles, 1 to [`MOST_MAP_SIDE`].
    pub height: u32,
    /// One word for each tile, row by row: 0 for a tile that is not kept, else `n + 1` for the
    /// `n`-th kept tile of `pixels`.
    pub words: Vec<u32>,
    /// The kept tiles' pixels, one tile after the other: [`TILE_PIXELS`] pixels of
    /// [`PIXEL_BYTES`] each.
    pub pixels: Vec<u8>,
    /// The checkpoints' places on the map, in the road's order, at most [`MOST_MAP_PLACES`].
    pub places: Vec<MapPlace>,
}

impl Map {
    /// A map `width` by `height` tiles, with these words, pixels and places.
    pub fn new(
        width: u32,
        height: u32,
        words: Vec<u32>,
        pixels: Vec<u8>,
        places: Vec<MapPlace>,
    ) -> Map {
        Map {
            width,
            height,
            words,
            pixels,
            places,
        }
    }
}

/// [`TimedPlace::role`] of a place the course marks but does not time (the first checkpoint).
pub const TIMED_MARK: u8 = 0;
/// [`TimedPlace::role`] of a stage's start line.
pub const TIMED_START: u8 = 1;
/// [`TimedPlace::role`] of a split.
pub const TIMED_SPLIT: u8 = 2;
/// [`TimedPlace::role`] of a stage's finish line.
pub const TIMED_FINISH: u8 = 3;

/// A timed place of the course with the stage it belongs to ([`Parts::timed`]): what tells the
/// places of a course of several stages apart, for the HUD's and the debug window's course
/// ([`CourseIn`](crate::course::CourseIn)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TimedPlace {
    /// The stage the place belongs to: the builder's own number for it.
    pub stage: u32,
    /// What the place is: [`TIMED_MARK`], [`TIMED_START`], [`TIMED_SPLIT`] or [`TIMED_FINISH`].
    pub role: u8,
    /// The checkpoint the place is at, counted along the road from 0.
    pub checkpoint: u32,
}

impl TimedPlace {
    /// The place of `role` of the stage `stage` at `checkpoint`.
    pub fn new(stage: u32, role: u8, checkpoint: u32) -> TimedPlace {
        TimedPlace {
            stage,
            role,
            checkpoint,
        }
    }
}

/// The most sources a course's faces come from ([`Origins::sources`]).
pub const MOST_ORIGIN_SOURCES: usize = crate::limits::MAX_EDITOR_SOURCES;
/// The most bytes of a source's name.
pub const MOST_ORIGIN_LABEL_BYTES: usize = 64;

/// Where each face of the course came from ([`Parts::origins`]): a list of sources (a stage, a
/// road, anything the builder names) and, for each face, its source and its number there.
///
/// The stage editor shows it in a picked face's facts, answers it in
/// [`FaceRecord::origin_source`](crate::editor::query::FaceRecord::origin_source), and finds a face
/// again by it after the course is built again
/// ([`EditorQuery::FacesOfOrigin`](crate::editor::query::EditorQuery::FacesOfOrigin)). A race
/// does not read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Origins {
    /// The sources' names, at most [`MOST_ORIGIN_SOURCES`], each at most
    /// [`MOST_ORIGIN_LABEL_BYTES`] bytes (`stage 41`).
    pub sources: Vec<String>,
    /// For each face of the course, in the course's order (one for each face): its source, as a
    /// place in `sources`, and its number in that source.
    pub faces: Vec<(u16, u32)>,
}

impl Origins {
    /// The origins of the course's faces: the sources' names and, for each face, its source and
    /// its number there.
    pub fn new(sources: Vec<String>, faces: Vec<(u16, u32)>) -> Origins {
        Origins { sources, faces }
    }
}

/// The most bytes of the reason a course has no map of its own ([`Parts::no_map`]).
pub const MOST_NO_MAP_REASON_BYTES: usize = 240;

/// The most entries a build lists as left out ([`Parts::skipped`]).
pub const MOST_SKIPPED: usize = 64;
/// The most bytes of the reason an entry was left out.
pub const MOST_SKIPPED_REASON_BYTES: usize = 240;

/// An entry of the mode's document the build could not apply and left out ([`Parts::skipped`]).
/// The stage editor shows the reason beside the entry, and a race's log names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Skipped {
    /// The entry, by the number the build was given it by
    /// ([`EntryIn::id`](crate::editor::build_in::EntryIn::id)).
    pub entry: u32,
    /// Why, in one line of plain text of at most [`MOST_SKIPPED_REASON_BYTES`] bytes.
    pub reason: String,
}

impl Skipped {
    /// The entry `entry` was left out, for `reason`.
    pub fn new(entry: u32, reason: impl Into<String>) -> Skipped {
        Skipped {
            entry,
            reason: reason.into(),
        }
    }
}

/// The parts of a built course beyond its course file, banks, sections and lines. Each is left out
/// (`None`, or an empty list) when the course does not need it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Parts {
    /// The preferences the race loads with the course (its light, fog, sounds and picture lists),
    /// [`PREFERENCES_BYTES`](crate::builder::PREFERENCES_BYTES) bytes. `None`: the first bank's.
    pub prefs: Option<Vec<u8>>,
    /// The course's one texture table, which every face names its texture by, 1 to
    /// [`MOST_TEXTURES`] entries; entry 0 is the empty one ([`TextureEntry::default`]).
    /// `None`: the textures of the course file's own stage.
    pub textures: Option<Vec<TextureEntry>>,
    /// The kinds of objects put in object slots beyond the course file's own: each a slot (0 to
    /// [`MOST_SLOTS`] - 1, once) and an object kind (1 to
    /// [`MOST_MODEL_KIND`](crate::editor::entry::MOST_MODEL_KIND)).
    pub slots: Vec<(u32, u32)>,
    /// The pictures the course loads beyond its first stage's, at most [`MOST_PICTURES`].
    pub pictures: Vec<ExtraPicture>,
    /// The fade sheets the game makes when the race loads, at most [`MOST_SHEETS`].
    pub sheets: Vec<Sheet>,
    /// The info records of the sheets' texture kinds, at most [`MOST_INFO_RECORDS`].
    pub info_records: Vec<InfoRecord>,
    /// The own info records of texture table entries past the first [`BYTE_TEXTURES`].
    pub texture_records: Vec<TextureRecord>,
    /// The faces that carry picture corners of their own, by face number rising, each once, at
    /// most [`MOST_FACE_PICTURES`].
    pub face_pictures: Vec<FacePicture>,
    /// The route's map. `None`: the first stage's.
    pub map: Option<Map>,
    /// Why the course has no map of its own when it should have one (its stages' maps could not be
    /// joined, say): one line of plain text of at most [`MOST_NO_MAP_REASON_BYTES`] bytes, only
    /// when `map` is `None`. The game tells the player, naming the mod and the course, and the
    /// race goes on with the first stage's map. `None` with no map: the first stage's map is the
    /// course's (a course on that stage's ground).
    pub no_map: Option<String>,
    /// The course's timed places with their stages, at most [`MOST_TIMED`]: when given, one for
    /// each place of the course's lines, at the same checkpoints and in the same order.
    pub timed: Vec<TimedPlace>,
    /// Where each face came from, for the stage editor.
    pub origins: Option<Origins>,
    /// The entries of the mode's document the build could not apply, at most [`MOST_SKIPPED`].
    pub skipped: Vec<Skipped>,
}

impl Parts {
    /// No part: set the fields the course needs.
    pub fn new() -> Parts {
        Parts::default()
    }
}

fn put(block: &mut BlockWriter, tag: u16, bytes: &[u8]) -> Result<(), BlockError> {
    block.record(tag, bytes).map(|_| ())
}

fn count(bytes: &mut Vec<u8>, n: usize) -> Result<(), BlockError> {
    bytes.extend_from_slice(
        &u32::try_from(n)
            .map_err(|_| BlockError::TooLong)?
            .to_le_bytes(),
    );
    Ok(())
}

fn word(bytes: &mut Vec<u8>, v: u32) {
    bytes.extend_from_slice(&v.to_le_bytes());
}

fn write_sheet_texture(bytes: &mut Vec<u8>, t: &SheetTexture) {
    word(bytes, t.picture);
    for v in [t.u0, t.v0, t.du, t.dv] {
        word(bytes, v as u32);
    }
    bytes.push(u8::from(t.swap));
}

impl Parts {
    /// Adds the records of the parts that are there to `block`. Refused: a list too long for its
    /// count.
    #[doc(hidden)]
    pub fn write(&self, block: &mut BlockWriter) -> Result<(), BlockError> {
        if let Some(prefs) = &self.prefs {
            put(block, tag::OUT_PREFS, prefs)?;
        }
        if let Some(textures) = &self.textures {
            let mut bytes = Vec::with_capacity(4 + textures.len() * TEXTURE_BYTES);
            count(&mut bytes, textures.len())?;
            for t in textures {
                word(&mut bytes, t.kind);
                word(&mut bytes, t.tint);
                bytes.extend_from_slice(&t.speed.to_le_bytes());
                for frame in t.frames {
                    bytes.extend_from_slice(&frame.to_le_bytes());
                }
            }
            put(block, tag::OUT_TEXTURES, &bytes)?;
        }
        if !self.slots.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.slots.len())?;
            for &(slot, kind) in &self.slots {
                word(&mut bytes, slot);
                word(&mut bytes, kind);
            }
            put(block, tag::OUT_SLOTS, &bytes)?;
        }
        if !self.pictures.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.pictures.len())?;
            for p in &self.pictures {
                word(&mut bytes, p.picture);
                bytes.push(p.list);
            }
            put(block, tag::OUT_PICTURES, &bytes)?;
        }
        for sheet in &self.sheets {
            let mut bytes = Vec::new();
            word(&mut bytes, sheet.picture);
            word(&mut bytes, sheet.weight);
            count(&mut bytes, sheet.parts.len())?;
            for part in &sheet.parts {
                write_sheet_texture(&mut bytes, &part.first);
                write_sheet_texture(&mut bytes, &part.second);
                bytes.extend_from_slice(&part.turn);
                word(&mut bytes, part.at[0]);
                word(&mut bytes, part.at[1]);
            }
            put(block, tag::OUT_SHEET, &bytes)?;
        }
        if !self.info_records.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.info_records.len())?;
            for r in &self.info_records {
                word(&mut bytes, r.texture);
                bytes.extend_from_slice(&r.record);
            }
            put(block, tag::OUT_INFO, &bytes)?;
        }
        if !self.texture_records.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.texture_records.len())?;
            for r in &self.texture_records {
                word(&mut bytes, r.entry);
                bytes.extend_from_slice(&r.record);
            }
            put(block, tag::OUT_TEXTURE_RECORDS, &bytes)?;
        }
        if !self.face_pictures.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.face_pictures.len())?;
            for p in &self.face_pictures {
                word(&mut bytes, p.face);
                for corner in p.corners {
                    word(&mut bytes, corner[0]);
                    word(&mut bytes, corner[1]);
                }
            }
            put(block, tag::OUT_FACE_PICTURES, &bytes)?;
        }
        if let Some(map) = &self.map {
            let mut bytes = Vec::new();
            word(&mut bytes, map.width);
            word(&mut bytes, map.height);
            count(&mut bytes, map.words.len())?;
            for &w in &map.words {
                word(&mut bytes, w);
            }
            count(&mut bytes, map.pixels.len())?;
            bytes.extend_from_slice(&map.pixels);
            count(&mut bytes, map.places.len())?;
            for p in &map.places {
                word(&mut bytes, p.checkpoint);
                bytes.extend_from_slice(&p.x.to_le_bytes());
                bytes.extend_from_slice(&p.y.to_le_bytes());
            }
            put(block, tag::OUT_MAP, &bytes)?;
        }
        if let Some(reason) = &self.no_map {
            if self.map.is_some() || !is_no_map_reason(reason) {
                return Err(BlockError::BadRecord(tag::OUT_NO_MAP));
            }
            put(block, tag::OUT_NO_MAP, reason.as_bytes())?;
        }
        if !self.timed.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.timed.len())?;
            for t in &self.timed {
                word(&mut bytes, t.stage);
                bytes.push(t.role);
                word(&mut bytes, t.checkpoint);
            }
            put(block, tag::OUT_TIMED, &bytes)?;
        }
        if let Some(origins) = &self.origins {
            let mut bytes = Vec::new();
            count(&mut bytes, origins.sources.len())?;
            for label in &origins.sources {
                let length = u16::try_from(label.len()).map_err(|_| BlockError::TooLong)?;
                bytes.extend_from_slice(&length.to_le_bytes());
                bytes.extend_from_slice(label.as_bytes());
            }
            count(&mut bytes, origins.faces.len())?;
            for &(source, number) in &origins.faces {
                bytes.extend_from_slice(&source.to_le_bytes());
                word(&mut bytes, number);
            }
            put(block, tag::OUT_ORIGINS, &bytes)?;
        }
        if !self.skipped.is_empty() {
            let mut bytes = Vec::new();
            count(&mut bytes, self.skipped.len())?;
            for s in &self.skipped {
                word(&mut bytes, s.entry);
                let length = u16::try_from(s.reason.len()).map_err(|_| BlockError::TooLong)?;
                bytes.extend_from_slice(&length.to_le_bytes());
                bytes.extend_from_slice(s.reason.as_bytes());
            }
            put(block, tag::OUT_SKIPPED, &bytes)?;
        }
        Ok(())
    }

    /// The parts a block carries. Refused: a record that is not what its tag holds (a count that
    /// does not match the bytes, a list past its limit, bytes left over), or a tag twice.
    #[doc(hidden)]
    pub fn read(block: &Block<'_>) -> Result<Parts, BlockError> {
        let mut parts = Parts::default();
        if let Some(data) = block.optional(tag::OUT_PREFS)? {
            parts.prefs = Some(data.to_vec());
        }
        if let Some(data) = block.optional(tag::OUT_TEXTURES)? {
            parts.textures =
                Some(read_textures(data).ok_or(BlockError::BadRecord(tag::OUT_TEXTURES))?);
        }
        if let Some(data) = block.optional(tag::OUT_SLOTS)? {
            parts.slots = read_slots(data).ok_or(BlockError::BadRecord(tag::OUT_SLOTS))?;
        }
        if let Some(data) = block.optional(tag::OUT_PICTURES)? {
            parts.pictures = read_pictures(data).ok_or(BlockError::BadRecord(tag::OUT_PICTURES))?;
        }
        for data in block.all(tag::OUT_SHEET) {
            if parts.sheets.len() >= MOST_SHEETS {
                return Err(BlockError::BadRecord(tag::OUT_SHEET));
            }
            parts
                .sheets
                .push(read_sheet(data).ok_or(BlockError::BadRecord(tag::OUT_SHEET))?);
        }
        if let Some(data) = block.optional(tag::OUT_INFO)? {
            parts.info_records = read_info(data).ok_or(BlockError::BadRecord(tag::OUT_INFO))?;
        }
        if let Some(data) = block.optional(tag::OUT_TEXTURE_RECORDS)? {
            parts.texture_records = read_texture_records(data)
                .ok_or(BlockError::BadRecord(tag::OUT_TEXTURE_RECORDS))?;
        }
        if let Some(data) = block.optional(tag::OUT_FACE_PICTURES)? {
            parts.face_pictures =
                read_face_pictures(data).ok_or(BlockError::BadRecord(tag::OUT_FACE_PICTURES))?;
        }
        if let Some(data) = block.optional(tag::OUT_MAP)? {
            parts.map = Some(read_map(data).ok_or(BlockError::BadRecord(tag::OUT_MAP))?);
        }
        if let Some(data) = block.optional(tag::OUT_NO_MAP)? {
            let reason = core::str::from_utf8(data)
                .ok()
                .filter(|r| parts.map.is_none() && is_no_map_reason(r))
                .ok_or(BlockError::BadRecord(tag::OUT_NO_MAP))?;
            parts.no_map = Some(String::from(reason));
        }
        if let Some(data) = block.optional(tag::OUT_TIMED)? {
            parts.timed = read_timed(data).ok_or(BlockError::BadRecord(tag::OUT_TIMED))?;
        }
        if let Some(data) = block.optional(tag::OUT_ORIGINS)? {
            parts.origins =
                Some(read_origins(data).ok_or(BlockError::BadRecord(tag::OUT_ORIGINS))?);
        }
        if let Some(data) = block.optional(tag::OUT_SKIPPED)? {
            parts.skipped = read_skipped(data).ok_or(BlockError::BadRecord(tag::OUT_SKIPPED))?;
        }
        Ok(parts)
    }
}

/// Whether `reason` is a reason a course has no map: one line, not empty, at most
/// [`MOST_NO_MAP_REASON_BYTES`] bytes.
fn is_no_map_reason(reason: &str) -> bool {
    !reason.is_empty()
        && reason.len() <= MOST_NO_MAP_REASON_BYTES
        && !reason.chars().any(char::is_control)
}

fn read_skipped(data: &[u8]) -> Option<Vec<Skipped>> {
    let mut f = Fields::new(data);
    let n = usize::try_from(f.u32()?).ok()?;
    if n > MOST_SKIPPED {
        return None;
    }
    let mut out: Vec<Skipped> = Vec::with_capacity(n);
    for _ in 0..n {
        let entry = f.u32()?;
        let reason = f.text()?;
        if reason.len() > MOST_SKIPPED_REASON_BYTES
            || reason.chars().any(char::is_control)
            || out.iter().any(|s| s.entry == entry)
        {
            return None;
        }
        out.push(Skipped {
            entry,
            reason: String::from(reason),
        });
    }
    f.is_done().then_some(out)
}

/// The bytes of one face's origin: its source and its number there.
const ORIGIN_BYTES: usize = 6;

fn read_origins(data: &[u8]) -> Option<Origins> {
    let mut f = Fields::new(data);
    let labels = usize::try_from(f.u32()?).ok()?;
    if labels == 0 || labels > MOST_ORIGIN_SOURCES {
        return None;
    }
    let mut sources = Vec::with_capacity(labels);
    for _ in 0..labels {
        let label = f.text()?;
        if label.len() > MOST_ORIGIN_LABEL_BYTES || label.chars().any(char::is_control) {
            return None;
        }
        sources.push(String::from(label));
    }
    let n = usize::try_from(f.u32()?).ok()?;
    if n.checked_mul(ORIGIN_BYTES)? != f.left() {
        return None;
    }
    let faces = (0..n)
        .map(|_| {
            let (source, number) = (f.u16()?, f.u32()?);
            (usize::from(source) < labels).then_some((source, number))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Origins { sources, faces })
}

/// A table's count and the fields after it, when the rest is exactly `count` entries of `entry`
/// bytes and the count is within `most`.
fn table<'a>(data: &'a [u8], entry: usize, most: usize) -> Option<(Fields<'a>, usize)> {
    let mut fields = Fields::new(data);
    let n = usize::try_from(fields.u32()?).ok()?;
    (n <= most && n.checked_mul(entry)? == fields.left()).then_some((fields, n))
}

fn read_textures(data: &[u8]) -> Option<Vec<TextureEntry>> {
    let (mut f, n) = table(data, TEXTURE_BYTES, MOST_TEXTURES)?;
    (0..n)
        .map(|_| {
            let (kind, tint, speed) = (f.u32()?, f.u32()?, f.u16()?);
            let mut frames = [0; FRAMES];
            for frame in &mut frames {
                *frame = f.u16()?;
            }
            Some(TextureEntry {
                kind,
                tint,
                speed,
                frames,
            })
        })
        .collect()
}

fn read_slots(data: &[u8]) -> Option<Vec<(u32, u32)>> {
    let (mut f, n) = table(data, 8, MOST_SLOTS)?;
    (0..n).map(|_| Some((f.u32()?, f.u32()?))).collect()
}

fn read_pictures(data: &[u8]) -> Option<Vec<ExtraPicture>> {
    let (mut f, n) = table(data, 5, MOST_PICTURES)?;
    (0..n)
        .map(|_| {
            Some(ExtraPicture {
                picture: f.u32()?,
                list: f.u8()?,
            })
        })
        .collect()
}

fn read_sheet_texture(f: &mut Fields<'_>) -> Option<SheetTexture> {
    Some(SheetTexture {
        picture: f.u32()?,
        u0: f.i32()?,
        v0: f.i32()?,
        du: f.i32()?,
        dv: f.i32()?,
        swap: f.bool()?,
    })
}

/// Bytes of a sheet's row: two textures, the turn and the place.
const PART_BYTES: usize = 2 * 21 + 4 + 8;

fn read_sheet(data: &[u8]) -> Option<Sheet> {
    let mut f = Fields::new(data);
    let (picture, weight) = (f.u32()?, f.u32()?);
    let n = usize::try_from(f.u32()?).ok()?;
    if n > MOST_PARTS || n.checked_mul(PART_BYTES)? != f.left() {
        return None;
    }
    let parts = (0..n)
        .map(|_| {
            Some(SheetPart {
                first: read_sheet_texture(&mut f)?,
                second: read_sheet_texture(&mut f)?,
                turn: f.bytes(4)?.try_into().ok()?,
                at: [f.u32()?, f.u32()?],
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Sheet {
        picture,
        weight,
        parts,
    })
}

fn read_info(data: &[u8]) -> Option<Vec<InfoRecord>> {
    let (mut f, n) = table(data, 4 + INFO_RECORD_BYTES, MOST_INFO_RECORDS)?;
    (0..n)
        .map(|_| {
            Some(InfoRecord {
                texture: f.u32()?,
                record: f.bytes(INFO_RECORD_BYTES)?.try_into().ok()?,
            })
        })
        .collect()
}

fn read_texture_records(data: &[u8]) -> Option<Vec<TextureRecord>> {
    let (mut f, n) = table(data, 4 + INFO_RECORD_BYTES, MOST_TEXTURES)?;
    (0..n)
        .map(|_| {
            Some(TextureRecord {
                entry: f.u32()?,
                record: f.bytes(INFO_RECORD_BYTES)?.try_into().ok()?,
            })
        })
        .collect()
}

fn read_face_pictures(data: &[u8]) -> Option<Vec<FacePicture>> {
    let (mut f, n) = table(data, 4 + 32, MOST_FACE_PICTURES)?;
    let pictures = (0..n)
        .map(|_| {
            let face = f.u32()?;
            let mut corners = [[0u32; 2]; 4];
            for corner in &mut corners {
                *corner = [f.u32()?, f.u32()?];
            }
            Some(FacePicture { face, corners })
        })
        .collect::<Option<Vec<_>>>()?;
    // Rising, each face once.
    pictures
        .windows(2)
        .all(|w| w[0].face < w[1].face)
        .then_some(pictures)
}

fn read_map(data: &[u8]) -> Option<Map> {
    let mut f = Fields::new(data);
    let (width, height) = (f.u32()?, f.u32()?);
    if width == 0 || height == 0 || width > MOST_MAP_SIDE || height > MOST_MAP_SIDE {
        return None;
    }
    let tiles = usize::try_from(f.u32()?).ok()?;
    if tiles != width as usize * height as usize || tiles.checked_mul(4)? > f.left() {
        return None;
    }
    let words = (0..tiles).map(|_| f.u32()).collect::<Option<Vec<_>>>()?;
    let pixels = usize::try_from(f.u32()?).ok()?;
    if pixels % (TILE_PIXELS * PIXEL_BYTES) != 0 {
        return None;
    }
    let pixels = f.bytes(pixels)?.to_vec();
    let n = usize::try_from(f.u32()?).ok()?;
    if n > MOST_MAP_PLACES || n.checked_mul(8)? != f.left() {
        return None;
    }
    let places = (0..n)
        .map(|_| {
            Some(MapPlace {
                checkpoint: f.u32()?,
                x: f.u16()?,
                y: f.u16()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Map {
        width,
        height,
        words,
        pixels,
        places,
    })
}

fn read_timed(data: &[u8]) -> Option<Vec<TimedPlace>> {
    let (mut f, n) = table(data, 9, MOST_TIMED)?;
    (0..n)
        .map(|_| {
            Some(TimedPlace {
                stage: f.u32()?,
                role: f.u8()?,
                checkpoint: f.u32()?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Parts {
        let texture = SheetTexture {
            picture: 7,
            u0: -3,
            v0: 4,
            du: 5,
            dv: -6,
            swap: true,
        };
        Parts {
            prefs: Some(alloc::vec![9; 12]),
            textures: Some(alloc::vec![
                TextureEntry::default(),
                TextureEntry {
                    kind: 0x4A1,
                    tint: 0x80FF_0000,
                    speed: 3,
                    frames: [1, 2, 3, 4, 5, 6, 7, 8],
                },
            ]),
            slots: alloc::vec![(40, 0x123), (41, 0x124)],
            pictures: alloc::vec![
                ExtraPicture {
                    picture: 0x140,
                    list: 1
                },
                ExtraPicture {
                    picture: 0x141,
                    list: 2
                },
            ],
            sheets: alloc::vec![Sheet {
                picture: 0x142,
                weight: 128,
                parts: alloc::vec![SheetPart {
                    first: texture,
                    second: SheetTexture::default(),
                    turn: [0, 1, 2, 3],
                    at: [16, 32],
                }],
            }],
            texture_records: alloc::vec![TextureRecord {
                entry: 257,
                record: [3; INFO_RECORD_BYTES],
            }],
            face_pictures: alloc::vec![
                FacePicture::new(4, [[0, 0], [1 << 24, 0], [0, 1 << 23], [1 << 24, 1 << 23]]),
                FacePicture::new(9, [[7; 2]; 4]),
            ],
            info_records: alloc::vec![InfoRecord {
                texture: 300,
                record: [5; INFO_RECORD_BYTES],
            }],
            map: Some(Map {
                width: 2,
                height: 1,
                words: alloc::vec![0, 1],
                pixels: alloc::vec![7; TILE_PIXELS * PIXEL_BYTES],
                places: alloc::vec![MapPlace {
                    checkpoint: 4,
                    x: 100,
                    y: 200
                }],
            }),
            origins: Some(Origins {
                sources: alloc::vec![String::from("stage 41"), String::from("road"),],
                faces: alloc::vec![(0, 7), (1, 0), (0, 9)],
            }),
            skipped: alloc::vec![
                Skipped {
                    entry: 3,
                    reason: String::from("no face at the place"),
                },
                Skipped {
                    entry: 9,
                    reason: String::from("face has no corner 5"),
                },
            ],
            no_map: None,
            timed: alloc::vec![
                TimedPlace {
                    stage: 41,
                    role: TIMED_MARK,
                    checkpoint: 0
                },
                TimedPlace {
                    stage: 41,
                    role: TIMED_FINISH,
                    checkpoint: 9
                },
            ],
        }
    }

    fn written(parts: &Parts) -> Vec<u8> {
        let mut block = BlockWriter::new();
        parts.write(&mut block).unwrap();
        block.finish()
    }

    #[test]
    fn the_parts_round_trip() {
        let parts = sample();
        let bytes = written(&parts);
        assert_eq!(Parts::read(&Block::parse(&bytes).unwrap()), Ok(parts));
        let none = written(&Parts::default());
        assert_eq!(
            Parts::read(&Block::parse(&none).unwrap()),
            Ok(Parts::default())
        );
    }

    /// A record of `tag` cut short or lengthened by a byte is refused, whichever record it is.
    #[test]
    fn a_record_that_does_not_fit_its_counts_is_refused() {
        let parts = sample();
        let bytes = written(&parts);
        let block = Block::parse(&bytes).unwrap();
        for record in block.records() {
            for data in [
                &record.data[..record.data.len() - 1],
                &[record.data, &[0]].concat()[..],
            ] {
                // The prefs are a plain byte string whose size the game checks.
                if record.tag == tag::OUT_PREFS {
                    continue;
                }
                let mut again = BlockWriter::new();
                again.record(record.tag, data).unwrap();
                let bad = again.finish();
                assert_eq!(
                    Parts::read(&Block::parse(&bad).unwrap()),
                    Err(BlockError::BadRecord(record.tag)),
                    "tag {:#06x}",
                    record.tag
                );
            }
        }
    }

    #[test]
    fn huge_counts_and_odd_maps_are_refused_without_room_made() {
        let mut huge = BlockWriter::new();
        huge.record(tag::OUT_TEXTURES, &u32::MAX.to_le_bytes())
            .unwrap();
        let huge = huge.finish();
        assert_eq!(
            Parts::read(&Block::parse(&huge).unwrap()),
            Err(BlockError::BadRecord(tag::OUT_TEXTURES))
        );
        for map in [
            Map {
                width: 0,
                ..sample().map.unwrap()
            },
            Map {
                width: MOST_MAP_SIDE + 1,
                ..sample().map.unwrap()
            },
            // A pixel list that is not whole tiles.
            Map {
                pixels: alloc::vec![0; 5],
                ..sample().map.unwrap()
            },
            // Words that are not the table's size.
            Map {
                words: alloc::vec![0],
                ..sample().map.unwrap()
            },
        ] {
            let bytes = written(&Parts {
                map: Some(map),
                ..Parts::default()
            });
            assert_eq!(
                Parts::read(&Block::parse(&bytes).unwrap()),
                Err(BlockError::BadRecord(tag::OUT_MAP))
            );
        }
    }

    #[test]
    fn origins_that_do_not_fit_are_refused() {
        let origins = |sources: &[&str], faces: &[(u16, u32)]| Parts {
            origins: Some(Origins {
                sources: sources.iter().map(|s| String::from(*s)).collect(),
                faces: faces.to_vec(),
            }),
            ..Parts::default()
        };
        let long = "x".repeat(MOST_ORIGIN_LABEL_BYTES + 1);
        let many: Vec<&str> = (0..=MOST_ORIGIN_SOURCES).map(|_| "a").collect();
        for parts in [
            // No source at all, a source that is not listed, a label too long, too many labels.
            origins(&[], &[]),
            origins(&["a"], &[(1, 0)]),
            origins(&[&long], &[]),
            origins(&many, &[]),
            origins(&["a\nb"], &[]),
        ] {
            let bytes = written(&parts);
            assert_eq!(
                Parts::read(&Block::parse(&bytes).unwrap()),
                Err(BlockError::BadRecord(tag::OUT_ORIGINS))
            );
        }
        let good = written(&origins(&["a"], &[(0, 1), (0, 2)]));
        assert!(Parts::read(&Block::parse(&good).unwrap()).is_ok());
    }

    #[test]
    fn a_reason_for_no_map_is_one_line_and_never_with_a_map() {
        let without = |reason: &str| Parts {
            no_map: Some(String::from(reason)),
            ..Parts::default()
        };
        let good = written(&without("the stages' maps cannot be joined"));
        assert_eq!(
            Parts::read(&Block::parse(&good).unwrap()),
            Ok(without("the stages' maps cannot be joined"))
        );
        // The writer refuses what the reader would.
        let long = "x".repeat(MOST_NO_MAP_REASON_BYTES + 1);
        let with_map = Parts {
            no_map: Some(String::from("a")),
            map: sample().map,
            ..Parts::default()
        };
        for parts in [without(""), without("a\nb"), without(&long), with_map] {
            assert_eq!(
                parts.write(&mut BlockWriter::new()),
                Err(BlockError::BadRecord(tag::OUT_NO_MAP))
            );
        }
        // A block another writer made with both is refused as well.
        let mut both = BlockWriter::new();
        sample().write(&mut both).unwrap();
        both.record(tag::OUT_NO_MAP, b"a").unwrap();
        assert_eq!(
            Parts::read(&Block::parse(&both.finish()).unwrap()),
            Err(BlockError::BadRecord(tag::OUT_NO_MAP))
        );
    }

    #[test]
    fn skipped_entries_that_do_not_fit_are_refused() {
        let skipped = |list: &[(u32, &str)]| Parts {
            skipped: list
                .iter()
                .map(|&(entry, reason)| Skipped {
                    entry,
                    reason: String::from(reason),
                })
                .collect(),
            ..Parts::default()
        };
        let long = "x".repeat(MOST_SKIPPED_REASON_BYTES + 1);
        let many: Vec<(u32, &str)> = (0..=MOST_SKIPPED as u32).map(|n| (n, "a")).collect();
        for parts in [
            // A reason too long or not a line, an entry twice, too many entries.
            skipped(&[(1, &long)]),
            skipped(&[(1, "a\nb")]),
            skipped(&[(1, "a"), (1, "b")]),
            skipped(&many),
        ] {
            let bytes = written(&parts);
            assert_eq!(
                Parts::read(&Block::parse(&bytes).unwrap()),
                Err(BlockError::BadRecord(tag::OUT_SKIPPED))
            );
        }
        let good = written(&skipped(&[(1, "a"), (2, "b")]));
        assert!(Parts::read(&Block::parse(&good).unwrap()).is_ok());
    }

    #[test]
    fn a_record_twice_is_refused() {
        let mut block = BlockWriter::new();
        for _ in 0..2 {
            block.record(tag::OUT_MAP, &[]).unwrap();
        }
        let bytes = block.finish();
        assert_eq!(
            Parts::read(&Block::parse(&bytes).unwrap()),
            Err(BlockError::Duplicate(tag::OUT_MAP))
        );
    }

    #[test]
    fn lists_past_their_limits_are_refused() {
        let slots = alloc::vec![(0, 0); MOST_SLOTS + 1];
        let bytes = written(&Parts {
            slots,
            ..Parts::default()
        });
        assert_eq!(
            Parts::read(&Block::parse(&bytes).unwrap()),
            Err(BlockError::BadRecord(tag::OUT_SLOTS))
        );
        let sheets = alloc::vec![Sheet::default(); MOST_SHEETS + 1];
        let bytes = written(&Parts {
            sheets,
            ..Parts::default()
        });
        assert_eq!(
            Parts::read(&Block::parse(&bytes).unwrap()),
            Err(BlockError::BadRecord(tag::OUT_SHEET))
        );
    }
}
