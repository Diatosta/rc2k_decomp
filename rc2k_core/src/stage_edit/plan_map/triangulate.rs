//! Cutting a face into triangles (ear cutting, holes joined to the outline by bridges) and pairing
//! triangles into four-cornered cells. Every test is exact.
//!
//! Every vertex of the face's boundary is a corner of some triangle (so no neighbouring face has a corner
//! lying on this face's edge without sharing it), no triangle is flat, and the triangles meet along whole
//! edges.

use super::exact::{cross, cross3, dot, meets_open, orient};
use super::{PlanError, PlanMap, Pt};

/// A cell of a cut face: three or four corners, counter-clockwise, vertex ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Triangle([u32; 3]),
    /// Convex, no flat corner.
    Quad([u32; 4]),
}

/// Takes out the spurs of a closed walk: a stretch that goes along an edge and straight back.
fn strip_spurs(walk: &[u32]) -> Vec<u32> {
    let mut ring: Vec<u32> = Vec::with_capacity(walk.len());
    for &v in walk {
        if ring.len() >= 2 && ring[ring.len() - 2] == v {
            ring.pop();
        } else {
            ring.push(v);
        }
    }
    // The walk is a ring: a spur can also turn at its seam.
    loop {
        let n = ring.len();
        if n >= 3 && ring[n - 1] == ring[1] {
            ring.remove(0);
            ring.pop();
        } else if n >= 3 && ring[n - 2] == ring[0] {
            ring.pop();
            ring.pop();
        } else {
            return ring;
        }
    }
}

/// Whether the direction `d` from the corner `c` of a ring (counter-clockwise, its inside on the left, `p`
/// before and `n` after) points into the inside.
fn in_wedge(p: Pt, c: Pt, n: Pt, d: (i64, i64)) -> bool {
    let (e1, e2) = ((c.x - p.x, c.y - p.y), (n.x - c.x, n.y - c.y));
    let (s1, s2) = (cross(e1.0, e1.1, d.0, d.1), cross(e2.0, e2.1, d.0, d.1));
    if cross(e1.0, e1.1, e2.0, e2.1) > 0 {
        s1 > 0 && s2 > 0
    } else {
        s1 > 0 || s2 > 0
    }
}

/// The face's triangles.
pub fn triangulate(map: &PlanMap, face: usize) -> Result<Vec<[u32; 3]>, PlanError> {
    let face = map.faces.get(face).ok_or(PlanError("no such face"))?;
    let at = |v: u32| map.vertices[v as usize];
    let mut ring = strip_spurs(&face.outer);
    if ring.len() < 3 {
        return Err(PlanError("a face without an outline"));
    }
    let mut holes: Vec<Vec<u32>> = face
        .holes
        .iter()
        .map(|h| strip_spurs(h))
        .filter(|h| h.len() >= 3)
        .collect();
    // The hole reaching furthest east first.
    holes.sort_by_key(|h| std::cmp::Reverse(h.iter().map(|&v| at(v)).max()));
    while !holes.is_empty() {
        let hole = holes.remove(0);
        ring = join(map, &ring, &hole, &holes)?;
    }
    cut_ears(map, &ring)
}

/// The ring with the hole joined to it by a bridge from the hole's easternmost corner to the nearest corner
/// of the ring it can see.
fn join(
    map: &PlanMap,
    ring: &[u32],
    hole: &[u32],
    others: &[Vec<u32>],
) -> Result<Vec<u32>, PlanError> {
    let at = |v: u32| map.vertices[v as usize];
    let east = hole
        .iter()
        .map(|&v| at(v))
        .max()
        .expect("a hole has corners");
    let hole_corners: Vec<usize> = (0..hole.len()).filter(|&i| at(hole[i]) == east).collect();
    let mut order: Vec<usize> = (0..ring.len()).collect();
    let distance = |i: usize| {
        let p = at(ring[i]);
        dot(p.x - east.x, p.y - east.y, p.x - east.x, p.y - east.y)
    };
    order.sort_by_key(|&i| (distance(i), i));
    let around = |list: &[u32], i: usize| {
        (
            at(list[(i + list.len() - 1) % list.len()]),
            at(list[i]),
            at(list[(i + 1) % list.len()]),
        )
    };
    let blocked = |a: Pt, b: Pt| {
        let walk = |list: &[u32]| {
            (0..list.len()).any(|i| meets_open(a, b, at(list[i]), at(list[(i + 1) % list.len()])))
        };
        walk(ring) || walk(hole) || others.iter().any(|o| walk(o))
    };
    for &oi in &order {
        let (rp, rc, rn) = around(ring, oi);
        for &hi in &hole_corners {
            let (hp, hc, hn) = around(hole, hi);
            let fits = if rc == hc {
                in_wedge(rp, rc, rn, (hn.x - hc.x, hn.y - hc.y))
                    && in_wedge(hp, hc, hn, (rn.x - rc.x, rn.y - rc.y))
            } else {
                in_wedge(rp, rc, rn, (hc.x - rc.x, hc.y - rc.y))
                    && in_wedge(hp, hc, hn, (rc.x - hc.x, rc.y - hc.y))
                    && !blocked(rc, hc)
            };
            if fits {
                let mut out = Vec::with_capacity(ring.len() + hole.len() + 2);
                out.extend_from_slice(&ring[..=oi]);
                out.extend((0..=hole.len()).map(|k| hole[(hi + k) % hole.len()]));
                out.extend_from_slice(&ring[oi..]);
                return Ok(out);
            }
        }
    }
    Err(PlanError("a hole cannot be joined to the outline"))
}

/// Ear cutting of a ring that may touch itself at corners (every corner kept, none flat in a triangle).
fn cut_ears(map: &PlanMap, ring: &[u32]) -> Result<Vec<[u32; 3]>, PlanError> {
    let at = |i: usize| map.vertices[ring[i] as usize];
    let n = ring.len();
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let mut alive = vec![true; n];
    let mut area_left: i128 = (0..n)
        .map(|i| cross(at(i).x, at(i).y, at((i + 1) % n).x, at((i + 1) % n).y))
        .sum();
    let mut left = n;
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut cursor = 0;
    while area_left > 0 {
        if left < 3 {
            return Err(PlanError("ear cutting ran out of corners"));
        }
        let mut found = None;
        let mut i = cursor;
        for _ in 0..left {
            if is_ear(&at, &prev, &next, &alive, i) {
                found = Some(i);
                break;
            }
            i = next[i];
        }
        let Some(i) = found else {
            return Err(PlanError("a face has no ear to cut"));
        };
        let (a, b) = (prev[i], next[i]);
        out.push([ring[a], ring[i], ring[b]]);
        area_left -= cross3(at(a), at(i), at(b));
        next[a] = b;
        prev[b] = a;
        alive[i] = false;
        left -= 1;
        cursor = a;
    }
    Ok(out)
}

/// Whether the corner `i` is an ear: a left turn, and no other corner of the ring in the triangle it makes
/// with its neighbours (a corner at the same place as one of the three counts when its edges go into it).
fn is_ear(
    at: &impl Fn(usize) -> Pt,
    prev: &[usize],
    next: &[usize],
    alive: &[bool],
    i: usize,
) -> bool {
    let (a, b) = (prev[i], next[i]);
    let (pa, pi, pb) = (at(a), at(i), at(b));
    if orient(pa, pi, pb) <= 0 {
        return false;
    }
    // Each corner of the triangle with the direction in and the direction out.
    let corners = [
        (pa, (pa.x - pb.x, pa.y - pb.y), (pi.x - pa.x, pi.y - pa.y)),
        (pi, (pi.x - pa.x, pi.y - pa.y), (pb.x - pi.x, pb.y - pi.y)),
        (pb, (pb.x - pi.x, pb.y - pi.y), (pa.x - pb.x, pa.y - pb.y)),
    ];
    for w in 0..alive.len() {
        if !alive[w] || w == a || w == i || w == b {
            continue;
        }
        let q = at(w);
        if let Some(&(c, e_in, e_out)) = corners.iter().find(|c| c.0 == q) {
            let into = |n: usize| {
                let d = (at(n).x - c.x, at(n).y - c.y);
                cross(e_in.0, e_in.1, d.0, d.1) > 0 && cross(e_out.0, e_out.1, d.0, d.1) > 0
            };
            if into(prev[w]) || into(next[w]) {
                return false;
            }
        } else if orient(pa, pi, q) >= 0 && orient(pi, pb, q) >= 0 && orient(pb, pa, q) >= 0 {
            return false;
        }
    }
    true
}

/// Whether the point `d` lies inside the circle through the counter-clockwise triangle `a`, `b`, `c`.
/// (Decided in floating point: it only chooses between two triangulations, both exact, and it is
/// the same on every machine.)
fn in_circle(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let rel = |p: Pt| ((p.x - d.x) as f64, (p.y - d.y) as f64);
    let ((ax, ay), (bx, by), (cx, cy)) = (rel(a), rel(b), rel(c));
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    let det = ax * (by * c2 - b2 * cy) - ay * (bx * c2 - b2 * cx) + a2 * (bx * cy - by * cx);
    det > 0.0
}

/// The most passes of edge flips (each pass flips every edge that is not Delaunay and whose
/// neighbours are not flipped in the pass).
const MOST_FLIP_PASSES: usize = 200;

/// Flips the diagonals of `triangles` (counter-clockwise, edges shared by two of them are diagonals,
/// the rest are the boundary) until each one's far corners lie outside the other triangle's
/// circle: the thin triangles that cutting off ears leaves become wide ones, and the boundary,
/// which never moves, is the same.
pub fn improve(vertices: &[Pt], triangles: &mut [[u32; 3]]) {
    let at = |v: u32| vertices[v as usize];
    for _ in 0..MOST_FLIP_PASSES {
        // Every directed edge with its triangle and the corner opposite.
        let mut edges: Vec<(u32, u32, usize, u32)> = Vec::with_capacity(triangles.len() * 3);
        for (t, tri) in triangles.iter().enumerate() {
            for k in 0..3 {
                edges.push((tri[k], tri[(k + 1) % 3], t, tri[(k + 2) % 3]));
            }
        }
        edges.sort_unstable();
        let mut touched = vec![false; triangles.len()];
        let mut flips: Vec<(usize, usize, [u32; 3], [u32; 3])> = Vec::new();
        for &(u, v, t, p) in &edges {
            if u > v {
                continue;
            }
            let Ok(found) = edges.binary_search_by(|e| (e.0, e.1).cmp(&(v, u))) else {
                continue;
            };
            let (_, _, t2, q) = edges[found];
            if t2 == t || touched[t] || touched[t2] || p == q {
                continue;
            }
            // The triangles are (u, v, p) and (v, u, q); the quad u, q, v, p.
            let quad = [u, q, v, p];
            let convex = (0..4)
                .all(|k| orient(at(quad[k]), at(quad[(k + 1) % 4]), at(quad[(k + 2) % 4])) > 0);
            if convex && in_circle(at(u), at(v), at(p), at(q)) {
                touched[t] = true;
                touched[t2] = true;
                flips.push((t, t2, [q, v, p], [p, u, q]));
            }
        }
        if flips.is_empty() {
            return;
        }
        for (t, t2, first, second) in flips {
            triangles[t] = first;
            triangles[t2] = second;
        }
    }
}

/// Pairs triangles that share an edge into convex four-cornered cells, longest shared edges first (ties
/// by triangle number); the rest stay triangles. Cells come in the order of their first triangle.
pub fn pair(vertices: &[Pt], triangles: &[[u32; 3]]) -> Vec<Cell> {
    let at = |v: u32| vertices[v as usize];
    // Every directed edge with its triangle and the corner opposite.
    let mut edges: Vec<(u32, u32, usize, u32)> = Vec::new();
    for (t, tri) in triangles.iter().enumerate() {
        for k in 0..3 {
            edges.push((tri[k], tri[(k + 1) % 3], t, tri[(k + 2) % 3]));
        }
    }
    edges.sort_unstable();
    let mut candidates: Vec<(i128, usize, usize, [u32; 4])> = Vec::new();
    for &(u, v, t, p) in &edges {
        let Ok(found) = edges.binary_search_by(|e| (e.0, e.1).cmp(&(v, u))) else {
            continue;
        };
        let (_, _, t2, q) = edges[found];
        if t2 <= t || p == q {
            continue;
        }
        let quad = [u, q, v, p];
        if (0..4).all(|k| orient(at(quad[k]), at(quad[(k + 1) % 4]), at(quad[(k + 2) % 4])) > 0) {
            let (a, b) = (at(u), at(v));
            candidates.push((dot(b.x - a.x, b.y - a.y, b.x - a.x, b.y - a.y), t, t2, quad));
        }
    }
    candidates.sort_by_key(|c| (std::cmp::Reverse(c.0), c.1, c.2));
    let mut partner: Vec<Option<(usize, [u32; 4])>> = vec![None; triangles.len()];
    for (_, t, t2, quad) in candidates {
        if partner[t].is_none() && partner[t2].is_none() {
            partner[t] = Some((t2, quad));
            partner[t2] = Some((t, quad));
        }
    }
    let mut out = Vec::with_capacity(triangles.len());
    for (t, tri) in triangles.iter().enumerate() {
        match partner[t] {
            None => out.push(Cell::Triangle(*tri)),
            Some((t2, quad)) if t < t2 => out.push(Cell::Quad(quad)),
            Some(_) => {}
        }
    }
    out
}
