//! The texture formats: the four descriptions a device would have found, and the lookup of a
//! record's format.

use crate::draw_calls::handles::textures;
use crate::gfx::texture_upload::TextureFormat;

/// The four formats described, and every texture kind given the
/// 32-bit one (the 16-bit formats were a 16-bit screen's kinds; they stay as formats a
/// texture's data may have).
pub fn describe_texture_formats(gfx: &crate::gfx::owner::Gfx) {
    // (bits, masks blue, green, red, alpha)
    let formats: [(u32, [u32; 4]); 4] = [
        (16, [0x001F, 0x03E0, 0x7C00, 0]),
        (16, [0x001F, 0x03E0, 0x7C00, 0x8000]),
        (16, [0x000F, 0x00F0, 0x0F00, 0xF000]),
        (32, [0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000]),
    ];
    for (cell, (format_bits, masks)) in gfx.card.texture_tables.descriptions.iter().zip(formats) {
        let (layout, number) =
            crate::gfx::describe_format::describe_masks(&gfx.pixel.formats, masks);
        cell.set(crate::gfx::texture_upload::TextureFormat {
            found: 1,
            bytes_per_pixel: format_bits / 8,
            format: rc2k_core::gfx::pixels::PixelFormat { layout, masks },
            number,
            // DirectDraw's pixel format: size, flags (RGB, with alpha), four-CC, bits, the
            // masks red, green, blue, alpha.
            dd: [
                0x20,
                if masks[3] == 0 { 0x40 } else { 0x41 },
                0,
                format_bits,
                masks[2],
                masks[1],
                masks[0],
                masks[3],
            ],
        });
    }
    // By handle (`texture_upload::FORMAT_TAG`).
    let at = |n: usize| crate::gfx::texture_upload::FORMAT_TAG | n as u32;
    for kind in &gfx.card.texture_tables.kinds[1..4] {
        kind.set(at(3));
    }
}

/// A record of a pool (0 system, 1 video).
pub(crate) fn record_at(
    pool: usize,
    number: u32,
) -> &'static crate::gfx::texture_upload::RecordCell {
    &textures().pool(pool).records[number as usize]
}

/// The texture format a record's or a kind's handle names. The textures are made with kinds 2 .. 4
/// only (`allocate_textures`' callers), whose entries are always handles
/// (`describe_texture_formats`, the first values), and a record's format is one of those or 0,
/// which the fans and the screen's copy test first. One that names none ends the program.
pub(crate) fn format_at(format: u32) -> TextureFormat {
    match textures().description(format) {
        Some(d) => d.get(),
        None => crate::fatal::raise::end(
            "a texture format",
            crate::errors::BadInput("a texture format's handle that names none"),
        ),
    }
}
