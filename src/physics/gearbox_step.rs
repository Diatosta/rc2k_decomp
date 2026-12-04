//! The gearbox's turn. Unless the car's `finish_flag` is set, or (with `run_kind` not 1) the
//! start timer is below 0x320: in grade mode 2 `physics::manual_gearbox`; with a gear asked for
//! (`gear_asked` bits not 0xE) `physics::take_asked_gear` and it ends there; otherwise by
//! `gearbox_kind`: 1 `manual_gearbox`, 2 `physics::auto_gearbox`, other `manual_gearbox`. Then,
//! after a change, the engine speed x `engine_ease` and `physics::wheels_from_revs`.
//!
//! Refuses what the steps refuse; what was written is put back.

use crate::errors::Refused;
use crate::math::x87;
use crate::physics::auto_gearbox::auto_gearbox;
use crate::physics::figures::ENGINE_EASE;
use crate::physics::gearbox::*;
use crate::physics::manual_gearbox::manual_gearbox;
use crate::physics::take_asked_gear::take_asked_gear;
use crate::race::numbers_store::Numbers;
use crate::race::owner_shared::RaceShared;
use rc2k_core::physics::gearbox::GearChange;

/// The steps on `r`.
// Core: `rc2k_core::physics::gearbox::gearbox_turn`.
pub(super) fn gearbox_step(
    numbers: &Numbers,
    shared: &RaceShared,
    gear_figures: &crate::physics::gear_store::GearFigures,
) -> Result<(), Refused> {
    use rc2k_core::physics::gearbox::{GearboxTurn, gearbox_turn};
    let turn = gearbox_turn(
        shared.car().finish_flag,
        || shared.vars().run_kind,
        || shared.car().run_ticks,
        || shared.car().driver_kind,
        || shared.car().input_keys,
        || shared.car().gearbox_kind,
    );
    // Nothing in the step writes the inputs (the rules run before it).
    let inputs = shared.run().gear_inputs;
    match turn {
        GearboxTurn::Idle => {}
        GearboxTurn::Manual => manual_gearbox(
            &mut shared.car_mut(),
            &mut shared.physics_tables_mut(),
            &inputs,
            numbers,
            gear_figures,
        )?,
        GearboxTurn::Asked => {
            { take_asked_gear(numbers, shared) }?;
            return Ok(());
        }
        GearboxTurn::Auto => auto_gearbox(
            &mut shared.car_mut(),
            &mut shared.physics_tables_mut(),
            &inputs,
            numbers,
            gear_figures,
        )?,
    }
    if shared.car().gear_changed == Some(GearChange::Up) {
        let value = x87::mul(shared.car().engine_speed, ENGINE_EASE);
        shared.car_mut().engine_speed = value;
    }
    wheels(&mut shared.car_mut(), &shared.physics_tables())
}
