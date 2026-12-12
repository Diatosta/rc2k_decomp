//! How wide a mod's text is when the game draws it: the game's fonts measured on the program's
//! side of the game (a program's calls run on a worker thread, the fonts live on the game's), so
//! a program can size what lies behind its text to the text itself, in any language.
//!
//! The game hands over a snapshot of its fonts (`TextFonts`) when it draws; the width is the one
//! the drawing would give (`strings::text::measure`: spacing, moves and kerning included), as a
//! share of the line's height so it holds at any size.

use super::text::{FONTS, GameFont, font_bytes};
use crate::Invalid;
use crate::strings::bytes::Offset;
use crate::strings::text::{Canvas, Font, FontMode, KERNING_ROWS, Kerning, measure};
use rc2k_program::limits::MAX_DRAW_TEXT_CHARS;
use std::sync::{Arc, Mutex, PoisonError};

/// One game font as measuring needs it: its object and its glyph table.
#[derive(Clone)]
pub struct FontMetrics {
    font: Font,
    /// The bytes the glyph table is in, and where the table starts in them.
    bytes: Arc<Vec<u8>>,
    table_at: usize,
}

/// A canvas that draws nothing: measuring only needs the kerning outline.
struct Blank(Kerning);

impl Canvas for Blank {
    type Error = Invalid;
    fn kerning(&mut self) -> &mut Kerning {
        &mut self.0
    }
    fn blit(&mut self, _: &Font, _: u32, _: i32, _: i32) -> Result<(), Invalid> {
        Ok(())
    }
}

impl FontMetrics {
    pub fn new(font: Font, bytes: Arc<Vec<u8>>, table_at: usize) -> Self {
        Self {
            font,
            bytes,
            table_at,
        }
    }

    /// Whether two are the same font: the object and the very bytes of the table.
    pub fn same(&self, other: &FontMetrics) -> bool {
        self.font == other.font
            && self.table_at == other.table_at
            && Arc::ptr_eq(&self.bytes, &other.bytes)
    }

    /// The width of `text` (bytes as the font draws them) as thousandths of the line's height;
    /// none for a font with no line height or a table the text reaches past.
    pub fn thousandths(&self, text: &[u8]) -> Option<u32> {
        let line = u64::try_from(self.font.line_height)
            .ok()
            .filter(|l| *l > 0)?;
        let mut font = Font {
            mode: FontMode::Measure,
            ..self.font
        };
        let mut nul = text.to_vec();
        nul.push(0);
        let glyphs = Offset {
            bytes: &*self.bytes,
            start: self.table_at,
        };
        let mut canvas = Blank([0; KERNING_ROWS * 2]);
        let measured = measure(&mut font, &nul[..], &glyphs, 0, &mut canvas).ok()?;
        let width = u64::from(measured.width);
        u32::try_from((width * 1000 + line / 2) / line).ok()
    }
}

/// The fonts a program may name, as the game has them now.
#[derive(Clone)]
pub struct TextFonts {
    fonts: [FontMetrics; FONTS as usize],
}

impl TextFonts {
    pub fn new(fonts: [FontMetrics; FONTS as usize]) -> Self {
        Self { fonts }
    }

    pub fn same(&self, other: &TextFonts) -> bool {
        self.fonts.iter().zip(&other.fonts).all(|(a, b)| a.same(b))
    }

    /// The width of `text` in the font a draw list names by `number`, as thousandths of the line's
    /// height: what the game draws, so a letter the fonts have not is measured as the `?` it is
    /// drawn as. Refused: a text longer than a drawn text may be, a font that is not one.
    pub fn thousandths(&self, number: u8, text: &str) -> Option<u32> {
        GameFont::of_number(number)?;
        if text.chars().count() > MAX_DRAW_TEXT_CHARS {
            return None;
        }
        self.fonts[usize::from(number)].thousandths(&font_bytes(text))
    }
}

static CURRENT: Mutex<Option<Arc<TextFonts>>> = Mutex::new(None);

/// The game's fonts now, set by the game's thread when it can measure them (and kept until it
/// sets them again).
pub fn set_fonts(fonts: Arc<TextFonts>) {
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some(fonts);
}

/// The fonts the game last set; none before it has any.
pub fn fonts() -> Option<Arc<TextFonts>> {
    CURRENT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Glyph records without bitmap rows: the advance is the width byte.
    fn table(widths: &[u8]) -> Vec<u8> {
        let base = widths.len() * 4;
        let mut out: Vec<u8> = (0..widths.len())
            .flat_map(|i| ((base + i * 4) as u32).to_le_bytes())
            .collect();
        for &w in widths {
            out.extend_from_slice(&[0, 0, w, 0]);
        }
        out
    }

    fn metrics(at: usize) -> FontMetrics {
        let mut bytes = vec![0xEE; at];
        bytes.extend(table(&[5, 6, 7]));
        FontMetrics::new(
            Font {
                first_char: b'A',
                last_char: b'C',
                spacing: 1,
                line_height: 10,
                ..Font::default()
            },
            Arc::new(bytes),
            at,
        )
    }

    #[test]
    fn a_width_is_the_drawn_one_as_a_share_of_the_line_height() {
        let m = metrics(0);
        // "AB" is 5 + 1 + 6 = 12 pixels in a line of 10: 1200 thousandths.
        assert_eq!(m.thousandths(b"AB"), Some(1200));
        assert_eq!(m.thousandths(b"ABC"), Some(2000));
        // A wider text is wider: the panel sized from the widest text holds the others.
        assert!(m.thousandths(b"ABC") > m.thousandths(b"AB"));
        // The table may start anywhere in its bytes.
        assert_eq!(metrics(24).thousandths(b"ABC"), Some(2000));
    }

    #[test]
    fn no_line_height_or_a_cut_table_has_no_width() {
        let mut m = metrics(0);
        m.font.line_height = 0;
        assert_eq!(m.thousandths(b"A"), None);
        let mut m = metrics(0);
        m.bytes = Arc::new(m.bytes[..14].to_vec());
        assert_eq!(m.thousandths(b"A"), None);
    }

    #[test]
    fn the_fonts_are_named_by_the_draw_lists_numbers_and_texts_are_drawn_ones() {
        let fonts = TextFonts::new([metrics(0), metrics(0)]);
        // Lower case is drawn as the capital; what the fonts have not as a `?`, which is no glyph
        // here (past the last character: it is skipped, not measured).
        assert_eq!(fonts.thousandths(0, "ab"), Some(1200));
        assert_eq!(fonts.thousandths(1, "AB"), Some(1200));
        assert_eq!(fonts.thousandths(FONTS, "AB"), None);
        assert_eq!(
            fonts.thousandths(0, &"A".repeat(MAX_DRAW_TEXT_CHARS + 1)),
            None
        );
        assert!(fonts.same(&fonts.clone()));
        assert!(!fonts.same(&TextFonts::new([metrics(0), metrics(0)])));
    }

    #[test]
    fn the_fonts_are_kept_for_the_programs_threads() {
        let set = Arc::new(TextFonts::new([metrics(0), metrics(0)]));
        set_fonts(set.clone());
        assert!(fonts().unwrap().same(&set));
    }
}
