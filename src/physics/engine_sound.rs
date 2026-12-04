//! The work car's sound figures. `engine_speed_scaled` = speed x `two_and_a_quarter`, and that
//! (times `kilometres_in_mile` with bit 8 of the car's flags) rounded into its integer figure;
//! the motion's length (the square root of z² + x² + y², added in that order) times
//! `two_and_a_quarter`; the revs eased toward the engine speed (at least `idle_engine_speed`,
//! rounded, through `scratch`) by 50/256 of the gap and held to 2000 ..= 12000; then
//! `physics::car_sound_state` and `physics::gear_change_sound`.
//!
//! The x87 run is plain Rust over `X` (`math/x87_float.rs`).
//!
//! Returns the gap's step, the sound object (`gear_change_sound`).
//!
//! Refuses (before anything) what the two calls refuse.

use crate::errors::Refused;
use crate::math::cell_x87::PlainX87;
use crate::math::matrix3::extended;
use crate::math::x87;
use crate::math::x87::ext_to_int;
use crate::math::x87_float::stf;
use crate::math::x87_float::to_int;
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_sound_state::car_sound_state;
use crate::physics::car_store::Car;
use crate::physics::gear_change_sound::gear_change_sound;
use crate::race::numbers_store::Numbers;
use crate::race::owner_shared::RaceShared;
use crate::scene::matrix::Matrix;
use rc2k_core::hud::pieces::{METRIC_UNITS, has};
use rc2k_core::physics::engine::ease_revs;
use rc2k_core::physics::x87::hold_low;

/// The speed figures.
fn run(car: &mut Car, numbers: &Numbers) {
    run_at(car, numbers);
}

/// The run over the work car's figures:
/// `engine_speed_scaled` = the speed x `two_and_a_quarter`; its whole-number figure = that (x
/// `kilometres_in_mile` with bit 8 of the car's flags); the length of the motion x
/// `two_and_a_quarter`, the squares added in the order z, then x and y.
fn run_at(car: &mut Car, numbers: &Numbers) {
    car.engine_speed_scaled
        .st(car.local_velocity.ld(2) * numbers.two_and_a_quarter.ld());
    let speed = car.engine_speed_scaled.ld();
    let flags = car.option_bits;
    let scaled = if has(flags, METRIC_UNITS) {
        speed * numbers.kilometres_in_mile.ld()
    } else {
        speed
    };
    car.engine_sound_speed_int = to_int(scaled) as u32;
    let (z, x, y) = (car.velocity.ld(2), car.velocity.ld(0), car.velocity.ld(1));
    let sum = z * z + (x * x + y * y);
    car.sound_speed = stf(sum.sqrt() * numbers.two_and_a_quarter.ld());
}

// Core: `rc2k_core::physics::engine::ease_revs` and `x87::hold_low` (the speed figures
// and the rounding stay x87).
pub(super) fn engine_sound(
    numbers: &Numbers,
    view_turn: &Matrix,
    shared: &RaceShared,
    sound: &crate::sound::owner::Sound,
) -> Result<(), Refused> {
    if shared.view().players == 1 && shared.view_car(0).is_none() {
        return Err(crate::errors::BadInput("a null view block").into());
    }
    run(&mut shared.car_mut(), numbers);
    let speed = x87::loaded(shared.car().engine_speed);
    let floor = shared.physics_tables().idle_engine_speed;
    let held = hold_low(speed, floor);
    let whole = ext_to_int(extended(held.to_bits())) as u32;
    let (revs, _) = ease_revs(shared.car().engine_sound_revs, whole);
    shared.car_mut().engine_sound_revs = revs;
    { car_sound_state(numbers, view_turn, shared, sound) }?;
    gear_change_sound(&shared.car(), sound, &shared.work())
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::own::race;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    #[test]
    fn run_matches_the_assembly() {
        let blocks = vec![Block {
            name: "engine_sound run",
            operands: vec![Operand::RaceBlock {
                reads: &[
                    (0x31A184, In::F),
                    (0x1C5D00, In::F),
                    (0x1C5E08, In::F),
                    (0x31A1F8, In::I),
                    (0x31A178, In::F),
                    (0x31A170, In::F),
                    (0x31A174, In::F),
                ],
                writes: &[(0x31AEE0, Out::F), (0x31AA88, Out::I), (0x31A26C, Out::F)],
            }],
            ulps: 0,
            plain: |_| {
                run_at(
                    &mut race().shared.car_mut(),
                    &crate::test_support::race_places::numbers(),
                );
            },
        }];
        sparse("physics.engine_sound", &blocks, 4000, 200);
    }
}
