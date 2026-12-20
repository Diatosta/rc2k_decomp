//! The title of the arcade's after-stage screen; a program's banner (`menu::program_screen`) has
//! its own words in the title's place, one line or two, each cut to the screen's width.

use crate::errors::Refused;
use crate::text::draw_text::Canvas;

/// The most pixels a program's banner takes: the screen less a margin at each side.
const BANNER_ROOM: i32 = 720;

pub fn draw_arcade_stage_title(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let own = crate::menu::program_screen::banner().map(|(first, second)| {
        let mut fit = |words: &str| {
            crate::screens::program_screen::fit(
                crate::gfx::typefaces::fonts::TITLE,
                words,
                BANNER_ROOM,
                canvas,
            )
            .0
        };
        let first = fit(&first);
        let second = (!second.is_empty()).then(|| fit(&second));
        rc2k_core::screens::notes::banner_lines(&first, second.as_deref())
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
