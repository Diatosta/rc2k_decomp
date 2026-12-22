//! For each player's view block (the second's when `split` is not 0)
//! whose `view_covered` is 0 and `notice_shown` is set: while its flash is on (`notice_time_b` at
//! most 0, or `notice_time` modulo `notice_time_b` below half of `notice_time_b`),
//! `hud::draw_view_strip` for view `split` (the second's
//! plus 3) with texture `polygon_textures` 0xC4 (0xC5); then the strips' shared tail.

use crate::errors::{BadInput, Refused};
use crate::hud::draw_view_strip::Overlay;
use crate::hud::overlay_pass::shown_layout;

/// Whether the strip of the view block `handle` names is shown (see the header); `allowed` is
/// whether the view's HUD lets notices be drawn (`strips::notice_allowed`).
fn flashing(
    shared: &crate::race::owner_shared::RaceShared,
    handle: u32,
    allowed: bool,
) -> Result<bool, BadInput> {
    if !allowed {
        return Ok(false);
    }
    let blocks = shared.car_blocks();
    let car = blocks.of(handle).ok_or(BadInput("a view's block"))?;
    Ok(rc2k_core::hud::strips::strip(
        car.view_covered,
        car.notice_shown,
        car.notice_time,
        car.notice_time_b,
    )
    .shown())
}

/// Whether a mod's piece stands in for the notice the view block `handle` shows in view `view`:
/// the piece of the game's HUD that draws the notice (a message, the pause notice, the question
/// to retire) is replaced.
fn replaced(
    shared: &crate::race::owner_shared::RaceShared,
    handle: u32,
    view: usize,
) -> Result<bool, BadInput> {
    let blocks = shared.car_blocks();
    let car = blocks.of(handle).ok_or(BadInput("a view's block"))?;
    Ok(crate::hud::replaced::is(
        rc2k_core::programs::hud::replace::notice_piece(car.notice_last),
        view,
    ))
}

pub fn draw_view_strips(overlay: &Overlay) -> Result<(), Refused> {
    use crate::hud::draw_view_strip::{draw_view_strip, overlay_tail};
    let Overlay { race, scratch, .. } = *overlay;
    use rc2k_core::hud::strips::{SECOND_VIEW, TEXTURES};
    // Three or four players have no notice strips: their parts are small.
    if shown_layout(&race.shared) > 2 {
        return Ok(());
    }
    // A mod's piece may stand in for a view's notice strip.
    let blocks = race.shared.view().view_blocks;
    // A replay's view shows its notices only with the message display of its HUD on.
    let replayed = rc2k_core::drive::replay_frames::draws_replay(race.course.replay_mode());
    let flags = race.frame.panel.borrow().hud_flags;
    let allowed = |view: usize| rc2k_core::hud::strips::notice_allowed(replayed, flags[view]);
    if !replaced(&race.shared, blocks[0], 0)? && flashing(&race.shared, blocks[0], allowed(0))? {
        scratch.polygon.scalars.borrow_mut().polygon_textures[0] = TEXTURES[0];
        draw_view_strip(overlay, shown_layout(&race.shared))?;
    }
    if shown_layout(&race.shared) != 0
        && !replaced(&race.shared, blocks[1], 1)?
        && flashing(&race.shared, blocks[1], allowed(1))?
    {
        scratch.polygon.scalars.borrow_mut().polygon_textures[0] = TEXTURES[1];
        draw_view_strip(
            overlay,
            shown_layout(&race.shared).wrapping_add(SECOND_VIEW),
        )?;
    }
    overlay_tail(overlay)
}
