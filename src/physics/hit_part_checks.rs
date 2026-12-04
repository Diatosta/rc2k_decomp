//! `parts_state` the parts left (`rc2k_core::physics::parts::PartsLeft`: the first set of parts
//! short, the second short, or all there); then, with `tyre_change_state` 0,
//! `physics::drop_hit_parts` and `physics::sound_hit_parts`.
//!
//! Refuses what the calls refuse; what was written is put back.

use crate::errors::Refused;
use crate::physics::drop_hit_parts::drop_hit_parts;
use crate::physics::sound_hit_parts::sound_hit_parts;
use crate::race::numbers_store::Numbers;
use crate::race::owner_shared::RaceShared;
use crate::scene::matrix::Matrix;
use rc2k_core::physics::parts::{PartsLeft, parts_left};

// Core: `rc2k_core::physics::parts::parts_left`.
pub(super) fn hit_part_checks(
    numbers: &Numbers,
    view_turn: &Matrix,
    shared: &RaceShared,
    kind_tables: &crate::race::kind_store::KindTables,
    reads: &crate::scene::physics_reads::PhysicsReads<'_>,
    sound: &crate::sound::owner::Sound,
) -> Result<(), Refused> {
    let left = parts_left(shared.car().parts_present);
    shared.car_mut().parts_state = left;
    if left != PartsLeft::All || shared.car().tyre_change_state != 0 {
        return Ok(());
    }
    drop_hit_parts(
        numbers,
        &mut shared.work_mut(),
        &mut shared.car_mut(),
        reads,
    )?;
    sound_hit_parts(numbers, view_turn, shared, kind_tables, sound)
}
