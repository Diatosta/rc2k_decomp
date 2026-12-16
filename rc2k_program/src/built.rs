//! The parts of a joined or sectioned course beyond the course file, the banks, the sections and
//! the places: the course's one texture table, the extra object slots and pictures, the fade
//! sheets, the texture info records, the route's map and the timed places with their stages. A
//! course builder writes the ones its course needs (`tags::course_builder`); the game reads them
//! with every count and length checked against the bytes, and a list longer than its limit is
//! refused.
//!
//! Every record is fields in the order the types are written here, little-endian, a table with its
//! `u32` count first. The rules of what the numbers mean (which texture a face may use, which
//! checkpoint a place may be at) are the game's (`rc2k_core::programs::output`); this reads only
//! the shape.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::course_builder as tag;
use alloc::vec::Vec;

/// The most textures in a course's table (the game's texture slots).
pub const MOST_TEXTURES: usize = 1024;
/// The frames of a texture's animation.
pub const FRAMES: usize = 8;
/// The bytes of a texture entry: its kind, tint, speed and frames.
const TEXTURE_BYTES: usize = 4 + 4 + 2 + 2 * FRAMES;
/// The most extra object slots.
pub const MOST_SLOTS: usize = 256;
/// The most extra pictures.
pub const MOST_PICTURES: usize = 256;
/// The most fade sheets, and the most rows of one.
pub const MOST_SHEETS: usize = 256;
pub const MOST_PARTS: usize = 4096;
/// The bytes of a texture info record.
pub const INFO_RECORD_BYTES: usize = 0x80;
/// The most texture info records.
pub const MOST_INFO_RECORDS: usize = MOST_TEXTURES;
/// The most tiles along a side of the route's map table, the pixels of a tile and the bytes of a
/// pixel (red, green, blue).
pub const MOST_MAP_SIDE: u32 = 1023;
pub const TILE_PIXELS: usize = 16 * 16;
pub const PIXEL_BYTES: usize = 3;
/// The most checkpoints with a place on the map.
pub const MOST_MAP_PLACES: usize = 1 << 16;
/// The most timed places.
pub const MOST_TIMED: usize = 256;

/// The info record of one entry of the texture table (past the first 256): the kind's own record
/// changed to lay its picture another way. `entry` is the entry's place in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TextureRecord {
    pub entry: u32,
    pub record: [u8; INFO_RECORD_BYTES],
}

impl TextureRecord {
    /// The own record `record` of the table entry `entry`.
    pub fn new(entry: u32, record: [u8; INFO_RECORD_BYTES]) -> TextureRecord {
        TextureRecord { entry, record }
    }
}

/// An entry of the texture table: the texture's kind (a number of the game's texture table), its
/// tint and how it animates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TextureEntry {
    pub kind: u32,
    pub tint: u32,
    pub speed: u16,
    pub frames: [u16; FRAMES],
}

impl TextureEntry {
    /// A table entry of these four values.
    pub fn new(kind: u32, tint: u32, speed: u16, frames: [u16; FRAMES]) -> TextureEntry {
        TextureEntry {
            kind,
            tint,
            speed,
            frames,
        }
    }
}

/// A texture of a picture and the place it takes in the picture's texture space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SheetTexture {
    pub picture: u32,
    pub u0: i32,
    pub v0: i32,
    pub du: i32,
    pub dv: i32,
    pub swap: bool,
}

impl SheetTexture {
    /// A sheet's texture of these six values.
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

/// One row of a fade sheet: the first texture mixed with the second, at `at` in the sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SheetPart {
    pub first: SheetTexture,
    pub second: SheetTexture,
    /// The second's corner shown at each corner of the first.
    pub turn: [u8; 4],
    pub at: [u32; 2],
}

impl SheetPart {
    /// A sheet's part of these four values.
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

/// A picture the game makes when the race loads: the rows' pictures mixed, the second's share
/// `weight` in 256ths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Sheet {
    pub picture: u32,
    pub weight: u32,
    pub parts: Vec<SheetPart>,
}

impl Sheet {
    /// A sheet of these three values.
    pub fn new(picture: u32, weight: u32, parts: Vec<SheetPart>) -> Sheet {
        Sheet {
            picture,
            weight,
            parts,
        }
    }
}

/// A picture the course loads beyond the stage's lists, and the list it is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ExtraPicture {
    pub picture: u32,
    /// 0 an object's, 1 a face's, 2 a sky's.
    pub list: u8,
}

impl ExtraPicture {
    /// The picture `picture` for the list `list`.
    pub fn new(picture: u32, list: u8) -> ExtraPicture {
        ExtraPicture { picture, list }
    }
}

/// The info record of a texture kind (a fade sheet's rows) that the game's texture info has none for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct InfoRecord {
    pub texture: u32,
    pub record: [u8; INFO_RECORD_BYTES],
}

impl InfoRecord {
    /// The record `record` of the texture `texture`.
    pub fn new(texture: u32, record: [u8; INFO_RECORD_BYTES]) -> InfoRecord {
        InfoRecord { texture, record }
    }
}

/// A checkpoint that has a place on the map: its word (x, y).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct MapPlace {
    pub checkpoint: u32,
    pub x: u16,
    pub y: u16,
}

impl MapPlace {
    /// The checkpoint `checkpoint` at the map's pixel (`x`, `y`).
    pub fn new(checkpoint: u32, x: u16, y: u16) -> MapPlace {
        MapPlace { checkpoint, x, y }
    }
}

/// The route's map: a table of tiles `width` by `height`, a word each (0 for none, else 1 and the
/// tile's place among the kept tiles) and the kept tiles' pixels, `TILE_PIXELS` of
/// `PIXEL_BYTES` a tile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Map {
    pub width: u32,
    pub height: u32,
    pub words: Vec<u32>,
    pub pixels: Vec<u8>,
    pub places: Vec<MapPlace>,
}

impl Map {
    /// A map of these five values.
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

/// What a timed place is.
pub const TIMED_MARK: u8 = 0;
pub const TIMED_START: u8 = 1;
pub const TIMED_SPLIT: u8 = 2;
pub const TIMED_FINISH: u8 = 3;

/// A place the course times, with the stage it belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TimedPlace {
    pub stage: u32,
    /// `TIMED_MARK` to `TIMED_FINISH`.
    pub role: u8,
    pub checkpoint: u32,
}

impl TimedPlace {
    /// The place of `role` (`TIMED_MARK`, `TIMED_START`, `TIMED_SPLIT`, `TIMED_FINISH`) of the
    /// stage `stage` at `checkpoint`.
    pub fn new(stage: u32, role: u8, checkpoint: u32) -> TimedPlace {
        TimedPlace {
            stage,
            role,
            checkpoint,
        }
    }
}

/// The most labels of where a course's faces come from, and the most bytes of a label.
pub const MOST_ORIGIN_SOURCES: usize = crate::limits::MAX_EDITOR_SOURCES;
pub const MOST_ORIGIN_LABEL_BYTES: usize = 64;

/// Where each face of the course came from: a table of sources (a stage, a road, a place the program
/// names) and, for each face in the course's order, which source and which number in it. The editor
/// shows it and finds a face again by it after a rebuild; nothing else reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Origins {
    pub sources: Vec<alloc::string::String>,
    /// For each face: the index of its source and the face's number there.
    pub faces: Vec<(u16, u32)>,
}

impl Origins {
    /// The origins of the course's faces: the sources' names and, for each face, its source and
    /// its number there.
    pub fn new(sources: Vec<alloc::string::String>, faces: Vec<(u16, u32)>) -> Origins {
        Origins { sources, faces }
    }
}

/// The most entries a result lists as skipped, and the most bytes of the reason of one.
pub const MOST_SKIPPED: usize = 64;
pub const MOST_SKIPPED_REASON_BYTES: usize = 240;

/// An entry of the document the build could not apply and left out: its number (`IN_ENTRY`'s) and
/// why, in a line of printable text. The editor shows it beside the entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Skipped {
    pub entry: u32,
    pub reason: alloc::string::String,
}

impl Skipped {
    /// The entry `entry` did not apply, for `reason`.
    pub fn new(entry: u32, reason: impl Into<alloc::string::String>) -> Skipped {
        Skipped {
            entry,
            reason: reason.into(),
        }
    }
}

/// The parts a result may carry. `None` and empty lists are parts the program did not write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Parts {
    /// The preferences the race loads (`rc2k_core::race::stage_files::PREFS_SIZE` bytes), when
    /// they are not a bank's.
    pub prefs: Option<Vec<u8>>,
    /// The course's one texture table, entry 0 the empty one.
    pub textures: Option<Vec<TextureEntry>>,
    /// The kinds of the object slots beyond the stage table's: (slot, kind).
    pub slots: Vec<(u32, u32)>,
    pub pictures: Vec<ExtraPicture>,
    pub sheets: Vec<Sheet>,
    pub info_records: Vec<InfoRecord>,
    /// The own records of table entries (`TextureRecord`).
    pub texture_records: Vec<TextureRecord>,
    pub map: Option<Map>,
    pub timed: Vec<TimedPlace>,
    pub origins: Option<Origins>,
    /// The entries that did not apply, at most `MOST_SKIPPED`.
    pub skipped: Vec<Skipped>,
}

impl Parts {
    /// No part yet: set the fields the course has.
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
        if let Some(data) = block.optional(tag::OUT_MAP)? {
            parts.map = Some(read_map(data).ok_or(BlockError::BadRecord(tag::OUT_MAP))?);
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
            reason: alloc::string::String::from(reason),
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
        sources.push(alloc::string::String::from(label));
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
                sources: alloc::vec![
                    alloc::string::String::from("stage 41"),
                    alloc::string::String::from("road"),
                ],
                faces: alloc::vec![(0, 7), (1, 0), (0, 9)],
            }),
            skipped: alloc::vec![
                Skipped {
                    entry: 3,
                    reason: alloc::string::String::from("no face at the place"),
                },
                Skipped {
                    entry: 9,
                    reason: alloc::string::String::from("face has no corner 5"),
                },
            ],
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
                sources: sources
                    .iter()
                    .map(|s| alloc::string::String::from(*s))
                    .collect(),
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
    fn skipped_entries_that_do_not_fit_are_refused() {
        let skipped = |list: &[(u32, &str)]| Parts {
            skipped: list
                .iter()
                .map(|&(entry, reason)| Skipped {
                    entry,
                    reason: alloc::string::String::from(reason),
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
