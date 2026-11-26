//! `menu::record_entries_pass`: the current event's record entries cleared
//! (`menu::clear_record_entries`), then each counted player (`event.current_player` 0 ..
//! `event.player_count`) that beat the target time (`menu::beat_target_time`,
//! `event.trial.qualifies`) entered (`menu::enter_record_entry`), `event.trial.any_qualified` 1
//! once one is (0 first).
//!
//! Refuses what the steps refuse and a player count of 0 or past 4 or a player missing, before
//! anything.
use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::menu::standings::*;
/// The steps of `rc2k_core::menu::bests::record_entries`.
struct Entries<'a>(
    &'a Menus,
    &'a System,
    &'a crate::race::owner::Race,
    &'a crate::saves::best_times::BestTables,
    &'a crate::game_data::owner::GameData,
);

impl rc2k_core::menu::bests::RecordEntries for Entries<'_> {
    type Error = Refused;

    fn clear(&mut self) -> Result<(), Refused> {
        let screens = &self.0.screens;
        crate::menu::clear_record_entries::clear_record_entries(screens, self.1, self.3)
    }

    fn set_entered(&mut self, on: bool) {
        self.0.screens.event.write().trial.any_qualified = on;
    }

    fn set_current(&mut self, n: u32) {
        self.0.screens.event.write().current_player = n;
    }

    fn beats(&mut self, n: u32) -> Result<bool, Refused> {
        let _ = n;
        crate::menu::beat_target_time::beat_target_time(self.0, self.1, self.3, self.4)?;
        Ok({ self.0.screens.event.read().trial.qualifies } == 1)
    }

    fn enter(&mut self, n: u32) -> Result<(), Refused> {
        let menus = self.0;
        let _ = n;
        crate::menu::enter_record_entry::enter_record_entry(menus, self.1, self.2, self.3, self.4)
    }
}

pub fn record_entries_pass(
    menus: &Menus,
    system: &System,
    race: &crate::race::owner::Race,
    tables: &crate::saves::best_times::BestTables,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let screens = &menus.screens;
    let players = counted_players(&menus.screens, &data.slots)?;
    current_event(screens, system, tables)?;
    if any_unnamed(&players)? {
        return Err(BadInput("a player without a name").into());
    }
    rc2k_core::menu::bests::record_entries(
        players.len() as u32,
        &mut Entries(menus, system, race, tables, data),
    )
}
