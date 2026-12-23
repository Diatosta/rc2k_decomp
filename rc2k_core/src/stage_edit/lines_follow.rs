//! A fence line that snaps to the ground's corners: each point of the line goes to the nearest
//! corner of the ground within a reach, and between two such corners the line follows the ground's
//! own edges, so that the wall stands on edges the faces already have and divides nothing
//! (`lines_snap`). Points that stand at one place (a builder's own copies of a corner) are one corner.
//! The way between two corners is the one over edges that keeps nearest to the drawn line, inside a
//! corridor as wide as the reach on each side of it, the shortest of those; where the corridor holds
//! none it is widened to half the stretch's length, and only where no way over edges joins the two
//! corners at all is the stretch refused (`Refused`): a snapped wall never stands across faces.
//! A point the line leaves free (`LinePoint::free`) stays where it is, and the stretches to and
//! from it run straight, as a wall that does not snap (they may cross faces); so does a point no
//! corner is within reach of (`Followed::laid`), which the editor tells.

use super::image::CourseImage;
use super::lines_snap::{is_ground, place, ring_edges};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// The default reach, in millimetres, within which a point of a line is taken to a corner.
pub const DEFAULT_REACH: i32 = 3000;
/// The least and the most reach, in millimetres.
pub const LEAST_REACH: i32 = 100;
pub const MOST_REACH: i32 = 20_000;
/// The cell of the corner index, in metres.
const CELL: f64 = 8.0;
/// How far apart in height, in metres, two points at one ground place may be to count as one corner.
const WELD_HEIGHT: f64 = 0.05;
/// The millimetres in a metre.
const MM_IN_METRE: f64 = 1000.0;
/// How much longer than the shortest way in the corridor (a share of it) a way may be and still be
/// taken for keeping nearer the drawn line.
const NEAR_SHORTEST: f64 = 0.01;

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

/// A stretch of a snapped line that cannot be made: the wall has nowhere to stand.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// The numbers (from 0) of the line's points the stretch runs between.
    pub first: usize,
    pub last: usize,
    /// The drawn stretch's ends, places in metres.
    pub from: [f64; 2],
    pub to: [f64; 2],
}

impl Refused {
    /// What to tell the user: the stretch, and what to do about it.
    pub fn message(&self) -> String {
        format!(
            "no way over the ground's edges joins points {} and {}: add a point between them or turn Snap off",
            self.first + 1,
            self.last + 1
        )
    }
}

/// The corner a point at `from` goes to on the ground of `image`: the same as
/// `CornerGraph::corner_near` of the whole ground's graph finds (`usable` as there), without making
/// one, for a place or two of a line.
pub fn nearest_corner(
    image: &CourseImage,
    usable: &dyn Fn(u32) -> bool,
    from: [f64; 2],
    reach: f64,
) -> Option<[f64; 2]> {
    let reach = reach.min(f64::from(MOST_REACH) / MM_IN_METRE);
    let mut best: Option<(f64, u32, [f64; 2])> = None;
    for f in 0..image.faces.len() as u32 {
        let bytes = &image.faces[f as usize];
        // (Most faces are far away: their distance is asked first.)
        for c in image.corner_numbers(bytes) {
            let at = place(image, c);
            let d = distance(at, from);
            if d <= reach
                && best.is_none_or(|b| d < b.0 || (d == b.0 && c < b.1))
                && is_ground(image, bytes)
                && usable(f)
            {
                best = Some((d, c, at));
            }
        }
    }
    best.map(|b| b.2)
}

/// A line made to follow the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Followed {
    /// The line's places in order: a corner's point number where it is on one, and its place in
    /// metres. Two corners next to each other are joined by an edge, except across a refused stretch.
    pub places: Vec<(Option<u32>, [f64; 2])>,
    /// For each place, whether the stretch to it from the one before runs along one of the ground's
    /// edges (always false for the first place).
    pub on_edge: Vec<bool>,
    /// For each place, whether the stretch to it from the one before has a free point at one of its
    /// ends: it runs straight, laid as a wall that does not snap (always false for the first place).
    pub free: Vec<bool>,
    /// Where each of the line's own points went: to a corner, or nowhere (`None`).
    pub points: Vec<Option<[f64; 2]>>,
    /// The stretches between two corners that no way over edges in the corridor joins: the wall is
    /// not built while there are any.
    pub refused: Vec<Refused>,
    /// The points (by number) that no corner was within reach of: laid on the ground where they
    /// are, the stretches to and from them straight, as a free point's.
    pub laid: Vec<usize>,
}

impl CornerGraph {
    /// The graph of the ground of `image`; `usable` says which faces may carry a wall bit. Every
    /// corner of a usable ground face can be snapped to, one on the ground's own boundary (the foot
    /// of an existing wall, say) or where more than two faces meet at an edge included: such a
    /// corner has no edges to follow, so a way to or from it is the straight line.
    pub fn new(image: &CourseImage, usable: &dyn Fn(u32) -> bool) -> Self {
        Self::build(image, usable, true)
    }

    /// Like `new`, but only the corners that edges join (two usable faces on each) can be snapped
    /// to.
    #[cfg(test)]
    pub fn with_edge_corners_only(image: &CourseImage, usable: &dyn Fn(u32) -> bool) -> Self {
        Self::build(image, usable, false)
    }

    fn build(image: &CourseImage, usable: &dyn Fn(u32) -> bool, loose: bool) -> Self {
        let mut graph = CornerGraph {
            at: HashMap::new(),
            next: HashMap::new(),
            rim: HashMap::new(),
            index: HashMap::new(),
        };
        // The ground faces, and the points they use that stand at one place (a mod's builder makes
        // a face of its own points where it fills a gap): those are one corner of the graph.
        let ground: Vec<u32> = (0..image.faces.len() as u32)
            .filter(|&f| is_ground(image, &image.faces[f as usize]))
            .collect();
        let welded = welds(
            image,
            ground
                .iter()
                .flat_map(|&f| image.corner_numbers(&image.faces[f as usize])),
        );
        let one = |c: u32| welded.get(&c).copied().unwrap_or(c);
        // The ground faces on each edge between two corners.
        let mut on_edge: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for &f in &ground {
            let numbers: Vec<u32> = image
                .corner_numbers(&image.faces[f as usize])
                .into_iter()
                .map(one)
                .collect();
            for (u, w) in ring_edges(&numbers) {
                if u != w {
                    on_edge.entry((u.min(w), u.max(w))).or_default().push(f);
                }
            }
            if loose && usable(f) {
                for c in numbers {
                    graph.at.entry(c).or_insert_with(|| place(image, c));
                }
            }
        }
        let mut edges: Vec<((u32, u32), Vec<u32>)> = on_edge.into_iter().collect();
        edges.sort_by_key(|e| e.0);
        for ((u, w), faces) in edges {
            if !faces.iter().any(|&f| usable(f)) {
                continue;
            }
            for (a, b) in [(u, w), (w, u)] {
                graph.rim.entry(a).or_default().push(b);
            }
            // An edge a wall can stand on has two ground faces, both of which may carry a wall bit.
            if faces.len() != 2 || !faces.iter().all(|&f| usable(f)) {
                continue;
            }
            for (a, b) in [(u, w), (w, u)] {
                graph.next.entry(a).or_default().push(b);
                graph.at.entry(a).or_insert_with(|| place(image, a));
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

    /// The corners along the way over `edges` from corner `from` to corner `to` (ends included)
    /// that stays nearest to the stretch `a` .. `b` of the drawn line inside the corridor of `reach`
    /// metres each side of it, without going out of its way: of the ways whose farthest corner is
    /// as near the stretch as can be and still no more than `NEAR_SHORTEST` longer than the
    /// shortest way in the corridor, the shortest. Zigzags along edges are allowed where they are
    /// as short (a staircase over square faces), but a way does not cross over to a nearer row of
    /// corners and back for a little nearness (the band of triangles beside a road). `None` when
    /// no way lies in the corridor.
    fn corridor_way(
        &self,
        edges: &HashMap<u32, Vec<u32>>,
        (from, to): (u32, u32),
        (a, b): ([f64; 2], [f64; 2]),
        reach: f64,
    ) -> Option<Vec<u32>> {
        let off = |k: u32| distance_to_segment(self.at[&k], a, b);
        // The corners the way may use, with how far each is from the stretch.
        let mut inside: HashMap<u32, f64> = HashMap::new();
        for &k in edges.keys().chain([&from, &to]) {
            let d = off(k);
            if d <= reach || k == from || k == to {
                inside.insert(k, d);
            }
        }
        let mut steps: Vec<f64> = inside.values().copied().collect();
        steps.sort_by(f64::total_cmp);
        steps.dedup();
        let way = |width: f64| self.shortest(edges, (from, to), &inside, width);
        let length_at = |width: f64| way(width).map(|w| self.length(&w));
        // The least width the corridor can be narrowed to and still hold a way (a way existing is
        // monotonic in the width): binary search over the corners' distances.
        let narrowest = steps.partition_point(|&w| way(w).is_none());
        let widest = *steps.last()?;
        let shortest = length_at(widest)?;
        // The shortest way only grows as the corridor narrows: the narrowest from there on whose
        // way is near enough the shortest.
        let fits = |w: f64| length_at(w).is_some_and(|l| l <= shortest * (1.0 + NEAR_SHORTEST));
        let chosen = narrowest + steps[narrowest..].partition_point(|&w| !fits(w));
        way(*steps.get(chosen)?)
    }

    /// The length of a way over corners, in metres.
    fn length(&self, way: &[u32]) -> f64 {
        way.windows(2)
            .map(|w| distance(self.at[&w[0]], self.at[&w[1]]))
            .sum()
    }

    /// The shortest way over `edges` from `from` to `to` using only corners of `inside` no farther
    /// than `width` from the stretch (the ends are always usable).
    fn shortest(
        &self,
        edges: &HashMap<u32, Vec<u32>>,
        (from, to): (u32, u32),
        inside: &HashMap<u32, f64>,
        width: f64,
    ) -> Option<Vec<u32>> {
        let usable = |k: u32| k == from || k == to || inside.get(&k).is_some_and(|&d| d <= width);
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
            if cost > best.get(&k).copied().unwrap_or(f64::MAX) {
                continue;
            }
            let here = self.at[&k];
            for &n in edges.get(&k).into_iter().flatten() {
                let Some(&there) = self.at.get(&n) else {
                    continue;
                };
                if !usable(n) {
                    continue;
                }
                let total = cost + distance(here, there);
                if total < best.get(&n).copied().unwrap_or(f64::MAX) {
                    best.insert(n, total);
                    came.insert(n, k);
                    open.push(Reverse((total.to_bits(), n)));
                }
            }
        }
        None
    }

    /// The way from corner `from` to corner `to` along the drawn stretch `a` .. `b`, the nearest to
    /// it: inside the corridor of `reach` metres each side, over the edges a wall can stand on if
    /// the corridor holds a way over them, else over any edge of the ground (its boundary); if
    /// neither does, the corridor widened to half the stretch's length (a way over the edges first
    /// again). `None` when no way over edges joins the two corners at all.
    pub fn route(
        &self,
        ends: (u32, u32),
        stretch: ([f64; 2], [f64; 2]),
        reach: f64,
    ) -> Option<Vec<u32>> {
        let half = distance(stretch.0, stretch.1) / 2.0;
        let mut widths = vec![reach];
        if half > reach {
            widths.push(half);
        }
        widths.into_iter().find_map(|width| {
            self.corridor_way(&self.next, ends, stretch, width)
                .or_else(|| self.corridor_way(&self.rim, ends, stretch, width))
        })
    }

    /// The line through `points` (places in metres) made to follow the ground: each point taken to
    /// the nearest corner within `reach` metres, and the corners of two such points joined by the
    /// way along the edges that keeps nearest to the drawn line inside the corridor of `reach`
    /// metres each side of it. What cannot be joined is in `refused`; a point with no corner in
    /// reach stays where it is (`Followed::laid`).
    pub fn follow(&self, points: &[[f64; 2]], reach: f64) -> Followed {
        self.follow_with_free(points, &[], reach)
    }

    /// As `follow`, with the points `free` is true of (by number; a missing one is not free) left
    /// where they are: a free point is never refused, and the stretches to and from it run straight
    /// (`Followed::free`), whatever the ground's edges.
    pub fn follow_with_free(&self, points: &[[f64; 2]], free: &[bool], reach: f64) -> Followed {
        let asked_free = |k: usize| free.get(k).copied().unwrap_or(false);
        let nodes: Vec<Option<(u32, [f64; 2])>> = points
            .iter()
            .enumerate()
            .map(|(k, &p)| {
                if asked_free(k) {
                    None
                } else {
                    self.corner_near(p, reach)
                }
            })
            .collect();
        // A point with no corner in reach is laid where it is, as a free one.
        let laid: Vec<usize> = (0..points.len())
            .filter(|&k| !asked_free(k) && nodes[k].is_none())
            .collect();
        let is_free = |k: usize| asked_free(k) || nodes[k].is_none();
        let mut out = Followed {
            laid,
            points: nodes
                .iter()
                .enumerate()
                .map(|(k, n)| {
                    if is_free(k) {
                        Some(points[k])
                    } else {
                        n.map(|n| n.1)
                    }
                })
                .collect(),
            ..Followed::default()
        };
        let push = |out: &mut Followed, id: Option<u32>, at: [f64; 2], edge: bool, loose: bool| {
            let same = out.places.last().is_some_and(|l| match (l.0, id) {
                (Some(a), Some(b)) => a == b,
                _ => distance(l.1, at) < 1.0e-9,
            });
            if !same {
                let first = out.places.is_empty();
                out.on_edge.push(edge && !first);
                out.free.push(loose && !first);
                out.places.push((id, at));
            }
        };
        for (k, node) in nodes.iter().enumerate() {
            let loose = is_free(k) || (k > 0 && is_free(k - 1));
            if is_free(k) {
                push(&mut out, None, points[k], false, loose);
                continue;
            }
            let Some((id, at)) = node.map(|(id, at)| (Some(id), at)) else {
                continue;
            };
            let mut edge = false;
            if !loose
                && let (Some(Some((before, _))), Some(now)) =
                    (k.checked_sub(1).map(|j| nodes[j]), id)
                && before != now
            {
                match self.route((before, now), (points[k - 1], points[k]), reach) {
                    Some(way) => {
                        for &c in &way[1..way.len() - 1] {
                            push(&mut out, Some(c), self.at[&c], true, false);
                        }
                        edge = true;
                    }
                    None => out.refused.push(Refused {
                        first: k - 1,
                        last: k,
                        from: points[k - 1],
                        to: points[k],
                    }),
                }
            }
            push(&mut out, id, at, edge, loose);
        }
        out
    }
}

/// The points of `numbers` that stand at one place (the same ground place, and heights within
/// `WELD_HEIGHT`), each mapped to the least number among them; a point alone is not in the map.
fn welds(image: &CourseImage, numbers: impl Iterator<Item = u32>) -> HashMap<u32, u32> {
    let mut at_place: HashMap<[i32; 2], Vec<u32>> = HashMap::new();
    let mut seen = HashSet::new();
    for c in numbers {
        if seen.insert(c) {
            let p = image.points[c as usize];
            at_place.entry([p[0], p[2]]).or_default().push(c);
        }
    }
    let mut map = HashMap::new();
    let tolerance = (f64::from(super::image::UNIT) * WELD_HEIGHT) as i32;
    for (_, mut group) in at_place {
        if group.len() < 2 {
            continue;
        }
        group.sort_by_key(|&c| (image.points[c as usize][1], c));
        let mut cluster: Vec<u32> = Vec::new();
        for c in group {
            let y = image.points[c as usize][1];
            if let Some(&last) = cluster.last()
                && y - image.points[last as usize][1] > tolerance
            {
                weld_cluster(&mut map, &cluster);
                cluster.clear();
            }
            cluster.push(c);
        }
        weld_cluster(&mut map, &cluster);
    }
    map
}

fn weld_cluster(map: &mut HashMap<u32, u32>, cluster: &[u32]) {
    if let Some(&least) = cluster.iter().min()
        && cluster.len() > 1
    {
        for &c in cluster {
            map.insert(c, least);
        }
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

    fn graph(image: &CourseImage) -> CornerGraph {
        CornerGraph::new(image, &|_| true)
    }

    #[test]
    fn a_corner_on_the_grounds_boundary_is_snapped_to_by_the_loose_graph_only() {
        let image = grid(3, 3);
        let tight = CornerGraph::with_edge_corners_only(&image, &|_| true);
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
        let stretch = ([0.0, 0.0], [10.0, 10.0]);
        assert_eq!(
            loose.corridor_way(&loose.next, (origin, inner), stretch, 20.0),
            None
        );
    }

    /// Ground beside a road: a row of corners every 20 m at z = 0 with the ground above it, a band
    /// of long triangles down to the road's edge at z = -2.5 (its corners at x = 0, 10, 30 and 40),
    /// as the ground fanned round a junction has them, and the road below that.
    fn band_beside_a_road() -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        let mut corner = |x: f64, z: f64| {
            image.points.push([
                (x * f64::from(UNIT)) as i32,
                50 * UNIT,
                (z * f64::from(UNIT)) as i32,
            ]);
            image.points.len() as u32 - 1
        };
        let [t0, t20, t40] = [0.0, 20.0, 40.0].map(|x| corner(x, 0.0));
        let [u0, u20, u40] = [0.0, 20.0, 40.0].map(|x| corner(x, 10.0));
        let [b0, b10, b30, b40] = [0.0, 10.0, 30.0, 40.0].map(|x| corner(x, -2.5));
        let [r0, r40] = [0.0, 40.0].map(|x| corner(x, -10.0));
        let mut face = |corners: [u32; 4]| {
            let mut quad = [0u8; FACE];
            quad[1] = 3;
            for (k, n) in corners.into_iter().enumerate() {
                set_dword(&mut quad, 4 + 4 * k, n);
            }
            image.faces.push(quad);
        };
        // The ground above the row (quads), the band, and the road (triangles: the last corner
        // named twice).
        face([t0, t20, u0, u20]);
        face([t20, t40, u20, u40]);
        for [a, b, c] in [
            [t0, b0, b10],
            [t0, b10, t20],
            [t20, b10, b30],
            [t20, b30, t40],
            [t40, b30, b40],
            [b0, r0, b10],
            [b10, r0, r40],
            [b10, r40, b30],
            [b30, r40, b40],
        ] {
            face([a, b, c, c]);
        }
        image
    }

    /// A wall drawn between the row and the road's edge, a little nearer the edge, keeps to the
    /// row: the way out to the road's edge and back is nearer the line but longer than the
    /// straight way along the row.
    #[test]
    fn a_snapped_wall_beside_a_band_of_triangles_goes_straight_along_the_row() {
        let image = band_beside_a_road();
        let g = graph(&image);
        let at = |x: f64, z: f64| g.corner_near([x, z], 0.1).unwrap().0;
        let (t0, t20, t40) = (at(0.0, 0.0), at(20.0, 0.0), at(40.0, 0.0));
        let stretch = ([0.0, -1.5], [40.0, -1.5]);
        assert_eq!(
            g.corridor_way(&g.next, (t0, t40), stretch, 3.0),
            Some(vec![t0, t20, t40])
        );
        // Drawn along the road's edge, the wall keeps to it.
        let (b0, b10, b30, b40) = (
            at(0.0, -2.5),
            at(10.0, -2.5),
            at(30.0, -2.5),
            at(40.0, -2.5),
        );
        assert_eq!(
            g.corridor_way(&g.next, (b0, b40), ([0.0, -2.5], [40.0, -2.5]), 3.0),
            Some(vec![b0, b10, b30, b40])
        );
    }

    #[test]
    fn a_line_between_two_boundary_corners_follows_the_boundary_when_no_edge_is_near() {
        // The corners at (0, 0) and (30, 30) are on the ground's boundary (no edge joins two faces
        // there), as the feet of a wall built beside the ground are; the diagonal between them has
        // no edges in a corridor of 3 m, so the corridor is widened to half the stretch.
        let image = grid(3, 3);
        let g = graph(&image);
        let followed = g.follow(&[[1.0, 1.5], [29.0, 28.5]], 3.0);
        assert_eq!(followed.points, vec![Some([0.0, 0.0]), Some([30.0, 30.0])]);
        assert_eq!(followed.places.first().map(|p| p.1), Some([0.0, 0.0]));
        assert_eq!(followed.places.last().map(|p| p.1), Some([30.0, 30.0]));
        assert!(followed.refused.is_empty(), "{:?}", followed.refused);
        assert_eq!(followed.places.len(), 7);
        assert!(followed.on_edge[1..].iter().all(|&e| e));
    }

    /// The grid of `grid(3, 3)` with a quad of its own, 100 metres off, that no edge joins to it.
    fn grid_and_island() -> CourseImage {
        let mut image = grid(3, 3);
        let first = image.points.len() as u32;
        for (x, z) in [(100, 100), (110, 100), (100, 110), (110, 110)] {
            image.points.push([x * UNIT, 50 * UNIT, z * UNIT]);
        }
        let mut quad = [0u8; FACE];
        quad[1] = 3;
        for k in 0..4 {
            set_dword(&mut quad, 4 + 4 * k, first + k as u32);
        }
        image.faces.push(quad);
        image
    }

    #[test]
    fn a_stretch_no_edges_join_at_all_is_refused_whatever_the_corridor() {
        let g = graph(&grid_and_island());
        let followed = g.follow(&[[10.0, 10.0], [100.5, 100.5]], 3.0);
        assert_eq!(followed.refused.len(), 1);
        assert!(
            followed.refused[0]
                .message()
                .starts_with("no way over the ground's edges joins points 1 and 2:")
        );
    }

    /// The ground between two walls of Wales, forwards, as a course builder program made it: a gap
    /// fill (the quad of points 7 .. 10) has points of its own where its neighbours' corners are, so
    /// no number joins it to them. The numbers here are this test's, the places the game's.
    fn builder_gap() -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        let at = |x: f64, y: f64, z: f64| {
            [
                (x * f64::from(UNIT)).round() as i32,
                (y * f64::from(UNIT)).round() as i32,
                (z * f64::from(UNIT)).round() as i32,
            ]
        };
        let corner = |image: &mut CourseImage, p: [i32; 3]| {
            image.points.push(p);
            image.points.len() as u32 - 1
        };
        // The foot of the wall to the west, and the ground's corners east of it.
        let foot = corner(&mut image, at(-1245.499, 165.943, 685.482)); // 0
        let low = corner(&mut image, at(-1240.664, 166.383, 681.897)); // 1
        let south = corner(&mut image, at(-1243.999, 166.353, 680.823)); // 2
        let bend = corner(&mut image, at(-1242.350, 166.144, 686.534)); // 3
        let far = corner(&mut image, at(-1232.683, 166.641, 683.673)); // 4
        let hill = corner(&mut image, at(-1237.898, 166.102, 688.021)); // 5
        let again = corner(&mut image, at(-1242.350, 166.144, 686.534)); // 6, the same place as 3
        // The gap fill's own points: the end of the line, and copies of three corners.
        let end = corner(&mut image, at(-1230.125, 166.673, 689.444)); // 7
        let east = corner(&mut image, at(-1224.417, 167.018, 684.411)); // 8
        let hill_copy = corner(&mut image, at(-1237.898, 166.102, 688.021)); // 9
        let far_copy = corner(&mut image, at(-1232.683, 166.641, 683.673)); // 10
        let mut face = |corners: [u32; 4]| {
            let mut quad = [0u8; FACE];
            quad[1] = 1;
            for (k, n) in corners.into_iter().enumerate() {
                set_dword(&mut quad, 4 + 4 * k, n);
            }
            image.faces.push(quad);
        };
        face([foot, bend, south, low]);
        face([far, low, hill, again]);
        face([end, east, hill_copy, far_copy]);
        image
    }

    /// The owner's report: a wall line from the foot of one wall to a corner of the gap fill, Snap
    /// on, Reach 3 m, was refused ("no ground edges near the line"). The copies of a corner are one
    /// corner, so the way over the ground's boundary edges is found.
    #[test]
    fn points_of_the_builders_gap_fill_at_its_neighbours_corners_are_those_corners() {
        let image = builder_gap();
        let g = graph(&image);
        let followed = g.follow(&[[-1245.5, 685.48], [-1230.125, 689.444]], 3.0);
        assert!(followed.refused.is_empty(), "{:?}", followed.refused);
        // The line's ends are taken to the foot and to the gap fill's corner.
        let close = |p: Option<[f64; 2]>, q: [f64; 2]| p.is_some_and(|p| distance(p, q) < 0.001);
        assert!(close(followed.points[0], [-1245.499, 685.482]));
        assert!(close(followed.points[1], [-1230.125, 689.444]));
        let numbers: Vec<Option<u32>> = followed.places.iter().map(|p| p.0).collect();
        // The foot, the bend (the least number of its two points), the hill (likewise), the end.
        assert_eq!(numbers, vec![Some(0), Some(3), Some(5), Some(7)]);
        assert!(followed.on_edge[1..].iter().all(|&e| e));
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
        assert!(followed.refused.is_empty());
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
    fn a_point_far_from_every_corner_is_laid_where_it_is() {
        let image = grid(3, 3);
        let g = graph(&image);
        let followed = g.follow(&[[10.0, 0.0], [15.0, 15.0]], 3.0);
        assert!(followed.refused.is_empty(), "{:?}", followed.refused);
        assert_eq!(followed.laid, vec![1]);
        assert_eq!(followed.places.last(), Some(&(None, [15.0, 15.0])));
        assert_eq!(followed.points[1], Some([15.0, 15.0]));
        // The stretch to it runs straight, as to a free point.
        assert_eq!(followed.free, vec![false, true]);
    }

    #[test]
    fn a_way_over_edges_in_the_corridor_is_taken_and_the_corridor_widens_when_it_holds_none() {
        let image = grid(3, 3);
        let g = graph(&image);
        // Corner to corner on the diagonal: a corridor of 1 m holds no staircase of edges, and is
        // widened to half the stretch, which holds one.
        let tight = g.follow(&[[10.0, 10.0], [20.0, 20.0]], 1.0);
        assert!(tight.refused.is_empty(), "{:?}", tight.places);
        assert_eq!(tight.places.len(), 3, "{:?}", tight.places);
        // A corridor of 8 m holds one at once: a zigzag over edges, all inside the corridor.
        let wide = g.follow(&[[10.0, 10.0], [20.0, 20.0]], 8.0);
        assert!(wide.refused.is_empty());
        assert_eq!(wide.places.len(), 3, "{:?}", wide.places);
        assert!(wide.on_edge[1..].iter().all(|&e| e));
    }

    #[test]
    fn the_way_nearest_the_drawn_line_is_taken_before_the_shortest() {
        // Along z 0 from (0, 0) to (30, 0) with the line drawn 1 m inside z 10: the way along z 10
        // is nearer the drawn line than the one along z 0 although both are 30 m.
        let image = grid(3, 3);
        let g = graph(&image);
        let followed = g.follow(&[[0.0, 9.0], [30.0, 9.0]], 12.0);
        assert!(followed.refused.is_empty());
        assert!(
            followed.places.iter().all(|p| p.1[1] == 10.0),
            "{:?}",
            followed.places
        );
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
        assert!(followed.refused.is_empty());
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
            let followed = g.follow(&points, 12.0);
            assert!(followed.refused.is_empty(), "{points:?}");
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
            let posts = super::super::lines::follow_posts(&followed, 4.0, None);
            assert_eq!(posts.len(), followed.places.len());
        }
    }

    #[test]
    fn a_line_along_an_edge_line_has_a_post_at_each_corner_and_a_diagonal_widens_the_corridor() {
        let image = grid(6, 6);
        let g = graph(&image);
        // A diagonal has no edges to follow within 3 m: the corridor widens, and the way is over edges.
        let diagonal = g.follow(&[[0.3, 0.2], [59.0, 58.0]], 3.0);
        assert!(diagonal.refused.is_empty());
        assert!(diagonal.on_edge[1..].iter().all(|&e| e));
        // A run along an edge line has a post at each corner, all on the edge.
        let along = g.follow(&[[0.2, 20.2], [60.0, 20.0]], 3.0);
        assert!(along.refused.is_empty());
        assert!(along.places.iter().all(|p| p.1[1] == 20.0));
        assert_eq!(along.places.len(), 7);
        assert!(along.on_edge[1..].iter().all(|&e| e));
        // Every post is within the corridor of the drawn line.
        for p in &along.places {
            assert!(distance_to_segment(p.1, [0.2, 20.2], [60.0, 20.0]) <= 3.0);
        }
    }

    #[test]
    fn a_free_point_stays_where_it_is_and_its_stretches_run_straight() {
        let image = grid(3, 3);
        let g = graph(&image);
        // The first point is free in the middle of a face, the others snap to corners: the free
        // point is not refused, though no corner is within reach of it.
        let points = [[15.0, 15.0], [20.4, 0.3], [29.6, 0.2]];
        let followed = g.follow_with_free(&points, &[true, false, false], 1.0);
        assert!(followed.refused.is_empty(), "{:?}", followed.refused);
        assert_eq!(followed.points[0], Some([15.0, 15.0]));
        let at: Vec<[f64; 2]> = followed.places.iter().map(|p| p.1).collect();
        assert_eq!(at, vec![[15.0, 15.0], [20.0, 0.0], [30.0, 0.0]], "{at:?}");
        assert_eq!(followed.places[0].0, None);
        // The stretch from the free point is straight and free; the next keeps to the edge.
        assert_eq!(followed.free, vec![false, true, false]);
        assert_eq!(followed.on_edge, vec![false, false, true]);
        // All snapped, the middle of a face has no corner in reach: it is laid as the free one was.
        let snapped = g.follow(&points, 1.0);
        assert!(snapped.refused.is_empty());
        assert_eq!(snapped.laid, vec![0]);
        assert_eq!(snapped.places, followed.places);
        assert_eq!(snapped.free, followed.free);
        // A free point between two snapped ones frees the stretches on both its sides only.
        let middle = g.follow_with_free(
            &[[0.2, 0.3], [5.0, 5.0], [20.2, 0.1], [29.8, 0.3]],
            &[false, true],
            1.0,
        );
        assert!(middle.refused.is_empty());
        assert_eq!(middle.free, vec![false, true, true, false]);
        assert_eq!(middle.on_edge, vec![false, false, false, true]);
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
