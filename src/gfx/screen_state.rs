//! The screen mode's choice and the draw surface's description (what `gfx::try_screen_mode` leaves
//! of the mode chosen, `platform` presents, the race's drawing code writes pixels through).
//! Both are plain cells: only the game's thread reaches them (the presented picture's place, which
//! the drawing threads read, is `draw_calls::handles::PresentedFrame`).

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
    /// The bytes after a row.
    pub present_gap: Cell<u32>,
    /// The frames presented.
    pub frames: Cell<u32>,
    /// The surface's left.
    pub x: Cell<u32>,
    /// Its top.
    pub y: Cell<u32>,
    /// Its width.
    pub width: Cell<u32>,
    /// Its height (rows).
    pub height: Cell<u32>,
    /// Bits a pixel.
    pub bits_per_pixel: Cell<u32>,
    /// Bytes a pixel.
    pub bytes_per_pixel: Cell<u32>,
    /// Bytes a row.
    pub row_bytes: Cell<u32>,
    /// Dwords a row.
    pub row_dwords: Cell<u32>,
    /// The pixel format record, by handle (`gfx::pixel_format::layout`).
    pub format: Cell<u32>,
    /// The row pitch.
    pub pitch: Cell<u32>,
    /// The pixels (a pointer).
    pub pixels: Cell<u32>,
    /// The bytes after a row's pixels.
    pub row_gap: Cell<u32>,
}

impl DrawSurface {
    /// The surface.
    pub const fn new() -> Self {
        DrawSurface {
            present_gap: Cell::new(0x0),
            frames: Cell::new(0x0),
            x: Cell::new(0x0),
            y: Cell::new(0x0),
            width: Cell::new(0x0),
            height: Cell::new(0x0),
            bits_per_pixel: Cell::new(0x0),
            bytes_per_pixel: Cell::new(0x0),
            row_bytes: Cell::new(0x0),
            row_dwords: Cell::new(0x0),
            format: Cell::new(crate::gfx::pixel_format::SCREEN_FORMAT),
            pitch: Cell::new(0x0),
            pixels: Cell::new(0x0),
            row_gap: Cell::new(0x0),
        }
    }
}
