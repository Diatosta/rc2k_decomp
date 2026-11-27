//! The two frames of `install::install_files`, given to `screens::run_frame` as the frame
//! callback; each runs twice so both buffers of the flip get the frame.
//! - `install::progress_frame`: the bar's place filled, its width `copied * 0x190 / to_copy` (a
//!   `Progress`), the bar's glyphs clipped at that width, a percentage drawn on it;
//! - `install::copying_frame`: the backdrop, two texts and a frame.
//!
//! Refuses (before anything) no files to copy, and a bar width past 32 bits.

use crate::errors::{BadInput, Refused};
use crate::gfx::with_locked_surface::draw_locked;
use crate::install::installer::{copy_picture, draw_text};
use crate::shell::frame::show_frame_now;

const FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::HEADING_23;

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
            // gfx::fill_rect: colour 0
            crate::gfx::rect::fill_rect(
                install.pages.bar,
                0,
                crate::gfx::rect::Palette::Of(&gfx.fonts.blended_palette),
                gfx,
            )?;
            let x = install.pages.bar[0] as u32;
            let kept_clip: u32 = drawing.blit.clip.right.get();
            drawing
                .blit
                .clip
                .right
                .set(width.wrapping_add(x).wrapping_add(1));
            crate::install::blit_glyph_list::blit_glyph_list(
                &install.pages.bar_glyphs_list,
                0,
                0,
                install.run.bar_glyphs.get(),
                gfx,
            )?;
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
                (install.pages.bar[1] as u32).wrapping_add(2),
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
    let (install, gfx, system) = (o.install, o.gfx, o.system);
    let mut failed = false;
    for _ in 0..2 {
        let drawn = draw_locked(gfx, system, || {
            copy_picture(gfx, system)?;
            crate::install::draw_string_list::draw_string_list(
                o.string_owners(),
                &install.pages.texts.each_ref(),
                0,
                0,
                gfx,
            )?;
            // gfx::frame_rect: colour 0x2A
            crate::gfx::rect::frame_rect(
                install.pages.frame,
                0,
                0,
                0x2A,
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
