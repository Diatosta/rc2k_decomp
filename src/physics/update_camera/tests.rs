use super::*;
use crate::math::x87_mem::view;
use crate::test_support::own::race;
use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

fn blocks() -> Vec<Block> {
    vec![
        Block {
            name: "update_camera line 64",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::I), (4, In::I), (8, In::I)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x1C5D98, In::F), (0x1C5DD4, In::F), (0x1C5E28, In::F)],
                    writes: &[(0x31A688, Out::I), (0x31A690, Out::I)],
                },
            ],
            ulps: 0,
            plain: |a| {
                set_camera_angles(
                    &mut race().shared.car_mut(),
                    &crate::test_support::race_places::numbers(),
                    *view(a[0], 0),
                );
            },
        },
        Block {
            name: "update_camera line 89",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::I), (4, In::I), (8, In::I)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x1C5D98, In::F)],
                    writes: &[(0x2062D8, Out::F), (0x2062DC, Out::F), (0x2062E0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                set_camera_vector(
                    &crate::test_support::race_places::numbers(),
                    &crate::test_support::own::race().frame.view_and_records,
                    *view(a[0], 0),
                );
            },
        },
        Block {
            name: "update_camera line 109",
            operands: vec![Operand::RaceBlock {
                reads: &[(0x1C5D48, In::F), (0x20631C, In::F), (0x31A6A0, In::I)],
                writes: &[(0x31A6A0, Out::F)],
            }],
            ulps: 0,
            plain: |_| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                // The block reads the zoom as a whole number (the 384 the step puts there).
                let zoom = car.camera_zoom.to_bits() as i32;
                set_camera_zoom(
                    &mut car,
                    &crate::test_support::race_places::numbers(),
                    &crate::test_support::own::race().frame.view_and_records,
                    zoom,
                );
            },
        },
        Block {
            name: "update_camera line 133",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (0, In::I),
                        (4, In::I),
                        (8, In::I),
                        (0x10, In::I),
                        (0x14, In::I),
                        (0x18, In::I),
                        (0x20, In::I),
                        (0x24, In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x1C5DA0, In::F), (0x213FC0, In::F)],
                    writes: &[
                        (0x206570, Out::F),
                        (0x206574, Out::F),
                        (0x2065C8, Out::F),
                        (0x2065CC, Out::F),
                        (0x2065D0, Out::F),
                        (0x206624, Out::F),
                        (0x206628, Out::F),
                        (0x20662C, Out::F),
                    ],
                },
            ],
            ulps: 0,
            plain: |a| {
                set_view_focus_points(
                    &race().shared.physics_tables(),
                    &crate::test_support::race_places::numbers(),
                    &race().frame.view_and_records,
                    &{
                        let word = |k: usize| crate::math::x87_mem::Base::dword(a[0], 4 * k);
                        Eyes {
                            driver: [word(0), word(1), word(2)],
                            driver_tilt: word(3),
                            interior: [word(4), word(5), word(6)],
                            interior_tilt: word(7),
                            bonnet_ahead: word(8),
                            bonnet_height: f32::from_bits(word(9)),
                            plain_bonnet_ahead: 0.0,
                        }
                    },
                );
            },
        },
        Block {
            name: "update_camera line 190",
            operands: vec![Operand::RaceBlock {
                reads: &[(0x319FE0, In::I), (0x31A668, In::I), (0x31A670, In::I)],
                writes: &[(0x31A674, Out::F)],
            }],
            ulps: 0,
            plain: |_| set_switch_share(&mut race().shared.car_mut()),
        },
        Block {
            name: "update_camera line 205",
            operands: vec![Operand::RaceBlock {
                reads: &[
                    (0x208B5C, In::I),
                    (0x208B60, In::I),
                    (0x208B64, In::I),
                    (0x208B68, In::I),
                    (0x208B6C, In::I),
                    (0x208B70, In::I),
                    (0x31A674, In::F),
                ],
                writes: &[(0x208B50, Out::I), (0x208B54, Out::I), (0x208B58, Out::I)],
            }],
            ulps: 0,
            plain: |_| {
                blend_start_angles(&mut race().physics.camera_mut(), &race().shared.car());
            },
        },
        Block {
            name: "update_camera line 235",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x1C5D98, In::F), (0x31A674, In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[],
                    writes: &[(0, Out::I)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let result = switch_blend_in_65536ths(
                    race().shared.car().camera_switch_share,
                    &crate::test_support::race_places::numbers(),
                    view::<crate::memory::session::Float>(a[0], 0).get(),
                    view::<crate::memory::session::Float>(a[1], 0).get(),
                );
                view::<std::sync::atomic::AtomicU32>(a[3], 0)
                    .store(result, std::sync::atomic::Ordering::Relaxed);
            },
        },
        Block {
            name: "update_camera line 257",
            operands: vec![Operand::RaceBlock {
                reads: &[(0x208BF0, In::I)],
                writes: &[(0x31A6A0, Out::F)],
            }],
            ulps: 0,
            plain: |_| {
                set_zoom_from_blend_word(&race().physics.camera(), &mut race().shared.car_mut());
            },
        },
        Block {
            name: "update_camera line 266",
            operands: vec![Operand::RaceBlock {
                reads: &[(0x208B30, In::I), (0x208B34, In::I), (0x208B38, In::I)],
                writes: &[(0x1CCD80, Out::I)],
            }],
            ulps: 0,
            plain: |_| {
                let flat_depth =
                    camera_offset_length(&crate::test_support::own::race().physics.camera());
                crate::test_support::own::race()
                    .course
                    .course
                    .borrow_mut()
                    .flat_depth = flat_depth;
            },
        },
    ]
}

#[test]
fn x87_blocks_matches_the_assembly() {
    sparse("physics.update_camera", &blocks(), 1200, 100);
}
