//! `menu::sort_standings_by_time`: standings table A's first 0xB4 entries sorted by their `key`
//! (read as the stage time), as `menu::standings::sort_table_a`.
//!
//! Refuses a null table, before anything.

use crate::errors::Refused;
use crate::game_data::players_store::PlayerSlots;
use crate::menu::owner::Screens;
use crate::menu::standings::*;
pub(super) fn sort_standings_by_time(
    screens: &Screens,
    slots: &PlayerSlots,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    sort_table_a(
        screens,
        slots,
        tables,
        rc2k_core::saves::entries::Field::Key,
    )?;
    Ok(())
}
