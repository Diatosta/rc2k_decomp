//! The work car's pace notes, each physics step. Only with `finish_flag`, `go_stand_timer`,
//! `started_stand_timer`, `in_credits`, `false_start_count` and the car's `all_wheels_off` all 0,
//! `driver_kind` 1 and `run_ticks` 1000 or more (unsigned), and not with `hold_car_revs` set
//! outside a replay. In a replay the viewer shows (or renders) the notes are called where it plays
//! at the normal speed and the car is in a view whose HUD is on; elsewhere they are passed over in
//! silence (`last_pace_call` moved on as by the calls), so none comes late in a burst. Then the
//! checkpoints ahead: the car speed x `pace_scale` / eight, rounded; the target is the car's
//! checkpoint (`reset_checkpoint`) plus that when not negative, 0 when at or past the count. Past
//! the last called (`last_pace_call`, unsigned): more than 16 past moves it up to the target first,
//! then every checkpoint after it up to the target (at least one) has its group called
//! (`physics::queue_pace_note`), and `last_pace_call` becomes the target. Then (unless it left at
//! the start) `physics::expire_car_events`.
//!
//! Refuses what its calls refuse.

use crate::errors::Refused;
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::figures::PACE_SCALE;
use crate::physics::step_families::CheckpointInputs;
use crate::race::work_store::RaceWork;
use rc2k_core::physics::pace_calls::{
    CallGates, CallPlace, Calls, ReplayHearing, call_target, calls, calls_of,
};

/// What keeps the pace notes quiet this step.
fn gates(work: &RaceWork, car: &Car) -> CallGates {
    CallGates {
        finish: car.finish_flag,
        go_stand_timer: car.go_stand_timer,
        started_stand_timer: car.started_stand_timer,
        in_credits: work.in_credits != 0,
        false_starts: car.false_start_count,
        all_wheels_off: car.all_wheels_off,
    }
}
const ONE_F32: u32 = 0x3F80_0000;

/// Where this step runs: a race, a replay the viewer shows (or renders), or the revs held
/// outside one. In a replay the work car is heard when the replay plays at the normal speed and
/// the car is in a view whose HUD is on.
fn place_of(c: &CheckpointInputs<'_>) -> CallPlace {
    let replay_file = c.shared.replay_file();
    if !replay_file.hold_car_revs {
        return CallPlace::Race;
    }
    if !rc2k_core::drive::replay_frames::draws_replay(c.course.replay_mode()) {
        return CallPlace::Held;
    }
    let car = c.work.borrow().current_car;
    let view = c.shared.view();
    CallPlace::Replay(ReplayHearing {
        playing: !replay_file.viewer_stopped,
        normal_speed: view.after_credits == 0,
        shown_with_hud: car < 32 && view.cars_with_hud() & (1 << car) != 0,
    })
}

// Core: `rc2k_core::physics::pace_calls::{calls_of, call_target, calls}`.
pub fn pace_notes_step(
    c: &CheckpointInputs<'_>,
    sound: &crate::sound::owner::Sound,
    audio: &crate::audio::owner::Audio,
    car: &mut Car,
) -> Result<(), Refused> {
    let (physics, numbers, frame_work) = (c.physics, c.numbers, &c.frame_work);
    let work = c.work;
    let scene_clock = c.shared.run().scene_clock;
    let step = calls_of(
        &gates(&work.borrow(), car),
        car.driver_kind,
        car.run_ticks,
        place_of(c),
    );
    if step == Calls::Quiet {
        return Ok(());
    }
    // Multiply, divide, round (the extra division by 1.0 is exact).
    let ahead = crate::math::x87::mul_div_div_to_int(
        car.local_velocity.bits_at(2),
        PACE_SCALE,
        numbers.eight,
        ONE_F32,
    );
    let target = call_target(
        car.reset_checkpoint,
        ahead,
        c.vars.borrow().checkpoint_count,
    );
    match calls(target, car.last_pace_call) {
        Some((last, _)) if step == Calls::Called => {
            car.last_pace_call = last;
            let mut checkpoint = last;
            loop {
                checkpoint = checkpoint.wrapping_add(1);
                crate::physics::queue_pace_note::queue_pace_note(
                    physics,
                    frame_work,
                    &work.borrow(),
                    scene_clock,
                    car,
                    checkpoint,
                    sound,
                    audio,
                )?;
                if checkpoint >= target {
                    break;
                }
            }
            car.last_pace_call = target;
        }
        // Passed over: as far as the calls would have gone, with none made.
        Some(_) => car.last_pace_call = target,
        None => {}
    }
    crate::physics::expire_car_events::expire_car_events(car, scene_clock)?;
    Ok(())
}
