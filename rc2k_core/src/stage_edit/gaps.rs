//! Where a stage's surface has gaps: the edge of a face that no other face covers, so the sky may
//! show through. The stage editor shows them in red; they are found from the faces and points of
//! the course image alone.
//!
//! A flat face's edge is closed where another flat face touches it and goes on outwards (within a
//! few centimetres: a slit wider than that shows the sky, however near the neighbour lies), where
//! the edge lies over or under another flat face (the sky cannot show through an overlap), or where
//! a wall goes down from the edge along its line. Only the foot of an upright
//! face is looked at (the top of a wall or a fence is open by its nature), and it is covered by any
//! face under it. The distances are a `Rules` (the defaults suit the stages; a mod may pass its own).

use super::image::{CourseImage, UNIT, is_drawn};
use std::collections::HashMap;

/// A face with a height share of its normal below this stands upright.
const UPRIGHT_BELOW: f64 = 0.5;

/// An edge's samples are this many metres apart, by default (`Rules::default`).
pub const SAMPLE_STEP: f64 = 0.5;

/// A point is covered by a face lying within this many metres of it (in all three directions: the
/// tolerance is the vertical one for a face over or under the point).
pub const COVER_TOLERANCE: f64 = 0.25;

/// How far a wall must go down from a flat face's edge, in metres, to close the surface there (a
/// fence standing on the edge reaches no lower than it).
pub const WALL_DROP: f64 = 0.3;

/// How far outside a flat face's edge the surface is looked for, in metres: the edge is open unless
/// a flat face lies there.
pub const FLAT_REACH: f64 = 0.3;

/// How near another flat face must lie to a point of a flat face's edge, in metres, to touch it, by
/// default (`Rules::default`): a slit between two faces wider than this shows the sky.
pub const TOUCHING: f64 = 0.05;

/// A face touching an edge goes on outwards when one of its corners lies this far beyond the edge,
/// in metres.
const OUTWARD_BY: f64 = 0.05;

/// An edge counts as lying over or under a flat face when it is within this many metres of its
/// outline on the plan, and no more than `OVERLAP_REACH` above or below it.
const PLAN_MARGIN: f64 = 0.05;

/// How far above or below a flat face an edge may lie, in metres, for the overlap to cover it.
pub const OVERLAP_REACH: f64 = 1.5;

/// The shortest open stretch of an edge worth showing, in metres.
const SHORTEST_GAP: f64 = 0.5;

/// The side of a cell of the grid the faces are kept in, in metres.
const GRID: f64 = 4.0;

/// The edges of an upright face shorter than this on the plan are not its foot, in metres.
const SHORTEST_FOOT: f64 = 0.5;

/// A point in metres.
pub type Metres = [f64; 3];

/// The distances the gap finder works with, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// How far outside a flat face's edge the surface is looked for. (A flat face's edge is closed
    /// only by a neighbour that touches it, so this distance no longer changes what is found; it
    /// stays among the four distances a mod's program passes.)
    pub flat_reach: f64,
    /// How far a wall must go down from a flat face's edge, along its line, to close it.
    pub wall_drop: f64,
    /// How near a face must lie to a point to cover it.
    pub tolerance: f64,
    /// How far apart an edge's samples are.
    pub sample_step: f64,
    /// How near another flat face must lie to a point of a flat face's edge to touch it: the
    /// widest slit between two faces that is not a gap.
    pub touch: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            flat_reach: FLAT_REACH,
            wall_drop: WALL_DROP,
            tolerance: COVER_TOLERANCE,
            sample_step: SAMPLE_STEP,
            touch: TOUCHING,
        }
    }
}

impl Rules {
    /// The least and the most each distance may be, in metres (a mod's own rules are held to them).
    pub const LEAST: f64 = rc2k_program::limits::MIN_EDITOR_GAP_RULE_MM as f64 / 1000.0;
    pub const MOST: f64 = rc2k_program::limits::MAX_EDITOR_GAP_RULE_MM as f64 / 1000.0;

    /// The rules, refused when a distance is not a number within `LEAST ..= MOST`.
    pub fn checked(self) -> Result<Self, String> {
        for (name, v) in [
            ("flat reach", self.flat_reach),
            ("wall drop", self.wall_drop),
            ("tolerance", self.tolerance),
            ("sample step", self.sample_step),
            ("touch", self.touch),
        ] {
            if !(Self::LEAST..=Self::MOST).contains(&v) {
                return Err(format!(
                    "the gap rules' {name} is {v} m, not within {} to {} m",
                    Self::LEAST,
                    Self::MOST
                ));
            }
        }
        Ok(self)
    }
}

/// A stretch of a face's edge that no other face covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// The face whose edge it is.
    pub face: u32,
    pub from: Metres,
    pub to: Metres,
}

fn metres(units: i32) -> f64 {
    f64::from(units) / f64::from(UNIT)
}

/// A drawn face's corners in metres, in the corners' order.
pub fn face_metres(image: &CourseImage, face: u32) -> Vec<Metres> {
    image
        .faces
        .get(face as usize)
        .filter(|f| is_drawn(f))
        .map(|f| {
            image
                .corners(f)
                .iter()
                .map(|p| p.map(metres))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

/// The drawn faces `wanted` says yes to with a corner within `radius` metres of `centre` on the plan.
pub fn faces_near(
    image: &CourseImage,
    centre: (f64, f64),
    radius: f64,
    wanted: impl Fn(u32) -> bool,
) -> Vec<u32> {
    (0..image.faces.len() as u32)
        .filter(|&n| wanted(n))
        .filter(|&n| {
            image
                .faces
                .get(n as usize)
                .filter(|f| is_drawn(f))
                .is_some_and(|f| {
                    image.corner_numbers_iter(f).any(|p| {
                        let c = image.points[p as usize].map(metres);
                        let (dx, dz) = (c[0] - centre.0, c[2] - centre.1);
                        dx * dx + dz * dz <= radius * radius
                    })
                })
        })
        .collect()
}

/// The drawn faces with a corner within `radius` metres of any of `centres` on the plan, in the
/// order of their numbers: `faces_near` for many places at once, in one pass over the course
/// (the places are kept by the square of the plan they lie in, so a point looks at the few places
/// round it, not at all of them).
pub fn faces_near_any(image: &CourseImage, centres: &[(f64, f64)], radius: f64) -> Vec<u32> {
    // A square as wide as the radius (a metre at least, so that a radius of nothing still
    // makes squares): a point within the radius of a place lies in the place's square or one
    // of the eight round it.
    let side = radius.max(1.0);
    let square = |x: f64, z: f64| ((x / side).floor() as i64, (z / side).floor() as i64);
    let mut by_square: HashMap<(i64, i64), Vec<(f64, f64)>> = HashMap::new();
    for &(x, z) in centres {
        by_square.entry(square(x, z)).or_default().push((x, z));
    }
    let near: Vec<bool> = image
        .points
        .iter()
        .map(|p| {
            let (x, z) = (metres(p[0]), metres(p[2]));
            let (sx, sz) = square(x, z);
            (-1..=1).any(|dx| {
                (-1..=1).any(|dz| {
                    by_square.get(&(sx + dx, sz + dz)).is_some_and(|here| {
                        here.iter().any(|&(cx, cz)| {
                            let (dx, dz) = (x - cx, z - cz);
                            dx * dx + dz * dz <= radius * radius
                        })
                    })
                })
            })
        })
        .collect();
    (0..image.faces.len() as u32)
        .filter(|&n| {
            let face = &image.faces[n as usize];
            is_drawn(face) && image.corner_numbers_iter(face).any(|p| near[p as usize])
        })
        .collect()
}

/// The corners in the order round the outline: a quad's run 0, 1, 3, 2.
pub fn ring(corners: &[Metres]) -> Vec<Metres> {
    if corners.len() == 4 {
        vec![corners[0], corners[1], corners[3], corners[2]]
    } else {
        corners.to_vec()
    }
}

pub(super) fn sub(a: Metres, b: Metres) -> Metres {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn cross(a: Metres, b: Metres) -> Metres {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn dot(a: Metres, b: Metres) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn length(a: Metres) -> f64 {
    dot(a, a).sqrt()
}

/// A triangle whose normal (twice its area, in square metres) is shorter than this has no plane.
const SHORTEST_NORMAL: f64 = 1e-6;

/// The share of the normal of the polygon that points up, the normal taken from the one of its
/// triangles with the largest normal (a quad with two corners at one place has a line for its first
/// triangle, and a sliver's normal is noise: the face is as flat as its widest triangle); `None`
/// for a line.
fn flatness(corners: &[Metres]) -> Option<f64> {
    triangles(corners)
        .into_iter()
        .map(|[a, b, c]| cross(sub(b, a), sub(c, a)))
        .map(|normal| (length(normal), normal[1].abs()))
        .filter(|&(l, _)| l > SHORTEST_NORMAL)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(l, up)| up / l)
}

/// The distance from `p` to the triangle `a b c`.
pub fn point_triangle_distance(p: Metres, a: Metres, b: Metres, c: Metres) -> f64 {
    // Ericson, Real-Time Collision Detection: the closest point of the triangle to p.
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let closest = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                let v = d1 / (d1 - d3);
                std::array::from_fn(|k| a[k] + v * ab[k])
            } else {
                let cp = sub(p, c);
                let (d5, d6) = (dot(ab, cp), dot(ac, cp));
                if d6 >= 0.0 && d5 <= d6 {
                    c
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        let w = d2 / (d2 - d6);
                        std::array::from_fn(|k| a[k] + w * ac[k])
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
                            std::array::from_fn(|k| b[k] + w * (c[k] - b[k]))
                        } else {
                            let denom = 1.0 / (va + vb + vc);
                            let (v, w) = (vb * denom, vc * denom);
                            std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w)
                        }
                    }
                }
            }
        }
    };
    length(sub(p, closest))
}

/// The triangles of a face (a quad's are 0, 1, 2 and 3, 2, 1).
pub(super) fn triangles(corners: &[Metres]) -> Vec<[Metres; 3]> {
    let mut out = Vec::with_capacity(2);
    if corners.len() >= 3 {
        out.push([corners[0], corners[1], corners[2]]);
    }
    if corners.len() == 4 {
        out.push([corners[3], corners[2], corners[1]]);
    }
    out
}

fn cell_of(x: f64, z: f64) -> (i32, i32) {
    ((x / GRID).floor() as i32, (z / GRID).floor() as i32)
}

/// The faces' triangles kept by the cells of the plan they touch.
struct Cover {
    /// Each triangle with its face and whether the face lies about flat (not upright).
    triangles: Vec<(u32, bool, [Metres; 3])>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    /// The outline of each upright face.
    rings: HashMap<u32, Vec<Metres>>,
    rules: Rules,
}

impl Cover {
    fn new(faces: &[(u32, Vec<Metres>)], rules: Rules) -> Self {
        let mut cover = Cover {
            triangles: Vec::new(),
            cells: HashMap::new(),
            rings: HashMap::new(),
            rules,
        };
        // (A triangle is kept by the cells within the farthest a point may be from it and be near it.)
        let reach = rules.tolerance.max(rules.touch);
        for (face, corners) in faces {
            let flat = flatness(corners).is_some_and(|f| f >= UPRIGHT_BELOW);
            if !flat {
                cover.rings.insert(*face, ring(corners));
            }
            for t in triangles(corners) {
                let n = cover.triangles.len();
                cover.triangles.push((*face, flat, t));
                let low = cell_of(
                    t.iter().map(|c| c[0]).fold(f64::MAX, f64::min) - reach,
                    t.iter().map(|c| c[2]).fold(f64::MAX, f64::min) - reach,
                );
                let high = cell_of(
                    t.iter().map(|c| c[0]).fold(f64::MIN, f64::max) + reach,
                    t.iter().map(|c| c[2]).fold(f64::MIN, f64::max) + reach,
                );
                for x in low.0..=high.0 {
                    for z in low.1..=high.1 {
                        cover.cells.entry((x, z)).or_default().push(n);
                    }
                }
            }
        }
        cover
    }

    /// Whether a face other than `owner` that `fits` (given whether it is flat) lies within the
    /// tolerance of `p`.
    fn near(&self, p: Metres, owner: u32, fits: impl Fn(bool) -> bool) -> bool {
        self.cells.get(&cell_of(p[0], p[2])).is_some_and(|list| {
            list.iter().any(|&n| {
                let (face, flat, t) = &self.triangles[n];
                fits(*flat)
                    && *face != owner
                    && point_triangle_distance(p, t[0], t[1], t[2]) <= self.rules.tolerance
            })
        })
    }

    /// Whether a face other than `owner` lies at `p`: any face when `any_face` (ground or a lower
    /// wall under an upright face's foot), else a flat face only (the surface under or over a point
    /// beyond an edge: a fence standing on the edge does not make the surface go on).
    fn covered(&self, p: Metres, owner: u32, any_face: bool) -> bool {
        self.near(p, owner, |flat| flat || any_face)
    }

    /// Whether a flat face other than `owner` touches `p` (within the tolerance) and goes on in
    /// the direction `out` away from the edge `p` is on: the neighbour across the edge, however
    /// steeply it leaves the edge's plane.
    fn touched_going_on(&self, p: Metres, owner: u32, out: Metres, tolerance: f64) -> bool {
        self.cells.get(&cell_of(p[0], p[2])).is_some_and(|list| {
            list.iter().any(|&n| {
                let (face, flat, t) = &self.triangles[n];
                *flat
                    && *face != owner
                    && t.iter().any(|c| dot(sub(*c, p), out) > OUTWARD_BY)
                    && point_triangle_distance(p, t[0], t[1], t[2]) <= tolerance
            })
        })
    }

    /// Whether `p` lies over or under a flat face other than `owner`: its place on the plan is on
    /// the face's (within a little) and its height within `OVERLAP_REACH` of the face's plane.
    fn overlapped(&self, p: Metres, owner: u32) -> bool {
        self.cells.get(&cell_of(p[0], p[2])).is_some_and(|list| {
            list.iter().any(|&n| {
                let (face, flat, t) = &self.triangles[n];
                if !*flat || *face == owner {
                    return false;
                }
                let flatten = |c: Metres| [c[0], 0.0, c[2]];
                let plan = point_triangle_distance(
                    flatten(p),
                    flatten(t[0]),
                    flatten(t[1]),
                    flatten(t[2]),
                );
                if plan > PLAN_MARGIN {
                    return false;
                }
                let normal = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                if normal[1].abs() < 1e-12 {
                    return false;
                }
                let plane_y = t[0][1]
                    - (normal[0] * (p[0] - t[0][0]) + normal[2] * (p[2] - t[0][2])) / normal[1];
                (plane_y - p[1]).abs() <= OVERLAP_REACH
            })
        })
    }

    /// Whether an upright face other than `owner` goes down from `p`: an edge of it runs along the
    /// line through `p` (within the tolerance) and it reaches `wall_drop` lower than `p`. A face
    /// that only lies near `p` does not close the edge: it must share its line.
    fn wall_down_from(&self, p: Metres, owner: u32) -> bool {
        self.cells.get(&cell_of(p[0], p[2])).is_some_and(|list| {
            list.iter().any(|&n| {
                let (face, flat, _) = &self.triangles[n];
                if *flat || *face == owner {
                    return false;
                }
                let Some(ring) = self.rings.get(face) else {
                    return false;
                };
                let lowest = ring.iter().map(|c| c[1]).fold(f64::MAX, f64::min);
                lowest <= p[1] - self.rules.wall_drop
                    && (0..ring.len()).any(|k| {
                        point_segment_distance(p, ring[k], ring[(k + 1) % ring.len()])
                            <= self.rules.tolerance
                    })
            })
        })
    }
}

/// The distance from `p` to the segment `a b`.
pub fn point_segment_distance(p: Metres, a: Metres, b: Metres) -> f64 {
    let ab = sub(b, a);
    let long = dot(ab, ab);
    let t = if long < 1e-12 {
        0.0
    } else {
        (dot(sub(p, a), ab) / long).clamp(0.0, 1.0)
    };
    length(sub(p, std::array::from_fn(|k| a[k] + ab[k] * t)))
}

/// The unit direction away from the polygon with these corners across `edge`, in the face's own
/// plane, at the point `at` of the edge; `None` for an edge with no length or no clear way out.
fn outward(corners: &[Metres], edge: &[Metres; 2], at: Metres) -> Option<Metres> {
    let n = corners.len() as f64;
    let centre: Metres = std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f64>() / n);
    let along = sub(edge[1], edge[0]);
    let long = length(along);
    if long < 1e-9 {
        return None;
    }
    let along = along.map(|v| v / long);
    // The way out: from the centre to the edge, without its part along the edge.
    let out = sub(at, centre);
    let out = sub(out, along.map(|v| v * dot(out, along)));
    let l = length(out);
    (l >= 1e-9).then(|| out.map(|v| v / l))
}

/// The edges of a face the gap finder looks at: all of a flat face's, and only the foot (the
/// lowest) of an upright one's: the top of a wall or a fence is open by its nature.
fn edges_to_check(corners: &[Metres], flat: Option<f64>) -> Vec<[Metres; 2]> {
    let ring = ring(corners);
    let n = ring.len();
    let all: Vec<[Metres; 2]> = (0..n).map(|k| [ring[k], ring[(k + 1) % n]]).collect();
    if flat.is_none_or(|f| f >= UPRIGHT_BELOW) {
        return all;
    }
    let level = |e: &[Metres; 2]| (e[0][1] + e[1][1]) / 2.0;
    let plan = |e: &[Metres; 2]| {
        let (dx, dz) = (e[1][0] - e[0][0], e[1][2] - e[0][2]);
        (dx * dx + dz * dz).sqrt()
    };
    all.into_iter()
        .filter(|e| plan(e) > SHORTEST_FOOT)
        .min_by(|a, b| level(a).total_cmp(&level(b)))
        .into_iter()
        .collect()
}

/// The stretches of face edges within `radius` metres of `centre` (on the plan) that no other face
/// lies against: where the surface has a gap and the sky may show. `faces` are the faces to look at
/// (`faces_near`, with a little more than `radius` so that their neighbours are known).
pub fn gaps(image: &CourseImage, centre: (f64, f64), radius: f64, faces: &[u32]) -> Vec<Gap> {
    gaps_with(image, centre, radius, faces, Rules::default())
}

/// `gaps` with distances of its own.
pub fn gaps_with(
    image: &CourseImage,
    centre: (f64, f64),
    radius: f64,
    faces: &[u32],
    rules: Rules,
) -> Vec<Gap> {
    let corners: Vec<(u32, Vec<Metres>)> = faces
        .iter()
        .map(|&n| (n, face_metres(image, n)))
        .filter(|(_, c)| c.len() >= 3)
        .collect();
    let cover = Cover::new(&corners, rules);
    let mut out = Vec::new();
    for (face, c) in &corners {
        let flat = flatness(c);
        let upright = flat.is_some_and(|f| f < UPRIGHT_BELOW);
        for edge in edges_to_check(c, flat) {
            let long = length(sub(edge[1], edge[0]));
            let steps = (long / rules.sample_step).ceil().max(1.0) as usize;
            let mut open_from: Option<Metres> = None;
            let mut last_open: Option<Metres> = None;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let p: Metres = std::array::from_fn(|k| edge[0][k] + t * (edge[1][k] - edge[0][k]));
                let near = {
                    let (dx, dz) = (p[0] - centre.0, p[2] - centre.1);
                    dx * dx + dz * dz <= radius * radius
                };
                // A flat face's edge is covered where the surface goes on past it; an upright
                // face's foot where ground lies under it.
                let way_out = if upright { None } else { outward(c, &edge, p) };
                // A flat face's edge is closed only where another flat face touches it (or lies
                // under or over it, or a wall goes down from it): a neighbour a little way off
                // across a slit leaves the sky showing between the two, however near it is.
                let open = if upright {
                    !cover.covered(p, *face, true)
                } else {
                    !(way_out.is_some_and(|o| cover.touched_going_on(p, *face, o, rules.touch))
                        || cover.overlapped(p, *face)
                        || cover.wall_down_from(p, *face))
                };
                if near && open {
                    open_from.get_or_insert(p);
                    last_open = Some(p);
                } else if let (Some(from), Some(to)) = (open_from.take(), last_open.take()) {
                    push_gap(&mut out, *face, from, to);
                }
            }
            if let (Some(from), Some(to)) = (open_from, last_open) {
                push_gap(&mut out, *face, from, to);
            }
        }
    }
    out
}

fn push_gap(out: &mut Vec<Gap>, face: u32, from: Metres, to: Metres) {
    if length(sub(to, from)) >= SHORTEST_GAP - 1e-9 {
        out.push(Gap { face, from, to });
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::{set_dword_for_tests as set_dword, tests::straight};
    use super::*;

    #[test]
    fn the_faces_near_many_places_are_those_near_any_of_them_each_once() {
        // Sixty quads in a row along x, 8 m each and 4 m to either side of z = 0: places at
        // corners far apart, two at one corner, one beside the course, and radii from a point
        // to several faces wide.
        let image = straight(60, 0, 0);
        let centres = [
            (16.0, 4.0),
            (16.0, 4.0),
            (16.02, -3.99),
            (200.0, 4.0),
            (479.99, 0.0),
            (-50.0, 0.0),
        ];
        for radius in [0.0, 0.04, 1.0, 8.0, 30.0, 400.0] {
            let mut each: Vec<u32> = centres
                .iter()
                .flat_map(|&c| faces_near(&image, c, radius, |_| true))
                .collect();
            each.sort_unstable();
            each.dedup();
            assert_eq!(faces_near_any(&image, &centres, radius), each, "{radius}");
        }
        assert_eq!(faces_near_any(&image, &[(16.0, 4.0)], 0.04), [1, 2]);
        assert!(faces_near_any(&image, &[], 400.0).is_empty());
    }

    #[test]
    fn an_edge_touching_another_face_is_covered_and_a_free_one_is_a_gap() {
        // Two ground quads side by side along x: their shared edge is covered, the rim is not.
        let image = straight(2, 0, 0);
        let found = gaps(&image, (8.0, 0.0), 40.0, &[0, 1]);
        assert!(
            found
                .iter()
                .all(|g| !(g.from[0] == 8.0 && g.to[0] == 8.0 && g.face <= 1)),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
        );
        assert!(
            found
                .iter()
                .any(|g| g.face == 1 && g.from[0] == 16.0 && g.to[0] == 16.0)
        );
    }

    #[test]
    fn a_quad_with_two_corners_at_one_place_is_a_flat_triangle_that_covers_its_neighbour() {
        // The second quad's first two corners lie at one place (the builder's fans): a triangle
        // whose first three corners are a line. It is flat all the same and closes the shared edge.
        let mut image = straight(2, 0, 0);
        image.points[5] = image.points[4];
        let corners = face_metres(&image, 1);
        assert!(flatness(&corners).unwrap() > 0.99);
        let found = gaps(&image, (8.0, 0.0), 40.0, &[0, 1]);
        assert!(
            found
                .iter()
                .all(|g| !(g.face == 0 && g.from[0] == 8.0 && g.to[0] == 8.0)),
            "{found:?}"
        );
    }

    #[test]
    fn an_upright_face_on_an_edge_does_not_cover_it_and_ground_beyond_does() {
        let rim = |found: &[Gap]| {
            found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
        };
        // A fence standing on the rim of the first quad (x = 0, z -4 .. 4, 4 m high).
        let mut image = straight(2, 0, 0);
        let base = image.points.len() as u32;
        let wall = [[0, 50, -4], [0, 50, 4], [0, 54, -4], [0, 54, 4]];
        image
            .points
            .extend(wall.map(|[x, y, z]| [x * UNIT, y * UNIT, z * UNIT]));
        let mut fence = image.faces[0];
        for k in 0..4 {
            set_dword(&mut fence, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(fence);
        let fence_at = image.faces.len() as u32 - 1;
        let found = gaps(&image, (8.0, 0.0), 40.0, &[0, 1, fence_at]);
        assert!(rim(&found), "the fence is no surface: {found:?}");
        // The fence's own foot lies on the ground: no gap there.
        assert!(found.iter().all(|g| g.face != fence_at), "{found:?}");
        // A neighbour a metre away leaves the edge open; one against it covers it.
        let mut apart = straight(2, 0, 0);
        for p in &mut apart.points[4..8] {
            p[0] += UNIT;
        }
        let found = gaps(&apart, (8.0, 0.0), 40.0, &[0, 1]);
        assert!(
            found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 8.0 && g.to[0] == 8.0),
            "{found:?}"
        );
    }

    #[test]
    fn the_top_of_an_upright_face_is_not_a_gap_but_its_foot_is() {
        let mut image = straight(1, 0, 0);
        // Stand the quad up: raise its two far-z corners 40 m.
        for p in [2usize, 3] {
            image.points[p][1] += 40 * UNIT;
        }
        let corners = face_metres(&image, 0);
        let flat = flatness(&corners);
        assert!(flat.unwrap() < UPRIGHT_BELOW);
        let edges = edges_to_check(&corners, flat);
        assert_eq!(edges.len(), 1);
        assert!((edges[0][0][1] - 50.0).abs() < 1e-9 && (edges[0][1][1] - 50.0).abs() < 1e-9);
        // Its foot is open (no ground under it): found.
        let found = gaps(&image, (4.0, 0.0), 40.0, &[0]);
        assert!(found.iter().all(|g| g.from[1] == 50.0 && g.to[1] == 50.0));
        assert!(!found.is_empty());
    }

    #[test]
    fn a_wall_down_from_a_flat_edge_closes_it() {
        let mut image = straight(1, 0, 0);
        let base = image.points.len() as u32;
        // A wall hanging from the x = 0 edge, 3 m down.
        let wall = [[0, 47, -4], [0, 47, 4], [0, 50, -4], [0, 50, 4]];
        image
            .points
            .extend(wall.map(|[x, y, z]| [x * UNIT, y * UNIT, z * UNIT]));
        let mut face = image.faces[0];
        for k in 0..4 {
            set_dword(&mut face, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(face);
        let wall_at = image.faces.len() as u32 - 1;
        let found = gaps(&image, (4.0, 0.0), 40.0, &[0, wall_at]);
        assert!(
            found
                .iter()
                .all(|g| !(g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)),
            "{found:?}"
        );
    }

    fn with_upright(corners: [[i32; 3]; 4]) -> (CourseImage, Vec<u32>) {
        let mut image = straight(1, 0, 0);
        let base = image.points.len() as u32;
        image
            .points
            .extend(corners.map(|[x, y, z]| [x * UNIT, y * UNIT, z * UNIT]));
        let mut wall = image.faces[0];
        for k in 0..4 {
            set_dword(&mut wall, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(wall);
        let faces = vec![0, image.faces.len() as u32 - 1];
        (image, faces)
    }

    #[test]
    fn a_wall_going_down_from_the_edge_closes_it_only_where_it_shares_the_edges_line() {
        let rim = |found: &[Gap]| found.iter().any(|g| g.face == 0 && g.from[0] == 0.0);
        // Its top edge is the rim and it goes 10 m down: the surface goes on (down).
        let (image, faces) = with_upright([[0, 50, -4], [0, 50, 4], [0, 40, -4], [0, 40, 4]]);
        assert!(!rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
        // A wall of the same size a metre out, not touching the rim: it does not close it.
        let (image, faces) = with_upright([[-1, 50, -4], [-1, 50, 4], [-1, 40, -4], [-1, 40, 4]]);
        assert!(rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
        // A wall that starts a metre under the rim is near it but not on its line.
        let (image, faces) = with_upright([[0, 49, -4], [0, 49, 4], [0, 40, -4], [0, 40, 4]]);
        assert!(rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
        // Only half of the rim has a wall: the other half stays open.
        let (image, faces) = with_upright([[0, 50, -4], [0, 50, 0], [0, 40, -4], [0, 40, 0]]);
        let found = gaps(&image, (4.0, 0.0), 40.0, &faces);
        let open: Vec<&Gap> = found
            .iter()
            .filter(|g| g.face == 0 && g.from[0] == 0.0)
            .collect();
        assert_eq!(open.len(), 1, "{found:?}");
        assert!(open[0].from[2].min(open[0].to[2]) >= -0.5, "{open:?}");
    }

    #[test]
    fn a_wall_that_reaches_less_than_the_drop_does_not_close_the_edge_and_the_rules_move_it() {
        let rim = |found: &[Gap]| found.iter().any(|g| g.face == 0 && g.from[0] == 0.0);
        // A wall on the rim that goes down 0.2 m: less than the default 0.3 m.
        let (image, faces) = with_upright([[0, 50, -4], [0, 50, 4], [0, 49, -4], [0, 49, 4]]);
        let short = || {
            let mut image = image.clone();
            // 0.2 m down instead of a metre: the wall's lower points move up.
            let n = image.points.len();
            for p in &mut image.points[n - 2..] {
                p[1] = 50 * UNIT - UNIT / 5;
            }
            image
        };
        assert!(rim(&gaps(&short(), (4.0, 0.0), 40.0, &faces)));
        let rules = Rules {
            wall_drop: 0.1,
            ..Rules::default()
        };
        assert!(!rim(&gaps_with(&short(), (4.0, 0.0), 40.0, &faces, rules)));
        // A metre down closes it with the defaults.
        assert!(!rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
    }

    /// Face 0 (x 0 .. 8, z -4 .. 4, at 50 m) of `straight(1)` with one more quad with these corners
    /// (the first two make one edge, the last two the opposite one).
    fn beside(corners: [[i32; 3]; 4]) -> (CourseImage, Vec<u32>) {
        with_upright(corners)
    }

    fn rim_open(image: &CourseImage, faces: &[u32]) -> bool {
        gaps(image, (4.0, 0.0), 40.0, faces)
            .iter()
            .any(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
    }

    #[test]
    fn a_steep_bank_beside_a_flat_top_closes_its_edge() {
        // The bank leaves the rim at 58 degrees (13 m down over 8 m): a probe 0.3 m out along the
        // flat top hangs half a metre over it.
        let (image, faces) = beside([[0, 50, -4], [0, 50, 4], [-8, 37, -4], [-8, 37, 4]]);
        assert!(!rim_open(&image, &faces));
    }

    #[test]
    fn a_narrow_neighbour_closes_the_edge_it_touches() {
        // A strip 0.2 m wide: the probe lands beyond it.
        let (mut image, faces) = beside([[0, 50, -4], [0, 50, 4], [0, 50, -4], [0, 50, 4]]);
        let n = image.points.len();
        for p in &mut image.points[n - 2..] {
            p[0] = -UNIT / 5;
        }
        assert!(!rim_open(&image, &faces));
    }

    #[test]
    fn a_neighbour_a_slit_away_leaves_the_edge_open() {
        // 0.8 m of nothing between the rim and a flat neighbour (x -4 .. -0.8).
        let (mut image, faces) = beside([[0, 50, -4], [0, 50, 4], [-4, 50, -4], [-4, 50, 4]]);
        let n = image.points.len();
        for p in &mut image.points[n - 4..n - 2] {
            p[0] = -4 * UNIT / 5;
        }
        assert!(rim_open(&image, &faces));
    }

    #[test]
    fn a_slit_wider_than_the_touch_leaves_the_edge_open_and_a_hairline_does_not() {
        let neighbour = |slit_mm: i32| {
            let (mut image, faces) = beside([[0, 50, -4], [0, 50, 4], [-4, 50, -4], [-4, 50, 4]]);
            let n = image.points.len();
            for p in &mut image.points[n - 4..n - 2] {
                p[0] = -slit_mm * UNIT / 1000;
            }
            (image, faces)
        };
        // 0.3 m of nothing: the neighbour is within the reach of a probe, but the sky shows between.
        let (image, faces) = neighbour(300);
        assert!(rim_open(&image, &faces));
        // The same slit is none where the rules take a neighbour that near for touching.
        let rules = Rules {
            touch: 0.4,
            ..Rules::default()
        };
        let found = gaps_with(&image, (4.0, 0.0), 40.0, &faces, rules);
        assert!(
            !found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
        );
        // A hairline (2 cm) is no gap.
        let (image, faces) = neighbour(20);
        assert!(!rim_open(&image, &faces));
    }

    #[test]
    fn a_neighbour_along_half_the_edge_leaves_the_other_half_open() {
        // Against the rim for z -4 .. 0 only.
        let (image, faces) = beside([[0, 50, -4], [0, 50, 0], [-4, 50, -4], [-4, 50, 0]]);
        let found = gaps(&image, (4.0, 0.0), 40.0, &faces);
        let open: Vec<&Gap> = found
            .iter()
            .filter(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
            .collect();
        assert_eq!(open.len(), 1, "{found:?}");
        assert!(open[0].from[2].min(open[0].to[2]) >= -0.5, "{open:?}");
    }

    #[test]
    fn an_edge_over_or_under_a_flat_face_is_covered_within_the_reach() {
        // A quad a metre above face 0, covering its rim (x -2 .. 6): the rim is hidden under it.
        let (image, faces) = beside([[-2, 51, -4], [-2, 51, 4], [6, 51, -4], [6, 51, 4]]);
        assert!(!rim_open(&image, &faces));
        // Two metres above, it is a different surface: the rim shows.
        let (image, faces) = beside([[-2, 52, -4], [-2, 52, 4], [6, 52, -4], [6, 52, 4]]);
        assert!(rim_open(&image, &faces));
    }

    #[test]
    fn a_hole_leaves_its_edges_open() {
        // Ground all round a square hole of face 0's size: its four edges are not covered.
        let image = straight(1, 0, 0);
        assert!(gaps(&image, (4.0, 0.0), 40.0, &[0]).len() >= 4);
    }

    #[test]
    fn rules_outside_their_range_or_not_numbers_are_refused() {
        assert_eq!(Rules::default().checked(), Ok(Rules::default()));
        for bad in [0.0, -1.0, 9.0, f64::NAN, f64::INFINITY] {
            for n in 0..5 {
                let mut rules = Rules::default();
                [
                    &mut rules.flat_reach,
                    &mut rules.wall_drop,
                    &mut rules.tolerance,
                    &mut rules.sample_step,
                    &mut rules.touch,
                ][n]
                    .clone_from(&bad);
                assert!(rules.checked().is_err(), "{n} {bad}");
            }
        }
    }

    #[test]
    fn a_point_is_that_far_from_a_segment() {
        let (a, b) = ([0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        assert!((point_segment_distance([2.0, 3.0, 0.0], a, b) - 3.0).abs() < 1e-9);
        assert!((point_segment_distance([-3.0, 4.0, 0.0], a, b) - 5.0).abs() < 1e-9);
        assert!((point_segment_distance([1.0, 1.0, 0.0], a, a) - 2f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn faces_near_leaves_out_markers_and_the_unwanted() {
        let image = straight(2, 0, 0);
        assert_eq!(faces_near(&image, (4.0, 0.0), 8.0, |_| true), vec![0, 1]);
        assert_eq!(faces_near(&image, (4.0, 0.0), 8.0, |n| n != 1), vec![0]);
        assert!(faces_near(&image, (400.0, 0.0), 8.0, |_| true).is_empty());
    }

    #[test]
    fn a_point_over_a_triangle_is_that_far_from_it() {
        let (a, b, c) = ([0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 0.0, 4.0]);
        assert!((point_triangle_distance([1.0, 2.0, 1.0], a, b, c) - 2.0).abs() < 1e-9);
        assert!((point_triangle_distance([-3.0, 0.0, 0.0], a, b, c) - 3.0).abs() < 1e-9);
        assert!((point_triangle_distance([4.0, 0.0, 4.0], a, b, c) - 8f64.sqrt()).abs() < 1e-9);
    }
}
