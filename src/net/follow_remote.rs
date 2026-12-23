//! A remote car's step in a network race: the correction `net::smoothing` still owes the car's
//! place and axes, a part of it a step. Calls nothing.

use crate::net::owner::Net;
use crate::race::owner::Race;

pub fn follow_remote(race: &Race, net: &Net) -> Result<(), crate::errors::BadInput> {
    if !net.race_slot.is_on() {
        return Ok(());
    }
    let player = race.shared.work().current_car as usize;
    crate::net::smoothing::step(player, &mut race.shared.car_mut());
    Ok(())
}
