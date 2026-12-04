//! Puts the work car back on the line at the checkpoint nearest it: `race::nearest_checkpoint` into
//! `checkpoint`, `reset_checkpoint`, `last_pace_call`, `line_place` and `line_fraction`;
//! `race::place_car_on_line`, `race::reset_car_motion`; then `value_jump_steps` and
//! `light_hold_steps` = 8 and `reset_marker` = 10.
//!
//! Refuses what the three calls refuse.

use crate::errors::Refused;
use crate::physics::step_families::ResetInputs;

/// The nearest checkpoint (`race::nearest_checkpoint`), the car placed there
/// (`race::place_car_on_line`) and its motion reset (`race::reset_car_motion`).
pub fn reset_car_on_line(c: &ResetInputs<'_>) -> Result<(), Refused> {
    let nearest = crate::race::start_place::nearest_checkpoint(c.physics, c.course, c.shared)?;
    put_car_on_checkpoint(c, nearest)
}

/// The car put on the line at checkpoint `at` (a checkpoint with a next one), at rest, as
/// `reset_car_on_line` puts it at the nearest.
pub fn put_car_on_checkpoint(c: &ResetInputs<'_>, at: u32) -> Result<(), Refused> {
    {
        let mut car = c.shared.car_mut();
        car.checkpoint = at;
        car.reset_checkpoint = at;
        car.last_pace_call = at;
    }
    {
        let mut line = c.shared.line_and_shake_mut();
        line.line_place = at;
        line.line_fraction = at;
    }
    crate::race::start_place::place_car_on_line(c.shared, c.course)?;
    crate::race::car_starts::reset_car_motion(c)?;
    let mut car = c.shared.car_mut();
    car.value_jump_steps = 8u32;
    car.light_hold_steps = 8u32;
    car.reset_marker = 10u32;
    Ok(())
}
