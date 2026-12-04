//! The players' standings: the heads, then one row per player in the order of `results.order`: name, car sprite, flag,
//! place and points. Refuses a row's player without its record, name or points.

use crate::errors::{BadInput, Refused};
use crate::text::draw_text::Canvas;

pub fn draw_players_standings(
    o: crate::owners::Owners<'static>,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let data = o.data;
    let menus = o.menus;
    let rows = rc2k_core::screens::players_results::rows(menus.screens.event.read().player_count);
    let mut totals = [0u32; 4];
    for (row, total) in totals.iter_mut().enumerate().take(rows) {
        if data.slots.records[row].get().name_player().is_none() {
            return Err(BadInput("a standings row without its name").into());
        }
        *total = menus.play.results.player(row)?.total;
    }
    // The logic is in `rc2k_core::screens::players_results::standings`.
    let player = |row: usize| data.slots.records[row].get();
    let rows: Vec<
        rc2k_core::screens::players_results::Standing<crate::screens::game_screen::HeldText>,
    > = (0..rows)
        .map(|row| {
            Ok(rc2k_core::screens::players_results::Standing {
                name: crate::screens::game_screen::player_name_of(
                    crate::game_data::player_names::name_of(&player(row))?,
                ),
                nation: player(row).nationality,
                car: player(row).car_number,
                points: totals[row],
            })
        })
        .collect::<Result<_, BadInput>>()?;
    rc2k_core::screens::players_results::standings(
        &mut crate::screens::game_screen::GameScreen::<_, _, crate::screens::game_screen::HeldText>::new(canvas, o),
        &rows,
    )?;
    Ok(())
}
