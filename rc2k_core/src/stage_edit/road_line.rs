//! A road line: the line of points the whole road of a stage made by `new_stage` follows. Building
//! it makes the stage again: the road, its verges and the ground beside them laid along the line
//! on flat ground, the route (checkpoints, timed places, a run-up and a run-out), the replay cameras
//! and the route's map picture.
//!
//! The road's centre is the line's own curve (`lines::curve`) with a straight run-up before its first
//! point and a run-out after its last. Along it the road is cut across at places a face apart
//! (closer in bends, so that a bend is not a corner); at each place the cross-section is eight points
//! (the ground out to a skirt, the verge, the road, the same on the other side) and the faces are
//! the quadrilaterals between two places. A face never spans more than `MOST_FACE_SPAN` metres, so
//! that the game finds the ground of a face from the cell the car is in.
//!
//! The ground each side is as wide as a bend and the rest of the road leave room for: on the inside of
//! a bend it cannot be wider than the bend's radius, and it is not laid where another part of the
//! road passes near. A line that bends so sharply, or comes so near itself, that not even the verge
//! has room is refused, with the place named. Everything is worked out with the four basic
//! operations and square roots, which every machine does alike, so the same line makes the same
//! course bytes everywhere.

use super::EditError;
use super::check::{CHECK, FIRST, MOST_FACES, NEXT, TIMED};
use super::image::{CAMERA_FIRST, CAMERA_SECOND, CHAIN, CHAIN_BACK, CourseImage, Point, UNIT};
use super::lines::{Line, LinePoint, curve};
use super::look::{AddedFace, Look};
use super::new_stage::{
    BEND, CAMERA_EVERY, CAMERA_HEIGHT, CAMERA_SIDE, HEIGHT, LEAST_SPAN, MARK_18, MARK_24,
    MOST_SPAN, MOST_TIMED, RUN_OUT, RUN_UP, STRAIGHT, TILE, header, marker, plain,
};
use super::route_map::{self, RouteDrawn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// The metres between two checkpoints, about (the stages' own).
const CHECKPOINT_STEP: f64 = TILE as f64;
/// The fewest and the most a road's half width, a verge and a split spacing are, in millimetres.
pub const HALF_WIDTHS: std::ops::RangeInclusive<i32> = 2000..=10_000;
pub const VERGES: std::ops::RangeInclusive<i32> = 500..=10_000;
pub const LEAST_SPLIT: i32 = 100_000;
/// The ground's width beyond the verge at the most, in metres, and at the least.
const SKIRT: f64 = 32.0;
const LEAST_GROUND: f64 = 1.0;
/// The most a face spans along either axis, in metres (a cell of the game's ground search is 32).
const MOST_FACE_SPAN: f64 = 30.0;
/// The most turn between two cuts, in radians, and the least and the most distance between cuts.
const MOST_TURN: f64 = 0.25;
const LEAST_CUT: f64 = 1.0;
/// The most cuts a road has (seven faces each).
const MOST_CUTS: usize = 40_000;
/// The metres over which the direction is taken, and the bend measured.
const TANGENT_REACH: f64 = 0.5;
const BEND_REACH: f64 = 1.5;
/// Of the radius of a bend, the share the ground's inside edge may be at the most.
const INSIDE_SHARE: f64 = 0.95;
/// A part of the road is another road when it is nearer than this share of the way along to it.
const OTHER_ROAD_SHARE: f64 = 0.6;
/// The metres the ground of two parts of the road that face each other overlap by, so that no
/// crack shows between their edges (both are the ground's picture, at one height).
const OVERLAP: f64 = 0.5;
/// The side of a square of the index the road's parts are looked up in, in metres.
const SQUARE: f64 = 32.0;
/// The checkpoints between two places on the map the markers give, about.
const MAP_ANCHOR_EVERY: usize = 16;
/// The cross-section's points a cut has, and its bands (the faces between the points).
const POINTS: usize = 8;
const BANDS: usize = POINTS - 1;
/// The band that is the road.
const ROAD_BAND: usize = 3;

/// What a road line makes: the looks of the road, the verge beside it and the ground beyond, the road's
/// half width and the verge's width (millimetres), and the metres between two timed places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Road {
    pub road: Look,
    pub verge: Look,
    pub ground: Look,
    pub half_width: i32,
    pub verge_width: i32,
    /// The spacing of the splits, in millimetres.
    pub split_every: i32,
}

impl Default for Road {
    fn default() -> Self {
        Self {
            road: Look::default(),
            verge: Look::default(),
            ground: Look::default(),
            half_width: 4000,
            verge_width: 4000,
            split_every: 240_000,
        }
    }
}

impl Road {
    /// Why the settings cannot make a road, if they cannot.
    pub fn problem(&self, label: &str) -> Option<String> {
        for (name, look) in [
            ("road", self.road),
            ("verge", self.verge),
            ("ground", self.ground),
        ] {
            if look.texture == 0 {
                return Some(format!("{label}: choose the {name}'s picture first"));
            }
        }
        if !HALF_WIDTHS.contains(&self.half_width) {
            return Some(format!(
                "{label}: the road's half width is {} mm, it must be {} to {}",
                self.half_width,
                HALF_WIDTHS.start(),
                HALF_WIDTHS.end()
            ));
        }
        if !VERGES.contains(&self.verge_width) {
            return Some(format!(
                "{label}: the verge is {} mm wide, it must be {} to {}",
                self.verge_width,
                VERGES.start(),
                VERGES.end()
            ));
        }
        if self.split_every < LEAST_SPLIT {
            return Some(format!(
                "{label}: the splits are {} mm apart, at least {LEAST_SPLIT}",
                self.split_every
            ));
        }
        None
    }
}

/// A road line built: the course, the map picture that goes with it, and what there is to tell.
#[derive(Clone, Debug)]
pub struct Built {
    pub image: CourseImage,
    /// The packed map file (`route_map`).
    pub map: Vec<u8>,
    /// The road's length between the start line and the finish line, in metres.
    pub length: f64,
    /// The checkpoints between the start line and the finish line, and the splits.
    pub span: usize,
    pub splits: usize,
}

type V2 = [f64; 2];

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn dist(a: V2, b: V2) -> f64 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

fn unit(v: V2) -> V2 {
    let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if n == 0.0 {
        [1.0, 0.0]
    } else {
        [v[0] / n, v[1] / n]
    }
}

/// The side of the way the cross-section's positive offsets are on.
fn side_of(t: V2) -> V2 {
    [-t[1], t[0]]
}

/// The place on the segment `a` .. `b` nearest to `p`.
fn segment_nearest(p: V2, a: V2, b: V2) -> V2 {
    let d = sub(b, a);
    let length2 = d[0] * d[0] + d[1] * d[1];
    let t = if length2 == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0)
    };
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// The road's centre line as a function of the way along it, with a straight run before and after.
struct Centre {
    poly: Vec<V2>,
    along: Vec<f64>,
    total: f64,
    head: V2,
    tail: V2,
}

impl Centre {
    fn new(poly: Vec<V2>) -> Option<Self> {
        let mut along = vec![0.0];
        for pair in poly.windows(2) {
            along.push(along[along.len() - 1] + dist(pair[0], pair[1]));
        }
        let total = *along.last()?;
        if poly.len() < 2 || total <= 0.0 {
            return None;
        }
        let mut centre = Self {
            poly,
            along,
            total,
            head: [1.0, 0.0],
            tail: [1.0, 0.0],
        };
        let reach = 1.0f64.min(total / 2.0);
        centre.head = unit(sub(centre.at(reach), centre.at(0.0)));
        centre.tail = unit(sub(centre.at(total), centre.at(total - reach)));
        Some(centre)
    }

    /// The place `s` metres along the road (before the first point and after the last it is on the
    /// straight the road starts and ends in).
    fn at(&self, s: f64) -> V2 {
        if s <= 0.0 {
            let p = self.poly[0];
            return [p[0] + self.head[0] * s, p[1] + self.head[1] * s];
        }
        if s >= self.total {
            let p = self.poly[self.poly.len() - 1];
            let over = s - self.total;
            return [p[0] + self.tail[0] * over, p[1] + self.tail[1] * over];
        }
        let i = self.along.partition_point(|&a| a <= s).max(1);
        let (a, b) = (self.along[i - 1], self.along[i]);
        let t = (s - a) / (b - a);
        let (p, q) = (self.poly[i - 1], self.poly[i]);
        [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
    }

    fn tangent(&self, s: f64) -> V2 {
        unit(sub(self.at(s + TANGENT_REACH), self.at(s - TANGENT_REACH)))
    }

    /// How much the road turns toward the positive side a metre: the inverse of the bend's radius,
    /// negative for a bend to the other side.
    fn bend(&self, s: f64) -> f64 {
        let (a, b) = (self.tangent(s - BEND_REACH), self.tangent(s + BEND_REACH));
        let cross = a[0] * b[1] - a[1] * b[0];
        let dot = a[0] * b[0] + a[1] * b[1];
        if dot < 0.0 {
            // More than a quarter turn in three metres: as sharp as can be told.
            return cross.signum() * 1.0e3;
        }
        cross / (2.0 * BEND_REACH)
    }
}

/// The cuts across the road: the way along each, from the run-up's start to the run-out's end.
fn cuts(centre: &Centre, from: f64, to: f64, step: f64) -> Result<Vec<f64>, EditError> {
    let mut out = vec![from];
    while out[out.len() - 1] < to - 1.0e-9 {
        let s = out[out.len() - 1];
        let k = centre.bend(s).abs();
        let reach = if k > 0.0 {
            (MOST_TURN / k).min(step)
        } else {
            step
        };
        let mut next = s + reach.max(LEAST_CUT);
        if next > to - LEAST_CUT * 0.5 {
            next = to;
        }
        out.push(next);
        if out.len() > MOST_CUTS {
            return Err(EditError::new(format!(
                "the road would need more than {MOST_CUTS} cuts across it: it is too long or bends too much"
            )));
        }
    }
    Ok(out)
}

/// Where the road is nearest to another part of itself (the way along there), for the ground each
/// side to leave clear.
struct Squares {
    cell: HashMap<(i32, i32), Vec<usize>>,
}

fn square_of(p: V2) -> (i32, i32) {
    (
        (p[0] / SQUARE).floor() as i32,
        (p[1] / SQUARE).floor() as i32,
    )
}

impl Squares {
    fn new(places: &[V2]) -> Self {
        let mut cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (j, pair) in places.windows(2).enumerate() {
            let mid = [
                (pair[0][0] + pair[1][0]) / 2.0,
                (pair[0][1] + pair[1][1]) / 2.0,
            ];
            cell.entry(square_of(mid)).or_default().push(j);
        }
        Self { cell }
    }

    /// The segments whose middle is within `reach` of `p`.
    fn near(&self, p: V2, reach: f64) -> impl Iterator<Item = usize> + '_ {
        let (cx, cz) = square_of(p);
        let n = (reach / SQUARE).ceil() as i32 + 1;
        (cx - n..=cx + n)
            .flat_map(move |x| (cz - n..=cz + n).map(move |z| (x, z)))
            .filter_map(|c| self.cell.get(&c))
            .flatten()
            .copied()
    }
}

/// What limits the ground at a cut.
#[derive(Clone, Copy)]
enum Limit {
    Free,
    /// A bend of this radius.
    Bend(f64),
    /// Another part of the road this far away, at this way along.
    Near(f64, f64),
}

/// The first-timed checkpoints: the start line, the splits and the finish line.
fn timed_places(
    span: usize,
    length: f64,
    step: f64,
    split_every: f64,
) -> Result<Vec<usize>, EditError> {
    let start = RUN_UP;
    let finish = RUN_UP + span;
    let mut places = vec![start];
    let mut m = 1.0;
    while m * split_every < length - 2.0 * step {
        let k = start + (m * split_every / step).round() as usize;
        if k > *places.last().unwrap_or(&start) && k + 1 < finish {
            places.push(k);
        }
        m += 1.0;
    }
    places.push(finish);
    if places.len() > MOST_TIMED {
        return Err(EditError::new(format!(
            "the splits {:.0} m apart make {} timed places of the road's {:.0} m, a stage has at most {MOST_TIMED} (the start, the splits and the finish): space them at least {:.0} m apart",
            split_every,
            places.len(),
            length,
            length / (MOST_TIMED as f64 - 1.0)
        )));
    }
    Ok(places)
}

/// The road line `line` built as a stage's course with the settings `road`. Refused, with the
/// reason: a line or settings that cannot make a road, a road too long or too short for a stage, a
/// bend with no room for the verge, a road that comes too near itself, one that makes more faces than
/// the game holds.
pub fn build(line: &Line, road: &Road) -> Result<Built, EditError> {
    let label = line.label();
    if let Some(why) = line.problem() {
        return Err(EditError::new(why));
    }
    let half = f64::from(road.half_width) / MM;
    let verge = f64::from(road.verge_width) / MM;
    let inner = half + verge;
    let points: Vec<LinePoint> = line
        .points
        .iter()
        .map(|p| LinePoint {
            smooth: true,
            height: None,
            ..*p
        })
        .collect();
    let centre = Centre::new(curve(&points))
        .ok_or_else(|| EditError::new(format!("{label}: its points are all in one place")))?;
    let length = centre.total;
    let span = (length / CHECKPOINT_STEP).round() as usize;
    if !(LEAST_SPAN..=MOST_SPAN).contains(&span) {
        return Err(EditError::new(format!(
            "{label} is {length:.0} m long: a stage's road is {:.0} m to {:.0} m",
            LEAST_SPAN as f64 * CHECKPOINT_STEP,
            MOST_SPAN as f64 * CHECKPOINT_STEP
        )));
    }
    let step = length / span as f64;
    let count = RUN_UP + span + RUN_OUT + 1;
    let from = -(RUN_UP as f64) * step;
    let to = length + RUN_OUT as f64 * step;
    let along = cuts(&centre, from, to, step)?;
    let n = along.len();
    let places: Vec<V2> = along.iter().map(|&s| centre.at(s)).collect();
    let ways: Vec<V2> = along.iter().map(|&s| centre.tangent(s)).collect();
    // The room the ground has each side of each cut: the bends and the other parts of the road.
    let mut room = vec![[(f64::INFINITY, Limit::Free); 2]; n];
    for (i, &s) in along.iter().enumerate() {
        let k = centre.bend(s);
        let side = usize::from(k < 0.0);
        if k != 0.0 {
            let radius = 1.0 / k.abs();
            room[i][side] = (INSIDE_SHARE * radius, Limit::Bend(radius));
        }
    }
    // A bend's limit holds a cut either side of it too (the ground's edge does not jump).
    let bends = room.clone();
    for (i, here) in room.iter_mut().enumerate() {
        for (side, limit) in here.iter_mut().enumerate() {
            for j in [i.saturating_sub(1), (i + 1).min(n - 1)] {
                if bends[j][side].0 < limit.0 {
                    *limit = bends[j][side];
                }
            }
        }
    }
    let reach_most = inner + SKIRT;
    let squares = Squares::new(&places);
    let mid: Vec<f64> = along.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
    let least_between = 2.0 * (inner + LEAST_GROUND) + 8.0;
    for i in 0..n {
        // The nearest other part of the road each side (the side the part lies on has the room cut).
        let a = side_of(ways[i]);
        let mut nearest: [Option<(f64, f64)>; 2] = [None, None];
        for j in squares.near(places[i], 2.0 * reach_most + 8.0) {
            let way = (along[i] - mid[j]).abs();
            if way < least_between {
                continue;
            }
            let there = segment_nearest(places[i], places[j], places[j + 1]);
            let d = dist(places[i], there);
            if d < OTHER_ROAD_SHARE * way && d < 2.0 * reach_most {
                let to = sub(there, places[i]);
                let side = usize::from(to[0] * a[0] + to[1] * a[1] < 0.0);
                if nearest[side].is_none_or(|(best, _)| d < best) {
                    nearest[side] = Some((d, mid[j]));
                }
            }
        }
        for side in 0..2 {
            if let Some((d, at)) = nearest[side]
                && d / 2.0 + OVERLAP < room[i][side].0
            {
                room[i][side] = (d / 2.0 + OVERLAP, Limit::Near(d, at));
            }
        }
    }
    let mut ground = vec![[0.0f64; 2]; n];
    for i in 0..n {
        for side in 0..2 {
            let (cap, why) = room[i][side];
            if cap < inner + LEAST_GROUND {
                return Err(EditError::new(match why {
                    Limit::Bend(radius) => format!(
                        "{label} bends with a radius of {radius:.1} m, {:.0} m along it: the road and its verge need a radius of {:.1} m",
                        along[i].clamp(0.0, length),
                        (inner + LEAST_GROUND) / INSIDE_SHARE
                    ),
                    Limit::Near(d, at) => format!(
                        "{label} comes within {d:.1} m of itself, {:.0} m and {:.0} m along it: two parts of the road need {:.1} m between them",
                        along[i].clamp(0.0, length),
                        at.clamp(0.0, length),
                        2.0 * (inner + LEAST_GROUND)
                    ),
                    Limit::Free => format!("{label}: no room for the road at {:.0} m", along[i]),
                }));
            }
            ground[i][side] = (cap.min(reach_most) - inner).clamp(LEAST_GROUND, SKIRT);
        }
    }
    // The cross-sections: the offsets of the eight points, the one side's ground (positive) and
    // the other's (negative) as wide as each cut has room for.
    let mut image = CourseImage {
        header: header(),
        points: Vec::with_capacity(n * POINTS + 2 * count + 4 * count / CAMERA_EVERY),
        faces: Vec::with_capacity((n - 1) * BANDS + 2 * count),
    };
    let unit_fixed = f64::from(UNIT);
    let fixed = |p: V2, up: f64| -> Point {
        [
            (p[0] * unit_fixed).round() as i32,
            ((f64::from(HEIGHT) + up) * unit_fixed).round() as i32,
            (p[1] * unit_fixed).round() as i32,
        ]
    };
    for i in 0..n {
        let a = side_of(ways[i]);
        let (gp, gn) = (ground[i][0], ground[i][1]);
        let offsets = [
            -(inner + gn),
            -(inner + gn / 2.0),
            -inner,
            -half,
            half,
            inner,
            inner + gp / 2.0,
            inner + gp,
        ];
        for o in offsets {
            image.points.push(fixed(
                [places[i][0] + a[0] * o, places[i][1] + a[1] * o],
                0.0,
            ));
        }
    }
    let looks = [
        road.ground,
        road.ground,
        road.verge,
        road.road,
        road.verge,
        road.ground,
        road.ground,
    ];
    for (i, &way) in along.iter().enumerate().take(n - 1) {
        for (band, &look) in looks.iter().enumerate() {
            let at = |cut: usize, k: usize| (cut * POINTS + k) as u32;
            let corners = [
                at(i, band + 1),
                at(i + 1, band + 1),
                at(i, band),
                at(i + 1, band),
            ];
            let face = AddedFace::new(plain(look), corners, None).to_bytes();
            let bound = |axis: usize| {
                let xs: Vec<i32> = corners
                    .iter()
                    .map(|&c| image.points[c as usize][axis])
                    .collect();
                let (low, high) = (xs.iter().min().copied(), xs.iter().max().copied());
                f64::from(high.unwrap_or(0) - low.unwrap_or(0)) / unit_fixed
            };
            if bound(0) > MOST_FACE_SPAN || bound(2) > MOST_FACE_SPAN {
                return Err(EditError::new(format!(
                    "{label}: a face of the road at {:.0} m along it would span more than {MOST_FACE_SPAN} m",
                    way.clamp(0.0, length)
                )));
            }
            image.faces.push(face);
        }
    }
    // The route: the checkpoints of both ways, at `step` metres apart along the road.
    let checkpoint_way = |k: usize| (k as f64 - RUN_UP as f64) * step;
    let road_face_under = |s: f64| -> u32 {
        let cut = along.partition_point(|&a| a <= s).clamp(1, n - 1) - 1;
        (cut * BANDS + ROAD_BAND) as u32
    };
    let timed = timed_places(span, length, step, f64::from(road.split_every) / MM)?;
    let chain_places: Vec<V2> = (0..count).map(|k| centre.at(checkpoint_way(k))).collect();
    let timed_places_xz: Vec<V2> = timed.iter().map(|&k| chain_places[k]).collect();
    let frame = route_map::frame_for(&chain_places)?;
    let anchor = |k: usize| k == 0 || k + 1 == count || k.is_multiple_of(MAP_ANCHOR_EVERY);
    let route = |image: &mut CourseImage, kind: u8, order: &[usize]| {
        let timed_in_order: Vec<usize> = order
            .iter()
            .enumerate()
            .filter(|&(_, k)| timed.contains(k))
            .map(|(r, _)| r)
            .collect();
        let base = image.faces.len();
        for (r, &k) in order.iter().enumerate() {
            let place = chain_places[k];
            image.points.push(fixed(place, 0.0));
            let point = (image.points.len() - 1) as u32;
            let mut face = marker(kind, point, road_face_under(checkpoint_way(k)));
            face[BEND] = STRAIGHT;
            face[BEND + 1] = STRAIGHT;
            face[0x18] = MARK_18;
            face[0x24] = MARK_24;
            let next = if r + 1 < order.len() {
                base + r + 1
            } else {
                base + r
            };
            face[NEXT..NEXT + 4].copy_from_slice(&(next as u32).to_le_bytes());
            face[CHECK] = match r {
                0 => FIRST,
                _ if timed_in_order.contains(&r) => TIMED,
                _ => 0,
            };
            if anchor(k) {
                let [x, y] = frame.words(place);
                face[0x2C..0x2E].copy_from_slice(&x.to_le_bytes());
                face[0x2E..0x30].copy_from_slice(&y.to_le_bytes());
            }
            image.faces.push(face);
        }
    };
    let forward: Vec<usize> = (0..count).collect();
    let backward: Vec<usize> = (0..count).rev().collect();
    route(&mut image, CHAIN, &forward);
    route(&mut image, CHAIN_BACK, &backward);
    // The cameras: both sets beside the road every `CAMERA_EVERY` checkpoints.
    for k in (0..count).step_by(CAMERA_EVERY) {
        let s = checkpoint_way(k);
        let (place, a) = (centre.at(s), side_of(centre.tangent(s)));
        for (m, kind) in [CAMERA_FIRST, CAMERA_SECOND].into_iter().enumerate() {
            let side = if m == 0 { CAMERA_SIDE } else { -CAMERA_SIDE };
            let side = f64::from(side);
            let at = [place[0] + a[0] * side, place[1] + a[1] * side];
            image.points.push(fixed(at, f64::from(CAMERA_HEIGHT)));
            let point = (image.points.len() - 1) as u32;
            image.faces.push(marker(kind, point, road_face_under(s)));
        }
    }
    if image.faces.len() > MOST_FACES {
        return Err(EditError::new(format!(
            "{label} makes {} faces, the game holds {MOST_FACES}: shorten the road or narrow its ground",
            image.faces.len()
        )));
    }
    let map = route_map::picture(
        &frame,
        &RouteDrawn {
            route: &chain_places,
            timed: &timed_places_xz,
        },
    )?;
    Ok(Built {
        image,
        map,
        length,
        span,
        splits: timed.len() - 2,
    })
}

#[cfg(test)]
mod tests {
    use super::super::check::{course_problem, route};
    use super::super::image::{FaceBytes, MARKER, dword, is_drawn};
    use super::super::lines::Spec;
    use super::*;

    fn settings() -> Road {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        Road {
            road: look(0x44),
            verge: look(0x50),
            ground: look(0x57),
            ..Road::default()
        }
    }

    fn line(metres: &[(i32, i32)]) -> Line {
        let mut line = Line::new(1, Spec::Road(settings()));
        line.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    /// An S: out, round to one side, back across, round to the other.
    fn s_bend() -> Line {
        line(&[
            (0, 0),
            (40, 35),
            (80, 61),
            (120, 70),
            (160, 61),
            (200, 35),
            (240, 0),
            (280, -35),
            (320, -61),
            (360, -70),
            (400, -61),
            (440, -35),
            (480, 0),
            (520, 35),
            (560, 61),
            (600, 70),
            (640, 61),
            (680, 35),
            (720, 0),
            (760, -35),
        ])
    }

    /// A hairpin: along, a half circle of radius 14 m, back beside it.
    fn hairpin() -> Line {
        line(&[
            (0, 0),
            (60, 0),
            (120, 0),
            (129, 2),
            (136, 9),
            (138, 18),
            (136, 27),
            (129, 34),
            (120, 36),
            (60, 36),
            (0, 36),
        ])
    }

    fn built(l: &Line) -> Built {
        build(l, &settings()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn metres(image: &CourseImage, point: u32) -> [f64; 3] {
        image.points[point as usize].map(|v| f64::from(v) / f64::from(UNIT))
    }

    #[test]
    fn a_road_line_is_a_course_the_game_can_run() {
        for l in [s_bend(), hairpin()] {
            let made = built(&l);
            let file = made.image.pack();
            assert_eq!(course_problem(&file), None);
            let again = CourseImage::parse(&file).unwrap();
            let count = RUN_UP + made.span + RUN_OUT + 1;
            for kind in [CHAIN, CHAIN_BACK] {
                assert_eq!(route(&again, kind).len(), count, "kind {kind:#x}");
            }
            for kind in [CAMERA_FIRST, CAMERA_SECOND] {
                assert!(again.faces.iter().any(|f| f[0] == MARKER && f[1] == kind));
            }
            assert!(super::super::new_stage::made_here(&again));
        }
    }

    #[test]
    fn the_checkpoints_are_a_step_apart_along_the_road_and_the_timed_places_are_spaced() {
        let l = s_bend();
        let made = built(&l);
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let chain = route(&again, CHAIN);
        let places: Vec<[f64; 3]> = chain
            .iter()
            .map(|&n| metres(&again, dword(&again.faces[n as usize], 4)))
            .collect();
        for pair in places.windows(2) {
            let d = ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][2] - pair[0][2]).powi(2)).sqrt();
            assert!((6.0..=8.6).contains(&d), "{d}");
        }
        let timed: Vec<usize> = chain
            .iter()
            .enumerate()
            .filter(|&(_, &n)| again.faces[n as usize][CHECK] == TIMED)
            .map(|(k, _)| k)
            .collect();
        assert_eq!(timed.first(), Some(&RUN_UP));
        assert_eq!(timed.last(), Some(&(RUN_UP + made.span)));
        assert_eq!(timed.len(), made.splits + 2);
        assert!(made.splits >= 1, "the road is long enough for a split");
        // The backward route has the same places, mirrored.
        let back = route(&again, CHAIN_BACK);
        let back_timed: Vec<usize> = back
            .iter()
            .enumerate()
            .filter(|&(_, &n)| again.faces[n as usize][CHECK] == TIMED)
            .map(|(k, _)| k)
            .collect();
        let mirrored: Vec<usize> = timed.iter().rev().map(|&k| chain.len() - 1 - k).collect();
        assert_eq!(back_timed, mirrored);
    }

    #[test]
    fn the_cross_section_is_the_roads_width_with_a_verge_each_side() {
        let l = line(&[(0, 0), (200, 0)]);
        let made = built(&l);
        let image = &made.image;
        // A cut in the middle: its eight points are all at one x, the road's two between +-4 m.
        let middle = image.points.len().min(8 * 12);
        let cut: Vec<[f64; 3]> = (middle - 8..middle)
            .map(|p| metres(image, p as u32))
            .collect();
        assert!(cut.iter().all(|p| (p[0] - cut[0][0]).abs() < 1e-3));
        let z: Vec<f64> = cut.iter().map(|p| p[2]).collect();
        let mut sorted = z.clone();
        sorted.sort_by(f64::total_cmp);
        let gaps: Vec<f64> = sorted.windows(2).map(|w| w[1] - w[0]).collect();
        // Ground, ground, verge (4 m), road (8 m), verge, ground, ground.
        assert!(
            (gaps[2] - 4.0).abs() < 1e-3
                && (gaps[3] - 8.0).abs() < 1e-3
                && (gaps[4] - 4.0).abs() < 1e-3
        );
        assert!((gaps[0] - 16.0).abs() < 1e-3 && (gaps[6] - 16.0).abs() < 1e-3);
        assert!(cut.iter().all(|p| p[1] == f64::from(HEIGHT)));
    }

    #[test]
    fn faces_look_up_and_are_smaller_than_a_cell() {
        for l in [s_bend(), hairpin()] {
            let made = built(&l);
            for face in made.image.faces.iter().filter(|f| is_drawn(f)) {
                let c = made.image.corners(face);
                for axis in [0, 2] {
                    let low = c.iter().map(|p| p[axis]).min().unwrap();
                    let high = c.iter().map(|p| p[axis]).max().unwrap();
                    assert!(f64::from(high - low) <= MOST_FACE_SPAN * f64::from(UNIT));
                }
                let m: Vec<[f64; 3]> = c.iter().map(|p| p.map(f64::from)).collect();
                let (u, w) = (
                    [m[1][0] - m[0][0], m[1][2] - m[0][2]],
                    [m[2][0] - m[0][0], m[2][2] - m[0][2]],
                );
                // The game's order of corners faces up when this is negative in the plan.
                assert!(u[0] * w[1] - u[1] * w[0] < 0.0, "a face faces down");
            }
        }
    }

    /// The textures of the faces whose plan covers a place.
    fn covering(image: &CourseImage, x: f64, z: f64) -> Vec<u8> {
        let unit = f64::from(UNIT);
        let inside = |tri: [[f64; 2]; 3]| {
            let side =
                |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let (d1, d2, d3) = (
                side(tri[0], tri[1]),
                side(tri[1], tri[2]),
                side(tri[2], tri[0]),
            );
            (d1 > 1e-9 && d2 > 1e-9 && d3 > 1e-9) || (d1 < -1e-9 && d2 < -1e-9 && d3 < -1e-9)
        };
        image
            .faces
            .iter()
            .filter(|f| is_drawn(f))
            .filter(|f| {
                let c: Vec<[f64; 2]> = image
                    .corners(f)
                    .iter()
                    .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                    .collect();
                inside([c[0], c[1], c[2]]) || inside([c[3], c[2], c[1]])
            })
            .map(|f| f[1])
            .collect()
    }

    #[test]
    fn no_place_has_two_faces_over_it_in_bends_and_hairpins() {
        for l in [s_bend(), hairpin()] {
            let made = built(&l);
            let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for p in &made.image.points {
                let (x, z) = (
                    f64::from(p[0]) / f64::from(UNIT),
                    f64::from(p[2]) / f64::from(UNIT),
                );
                x0 = x0.min(x);
                x1 = x1.max(x);
                z0 = z0.min(z);
                z1 = z1.max(z);
            }
            let mut z = z0 + 0.37;
            // A road or a verge is never under another face; the ground of two parts of the road
            // that face each other overlaps a little, so that no crack shows between them.
            let mut worst = 0;
            while z < z1 {
                let mut x = x0 + 0.41;
                while x < x1 {
                    let under = covering(&made.image, x, z);
                    worst = worst.max(under.len());
                    if under.len() > 1 {
                        assert!(under.iter().all(|&t| t == 0x57), "{under:?} at {x}, {z}");
                    }
                    x += 1.3;
                }
                z += 1.3;
            }
            assert!(worst <= 2, "a place is under {worst} faces");
        }
    }

    #[test]
    fn a_checkpoint_has_the_road_face_under_it() {
        let made = built(&s_bend());
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        for kind in [CHAIN, CHAIN_BACK] {
            for n in route(&again, kind) {
                let marker = &again.faces[n as usize];
                let at = metres(&again, dword(marker, 4));
                let road = &again.faces[dword(marker, super::super::new_stage::NAMED) as usize];
                assert!(is_drawn(road));
                assert_eq!(road[1], 0x44, "the road's texture");
                assert!(
                    covering_or_edge(&again, road, at[0], at[2]),
                    "{at:?} not in {:?}",
                    again.corners(road)
                );
            }
        }
    }

    /// Whether (x, z) is in the plan of the face's corners (or on its edge, within a hair).
    fn covering_or_edge(image: &CourseImage, face: &FaceBytes, x: f64, z: f64) -> bool {
        let unit = f64::from(UNIT);
        let c: Vec<[f64; 2]> = image
            .corners(face)
            .iter()
            .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
            .collect();
        let near = |a: [f64; 2], b: [f64; 2], c3: [f64; 2]| {
            let side =
                |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]) * (z - p[1]) - (q[1] - p[1]) * (x - p[0]);
            let (d1, d2, d3) = (side(a, b), side(b, c3), side(c3, a));
            let eps = 0.05;
            (d1 >= -eps && d2 >= -eps && d3 >= -eps) || (d1 <= eps && d2 <= eps && d3 <= eps)
        };
        near(c[0], c[1], c[2]) || near(c[3], c[2], c[1])
    }

    #[test]
    fn the_same_line_makes_the_same_bytes() {
        let a = built(&s_bend()).image.pack();
        let b = built(&s_bend()).image.pack();
        assert_eq!(a, b);
        // A golden for the fixed line: the bytes may change only on purpose.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in &a {
            h = (h ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        assert_eq!((a.len(), h), GOLDEN_S_BEND, "the S bend's course changed");
    }

    /// The length and the check number of the S bend's packed course.
    const GOLDEN_S_BEND: (usize, u64) = (93904, 15_191_743_606_734_545_116);

    #[test]
    fn a_bend_too_tight_for_the_verge_is_refused_naming_the_place() {
        let tight = line(&[
            (0, 0),
            (60, 0),
            (120, 0),
            (122, 1),
            (124, 2),
            (125, 5),
            (124, 7),
            (122, 9),
            (120, 10),
            (60, 10),
            (0, 10),
        ]);
        let why = build(&tight, &settings()).unwrap_err().0;
        assert!(
            why.contains("Road line 1") && why.contains(" m along it"),
            "{why}"
        );
        // A corner of the line is a bend the road is rounded in: wide verges leave it no room.
        let corner = line(&[(0, 0), (100, 0), (100, 100)]);
        assert!(build(&corner, &settings()).is_ok());
        let mut wide = settings();
        wide.half_width = 10_000;
        wide.verge_width = 10_000;
        let why = build(&corner, &wide).unwrap_err().0;
        assert!(
            why.contains("radius") && why.contains("Road line 1"),
            "{why}"
        );
    }

    #[test]
    fn a_road_that_crosses_itself_is_refused_and_one_beside_itself_is_not() {
        let crossing = line(&[(0, 0), (200, 0), (200, 80), (100, 80), (100, -80)]);
        let why = build(&crossing, &settings()).unwrap_err().0;
        assert!(why.contains("itself") || why.contains("radius"), "{why}");
        // The hairpin's arms are 36 m apart: room for each road's verge and ground between them.
        assert!(build(&hairpin(), &settings()).is_ok());
        // Wide verges need more room: the same hairpin with 10 m of verge each side is refused.
        let mut wide = settings();
        wide.verge_width = 10_000;
        wide.half_width = 10_000;
        assert!(build(&hairpin(), &wide).is_err());
    }

    #[test]
    fn a_road_too_short_or_too_long_for_a_stage_is_refused() {
        assert!(
            build(&line(&[(0, 0), (30, 0)]), &settings())
                .unwrap_err()
                .0
                .contains("long")
        );
        let long = line(&[(0, 0), (20_000, 0)]);
        assert!(build(&long, &settings()).is_err());
    }

    #[test]
    fn too_many_splits_are_refused_and_settings_without_pictures_are_too() {
        let l = line(&[(0, 0), (2100, 0)]);
        let mut many = settings();
        many.split_every = 100_000;
        assert!(build(&l, &many).unwrap_err().0.contains("timed places"));
        let mut none = settings();
        none.verge.texture = 0;
        assert!(none.problem("x").unwrap().contains("verge"));
        let mut wide = settings();
        wide.half_width = 12_000;
        assert!(wide.problem("x").unwrap().contains("half width"));
    }

    #[test]
    fn a_road_line_is_kept_in_the_edit_lists_text() {
        let mut l = s_bend();
        l.made_for = Some(l.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&l)).unwrap();
        assert!(text.contains("kind = \"road\""), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), l);
        assert!(l.is_built());
        // Another look makes it a line that is not built.
        let mut other = l.clone();
        let Spec::Road(mut r) = other.spec else {
            unreachable!()
        };
        r.ground.texture = 0x58;
        other.spec = Spec::Road(r);
        assert!(!other.is_built());
    }

    #[test]
    fn a_stage_made_of_a_road_line_is_saved_whole_and_opened_with_its_line() {
        use super::super::edits::EditList;
        use super::super::line_sidecar;
        use crate::race::extended_course::Extras;
        let mut l = s_bend();
        l.made_for = Some(l.fingerprint());
        let made = built(&l);
        let extras = Extras::default();
        let file = made.image.to_file(&extras).unwrap();
        let mut list = EditList::new(73);
        list.lines = vec![l.clone()];
        let side = line_sidecar::make(&made.image, &list, &extras, &file)
            .unwrap()
            .expect("a stage with a line has a sidecar");
        let (mut image, _, listed) = line_sidecar::open(&side, &file).unwrap();
        assert_eq!(listed.lines, vec![l]);
        listed.apply_keeping_removed(&mut image).unwrap();
        // The stage opened again is the stage the line built: the same course file.
        assert_eq!(image.to_file(&extras).unwrap(), file);
    }

    #[test]
    fn a_fence_line_can_be_built_again_on_the_ground_of_the_new_road() {
        use super::super::lines::{Fence, Ground, build_fence};
        let made = built(&s_bend());
        // A fence along the road's verge edge, laid where the stage had no ground before the road.
        let mut fence = Line::new(
            2,
            Spec::Fence(Fence {
                texture: 0x50,
                solid: false,
                ..Fence::default()
            }),
        );
        fence.points = vec![
            LinePoint::new(80_000, 50_000),
            LinePoint::new(120_000, 58_000),
        ];
        let ground = Ground::new(&made.image, |_| true);
        let Spec::Fence(f) = fence.spec else {
            unreachable!()
        };
        let none = std::collections::HashSet::new();
        let again = build_fence(&fence, &f, &ground, &made.image, &|_| false, &none)
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(!again.faces.is_empty());
    }

    #[test]
    fn the_markers_carry_places_on_the_map_that_match_the_picture() {
        let made = built(&s_bend());
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let chain = route(&again, CHAIN);
        let word = |n: u32, at: usize| {
            u16::from_le_bytes([again.faces[n as usize][at], again.faces[n as usize][at + 1]])
        };
        // The first and the last are anchors; those between are at the anchor spacing.
        assert_ne!((word(chain[0], 0x2C), word(chain[0], 0x2E)), (0, 0));
        let last = chain[chain.len() - 1];
        assert_ne!((word(last, 0x2C), word(last, 0x2E)), (0, 0));
        let anchors = chain
            .iter()
            .filter(|&&n| (word(n, 0x2C), word(n, 0x2E)) != (0, 0))
            .count();
        assert_eq!(anchors, 2 + (chain.len() - 2) / MAP_ANCHOR_EVERY);
        // Between two anchors the map's pixels run as the course's metres at the game's scale.
        let (a, b) = (chain[0], chain[MAP_ANCHOR_EVERY]);
        let (pa, pb) = (
            metres(&again, dword(&again.faces[a as usize], 4)),
            metres(&again, dword(&again.faces[b as usize], 4)),
        );
        let on_map = |n: u32| {
            [
                f64::from(word(n, 0x2C)) / 4.0,
                f64::from(word(n, 0x2E)) / 4.0,
            ]
        };
        let (ma, mb) = (on_map(a), on_map(b));
        assert!(((mb[0] - ma[0]) - (pb[0] - pa[0]) * route_map::SCALE).abs() < 0.3);
        assert!(((mb[1] - ma[1]) + (pb[2] - pa[2]) * route_map::SCALE).abs() < 0.3);
        assert_eq!(&made.map[..4], b"SQSM");
    }
}
