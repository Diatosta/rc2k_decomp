//! Tells the work car's engine sound object (the one for the current car) the car's
//! state: active flag 1; the revs; the same car value in four voice slots; the share (the speed
//! over `sound_speed_scale`) and 1.0 (both 0 with the object's mute flag set) into its four
//! voices; the volume held to 0 ..= 0x100; the gear; the brake and slide words; the car's place
//! less the listener's (the first view block's with `players` 1, else the work car's own) turned
//! by the heard turn (`race::heard_turn::turn`) times 1/65536; the car's velocity turned likewise.
//!
//! The exact x87 version (the runs over the object, plain Rust over `X`) stays for
//! `physics::engine_sound`.
//!
//! Refuses (before anything) a null sound object, or a null view block when it is read.

use crate::errors::{BadInput, Refused};
use crate::math::cell_x87::PlainX87;
use crate::math::matrix3::{extended, rounded_value};
use crate::math::x87::{ext_times, ints_diff_80};
use crate::math::x87_float::X;
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::race::numbers_store::Numbers;
use crate::race::owner_shared::RaceShared;
use crate::scene::matrix::Matrix;
use crate::scene::rotate_point::rotate_point;

/// The shares into the voices; the integer steps between are in Rust.
fn shares(numbers: &Numbers, shared: &RaceShared, so: &crate::sound::store::SoundObjectCell) {
    start_slip_share(numbers, shared);
    if shared.car().all_wheels_off != 0 {
        shared.car_mut().sound_slip_share = 0.0;
        shared.car_mut().sound_level = 0.0;
        shared.car_mut().sound_speed = 0.0;
    }
    set_voice_shares(numbers, &shared.car(), so);
}

/// The car the sound is heard from: view 0's block with one player (none if it has no
/// block), else the work car, or the followed car while every car of a replay is heard in one
/// view.
fn listener(shared: &RaceShared) -> Option<[f32; 3]> {
    if shared.view().players == 1 {
        shared
            .car_blocks()
            .of(shared.view().view_blocks[0])
            .map(|block| block.camera_position)
    } else {
        Some(
            crate::race::heard_cars::listener_place(shared)
                .unwrap_or_else(|| shared.car().camera_position),
        )
    }
}

/// The exact x87 version (for `physics::engine_sound`).
pub fn car_sound_state(
    numbers: &Numbers,
    view_turn: &Matrix,
    shared: &RaceShared,
    sound: &crate::sound::owner::Sound,
) -> Result<(), Refused> {
    let Some(l) = listener(shared) else {
        return Err(BadInput("a null view block").into());
    };
    let so = crate::sound::store::current_object(sound, &shared.work());
    so.borrow_mut().new_revs = true;
    so.borrow_mut().revs = shared.car().engine_sound_revs;
    let w = shared.car().wheel_surface_a[4];
    for voice in &mut so.borrow_mut().voices {
        voice.surface = w;
    }
    shares(numbers, shared, so);
    let n = shared.car().throttle as i32;
    so.borrow_mut().throttle = n.clamp(0, 0x100) as u32;
    so.borrow_mut().gear = shared.car().gear as u32;
    so.borrow_mut().speed = shared.car().mean_drive_speed;
    so.borrow_mut().wheels_off =
        (shared.car().front_wheels_off & shared.car().rear_wheels_off) != 0;
    so.borrow_mut().other_view = (shared.car().camera_mode_is_2_or_3 ^ 1) != 0;
    let d = |c: u32, other: u32| ints_diff_80(c as i32, other as i32);
    let place = [
        d(shared.car().position.bits_at(0), l.bits_at(0)),
        d(shared.car().position.bits_at(1), l.bits_at(1)),
        d(shared.car().position.bits_at(2), l.bits_at(2)),
    ];
    let m = shared.heard_turn.get().turn(view_turn);
    let out = rotate_point(&m, place);
    let k = numbers.one_over_65536.get();
    for (i, e) in out.iter().enumerate() {
        so.borrow_mut().place[i] = rounded_value(ext_times(*e, k));
    }
    let out = rotate_point(
        &m,
        [
            extended(shared.car().crash_matrix.at(8)),
            extended(shared.car().crash_matrix.at(9)),
            extended(shared.car().crash_matrix.at(10)),
        ],
    );
    for (i, e) in out.iter().enumerate() {
        so.borrow_mut().motion[i] = rounded_value(*e);
    }
    Ok(())
}

// ---- the x87 arithmetic ----

/// `[sound_slip_share] = [slip_speed] / [sound_speed_scale]`, `[sound_level] = 1`, as plain Rust
/// over `X`.
fn start_slip_share(numbers: &Numbers, shared: &RaceShared) {
    let slip_share = shared.car().slip_speed.ld() / numbers.sound_speed_scale.ld();
    shared.car_mut().sound_slip_share.st(slip_share);
    shared.car_mut().sound_level.st(X(1.0));
}

/// Every voice's three shares from the car: the sound level, the slip share times 256 and the
/// sound speed, each stored as a float.
fn set_voice_shares(numbers: &Numbers, car: &Car, o: &crate::sound::store::SoundObjectCell) {
    let stored = |x: X| f32::from_bits(crate::math::x87_float::st(x));
    let share_b = stored(car.sound_level.ld());
    let share_c = stored(car.sound_slip_share.ld() * numbers.k256.ld());
    let share_a = stored(car.sound_speed.ld());
    for voice in &mut o.borrow_mut().voices {
        voice.share_b = share_b;
        voice.share_c = share_c;
        voice.share_a = share_a;
    }
}

#[cfg(test)]
mod tests;
