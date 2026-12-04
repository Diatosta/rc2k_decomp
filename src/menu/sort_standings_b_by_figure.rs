//! `menu::sort_standings_b_by_figure`: standings table B's first 0xB4 entries sorted going up by
//! their `total` slot (a reading: the stage's figure), as `menu::standings::sort_table_b`.
//!
//! Refuses a null table, before anything.
use crate::errors::Refused;
use crate::menu::owner::Menus;
use crate::menu::standings::*;
pub(super) fn sort_standings_b_by_figure(
    menus: &Menus,
    tables: &crate::saves::best_times::BestTables,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    sort_table_b(
        &menus.screens,
        &data.slots,
        tables,
        rc2k_core::saves::rankings::BKey::Total,
        false,
    )?;
    Ok(())
}
