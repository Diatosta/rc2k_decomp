//! `menu::clear_result_slots`: the four players' fourteen result slots
//! (`stage_points`, `overall_points`) and every driver's (`results`) emptied: -1, but 0 in the seventh
//! and the last (two groups of six sections' points and their total).
//!
//! Refuses a missing player or a drivers' table without its end entry, before anything.
use crate::errors::Refused;
use crate::game_data::drivers_store::Driver;
use crate::menu::standings::*;

pub fn clear_result_slots(data: &crate::game_data::owner::GameData) -> Result<(), Refused> {
    let count = walked(&data.cars)?;
    for n in 0..4 {
        player(&data.slots, n).update(rc2k_core::menu::player::Player::clear_results);
    }
    data.cars.drivers.each(count, Driver::clear_results);
    Ok(())
}
