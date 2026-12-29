//! The computer's driving of the work car: from the checkpoint the car is at and its speed it
//! notes the bend ahead, picks a wanted speed (25 / 40 / 50 near a bend, eased by
//! `driver_start_blend`) and sets throttle or brake against it, aims at a point on a checkpoint
//! face a few checkpoints on (moved sideways by `bend_speeds`) and steers by the cross product of
//! the car's forward and the way to it, and reverses for 250 steps when the car has not moved
//! 0x8000 in 200. Controls start at 0; nothing more below a step count of 800 or with
//! `Car.crash_matrix[5]` below `driver_tilt_limit`. The checkpoint tables' indices are held to
//! the checkpoint count - 1 (unsigned). What each value is, is a reading at best. Refuses
//! (before anything) no checkpoints when the tables are to be read.

use crate::errors::{BadInput, Refused};
use crate::math::x87;
use crate::math::x87::{
    compare_full, float_hypot_to_int, int_toward_to_int, mul2_to_int, times_fist_compare,
};
use crate::memory::plain_floats::FloatRow;
use crate::race::norms::normalised_through_work_vector;
use crate::race::owner::Race;
use crate::race::owner_course::Course;
use crate::race::owner_shared::RaceShared;
use crate::scene::view_matrix::cross_of;
use rc2k_core::drive::computer_driver as driver;

/// `table[n + k]`, the index held to the count less one (unsigned).
fn held(
    shared: &RaceShared,
    table: fn(crate::race::checkpoints_store::CheckpointsRef, usize) -> u32,
    n: u32,
    k: u32,
) -> u32 {
    let i = driver::held_index(n, k, shared.vars().checkpoint_count);
    table(shared.checkpoints(), i as usize)
}

/// A checkpoint face's first point: (x, z).
fn face_point(course: &Course, face: u32) -> Result<(u32, u32), BadInput> {
    let point = crate::race::course_places::face_field::<u32>(course.reads(), face, 4)?;
    Ok((
        crate::race::scene_points::point_word(
            course.reads(),
            &crate::race::scene_points::no_own(),
            point,
            0,
        )?,
        crate::race::scene_points::point_word(
            course.reads(),
            &crate::race::scene_points::no_own(),
            point,
            2,
        )?,
    ))
}

/// (to - from) in x and z, y 0, as floats (the whole numbers turned into floats).
fn flat_way(from: &[u32], to: &[u32]) -> [f32; 3] {
    let x = to[0].wrapping_sub(from[0]);
    let z = to[2].wrapping_sub(from[2]);
    [x, 0, z].map(|v| x87::from_int(v as i32))
}

/// The vector `from` made one long (`race::norms::normalised_through_work_vector`).
fn normalised(race: &Race, from: &[f32]) -> [f32; 3] {
    let made = normalised_through_work_vector(race, std::array::from_fn(|k| from[k].to_bits()));
    made.map(f32::from_bits)
}

/// The range of the slot's point in `driver_points_now` / `_then` (four dwords a slot), where
/// `driver_point_now` / `_then` point.
fn slot_point(slot: u32) -> Result<std::ops::Range<usize>, BadInput> {
    let at = 4 * slot as usize;
    if at + 4 > 40 {
        return Err(BadInput("a computer driver's slot past the points"));
    }
    Ok(at..at + 4)
}

/// Whether the computer drives the work car this step: far enough into the race, and the car's
/// tilt (`crash_matrix[5]`) not below the driver's limit.
pub fn reaches_driving(race: &Race) -> bool {
    race.shared.car().run_ticks >= driver::FIRST_STEP
        && !x87::status_below(compare_full(
            race.shared.car().crash_matrix.at(5),
            race.shared.work().driver_tilt_limit,
        ))
}

/// With `own_recovery` the car's stuck check and reversing are kept in its own slot of the
/// per-car arrays (a network race's computer drivers); without, in the first, which every
/// computer car shares.
pub fn drive_computer_car(race: &Race, own_recovery: bool) -> Result<(), Refused> {
    let course = &race.course;
    let reaches = reaches_driving(race);
    if reaches && race.shared.vars().checkpoint_count == 0 {
        return Err(BadInput("no checkpoints (the tables' indices would be -1)").into());
    }
    // Held to the end: nothing called below reads the race's work variables.
    let mut w = race.shared.work_mut();
    w.driver_steer = 0;
    w.driver_throttle = 0;
    w.driver_brake = 0;
    w.driver_flags[0] = 0;
    w.driver_flags[1] = 0;
    w.driver_flags[2] = 0;
    w.driver_lookahead = 0;
    w.driver_flags[3] = 0;
    w.driver_aim = 0;
    w.driver_flag_bc = 0;
    // The car's slot too: every computer car uses the per-car arrays' first entry
    // (the game's own slip, kept as is).
    w.driver_slot = 0;
    let r = if own_recovery {
        w.current_car.min(9)
    } else {
        0
    };
    if !reaches {
        return Ok(());
    }
    let slot = r;
    // The slot's points by their byte offset in the tables (only `slot_point` reads them).
    w.driver_point_now = slot << 4;
    w.driver_point_then = slot << 4;
    let n = race.shared.car().checkpoint;
    let f = held(
        &race.shared,
        crate::race::checkpoints_store::face_run_on,
        n,
        2,
    );
    let (b1, b2) = crate::race::course_places::face_number(race.course.reads(), f)?.bends();
    let (b1, b2) = (u32::from(b1), u32::from(b2));
    w.driver_bend_a = b1;
    w.driver_bend_b = b2;
    if driver::narrow(b1, b2) {
        w.driver_flag_bc = 1;
        w.driver_lookahead = 1;
    }
    w.driver_lookahead = 1;
    let speed = (float_hypot_to_int(
        race.shared.car().velocity.at(0),
        race.shared.car().velocity.at(2),
    ) as u32)
        << 1;
    w.driver_speed = speed;
    let driver_slot = w.driver_slot;
    let (first, second, ahead) = driver::lookahead(
        w.driver_lookahead == 1,
        race.shared.car().wheel_surface_a[0],
        speed,
    );
    let turn = driver::turn(
        held(
            &race.shared,
            crate::race::checkpoints_store::angle_run_on,
            n,
            first,
        ),
        held(
            &race.shared,
            crate::race::checkpoints_store::angle_run_on,
            n,
            second,
        ),
    );
    w.driver_turn = turn;
    if driver::bend_noted(turn, w.driver_lookahead == 1) {
        if driver::sharp(turn) {
            let at = w.driver_slot as usize;
            w.driver_bend_noted[at] = 1;
        }
        let to = n.wrapping_add(ahead);
        if driver::bigger_bend(turn, w.driver_bend_turn[driver_slot as usize]) {
            w.driver_bend_turn[driver_slot as usize] = turn;
            w.driver_bend_to[driver_slot as usize] = to;
        }
    }
    let driver_slot = w.driver_slot;
    if driver::bend_passed(n, w.driver_bend_to[driver_slot as usize]) {
        w.driver_bend_to[driver_slot as usize] = 0;
        w.driver_bend_turn[driver_slot as usize] = 0;
    }
    let bend = driver::table_entry(
        held(
            &race.shared,
            crate::race::checkpoints_store::angle_run_on,
            n,
            0,
        ),
        held(
            &race.shared,
            crate::race::checkpoints_store::angle_run_on,
            n,
            4,
        ),
    );
    if driver::tight(bend) {
        w.driver_aim = 1;
    }
    let table = [0, 7, 14][driver::speed_table(
        w.driver_lookahead == 1,
        race.shared.car().wheel_surface_a[0],
    )];
    // The tables are bytes (`table_entry` at most 0x18: inside its table's 28).
    let byte = 4 * table + bend as usize;
    let listed = u32::from(w.wanted_speeds[byte / 4].to_le_bytes()[byte % 4]);
    let s = w.driver_slot;
    let near = w.driver_bend_to[s as usize] != 0;
    let want = driver::wanted_speed(
        listed,
        near,
        near && w.driver_bend_noted[s as usize] != 0,
        speed,
    );
    if !near {
        w.driver_bend_noted[s as usize] = 0;
    }
    // A measuring run of a test build may ask for another pace round the bends.
    #[cfg(feature = "remote")]
    let want = crate::measure::paced(want);
    w.driver_wanted_speed = want;
    if driver::eased(want) {
        w.driver_wanted_speed = int_toward_to_int(
            want as i32,
            race.shared.tables().computer_ease_speed,
            w.driver_start_blend,
        ) as u32;
    }
    let pedals = driver::pedals(speed, w.driver_wanted_speed);
    if let Some(t) = pedals.throttle {
        w.driver_throttle = t;
    }
    if pedals.hard {
        w.driver_flags[0] = 1;
    }
    if let Some(b) = pedals.brake {
        w.driver_brake = b;
    }
    let k = driver::offset_entry(n, w.driver_slot);
    w.driver_speed_scale = x87::loaded(w.bend_speeds[k as usize]);
    let (x, z) = face_point(
        &race.course,
        held(
            &race.shared,
            crate::race::checkpoints_store::face_run_on,
            n,
            0,
        ),
    )?;
    w.driver_from[0] = x;
    w.driver_from[2] = z;
    w.driver_from[1] = 0;
    let sharp = w.driver_bend_noted[w.driver_slot as usize] != 0;
    let aim = driver::aim_ahead(sharp, !sharp && w.driver_aim == 1, speed);
    let (x, z) = face_point(
        &race.course,
        held(
            &race.shared,
            crate::race::checkpoints_store::face_run_on,
            n,
            aim,
        ),
    )?;
    w.driver_to[0] = x;
    w.driver_to[2] = z;
    w.driver_to[1] = 0;
    let flat = flat_way(&w.driver_from, &w.driver_to);
    w.driver_flat[..3].copy_from_slice(&flat);
    let unit = normalised(race, &w.driver_flat);
    w.driver_flat_unit[..3].copy_from_slice(&unit);
    let ahead = cross_of(&w.driver_flat_unit, &w.driver_vector);
    w.driver_ahead[..3].copy_from_slice(&ahead);
    let ahead = normalised(race, &w.driver_ahead);
    w.driver_ahead[..3].copy_from_slice(&ahead);
    let (k1, k2) = (w.driver_speed_scale, course.numbers.k65536.get());
    w.driver_step_x = mul2_to_int(w.driver_ahead[0], k1, k2) as u32;
    w.driver_step_z = mul2_to_int(w.driver_ahead[2], k1, k2) as u32;
    w.driver_to[0] = w.driver_to[0].wrapping_add(w.driver_step_x);
    w.driver_to[2] = w.driver_to[2].wrapping_add(w.driver_step_z);
    let here = slot_point(slot)?;
    w.driver_points_now[here.start] = race.shared.car().position.bits_at(0);
    w.driver_points_now[here.start + 2] = race.shared.car().position.bits_at(2);
    w.driver_points_now[here.start + 1] = 0;
    let way = flat_way(&w.driver_points_now[here], &w.driver_to);
    w.driver_way[..3].copy_from_slice(&way);
    let unit = normalised(race, &w.driver_way);
    w.driver_way_unit[..3].copy_from_slice(&unit);
    w.driver_side[2] = x87::loaded(race.shared.car().crash_matrix.at(10));
    w.driver_side[0] = x87::negated(race.shared.car().crash_matrix.at(2));
    w.driver_side[1] = 0.0;
    let cross = cross_of(&w.driver_side, &w.driver_way_unit);
    for (k, v) in cross.into_iter().enumerate() {
        w.driver_work[k] = v.to_bits();
    }
    let (i, status) = times_fist_compare(
        w.driver_work[1],
        course.numbers.k256.get(),
        course.numbers.zero.get(),
    );
    w.driver_bend_index = i as u32;
    let steer = driver::steering(
        i as u32,
        x87::status_below(status),
        race.shared.car().gear == -1,
    );
    w.driver_steer = steer;
    // A network race's computer drivers recover each on its own slot; the single-player game's
    // share the first (every car's stuck check lands on whichever car the count falls on).
    let r = r as usize;
    let here = slot_point(slot)?;
    let (x, z) = (
        w.driver_points_now[here.start],
        w.driver_points_now[here.start + 2],
    );
    let mut slot = driver::Recovery {
        steps: w.driver_steps[r],
        reverse_left: w.driver_reverse_left[r],
        tries: w.driver_reverse_tries[r],
        then: (
            w.driver_points_then[here.start],
            w.driver_points_then[here.start + 2],
        ),
    };
    let turn = driver::recovery_turn(&mut slot, (x, z), race.shared.car().gear);
    w.driver_steps[r] = slot.steps;
    w.driver_reverse_left[r] = slot.reverse_left;
    w.driver_reverse_tries[r] = slot.tries;
    w.driver_points_then[here.start] = slot.then.0;
    w.driver_points_then[here.start + 2] = slot.then.1;
    if turn.reversing {
        w.driver_flags[2] = 1;
        w.driver_brake = 0x100;
    }
    if turn.handbrake {
        w.driver_flags[1] = 1;
    }
    if let Some(moved) = turn.moved {
        w.driver_moved = moved;
    }
    if turn.fourth {
        w.driver_flags[3] = 1;
    }
    Ok(())
}
