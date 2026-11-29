//! The texture formats: the 32-bit description, and the lookup of a record's format.

use crate::draw_calls::handles::descriptions;
use crate::gfx::texture_upload::{ARGB_DESCRIPTION, TextureFormat, description_of};

/// The 32-bit format's description filled in. Every texture kind names it (`Textures::new`), and
/// the screen's own description is the one `shell::screen` fills.
pub fn describe_texture_formats(gfx: &crate::gfx::owner::Gfx) {
    let masks = [0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000];
    let (layout, number) = crate::gfx::describe_format::describe_masks(&gfx.pixel.formats, masks);
    gfx.card.texture_tables.descriptions[ARGB_DESCRIPTION].set(
        crate::gfx::texture_upload::TextureFormat {
            found: 1,
            bytes_per_pixel: 4,
            format: rc2k_core::gfx::pixels::PixelFormat { layout, masks },
            number,
        },
    );
}

/// The texture format a record's or a kind's handle names. The textures are made with kinds 2 .. 4
/// only (`allocate_textures`' callers), whose entries are always handles of 32-bit
/// descriptions (`Textures::new`), and a record's format is one of those or 0,
/// which the fans and the screen's copy test first. One that names none ends the program.
pub(crate) fn format_at(format: u32) -> TextureFormat {
    match description_of(descriptions(), format) {
        Some(d) => d.get(),
        None => crate::fatal::raise::end(
            "a texture format",
            crate::errors::BadInput("a texture format's handle that names none"),
        ),
    }
}
