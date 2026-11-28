//! The mirror's picture: the screen copied into a system texture.

use super::MOST;
use super::formats::{format_at, record_at};
use super::levels::{LEVELS_MEMORY, surface_number};
use crate::draw_calls::fans::noted::{flush, screen};
use crate::draw_calls::handles::draw_surface;

/// The screen into system texture `number`'s first level, as DirectDraw's `Blt` without
/// rectangles does it: stretched to the texture's size, each texel the screen's pixel at
/// its place scaled (nearest), in the texture's format (its alpha full). For
/// `draw_calls::texture_store::copy_screen_to_texture` (the mirror's picture).
///
/// `destination` is the system texture the game copies the picture into next
/// (`race::frame_views`). When the card holds the frame and the picture goes through both
/// textures as it is (`rc2k_core::gfx::mirror_picture::is_plain_copy`), the card keeps it
/// (`render::mirror`): the textures' pixels are left as they were, and the game's copy and load
/// of them are left out.
pub fn copy_screen_to_system_texture(
    number: u32,
    destination: u32,
    figures: &crate::memory::session::Screen,
) {
    flush();
    let Some(screen) = screen(figures) else {
        return;
    };
    let record = (number < MOST).then(|| record_at(0, number).get());
    let wanted = record
        .filter(|r| r.format != 0 && r.width != 0 && r.height != 0)
        .map(|r| (r.width, r.height));
    let kept = match wanted {
        Some(size) if picture_stays_plain(number, destination, figures) => {
            crate::render::mirror::capture(&screen, size, destination)
        }
        _ => crate::render::mirror::leave_to_game(),
    };
    if kept {
        return;
    }
    // The texture's pixels from the screen: the GPU's frame stretched to the texture's size on
    // the card when it can (only those pixels come back), else the frame brought back whole
    // into the canvas and read from there.
    let stretched = wanted.and_then(|size| crate::render::stretched_frame(&screen, size));
    if stretched.is_none() {
        crate::render::bring_back(&screen);
    }
    let Some(record) = record else {
        return;
    };
    if record.format == 0 || record.width == 0 || record.height == 0 {
        return;
    }
    let format = format_at(record.format);
    let bytes = format.bytes_per_pixel as usize;
    let masks = format.format.masks;
    let memory = LEVELS_MEMORY.lock().unwrap();
    let Some(level) = memory
        .get(surface_number(0, number, 0))
        .and_then(|l| l.as_ref())
    else {
        return;
    };
    let (w, h) = (record.width as usize, record.height as usize);
    // A component (0 .. 255) into a mask's place.
    let put = |c: u32, mask: u32| -> u32 {
        if mask == 0 {
            return 0;
        }
        let shift = mask.trailing_zeros();
        let most = mask >> shift;
        ((c * most + 127) / 255) << shift
    };
    let rows = crate::gfx::rows::Rows::new(
        draw_surface().present_pixels.get(),
        screen.pitch as u32,
        screen.height as u32,
    );
    for y in 0..h {
        let sy = y * screen.height / h;
        let what = "the screen's row";
        // A row of the screen's pixels, unless the card has stretched them already.
        let row = if stretched.is_some() {
            Vec::new()
        } else {
            rows.read(sy as u32, 0, screen.width * 4, what)
                .unwrap_or_else(|e| crate::fatal::raise::end(what, e))
        };
        for x in 0..w {
            let p = match &stretched {
                Some(picture) => picture[y * w + x],
                None => {
                    let sx = x * screen.width / w;
                    u32::from_le_bytes(row[sx * 4..sx * 4 + 4].try_into().unwrap())
                }
            };
            let (red, green, blue) = (p >> 16 & 0xFF, p >> 8 & 0xFF, p & 0xFF);
            let texel = put(blue, masks[0]) | put(green, masks[1]) | put(red, masks[2]) | masks[3];
            let at = y * level.pitch as usize + x * bytes;
            // A texel past the level's end is left out.
            if at + bytes <= level.pixels.len() {
                let _ = level.pixels.write_at(
                    at as u32,
                    &texel.to_le_bytes()[..bytes.min(4)],
                    "the texture's texel",
                );
            }
        }
    }
}

/// Whether the mirror's picture, taken into system texture `number` and copied into `destination`,
/// comes out as the frame's pixels with a full alpha, and the two textures are of one size (the
/// game's copy then covers the whole picture): the card can keep it.
fn picture_stays_plain(
    number: u32,
    destination: u32,
    figures: &crate::memory::session::Screen,
) -> bool {
    if number >= MOST || destination >= MOST {
        return false;
    }
    let (source, copy) = (record_at(0, number).get(), record_at(0, destination).get());
    if source.format == 0
        || copy.format == 0
        || (source.width, source.height) != (copy.width, copy.height)
    {
        return false;
    }
    let (source, copy) = (format_at(source.format), format_at(copy.format));
    rc2k_core::gfx::mirror_picture::is_plain_copy(
        &crate::gfx::pixel_format::format_of(figures),
        (&source.format, source.bytes_per_pixel),
        (&copy.format, copy.bytes_per_pixel),
    )
}
