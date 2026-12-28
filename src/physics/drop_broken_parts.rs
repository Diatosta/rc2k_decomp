//! Seven parts of the work car checked against their limits: when the part's damage word is not
//! 0x80000000 and not below (unsigned) its entry of `part_break_limits`,
//! `physics::fill_slot_on_bit` runs with bit 9, 0xD, 0xE, 0x10, 0x11, 0xC, 0xF (the first only
//! with `marks_mask` set). A reading: damaged parts falling off.
//!
//! Refuses what `fill_slot_on_bit` refuses; what was written is put back.

use crate::errors::Refused;
use crate::physics::car_store::Car;
use crate::physics::fill_slot_on_bit::fill_slot_on_bit;
use crate::race::numbers_store::Numbers;
use crate::race::work_store::RaceWork;
use rc2k_core::physics::parts::{BROKEN_BITS, breaks, broken_checked};

// Core: `rc2k_core::physics::parts::{BROKEN_BITS, broken_checked, breaks}`.
pub fn drop_broken_parts(
    numbers: &Numbers,
    work: &mut RaceWork,
    car: &mut Car,
    reads: &crate::scene::physics_reads::PhysicsReads<'_>,
) -> Result<(), Refused> {
    // A model of its own on a car that keeps its parts keeps them all. (The game's special cars have none.)
    use crate::race::active_cars::{loses_parts, own_model_of};
    if own_model_of(car.car_kind).is_some() && !loses_parts(car.car_kind) {
        return Ok(());
    }
    for (k, &bit) in BROKEN_BITS.iter().enumerate() {
        if !broken_checked(k, || reads.light_work.borrow().marks_mask != 0) {
            continue;
        }
        if !breaks(car.part_damage_limits[k], || work.part_break_limits[k]) {
            continue;
        }
        fill_slot_on_bit(numbers, work, car, bit, reads)?;
    }
    Ok(())
}
