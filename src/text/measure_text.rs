//! Runs `draw_text` with the font's two result fields zeroed first, and returns them. With a font
//! in measure mode nothing is drawn, the font's `palette` counts the lines and its `box_width` is
//! the width of the widest one. The y passed on is the font's `line_height`. Any other font would
//! draw, with a null palette: kept as it is.

use crate::errors::Refused;
use crate::gfx::glyph_store;
use crate::gfx::typefaces::FontRef;
use crate::text::draw_text::{Adapt, Canvas, Outcome, refusal};
use crate::text::font::Font;
use rc2k_core::strings::bytes::Bytes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measured {
    pub outcome: Outcome,
    /// The font's `palette` afterwards: the number of lines, in measure mode.
    pub lines: u32,
    /// The font's `box_width` afterwards: the widest line, in measure mode.
    pub width: u32,
}

/// `font` is updated as `draw_text` updates it.
pub fn measure_text(
    font: &mut Font,
    text: &(impl Bytes + ?Sized),
    x: i32,
    canvas: &mut dyn Canvas,
) -> Result<Measured, Refused> {
    let glyphs = glyph_store::bytes(canvas.fonts(), font.glyph_table, "a font's glyph table")?;
    let m = refusal(rc2k_core::strings::text::measure(
        font,
        text,
        &glyphs,
        x,
        &mut Adapt::new(canvas),
    ))?;
    Ok(Measured {
        outcome: Outcome {
            too_wide: m.outcome.too_wide,
            x: m.outcome.x,
            y: m.outcome.y,
        },
        lines: m.lines,
        width: m.width,
    })
}

/// The font `font`, refused unless it only measures (`FontMode::Measure`): then a measured width does
/// not depend on the x the measuring starts from, so callers measure from 0. A font in another mode
/// would draw the text.
pub fn only_measures(
    font: crate::gfx::typefaces::FontId,
    typefaces: &'static crate::gfx::typefaces::FontObjects,
) -> Result<FontRef, crate::errors::BadInput> {
    if font.object(typefaces).get().mode != rc2k_core::strings::text::FontMode::Measure {
        return Err(crate::errors::BadInput("a measuring font that draws"));
    }
    Ok(font.into())
}

/// With the font named by its handle: the object is only written if the canvas
/// keeps font changes.
pub fn measure_text_at(
    font: impl Into<FontRef>,
    text: &(impl Bytes + ?Sized),
    x: i32,
    canvas: &mut dyn Canvas,
) -> Result<Measured, Refused> {
    let font = font.into().object(canvas.typefaces());
    let mut copy = font.get();
    let measured = measure_text(&mut copy, text, x, canvas)?;
    if canvas.keeps_font_changes() {
        font.set(copy);
    }
    Ok(measured)
}

/// `bytes` (no NUL) measured in `font` as the page would draw them, in pixels, without drawing;
/// 0 when the font cannot measure.
pub fn text_width(font: impl Into<FontRef>, bytes: &[u8], canvas: &mut dyn Canvas) -> i32 {
    let mut copy = font.into().object(canvas.typefaces()).get();
    copy.mode = rc2k_core::strings::text::FontMode::Measure;
    let mut nul = bytes.to_vec();
    nul.push(0);
    measure_text(&mut copy, &nul[..], 0, canvas).map_or(0, |m| m.width as i32)
}
