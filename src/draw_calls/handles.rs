//! What the drawing threads and the platform's callbacks reach of the graphics owner: they have no
//! owner to ask, so the owner hands over, once, the few tables they read. Everything else of the
//! owner's tables is the game's thread's alone.

use crate::gfx::texture_upload::{FormatCell, RecordCell, TEXTURES};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Where the presented picture lies: set by the game's thread (`shell::screen`), read by the
/// drawing threads while the game's thread waits.
pub struct PresentedFrame {
    pixels: AtomicU32,
    pitch: AtomicU32,
}

impl PresentedFrame {
    pub const fn new() -> Self {
        Self {
            pixels: AtomicU32::new(0),
            pitch: AtomicU32::new(0),
        }
    }

    /// The picture's pixels, as a handle (`gfx::locked_pixels`).
    pub fn pixels(&self) -> u32 {
        self.pixels.load(Relaxed)
    }

    pub fn set_pixels(&self, pixels: u32) {
        self.pixels.store(pixels, Relaxed);
    }

    /// The picture's row pitch in bytes.
    pub fn pitch(&self) -> u32 {
        self.pitch.load(Relaxed)
    }

    pub fn set_pitch(&self, pitch: u32) {
        self.pitch.store(pitch, Relaxed);
    }
}

/// The records of one pool of textures.
type Records = [RecordCell; TEXTURES as usize];

/// The tables the drawing threads and the platform's callbacks read.
#[derive(Clone, Copy)]
pub struct Handles {
    /// The texture records: the system pool's, then the video pool's.
    records: [&'static Records; 2],
    /// The five pixel kinds' descriptions.
    descriptions: &'static [FormatCell; 5],
    /// Where the presented picture lies.
    presented: &'static PresentedFrame,
    /// The picture buffers the GPU draws a menu background from.
    pub pictures: &'static crate::gfx::picture::PictureBuffers,
}

impl Handles {
    /// The handles into `gfx`.
    pub fn of(gfx: &'static crate::gfx::owner::Gfx) -> Self {
        let tables = &gfx.card.texture_tables;
        Handles {
            records: [&tables.system.records, &tables.video.records],
            descriptions: &tables.descriptions,
            presented: &gfx.draw_calls.presented,
            pictures: &gfx.pictures.buffers,
        }
    }
}

static HANDLES: std::sync::OnceLock<Handles> = std::sync::OnceLock::new();

#[cfg(test)]
thread_local! {
    /// The handles of this test thread's own graphics owner.
    static TEST_HANDLES: std::cell::Cell<Option<Handles>> = const { std::cell::Cell::new(None) };
}

/// Hands the platform the graphics owner's tables, once, where the game starts.
pub fn set_handles(gfx: &'static crate::gfx::owner::Gfx) {
    let _ = HANDLES.set(Handles::of(gfx));
}

/// A test thread's graphics owner is the one its platform calls reach.
#[cfg(test)]
pub fn use_in_this_test(gfx: &'static crate::gfx::owner::Gfx) {
    TEST_HANDLES.with(|h| h.set(Some(Handles::of(gfx))));
    let _ = HANDLES.set(Handles::of(gfx));
}

/// The handles; the game has set them before anything draws.
pub(crate) fn handles() -> Handles {
    #[cfg(test)]
    if let Some(own) = TEST_HANDLES.with(std::cell::Cell::get) {
        return own;
    }
    *HANDLES
        .get()
        .expect("the platform's handles are set where the game starts")
}

/// Where the presented picture lies.
pub(crate) fn presented() -> &'static PresentedFrame {
    handles().presented
}

/// The record of texture `number` of a pool (0 system, 1 video).
pub(crate) fn record_at(pool: usize, number: u32) -> &'static RecordCell {
    &handles().records[pool][number as usize]
}

/// The pixel kinds' descriptions.
pub(crate) fn descriptions() -> &'static [FormatCell; 5] {
    handles().descriptions
}
