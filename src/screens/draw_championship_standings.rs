//! The championship's standings page: ten rows of the history from the first row, with
//! the column headings, the six rounds' sprites, and per row the position, name, six rounds'
//! points and total (a lone "-" below 0), the nationality's sprite and the flag; a player's own
//! row in the highlight fonts. The rows are found before anything is drawn (a position not there
//! is the look-up's fatal error). Refuses no history, a section the record table lacks and what
//! the look-up refuses.

use crate::errors::{BadInput, Refused};
use crate::menu::ranked_lookups::find_champ_position;
use crate::screens::best_scores::section_there;
use crate::screens::game_screen::{HeldText, held_name};
use crate::text::draw_text::Canvas;
use rc2k_core::menu::modes::EventMode;
use rc2k_core::screens::results_pages::PAGE_ROWS;

pub fn draw_championship_standings(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    canvas: &mut dyn Canvas,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    let menus = o.menus;
    let play = &menus.play;
    if !section_there(menus, system)? {
        return Err(BadInput("a section past the record table").into());
    }
    let first_row = play.champ_view.read().rows.first_row;
    let rows = crate::menu::ranked_lookups::page_rows(first_row, PAGE_ROWS, |row| {
        find_champ_position(row, tables)
    })?;
    // The logic is in `rc2k_core::screens::results_pages::championship_standings` (the rows found
    // here).
    use rc2k_core::screens::results_pages::{StandingRow, championship_standings};
    let rows: Vec<StandingRow<HeldText>> = rows
        .into_iter()
        .map(|e| {
            Ok(StandingRow {
                player: (e.player as i32) > 0,
                position: e.position,
                name: held_name(e.name_text())?,
                points: e.overall,
                nation: e.nation,
                car: crate::gfx::results_glyphs::row_car(e.car),
            })
        })
        .collect::<Result<_, BadInput>>()?;
    championship_standings(
        &mut crate::screens::game_screen::GameScreen::<_, _, HeldText>::new(canvas, o),
        first_row,
        // A program's series heads the columns with its rallies' logos, laid in the background.
        &crate::programs::series::round_heads().unwrap_or_else(|| {
            rc2k_core::screens::championship_table::game_heads(
                play.champ_view.read().event_mode == EventMode::A8,
            )
        }),
        &rows,
    )?;
    Ok(())
}
