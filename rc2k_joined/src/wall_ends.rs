//! Walls that meet at their ends. A stage's wall of trees ends where the road's begins, and the
//! road's wall stands on the line the stage's measured at the route's end, not where the stage's
//! last face really stands: the two ends lie a metre or three apart (the stage's often turned in
//! as an end piece) and the sky shows through the gap between them. The road's wall's end is
//! moved onto the end of the stage's wall it continues; the stage's wall never moves.

use super::course::{CourseImage, UNIT, dword, is_geometry};
use super::inspect::{self, Metres, UPRIGHT_BELOW};
use super::maths;
use std::collections::{HashMap, HashSet};

/// The least height, in metres, of an upright face of a wall of trees: hedges and fences end where
/// they end.
const LEAST_HEIGHT: f64 = 4.0;
/// How far apart, on the plan, the two ends of a wall may lie to be taken as the ends of one wall,
/// in metres.
pub const REACH: f64 = 4.5;
/// The most the two ends' feet may differ in height, in metres.
pub const MOST_STEP: f64 = 3.0;
/// The least the cosine of the angle must be between the road's wall's way on and the way back
/// along the stage's, for the two to be one wall: a wall that turns far off the line is no
/// continuation.
const CONTINUES: f64 = 0.5;
/// How close, on the plan, two ends are to be the same end, in metres.
const SAME_END: f64 = 0.1;
/// The shortest foot a wall's face has on the plan, in metres: the faces with less are slivers.
const SHORTEST_FOOT: f64 = 0.5;
/// How far, in metres, a point lies from the foot's height to be a point of the foot.
const AT_FOOT: f64 = 0.5;

/// What closing the walls' ends did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Closed {
    /// The ends of the road's walls that were moved onto a stage's.
    pub ends: usize,
    /// The points moved.
    pub points: usize,
}

/// The foot of a tall upright face: its two lowest corners, from the end and to it.
#[derive(Clone, Copy)]
struct Foot {
    ends: [Metres; 2],
    mine: bool,
}

fn plan_key(p: Metres) -> [i64; 2] {
    [
        (p[0] / SAME_END).round() as i64,
        (p[2] / SAME_END).round() as i64,
    ]
}

fn plan_distance(a: Metres, b: Metres) -> f64 {
    maths::hypot(a[0] - b[0], a[2] - b[2])
}

fn metres(p: [i32; 3]) -> Metres {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

/// The unit direction on the plan from `from` to `to`.
fn way(from: Metres, to: Metres) -> (f64, f64) {
    let long = plan_distance(from, to).max(1e-9);
    ((to[0] - from[0]) / long, (to[2] - from[2]) / long)
}

/// The feet of the tall upright faces of the image, one for each place on the plan (a stack's rows
/// have the one foot).
fn feet(image: &CourseImage, mine: &impl Fn(usize) -> bool) -> Vec<Foot> {
    let mut seen: HashSet<([i64; 2], [i64; 2])> = HashSet::new();
    let mut feet = Vec::new();
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let Some(info) = inspect::describe(image, &[], n) else {
            continue;
        };
        if info.corners.len() != 4 || info.flatness.is_none_or(|f| f >= UPRIGHT_BELOW) {
            continue;
        }
        let (low, high) = info
            .corners
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), c| {
                (lo.min(c[1]), hi.max(c[1]))
            });
        if high - low < LEAST_HEIGHT {
            continue;
        }
        let mut order = [0usize, 1, 2, 3];
        order.sort_by(|&a, &b| info.corners[a][1].total_cmp(&info.corners[b][1]));
        let [p, q] = [info.corners[order[0]], info.corners[order[1]]];
        if plan_distance(p, q) < SHORTEST_FOOT {
            continue;
        }
        let (a, b) = (plan_key(p), plan_key(q));
        if seen.insert((a.min(b), a.max(b))) {
            feet.push(Foot {
                ends: [p, q],
                mine: mine(n),
            });
        }
    }
    feet
}

/// Moves the ends of the builder's walls that stand free (no other wall ends there) onto the end
/// of the stage's wall they continue, when it lies within `REACH` metres on the plan and
/// `MOST_STEP` in height: the points of the builder's faces at the end (the wall's foot and
/// top, the land corner at its foot) go to the stage's end, at its height at the foot. `mine`
/// says which faces are the builder's; no point a stage's face uses moves.
pub fn close_wall_ends(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> Closed {
    let feet = feet(image, &mine);
    // How many walls end at each place.
    let mut count: HashMap<[i64; 2], usize> = HashMap::new();
    for foot in &feet {
        for end in foot.ends {
            *count.entry(plan_key(end)).or_default() += 1;
        }
    }
    // The ends of the builder's walls that stand free, with the way the wall goes on from them.
    let mut free: Vec<(Metres, (f64, f64))> = Vec::new();
    for foot in feet.iter().filter(|f| f.mine) {
        for k in 0..2 {
            let (end, other) = (foot.ends[k], foot.ends[1 - k]);
            if count.get(&plan_key(end)) == Some(&1) {
                free.push((end, way(end, other)));
            }
        }
    }
    // Each free end's nearest stage's end, taken nearest pair first and each stage's end once.
    let mut pairs: Vec<(f64, Metres, Metres)> = Vec::new();
    for &(end, on) in &free {
        let mut best: Option<(f64, Metres)> = None;
        for foot in feet.iter().filter(|f| !f.mine) {
            for k in 0..2 {
                let (stage, other) = (foot.ends[k], foot.ends[1 - k]);
                let d = plan_distance(end, stage);
                if d <= 1e-3 || d > REACH || (end[1] - stage[1]).abs() > MOST_STEP {
                    continue;
                }
                // The stage's wall goes on from its end the way back along the builder's.
                let back = way(stage, other);
                if back.0 * -on.0 + back.1 * -on.1 < CONTINUES {
                    continue;
                }
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, stage));
                }
            }
        }
        if let Some((d, stage)) = best {
            pairs.push((d, end, stage));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut taken: HashSet<[i64; 2]> = HashSet::new();
    let mut stage_points = vec![false; image.points.len()];
    for (n, face) in image.faces.iter().enumerate() {
        if !mine(n) && is_geometry(face) {
            for k in 0..4 {
                let id = dword(face, 4 + 4 * k) as usize;
                if id < stage_points.len() {
                    stage_points[id] = true;
                }
            }
        }
    }
    let mut closed = Closed::default();
    for (_, end, stage) in pairs {
        if !taken.insert(plan_key(stage)) {
            continue;
        }
        let key = plan_key(end);
        let mut moved: HashSet<usize> = HashSet::new();
        for n in 0..image.faces.len() {
            if !mine(n) || !is_geometry(&image.faces[n]) {
                continue;
            }
            let upright = inspect::describe(image, &[], n)
                .is_some_and(|i| i.flatness.is_some_and(|f| f < UPRIGHT_BELOW));
            for k in 0..4 {
                let id = dword(&image.faces[n], 4 + 4 * k) as usize;
                if id >= image.points.len() || stage_points[id] {
                    continue;
                }
                let p = metres(image.points[id]);
                if plan_distance(p, end) >= SAME_END && plan_key(p) != key {
                    continue;
                }
                // A wall's points go up its whole height; the land's only at the foot.
                if upright || (p[1] - end[1]).abs() <= AT_FOOT {
                    moved.insert(id);
                }
            }
        }
        if moved.is_empty() {
            continue;
        }
        for id in moved {
            let p = metres(image.points[id]);
            let y = if (p[1] - end[1]).abs() <= AT_FOOT {
                stage[1]
            } else {
                p[1]
            };
            image.points[id] =
                [stage[0], y, stage[2]].map(|v| (v * f64::from(UNIT)).round() as i32);
            closed.points += 1;
        }
        closed.ends += 1;
    }
    closed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER, set_dword};

    fn upright(image: &mut CourseImage, foot: [[f64; 2]; 2], base: f64, height: f64) {
        let unit = f64::from(UNIT);
        let mut face = [0u8; FACE];
        face[2] = 0x80;
        let corners = [
            [foot[0][0], base + height, foot[0][1]],
            [foot[1][0], base + height, foot[1][1]],
            [foot[0][0], base, foot[0][1]],
            [foot[1][0], base, foot[1][1]],
        ];
        for (k, c) in corners.iter().enumerate() {
            image.points.push([
                (c[0] * unit) as i32,
                (c[1] * unit) as i32,
                (c[2] * unit) as i32,
            ]);
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(face);
    }

    fn empty() -> CourseImage {
        CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
        }
    }

    fn place(image: &CourseImage, n: usize, k: usize) -> Metres {
        metres(image.points[dword(&image.faces[n], 4 + 4 * k) as usize])
    }

    #[test]
    fn the_end_of_the_roads_wall_is_moved_onto_the_end_of_the_stages_it_continues() {
        // The stage's wall runs from x 0 to 8 along z 0; the road's begins 2 m off its line, 1 m
        // short of its end, and runs away from it.
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [8.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[-1.0, 2.0], [-9.0, 2.0]], 1.0, 12.0);
        let closed = close_wall_ends(&mut image, |n| n == 1);
        assert_eq!(closed, Closed { ends: 1, points: 2 });
        for k in [0, 2] {
            let p = place(&image, 1, k);
            assert!(p[0].abs() < 1e-3 && p[2].abs() < 1e-3, "{p:?}");
        }
        // The far end stays, and so does the stage's wall.
        assert!((place(&image, 1, 1)[0] + 9.0).abs() < 1e-3);
        assert!((place(&image, 0, 0)[0]).abs() < 1e-3);
        assert!((place(&image, 0, 1)[0] - 8.0).abs() < 1e-3);
    }

    #[test]
    fn a_wall_that_turns_away_or_lies_far_is_left() {
        let mut turned = empty();
        upright(&mut turned, [[0.0, 0.0], [8.0, 0.0]], 1.0, 12.0);
        // The road's wall goes on at right angles to the stage's.
        upright(&mut turned, [[-1.0, 2.0], [-1.0, 10.0]], 1.0, 12.0);
        assert_eq!(close_wall_ends(&mut turned, |n| n == 1).ends, 0);
        let mut far = empty();
        upright(&mut far, [[0.0, 0.0], [8.0, 0.0]], 1.0, 12.0);
        upright(&mut far, [[-6.0, 2.0], [-14.0, 2.0]], 1.0, 12.0);
        assert_eq!(close_wall_ends(&mut far, |n| n == 1).ends, 0);
        let mut low = empty();
        upright(&mut low, [[0.0, 0.0], [8.0, 0.0]], 1.0, 2.0);
        upright(&mut low, [[-1.0, 2.0], [-9.0, 2.0]], 1.0, 2.0);
        assert_eq!(close_wall_ends(&mut low, |n| n == 1).ends, 0);
    }

    #[test]
    fn walls_that_meet_already_are_left() {
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [8.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[0.0, 0.0], [-8.0, 0.0]], 1.0, 12.0);
        assert_eq!(close_wall_ends(&mut image, |n| n == 1).ends, 0);
    }
}
