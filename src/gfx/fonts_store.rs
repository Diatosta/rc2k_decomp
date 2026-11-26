//! The game's font objects, their palettes and glyph tables (`gfx::build_fonts`,
//! `gfx::build_game_fonts`, the screens that draw text) typed: the menus' four fonts and their
//! palette and glyph-table pointers, the palette sheet, and the race's six fonts. A font is the
//! 0x20-byte object `rc2k_core::strings::text::Font` describes, held in a `Shared` cell.
//! The four menu fonts' palette and glyph table are the jade font's places in
//! `gfx::glyph_store` (`JADE_COLOUR`, `JADE`), converted once when the block is built.

use crate::gfx::typefaces::FontObject;
use std::cell::Cell;

use rc2k_core::strings::text::Font;

/// The fonts, their palettes and glyph tables.
pub struct FontBlock {
    /// The four fonts the menus and the race's text use (the third is the race's,
    /// `race::frame_text`).
    pub menu_fonts: [FontObject; 4],
    /// The font palettes (a pointer; `gfx::build_fonts`).
    pub palettes: Cell<u32>,
    /// The 27-pixel font's glyph table.
    pub font27_glyphs: Cell<u32>,
    /// The 23-pixel font's.
    pub font23_glyphs: Cell<u32>,
    /// The 21-pixel font's.
    pub font21_glyphs: Cell<u32>,
    /// The 13-pixel font's.
    pub font13_glyphs: Cell<u32>,
    /// The palette sheet's 256 dwords.
    pub palette_sheet: [Cell<u32>; 256],
    /// The game's six fonts (`gfx::build_game_fonts`): the tyre change's and the name plates'
    /// texts.
    pub game_fonts: [FontObject; 6],
}

/// The modes of the menus' four fonts: the rest of their fields are the jade font's.
const MENU_FONT_MODES: [u8; 4] = [
    rc2k_core::strings::text::MODE_MEASURE,
    rc2k_core::strings::text::MODE_AT_X,
    rc2k_core::strings::text::MODE_RIGHT,
    rc2k_core::strings::text::MODE_CENTRE,
];

/// The modes of the game's six fonts (three modes, twice).
const GAME_FONT_MODES: [u8; 6] = [
    rc2k_core::strings::text::MODE_AT_X,
    rc2k_core::strings::text::MODE_RIGHT,
    rc2k_core::strings::text::MODE_CENTRE,
    rc2k_core::strings::text::MODE_AT_X,
    rc2k_core::strings::text::MODE_RIGHT,
    rc2k_core::strings::text::MODE_CENTRE,
];

/// A menu font: the jade font's palette and glyph table, in `mode`.
const fn menu_font(mode: u8) -> FontObject {
    FontObject::from_font(Font {
        first_char: 0x20,
        last_char: 0x80,
        mode,
        flags: 0,
        spacing: 1,
        line_height: 9,
        y_offset: 0,
        extended_spacing: 6,
        palette: crate::gfx::glyph_store::JADE_COLOUR,
        glyph_table: crate::gfx::glyph_store::JADE,
        box_width: 0,
    })
}

/// A game font in `mode`: 25 pixels a line, no palette or glyph table until `build_game_fonts`
/// sets them.
const fn game_font(mode: u8) -> FontObject {
    FontObject::from_font(Font {
        first_char: 0x20,
        last_char: 0xff,
        mode,
        flags: rc2k_core::strings::text::FLAG_KERNING,
        spacing: 0,
        line_height: 25,
        y_offset: 0,
        extended_spacing: 6,
        palette: 0,
        glyph_table: 0,
        box_width: 0,
    })
}

impl FontBlock {
    pub const fn new() -> Self {
        let mut menu_fonts = [const { menu_font(0) }; 4];
        let mut n = 0;
        while n < menu_fonts.len() {
            menu_fonts[n] = menu_font(MENU_FONT_MODES[n]);
            n += 1;
        }
        let mut game_fonts = [const { game_font(0) }; 6];
        let mut n = 0;
        while n < game_fonts.len() {
            game_fonts[n] = game_font(GAME_FONT_MODES[n]);
            n += 1;
        }
        FontBlock {
            menu_fonts,
            palettes: Cell::new(0),
            font27_glyphs: Cell::new(0),
            font23_glyphs: Cell::new(0),
            font21_glyphs: Cell::new(0),
            font13_glyphs: Cell::new(0),
            palette_sheet: [const { Cell::new(0) }; 256],
            game_fonts,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ten fonts' whole records, as a checksum: a wrong figure shows here.
    #[test]
    fn the_fonts_keep_the_bytes_of_the_image() {
        let block = FontBlock::new();
        let mut bytes = Vec::new();
        for object in block.menu_fonts.iter().chain(&block.game_fonts) {
            let font = object.get();
            bytes.extend([font.first_char, font.last_char, font.mode, font.flags]);
            for word in [
                font.spacing,
                font.line_height,
                font.y_offset,
                font.extended_spacing,
            ] {
                bytes.extend(word.to_le_bytes());
            }
            for word in [font.palette, font.glyph_table, font.box_width] {
                bytes.extend(word.to_le_bytes());
            }
        }
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in &bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
        assert_eq!(bytes.len(), 10 * 0x20);
        assert_eq!(hash, 0x3b51_c7bc_da68_e7c4);
    }

    #[test]
    fn menu_fonts_keep_the_images_numbers() {
        // The jade font's places in the glyph store.
        for n in 0..4 {
            let font = crate::test_support::own::gfx().fonts.font_block.menu_fonts[n].get();
            assert_eq!(
                (font.palette, font.glyph_table),
                (
                    crate::gfx::glyph_store::JADE_COLOUR,
                    crate::gfx::glyph_store::JADE
                )
            );
        }
    }
}
