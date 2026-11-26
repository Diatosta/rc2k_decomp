//! The driven wheels' step: the slip shares from the car-frame wheel speeds (held 0 ..= 1 and
//! turned into a +-1 share), the clutch and the gear deciding the drive force (`drive_torque` 0
//! in neutral) and `physics::cap_drive_speed`; the drive speeds stepped by the drive force less
//! the wheels' drag and held toward the car's speed, with `physics::revs_from_wheels` on the
//! two paths; the `wheel_slips`; `physics::cap_reverse_inputs`, `physics::add_drive_forces` and
//! `physics::ease_low_speed_forces`; and the rest of the wheels' forces into the force records.
//!
//! The flow, the compares, the integer steps and the calls are Rust; each straight x87 run is
//! plain Rust over `X` in the named helpers below.
//!
//! Refuses (before anything) a gear outside -1 ..= 7 (`revs_from_wheels` refuses it; the gear is
//! not written here).

use crate::errors::{BadInput, Refused};
use crate::math::cell_x87::{CellX87, PlainX87};
use crate::math::matrix3::extended;
use crate::math::x87;
use crate::math::x87::{abs_compare, abs_of, neg_rounded};
use crate::math::x87_float::compare;
use crate::math::x87_float::int;
use crate::math::x87_float::ld;
use crate::math::x87_float::{X, st, stf};
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::flow::FloatView;
use crate::physics::flow::{
    ZERO_BITS as ZERO, c0, ease_zero, hold_high_plain, hold_low_bits, hold_low_plain,
};
use crate::physics::gearing::revs_from_wheels_at;
use crate::physics::tables_store::PhysicsTables;
use crate::physics::wheel_work::WheelWork;
use crate::race::numbers_store::Numbers;
use crate::race::owner_course::Course;
use crate::race::vars_store::RaceVars;
use std::cell::Cell;
use std::cell::RefCell;

/// |a| below |b|, or one of them not a number.
fn abs_below(x: impl x87::Flt, y: impl x87::Flt) -> bool {
    status_below(abs_status([x.bits(), y.bits()]))
}

/// Where one axle's slip step works: the axle (its drive speed, its place in `axle_slip_limits`)
/// and the two force records whose third parts it sets.
#[derive(Clone, Copy)]
struct SlipPlaces {
    axle: usize,
    forces: [usize; 2],
}

/// The drive speed of axle `axle`: the front's (`drive_speed_a`) or the rear's (`drive_speed_b`).
fn drive_speed(car: &mut Car, axle: usize) -> &mut f32 {
    if axle == 0 {
        &mut car.drive_speed_a
    } else {
        &mut car.drive_speed_b
    }
}

/// The slip `slip` signed by the slip ratio's sign (returned), the drive speed (`drive`) less it
/// x (`spec_wheel` less 1), and the two force records' parts at `forces`.
fn settle_slip(
    car: &mut Car,
    tables: &mut PhysicsTables,
    numbers: &Numbers,
    at: &SlipPlaces,
    slip: u32,
) -> u32 {
    let SlipPlaces { axle, forces } = *at;
    let wheel = tables.spec_wheel;
    let local_z = car.local_velocity[2];
    slip_ratio(
        local_z,
        wheel,
        *drive_speed(car, axle),
        &mut tables.axle_slip_limits[axle],
    );
    let s = abs_of(slip);
    let signed = if c0(tables.axle_slip_limits[axle], ZERO) {
        neg_rounded(extended(s))
    } else {
        s
    };
    let share = apply_slip_to_drive(wheel, numbers, drive_speed(car, axle), signed.to_bits());
    tables.forces[forces[0]].force[2].st(share);
    tables.forces[forces[1]].force[2].st(share);
    signed.to_bits()
}

/// The slip's first limit: |drive - speed| / `spec_wheel` into the axle's `axle_slip_limits`; the
/// slip is the lesser of it and `force` (returned).
fn slip_limit(car: &mut Car, tables: &mut PhysicsTables, axle: usize, force: u32) -> u32 {
    let wheel = tables.spec_wheel;
    let ratio = &mut tables.axle_slip_limits[axle];
    slip_ratio_size(car.local_velocity[2], wheel, *drive_speed(car, axle), ratio);
    let pick = if c0(*ratio, force) {
        ratio.to_bits()
    } else {
        force
    };
    x87::loaded(pick).to_bits()
}

/// The x87 status word after a compare: the first operand is below the second, or one is
/// not a number (C0).
fn status_below(status: u16) -> bool {
    status & 0x100 != 0
}

/// The x87 status word after a compare: the first operand is above the second (neither
/// C0 nor C3 set).
fn status_above(status: u16) -> bool {
    status & 0x4100 == 0
}

/// The steps.
fn steps(
    course: &Course,
    vars: &RaceVars,
    physics_tables: &mut PhysicsTables,
    work: &RefCell<WheelWork>,
    car: &mut Car,
) -> Result<(), Refused> {
    // The work value the drive steps pass through; each is stored before it is read.
    let scratch = Cell::new(0);
    let gear = car.gear;
    one_less_abs(
        &course.numbers,
        car.crash_matrix.ld(1),
        &mut physics_tables.drive_shares[0],
    );
    hold_low_plain(
        &mut physics_tables.drive_shares[0],
        course.numbers.tenth.get(),
    );
    hold_high_plain(
        &mut physics_tables.drive_shares[0],
        course.numbers.one.get(),
    );
    one_less_abs(
        &course.numbers,
        car.crash_matrix.ld(9),
        &mut physics_tables.drive_shares[1],
    );
    hold_low_plain(
        &mut physics_tables.drive_shares[1],
        course.numbers.tenth.get(),
    );
    hold_high_plain(
        &mut physics_tables.drive_shares[1],
        course.numbers.one.get(),
    );
    signed_share(physics_tables, &course.numbers);
    hold_low_plain(&mut physics_tables.drive_shares[2], f32::from_bits(ZERO));
    hold_high_plain(
        &mut physics_tables.drive_shares[2],
        course.numbers.one.get(),
    );
    if car.driven_wheels_off == 0 {
        if gear == 0 {
            physics_tables.drive_torque = 0.0;
        }
        crate::physics::cap_drive_speed::cap_drive_speed(car, physics_tables);
        // the grips of `wheel_grips`, or, braking, `wheel_grips_b`
        let grips = if car.brake != 0 {
            physics_tables.wheel_grips_b
        } else {
            physics_tables.wheel_grips
        };
        drive_forces_from_grips(car, &course.numbers, physics_tables, work, &grips);
        scratch.set(car.throttle.wrapping_add(0x100));
        throttle_drive_limit(car, physics_tables, &course.numbers, &scratch);
        hold_high_plain(
            &mut physics_tables.drive_limits[1],
            f32::from_bits(scratch.get()),
        );
        let pick = if abs_below(
            physics_tables.drive_limits[1],
            physics_tables.drive_limits[0],
        ) {
            physics_tables.drive_limits[0]
        } else {
            physics_tables.drive_limits[1]
        };
        physics_tables.drive_limits[2] = x87::loaded(pick);
        let kind = car.drive_kind;
        if gear != 0 && kind == 1 {
            push_both_drive_speeds(car, physics_tables, &course.numbers);
        }
        if kind == 0 {
            push_drive_speed_a(car, &course.numbers, physics_tables);
        }
        revs(car, physics_tables, &course.numbers)?;
        // The wheels' drag on each drive speed.
        brake_step_for_a(car, physics_tables, &course.numbers);
        ease_zero(&mut car.drive_speed_a, physics_tables.wheel_speed_step);
        brake_step_for_b(car, physics_tables, &course.numbers);
        ease_zero(&mut car.drive_speed_b, physics_tables.wheel_speed_step);
        handbrake_step_for_b(car, physics_tables, &course.numbers);
        ease_zero(&mut car.drive_speed_b, physics_tables.wheel_speed_step);
        if car.handbrake != 0 {
            let status =
                handbrake_stop_status(car.drive_speed_a, car.drive_speed_b, course.numbers.one);
            if status_below(status) {
                car.drive_speed_a = 0.0;
                car.drive_speed_b = 0.0;
            }
        }
        revs(car, physics_tables, &course.numbers)?;
        slip_gaps(car, work);
        crate::physics::cap_reverse_inputs::cap_reverse_inputs(car, work, &course.numbers);
        crate::physics::add_drive_forces::add_drive_forces(car, physics_tables, work);
        crate::physics::ease_low_speed_forces::ease_low_speed_forces(car, physics_tables, work);

        scale_axle_forces(physics_tables, work);
        if car.parts_state != 0 {
            let half = course.numbers.half.get();
            let mut work = work.borrow_mut();
            for force in &mut work.drive_forces {
                *force = x87::mul(*force, half).to_bits();
            }
        }
        for (axle, forces) in [[15, 16], [17, 18]].into_iter().enumerate() {
            let force = work.borrow().drive_forces[axle];
            let slip = slip_limit(car, physics_tables, axle, force);
            let slip = settle_slip(
                car,
                physics_tables,
                &course.numbers,
                &SlipPlaces { axle, forces },
                slip,
            );
            work.borrow_mut().axle_slips[axle] = slip;
        }
        // The car-frame side speed eased by the side grip.
        scratch.set_float(car.local_velocity.at(0));
        ease_zero(&scratch, physics_tables.drive_limits[2]);
        side_slip_forces(car, physics_tables, work, &course.numbers, &scratch);
        physics_tables.slip_limit = x87::loaded(physics_tables.drive_limits[0]);
        physics_tables.wheel_spin_push[0] = x87::loaded(physics_tables.handling[4]);
        let drive_slip = work.borrow().drive_slip[0];
        let status = abs_compare(drive_slip, physics_tables.slip_limit);
        if status_above(status) {
            slip_side_share(&course.numbers, physics_tables, work);
        }
        spin_push_b(&course.numbers, physics_tables);
        physics_tables.forces[10].force[0] = 0.0;
        physics_tables.forces[10].force[2] = 0.0;
        // The rolling drag against the motion.
        let status = speed_over_ground(car, physics_tables, &scratch);
        if status_above(status) {
            rolling_drag_forces(car, physics_tables, &scratch);
        }
        if vars.run_kind != 1 && (car.run_ticks.wrapping_sub(0x320) as i32) < 0 {
            car.drive_speed_a = 0.0;
            car.drive_speed_b = 0.0;
        }
        share_wheel_forces(physics_tables, &course.numbers);
        physics_tables.forces[19].force[0] = 0.0;
        physics_tables.forces[20].force[0] = 0.0;
    }
    // The wheels' slip figures.
    let drive_gap = held_from_zero(slip_figure_a(car, &course.numbers));
    let side_speed = held_from_zero(slip_figure_b(car, &course.numbers));
    slip_lengths(car, &mut [drive_gap, side_speed]);
    Ok(())
}

/// A figure raised to 0 when below it (or unordered).
fn held_from_zero(value: f32) -> f32 {
    let cell = crate::memory::session::PlainFloat::new(value);
    hold_low_bits(&cell, ZERO);
    cell.get()
}

/// `revs_from_wheels` (the gear checked before).
fn revs(car: &mut Car, tables: &PhysicsTables, numbers: &Numbers) -> Result<(), Refused> {
    { revs_from_wheels_at(numbers, car, &tables.gear_ratios) }?;
    Ok(())
}

pub fn drive_wheels_step(
    course: &Course,
    vars: &RaceVars,
    physics_tables: &mut PhysicsTables,
    work: &RefCell<WheelWork>,
    car: &mut Car,
) -> Result<(), Refused> {
    let gear = car.gear;
    if gear != 0 && !(-1..=7).contains(&gear) {
        return Err(BadInput("a gear outside g_gearRatios (-1 ..= 7)").into());
    }
    steps(course, vars, physics_tables, work, car)
}

// ---- the x87 arithmetic ----

/// The drive share's store: `1 - |value|`, negated back (`|value| - 1`'s opposite).
fn one_less_abs(numbers: &Numbers, value: X, share: &mut f32) {
    let excess = value.abs() - numbers.one.ld();
    share.st(-excess);
}

/// The x87 status word comparing |`v[0]`| with |`v[1]`|.
fn abs_status(v: [u32; 2]) -> u16 {
    compare(ld(v[0]).abs(), ld(v[1]).abs())
}

/// The slip ratio of one axle: its drive speed less the car's speed along the car, over the
/// wheel's size.
fn wheel_slip_ratio(local_z: f32, spec_wheel: f32, drive: f32) -> X {
    (drive.ld() - local_z.ld()) / spec_wheel.ld()
}

/// The slip ratio into `ratio`.
fn slip_ratio(local_z: f32, spec_wheel: f32, drive: f32, ratio: &mut f32) {
    ratio.st(wheel_slip_ratio(local_z, spec_wheel, drive));
}

/// `drive` less (`spec_wheel` less 1) x the slip `slip`, and the share
/// (`slip` / `step_time`) x `half` returned, for the two force records' parts.
fn apply_slip_to_drive(spec_wheel: f32, numbers: &Numbers, drive: &mut f32, slip: u32) -> X {
    let drive_now = drive.ld();
    let wheel_less_one = spec_wheel.ld() - numbers.one.ld();
    drive.st(drive_now - wheel_less_one * ld(slip));
    (ld(slip) / numbers.step_time.ld()) * numbers.half.ld()
}

/// The slip ratio's size into `ratio`.
fn slip_ratio_size(local_z: f32, spec_wheel: f32, drive: f32, ratio: &mut f32) {
    ratio.st(wheel_slip_ratio(local_z, spec_wheel, drive).abs());
}

/// The second drive share's doubling less one, into the third drive share.
fn signed_share(tables: &mut PhysicsTables, numbers: &Numbers) {
    let share = tables.drive_shares[1].ld();
    let signed = share + share - numbers.one.ld();
    tables.drive_shares[2].st(signed);
}

/// One axle's drive force: minus the sum of the two wheels' grip x force, x `step_time` x the
/// car's `weight` x the axle's drive `efficiency`.
fn axle_drive_force(
    numbers: &Numbers,
    weight: f32,
    grips: [f32; 2],
    pushes: [f32; 2],
    efficiency: X,
) -> X {
    let pulled = grips[0].ld() * pushes[0].ld() + grips[1].ld() * pushes[1].ld();
    -pulled * numbers.step_time.ld() * weight.ld() * efficiency
}

/// The two axles' drive forces (into `work`) and the first drive limit, from the wheels'
/// grips, forces and loads.
fn drive_forces_from_grips(
    car: &mut Car,
    numbers: &Numbers,
    tables: &mut PhysicsTables,
    work: &RefCell<WheelWork>,
    grips: &[f32; 5],
) {
    let force_of = |wheel: usize| tables.forces[wheel].force[1];
    let front = axle_drive_force(
        numbers,
        tables.weight,
        [grips[0], grips[1]],
        [force_of(0), force_of(1)],
        car.drive_efficiency.ld(0),
    );
    work.borrow_mut().drive_forces[0] = st(front);
    let rear = axle_drive_force(
        numbers,
        tables.weight,
        [grips[2], grips[3]],
        [force_of(2), force_of(3)],
        car.drive_efficiency.ld(1),
    );
    work.borrow_mut().drive_forces[1] = st(rear);
    let total_load = tables.wheel_loads[0].ld()
        + tables.wheel_loads[1].ld()
        + tables.wheel_loads[2].ld()
        + tables.wheel_loads[3].ld();
    let limit = -(total_load * tables.forces[0].force[1].ld())
        * numbers.step_time.ld()
        * tables.weight.ld();
    tables.drive_limits[0].st(limit);
}

/// The second drive limit from the throttle share in `scratch`, the car's sideways speed and the
/// wheel load; `scratch` then holds the first drive limit x `drive_speed_scale`.
fn throttle_drive_limit(
    car: &mut Car,
    tables: &mut PhysicsTables,
    numbers: &Numbers,
    scratch: &Cell<u32>,
) {
    let throttle_share = int(scratch.get() as i32) / numbers.k256.ld();
    let sideways_load = (car.local_velocity.ld(0) * tables.wheel_load.ld()).abs();
    let limit = throttle_share * sideways_load * tables.weight.ld();
    tables.drive_limits[1].st(limit);
    let scaled = tables.drive_limits[0].ld() * numbers.drive_speed_scale.ld();
    scratch.st(scaled);
}

/// Both drive speeds stepped by the drive torque: half the torque x `step_time` x the wheel.
fn push_both_drive_speeds(car: &mut Car, tables: &PhysicsTables, numbers: &Numbers) {
    let push = tables.drive_torque.ld()
        * numbers.half.ld()
        * numbers.step_time.ld()
        * tables.spec_wheel.ld();
    let front = push + car.drive_speed_a.ld();
    car.drive_speed_a.st(front);
    let rear = push + car.drive_speed_b.ld();
    car.drive_speed_b.st(rear);
}

/// The front drive speed stepped by the whole drive torque x `step_time` x the wheel.
fn push_drive_speed_a(car: &mut Car, numbers: &Numbers, tables: &PhysicsTables) {
    let push = tables.drive_torque.ld() * numbers.step_time.ld() * tables.spec_wheel.ld();
    let front = push + car.drive_speed_a.ld();
    car.drive_speed_a.st(front);
}

/// The wheel-speed step the brake gives the front axle (the share `1 - handling`).
fn brake_step_for_a(car: &mut Car, tables: &mut PhysicsTables, numbers: &Numbers) {
    let front_share = (X(1.0) - tables.handling[1].ld()) * tables.spec_drive[1].ld();
    let brake_pedal = int(car.brake as i32);
    let step = front_share * brake_pedal / numbers.k256.ld()
        * numbers.step_time.ld()
        * car.brake_efficiency.ld(0)
        * tables.spec_wheel.ld();
    tables.wheel_speed_step.st(step);
}

/// The wheel-speed step the brake gives the rear axle (the share `handling`).
fn brake_step_for_b(car: &mut Car, tables: &mut PhysicsTables, numbers: &Numbers) {
    let rear_share = tables.handling[1].ld() * tables.spec_drive[1].ld();
    let brake_pedal = int(car.brake as i32);
    let step = rear_share * brake_pedal / numbers.k256.ld()
        * numbers.step_time.ld()
        * car.brake_efficiency.ld(1)
        * tables.spec_wheel.ld();
    tables.wheel_speed_step.st(step);
}

/// The wheel-speed step the handbrake gives the rear axle.
fn handbrake_step_for_b(car: &mut Car, tables: &mut PhysicsTables, numbers: &Numbers) {
    let handbrake = int(car.handbrake as i32);
    let step = tables.spec_drive[0].ld() * handbrake / numbers.k256.ld()
        * numbers.step_time.ld()
        * tables.spec_wheel.ld()
        * tables.weight.ld();
    tables.wheel_speed_step.st(step);
}

/// The x87 status word comparing |`a` + `b`| with `limit`.
fn handbrake_stop_status(a: impl x87::Flt, b: impl x87::Flt, limit: impl x87::Flt) -> u16 {
    compare((ld(a.value()) + ld(b.value())).abs(), ld(limit.value()))
}

/// The gap between an axle's drive speed and the car's speed along the car, as a size.
fn speed_gap(drive_speed: f32, ground_speed: X) -> X {
    (drive_speed.ld() - ground_speed).abs()
}

/// The two axles' wheel slips (front, rear) into `work`.
fn slip_gaps(car: &mut Car, work: &RefCell<WheelWork>) {
    let rear = st(speed_gap(car.drive_speed_b, car.local_velocity.ld(2)));
    let front = st(speed_gap(car.drive_speed_a, car.local_velocity.ld(2)));
    work.borrow_mut().wheel_slips = [front, rear];
}

/// The drive limit of the rear (`drive_limits[2]`) scaled by the first drive share, and the two
/// drive forces by the second.
fn scale_axle_forces(tables: &mut PhysicsTables, work: &RefCell<WheelWork>) {
    let rear_limit = tables.drive_limits[2].ld() * tables.drive_shares[0].ld();
    tables.drive_limits[2].st(rear_limit);
    let mut work = work.borrow_mut();
    let share = tables.drive_shares[1].ld();
    work.drive_forces[0] = st(ld(work.drive_forces[0]) * share);
    work.drive_forces[1] = st(ld(work.drive_forces[1]) * share);
}

/// The force records that get the sideways slip push.
const SIDE_SLIP_RECORDS: std::ops::RangeInclusive<usize> = 11..=14;

/// The sideways gap (`scratch` less the sideways speed) into the first drive slip, and a
/// quarter of its rate (per `step_time`) into the sideways part of the four wheels' records.
fn side_slip_forces(
    car: &mut Car,
    tables: &mut PhysicsTables,
    work: &RefCell<WheelWork>,
    numbers: &Numbers,
    scratch: &Cell<u32>,
) {
    let side_gap = scratch.ld() - car.local_velocity.ld(0);
    work.borrow_mut().drive_slip[0] = st(side_gap);
    let push = side_gap / numbers.step_time.ld() * numbers.quarter.ld();
    for record in SIDE_SLIP_RECORDS {
        tables.forces[record].force[0].st(push);
    }
}

/// The second drive slip (the first's size blended toward `slip_limit`), and the first
/// spin push (their ratio's size x the rear handling).
fn slip_side_share(numbers: &Numbers, tables: &mut PhysicsTables, work: &RefCell<WheelWork>) {
    let mut work = work.borrow_mut();
    let side_slip = ld(work.drive_slip[0]);
    let limit = tables.slip_limit.ld();
    work.drive_slip[1] = st((side_slip.abs() - limit) * numbers.slip_blend.ld() + limit);
    let blended = ld(work.drive_slip[1]);
    let spin_push = (blended / side_slip).abs() * tables.handling[4].ld();
    tables.wheel_spin_push[0].st(spin_push);
}

/// The second spin push: the rear handling x `slip_share`.
fn spin_push_b(numbers: &Numbers, tables: &mut PhysicsTables) {
    let spin_push = tables.handling[4].ld() * numbers.slip_share.ld();
    tables.wheel_spin_push[1].st(spin_push);
}

/// The car's speed over the ground (its length across and along) into `scratch`; the status word
/// comparing it with the second `wheel_drag`.
fn speed_over_ground(car: &mut Car, tables: &PhysicsTables, scratch: &Cell<u32>) -> u16 {
    let speed = car
        .local_velocity
        .ld(0)
        .root_of_squares(car.local_velocity.ld(2));
    scratch.st(speed);
    compare(speed, tables.wheel_drag[1].ld())
}

/// The rolling drag on the car's own force record: minus the first `wheel_drag` over the speed
/// in `scratch`, x the sideways and the forward speeds.
fn rolling_drag_forces(car: &mut Car, tables: &mut PhysicsTables, scratch: &Cell<u32>) {
    let drag_per_speed = tables.wheel_drag[0].ld() / scratch.ld();
    let sideways = -(drag_per_speed * car.local_velocity.ld(0));
    tables.forces[10].force[0].st(sideways);
    let forward = -(drag_per_speed * car.local_velocity.ld(2));
    tables.forces[10].force[2].st(forward);
}

/// Which sideways record's half is added to which wheel's record, in order.
const SHARED_WHEEL_FORCES: [(usize, usize); 4] = [(19, 11), (19, 12), (20, 13), (20, 14)];

/// Half of the sideways force of record 19 (front) and 20 (rear) added to the wheel records'.
fn share_wheel_forces(tables: &mut PhysicsTables, numbers: &Numbers) {
    for (from, to) in SHARED_WHEEL_FORCES {
        let half = tables.forces[from].force[0].ld() * numbers.half.ld();
        let shared = half + tables.forces[to].force[0].ld();
        tables.forces[to].force[0].st(shared);
    }
}

/// The front drive speed's gap to the car's speed (kept in `drive_slip_speed`); its size less
/// `wheel_speed_gap`, as a float.
fn slip_figure_a(car: &mut Car, numbers: &Numbers) -> f32 {
    let gap = car.drive_speed_a.ld() - car.local_velocity.ld(2);
    car.drive_slip_speed.st(gap);
    stf(gap.abs() - numbers.wheel_speed_gap.ld())
}

/// The sideways speed's size less `wheel_speed_margin`, as a float.
fn slip_figure_b(car: &mut Car, numbers: &Numbers) -> f32 {
    stf(car.local_velocity.ld(0).abs() - numbers.wheel_speed_margin.ld())
}

/// Where `slip_lengths`' work holds the drive's gap.
const DRIVE_GAP: usize = 0;
/// Where `slip_lengths`' work holds the side speed.
const SIDE_SPEED: usize = 1;

/// `work` is the drive's gap and the side speed in, and the figures it ends with out: the slip
/// speed from the two in, then the front and the rear axle's skid grips, each the length of
/// that axle's gap and the sideways speed's size.
fn slip_lengths(car: &mut Car, work: &mut [f32; 2]) {
    let length = |work: &[f32; 2]| ld(work[DRIVE_GAP]).root_of_squares(ld(work[SIDE_SPEED]));
    car.slip_speed.st(length(work));
    work[SIDE_SPEED] = stf(car.local_velocity.ld(0).abs());
    work[DRIVE_GAP] = stf(speed_gap(car.drive_speed_a, car.local_velocity.ld(2)));
    car.skid_grip[0].st(length(work));
    work[DRIVE_GAP] = stf(speed_gap(car.drive_speed_b, car.local_velocity.ld(2)));
    car.skid_grip[1].st(length(work));
}

#[cfg(test)]
mod tests;
