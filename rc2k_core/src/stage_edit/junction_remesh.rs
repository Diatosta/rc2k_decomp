//! The faces of a junction's patch made evenly shaped after the patch is cut.
//!
//! The patch builder (`junction_patch`) cuts each tile's place out of the plan and lays it as cells
//! of the exact planar map. Where the cuts of two bands lie a little apart (an arm's end line a
//! metre off the ground's tile cut, a rounded corner's arc beside a road's edge), the cells between
//! them are long and thin: needles, fans and slivers. Here such a place is laid again:
//!
//! - A *zone* is the cells of one place of one tile. A zone with no badly shaped cell is left as it
//!   is; so is every zone of a kerb or a sidewalk (their edges, the kerb's foot and top at one place
//!   of the plan and the ramp where a sidewalk ends, are laid as they are).
//! - No corner of a road, a kerb, a verge or a sidewalk moves, nor one the patch shares with the
//!   faces outside it. A corner inside the ground (every cell round it of ground, every edge from
//!   it between two cells) may be taken away to the other end of a short edge (a sliver or a needle
//!   merged away); points may be added inside a zone (and these alone are moved again, to the middle
//!   of their neighbours) and on an edge between two zones of ground.
//! - A bad zone is cut into the triangles its cells are drawn as. Its worst triangle loses a short
//!   edge where a corner inside the ground may go, or else gets a point (an off-centre: on the line
//!   halving its shortest edge, towards its circumcentre), or the edge of ground that point would
//!   lie by is halved; the diagonals are flipped to the Delaunay ones; a change is kept only where it
//!   leaves the zones better shaped. Then the triangles are paired into four-cornered cells, the
//!   best pairs first.
//! - The surface does not move by more than `FLAT`: a point added inside the ground takes the land's
//!   height (as every corner of the ground alone does once the junctions are laid), one elsewhere
//!   the height of the surface as laid at its place; and every flip, merge, point and pair is
//!   refused where the surface it lays would stand off the surface as it was first laid.
//! - But a verge (no part of the road driven on) whose triangle stands up, a corner far above or
//!   below the edge across from it, is laid across the other diagonal of a pair where that pair
//!   stands up less; the surface so laid is the verge's from then on. Its outline keeps.

use super::junction_patch::{clockwise_from, inner_diagonal};
use super::plan_map::{self, Cell, Pt};
use crate::math::portable;
use std::collections::{BTreeMap, BTreeSet};

/// What may be done to a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ZoneKind {
    /// Laid as it is (a kerb's, a sidewalk's).
    Kept,
    /// Points may be added inside it.
    Inner,
    /// A verge's: as `Inner`, and its triangles may be laid across their other diagonal where that
    /// makes them stand up less (a verge is no part of the road driven on, and its outline keeps).
    Verge,
    /// Ground: points may be added inside it and on its edges with other ground, and its corners
    /// inside the ground may be taken away.
    Ground,
}

/// The least corner a cell may have, in degrees.
pub(super) const LEAST_ANGLE: f64 = 12.0;
/// The widest corner a four-cornered cell may have, in degrees (wider is two cells in a line).
pub(super) const MOST_QUAD_ANGLE: f64 = 168.0;
/// The most a cell may be long for its width: its longest side squared over its area (twice its
/// area for a triangle), so a square is 1.
pub(super) const MOST_ASPECT: f64 = 8.0;
/// A triangle with a corner under this many degrees is given a point (with a margin over
/// `LEAST_ANGLE`, so that two triangles paired keep their corners over it).
const REFINE_ANGLE: f64 = 14.0;
/// A triangle longer for its width than this is given a point.
const REFINE_ASPECT: f64 = 7.0;
/// No point is added nearer than this to a corner there is, in metres: a triangle too small for
/// that is left.
const LEAST_GAP: f64 = 0.25;
/// The most points added to a patch, as a share of its triangles (and at least `LEAST_BUDGET`).
const BUDGET_SHARE: f64 = 0.04;
/// The fewest points a patch may be given.
const LEAST_BUDGET: usize = 4;
/// The longest edge whose end on the ground's inside may be taken to its other end, in metres.
const MOST_MERGE: f64 = 3.0;
/// The most rounds of mending, for each triangle of the patch (a guard: each round adds a point,
/// takes one away or leaves a triangle as it is).
const MOST_ROUNDS_PER_TRIANGLE: usize = 4;
/// A point added by an edge that may not be halved lies at least this share of the edge's length off
/// it.
const EDGE_CLEARANCE: f64 = 0.25;
/// The most the surface may move up or down where the zones are laid again, in metres.
const FLAT: f64 = 0.005;
/// The passes of moving the added points to the middle of their neighbours.
const SMOOTHING_PASSES: usize = 3;
/// A triangle stands up where a corner of it is more than `MOST_RISE` (in metres) above or below
/// its edge across from it and its rise over the way to that edge is more than `MOST_STEEP`.
const MOST_RISE: f64 = 0.3;
const MOST_STEEP: f64 = 0.5;

/// The measures of a cell's outline (in order round it, in the plan's units): its least and widest
/// corner in degrees and its aspect.
pub(super) fn shape(ring: &[Pt]) -> (f64, f64, f64) {
    let n = ring.len();
    let p: Vec<[f64; 2]> = ring.iter().map(|q| [q.x as f64, q.y as f64]).collect();
    let twice: f64 = (0..n)
        .map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1])
        .sum::<f64>()
        .abs();
    let longest2 = (0..n)
        .map(|i| (p[(i + 1) % n][0] - p[i][0]).powi(2) + (p[(i + 1) % n][1] - p[i][1]).powi(2))
        .fold(0.0, f64::max);
    let aspect = if twice > 0.0 {
        longest2 / if n == 3 { twice } else { twice / 2.0 }
    } else {
        f64::INFINITY
    };
    let (mut least, mut most) = (180.0f64, 0.0f64);
    for i in 0..n {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (u, w) = ([a[0] - b[0], a[1] - b[1]], [c[0] - b[0], c[1] - b[1]]);
        let angle = portable::atan2((u[0] * w[1] - u[1] * w[0]).abs(), u[0] * w[0] + u[1] * w[1])
            .to_degrees();
        least = least.min(angle);
        most = most.max(angle);
    }
    (least, most, aspect)
}

/// Whether a cell's outline breaks a limit of a well-shaped face.
fn badly_shaped(ring: &[Pt]) -> bool {
    let (least, most, aspect) = shape(ring);
    least < LEAST_ANGLE || (ring.len() == 4 && most > MOST_QUAD_ANGLE) || aspect > MOST_ASPECT
}

/// Whether a triangle is to be given a point.
fn to_refine(ring: &[Pt]) -> bool {
    let (least, _, aspect) = shape(ring);
    least < REFINE_ANGLE || aspect > REFINE_ASPECT
}

fn ids(cell: &Cell) -> &[u32] {
    match cell {
        Cell::Triangle(v) => v,
        Cell::Quad(v) => v,
    }
}

/// A cell's triangles (its corners counter-clockwise; a four-cornered cell is convex).
#[cfg(test)]
fn triangles_of(cell: &Cell) -> Vec<[u32; 3]> {
    match *cell {
        Cell::Triangle(t) => vec![t],
        Cell::Quad([a, b, c, d]) => vec![[a, b, c], [a, c, d]],
    }
}

/// The patch at work: its corners with their heights and, for each zone laid again, its triangles.
struct Work<'a> {
    at: &'a mut Vec<Pt>,
    up: &'a mut Vec<f64>,
    /// Corners that were added inside a zone (they alone may move).
    inner: Vec<bool>,
    kinds: &'a [ZoneKind],
    /// The triangles of each zone being laid again (none: its cells as they were).
    tris: Vec<Option<Vec<[u32; 3]>>>,
    /// The triangles of each zone being laid again as they were first, for the heights.
    first: Vec<Vec<[u32; 3]>>,
    /// The zones whose triangles have a corner more, or one less, than they had.
    touched: Vec<bool>,
    /// Each zone's first corner, which tells the diagonal its four-cornered faces are drawn across.
    first_corner: &'a [Pt],
    /// The most the surface may move up or down, in the units of the heights.
    flat: f64,
    /// `MOST_RISE` in the units of the heights.
    rise: f64,
    /// The height a corner inside the ground has at a place: the land's (none where the land
    /// leaves the corner its own).
    ground_up: &'a dyn Fn(Pt) -> Option<f64>,
    /// Whether a corner is one the patch shares with the faces outside it.
    outside: &'a dyn Fn(Pt) -> bool,
}

impl Work<'_> {
    fn turn(&self, a: u32, b: u32, c: u32) -> i32 {
        plan_map::orient(
            self.at[a as usize],
            self.at[b as usize],
            self.at[c as usize],
        )
    }

    fn ring(&self, ids: &[u32]) -> Vec<Pt> {
        ids.iter().map(|&v| self.at[v as usize]).collect()
    }

    /// Takes a zone into work (its cells as the triangles they are drawn as).
    fn open(&mut self, zone: usize, cells: &[(u32, Vec<Cell>)]) {
        if self.tris[zone].is_none() {
            let t: Vec<[u32; 3]> = cells[zone]
                .1
                .iter()
                .flat_map(|c| match *c {
                    Cell::Triangle(t) => vec![t],
                    Cell::Quad(q) => {
                        let (d, e) = self.drawn_diagonal(zone, q);
                        // (The ring is counter-clockwise: from one end of the diagonal round to
                        // the other and on.)
                        let k = q.iter().position(|&v| v == d).unwrap_or(0);
                        let r = [q[k], q[(k + 1) % 4], q[(k + 2) % 4], q[(k + 3) % 4]];
                        debug_assert_eq!(r[2], e);
                        vec![[r[0], r[1], r[2]], [r[0], r[2], r[3]]]
                    }
                })
                .collect();
            self.first[zone] = t.clone();
            self.tris[zone] = Some(t);
        }
    }

    /// Every directed edge of every zone with the zone it is of.
    fn owners(&self, cells: &[(u32, Vec<Cell>)]) -> BTreeMap<(u32, u32), usize> {
        let mut out = BTreeMap::new();
        for (z, (_, list)) in cells.iter().enumerate() {
            match &self.tris[z] {
                Some(tris) => {
                    for t in tris {
                        for k in 0..3 {
                            out.insert((t[k], t[(k + 1) % 3]), z);
                        }
                    }
                }
                None => {
                    for cell in list {
                        let v = ids(cell);
                        for k in 0..v.len() {
                            out.insert((v[k], v[(k + 1) % v.len()]), z);
                        }
                    }
                }
            }
        }
        out
    }

    /// The diagonal a four-cornered cell of a zone (counter-clockwise) is drawn across: the faces
    /// are drawn as two triangles across the corners 1 and 3 of their clockwise ring from the
    /// corner nearest the zone's first corner (or the next ring on, where that diagonal lies outside).
    fn drawn_diagonal(&self, zone: usize, quad: [u32; 4]) -> (u32, u32) {
        let places: Vec<Pt> = quad.iter().map(|&v| self.at[v as usize]).collect();
        let mut ring = clockwise_from(&places, self.first_corner[zone]);
        if !inner_diagonal(&ring) {
            ring.rotate_left(1);
        }
        let id = |p: Pt| quad[places.iter().position(|&q| q == p).unwrap_or(0)];
        (id(ring[1]), id(ring[3]))
    }

    /// Whether triangles laid in a zone keep its surface as it was first laid: at each one's middle
    /// and the middles of its edges the height between its corners is within `flat` of the first.
    fn keeps_surface(&self, tris: &[[u32; 3]]) -> bool {
        tris.iter().all(|t| {
            let p = t.map(|v| self.at[v as usize]);
            let h = t.map(|v| self.up[v as usize]);
            let mid = |a: usize, b: usize| Pt::new((p[a].x + p[b].x) / 2, (p[a].y + p[b].y) / 2);
            let samples = [
                (
                    Pt::new(
                        (p[0].x + p[1].x + p[2].x) / 3,
                        (p[0].y + p[1].y + p[2].y) / 3,
                    ),
                    (h[0] + h[1] + h[2]) / 3.0,
                ),
                (mid(0, 1), (h[0] + h[1]) / 2.0),
                (mid(1, 2), (h[1] + h[2]) / 2.0),
                (mid(2, 0), (h[2] + h[0]) / 2.0),
            ];
            samples.iter().all(|&(q, here)| {
                self.surface_at(q)
                    .is_none_or(|was| (here - was).abs() <= self.flat)
            })
        })
    }

    /// Flips the diagonals of a zone's triangles to the Delaunay ones, where the surface keeps.
    fn settle(&mut self, zone: usize) {
        for _ in 0..MOST_FLIP_PASSES {
            let Some(tris) = self.tris[zone].clone() else {
                return;
            };
            let mut edges: BTreeMap<(u32, u32), (usize, u32)> = BTreeMap::new();
            for (i, t) in tris.iter().enumerate() {
                for k in 0..3 {
                    edges.insert((t[k], t[(k + 1) % 3]), (i, t[(k + 2) % 3]));
                }
            }
            let mut flipped = None;
            for (&(u, v), &(i, p)) in &edges {
                let Some(&(j, q)) = edges.get(&(v, u)) else {
                    continue;
                };
                if j <= i || p == q {
                    continue;
                }
                let quad = [u, q, v, p];
                let convex =
                    (0..4).all(|k| self.turn(quad[k], quad[(k + 1) % 4], quad[(k + 2) % 4]) > 0);
                let at = |v: u32| self.at[v as usize];
                if !convex || !in_circle(at(u), at(v), at(p), at(q)) {
                    continue;
                }
                let new = [[q, v, p], [p, u, q]];
                if self.keeps_surface(&new) {
                    flipped = Some((i, j, new));
                    break;
                }
            }
            let Some((i, j, new)) = flipped else {
                return;
            };
            if let Some(tris) = self.tris[zone].as_mut() {
                tris[i] = new[0];
                tris[j] = new[1];
            }
        }
    }

    /// The height a point added at `p` in a zone takes: inside the ground, the land's; else the
    /// surface's as laid there.
    fn point_height(&self, zone: usize, p: Pt) -> Option<f64> {
        let land = (self.kinds[zone] == ZoneKind::Ground)
            .then(|| (self.ground_up)(p))
            .flatten();
        land.or_else(|| self.surface_at(p))
    }

    /// How the triangles of some zones are shaped: how many are to be mended, and the least corner.
    fn quality(&self, zones: &[usize]) -> (usize, f64) {
        let mut count = 0;
        let mut least = 180.0f64;
        for &z in zones {
            for t in self.tris[z].iter().flatten() {
                let ring = self.ring(t);
                count += usize::from(to_refine(&ring));
                least = least.min(shape(&ring).0);
            }
        }
        (count, least)
    }

    /// Runs a change of some zones and keeps it only where it left them better shaped (fewer
    /// triangles to mend, or the least corner wider) with the surface kept round every point it
    /// added; else the zones are as they were.
    fn attempt(&mut self, zones: &[usize], change: impl FnOnce(&mut Self) -> bool) -> bool {
        let saved: Vec<(Option<Vec<[u32; 3]>>, bool)> = zones
            .iter()
            .map(|&z| (self.tris[z].clone(), self.touched[z]))
            .collect();
        let had = self.at.len();
        let before = self.quality(zones);
        let done = change(self);
        let after = self.quality(zones);
        let better = after.0 < before.0 || (after.0 == before.0 && after.1 > before.1);
        let kept = done
            && better
            && zones.iter().all(|&z| {
                let round: Vec<[u32; 3]> = self.tris[z]
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|t| t.iter().any(|&v| v as usize >= had))
                    .collect();
                self.keeps_surface(&round)
            });
        if !kept {
            for (&z, (tris, touched)) in zones.iter().zip(saved) {
                self.tris[z] = tris;
                self.touched[z] = touched;
            }
            self.at.truncate(had);
            self.up.truncate(had);
            self.inner.truncate(had);
        }
        kept
    }

    /// The height of the surface as it was first laid at `p`, from the first triangles of the
    /// zones at work (a zone may come to cover a place of another's where a corner is taken away).
    fn surface_at(&self, p: Pt) -> Option<f64> {
        let at = |v: u32| self.at[v as usize];
        self.first.iter().flatten().find_map(|t| {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            let whole = cross(a, b, c);
            if whole <= 0.0 {
                return None;
            }
            let (wa, wb, wc) = (cross(p, b, c), cross(a, p, c), cross(a, b, p));
            (wa >= 0.0 && wb >= 0.0 && wc >= 0.0).then(|| {
                (wa * self.up[t[0] as usize]
                    + wb * self.up[t[1] as usize]
                    + wc * self.up[t[2] as usize])
                    / whole
            })
        })
    }

    /// How steeply a triangle stands up: the most rise over run of a corner above or below its
    /// edge across, of those rising more than `MOST_RISE` (0 for none).
    fn standing(&self, t: [u32; 3]) -> f64 {
        let mut steepest = 0.0f64;
        for k in 0..3 {
            let (a, o, top) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let (pa, po, pt) = (
                self.at[a as usize],
                self.at[o as usize],
                self.at[top as usize],
            );
            let d = [(po.x - pa.x) as f64, (po.y - pa.y) as f64];
            let l2 = d[0] * d[0] + d[1] * d[1];
            let share = if l2 == 0.0 {
                0.0
            } else {
                ((((pt.x - pa.x) as f64) * d[0] + ((pt.y - pa.y) as f64) * d[1]) / l2)
                    .clamp(0.0, 1.0)
            };
            let foot = [pa.x as f64 + d[0] * share, pa.y as f64 + d[1] * share];
            let edge = self.up[a as usize] + (self.up[o as usize] - self.up[a as usize]) * share;
            let rise = (self.up[top as usize] - edge).abs();
            let run = ((pt.x as f64 - foot[0]).powi(2) + (pt.y as f64 - foot[1]).powi(2)).sqrt();
            if rise > self.rise {
                steepest = steepest.max(rise / run.max(f64::MIN_POSITIVE));
            }
        }
        steepest
    }

    fn add_point(&mut self, p: Pt, up: f64, inner: bool) -> u32 {
        self.at.push(p);
        self.up.push(up);
        self.inner.push(inner);
        (self.at.len() - 1) as u32
    }
}

/// The most flips while a zone settles.
const MOST_FLIP_PASSES: usize = 400;

/// Whether the point `d` lies inside the circle through the counter-clockwise triangle a, b, c.
fn in_circle(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let rel = |p: Pt| ((p.x - d.x) as f64, (p.y - d.y) as f64);
    let ((ax, ay), (bx, by), (cx, cy)) = (rel(a), rel(b), rel(c));
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    ax * (by * c2 - b2 * cy) - ay * (bx * c2 - b2 * cx) + a2 * (bx * cy - by * cx) > 0.0
}

/// Twice the signed area of the triangle a, b, c, in floating point.
fn cross(a: Pt, b: Pt, c: Pt) -> f64 {
    let (bx, by) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let (cx, cy) = ((c.x - a.x) as f64, (c.y - a.y) as f64);
    bx * cy - by * cx
}

/// The centre of the circle through a, b, c (counter-clockwise, not in a line).
fn circumcentre(a: Pt, b: Pt, c: Pt) -> Option<Pt> {
    let (bx, by) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let (cx, cy) = ((c.x - a.x) as f64, (c.y - a.y) as f64);
    let d = 2.0 * (bx * cy - by * cx);
    if d <= 0.0 {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let ux = (cy * b2 - by * c2) / d;
    let uy = (bx * c2 - cx * b2) / d;
    Some(Pt::new(a.x + ux.round() as i64, a.y + uy.round() as i64))
}

/// Where a point is added to mend a bad triangle (counter-clockwise a, b, c): on the line halving
/// its shortest edge, towards its circumcentre, no further than the corner of an equal-sided
/// triangle on that edge (an off-centre: the new triangle on the shortest edge is well shaped, and
/// fewer points are needed than at circumcentres).
fn off_centre(a: Pt, b: Pt, c: Pt) -> Option<Pt> {
    let centre = circumcentre(a, b, c)?;
    let corners = [a, b, c];
    let (p, q) = (0..3)
        .map(|k| (corners[k], corners[(k + 1) % 3]))
        .min_by(|e, f| far(e.0, e.1).total_cmp(&far(f.0, f.1)))?;
    let mid = [(p.x + q.x) as f64 / 2.0, (p.y + q.y) as f64 / 2.0];
    let to = [centre.x as f64 - mid[0], centre.y as f64 - mid[1]];
    let reach = (to[0] * to[0] + to[1] * to[1]).sqrt();
    let most = far(p, q) * EQUAL_SIDED_HEIGHT;
    if reach <= most || reach == 0.0 {
        return Some(centre);
    }
    let k = most / reach;
    Some(Pt::new(
        (mid[0] + to[0] * k).round() as i64,
        (mid[1] + to[1] * k).round() as i64,
    ))
}

/// The height of an equal-sided triangle over its side, as a share of the side.
const EQUAL_SIDED_HEIGHT: f64 = 0.866_025_403_784_438_6;

/// Whether `p` lies inside the circle whose diameter is the edge from `u` to `v`.
fn encroaches(p: Pt, u: Pt, v: Pt) -> bool {
    let (ax, ay) = ((u.x - p.x) as i128, (u.y - p.y) as i128);
    let (bx, by) = ((v.x - p.x) as i128, (v.y - p.y) as i128);
    ax * bx + ay * by < 0
}

fn far(p: Pt, q: Pt) -> f64 {
    (((p.x - q.x) as f64).powi(2) + ((p.y - q.y) as f64).powi(2)).sqrt()
}

/// What the re-mesh is told of the patch's surroundings.
pub(super) struct Ground<'a> {
    /// The height the land will have at a place of the ground, `None` where a point there is kept
    /// at the height it was laid (in the unit of `up`).
    pub(super) height: &'a dyn Fn(Pt) -> Option<f64>,
    /// Whether a corner is one the patch shares with the faces outside it.
    pub(super) outside: &'a dyn Fn(Pt) -> bool,
}

/// Lays the badly shaped zones of a patch again (see the module's notes). `at` and `up` are the
/// corners of the cells and their heights (in any unit of height), and grow by the points added;
/// `kinds` tells what may be done to each zone of `cells`; `ground` the land's height and the
/// corners the patch shares with the faces outside it; `unit` is the plan's units in a metre. Returns the number of
/// points added.
pub(super) fn even_out(
    at: &mut Vec<Pt>,
    up: &mut Vec<f64>,
    cells: &mut [(u32, Vec<Cell>)],
    kinds: &[ZoneKind],
    first_corner: &[Pt],
    unit: f64,
    ground: &Ground,
) -> usize {
    // One number for each place of the plan.
    let mut first_at: BTreeMap<Pt, u32> = BTreeMap::new();
    for (_, list) in cells.iter_mut() {
        for cell in list.iter_mut() {
            let v = match cell {
                Cell::Triangle(v) => &mut v[..],
                Cell::Quad(v) => &mut v[..],
            };
            for id in v.iter_mut() {
                *id = *first_at.entry(at[*id as usize]).or_insert(*id);
            }
        }
    }
    let mut bad: Vec<usize> = (0..cells.len())
        .filter(|&z| kinds[z] != ZoneKind::Kept)
        .filter(|&z| {
            cells[z].1.iter().any(|c| {
                let ring: Vec<Pt> = ids(c).iter().map(|&v| at[v as usize]).collect();
                badly_shaped(&ring)
            })
        })
        .collect();
    let triangles: usize = cells
        .iter()
        .map(|(_, l)| l.iter().map(|c| ids(c).len() - 2).sum::<usize>())
        .sum();
    let budget = ((triangles as f64 * BUDGET_SHARE).ceil() as usize).max(LEAST_BUDGET);
    let n = at.len();
    let mut work = Work {
        at,
        up,
        inner: vec![false; n],
        kinds,
        tris: vec![None; cells.len()],
        first: vec![Vec::new(); cells.len()],
        touched: vec![false; cells.len()],
        first_corner,
        flat: FLAT * unit,
        rise: MOST_RISE * unit,
        ground_up: ground.height,
        outside: ground.outside,
    };
    // A verge with a triangle standing up is laid again too.
    for z in 0..cells.len() {
        if kinds[z] == ZoneKind::Verge && !bad.contains(&z) {
            work.open(z, cells);
            let tris = work.tris[z].take().unwrap_or_default();
            if tris.iter().any(|&t| work.standing(t) > MOST_STEEP) {
                work.tris[z] = Some(tris);
                bad.push(z);
            } else {
                work.first[z].clear();
            }
        }
    }
    if bad.is_empty() {
        return 0;
    }
    bad.sort_unstable();
    // A corner inside the ground (every cell round it of ground, every edge from it between two
    // cells) is laid at the land's height after the junctions: the surface is that from here on.
    {
        let mut edges: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut not_ground: BTreeSet<u32> = BTreeSet::new();
        for (z, (_, list)) in cells.iter().enumerate() {
            for cell in list {
                let v = ids(cell);
                for k in 0..v.len() {
                    edges.insert((v[k], v[(k + 1) % v.len()]));
                }
                if kinds[z] != ZoneKind::Ground {
                    not_ground.extend(v.iter().copied());
                }
            }
        }
        let mut open: BTreeSet<u32> = BTreeSet::new();
        for &(a, b) in &edges {
            if !edges.contains(&(b, a)) {
                open.insert(a);
                open.insert(b);
            }
        }
        for &(a, _) in &edges {
            if !open.contains(&a)
                && !not_ground.contains(&a)
                && !(ground.outside)(work.at[a as usize])
                && let Some(h) = (ground.height)(work.at[a as usize])
            {
                work.up[a as usize] = h;
            }
        }
    }
    for &z in &bad {
        work.open(z, cells);
        work.settle(z);
    }
    let gap = LEAST_GAP * unit;
    let reach = MOST_MERGE * unit;
    let mut rounds = 0;
    let mut added = 0;
    let mut left: BTreeSet<[u32; 3]> = BTreeSet::new();
    loop {
        // The worst triangle still to be mended, of every zone at work.
        let mut worst: Option<(f64, usize, [u32; 3])> = None;
        for (z, tris) in work.tris.iter().enumerate() {
            let Some(tris) = tris else { continue };
            if work.kinds[z] == ZoneKind::Kept {
                continue;
            }
            for t in tris {
                let mut key = *t;
                key.sort_unstable();
                let ring = work.ring(t);
                if left.contains(&key) || !to_refine(&ring) {
                    continue;
                }
                let (least, _, _) = shape(&ring);
                if worst.is_none_or(|w| least < w.0) {
                    worst = Some((least, z, *t));
                }
            }
        }
        let Some((_, z, t)) = worst else { break };
        let mut key = t;
        key.sort_unstable();
        rounds += 1;
        if rounds > MOST_ROUNDS_PER_TRIANGLE * triangles {
            break;
        }
        // (A short edge with a corner of the ground's inside at an end is taken away first: the
        // corner goes to the edge's other end, and no point is added.)
        let mut edges: Vec<(u32, u32)> = (0..3).map(|k| (t[k], t[(k + 1) % 3])).collect();
        edges.sort_by(|e, f| {
            let l = |e: &(u32, u32)| far(work.at[e.0 as usize], work.at[e.1 as usize]);
            l(e).total_cmp(&l(f)).then(e.cmp(f))
        });
        let merged = edges.iter().any(|&(p, q)| {
            (far(work.at[p as usize], work.at[q as usize]) <= reach)
                && ((movable(&work, cells, p) && collapse(&mut work, cells, p, q))
                    || (movable(&work, cells, q) && collapse(&mut work, cells, q, p)))
        });
        if merged {
            continue;
        }
        if added >= budget {
            left.insert(key);
            continue;
        }
        match mend(&mut work, cells, z, t, gap) {
            Some(n) => added += n,
            None => {
                left.insert(key);
            }
        }
    }
    smooth(&mut work);
    for (z, _) in kinds
        .iter()
        .enumerate()
        .filter(|(_, k)| **k == ZoneKind::Verge)
    {
        lay_less_steep(&mut work, z);
    }
    // The zones at work paired into cells again.
    for z in 0..cells.len() {
        if let Some(tris) = &work.tris[z] {
            let laid = pair_well(&work, z, tris);
            // (A zone whose corners are the same keeps its cells unless it is laid better.)
            if work.touched[z] || score(work.at, &laid) > score(work.at, &cells[z].1) {
                cells[z].1 = laid;
            }
        }
    }
    added
}

/// How well a zone's cells are shaped, to compare two ways of laying it: fewer bad cells first,
/// then a wider least corner, then fewer cells.
fn score(at: &[Pt], cells: &[Cell]) -> (std::cmp::Reverse<usize>, i64, std::cmp::Reverse<usize>) {
    let rings: Vec<Vec<Pt>> = cells
        .iter()
        .map(|c| ids(c).iter().map(|&v| at[v as usize]).collect())
        .collect();
    let bad = rings.iter().filter(|r| badly_shaped(r)).count();
    let least = rings.iter().map(|r| shape(r).0).fold(180.0f64, f64::min);
    (
        std::cmp::Reverse(bad),
        (least * 1000.0).round() as i64,
        std::cmp::Reverse(cells.len()),
    )
}

/// The zones with a cell or a triangle at the corner `v`.
fn zones_at(work: &Work, cells: &[(u32, Vec<Cell>)], v: u32) -> Vec<usize> {
    (0..cells.len())
        .filter(|&z| match &work.tris[z] {
            Some(tris) => tris.iter().any(|t| t.contains(&v)),
            None => cells[z].1.iter().any(|c| ids(c).contains(&v)),
        })
        .collect()
}

/// Whether the corner `v` lies inside the ground: every cell round it is of a zone of ground and
/// every edge from it has a cell on both sides (so it is no corner of a road's, a verge's, a
/// kerb's or a sidewalk's, nor of the patch's outline, which it shares with the faces outside).
fn movable(work: &Work, cells: &[(u32, Vec<Cell>)], v: u32) -> bool {
    if (work.outside)(work.at[v as usize]) {
        return false;
    }
    let zones = zones_at(work, cells, v);
    if zones.is_empty() || zones.iter().any(|&z| work.kinds[z] != ZoneKind::Ground) {
        return false;
    }
    let owners = work.owners(cells);
    owners
        .keys()
        .filter(|&&(a, b)| a == v || b == v)
        .all(|&(a, b)| owners.contains_key(&(b, a)))
}

/// Takes the corner `u` away to the corner `v` at the other end of an edge (in every zone round
/// it): only where no triangle round it turns over, the two corners have no neighbours in common
/// but the two across the edge, and the worst corner of the triangles round it gets wider.
fn collapse(work: &mut Work, cells: &[(u32, Vec<Cell>)], u: u32, v: u32) -> bool {
    let zones = zones_at(work, cells, u);
    for &z in &zones {
        work.open(z, cells);
    }
    let all: Vec<[u32; 3]> = zones
        .iter()
        .flat_map(|&z| work.tris[z].iter().flatten().copied())
        .collect();
    let round_u: Vec<[u32; 3]> = all.iter().copied().filter(|t| t.contains(&u)).collect();
    let across: Vec<u32> = round_u
        .iter()
        .filter(|t| t.contains(&v))
        .map(|t| t.iter().copied().find(|&o| o != u && o != v).unwrap_or(u))
        .collect();
    if across.len() != 2 {
        return false;
    }
    let near = |p: u32| -> BTreeSet<u32> {
        all.iter()
            .filter(|t| t.contains(&p))
            .flatten()
            .copied()
            .filter(|&o| o != p)
            .collect()
    };
    let common: BTreeSet<u32> = near(u).intersection(&near(v)).copied().collect();
    if common != across.iter().copied().collect() {
        return false;
    }
    let before = round_u
        .iter()
        .map(|t| shape(&work.ring(t)).0)
        .fold(180.0f64, f64::min);
    let mut after = 180.0f64;
    for t in round_u.iter().filter(|t| !t.contains(&v)) {
        let moved = t.map(|o| if o == u { v } else { o });
        if work.turn(moved[0], moved[1], moved[2]) <= 0 {
            return false;
        }
        after = after.min(shape(&work.ring(&moved)).0);
    }
    if after <= before {
        return false;
    }
    let laid: Vec<(usize, Vec<[u32; 3]>)> = zones
        .iter()
        .map(|&z| {
            let tris: Vec<[u32; 3]> = work.tris[z]
                .iter()
                .flatten()
                .filter(|t| !(t.contains(&u) && t.contains(&v)))
                .map(|t| t.map(|o| if o == u { v } else { o }))
                .collect();
            (z, tris)
        })
        .collect();
    if !laid.iter().all(|(_, tris)| {
        let moved: Vec<[u32; 3]> = tris.iter().copied().filter(|t| t.contains(&v)).collect();
        work.keeps_surface(&moved)
    }) {
        return false;
    }
    for (z, tris) in laid {
        work.tris[z] = Some(tris);
        work.touched[z] = true;
        work.settle(z);
    }
    true
}

/// Mends a triangle of a zone by a point at its circumcentre, or by halving an edge of ground the
/// centre lies by: the number of points added, or none where it cannot be mended.
fn mend(
    work: &mut Work,
    cells: &[(u32, Vec<Cell>)],
    z: usize,
    t: [u32; 3],
    gap: f64,
) -> Option<usize> {
    let [a, b, c] = t.map(|v| work.at[v as usize]);
    let centre = off_centre(a, b, c)?;
    let owners = work.owners(cells);
    let tris = work.tris[z].as_ref()?;
    // The zone's outline: its edges no other triangle of it has.
    let own: BTreeSet<(u32, u32)> = tris
        .iter()
        .flat_map(|t| (0..3).map(move |k| (t[k], t[(k + 1) % 3])))
        .collect();
    let outline: Vec<(u32, u32)> = own
        .iter()
        .copied()
        .filter(|&(u, v)| !own.contains(&(v, u)))
        .collect();
    // (The longest edge the centre lies by is halved first.)
    let mut by: Vec<(u32, u32)> = outline
        .iter()
        .copied()
        .filter(|&(u, v)| encroaches(centre, work.at[u as usize], work.at[v as usize]))
        .collect();
    by.sort_by(|p, q| {
        let l = |e: &(u32, u32)| far(work.at[e.0 as usize], work.at[e.1 as usize]);
        l(q).total_cmp(&l(p)).then(p.cmp(q))
    });
    if let Some(&(u, v)) = by
        .iter()
        .find(|&&(u, v)| may_halve(work, &owners, z, (u, v)))
        && far(work.at[u as usize], work.at[v as usize]) >= 2.0 * gap
    {
        let zones: Vec<usize> = [Some(z), owners.get(&(v, u)).copied()]
            .into_iter()
            .flatten()
            .collect();
        if let Some(&o) = zones.get(1) {
            work.open(o, cells);
        }
        return work
            .attempt(&zones, |work| halve(work, cells, &owners, z, (u, v)))
            .then_some(1);
    }
    // (By an edge that may not be halved the point is still added, if it lies far enough off
    // the edge for the triangle on it not to be thin.)
    if by.iter().any(|&(u, v)| {
        let (p, q) = (work.at[u as usize], work.at[v as usize]);
        let off = cross(p, q, centre).abs() / far(p, q).max(1.0);
        off < EDGE_CLEARANCE * far(p, q)
    }) {
        return None;
    }
    // The centre must lie inside the zone, not near a corner there is.
    let inside = tris.iter().position(|t| {
        (0..3).all(|k| {
            plan_map::orient(
                work.at[t[k] as usize],
                work.at[t[(k + 1) % 3] as usize],
                centre,
            ) > 0
        })
    })?;
    if work.at.iter().any(|&p| far(p, centre) < gap) {
        return None;
    }
    let up = work.point_height(z, centre)?;
    work.attempt(&[z], |work| {
        let m = work.add_point(centre, up, true);
        work.touched[z] = true;
        let Some(tris) = work.tris[z].as_mut() else {
            return false;
        };
        let [p, q, r] = tris[inside];
        tris[inside] = [p, q, m];
        tris.push([q, r, m]);
        tris.push([r, p, m]);
        work.settle(z);
        true
    })
    .then_some(1)
}

/// Whether the edge `u` -> `v` of zone `z` may be halved: an edge between two zones of ground of
/// the patch (both take the point, at the height along the edge: no crack, no step).
fn may_halve(
    work: &Work,
    owners: &BTreeMap<(u32, u32), usize>,
    z: usize,
    (u, v): (u32, u32),
) -> bool {
    work.kinds[z] == ZoneKind::Ground
        && owners
            .get(&(v, u))
            .is_some_and(|&other| other != z && work.kinds[other] == ZoneKind::Ground)
}

/// Halves the edge `u` -> `v` of zone `z` (and the same edge of the zone on its other side): false
/// where the point halfway, on the plan's grid, would turn a triangle over.
fn halve(
    work: &mut Work,
    cells: &[(u32, Vec<Cell>)],
    owners: &BTreeMap<(u32, u32), usize>,
    z: usize,
    (u, v): (u32, u32),
) -> bool {
    let (p, q) = (work.at[u as usize], work.at[v as usize]);
    let mid = Pt::new((p.x + q.x).div_euclid(2), (p.y + q.y).div_euclid(2));
    let other = owners.get(&(v, u)).copied();
    if let Some(o) = other {
        work.open(o, cells);
    }
    // The triangle of each side the edge is of, with its corner off the edge.
    let side = |work: &Work, zone: usize, (e, f): (u32, u32)| -> Option<(usize, u32)> {
        work.tris[zone]
            .as_ref()?
            .iter()
            .enumerate()
            .find_map(|(i, t)| {
                (0..3)
                    .find_map(|k| (t[k] == e && t[(k + 1) % 3] == f).then_some((i, t[(k + 2) % 3])))
            })
    };
    let Some((i, w)) = side(work, z, (u, v)) else {
        return false;
    };
    let there = match other {
        Some(o) => match side(work, o, (v, u)) {
            Some(s) => Some((o, s)),
            None => return false,
        },
        None => None,
    };
    let fine = |a: Pt, b: Pt, c: Pt| plan_map::orient(a, b, c) > 0;
    let wp = work.at[w as usize];
    if !fine(p, mid, wp) || !fine(mid, q, wp) {
        return false;
    }
    if let Some((_, (_, w2))) = there {
        let wq = work.at[w2 as usize];
        if !fine(q, mid, wq) || !fine(mid, p, wq) {
            return false;
        }
    }
    let up = (work.ground_up)(mid).unwrap_or(0.5 * (work.up[u as usize] + work.up[v as usize]));
    let m = work.add_point(mid, up, false);
    work.touched[z] = true;
    if let Some((o, _)) = there {
        work.touched[o] = true;
    }
    if let Some(tris) = work.tris[z].as_mut() {
        tris[i] = [u, m, w];
        tris.push([m, v, w]);
    }
    work.settle(z);
    if let Some((o, (j, w2))) = there
        && let Some(tris) = work.tris[o].as_mut()
    {
        tris[j] = [v, m, w2];
        tris.push([m, u, w2]);
    }
    if let Some((o, _)) = there {
        work.settle(o);
    }
    true
}

/// Moves each point added inside a zone to the middle of its neighbours, where no triangle round it
/// turns over and its worst corner round it is no worse; its height goes with it.
fn smooth(work: &mut Work) {
    for _ in 0..SMOOTHING_PASSES {
        for z in 0..work.tris.len() {
            let Some(tris) = work.tris[z].clone() else {
                continue;
            };
            let points: BTreeSet<u32> = tris
                .iter()
                .flatten()
                .copied()
                .filter(|&v| work.inner[v as usize])
                .collect();
            for v in points {
                let round: Vec<[u32; 3]> =
                    tris.iter().copied().filter(|t| t.contains(&v)).collect();
                let near: BTreeSet<u32> = round
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|&o| o != v)
                    .collect();
                let n = near.len() as f64;
                let (sx, sy) = near.iter().fold((0.0, 0.0), |s, &o| {
                    (
                        s.0 + work.at[o as usize].x as f64,
                        s.1 + work.at[o as usize].y as f64,
                    )
                });
                let to = Pt::new((sx / n).round() as i64, (sy / n).round() as i64);
                let worst = |work: &Work| {
                    round
                        .iter()
                        .map(|t| shape(&work.ring(t)).0)
                        .fold(180.0f64, f64::min)
                };
                let before = worst(work);
                let (from, was) = (work.at[v as usize], work.up[v as usize]);
                let Some(h) = work.point_height(z, to) else {
                    continue;
                };
                work.at[v as usize] = to;
                work.up[v as usize] = h;
                let turned = round.iter().any(|t| work.turn(t[0], t[1], t[2]) <= 0);
                if turned || worst(work) < before || !work.keeps_surface(&round) {
                    work.at[v as usize] = from;
                    work.up[v as usize] = was;
                }
            }
        }
    }
}

/// Flips the diagonals of a verge's triangles where the pair stands up less across the other one
/// (and is no worse shaped), the most gain first; the surface so laid is the verge's from then on.
fn lay_less_steep(work: &mut Work, zone: usize) {
    let mut flipped = false;
    for _ in 0..MOST_FLIP_PASSES {
        let Some(tris) = work.tris[zone].clone() else {
            return;
        };
        let mut edges: BTreeMap<(u32, u32), (usize, u32)> = BTreeMap::new();
        for (i, t) in tris.iter().enumerate() {
            for k in 0..3 {
                edges.insert((t[k], t[(k + 1) % 3]), (i, t[(k + 2) % 3]));
            }
        }
        let mut best: Option<(f64, usize, usize, [[u32; 3]; 2])> = None;
        for (&(u, v), &(i, p)) in &edges {
            let Some(&(j, q)) = edges.get(&(v, u)) else {
                continue;
            };
            if j <= i || p == q {
                continue;
            }
            let quad = [u, q, v, p];
            if !(0..4).all(|k| work.turn(quad[k], quad[(k + 1) % 4], quad[(k + 2) % 4]) > 0) {
                continue;
            }
            let old = [tris[i], tris[j]];
            let new = [[q, v, p], [p, u, q]];
            let steepest = |pair: &[[u32; 3]; 2]| {
                pair.iter()
                    .map(|&t| work.standing(t))
                    .fold(0.0f64, f64::max)
            };
            let least = |pair: &[[u32; 3]; 2]| {
                pair.iter()
                    .map(|t| shape(&work.ring(t)).0)
                    .fold(180.0f64, f64::min)
            };
            let gain = steepest(&old) - steepest(&new);
            if steepest(&old) > MOST_STEEP
                && gain > 0.0
                && least(&new) >= least(&old).min(LEAST_ANGLE)
                && best.is_none_or(|b| gain > b.0)
            {
                best = Some((gain, i, j, new));
            }
        }
        let Some((_, i, j, new)) = best else {
            break;
        };
        if let Some(tris) = work.tris[zone].as_mut() {
            tris[i] = new[0];
            tris[j] = new[1];
        }
        flipped = true;
    }
    if flipped {
        work.touched[zone] = true;
        work.first[zone] = work.tris[zone].clone().unwrap_or_default();
    }
}

/// Pairs triangles across their shared edges into four-cornered cells: a pair only where the four
/// corners make a convex cell with no corner wider than `MOST_QUAD_ANGLE` and no worse a shape than
/// a well-shaped face may be, the pair with the best least corner first.
fn pair_well(work: &Work, zone: usize, tris: &[[u32; 3]]) -> Vec<Cell> {
    let point = |v: u32| work.at[v as usize];
    let mut edges: BTreeMap<(u32, u32), (usize, u32)> = BTreeMap::new();
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            edges.insert((tri[k], tri[(k + 1) % 3]), (t, tri[(k + 2) % 3]));
        }
    }
    let mut candidates: Vec<(f64, usize, usize, [u32; 4])> = Vec::new();
    for (&(u, v), &(t, p)) in &edges {
        let tri = tris[t];
        let Some(&(t2, q)) = edges.get(&(v, u)) else {
            continue;
        };
        if t2 <= t || p == q {
            continue;
        }
        let quad = [u, q, v, p];
        let convex = (0..4).all(|k| {
            plan_map::orient(
                point(quad[k]),
                point(quad[(k + 1) % 4]),
                point(quad[(k + 2) % 4]),
            ) > 0
        });
        if !convex {
            continue;
        }
        let ring: Vec<Pt> = quad.iter().map(|&v| point(v)).collect();
        let (least, most, aspect) = shape(&ring);
        if most > MOST_QUAD_ANGLE {
            continue;
        }
        // (A pair well shaped, or no worse than the worse of its two triangles.)
        let worse = [tri, tris[t2]].map(|t| shape(&t.map(point)));
        let well = least >= LEAST_ANGLE && aspect <= MOST_ASPECT;
        let no_worse = worse
            .iter()
            .any(|w| least >= w.0 && aspect <= w.2.max(MOST_ASPECT));
        if !well && !no_worse {
            continue;
        }
        // (Drawn across its other diagonal, the cell must lie on the surface as its triangles do.)
        let (d, e) = work.drawn_diagonal(zone, quad);
        let across_pair = (d == q && e == p) || (d == p && e == q);
        if across_pair && !work.keeps_surface(&[[q, v, p], [p, u, q]]) {
            continue;
        }
        candidates.push((least, t, t2, quad));
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut partner: Vec<Option<(usize, [u32; 4])>> = vec![None; tris.len()];
    for (_, t, t2, quad) in candidates {
        if partner[t].is_none() && partner[t2].is_none() {
            partner[t] = Some((t2, quad));
            partner[t2] = Some((t, quad));
        }
    }
    let mut out = Vec::with_capacity(tris.len());
    for (t, tri) in tris.iter().enumerate() {
        match partner[t] {
            None => out.push(Cell::Triangle(*tri)),
            Some((t2, quad)) if t < t2 => out.push(Cell::Quad(quad)),
            Some(_) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 1000;

    fn pt(x: f64, y: f64) -> Pt {
        Pt::new((x * M as f64) as i64, (y * M as f64) as i64)
    }

    /// A tile of ground 8 m deep whose near edge is cut at 0, 1, 4 and 8 m and its far edge only
    /// at its ends (an arm's end line a metre off the ground's tile cut), fanned, with needles; and
    /// the tile of ground beside it.
    fn fanned_strip() -> (Vec<Pt>, Vec<(u32, Vec<Cell>)>) {
        let at = vec![
            pt(0.0, 0.0),
            pt(1.0, 0.0),
            pt(4.0, 0.0),
            pt(8.0, 0.0),
            pt(8.0, 8.0),
            pt(0.0, 8.0),
            pt(-8.0, 0.0),
            pt(-8.0, 8.0),
        ];
        let cells = vec![
            (
                0,
                vec![
                    Cell::Triangle([0, 1, 5]),
                    Cell::Triangle([1, 2, 5]),
                    Cell::Quad([2, 3, 4, 5]),
                ],
            ),
            (1, vec![Cell::Quad([6, 0, 5, 7])]),
        ];
        (at, cells)
    }

    fn worst(at: &[Pt], cells: &[(u32, Vec<Cell>)]) -> f64 {
        cells
            .iter()
            .flat_map(|(_, l)| l.iter())
            .map(|c| shape(&ids(c).iter().map(|&v| at[v as usize]).collect::<Vec<_>>()).0)
            .fold(180.0, f64::min)
    }

    fn area(at: &[Pt], cells: &[(u32, Vec<Cell>)]) -> f64 {
        cells
            .iter()
            .flat_map(|(_, l)| l.iter())
            .flat_map(triangles_of)
            .map(|t| cross(at[t[0] as usize], at[t[1] as usize], at[t[2] as usize]) / 2.0)
            .sum()
    }

    /// Nothing of the land known, and nothing outside.
    const NO_GROUND: Ground = Ground {
        height: &|_| None,
        outside: &|_| false,
    };

    #[test]
    fn a_fanned_strip_of_ground_is_laid_again_in_well_shaped_faces() {
        let (mut at, mut cells) = fanned_strip();
        let before = (worst(&at, &cells), area(&at, &cells));
        let mut up: Vec<f64> = at.iter().map(|p| p.x as f64 * 0.1).collect();
        let added = even_out(
            &mut at,
            &mut up,
            &mut cells,
            &[ZoneKind::Ground; 2],
            &[Pt::new(0, 0); 2],
            M as f64,
            &NO_GROUND,
        );
        let after = worst(&at, &cells);
        assert!(added > 0, "no point added");
        assert!(after > before.0, "worst corner {} -> {after}", before.0);
        assert!(after >= LEAST_ANGLE, "worst corner {after}");
        assert_eq!(area(&at, &cells), before.1, "the strip's place changed");
        // (The surface was a plane: every point added is on it.)
        for (p, h) in at.iter().zip(&up) {
            assert!((h - p.x as f64 * 0.1).abs() < 1.0, "height of {p:?}");
        }
    }

    #[test]
    fn a_zone_kept_or_well_shaped_is_left_as_it_is() {
        let (mut at, mut cells) = fanned_strip();
        let mut up = vec![0.0; at.len()];
        let was = cells.clone();
        assert_eq!(
            even_out(
                &mut at,
                &mut up,
                &mut cells,
                &[ZoneKind::Kept; 2],
                &[Pt::new(0, 0); 2],
                M as f64,
                &NO_GROUND,
            ),
            0
        );
        assert_eq!(cells, was);
        let mut square = vec![(0, vec![Cell::Quad([0, 3, 4, 5])])];
        let was = square.clone();
        assert_eq!(
            even_out(
                &mut at,
                &mut up,
                &mut square,
                &[ZoneKind::Ground],
                &[Pt::new(0, 0)],
                M as f64,
                &NO_GROUND,
            ),
            0
        );
        assert_eq!(square, was);
    }

    #[test]
    fn a_verge_standing_up_is_laid_across_its_other_diagonal() {
        // (A corner 40 cm above the edge 30 cm from it, beside a flat triangle: the pair is a
        // convex four-cornered place, flat but for that corner.)
        let mut at = vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(2.0, 0.3), pt(2.0, -2.0)];
        let mut up = vec![0.0, 0.0, 0.4 * M as f64, 0.0];
        let kinds = [ZoneKind::Verge];
        let mut work = Work {
            at: &mut at,
            up: &mut up,
            inner: vec![false; 4],
            kinds: &kinds,
            tris: vec![Some(vec![[0, 1, 2], [1, 0, 3]])],
            first: vec![vec![[0, 1, 2], [1, 0, 3]]],
            touched: vec![false],
            first_corner: &[Pt::new(0, 0)],
            flat: FLAT * M as f64,
            rise: MOST_RISE * M as f64,
            ground_up: &|_| None,
            outside: &|_| false,
        };
        assert!(work.standing([0, 1, 2]) > MOST_STEEP);
        lay_less_steep(&mut work, 0);
        let tris = work.tris[0].clone().unwrap();
        assert!(
            tris.iter().all(|t| !(t.contains(&0) && t.contains(&1))),
            "{tris:?}"
        );
        assert!(tris.iter().all(|&t| work.standing(t) <= MOST_STEEP));
        assert!(work.touched[0]);
        // (The surface so laid is the verge's from then on.)
        assert_eq!(work.first[0], tris);
    }

    #[test]
    fn an_edge_between_ground_and_another_band_gets_no_point() {
        // (The strip beside a zone of road along its near edge: no point on that edge.)
        let (mut at, mut cells) = fanned_strip();
        cells.truncate(1);
        at.truncate(6);
        at.push(pt(4.0, -4.0));
        cells.push((
            1,
            vec![
                Cell::Triangle([1, 0, 6]),
                Cell::Triangle([2, 1, 6]),
                Cell::Triangle([3, 2, 6]),
            ],
        ));
        let mut up = vec![0.0; at.len()];
        let had = at.len();
        even_out(
            &mut at,
            &mut up,
            &mut cells,
            &[ZoneKind::Ground, ZoneKind::Inner],
            &[Pt::new(0, 0); 2],
            M as f64,
            &NO_GROUND,
        );
        let on_edge: Vec<Pt> = at[had..].iter().copied().filter(|p| p.y == 0).collect();
        assert_eq!(on_edge, vec![], "points on the edge with the road");
    }
}
