//! What `gfx::upload_texture_picture` and `scene::upload_car_icon` share: a system texture's
//! record, the picture made ready for it, and how many halvings apart the two are.

use crate::errors::{BadInput, FatalError, Refused};
use crate::gfx::owner::Gfx;
use crate::gfx::pixel_format::PixelFormat;
use crate::gfx::read_texture_picture::read_texture_picture;
use crate::gfx::texture_pixels::{
    KEPT, alpha_from_kept, grade_texture, grading, key_texture_colours, least_colour,
};
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The most textures a pool holds: the original's 0x140 and room for what the menus hold beside the
/// game's own pictures, eight pictures each: the cars with a model of their own near the front of a
/// ring, and the models of the rally modes menu's ring (with the empty place before them).
pub const TEXTURES: u32 =
    0x140 + 8 * (rc2k_core::scene::car_pool::PLACES + rc2k_program::menu::MODEL_ROOM + 1) as u32;

/// A pixel kind's description (see `Textures::descriptions`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextureFormat {
    /// 1 when the device has the format.
    pub found: u32,
    pub bytes_per_pixel: u32,
    pub format: PixelFormat,
    /// The format's number (`gfx::describe_format` writes it after the masks).
    pub number: u32,
}

crate::memory::cells::plain_record!(TextureFormat = 3 * 4 + 5 * 4);
/// A texture's record, 0x78 bytes (the system and video textures).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextureRecord {
    /// 1 system, 2 video, 0 free.
    pub kind: u32,
    pub width: u32,
    pub height: u32,
    /// Its pixel kind's `TextureFormat`.
    pub format: u32,
    pub levels: u32,
    /// A DirectDraw surface a level.
    pub surfaces: [u32; 9],
    /// A Direct3D texture a level.
    pub textures: [u32; 9],
    /// 1: the alpha comes from a second picture.
    pub keeps_alpha: u32,
    pub locked: u32,
    /// A video texture: the system texture it holds.
    pub holds: u32,
    pub texture: u32,
    pub handle: u32,
    pub material: u32,
    pub material_handle: u32,
}

crate::memory::cells::plain_record!(TextureRecord = (5 + 9 + 9 + 7) * 4);
/// Atomic cells with these first values.
const fn atomics<const N: usize>(values: [u32; N]) -> [AtomicU32; N] {
    let mut out = [const { AtomicU32::new(0) }; N];
    let mut i = 0;
    while i < N {
        out[i] = AtomicU32::new(values[i]);
        i += 1;
    }
    out
}

/// The values of atomic cells.
fn loads<const N: usize>(cells: &[AtomicU32; N]) -> [u32; N] {
    std::array::from_fn(|n| cells[n].load(Relaxed))
}

/// Stores `values` in atomic cells.
fn stores<const N: usize>(cells: &[AtomicU32; N], values: [u32; N]) {
    for (cell, value) in cells.iter().zip(values) {
        cell.store(value, Relaxed);
    }
}

/// A texture's record as the drawing threads and the game's thread share it, a named atomic per
/// field. The game's thread writes it; the drawing threads read it only while the game's thread
/// waits, so relaxed loads and stores see whole records, and reading it costs no write to a
/// shared cache line (a lock would, on every fan).
pub struct RecordCell {
    kind: AtomicU32,
    width: AtomicU32,
    height: AtomicU32,
    format: AtomicU32,
    levels: AtomicU32,
    surfaces: [AtomicU32; 9],
    textures: [AtomicU32; 9],
    keeps_alpha: AtomicU32,
    locked: AtomicU32,
    holds: AtomicU32,
    texture: AtomicU32,
    handle: AtomicU32,
    material: AtomicU32,
    material_handle: AtomicU32,
}

impl RecordCell {
    pub const fn new(record: TextureRecord) -> Self {
        Self {
            kind: AtomicU32::new(record.kind),
            width: AtomicU32::new(record.width),
            height: AtomicU32::new(record.height),
            format: AtomicU32::new(record.format),
            levels: AtomicU32::new(record.levels),
            surfaces: atomics(record.surfaces),
            textures: atomics(record.textures),
            keeps_alpha: AtomicU32::new(record.keeps_alpha),
            locked: AtomicU32::new(record.locked),
            holds: AtomicU32::new(record.holds),
            texture: AtomicU32::new(record.texture),
            handle: AtomicU32::new(record.handle),
            material: AtomicU32::new(record.material),
            material_handle: AtomicU32::new(record.material_handle),
        }
    }

    /// A copy of the record.
    pub fn get(&self) -> TextureRecord {
        TextureRecord {
            kind: self.kind.load(Relaxed),
            width: self.width.load(Relaxed),
            height: self.height.load(Relaxed),
            format: self.format.load(Relaxed),
            levels: self.levels.load(Relaxed),
            surfaces: loads(&self.surfaces),
            textures: loads(&self.textures),
            keeps_alpha: self.keeps_alpha.load(Relaxed),
            locked: self.locked.load(Relaxed),
            holds: self.holds.load(Relaxed),
            texture: self.texture.load(Relaxed),
            handle: self.handle.load(Relaxed),
            material: self.material.load(Relaxed),
            material_handle: self.material_handle.load(Relaxed),
        }
    }

    pub fn set(&self, record: TextureRecord) {
        self.kind.store(record.kind, Relaxed);
        self.width.store(record.width, Relaxed);
        self.height.store(record.height, Relaxed);
        self.format.store(record.format, Relaxed);
        self.levels.store(record.levels, Relaxed);
        stores(&self.surfaces, record.surfaces);
        stores(&self.textures, record.textures);
        self.keeps_alpha.store(record.keeps_alpha, Relaxed);
        self.locked.store(record.locked, Relaxed);
        self.holds.store(record.holds, Relaxed);
        self.texture.store(record.texture, Relaxed);
        self.handle.store(record.handle, Relaxed);
        self.material.store(record.material, Relaxed);
        self.material_handle.store(record.material_handle, Relaxed);
    }

    /// The width, read alone.
    pub fn width(&self) -> u32 {
        self.width.load(Relaxed)
    }

    /// The height, read alone.
    pub fn height(&self) -> u32 {
        self.height.load(Relaxed)
    }

    /// The pixel kind's description (a handle), read alone.
    pub fn format(&self) -> u32 {
        self.format.load(Relaxed)
    }

    /// The first level's surface, read alone.
    pub fn first_surface(&self) -> u32 {
        self.surfaces[0].load(Relaxed)
    }

    /// 1 while the first level's surface is locked, read alone.
    pub fn locked(&self) -> u32 {
        self.locked.load(Relaxed)
    }

    pub fn set_locked(&self, locked: u32) {
        self.locked.store(locked, Relaxed);
    }

    /// The record changed by `change` (game's thread only: a read and a write).
    pub fn update(&self, change: impl FnOnce(&mut TextureRecord)) {
        let mut record = self.get();
        change(&mut record);
        self.set(record);
    }
}

/// A pixel kind's description, shared as `RecordCell` is.
pub struct FormatCell {
    found: AtomicU32,
    bytes_per_pixel: AtomicU32,
    layout: AtomicU32,
    masks: [AtomicU32; 4],
    number: AtomicU32,
}

impl FormatCell {
    pub const fn new(format: TextureFormat) -> Self {
        Self {
            found: AtomicU32::new(format.found),
            bytes_per_pixel: AtomicU32::new(format.bytes_per_pixel),
            layout: AtomicU32::new(format.format.layout),
            masks: atomics(format.format.masks),
            number: AtomicU32::new(format.number),
        }
    }

    pub fn get(&self) -> TextureFormat {
        TextureFormat {
            found: self.found.load(Relaxed),
            bytes_per_pixel: self.bytes_per_pixel.load(Relaxed),
            format: PixelFormat {
                layout: self.layout.load(Relaxed),
                masks: loads(&self.masks),
            },
            number: self.number.load(Relaxed),
        }
    }

    pub fn set(&self, format: TextureFormat) {
        self.found.store(format.found, Relaxed);
        self.bytes_per_pixel.store(format.bytes_per_pixel, Relaxed);
        self.layout.store(format.format.layout, Relaxed);
        stores(&self.masks, format.format.masks);
        self.number.store(format.number, Relaxed);
    }

    /// The description changed by `change` (game's thread only: a read and a write).
    pub fn update(&self, change: impl FnOnce(&mut TextureFormat)) {
        let mut format = self.get();
        change(&mut format);
        self.set(format);
    }
}

/// A pool of texture records (the system's or the video's) and how many are made.
pub struct Pool {
    /// The textures made (`Textures.system.count` / `Textures.video.count`), at most `TEXTURES`.
    pub count: Cell<u32>,
    /// The records, `TEXTURES` of 0x78 bytes; free ones hold -1 in `holds`.
    pub records: [RecordCell; TEXTURES as usize],
}

/// The 3D card's tables and the textures' records.
pub struct Textures {
    /// 1 while the textures being made are of the alpha kind.
    pub alpha_kind: Cell<u32>,
    /// The first video texture of the batch being made.
    pub first_video: Cell<u32>,
    /// The first system texture of the batch being made.
    pub first_system: Cell<u32>,
    /// Five pairs of a size's number and the size (256, 128, 64, 32, 1024).
    pub sizes: [Cell<u32>; 10],
    /// A pixel kind's description (by handle into `descriptions`, `format_of`; kind 0 none), filled
    /// by `draw_calls::texture_store::formats::describe_texture_formats`.
    pub kinds: [Cell<u32>; 5],
    /// Five descriptions, of which two are used: the 32-bit one (`ARGB_DESCRIPTION`) and the
    /// screen's (`SCREEN_DESCRIPTION`, set by `shell::screen`).
    pub descriptions: [FormatCell; 5],
    /// The video textures (`Textures.video.count`, `Textures.video.records[0].0[0]`).
    pub video: Pool,
    /// The system textures (`Textures.system.count`, `Textures.system.records[0].0[0]`).
    pub system: Pool,
}

const FREE: TextureRecord = TextureRecord {
    kind: 0,
    width: 0,
    height: 0,
    format: 0,
    levels: 0,
    surfaces: [0; 9],
    textures: [0; 9],
    keeps_alpha: 0,
    locked: 0,
    holds: u32::MAX,
    texture: 0,
    handle: 0,
    material: 0,
    material_handle: 0,
};

const NO_FORMAT: TextureFormat = TextureFormat {
    found: 0,
    bytes_per_pixel: 0,
    format: PixelFormat {
        layout: 0,
        masks: [0; 4],
    },
    number: 0,
};

/// Cells with these first values.
const fn cells<const N: usize>(values: [u32; N]) -> [Cell<u32>; N] {
    let mut out = [const { Cell::new(0) }; N];
    let mut i = 0;
    while i < N {
        out[i] = Cell::new(values[i]);
        i += 1;
    }
    out
}

const fn pool() -> Pool {
    Pool {
        count: Cell::new(0),
        records: [const { RecordCell::new(FREE) }; TEXTURES as usize],
    }
}

/// A texture format by handle: `FORMAT_TAG | n` for `descriptions[n]`, 0 none.
pub const FORMAT_TAG: u32 = 0xCC00_0000;
/// The description of the 32-bit texture format (blue, green, red, alpha in the low byte first).
pub const ARGB_DESCRIPTION: usize = 3;
/// The description of the screen's own format.
pub const SCREEN_DESCRIPTION: usize = 4;

/// The handle for `descriptions[index]`.
const fn format_of(index: usize) -> u32 {
    assert!(index < 5);
    FORMAT_TAG | index as u32
}

impl Textures {
    /// The 3D card's tables.
    pub const fn new() -> Self {
        Textures {
            alpha_kind: Cell::new(0),
            first_video: Cell::new(0),
            first_system: Cell::new(0),
            sizes: cells([0, 0x100, 1, 0x80, 2, 0x40, 3, 0x20, 4, 0x400]),
            kinds: cells([
                0,
                format_of(ARGB_DESCRIPTION),
                format_of(ARGB_DESCRIPTION),
                format_of(ARGB_DESCRIPTION),
                format_of(SCREEN_DESCRIPTION),
            ]),
            descriptions: [const { FormatCell::new(NO_FORMAT) }; 5],
            video: pool(),
            system: pool(),
        }
    }
}

/// The description a format value names in `descriptions`: a handle (`FORMAT_TAG | k`); None
/// for 0 and for a number that is no handle.
pub fn description_of(descriptions: &[FormatCell; 5], format: u32) -> Option<&FormatCell> {
    let k = format.checked_sub(FORMAT_TAG)?;
    descriptions.get(k as usize)
}

impl Textures {
    /// A pool: 0 the system's, 1 the video's.
    pub fn pool(&self, pool: usize) -> &Pool {
        if pool == 0 { &self.system } else { &self.video }
    }

    /// The description a format value names: a handle (`FORMAT_TAG | k`); None for 0 and for a
    /// number that is no handle (a kind read past the table).
    pub fn description(&self, format: u32) -> Option<&FormatCell> {
        description_of(&self.descriptions, format)
    }

    /// Kind `n`'s description's number in `descriptions` (None: none). A value that is no handle
    /// ends the program, as `kind`.
    pub fn kind_index(&self, n: usize) -> Option<usize> {
        let handle = self.kinds[n].get();
        if handle == 0 {
            return None;
        }
        let k = (handle ^ FORMAT_TAG) as usize;
        if k >= self.descriptions.len() {
            crate::fatal::raise::end(
                "gfx::texture_upload::kind_index",
                BadInput("a texture kind's handle that names none"),
            );
        }
        Some(k)
    }

    /// The kinds table's entry `n`: the description's handle, 0 none. A kind past the table (the
    /// game only makes textures of the kinds 0 to 4) ends the program.
    pub fn kind_entry(&self, n: usize) -> u32 {
        if n >= self.kinds.len() {
            crate::fatal::raise::end(
                "gfx::texture_upload::kind_entry",
                BadInput("a texture kind past the kinds table"),
            );
        }
        self.kind_index(n).map_or(0, |k| FORMAT_TAG | k as u32)
    }
}

/// A system texture's record where it lies.
pub struct Record<'a>(&'a RecordCell, &'a Textures);

impl<'a> Record<'a> {
    /// Texture `texture`'s record in `gfx`'s system pool.
    pub fn of(texture: u32, gfx: &'a crate::gfx::owner::Gfx) -> Result<Self, Refused> {
        if texture >= TEXTURES {
            return Err(BadInput("a texture past the records").into());
        }
        let tables = &gfx.card.texture_tables;
        let record = Record(&tables.system.records[texture as usize], tables);
        if record.get().format == 0 {
            return Err(BadInput("a texture's record without its format").into());
        }
        Ok(record)
    }

    pub fn get(&self) -> TextureRecord {
        self.0.get()
    }

    fn set_keeps_alpha(&self, keeps: u32) {
        self.0.update(|record| record.keeps_alpha = keeps);
    }

    fn texture_format(&self) -> Result<TextureFormat, BadInput> {
        self.1
            .description(self.get().format)
            .map(FormatCell::get)
            .ok_or(BadInput("a texture's format that names no description"))
    }

    pub fn format(&self) -> Result<PixelFormat, BadInput> {
        Ok(self.texture_format()?.format)
    }

    pub fn bytes_per_pixel(&self) -> Result<u32, BadInput> {
        Ok(self.texture_format()?.bytes_per_pixel)
    }

    pub fn keeps_alpha(&self) -> bool {
        self.get().keeps_alpha == 1
    }
}

pub fn fatal(code: u32) -> Refused {
    FatalError { code, message: "" }.into()
}

/// The least colour, then the alpha from the kept picture or the colours keyed, then the grading.
pub fn ready_picture(
    record: &Record,
    pixels: u32,
    width: u32,
    height: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    let gfx_grading = &gfx.grading;
    let count = width.wrapping_mul(height);
    if count == 0 {
        return Err(BadInput("a picture of no pixels").into());
    }
    if record.keeps_alpha() && count > 0x10000 {
        return Err(BadInput("more pixels than the kept picture's room").into());
    }
    {
        let key = least_colour(&record.format()?);
        if record.keeps_alpha() {
            alpha_from_kept(&gfx.pictures.buffers, pixels, count)?;
        } else {
            key_texture_colours(&gfx.pictures.buffers, pixels, count, key)?;
        }
        let (reading, scale, saturation) = (
            gfx_grading.reading.get(),
            gfx_grading.scale.get(),
            gfx_grading.saturation.get(),
        );
        if grading(reading, scale, saturation) {
            let mut table = [0u8; 0x100];
            grade_texture(
                &gfx.pictures.buffers,
                pixels,
                count,
                key,
                scale,
                saturation,
                &mut table,
            )?;
            gfx_grading.grades.write(&table);
        }
    }
    Ok(())
}

/// The number of halvings from 256 a size is, by the game's table.
fn halvings(gfx: &Gfx, size: u32) -> Option<u32> {
    let card = &gfx.card;
    (0..5).find_map(|n| {
        let (number, of) = (
            card.texture_tables.sizes[2 * n].get(),
            card.texture_tables.sizes[2 * n + 1].get(),
        );
        (of == size).then_some(number)
    })
}

/// How many halvings the picture is from the texture, the same across and down, or the fatal error
/// of the five `codes` (the picture's width, the texture's, the picture's height, the texture's,
/// the two not the same).
pub fn halvings_apart(
    gfx: &Gfx,
    record: &Record,
    width: u32,
    height: u32,
    codes: [u32; 5],
) -> Result<u32, Refused> {
    rc2k_core::gfx::uploads::halvings_apart(
        |size| halvings(gfx, size),
        width,
        height,
        || {
            let r = record.get();
            (r.width, r.height)
        },
    )
    .map_err(|which| fatal(codes[which as usize]))
}

/// With the record's `keeps_alpha` at 1: the second picture (`path`, 0 for none) read and copied
/// `KEPT` bytes on, or, if there is none or it cannot be read, `keeps_alpha` made 0.
pub fn keep_second_picture(
    record: &Record,
    path: Option<&dyn crate::memory::session::TextPlace>,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    if !record.keeps_alpha() {
        return Ok(());
    }
    let kept = match path {
        None => None,
        Some(path) => match read_texture_picture(Some(path), gfx, system)? {
            (_, _, _, true) => None,
            found => Some(found),
        },
    };
    match kept {
        Some((pixels, width, height, _)) => {
            // The texture size keeps the two apart (`KEPT` is 256 x 256 dwords).
            let len = width.wrapping_mul(height) as usize * 4;
            crate::gfx::picture::with_buffer(&gfx.pictures.buffers, pixels, |b| {
                (KEPT.checked_add(len)? <= b.len()).then(|| b.copy_within(..len, KEPT))
            })?
            .ok_or(BadInput("a second texture picture past the picture buffer"))?;
        }
        None => record.set_keeps_alpha(0),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds table's entries are the descriptions' handles, 0 for none.
    #[test]
    fn kind_entry_names_the_description_of_the_kind() {
        let t = Box::new(Textures::new());
        assert_eq!(t.kind_entry(0), 0);
        for n in 1..5 {
            assert_eq!(t.kind_entry(n), t.kinds[n].get());
            assert_eq!(t.kind_entry(n) & 0xFF00_0000, FORMAT_TAG);
        }
    }

    /// A record is read and changed whole; a field read alone is the record's.
    #[test]
    fn a_record_is_read_and_changed_whole() {
        let cell = RecordCell::new(FREE);
        cell.update(|record| {
            record.width = 64;
            record.surfaces[0] = 7;
        });
        cell.set_locked(1);
        let record = cell.get();
        assert_eq!(
            (record.width, record.surfaces[0], record.locked),
            (64, 7, 1)
        );
        assert_eq!(
            (cell.width(), cell.first_surface(), cell.locked()),
            (64, 7, 1)
        );
        assert_eq!(record.holds, u32::MAX);
    }

    /// A handle names the description at its place; one past the five names none.
    #[test]
    fn a_description_is_found_by_its_handle() {
        let descriptions = [const { FormatCell::new(NO_FORMAT) }; 5];
        descriptions[3].update(|d| d.bytes_per_pixel = 4);
        let found = description_of(&descriptions, FORMAT_TAG | 3).map(FormatCell::get);
        assert_eq!(found.map(|d| d.bytes_per_pixel), Some(4));
        assert!(description_of(&descriptions, FORMAT_TAG | 5).is_none());
        assert!(description_of(&descriptions, 0).is_none());
    }
}
