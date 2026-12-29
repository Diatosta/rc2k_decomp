//! Cutting a face into triangles (ear cutting, holes joined to the outline by bridges) and pairing
//! triangles into four-cornered cells. Every test is exact.
//!
//! Every vertex of the face's boundary is a corner of some triangle (so no neighbouring face has a corner
//! lying on this face's edge without sharing it), no triangle is flat, and the triangles meet along whole
//! edges.

use super::Pt;
use super::exact::orient;

/// A cell of a cut face: three or four corners, counter-clockwise, vertex ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Triangle([u32; 3]),
    /// Convex, no flat corner.
    Quad([u32; 4]),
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
