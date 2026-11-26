//! The camera's shake, then its step. The shake offsets start at 0; in modes 1 .. 3 with the
//! wheels on the ground, the vertical speed change times `camera_frame_scale`, held within
//! `camera_frame_limit`, becomes `camera_shake_y`, and the shake is a random number / 65536 /
//! `k4096` times `three` times it. Both are 0 again with `still` set. Then
//! `physics::update_camera`.
//!
//! Refuses what `update_camera` refuses (everything written is put back).

use crate::errors::Refused;
use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::{int, ld, st};
use crate::physics::car_store::Car;
use crate::physics::figures::CAMERA_FRAME_LIMIT;
use crate::physics::flow::{hold_high_to, hold_low_to, negated};
use crate::physics::step_families::CameraInputs;
use crate::race::numbers_store::Numbers;
use crate::race::owner_shared::RaceShared;
use std::cell::Cell;

// Core: `rc2k_core::physics::camera_view::shakes` (the x87 steps stay).
fn steps(c: &CameraInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    {
        let mut shake = c.shared.line_and_shake_mut();
        shake.camera_shake_listener = 0;
        shake.camera_shake_y = 0;
    }
    if rc2k_core::physics::camera_view::shakes(car.camera_view, car.all_wheels_off) {
        start_shake_y(c.numbers, car, c.shared);
        // The holds work on a dword the shake's bits are copied into and out of.
        let y = Cell::new(c.shared.line_and_shake().camera_shake_y);
        hold_high_to(&y, CAMERA_FRAME_LIMIT);
        hold_low_to(&y, negated(CAMERA_FRAME_LIMIT));
        c.shared.line_and_shake_mut().camera_shake_y = y.get();
        let random = c.shared.random.next_random();
        set_listener_shake(c.numbers, random, c.shared);
        if c.still != 0 {
            let mut shake = c.shared.line_and_shake_mut();
            shake.camera_shake_y = 0;
            shake.camera_shake_listener = 0;
        }
    }
    crate::physics::update_camera::steps(c, car)
}

pub fn camera_frame(c: &CameraInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    steps(c, car)
}

// ---- the x87 arithmetic ----

/// `[camera_shake_y] = [vertical_speed_change] * [camera_frame_scale]`, as plain Rust over `X`.
fn start_shake_y(numbers: &Numbers, car: &Car, shared: &RaceShared) {
    let shake_y = car.vertical_speed_change.ld() * numbers.camera_frame_scale.ld();
    shared.line_and_shake_mut().camera_shake_y = st(shake_y);
}

/// `[camera_shake_listener] = (((int [random] / [k65536]) / [k4096]) * [three]) *
/// [camera_shake_y]`, as plain Rust over `X`.
fn set_listener_shake(numbers: &Numbers, random: u32, shared: &RaceShared) {
    let share = int(random as i32) / numbers.k65536.ld() / numbers.k4096.ld() * numbers.three.ld();
    let shake_y = ld(shared.line_and_shake().camera_shake_y);
    shared.line_and_shake_mut().camera_shake_listener = st(share * shake_y);
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::own::race;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    fn blocks() -> Vec<Block> {
        vec![
            Block {
                name: "camera_frame line 26",
                operands: vec![Operand::RaceBlock {
                    reads: &[(0x214098, In::F), (0x31A8E4, In::F)],
                    writes: &[(0x23763C, Out::F)],
                }],
                ulps: 0,
                plain: |_| {
                    start_shake_y(
                        &crate::test_support::race_places::numbers(),
                        &race().shared.car(),
                        &race().shared,
                    );
                },
            },
            Block {
                name: "camera_frame line 37",
                operands: vec![Operand::RaceBlock {
                    reads: &[
                        (0x1C5D40, In::F),
                        (0x1C5D98, In::F),
                        (0x1C5E28, In::F),
                        (0x22400C, In::I),
                        (0x23763C, In::F),
                    ],
                    writes: &[(0x237644, Out::F)],
                }],
                ulps: 0,
                plain: |_| {
                    set_listener_shake(
                        &crate::test_support::race_places::numbers(),
                        crate::test_support::own::scene().draw_work().scratch,
                        &race().shared,
                    );
                },
            },
        ]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("physics.camera_frame", &blocks(), 1200, 100);
    }
}
