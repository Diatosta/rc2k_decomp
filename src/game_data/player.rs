//! A player, 0x28C bytes: the four player records, pointed at by `player_table.pointers`: the
//! player's settings (name, nationality, views, co-driver, keys, controller) and the state of the
//! player's car (which car, damage, setup, wear). What is known of it; the rest are gaps. The
//! service area's and the saves' code still read it by offsets.

use crate::game_data::players_store::{PlayerRecord, PlayerSlots};

pub use rc2k_core::menu::player::{PLAYERS, Player};

/// Player `index`, none past the four.
pub fn player(slots: &PlayerSlots, index: u32) -> Option<&PlayerRecord> {
    slots.records.get(index as usize)
}
