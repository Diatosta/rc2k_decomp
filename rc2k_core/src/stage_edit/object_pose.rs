//! An object's pose as its record holds it (the turn about the vertical, the lean about a level line
//! of some heading, the size) and the editor's changes of it: a tip about one of the course's level
//! axes (x or z), and a size.
//!
//! A record stands its model turned about the vertical first and then leant about one level line
//! (`objects::Stance::turn`). Any turn of the model can be written so (a turn about the vertical
//! followed by one tip about a level line), so a tip about x or z of an object that leans already
//! is made exactly: the new lean and its heading take the way the object's own up now points, and
//! the turn about the vertical takes the rest. Only the bytes round it (a 256th of a turn).
//!
//! A tip is set two ways. `tipped` adds a tip to the pose (the mouse and the wheel: so many degrees
//! more). `tipped_to` sets the tip about an axis to a number (a typed value): the *tip about an axis*
//! (`tip_of`) is the angle, in the plane of that axis and the vertical, at which the object's up
//! leans from the vertical. The tip about x is the angle of the up seen along x (positive: up
//! toward -z), about z the angle of the up seen along z (positive: up toward -x); an object tipped
//! about one axis only has that tip equal to its lean. Setting one keeps the other.

use super::image::FaceBytes;
use super::look::{OBJECT_LEAN, OBJECT_LEAN_HEADING, OBJECT_SIZE, OBJECT_YAW};
use crate::math::portable;
use std::f64::consts::{FRAC_PI_2, TAU};

/// A full turn in a record's angle bytes, and in degrees.
const RECORD_TURN: f64 = 256.0;
const FULL: f64 = 360.0;
/// The least size (sixteenths of the model as it is modelled): none would draw nothing.
pub const LEAST_SIZE: u8 = 1;
/// The most size the record's byte holds (almost 16 times the model).
pub const MOST_SIZE: u8 = 255;
/// The size byte of the model as large as it is modelled.
pub const NATURAL_SIZE: u8 = super::objects::NATURAL_SIZE;
/// How far from upright (the sine of the lean) the object's up must lean for the lean to have a
/// heading; nearer, it stands upright.
const UPRIGHT: f64 = 1e-9;

/// The pose an object's record gives its model: each angle a byte (a turn is 256), the size in
/// sixteenths of the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    pub yaw: u8,
    pub lean: u8,
    pub lean_heading: u8,
    pub size: u8,
}

impl Pose {
    /// The pose of an object's record.
    pub fn of(record: &FaceBytes) -> Self {
        Self {
            yaw: record[OBJECT_YAW],
            lean: record[OBJECT_LEAN],
            lean_heading: record[OBJECT_LEAN_HEADING],
            size: record[OBJECT_SIZE],
        }
    }

    /// The same pose with its lean at most half a turn: a lean past it is the lean the other way
    /// about the opposite heading (the line it leans about turned end for end).
    pub fn canonical(self) -> Self {
        const HALF: u8 = (RECORD_TURN / 2.0) as u8;
        if self.lean <= HALF {
            return self;
        }
        Self {
            lean: self.lean.wrapping_neg(),
            lean_heading: self.lean_heading.wrapping_add(HALF),
            ..self
        }
    }

    /// `record` standing in this pose (the rest of it as it is). A record of no lean keeps its
    /// heading 0, as the game's records do.
    pub fn put(&self, record: &FaceBytes) -> FaceBytes {
        let mut out = *record;
        out[OBJECT_YAW] = self.yaw;
        out[OBJECT_LEAN] = self.lean;
        out[OBJECT_LEAN_HEADING] = if self.lean == 0 { 0 } else { self.lean_heading };
        out[OBJECT_SIZE] = self.size;
        out
    }
}

/// The course's level axes an object can be tipped about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelAxis {
    X,
    Z,
}

impl LevelAxis {
    /// The heading (radians) of the record's lean line that is this axis: x is heading 0, z a
    /// quarter turn.
    fn heading(self) -> f64 {
        match self {
            LevelAxis::X => 0.0,
            LevelAxis::Z => FRAC_PI_2,
        }
    }
}

/// An angle byte (a turn is 256) of `degrees`, whatever the number of whole turns.
pub fn byte_of_degrees(degrees: f64) -> u8 {
    ((degrees / FULL * RECORD_TURN).round() as i64).rem_euclid(RECORD_TURN as i64) as u8
}

/// The degrees (0 up to 360) of an angle byte.
pub fn degrees_of_byte(byte: u8) -> f64 {
    f64::from(byte) / RECORD_TURN * FULL
}

/// The size byte of an object `times` as large as its model (rounded to a sixteenth, kept within
/// what the byte holds and above nothing).
pub fn size_of_times(times: f64) -> u8 {
    let sixteenths = (times * f64::from(NATURAL_SIZE)).round();
    if sixteenths.is_nan() {
        return NATURAL_SIZE;
    }
    sixteenths.clamp(f64::from(LEAST_SIZE), f64::from(MOST_SIZE)) as u8
}

/// How many times its model a size byte draws the object.
pub fn times_of_size(size: u8) -> f64 {
    f64::from(size) / f64::from(NATURAL_SIZE)
}

/// `pose` tipped `degrees` about the course's level `axis` (after its own turn and lean), as the
/// record's one turn, lean and heading. The size is kept.
pub fn tipped(pose: Pose, axis: LevelAxis, degrees: f64) -> Pose {
    let tip = lean_rows(degrees.to_radians(), axis.heading());
    from_rows(&then(&rows(pose), &tip), pose.size)
}

/// The tip of `pose` about the course's level `axis`, in degrees (-180 up to 180): the angle from
/// the vertical, in the plane of that axis and the vertical, of the object's up (see the module).
/// An up that lies level along the other axis has no tip about this one: 0.
pub fn tip_of(pose: Pose, axis: LevelAxis) -> f64 {
    let up = rows(pose)[1];
    let (side, _) = tip_components(axis);
    if (up[side] * up[side] + up[1] * up[1]).sqrt() < UPRIGHT {
        return 0.0;
    }
    portable::atan2(-up[side], up[1]).to_degrees()
}

/// The component of the up that `axis` tips it into, and the one of the other level axis.
fn tip_components(axis: LevelAxis) -> (usize, usize) {
    match axis {
        LevelAxis::X => (2, 0),
        LevelAxis::Z => (0, 2),
    }
}

/// `pose` with its tip about the course's level `axis` set to `degrees`, the tip about the other
/// level axis kept (as the tilt of the up seen along it, up to half a turn: an object set upside
/// down keeps the other tip's way, not its side). The object swings the shortest way, so its turn
/// about its own up is kept as far as the record allows. The size is kept. Near a quarter turn the
/// up is almost along the axis it is set into and the other tip is only as exact as the record's
/// bytes (a 256th of a turn) make it. Where the up lies
/// level along the other axis (that tip a quarter turn) the tip about `axis` cannot be told, and
/// the up stays level.
pub fn tipped_to(pose: Pose, axis: LevelAxis, degrees: f64) -> Pose {
    let m = rows(pose);
    let old = m[1];
    let (set, kept) = tip_components(axis);
    // The kept tip as a direction in the plane of the other axis and the vertical, with the
    // vertical's side up (a half turn of it is the same tilt).
    let (mut beside, mut high) = (old[kept], old[1]);
    if high < 0.0 || (high == 0.0 && beside < 0.0) {
        (beside, high) = (-beside, -high);
    }
    let along = (beside * beside + high * high).sqrt();
    let (beside, high) = if along < UPRIGHT {
        (0.0, 1.0)
    } else {
        (beside / along, high / along)
    };
    let (sin, cos) = portable::sin_cos(degrees.to_radians());
    let mut up = [0.0; 3];
    up[kept] = cos * beside;
    up[1] = cos * high;
    up[set] = -sin * high;
    let length = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
    if length < UPRIGHT {
        // A quarter turn about both: the up lies along the axis it is tipped into.
        up = [0.0; 3];
        up[set] = -sin;
    } else {
        up = up.map(|c| c / length);
    }
    from_rows(&then(&m, &swing(old, up)), pose.size)
}

/// The turn (rows) about the world that takes the unit vector `from` the shortest way to the unit
/// vector `to`.
fn swing(from: [f64; 3], to: [f64; 3]) -> Rows {
    let cross = [
        from[1] * to[2] - from[2] * to[1],
        from[2] * to[0] - from[0] * to[2],
        from[0] * to[1] - from[1] * to[0],
    ];
    let dot: f64 = (0..3).map(|k| from[k] * to[k]).sum();
    let sine = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    let axis = if sine < UPRIGHT {
        if dot > 0.0 {
            return IDENTITY;
        }
        // Turned end for end: any line across `from`; the world axis it is least along.
        let least = (0..3)
            .min_by(|&a, &b| from[a].abs().total_cmp(&from[b].abs()))
            .unwrap_or(0);
        let mut other = [0.0; 3];
        other[least] = 1.0;
        let across = [
            from[1] * other[2] - from[2] * other[1],
            from[2] * other[0] - from[0] * other[2],
            from[0] * other[1] - from[1] * other[0],
        ];
        let long = (across[0] * across[0] + across[1] * across[1] + across[2] * across[2]).sqrt();
        across.map(|c| c / long)
    } else {
        cross.map(|c| c / sine)
    };
    let (s, c) = (sine, dot);
    let t = 1.0 - c;
    let [x, y, z] = axis;
    // The usual axis-and-angle matrix for a column; transposed, it turns rows.
    let columns = [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
    ];
    transposed(&columns)
}

const IDENTITY: Rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Three rows of a turn: a point (a row) times it, as `objects::Turn` and the game turn.
type Rows = [[f64; 3]; 3];

fn about_y(radians: f64) -> Rows {
    let (s, c) = portable::sin_cos(radians);
    [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]]
}

fn about_x(radians: f64) -> Rows {
    let (s, c) = portable::sin_cos(radians);
    [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
}

/// `first`, then `next`.
fn then(first: &Rows, next: &Rows) -> Rows {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| first[r][k] * next[k][c]).sum()))
}

fn transposed(m: &Rows) -> Rows {
    std::array::from_fn(|r| std::array::from_fn(|c| m[c][r]))
}

/// The lean of `lean` radians about the level line of heading `heading`, as the game makes it.
fn lean_rows(lean: f64, heading: f64) -> Rows {
    then(
        &then(&about_y(-heading), &about_x(-lean)),
        &about_y(heading),
    )
}

fn radians(byte: u8) -> f64 {
    f64::from(byte) / RECORD_TURN * TAU
}

fn byte_of_radians(radians: f64) -> u8 {
    byte_of_degrees(radians.to_degrees())
}

/// The turn `pose` gives its model, without its size: about the vertical, then the lean.
fn rows(pose: Pose) -> Rows {
    let turn = about_y(-radians(pose.yaw));
    if pose.lean == 0 {
        return turn;
    }
    then(
        &turn,
        &lean_rows(radians(pose.lean), radians(pose.lean_heading)),
    )
}

/// The pose (of size `size`) whose turn is `m`: the lean and its heading from where the model's up
/// points, the turn about the vertical from what is left.
fn from_rows(m: &Rows, size: u8) -> Pose {
    // The model's up (0, 1, 0) turned is m's second row: (-sin l sin h, cos l, -sin l cos h).
    let up = m[1];
    let level = (up[0] * up[0] + up[2] * up[2]).sqrt();
    let (lean, heading) = if level < UPRIGHT {
        (portable::atan2(0.0, up[1]), 0.0)
    } else {
        (
            portable::atan2(level, up[1]),
            portable::atan2(-up[0], -up[2]),
        )
    };
    // m = (turn about the vertical) then (lean): the turn is m times the lean undone, whose first
    // row is (cos yaw, 0, sin yaw).
    let turn = then(m, &transposed(&lean_rows(lean, heading)));
    let yaw = portable::atan2(turn[0][2], turn[0][0]);
    let lean = byte_of_radians(lean);
    Pose {
        yaw: byte_of_radians(yaw),
        lean,
        lean_heading: if lean == 0 {
            0
        } else {
            byte_of_radians(heading)
        },
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::objects::Stance;

    fn pose(yaw: u8, lean: u8, lean_heading: u8) -> Pose {
        Pose {
            yaw,
            lean,
            lean_heading,
            size: NATURAL_SIZE,
        }
    }

    fn apply(m: &Rows, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|c| (0..3).map(|k| p[k] * m[k][c]).sum())
    }

    /// The largest distance between where two turns put the corners of a unit cube.
    fn apart(a: &Rows, b: &Rows) -> f64 {
        let mut most: f64 = 0.0;
        for p in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        ] {
            let (x, y) = (apply(a, p), apply(b, p));
            most = most.max((0..3).map(|k| (x[k] - y[k]).powi(2)).sum::<f64>().sqrt());
        }
        most
    }

    /// How far a byte's rounding can move a unit point, three angles over.
    const BYTES_ROUND: f64 = 3.0 * TAU / RECORD_TURN;

    #[test]
    fn the_pose_turns_as_the_race_draws_the_object() {
        for p in [
            pose(0, 0, 0),
            pose(37, 0, 0),
            pose(200, 20, 90),
            pose(9, 100, 250),
        ] {
            let record = p.put(&[0u8; super::super::image::FACE]);
            let stance = Stance::of(&record).turn();
            for q in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.3, -0.2, 0.9]] {
                let drawn = stance.apply(q.map(|v: f64| v as f32));
                let ours = apply(&rows(p), q);
                for k in 0..3 {
                    assert!((f64::from(drawn[k]) - ours[k]).abs() < 1e-5, "{p:?}");
                }
            }
        }
    }

    #[test]
    fn a_pose_read_back_from_its_turn_is_the_same() {
        for yaw in (0..=255u8).step_by(17) {
            for lean in (1..128u8).step_by(13) {
                for heading in (0..=255u8).step_by(29) {
                    let p = pose(yaw, lean, heading);
                    assert_eq!(from_rows(&rows(p), p.size), p);
                }
            }
            let upright = pose(yaw, 0, 0);
            assert_eq!(from_rows(&rows(upright), upright.size), upright);
        }
    }

    #[test]
    fn one_tip_of_an_upright_object_is_its_lean_about_that_axis() {
        let x = tipped(pose(40, 0, 0), LevelAxis::X, 45.0);
        assert_eq!(x, pose(40, 32, 0));
        let z = tipped(pose(40, 0, 0), LevelAxis::Z, 45.0);
        assert_eq!(z, pose(40, 32, 64));
        // The other way leans the same about the opposite heading.
        assert_eq!(
            tipped(pose(40, 0, 0), LevelAxis::X, -45.0),
            pose(40, 32, 128)
        );
        // No tip changes nothing; the size stays.
        let big = Pose {
            size: 40,
            ..pose(7, 20, 30)
        };
        assert_eq!(tipped(big, LevelAxis::Z, 0.0), big);
    }

    #[test]
    fn two_tips_are_one_lean_and_a_turn_that_stand_the_model_as_both() {
        let start = pose(10, 0, 0);
        let once = tipped(start, LevelAxis::X, 30.0);
        let twice = tipped(once, LevelAxis::Z, 25.0);
        let both = then(
            &then(&rows(start), &lean_rows(30f64.to_radians(), 0.0)),
            &lean_rows(25f64.to_radians(), FRAC_PI_2),
        );
        assert!(apart(&rows(twice), &both) < 2.0 * BYTES_ROUND, "{twice:?}");
        // The lean is not one of the two alone, and the turn took part of it.
        assert!(twice.lean > 21 && twice.lean < 32, "{twice:?}");
        assert_ne!(twice.yaw, start.yaw);
    }

    #[test]
    fn sizes_are_sixteenths_kept_within_the_byte() {
        assert_eq!(size_of_times(1.0), NATURAL_SIZE);
        assert_eq!(size_of_times(1.5), 24);
        assert_eq!(size_of_times(0.0), LEAST_SIZE);
        assert_eq!(size_of_times(-3.0), LEAST_SIZE);
        assert_eq!(size_of_times(100.0), MOST_SIZE);
        assert_eq!(size_of_times(f64::NAN), NATURAL_SIZE);
        assert!((times_of_size(24) - 1.5).abs() < 1e-12);
    }

    #[test]
    fn a_record_of_no_lean_keeps_its_heading_0() {
        let record = [7u8; super::super::image::FACE];
        let put = pose(1, 0, 99).put(&record);
        assert_eq!(Pose::of(&put), pose(1, 0, 0));
        assert_eq!(put[0], 7);
        assert_eq!(degrees_of_byte(byte_of_degrees(-90.0)), 270.0);
    }

    #[test]
    fn a_lean_past_half_a_turn_is_the_lean_the_other_way() {
        let past = pose(9, 250, 10);
        let canonical = past.canonical();
        assert_eq!(canonical, pose(9, 6, 138));
        assert!(apart(&rows(past), &rows(canonical)) < 1e-9);
        assert_eq!(pose(9, 128, 10).canonical(), pose(9, 128, 10));
    }

    /// How far a tip read back can be from the one set: the lean and its heading are bytes.
    const TIP_ROUND: f64 = 2.5;

    /// The angle between two tips (degrees), whole turns left out.
    fn tips_apart(a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    }

    #[test]
    fn the_tip_of_a_tipped_object_is_the_tip_made() {
        for degrees in [
            -170.0, -90.0, -45.0, -10.0, 0.0, 20.0, 60.0, 90.0, 135.0, 180.0,
        ] {
            for axis in [LevelAxis::X, LevelAxis::Z] {
                let p = tipped(pose(33, 0, 0), axis, degrees);
                assert!(
                    tips_apart(tip_of(p, axis), degrees) < TIP_ROUND,
                    "{axis:?} {degrees}: {p:?} {}",
                    tip_of(p, axis)
                );
            }
        }
        assert_eq!(tip_of(pose(5, 0, 0), LevelAxis::X), 0.0);
        // Seen along an axis the tip about the other is nothing: an object tipped about z only.
        let about_z = tipped(pose(0, 0, 0), LevelAxis::Z, 40.0);
        assert!(tip_of(about_z, LevelAxis::X).abs() < TIP_ROUND);
    }

    #[test]
    fn a_typed_tip_sets_the_tip_and_does_not_add_to_it() {
        let once = tipped(pose(0, 0, 0), LevelAxis::X, 30.0);
        // The mouse's tip adds; the typed one sets.
        let more = tipped(once, LevelAxis::X, 30.0);
        let set = tipped_to(once, LevelAxis::X, 30.0);
        assert!(tips_apart(tip_of(more, LevelAxis::X), 60.0) < TIP_ROUND);
        assert!(tips_apart(tip_of(set, LevelAxis::X), 30.0) < TIP_ROUND);
        assert_eq!(set, once);
        // The same as one tip of an upright object where only one axis is tipped.
        let from_upright = tipped_to(pose(40, 0, 0), LevelAxis::Z, -45.0);
        assert_eq!(from_upright, tipped(pose(40, 0, 0), LevelAxis::Z, -45.0));
        // A tip of none stands it up again, the turn kept.
        assert_eq!(tipped_to(once, LevelAxis::X, 0.0).lean, 0);
        assert_eq!(tipped_to(pose(77, 0, 0), LevelAxis::X, 0.0), pose(77, 0, 0));
    }

    #[test]
    fn a_typed_tip_keeps_the_tip_about_the_other_axis() {
        for kept in [-70.0, -30.0, 0.0, 15.0, 55.0, 80.0] {
            for set in [-170.0, -100.0, -45.0, 0.0, 10.0, 60.0, 89.0, 120.0, 180.0] {
                for (first, second) in [(LevelAxis::Z, LevelAxis::X), (LevelAxis::X, LevelAxis::Z)]
                {
                    let start = tipped_to(pose(90, 0, 0), first, kept);
                    let end = tipped_to(start, second, set);
                    assert!(
                        tips_apart(tip_of(end, second), set) < TIP_ROUND,
                        "{second:?} {set} after {first:?} {kept}: {end:?} reads {}",
                        tip_of(end, second)
                    );
                    // The kept tip is kept up to half a turn (an object set upside down); near a
                    // quarter turn of the set tip the up is almost along that axis and the other
                    // tip is only as exact as the record's bytes make it, so it is not asked.
                    if portable::sin_cos(set.to_radians()).1.abs() < 0.3 {
                        continue;
                    }
                    let after = tip_of(end, first);
                    assert!(
                        tips_apart(after, kept) < TIP_ROUND
                            || tips_apart(after, kept + 180.0) < TIP_ROUND,
                        "{first:?} {kept} then {second:?} {set}: {end:?} reads {after}"
                    );
                }
            }
        }
    }

    #[test]
    fn setting_a_tip_swings_the_object_the_short_way() {
        // The up of the result is where the set tips put it, and the size is kept.
        let big = Pose {
            size: 40,
            ..pose(200, 30, 100)
        };
        let end = tipped_to(big, LevelAxis::X, 25.0);
        assert_eq!(end.size, 40);
        assert!(tips_apart(tip_of(end, LevelAxis::X), 25.0) < TIP_ROUND);
        // A tip typed again, whatever the pose in between, gives the same pose.
        let again = tipped_to(tipped_to(big, LevelAxis::X, -50.0), LevelAxis::X, 25.0);
        assert!(apart(&rows(end), &rows(again)) < 2.0 * BYTES_ROUND);
        // Upside down to upright: the up turned end for end is still a turn.
        let flipped = tipped_to(pose(0, 128, 0), LevelAxis::X, 0.0);
        assert_eq!(flipped.lean, 0);
        // A quarter turn about both: the object lies along the axis it is set into.
        let flat = tipped_to(
            tipped(pose(0, 0, 0), LevelAxis::Z, 90.0),
            LevelAxis::X,
            90.0,
        );
        assert!(rows(flat)[1][2].abs() > 0.99, "{flat:?}");
    }

    #[test]
    fn the_swing_takes_the_up_to_its_place() {
        for from in [[0.0, 1.0, 0.0], [0.6, 0.0, 0.8], [0.0, -1.0, 0.0]] {
            for to in [
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, -1.0],
                [0.0, -1.0, 0.0],
            ] {
                let got = apply(&swing(from, to), from);
                for k in 0..3 {
                    assert!((got[k] - to[k]).abs() < 1e-9, "{from:?} {to:?} {got:?}");
                }
            }
        }
    }
}
