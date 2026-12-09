//! A fence line that snaps to the ground's corners: each point of the line goes to the nearest
//! corner of the ground within a reach, and between two such corners the line follows the ground's
//! own edges (the shortest way along them, preferring the way the line goes), so that the wall
//! stands on edges the faces already have and divides nothing (`lines_snap`).

use super::image::{CourseImage, PointUsers};
use super::lines_snap::{faces_of_edge, is_ground, place, ring_edges};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// The default reach, in millimetres, within which a point of a line is taken to a corner.
pub const DEFAULT_REACH: i32 = 3000;
/// The least and the most reach, in millimetres.
pub const LEAST_REACH: i32 = 100;
pub const MOST_REACH: i32 = 20_000;
/// The cell of the corner index, in metres.
const CELL: f64 = 8.0;
/// The millimetres in a metre.
const MM_IN_METRE: f64 = 1000.0;
/// How much dearer a way along the ground's edges may be than the straight line between its ends
/// (a factor), and the slack added to that, in metres, before the search gives up.
const DETOUR: f64 = 4.0;
/// How far from the straight stretch a way along edges may stray: the greater of this many metres
/// and `STRAY_PART` of the stretch's length; and how much longer than the stretch it may be (a factor).
const STRAY_LEAST: f64 = 1.0;
const STRAY_PART: f64 = 0.05;
const LONGER: f64 = 1.03;
const SLACK: f64 = 30.0;

/// The corner of `corners` (number and place in metres) that a line of sight passes nearest to, within
/// `reach` metres of the line, among those `seen` says can be seen from the eye (a corner behind or
/// under the ground the line meets is not one): what a click on a corner means, whatever the height
/// the corner stands at. The line starts at `eye` and goes along `way` (a unit vector); a corner
/// behind the eye does not count. A tie goes to the nearer, then the lower number.
pub fn nearest_to_ray(
    corners: &[(u32, [f64; 3])],
    eye: [f64; 3],
    way: [f64; 3],
    reach: f64,
    seen: &dyn Fn(u32, [f64; 3]) -> bool,
) -> Option<u32> {
    let mut near: Vec<(f64, f64, u32, [f64; 3])> = corners
        .iter()
        .filter_map(|&(k, p)| {
            let to = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
            let along = to[0] * way[0] + to[1] * way[1] + to[2] * way[2];
            let square = to[0] * to[0] + to[1] * to[1] + to[2] * to[2];
            let off = (square - along * along).max(0.0).sqrt();
            (along > 0.0 && off <= reach).then_some((off, along, k, p))
        })
        .collect();
    near.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    near.into_iter()
        .find(|&(_, _, k, p)| seen(k, p))
        .map(|c| c.2)
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The corners of the ground that edges join, with the edges: an edge counts where exactly two
/// faces that may carry a wall bit have it between them (the edges a wall can stand on).
pub struct CornerGraph {
    at: HashMap<u32, [f64; 2]>,
    next: HashMap<u32, Vec<u32>>,
    /// Every edge of a usable ground face, those one face has (the ground's boundary) included.
    rim: HashMap<u32, Vec<u32>>,
    index: HashMap<(i32, i32), Vec<u32>>,
}

/// A line made to follow the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Followed {
    /// The line's places in order: a corner's point number where it is on one, and its place in
    /// metres. Two corners next to each other are joined by an edge, except where `loose` counts.
    pub places: Vec<(Option<u32>, [f64; 2])>,
    /// For each place, whether the stretch to it from the one before runs along one of the ground's
    /// edges (always false for the first place).
    pub on_edge: Vec<bool>,
    /// Where each of the line's own points went: to a corner, or nowhere (`None`).
    pub points: Vec<Option<[f64; 2]>>,
    /// The points that no corner was within reach of, and the stretches between two corners that
    /// no edges join (the fence cuts the ground there).
    pub loose: usize,
}

impl CornerGraph {
    /// The graph of the ground of `image`; `usable` says which faces may carry a wall bit. Every
    /// corner of a usable ground face can be snapped to, one on the ground's own boundary (the foot
    /// of an existing wall, say) or where more than two faces meet at an edge included: such a
    /// corner has no edges to follow, so a way to or from it is the straight line.
    pub fn new(image: &CourseImage, users: &PointUsers, usable: &dyn Fn(u32) -> bool) -> Self {
        Self::build(image, users, usable, true)
    }

    /// Like `new`, but only the corners that edges join (two usable faces on each) can be snapped
    /// to.
    #[cfg(test)]
    pub fn with_edge_corners_only(
        image: &CourseImage,
        users: &PointUsers,
        usable: &dyn Fn(u32) -> bool,
    ) -> Self {
        Self::build(image, users, usable, false)
    }

    fn build(
        image: &CourseImage,
        users: &PointUsers,
        usable: &dyn Fn(u32) -> bool,
        loose: bool,
    ) -> Self {
        let mut graph = CornerGraph {
            at: HashMap::new(),
            next: HashMap::new(),
            rim: HashMap::new(),
            index: HashMap::new(),
        };
        let mut seen: HashSet<(u32, u32)> = HashSet::new();
        for f in 0..image.faces.len() as u32 {
            let bytes = &image.faces[f as usize];
            if !usable(f) || !is_ground(image, bytes) {
                continue;
            }
            if loose {
                for c in image.corner_numbers(bytes) {
                    graph.at.entry(c).or_insert_with(|| place(image, c));
                }
            }
            for (u, w) in ring_edges(&image.corner_numbers(bytes)) {
                if u == w || !seen.insert((u.min(w), u.max(w))) {
                    continue;
                }
                for (a, b) in [(u, w), (w, u)] {
                    graph.rim.entry(a).or_default().push(b);
                }
                if faces_of_edge(image, users, usable, (u, w)).is_none() {
                    continue;
                }
                for (a, b) in [(u, w), (w, u)] {
                    graph.next.entry(a).or_default().push(b);
                    graph.at.entry(a).or_insert_with(|| place(image, a));
                }
            }
        }
        let mut cells: Vec<(u32, [f64; 2])> = graph.at.iter().map(|(&k, &v)| (k, v)).collect();
        cells.sort_by_key(|c| c.0);
        for (k, p) in cells {
            graph.index.entry(cell(p)).or_default().push(k);
        }
        graph
    }

    /// The nearest corner within `reach` metres of `from`. No corner is looked for further than
    /// the most reach a line may have (`MOST_REACH`), whatever `reach` says: the cells looked at
    /// grow with its square.
    pub fn corner_near(&self, from: [f64; 2], reach: f64) -> Option<(u32, [f64; 2])> {
        if reach.is_nan() || reach < 0.0 {
            return None;
        }
        let reach = reach.min(f64::from(MOST_REACH) / MM_IN_METRE);
        let span = (reach / CELL).ceil() as i32;
        let (cx, cz) = cell(from);
        let mut best: Option<(f64, u32)> = None;
        for i in cx.saturating_sub(span)..=cx.saturating_add(span) {
            for j in cz.saturating_sub(span)..=cz.saturating_add(span) {
                for &k in self.index.get(&(i, j)).into_iter().flatten() {
                    let d = distance(self.at[&k], from);
                    if d <= reach && best.is_none_or(|b| d < b.0 || (d == b.0 && k < b.1)) {
                        best = Some((d, k));
                    }
                }
            }
        }
        best.map(|(_, k)| (k, self.at[&k]))
    }

    /// Every corner within `reach` metres, on the ground plan (height ignored), of the stretch from
    /// `from` to `to`: the candidates for `nearest_to_ray`, which then weighs the heights.
    #[cfg(test)]
    pub fn corners_along(&self, from: [f64; 2], to: [f64; 2], reach: f64) -> Vec<u32> {
        let (low, high) = (
            cell([from[0].min(to[0]) - reach, from[1].min(to[1]) - reach]),
            cell([from[0].max(to[0]) + reach, from[1].max(to[1]) + reach]),
        );
        let stretch = [to[0] - from[0], to[1] - from[1]];
        let length2 = stretch[0] * stretch[0] + stretch[1] * stretch[1];
        let mut found = Vec::new();
        for i in low.0..=high.0 {
            for j in low.1..=high.1 {
                for &k in self.index.get(&(i, j)).into_iter().flatten() {
                    let at = self.at[&k];
                    let t = if length2 < 1.0e-12 {
                        0.0
                    } else {
                        (((at[0] - from[0]) * stretch[0] + (at[1] - from[1]) * stretch[1])
                            / length2)
                            .clamp(0.0, 1.0)
                    };
                    let nearest = [from[0] + stretch[0] * t, from[1] + stretch[1] * t];
                    if distance(at, nearest) <= reach {
                        found.push(k);
                    }
                }
            }
        }
        found
    }

    /// The corners along the cheapest way over edges from corner `from` to corner `to`, both
    /// ends included: a step costs its length, more the more it turns away from the way from
    /// `from` to `to`. `None` when no way is not far longer than the straight line.
    pub fn route(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        self.route_over(&self.next, from, to)
    }

    /// Like `route`, over the edges `edges` joins (`next`, or `rim`).
    fn route_over(&self, edges: &HashMap<u32, Vec<u32>>, from: u32, to: u32) -> Option<Vec<u32>> {
        let (a, b) = (*self.at.get(&from)?, *self.at.get(&to)?);
        let chord = distance(a, b);
        if chord < 1.0e-9 {
            return None;
        }
        let way = [(b[0] - a[0]) / chord, (b[1] - a[1]) / chord];
        let limit = chord * DETOUR + SLACK;
        let mut best: HashMap<u32, f64> = HashMap::from([(from, 0.0)]);
        let mut came: HashMap<u32, u32> = HashMap::new();
        // Costs are not negative, so their bit patterns order like the numbers.
        let mut open: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
        open.push(Reverse((0.0f64.to_bits(), from)));
        while let Some(Reverse((bits, k))) = open.pop() {
            let cost = f64::from_bits(bits);
            if k == to {
                let mut path = vec![to];
                while let Some(&before) = came.get(&path[path.len() - 1]) {
                    path.push(before);
                }
                path.reverse();
                return Some(path);
            }
            if cost > best.get(&k).copied().unwrap_or(f64::MAX) || cost > limit {
                continue;
            }
            let here = self.at[&k];
            for &n in edges.get(&k).into_iter().flatten() {
                let Some(&there) = self.at.get(&n) else {
                    continue;
                };
                let length = distance(here, there);
                if length < 1.0e-12 {
                    continue;
                }
                let toward =
                    ((there[0] - here[0]) * way[0] + (there[1] - here[1]) * way[1]) / length;
                let total = cost + length * (2.0 - toward);
                if total < best.get(&n).copied().unwrap_or(f64::MAX) {
                    best.insert(n, total);
                    came.insert(n, k);
                    open.push(Reverse((total.to_bits(), n)));
                }
            }
        }
        None
    }

    /// Whether the way over corners `way` stays near the straight stretch from `from` to `to`:
    /// every corner within the greater of `STRAY_LEAST` and `STRAY_PART` of the stretch's length
    /// of it, and the way no more than `LONGER` times as long.
    fn hugs(&self, way: &[u32], from: [f64; 2], to: [f64; 2]) -> bool {
        let chord = distance(from, to);
        let tolerance = STRAY_LEAST.max(STRAY_PART * chord);
        let places: Vec<[f64; 2]> = way.iter().map(|k| self.at[k]).collect();
        let length: f64 = places.windows(2).map(|p| distance(p[0], p[1])).sum();
        length <= chord * LONGER + 1.0e-6
            && places
                .iter()
                .all(|&p| distance_to_segment(p, from, to) <= tolerance)
    }

    /// The line through `points` (places in metres) made to follow the ground: each point taken to
    /// the nearest corner within `reach` metres, and the corners of two such points joined by the
    /// way along the edges.
    pub fn follow(&self, points: &[[f64; 2]], reach: f64) -> Followed {
        let nodes: Vec<Option<(u32, [f64; 2])>> =
            points.iter().map(|&p| self.corner_near(p, reach)).collect();
        let mut out = Followed {
            points: nodes.iter().map(|n| n.map(|n| n.1)).collect(),
            ..Followed::default()
        };
        let push = |out: &mut Followed, id: Option<u32>, at: [f64; 2], edge: bool| {
            let same = out.places.last().is_some_and(|l| match (l.0, id) {
                (Some(a), Some(b)) => a == b,
                _ => distance(l.1, at) < 1.0e-9,
            });
            if !same {
                out.on_edge.push(edge && !out.places.is_empty());
                out.places.push((id, at));
            }
        };
        for (k, node) in nodes.iter().enumerate() {
            let (id, at) = match node {
                Some((id, at)) => (Some(*id), *at),
                None => {
                    out.loose += 1;
                    (None, points[k])
                }
            };
            let mut edge = false;
            if let (Some(Some((before, from))), Some(now)) =
                (k.checked_sub(1).map(|j| nodes[j]), id)
                && before != now
            {
                // Over the edges a wall can stand on; failing that over any edge of the ground (its
                // boundary): the corners that best follow the straight way between the two. A way
                // that strays from the straight stretch, or is much longer, is not taken: the line
                // runs straight there.
                let way = self
                    .route(before, now)
                    .filter(|w| self.hugs(w, from, at))
                    .or_else(|| {
                        self.route_over(&self.rim, before, now)
                            .filter(|w| self.hugs(w, from, at))
                    });
                if let Some(way) = way {
                    for &c in &way[1..way.len() - 1] {
                        push(&mut out, Some(c), self.at[&c], true);
                    }
                    edge = true;
                }
            }
            push(&mut out, id, at, edge);
        }
        out
    }
}

/// The distance from `p` to the segment from `a` to `b`.
pub fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length2 = d[0] * d[0] + d[1] * d[1];
    let t = if length2 < 1.0e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0)
    };
    distance(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

fn cell(p: [f64; 2]) -> (i32, i32) {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

#[cfg(test)]
mod tests {
    use super::super::image::{FACE, HEADER, UNIT, set_dword};
    use super::*;

    /// A flat course of `nx` by `nz` quads of 10 metres from the origin, with the corners shared.
    fn grid(nx: u32, nz: u32) -> CourseImage {
        let mut image = CourseImage {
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

    fn graph(image: &CourseImage) -> CornerGraph {
        CornerGraph::new(image, &image.point_users(), &|_| true)
    }

    #[test]
    fn a_corner_on_the_grounds_boundary_is_snapped_to_by_the_loose_graph_only() {
        let image = grid(3, 3);
        let users = image.point_users();
        let tight = CornerGraph::with_edge_corners_only(&image, &users, &|_| true);
        let loose = graph(&image);
        // The grid's corner at the origin has only boundary edges.
        assert_eq!(tight.corner_near([0.5, 0.5], 3.0), None);
        assert_eq!(
            loose.corner_near([0.5, 0.5], 3.0).map(|c| c.1),
            Some([0.0, 0.0])
        );
        // The inner corners are the same in both, and a way from a loose corner is none.
        assert_eq!(
            tight.corner_near([10.2, 10.2], 3.0),
            loose.corner_near([10.2, 10.2], 3.0)
        );
        let origin = loose.corner_near([0.0, 0.0], 1.0).unwrap().0;
        let inner = loose.corner_near([10.0, 10.0], 1.0).unwrap().0;
        assert_eq!(loose.route(origin, inner), None);
    }

    #[test]
    fn a_line_between_two_boundary_corners_snaps_both_ends_and_runs_straight() {
        // The corners at (0, 0) and (30, 30) are on the ground's boundary (no edge joins two faces
        // there), as the feet of a wall built beside the ground are.
        let image = grid(3, 3);
        let g = graph(&image);
        let followed = g.follow(&[[1.0, 1.5], [29.0, 28.5]], 3.0);
        assert_eq!(followed.points, vec![Some([0.0, 0.0]), Some([30.0, 30.0])]);
        assert_eq!(followed.places.first().map(|p| p.1), Some([0.0, 0.0]));
        assert_eq!(followed.places.last().map(|p| p.1), Some([30.0, 30.0]));
    }

    /// A reach far past the most a line may have looks no further than that most (and ends).
    #[test]
    fn a_reach_past_the_most_looks_no_further_than_the_most() {
        let mut graph = CornerGraph {
            at: HashMap::new(),
            next: HashMap::new(),
            rim: HashMap::new(),
            index: HashMap::new(),
        };
        graph.at.insert(7, [30.0, 0.0]);
        graph.index.entry(cell([30.0, 0.0])).or_default().push(7);
        assert_eq!(graph.corner_near([0.0, 0.0], 2.0e6), None);
        assert_eq!(
            graph.corner_near([11.0, 0.0], 2.0e6),
            Some((7, [30.0, 0.0]))
        );
        assert_eq!(graph.corner_near([30.0, 0.0], f64::NAN), None);
        assert_eq!(graph.corner_near([30.0, 0.0], -1.0), None);
    }

    #[test]
    fn a_point_goes_to_the_nearest_corner_within_reach_only() {
        let image = grid(3, 3);
        let g = graph(&image);
        assert_eq!(
            g.corner_near([10.4, 0.3], 3.0).map(|c| c.1),
            Some([10.0, 0.0])
        );
        assert_eq!(g.corner_near([15.0, 15.0], 3.0), None);
    }

    #[test]
    fn two_points_near_corners_are_joined_by_edges_that_make_the_line_all_edges() {
        let image = grid(3, 3);
        let users = image.point_users();
        let g = graph(&image);
        // Two clicks a metre or two off the corners of a straight edge run, 30 m apart.
        let followed = g.follow(&[[11.5, 0.8], [8.9, 29.0]], 3.0);
        assert_eq!(followed.loose, 0);
        let positions: Vec<[f64; 2]> = followed.places.iter().map(|p| p.1).collect();
        // The straight way is 4 edges along x 10 (x 10, z 0..30), not a staircase.
        assert!(
            positions.iter().all(|p| p[0] == 10.0 || p[0] == 0.0),
            "{positions:?}"
        );
        let split = super::super::lines_snap::split(&followed.places, &image, &users, &|_| true);
        assert!(split.runs.is_empty(), "{split:?}");
        assert_eq!(split.edges.len(), followed.places.len() - 1);
    }

    #[test]
    fn a_point_far_from_every_corner_stays_and_is_counted() {
        let image = grid(3, 3);
        let g = graph(&image);
        let followed = g.follow(&[[10.0, 0.0], [15.0, 15.0]], 3.0);
        assert_eq!(followed.loose, 1);
        assert_eq!(followed.places.last(), Some(&(None, [15.0, 15.0])));
    }

    #[test]
    fn a_way_that_strays_from_the_straight_stretch_is_not_taken() {
        let image = grid(3, 3);
        let g = graph(&image);
        // Corner to corner on the diagonal: a staircase of edges strays too far, so it runs straight.
        let followed = g.follow(&[[10.0, 10.0], [20.0, 20.0]], 1.0);
        assert_eq!(followed.places.len(), 2, "{:?}", followed.places);
        assert_eq!(followed.on_edge, vec![false, false]);
    }

    #[test]
    fn a_click_takes_the_corner_the_line_of_sight_passes_nearest_that_can_be_seen() {
        // The eye 10 m south of the corners looks north, slightly down: corner 1 stands 2 m up on a
        // bank (the click is on it), corner 2 lies on the ground behind it, 3 is just under 1.
        let eye = [0.0, 10.0, -10.0];
        let way = [0.0, 0.0, 1.0];
        let corners = [
            (1, [0.0, 10.2, 0.0]),
            (2, [0.5, 8.0, 3.0]),
            (3, [0.0, 9.0, 0.0]),
            (4, [0.0, 10.0, -20.0]),
        ];
        assert_eq!(
            nearest_to_ray(&corners, eye, way, 3.0, &|_, _| true),
            Some(1)
        );
        // Not seen: the next nearest to the line.
        assert_eq!(
            nearest_to_ray(&corners, eye, way, 3.0, &|k, _| k != 1),
            Some(3)
        );
        // Out of reach of the line, behind the eye.
        assert_eq!(
            nearest_to_ray(&corners[1..2], eye, way, 1.0, &|_, _| true),
            None
        );
        assert_eq!(
            nearest_to_ray(&corners[3..], eye, way, 30.0, &|_, _| true),
            None
        );
    }

    #[test]
    fn between_boundary_corners_the_line_runs_over_boundary_corners_best_following_the_straight_way()
     {
        // From the grid's corner (0, 0) to its corner (30, 0): along the boundary, every corner a post.
        let image = grid(3, 3);
        let g = graph(&image);
        let followed = g.follow(&[[0.5, 0.3], [29.5, 0.2]], 3.0);
        let at: Vec<[f64; 2]> = followed.places.iter().map(|p| p.1).collect();
        assert_eq!(
            at,
            vec![[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [30.0, 0.0]],
            "{at:?}"
        );
        assert_eq!(followed.loose, 0);
    }

    #[test]
    fn every_post_of_a_snapped_line_is_a_corner_of_the_ground() {
        let image = grid(4, 4);
        let g = graph(&image);
        for points in [
            vec![[0.4, 0.4], [39.0, 38.0]],
            vec![[10.5, 0.5], [9.0, 31.0], [31.0, 29.0]],
            vec![[0.0, 0.0], [40.0, 40.0]],
        ] {
            let followed = g.follow(&points, 3.0);
            assert_eq!(followed.loose, 0, "{points:?}");
            assert!(
                followed.places.iter().all(|p| p.0.is_some_and(|k| {
                    image.points.get(k as usize).is_some_and(|c| {
                        [
                            f64::from(c[0]) / f64::from(UNIT),
                            f64::from(c[2]) / f64::from(UNIT),
                        ] == p.1
                    })
                })),
                "{:?}",
                followed.places
            );
            let posts = super::super::lines::follow_posts(&followed);
            assert_eq!(posts.len(), followed.places.len());
        }
    }

    #[test]
    fn a_straight_line_over_flat_ground_has_two_posts_and_no_detour() {
        let image = grid(6, 6);
        let g = graph(&image);
        for (a, b) in [
            ([0.3, 0.2], [59.0, 58.0]),
            ([10.2, 9.8], [50.1, 30.2]),
            ([0.2, 20.2], [60.0, 20.0]),
        ] {
            let followed = g.follow(&[a, b], 3.0);
            let [from, to] = [followed.points[0].unwrap(), followed.points[1].unwrap()];
            let tolerance = STRAY_LEAST.max(STRAY_PART * distance(from, to));
            for p in &followed.places {
                assert!(
                    distance_to_segment(p.1, from, to) <= tolerance,
                    "{p:?} strays from {from:?} .. {to:?}"
                );
            }
        }
        // A diagonal has no edges to follow: two posts.
        let diagonal = g.follow(&[[0.3, 0.2], [59.0, 58.0]], 3.0);
        assert_eq!(diagonal.places.len(), 2, "{:?}", diagonal.places);
        assert_eq!(super::super::lines::follow_posts(&diagonal).len(), 2);
        assert_eq!(diagonal.on_edge, vec![false, false]);
        // A run along an edge line has a post at each corner, all on the edge.
        let along = g.follow(&[[0.2, 20.2], [60.0, 20.0]], 3.0);
        assert!(along.places.iter().all(|p| p.1[1] == 20.0));
        assert_eq!(along.places.len(), 7);
        assert!(along.on_edge[1..].iter().all(|&e| e));
    }

    #[test]
    fn corners_along_a_stretch_of_the_plan_are_found() {
        let image = grid(5, 5);
        let g = graph(&image);
        let along = g.corners_along([0.0, 0.0], [40.0, 0.0], 1.0);
        assert!(!along.is_empty() && along.len() < 25, "{along:?}");
        assert!(along.iter().all(|k| g.at[k][1].abs() <= 1.0), "{along:?}");
    }
}
