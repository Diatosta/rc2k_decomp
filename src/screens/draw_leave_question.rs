//! The "leave?" question's text; none on a mod's question (`menu::program_screen`), whose words
//! are drawn in its place.

use crate::errors::Refused;
use crate::text::draw_text::Canvas;

pub fn draw_leave_question(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    // A mod's question has its own words in the note's place (`screens::program_screen`); a
    // question the game asks on a screen opened from another program screen (the review's options)
    // has its own.
    if crate::menu::program_screen::view().is_some_and(|view| view.question.is_some()) {
        return Ok(());
    }
    // The logic is in `rc2k_core::screens::notes::LEAVE_QUESTION`.
    crate::screens::game_screen::draw_note(o, canvas, &rc2k_core::screens::notes::LEAVE_QUESTION)?;
    Ok(())
}
