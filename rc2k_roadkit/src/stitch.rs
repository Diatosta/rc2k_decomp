//! Land stitched to land. Where the builder's land ends against a stage's own land (a road's
//! floor beside the stage's ground it joins) the two edges do not meet: the stage's land ends
//! along the faces the cut left standing, the builder's along the line its rows begin on. The
//! builder's floor runs on under the stage's land where it stands over it, lower than it by what
//! the land beside the road is lower than the stage's there, and the sky shows between them
//! where the builder's starts short of the stage's end. The stage's land is never moved: the
//! builder's land that lies under it ends on its edge (`trim_under_land`: faces wholly under it
//! are left out, corners under it are moved onto its edge), the builder's points still under it
//! are raised to just under its surface (`lay_under_land`), and a strip of faces is laid between
//! each of its open edges and the builder's open edge that runs along it, with the stage's edge's
//! own points on one side and points on the builder's edge on the other (`lay_on_land`). Where the
//! two edges lie on one place on the plan but at different heights (the builder's edge was moved
//! onto the stage's, at its own height) the strip is a riser: an upright face that closes the
//! slit the sky shows through.

use super::course::{
    CourseImage, FaceBytes, UNIT, dword, is_geometry, is_ground, set_dword, switches,
};
use super::inspect::{self, Class, Metres, UPRIGHT_BELOW};
use super::land::Land;
use super::maths;
use super::twins;
use crate::cheap::{Map as HashMap, Set as HashSet};

/// How far apart, on the plan, a stage's edge and the builder's edge may lie to be stitched, in
/// metres.
pub const PLAN_REACH: f64 = 16.0;
/// The most the two edges may differ in height, in metres, at either end of a strip: land further
/// off is another level of land, not the same land's seam.
pub const MOST_STEP: f64 = 3.5;
/// The least the cosine of the angle between the two edges may be: edges that cross are no seam.
const PARALLEL: f64 = 0.8;
/// A stretch whose two edges are within this many metres of each other at both ends is left: the
/// gap rule's tolerance covers it.
const CLOSE: f64 = 0.1;
/// How far, in metres, the builder's edge may lie over the stage's land (on the plan) for the two
/// still to be seen as edges that meet.
const OVERLAP: f64 = 0.3;
/// How far apart, in metres, two edges that lie on each other's land may be at both ends of a
/// strip for it to be laid between them.
const LAPPED: f64 = 2.0;
/// A strip whose edges are further apart than this (metres) is a bridge over what lies between
/// them: it is not laid where that is ground the car drives on (a road runs between them).
const WIDE: f64 = 3.0;
/// How far (metres) over a bridging strip's middle a driven face may lie and still be under it:
/// driven ground at the strip's height or anywhere below it is a road the strip would roof over
/// (two walls' tops facing each other across a lane are edges four metres over it).
const OVER_ROAD: f64 = 1.0;
/// A strip that ends this near (metres) an end of either edge goes on to it.
const END_REACH: f64 = 1.0;
/// The shortest stretch of an edge, in metres, that a strip is laid along.
const SHORTEST: f64 = 1.0;
/// How much of a stretch, in metres, another strip may already cover for it to be left.
const COVERED_MOST: f64 = 0.2;
/// How far under a stage's land surface, in metres, the builder's land that lies under it is
/// raised to (so that it is not seen over the surface, and the stage's edge has land close under it).
pub const UNDER: f64 = 0.1;
/// The most the builder's land may lie under a stage's land to be raised to it, in metres: land
/// further under it is another level of land (a tunnel, a bridge).
pub const MOST_UNDER: f64 = 3.0;
/// The most passes of strips: a strip's edge may leave a wedge open that the next one closes.
const MOST_PASSES: usize = 3;
/// The kind bit of a face drawn from both sides.
const TWO_SIDED_KIND: u8 = 0x08;
/// The side of a cell of the plan edges are kept in, in metres.
const CELL: f64 = 4.0;
/// How close, in metres, two places are to be taken as one place (the key of a place is its rounding to it).
const SAME_PLACE: f64 = 0.02;

/// How far apart, in metres, a point of the builder's and another point of the course may lie for the
/// builder's to be given up for the other: the two are one place (the editor takes points a millimetre
/// apart as two).
pub const WELD: f64 = 0.02;

/// What stitching did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stitched {
    /// The faces laid between a stage's land and the builder's.
    pub faces: usize,
}

type Key = [i64; 3];

fn key(p: Metres) -> Key {
    p.map(|v| (v / SAME_PLACE).round() as i64)
}

fn cell_of(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

fn metres(p: [i32; 3]) -> Metres {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn lerp(a: Metres, b: Metres, t: f64) -> Metres {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// An open edge of level land: its point ids, and the centre of the face it bounds.
#[derive(Clone, Copy)]
struct Edge {
    ends: [usize; 2],
    face: usize,
    centre: Metres,
}

/// Raises the builder's points that lie under a stage's land (by the plan) to `UNDER` metres under
/// its surface, when they lie no more than `MOST_UNDER` under it: the land the builder lays
/// behind a fence runs on below the stage's own where that still stands, and its edge there is a
/// step down from the stage's land, not the land's own edge. Only points of the builder's faces
/// that are not ground the car drives on, and no face of the stage uses, move (a point of an
/// upright face of the builder's, a backdrop's foot, moves its foot up with it). Returns how many
/// moved.
pub fn lay_under_land(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> usize {
    let mut land = Land::default();
    let mut movable = vec![false; image.points.len()];
    let mut fixed = vec![false; image.points.len()];
    for n in 0..image.faces.len() {
        let Some((ids, flat, _)) = outline(image, n) else {
            continue;
        };
        if !mine(n) {
            for &id in &ids {
                fixed[id] = true;
            }
            if flat {
                let corners: Vec<[i32; 3]> = (0..4)
                    .map(|k| image.points[dword(&image.faces[n], 4 + 4 * k) as usize])
                    .collect();
                land.add_face(&corners);
            }
            continue;
        }
        let drives = inspect::describe(image, &[], n).is_some_and(|i| i.class == Class::Ground);
        for &id in &ids {
            if drives {
                fixed[id] = true;
            } else {
                movable[id] = true;
            }
        }
    }
    let unit = f64::from(UNIT);
    let mut moved = 0;
    for id in 0..image.points.len() {
        if !movable[id] || fixed[id] {
            continue;
        }
        let p = metres(image.points[id]);
        let Some(top) = land.top(p[0], p[2]) else {
            continue;
        };
        if top - p[1] > UNDER && top - p[1] <= MOST_UNDER {
            image.points[id][1] = ((top - UNDER) * unit).round() as i32;
            moved += 1;
        }
    }
    moved
}

/// What trimming the builder's land under the stage's did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trimmed {
    /// The faces left out: land of the builder's that lay wholly under the stage's.
    pub faces: usize,
    /// The points moved onto the edge of the stage's land.
    pub points: usize,
}

/// The plan steps a segment is walked in to find where it enters the stage's land.
const WALK_STEPS: usize = 48;
/// How many times the span the land's edge lies in is halved.
const HALVINGS: usize = 24;
/// How far over its surface, in metres, a place may be to still count as under a stage's land.
const ON_SURFACE: f64 = 0.01;

/// Whether the place lies under the surface of a stage's land (by the plan, up to `MOST_UNDER`
/// metres below it, or on it).
fn under(land: &Land, p: Metres) -> bool {
    land.top(p[0], p[2])
        .is_some_and(|top| top - p[1] >= -ON_SURFACE && top - p[1] <= MOST_UNDER)
}

/// Where the segment from `outside` (not under the stage's land) to `inside` (under it) enters
/// the stage's land: the place on the edge of the land, at the height of the stage's land there.
fn entry(land: &Land, outside: Metres, inside: Metres) -> Metres {
    let at = |t: f64| lerp(outside, inside, t);
    let step = (1..=WALK_STEPS)
        .find(|&k| under(land, at(k as f64 / WALK_STEPS as f64)))
        .unwrap_or(WALK_STEPS);
    let (mut lo, mut hi) = (
        (step - 1) as f64 / WALK_STEPS as f64,
        step as f64 / WALK_STEPS as f64,
    );
    for _ in 0..HALVINGS {
        let mid = (lo + hi) / 2.0;
        if under(land, at(mid)) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let (x, z) = (at(lo)[0], at(lo)[2]);
    let top = land.top(at(hi)[0], at(hi)[2]).unwrap_or(inside[1]);
    [x, top, z]
}

/// Ends the builder's land that lies under the stage's land on the stage's land's edge: the
/// land the builder lays on beyond where the stage's own stands (the floor behind a fence runs
/// to the backdrop, under the stage's land that is kept there) is not wanted under it. A face of
/// the builder's land the car does not drive on whose corners all lie under the stage's land (by
/// the plan, up to `MOST_UNDER` metres below it) is left out; a corner of such a face that lies
/// under it, with another corner of the face outside it, is moved along the segment between the
/// two to where it enters the stage's land, at the height of the stage's land there (the nearest
/// of the places the face's other corners give). A point a stage's face, a wall or a driven face
/// uses stays (`lay_under_land` raises it). The stage's land never moves. `mine` says which faces
/// are the builder's; the faces' numbers change where some are left out, so it is to be asked
/// again after.
pub fn trim_under_land(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> Trimmed {
    let mut land = Land::default();
    let mut pinned = vec![false; image.points.len()];
    let mut lands: Vec<(usize, Vec<usize>)> = Vec::new();
    for n in 0..image.faces.len() {
        let Some((ids, flat, class)) = outline(image, n) else {
            continue;
        };
        let scenery = class == Class::Scenery;
        if !mine(n) {
            pinned_ids(&mut pinned, &ids);
            if flat {
                let corners: Vec<[i32; 3]> = (0..4)
                    .map(|k| image.points[dword(&image.faces[n], 4 + 4 * k) as usize])
                    .collect();
                land.add_face(&corners);
            }
        } else if flat && scenery {
            lands.push((n, ids));
        } else {
            pinned_ids(&mut pinned, &ids);
        }
    }
    let beneath: Vec<bool> = (0..image.points.len())
        .map(|id| under(&land, metres(image.points[id])))
        .collect();
    let mut gone = vec![false; image.faces.len()];
    let mut moves: HashMap<usize, (f64, Metres)> = HashMap::default();
    let mut trimmed = Trimmed::default();
    for (n, ids) in &lands {
        if ids.iter().all(|&id| beneath[id]) {
            gone[*n] = true;
            trimmed.faces += 1;
            continue;
        }
        let Some(&out) = ids.iter().find(|&&id| !beneath[id]) else {
            continue;
        };
        for &id in ids.iter().filter(|&&id| beneath[id] && !pinned[id]) {
            let p = metres(image.points[id]);
            // The nearest of the places the face's corners outside the land give.
            let best = ids
                .iter()
                .filter(|&&o| !beneath[o])
                .chain(std::iter::once(&out))
                .map(|&o| entry(&land, metres(image.points[o]), p))
                .map(|at| (maths::hypot(at[0] - p[0], at[2] - p[2]), at))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .expect("the face has a corner outside the land");
            if moves.get(&id).is_none_or(|m| best.0 < m.0) {
                moves.insert(id, best);
            }
        }
    }
    let unit = f64::from(UNIT);
    for (id, (_, at)) in moves {
        image.points[id] = at.map(|v| (v * unit).round() as i32);
        trimmed.points += 1;
    }
    if trimmed.faces > 0 {
        image.retain_faces(|n, _| !gone[n]);
    }
    trimmed
}

fn pinned_ids(pinned: &mut [bool], ids: &[usize]) {
    for &id in ids {
        pinned[id] = true;
    }
}

/// A face's point ids round its outline (a quad's run 0, 1, 3, 2), whether it lies level and
/// its class.
fn outline(image: &CourseImage, n: usize) -> Option<(Vec<usize>, bool, Class)> {
    let face = image.faces.get(n).filter(|f| is_geometry(f))?;
    let mut ids: Vec<usize> = Vec::with_capacity(4);
    for k in 0..4 {
        let id = dword(face, 4 + 4 * k) as usize;
        if id < image.points.len() && !(k == 3 && ids.contains(&id)) {
            ids.push(id);
        }
    }
    if ids.len() < 3 {
        return None;
    }
    let info = inspect::describe(image, &[], n)?;
    let level = info.flatness.is_some_and(|f| f >= UPRIGHT_BELOW);
    if ids.len() == 4 {
        ids.swap(2, 3);
    }
    Some((ids, level, info.class))
}

/// The share (along the stage's edge `s`, by the plan) of the place `p`.
fn along(s: [Metres; 2], p: Metres) -> f64 {
    let (dx, dz) = (s[1][0] - s[0][0], s[1][2] - s[0][2]);
    ((p[0] - s[0][0]) * dx + (p[2] - s[0][2]) * dz) / (dx * dx + dz * dz)
}

/// How far, on the plan, `p` is to the left of the directed segment `s` (negative to the right).
fn side(s: [Metres; 2], p: Metres) -> f64 {
    let (dx, dz) = (s[1][0] - s[0][0], s[1][2] - s[0][2]);
    let long = maths::hypot(dx, dz);
    ((p[0] - s[0][0]) * -dz + (p[2] - s[0][2]) * dx) / long
}

/// A strip between a stretch of a stage's edge and a stretch of the builder's: the two stretches'
/// places, the stage's first.
struct Strip {
    stage: (Edge, [f64; 2]),
    mine: (Edge, [f64; 2]),
    reach: f64,
    /// The two edges lie on one place on the plan and differ in height: the car does not drive on
    /// the strip, which stands upright (a riser).
    riser: bool,
}

/// The faces' normal's vertical sign: whether the quad (or triangle) round its outline `ring`
/// faces up.
fn faces_up(ring: &[Metres]) -> bool {
    // The outline's signed area on the plan (a first triangle with two corners at one place on
    // the plan has none).
    let n: f64 = (0..ring.len())
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            (b[2] + a[2]) * (b[0] - a[0])
        })
        .sum();
    n >= 0.0
}

/// Lays a strip of faces between each open edge of the stage's land and the open edge of the
/// builder's land that runs along it and faces it (the builder's land on the other side of the
/// gap from the stage's, or lapping over it by up to `LAPPED` metres), within `PLAN_REACH` metres
/// on the plan and `MOST_STEP` in height. `mine`
/// says which faces are the builder's; the strips are made like the builder's face the edge
/// belongs to.
pub fn lay_on_land(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> Stitched {
    let first = image.faces.len();
    let mut total = Stitched::default();
    // Where the faces are: a strip is never laid on a face the course already has (an upright strip
    // covers no edge, so a later pass would meet the same open edge and lay it again).
    let mut laid = twins::places(image);
    for pass in 0..MOST_PASSES {
        let before = image.faces.len();
        // The strips of a pass are the builder's land the next one meets the stage's against
        // where a strip's own edge leaves a wedge open.
        let made = lay_strips(image, |n| n >= first || mine(n), pass == 0, &mut laid);
        total.faces += made.faces;
        if image.faces.len() == before {
            break;
        }
    }
    total
}

/// One pass of `lay_on_land`; `lapped` lets it take edges that lie on each other's land and lay
/// risers (the first pass only: the strips it made are not such edges).
fn lay_strips(
    image: &mut CourseImage,
    mine: impl Fn(usize) -> bool,
    lapped: bool,
    laid: &mut HashSet<Vec<[i32; 3]>>,
) -> Stitched {
    let mut count: HashMap<(Key, Key), usize> = HashMap::default();
    let mut level: Vec<Edge> = Vec::new();
    for n in 0..image.faces.len() {
        let Some((ids, flat, class)) = outline(image, n) else {
            continue;
        };
        // The land the strips lie between: what the car does not drive on and the ground
        // beside the road (the road's own edges are the seams of the roads).
        let land = matches!(class, Class::Scenery | Class::Ground);
        let centre: Metres = std::array::from_fn(|k| {
            ids.iter()
                .map(|&id| metres(image.points[id])[k])
                .sum::<f64>()
                / ids.len() as f64
        });
        for (k, &id) in ids.iter().enumerate() {
            let next = ids[(k + 1) % ids.len()];
            let (a, b) = (
                key(metres(image.points[id])),
                key(metres(image.points[next])),
            );
            // Only level faces cover an edge: a wall standing on it leaves the land open.
            if flat {
                *count.entry((a.min(b), a.max(b))).or_default() += 1;
            }
            if flat && land {
                level.push(Edge {
                    ends: [id, next],
                    face: n,
                    centre,
                });
            }
        }
    }
    let (mut stage, mut builder): (Vec<Edge>, Vec<Edge>) = (Vec::new(), Vec::new());
    for e in level {
        let (a, b) = (
            key(metres(image.points[e.ends[0]])),
            key(metres(image.points[e.ends[1]])),
        );
        if count.get(&(a.min(b), a.max(b))).copied() != Some(1) {
            continue;
        }
        if mine(e.face) {
            builder.push(e);
        } else {
            stage.push(e);
        }
    }
    let at = |id: usize| metres(image.points[id]);
    // Only the cells a builder's edge's middle lies in are ever asked for: the stage's edges are
    // listed there and nowhere else (most of the course's open edges are far from the builder's).
    let mut cells: HashMap<(i32, i32), Vec<usize>> = builder
        .iter()
        .map(|e| {
            let [p, q] = e.ends.map(at);
            let mid = lerp(p, q, 0.5);
            ((cell_of(mid[0]), cell_of(mid[2])), Vec::new())
        })
        .collect();
    for (n, e) in stage.iter().enumerate() {
        let [a, b] = e.ends.map(at);
        for x in cell_of(a[0].min(b[0]) - PLAN_REACH)..=cell_of(a[0].max(b[0]) + PLAN_REACH) {
            for z in cell_of(a[2].min(b[2]) - PLAN_REACH)..=cell_of(a[2].max(b[2]) + PLAN_REACH) {
                if let Some(list) = cells.get_mut(&(x, z)) {
                    list.push(n);
                }
            }
        }
    }
    // The ground the car drives on: a strip that spans it is laid across a road.
    let mut driven = Land::default();
    for face in image.faces.iter().filter(|f| is_ground(f)) {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        driven.add_face(&corners);
    }
    let mut strips: Vec<Strip> = Vec::new();
    for e in &builder {
        let [p, q] = e.ends.map(at);
        let mid = lerp(p, q, 0.5);
        let Some(near) = cells.get(&(cell_of(mid[0]), cell_of(mid[2]))) else {
            continue;
        };
        let long_e = maths::hypot(q[0] - p[0], q[2] - p[2]);
        if long_e < SHORTEST {
            continue;
        }
        for &n in near {
            let s = stage[n];
            let ends = s.ends.map(at);
            let long_s = maths::hypot(ends[1][0] - ends[0][0], ends[1][2] - ends[0][2]);
            if long_s < SHORTEST {
                continue;
            }
            let cosine = ((q[0] - p[0]) * (ends[1][0] - ends[0][0])
                + (q[2] - p[2]) * (ends[1][2] - ends[0][2]))
                / (long_e * long_s);
            if cosine.abs() < PARALLEL {
                continue;
            }
            // The builder's land lies the other way from the stage's: each face's centre is on the
            // far side of the other's edge from the other face's.
            let to_builder = side(ends, e.centre).signum();
            let facing = side(ends, s.centre) * to_builder < 0.0
                && side([p, q], e.centre) * side([p, q], s.centre) < 0.0
                && side(ends, mid) * to_builder > -OVERLAP;
            // The stretch of the stage's edge the builder's edge runs along (by the plan).
            let (tp, tq) = (along(ends, p), along(ends, q));
            let (mut lo, mut hi) = (tp.min(tq).max(0.0), tp.max(tq).min(1.0));
            // A stretch that stops a little short of an end of an edge goes on to it: the piece
            // left would be a crack.
            if lo * long_s < END_REACH {
                lo = 0.0;
            }
            if (1.0 - hi) * long_s < END_REACH {
                hi = 1.0;
            }
            if (hi - lo) * long_s < SHORTEST {
                continue;
            }
            // The builder's edge's shares at those places.
            let share = |t: f64| (t - tp) / (tq - tp);
            let snap = |e: f64| {
                let e = e.clamp(0.0, 1.0);
                if e * long_e < END_REACH {
                    0.0
                } else if (1.0 - e) * long_e < END_REACH {
                    1.0
                } else {
                    e
                }
            };
            let (e0, e1) = (snap(share(lo)), snap(share(hi)));
            let (sa, sb) = (lerp(ends[0], ends[1], lo), lerp(ends[0], ends[1], hi));
            let (ma, mb) = (lerp(p, q, e0), lerp(p, q, e1));
            let reach = [
                maths::hypot(sa[0] - ma[0], sa[2] - ma[2]),
                maths::hypot(sb[0] - mb[0], sb[2] - mb[2]),
            ];
            // Two edges on one place on the plan are no seam only when they are at one height too:
            // at another the sky shows through between them, and a riser closes it. Only the
            // first pass lays risers: an upright face does not cover the edges it stands on, so a
            // later pass would lay the same one again.
            let step = [(sa[1] - ma[1]).abs(), (sb[1] - mb[1]).abs()];
            if reach.iter().all(|&r| r < CLOSE) && (!lapped || step.iter().all(|&d| d < CLOSE)) {
                continue;
            }
            // Two edges that lie on each other's land are a seam only where they are within
            // `LAPPED` metres of each other: the builder's land laps over the stage's by that
            // little, and its edge hangs over (or under) the stage's, a crack to see through.
            if !facing && (!lapped || reach.iter().any(|&r| r > LAPPED)) {
                continue;
            }
            if reach.iter().any(|&r| r > PLAN_REACH)
                || (sa[1] - ma[1]).abs() > MOST_STEP
                || (sb[1] - mb[1]).abs() > MOST_STEP
            {
                continue;
            }
            if reach.iter().any(|&r| r > WIDE) {
                let over_road = [0.35, 0.65].into_iter().any(|t| {
                    let (a, b) = (lerp(sa, ma, t), lerp(sb, mb, t));
                    [0.25, 0.5, 0.75].into_iter().any(|u| {
                        let m = lerp(a, b, u);
                        driven
                            .top(m[0], m[2])
                            .is_some_and(|top| top - m[1] <= OVER_ROAD)
                    })
                });
                if over_road {
                    continue;
                }
            }
            strips.push(Strip {
                stage: (s, [lo, hi]),
                mine: (*e, [e0.clamp(0.0, 1.0), e1.clamp(0.0, 1.0)]),
                reach: reach[0].max(reach[1]),
                riser: reach.iter().all(|&r| r < CLOSE),
            });
        }
    }
    // The nearest strips first; a stretch that a nearer strip covers is left.
    strips.sort_by(|a, b| a.reach.total_cmp(&b.reach));
    let mut taken_stage: HashMap<(usize, usize), Vec<[f64; 2]>> = HashMap::default();
    let mut taken_mine: HashMap<(usize, usize), Vec<[f64; 2]>> = HashMap::default();
    let overlap = |list: &[[f64; 2]], span: [f64; 2], long: f64| {
        list.iter()
            .any(|t| (span[1].min(t[1]) - span[0].max(t[0])) * long > COVERED_MOST)
    };
    let mut places: HashMap<Key, usize> = HashMap::default();
    let mut made = Stitched::default();
    for strip in strips {
        let (s, [lo, hi]) = strip.stage;
        let (e, [e0, e1]) = strip.mine;
        let sk = (s.ends[0], s.ends[1]);
        let ek = (e.ends[0], e.ends[1]);
        let [sp, sq] = s.ends.map(|id| at_image(image, id));
        let [mp, mq] = e.ends.map(|id| at_image(image, id));
        let (s_long, m_long) = (
            maths::hypot(sq[0] - sp[0], sq[2] - sp[2]),
            maths::hypot(mq[0] - mp[0], mq[2] - mp[2]),
        );
        let m_span = [e0.min(e1), e0.max(e1)];
        if overlap(
            taken_stage.get(&sk).map_or(&[], Vec::as_slice),
            [lo, hi],
            s_long,
        ) || overlap(
            taken_mine.get(&ek).map_or(&[], Vec::as_slice),
            m_span,
            m_long,
        ) {
            continue;
        }
        taken_stage.entry(sk).or_default().push([lo, hi]);
        taken_mine.entry(ek).or_default().push(m_span);
        // The corners: the stage's stretch's two places and the builder's two, each an existing
        // point where it is an end of the edge, else a new one (shared with a neighbouring strip
        // that has the same place).
        let mut point = |image: &mut CourseImage, ids: [usize; 2], t: f64| -> usize {
            let (a, b) = (metres(image.points[ids[0]]), metres(image.points[ids[1]]));
            let long = maths::hypot(maths::hypot(b[0] - a[0], b[1] - a[1]), b[2] - a[2]);
            // A place within `WELD` of an end of the edge is that end.
            if t <= 0.0 || t * long <= WELD {
                return ids[0];
            }
            if t >= 1.0 || (1.0 - t) * long <= WELD {
                return ids[1];
            }
            let place = lerp(a, b, t);
            *places.entry(key(place)).or_insert_with(|| {
                image
                    .points
                    .push(place.map(|v| (v * f64::from(UNIT)).round() as i32));
                image.points.len() - 1
            })
        };
        let (s_lo, s_hi) = (point(image, s.ends, lo), point(image, s.ends, hi));
        let (m_a, m_b) = (point(image, e.ends, e0), point(image, e.ends, e1));
        // The outline: along the stage's stretch and back along the builder's.
        let mut ring: Vec<usize> = vec![s_lo, s_hi, m_b, m_a];
        ring.dedup();
        if ring.first() == ring.last() && ring.len() > 1 {
            ring.pop();
        }
        if ring.len() < 3 {
            continue;
        }
        // An end of the strip where its two corners lie on one place on the plan (at two heights)
        // is a vertical edge; the game draws a quad as a fan of triangles and a quad with such an
        // end projects as a bow-tie, half of it wound the wrong way and left undrawn. Such a strip
        // is laid as two faces: the flat triangle and the upright one under the vertical edge.
        let upright_end = |a: usize, b: usize| {
            let (p, q) = (at_image(image, a), at_image(image, b));
            maths::hypot(p[0] - q[0], p[2] - q[2]) < CLOSE
        };
        let pieces: Vec<(Vec<usize>, bool)> =
            match (ring.len(), upright_end(s_hi, m_b), upright_end(m_a, s_lo)) {
                (4, true, false) => {
                    vec![(vec![s_lo, s_hi, m_a], false), (vec![s_hi, m_b, m_a], true)]
                }
                (4, false, true) => {
                    vec![(vec![s_lo, s_hi, m_b], false), (vec![m_a, s_lo, m_b], true)]
                }
                _ => vec![(ring, strip.riser)],
            };
        for (ring, riser) in pieces {
            made.faces += usize::from(lay_piece(image, e.face, ring, riser, laid));
        }
    }
    made
}

/// Lays one face of a strip, the outline `ring` (three or four corners) made like face `template`.
/// A `riser` stands upright and the car does not drive on it. A piece with the corners of a face in
/// `laid` is not laid again; the others are added to it. Whether a face was laid.
fn lay_piece(
    image: &mut CourseImage,
    template: usize,
    mut ring: Vec<usize>,
    riser: bool,
    laid: &mut HashSet<Vec<[i32; 3]>>,
) -> bool {
    if ring.len() < 3 {
        return false;
    }
    // The face looks up, as the builder's land does.
    let corners: Vec<Metres> = ring.iter().map(|&id| at_image(image, id)).collect();
    if !faces_up(&corners) {
        ring.reverse();
    }
    let mut face = image.faces[template];
    // The builder's face as the template: its picture and switches; the corners are the strip's,
    // a triangle's fourth corner the third.
    let order: Vec<usize> = if ring.len() == 4 {
        vec![ring[0], ring[1], ring[3], ring[2]]
    } else {
        vec![ring[0], ring[1], ring[2], ring[2]]
    };
    let stands = stands_up(
        &order
            .iter()
            .map(|&id| at_image(image, id))
            .collect::<Vec<_>>(),
    );
    for (k, id) in order.into_iter().enumerate() {
        set_dword(&mut face, 4 + 4 * k, id as u32);
    }
    face[0x18..0x20].fill(0);
    face[0x30..0x40].fill(0);
    if !laid.insert(twins::corners_of(image, &face)) {
        return false;
    }
    // A strip with a triangle that stands upright is seen from the side the slit is seen from,
    // whichever that is: it is drawn from both.
    if stands {
        make_two_sided(&mut face);
    }
    if riser {
        let bits = switches(&face) | inspect::NOT_DRIVEN_ON;
        face[2..4].copy_from_slice(&bits.to_le_bytes());
    }
    image.faces.push(face);
    true
}

/// Makes `face` drawn from both sides, its back lit as its front.
fn make_two_sided(face: &mut FaceBytes) {
    face[0] |= TWO_SIDED_KIND;
    face.copy_within(0x14..0x18, 0x28);
}

/// Whether one of the two triangles the game draws of a face with these four corners (0, 1, 2 and
/// 3, 2, 1) stands upright: a strip between edges of different heights that lie on one place on
/// the plan is all upright, one between edges that meet at a corner only partly.
fn stands_up(corners: &[Metres]) -> bool {
    [[0, 1, 2], [3, 2, 1]].iter().any(|t| {
        let (a, b, c) = (corners[t[0]], corners[t[1]], corners[t[2]]);
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let long = maths::hypot(maths::hypot(normal[0], normal[1]), normal[2]);
        long > 0.0 && normal[1].abs() / long < UPRIGHT_BELOW
    })
}

fn at_image(image: &CourseImage, id: usize) -> Metres {
    metres(image.points[id])
}

/// Gives up the builder's points that lie within `WELD` of another point of the course: the faces
/// that used the point use the other (a stage's point, never moved, else the builder's point of the
/// lowest number), so the two are one place. A point is left where giving it up would make two
/// corners of one face the same point. Only points no stage's face uses are given up. Returns how
/// many were.
pub fn weld_near_points(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> usize {
    // The faces that use each point, and whether a stage's face does.
    let mut users: Vec<Vec<usize>> = vec![Vec::new(); image.points.len()];
    let mut stage_uses = vec![false; image.points.len()];
    for n in 0..image.faces.len() {
        let Some((ids, _, _)) = outline(image, n) else {
            continue;
        };
        for id in ids {
            users[id].push(n);
            if !mine(n) {
                stage_uses[id] = true;
            }
        }
    }
    let cell = |v: f64| (v / WELD).floor() as i64;
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::default();
    for (id, faces) in users.iter().enumerate() {
        if !faces.is_empty() {
            let p = at_image(image, id);
            grid.entry([cell(p[0]), cell(p[1]), cell(p[2])])
                .or_default()
                .push(id);
        }
    }
    // Where each given-up point goes; a point that is not given up goes to itself.
    let mut to: Vec<usize> = (0..image.points.len()).collect();
    let mut given = 0;
    for id in 0..image.points.len() {
        if users[id].is_empty() || stage_uses[id] {
            continue;
        }
        let p = at_image(image, id);
        let c = [cell(p[0]), cell(p[1]), cell(p[2])];
        // The nearest of the points that may take it: a stage's, or a lower builder's.
        let mut best: Option<(f64, usize)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &other in grid
                        .get(&[c[0] + dx, c[1] + dy, c[2] + dz])
                        .into_iter()
                        .flatten()
                    {
                        if other == id || (!stage_uses[other] && other > id) {
                            continue;
                        }
                        let q = at_image(image, other);
                        let d = maths::hypot(maths::hypot(p[0] - q[0], p[1] - q[1]), p[2] - q[2]);
                        if d <= WELD && best.is_none_or(|b| (d, other) < b) {
                            best = Some((d, other));
                        }
                    }
                }
            }
        }
        let Some((_, other)) = best else { continue };
        let root = to[other];
        let squeezes = users[id].iter().any(|&n| {
            (0..4).any(|k| {
                let corner = dword(&image.faces[n], 4 + 4 * k) as usize;
                corner != id && to[corner] == root
            })
        });
        if squeezes {
            continue;
        }
        to[id] = root;
        given += 1;
    }
    for n in 0..image.faces.len() {
        if outline(image, n).is_none() {
            continue;
        }
        for k in 0..4 {
            let id = dword(&image.faces[n], 4 + 4 * k) as usize;
            if to[id] != id {
                set_dword(&mut image.faces[n], 4 + 4 * k, to[id] as u32);
            }
        }
    }
    given
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER};

    fn quad(image: &mut CourseImage, corners: [[f64; 3]; 4]) {
        let unit = f64::from(UNIT);
        let mut face = [0u8; FACE];
        // Land the car does not drive on.
        face[2] = 0x80;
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

    /// The stage's land: x from 0 to 8 and z from 0 to 8, level at height 1; the builder's land west
    /// of it, ending `gap` metres short at height `1 + dy`, over z from `z[0]` to `z[1]`.
    fn scene(gap: f64, dy: f64, z: [f64; 2]) -> CourseImage {
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
        );
        quad(
            &mut image,
            [
                [-8.0 - gap, 1.0 + dy, z[0]],
                [-gap, 1.0 + dy, z[0]],
                [-8.0 - gap, 1.0 + dy, z[1]],
                [-gap, 1.0 + dy, z[1]],
            ],
        );
        image
    }

    fn corners(image: &CourseImage, n: usize) -> Vec<Metres> {
        outline(image, n)
            .unwrap()
            .0
            .iter()
            .map(|&id| metres(image.points[id]))
            .collect()
    }

    #[test]
    fn the_builders_points_under_the_stages_land_are_raised_to_just_under_it() {
        // The stage's land at height 2 over x 0 to 8; the builder's at 1 over x -4 to 4.
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 2.0, 0.0],
                [8.0, 2.0, 0.0],
                [0.0, 2.0, 8.0],
                [8.0, 2.0, 8.0],
            ],
        );
        quad(
            &mut image,
            [
                [-4.0, 1.0, 1.0],
                [4.0, 1.0, 1.0],
                [-4.0, 1.0, 7.0],
                [4.0, 1.0, 7.0],
            ],
        );
        assert_eq!(lay_under_land(&mut image, |n| n == 1), 2);
        let heights: Vec<f64> = corners(&image, 1).iter().map(|c| c[1]).collect();
        // Ring order 0, 1, 3, 2: the two points at x = -4 stay, the two at x = 4 rise.
        assert!((heights[0] - 1.0).abs() < 1e-3 && (heights[3] - 1.0).abs() < 1e-3);
        assert!(
            (heights[1] - (2.0 - UNDER)).abs() < 1e-3 && (heights[2] - (2.0 - UNDER)).abs() < 1e-3
        );
        // Land far under the stage's, or that the car drives on, stays.
        let mut deep = image.clone();
        for point in &mut deep.points[4..8] {
            point[1] = (-3.0 * f64::from(UNIT)) as i32;
        }
        assert_eq!(lay_under_land(&mut deep, |n| n == 1), 0);
        let mut drives = image.clone();
        drives.faces[1][2] = 0;
        for point in &mut drives.points[4..8] {
            point[1] = UNIT;
        }
        assert_eq!(lay_under_land(&mut drives, |n| n == 1), 0);
    }

    #[test]
    fn land_under_the_stages_ends_on_the_edge_of_it_and_land_wholly_under_is_left_out() {
        // The stage's land at height 2 over x 0 to 8, z 0 to 8. The builder's land at height 1.5 in
        // three faces along x: -6 to -2 (outside), -2 to 4 (across the edge), 4 to 7 (under).
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 2.0, 0.0],
                [8.0, 2.0, 0.0],
                [0.0, 2.0, 8.0],
                [8.0, 2.0, 8.0],
            ],
        );
        for (x0, x1) in [(-6.0, -2.0), (-2.0, 4.0), (4.0, 7.0)] {
            quad(
                &mut image,
                [
                    [x0, 1.5, 2.0],
                    [x1, 1.5, 2.0],
                    [x0, 1.5, 6.0],
                    [x1, 1.5, 6.0],
                ],
            );
        }
        let made = |n: usize| n >= 1;
        let trimmed = trim_under_land(&mut image, made);
        assert_eq!(
            trimmed,
            Trimmed {
                faces: 1,
                points: 2
            }
        );
        assert_eq!(image.faces.len(), 3);
        // The face across the edge now ends on it, at the stage's height there.
        let ends: Vec<Metres> = corners(&image, 2);
        let on_edge: Vec<&Metres> = ends.iter().filter(|c| c[0].abs() < 1e-3).collect();
        assert_eq!(on_edge.len(), 2, "{ends:?}");
        assert!(on_edge.iter().all(|c| (c[1] - 2.0).abs() < 1e-3));
        // The face outside is untouched, and the stage's land stays.
        assert!(corners(&image, 1).iter().all(|c| c[0] <= -2.0 + 1e-3));
        assert_eq!(image.points[0], [0, 2 * UNIT, 0]);
    }

    #[test]
    fn a_builders_point_a_hair_from_another_point_is_that_point() {
        // The builder's land meets the stage's with its corners 12 mm off the stage's.
        let mut image = scene(0.012, 0.0, [0.0, 8.0]);
        let stage_point = dword(&image.faces[0], 4) as usize;
        // The builder's corner at x = -gap, z = 0 is its face's corner 1; the stage's at x = 0.
        let before = outline(&image, 1).unwrap().0;
        assert_eq!(weld_near_points(&mut image, |n| n == 1), 2);
        let after = outline(&image, 1).unwrap().0;
        assert_ne!(before, after);
        assert!(after.contains(&stage_point));
        // The stage's own points never move.
        assert_eq!(metres(image.points[stage_point]), [0.0, 1.0, 0.0]);
        // Two points of the builder's a hair apart become one, the lower.
        let mut twins = empty();
        quad(
            &mut twins,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
        );
        quad(
            &mut twins,
            [
                [8.005, 1.0, 0.0],
                [16.0, 1.0, 0.0],
                [8.005, 1.0, 8.0],
                [16.0, 1.0, 8.0],
            ],
        );
        assert_eq!(weld_near_points(&mut twins, |_| true), 2);
        assert_eq!(dword(&twins.faces[1], 4), dword(&twins.faces[0], 8));
    }

    #[test]
    fn a_weld_that_would_fold_a_face_is_left_and_far_points_stay() {
        // A sliver whose two corners are 1 cm apart keeps its four corners.
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [0.01, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [0.01, 1.0, 8.0],
            ],
        );
        assert_eq!(weld_near_points(&mut image, |_| true), 0);
        let mut apart = scene(0.5, 0.0, [0.0, 8.0]);
        assert_eq!(weld_near_points(&mut apart, |n| n == 1), 0);
    }

    #[test]
    fn a_strip_is_laid_across_the_gap_between_the_two_edges() {
        let mut image = scene(2.0, -1.0, [0.0, 8.0]);
        let made = lay_on_land(&mut image, |n| n == 1);
        assert_eq!(made, Stitched { faces: 1 });
        let strip = corners(&image, 2);
        assert_eq!(strip.len(), 4);
        // Two corners are the stage's edge's, two the builder's.
        assert_eq!(strip.iter().filter(|c| c[0].abs() < 1e-3).count(), 2);
        assert_eq!(
            strip.iter().filter(|c| (c[0] + 2.0).abs() < 1e-3).count(),
            2
        );
        assert!(faces_up(&strip));
        // The stage's points and faces stay.
        assert_eq!(image.points[0], [0, UNIT, 0]);
        assert_eq!(image.faces.len(), 3);
    }

    #[test]
    fn no_strip_is_laid_across_a_road_between_the_two_edges() {
        // A gap of 8 m, and a face the car drives on lying in it.
        let mut image = scene(8.0, 0.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut image.clone(), |n| n == 1).faces, 1);
        let unit = f64::from(UNIT);
        let mut road = [0u8; FACE];
        for (k, c) in [
            [-7.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [-7.0, 1.0, 8.0],
            [-1.0, 1.0, 8.0],
        ]
        .iter()
        .enumerate()
        {
            image.points.push([
                (c[0] * unit) as i32,
                (c[1] * unit) as i32,
                (c[2] * unit) as i32,
            ]);
            set_dword(&mut road, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(road);
        lay_on_land(&mut image, |n| n == 1);
        // Any strip laid reaches from the road's edge: none spans from the stage's edge to the
        // builder's.
        for n in 3..image.faces.len() {
            let xs: Vec<f64> = corners(&image, n).iter().map(|c| c[0]).collect();
            let (low, high) = (
                xs.iter().copied().fold(f64::MAX, f64::min),
                xs.iter().copied().fold(f64::MIN, f64::max),
            );
            assert!(high - low < 4.0, "{xs:?}");
        }
    }

    #[test]
    fn no_strip_roofs_over_a_road_that_runs_far_below_the_two_edges() {
        // Two walls' tops 8 m apart, and the lane between them 4 m under them.
        let mut image = scene(8.0, 0.0, [0.0, 8.0]);
        let unit = f64::from(UNIT);
        let mut road = [0u8; FACE];
        for (k, c) in [
            [-8.0, -3.0, 0.0],
            [0.0, -3.0, 0.0],
            [-8.0, -3.0, 8.0],
            [0.0, -3.0, 8.0],
        ]
        .iter()
        .enumerate()
        {
            image.points.push(c.map(|v| (v * unit) as i32));
            set_dword(&mut road, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(road);
        assert_eq!(lay_on_land(&mut image, |n| n == 1).faces, 0);
    }

    #[test]
    fn the_builders_edge_is_met_along_the_stretch_it_runs_beside_the_stages() {
        // The builder's land spans only z 2 to 5 of the stage's edge (0 to 8).
        let mut image = scene(1.0, 0.0, [2.0, 5.0]);
        assert_eq!(lay_on_land(&mut image, |n| n == 1).faces, 1);
        let strip = corners(&image, 2);
        let on_stage: Vec<f64> = strip
            .iter()
            .filter(|c| c[0].abs() < 1e-3)
            .map(|c| c[2])
            .collect();
        assert!(
            on_stage
                .iter()
                .all(|z| (2.0 - z).abs() < 1e-2 || (5.0 - z).abs() < 1e-2),
            "{strip:?}"
        );
    }

    #[test]
    fn land_that_meets_far_off_or_the_other_way_or_the_stages_own_is_left() {
        let mut meets = scene(0.0, 0.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut meets, |n| n == 1), Stitched::default());
        let mut far = scene(20.0, 0.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut far, |n| n == 1), Stitched::default());
        let mut high = scene(2.0, -6.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut high, |n| n == 1), Stitched::default());
        let mut theirs = scene(2.0, -1.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut theirs, |_| false), Stitched::default());
        // Builder's land lying far over the stage's, not beside it.
        let mut over = scene(-5.0, 0.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut over, |n| n == 1), Stitched::default());
    }

    #[test]
    fn land_that_laps_a_little_over_the_stages_and_hangs_above_it_gets_a_strip() {
        // The builder's land reaches 0.5 m over the stage's and its edge lies 0.9 m above: a crack
        // to see through, closed by a strip along the two edges.
        let mut lapped = scene(-0.5, 0.9, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut lapped, |n| n == 1).faces, 1);
        let mut deep = scene(-0.5, 0.0, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut deep, |n| n == 1).faces, 1);
    }

    #[test]
    fn edges_on_one_place_at_two_heights_get_an_upright_strip_seen_from_both_sides() {
        // The builder's edge lies on the stage's, 0.7 m above it: the sky shows through between.
        let mut image = scene(0.0, 0.7, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut image, |n| n == 1).faces, 1);
        let strip = image.faces[2];
        assert!(strip[0] & TWO_SIDED_KIND != 0, "seen from both sides");
        assert!(
            switches(&strip) & inspect::NOT_DRIVEN_ON != 0,
            "not driven on"
        );
        assert!(
            corners(&image, 2).iter().all(|c| c[0].abs() < 1e-3),
            "upright, on the edge"
        );
        // The strip is laid once: laying again meets the same open edges (an upright strip covers
        // none) and lays nothing on the strip it has, so no two faces are twins.
        assert_eq!(lay_on_land(&mut image, |n| n == 1), Stitched::default());
        assert!(twins::groups(&image).is_empty());
        // Edges at one place and one height are one seam: nothing to lay.
        let mut level = scene(0.0, 0.05, [0.0, 8.0]);
        assert_eq!(lay_on_land(&mut level, |n| n == 1), Stitched::default());
    }

    #[test]
    fn a_strip_with_one_upright_end_is_two_faces_a_flat_one_and_an_upright_one() {
        // The builder's edge runs from the stage's (0.7 m above it) at z = 0 to 2 m west at z = 8:
        // laid as one quad it would project as a bow-tie, half of it wound the wrong way.
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
        );
        quad(
            &mut image,
            [
                [-8.0, 1.7, 0.0],
                [0.0, 1.7, 0.0],
                [-10.0, 1.7, 8.0],
                [-2.0, 1.7, 8.0],
            ],
        );
        assert_eq!(lay_on_land(&mut image, |n| n == 1).faces, 2);
        let (flat, upright) = (image.faces[2], image.faces[3]);
        assert_eq!(corners(&image, 2).len(), 3);
        assert_eq!(corners(&image, 3).len(), 3);
        assert!(flat[0] & TWO_SIDED_KIND == 0 && upright[0] & TWO_SIDED_KIND != 0);
        assert!(faces_up(&corners(&image, 2)), "the flat one looks up");
    }
}
