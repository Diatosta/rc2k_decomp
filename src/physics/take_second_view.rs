//! `physics::take_first_view` for the second view: the offset plus `camera_shake_x` into
//! `view_b_offset`; the turn and point figures into `view_b_turn` and `view_b_point`; the shares
//! into `view_b_shares`; the heading into `view_b_heading`; the next two halved (arithmetic shift)
//! unless the mode before (`camera_blend_view`) is 1, 2 or 3, into `view_b_pitch` and
//! `view_b_roll`.

use crate::physics::camera_store::CameraWork;
use crate::physics::car_store::Car;
use crate::physics::take_first_view::shaken_offset;
use crate::race::line_shake_store::LineAndShake;
use crate::race::view_vars_store::ViewRecord;

/// The exact version, for `physics::update_camera`: `s` the view's record.
pub fn take_second_view(camera: &mut CameraWork, car: &Car, s: &ViewRecord, shake: &LineAndShake) {
    camera.view_b_offset = shaken_offset(s.offset_bits(), shake);
    crate::physics::take_first_view::take_figures(
        s,
        [
            &mut camera.view_b_turn,
            &mut camera.view_b_point,
            &mut camera.view_b_shares,
        ],
        [&mut camera.view_b_aux, &mut camera.view_b_aux_2],
    );
    camera.view_b_heading = car.car_heading;
    let [pitch, roll] = rc2k_core::physics::camera_view::view_turns(
        [car.car_pitch, car.car_roll],
        !matches!(car.camera_blend_view, 1..=3),
    );
    camera.view_b_pitch = pitch as i32;
    camera.view_b_roll = roll as i32;
}

// ---- the x87 arithmetic ----

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::own::race;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    fn blocks() -> Vec<Block> {
        vec![Block {
            name: "take_second_view line 22",
            operands: vec![
                Operand::Buffer {
                    reads: &[(4, In::F), (8, In::F), (0xC, In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x237638, In::F), (0x23763C, In::F), (0x237640, In::F)],
                    writes: &[(0x208BB0, Out::F), (0x208BB4, Out::F), (0x208BB8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                race().physics.camera_mut().view_b_offset = shaken_offset(
                    [4, 8, 0xC].map(|o| crate::math::x87_mem::Base::dword(a[0], o)),
                    &crate::test_support::own::race().shared.line_and_shake(),
                );
            },
        }]
    }

    #[test]
    fn x87_blocks_matches_the_assembly() {
        sparse("physics.take_second_view", &blocks(), 1200, 100);
    }
}
