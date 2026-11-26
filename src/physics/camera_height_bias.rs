//! With the mode's bias flag not 0: `camera_distance` / `camera_bias_limit`, held to 0 ..= 1
//! (1 less it for a negative flag), times `k65536` times `camera_bias_scale`, rounded to an
//! integer into `camera_height_bias` and added to the camera's height.

use crate::math::cell_x87::CellX87;
use crate::math::x87_float::to_int;
use crate::math::x87_float::{X, ld};
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::memory::session::DrawArc;
use crate::physics::camera_view::record;
use crate::physics::car_store::Car;
use crate::physics::flow::{ZERO_BITS as ZERO, hold_high, hold_low_bits};
use crate::race::groups_store::ViewAndRecords;
use crate::race::numbers_store::Numbers;
use std::cell::Cell;

/// The exact version, for `physics::update_camera`.
pub fn camera_height_bias(
    numbers: &Numbers,
    view_records: &DrawArc<ViewAndRecords>,
    car: &mut Car,
) -> Result<(), crate::errors::BadInput> {
    let scratch = Cell::new(0);
    let view_record = record(view_records, car)?;
    if view_record.height_bias == 0 {
        return Ok(());
    }
    distance_share(&view_records.borrow(), &scratch);
    hold_low_bits(&scratch, ZERO);
    hold_high(&scratch, &numbers.one);
    if (view_record.height_bias as i32) < 0 {
        share_left(&scratch);
    }
    bias_in_units(numbers, &view_records.borrow(), &scratch);
    let bias = scratch.get();
    view_records.borrow_mut().view_vars.camera_height_bias = bias;
    car.camera_position
        .set_bits_at(1, car.camera_position.bits_at(1).wrapping_add(bias));
    Ok(())
}

// ---- the x87 arithmetic ----

/// `[scratch] = [camera_distance] / [camera_bias_limit]`, as plain Rust over `X`.
fn distance_share(view_records: &ViewAndRecords, scratch: &Cell<u32>) {
    scratch
        .st(ld(view_records.view_vars.camera_distance)
            / ld(view_records.view_vars.camera_bias_limit));
}

/// `[scratch] = 1 - [scratch]`, as plain Rust over `X`.
fn share_left(scratch: &Cell<u32>) {
    scratch.st(X(1.0) - scratch.ld());
}

/// `int [scratch] = ([scratch] * [k65536]) * [camera_bias_scale]`, as plain Rust over `X`.
fn bias_in_units(numbers: &Numbers, view_and_records: &ViewAndRecords, scratch: &Cell<u32>) {
    let bias =
        scratch.ld() * numbers.k65536.ld() * ld(view_and_records.view_vars.camera_bias_scale);
    scratch.set(to_int(bias) as u32);
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    fn blocks() -> Vec<Block> {
        vec![
            Block {
                name: "camera_height_bias line 24",
                operands: vec![Operand::RaceBlock {
                    reads: &[(0x206290, In::F), (0x20631C, In::F)],
                    writes: &[(0x22400C, Out::F)],
                }],
                ulps: 0,
                plain: |_| {
                    distance_share(
                        &crate::test_support::own::race()
                            .frame
                            .view_and_records
                            .borrow(),
                        &crate::test_support::own::scene().scratch_cell(),
                    );
                },
            },
            Block {
                name: "camera_height_bias line 33",
                operands: vec![Operand::RaceBlock {
                    reads: &[(0x22400C, In::F)],
                    writes: &[(0x22400C, Out::F)],
                }],
                ulps: 0,
                plain: |_| {
                    share_left(&crate::test_support::own::scene().scratch_cell());
                },
            },
            Block {
                name: "camera_height_bias line 40",
                operands: vec![Operand::RaceBlock {
                    reads: &[(0x1C5D98, In::F), (0x20628C, In::F), (0x22400C, In::F)],
                    writes: &[(0x22400C, Out::I)],
                }],
                ulps: 0,
                plain: |_| {
                    bias_in_units(
                        &crate::test_support::race_places::numbers(),
                        &crate::test_support::own::race()
                            .frame
                            .view_and_records
                            .borrow(),
                        &crate::test_support::own::scene().scratch_cell(),
                    );
                },
            },
        ]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("physics.camera_height_bias", &blocks(), 1200, 100);
    }
}
