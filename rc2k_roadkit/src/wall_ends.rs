//! Walls that meet at their ends. A stage's wall of trees ends where the road's begins, and the
//! road's wall stands on the line the stage's measured at the route's end, not where the stage's
//! last face really stands: the two ends lie a metre or three apart (the stage's often turned in
//! as an end piece) and the sky shows through the gap between them. The road's wall's end is
//! moved onto the end of the stage's wall it continues; the stage's wall never moves.

use super::course::{CourseImage, UNIT, dword, is_geometry};
use super::inspect::{self, Metres, UPRIGHT_BELOW};
use super::maths;
use crate::cheap::{Map as HashMap, Set as HashSet};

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

/// The metres a cell of a `FootGrid` is wide.
const GRID_CELL: f64 = 32.0;

/// Some of the feet (those a filter picked) found by place on the plan, so that the ones near a
/// place are looked at and not all of them.
struct FootGrid {
    cells: HashMap<[i64; 2], Vec<usize>>,
}

impl FootGrid {
    fn cell(v: f64) -> i64 {
        (v / GRID_CELL).floor() as i64
    }

    /// The grid of the feet `keep` says yes to.
    fn of(feet: &[Foot], keep: impl Fn(&Foot) -> bool) -> Self {
        let mut cells: HashMap<[i64; 2], Vec<usize>> = HashMap::default();
        for (n, foot) in feet.iter().enumerate().filter(|(_, f)| keep(f)) {
            let [p, q] = foot.ends;
            for x in Self::cell(p[0].min(q[0]))..=Self::cell(p[0].max(q[0])) {
                for z in Self::cell(p[2].min(q[2]))..=Self::cell(p[2].max(q[2])) {
                    cells.entry([x, z]).or_default().push(n);
                }
            }
        }
        Self { cells }
    }

    /// The numbers (least first, each once) of the feet whose cells the box `low`..`high` (x and
    /// z in metres) touches: every foot that has a point in the box is among them.
    fn near(&self, low: [f64; 2], high: [f64; 2]) -> Vec<usize> {
        let mut found = Vec::new();
        for x in Self::cell(low[0])..=Self::cell(high[0]) {
            for z in Self::cell(low[1])..=Self::cell(high[1]) {
                if let Some(list) = self.cells.get(&[x, z]) {
                    found.extend_from_slice(list);
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The feet within `radius` metres of `at` on the plan, as `near`.
    fn around(&self, at: Metres, radius: f64) -> Vec<usize> {
        self.near(
            [at[0] - radius, at[2] - radius],
            [at[0] + radius, at[2] + radius],
        )
    }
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
    let mut seen: HashSet<([i64; 2], [i64; 2])> = HashSet::default();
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

/// The least the cosine of the angle is between the ways two walls go on from a place they both
/// end at, for the two to be one end: a wall and the one stood right behind it (a line of trees
/// behind a fence, brought to the same place where they begin) or one that runs in to it from
/// further out (a wood's corner at a join), not a wall and its next face, nor a wall that turns
/// a square corner.
const ONE_END: f64 = 0.25;

/// The ways the walls go on from each place a wall's foot ends at.
struct FreeEnds {
    ways: HashMap<[i64; 2], Vec<(f64, f64)>>,
}

impl FreeEnds {
    fn of(feet: &[Foot]) -> FreeEnds {
        let mut ways: HashMap<[i64; 2], Vec<(f64, f64)>> = HashMap::default();
        for foot in feet {
            for k in 0..2 {
                ways.entry(plan_key(foot.ends[k]))
                    .or_default()
                    .push(way(foot.ends[k], foot.ends[1 - k]));
            }
        }
        FreeEnds { ways }
    }

    /// Whether the walls that end at `end` all go on from it the one way (`ONE_END`): no wall
    /// goes on from it on its other side, so the walls end there.
    fn is_free(&self, end: Metres) -> bool {
        self.ways.get(&plan_key(end)).is_some_and(|ways| {
            ways.iter()
                .all(|a| ways.iter().all(|b| a.0 * b.0 + a.1 * b.1 >= ONE_END))
        })
    }
}

/// Moves the ends of the builder's walls that stand free (no wall goes on from there the other way) onto the end
/// of the stage's wall they continue, when it lies within `REACH` metres on the plan and
/// `MOST_STEP` in height: the points of the builder's faces at the end (the wall's foot and
/// top, the land corner at its foot) go to the stage's end, at its height at the foot. `mine`
/// says which faces are the builder's; no point a stage's face uses moves.
pub fn close_wall_ends(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> Closed {
    let feet = feet(image, &mine);
    let ends = FreeEnds::of(&feet);
    // The ends of the builder's walls that stand free, with the way the wall goes on from them.
    let mut free: Vec<(Metres, (f64, f64))> = Vec::new();
    for foot in feet.iter().filter(|f| f.mine) {
        for k in 0..2 {
            let (end, other) = (foot.ends[k], foot.ends[1 - k]);
            if ends.is_free(end) {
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
    let mut taken: HashSet<[i64; 2]> = HashSet::default();
    let stage_points = stage_points_of(image, &mine);
    let mut closed = Closed::default();
    for (_, end, stage) in pairs {
        if !taken.insert(plan_key(stage)) {
            continue;
        }
        let moved = move_end(image, &mine, &stage_points, end, stage);
        if moved > 0 {
            closed.points += moved;
            closed.ends += 1;
        }
    }
    closed
}

/// Which points of the image a stage's faces use (the stage's faces are those `mine` does not own).
fn stage_points_of(image: &CourseImage, mine: &impl Fn(usize) -> bool) -> Vec<bool> {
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
    stage_points
}

/// Moves the builder's points at the place `end` onto `to` and answers how many points moved: the
/// points of a wall go up its whole height and keep theirs, except those at its foot, which take
/// `to`'s; the land's go only at the foot. No point a stage's face uses moves.
fn move_end(
    image: &mut CourseImage,
    mine: &impl Fn(usize) -> bool,
    stage_points: &[bool],
    end: Metres,
    to: Metres,
) -> usize {
    let key = plan_key(end);
    let mut moved: HashSet<usize> = HashSet::default();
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
    let count = moved.len();
    for id in moved {
        let p = metres(image.points[id]);
        let y = if (p[1] - end[1]).abs() <= AT_FOOT {
            to[1]
        } else {
            p[1]
        };
        image.points[id] = [to[0], y, to[2]].map(|v| (v * f64::from(UNIT)).round() as i32);
    }
    count
}

/// The most metres a builder's wall that starts inside a stage's wall is shortened to where it
/// crosses the stage's wall.
const MOST_TRIM: f64 = 8.0;
/// How near, on the plan, a free end of a builder's wall must lie to a stage's wall (not at its
/// end) to be laid on it, in metres.
const TOUCH: f64 = 3.0;
/// How near a free end of a builder's wall must lie to a stage's wall to be laid on it where the
/// builder's wall turns a little to reach it, in metres.
const NEAR_WALL: f64 = 10.0;
/// How far apart, on the plan, a free end of a stage's wall and a free end of a builder's wall may
/// lie for the builder's to be drawn out to the stage's, in metres: a wider gap than `REACH`
/// where the builder's wall stands further out than the stage's end piece.
pub const FAR_REACH: f64 = 14.0;
/// The least the cosine of the angle a builder's wall may turn when its end is drawn out to a
/// stage's.
const TURNS_LITTLE: f64 = 0.5;

/// What joining the walls did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joined {
    /// The ends of the builder's walls that were shortened or laid onto a stage's wall they
    /// start inside or against.
    pub laid: usize,
    /// The faces of the builder's walls taken away for doubling a stage's wall.
    pub doubles: usize,
    /// The ends of the builder's walls that were drawn out to a free end of a stage's wall.
    pub drawn: usize,
    /// The points moved.
    pub points: usize,
}

/// The point of the segment `from`..`to` (on the plan) nearest to `p`, with its height.
fn nearest_on_foot(from: Metres, to: Metres, p: Metres) -> (Metres, f64) {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let long2 = (dx * dx + dz * dz).max(1e-12);
    let t = (((p[0] - from[0]) * dx + (p[2] - from[2]) * dz) / long2).clamp(0.0, 1.0);
    let at = [
        from[0] + t * dx,
        from[1] + t * (to[1] - from[1]),
        from[2] + t * dz,
    ];
    (at, plan_distance(at, p))
}

/// Where the segment from `a` along `on` (up to `most` metres) crosses the segment `from`..`to`,
/// on the plan: the metres along from `a`, and the crossing with the stage's height.
fn crossing(
    a: Metres,
    on: (f64, f64),
    most: f64,
    from: Metres,
    to: Metres,
) -> Option<(f64, Metres)> {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let det = on.0 * dz - on.1 * dx;
    if det.abs() < 1e-9 {
        return None;
    }
    let (rx, rz) = (from[0] - a[0], from[2] - a[2]);
    let t = (rx * dz - rz * dx) / det;
    let u = (rx * on.1 - rz * on.0) / det;
    if !(1e-3..=most).contains(&t) || !(0.0..=1.0).contains(&u) {
        return None;
    }
    Some((
        t,
        [
            from[0] + u * dx,
            from[1] + u * (to[1] - from[1]),
            from[2] + u * dz,
        ],
    ))
}

/// How far from a stage's wall, on the plan, both ends of a builder's wall face lie for the face
/// to be a double of the stage's wall, in metres.
const DOUBLES: f64 = 0.8;
/// A short face of a builder's wall (at most `SHORT_DOUBLE` metres on the plan) with one end on a
/// stage's wall and the other within `DOUBLES_SHORT` of it only runs along the stage's wall: it
/// is a double too.
const SHORT_DOUBLE: f64 = 5.0;
const DOUBLES_SHORT: f64 = 3.0;

/// The ends of an upright face on the plan: its two corners the farthest apart.
fn plan_ends(corners: &[Metres]) -> Option<[Metres; 2]> {
    let mut best: Option<(f64, [Metres; 2])> = None;
    for (i, &a) in corners.iter().enumerate() {
        for &b in &corners[i + 1..] {
            let d = plan_distance(a, b);
            if best.is_none_or(|x| d > x.0) {
                best = Some((d, [a, b]));
            }
        }
    }
    best.filter(|b| b.0 >= SHORTEST_FOOT).map(|b| b.1)
}

/// Joins the builder's walls to the stages' where `close_wall_ends` left them apart: a builder's
/// wall that starts inside a stage's wall and goes out across it is cut short at the crossing, one
/// that starts within `TOUCH` metres of a stage's wall is laid on it, the faces of it that then
/// only double the stage's wall are taken away, and a free end of a stage's wall with a builder's
/// free end within `FAR_REACH` metres that goes on from it is met by the builder's, which is
/// drawn out to it (the wall turns at most to `TURNS_LITTLE`'s angle). A stage's wall never moves.
/// `mine` says which faces are the builder's; the faces taken away shift the numbers of the
/// faces after them, so the caller's `mine` is to be asked again of the image it is left with.
pub fn join_walls(
    image: &mut CourseImage,
    mine: impl Fn(usize) -> bool,
    route: &[[f64; 2]],
) -> Joined {
    let stage_points = stage_points_of(image, &mine);
    let mut owned: Vec<bool> = (0..image.faces.len()).map(&mine).collect();
    let mut joined = Joined::default();
    for pass in 0..3 {
        let own = |n: usize| owned[n];
        let feet = feet(image, &own);
        let ends = FreeEnds::of(&feet);
        let is_free = |end: Metres| ends.is_free(end);
        let stages = FootGrid::of(&feet, |f| !f.mine);
        let builts = FootGrid::of(&feet, |f| f.mine);
        match pass {
            0 => {
                let mut moves: Vec<(Metres, Metres)> = Vec::new();
                for foot in feet.iter().filter(|f| f.mine) {
                    for k in 0..2 {
                        let (end, other) = (foot.ends[k], foot.ends[1 - k]);
                        if !is_free(end) {
                            continue;
                        }
                        let on = way(end, other);
                        let long = plan_distance(end, other);
                        let mut best: Option<(f64, Metres)> = None;
                        let reach = [end[0] + on.0 * MOST_TRIM, end[2] + on.1 * MOST_TRIM];
                        let along = stages.near(
                            [end[0].min(reach[0]), end[2].min(reach[1])],
                            [end[0].max(reach[0]), end[2].max(reach[1])],
                        );
                        for stage in along.iter().map(|&n| &feet[n]) {
                            let [p, q] = stage.ends;
                            if let Some((t, at)) = crossing(end, on, MOST_TRIM, p, q)
                                && t + SHORTEST_FOOT <= long
                                && (at[1] - end[1]).abs() <= MOST_STEP
                                && best.is_none_or(|b| t < b.0)
                                && !crosses_route(route, other, at)
                            {
                                best = Some((t, at));
                            }
                        }
                        if best.is_none() {
                            let heading = way(other, end);
                            for stage in stages.around(end, NEAR_WALL).iter().map(|&n| &feet[n]) {
                                let [p, q] = stage.ends;
                                let (at, d) = nearest_on_foot(p, q, end);
                                // (Right beside the stage's wall's own end it is that end: a
                                // wall laid a hand's breadth along from it was taken for a free
                                // end again and drawn off to another wall.)
                                let at = [p, q]
                                    .into_iter()
                                    .find(|e| plan_distance(*e, at) < SHORTEST_FOOT)
                                    .unwrap_or(at);
                                // Close it lies on the wall; further off the builder's wall may
                                // turn a little to reach it.
                                let turn = way(other, at);
                                if d > 1e-3
                                    && (d <= TOUCH
                                        || (d <= NEAR_WALL
                                            && heading.0 * turn.0 + heading.1 * turn.1
                                                >= TURNS_LITTLE
                                            && plan_distance(other, at) >= SHORTEST_FOOT))
                                    && (at[1] - end[1]).abs() <= MOST_STEP
                                    && best.is_none_or(|b| d < b.0)
                                    && !crosses_route(route, other, at)
                                {
                                    best = Some((d, at));
                                }
                            }
                        }
                        if let Some((_, at)) = best {
                            moves.push((end, at));
                        }
                    }
                }
                for (end, at) in moves {
                    let moved = move_end(image, &own, &stage_points, end, at);
                    if moved > 0 {
                        joined.laid += 1;
                        joined.points += moved;
                    }
                }
            }
            1 => {
                let mut doubles = vec![false; image.faces.len()];
                for (n, double) in doubles.iter_mut().enumerate() {
                    if !owned[n] || !is_geometry(&image.faces[n]) {
                        continue;
                    }
                    let Some(info) = inspect::describe(image, &[], n) else {
                        continue;
                    };
                    if info.corners.len() != 4 || info.flatness.is_none_or(|f| f >= UPRIGHT_BELOW) {
                        continue;
                    }
                    let Some([a, b]) = plan_ends(&info.corners) else {
                        continue;
                    };
                    let height = info_height(&info.corners);
                    let near = [a, b].map(|e| {
                        // A stage's wall farther than `DOUBLES_SHORT` decides nothing.
                        stages
                            .around(e, DOUBLES_SHORT)
                            .iter()
                            .map(|&n| &feet[n])
                            .map(|stage| nearest_on_foot(stage.ends[0], stage.ends[1], e))
                            .filter(|(at, _)| (at[1] - e[1]).abs() <= height)
                            .map(|(_, d)| d)
                            .fold(f64::MAX, f64::min)
                    });
                    let (least, most) = (near[0].min(near[1]), near[0].max(near[1]));
                    *double = most <= DOUBLES
                        || (plan_distance(a, b) <= SHORT_DOUBLE
                            && least <= DOUBLES
                            && most <= DOUBLES_SHORT);
                }
                let taken = doubles.iter().filter(|d| **d).count();
                if taken > 0 {
                    image.retain_faces(|n, _| !doubles[n]);
                    let mut at = 0;
                    owned.retain(|_| {
                        at += 1;
                        !doubles[at - 1]
                    });
                    joined.doubles += taken;
                }
            }
            _ => {
                let mut pairs: Vec<(f64, Metres, Metres, Metres)> = Vec::new();
                for stage in feet.iter().filter(|f| !f.mine) {
                    for k in 0..2 {
                        let (end, other) = (stage.ends[k], stage.ends[1 - k]);
                        if !is_free(end) {
                            continue;
                        }
                        let back = way(end, other);
                        let mut best: Option<(f64, Metres, Metres)> = None;
                        for built in builts.around(end, FAR_REACH).iter().map(|&n| &feet[n]) {
                            for j in 0..2 {
                                let (free, far) = (built.ends[j], built.ends[1 - j]);
                                let d = plan_distance(end, free);
                                if d <= 1e-3
                                    || d > FAR_REACH
                                    || !is_free(free)
                                    || (free[1] - end[1]).abs() > MOST_STEP
                                {
                                    continue;
                                }
                                let was = way(free, far);
                                let will = way(end, far);
                                if back.0 * -was.0 + back.1 * -was.1 < CONTINUES
                                    || was.0 * will.0 + was.1 * will.1 < TURNS_LITTLE
                                    || plan_distance(end, far) < SHORTEST_FOOT
                                {
                                    continue;
                                }
                                if best.is_none_or(|b| d < b.0) && !crosses_route(route, far, end) {
                                    best = Some((d, free, far));
                                }
                            }
                        }
                        if let Some((d, free, far)) = best {
                            pairs.push((d, free, end, far));
                        }
                    }
                }
                pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut taken: HashSet<[i64; 2]> = HashSet::default();
                for (_, free, end, _) in pairs {
                    if !taken.insert(plan_key(free)) || !taken.insert(plan_key(end)) {
                        continue;
                    }
                    let moved = move_end(image, &own, &stage_points, free, end);
                    if moved > 0 {
                        joined.drawn += 1;
                        joined.points += moved;
                    }
                }
            }
        }
    }
    joined
}

/// Whether the foot from `a` to `b` crosses the line of the route (its checkpoints' places on the
/// plan, x and z in metres): a wall that crosses the road is a wall in the car's way.
fn crosses_route(route: &[[f64; 2]], a: Metres, b: Metres) -> bool {
    let d1 = [b[0] - a[0], b[2] - a[2]];
    let (low, high) = (
        [a[0].min(b[0]), a[2].min(b[2])],
        [a[0].max(b[0]), a[2].max(b[2])],
    );
    route.windows(2).any(|w| {
        let (c, d) = (w[0], w[1]);
        // The segments' boxes first: the route is long and the foot short.
        if c[0].max(d[0]) < low[0]
            || c[0].min(d[0]) > high[0]
            || c[1].max(d[1]) < low[1]
            || c[1].min(d[1]) > high[1]
        {
            return false;
        }
        let d2 = [d[0] - c[0], d[1] - c[1]];
        let det = d1[0] * d2[1] - d1[1] * d2[0];
        if det.abs() < 1e-9 {
            return false;
        }
        let r = [c[0] - a[0], c[1] - a[2]];
        let t = (r[0] * d2[1] - r[1] * d2[0]) / det;
        let u = (r[0] * d1[1] - r[1] * d1[0]) / det;
        (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
    })
}

/// The height of a quad's corners from its lowest to its highest, in metres.
fn info_height(corners: &[Metres]) -> f64 {
    let (low, high) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
        (lo.min(c[1]), hi.max(c[1]))
    });
    (high - low).max(MOST_STEP)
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
            pictures: Default::default(),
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
    fn two_walls_of_the_road_that_begin_at_one_place_are_both_moved_onto_the_stages_end() {
        // A wall and the one stood behind it begin at the same place, 2 m off the stage's end.
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [8.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[-1.0, 2.0], [-9.0, 2.0]], 1.0, 10.0);
        upright(&mut image, [[-1.0, 2.0], [-9.0, 2.2]], 1.0, 14.0);
        let closed = close_wall_ends(&mut image, |n| n >= 1);
        assert_eq!(closed.ends, 1);
        for n in [1, 2] {
            let p = place(&image, n, 0);
            assert!(p[0].abs() < 1e-3 && p[2].abs() < 1e-3, "{p:?}");
        }
    }

    #[test]
    fn a_wall_laid_on_a_stages_wall_right_beside_its_end_is_laid_on_the_end() {
        // The road's wall begins 0.3 m along the stage's wall from its end, 2 m off its line,
        // and turns away too far to be its continuation: it is laid on the stage's wall, at
        // the end itself, so that it is not a free end beside it.
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [8.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[0.3, 2.0], [0.3, 10.0]], 1.0, 12.0);
        join_walls(&mut image, |n| n == 1, &[]);
        let p = place(&image, 1, 0);
        assert!(p[0].abs() < 1e-3 && p[2].abs() < 1e-3, "{p:?}");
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

    #[test]
    fn a_wall_that_starts_inside_a_stages_wall_is_cut_at_the_crossing() {
        // The stage's wall runs along z 0 from x 0 to 20; the road's begins 2 m inside it and goes
        // out across it at a slant.
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [20.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[8.0, 2.0], [14.0, -14.0]], 1.0, 12.0);
        let joined = join_walls(&mut image, |n| n == 1, &[]);
        assert_eq!(joined.laid, 1);
        for k in [0, 2] {
            let p = place(&image, 1, k);
            assert!((p[0] - 8.75).abs() < 1e-3 && p[2].abs() < 1e-3, "{p:?}");
        }
        // The far end stays, and so does the stage's wall.
        assert!((place(&image, 1, 1)[0] - 14.0).abs() < 1e-3);
        assert!((place(&image, 0, 1)[0] - 20.0).abs() < 1e-3);
    }

    #[test]
    fn a_walls_end_far_from_a_stages_free_end_it_continues_is_drawn_out_to_it() {
        // The stage's wall ends at x 0 (z 0); the road's wall begins 8 m off its line and goes on.
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [20.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[-3.0, 8.0], [-14.0, 12.0]], 1.0, 12.0);
        let joined = join_walls(&mut image, |n| n == 1, &[]);
        assert_eq!(joined.laid + joined.drawn, 1);
        let p = place(&image, 1, 0);
        assert!(p[0].abs() < 1e-3 && p[2].abs() < 1e-3, "{p:?}");
        // A wall that would cross the road (the route runs between its two ends) is left.
        let mut across = empty();
        upright(&mut across, [[0.0, 0.0], [20.0, 0.0]], 1.0, 12.0);
        upright(&mut across, [[-3.0, 8.0], [-14.0, 12.0]], 1.0, 12.0);
        let route = [[-5.0, -2.0], [-5.0, 14.0]];
        let joined = join_walls(&mut across, |n| n == 1, &route);
        assert_eq!(joined.laid + joined.drawn, 0);
        // A wall that would turn back on itself is left.
        let mut turned = empty();
        upright(&mut turned, [[0.0, 0.0], [20.0, 0.0]], 1.0, 12.0);
        upright(&mut turned, [[-8.0, 8.0], [8.0, 12.0]], 1.0, 12.0);
        let joined = join_walls(&mut turned, |n| n == 1, &[]);
        assert_eq!(joined.laid + joined.drawn, 0);
    }

    #[test]
    fn a_face_that_only_doubles_a_stages_wall_is_taken_away() {
        let mut image = empty();
        upright(&mut image, [[0.0, 0.0], [20.0, 0.0]], 1.0, 12.0);
        upright(&mut image, [[5.0, 0.3], [12.0, 0.3]], 1.0, 12.0);
        upright(&mut image, [[30.0, 0.0], [38.0, 0.0]], 1.0, 12.0);
        let joined = join_walls(&mut image, |n| n >= 1, &[]);
        assert_eq!(joined.doubles, 1);
        assert_eq!(image.faces.len(), 2);
    }
}
