//! `menu::clear_hud_bits`: every player's `hud_bits` set to all ones.
//!
//! All four players. Called at the start of each kind of event (`menu::single_rally`
//! and seven more).

use crate::errors::Refused;

pub fn clear_hud_bits(data: &crate::game_data::owner::GameData) -> Result<(), Refused> {
    for player in &data.slots.records {
        player.update(|p| p.hud_bits = rc2k_core::menu::player::ALL_HUD_BITS);
    }
    Ok(())
}
