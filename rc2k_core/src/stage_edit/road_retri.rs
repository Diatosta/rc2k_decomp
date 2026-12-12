//! Well-shaped triangles for the pieces a junction cuts the road into.
//!
//! Where one road's faces are cut by another's, the pieces and the splits at the other road's
//! edge points are fans of needles, and each needle carries the road's whole picture. This lays a
//! connected set of such triangles again: the boundary of the set stays as it is (so no crack
//! opens along its neighbours), the edges inside are flipped toward the better angles, and where
//! a triangle is still thin the longest edge inside is cut in two, until no triangle is thin or
//! the edges are short. The angles are those the triangles have in the picture's own frame (the
//! road's along and across, each in the size of the road's faces): the road's own faces are long
//! and thin on the ground (a rung every 1.3 m across 13 m) and well-shaped there.

use std::collections::{HashMap, HashSet};

/// A point of a mesh: its place on the ground (x, z) and its height, in metres.
pub(super) type Vert = [f64; 3];

/// The least angle, in degrees, a triangle is made to have where it can be.
pub(super) const MIN_ANGLE: f64 = 18.0;
/// An edge shorter than this, in the frame's units (a share of a face of the road), is not cut in
/// two.
const MIN_EDGE: f64 = 0.7;
/// A triangle whose height over its longest side is less than this, in metres, is a sliver.
const MIN_WIDTH: f64 = 0.05;
/// The share of a triangle each corner's weight at a point put in it is at least.
const INSIDE: f64 = 0.1;
/// How near a new point may be to an edge of the outline, as a share of the edge's length (the edge
/// is not cut, so a point nearer would leave a sliver along it).
const CLEAR: f64 = 0.15;
/// The most points a set of triangles gets.
const MOST_NEW: usize = 400;
/// The least area, in square metres, a triangle made by a flip or a cut has.
const MIN_AREA: f64 = 1.0e-6;

/// How a road's faces are laid out: the place the frame starts at, the unit direction along the
/// road, and how many metres a face has along it and across it (the frame's units).
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub origin: [f64; 2],
    pub along: [f64; 2],
    pub size: [f64; 2],
}

impl Frame {
    /// A place on the ground (x, z) in the frame's units.
    pub(super) fn warp(&self, p: Vert) -> Vert {
        let (dx, dz) = (p[0] - self.origin[0], p[2] - self.origin[1]);
        [
            (dx * self.along[0] + dz * self.along[1]) / self.size[0],
            p[1],
            (-dx * self.along[1] + dz * self.along[0]) / self.size[1],
        ]
    }
}

/// The mesh the work is done on: triangles (point numbers, counter-clockwise in the frame).
struct Mesh {
    /// The points on the ground, in metres.
    points: Vec<Vert>,
    /// The same points in the frame's units: the angles are measured there.
    warped: Vec<Vert>,
    frame: Frame,
    tris: Vec<[usize; 3]>,
}

fn sorted(mut t: [usize; 3]) -> [usize; 3] {
    t.sort_unstable();
    t
}

fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

fn turn(a: Vert, b: Vert, c: Vert) -> f64 {
    (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])
}

fn length(a: Vert, b: Vert) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The angle at `a` of the triangle (a, b, c), in degrees.
fn angle(a: Vert, b: Vert, c: Vert) -> f64 {
    let (u, v) = ([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]]);
    let cross = u[0] * v[1] - u[1] * v[0];
    let dot = u[0] * v[0] + u[1] * v[1];
    crate::math::portable::atan2(cross.abs(), dot).to_degrees()
}

/// A triangle's three angles, smallest first.
fn angles(a: Vert, b: Vert, c: Vert) -> [f64; 3] {
    let mut out = [angle(a, b, c), angle(b, c, a), angle(c, a, b)];
    out.sort_by(f64::total_cmp);
    out
}

impl Mesh {
    /// The corners of triangle `t` in the frame's units.
    fn at(&self, t: usize) -> [Vert; 3] {
        self.tris[t].map(|p| self.warped[p])
    }

    /// The corners of triangle `t` in metres.
    fn on_ground(&self, t: usize) -> [Vert; 3] {
        self.tris[t].map(|p| self.points[p])
    }

    /// The triangles on each edge.
    fn edges(&self) -> HashMap<(usize, usize), Vec<usize>> {
        let mut map: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (n, t) in self.tris.iter().enumerate() {
            for k in 0..3 {
                map.entry(key(t[k], t[(k + 1) % 3])).or_default().push(n);
            }
        }
        map
    }

    /// The point of triangle `t` that is not on the edge (`a`, `b`).
    fn opposite(&self, t: usize, a: usize, b: usize) -> usize {
        *self.tris[t]
            .iter()
            .find(|&&p| p != a && p != b)
            .expect("a triangle has three points")
    }

    /// Flips every inside edge whose flip gives the two triangles better angles (the smallest of
    /// the six angles larger, then the next ones), until none does.
    fn flip_to_better_angles(&mut self) {
        for _ in 0..self.tris.len() * 8 + 16 {
            let edges = self.edges();
            let mut flipped = false;
            let mut keys: Vec<&(usize, usize)> = edges.keys().collect();
            keys.sort();
            for &(a, b) in keys {
                let users = &edges[&(a, b)];
                if users.len() != 2 {
                    continue;
                }
                let (t1, t2) = (users[0], users[1]);
                let (c, d) = (self.opposite(t1, a, b), self.opposite(t2, a, b));
                let (pa, pb, pc, pd) = (
                    self.warped[a],
                    self.warped[b],
                    self.warped[c],
                    self.warped[d],
                );
                // The new edge (c, d) is inside the quadrilateral only if it is convex.
                if turn(pc, pd, pa).abs() < MIN_AREA * 2.0
                    || turn(pc, pd, pb).abs() < MIN_AREA * 2.0
                    || turn(pc, pd, pa) * turn(pc, pd, pb) >= 0.0
                {
                    continue;
                }
                let before: Vec<f64> = {
                    let mut v: Vec<f64> = angles(pa, pb, pc)
                        .into_iter()
                        .chain(angles(pb, pa, pd))
                        .collect();
                    v.sort_by(f64::total_cmp);
                    v
                };
                let after: Vec<f64> = {
                    let mut v: Vec<f64> = angles(pc, pd, pa)
                        .into_iter()
                        .chain(angles(pd, pc, pb))
                        .collect();
                    v.sort_by(f64::total_cmp);
                    v
                };
                let better = before
                    .iter()
                    .zip(&after)
                    .find(|(x, y)| (**x - **y).abs() > 1.0e-7)
                    .is_some_and(|(x, y)| y > x);
                if better {
                    // The first triangle goes round a then b or b then a; the quadrilateral's
                    // corners in order are that edge's ends, d, then c.
                    let a_first =
                        (0..3).any(|k| self.tris[t1][k] == a && self.tris[t1][(k + 1) % 3] == b);
                    let (first, second) = if a_first { (a, b) } else { (b, a) };
                    self.tris[t1] = [c, first, d];
                    self.tris[t2] = [d, second, c];
                    flipped = true;
                    break;
                }
            }
            if !flipped {
                return;
            }
        }
    }

    /// The total angle of the triangles round a point, in degrees.
    fn angle_at(&self, p: usize) -> f64 {
        self.tris
            .iter()
            .filter(|t| t.contains(&p))
            .map(|t| {
                let k = t.iter().position(|&q| q == p).unwrap_or(0);
                angle(
                    self.warped[p],
                    self.warped[t[(k + 1) % 3]],
                    self.warped[t[(k + 2) % 3]],
                )
            })
            .sum()
    }

    /// The triangle, among those with an angle below `MIN_ANGLE` that cutting could mend, with the
    /// smallest angle, and the longest edge inside it that is long enough to cut.
    fn worst(
        &self,
        edges: &HashMap<(usize, usize), Vec<usize>>,
        left: &HashSet<[usize; 3]>,
    ) -> Option<(usize, usize, usize)> {
        let mut best: Option<(f64, usize, usize, usize)> = None;
        for (n, t) in self.tris.iter().enumerate() {
            if left.contains(&sorted(*t)) {
                continue;
            }
            let ps = self.at(n);
            let small = (0..3)
                .map(|k| (angle(ps[k], ps[(k + 1) % 3], ps[(k + 2) % 3]), k))
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .expect("three angles");
            if small.0 >= MIN_ANGLE || best.is_some_and(|(s, ..)| s <= small.0) {
                continue;
            }
            // A sliver lying along its neighbours' edges (no width to cut) is left as it is.
            let ground = self.on_ground(n);
            let widest = (0..3)
                .map(|k| length(ground[k], ground[(k + 1) % 3]))
                .fold(0.0, f64::max);
            if turn(ground[0], ground[1], ground[2]).abs() / widest < MIN_WIDTH {
                continue;
            }
            // A point whose whole angle is no more than twice the least cannot be mended.
            if self.angle_at(t[small.1]) <= MIN_ANGLE * 2.0 {
                continue;
            }
            let longest = (0..3)
                .filter_map(|k| {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let inside = edges.get(&key(a, b)).is_some_and(|u| u.len() == 2);
                    let l = length(self.warped[a], self.warped[b]);
                    (inside && l > MIN_EDGE).then_some((l, a, b))
                })
                .max_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((_, a, b)) = longest {
                best = Some((small.0, n, a, b));
            }
        }
        best.map(|(_, n, a, b)| (n, a, b))
    }

    /// The place at the middle of the circle through the corners of triangle `t`, with its height,
    /// when that lies well inside the triangle.
    fn circumcentre_inside(&self, t: usize) -> Option<(Vert, Vert)> {
        let [a, b, c] = self.at(t);
        let d = 2.0 * (a[0] * (b[2] - c[2]) + b[0] * (c[2] - a[2]) + c[0] * (a[2] - b[2]));
        if d.abs() < 1.0e-12 {
            return None;
        }
        let (aa, bb, cc) = (
            a[0] * a[0] + a[2] * a[2],
            b[0] * b[0] + b[2] * b[2],
            c[0] * c[0] + c[2] * c[2],
        );
        let x = (aa * (b[2] - c[2]) + bb * (c[2] - a[2]) + cc * (a[2] - b[2])) / d;
        let z = (aa * (c[0] - b[0]) + bb * (a[0] - c[0]) + cc * (b[0] - a[0])) / d;
        // Weights of the corners at the place; all must be above a share of the triangle.
        let area = turn(a, b, c);
        let wa = turn([x, 0.0, z], b, c) / area;
        let wb = turn(a, [x, 0.0, z], c) / area;
        let wc = 1.0 - wa - wb;
        if wa.min(wb).min(wc) < INSIDE {
            return None;
        }
        let tri = self.on_ground(t);
        let at = [0, 1, 2].map(|k| wa * tri[0][k] + wb * tri[1][k] + wc * tri[2][k]);
        Some(([x, a[1] * wa + b[1] * wb + c[1] * wc, z], at))
    }

    /// Whether a place (in the frame's units) is at least `CLEAR` of an edge's length from every
    /// edge of the outline.
    fn clear_of_outline(&self, edges: &HashMap<(usize, usize), Vec<usize>>, at: Vert) -> bool {
        edges
            .iter()
            .filter(|(_, u)| u.len() == 1)
            .all(|(&(a, b), _)| {
                let (pa, pb) = (self.warped[a], self.warped[b]);
                let (dx, dz) = (pb[0] - pa[0], pb[2] - pa[2]);
                let len2 = dx * dx + dz * dz;
                let t = if len2 > 0.0 {
                    (((at[0] - pa[0]) * dx + (at[2] - pa[2]) * dz) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (nx, nz) = (pa[0] + dx * t, pa[2] + dz * t);
                ((at[0] - nx).powi(2) + (at[2] - nz).powi(2)).sqrt() >= CLEAR * len2.sqrt()
            })
    }

    /// Puts a new point (`warped` in the frame's units, `ground` in metres) in triangle `t`, which
    /// becomes three.
    fn put_in(&mut self, t: usize, warped: Vert, ground: Vert) {
        let m = self.points.len();
        self.points.push(ground);
        self.warped.push(warped);
        let [a, b, c] = self.tris[t];
        self.tris[t] = [a, b, m];
        self.tris.push([b, c, m]);
        self.tris.push([c, a, m]);
    }

    /// Cuts the inside edge (`a`, `b`) in two at its middle, and the two triangles on it each in two.
    fn cut(&mut self, edges: &HashMap<(usize, usize), Vec<usize>>, a: usize, b: usize) {
        let users = edges[&key(a, b)].clone();
        let (pa, pb) = (self.points[a], self.points[b]);
        let m = self.points.len();
        let middle = [
            (pa[0] + pb[0]) / 2.0,
            (pa[1] + pb[1]) / 2.0,
            (pa[2] + pb[2]) / 2.0,
        ];
        self.points.push(middle);
        self.warped.push(self.frame.warp(middle));
        for t in users {
            let c = self.opposite(t, a, b);
            let tri = self.tris[t];
            // The triangle goes round a then b or b then a; both halves keep its way round.
            let a_first = (0..3).any(|k| tri[k] == a && tri[(k + 1) % 3] == b);
            let (first, second) = if a_first { (a, b) } else { (b, a) };
            self.tris[t] = [first, m, c];
            self.tris.push([m, second, c]);
        }
    }
}

/// The triangles `tris` of `points` (a connected set that lies on the ground without overlap, each
/// either way round) laid again with better angles in `frame`, all counter-clockwise in it. The
/// set's outline is kept as it is: its points are the first of the result's, and no point lies on
/// an outline edge. Returns the points (the given ones, then the new ones) and the triangles, or
/// none when the set is not one a remesh can do (an edge with three triangles) or was fine as it
/// is.
pub(super) fn retriangulate(
    points: &[Vert],
    tris: &[[usize; 3]],
    frame: Frame,
) -> Option<(Vec<Vert>, Vec<[usize; 3]>)> {
    let mut mesh = Mesh {
        points: points.to_vec(),
        warped: points.iter().map(|&p| frame.warp(p)).collect(),
        frame,
        tris: Vec::with_capacity(tris.len()),
    };
    for t in tris {
        let area = turn(mesh.warped[t[0]], mesh.warped[t[1]], mesh.warped[t[2]]);
        if area == 0.0 {
            return None;
        }
        mesh.tris
            .push(if area > 0.0 { *t } else { [t[0], t[2], t[1]] });
    }
    if mesh.edges().values().any(|u| u.len() > 2) {
        return None;
    }
    let thin = |mesh: &Mesh| {
        (0..mesh.tris.len()).any(|n| {
            let ps = mesh.at(n);
            angles(ps[0], ps[1], ps[2])[0] < MIN_ANGLE
        })
    };
    if !thin(&mesh) {
        return None;
    }
    mesh.flip_to_better_angles();
    // Triangles a point could not be put in without a sliver beside the outline are left.
    let mut left: HashSet<[usize; 3]> = HashSet::new();
    for _ in 0..MOST_NEW * 4 {
        if mesh.points.len() >= points.len() + MOST_NEW {
            break;
        }
        let edges = mesh.edges();
        let Some((t, a, b)) = mesh.worst(&edges, &left) else {
            break;
        };
        // A needle is cut where the circle through its corners has its middle (there is room for
        // a well-shaped triangle); where that is not inside it, its longest inside edge is cut.
        let middle = || {
            let (pa, pb) = (mesh.warped[a], mesh.warped[b]);
            [
                (pa[0] + pb[0]) / 2.0,
                (pa[1] + pb[1]) / 2.0,
                (pa[2] + pb[2]) / 2.0,
            ]
        };
        match mesh.circumcentre_inside(t) {
            Some((warped, ground)) if mesh.clear_of_outline(&edges, warped) => {
                mesh.put_in(t, warped, ground);
            }
            _ if mesh.clear_of_outline(&edges, middle()) => mesh.cut(&edges, a, b),
            _ => {
                left.insert(sorted(mesh.tris[t]));
                continue;
            }
        }
        mesh.flip_to_better_angles();
    }
    // Every triangle has an area.
    if (0..mesh.tris.len()).any(|n| {
        let ps = mesh.on_ground(n);
        turn(ps[0], ps[1], ps[2]).abs() < MIN_AREA * 2.0
    }) {
        return None;
    }
    Some((mesh.points, mesh.tris))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frame of metres.
    const FLAT: Frame = Frame {
        origin: [0.0, 0.0],
        along: [1.0, 0.0],
        size: [1.0, 1.0],
    };

    /// A fan of needles from the corner `apex` to points along a base of `n` steps of 1.3 m.
    fn needle_fan(n: usize) -> (Vec<Vert>, Vec<[usize; 3]>) {
        let mut points = vec![[0.0, 0.0, 6.0]];
        for k in 0..=n {
            points.push([k as f64 * 1.3, 0.0, 0.0]);
        }
        // Counter-clockwise seen from above, x to the right and z up.
        let tris = (0..n).map(|k| [0, k + 1, k + 2]).collect();
        (points, tris)
    }

    /// How many triangles have an angle under ten degrees.
    fn thin(points: &[Vert], tris: &[[usize; 3]]) -> usize {
        tris.iter()
            .filter(|t| angles(points[t[0]], points[t[1]], points[t[2]])[0] < 10.0)
            .count()
    }

    #[test]
    fn a_fan_of_needles_is_laid_again_with_fewer_thin_triangles_and_the_same_outline() {
        let (points, tris) = needle_fan(10);
        let (new_points, new) =
            retriangulate(&points, &tris, FLAT).expect("thin triangles are laid again");
        assert!(
            thin(&new_points, &new) < thin(&points, &tris),
            "{} then {}",
            thin(&points, &tris),
            thin(&new_points, &new)
        );
        // The outline is the same: the old points are kept, the new ones lie inside.
        assert_eq!(&new_points[..points.len()], &points[..]);
        let area = |p: &[Vert], t: &[[usize; 3]]| -> f64 {
            t.iter()
                .map(|t| turn(p[t[0]], p[t[1]], p[t[2]]).abs() / 2.0)
                .sum()
        };
        assert!((area(&points, &tris) - area(&new_points, &new)).abs() < 1.0e-6);
        for p in &new_points[points.len()..] {
            // Inside the triangle of the apex and the two ends of the base.
            assert!(p[2] > 1.0e-6, "{p:?} is on the base");
        }
        // No edge of the outline has a point put on it.
        let outline: Vec<[usize; 2]> = vec![[1, 11], [0, 1], [11, 0]];
        for t in &new {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                for p in 0..new_points.len() {
                    if p == a || p == b || p < points.len() {
                        continue;
                    }
                    for e in &outline {
                        let on =
                            turn(new_points[e[0]], new_points[e[1]], new_points[p]).abs() < 1.0e-9;
                        assert!(!on, "point {p} lies on the outline");
                    }
                }
            }
        }
    }

    #[test]
    fn well_shaped_triangles_are_left_alone() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [2.0, 0.0, 3.0],
            [6.0, 0.0, 3.0],
        ];
        let tris = vec![[0, 1, 2], [1, 3, 2]];
        assert!(retriangulate(&points, &tris, FLAT).is_none());
    }

    #[test]
    fn triangles_given_either_way_round_come_out_counter_clockwise() {
        let (points, mut tris) = needle_fan(6);
        tris[1] = [tris[1][0], tris[1][2], tris[1][1]];
        let (new_points, new) = retriangulate(&points, &tris, FLAT).expect("laid again");
        assert!(
            new.iter()
                .all(|t| turn(new_points[t[0]], new_points[t[1]], new_points[t[2]]) > 0.0)
        );
    }
}
