//! Synthetic streams: a car on a known path sends its state every 32 steps over a link with a
//! fixed delay and a jitter; a receiving car, run as the physics runs it (carried along the
//! velocity it was last given), is corrected by the old rule (a 32nd of the place error a step
//! for 32 steps, on the message as it came) and by `Track`. What is measured: how far the shown
//! car is from where the sender's car really is, and how fast the shown car's speed departs
//! from the real one's (a surge or a stall is a departure).

use super::*;
use crate::math::portable;

/// The path of the sender's car.
#[derive(Clone, Copy, Debug)]
enum Path {
    Straight,
    Bend,
    Crash,
    /// A bend one way then the other, as a chicane.
    Chicane,
}

/// The car's state at `t`: place (metres), velocity, spin, heading (radians about the vertical).
fn truth(path: Path, t: f64) -> (Vec3, Vec3, Vec3, f64) {
    match path {
        Path::Straight => ([0.0, 0.0, 40.0 * t], [0.0, 0.0, 40.0], [0.0; 3], 0.0),
        Path::Bend => {
            let (speed, w) = (30.0, 1.0);
            let phi = w * t;
            (
                [
                    speed / w * (1.0 - portable::cos(phi)),
                    0.0,
                    speed / w * portable::sin(phi),
                ],
                [speed * portable::sin(phi), 0.0, speed * portable::cos(phi)],
                [0.0, w, 0.0],
                phi,
            )
        }
        Path::Crash => {
            // 40 m/s to t = 3 s, then stopped within 0.3 s.
            let v = |t: f64| {
                if t < 3.0 {
                    40.0
                } else {
                    (40.0 * (1.0 - (t - 3.0) / 0.3)).max(0.0)
                }
            };
            let place = if t < 3.0 {
                40.0 * t
            } else {
                let s = (t - 3.0).min(0.3);
                120.0 + 40.0 * s - 40.0 * s * s / 0.6
            };
            ([0.0, 0.0, place], [0.0, 0.0, v(t)], [0.0; 3], 0.0)
        }
        Path::Chicane => {
            // The yaw rate swings with a period of 4 s: heading phi = (0.8 / w) (1 - cos(w t)).
            let (speed, w) = (30.0, std::f64::consts::TAU / 4.0);
            let phi = |t: f64| 0.8 / w * (1.0 - portable::cos(w * t));
            // The place by summing small steps: exact enough for a test.
            let mut place = [0.0f64; 3];
            let n = (t / 0.001) as usize;
            for i in 0..n {
                let p = phi(i as f64 * 0.001);
                place[0] += speed * portable::sin(p) * 0.001;
                place[2] += speed * portable::cos(p) * 0.001;
            }
            let p = phi(t);
            (
                place,
                [speed * portable::sin(p), 0.0, speed * portable::cos(p)],
                [0.0, 0.8 * portable::sin(w * t), 0.0],
                p,
            )
        }
    }
}

fn rows_of(phi: f64) -> [[f32; 3]; 3] {
    let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    id.map(|r| rotated(r, [0.0, phi, 0.0]).map(|v| v as f32))
}

fn units(m: Vec3) -> [i32; 3] {
    m.map(|v| (v * UNITS_A_METRE).round() as i32)
}

fn snapshot(path: Path, t: f64) -> Snapshot {
    let (p, v, s, phi) = truth(path, t);
    Snapshot {
        place: units(p),
        velocity: v.map(|x| x as f32),
        spin: s.map(|x| x as f32),
        rows: rows_of(phi),
    }
}

/// The link: a fixed delay, a jitter up to `jitter` (seconds, a repeatable noise), and stalls
/// (messages `stalled` apart are held `stall` seconds, those after them coming close behind).
#[derive(Clone, Copy)]
struct Link {
    base: f64,
    jitter: f64,
    stall: f64,
    every: usize,
}

/// What a run measured.
#[derive(Debug, Default, Clone, Copy)]
struct Result {
    /// The rms and the largest distance from the real car (m).
    rms: f64,
    worst: f64,
    /// The largest departure of the shown car's speed from the real one's (m/s).
    surge: f64,
    /// The steps whose departure is over 5 m/s.
    jerks: usize,
    /// The largest turn of the heading off (radians).
    heading: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    Old,
    New,
}

fn run(rule: Rule, path: Path, link: Link, seconds: f64) -> Result {
    // The arrivals: an ordered stream, nothing passes what was held back.
    let mut noise = 0x2545_F491_4F6C_DD1Du64;
    let mut random = || {
        noise ^= noise << 13;
        noise ^= noise >> 7;
        noise ^= noise << 17;
        (noise >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut arrivals: Vec<(f64, f64)> = Vec::new();
    let mut latest = 0.0f64;
    for k in 0..(seconds / MESSAGE_PERIOD) as usize + 2 {
        let sent = k as f64 * MESSAGE_PERIOD + 0.02;
        let mut arrive = sent + link.base + random() * link.jitter;
        if link.every > 0 && k % link.every == link.every - 1 {
            arrive += link.stall;
        }
        latest = latest.max(arrive);
        arrivals.push((sent, latest));
    }
    let (p0, v0, ..) = truth(path, 0.0);
    // The shown car's place in units (a whole number in the game, kept whole here as well when
    // handed to the track).
    let mut place: Vec3 = units(p0).map(f64::from);
    let mut rows = rows_of(0.0);
    let mut velocity = v0;
    let mut spin = [0.0f64; 3];
    let mut track = Track::new();
    let mut glide_left = 0u32;
    let mut glide_step = [0.0f64; 3];
    let mut next = 0;
    let mut out = Result::default();
    let (mut sum2, mut n) = (0.0, 0.0);
    let mut before = place;
    for i in 1..=(seconds / STEP) as usize {
        let t = i as f64 * STEP;
        while next < arrivals.len() && arrivals[next].1 <= t {
            let snap = snapshot(path, arrivals[next].0);
            match rule {
                Rule::Old => {
                    let err: Vec3 = std::array::from_fn(|k| f64::from(snap.place[k]) - place[k]);
                    if length(err) >= SNAP_FROM {
                        place = widen_i(snap.place);
                        glide_left = 0;
                    } else {
                        glide_step = scale(err, 1.0 / 32.0);
                        glide_left = 32;
                    }
                    rows = snap.rows;
                    velocity = widen(snap.velocity);
                }
                Rule::New => {
                    let shown = Shown {
                        place: place.map(|v| v.round() as i32),
                        rows,
                        steps: 5000,
                    };
                    let met = track.arrived(t, link.base, &snap, &shown);
                    if met.jump {
                        place = widen_i(met.place);
                    }
                    if met.snap_rows {
                        rows = met.rows;
                    }
                    velocity = widen(met.velocity);
                }
            }
            spin = widen(snap.spin);
            next += 1;
        }
        // The physics: carried along the velocity, which turns with the spin.
        place = add(place, scale(velocity, STEP * UNITS_A_METRE));
        velocity = rotated(velocity, scale(spin, STEP));
        let mut turn = scale(spin, STEP);
        match rule {
            Rule::Old => {
                if glide_left > 0 {
                    glide_left -= 1;
                    place = add(place, glide_step);
                }
            }
            Rule::New => {
                let c = track.step();
                place = add(place, widen_i(c.place));
                turn = add(turn, c.turn);
            }
        }
        rows = turned_rows(rows.map(widen), turn).map(|r| r.map(|v| v as f32));
        let (tp, tv, _, phi) = truth(path, t);
        let there: Vec3 = scale(tp, UNITS_A_METRE);
        let off = length(add(place, scale(there, -1.0))) / UNITS_A_METRE;
        // The shown car's speed against the real one's.
        let shown_speed = scale(
            add(place, scale(before, -1.0)),
            1.0 / (STEP * UNITS_A_METRE),
        );
        let departure = length(add(shown_speed, scale(tv, -1.0)));
        before = place;
        let heading =
            length(turn_between(rows.map(widen), rows_of(phi).map(widen)).unwrap_or([3.0; 3]));
        if t > 2.0 {
            sum2 += off * off;
            n += 1.0;
            out.worst = out.worst.max(off);
            out.surge = out.surge.max(departure);
            out.heading = out.heading.max(heading);
            if departure > 5.0 {
                out.jerks += 1;
            }
        }
    }
    out.rms = (sum2 / n).sqrt();
    out
}

fn widen_i(a: [i32; 3]) -> Vec3 {
    a.map(f64::from)
}

const STEADY: Link = Link {
    base: 0.065,
    jitter: 0.0,
    stall: 0.0,
    every: 0,
};
const JITTERY: Link = Link {
    base: 0.065,
    jitter: 0.06,
    stall: 0.0,
    every: 0,
};
const FRIEND: Link = Link {
    base: 0.065,
    jitter: 0.12,
    stall: 0.0,
    every: 0,
};
const SLOW: Link = Link {
    base: 0.18,
    jitter: 0.1,
    stall: 0.0,
    every: 0,
};
const LOSSY: Link = Link {
    base: 0.065,
    jitter: 0.04,
    stall: 0.5,
    every: 11,
};

fn both(path: Path, link: Link, name: &str) -> (Result, Result) {
    let old = run(Rule::Old, path, link, 20.0);
    let new = run(Rule::New, path, link, 20.0);
    println!(
        "{name:<22} {path:?}: rms {:.2} -> {:.2} m, worst {:.2} -> {:.2} m, surge {:.1} -> {:.1} m/s, jerks {} -> {}, heading {:.3} -> {:.3} rad",
        old.rms,
        new.rms,
        old.worst,
        new.worst,
        old.surge,
        new.surge,
        old.jerks,
        new.jerks,
        old.heading,
        new.heading
    );
    (old, new)
}

#[test]
fn the_old_rule_trails_by_the_delay_and_the_new_one_does_not() {
    for path in [Path::Straight, Path::Bend, Path::Chicane] {
        let (old, new) = both(path, STEADY, "steady 130 ms");
        assert!(new.rms < old.rms * 0.5, "{path:?} {old:?} {new:?}");
        assert!(new.rms < 0.35, "{path:?} {new:?}");
    }
}

#[test]
fn jitter_and_lag_surge_the_old_rule_less_so_the_new() {
    for (link, name) in [
        (JITTERY, "jitter 60 ms"),
        (FRIEND, "jitter 120 ms"),
        (SLOW, "360 ms round trip"),
        (LOSSY, "stalls of 500 ms"),
    ] {
        for path in [Path::Straight, Path::Bend, Path::Chicane] {
            let (old, new) = both(path, link, name);
            assert!(new.rms < old.rms, "{name} {path:?} {old:?} {new:?}");
            assert!(new.surge <= old.surge, "{name} {path:?} {old:?} {new:?}");
            assert!(
                new.jerks <= old.jerks + 2,
                "{name} {path:?} {old:?} {new:?}"
            );
        }
    }
}

#[test]
fn a_crash_stop_does_not_throw_the_car_far_past_its_stop() {
    for (link, name) in [
        (STEADY, "steady"),
        (FRIEND, "jitter 120 ms"),
        (LOSSY, "stalls"),
    ] {
        let (old, new) = both(Path::Crash, link, name);
        // A car carried forward on its last speed overshoots a stop it could not tell of yet, by
        // the age's worth of that speed at most, and the correction brings it back: a stop is the
        // one thing prediction does worse, and not by more than a few metres (stalls, whose age
        // is the guess of a quarter second, the most).
        assert!(new.worst < old.worst + 4.0, "{name} {old:?} {new:?}");
        assert!(new.rms < old.rms + 0.6, "{name} {old:?} {new:?}");
    }
}

#[test]
fn a_car_far_off_is_jumped_to_and_a_car_in_its_first_steps_never() {
    let mut track = Track::new();
    let at = [0, 0, 0];
    let rows = rows_of(0.0);
    let snap = Snapshot {
        place: [0, 0, (12.0 * UNITS_A_METRE) as i32],
        velocity: [0.0; 3],
        spin: [0.0; 3],
        rows,
    };
    let shown = Shown {
        place: at,
        rows,
        steps: 5000,
    };
    assert!(track.arrived(1.0, 0.0, &snap, &shown).jump);
    let early = Shown { steps: 10, ..shown };
    assert!(!track.arrived(1.32, 0.0, &snap, &early).jump);
    let near = Snapshot {
        place: [0, 0, (3.0 * UNITS_A_METRE) as i32],
        ..snap
    };
    assert!(!track.arrived(1.64, 0.0, &near, &shown).jump);
}

#[test]
fn the_correction_settles_on_the_error_without_overshoot_and_keeps_its_speed() {
    let mut track = Track::new();
    let rows = rows_of(0.0);
    let snap = Snapshot {
        place: [0, 0, (2.0 * UNITS_A_METRE) as i32],
        velocity: [0.0; 3],
        spin: [0.0; 3],
        rows,
    };
    let shown = Shown {
        place: [0, 0, 0],
        rows,
        steps: 5000,
    };
    track.arrived(1.0, 0.0, &snap, &shown);
    let (mut z, mut last) = (0i64, 0i64);
    let mut biggest_change = 0i64;
    for _ in 0..200 {
        let c = track.step();
        z += i64::from(c.place[2]);
        biggest_change = biggest_change.max((i64::from(c.place[2]) - last).abs());
        last = i64::from(c.place[2]);
        assert!(z <= (2.0 * UNITS_A_METRE) as i64 + 2, "overshoot");
    }
    assert!((z - (2.0 * UNITS_A_METRE) as i64).abs() < 100, "{z}");
    // A critically damped step: the first step's correction is small (it starts from rest).
    assert!(biggest_change < (0.05 * UNITS_A_METRE) as i64);
}

#[test]
fn the_delay_of_a_late_message_is_seen_and_a_steady_stream_has_none() {
    let mut d = Delay::new();
    let mut t = 10.0;
    for _ in 0..50 {
        assert!(d.arrived(t) < 0.005);
        t += MESSAGE_PERIOD;
    }
    // One 150 ms late.
    let late = d.arrived(t + 0.15);
    assert!((late - 0.15).abs() < 0.01, "{late}");
    // The next on time is 150 ms early against the one before: the queue is empty again.
    t += MESSAGE_PERIOD;
    assert!(d.arrived(t + 0.15 + 0.0) < late - 0.1 || d.arrived(t + 0.4) < 0.3);
}

#[test]
fn what_is_carried_forward_is_bounded() {
    let big = carried_place([0, 0, 0], [1.0e6, 0.0, 0.0], [0.0; 3], 100.0);
    assert!(f64::from(big[0]) <= MAX_LEAD * UNITS_A_METRE + 1.0);
    let max = carried_place([i32::MAX - 5, 0, 0], [60.0, 0.0, 0.0], [0.0; 3], 0.2);
    assert_eq!(max[0], i32::MAX);
    // A turn is carried as a bend: a car at 30 m/s turning 1 rad/s for 0.2 s ends 5.99 m on,
    // 0.3 m to the side.
    let bent = carried_place([0, 0, 0], [0.0, 0.0, 30.0], [0.0, 1.0, 0.0], 0.2);
    assert!(
        (f64::from(bent[2]) / UNITS_A_METRE - 5.97).abs() < 0.05,
        "{bent:?}"
    );
    assert!(
        (f64::from(bent[0]) / UNITS_A_METRE - 0.6).abs() < 0.1,
        "{bent:?}"
    );
}
