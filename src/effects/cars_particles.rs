//! `effects::cars_particles`: the effects' frame for each car, when the settings'
//! `other_marks_shown` is 1. For each of the settings' `cars_copy` cars (from the last) it sets the
//! emitting car, the matrix's adjugate (`CarEffects::matrix`, `scene::adjugate_matrix`), the motion
//! history (`steps`), the mean of the last four motions (`motion`) with its length (`pace`,
//! rounded) and a rate from it (`rate`), the side factors (from the up vector and the car's vector
//! across, `x87::normalised3`, `x87::crossed_turned`) and two more values from the looks table by
//! the car's model. While `reset_wait` counts down the mean and its length are 0. Then it runs
//! `effects::emit_car_particles` (unless `reset_wait` counts down, by one),
//! `effects::emit_exhaust_smoke`, `emit_twin_particle_first` and `emit_twin_particle_second`.
//!
//! Refuses null settings, more than 8 cars, a car's null matrix or vector, a car model of 34
//! or more, and the emitters' refusals; on a refusal nothing stays written (all it may write is put
//! back).

use crate::effects::emit_car_particles::emit_car_particles;
use crate::effects::emitters::*;
use crate::effects::owner::Effects;
use crate::effects::{emit_exhaust_smoke, emit_twin_particle_first, emit_twin_particle_second};
use crate::errors::{BadInput, Refused};
use crate::math::x87;
use crate::math::x87_float as bh;

use crate::race::effects_settings_store::car_handle;
use crate::scene::adjugate_matrix::adjugate_matrix;

const MOST_CARS: u32 = 8;
// The looks by the car's model are `SplineHead.looks` (33 pairs of dwords, 8 bytes
// apart). The cars have 34 models: model 32's second dword is the spline faces' count,
// model 33 (the Clio's) reads that and the float after it (a slip kept as is):
// `SplineHead::look` reads past the table's end.
const MODELS: u32 = 34;

/// The cars' numbers, last first, worked out without writing: none when the settings'
/// `other_marks_shown` is not 1.
fn cars(effects: &crate::effects::owner::Effects) -> Result<Vec<usize>, Refused> {
    let marks = effects.settings()?;
    Ok({
        if marks.other_marks_shown != 1 {
            return Ok(Vec::new());
        }
        let count = marks.cars_copy as i32;
        (0..count.clamp(0, MOST_CARS as i32 + 1) as u32)
            .rev()
            .map(|n| n as usize)
            .collect()
    })
}

/// Why the frame refuses, if it does (its own checks), worked out without writing.
fn refusal(
    effects: &crate::effects::owner::Effects,
    settings: u32,
) -> Result<Option<&'static str>, Refused> {
    let marks = effects.settings()?;
    Ok({
        if settings == 0 {
            return Ok(Some("null marks settings"));
        }
        if marks.other_marks_shown == 1 && marks.cars_copy as i32 > MOST_CARS as i32 {
            return Ok(Some("more than 8 cars"));
        }
        for n in cars(effects)? {
            let car = &marks.cars[n];
            if !effects.has_whole(car) || !effects.has_parts(car) {
                return Ok(Some("a car's null matrix or vector"));
            }
            if car.model >= MODELS {
                return Ok(Some("a car model past the cars' 34"));
            }
        }
        None
    })
}

pub fn cars_particles(effects: &Effects) -> Result<(), Refused> {
    let paths = &effects.paths;
    let (particles, ring) = (&effects.particles, &effects.ring);
    let settings: u32 = effects.setup.settings.is_set.get();
    if let Some(why) = refusal(effects, settings)? {
        return Err(BadInput(why).into());
    }
    let count = cars(effects)?.len() as u32;
    for n in (0..count).rev() {
        let tag_k = effects.kinds.emitter.borrow().tag_k;
        effects.kinds.emitter.borrow_mut().tag =
            bh::to_int(bh::int(n as i32) * bh::int(tag_k)) as u32;
        effects.kinds.emitter.borrow_mut().car = car_handle(n as usize);
        // The car's record is written to from here to the end of its turn, and the emitters
        // below read it as the `car` they are handed: none of them takes the settings itself.
        let mut settings = effects.settings_mut()?;
        let car = &mut settings.cars[n as usize];
        let whole = &car.whole(&*effects.car_parts()?)?;
        adjugate_matrix(whole, &mut car.matrix);
        for (to, from) in [(3, 2), (2, 1), (1, 0)] {
            for k in 0..3 {
                car.steps[to][k] = car.steps[from][k];
            }
        }
        for k in 0..3 {
            car.steps[0][k] =
                x87::sub(matrix_float(whole, 0x30 + 4 * k as u32)?, car.last_place[k]);
        }
        let mean_k = effects.setup.floats.quarter;
        for k in 0..3 {
            car.motion[k] = x87::sum4_times(
                car.steps[0][k],
                car.steps[1][k],
                car.steps[2][k],
                car.steps[3][k],
                mean_k,
            );
        }
        for (k, cell) in car.last_place.iter_mut().enumerate().take(3) {
            *cell = matrix_float(whole, 0x30 + 4 * k as u32)?;
        }
        let [k1, k2, k3] = effects.kinds.emitter.borrow().rate_k.map(f32::to_bits);
        let one = effects.setup.floats.one;
        let (length, rate) = x87::length_and_rate(car.motion.each_ref(), k1, k2, one, k3);
        car.pace = length as u32;
        car.rate = rate as u32;
        if car.reset_wait != 0 {
            car.motion = [0.0; 3];
            car.pace = 0;
        }
        let parts = &car.parts(&*effects.car_parts()?)?;
        let up = effects.kinds.emitter.borrow().up.map(f32::to_bits);
        let across = [
            x87::product_difference(
                up[1],
                matrix_float(parts, 8)?,
                up[2],
                matrix_float(parts, 4)?,
            ),
            x87::product_difference(
                up[2],
                matrix_float(parts, 0)?,
                up[0],
                matrix_float(parts, 8)?,
            ),
            x87::product_difference(
                up[0],
                matrix_float(parts, 4)?,
                up[1],
                matrix_float(parts, 0)?,
            ),
        ];
        let across = x87::normalised3(across.map(f32::to_bits), one);
        let across = across.map(f32::to_bits);
        effects.kinds.emitter.borrow_mut().across = across.map(f32::from_bits);
        let b = x87::crossed_turned(
            across,
            &car.parts(&*effects.car_parts()?)?,
            &car.whole(&*effects.car_parts()?)?,
        );
        effects.kinds.emitter.borrow_mut().side_b = b.map(f32::from_bits);
        let a = [
            x87::product_difference(b[1], across[2], b[2], across[1]),
            x87::product_difference(b[2], across[0], b[0], across[2]),
            x87::product_difference(b[0], across[1], b[1], across[0]),
        ];
        effects.kinds.emitter.borrow_mut().side_a = a;
        let model = car.model;
        let looks = {
            let head = paths.spline_head.borrow();
            [
                head.look(2 * model as usize),
                head.look(2 * model as usize + 2),
            ]
        };
        effects.kinds.emitter.borrow_mut().looks[0] = looks[0];
        effects.kinds.emitter.borrow_mut().looks[1] = looks[1];
        if car.reset_wait != 0 {
            car.reset_wait = car.reset_wait.wrapping_sub(1);
        } else {
            emit_car_particles(effects, car)?;
        }
        emit_exhaust_smoke::emit_exhaust_smoke(paths, particles, ring, car, effects)?;
        emit_twin_particle_first::emit_twin_particle_first(effects, car)?;
        emit_twin_particle_second::emit_twin_particle_second(effects, car)?;
    }
    Ok(())
}
