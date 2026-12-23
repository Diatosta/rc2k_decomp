//! The frame of `menu::net_screens::show_message`: the background with the message drawn.

use crate::errors::Refused;
use crate::menu::net_screens::screen_calls::{copy_picture, draw_string, lock_surface};

pub const FONT_B: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::CAPTION_B;

/// A frame with one string: locked, the background, the string, unlocked, shown; nothing if
/// the lock fails.
fn string_frame(
    o: crate::owners::Owners<'static>,
    id: u32,
    font: crate::gfx::typefaces::FontId,
    x: u32,
    y: u32,
) -> Result<(), Refused> {
    let Some(locked) = lock_surface(o.gfx, o.system) else {
        return Ok(());
    };
    string_frame_locked(o, locked, id, font, x, y)
}

/// `string_frame` after the lock.
pub(super) fn string_frame_locked(
    o: crate::owners::Owners<'static>,
    locked: crate::gfx::with_locked_surface::LockedSurface<'_>,
    id: u32,
    font: crate::gfx::typefaces::FontId,
    x: u32,
    y: u32,
) -> Result<(), Refused> {
    let (gfx, system) = (o.gfx, o.system);
    copy_picture(gfx, system)?;
    draw_string(o.string_owners(), id, font, x, y, gfx)?;
    drop(locked);
    crate::shell::frame::show_frame_now(o);
    Ok(())
}
/// Where the messages are centred: across and down the 800 x 600 screen.
const MESSAGE_X: i32 = 0x190;
const MESSAGE_Y: i32 = 0x12C;
/// The widest line of a text, in pixels: the screen's width less a margin on each side.
const TEXT_WIDTH_MOST: i32 = 760;

/// A frame with a text built by the caller where the messages are, centred as they are. A text
/// wider than the screen is broken at spaces into lines, the block kept centred down the screen.
pub(crate) fn text_frame(o: crate::owners::Owners<'static>, text: &[u8]) -> Result<(), Refused> {
    let Some(locked) = lock_surface(o.gfx, o.system) else {
        return Ok(());
    };
    copy_picture(o.gfx, o.system)?;
    let mut canvas = crate::text::draw_text::GameCanvas::new(o.gfx);
    let (wrapped, lines) = wrapped_text(text, &mut canvas);
    let line_height = FONT_B
        .object(crate::text::draw_text::Canvas::typefaces(&canvas))
        .get()
        .line_height;
    let y = MESSAGE_Y - (lines - 1) * line_height / 2;
    let shown = crate::menu::net_screens::screen_calls::store_text(o.strings, wrapped)?;
    crate::text::draw_text::draw_text_at(FONT_B, &shown, MESSAGE_X, y, &mut canvas)?;
    drop(locked);
    crate::shell::frame::show_frame_now(o);
    Ok(())
}

pub(super) fn message_frame(
    o: crate::owners::Owners<'static>,
    message: u32,
) -> Result<(), Refused> {
    string_frame(o, message, FONT_B, MESSAGE_X as u32, MESSAGE_Y as u32)
}

/// `text` (the game's one-byte encoding) broken into lines no wider than `TEXT_WIDTH_MOST` in
/// `FONT_B`, joined by new-line bytes, and the number of lines.
fn wrapped_text(text: &[u8], canvas: &mut dyn crate::text::draw_text::Canvas) -> (Vec<u8>, i32) {
    // Each byte is carried as the char of the same number, so the bytes come back unchanged.
    let chars: String = text.iter().map(|&b| char::from(b)).collect();
    let bytes_of = |s: &str| s.chars().map(|c| c as u8).collect::<Vec<u8>>();
    let canvas = std::cell::RefCell::new(canvas);
    let lines = rc2k_core::fatal::wrap_lines(&chars, TEXT_WIDTH_MOST, &|s| {
        crate::text::measure_text::text_width(FONT_B, &bytes_of(s), *canvas.borrow_mut())
    });
    let count = lines.len().max(1) as i32;
    (bytes_of(&lines.join("\n")), count)
}
