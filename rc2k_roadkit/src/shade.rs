//! Shade that has lost its wall. A stage's land is darkened at its corners beside its tree wall (the
//! wall's shadow). Where the road is joined the stage's walls are cut off and the road's stand
//! elsewhere, so a stage's land near the join may keep dark corners with no wall beside them: a
//! band of shadow across open land. Those corners are given the light of the brightest corner of
//! their face; shade within `WALL_NEAR` metres of a wall's foot stays. Only the stages' land that
//! lies within `NEAR_ROAD` metres of the road's walls is looked at.
//!
//! The other way round, the builder's land at the foot of any tree wall of the course is shaded
//! as the stages' land is at theirs (`shade_feet`).

use super::course::{CourseImage, UNIT, dword, is_geometry, set_dword, set_second_opacity};
use super::inspect::{self, UPRIGHT_BELOW};
use super::maths;
use crate::cheap::Map as HashMap;

/// The light below which a corner is shaded.
const SHADED_BELOW: u8 = 0x80;
/// How near, on the plan and in metres, a wall's foot is for a shaded corner to be its shadow.
pub const WALL_NEAR: f64 = 3.5;
/// How near the road's walls, in metres on the plan, the land is looked at.
pub const NEAR_ROAD: f64 = 25.0;
/// The least height, in metres, of an upright face of a wall of trees.
const LEAST_HEIGHT: f64 = 4.0;
/// The side of a cell of the plan feet are kept in, in metres.
const CELL: f64 = 8.0;

type Plan = (f64, f64);

/// A wall's foot on the plan.
#[derive(Clone, Copy)]
struct Foot {
    ends: [Plan; 2],
    mine: bool,
}

fn plan(p: [i32; 3]) -> Plan {
    (
        f64::from(p[0]) / f64::from(UNIT),
        f64::from(p[2]) / f64::from(UNIT),
    )
}

fn cell(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

/// How far, on the plan, `p` is from the segment `foot`.
fn distance(foot: &Foot, p: Plan) -> f64 {
    let [a, b] = foot.ends;
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let long = dx * dx + dz * dz;
    let t = if long < 1e-12 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / long).clamp(0.0, 1.0)
    };
    maths::hypot(p.0 - (a.0 + t * dx), p.1 - (a.1 + t * dz))
}

/// The feet of the tall upright faces of the image, with whether the builder made each.
fn feet(image: &CourseImage, mine: &impl Fn(usize) -> bool) -> Vec<Foot> {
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
        feet.push(Foot {
            ends: [(p[0], p[2]), (q[0], q[2])],
            mine: mine(n),
        });
    }
    feet
}

/// The feet in cells of the plan, each in every cell within `reach` of it.
fn cells_of(feet: &[Foot], reach: f64) -> HashMap<(i32, i32), Vec<usize>> {
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (n, foot) in feet.iter().enumerate() {
        let [a, b] = foot.ends;
        for x in cell(a.0.min(b.0) - reach)..=cell(a.0.max(b.0) + reach) {
            for z in cell(a.1.min(b.1) - reach)..=cell(a.1.max(b.1) + reach) {
                cells.entry((x, z)).or_default().push(n);
            }
        }
    }
    cells
}

/// Gives the shaded corners of the stages' land that lie near the road's walls and have no wall's
/// foot beside them the light of the brightest corner of their face. `mine` says which faces the
/// builder made. Returns how many corners were lightened.
pub fn lighten_orphans(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> usize {
    let feet = feet(image, &mine);
    let cells = cells_of(&feet, NEAR_ROAD.max(WALL_NEAR));
    let near = |p: Plan, builder_only: bool, within: f64| -> bool {
        cells.get(&(cell(p.0), cell(p.1))).is_some_and(|list| {
            list.iter()
                .any(|&n| (!builder_only || feet[n].mine) && distance(&feet[n], p) <= within)
        })
    };
    let mut lightened = 0;
    for n in 0..image.faces.len() {
        if mine(n) || !is_geometry(&image.faces[n]) {
            continue;
        }
        let face = image.faces[n];
        let shaded: Vec<usize> = (0..4).filter(|&k| face[0x14 + k] < SHADED_BELOW).collect();
        if shaded.is_empty() {
            continue;
        }
        let Some(info) = inspect::describe(image, &[], n) else {
            continue;
        };
        if info.flatness.is_none_or(|f| f < UPRIGHT_BELOW) {
            continue;
        }
        let brightest = (0..4).map(|k| face[0x14 + k]).max().unwrap_or(0xFF);
        for k in shaded {
            let id = dword(&face, 4 + 4 * k) as usize;
            if id >= image.points.len() {
                continue;
            }
            let p = plan(image.points[id]);
            if near(p, true, NEAR_ROAD) && !near(p, false, WALL_NEAR) {
                let two_sided = face[0x28..0x2C].iter().any(|&b| b != 0);
                image.faces[n][0x14 + k] = brightest;
                if two_sided {
                    image.faces[n][0x28 + k] = brightest;
                }
                lightened += 1;
            }
        }
    }
    lightened
}

/// How near a wall's foot, on the plan and in metres, a land corner stands on it.
pub const AT_FOOT: f64 = 0.3;
/// The most a corner's height may differ, in metres, from the foot's for the corner to stand on it
/// (land a level above or below is another level, not the wall's).
const SAME_LEVEL: f64 = 1.5;
/// The side of a cell of the plan the stages' shade samples are kept in, in metres.
const SAMPLE_CELL: f64 = 64.0;
/// How many rings of cells round a corner the stages' shade is looked for in.
const SAMPLE_RINGS: i32 = 3;
/// How many samples of the stages' shade are enough to read the foot's light from.
const ENOUGH_SAMPLES: usize = 8;
/// Where in the distribution (least first) of the stages' light at their walls' feet the foot's
/// light is taken: in the dark part, which most of the stages' feet are.
const FOOT_DRAW: f64 = 0.35;

/// What shading the feet of the walls did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shaded {
    /// The land corners darkened.
    pub corners: usize,
    /// The land corners at a foot that were left because the course has no dark corner at any foot to say
    /// how dark a foot is.
    pub unmeasured: usize,
    /// The land faces a wall's foot crossed with no corner near it, cut along the foot.
    pub split_faces: usize,
}

/// An edge in metres: two ends.
type Edge = [[f64; 3]; 2];

/// A wall's foot in metres.
struct Foot3 {
    ends: Edge,
}

/// The feet of the tall upright faces of tree walls (and solid walls); the lowest edge of a face
/// that stands on another's top is no foot.
fn tree_feet(image: &CourseImage) -> Vec<Foot3> {
    // Each face's lowest edge and the edge above it.
    let mut feet: Vec<(Edge, Edge)> = Vec::new();
    for n in 0..image.faces.len() {
        if !is_geometry(&image.faces[n]) {
            continue;
        }
        let Some(info) = inspect::describe(image, &[], n) else {
            continue;
        };
        if info.corners.len() != 4
            || !matches!(info.class, inspect::Class::Fence | inspect::Class::Wall)
            || info.flatness.is_none_or(|f| f >= UPRIGHT_BELOW)
        {
            continue;
        }
        let mut order = [0usize, 1, 2, 3];
        order.sort_by(|&a, &b| info.corners[a][1].total_cmp(&info.corners[b][1]));
        let [p, q, r, s] = order.map(|k| info.corners[k]);
        if r[1] - p[1] < LEAST_HEIGHT {
            continue;
        }
        feet.push(([p, q], [r, s]));
    }
    let key = |p: [f64; 3]| p.map(|v| (v / 0.02).round() as i64);
    let tops: crate::cheap::Set<_> = feet
        .iter()
        .flat_map(|(_, [r, s])| [(key(*r), key(*s)), (key(*s), key(*r))])
        .collect();
    feet.into_iter()
        .filter(|([p, q], _)| !tops.contains(&(key(*p), key(*q))))
        .map(|(ends, _)| Foot3 { ends })
        .collect()
}

/// The foot's point nearest the place on the plan, and the plan distance to it.
fn nearest(foot: &Foot3, p: [f64; 3]) -> ([f64; 3], f64) {
    let [a, b] = foot.ends;
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let long = dx * dx + dz * dz;
    let t = if long < 1e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / long).clamp(0.0, 1.0)
    };
    let at = [a[0] + t * dx, a[1] + t * (b[1] - a[1]), a[2] + t * dz];
    (at, maths::hypot(p[0] - at[0], p[2] - at[2]))
}

/// The feet in cells of the plan, each in every cell within `reach` of it.
fn foot_cells(feet: &[Foot3], reach: f64) -> HashMap<(i32, i32), Vec<usize>> {
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (n, foot) in feet.iter().enumerate() {
        let [a, b] = foot.ends;
        for x in cell(a[0].min(b[0]) - reach)..=cell(a[0].max(b[0]) + reach) {
            for z in cell(a[2].min(b[2]) - reach)..=cell(a[2].max(b[2]) + reach) {
                cells.entry((x, z)).or_default().push(n);
            }
        }
    }
    cells
}

/// Whether the place stands on a foot (within `AT_FOOT` on the plan, `SAME_LEVEL` in height).
fn on_foot(feet: &[Foot3], cells: &HashMap<(i32, i32), Vec<usize>>, p: [f64; 3]) -> bool {
    foot_distance(feet, cells, p).is_some_and(|d| d <= AT_FOOT)
}

/// How far, on the plan, the nearest foot at the place's level is, where within the cells' reach.
fn foot_distance(
    feet: &[Foot3],
    cells: &HashMap<(i32, i32), Vec<usize>>,
    p: [f64; 3],
) -> Option<f64> {
    cells
        .get(&(cell(p[0]), cell(p[2])))?
        .iter()
        .filter_map(|&n| {
            let (at, plan) = nearest(&feet[n], p);
            ((at[1] - p[1]).abs() <= SAME_LEVEL).then_some(plan)
        })
        .min_by(f64::total_cmp)
}

/// Land faces: flat faces of the ground or of the scenery (the floor behind a wall) with their
/// corners in metres.
fn land_corners(image: &CourseImage, n: usize) -> Option<Vec<[f64; 3]>> {
    let info = inspect::describe(image, &[], n)?;
    (matches!(info.class, inspect::Class::Ground | inspect::Class::Scenery)
        && info.flatness.is_some_and(|f| f >= UPRIGHT_BELOW))
    .then_some(info.corners)
}

/// The shade at the course's walls' feet near a place: the `FOOT_DRAW` of the lights of the dark
/// land corners (the stages' and the road's own) standing on feet in the cells round it, or of
/// the whole course's where none lie near.
struct Samples {
    cells: HashMap<(i32, i32), Vec<u8>>,
}

impl Samples {
    fn cell_of(p: [f64; 3]) -> (i32, i32) {
        (
            (p[0] / SAMPLE_CELL).floor() as i32,
            (p[2] / SAMPLE_CELL).floor() as i32,
        )
    }

    fn light_at(&self, p: [f64; 3]) -> Option<u8> {
        let (cx, cz) = Self::cell_of(p);
        let mut found: Vec<u8> = Vec::new();
        for ring in 0..=SAMPLE_RINGS {
            found.clear();
            for x in cx - ring..=cx + ring {
                for z in cz - ring..=cz + ring {
                    if let Some(list) = self.cells.get(&(x, z)) {
                        found.extend(list);
                    }
                }
            }
            if found.len() >= ENOUGH_SAMPLES {
                break;
            }
        }
        if found.is_empty() {
            // None near: the course's own dark at its feet, wherever it is.
            found.extend(self.cells.values().flatten());
        }
        if found.is_empty() {
            return None;
        }
        found.sort_unstable();
        Some(found[((found.len() - 1) as f64 * FOOT_DRAW) as usize])
    }
}

/// The least distance from a line, in metres, for a place to lie on one side of it.
const ON_LINE: f64 = 0.02;
/// How wide, in metres, the shade at a wall's foot fades out over: the stages' land is dark at the
/// foot and as bright as the open land by about this far from it.
const FADE_WIDTH: f64 = 4.0;
/// How far a face's farthest corner must lie from a foot, in metres, for the face to be cut at the
/// fade's line: open land that stays lit far beyond the fade. A narrower face (the ground between
/// two tree walls, the strips beside one) is not cut: it is one face whose corners carry the shade,
/// as the stages' own cells do, and the hand edits of a document (by the faces' places) still find
/// it.
const LEAST_CUT_FACE_WIDTH: f64 = 20.0;
/// How far across the foot's line, in metres, a corner of a face may lie (a wall that bends under
/// the face) for the face to be one side's.
const LEAST_BAND: f64 = 1.0;
/// The least width, in metres, of either piece of a cut (twice its area over its longest side): a
/// cut that would leave a sliver is not made.
const LEAST_PIECE_WIDTH: f64 = 1.0;
/// The most cuts a face and its pieces take (a face a few feet cross is cut a few times).
const MOST_CUTS_OF_A_FACE: u8 = 3;
/// The longest side, in metres on the plan, a face may have to be cut: longer ones are the stage's
/// wide ground (a wall that crosses one stands on it, not beside it).
const LONGEST_CUT_FACE: f64 = 60.0;
/// The faces a course held in memory has room for.
const ROOM_FACES: usize = 0x8_0000;
/// The room left free of the cuts: they take no more once the course has this few faces of room
/// left.
const FACES_KEPT_FREE: usize = 0x4000;

/// A corner of a land face as it is cut: its place, its point (a cut makes new ones) and its
/// lights and the opacity of its second picture.
#[derive(Clone, Copy)]
struct Vertex {
    at: [f64; 3],
    point: usize,
    light: u8,
    second_light: u8,
    opacity: u8,
}

fn mix(a: u8, b: u8, t: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8
}

/// Which side of the line through the foot's ends on the plan the place lies: how far (metres,
/// positive on the left of the foot's direction).
fn side(foot: &Foot3, p: [f64; 3]) -> f64 {
    let [a, b] = foot.ends;
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    ((p[0] - a[0]) * dz - (p[2] - a[2]) * dx) / maths::hypot(dx, dz).max(1e-9)
}

/// Whether a sample of the foot lies inside the face's plan (either of its triangles) at the
/// face's height.
fn crosses(foot: &Foot3, corners: &[[f64; 3]]) -> bool {
    let [a, b] = foot.ends;
    let low = corners.iter().map(|c| c[1]).fold(f64::MAX, f64::min) - SAME_LEVEL;
    let high = corners.iter().map(|c| c[1]).fold(f64::MIN, f64::max) + SAME_LEVEL;
    let inside = |p: [f64; 3], t: [[f64; 3]; 3]| {
        let area = |p: [f64; 3], q: [f64; 3], r: [f64; 3]| {
            (p[0] - r[0]) * (q[2] - r[2]) - (q[0] - r[0]) * (p[2] - r[2])
        };
        let d = [
            area(p, t[0], t[1]),
            area(p, t[1], t[2]),
            area(p, t[2], t[0]),
        ];
        !(d.iter().any(|&v| v < 0.0) && d.iter().any(|&v| v > 0.0))
    };
    let steps = maths::hypot(b[0] - a[0], b[2] - a[2]).ceil().max(1.0) as usize;
    (0..=steps).any(|i| {
        let t = i as f64 / steps as f64;
        let p = [
            a[0] + t * (b[0] - a[0]),
            a[1] + t * (b[1] - a[1]),
            a[2] + t * (b[2] - a[2]),
        ];
        let first = [corners[0], corners[1], corners[2]];
        let second = corners.get(3).map(|&d| [d, corners[2], corners[1]]);
        p[1] >= low && p[1] <= high && (inside(p, first) || second.is_some_and(|s| inside(p, s)))
    })
}

/// The pieces a land face's outline (corners in the order round it) is cut into by the line
/// through a foot: the two sides, each at least a triangle, or `None` where the line leaves the
/// face whole or would leave a sliver (`LEAST_PIECE_WIDTH`).
fn cut_ring(
    ring: &[Vertex],
    foot: &Foot3,
    lit: Option<u8>,
    mut new_point: impl FnMut() -> usize,
) -> Option<[Vec<Vertex>; 2]> {
    let sides: Vec<f64> = ring.iter().map(|v| side(foot, v.at)).collect();
    let sign = |s: f64| {
        if s > ON_LINE {
            1
        } else if s < -ON_LINE {
            -1
        } else {
            0
        }
    };
    let mut pieces: [Vec<Vertex>; 2] = [Vec::new(), Vec::new()];
    for i in 0..ring.len() {
        let j = (i + 1) % ring.len();
        let (si, sj) = (sign(sides[i]), sign(sides[j]));
        if si >= 0 {
            pieces[0].push(ring[i]);
        }
        if si <= 0 {
            pieces[1].push(ring[i]);
        }
        if si * sj < 0 {
            let t = sides[i] / (sides[i] - sides[j]);
            let (a, b) = (ring[i], ring[j]);
            let cut = Vertex {
                at: [
                    a.at[0] + (b.at[0] - a.at[0]) * t,
                    a.at[1] + (b.at[1] - a.at[1]) * t,
                    a.at[2] + (b.at[2] - a.at[2]) * t,
                ],
                point: new_point(),
                light: lit.unwrap_or_else(|| mix(a.light, b.light, t)),
                second_light: lit.unwrap_or_else(|| mix(a.second_light, b.second_light, t)),
                opacity: mix(a.opacity, b.opacity, t),
            };
            pieces[0].push(cut);
            pieces[1].push(cut);
        }
    }
    let whole = pieces.iter().all(|p| p.len() >= 3 && !is_sliver(p));
    whole.then_some(pieces)
}

/// Whether a piece (corners in order round it) is a sliver: narrower than `LEAST_PIECE_WIDTH`,
/// its width being twice its area over its longest side.
fn is_sliver(piece: &[Vertex]) -> bool {
    let n = piece.len();
    let mut area = 0.0;
    let mut longest = 0.0f64;
    for i in 0..n {
        let (a, b) = (piece[i].at, piece[(i + 1) % n].at);
        area += a[0] * b[2] - b[0] * a[2];
        longest = longest.max(maths::hypot(b[0] - a[0], b[2] - a[2]));
    }
    area.abs() < LEAST_PIECE_WIDTH * longest
}

/// The line at the fade's width (`FADE_WIDTH`) from a foot, on the side a land face lies on, when
/// the face has a corner on the foot, lies wholly to one side of it, and runs on beyond the fade
/// (by at least `LEAST_CUT_FACE_WIDTH`): the face is cut along it so that the shade has a band to
/// fade over.
fn fade_line(foot: &Foot3, corners: &[[f64; 3]]) -> Option<Edge> {
    let on = |c: &[f64; 3]| {
        let (at, plan) = nearest(foot, *c);
        plan <= AT_FOOT && (at[1] - c[1]).abs() <= SAME_LEVEL
    };
    if !corners.iter().any(on) {
        return None;
    }
    let sides: Vec<f64> = corners.iter().map(|c| side(foot, *c)).collect();
    // The side the land lies on is the farthest corner's; a corner across the foot's line by no
    // more than `LEAST_BAND` (a wall that bends under the face) does not make the face straddle it.
    let away = sides
        .iter()
        .copied()
        .fold(0.0f64, |far, s| if s.abs() > far.abs() { s } else { far });
    if sides.iter().any(|&s| s * away < -LEAST_BAND) {
        return None;
    }
    if away.abs() < LEAST_CUT_FACE_WIDTH {
        return None;
    }
    let [a, b] = foot.ends;
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let long = maths::hypot(dx, dz);
    if long < 1e-9 {
        return None;
    }
    // The foot's normal on the side positive `side` values lie on.
    let shift = (
        dz / long * FADE_WIDTH * away.signum(),
        -dx / long * FADE_WIDTH * away.signum(),
    );
    Some([
        [a[0] + shift.0, a[1], a[2] + shift.1],
        [b[0] + shift.0, b[1], b[2] + shift.1],
    ])
}

/// Cuts the builder's land faces that a tree wall's foot crosses, with no corner within
/// `WALL_NEAR` of the foot, along the foot's line: the cut's corners lie on the foot and take its
/// shade. Returns how many faces were cut.
fn split_crossed(image: &mut CourseImage, mine: &impl Fn(usize) -> bool, feet: &[Foot3]) -> usize {
    let cells = foot_cells(feet, WALL_NEAR);
    let unit = f64::from(UNIT);
    let mut cut = 0;
    let mut n = 0;
    // How many cuts lie behind each face made by cuts.
    let mut depth: HashMap<usize, u8> = HashMap::default();
    // The faces a cut makes are visited too (a piece may be crossed by another foot).
    while n < image.faces.len() {
        let face_n = n;
        n += 1;
        if !mine(face_n) || image.faces.len() + FACES_KEPT_FREE >= ROOM_FACES {
            continue;
        }
        let Some(corners) = land_corners(image, face_n) else {
            continue;
        };
        if depth.get(&face_n).copied().unwrap_or(0) >= MOST_CUTS_OF_A_FACE
            || corners.iter().any(|a| {
                corners
                    .iter()
                    .any(|b| maths::hypot(a[0] - b[0], a[2] - b[2]) > LONGEST_CUT_FACE)
            })
        {
            continue;
        }
        let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for c in &corners {
            x0 = x0.min(c[0]);
            x1 = x1.max(c[0]);
            z0 = z0.min(c[2]);
            z1 = z1.max(c[2]);
        }
        let mut near: Vec<usize> = Vec::new();
        for x in cell(x0)..=cell(x1) {
            for z in cell(z0)..=cell(z1) {
                near.extend(cells.get(&(x, z)).into_iter().flatten());
            }
        }
        near.sort_unstable();
        near.dedup();
        // The line to cut along, and the light its corners are given where they are not the
        // interpolation: a foot that crosses the face, or the line at the fade's width from a foot
        // the face has a corner on, where the face runs on lit beyond it.
        let crossing = near.iter().find(|&&f| {
            crosses(&feet[f], &corners)
                && !corners.iter().any(|c| nearest(&feet[f], *c).1 <= WALL_NEAR)
        });
        let open = (0..corners.len())
            .map(|k| image.faces[face_n][0x14 + k])
            .max()
            .unwrap_or(0xFF);
        let job: Option<(Foot3, Option<u8>)> = if let Some(&f) = crossing {
            Some((Foot3 { ends: feet[f].ends }, None))
        } else {
            near.iter().find_map(|&f| {
                fade_line(&feet[f], &corners).map(|ends| (Foot3 { ends }, Some(open)))
            })
        };
        let Some((line, lit)) = job else {
            continue;
        };
        let face = image.faces[face_n];
        let named: Vec<usize> = (0..corners.len())
            .map(|k| dword(&face, 4 + 4 * k) as usize)
            .collect();
        let vertex = |k: usize| Vertex {
            at: corners[k],
            point: named[k],
            light: face[0x14 + k],
            second_light: face[0x28 + k],
            opacity: face[0x22 + k],
        };
        let order: &[usize] = if corners.len() == 4 {
            &[0, 1, 3, 2]
        } else {
            &[0, 1, 2]
        };
        let ring: Vec<Vertex> = order.iter().map(|&k| vertex(k)).collect();
        let mut made_points: Vec<[i32; 3]> = Vec::new();
        let first = image.points.len();
        let Some(pieces) = cut_ring(&ring, &line, lit, || {
            made_points.push([0; 3]);
            first + made_points.len() - 1
        }) else {
            continue;
        };
        // The cut's points: their places are those of the vertices that name them.
        for piece in &pieces {
            for v in piece {
                if v.point >= first {
                    made_points[v.point - first] = v.at.map(|m| (m * unit).round() as i32);
                }
            }
        }
        image.points.extend(made_points);
        let two_sided = face[0x28..0x2C].iter().any(|&b| b != 0);
        let mut faces: Vec<[Vertex; 4]> = Vec::new();
        for piece in &pieces {
            // A quad as it is drawn (corners 0 1 2 3 run 0, 1, 3, 2 round it); a triangle repeats
            // its third corner; a fifth corner makes a triangle of its own.
            match piece.len() {
                3 => faces.push([piece[0], piece[1], piece[2], piece[2]]),
                4 => faces.push([piece[0], piece[1], piece[3], piece[2]]),
                _ => {
                    faces.push([piece[0], piece[1], piece[3], piece[2]]);
                    faces.push([piece[0], piece[3], piece[4], piece[4]]);
                }
            }
        }
        let behind = depth.get(&face_n).copied().unwrap_or(0) + 1;
        for (i, quad) in faces.iter().enumerate() {
            let mut made = face;
            for (k, v) in quad.iter().enumerate() {
                set_dword(&mut made, 4 + 4 * k, v.point as u32);
                made[0x14 + k] = v.light;
                if two_sided {
                    made[0x28 + k] = v.second_light;
                }
            }
            set_second_opacity(&mut made, quad.map(|v| v.opacity));
            // What the file holds only for the game to work out: the normals.
            made[0x18..0x20].fill(0);
            made[0x30..0x40].fill(0);
            if i == 0 {
                image.faces[face_n] = made;
                depth.insert(face_n, behind);
            } else {
                image.faces.push(made);
                depth.insert(image.faces.len() - 1, behind);
            }
        }
        cut += 1;
        // The first piece is looked at again (another line may cut it; `depth` ends it).
        n = face_n;
    }
    cut
}

/// Places are the same to this many metres (`even_lights`).
const SAME_PLACE: f64 = 0.02;

/// Makes the light of the builder's land the same at every place its faces meet, as the stages'
/// own is (their land is lit corner by corner, and the faces round a corner share its light):
/// each row and band of the builder's takes the light of the stage's face it is styled on, and
/// two beside each other that differ showed the step as a sudden change of the grass's shade.
/// Where a stage's own land has a corner at the place (a joined end's line), the builder's
/// corners there take its light, so a stage that ends in the shade goes on in it and comes
/// out of it over the road's first faces; elsewhere they take the mean of theirs. `mine` says
/// which faces the builder made. Returns how many corners changed.
pub fn even_lights(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> usize {
    let key = |c: [f64; 3]| c.map(|v| (v / SAME_PLACE).round() as i64);
    // By place: the sum and the count of the stages' lights there and of the builder's.
    let mut at: HashMap<[i64; 3], [(u32, u32); 2]> = HashMap::default();
    let mut lands: Vec<(usize, Vec<[f64; 3]>)> = Vec::new();
    for n in 0..image.faces.len() {
        let Some(corners) = land_corners(image, n) else {
            continue;
        };
        let whose = usize::from(mine(n));
        for (k, c) in corners.iter().enumerate() {
            let sums = at.entry(key(*c)).or_default();
            sums[whose].0 += u32::from(image.faces[n][0x14 + k]);
            sums[whose].1 += 1;
        }
        if whose == 1 {
            lands.push((n, corners));
        }
    }
    let mut changed = 0;
    for (n, corners) in lands {
        for (k, c) in corners.iter().enumerate() {
            let [stages, made] = at[&key(*c)];
            let (sum, count) = if stages.1 > 0 { stages } else { made };
            let light = ((f64::from(sum) / f64::from(count)).round()) as u8;
            if image.faces[n][0x14 + k] != light {
                image.faces[n][0x14 + k] = light;
                changed += 1;
            }
        }
    }
    changed
}

/// Darkens the land the builder made at the feet of every tree wall of the course (the stages'
/// kept ones, the road's, the second rows) as the stages' land is darkened at theirs: a land
/// corner that stands on a wall's foot is given the dark light the stages have at their feet near
/// it, where it is lighter. Both sides of the wall, the ground and the floor behind it alike.
/// `mine` says which faces the builder made.
pub fn shade_feet(image: &mut CourseImage, mine: impl Fn(usize) -> bool) -> Shaded {
    let feet = tree_feet(image);
    let split_faces = split_crossed(image, &mine, &feet);
    let cells = foot_cells(&feet, FADE_WIDTH);
    let mut samples = Samples {
        cells: HashMap::default(),
    };
    for n in 0..image.faces.len() {
        let Some(corners) = land_corners(image, n) else {
            continue;
        };
        for (k, c) in corners.iter().enumerate() {
            let light = image.faces[n][0x14 + k];
            if light < SHADED_BELOW && on_foot(&feet, &cells, *c) {
                samples
                    .cells
                    .entry(Samples::cell_of(*c))
                    .or_default()
                    .push(light);
            }
        }
    }
    let mut shaded = Shaded {
        split_faces,
        ..Shaded::default()
    };
    for n in 0..image.faces.len() {
        if !mine(n) {
            continue;
        }
        let Some(corners) = land_corners(image, n) else {
            continue;
        };
        for (k, c) in corners.iter().enumerate() {
            let Some(d) = foot_distance(&feet, &cells, *c).filter(|&d| d < FADE_WIDTH) else {
                continue;
            };
            let light = image.faces[n][0x14 + k];
            // Dark on the foot, fading to the corner's own light at the fade's width.
            let target = |dark: u8, light: u8| -> u8 {
                if d <= AT_FOOT {
                    dark.min(light)
                } else {
                    let (dark, light) = (f64::from(dark), f64::from(light));
                    (dark + (light - dark) * d / FADE_WIDTH).round().min(light) as u8
                }
            };
            let Some(dark) = samples.light_at(*c) else {
                shaded.unmeasured += 1;
                continue;
            };
            let face = &mut image.faces[n];
            let two_sided = face[0x28..0x2C].iter().any(|&b| b != 0);
            let now = target(dark, light);
            if now >= light {
                continue;
            }
            face[0x14 + k] = now;
            if two_sided {
                face[0x28 + k] = target(dark, face[0x28 + k]);
            }
            shaded.corners += 1;
        }
    }
    shaded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER, set_dword};

    fn empty() -> CourseImage {
        CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        }
    }

    #[test]
    fn the_builders_land_is_lit_alike_where_its_faces_meet_and_as_the_stage_at_its_edge() {
        let mut image = empty();
        let square = |x: f64| {
            [
                [x, 0.0, 0.0],
                [x + 8.0, 0.0, 0.0],
                [x, 0.0, 8.0],
                [x + 8.0, 0.0, 8.0],
            ]
        };
        // A stage's dark land, then two of the builder's faces: a light one and a dark one.
        quad(&mut image, square(0.0), [60; 4]);
        quad(&mut image, square(8.0), [200; 4]);
        quad(&mut image, square(16.0), [100; 4]);
        let changed = even_lights(&mut image, |n| n > 0);
        assert_eq!(changed, 6);
        let lights = |n: usize| image.faces[n][0x14..0x18].to_vec();
        assert_eq!(lights(0), [60; 4]);
        // The stage's light at its edge, the mean where the builder's two meet, its own beyond.
        assert_eq!(lights(1), [60, 150, 60, 150]);
        assert_eq!(lights(2), [150, 100, 150, 100]);
    }

    fn quad(image: &mut CourseImage, corners: [[f64; 3]; 4], light: [u8; 4]) {
        let unit = f64::from(UNIT);
        let mut face = [0u8; FACE];
        face[2] = 0x80;
        for (k, c) in corners.iter().enumerate() {
            image.points.push([
                (c[0] * unit) as i32,
                (c[1] * unit) as i32,
                (c[2] * unit) as i32,
            ]);
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
            face[0x14 + k] = light[k];
        }
        image.faces.push(face);
    }

    /// The stage's land over x 0 to 8 and z 0 to 8, dark at the corners at z 8; the builder's
    /// wall (12 m tall) along z 20 from x 0 to 8.
    fn scene(wall_z: f64, wall_mine: bool) -> (CourseImage, impl Fn(usize) -> bool) {
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
            [0xFF, 0xFF, 0x37, 0x37],
        );
        quad(
            &mut image,
            [
                [0.0, 13.0, wall_z],
                [8.0, 13.0, wall_z],
                [0.0, 1.0, wall_z],
                [8.0, 1.0, wall_z],
            ],
            [0xFF; 4],
        );
        (image, move |n: usize| n == 1 && wall_mine)
    }

    #[test]
    fn shade_with_no_wall_beside_it_is_given_the_light_of_the_faces_brightest_corner() {
        let (mut image, mine) = scene(20.0, true);
        assert_eq!(lighten_orphans(&mut image, mine), 2);
        assert_eq!(&image.faces[0][0x14..0x18], &[0xFF; 4]);
    }

    #[test]
    fn shade_beside_a_wall_stays() {
        let (mut image, mine) = scene(10.0, true);
        assert_eq!(lighten_orphans(&mut image, mine), 0);
        assert_eq!(&image.faces[0][0x14..0x18], &[0xFF, 0xFF, 0x37, 0x37]);
    }

    #[test]
    fn land_far_from_the_roads_walls_is_left() {
        let (mut image, _) = scene(80.0, true);
        assert_eq!(lighten_orphans(&mut image, |n| n == 1), 0);
        // Nor does a wall of the stage's make the land near the road's.
        let (mut image, mine) = scene(20.0, false);
        assert_eq!(lighten_orphans(&mut image, mine), 0);
    }

    /// The stage's land over x 0 to 8 and z 0 to 8 and (dark at its foot corners, as the stages
    /// are) beside a wall along z 8; the builder's land over z 8 to 16 behind it, lit; the wall
    /// 12 m tall, a stage's.
    fn walled(land_light: u8) -> CourseImage {
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
            [0xFF, 0xFF, 0x30, 0x30],
        );
        quad(
            &mut image,
            [
                [0.0, 13.0, 8.0],
                [8.0, 13.0, 8.0],
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
            ],
            [0xFF; 4],
        );
        image.faces[1][2] = 0x80;
        image.faces[1][1] = 0x08;
        quad(
            &mut image,
            [
                [0.0, 1.0, 8.0],
                [8.0, 1.0, 8.0],
                [0.0, 1.0, 16.0],
                [8.0, 1.0, 16.0],
            ],
            [land_light, land_light, 0xFF, 0xFF],
        );
        image
    }

    #[test]
    fn land_of_the_builders_at_a_walls_foot_is_given_the_dark_of_the_stages_there() {
        let mut image = walled(0xFF);
        let shaded = shade_feet(&mut image, |n| n == 2);
        assert_eq!(shaded.corners, 2);
        assert_eq!(&image.faces[2][0x14..0x18], &[0x30, 0x30, 0xFF, 0xFF]);
        // The stages' own land is left as it is.
        assert_eq!(&image.faces[0][0x14..0x18], &[0xFF, 0xFF, 0x30, 0x30]);
    }

    #[test]
    fn land_already_darker_than_the_feet_dark_is_left() {
        let mut image = walled(0x10);
        assert_eq!(shade_feet(&mut image, |n| n == 2).corners, 0);
        assert_eq!(&image.faces[2][0x14..0x16], &[0x10, 0x10]);
    }

    #[test]
    fn a_course_with_no_dark_foot_is_left_unshaded_and_says_so() {
        let mut image = walled(0xFF);
        image.faces[0][0x14..0x18].fill(0xFF);
        let shaded = shade_feet(&mut image, |n| n == 2);
        assert_eq!((shaded.corners, shaded.unmeasured), (0, 2));
    }

    /// The builder's land over x 0 to 8 and z 0 to 40, a stage's wall along z 20 from x -2 to 10
    /// (a foot over 3.5 m from every corner of the land).
    fn crossed() -> CourseImage {
        let mut image = empty();
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0, 40.0],
                [8.0, 1.0, 40.0],
            ],
            [0xFF; 4],
        );
        quad(
            &mut image,
            [
                [-2.0, 13.0, 20.0],
                [10.0, 13.0, 20.0],
                [-2.0, 1.0, 20.0],
                [10.0, 1.0, 20.0],
            ],
            [0xFF; 4],
        );
        image.faces[1][2] = 0x80;
        image.faces[1][1] = 0x08;
        // A stage's land beside another stretch of the wall, dark at its foot.
        quad(
            &mut image,
            [
                [-2.0, 1.0, 12.0],
                [10.0, 1.0, 12.0],
                [-2.0, 1.0, 20.0],
                [10.0, 1.0, 20.0],
            ],
            [0xFF, 0xFF, 0x30, 0x30],
        );
        image
    }

    #[test]
    fn land_a_foot_crosses_is_cut_along_it_and_the_cut_takes_the_shade() {
        let mut image = crossed();
        // (The face the cut makes is past the faces the builder had.)
        let shaded = shade_feet(&mut image, |n| n == 0 || n >= 3);
        // The cut along the foot, and the two pieces' cuts at the fade's width.
        assert_eq!(shaded.split_faces, 3);
        assert_eq!(image.faces.len(), 6);
        let dark = (0..image.faces.len())
            .filter(|&n| n != 1 && n != 2)
            .flat_map(|n| {
                let image = &image;
                inspect::describe(image, &[], n)
                    .unwrap()
                    .corners
                    .into_iter()
                    .enumerate()
                    .map(move |(k, c)| (c, image.faces[n][0x14 + k]))
            })
            .filter(|(c, _)| (c[2] - 20.0).abs() < 1e-3)
            .collect::<Vec<_>>();
        assert_eq!(dark.len(), 4);
        assert!(dark.iter().all(|&(_, light)| light == 0x30), "{dark:?}");
    }

    #[test]
    fn land_running_on_beyond_the_fade_is_cut_there_and_lit_beyond_it() {
        let mut image = walled(0xFF);
        // Open land: z 8 to 28 from the foot, as far as a face must run to be cut.
        for p in &mut image.points[10..12] {
            p[2] = 28 * UNIT;
        }
        let shaded = shade_feet(&mut image, |n| n >= 2);
        assert_eq!(shaded.split_faces, 1);
        assert_eq!(image.faces.len(), 4);
        // Beyond the foot (z 8) the land is dark at the foot and lit 4 m on, at z 12.
        let mut at: Vec<(f64, u8)> = Vec::new();
        for n in [2, 3] {
            let info = inspect::describe(&image, &[], n).unwrap();
            for (k, c) in info.corners.iter().enumerate() {
                at.push((c[2], image.faces[n][0x14 + k]));
            }
        }
        assert!(
            at.iter()
                .filter(|c| (c.0 - 8.0).abs() < 1e-3)
                .all(|c| c.1 == 0x30)
        );
        assert!(
            at.iter()
                .filter(|c| (c.0 - 12.0).abs() < 1e-3)
                .all(|c| c.1 == 0xFF)
        );
    }

    #[test]
    fn land_between_walls_narrower_than_the_least_cut_width_stays_one_face() {
        let mut image = walled(0xFF);
        // Ground 19 m deep from the foot (the strip between two rows of walls): one face, its
        // corners carry the shade.
        for p in &mut image.points[10..12] {
            p[2] = 27 * UNIT;
        }
        let shaded = shade_feet(&mut image, |n| n >= 2);
        assert_eq!(shaded.split_faces, 0);
        assert_eq!(image.faces.len(), 3);
    }

    #[test]
    fn a_cut_that_would_leave_a_sliver_is_not_made() {
        // A face whose far side runs 0.2 m past the fade's line: the piece beyond it is a sliver.
        let vertex = |x: f64, z: f64| Vertex {
            at: [x, 1.0, z],
            point: 0,
            light: 0xFF,
            second_light: 0xFF,
            opacity: 0,
        };
        let ring = [
            vertex(0.0, 8.0),
            vertex(8.0, 8.0),
            vertex(8.0, 12.2),
            vertex(0.0, 12.2),
        ];
        let foot = Foot3 {
            ends: [[0.0, 1.0, 12.0], [8.0, 1.0, 12.0]],
        };
        assert!(cut_ring(&ring, &foot, None, || 0).is_none());
    }

    #[test]
    fn land_no_wider_than_the_fade_is_not_cut() {
        let mut image = walled(0xFF);
        // Land over z 8 to 12 only.
        for p in &mut image.points[8..12] {
            p[2] = p[2].min(12 * UNIT);
        }
        assert_eq!(shade_feet(&mut image, |n| n >= 2).split_faces, 0);
        assert_eq!(image.faces.len(), 3);
    }

    #[test]
    fn land_corners_within_the_fade_take_a_share_of_the_dark_by_their_distance() {
        let mut image = walled(0xFF);
        // The builder's land over z 9 to 13 (a metre from the foot to five).
        quad(
            &mut image,
            [
                [0.0, 1.0, 9.0],
                [8.0, 1.0, 9.0],
                [0.0, 1.0, 13.0],
                [8.0, 1.0, 13.0],
            ],
            [0xFF; 4],
        );
        shade_feet(&mut image, |n| n >= 3);
        // 0x30 + (0xFF - 0x30) / 4, rounded; the corners a fade's width away are as they were.
        assert_eq!(&image.faces[3][0x14..0x16], &[0x30 + 52, 0x30 + 52]);
        assert_eq!(&image.faces[3][0x16..0x18], &[0xFF, 0xFF]);
    }
}
