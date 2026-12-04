//! With no driver or the computer driving (`driver_kind`) the `stuck_count` is set to 0; otherwise it goes
//! up, and at 700 or more (unsigned) `physics::reset_car` puts the car back on the line.
//!
//! Refuses what `reset_car` refuses.

use crate::errors::Refused;
use crate::physics::step_families::ResetInputs;
use rc2k_core::physics::start::stuck_tick;
use rc2k_core::race::cars::DriverKind;

// Core: `rc2k_core::physics::start::stuck_tick`.
pub(super) fn reset_when_stuck(c: &ResetInputs<'_>) -> Result<(), Refused> {
    let shared = c.shared;
    let driver = shared.car().driver_kind;
    let mut stuck = if matches!(driver, DriverKind::Computer | DriverKind::Empty) {
        0
    } else {
        shared.car().stuck_count
    };
    let reset = stuck_tick(driver, &mut stuck);
    shared.car_mut().stuck_count = stuck;
    if reset {
        crate::physics::reset_car::reset_car(c)?;
    }
    Ok(())
}
