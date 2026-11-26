//! `menu::sort_standings_by_total`: as `menu::sort_standings_by_time` by `rally_time` (a reading: the
//! total time).
//!
//! Refuses a null table, before anything.

use crate::errors::Refused;
use crate::game_data::players_store::PlayerSlots;
use crate::menu::owner::Screens;
use crate::menu::standings::*;
pub(super) fn sort_standings_by_total(
    screens: &Screens,
    slots: &PlayerSlots,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    sort_table_a(
        screens,
        slots,
        tables,
        rc2k_core::saves::entries::Field::RallyTime,
    )?;
    Ok(())
}
