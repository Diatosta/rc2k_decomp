//! Bumps the work car against another (given its block and number): the corner
//! met (`corner_turned`) goes into `contact_point`; contact record 6's
//! force is zeroed and both cars' contact flags set; the relative speed goes into
//! the relative speed (its length goes to the bump sound); the speeds are shared out
//! (`SHARE_A` / `SHARE_B`), the places' difference / 65536 times the push scale becomes
//! the push, times `three`, added to the work car's speed and taken from the other's; both
//! speeds are turned into the cars' frames; finally `physics::place_sound_e1_other`.
//!
//! The straight float runs are plain Rust over `X` in the named helpers below.
//!
//! Refuses what `place_sound_e1_other` refuses (what was
//! written is put back).

use crate::errors::Refused;
use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::X;
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::memory::session::PlainFloat;
use crate::physics::car_store::Car;
use crate::physics::step_families::ContactInputs;
use crate::race::numbers_store::Numbers;

use crate::math::matrix3::{extended, rounded_value};
use crate::math::x87::loaded;
use crate::math::x87_float::int;
use crate::physics::scale_vector::scale_vector;
use crate::physics::vector_length::vector_length;
use crate::scene::rotate_point::rotate_point;

/// The block's speed turned by its matrix into its car-frame speed.
fn turn_speed(block: &mut Car) {
    let turned = rotate_point(
        &block.car_inverse_matrix,
        [0, 1, 2].map(|k| extended(block.velocity[k])),
    );
    for (k, e) in turned.into_iter().enumerate() {
        block.local_velocity[k] = rounded_value(e);
    }
}

/// How much of each car's speed the other's share takes: the first car keeps `SHARE_B` of its own
/// and takes `SHARE_A` of the other's.
const SHARE_A: f32 = 0.4;
const SHARE_B: f32 = 0.6;
/// The places' difference over 65536 is scaled by this into the push.
const PUSH_SCALE: f32 = 0.5;

fn steps(
    c: &ContactInputs<'_>,
    corner_turned: &[PlainFloat; 3],
    other_car: &mut Car,
    other_car_number: u32,
    car: &mut Car,
) -> Result<(), Refused> {
    // The relative speed and the push: each is made before it is read, within this bump.
    let mut relative = [0.0f32; 3];
    let mut push = [0.0f32; 3];
    {
        let turned = [0, 1, 2].map(|k| loaded(&corner_turned[k]).to_bits());
        c.contact.borrow_mut().contact_point = turned;
    }
    c.tables.borrow_mut().contacts[6].force = [0.0; 3];
    car.contact_flag = true;
    other_car.contact_flag = true;
    relative_speed(car, &mut relative, &other_car.velocity);
    let bump_speed_length = rounded_value(vector_length(&relative));
    share_out_speeds(
        car,
        crate::math::x87_float::ld(SHARE_A.to_bits()),
        crate::math::x87_float::ld(SHARE_B.to_bits()),
        &mut other_car.velocity,
    );
    // Pushed apart by the places' difference.
    push_apart(
        car,
        crate::math::x87_float::ld(PUSH_SCALE.to_bits()),
        &mut push,
        c.numbers,
        &other_car.position,
    );
    let factor = extended(c.numbers.three.get());
    scale_vector(&mut push, factor);
    add_push(car, &push, &mut other_car.velocity);
    turn_speed(other_car);
    turn_speed(car);
    {
        crate::physics::place_sound_e1_other::place_sound_e1_other(
            &c.sound,
            other_car_number,
            bump_speed_length,
            car,
        )
    }?;
    Ok(())
}

/// `corner_turned` the corner met, `other_car` the other car's block, `other_car_number` its number.
pub fn bump_cars(
    c: &ContactInputs<'_>,
    corner_turned: &[PlainFloat; 3],
    other_car: &mut Car,
    other_car_number: u32,
    car: &mut Car,
) -> Result<(), Refused> {
    steps(c, corner_turned, other_car, other_car_number, car)
}

// ---- the x87 arithmetic ----

/// the work car's speed less `d` (the other car's), on each axis, into the relative speed.
fn relative_speed(car: &Car, relative: &mut [f32; 3], d: &[f32; 3]) {
    for (k, relative_k) in relative.iter_mut().enumerate() {
        relative_k.st(car.velocity.ld(k) - d.ld(k));
    }
}

/// the two cars' speeds shared out on each axis, with a the work car's speed and b the other's
/// (`s`): `a' = a x share_a + b x share_b`, `b' = a x share_b + b x share_a`.
fn share_out_speeds(car: &mut Car, share_a: X, share_b: X, s: &mut [f32; 3]) {
    for k in 0..3 {
        let own = car.velocity.ld(k);
        let other = s.ld(k);
        let new_other = own * share_b + other * share_a;
        let new_own = own * share_a + other * share_b;
        car.velocity.st_at(k, new_own);
        s.st_at(k, new_other);
    }
}

/// the push on each axis: the places' difference (the work car's less `d`'s) over 65536 times the
/// push scale.
fn push_apart(car: &Car, push_scale: X, push: &mut [f32; 3], numbers: &Numbers, d: &[f32; 3]) {
    for (k, push_k) in push.iter_mut().enumerate() {
        let gap = int(car.position.bits_at(k) as i32) - int(d.bits_at(k) as i32);
        push_k.st(gap / numbers.k65536.ld() * push_scale);
    }
}

/// the push added to the work car's speed on each axis, then taken from `d`'s.
fn add_push(car: &mut Car, push: &[f32; 3], d: &mut [f32; 3]) {
    for (k, push_k) in push.iter().enumerate() {
        let moved = car.velocity.ld(k) + push_k.ld();
        car.velocity.st_at(k, moved);
    }
    for (k, push_k) in push.iter().enumerate() {
        let moved = d.ld(k) - push_k.ld();
        d.st_at(k, moved);
    }
}

#[cfg(test)]
mod tests;
