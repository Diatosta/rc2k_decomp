use super::*;
use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::compare;
use crate::physics::store::place;
use crate::test_support::own::race;

/// The status word of the engine's speed against its limit times the factor.
fn over_limit_status(car: &Car, m: &DamageModel) -> u16 {
    compare(
        car.engine_speed_limit.ld() * crate::math::x87_float::ld(m.engine_limit_factor),
        car.engine_speed.ld(),
    )
}

/// The damage model as the test's buffer holds it.
fn dm(base: usize) -> &'static mut DamageModel {
    crate::physics::store::model_in_test_buffer(base)
}
use crate::math::x87_mem::Base;
use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse_at};

fn blocks() -> Vec<Block> {
    vec![
        Block {
            name: "damage_factors line 39",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x319FF8, In::I), (0x31A008, In::I), (0x31A00C, In::I)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(place!(fixed_point_scale), In::F)],
                    writes: &[
                        (place!(ride_height_share), Out::F),
                        (place!(stiffness_share), Out::F),
                        (place!(brake_balance_share), Out::F),
                    ],
                },
            ],
            ulps: 0,
            plain: |a| scale_car_figures(&race().shared.car(), dm(a[1])),
        },
        Block {
            name: "damage_factors line 53",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(stiffness_share), In::F),
                        (place!(wheel_stiffness_lerp[0]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A420, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_stiffness[0] =
                    wheel_stiffness_from_share(dm(a[0]), dm(a[0]).wheel_stiffness_lerp[0]);
            },
        },
        Block {
            name: "damage_factors line 63",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(ride_height_share), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A410, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_ride_height[0] = wheel_ride_height_from_share(dm(a[0]));
            },
        },
        Block {
            name: "damage_factors line 71",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_top), In::F), (place!(gauge_low), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A410, Out::F), (0x31A420, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let car = &mut *car;
                let worn_out = worn_out_wheel(dm(a[0]));
                car.wheel_stiffness[0] = worn_out.stiffness;
                car.wheel_ride_height[0] = worn_out.ride_height;
            },
        },
        Block {
            name: "damage_factors line 81",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(stiffness_share), In::F),
                        (place!(wheel_stiffness_lerp[1]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A424, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_stiffness[1] =
                    wheel_stiffness_from_share(dm(a[0]), dm(a[0]).wheel_stiffness_lerp[1]);
            },
        },
        Block {
            name: "damage_factors line 91",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(ride_height_share), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A414, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_ride_height[1] = wheel_ride_height_from_share(dm(a[0]));
            },
        },
        Block {
            name: "damage_factors line 99",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_top), In::F), (place!(gauge_low), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A414, Out::F), (0x31A424, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let car = &mut *car;
                let worn_out = worn_out_wheel(dm(a[0]));
                car.wheel_stiffness[1] = worn_out.stiffness;
                car.wheel_ride_height[1] = worn_out.ride_height;
            },
        },
        Block {
            name: "damage_factors line 109",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(stiffness_share), In::F),
                        (place!(wheel_stiffness_lerp[2]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A428, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_stiffness[2] =
                    wheel_stiffness_from_share(dm(a[0]), dm(a[0]).wheel_stiffness_lerp[2]);
            },
        },
        Block {
            name: "damage_factors line 119",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(ride_height_share), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A418, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_ride_height[2] = wheel_ride_height_from_share(dm(a[0]));
            },
        },
        Block {
            name: "damage_factors line 127",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_top), In::F), (place!(gauge_low), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A418, Out::F), (0x31A428, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let car = &mut *car;
                let worn_out = worn_out_wheel(dm(a[0]));
                car.wheel_stiffness[2] = worn_out.stiffness;
                car.wheel_ride_height[2] = worn_out.ride_height;
            },
        },
        Block {
            name: "damage_factors line 137",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(stiffness_share), In::F),
                        (place!(wheel_stiffness_lerp[3]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A42C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_stiffness[3] =
                    wheel_stiffness_from_share(dm(a[0]), dm(a[0]).wheel_stiffness_lerp[3]);
            },
        },
        Block {
            name: "damage_factors line 147",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(ride_height_share), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A41C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                crate::test_support::own::race()
                    .shared
                    .car_mut()
                    .wheel_ride_height[3] = wheel_ride_height_from_share(dm(a[0]));
            },
        },
        Block {
            name: "damage_factors line 155",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_top), In::F), (place!(gauge_low), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[],
                    writes: &[(0x31A41C, Out::F), (0x31A42C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let car = &mut *car;
                let worn_out = worn_out_wheel(dm(a[0]));
                car.wheel_stiffness[3] = worn_out.stiffness;
                car.wheel_ride_height[3] = worn_out.ride_height;
            },
        },
        Block {
            name: "damage_factors line 164",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[
                        (0x31A018, In::F),
                        (0x31A1B0, In::F),
                        (0x31A410, In::F),
                        (0x31A414, In::F),
                        (0x31A418, In::F),
                        (0x31A41C, In::F),
                        (0x31A420, In::F),
                        (0x31A424, In::F),
                        (0x31A428, In::F),
                        (0x31A42C, In::F),
                    ],
                    writes: &[(0x31A430, Out::F), (0x31A434, Out::F)],
                },
                Operand::Buffer {
                    reads: &[(place!(quarter), In::F)],
                    writes: &[(place!(scratch), Out::F), (place!(drive_kind), Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[1]).scratch = means_and_engine_speed(&mut race().shared.car_mut(), dm(a[1]));
            },
        },
        Block {
            name: "damage_factors line 186",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_top), In::F), (place!(scratch), In::F)],
                    writes: &[
                        (place!(scratch), Out::F),
                        (place!(engine_speed_share), Out::F),
                    ],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A184, In::F), (0x31A1B4, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[0]).scratch =
                    engine_speed_share_step(&race().shared.car(), dm(a[0]), dm(a[0]).scratch);
            },
        },
        Block {
            name: "damage_factors line 198",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_top), In::F),
                        (place!(scratch), In::F),
                        (place!(speed_range), In::F),
                    ],
                    writes: &[
                        (place!(scratch), Out::F),
                        (place!(speed_share), Out::F),
                        (place!(point_surface_copy), Out::F),
                    ],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A184, In::F), (0x31A190, In::F), (0x31A930, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[0]).scratch =
                    speed_share_step(&race().shared.car(), dm(a[0]), dm(a[0]).scratch);
            },
        },
        Block {
            name: "damage_factors line 213",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(scratch), In::F), (place!(speed_range), In::F)],
                    writes: &[
                        (place!(scratch), Out::F),
                        (place!(drive_a_slip_share), Out::F),
                    ],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A184, In::F), (0x31A194, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[0]).scratch =
                    drive_a_slip_step(&race().shared.car(), dm(a[0]), dm(a[0]).scratch);
            },
        },
        Block {
            name: "damage_factors line 225",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(scratch), In::F),
                        (place!(speed_range), In::F),
                        (place!(figures[31]), In::F),
                    ],
                    writes: &[
                        (place!(scratch), Out::F),
                        (place!(drive_b_slip_share), Out::F),
                    ],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A184, In::F), (0x31A190, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[0]).drive_b_slip_share = speed_gap_share(dm(a[0]), dm(a[0]).scratch);
                dm(a[0]).scratch = extrapolated_gap(
                    &race().shared.car(),
                    dm(a[0]),
                    &crate::test_support::own::race().shared.car().drive_speed_a,
                    &crate::test_support::own::race().shared.car().drive_speed_a,
                );
            },
        },
        Block {
            name: "damage_factors line 239",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(scratch), In::F),
                        (place!(speed_range), In::F),
                        (place!(figures[31]), In::F),
                    ],
                    writes: &[
                        (place!(scratch), Out::F),
                        (place!(drive_a_extrapolated_share), Out::F),
                    ],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A184, In::F), (0x31A194, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[0]).drive_a_extrapolated_share = speed_gap_share(dm(a[0]), dm(a[0]).scratch);
                dm(a[0]).scratch = extrapolated_gap(
                    &race().shared.car(),
                    dm(a[0]),
                    &crate::test_support::own::race().shared.car().drive_speed_b,
                    &crate::test_support::own::race().shared.car().drive_speed_b,
                );
            },
        },
        Block {
            name: "damage_factors line 253",
            operands: vec![Operand::Buffer {
                reads: &[(place!(scratch), In::F), (place!(speed_range), In::F)],
                writes: &[
                    (place!(drive_b_extrapolated_share), Out::F),
                    (place!(wheels_down), Out::F),
                ],
            }],
            ulps: 0,
            plain: |a| finish_shares(dm(a[0]), dm(a[0]).scratch),
        },
        Block {
            name: "damage_factors line 262",
            operands: vec![Operand::Buffer {
                reads: &[],
                writes: &[(place!(wheels_down), Out::F)],
            }],
            ulps: 0,
            plain: |a| dm(a[0]).wheels_down = 1.0,
        },
        Block {
            name: "damage_factors line 268",
            operands: vec![Operand::Buffer {
                reads: &[],
                writes: &[(place!(brake_share), Out::F)],
            }],
            ulps: 0,
            plain: |a| dm(a[0]).brake_share = 0.0,
        },
        Block {
            name: "damage_factors line 276",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x31A614, In::I)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(place!(fixed_point_scale), In::F)],
                    writes: &[(place!(brake_share), Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| brake_share_step(&race().shared.car(), dm(a[1])),
        },
        Block {
            name: "damage_factors line 287",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x31A1B0, In::F), (0x31A1B4, In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(place!(engine_limit_factor), In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[],
                    writes: &[(0, Out::H)],
                },
            ],
            ulps: 0,
            plain: |a| a[2].set_word(0, over_limit_status(&race().shared.car(), dm(a[1]))),
        },
        Block {
            name: "damage_factors line 302",
            operands: vec![Operand::Buffer {
                reads: &[],
                writes: &[(place!(on_surface_5), Out::F)],
            }],
            ulps: 0,
            plain: |a| dm(a[0]).on_surface_5 = 0.0,
        },
        Block {
            name: "damage_factors line 322",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x31A180, In::F), (0x31A208, In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[
                        (place!(speed_range), In::F),
                        (place!(hit_divisor), In::F),
                        (place!(gauge_rates[21]), In::F),
                    ],
                    writes: &[(place!(scratch), Out::F), (place!(hit_size), Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                dm(a[1]).scratch = hit_size_and_dive(&race().shared.car(), dm(a[1]));
            },
        },
        Block {
            name: "damage_factors line 337",
            operands: vec![Operand::Buffer {
                reads: &[(place!(scratch), In::F), (place!(gauge_rates[20]), In::F)],
                writes: &[(place!(scratch), Out::F)],
            }],
            ulps: 0,
            plain: |a| {
                dm(a[0]).scratch = square_dive(dm(a[0]), dm(a[0]).scratch);
            },
        },
        Block {
            name: "damage_factors line 350",
            operands: vec![Operand::Buffer {
                reads: &[
                    (place!(half), In::F),
                    (place!(quarter), In::F),
                    (place!(scratch), In::F),
                    (place!(wheel_loads[0]), In::F),
                    (place!(wheel_loads[1]), In::F),
                    (place!(wheel_loads[2]), In::F),
                    (place!(wheel_loads[3]), In::F),
                    (place!(wheel_load_mean), In::F),
                ],
                writes: &[
                    (place!(scratch), Out::F),
                    (place!(wheel_loads[0]), Out::F),
                    (place!(wheel_loads[1]), Out::F),
                    (place!(wheel_loads[2]), Out::F),
                    (place!(wheel_loads[3]), Out::F),
                    (place!(wheel_load_mean), Out::F),
                ],
            }],
            ulps: 0,
            plain: |a| blend_wheel_loads_noting_half_mean(dm(a[0])),
        },
    ]
}

#[test]
fn x87_blocks_matches_the_assembly() {
    // The plain code rounds to nearest, the mode the damage model always runs in.
    sparse_at("physics.damage_factors", &blocks(), 1200, 100, &[0x027F]);
}
