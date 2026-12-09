//! The levels' memory: the pixels of every texture level, named by their surface's number, and
//! the surfaces' lock.

#![allow(unsafe_code)]

use super::{LEVELS, MOST};
use crate::draw_calls::fans::noted::{flush, reads_texture};
use crate::render::TextureId;
use std::sync::Mutex;

pub(super) struct Level {
    /// Which level this is, for the noted fans and the GPU's caches.
    pub(super) id: TextureId,
    /// The pixels, named by the surface's handle while the level lives (locked, the game's
    /// code writes them through it: `gfx::locked_pixels`).
    pub(super) pixels: std::sync::Arc<crate::platform::pool::PoolBytes>,
    pub(super) pitch: u32,
}

impl Level {
    /// The level made at `surface` of `bytes`, `pitch` bytes a row; its pixels named by the
    /// surface's handle (`gfx::locked_pixels`).
    pub(super) fn new(id: TextureId, surface: usize, pitch: u32, bytes: Vec<u8>) -> Self {
        let pixels = std::sync::Arc::new(crate::platform::pool::PoolBytes::from_vec(bytes));
        crate::gfx::locked_pixels::register(crate::gfx::locked_pixels::level(surface), &pixels);
        Self { id, pixels, pitch }
    }
}

/// What a fan reading a level needs to know of it.
#[derive(Clone, Copy)]
pub(crate) struct LevelFacts {
    pub(crate) id: TextureId,
    /// The pixels' length in bytes.
    pub(crate) len: usize,
    pub(crate) pitch: u32,
}

/// A surface's number: (pool, texture, level), the pool 0 for system, 1 for video.
pub(crate) fn surface_number(pool: usize, texture: u32, level: u32) -> usize {
    (pool * MOST as usize + texture as usize) * LEVELS as usize + level as usize
}

/// The system texture whose level surface `number` (`surface_number`) is, if it is one of the
/// system pool's.
fn system_texture_of(number: usize) -> Option<u32> {
    let per_pool = MOST as usize * LEVELS as usize;
    (number < per_pool).then(|| (number / LEVELS as usize) as u32)
}

pub(super) const SURFACES: usize = 2 * MOST as usize * LEVELS as usize;

pub(super) static LEVELS_MEMORY: Mutex<Vec<Option<Level>>> = Mutex::new(Vec::new());
/// Bumped (under `LEVELS_MEMORY`'s lock) when a level is made or let go: a fan's level as
/// noted (`Pending.level`) is kept until then.
static LEVELS_CHANGED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The serial of the next level made (`TextureId.serial`).
static LEVEL_SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A level made now at `surface`: an id no level had before.
pub(super) fn new_level_id(surface: usize) -> TextureId {
    TextureId {
        surface: surface as u32,
        serial: LEVEL_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    }
}

/// The bytes of level `id`, `None` when it is gone (let go, or its surface made again).
///
/// # Safety
/// Nothing may write the level, nor let it go, while the slice lives: a noted texture is read
/// only until the noted drawing is flushed, which locking or releasing it does first.
pub unsafe fn level_bytes<'a>(id: TextureId) -> Option<&'a [u8]> {
    let memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let level = memory
        .get(id.surface as usize)?
        .as_ref()
        .filter(|l| l.id == id)?;
    // SAFETY: the caller's promise.
    let bytes = unsafe { level.pixels.slice() };
    // SAFETY: the same bytes, lent for as long as the caller keeps its promise.
    Some(unsafe { std::slice::from_raw_parts(bytes.as_ptr(), bytes.len()) })
}

/// A copy of level `id`'s pixels as they are now (its raw bytes, as `level_bytes` reads them),
/// made under the levels' lock: `None` when the level is gone.
pub fn level_copy(id: TextureId) -> Option<Vec<u8>> {
    let memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let level = memory
        .get(id.surface as usize)?
        .as_ref()
        .filter(|l| l.id == id)?;
    Some(level.pixels.to_vec())
}

/// The first level of system texture `texture`, if it has memory.
pub fn system_level_id(texture: u32) -> Option<TextureId> {
    if texture >= MOST {
        return None;
    }
    let memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    memory
        .get(surface_number(0, texture, 0))?
        .as_ref()
        .map(|l| l.id)
}

#[cfg(debug_ui)]
/// A level of a picture of the program's own (the stage editor's reference pictures): `rgba` is its
/// pixels as bytes of red, green, blue and alpha, rows `width` pixels long; they are kept as the game's
/// 32-bit textures are (blue first). Made past the surfaces of the two pools, which no allocating
/// or releasing of textures touches; the id to note fans with.
pub fn make_picture_level(width: u32, mut bytes: Vec<u8>) -> TextureId {
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let mut memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if memory.len() < SURFACES {
        memory.resize_with(SURFACES, || None);
    }
    let surface = memory[SURFACES..]
        .iter()
        .position(Option::is_none)
        .map_or(memory.len(), |free| SURFACES + free);
    if surface == memory.len() {
        memory.push(None);
    }
    let id = new_level_id(surface);
    memory[surface] = Some(Level::new(id, surface, width * 4, bytes));
    levels_changed();
    id
}

#[cfg(debug_ui)]
/// The note a fan reads picture level `id` by, its pixels `width` by `height` as `make_picture_level`
/// laid them; `None` when the level is gone.
pub fn picture_note(id: TextureId, width: u32, height: u32) -> Option<crate::render::TextureNote> {
    let (level, _) = level_facts(id.surface as usize);
    let level = level.filter(|l| l.id == id)?;
    Some(crate::render::TextureNote {
        pixels: id,
        len: level.len,
        width: width as usize,
        height: height as usize,
        pitch: level.pitch as usize,
        bytes: 4,
        masks: [0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000],
    })
}

#[cfg(debug_ui)]
/// A picture level let go (what is noted that reads it is drawn first).
pub fn release_picture_level(id: TextureId) {
    if reads_texture(id) {
        flush();
    }
    let mut memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let held = memory
        .get_mut(id.surface as usize)
        .filter(|slot| slot.as_ref().is_some_and(|l| l.id == id));
    if let Some(slot) = held {
        *slot = None;
        crate::render::texture_gone(id);
        levels_changed();
    }
}

/// A level of the tests' own, past the surfaces of the pools: its id.
#[cfg(test)]
pub fn test_level(bytes: Vec<u8>) -> TextureId {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(SURFACES);
    let surface = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if memory.len() <= surface {
        memory.resize_with(surface + 1, || None);
    }
    let id = new_level_id(surface);
    memory[surface] = Some(Level::new(id, surface, bytes.len() as u32, bytes));
    levels_changed();
    id
}

/// How many times a level has been made or let go.
pub(crate) fn levels_changes() -> u64 {
    LEVELS_CHANGED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Surface `surface`'s level, with the change count as read under the lock (a level made or let go
/// meanwhile has bumped it).
pub(crate) fn level_facts(surface: usize) -> (Option<LevelFacts>, u64) {
    let memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let level = memory
        .get(surface)
        .and_then(|l| l.as_ref())
        .map(|l| LevelFacts {
            id: l.id,
            len: l.pixels.len(),
            pitch: l.pitch,
        });
    (level, levels_changes())
}

pub(super) fn levels_changed() {
    LEVELS_CHANGED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
/// A level's surface as the game holds it: its number and 1.
pub(super) fn object(number: usize) -> u32 {
    number as u32 + 1
}

/// A texture's surface locked (`draw_calls::texture_store::lock_texture`,
/// `gfx::upload_texture_picture`): the pixels' address and the pitch put into
/// the surface description at `description`; false for a surface with no memory. The pixels are
/// the level's own, so there is nothing to unlock.
pub fn lock_surface(surface: u32, description: &crate::gfx::upload::SurfaceDesc) -> bool {
    let number = surface.wrapping_sub(1) as usize;
    // The texture is to be written: the noted drawing that reads it first (only then:
    // the mud's, the map's and the HUD's textures are locked every frame).
    let pixels = LEVELS_MEMORY
        .lock()
        .unwrap()
        .get(number)
        .and_then(|l| l.as_ref())
        .map(|l| l.id);
    if pixels.is_none_or(reads_texture) {
        flush();
    }
    if let Some(pixels) = pixels {
        crate::render::texture_written(pixels);
    }
    if let Some(system) = system_texture_of(number) {
        crate::render::mirror::written(system);
    }
    let mut memory = LEVELS_MEMORY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match memory.get_mut(number).and_then(|l| l.as_mut()) {
        Some(level) => {
            description
                .pixels
                .set(crate::gfx::locked_pixels::level(number));
            description.pitch.set(level.pitch);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surfaces_system_texture() {
        assert_eq!(system_texture_of(surface_number(0, 5, 0)), Some(5));
        assert_eq!(
            system_texture_of(surface_number(0, MOST - 1, LEVELS - 1)),
            Some(MOST - 1)
        );
        assert_eq!(system_texture_of(surface_number(1, 5, 0)), None);
    }
}
