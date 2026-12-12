//! For cars of kind (`car_kind`) below 0x17, four parts in turn (`physics::car_word_bits` bits
//! 5, 9, 0xE, 0x19 of the car flags; their timers from `wheel_hit_damage`): the first whose bit
//! is set and timer not below 100 loses its part when its bit of `parts_present` (5, 6, 7, 8)
//! is still set (`physics::fill_slot_on_bit`, the timer 256) and it ends there; a bit of
//! `parts_present` already clear ends it too. A reading: hit parts coming off.
//!
//! Refuses what `fill_slot_on_bit` refuses; what was written is put back.

use crate::errors::Refused;
use crate::math::x87;
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::fill_slot_on_bit::fill_slot_on_bit;
use crate::race::numbers_store::Numbers;
use crate::race::work_store::RaceWork;
use rc2k_core::physics::parts::{self, DROP_TESTS, Hit, HitTest};

/// The test that acts (`rc2k_core::physics::parts::hit_tests`): the first whose bit of the car's
/// flags is set and whose timer is not below 100 (and whose part is still on): its number in
/// `tests`.
pub fn hit_pick(
    noise_word: u32,
    parts_present: u32,
    numbers: &Numbers,
    tests: &[HitTest; 4],
    timers: &[f32; 4],
) -> Option<usize> {
    let (_, hit) = parts::hit_tests(
        tests,
        noise_word,
        |k| timers.at(k),
        || numbers.hundred.get(),
        || parts_present,
    );
    match hit {
        Hit::Act(k) => Some(k),
        _ => None,
    }
}

// Core: `rc2k_core::physics::parts::{hit_tests, DROP_TESTS}`.
pub(super) fn drop_hit_parts(
    numbers: &Numbers,
    work: &mut RaceWork,
    car: &mut Car,
    reads: &crate::scene::physics_reads::PhysicsReads<'_>,
) -> Result<(), Refused> {
    // By the car's model: a new car loses its parts as the car it is made from does.
    if crate::race::active_cars::model_of(car.car_kind) >= 0x17 {
        return Ok(());
    }
    #[cfg(feature = "remote")]
    let forced = take_forced_drop(car.parts_present);
    #[cfg(not(feature = "remote"))]
    let forced = None;
    if let Some(k) = forced.or_else(|| {
        hit_pick(
            car.noise_word,
            car.parts_present,
            numbers,
            &DROP_TESTS,
            &car.wheel_hit_damage,
        )
    }) {
        fill_slot_on_bit(numbers, work, car, DROP_TESTS[k].1, reads)?;
        car.wheel_hit_damage[k] = x87::loaded(numbers.k256);
    }
    Ok(())
}

/// Parts the test driver (`tools/remote.py hurt`) has asked to come off at the next steps.
#[cfg(feature = "remote")]
static FORCED_DROPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `count` more parts come off at the coming steps, whatever the hit words say (the test driver).
#[cfg(feature = "remote")]
pub fn force_drops(count: u32) {
    FORCED_DROPS.store(count, std::sync::atomic::Ordering::Relaxed);
}

/// The first of the four parts still on, when the test driver asked for one to come off.
#[cfg(feature = "remote")]
fn take_forced_drop(parts_present: u32) -> Option<usize> {
    use std::sync::atomic::Ordering::Relaxed;
    if FORCED_DROPS.load(Relaxed) == 0 {
        return None;
    }
    let k = DROP_TESTS
        .iter()
        .position(|&(_, bit)| parts_present & (1 << bit) != 0)?;
    FORCED_DROPS.fetch_sub(1, Relaxed);
    Some(k)
}
