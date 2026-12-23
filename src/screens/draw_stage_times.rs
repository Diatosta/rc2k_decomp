//! A championship stage's best times: the heading, then up to ten rows of name, time, rank,
//! car and flag (see `screens/best_scores.rs`). Refuses no stage records or no times table.
//! A program's best times (`menu::program_screen`) draw on this page instead: its own heading
//! lines and rows, as the game draws its own.

use crate::errors::Refused;
use crate::screens::best_scores::*;
use crate::text::draw_text::Canvas;

pub fn draw(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    if let Some(offer) = crate::menu::program_screen::best_times() {
        return draw_program_times(o, &offer, canvas);
    }
    draw_stage_times(o, system, &STAGE_TIMES, canvas)
}

/// A program's best times: its heading lines (cut to the heading's room) and its rows (names cut
/// to their column), drawn by the same rules as the game's.
fn draw_program_times(
    o: crate::owners::Owners<'static>,
    offer: &crate::menu::program_screen::BestTimesOffer,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    use crate::gfx::typefaces::fonts;
    use crate::screens::program_screen::fit;
    use rc2k_core::screens::best_scores::{Font, program_times, program_times_page};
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
    let rows = program_times(table, &mut fit_row, &mut |at, mut name| {
        name.push(0);
        Ok::<_, Refused>((
            crate::screens::game_screen::held_name(Some(name))?,
            offer.cars[at],
        ))
    })?;
    program_times_page(
        &mut ScoresScreen::new(canvas, o),
        &first,
        second.as_deref(),
        &rows,
        crate::strings::append_time::show_hours(o.strings),
    )?;
    Ok(())
}
