//! With the mode record's change time not 0: the share done (`physics/camera_view.rs`) times
//! the record's three angle changes, times `k65536`, rounded and shifted left 16, is added to
//! `camera_offset_turns`.

use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::ld;
use crate::math::x87_float::to_int;
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::memory::session::DrawArc;
use crate::physics::camera_view::{record, share_done};
use crate::physics::car_store::Car;
use crate::race::groups_store::ViewAndRecords;
use crate::race::numbers_store::Numbers;
use crate::race::owner_shared::RaceShared;
use std::cell::Cell;

/// The exact version, for `physics::update_camera`.
pub fn ease_view_angles(
    numbers: &Numbers,
    shared: &RaceShared,
    car: &mut Car,
    view_records: &DrawArc<ViewAndRecords>,
) -> Result<(), crate::errors::BadInput> {
    let view_record = record(view_records, car)?;
    if view_record.change_time == 0 {
        return Ok(());
    }
    share_done(shared, car, &view_record);
    let view_share = shared.tables().view_share;
    let scratch = Cell::new(0);
    for (k, rate) in view_record.turn_rates.iter().enumerate().take(3) {
        scaled_turn_rate(numbers, view_share, *rate, &scratch);
        let turns = &mut car.camera_offset_turns;
        turns.set_bits_at(k, turns.bits_at(k).wrapping_add(scratch.get() << 16));
    }
    Ok(())
}

// ---- the x87 arithmetic ----

/// The game's x87 arithmetic as plain Rust over `X`, on the variables
/// named below (`[name]`: a float; `int [..]`: a whole number; `ext [..]`: 80 bits):
/// `int [scratch] = ([s + 0] * [view_share]) * [k65536]` (`[s + 0]` a record's turn rate, passed by
///  value)
fn scaled_turn_rate(numbers: &Numbers, view_share: f32, rate: u32, scratch: &Cell<u32>) {
    let scaled = ld(rate) * view_share.ld() * numbers.k65536.ld();
    scratch.set(to_int(scaled) as u32);
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::own::race;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    fn blocks() -> Vec<Block> {
        vec![Block {
            name: "ease_view_angles line 26",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x1C5D98, In::F), (0x205260, In::F)],
                    writes: &[(0x22400C, Out::I)],
                },
            ],
            ulps: 0,
            plain: |a| {
                scaled_turn_rate(
                    &crate::test_support::race_places::numbers(),
                    race().shared.tables().view_share,
                    crate::math::x87_mem::Base::dword(a[0], 0),
                    &crate::test_support::own::scene().scratch_cell(),
                );
            },
        }]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("physics.ease_view_angles", &blocks(), 1200, 100);
    }
}
