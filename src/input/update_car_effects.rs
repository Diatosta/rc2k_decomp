//! One car's force feedback for one device. From the car's physics (the view block) and its
//! sound object it fills the object's feedback inputs (the local velocity times ten, the knock
//! from the impact's angle and weight, the surface effect and speed) and sends up to seven "set"
//! requests (`input::set_effect`): the steering and engine effects by the surface kind, the
//! car's landing or a steering force, a knock effect once per knock, and a speed-change effect
//! (the change of the velocity input since last time, held to +-0x200, halved). The x87 work
//! rounds as the game's x87 does. Refuses (before anything) a surface number past the table's 16.

use crate::errors::{BadInput, Refused};
use crate::input::store::{DeviceLink, ForceFeedback};
use crate::math::x87::mul_to_int;
use crate::math::x87_float::{Loadable, ld, st, to_int};
use crate::memory::plain_floats::FloatRow;
use crate::system::owner::System;
use rc2k_core::input::effects::Change;
use rc2k_core::input::feedback::surface_effect;

#[derive(Clone, Copy)]
enum Effect {
    Steering = 0,
    Surface = 1,
    Landing = 2,
    Knock = 3,
    /// Effect 4: set with the steering effect on every surface kind, to the same figure on kinds 5, 9, 0 (0x100) and 7 (0x55), else 0 (probably a second force on the same device; nothing else shows what it drives).
    Fourth = 4,
    SpeedChange = 5,
}

/// A "set" request of one effect with its two numbers; the second number is what the
/// next request that has none of its own repeats.
struct Requests<'a> {
    feedback: &'a ForceFeedback,
    link: &'a DeviceLink,
    last_strength: u32,
}

impl Requests<'_> {
    fn set(&mut self, effect: Effect, a: u32, b: u32) -> Result<(), Refused> {
        self.last_strength = b;
        crate::input::set_effect::set_effect(
            self.feedback,
            self.link,
            effect as usize,
            Change::Set,
            a,
            b,
        )
    }
}

const KIND_COUNT: u32 = 16;

/// (a - b) x c as a whole number, rounded as the x87 rounds.
fn sub_mul_to_int(a: impl Loadable, b: impl Loadable, c: impl Loadable) -> i32 {
    to_int((ld(a) - ld(b)) * ld(c))
}

/// The angle atan2(y, x) and the knock (full - |angle| x s) x d x tenth as a whole number:
/// (the angle's bits, the knock).
fn knock(
    y: impl Loadable,
    x: impl Loadable,
    s: impl Loadable,
    full: impl Loadable,
    d: impl Loadable,
    tenth: impl Loadable,
) -> (u32, i32) {
    let angle = ld(y).atan2(ld(x));
    let knock = (ld(full) - angle.abs() * ld(s)) * ld(d) * ld(tenth);
    (st(angle), to_int(knock))
}

/// The car's feedback for the frame, the angle written to `scratch`. `view` the view block,
/// `o` the car's sound object, `link` the device's.
fn update_car_effects_with(
    effects: &ForceFeedback,
    view: &crate::physics::car_store::Car,
    o: &crate::sound::store::SoundObjectCell,
    link: &DeviceLink,
    engine_vibration: bool,
    scratch: &std::cell::Cell<u32>,
) -> Result<(), Refused> {
    let surface = o.borrow().surface;
    if surface >= KIND_COUNT {
        return Err(BadInput("a surface number past the effect kinds' 16").into());
    }
    let mut out = Requests {
        feedback: effects,
        link,
        last_strength: 0,
    };
    o.borrow_mut().wheels_off = view.front_wheels_off;
    let ten = effects.effect_ten.get();
    o.borrow_mut().effect_in[0] = mul_to_int(view.local_velocity.bits_at(0), ten) as u32;
    o.borrow_mut().effect_in[1] =
        sub_mul_to_int(view.drive_speed_a, view.local_velocity.at(2), ten) as u32;
    o.borrow_mut().effect_in[2] = mul_to_int(view.local_velocity.bits_at(0), ten) as u32;
    o.borrow_mut().effect_in[3] = mul_to_int(view.local_velocity.bits_at(2), ten) as u32;
    // The knock's force from its inputs (angle from y = `knock_in[2]`, x = `knock_in[0]`).
    if o.borrow().knock_in[3] != 0.0 && o.borrow().knock_in[0] != 0.0 {
        let (angle, force) = knock(
            o.borrow().knock_in[2],
            o.borrow().knock_in[0],
            effects.effect_angle_scale.get(),
            effects.effect_full.get(),
            o.borrow().knock_in[3],
            effects.effect_tenth.get(),
        );
        scratch.set(angle);
        o.borrow_mut().knock = force as u32;
    } else {
        o.borrow_mut().knock = 0;
    }
    o.borrow_mut().knock_in = [0.0; 4];
    // The surface effect: the surface's kind and the speed; nearly still, the engine's shake
    // unless the player has switched it off.
    let table_kind = effects.surface_effect_kinds[surface as usize];
    let shake = surface_effect(
        table_kind,
        o.borrow().sum_a,
        o.borrow().revs,
        engine_vibration,
    );
    let kind = shake.kind;
    crate::remote::note_shake(&shake, engine_vibration);
    out.set(Effect::Surface, shake.row, shake.speed)?;
    let strength = || o.borrow().effect_request_b;
    let mut landed_now = false;
    match kind {
        5 | 9 | 0 => {
            out.set(Effect::Fourth, 0x100, strength())?;
            out.set(Effect::Steering, 0, strength())?;
        }
        7 => {
            out.set(Effect::Fourth, 0x55, strength())?;
            out.set(Effect::Steering, 0x55, strength())?;
        }
        8 => {
            out.set(Effect::Fourth, 0, strength())?;
            out.set(Effect::Steering, 0, strength())?;
        }
        _ => {
            out.set(Effect::Fourth, 0, strength())?;
            if o.borrow().wheels_off {
                // Wheels off the ground.
                o.borrow_mut().landed = true;
                out.set(Effect::Steering, 0, strength())?;
                out.set(Effect::Surface, 0, 0x100)?;
                out.set(Effect::Fourth, 0, strength())?;
                landed_now = true;
            } else if o.borrow().landed {
                // Back on the ground.
                o.borrow_mut().landed = false;
                out.set(Effect::Steering, 0x100, strength())?;
                let carried = out.last_strength;
                out.set(Effect::Landing, 0x100, carried)?;
            } else {
                // A steering force from the sideways and forward velocities.
                let a = (o.borrow().effect_in[0] << 1).wrapping_add(o.borrow().effect_in[1]) << 1;
                let a = (a as i32).wrapping_abs();
                if a > 0x14 {
                    let a = ((a - 0x14) as u32).min(0x100);
                    out.set(Effect::Steering, 0x100 - a, strength())?;
                } else {
                    out.set(Effect::Steering, 0x100, strength())?;
                }
            }
        }
    }
    if !landed_now {
        // The knock effect, once per knock.
        let force = o.borrow().knock;
        let mut counted = false;
        if force != 0 && !o.borrow().wheels_off {
            if o.borrow().knock_count == 0 {
                let push = if (force as i32) < 0 {
                    0xFFFF_FF00
                } else {
                    0x100
                };
                let carried = out.last_strength;
                out.set(Effect::Knock, push, carried)?;
                let count = o.borrow().knock_count.wrapping_add(1);
                o.borrow_mut().knock_count = count;
                counted = true;
            } else {
                o.borrow_mut().knock = 0;
            }
        }
        if !counted && (o.borrow().knock_count != 0) {
            let count = o.borrow().knock_count.wrapping_add(1);
            o.borrow_mut().knock_count = count;
            if o.borrow().knock_count >= 4 {
                o.borrow_mut().knock_count = 0;
            }
        }
    }
    // The change of `effect_in[3]` since the last time.
    let now = o.borrow().effect_in[3];
    let before = o.borrow().last_forward_speed;
    o.borrow_mut().last_forward_speed = now;
    let change = (now.wrapping_sub(before) as i32).clamp(-0x200, 0x200) >> 1;
    let carried = out.last_strength;
    out.set(Effect::SpeedChange, change as u32, carried)
}

/// The car's force feedback for the frame (x87 arithmetic; the plain-float version in
/// `rc2k_core::input::feedback` waits for the float pass). `engine_vibration`: the player's
/// switch for the engine's part of it.
pub fn update_car_effects(
    effects: &ForceFeedback,
    view: &crate::physics::car_store::Car,
    object: &crate::sound::store::SoundObjectCell,
    link: &DeviceLink,
    engine_vibration: bool,
    system: &System,
) -> Result<(), Refused> {
    update_car_effects_with(
        effects,
        view,
        object,
        link,
        engine_vibration,
        &system.machine().scratch,
    )
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::vectors::{Differential, Kind, differential};

    #[test]
    fn sub_mul_to_int_matches_the_assembly() {
        let test = Differential {
            name: "input.update_car_effects.sub_mul_to_int",
            cases: 6000,
            seed: 209,
            kinds: [Kind::Exact; 4],
            fill: &|rng, m| {
                for d in &mut m[..3] {
                    *d = if rng.below(2) == 0 {
                        rng.moderate()
                    } else {
                        rng.fl()
                    };
                }
                m[3] = 0xAAAA_AAAA;
            },
            plain: &|c| c[3].set(sub_mul_to_int(c[0].get(), c[1].get(), c[2].get()) as u32),
        };
        differential(test);
    }

    #[test]
    fn knock_matches_the_assembly() {
        let mut kinds = [Kind::Exact; 8];
        kinds[6] = Kind::Ulp1;
        let test = Differential {
            name: "input.update_car_effects.knock",
            cases: 6000,
            seed: 210,
            kinds,
            fill: &|rng, m| {
                for d in &mut m[..6] {
                    *d = rng.moderate();
                }
                m[6] = 0xAAAA_AAAA;
                m[7] = 0xAAAA_AAAA;
            },
            plain: &|c| {
                let v: Vec<u32> = c[..6].iter().map(std::cell::Cell::get).collect();
                let (angle, force) = knock(v[0], v[1], v[2], v[3], v[4], v[5]);
                c[6].set(angle);
                c[7].set(force as u32);
            },
        };
        differential(test);
    }
}
