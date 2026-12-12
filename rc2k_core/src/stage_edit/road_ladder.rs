//! Rungs for a set of road triangles a junction cut: the set laid again as a ladder, the way the
//! road's own faces are (a quadrilateral between two rungs, each rung across the road).
//!
//! A face of the game carries its picture whole (the picture's four corners go to the face's
//! corners), so two faces that meet look right only where both lay the picture the same way along
//! the edge between them. Triangles of any shape laid at random angles do not (the chevrons and
//! stars on a junction's throat); quadrilaterals between two rungs do, as the road's own faces
//! do, whatever the length of the rungs. The ladder uses the points of the set's outline only, so
//! its outline (and the faces beside it) stay as they are.

use super::road_retri::{Frame, Vert};
use std::collections::HashMap;

/// How far apart, in rows (the frame's units along the road), the next points of the two sides may
/// be for a quadrilateral to join them (else a triangle takes the nearer one first).
const PAIR: f64 = 0.35;
/// How far back a side of the ladder may step, in rows.
const BACK: f64 = 0.05;
/// The area, in square metres, below which a face is no face.
const LEAST_AREA: f64 = 1.0e-7;
/// How near, in metres, a point may lie to an edge it is not a corner of before it counts as on it.
const ON_EDGE: f64 = 0.01;
/// The share of the set's area the new faces may differ from it by.
const AREA_SLACK: f64 = 1.0e-6;

/// The outline of the set as one loop of point numbers, in the order the triangles walk it, or
/// none when the set has several loops, a pinch, or triangles that do not agree on their turn.
fn outline(tris: &[[usize; 3]]) -> Option<Vec<usize>> {
    let mut directed: HashMap<(usize, usize), u32> = HashMap::new();
    for t in tris {
        for k in 0..3 {
            *directed.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
        }
    }
    if directed.values().any(|&n| n > 1) {
        return None;
    }
    let mut next: HashMap<usize, usize> = HashMap::new();
    for &(a, b) in directed.keys() {
        if !directed.contains_key(&(b, a)) && next.insert(a, b).is_some() {
            return None;
        }
    }
    let start = *next.keys().min()?;
    let mut ring = vec![start];
    let mut at = next[&start];
    while at != start {
        ring.push(at);
        at = *next.get(&at)?;
        if ring.len() > next.len() {
            return None;
        }
    }
    (ring.len() == next.len()).then_some(ring)
}

fn area(points: &[Vert], ring: &[usize]) -> f64 {
    let mut sum = 0.0;
    for k in 0..ring.len() {
        let (a, b) = (points[ring[k]], points[ring[(k + 1) % ring.len()]]);
        sum += a[0] * b[2] - b[0] * a[2];
    }
    sum / 2.0
}

/// The set laid as a ladder along the road with this frame: faces of three or four points (in the
/// order round them, turned the way the triangles are), or none when the set is not a strip with
/// a side to each of two rungs (a pinch, a hole, a side that doubles back) or no ladder covers it.
pub(super) fn ladder(
    points: &[Vert],
    tris: &[[usize; 3]],
    frame: Frame,
) -> Option<Vec<Vec<usize>>> {
    let ring = outline(tris)?;
    let n = ring.len();
    if n < 3 {
        return None;
    }
    let along: Vec<f64> = ring.iter().map(|&p| frame.warp(points[p])[2]).collect();
    let low = (0..n).min_by(|&a, &b| along[a].total_cmp(&along[b]))?;
    let high = (0..n).max_by(|&a, &b| along[a].total_cmp(&along[b]))?;
    if low == high {
        return None;
    }
    // The two sides from the lowest point to the highest, each going up (a little back is a
    // tilted rung at an end, which the walk below allows once at each end).
    let side = |step: usize| -> Vec<usize> {
        let mut v = vec![ring[low]];
        let mut k = low;
        while k != high {
            k = (k + step) % n;
            v.push(ring[k]);
        }
        v
    };
    let (a, b) = (side(1), side(n - 1));
    let v_of = |p: usize| frame.warp(points[p])[2];
    // Both sides run up the road (a little back is only a wobble of a bending road's rungs).
    if [&a, &b]
        .iter()
        .any(|s| s.windows(2).any(|w| v_of(w[1]) - v_of(w[0]) < -BACK))
    {
        return None;
    }
    let turn = area(points, &ring).signum();
    let mut cells: Vec<Vec<usize>> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i + 1 < a.len() || j + 1 < b.len() {
        let next_a = (i + 1 < a.len()).then(|| v_of(a[i + 1]));
        let next_b = (j + 1 < b.len()).then(|| v_of(b[j + 1]));
        let (step_a, step_b) = match (next_a, next_b) {
            (Some(_), None) => (true, false),
            (None, _) => (false, true),
            (Some(x), Some(y)) if (x - y).abs() <= PAIR => (true, true),
            (Some(x), Some(y)) => (x <= y, x > y),
        };
        let mut face = vec![a[i]];
        if step_a {
            i += 1;
            face.push(a[i]);
        }
        if step_b {
            j += 1;
            face.push(b[j]);
        }
        // The rung the face stands on is (a before, b before); a quadrilateral goes round as
        // a before, a after, b after, b before.
        face.push(b[j - usize::from(step_b)]);
        face.dedup();
        if face.first() == face.last() {
            face.pop();
        }
        if face.len() >= 3 {
            cells.push(face);
        }
    }
    let mut out: Vec<Vec<usize>> = Vec::new();
    for mut f in cells {
        // Turned as the set is.
        if area(points, &f).signum() * turn < 0.0 {
            f.reverse();
        }
        if f.len() == 4 && !convex(points, &f, turn) {
            // Cut along the shorter diagonal.
            let d = |p: usize, q: usize| {
                let (u, w) = (points[p], points[q]);
                (u[0] - w[0]).powi(2) + (u[2] - w[2]).powi(2)
            };
            if d(f[0], f[2]) <= d(f[1], f[3]) {
                out.push(vec![f[0], f[1], f[2]]);
                out.push(vec![f[0], f[2], f[3]]);
            } else {
                out.push(vec![f[1], f[2], f[3]]);
                out.push(vec![f[1], f[3], f[0]]);
            }
        } else {
            out.push(f);
        }
    }
    let total: f64 = out.iter().map(|f| area(points, f)).sum();
    let whole = area(points, &ring);
    let sound = out.iter().all(|f| area(points, f) * turn >= LEAST_AREA)
        && (total - whole).abs() <= AREA_SLACK * whole.abs() + 1.0e-9;
    // No point of the outline lies along a rung or an edge of a face it is not a corner of (a
    // crack where the faces beside it have the point).
    let clear = out.iter().all(|f| {
        (0..f.len()).all(|k| {
            let (p, q) = (points[f[k]], points[f[(k + 1) % f.len()]]);
            let d = [q[0] - p[0], q[2] - p[2]];
            let len2 = d[0] * d[0] + d[1] * d[1];
            ring.iter().all(|&r| {
                if r == f[k] || r == f[(k + 1) % f.len()] || len2 == 0.0 {
                    return true;
                }
                let o = points[r];
                let t = (((o[0] - p[0]) * d[0] + (o[2] - p[2]) * d[1]) / len2).clamp(0.0, 1.0);
                let near = [p[0] + d[0] * t - o[0], p[2] + d[1] * t - o[2]];
                (near[0] * near[0] + near[1] * near[1]).sqrt() >= ON_EDGE
            })
        })
    });
    (sound && clear).then_some(out)
}

/// Whether the quadrilateral turns the same way at all four corners.
fn convex(points: &[Vert], ring: &[usize], turn: f64) -> bool {
    (0..4).all(|k| {
        let (a, b, c) = (
            points[ring[k]],
            points[ring[(k + 1) % 4]],
            points[ring[(k + 2) % 4]],
        );
        ((b[0] - a[0]) * (c[2] - b[2]) - (b[2] - a[2]) * (c[0] - b[0])) * turn > 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame {
            origin: [0.0, 0.0],
            along: [1.0, 0.0],
            size: [8.0, 1.0],
        }
    }

    fn v(x: f64, z: f64) -> Vert {
        [x, 0.0, z]
    }

    fn total(points: &[Vert], cells: &[Vec<usize>]) -> f64 {
        cells.iter().map(|c| area(points, c)).sum()
    }

    #[test]
    fn a_strip_cut_in_two_ways_is_laid_as_quadrilaterals_between_rungs() {
        // Three rungs a metre apart, 8 m wide, cut as triangles in both directions.
        let points = vec![
            v(0.0, 0.0),
            v(8.0, 0.0),
            v(8.0, 1.0),
            v(0.0, 1.0),
            v(8.0, 2.0),
            v(0.0, 2.0),
        ];
        let tris = vec![[0, 1, 3], [1, 2, 3], [3, 2, 5], [2, 4, 5]];
        let cells = ladder(&points, &tris, frame()).expect("a strip");
        assert_eq!(cells.len(), 2, "{cells:?}");
        assert!(cells.iter().all(|c| c.len() == 4), "{cells:?}");
        assert!((total(&points, &cells).abs() - 16.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_wedge_from_a_point_has_a_triangle_at_the_point_and_quadrilaterals_after() {
        // The apex at (0, 0); the rungs at z 1 and 2 are 1 and 2 metres wide.
        let points = vec![
            v(0.0, 0.0),
            v(1.0, 1.0),
            v(-1.0, 1.0),
            v(2.0, 2.0),
            v(-2.0, 2.0),
        ];
        let tris = vec![[0, 1, 2], [2, 1, 3], [2, 3, 4]];
        let cells = ladder(&points, &tris, frame()).expect("a wedge");
        assert_eq!(
            cells.iter().filter(|c| c.len() == 3).count(),
            1,
            "{cells:?}"
        );
        assert_eq!(
            cells.iter().filter(|c| c.len() == 4).count(),
            1,
            "{cells:?}"
        );
        let whole = area(&points, &[0, 1, 3, 4]);
        assert!((total(&points, &cells) - whole).abs() < 1.0e-9);
        // Every face turns as the triangles did.
        let turn = area(&points, &[0, 1, 2]).signum();
        assert!(cells.iter().all(|c| area(&points, c) * turn > 0.0));
    }

    #[test]
    fn a_set_with_a_hole_or_two_loops_is_not_a_ladder() {
        // Two triangles that touch at a point only.
        let points = vec![
            v(0.0, 0.0),
            v(1.0, 0.0),
            v(0.0, 1.0),
            v(1.0, 1.0),
            v(0.0, 2.0),
        ];
        let tris = vec![[0, 1, 2], [2, 3, 4]];
        assert!(outline(&tris).is_none() || ladder(&points, &tris, frame()).is_none());
        // Triangles that turn opposite ways.
        let tris = vec![[0, 1, 2], [0, 1, 3]];
        assert!(ladder(&points, &tris, frame()).is_none());
    }

    #[test]
    fn a_point_that_lies_along_a_rung_it_is_not_a_corner_of_refuses_the_ladder() {
        // A middle point on one side, with the other side's rungs running past it.
        let points = vec![
            v(0.0, 0.0),
            v(8.0, 0.0),
            v(8.0, 1.0),
            v(4.0, 0.5),
            v(0.0, 1.0),
        ];
        let tris = vec![[0, 1, 3], [1, 2, 3], [0, 3, 4]];
        if let Some(cells) = ladder(&points, &tris, frame()) {
            for c in &cells {
                for k in 0..c.len() {
                    let (p, q) = (points[c[k]], points[c[(k + 1) % c.len()]]);
                    for (r, o) in points.iter().enumerate() {
                        if c.contains(&r) {
                            continue;
                        }
                        let d = [q[0] - p[0], q[2] - p[2]];
                        let t = (((o[0] - p[0]) * d[0] + (o[2] - p[2]) * d[1])
                            / (d[0] * d[0] + d[1] * d[1]))
                            .clamp(0.0, 1.0);
                        let near = ((p[0] + d[0] * t - o[0]).powi(2)
                            + (p[2] + d[1] * t - o[2]).powi(2))
                        .sqrt();
                        assert!(near >= ON_EDGE, "point {r} on an edge of {c:?}");
                    }
                }
            }
        }
    }
}
