//! The screen mode's choice and the draw surface's description (what `gfx::try_screen_mode` leaves
//! of the mode chosen, `platform` presents, the race's drawing code writes pixels through).
//! The draw surface's numbers are atomic (a static of the Direct3D layer holds it); the mode
//! choice is plain cells.

use crate::memory::session::SharedWord;
use std::cell::Cell;

/// The screen mode chosen.
pub struct ScreenMode {
    /// The flags of the screen mode in use.
    pub mode_flags: Cell<u32>,
    /// The menus' screen mode.
    pub menu_mode: Cell<u32>,
    /// The race's screen mode.
    pub race_mode: Cell<u32>,
}

impl ScreenMode {
    pub const fn new() -> Self {
        ScreenMode {
            mode_flags: Cell::new(0),
            menu_mode: Cell::new(0),
            race_mode: Cell::new(0),
        }
    }
}

/// The surface the screen is drawn on.
pub struct DrawSurface {
    /// The presented picture's row pitch (`platform`).
    pub present_pitch: SharedWord,
    /// The presented picture's pixels.
    pub present_pixels: SharedWord,
    /// The bytes after a row.
    pub present_gap: SharedWord,
    /// The frames presented.
    pub frames: SharedWord,
    /// The surface's left.
    pub x: SharedWord,
    /// Its top.
    pub y: SharedWord,
    /// Its width.
    pub width: SharedWord,
    /// Its height (rows).
    pub height: SharedWord,
    /// Bits a pixel.
    pub bits_per_pixel: SharedWord,
    /// Bytes a pixel.
    pub bytes_per_pixel: SharedWord,
    /// Bytes a row.
    pub row_bytes: SharedWord,
    /// Dwords a row.
    pub row_dwords: SharedWord,
    /// The pixel format record, by handle (`gfx::pixel_format::layout`).
    pub format: SharedWord,
    /// The row pitch.
    pub pitch: SharedWord,
    /// The pixels (a pointer).
    pub pixels: SharedWord,
    /// The bytes after a row's pixels.
    pub row_gap: SharedWord,
}

impl DrawSurface {
    /// The surface.
    pub const fn new() -> Self {
        DrawSurface {
            present_pitch: SharedWord::new(0x0),
            present_pixels: SharedWord::new(0x0),
            present_gap: SharedWord::new(0x0),
            frames: SharedWord::new(0x0),
            x: SharedWord::new(0x0),
            y: SharedWord::new(0x0),
            width: SharedWord::new(0x0),
            height: SharedWord::new(0x0),
            bits_per_pixel: SharedWord::new(0x0),
            bytes_per_pixel: SharedWord::new(0x0),
            row_bytes: SharedWord::new(0x0),
            row_dwords: SharedWord::new(0x0),
            format: SharedWord::new(crate::gfx::pixel_format::SCREEN_FORMAT),
            pitch: SharedWord::new(0x0),
            pixels: SharedWord::new(0x0),
            row_gap: SharedWord::new(0x0),
        }
    }
}
