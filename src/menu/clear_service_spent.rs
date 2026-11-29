//! `menu::clear_service_spent`: the four players' `service_spent` set to 0.
//!
//! Refuses a missing player, before anything.

use crate::errors::Refused;
use crate::game_data::players_store::PlayerSlots;
use crate::menu::standings::*;

pub fn clear_service_spent(slots: &PlayerSlots) -> Result<(), Refused> {
    for n in 0..4 {
        player(slots, n).update(|q| q.service_spent = 0);
    }
    Ok(())
}
