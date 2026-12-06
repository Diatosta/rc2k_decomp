//! How far beyond a stage's route end (or behind its start) the stage's own ground is taken away
//! where a road joins it: the road's ground lies over that place. The reach is `CUT_TO` metres,
//! further where the stage's ground runs on past it (see `reach`).

use super::course::{self, CourseImage};
use super::land::Land;
use super::maths;
use super::profile::{RoutePoint, steepness};

/// The metres of a stage's ground beyond its route's end (or behind its start) that the road's
/// ground replaces: from this far beyond the end, to `CUT_TO` (more where the ground runs on: see
/// `reach`), and this far to each side.
pub const CUT_FROM: f64 = 12.0;
pub const CUT_TO: f64 = 400.0;
pub const CUT_WIDTH: f64 = 150.0;

/// A run of ground beyond `CUT_TO` goes on while the next face is within this many metres of the
/// last: ground with a gap this wide is left.
const RUN_GAP: f64 = 100.0;
/// A face this level or more (see `profile::steepness`) is ground, not something that stands; a
/// face the car can drive on is ground whatever its slope (a bank beside the road).
const LEVEL: f64 = 0.4;
/// The metres beyond a route's end from which the stage's level faces, those wholly beyond it, are
/// taken away.
const LEVEL_CUT_FROM: f64 = 0.0;
/// A level face that reaches no more than this many metres back across the end is taken as wholly
/// beyond it: what is left of it inside would be a sliver, and the rest of it would lie over the
/// road's own ground in the stage's own lights.
const LEVEL_STRADDLE: f64 = 0.5;
/// The metres from the route beyond which the stage's ground, as far as it lies behind a barrier
/// of the stage's own, stays beyond the end like the barrier does: the distances of the barrier
/// each side of the end, looking away from the route (left, right), none where there is no
/// barrier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behind(pub [Option<f64>; 2]);

impl Behind {
    /// No barrier either side.
    pub const NONE: Behind = Behind([None, None]);

    /// Whether a face whose corners lie at `sides` (metres to the left of the line leaving the
    /// end, negative to the right) is wholly behind a barrier.
    fn holds(&self, sides: impl Iterator<Item = f64>) -> bool {
        let sides: Vec<f64> = sides.collect();
        let left = sides.iter().all(|&s| s > 0.0);
        let right = sides.iter().all(|&s| s < 0.0);
        let index = if left {
            0
        } else if right {
            1
        } else {
            return false;
        };
        self.0[index].is_some_and(|d| sides.iter().all(|s| s.abs() >= d))
    }
}

/// The metres kept clear of the stage's own route where the reach is cut short by it.
const ROUTE_BUFFER: f64 = 40.0;

/// The metres beyond the route's end `from` (looking away from `inward`, the route's point a few
/// checkpoints in) that the ground is taken away: `CUT_TO`, or as far as the ground runs on
/// beyond it in the strip `CUT_WIDTH` either side (faces each within `RUN_GAP` of the last),
/// but never up to the route itself where it turns back through the strip.
pub fn reach(
    image: &CourseImage,
    route: &[RoutePoint],
    from: &RoutePoint,
    inward: &RoutePoint,
) -> f64 {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let unit = f64::from(course::UNIT);
    let in_strip = |x: f64, z: f64| {
        let (rx, rz) = (x - from.place.0, z - from.place.1);
        let (ahead, side) = (rx * ox + rz * oz, -rx * oz + rz * ox);
        (side.abs() < CUT_WIDTH).then_some(ahead)
    };
    let mut ahead: Vec<f64> = image
        .faces
        .iter()
        .filter(|f| course::is_geometry(f))
        .filter_map(|f| {
            let p = image.corner(f, 0);
            in_strip(f64::from(p[0]) / unit, f64::from(p[2]) / unit)
        })
        .filter(|&a| a >= CUT_TO)
        .collect();
    ahead.sort_by(f64::total_cmp);
    let mut reach = CUT_TO;
    for a in ahead {
        if a > reach + RUN_GAP {
            break;
        }
        reach = reach.max(a);
    }
    let route_in_strip = route
        .iter()
        .filter_map(|p| in_strip(p.place.0, p.place.1))
        .filter(|&a| a > CUT_FROM)
        .fold(f64::INFINITY, f64::min);
    reach.min(route_in_strip - ROUTE_BUFFER).max(CUT_TO)
}

/// Marks the ground and scenery faces (not the markers) beyond a route's end `from`, looking away
/// from `inward` (the route's point a few checkpoints in): at least `CUT_FROM` metres on (level
/// faces from `LEVEL_CUT_FROM`), within `to` (see `reach`) and `CUT_WIDTH` of the end.
pub fn beyond(
    image: &CourseImage,
    from: &RoutePoint,
    inward: &RoutePoint,
    to: f64,
    behind: Behind,
    gone: &mut [bool],
) {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    for (n, face) in image.faces.iter().enumerate() {
        if !course::is_geometry(face) {
            continue;
        }
        let unit = f64::from(course::UNIT);
        let aheads: Vec<(f64, f64)> = (0..4)
            .map(|k| {
                let p = image.corner(face, k);
                let (rx, rz) = (
                    f64::from(p[0]) / unit - from.place.0,
                    f64::from(p[2]) / unit - from.place.1,
                );
                (rx * ox + rz * oz, -rx * oz + rz * ox)
            })
            .collect();
        let (ahead, side) = aheads[0];
        // The road's own land lies over the stage's level ground from the end on (a face across
        // the end stays: the road's first row starts there). What stands (walls, fences, trees)
        // stays up to `CUT_FROM`, where the road's walls meet it, and a face that reaches past is
        // taken whole.
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        let (from_ahead, tested) = if steepness(&corners) >= LEVEL || course::is_ground(face) {
            // Ground behind the stage's barrier stays as far as what stands on it does: the
            // road's own ground there begins where its barrier does.
            let from_ahead = if behind.holds(aheads.iter().map(|a| a.1)) {
                CUT_FROM
            } else {
                LEVEL_CUT_FROM - LEVEL_STRADDLE
            };
            (
                from_ahead,
                aheads.iter().map(|a| a.0).fold(f64::MAX, f64::min),
            )
        } else {
            (
                CUT_FROM,
                aheads.iter().map(|a| a.0).fold(f64::MIN, f64::max),
            )
        };
        if tested >= from_ahead && ahead < to && side.abs() < CUT_WIDTH {
            gone[n] = true;
        }
    }
}

/// The shortest a face that stands must be to be a wall or a fence (not a kerb), in metres.
const STANDING_LEAST: f64 = 0.5;

/// The stage's faces that stand (walls, fences, trees) and begin beyond a joined end `from`
/// (looking away from `inward`) that the cut left: what the cut leaves of what stands lies up to
/// `CUT_FROM` metres on, where the road's own walls meet it, but where the road turns away
/// from the end's line the road's land does not reach them (see `floating::drop_unsupported`).
pub fn standing_beyond(image: &CourseImage, from: &RoutePoint, inward: &RoutePoint) -> Vec<usize> {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let unit = f64::from(course::UNIT);
    image
        .faces
        .iter()
        .enumerate()
        .filter(|(_, face)| course::is_geometry(face) && !course::is_ground(face))
        .filter(|(_, face)| {
            let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
            if steepness(&corners) >= LEVEL {
                return false;
            }
            let heights = corners.iter().map(|c| f64::from(c[1]) / unit);
            let (low, high) = heights.fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(y), h.max(y)));
            // In the strip across the end, from `CUT_FROM` metres before it (where nothing is cut)
            // to the metres beyond it the cut leaves what stands.
            let frame: Vec<(f64, f64)> = corners
                .iter()
                .map(|c| {
                    let (rx, rz) = (
                        f64::from(c[0]) / unit - from.place.0,
                        f64::from(c[2]) / unit - from.place.1,
                    );
                    (rx * ox + rz * oz, -rx * oz + rz * ox)
                })
                .collect();
            let nearest = frame.iter().map(|f| f.0).fold(f64::MAX, f64::min);
            let farthest = frame.iter().map(|f| f.0).fold(f64::MIN, f64::max);
            let side = frame.iter().map(|f| f.1.abs()).fold(f64::MAX, f64::min);
            high - low >= STANDING_LEAST
                && farthest > 0.0
                && nearest >= -CUT_FROM
                && side < CUT_WIDTH
        })
        .map(|(n, _)| n)
        .collect()
}

/// The quad's edges, as corner pairs (the triangles are 0, 1, 2 and 3, 2, 1).
const EDGES: [(usize, usize); 4] = [(0, 1), (0, 2), (1, 3), (2, 3)];

/// Shortens the level faces of a stage that straddle its route's end `from` (looking away from
/// `inward`) to the end: what the cut leaves of them lies over the road's own ground, in the
/// stage's pictures and lights. A corner beyond the end moves along its shortest edge to a corner
/// short of it, to where that edge crosses the end (a new point: the old one may be shared), the
/// light easing with it. A face with a corner beyond the end that has no corner short of it on an
/// edge is left as it is; a corner beyond whose both neighbours are beyond too takes a moved
/// neighbour's place (what is left is a triangle).
pub fn clip_across(
    image: &mut CourseImage,
    from: &RoutePoint,
    inward: &RoutePoint,
    behind: Behind,
) {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let unit = f64::from(course::UNIT);
    for n in 0..image.faces.len() {
        let face = image.faces[n];
        if !course::is_geometry(&face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(&face, k)).collect();
        if steepness(&corners) < LEVEL && !course::is_ground(&face) {
            continue;
        }
        let ahead: Vec<f64> = corners
            .iter()
            .map(|p| {
                (f64::from(p[0]) / unit - from.place.0) * ox
                    + (f64::from(p[2]) / unit - from.place.1) * oz
            })
            .collect();
        let sides: Vec<f64> = corners
            .iter()
            .map(|p| {
                (f64::from(p[0]) / unit - from.place.0) * -oz
                    + (f64::from(p[2]) / unit - from.place.1) * ox
            })
            .collect();
        let side = sides[0];
        let least = ahead.iter().copied().fold(f64::MAX, f64::min);
        if least >= LEVEL_CUT_FROM - LEVEL_STRADDLE
            || side.abs() >= CUT_WIDTH
            || behind.holds(sides.iter().copied())
        {
            continue;
        }
        // The corners beyond the end and the short corner each moves towards; a beyond corner
        // with no short corner on an edge (all but one corner beyond) takes the place of a beyond
        // neighbour that does move.
        let beyond: Vec<usize> = (0..4).filter(|&k| ahead[k] > 0.0).collect();
        let neighbours = |k: usize| {
            EDGES
                .iter()
                .filter_map(move |&(a, b)| match (a == k, b == k) {
                    (true, _) => Some(b),
                    (_, true) => Some(a),
                    _ => None,
                })
        };
        let mut moves: Vec<(usize, usize)> = Vec::new();
        for &k in &beyond {
            let nearest = neighbours(k)
                .filter(|&other| ahead[other] <= 0.0)
                .min_by(|&a, &b| {
                    let far = |o: usize| {
                        let (p, q) = (corners[k], corners[o]);
                        (0..3)
                            .map(|i| (f64::from(p[i]) - f64::from(q[i])).powi(2))
                            .sum::<f64>()
                    };
                    far(a).total_cmp(&far(b))
                });
            if let Some(other) = nearest {
                moves.push((k, other));
            }
        }
        let joins: Vec<(usize, usize)> = beyond
            .iter()
            .filter(|&&k| !moves.iter().any(|m| m.0 == k))
            .filter_map(|&k| {
                neighbours(k)
                    .find(|&other| moves.iter().any(|m| m.0 == other))
                    .map(|other| (k, other))
            })
            .collect();
        if moves.len() + joins.len() != beyond.len() {
            continue;
        }
        let mut made = face;
        for &(k, other) in &moves {
            let share = ahead[k] / (ahead[k] - ahead[other]);
            let point: [i32; 3] = std::array::from_fn(|i| {
                (f64::from(corners[k][i])
                    + (f64::from(corners[other][i]) - f64::from(corners[k][i])) * share)
                    .round() as i32
            });
            image.points.push(point);
            course::set_dword(&mut made, 4 + 4 * k, (image.points.len() - 1) as u32);
            for at in [0x14, 0x28] {
                let (a, b) = (f64::from(face[at + k]), f64::from(face[at + other]));
                made[at + k] = (a + (b - a) * share).round().clamp(0.0, 255.0) as u8;
            }
        }
        for &(k, with) in &joins {
            let point = course::dword(&made, 4 + 4 * with);
            course::set_dword(&mut made, 4 + 4 * k, point);
            for at in [0x14, 0x28] {
                made[at + k] = made[at + with];
            }
        }
        image.faces[n] = made;
    }
}

/// The metres before a joined end within which a wall of the stage that stands on ground with
/// none behind it gets ground behind it (`backfill`).
const BACKFILL_REACH: f64 = 48.0;
/// The metres of ground laid behind such a wall.
const BACKFILL_WIDTH: f64 = 16.0;
/// A wall must be at least this tall to be backed (a kerb or a bank is not a wall).
const BACKFILL_LEAST_HEIGHT: f64 = 2.0;
/// A wall whose foot runs more along the route than this share across it is not backed: the
/// share of the foot's outward normal that points sideways.
const BACKFILL_ACROSS: f64 = 0.3;
/// The ground behind a wall within this many metres of the wall's foot is "there": no ground is
/// laid.
const BACKFILL_PROBE: f64 = 2.0;
/// A wall's foot stands on ground when the ground, a metre in front of it, is within this many
/// metres of the foot's height.
const BACKFILL_FOOT: f64 = 1.0;

/// Lays ground behind the stage's walls near a joined end `from` (looking away from `inward`):
/// the stage has none beyond its walls, where the walls close in at its end (a gate) the road's
/// own wall begins at the gate's end and goes out, and what lies behind the gate is seen through
/// the opening. Each wall face within `BACKFILL_REACH` metres before the end that stands on the
/// stage's ground with no ground a couple of metres behind it gets a flat strip behind its foot,
/// `BACKFILL_WIDTH` metres wide, in the nearest ground's picture and light. Returns how many
/// faces were laid.
pub fn backfill(image: &mut CourseImage, from: &RoutePoint, inward: &RoutePoint) -> usize {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let unit = f64::from(course::UNIT);
    let metres = |p: [i32; 3]| p.map(|v| f64::from(v) / unit);
    // The frame at the end: metres ahead (out of the stage) and to the left.
    let frame = |p: [f64; 3]| {
        let (rx, rz) = (p[0] - from.place.0, p[2] - from.place.1);
        (rx * ox + rz * oz, -rx * oz + rz * ox)
    };
    let mut land = Land::default();
    let mut grounds: Vec<(usize, [f64; 3])> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !course::is_geometry(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        // Any level face counts as land under or behind a wall (a platform, a pit's floor); only
        // ground the car drives on is a picture for the new ground.
        if steepness(&corners) >= LEVEL {
            land.add_face(&corners);
            if course::is_ground(face) {
                grounds.push((n, metres(corners[0])));
            }
        }
    }
    let mut laid = Vec::new();
    for face in image.faces.iter().filter(|f| course::is_geometry(f)) {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if steepness(&corners) >= LEVEL || course::is_ground(face) {
            continue;
        }
        let p: Vec<[f64; 3]> = corners.iter().map(|&c| metres(c)).collect();
        let ahead: Vec<f64> = p.iter().map(|&q| frame(q).0).collect();
        let (nearest, farthest) = ahead
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &a| (lo.min(a), hi.max(a)));
        if farthest > 0.0 || nearest < -BACKFILL_REACH {
            continue;
        }
        let height = |q: &[f64; 3]| q[1];
        let (lowest, highest) = p.iter().fold((f64::MAX, f64::MIN), |(lo, hi), q| {
            (lo.min(height(q)), hi.max(height(q)))
        });
        if highest - lowest < BACKFILL_LEAST_HEIGHT {
            continue;
        }
        // The foot: the two lowest corners.
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
        let (a, b) = (order[0], order[1]);
        let (edge_x, edge_z) = (p[b][0] - p[a][0], p[b][2] - p[a][2]);
        let edge = maths::hypot(edge_x, edge_z);
        if edge < 1.0 {
            continue;
        }
        let middle = [
            (p[a][0] + p[b][0]) / 2.0,
            (p[a][1] + p[b][1]) / 2.0,
            (p[a][2] + p[b][2]) / 2.0,
        ];
        // The way out from the route: the edge's normal turned to where the distance from the
        // route grows.
        let mut normal = (-edge_z / edge, edge_x / edge);
        let side_of = |x: f64, z: f64| frame([x, 0.0, z]).1;
        if side_of(middle[0] + normal.0, middle[2] + normal.1).abs()
            < side_of(middle[0], middle[2]).abs()
        {
            normal = (-normal.0, -normal.1);
        }
        let toward = (normal.0 * -oz + normal.1 * ox).abs();
        if toward < BACKFILL_ACROSS {
            continue;
        }
        let on = land
            .top(middle[0] - normal.0, middle[2] - normal.1)
            .is_some_and(|y| (y - middle[1]).abs() <= BACKFILL_FOOT);
        let behind = land
            .top(
                middle[0] + normal.0 * BACKFILL_PROBE,
                middle[2] + normal.1 * BACKFILL_PROBE,
            )
            .is_some();
        if !on || behind {
            continue;
        }
        laid.push((p[a], p[b], normal, middle));
    }
    let mut count = 0;
    for (a, b, normal, middle) in laid {
        let Some(&(template, _)) = grounds.iter().min_by(|x, y| {
            let far =
                |g: &(usize, [f64; 3])| (g.1[0] - middle[0]).powi(2) + (g.1[2] - middle[2]).powi(2);
            far(x).total_cmp(&far(y))
        }) else {
            continue;
        };
        let out = |q: [f64; 3]| {
            [
                q[0] + normal.0 * BACKFILL_WIDTH,
                q[1],
                q[2] + normal.1 * BACKFILL_WIDTH,
            ]
        };
        lay_ground(image, template, [a, b, out(a), out(b)]);
        count += 1;
    }
    count
}

/// Lays a face of the ground face `template`'s picture and light over `corners` (metres, in the
/// order of two along an edge, then the two beyond): turned to the side the template has up.
fn lay_ground(image: &mut CourseImage, template: usize, mut corners: [[f64; 3]; 4]) {
    let unit = f64::from(course::UNIT);
    let template = image.faces[template];
    let up = |c: &[[f64; 3]; 4]| {
        let (u, v) = (
            [c[1][0] - c[0][0], c[1][2] - c[0][2]],
            [c[2][0] - c[0][0], c[2][2] - c[0][2]],
        );
        u[1] * v[0] - u[0] * v[1]
    };
    let template_corners: [[f64; 3]; 4] =
        std::array::from_fn(|k| image.corner(&template, k).map(|v| f64::from(v) / unit));
    if up(&corners) * up(&template_corners) < 0.0 {
        corners = [corners[1], corners[0], corners[3], corners[2]];
    }
    let mut made = template;
    for (k, c) in corners.iter().enumerate() {
        image.points.push(c.map(|v| (v * unit).round() as i32));
        course::set_dword(&mut made, 4 + 4 * k, (image.points.len() - 1) as u32);
    }
    // What the file holds only for the game to work out: the normals.
    made[0x18..0x20].fill(0);
    made[0x30..0x40].fill(0);
    let mean = |at: usize| ((0..4).map(|k| u32::from(template[at + k])).sum::<u32>() / 4) as u8;
    made[0x14..0x18].fill(mean(0x14));
    if made[0x28..0x2C].iter().any(|&l| l != 0) {
        made[0x28..0x2C].fill(mean(0x28));
    }
    image.faces.push(made);
}

/// The metres before a joined end within which gaps in the stage's ground are filled (`fill_voids`).
const VOID_REACH: f64 = 48.0;
/// The metres either side of the route the gaps are looked for within.
const VOID_SIDE: f64 = 64.0;
/// A gap wider than this across, between ground and what stands or lies beyond it, is left.
const VOID_WIDEST: usize = 16;
/// A gap is filled only where the ground and what bounds it beyond are within this many metres of
/// height.
const VOID_STEP: f64 = 6.0;

/// A cell of the plan around a joined end: the highest level ground over it and the lowest height
/// of anything else standing or lying there.
#[derive(Clone, Copy, Default)]
struct Cell {
    ground: Option<f64>,
    other: Option<f64>,
}

impl Cell {
    fn covered(&self) -> bool {
        self.ground.is_some() || self.other.is_some()
    }

    fn height(&self) -> Option<f64> {
        self.ground.or(self.other)
    }
}

/// The barycentric weights of `(x, z)` in the triangle `t` (`(across, ahead)` plan places), where
/// it lies inside.
fn inside(t: &[[f64; 2]; 3], x: f64, z: f64) -> Option<[f64; 3]> {
    let d = (t[1][1] - t[2][1]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][1] - t[2][1]);
    if d.abs() < 1e-9 {
        return None;
    }
    let l0 = ((t[1][1] - t[2][1]) * (x - t[2][0]) + (t[2][0] - t[1][0]) * (z - t[2][1])) / d;
    let l1 = ((t[2][1] - t[0][1]) * (x - t[2][0]) + (t[0][0] - t[2][0]) * (z - t[2][1])) / d;
    let l2 = 1.0 - l0 - l1;
    (l0 >= 0.0 && l1 >= 0.0 && l2 >= 0.0).then_some([l0, l1, l2])
}

/// Fills the gaps in the stage's ground before a joined end `from` (looking away from `inward`),
/// where the ground meets a wall or a bank's other ground across a hole in the plan (the gate's
/// wall on a bank, with nothing under or behind it, shows what lies beyond once the route runs
/// on): within `VOID_REACH` metres before the end and `VOID_SIDE` either side, in each metre of
/// the way along, a run of at most `VOID_WIDEST` metres across with ground or a wall's foot on its route side and
/// on its far side (heights within `VOID_STEP`) is laid with ground between
/// the two heights, in the nearest ground's picture and light. Returns how many faces were laid.
pub fn fill_voids(image: &mut CourseImage, from: &RoutePoint, inward: &RoutePoint) -> usize {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let unit = f64::from(course::UNIT);
    // Metres across (to the left) and ahead of the end, and the plan place of such a pair.
    let frame = |p: [f64; 3]| {
        let (rx, rz) = (p[0] - from.place.0, p[2] - from.place.1);
        [-rx * oz + rz * ox, rx * ox + rz * oz]
    };
    let world = |across: f64, ahead: f64| {
        (
            from.place.0 + ahead * ox - across * oz,
            from.place.1 + ahead * oz + across * ox,
        )
    };
    let rows = VOID_REACH as usize;
    let columns = (2.0 * VOID_SIDE) as usize;
    let mut cells = vec![Cell::default(); rows * columns];
    let cell_at = |across: f64, ahead: f64| -> Option<usize> {
        let (i, j) = (ahead + VOID_REACH, across + VOID_SIDE);
        (i >= 0.0 && j >= 0.0 && (i as usize) < rows && (j as usize) < columns)
            .then(|| i as usize * columns + j as usize)
    };
    let mut grounds: Vec<(usize, [f64; 3])> = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !course::is_geometry(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        let p: Vec<[f64; 3]> = corners
            .iter()
            .map(|&c| c.map(|v| f64::from(v) / unit))
            .collect();
        let plan: Vec<[f64; 2]> = p.iter().map(|&q| frame(q)).collect();
        let outside = plan
            .iter()
            .all(|q| q[0].abs() > VOID_SIDE + 8.0 || q[1] < -VOID_REACH - 8.0 || q[1] > 8.0);
        if outside {
            continue;
        }
        let level = steepness(&corners) >= LEVEL;
        if level {
            grounds.push((n, p[0]));
        }
        for t in [[0, 1, 2], [3, 2, 1]] {
            let tri = [plan[t[0]], plan[t[1]], plan[t[2]]];
            let (x0, x1) = (
                tri.iter().fold(f64::MAX, |m, q| m.min(q[0])),
                tri.iter().fold(f64::MIN, |m, q| m.max(q[0])),
            );
            let (z0, z1) = (
                tri.iter().fold(f64::MAX, |m, q| m.min(q[1])),
                tri.iter().fold(f64::MIN, |m, q| m.max(q[1])),
            );
            // Only the window's cells are looked at.
            let (x0, x1) = (x0.max(-VOID_SIDE), x1.min(VOID_SIDE));
            let (z0, z1) = (z0.max(-VOID_REACH), z1.min(0.0));
            let mut across = (x0 - 0.5).floor() + 0.5;
            while across <= x1 + 0.5 {
                let mut ahead = (z0 - 0.5).floor() + 0.5;
                while ahead <= z1 + 0.5 {
                    if let (Some(w), Some(at)) =
                        (inside(&tri, across, ahead), cell_at(across, ahead))
                    {
                        let y = w[0] * p[t[0]][1] + w[1] * p[t[1]][1] + w[2] * p[t[2]][1];
                        let cell = &mut cells[at];
                        if level {
                            cell.ground = Some(cell.ground.map_or(y, |g| g.max(y)));
                        } else {
                            cell.other = Some(cell.other.map_or(y, |g| g.min(y)));
                        }
                    }
                    ahead += 1.0;
                }
                across += 1.0;
            }
        }
        // What stands upright covers no plan: its foot's cells are marked.
        if !level && !course::is_ground(face) {
            let mut order = [0, 1, 2, 3];
            order.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
            let (a, b) = (p[order[0]], p[order[1]]);
            let steps = (maths::hypot(b[0] - a[0], b[2] - a[2]) * 2.0)
                .ceil()
                .max(1.0) as usize;
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                let q = [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ];
                let [across, ahead] = frame(q);
                if let Some(at) = cell_at(across, ahead) {
                    let cell = &mut cells[at];
                    cell.other = Some(cell.other.map_or(q[1], |g| g.min(q[1])));
                }
            }
        }
    }
    // The runs of each row, each side: (nearer edge across, its height, farther edge, its height).
    type Run = [f64; 4];
    let mut runs: Vec<Vec<Run>> = vec![Vec::new(); rows];
    for (i, row_runs) in runs.iter_mut().enumerate() {
        for sign in [1i32, -1] {
            let mut last: Option<(usize, f64)> = None;
            let mut gap_from: Option<(usize, f64)> = None;
            for k in 0..columns / 2 {
                let j = if sign > 0 {
                    columns / 2 + k
                } else {
                    columns / 2 - 1 - k
                };
                let cell = cells[i * columns + j];
                match (cell.covered(), gap_from) {
                    (true, Some((start, y0))) => {
                        let width = k - start;
                        let y1 = cell.height().unwrap_or(y0);
                        if (1..=VOID_WIDEST).contains(&width) && (y1 - y0).abs() <= VOID_STEP {
                            let edge = |n: usize| f64::from(sign) * n as f64;
                            row_runs.push([edge(start), y0, edge(k), y1]);
                        }
                        gap_from = None;
                        last = cell.height().map(|g| (k, g));
                    }
                    (true, None) => last = cell.height().map(|g| (k, g)),
                    (false, None) => {
                        // A gap begins after ground on the route side.
                        gap_from = last.map(|(_, y)| (k, y));
                    }
                    (false, Some(_)) => {}
                }
            }
        }
    }
    // Each run of a row that goes on in the next row's runs, row after row, is one gap: its edges
    // are followed by the faces that fill it.
    let mut used: Vec<Vec<bool>> = runs.iter().map(|r| vec![false; r.len()]).collect();
    let mut count = 0;
    for i in 0..rows - 1 {
        for ai in 0..runs[i].len() {
            if std::mem::replace(&mut used[i][ai], true) {
                continue;
            }
            let at = |row: usize, run: Run| {
                let ahead = row as f64 - VOID_REACH;
                ([run[0], ahead, run[1]], [run[2], ahead, run[3]])
            };
            let mut run = runs[i][ai];
            let (first_near, first_far) = at(i, run);
            let (mut near, mut far) = (vec![first_near], vec![first_far]);
            let mut row = i;
            while row + 1 < rows {
                // The run of the next row on the same side that overlaps this one, and does not
                // lie far from it across.
                let next = runs[row + 1].iter().enumerate().find(|&(bi, b)| {
                    !used[row + 1][bi]
                        && run[0].signum() == b[0].signum()
                        && run[0].min(run[2]).max(b[0].min(b[2]))
                            < run[0].max(run[2]).min(b[0].max(b[2]))
                        && (run[0] - b[0]).abs() <= VOID_EDGE_JUMP
                        && (run[2] - b[2]).abs() <= VOID_EDGE_JUMP
                });
                let Some((bi, &b)) = next else { break };
                used[row + 1][bi] = true;
                row += 1;
                let (n, f) = at(row, b);
                near.push(n);
                far.push(f);
                run = b;
            }
            if near.len() < 2 {
                continue;
            }
            let (near, far) = (
                simplified(&near, VOID_EDGE_TOLERANCE),
                simplified(&far, VOID_EDGE_TOLERANCE),
            );
            for quad in zipped(&near, &far) {
                let corners = quad.map(|[across, ahead, y]| {
                    let (x, z) = world(across, ahead);
                    [x, y, z]
                });
                let middle = corners[0];
                let Some(&(template, _)) = grounds.iter().min_by(|x, y| {
                    let far = |g: &(usize, [f64; 3])| {
                        (g.1[0] - middle[0]).powi(2) + (g.1[2] - middle[2]).powi(2)
                    };
                    far(x).total_cmp(&far(y))
                }) else {
                    continue;
                };
                lay_ground(image, template, corners);
                count += 1;
            }
        }
    }
    count
}

/// How far across (metres) the edge of a gap may move from one metre of the way along to the next
/// for the two to be the one gap.
const VOID_EDGE_JUMP: f64 = 3.0;
/// How far (metres) a gap's edge, read off the plan's metre cells, may lie from the straight line
/// that replaces a stretch of it: the cells' edges zigzag by about half a metre round the real
/// edge, which is straight.
const VOID_EDGE_TOLERANCE: f64 = 0.75;

/// A place on the edge of a gap: metres across, metres ahead and the height.
type EdgePlace = [f64; 3];

fn gap_distance(a: EdgePlace, b: EdgePlace) -> f64 {
    maths::hypot(maths::hypot(a[0] - b[0], a[1] - b[1]), a[2] - b[2])
}

/// `line` with the places that lie within `tolerance` of the straight run between the kept ones
/// left out (the ends stay).
fn simplified(line: &[EdgePlace], tolerance: f64) -> Vec<EdgePlace> {
    let mut keep = vec![false; line.len()];
    keep[0] = true;
    keep[line.len() - 1] = true;
    let mut spans = vec![(0, line.len() - 1)];
    while let Some((lo, hi)) = spans.pop() {
        let (a, b) = (line[lo], line[hi]);
        let length = gap_distance(a, b).max(1e-9);
        let far = (lo + 1..hi)
            .map(|k| {
                // The distance from the run's line (not its ends: it is a polyline's chord).
                let p = line[k];
                let t =
                    (0..3).map(|c| (p[c] - a[c]) * (b[c] - a[c])).sum::<f64>() / (length * length);
                let t = t.clamp(0.0, 1.0);
                let on: EdgePlace = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t);
                (gap_distance(p, on), k)
            })
            .max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((_, k)) = far.filter(|&(d, _)| d > tolerance) {
            keep[k] = true;
            spans.push((lo, k));
            spans.push((k, hi));
        }
    }
    line.iter()
        .zip(keep)
        .filter_map(|(&p, kept)| kept.then_some(p))
        .collect()
}

/// The place at `share` (0 up to 1) of the way along `line`'s length, and the shares of its places.
fn along_line(line: &[EdgePlace], share: f64, shares: &[f64]) -> EdgePlace {
    let k = (1..shares.len() - 1)
        .find(|&k| shares[k] >= share)
        .unwrap_or(shares.len() - 1);
    let (s0, s1) = (shares[k - 1], shares[k]);
    let t = if s1 > s0 {
        ((share - s0) / (s1 - s0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    std::array::from_fn(|c| line[k - 1][c] + (line[k][c] - line[k - 1][c]) * t)
}

/// The shares (0 up to 1) of a line's places along its length.
fn line_shares(line: &[EdgePlace]) -> Vec<f64> {
    let mut at = vec![0.0];
    for w in line.windows(2) {
        at.push(at[at.len() - 1] + gap_distance(w[0], w[1]));
    }
    let total = at[at.len() - 1].max(1e-9);
    at.iter().map(|d| d / total).collect()
}

/// The quads between two edges of a gap that follow both: the places of each edge are paired with
/// the other's by the share of the length along each, so the edges need not run parallel, nor
/// have their places at the same shares. Each quad is (near, far, near, far) at the share it
/// begins and the share it ends.
fn zipped(near: &[EdgePlace], far: &[EdgePlace]) -> Vec<[EdgePlace; 4]> {
    let (near_at, far_at) = (line_shares(near), line_shares(far));
    let mut shares: Vec<f64> = near_at.iter().chain(&far_at).copied().collect();
    shares.sort_by(f64::total_cmp);
    shares.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    shares
        .windows(2)
        .map(|w| {
            [
                along_line(near, w[0], &near_at),
                along_line(far, w[0], &far_at),
                along_line(near, w[1], &near_at),
                along_line(far, w[1], &far_at),
            ]
        })
        .collect()
}

/// A wall's foot must hang at least this far above the ground under it to get a skirt.
const SKIRT_LEAST: f64 = 0.25;
/// A skirt reaches no further down than this: ground lower than that is not under the wall.
const SKIRT_MOST: f64 = 3.0;

/// The corner that shares an edge of the quad with `k` and is not `other`.
fn partner(k: usize, other: usize) -> Option<usize> {
    EDGES.iter().find_map(|&(a, b)| match (a == k, b == k) {
        (true, _) if b != other => Some(b),
        (_, true) if a != other => Some(a),
        _ => None,
    })
}

/// Hangs a skirt under the foot of each wall of the stage within `BACKFILL_REACH` metres before a
/// joined end `from` (looking away from `inward`), or up to `CUT_FROM` beyond it, whose foot
/// stands above the stage's ground under it (a gate's wall on a bank): the skirt is a copy of the
/// wall's own face turned into a strip from the foot down to the ground, so that nothing shows
/// under the wall. A wall over no ground gets none. Returns how many were laid.
pub fn skirt_walls(image: &mut CourseImage, from: &RoutePoint, inward: &RoutePoint) -> usize {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let unit = f64::from(course::UNIT);
    let metres = |p: [i32; 3]| p.map(|v| f64::from(v) / unit);
    let ahead_of = |p: [f64; 3]| (p[0] - from.place.0) * ox + (p[2] - from.place.1) * oz;
    let mut land = Land::default();
    for face in image.faces.iter().filter(|f| course::is_geometry(f)) {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if steepness(&corners) >= LEVEL {
            land.add_face(&corners);
        }
    }
    let mut laid: Vec<([u8; course::FACE], [[f64; 3]; 4])> = Vec::new();
    for face in image.faces.iter().filter(|f| course::is_geometry(f)) {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if steepness(&corners) >= LEVEL || course::is_ground(face) {
            continue;
        }
        let p: Vec<[f64; 3]> = corners.iter().map(|&c| metres(c)).collect();
        let ahead: Vec<f64> = p.iter().map(|&q| ahead_of(q)).collect();
        let (nearest, farthest) = ahead
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &a| (lo.min(a), hi.max(a)));
        if farthest > CUT_FROM || nearest < -BACKFILL_REACH {
            continue;
        }
        let (lowest, highest) = p.iter().fold((f64::MAX, f64::MIN), |(lo, hi), q| {
            (lo.min(q[1]), hi.max(q[1]))
        });
        if highest - lowest < BACKFILL_LEAST_HEIGHT {
            continue;
        }
        // The foot: the two lowest corners, which must be an edge of the quad.
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
        let (a, b) = (order[0], order[1]);
        let (Some(pa), Some(pb)) = (partner(a, b), partner(b, a)) else {
            continue;
        };
        let drop_of = |q: &[f64; 3]| match land.top(q[0], q[2]) {
            Some(top) if q[1] - top >= SKIRT_LEAST && q[1] - top <= SKIRT_MOST => q[1] - top,
            Some(_) => 0.0,
            None => 0.0,
        };
        let (drop_a, drop_b) = (drop_of(&p[a]), drop_of(&p[b]));
        if drop_a == 0.0 && drop_b == 0.0 {
            continue;
        }
        let mut skirt = p.clone();
        skirt[pa] = p[a];
        skirt[pb] = p[b];
        skirt[a][1] -= drop_a;
        skirt[b][1] -= drop_b;
        laid.push((*face, [skirt[0], skirt[1], skirt[2], skirt[3]]));
    }
    let count = laid.len();
    for (template, corners) in laid {
        let mut made = template;
        for (k, c) in corners.iter().enumerate() {
            image.points.push(c.map(|v| (v * unit).round() as i32));
            course::set_dword(&mut made, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        // What the file holds only for the game to work out: the normals.
        made[0x18..0x20].fill(0);
        made[0x30..0x40].fill(0);
        image.faces.push(made);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::tests::straight;
    use crate::profile::route;

    #[test]
    fn a_stage_whose_ground_ends_at_its_route_is_cut_to_the_usual_reach() {
        let image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let last = points.len() - 1;
        let reach = reach(&image, &points, &points[last], &points[last - 8]);
        assert_eq!(reach, CUT_TO);
    }

    #[test]
    fn ground_that_runs_on_beyond_the_usual_reach_is_cut_with_it() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        // Faces every 50 m beyond the end, as far as 700 m, and the start's own none further.
        let ground: Vec<_> = image
            .faces
            .iter()
            .filter(|f| course::is_geometry(f))
            .copied()
            .collect();
        assert!(!ground.is_empty());
        let template = ground[0];
        let unit = course::UNIT;
        for ahead in (400..=700).step_by(50) {
            let mut face = template;
            let p = image.points.len() as u32;
            let at = [
                ((end.place.0 + f64::from(ahead)) * f64::from(unit)) as i32,
                0,
                (end.place.1 * f64::from(unit)) as i32,
            ];
            image.points.push(at);
            course::set_dword(&mut face, 4, p);
            image.faces.push(face);
        }
        assert_eq!(reach(&image, &points, end, inward), 700.0);
    }

    /// A face with corners at `ahead` (metres beyond the end along x), heights and metres across.
    fn face_at(
        image: &mut CourseImage,
        ahead: [f64; 4],
        up: [f64; 4],
        across: [f64; 4],
        end: f64,
    ) -> usize {
        let unit = f64::from(course::UNIT);
        let base = image.points.len() as u32;
        for k in 0..4 {
            image.points.push([
                ((end + ahead[k]) * unit) as i32,
                ((50.0 + up[k]) * unit) as i32,
                (across[k] * unit) as i32,
            ]);
        }
        let mut face = [0u8; course::FACE];
        face[1] = 3;
        // What rises is a wall, which a car does not drive on.
        if up.iter().any(|&u| u != up[0]) {
            face[2..4].copy_from_slice(&0x80u16.to_le_bytes());
        }
        for k in 0..4 {
            course::set_dword(&mut face, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(face);
        image.faces.len() - 1
    }

    #[test]
    fn a_level_face_across_the_end_is_shortened_to_it() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        let x = end.place.0;
        // Corners 0 and 1 are the ones beyond the end (4 and 8 m), 2 and 3 are 4 m short of it.
        let across = face_at(
            &mut image,
            [4.0, 8.0, -4.0, -4.0],
            [0.0; 4],
            [-1.0, 1.0, -1.0, 1.0],
            x,
        );
        image.faces[across][0x14..0x18].copy_from_slice(&[200, 200, 100, 100]);
        clip_across(&mut image, end, inward, Behind::NONE);
        let face = image.faces[across];
        let ahead: Vec<f64> = (0..4)
            .map(|k| f64::from(image.corner(&face, k)[0]) / f64::from(course::UNIT) - x)
            .collect();
        assert!(
            ahead.iter().all(|a| a.abs() < 0.01 || *a < 0.0),
            "{ahead:?}"
        );
        assert!(ahead[0].abs() < 0.01 && ahead[1].abs() < 0.01);
        // The light has eased along the edge to the end: halfway from 100 to 200 at 4 m.
        assert!(face[0x14].abs_diff(150) <= 1, "{}", face[0x14]);
    }

    #[test]
    fn a_face_with_one_corner_short_of_the_end_is_cut_to_a_triangle_behind_it() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        let x = end.place.0;
        // Corners 0, 1 and 2 are beyond the end (6, 0.5 and 4 m); 0 has no short corner on an edge.
        let across = face_at(
            &mut image,
            [6.0, 0.5, 4.0, -2.0],
            [0.0; 4],
            [-1.0, 1.0, -3.0, 3.0],
            x,
        );
        clip_across(&mut image, end, inward, Behind::NONE);
        let face = image.faces[across];
        for k in 0..4 {
            let ahead = f64::from(image.corner(&face, k)[0]) / f64::from(course::UNIT) - x;
            assert!(ahead < 0.01, "corner {k} is {ahead} m beyond the end");
        }
        assert_eq!(image.corner(&face, 0), image.corner(&face, 1));
    }

    #[test]
    fn level_ground_goes_from_the_end_and_what_stands_from_the_cut_taken_whole() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        const FLAT: [f64; 4] = [-1.0, -1.0, 1.0, 1.0];
        const UPRIGHT: [f64; 4] = [3.0; 4];
        let x = end.place.0;
        // Level ground: one before the end stays, one wholly beyond it goes, one across it stays. Walls (upright):
        // one wholly short of the cut stays, one that reaches past it goes whole, and so does one
        // beyond it.
        let level_before = face_at(&mut image, [-6.0, -2.0, -6.0, -2.0], [0.0; 4], FLAT, x);
        let level_beyond = face_at(&mut image, [3.0, 7.0, 3.0, 7.0], [0.0; 4], FLAT, x);
        let level_across = face_at(&mut image, [-3.0, 5.0, -3.0, 5.0], [0.0; 4], FLAT, x);
        let level_sliver = face_at(&mut image, [-0.2, 7.0, -0.2, 7.0], [0.0; 4], FLAT, x);
        let bank_beyond = face_at(
            &mut image,
            [3.0, 7.0, 3.0, 7.0],
            [0.0, 0.0, 2.0, 2.0],
            UPRIGHT,
            x,
        );
        image.faces[bank_beyond][2..4].fill(0);
        let wall_short = face_at(
            &mut image,
            [2.0, 9.0, 2.0, 9.0],
            [0.0, 0.0, 2.0, 2.0],
            UPRIGHT,
            x,
        );
        let wall_past = face_at(
            &mut image,
            [8.0, 15.0, 8.0, 15.0],
            [0.0, 0.0, 2.0, 2.0],
            UPRIGHT,
            x,
        );
        let wall_far = face_at(
            &mut image,
            [20.0, 27.0, 20.0, 27.0],
            [0.0, 0.0, 2.0, 2.0],
            UPRIGHT,
            x,
        );
        let mut gone = vec![false; image.faces.len()];
        beyond(&image, end, inward, CUT_TO, Behind::NONE, &mut gone);
        assert!(!gone[level_before] && gone[level_beyond]);
        assert!(!gone[level_across], "a face that straddles the end stays");
        assert!(
            gone[level_sliver],
            "a face that is a sliver inside the end goes"
        );
        assert!(
            gone[bank_beyond],
            "a steep face the car drives on goes like level ground"
        );
        assert!(!gone[wall_short], "a wall inside the cut stays");
        assert!(gone[wall_past] && gone[wall_far]);
    }

    #[test]
    fn ground_behind_the_stages_barrier_stays_beyond_the_end_like_what_stands_on_it() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        let x = end.place.0;
        // A barrier 5 m out on the left (positive across) and none on the right.
        let behind = Behind([Some(5.0), None]);
        let flat = |image: &mut CourseImage, ahead: f64, across: f64| {
            face_at(
                image,
                [ahead, ahead + 4.0, ahead, ahead + 4.0],
                [0.0; 4],
                [across, across, across + 4.0, across + 4.0],
                x,
            )
        };
        let behind_left = flat(&mut image, 3.0, 6.0);
        let inside_left = flat(&mut image, 3.0, 1.0);
        let right = flat(&mut image, 3.0, -10.0);
        let behind_far = flat(&mut image, 13.0, 6.0);
        let mut gone = vec![false; image.faces.len()];
        beyond(&image, end, inward, CUT_TO, behind, &mut gone);
        assert!(!gone[behind_left], "ground behind the barrier stays");
        assert!(gone[inside_left] && gone[right]);
        assert!(gone[behind_far], "and no further than what stands does");
    }

    #[test]
    fn a_wall_with_no_ground_behind_it_gets_ground_and_one_with_ground_behind_does_not() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        let x = end.place.0;
        // Ground up to the wall's foot, 8 m out on the left, and the wall standing on its edge.
        face_at(
            &mut image,
            [-24.0, -10.0, -24.0, -10.0],
            [0.0; 4],
            [4.0, 4.0, 8.0, 8.0],
            x,
        );
        let wall = face_at(
            &mut image,
            [-20.0, -10.0, -20.0, -10.0],
            [3.0, 3.0, 0.0, 0.0],
            [8.0; 4],
            x,
        );
        let faces = image.faces.len();
        assert_eq!(backfill(&mut image, end, inward), 1);
        let strip = image.faces[faces];
        assert!(course::is_ground(&strip));
        let across: Vec<f64> = (0..4)
            .map(|k| f64::from(image.corner(&strip, k)[2]) / f64::from(course::UNIT))
            .collect();
        let (near, far) = across
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &c| (a.min(c), b.max(c)));
        assert!((near - 8.0).abs() < 0.01 && (far - 8.0 - BACKFILL_WIDTH).abs() < 0.01);
        // Ground now lies behind the wall: laying again adds nothing.
        assert_eq!(backfill(&mut image, end, inward), 0);
        assert!(!course::is_ground(&image.faces[wall]));
    }

    #[test]
    fn a_wall_standing_above_the_ground_gets_a_skirt_down_to_it() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        let x = end.place.0;
        face_at(
            &mut image,
            [-24.0, -10.0, -24.0, -10.0],
            [0.0; 4],
            [4.0, 4.0, 9.0, 9.0],
            x,
        );
        // One wall on the ground, one hanging 1.5 m above it.
        face_at(
            &mut image,
            [-20.0, -16.0, -20.0, -16.0],
            [0.0, 0.0, 3.0, 3.0],
            [6.0; 4],
            x,
        );
        let hanging = face_at(
            &mut image,
            [-14.0, -10.0, -14.0, -10.0],
            [1.5, 1.5, 4.5, 4.5],
            [6.0; 4],
            x,
        );
        let faces = image.faces.len();
        assert_eq!(skirt_walls(&mut image, end, inward), 1);
        let skirt = image.faces[faces];
        assert_eq!(skirt[1], image.faces[hanging][1]);
        let heights: Vec<f64> = (0..4)
            .map(|k| f64::from(image.corner(&skirt, k)[1]) / f64::from(course::UNIT) - 50.0)
            .collect();
        let (low, high) = heights
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &h| (a.min(h), b.max(h)));
        assert!(low.abs() < 0.01 && (high - 1.5).abs() < 0.01, "{heights:?}");
    }

    #[test]
    fn a_hole_between_ground_and_a_walls_foot_is_filled_and_a_wide_one_is_left() {
        let mut image = straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let points = route(&image, &chain);
        let (end, inward) = (&points[points.len() - 1], &points[points.len() - 9]);
        let x = end.place.0;
        let ground = |image: &mut CourseImage, across: [f64; 2]| {
            face_at(
                image,
                [-30.0, -10.0, -30.0, -10.0],
                [0.0; 4],
                [across[0], across[0], across[1], across[1]],
                x,
            )
        };
        // Ground out to 4 m left of the route, then nothing until a wall standing at 10 m with its
        // foot 1 m higher.
        ground(&mut image, [-10.0, 4.0]);
        face_at(
            &mut image,
            [-30.0, -10.0, -30.0, -10.0],
            [1.0, 1.0, 4.0, 4.0],
            [10.0; 4],
            x,
        );
        let faces = image.faces.len();
        let laid = fill_voids(&mut image, end, inward);
        // The hole is one gap of the plan, so it is filled by faces that follow its edges, not by a
        // face for each metre of the way along.
        assert!((1..=4).contains(&laid), "{laid}");
        // The new ground spans the hole, from the ground's edge to the wall's foot, in heights
        // from the one to the other.
        let mut across = (f64::MAX, f64::MIN);
        let mut up = (f64::MAX, f64::MIN);
        for face in &image.faces[faces..] {
            for k in 0..4 {
                let c = image
                    .corner(face, k)
                    .map(|v| f64::from(v) / f64::from(course::UNIT));
                across = (across.0.min(c[2]), across.1.max(c[2]));
                up = (up.0.min(c[1] - 50.0), up.1.max(c[1] - 50.0));
            }
        }
        assert!(
            (across.0 - 4.0).abs() < 1.01 && (across.1 - 10.0).abs() < 1.01,
            "{across:?}"
        );
        assert!(up.0.abs() < 0.01 && (up.1 - 1.0).abs() < 0.01, "{up:?}");
        // A hole wider than the most is left.
        let mut wide = straight(300, 0, 0);
        ground(&mut wide, [-10.0, 4.0]);
        face_at(
            &mut wide,
            [-30.0, -10.0, -30.0, -10.0],
            [1.0, 1.0, 4.0, 4.0],
            [30.0; 4],
            x,
        );
        assert_eq!(fill_voids(&mut wide, end, inward), 0);
    }

    #[test]
    fn a_barrier_holds_ground_only_wholly_beyond_it_on_its_own_side() {
        let behind = Behind([Some(5.0), Some(8.0)]);
        assert!(behind.holds([5.0, 9.0, 6.0, 7.0].into_iter()));
        assert!(!behind.holds([4.0, 9.0, 6.0, 7.0].into_iter()));
        assert!(behind.holds([-8.0, -9.0].into_iter()));
        assert!(!behind.holds([-7.0, -9.0].into_iter()));
        assert!(!behind.holds([-9.0, 9.0].into_iter()));
        assert!(!Behind::NONE.holds([9.0].into_iter()));
    }

    #[test]
    fn an_edge_read_off_the_cells_is_one_straight_stretch() {
        // The cells' edges zigzag by half a metre round a straight edge: one stretch.
        let line: Vec<EdgePlace> = (0..20)
            .map(|k| {
                [
                    k as f64 * 0.4 + if k % 2 == 0 { 0.0 } else { 0.5 },
                    k as f64,
                    0.0,
                ]
            })
            .collect();
        let kept = simplified(&line, VOID_EDGE_TOLERANCE);
        assert_eq!(kept, vec![line[0], line[19]]);
        // A turn is kept.
        let turn = [[0.0, 0.0, 0.0], [0.0, 5.0, 0.0], [6.0, 8.0, 0.0]];
        assert_eq!(simplified(&turn, VOID_EDGE_TOLERANCE), turn.to_vec());
    }

    #[test]
    fn two_edges_are_zipped_by_their_lengths_whatever_their_places() {
        // One edge of three places, the other of two, the second one's twice as long.
        let near = [[0.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 8.0, 0.0]];
        let far = [[10.0, 0.0, 1.0], [10.0, 16.0, 1.0]];
        let quads = zipped(&near, &far);
        // Two quads: one for each of the near edge's two stretches.
        assert_eq!(quads.len(), 2);
        assert_eq!(quads[0][0], near[0]);
        assert_eq!(quads[0][1], far[0]);
        // The far edge's place at half its length pairs with the near edge's middle.
        assert_eq!(quads[0][2], near[1]);
        assert_eq!(quads[0][3], [10.0, 8.0, 1.0]);
        assert_eq!(quads[1][2], near[2]);
        assert_eq!(quads[1][3], far[1]);
    }
}
