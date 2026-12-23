//! The clocks on the progress bar's end caps drawn again over a mod's bar.
//!
//! The game draws them with the rest of its HUD, but a mod's bar that replaces the game's comes
//! after the game's HUD and its band fills the top edge of the screen, so it would cover them.
//! Where a mod's bar replaces the game's the layouts leave the clocks out and this draws them
//! after it, in the state the layouts drew them in.

use crate::errors::Refused;
use crate::hud::block_store::texture;
use crate::hud::layout_common::{Keep, start_keep, white_opaque};
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::race::owner_frame::Frame;
use rc2k_core::hud::batch;

/// Draws the clocks over a mod's bar, when a mod's bar replaces the game's (else the layouts
/// have drawn them already).
pub(super) fn draw_over_mods_bar(frame: &Frame, hud: &mut Hud, pen: Pen) -> Result<(), Refused> {
    if !crate::hud::replaced::progress_bar() {
        return Ok(());
    }
    crate::hud::set_batch_depth::set_batch_depth(hud, pen.vertices);
    hud.block.batch_texture = batch::NO_TEXTURE;
    hud.block.vertex_count = 0;
    hud.block.index_count = 0;
    white_opaque(hud, texture::NEEDLES_AND_DIGITS);
    // Read first: a borrow kept through the match would be held while the layouts draw.
    let players = frame.panel.borrow().players;
    match batch::Layout::of(players) {
        batch::Layout::Single => {
            start_keep(hud, Keep::Thirds);
            crate::hud::layout_0::bar_clocks(frame, hud, pen)?;
        }
        batch::Layout::One => {
            start_keep(hud, Keep::Halves);
            crate::hud::layout_1::bar_clocks(frame, hud, pen)?;
        }
        batch::Layout::Two => {
            start_keep(hud, Keep::Thirds);
            crate::hud::layout_2::bar_clocks(frame, hud, pen)?;
        }
        // The HUD of three or four players has no such clocks.
        batch::Layout::Many(_) => return Ok(()),
    }
    crate::hud::flush_batch::flush_batch(pen.part, hud);
    Ok(())
}
