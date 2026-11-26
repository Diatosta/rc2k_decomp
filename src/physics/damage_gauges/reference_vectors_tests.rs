use super::*;
use crate::math::x87_mem::view;
use crate::memory::session::PlainFloat;
use crate::physics::store::place;
use crate::test_support::own::race;

/// The damage model as the test's buffer holds it.
fn dm(base: usize) -> &'static mut DamageModel {
    crate::physics::store::model_in_test_buffer(base)
}
use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse_at};

fn blocks() -> Vec<Block> {
    vec![
        Block {
            name: "damage_gauges line 45",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[0]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A290, In::F)],
                    writes: &[(0x31A290, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_damage;
                *g = add_product(dm(a[0]).gauge_rates[0], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 55",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[1]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A294, In::F)],
                    writes: &[(0x31A294, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.exhaust_damage;
                *g = add_product(dm(a[0]).gauge_rates[1], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 65",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[2]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A29C, In::F)],
                    writes: &[(0x31A29C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.cooling_damage;
                *g = add_product(dm(a[0]).gauge_rates[2], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 75",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[3]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A0, In::F)],
                    writes: &[(0x31A2A0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.clutch_damage;
                *g = add_product(dm(a[0]).gauge_rates[3], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 85",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[4]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A4, In::F)],
                    writes: &[(0x31A2A4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.differential_damage;
                *g = add_product(dm(a[0]).gauge_rates[4], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 95",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[5]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2E8, In::F)],
                    writes: &[(0x31A2E8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.electrics_damage;
                *g = add_product(dm(a[0]).gauge_rates[5], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 105",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2EC, In::F)],
                    writes: &[(0x31A2EC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[0];
                *g = add_product(dm(a[0]).gauge_rates[6], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 115",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F0, In::F)],
                    writes: &[(0x31A2F0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[1];
                *g = add_product(dm(a[0]).gauge_rates[6], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 125",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F4, In::F)],
                    writes: &[(0x31A2F4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[2];
                *g = add_product(dm(a[0]).gauge_rates[6], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 135",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F8, In::F)],
                    writes: &[(0x31A2F8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[3];
                *g = add_product(dm(a[0]).gauge_rates[6], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 145",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2FC, In::F)],
                    writes: &[(0x31A2FC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[4];
                *g = add_product(dm(a[0]).gauge_rates[6], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 155",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[6]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A300, In::F)],
                    writes: &[(0x31A300, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[5];
                *g = add_product(dm(a[0]).gauge_rates[6], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 165",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[7]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A308, In::F)],
                    writes: &[(0x31A308, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.steering_damage;
                *g = add_product(dm(a[0]).gauge_rates[7], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 175",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[8]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A30C, In::F)],
                    writes: &[(0x31A30C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[0];
                *g = add_product(dm(a[0]).gauge_rates[8], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 185",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[8]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A310, In::F)],
                    writes: &[(0x31A310, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[1];
                *g = add_product(dm(a[0]).gauge_rates[8], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 195",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[8]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A314, In::F)],
                    writes: &[(0x31A314, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[2];
                *g = add_product(dm(a[0]).gauge_rates[8], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 205",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(gauge_step), In::F), (place!(gauge_rates[8]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A318, In::F)],
                    writes: &[(0x31A318, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[3];
                *g = add_product(dm(a[0]).gauge_rates[8], dm(a[0]).gauge_step, *g);
            },
        },
        Block {
            name: "damage_gauges line 215",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(engine_speed_share), In::F),
                        (place!(engine_over_limit), In::F),
                        (place!(wear_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A298, In::F)],
                    writes: &[(0x31A298, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.turbo_damage;
                *g = add_scaled_triple(
                    dm(a[0]),
                    dm(a[0]).wear_rates[11],
                    dm(a[0]).engine_over_limit,
                    dm(a[0]).engine_speed_share,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 229",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(engine_speed_share), In::F),
                        (place!(wear_rates[12]), In::F),
                    ],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[(0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let gauge = view::<PlainFloat>(a[2], 0);
                let mut value = gauge.get();
                gear_wear_from_speed(dm(a[0]), view::<PlainFloat>(a[1], 0).get(), &mut value);
                gauge.set(value);
            },
        },
        Block {
            name: "damage_gauges line 239",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(brake_share), In::F),
                        (place!(brake_balance_share), In::F),
                        (place!(gauge_rates[9]), In::F),
                    ],
                    writes: &[(place!(brake_balance_complement), Out::F)],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A320, In::F)],
                    writes: &[(0x31A320, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| brake_wear_step(&mut race().shared.car_mut(), dm(a[0])),
        },
        Block {
            name: "damage_gauges line 254",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(brake_share), In::F),
                        (place!(brake_balance_complement), In::F),
                        (place!(gauge_rates[9]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A324, In::F)],
                    writes: &[(0x31A324, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_wear_b;
                *g = add_scaled_triple(
                    dm(a[0]),
                    dm(a[0]).gauge_rates[9],
                    dm(a[0]).brake_balance_complement,
                    dm(a[0]).brake_share,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 266",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[10]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2E8, In::F)],
                    writes: &[(0x31A2E8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.electrics_damage;
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[10],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 277",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2EC, In::F)],
                    writes: &[(0x31A2EC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[0];
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[11],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 288",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F0, In::F)],
                    writes: &[(0x31A2F0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[1];
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[11],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 299",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F4, In::F)],
                    writes: &[(0x31A2F4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[2];
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[11],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 310",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F8, In::F)],
                    writes: &[(0x31A2F8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[3];
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[11],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 321",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2FC, In::F)],
                    writes: &[(0x31A2FC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[4];
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[11],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 332",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(gauge_step), In::F),
                        (place!(on_surface_5), In::F),
                        (place!(gauge_rates[11]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A300, In::F)],
                    writes: &[(0x31A300, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[5];
                *g = add_triple_product(
                    dm(a[0]).gauge_rates[11],
                    dm(a[0]).on_surface_5,
                    dm(a[0]).gauge_step,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 343",
            operands: vec![Operand::Buffer {
                reads: &[
                    (place!(gauge_top), In::F),
                    (place!(metres_per_mile), In::F),
                    (place!(speed_share), In::F),
                    (place!(wheels_down), In::F),
                    (place!(wear_figure), In::F),
                ],
                writes: &[
                    (place!(front_tyre_wear_rate), Out::F),
                    (place!(rear_tyre_wear_rate), Out::F),
                ],
            }],
            ulps: 0,
            plain: |a| part_hit_figures(dm(a[0])),
        },
        Block {
            name: "damage_gauges line 355",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(front_tyre_wear_rate), In::F),
                        (place!(rear_tyre_wear_rate), In::F),
                    ],
                    writes: &[
                        (place!(front_tyre_wear_rate), Out::F),
                        (place!(rear_tyre_wear_rate), Out::F),
                    ],
                },
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                scale_part_hit_figures(
                    dm(a[0]),
                    view::<PlainFloat>(a[1], 0).get(),
                    view::<PlainFloat>(a[2], 0).get(),
                );
            },
        },
        Block {
            name: "damage_gauges line 365",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(front_slip_wear_factor), In::F),
                        (place!(front_tyre_wear_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A32C, In::F)],
                    writes: &[(0x31A32C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.tyre_wears[0];
                *g = add_triple_product(
                    dm(a[0]).front_slip_wear_factor,
                    dm(a[0]).front_tyre_wear_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 376",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(front_slip_wear_factor), In::F),
                        (place!(front_tyre_wear_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A330, In::F)],
                    writes: &[(0x31A330, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.tyre_wears[1];
                *g = add_triple_product(
                    dm(a[0]).front_slip_wear_factor,
                    dm(a[0]).front_tyre_wear_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 387",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(rear_slip_wear_factor), In::F),
                        (place!(rear_tyre_wear_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A334, In::F)],
                    writes: &[(0x31A334, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.tyre_wears[2];
                *g = add_triple_product(
                    dm(a[0]).rear_slip_wear_factor,
                    dm(a[0]).rear_tyre_wear_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 398",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(rear_slip_wear_factor), In::F),
                        (place!(rear_tyre_wear_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A338, In::F)],
                    writes: &[(0x31A338, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.tyre_wears[3];
                *g = add_triple_product(
                    dm(a[0]).rear_slip_wear_factor,
                    dm(a[0]).rear_tyre_wear_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 409",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(engine_speed_wear_factor), In::F),
                        (place!(gauge_rates[13]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A290, In::F)],
                    writes: &[(0x31A290, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_damage;
                *g = add_triple_product(
                    dm(a[0]).engine_speed_wear_factor,
                    dm(a[0]).gauge_rates[13],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 420",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(engine_speed_wear_factor), In::F),
                        (place!(gauge_rates[12]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A29C, In::F)],
                    writes: &[(0x31A29C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.cooling_damage;
                *g = add_triple_product(
                    dm(a[0]).engine_speed_wear_factor,
                    dm(a[0]).gauge_rates[12],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 432",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x31A28C, In::F), (0x31A290, In::F)],
                    writes: &[(0x31A290, Out::F)],
                },
                Operand::Buffer {
                    reads: &[(place!(hundredth), In::F), (place!(gauge_rates[14]), In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| engine_damage_carry(&mut race().shared.car_mut(), dm(a[1])),
        },
        Block {
            name: "damage_gauges line 443",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(overheat_excess), In::F),
                        (place!(gauge_rates[15]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A29C, In::F)],
                    writes: &[(0x31A29C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.cooling_damage;
                *g = add_triple_product(
                    dm(a[0]).overheat_excess,
                    dm(a[0]).gauge_rates[15],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 456",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x31A2A0, In::F)],
                    writes: &[(0x31A2A0, Out::F)],
                },
                Operand::Buffer {
                    reads: &[(place!(gauge_rates[16]), In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| add_rate_to_clutch(&mut race().shared.car_mut(), dm(a[1]).gauge_rates[16]),
        },
        Block {
            name: "damage_gauges line 465",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[(0x31A2A0, In::F)],
                    writes: &[(0x31A2A0, Out::F)],
                },
                Operand::Buffer {
                    reads: &[(place!(gauge_rates[17]), In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| add_rate_to_clutch(&mut race().shared.car_mut(), dm(a[1]).gauge_rates[17]),
        },
        Block {
            name: "damage_gauges line 476",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[(0, Out::F)],
                },
                Operand::Buffer {
                    reads: &[(place!(gauge_rates[18]), In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                let gauge = view::<PlainFloat>(a[0], 0);
                let mut value = gauge.get();
                add_rate_to_gauge(&mut value, dm(a[1]).gauge_rates[18]);
                gauge.set(value);
            },
        },
        Block {
            name: "damage_gauges line 486",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[(0, Out::F)],
                },
                Operand::Buffer {
                    reads: &[(place!(gauge_rates[19]), In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                let gauge = view::<PlainFloat>(a[0], 0);
                let mut value = gauge.get();
                add_rate_to_gauge(&mut value, dm(a[1]).gauge_rates[19]);
                gauge.set(value);
            },
        },
        Block {
            name: "damage_gauges line 493",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(roughness_wear_base), In::F),
                        (place!(wheel_roughness_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2D0, In::F)],
                    writes: &[(0x31A2D0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[0];
                *g = add_triple_product(
                    dm(a[0]).roughness_wear_base,
                    dm(a[0]).wheel_roughness_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 504",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(roughness_wear_base), In::F),
                        (place!(wheel_roughness_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2D4, In::F)],
                    writes: &[(0x31A2D4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[1];
                *g = add_triple_product(
                    dm(a[0]).roughness_wear_base,
                    dm(a[0]).wheel_roughness_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 515",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(roughness_wear_base), In::F),
                        (place!(wheel_roughness_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2D8, In::F)],
                    writes: &[(0x31A2D8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[2];
                *g = add_triple_product(
                    dm(a[0]).roughness_wear_base,
                    dm(a[0]).wheel_roughness_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 526",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(roughness_wear_base), In::F),
                        (place!(wheel_roughness_rate), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2DC, In::F)],
                    writes: &[(0x31A2DC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[3];
                *g = add_triple_product(
                    dm(a[0]).roughness_wear_base,
                    dm(a[0]).wheel_roughness_rate,
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 537",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(suspension_roughness_wear), In::F),
                        (place!(figures[0]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A30C, In::F)],
                    writes: &[(0x31A30C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[0];
                *g = add_triple_product(
                    dm(a[0]).suspension_roughness_wear,
                    dm(a[0]).figures[0],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 548",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(suspension_roughness_wear), In::F),
                        (place!(figures[0]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A310, In::F)],
                    writes: &[(0x31A310, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[1];
                *g = add_triple_product(
                    dm(a[0]).suspension_roughness_wear,
                    dm(a[0]).figures[0],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 559",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(suspension_roughness_wear), In::F),
                        (place!(figures[0]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A314, In::F)],
                    writes: &[(0x31A314, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[2];
                *g = add_triple_product(
                    dm(a[0]).suspension_roughness_wear,
                    dm(a[0]).figures[0],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 570",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(suspension_roughness_wear), In::F),
                        (place!(figures[0]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A318, In::F)],
                    writes: &[(0x31A318, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[3];
                *g = add_triple_product(
                    dm(a[0]).suspension_roughness_wear,
                    dm(a[0]).figures[0],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 581",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[1]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2E0, In::F)],
                    writes: &[(0x31A2E0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.body_hit_damage;
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[1],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 592",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[2]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A308, In::F)],
                    writes: &[(0x31A308, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.steering_damage;
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[2],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 603",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[3]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A290, In::F)],
                    writes: &[(0x31A290, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_damage;
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[3],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 614",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[4]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A294, In::F)],
                    writes: &[(0x31A294, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.exhaust_damage;
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[4],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 625",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A8, In::F)],
                    writes: &[(0x31A2A8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[0];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 636",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2B0, In::F)],
                    writes: &[(0x31A2B0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[2];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 647",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2B4, In::F)],
                    writes: &[(0x31A2B4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[3];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 658",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2B8, In::F)],
                    writes: &[(0x31A2B8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[4];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 669",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2BC, In::F)],
                    writes: &[(0x31A2BC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[5];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 680",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2C0, In::F)],
                    writes: &[(0x31A2C0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[6];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 691",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2C4, In::F)],
                    writes: &[(0x31A2C4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[7];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 702",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[5]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2C8, In::F)],
                    writes: &[(0x31A2C8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[8];
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[5],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 713",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(body_roughness_wear), In::F),
                        (place!(figures[6]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A4, In::F)],
                    writes: &[(0x31A2A4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.differential_damage;
                *g = add_triple_product(
                    dm(a[0]).body_roughness_wear,
                    dm(a[0]).figures[6],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 725",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[13]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2E0, In::F)],
                    writes: &[(0x31A2E0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.body_hit_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[13], *g);
            },
        },
        Block {
            name: "damage_gauges line 737",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F)],
                    writes: &[(place!(hit_size), Out::F)],
                },
                Operand::RaceBlock {
                    reads: &[(0x31C708, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| scale_hit_size(&race().shared.work(), dm(a[0])),
        },
        Block {
            name: "damage_gauges line 745",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[24]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2EC, In::F)],
                    writes: &[(0x31A2EC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[0];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[24], *g);
            },
        },
        Block {
            name: "damage_gauges line 757",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[24]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F0, In::F)],
                    writes: &[(0x31A2F0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[1];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[24], *g);
            },
        },
        Block {
            name: "damage_gauges line 769",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[24]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F4, In::F)],
                    writes: &[(0x31A2F4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[2];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[24], *g);
            },
        },
        Block {
            name: "damage_gauges line 781",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[24]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2F8, In::F)],
                    writes: &[(0x31A2F8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[3];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[24], *g);
            },
        },
        Block {
            name: "damage_gauges line 793",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[25]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2FC, In::F)],
                    writes: &[(0x31A2FC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[4];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[25], *g);
            },
        },
        Block {
            name: "damage_gauges line 805",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[25]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2FC, In::F)],
                    writes: &[(0x31A2FC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[4];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[25], *g);
            },
        },
        Block {
            name: "damage_gauges line 817",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[25]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A300, In::F)],
                    writes: &[(0x31A300, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[5];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[25], *g);
            },
        },
        Block {
            name: "damage_gauges line 829",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[25]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A300, In::F)],
                    writes: &[(0x31A300, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.light_damage[5];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[25], *g);
            },
        },
        Block {
            name: "damage_gauges line 840",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[23]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A308, In::F)],
                    writes: &[(0x31A308, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.steering_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[23], *g);
            },
        },
        Block {
            name: "damage_gauges line 850",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[22]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2E8, In::F)],
                    writes: &[(0x31A2E8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.electrics_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[22], *g);
            },
        },
        Block {
            name: "damage_gauges line 860",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[17]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A298, In::F)],
                    writes: &[(0x31A298, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.turbo_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[17], *g);
            },
        },
        Block {
            name: "damage_gauges line 870",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[18]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A0, In::F)],
                    writes: &[(0x31A2A0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.clutch_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[18], *g);
            },
        },
        Block {
            name: "damage_gauges line 880",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[19]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A4, In::F)],
                    writes: &[(0x31A2A4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.differential_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[19], *g);
            },
        },
        Block {
            name: "damage_gauges line 890",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2A8, In::F)],
                    writes: &[(0x31A2A8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[0];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 900",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2AC, In::F)],
                    writes: &[(0x31A2AC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[1];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 910",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2B0, In::F)],
                    writes: &[(0x31A2B0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[2];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 920",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2B4, In::F)],
                    writes: &[(0x31A2B4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[3];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 930",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2B8, In::F)],
                    writes: &[(0x31A2B8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[4];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 940",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2BC, In::F)],
                    writes: &[(0x31A2BC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[5];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 950",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2C0, In::F)],
                    writes: &[(0x31A2C0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[6];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 960",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2C4, In::F)],
                    writes: &[(0x31A2C4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[7];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 970",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[20]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2C8, In::F)],
                    writes: &[(0x31A2C8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.gear_wear[8];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[20], *g);
            },
        },
        Block {
            name: "damage_gauges line 982",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[21]), In::F)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[(0, In::F)],
                    writes: &[(0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let gauge = view::<PlainFloat>(a[1], 0);
                let mut value = gauge.get();
                add_hit_to_gear_gauge(dm(a[0]), &mut value);
                gauge.set(value);
            },
        },
        Block {
            name: "damage_gauges line 991",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[28]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2D0, In::F)],
                    writes: &[(0x31A2D0, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[0];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[28], *g);
            },
        },
        Block {
            name: "damage_gauges line 1003",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[28]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2D4, In::F)],
                    writes: &[(0x31A2D4, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[1];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[28], *g);
            },
        },
        Block {
            name: "damage_gauges line 1015",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[28]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2D8, In::F)],
                    writes: &[(0x31A2D8, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[2];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[28], *g);
            },
        },
        Block {
            name: "damage_gauges line 1027",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[28]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A2DC, In::F)],
                    writes: &[(0x31A2DC, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.wheel_hit_damage[3];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[28], *g);
            },
        },
        Block {
            name: "damage_gauges line 1039",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[30]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A30C, In::F)],
                    writes: &[(0x31A30C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[0];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[30], *g);
            },
        },
        Block {
            name: "damage_gauges line 1051",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[30]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A310, In::F)],
                    writes: &[(0x31A310, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[1];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[30], *g);
            },
        },
        Block {
            name: "damage_gauges line 1063",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[30]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A314, In::F)],
                    writes: &[(0x31A314, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[2];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[30], *g);
            },
        },
        Block {
            name: "damage_gauges line 1075",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[30]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A318, In::F)],
                    writes: &[(0x31A318, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[3];
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[30], *g);
            },
        },
        Block {
            name: "damage_gauges line 1087",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[27]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A29C, In::F)],
                    writes: &[(0x31A29C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.cooling_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[27], *g);
            },
        },
        Block {
            name: "damage_gauges line 1099",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[27]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A29C, In::F)],
                    writes: &[(0x31A29C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.cooling_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[27], *g);
            },
        },
        Block {
            name: "damage_gauges line 1111",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[26]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A290, In::F)],
                    writes: &[(0x31A290, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[26], *g);
            },
        },
        Block {
            name: "damage_gauges line 1123",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[26]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A290, In::F)],
                    writes: &[(0x31A290, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.engine_damage;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[26], *g);
            },
        },
        Block {
            name: "damage_gauges line 1135",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[29]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A320, In::F)],
                    writes: &[(0x31A320, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_wear_a;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[29], *g);
            },
        },
        Block {
            name: "damage_gauges line 1147",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[29]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A320, In::F)],
                    writes: &[(0x31A320, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_wear_a;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[29], *g);
            },
        },
        Block {
            name: "damage_gauges line 1159",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[29]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A324, In::F)],
                    writes: &[(0x31A324, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_wear_b;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[29], *g);
            },
        },
        Block {
            name: "damage_gauges line 1171",
            operands: vec![
                Operand::Buffer {
                    reads: &[(place!(hit_size), In::F), (place!(figures[29]), In::F)],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A324, In::F)],
                    writes: &[(0x31A324, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.brake_wear_b;
                *g = add_product(dm(a[0]).hit_size, dm(a[0]).figures[29], *g);
            },
        },
        Block {
            name: "damage_gauges line 1183",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(wheel_loads[0]), In::F),
                        (place!(figures[14]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A30C, In::F)],
                    writes: &[(0x31A30C, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[0];
                *g = add_triple_product(
                    dm(a[0]).wheel_loads[0],
                    dm(a[0]).figures[14],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 1194",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(wheel_loads[1]), In::F),
                        (place!(figures[14]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A310, In::F)],
                    writes: &[(0x31A310, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[1];
                *g = add_triple_product(
                    dm(a[0]).wheel_loads[1],
                    dm(a[0]).figures[14],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 1205",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(wheel_loads[2]), In::F),
                        (place!(figures[14]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A314, In::F)],
                    writes: &[(0x31A314, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[2];
                *g = add_triple_product(
                    dm(a[0]).wheel_loads[2],
                    dm(a[0]).figures[14],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 1216",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(wheel_loads[3]), In::F),
                        (place!(figures[14]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A318, In::F)],
                    writes: &[(0x31A318, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.suspension_damage[3];
                *g = add_triple_product(
                    dm(a[0]).wheel_loads[3],
                    dm(a[0]).figures[14],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 1227",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(wheel_load_mean), In::F),
                        (place!(figures[15]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A294, In::F)],
                    writes: &[(0x31A294, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.exhaust_damage;
                *g = add_triple_product(
                    dm(a[0]).wheel_load_mean,
                    dm(a[0]).figures[15],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 1238",
            operands: vec![
                Operand::Buffer {
                    reads: &[
                        (place!(hundredth), In::F),
                        (place!(wheel_load_mean), In::F),
                        (place!(figures[16]), In::F),
                    ],
                    writes: &[],
                },
                Operand::RaceBlock {
                    reads: &[(0x31A308, In::F)],
                    writes: &[(0x31A308, Out::F)],
                },
            ],
            ulps: 0,
            plain: |a| {
                let mut car = crate::test_support::own::race().shared.car_mut();
                let g = &mut car.steering_damage;
                *g = add_triple_product(
                    dm(a[0]).wheel_load_mean,
                    dm(a[0]).figures[16],
                    dm(a[0]).hundredth,
                    *g,
                );
            },
        },
        Block {
            name: "damage_gauges line 1249",
            operands: vec![
                Operand::RaceBlock {
                    reads: &[
                        (0x31A2A8, In::F),
                        (0x31A2B0, In::F),
                        (0x31A2B4, In::F),
                        (0x31A2B8, In::F),
                        (0x31A2BC, In::F),
                        (0x31A2C0, In::F),
                        (0x31A2C4, In::F),
                        (0x31A2C8, In::F),
                        (0x31A2D0, In::F),
                        (0x31A2D4, In::F),
                        (0x31A2D8, In::F),
                        (0x31A2DC, In::F),
                        (0x31A2E0, In::F),
                        (0x31A2EC, In::F),
                        (0x31A2F0, In::F),
                        (0x31A2F4, In::F),
                        (0x31A2F8, In::F),
                        (0x31A2FC, In::F),
                        (0x31A300, In::F),
                        (0x31A30C, In::F),
                        (0x31A310, In::F),
                        (0x31A314, In::F),
                        (0x31A318, In::F),
                        (0x31A320, In::F),
                        (0x31A324, In::F),
                        (0x31A32C, In::F),
                        (0x31A330, In::F),
                        (0x31A334, In::F),
                        (0x31A338, In::F),
                        (0x31A420, In::F),
                        (0x31A424, In::F),
                        (0x31A428, In::F),
                        (0x31A42C, In::F),
                    ],
                    writes: &[
                        (0x31A2CC, Out::F),
                        (0x31A2E4, Out::F),
                        (0x31A304, Out::F),
                        (0x31A31C, Out::F),
                        (0x31A328, Out::F),
                        (0x31A33C, Out::F),
                        (0x31A430, Out::F),
                    ],
                },
                Operand::Buffer {
                    reads: &[
                        (place!(light_count_divisor), In::F),
                        (place!(half), In::F),
                        (place!(quarter), In::F),
                        (place!(tenth), In::F),
                        (place!(front_tyre_wear), In::F),
                        (place!(rear_tyre_wear), In::F),
                    ],
                    writes: &[
                        (place!(front_tyre_wear), Out::F),
                        (place!(rear_tyre_wear), Out::F),
                    ],
                },
            ],
            ulps: 0,
            plain: |a| gauge_totals(&mut race().shared.car_mut(), dm(a[1])),
        },
    ]
}

#[test]
fn x87_blocks_matches_the_assembly() {
    // The plain code rounds to nearest, the mode the damage model always runs in.
    sparse_at("physics.damage_gauges", &blocks(), 900, 100, &[0x027F]);
}
