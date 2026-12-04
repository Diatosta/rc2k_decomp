//! The installer's frames off the pages: the two of `install::install_files`, given to
//! `screens::run_frame` as the frame callback (each runs twice so both buffers of the flip get
//! the frame), and the texts the other frames show.
//! - `install::progress_frame`: the bar's place filled, its width `copied * 0x190 / to_copy` (a
//!   `Progress`), the bar's glyphs clipped at that width, a percentage drawn on it;
//! - `install::copying_frame`: the backdrop, two texts and a frame;
//! - the `Caption`s: the copying frame's, the error and cancel messages, the removal frame's.
//!
//! Refuses (before anything) no files to copy, and a bar width past 32 bits.

use crate::errors::{BadInput, Refused};
use crate::gfx::typefaces::{FontId, fonts};
use crate::gfx::with_locked_surface::draw_locked;
use crate::install::installer::{copy_picture, draw_string, draw_text};
use crate::shell::frame::show_frame_now;

const FONT: FontId = fonts::HEADING_23;

/// A text a frame shows: a string, in a font, from a place.
#[derive(Clone, Copy)]
pub(super) struct Caption {
    string: u32,
    font: FontId,
    x: u32,
    y: u32,
}

impl Caption {
    const fn new(string: u32, font: FontId, x: u32, y: u32) -> Self {
        Self { string, font, x, y }
    }

    /// The caption drawn.
    pub(super) fn draw(
        self,
        so: crate::strings::append_string_by_id::StringOwners<'static>,
        gfx: &'static crate::gfx::owner::Gfx,
    ) -> Result<(), Refused> {
        draw_string(so, self.string, self.font, self.x, self.y, gfx)
    }
}

/// The captions' column.
const CAPTION_X: u32 = 0x1A9;

/// The copying frame's title and note.
const COPYING_TITLE: Caption = Caption::new(0xAF, fonts::TITLE, CAPTION_X, 0xAF);
const COPYING_NOTE: Caption = Caption::new(0xB0, fonts::CAPTION_A, CAPTION_X, 0xFA);

/// The error message, and the cancel message that follows it.
const ERROR_MESSAGE: Caption = Caption::new(0xB1, fonts::TITLE, CAPTION_X, 0x15E);
const CANCEL_BELOW_ERROR: Caption = Caption::new(0xB3, fonts::TITLE, CAPTION_X, 0x190);

/// The cancel message shown alone, at the error message's place.
pub(super) const CANCEL_MESSAGE: Caption = Caption {
    y: ERROR_MESSAGE.y,
    ..CANCEL_BELOW_ERROR
};

/// The error message and the cancel message below it.
pub(super) const ERROR_MESSAGES: [Caption; 2] = [ERROR_MESSAGE, CANCEL_BELOW_ERROR];

/// The removal frame's text.
pub(super) const REMOVING: Caption = Caption::new(0xBA, fonts::TITLE, CAPTION_X, 0x12C);

/// The progress bar's place (x, y, width, height) and the frame round it.
const BAR: [i32; 4] = [0xE0, 0x12B, 0x192, 0x1F];
const BAR_FRAME: [i32; 4] = [0xDF, 0x12A, 0x194, 0x21];

/// The colour of the bar's frame.
const FRAME_COLOUR: u32 = 0x2A;

/// A glyph of the bar's glyph table and where its top left goes on the screen: the bar's two
/// ends.
struct BarGlyph {
    glyph: u32,
    x: i32,
}

const BAR_GLYPHS: [BarGlyph; 2] = [
    BarGlyph { glyph: 0, x: 0xE1 },
    BarGlyph { glyph: 1, x: 0x1A9 },
];

/// The top of the bar's glyphs.
const BAR_GLYPH_Y: i32 = 0x12C;

/// How far the copying has come.
#[derive(Clone, Copy, Debug)]
pub(super) struct Progress {
    /// The files copied so far.
    pub copied: u32,
    /// The files to copy.
    pub to_copy: u32,
}

/// The bar's width, or the refusal of a count it cannot divide by.
fn bar_width(progress: Progress) -> Result<u32, Refused> {
    if progress.to_copy == 0 {
        return Err(BadInput("no files to copy: the original divides by 0").into());
    }
    let width = u64::from(progress.copied) * 0x190 / u64::from(progress.to_copy);
    u32::try_from(width)
        .map_err(|_| BadInput("a bar width past 32 bits: the original's div faults").into())
}

/// The progress frame; true when the last lock or show failed.
pub(super) fn progress_frame(
    o: crate::owners::Owners<'static>,
    progress: Progress,
) -> Result<bool, Refused> {
    let (install, strings, gfx, system) = (o.install, o.strings, o.gfx, o.system);
    let drawing = &gfx.drawing;
    let width = bar_width(progress)?;
    let mut failed = false;
    for _ in 0..2 {
        let drawn = draw_locked(gfx, system, || {
            crate::gfx::rect::fill_rect(
                BAR,
                0,
                crate::gfx::rect::Palette::Of(&gfx.fonts.blended_palette),
                gfx,
            )?;
            let x = BAR[0] as u32;
            let kept_clip: u32 = drawing.blit.clip.right.get();
            drawing
                .blit
                .clip
                .right
                .set(width.wrapping_add(x).wrapping_add(1));
            for end in &BAR_GLYPHS {
                crate::gfx::blit_glyph::blit_glyph_on_surface(
                    end.glyph,
                    install.run.bar_glyphs.get(),
                    end.x,
                    BAR_GLYPH_Y,
                    Some(crate::gfx::glyph_store::BLENDED_PLACE),
                    gfx,
                )?;
            }
            drawing.blit.clip.right.set(kept_clip);
            let mut text = crate::strings::append_percent::append_percent(width >> 2);
            text.push(0);
            strings
                .text
                .buffer
                .text
                .write_at(0, &text, "the text buffer")?;
            draw_text(
                FONT,
                &text,
                x.wrapping_add(0xC8),
                (BAR[1] as u32).wrapping_add(2),
                gfx,
            )?;
            Ok(())
        })?;
        if drawn.is_none() {
            failed = true;
            continue;
        }
        failed = !show_frame_now(o);
    }
    Ok(failed)
}

/// The copying frame; true when the last lock or show failed.
pub(super) fn copying_frame(o: crate::owners::Owners<'static>) -> Result<bool, Refused> {
    let (gfx, system) = (o.gfx, o.system);
    let mut failed = false;
    for _ in 0..2 {
        let drawn = draw_locked(gfx, system, || {
            copy_picture(gfx, system)?;
            COPYING_TITLE.draw(o.string_owners(), gfx)?;
            COPYING_NOTE.draw(o.string_owners(), gfx)?;
            crate::gfx::rect::frame_rect(
                BAR_FRAME,
                0,
                0,
                FRAME_COLOUR,
                crate::gfx::rect::Palette::Of(&gfx.fonts.blended_palette),
                gfx,
            );
            Ok(())
        })?;
        if drawn.is_none() {
            failed = true;
            continue;
        }
        failed = !show_frame_now(o);
    }
    Ok(failed)
}
