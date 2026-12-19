//! The test driver's drive along a path (`follow`): the first player's car steered along a line
//! of places at a steady speed by the computer's wheel (its steering and pedals forced), with what
//! the car felt on the way, once up to speed, kept: the largest jolts up and down, the wheels off
//! the ground, the slowest it went. A check of how a road is driven where the computer's own
//! driver would leave it (a side road off the stage's line).
//!
//! ```text
//! <id> follow <speed> <x> <z> <x> <z> ...   drive the path (metres; speed as the state's)
//! <id> follow                               what was felt so far, and whether the path's end is reached
//! <id> follow off                           the wheel given back
//! ```

use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use std::sync::Mutex;

/// How far ahead along the path the car steers for, in metres.
const LOOK_AHEAD: f64 = 8.0;
/// The steering word for a radian off the place steered for.
const STEER_GAIN: f64 = 700.0;
/// The steering word's range.
const STEER_MOST: f64 = 511.0;
/// The full throttle and brake words.
const PEDAL_FULL: f64 = 256.0;
/// The throttle word for a unit of speed under the speed wanted.
const THROTTLE_GAIN: f64 = 40.0;
/// How near the speed wanted the car must have come for the slowest speed to be kept.
const UP_TO_SPEED: f64 = 0.8;
/// How near the path's last place counts as its end, in metres.
const END_REACH: f64 = 4.0;

/// A drive along a path and what was felt on it.
struct Follow {
    path: Vec<[f64; 2]>,
    speed: f64,
    /// The car's vertical speed and wheels' squeeze at the last pump.
    last: Option<(f64, [f32; 4])>,
    pumps: u32,
    most_jolt: f64,
    most_jolt_at: [f64; 2],
    most_squeeze: f64,
    off_pumps: u32,
    slowest: Option<f64>,
    most_off_path: f64,
    reached_speed: bool,
    done: bool,
}

static FOLLOW: Mutex<Option<Follow>> = Mutex::new(None);

fn follow() -> std::sync::MutexGuard<'static, Option<Follow>> {
    FOLLOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The `follow` command's answer.
pub fn command(words: &[&str]) -> Option<String> {
    match words {
        [] => Some(follow().as_ref().map_or("none".to_string(), report)),
        ["off"] => {
            let answer = follow().take().map_or("none".to_string(), |f| report(&f));
            crate::drive::pilot::force_steering(None);
            crate::drive::pilot::force_pedals(None);
            crate::drive::pilot::set_on(false);
            Some(answer)
        }
        [speed, places @ ..] if places.len() >= 4 && places.len() % 2 == 0 => {
            let speed: f64 = speed.parse().ok()?;
            let numbers: Option<Vec<f64>> = places.iter().map(|w| w.parse().ok()).collect();
            let path = numbers?.chunks(2).map(|c| [c[0], c[1]]).collect();
            *follow() = Some(Follow {
                path,
                speed,
                last: None,
                pumps: 0,
                most_jolt: 0.0,
                most_jolt_at: [0.0; 2],
                most_squeeze: 0.0,
                off_pumps: 0,
                slowest: None,
                most_off_path: 0.0,
                reached_speed: false,
                done: false,
            });
            crate::drive::pilot::set_on(true);
            Some("ok".to_string())
        }
        _ => None,
    }
}

fn report(f: &Follow) -> String {
    format!(
        "pumps={} jolt={:.3} jolt_at={:.1},{:.1} squeeze={:.3} off={} slowest={:.1} off_path={:.2} done={}",
        f.pumps,
        f.most_jolt,
        f.most_jolt_at[0],
        f.most_jolt_at[1],
        f.most_squeeze,
        f.off_pumps,
        f.slowest.unwrap_or(-1.0),
        f.most_off_path,
        u32::from(f.done)
    )
}

/// The nearest place of the path to `p`: the segment and how far along the whole path.
fn nearest(path: &[[f64; 2]], p: [f64; 2]) -> (f64, f64) {
    let mut best = (f64::INFINITY, 0.0);
    let mut walked = 0.0;
    for w in path.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let t = if l > 0.0 {
            (((p[0] - w[0][0]) * d[0] + (p[1] - w[0][1]) * d[1]) / (l * l)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [w[0][0] + d[0] * t, w[0][1] + d[1] * t];
        let away = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        if away < best.0 {
            best = (away, walked + l * t);
        }
        walked += l;
    }
    best
}

/// The place `along` metres along the path (its last place past the end).
fn at_along(path: &[[f64; 2]], along: f64) -> [f64; 2] {
    let mut left = along;
    for w in path.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if left <= l && l > 0.0 {
            return [w[0][0] + d[0] * left / l, w[0][1] + d[1] * left / l];
        }
        left -= l;
    }
    path[path.len() - 1]
}

/// One pump of a drive along a path, with the driven car as it stands: the wheel and pedals set for
/// the next steps, and what the car felt kept.
pub fn pump(car: &Car, in_race: bool) {
    let mut guard = follow();
    let Some(f) = guard.as_mut() else { return };
    if !in_race || f.done {
        return;
    }
    let p = [
        f64::from(car.position.bits_at(0) as i32) / 65536.0,
        f64::from(car.position.bits_at(2) as i32) / 65536.0,
    ];
    let (off, along) = nearest(&f.path, p);
    let end = f.path[f.path.len() - 1];
    if ((p[0] - end[0]).powi(2) + (p[1] - end[1]).powi(2)).sqrt() < END_REACH {
        f.done = true;
        crate::drive::pilot::force_pedals(Some((0, PEDAL_FULL as u32)));
        crate::drive::pilot::force_steering(Some(0));
        return;
    }
    let target = at_along(&f.path, along + LOOK_AHEAD);
    let heading = f64::from(car.car_heading) / 4_294_967_296.0 * std::f64::consts::TAU;
    let (s, c) = rc2k_core::math::portable::sin_cos(heading);
    let to = [target[0] - p[0], target[1] - p[1]];
    let error = rc2k_core::math::portable::atan2(s * to[1] - c * to[0], s * to[0] + c * to[1]);
    // (The steering word is positive to the right, where the place steered for is at a negative
    // angle from the car's heading.)
    let steer = (-error * STEER_GAIN).clamp(-STEER_MOST, STEER_MOST);
    crate::drive::pilot::force_steering(Some(steer.round() as i32));
    let speed = f64::from(car.speed);
    let wanted = f.speed - speed;
    let (throttle, brake) = if wanted >= 0.0 {
        ((wanted * THROTTLE_GAIN).min(PEDAL_FULL), 0.0)
    } else {
        (0.0, (-wanted * THROTTLE_GAIN).min(PEDAL_FULL))
    };
    crate::drive::pilot::force_pedals(Some((throttle as u32, brake as u32)));
    let up = f64::from(car.velocity[1]);
    f.reached_speed |= speed >= f.speed * UP_TO_SPEED;
    // (What the car feels is kept once it is up to speed: not its landing where it was put.)
    if let (true, Some((before, squeeze))) = (f.reached_speed, f.last) {
        let jolt = (up - before).abs();
        if jolt > f.most_jolt {
            f.most_jolt = jolt;
            f.most_jolt_at = p;
        }
        for (now, was) in car.wheel_squeeze.iter().zip(squeeze) {
            f.most_squeeze = f.most_squeeze.max(f64::from((now - was).abs()));
        }
    }
    f.last = Some((up, car.wheel_squeeze));
    f.pumps += 1;
    if f.reached_speed {
        f.slowest = Some(f.slowest.map_or(speed, |s| s.min(speed)));
        f.most_off_path = f.most_off_path.max(off);
    }
    if f.reached_speed && (car.front_wheels_off || car.rear_wheels_off) {
        f.off_pumps += 1;
    }
}
