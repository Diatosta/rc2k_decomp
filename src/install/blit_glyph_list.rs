//! Blits a list of glyph records (16 bytes each: dx, dy, glyph, palette), each at
//! (dx + x, dy + y) with its palette (`gfx::blit_glyph`). The copy-progress frame (the install
//! bar) draws with it. Refused: an empty list.

use crate::errors::Refused;
use crate::install::vars::{GlyphPalette, GlyphRecord};
use rc2k_core::install::layout;

/// The records of `table` blitted at (x, y) on, from the glyph table `glyphs`. An empty table
/// is refused.
pub(super) fn blit_glyph_list(
    table: &[GlyphRecord],
    x: u32,
    y: u32,
    glyphs: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    for (record, _) in table.iter().zip(layout::list_records(table.len() as u32)?) {
        let (x, y) = layout::list_place(record.dx, record.dy, x, y);
        crate::gfx::blit_glyph::blit_glyph_on_surface(
            record.glyph,
            glyphs,
            x as i32,
            y as i32,
            Some(palette_place(record.palette)),
            gfx,
        )?;
    }
    Ok(())
}

/// The palette's place in the glyph store.
fn palette_place(palette: GlyphPalette) -> u32 {
    match palette {
        GlyphPalette::Blended => crate::gfx::glyph_store::BLENDED_PLACE,
    }
}
