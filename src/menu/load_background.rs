//! `menu::load_background`: loads a menu screen's background picture and draws the frame sprite
//! onto it.
//!
//! The picture's path may be written to (see `files::swap_missing_extension`); the sprite is drawn
//! at (0, 0) with the palette given; whether the file was read is not looked at. Refuses what the
//! functions it calls refuse.

use crate::errors::Refused;
use crate::gfx::blit_glyph::BlitCall;

use crate::gfx::convert_picture::convert_picture_now_in;
use crate::gfx::load_picture::load_picture_with;
use crate::gfx::owner::Gfx;
use crate::gfx::picture_as_surface::picture_as_surface;
use crate::system::owner::System;
use crate::text::draw_text::Canvas;

const FRAME_SPRITE: u32 = 0xA0;

pub fn load_background_in(
    path: &dyn crate::memory::session::TextPlace,
    canvas: &mut dyn Canvas,
    menus: &crate::menu::owner::Menus,
    gfx: &Gfx,
    system: &System,
) -> Result<(), Refused> {
    load_background_laid_in(path, canvas, menus, gfx, system, &mut |_| Ok(()))
}

/// `load_background_in`, with `lay` called on the picture as loaded, before it is converted (a
/// screen that puts pictures of its own over the background).
pub fn load_background_laid_in(
    path: &dyn crate::memory::session::TextPlace,
    canvas: &mut dyn Canvas,
    menus: &crate::menu::owner::Menus,
    gfx: &Gfx,
    system: &System,
    lay: &mut dyn FnMut(&Gfx) -> Result<(), Refused>,
) -> Result<(), Refused> {
    // Whether the file was read is not looked at.
    load_picture_with(path, gfx, system)?;
    lay(gfx)?;
    convert_picture_now_in(gfx)?;
    crate::gfx::picture_as_surface::take_mode_flags(gfx);
    picture_as_surface(gfx)?;
    let call = BlitCall::sprite(menus, FRAME_SPRITE, 0, 0, canvas.clip_right());
    { canvas.blit_glyph(call) }?;
    Ok(())
}
