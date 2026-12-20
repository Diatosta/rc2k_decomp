//! The title of the arcade's after-stage screen; a program's banner (`menu::program_screen`) has
//! its own words in the title's place.

use crate::errors::Refused;
use crate::text::draw_text::Canvas;

/// The most pixels a program's banner takes: the screen less a margin at each side.
const BANNER_ROOM: i32 = 720;

pub fn draw_arcade_stage_title(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let own = crate::menu::program_screen::banner().map(|words| {
        crate::screens::program_screen::fit(
            crate::gfx::typefaces::fonts::TITLE,
            &words,
            BANNER_ROOM,
            canvas,
        )
        .0
    });
    // The logic is in `rc2k_core::screens::notes::ARCADE_STAGE_TITLE`.
    crate::screens::game_screen::draw_note_with(
        o,
        canvas,
        &rc2k_core::screens::notes::ARCADE_STAGE_TITLE,
        own.as_deref(),
    )?;
    Ok(())
}
