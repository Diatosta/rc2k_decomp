//! Where a solid fence's wall can stand on the edges the ground faces already have, so that the
//! ground is not cut there. The game's walls are the borders of faces: a face on one side of an edge
//! has one wall bit and the face on the other side the other, and nothing is cut. A fence line that
//! runs along (within `SNAP` metres of) a run of such edges is made solid by those edges: the faces
//! on its two sides carry the bits, and only the stretches of the line that are not on an edge are
//! cut (`lines_cut`).

use super::image::{CourseImage, FaceBytes, PointUsers, is_drawn};
use super::look::{Look, WALL_A, WALL_B};
use std::collections::HashMap;

/// How far, in metres, a line is moved to lie on a corner of the ground: the line's solid part is
/// at most this far from the drawn fence.
pub const SNAP: f64 = 0.3;
/// How far, in metres, a simplified line may be from the line it simplifies.
pub const SIMPLIFY: f64 = 0.03;
/// The share of a face's normal that has to point up for the face to carry a wall (as the wall
/// tool's).
const FLAT_ABOVE: f64 = 0.5;

/// A stretch of the line that is an edge of the ground: the faces on its two sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeSeg {
    /// The edge's two ends (places in metres) in the way the line runs.
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// The face on the line's left (it carries `WALL_A`) and on its right (`WALL_B`).
    pub left: u32,
    pub right: u32,
    /// The numbers of the two points of the edge.
    pub points: (u32, u32),
}

/// A line split into the stretches that stand on existing edges and the runs that have to be cut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapped {
    /// The runs of the line that are not on an edge: each a polyline of two or more places.
    pub runs: Vec<Vec<[f64; 2]>>,
    /// The stretches that are edges.
    pub edges: Vec<EdgeSeg>,
}

impl Snapped {
    /// The wall bits the edges give each face.
    pub fn bits(&self) -> HashMap<u32, u16> {
        let mut bits: HashMap<u32, u16> = HashMap::new();
        for e in &self.edges {
            *bits.entry(e.left).or_default() |= WALL_A;
            *bits.entry(e.right).or_default() |= WALL_B;
        }
        bits
    }
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The path with the places dropped that lie within `SIMPLIFY` of the line between the places kept
/// (Douglas and Peucker), so that a straight line sampled every few metres is one segment.
pub fn simplified(path: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if path.len() < 3 {
        return path.to_vec();
    }
    let mut keep = vec![false; path.len()];
    keep[0] = true;
    keep[path.len() - 1] = true;
    let mut stack = vec![(0, path.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (p, q) = (path[a], path[b]);
        let length = distance(p, q);
        let far = |k: usize| -> f64 {
            if length < 1.0e-12 {
                distance(path[k], p)
            } else {
                ((q[0] - p[0]) * (path[k][1] - p[1]) - (q[1] - p[1]) * (path[k][0] - p[0])).abs()
                    / length
            }
        };
        let worst = (a + 1..b).max_by(|&i, &j| far(i).total_cmp(&far(j)));
        if let Some(k) = worst
            && far(k) > SIMPLIFY
        {
            keep[k] = true;
            stack.push((a, k));
            stack.push((k, b));
        }
    }
    path.iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|(p, _)| *p)
        .collect()
}

/// The edges (pairs of point numbers) of a face, round its ring: the four of a quad in the
/// game's corner order (0 1, 1 3, 3 2, 2 0), three of a triangle.
pub fn ring_edges(numbers: &[u32]) -> Vec<(u32, u32)> {
    match *numbers {
        [a, b, c, d] => vec![(a, b), (b, d), (d, c), (c, a)],
        [a, b, c] => vec![(a, b), (b, c), (c, a)],
        _ => Vec::new(),
    }
}

pub(super) fn place(image: &CourseImage, n: u32) -> [f64; 2] {
    let p = image.points[n as usize];
    let unit = f64::from(super::image::UNIT);
    [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
}

pub(super) fn is_ground(image: &CourseImage, bytes: &FaceBytes) -> bool {
    is_drawn(bytes)
        && super::describe::flatness(image, bytes).is_some_and(|share| share > FLAT_ABOVE)
}

fn centre(image: &CourseImage, face: u32) -> [f64; 2] {
    let numbers = image.corner_numbers(&image.faces[face as usize]);
    let n = numbers.len().max(1) as f64;
    numbers.iter().fold([0.0, 0.0], |c, &p| {
        let q = place(image, p);
        [c[0] + q[0] / n, c[1] + q[1] / n]
    })
}

/// The two ground faces that have the edge between points `u` and `w` as one of their edges, when
/// `usable` holds of both and there are no others.
pub(super) fn faces_of_edge(
    image: &CourseImage,
    users: &PointUsers,
    usable: &dyn Fn(u32) -> bool,
    (u, w): (u32, u32),
) -> Option<[u32; 2]> {
    let mut found: Vec<u32> = Vec::new();
    for &f in users.of(u) {
        let bytes = &image.faces[f as usize];
        if !is_ground(image, bytes) || !users.of(w).contains(&f) {
            continue;
        }
        let numbers = image.corner_numbers(bytes);
        let on_ring = ring_edges(&numbers)
            .iter()
            .any(|&(a, b)| (a, b) == (u, w) || (a, b) == (w, u));
        if on_ring {
            found.push(f);
        }
    }
    match found[..] {
        [a, b] if usable(a) && usable(b) => Some([a, b]),
        _ => None,
    }
}

/// The line `path` (places in metres) split into stretches along existing edges and runs to cut.
/// A corner of a face within `SNAP` of the line is taken as a place of the line, and two such
/// places that an edge joins make the stretch between them an edge. `usable` says which faces may
/// carry a wall bit (the ones that may be cut).
pub fn snap(
    path: &[[f64; 2]],
    image: &CourseImage,
    users: &PointUsers,
    usable: &dyn Fn(u32) -> bool,
) -> Snapped {
    let path = simplified(path);
    let whole = || Snapped {
        runs: vec![path.clone()],
        edges: Vec::new(),
    };
    if path.len() < 2 {
        return whole();
    }
    // The corners of the usable ground faces.
    let mut corners: Vec<(u32, [f64; 2])> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for f in 0..image.faces.len() as u32 {
        if !usable(f) || !is_ground(image, &image.faces[f as usize]) {
            continue;
        }
        for p in image.corner_numbers(&image.faces[f as usize]) {
            if seen.insert(p) {
                corners.push((p, place(image, p)));
            }
        }
    }
    // The places of the line: its own, each taken to the nearest corner within reach, and the corners
    // beside it, in order along each segment.
    let nearest = |at: [f64; 2]| -> Option<(u32, [f64; 2])> {
        corners
            .iter()
            .filter(|(_, c)| distance(*c, at) <= SNAP)
            .min_by(|a, b| distance(a.1, at).total_cmp(&distance(b.1, at)))
            .copied()
    };
    let nodes: Vec<(Option<u32>, [f64; 2])> = path
        .iter()
        .map(|&p| match nearest(p) {
            Some((id, c)) => (Some(id), c),
            None => (None, p),
        })
        .collect();
    let mut places: Vec<(Option<u32>, [f64; 2])> = vec![nodes[0]];
    for k in 0..path.len() - 1 {
        let (a, b) = (path[k], path[k + 1]);
        let length = distance(a, b);
        if length > 1.0e-9 {
            let d = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
            let along = |c: [f64; 2]| (c[0] - a[0]) * d[0] + (c[1] - a[1]) * d[1];
            let across = |c: [f64; 2]| ((c[0] - a[0]) * d[1] - (c[1] - a[1]) * d[0]).abs();
            let (t0, t1) = (along(nodes[k].1), along(nodes[k + 1].1));
            let mut between: Vec<(f64, u32, [f64; 2])> = corners
                .iter()
                .filter(|(id, c)| {
                    let t = along(*c);
                    across(*c) <= SNAP
                        && t > t0 + 1.0e-9
                        && t < t1 - 1.0e-9
                        && Some(*id) != nodes[k].0
                        && Some(*id) != nodes[k + 1].0
                })
                .map(|(id, c)| (along(*c), *id, *c))
                .collect();
            between.sort_by(|a, b| a.0.total_cmp(&b.0));
            places.extend(between.into_iter().map(|(_, id, c)| (Some(id), c)));
        }
        places.push(nodes[k + 1]);
    }
    places.dedup_by(|b, a| match (a.0, b.0) {
        (Some(x), Some(y)) => x == y,
        _ => distance(a.1, b.1) < 1.0e-9,
    });
    split(&places, image, users, usable)
}

/// The places of a line (each a corner's point number when it is on a corner, with its place in
/// metres) split into the stretches between two corners that an edge joins, which stand on that edge,
/// and the runs between the others, which are cut. A line that is nowhere on an edge, or whose edges
/// would give a wall elsewhere too, is one run.
pub fn split(
    places: &[(Option<u32>, [f64; 2])],
    image: &CourseImage,
    users: &PointUsers,
    usable: &dyn Fn(u32) -> bool,
) -> Snapped {
    let whole = || Snapped {
        runs: vec![places.iter().map(|p| p.1).collect()],
        edges: Vec::new(),
    };
    let mut out = Snapped::default();
    let mut run: Vec<[f64; 2]> = Vec::new();
    for pair in places.windows(2) {
        let ((ia, a), (ib, b)) = (pair[0], pair[1]);
        let edge = match (ia, ib) {
            (Some(u), Some(w)) => faces_of_edge(image, users, usable, (u, w)).map(|f| (u, w, f)),
            _ => None,
        };
        match edge {
            Some((u, w, faces)) => {
                if run.len() >= 2 {
                    out.runs.push(std::mem::take(&mut run));
                } else {
                    run.clear();
                }
                // The left face is the one whose middle is on the left of the way the line runs.
                let side = |f: u32| -> f64 {
                    let c = centre(image, f);
                    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
                };
                let (left, right) = if side(faces[0]) > side(faces[1]) {
                    (faces[0], faces[1])
                } else {
                    (faces[1], faces[0])
                };
                out.edges.push(EdgeSeg {
                    from: a,
                    to: b,
                    left,
                    right,
                    points: (u, w),
                });
            }
            None => {
                if run.is_empty() {
                    run.push(a);
                }
                run.push(b);
            }
        }
    }
    if run.len() >= 2 {
        out.runs.push(run);
    }
    if out.edges.is_empty() {
        return whole();
    }
    // The bits given to the faces on the edges must make a wall nowhere else: a face that is on both
    // sides of the line, or that meets a face with the other bit across an edge the line is not on.
    if makes_other_walls(image, users, &out) {
        return whole();
    }
    out
}

/// Whether the wall bits the edges of `snapped` give make a wall (two faces that have both bits
/// between them) at an edge that is not one of the line's.
fn makes_other_walls(image: &CourseImage, users: &PointUsers, snapped: &Snapped) -> bool {
    let bits = snapped.bits();
    let of = |f: u32| -> u16 {
        (Look::of(&image.faces[f as usize]).switches & (WALL_A | WALL_B))
            | bits.get(&f).copied().unwrap_or(0)
    };
    let own = |(u, w): (u32, u32)| {
        snapped
            .edges
            .iter()
            .any(|e| e.points == (u, w) || e.points == (w, u))
    };
    for &f in bits.keys() {
        let bytes = &image.faces[f as usize];
        if of(f) == WALL_A | WALL_B {
            return true;
        }
        for (u, w) in ring_edges(&image.corner_numbers(bytes)) {
            if own((u, w)) {
                continue;
            }
            for &g in users.of(u) {
                if g != f
                    && users.of(w).contains(&g)
                    && is_drawn(&image.faces[g as usize])
                    && of(f) | of(g) == WALL_A | WALL_B
                {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_line_is_one_segment_and_a_bend_stays() {
        let line: Vec<[f64; 2]> = (0..=10).map(|k| [f64::from(k) * 2.0, 0.0]).collect();
        assert_eq!(simplified(&line), vec![[0.0, 0.0], [20.0, 0.0]]);
        let mut bent = line.clone();
        bent.extend((1..=5).map(|k| [20.0, f64::from(k) * 2.0]));
        assert_eq!(
            simplified(&bent),
            vec![[0.0, 0.0], [20.0, 0.0], [20.0, 10.0]]
        );
        // A gentle curve keeps the places it needs to stay within the tolerance.
        let arc: Vec<[f64; 2]> = (0..=20)
            .map(|k| {
                let x = f64::from(k) * 2.0;
                [x, x * x / 400.0]
            })
            .collect();
        let s = simplified(&arc);
        assert!(s.len() > 2 && s.len() < arc.len());
    }

    use super::super::image::{FACE, HEADER, UNIT, set_dword};
    use super::super::look::{Look, WALL_A, WALL_B};

    /// A flat course of `nx` by `nz` quads of 10 metres from the origin, with the corners shared.
    fn grid(nx: u32, nz: u32) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        for j in 0..=nz {
            for i in 0..=nx {
                image
                    .points
                    .push([i as i32 * 10 * UNIT, 50 * UNIT, j as i32 * 10 * UNIT]);
            }
        }
        let at = |i: u32, j: u32| j * (nx + 1) + i;
        for j in 0..nz {
            for i in 0..nx {
                let mut quad = [0u8; FACE];
                quad[1] = 3;
                for (k, p) in [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)]
                    .into_iter()
                    .enumerate()
                {
                    set_dword(&mut quad, 4 + 4 * k, p);
                }
                image.faces.push(quad);
            }
        }
        image
    }

    fn all(_: u32) -> bool {
        true
    }

    #[test]
    fn a_line_along_shared_edges_stands_on_them_and_cuts_nothing() {
        let image = grid(3, 3);
        let users = image.point_users();
        // x 10 from z 0 to z 30, a little off the edges' places.
        let line = [[10.1, 0.0], [10.1, 30.0]];
        let snapped = snap(&line, &image, &users, &all);
        assert!(snapped.runs.is_empty(), "{snapped:?}");
        assert_eq!(snapped.edges.len(), 3);
        let bits = snapped.bits();
        // Facing +z, the left of the line is -x: quads 0, 3, 6 (column 0) carry WALL_A.
        for f in [0, 3, 6] {
            assert_eq!(bits[&f], WALL_A, "face {f}");
        }
        for f in [1, 4, 7] {
            assert_eq!(bits[&f], WALL_B, "face {f}");
        }
        assert_eq!(bits.len(), 6);
    }

    #[test]
    fn a_line_across_the_faces_is_cut_and_one_that_ends_mid_face_runs_on_to_it() {
        let image = grid(3, 3);
        let users = image.point_users();
        let across = [[3.0, 5.0], [27.0, 5.0]];
        let snapped = snap(&across, &image, &users, &all);
        assert!(snapped.edges.is_empty());
        assert_eq!(snapped.runs, vec![vec![[3.0, 5.0], [27.0, 5.0]]]);
        // Along an edge from the middle of a face: the part not on the edge is a run.
        let part = [[10.0, 5.0], [10.0, 30.0]];
        let snapped = snap(&part, &image, &users, &all);
        assert_eq!(snapped.edges.len(), 2);
        assert_eq!(snapped.runs.len(), 1);
    }

    #[test]
    fn bits_that_would_make_a_wall_elsewhere_are_not_used() {
        let mut image = grid(3, 3);
        // Face 2 (column 2, row 0) already has the wall bit the line would give face 1's right.
        let mut look = Look::of(&image.faces[2]);
        look.switches |= WALL_A;
        look.put(&mut image.faces[2]);
        let users = image.point_users();
        let line = [[10.0, 0.0], [10.0, 10.0]];
        let snapped = snap(&line, &image, &users, &all);
        // Face 1 would take WALL_B, and it meets face 2 (WALL_A) across x 20: a wall there.
        assert!(snapped.edges.is_empty());
        assert_eq!(snapped.runs.len(), 1);
    }
}
