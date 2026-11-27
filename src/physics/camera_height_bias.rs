//! With the mode's bias flag not 0: `camera_distance` / `camera_bias_limit`, held to 0 ..= 1
//! (1 less it for a negative flag), times `k65536` times `camera_bias_scale`, rounded to an
//! integer into `camera_height_bias` and added to the camera's height.

use crate::math::x87_float::to_int;
use crate::math::x87_float::{X, ld, stf};
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::memory::session::DrawArc;
use crate::physics::camera_view::record;
use crate::physics::car_store::Car;
use crate::physics::flow::{ZERO_BITS as ZERO, hold_high_plain, hold_low_plain};
use crate::race::groups_store::ViewAndRecords;
use crate::race::numbers_store::Numbers;

/// The exact version, for `physics::update_camera`.
pub fn camera_height_bias(
    numbers: &Numbers,
    view_records: &DrawArc<ViewAndRecords>,
    car: &mut Car,
) -> Result<(), crate::errors::BadInput> {
    let view_record = record(view_records, car)?;
    if view_record.height_bias == 0 {
        return Ok(());
    }
    let mut share = distance_share(&view_records.borrow());
    hold_low_plain(&mut share, f32::from_bits(ZERO));
    hold_high_plain(&mut share, numbers.one.get());
    if (view_record.height_bias as i32) < 0 {
        share = share_left(share);
    }
    let bias = bias_in_units(numbers, &view_records.borrow(), share);
    view_records.borrow_mut().view_vars.camera_height_bias = bias;
    car.camera_position
        .set_bits_at(1, car.camera_position.bits_at(1).wrapping_add(bias));
    Ok(())
}

// ---- the x87 arithmetic ----

/// The camera's distance over its bias limit, as a float.
fn distance_share(view_records: &ViewAndRecords) -> f32 {
    stf(ld(view_records.view_vars.camera_distance) / ld(view_records.view_vars.camera_bias_limit))
}

/// 1 less the `share`, as a float.
fn share_left(share: f32) -> f32 {
    stf(X(1.0) - ld(share))
}

/// The bias in units: the `share` x `k65536` x `camera_bias_scale`, rounded to a whole number.
fn bias_in_units(numbers: &Numbers, view_and_records: &ViewAndRecords, share: f32) -> u32 {
    let bias = ld(share) * numbers.k65536.ld() * ld(view_and_records.view_vars.camera_bias_scale);
    to_int(bias) as u32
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
                    let share = distance_share(
                        &crate::test_support::own::race()
                            .frame
                            .view_and_records
                            .borrow(),
                    );
                    crate::test_support::own::scene().draw_work_mut().scratch = share.to_bits();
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
                    let scene = crate::test_support::own::scene();
                    let share = share_left(f32::from_bits(scene.draw_work().scratch));
                    scene.draw_work_mut().scratch = share.to_bits();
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
                    let scene = crate::test_support::own::scene();
                    let share = f32::from_bits(scene.draw_work().scratch);
                    let bias = bias_in_units(
                        &crate::test_support::race_places::numbers(),
                        &crate::test_support::own::race()
                            .frame
                            .view_and_records
                            .borrow(),
                        share,
                    );
                    scene.draw_work_mut().scratch = bias;
                },
            },
        ]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("physics.camera_height_bias", &blocks(), 1200, 100);
    }
}
