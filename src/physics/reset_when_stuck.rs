//! With no driver or the computer driving (`driver_kind`) the `stuck_count` is set to 0; otherwise it goes
//! up, and at 700 or more (unsigned) `physics::reset_car` puts the car back on the line. A
//! computer driver's car in a network race counts as `rc2k_core::physics::start::bot_stuck_tick`
//! says: turned over, or not moving.
//!
//! Refuses what `reset_car` refuses.

use crate::errors::Refused;
use crate::physics::step_families::ResetInputs;
use rc2k_core::drive::controls::reset_counts;
use rc2k_core::physics::start::{BotStep, bot_stuck_tick, stuck_tick};
use rc2k_core::race::cars::DriverKind;

// Core: `rc2k_core::physics::start::stuck_tick`.
///
/// `network_bot`: the car is a network race's computer driver's, with the count `feel_ground`
/// left it (which holds it at 0 while the wheels are on the ground) given before that step.
pub(super) fn reset_when_stuck(
    c: &ResetInputs<'_>,
    network_bot: Option<u32>,
) -> Result<(), Refused> {
    let shared = c.shared;
    if let Some(mut stuck) = network_bot {
        let reset = {
            let car = shared.car();
            bot_stuck_tick(
                &mut stuck,
                BotStep {
                    running: reset_counts(car.run_ticks),
                    finished: car.finish_flag != 0,
                    wheels_off: car.driven_wheels_off,
                    speed: car.speed,
                },
            )
        };
        shared.car_mut().stuck_count = stuck;
        if reset {
            crate::program_log::log(
                "net: a computer driver's car turned over or stuck for too long: put back on the road",
            );
            crate::physics::reset_car::reset_car(c)?;
        }
        return Ok(());
    }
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
