//! Six of the work copy's start values 0: `driver_kind`
//! (the grades' mode, `physics::grade_or_reset`), `checkpoint`, `engine_sound_speed_int`, `start_share`,
//! `start_blend`, `Car.debug_digs`.

use crate::race::owner_shared::RaceShared;
use rc2k_core::race::cars::DriverKind;

pub fn clear_start_state(shared: &RaceShared) {
    let mut car = shared.car_mut();
    car.driver_kind = DriverKind::Empty;
    car.checkpoint = 0;
    car.engine_sound_speed_int = 0;
    car.start_share = 0.0;
    car.start_blend = 0.0;
    car.debug_digs = 0;
}
