//! How a remote car in a network race is kept smooth: dead reckoning with the message's age, and
//! critically damped error correction.
//!
//! A car's place and motion arrive about three times a second, late by the way's delay and its
//! jitter. Taken as they came, each one is where the car was a moment ago: the shown car trails
//! by the delay and, when a message is late, surges after it. Here a message's age is
//! worked out (the way's fixed delay from the round trip, the rest from how far its arrival ran
//! behind the steady rhythm the messages are sent in), the place and the heading are carried
//! forward by that age on the car's velocity and spin, and what is left between that and the
//! shown car is taken out by a spring that keeps the correction's own speed from step to step (no
//! jerk where one message gives way to the next). Far off, the car is put there at once.
//!
//! Units: places are whole numbers of 1/65536 metre, velocities metres a second, spins radians a
//! second, times seconds. Floats are `f64`: the machines' remote cars are not run in step, so
//! nothing here has to agree to the bit with another machine.

use crate::math::portable;

/// A place's units in a metre.
pub const UNITS_A_METRE: f64 = 65536.0;

/// The seconds of a physics step.
pub const STEP: f64 = 0.01;

/// The steps between two position messages of a car.
pub const MESSAGE_STEPS: f64 = 32.0;

/// The seconds between two position messages when the sender runs in time.
pub const MESSAGE_PERIOD: f64 = MESSAGE_STEPS * STEP;

/// The most a message is taken to be late (s): a car is not carried forward further than this,
/// whatever the clock says (a stalled link's catch-up is not a reason to guess a second ahead).
pub const MAX_AGE: f64 = 0.4;

/// The most a car is carried forward in a place (metres): a car's top speed times `MAX_AGE`
/// with room to spare; what a lying sender could make of it is bounded here.
pub const MAX_LEAD: f64 = 40.0;

/// The most a heading is carried round (radians).
pub const MAX_TURN: f64 = std::f64::consts::FRAC_PI_2;

/// A place this far off (units) is not corrected but jumped to: ten metres.
pub const SNAP_FROM: f64 = 10.0 * UNITS_A_METRE;

/// Before this many steps of its own a car is only ever corrected (the cars are on the grid).
pub const SNAP_AFTER_STEPS: u32 = 1000;

/// The spring's rate (a second): its correction takes the share of a place error `1 - e^-rate t`
/// of the way in `t`, settling in about 0.4 s, as the old fixed glide took 0.32 s.
pub const SPRING_RATE: f64 = 11.0;

/// How fast the estimate of the excess delay forgets (a share a message): a sender whose steps
/// run a little faster or slower than ours would otherwise walk it off for ever.
const EXCESS_LEAK: f64 = 1.0 / 32.0;

/// The share by which the estimated period follows a gap between messages.
const PERIOD_FOLLOW: f64 = 1.0 / 16.0;

/// A vector.
pub type Vec3 = [f64; 3];

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: Vec3, k: f64) -> Vec3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

fn widen(a: [f32; 3]) -> Vec3 {
    a.map(f64::from)
}

/// `v` turned about the axis of `turn` (its direction) by its length (radians), right-handed.
pub fn rotated(v: Vec3, turn: Vec3) -> Vec3 {
    let angle = length(turn);
    if angle < 1e-12 {
        return v;
    }
    let axis = scale(turn, 1.0 / angle);
    let (s, c) = portable::sin_cos(angle);
    // Rodrigues' formula.
    add(
        add(scale(v, c), scale(cross(axis, v), s)),
        scale(axis, dot(axis, v) * (1.0 - c)),
    )
}

/// `turn` kept to at most `most` radians long.
fn capped_turn(turn: Vec3, most: f64) -> Vec3 {
    let angle = length(turn);
    if angle > most {
        scale(turn, most / angle)
    } else {
        turn
    }
}

/// The rotation (axis times angle) that takes the orientation `from` to `to`: the rows of both
/// are the car's axes in the world. `None` when they differ by half a turn or more (no axis to
/// speak of: the caller takes `to` outright).
pub fn turn_between(from: [Vec3; 3], to: [Vec3; 3]) -> Option<Vec3> {
    // The rotation that carries each row of `from` onto the row of `to`: R with R from_i = to_i,
    // R = sum to_i from_i^T (the rows being orthonormal).
    let mut r = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for (a, row) in r.iter_mut().enumerate() {
            for (b, cell) in row.iter_mut().enumerate() {
                *cell += to[i][a] * from[i][b];
            }
        }
    }
    let trace = r[0][0] + r[1][1] + r[2][2];
    let w = [
        (r[2][1] - r[1][2]) * 0.5,
        (r[0][2] - r[2][0]) * 0.5,
        (r[1][0] - r[0][1]) * 0.5,
    ];
    let sine = length(w);
    let cosine = (trace - 1.0) * 0.5;
    let angle = portable::atan2(sine, cosine);
    if angle < 1e-12 {
        return Some([0.0; 3]);
    }
    if sine < 1e-6 || angle > 3.0 {
        return None;
    }
    Some(scale(w, angle / sine))
}

/// Where a car is carried to over `age` seconds: its `place` moved along its `velocity`, the
/// velocity itself turning with the `spin` (the mid-way heading carries it, so a car in a bend
/// does not run out of it). The move is no longer than `MAX_LEAD`.
pub fn carried_place(place: [i32; 3], velocity: [f32; 3], spin: [f32; 3], age: f64) -> [i32; 3] {
    let age = age.clamp(0.0, MAX_AGE);
    let mid = rotated(
        widen(velocity),
        capped_turn(scale(widen(spin), age * 0.5), MAX_TURN),
    );
    let mut move_m = scale(mid, age);
    let long = length(move_m);
    if long > MAX_LEAD {
        move_m = scale(move_m, MAX_LEAD / long);
    }
    std::array::from_fn(|k| place[k].saturating_add((move_m[k] * UNITS_A_METRE).round() as i32))
}

/// The velocity a car has after `age` seconds of its spin.
pub fn carried_velocity(velocity: [f32; 3], spin: [f32; 3], age: f64) -> Vec3 {
    let age = age.clamp(0.0, MAX_AGE);
    rotated(
        widen(velocity),
        capped_turn(scale(widen(spin), age), MAX_TURN),
    )
}

/// The rows of an orientation turned by `turn` (each row about its axis; the car's axes in
/// the world turn with the car).
pub fn turned_rows(rows: [Vec3; 3], turn: Vec3) -> [Vec3; 3] {
    rows.map(|row| rotated(row, turn))
}

/// How late the messages of one player's stream are beyond the quickest they have been: a queue
/// that fills when a message comes late and empties as the ones behind it come close on its
/// heels (the stream is ordered and arrives whole, so a late message holds the rest back).
#[derive(Clone, Debug)]
pub struct Delay {
    period: f64,
    last: Option<f64>,
    excess: f64,
}

impl Default for Delay {
    fn default() -> Self {
        Self::new()
    }
}

impl Delay {
    pub fn new() -> Self {
        Delay {
            period: MESSAGE_PERIOD,
            last: None,
            excess: 0.0,
        }
    }

    /// A message arrived at `now`: how late it is beyond the quickest way (s).
    pub fn arrived(&mut self, now: f64) -> f64 {
        if let Some(last) = self.last {
            let gap = now - last;
            // The rhythm is followed only while it is the rhythm: not a stall's long wait, nor
            // the short gaps of a burst after it.
            if (0.5 * self.period..1.5 * self.period).contains(&gap) {
                self.period += (gap - self.period) * PERIOD_FOLLOW;
            }
            self.excess = (self.excess * (1.0 - EXCESS_LEAK) + gap - self.period).max(0.0);
        }
        self.last = Some(now);
        self.excess
    }
}

/// A place and motion a message gave: the player's car as it was when it sent it.
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub place: [i32; 3],
    pub velocity: [f32; 3],
    pub spin: [f32; 3],
    /// The car's axes in the world.
    pub rows: [[f32; 3]; 3],
}

/// The car as it is shown, and its step count.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub place: [i32; 3],
    pub rows: [[f32; 3]; 3],
    pub steps: u32,
}

/// What a message came to.
#[derive(Clone, Copy, Debug)]
pub struct Met {
    /// How old the message was taken to be (s).
    pub age: f64,
    /// How far the shown car was from the place the message gave, carried forward (units).
    pub off: f64,
    /// The car is to be put at `place` (and `rows`) at once.
    pub jump: bool,
    /// The car's orientation is to be put at `rows` at once (a jump, or a heading with no way
    /// round to blend).
    pub snap_rows: bool,
    /// The place carried forward.
    pub place: [i32; 3],
    /// The orientation carried forward.
    pub rows: [[f32; 3]; 3],
    /// The velocity carried forward: what the car is given.
    pub velocity: [f32; 3],
}

/// What a step moves the shown car by.
#[derive(Clone, Copy, Debug, Default)]
pub struct Correction {
    pub place: [i32; 3],
    /// The turn (axis times radians) to give the rows.
    pub turn: [f64; 3],
}

/// One remote player's smoothing.
#[derive(Clone, Debug, Default)]
pub struct Track {
    delay: Delay,
    /// The place still to be corrected (target less shown), the correction's own velocity (units
    /// a second) and the fraction of a unit the whole units applied so far left over.
    error: Vec3,
    speed: Vec3,
    carry: Vec3,
    /// The orientation still to be corrected, as a turn.
    turn: Vec3,
}

impl Track {
    pub fn new() -> Self {
        Self::default()
    }

    /// A position message `snapshot` arrived at `now` (s), the way's fixed delay being `base`
    /// (half the round trip; 0 when unknown), the car shown as `shown`.
    pub fn arrived(&mut self, now: f64, base: f64, snapshot: &Snapshot, shown: &Shown) -> Met {
        let age = (base.max(0.0) + self.delay.arrived(now)).min(MAX_AGE);
        let place = carried_place(snapshot.place, snapshot.velocity, snapshot.spin, age);
        let velocity = carried_velocity(snapshot.velocity, snapshot.spin, age).map(|v| v as f32);
        let spin = capped_turn(scale(widen(snapshot.spin), age), MAX_TURN);
        let rows = snapshot.rows.map(widen);
        let rows = turned_rows(rows, spin);
        let error: Vec3 = std::array::from_fn(|k| f64::from(place[k]) - f64::from(shown.place[k]));
        let off = length(error);
        let early = shown.steps < SNAP_AFTER_STEPS;
        let jump = !early && off >= SNAP_FROM;
        let rows32 = rows.map(|r| r.map(|v| v as f32));
        let turn = turn_between(shown.rows.map(widen), rows);
        // Half a turn off, there is no way round to blend: the heading is taken outright.
        let snap_rows = jump || turn.is_none();
        self.speed = if jump { [0.0; 3] } else { self.speed };
        self.carry = if jump { [0.0; 3] } else { self.carry };
        self.error = if jump { [0.0; 3] } else { error };
        self.turn = if snap_rows {
            [0.0; 3]
        } else {
            turn.unwrap_or([0.0; 3])
        };
        Met {
            age,
            off,
            jump,
            snap_rows,
            place,
            rows: rows32,
            velocity,
        }
    }

    /// One step: the correction to move the shown car by.
    pub fn step(&mut self) -> Correction {
        // The spring: the error decays as (e + (v + w e) t) e^-wt, its speed with it; the
        // speed is kept from message to message.
        let w = SPRING_RATE;
        let decay = portable::exp2(-w * STEP * std::f64::consts::LOG2_E);
        let mut moved = [0.0; 3];
        for (k, m) in moved.iter_mut().enumerate() {
            // `offset` is shown less target: the error with its sign turned.
            let o0 = -self.error[k];
            let v0 = -self.speed[k];
            let mix = v0 + w * o0;
            let o1 = (o0 + mix * STEP) * decay;
            let v1 = (v0 - w * mix * STEP) * decay;
            self.error[k] = -o1;
            self.speed[k] = -v1;
            *m = o1 - o0;
        }
        // Whole units go to the place; the rest waits for the next step.
        let mut place = [0i32; 3];
        for k in 0..3 {
            let total = self.carry[k] + moved[k];
            let whole = total.round();
            place[k] = whole as i32;
            self.carry[k] = total - whole;
        }
        let share = 1.0 - decay;
        let turn = scale(self.turn, share);
        self.turn = scale(self.turn, 1.0 - share);
        Correction { place, turn }
    }
}

#[cfg(test)]
mod tests;
