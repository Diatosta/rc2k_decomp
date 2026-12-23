//! The overall best scores (group 4) with their heading (the section's name in event mode
//! 0x13, else string 0x362) and the player's own scores in the highlight fonts (see
//! `screens/best_scores.rs`); at a mod's series' end, the mod's table. Refuses no table.
//! A program's best scores (`menu::program_screen`) draw on this page instead: its own heading
//! lines and rows, as the game draws its own.

use crate::errors::Refused;
use crate::screens::best_scores::*;
use crate::text::draw_text::Canvas;

pub fn draw(o: crate::owners::Owners<'static>, canvas: &mut dyn Canvas) -> Result<(), Refused> {
    if let Some(offer) = crate::menu::program_screen::best_scores() {
        return draw_program_scores(o, &offer, canvas);
    }
    // At a mod's series' end the page shows the mod's table.
    if draw_series_end(o, false, canvas)? {
        return Ok(());
    }
    draw_scores_with_heading(o, &OVERALL_BEST_SCORES, false, canvas)
}

/// A program's best scores: its heading lines (cut to the heading's room) and its rows (names cut
/// to their column), drawn by the same rules as the game's.
fn draw_program_scores(
    o: crate::owners::Owners<'static>,
    offer: &crate::menu::program_screen::BestScoresOffer,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    use crate::gfx::typefaces::fonts;
    use crate::screens::program_screen::fit;
    use rc2k_core::screens::best_scores::{Font, program_scores, program_scores_page};
    let table = &offer.table;
    let room = rc2k_core::screens::results_pages::HEADING_ROOM;
    let first = fit(fonts::STAGE_TITLE, &table.heading, room, canvas).0;
    let second = (!table.subheading.is_empty())
        .then(|| fit(fonts::STAGE_TITLE, &table.subheading, room, canvas).0);
    let mut fit_row = |text: &str, font: Font, room: i32| {
        let font = match font {
            Font::MarkedName => fonts::MARKED_NAME,
            _ => fonts::NAME,
        };
        fit(font, text, room, canvas).0
    };
    let rows = program_scores(table, &mut fit_row, &mut |at, mut name| {
        name.push(0);
        Ok::<_, Refused>((
            crate::screens::game_screen::held_name(Some(name))?,
            offer.cars[at],
        ))
    })?;
    program_scores_page(
        &mut ScoresScreen::new(canvas, o),
        &first,
        second.as_deref(),
        &rows,
    )?;
    Ok(())
}
