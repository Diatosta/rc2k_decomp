//! `menu::reset_single_event`: `champ_view.services` / `event.stages_done` 0; every
//! driver's times 0 and in the event (`Driver::begin`); `event.event_goes_on` 1, `event.event_out` 0; the
//! four players' `total` and `unread_84` 0 and `entry` 1 (`Player::begin`; a single event's
//! start).
//!
//! Refuses a missing player or a drivers' table without its end
//! entry, before anything.
use crate::errors::Refused;
use crate::game_data::owner::GameData;
use crate::menu::owner::{Play, Screens};
use crate::menu::standings::*;

pub fn reset_single_event(data: &GameData, play: &Play, screens: &Screens) -> Result<(), Refused> {
    let count = walked(&data.cars)?;

    play.champ_view.write().services = 0u32;
    screens.event.write().stages_done = 0u32;

    data.cars
        .drivers
        .each(count, crate::game_data::drivers_store::Driver::begin);

    screens.event.write().event_goes_on = true;
    screens.event.write().event_out = 0u32;

    for n in (0..4).rev() {
        player(&data.slots, n).update(rc2k_core::menu::player::Player::begin);
    }
    Ok(())
}
