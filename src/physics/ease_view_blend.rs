//! With the mode record's blend and change time not 0: the share done
//! (`physics/camera_view.rs`; 1 less it for a blend below 0) between `view_shift_a` and
//! `view_shift_b` goes into `camera_zoom`, and between `view_shift_c` and `view_shift_d`, times
//! `k65536`, negated and rounded, into `camera_offset_z`.

use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::to_int;
use crate::math::x87_float::{X, ld};
use crate::physics::camera_view::{record, share_done};
use crate::physics::car_store::Car;
use crate::physics::step_families::CameraInputs;
use crate::race::owner_shared::RaceShared;

/// The exact version, for `physics::update_camera`.
pub fn ease_view_blend(c: &CameraInputs<'_>, car: &mut Car) -> Result<(), crate::errors::BadInput> {
    let view_record = record(c.view_records, car)?;
    if view_record.blend == 0 || view_record.change_time == 0 {
        return Ok(());
    }
    share_done(c.shared, car, &view_record);
    if (view_record.blend as i32) < 0 {
        flip_share(c.shared);
    }
    ease_camera(c, car);
    Ok(())
}

// ---- the x87 arithmetic ----

/// `[view_share] = 1 - [view_share]` as plain Rust over `X`.
fn flip_share(shared: &RaceShared) {
    let share = shared.tables().view_share.ld();
    shared.tables_mut().view_share.st(X(1.0) - share);
}

/// The camera's zoom and depth offset eased by the share done, as plain Rust over `X`, on the
/// variables named below (`[name]`: a float; `int [..]`: a whole number):
/// `[camera_zoom] = (([view_shift_b] - [view_shift_a]) * [view_share]) + [view_shift_a]`
/// `int [camera_offset_z] = -(((([view_shift_d] - [view_shift_c]) * [view_share]) + [view_shift_c])
///  * [k65536])`
fn ease_camera(c: &CameraInputs<'_>, car: &mut Car) {
    let camera = c.camera.borrow();
    let share =
        |from: f32, to: f32| (ld(to) - ld(from)) * c.shared.tables().view_share.ld() + ld(from);
    car.camera_zoom
        .st(share(camera.view_shift_a, camera.view_shift_b));
    let offset = -(share(camera.view_shift_c, camera.view_shift_d) * c.numbers.k65536.ld());
    drop(camera);
    c.camera.borrow_mut().camera_offset_z = to_int(offset) as u32;
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::own::race;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    fn blocks() -> Vec<Block> {
        vec![
            Block {
                name: "ease_view_blend line 27",
                operands: vec![Operand::RaceBlock {
                    reads: &[(0x205260, In::F)],
                    writes: &[(0x205260, Out::F)],
                }],
                ulps: 0,
                plain: |_| flip_share(&race().shared),
            },
            Block {
                name: "ease_view_blend line 34",
                operands: vec![Operand::RaceBlock {
                    reads: &[
                        (0x1C5D98, In::F),
                        (0x205260, In::F),
                        (0x208B20, In::F),
                        (0x208B24, In::F),
                        (0x208B28, In::F),
                        (0x208B2C, In::F),
                    ],
                    writes: &[(0x208B38, Out::I), (0x31A6A0, Out::F)],
                }],
                ulps: 0,
                plain: |_| {
                    let numbers = crate::test_support::race_places::numbers();
                    let inputs = crate::physics::step_inputs::StepInputs::of(
                        crate::test_support::own::race(),
                    )
                    .camera();
                    ease_camera(
                        &CameraInputs {
                            numbers: &numbers,
                            ..inputs
                        },
                        &mut crate::test_support::own::race().shared.car_mut(),
                    );
                },
            },
        ]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("physics.ease_view_blend", &blocks(), 1200, 100);
    }
}
