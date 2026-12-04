use super::*;
use crate::physics::store::place;

/// The damage model as the test's buffer holds it.
fn dm(base: usize) -> &'static mut DamageModel {
    crate::physics::store::model_in_test_buffer(base)
}
use crate::math::x87_mem::view;
use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse_at};

fn blocks() -> Vec<Block> {
    vec![
        Block {
            name: "damage_wear line 36",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(brake_share), In::F),
                        (place!(wear_rates[3]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A284, In::F)],
                    writes: &[(0x31A284, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_heat[0];
                *g = add_wear(dm(a[0]), dm(a[0]).wear_rates[3], dm(a[0]).brake_share, *g);
            },
        },
        Block {
            name: "damage_wear line 47",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(brake_share), In::F),
                        (place!(wear_rates[3]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A288, In::F)],
                    writes: &[(0x31A288, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_heat[1];
                *g = add_wear(dm(a[0]), dm(a[0]).wear_rates[3], dm(a[0]).brake_share, *g);
            },
        },
        Block {
            name: "damage_wear line 58",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(wear_step), In::F), (place!(wear_rates[4]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A284, In::F)],
                    writes: &[(0x31A284, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_heat[0];
                *g = subtract_rate(dm(a[0]), dm(a[0]).wear_rates[4], *g);
            },
        },
        Block {
            name: "damage_wear line 69",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(wear_step), In::F), (place!(wear_rates[4]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A288, In::F)],
                    writes: &[(0x31A288, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_heat[1];
                *g = subtract_rate(dm(a[0]), dm(a[0]).wear_rates[4], *g);
            },
        },
        Block {
            name: "damage_wear line 80",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(drive_a_extrapolated_share), In::F),
                        (place!(wear_rates[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A27C, In::F)],
                    writes: &[(0x31A27C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.damper_wear[0];
                *g = add_wear(
                    dm(a[0]),
                    dm(a[0]).wear_rates[5],
                    dm(a[0]).drive_a_extrapolated_share,
                    *g,
                );
            },
        },
        Block {
            name: "damage_wear line 91",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(drive_b_extrapolated_share), In::F),
                        (place!(wear_rates[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A280, In::F)],
                    writes: &[(0x31A280, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.damper_wear[1];
                *g = add_wear(
                    dm(a[0]),
                    dm(a[0]).wear_rates[5],
                    dm(a[0]).drive_b_extrapolated_share,
                    *g,
                );
            },
        },
        Block {
            name: "damage_wear line 102",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(wear_step), In::F), (place!(wear_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A27C, In::F)],
                    writes: &[(0x31A27C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.damper_wear[0];
                *g = subtract_rate(dm(a[0]), dm(a[0]).wear_rates[6], *g);
            },
        },
        Block {
            name: "damage_wear line 113",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(wear_step), In::F), (place!(wear_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A280, In::F)],
                    writes: &[(0x31A280, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.damper_wear[1];
                *g = subtract_rate(dm(a[0]), dm(a[0]).wear_rates[6], *g);
            },
        },
        Block {
            name: "damage_wear line 124",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(wear_rates[7]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A278, In::F)],
                    writes: &[(0x31A278, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_fade;
                *g = add_wear(dm(a[0]), dm(a[0]).wear_rates[7], dm(a[0]).on_surface_5, *g);
            },
        },
        Block {
            name: "damage_wear line 135",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(wear_step), In::F), (place!(wear_rates[8]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A278, In::F)],
                    writes: &[(0x31A278, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_fade;
                *g = subtract_rate(dm(a[0]), dm(a[0]).wear_rates[8], *g);
            },
        },
        Block {
            name: "damage_wear line 146",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(brake_share), In::F),
                        (place!(wear_rates[9]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A278, In::F)],
                    writes: &[(0x31A278, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_fade;
                *g = subtract_wear(dm(a[0]), dm(a[0]).wear_rates[9], dm(a[0]).brake_share, *g);
            },
        },
        Block {
            name: "damage_wear line 159",
            operands: vec![Operand::Buffer {
                reads: &[
                    (place!(engine_speed_share), In::F),
                    (place!(cooling_capacity), In::F),
                ],
                writes: &[(place!(overheat_excess), Out::F)],
            }],
            ulps: 0,
            plain: |a| lerp_gap(dm(a[0])),
        },
        Block {
            name: "damage_wear line 166",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(overheat_excess), In::F),
                        (place!(wear_rates[0]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A28C, In::F)],
                    writes: &[(0x31A28C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_heat;
                *g = add_wear(
                    dm(a[0]),
                    dm(a[0]).wear_rates[0],
                    dm(a[0]).overheat_excess,
                    *g,
                );
            },
        },
        Block {
            name: "damage_wear line 177",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(wear_step), In::F), (place!(wear_rates[1]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A28C, In::F)],
                    writes: &[(0x31A28C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_heat;
                *g = subtract_rate(dm(a[0]), dm(a[0]).wear_rates[1], *g);
            },
        },
        Block {
            name: "damage_wear line 188",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(wear_step), In::F),
                        (place!(speed_share), In::F),
                        (place!(wear_rates[2]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A28C, In::F)],
                    writes: &[(0x31A28C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_heat;
                *g = subtract_wear(dm(a[0]), dm(a[0]).wear_rates[2], dm(a[0]).speed_share, *g);
            },
        },
        Block {
            name: "damage_wear line 201",
            operands: vec![Operand::Buffer {
                reads: &[(place!(stiffness_body_factor), In::F)],
                writes: &[(place!(stiffness_body_factor), Out::F)],
            }],
            ulps: 0,
            plain: |a| {
                dm(a[0]).stiffness_body_factor = squared(dm(a[0]).stiffness_body_factor);
            },
        },
        Block {
            name: "damage_wear line 208",
            operands: vec![Operand::Buffer {
                reads: &[(place!(stiffness_suspension_factor), In::F)],
                writes: &[(place!(stiffness_suspension_factor), Out::F)],
            }],
            ulps: 0,
            plain: |a| {
                dm(a[0]).stiffness_suspension_factor =
                    squared(dm(a[0]).stiffness_suspension_factor);
            },
        },
        Block {
            name: "damage_wear line 215",
            operands: vec![Operand::Buffer {
                reads: &[(place!(ride_height_body_factor), In::F)],
                writes: &[(place!(ride_height_body_factor), Out::F)],
            }],
            ulps: 0,
            plain: |a| {
                dm(a[0]).ride_height_body_factor = squared(dm(a[0]).ride_height_body_factor);
            },
        },
        Block {
            name: "damage_wear line 223",
            operands: vec![Operand::Buffer {
                reads: &[
                    (place!(speed_share), In::F),
                    (place!(point_surface_copy), In::F),
                    (place!(wheels_down), In::F),
                    (place!(stiffness_suspension_factor), In::F),
                    (place!(stiffness_body_factor), In::F),
                    (place!(ride_height_body_factor), In::F),
                    (place!(figures[32]), In::F),
                ],
                writes: &[
                    (place!(roughness_wear_base), Out::F),
                    (place!(body_roughness_wear), Out::F),
                    (place!(suspension_roughness_wear), Out::F),
                ],
            }],
            ulps: 0,
            plain: |a| hit_figures(dm(a[0])),
        },
        Block {
            name: "damage_wear line 252",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::I)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[
                        (place!(surface_blend), In::F),
                        (place!(wear_figure_scale), In::F),
                    ],
                    writes: &[(place!(wear_figure), Out::F)],
                },
                Operand::Buffer {
                    reads: &[(0, In::I)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                blend_wear_figures(*view::<i32>(a[0], 0), dm(a[1]), *view::<i32>(a[2], 0));
            },
        },
    ]
}

#[test]
fn x87_blocks_matches_the_assembly() {
    // The plain code rounds to nearest, the mode the damage model always runs in.
    sparse_at("physics.damage_wear", &blocks(), 1200, 100, &[0x027F]);
}
