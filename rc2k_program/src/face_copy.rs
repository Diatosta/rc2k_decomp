//! The geometry of the stage editor's face copies, for a mode that takes the faces the editor lays
//! ([`HostEdits::ADD_FACES`](crate::editor::mode::HostEdits::ADD_FACES)) or splits faces off
//! ([`HostEdits::SPLIT`](crate::editor::mode::HostEdits::SPLIT)), so that the mode's entries make
//! what the editor shows:
//!
//! - [`extruded`]: a face carried on across one of its edges (Extrude, Ctrl+E): the next fence
//!   panel, the next strip of ground. The new face shares the edge and is the face moved across it,
//!   every corner in the place of the face's own that it continues, so its picture, light and
//!   switches carry on as the face's do.
//! - [`split_points`]: which corners of a set of faces they share with faces outside it (Split, Y):
//!   the faces get copies of those, so that moving them leaves the others where they are.
//!
//! Places are in course units (x, y up, z; 65 536 to a metre).
//!
//! ```
//! use rc2k_program::face_copy::extruded;
//!
//! let m = 65_536;
//! // A fence panel 2 m long and 1 m high (corners 0 and 1 along the bottom, 2 and 3 along the top),
//! // carried on across its edge from corner 1 to corner 3.
//! let panel = [[0, 0, 0], [2 * m, 0, 0], [0, m, 0], [2 * m, m, 0]];
//! let next = extruded(&panel, [1, 3]).expect("an edge of the panel");
//! assert_eq!(next, vec![[2 * m, 0, 0], [4 * m, 0, 0], [2 * m, m, 0], [4 * m, m, 0]]);
//! ```

use alloc::vec::Vec;

/// A place on the course: x, y (up) and z in course units.
pub type Point = [i32; 3];

/// The corners of a face in the order round its outline (corners 0, 1, 3, 2 of a four-cornered
/// face).
fn outline(count: usize) -> &'static [usize] {
    if count == 4 {
        &[0, 1, 3, 2]
    } else {
        &[0, 1, 2]
    }
}

/// The places of a new face that carries the face `corners` (its corners in its own order, three or
/// four) on across its edge from corner `edge[0]` to corner `edge[1]` (two corners next to each
/// other round its outline), in the new face's corner order. The new face shares the edge: a
/// four-cornered face is moved across it by the length of its sides that meet it (corner `k` of
/// the new face is where the face's corner `k` would be after the move, so the edge's two corners
/// are the new face's corners opposite them); a triangle is turned half round the edge's middle.
/// `None`: not three or four corners, or not an edge of the face.
pub fn extruded(corners: &[Point], edge: [usize; 2]) -> Option<Vec<Point>> {
    let n = corners.len();
    if !(3..=4).contains(&n) || edge[0] == edge[1] || edge.iter().any(|&k| k >= n) {
        return None;
    }
    let around = outline(n);
    let at = |k: usize| around.iter().position(|&c| c == k);
    let (i, j) = (at(edge[0])?, at(edge[1])?);
    let next = |i: usize| (i + 1) % n;
    if next(i) != j && next(j) != i {
        return None;
    }
    let add = |a: Point, b: Point, c: Point| -> Point {
        // The sum of two places may be past an `i32` where the corner it leads to is not.
        core::array::from_fn(|k| {
            let to = i64::from(a[k]) + i64::from(b[k]) - i64::from(c[k]);
            to.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
        })
    };
    let mut out = corners.to_vec();
    if n == 3 {
        // Turned half round the edge's middle: the edge's ends swap and the third corner goes
        // across.
        let (a, b) = (edge[0], edge[1]);
        let t = 3 - a - b;
        out[a] = corners[b];
        out[b] = corners[a];
        out[t] = add(corners[a], corners[b], corners[t]);
        return Some(out);
    }
    // The edge as (a, b) round the outline, then the corners beyond each: d next to a, c next to b.
    let (a, b) = if next(i) == j {
        (around[i], around[j])
    } else {
        (around[j], around[i])
    };
    let ia = around.iter().position(|&c| c == a)?;
    let d = around[(ia + n - 1) % n];
    let c = around[(ia + 2) % n];
    // The new face is the face moved by (a - d) on a's side and (b - c) on b's: d's corner comes to
    // a, c's to b.
    out[d] = corners[a];
    out[c] = corners[b];
    out[a] = add(corners[a], corners[a], corners[d]);
    out[b] = add(corners[b], corners[b], corners[c]);
    Some(out)
}

/// The points (by number) of the faces `faces` (each its corner points) that a face outside them
/// also uses (`used_outside`): what the faces get copies of to be split off, each once, in the order
/// the faces name them.
pub fn split_points(faces: &[Vec<u32>], used_outside: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for &p in faces.iter().flatten() {
        if !out.contains(&p) && used_outside(p) {
            out.push(p);
        }
    }
    out
}

/// The faces' corner points after the split: each point of `split` replaced by its copy, numbered
/// from `first` on in the order of `split`.
pub fn split_corners(faces: &[Vec<u32>], split: &[u32], first: u32) -> Vec<Vec<u32>> {
    faces
        .iter()
        .map(|corners| {
            corners
                .iter()
                .map(|p| {
                    split
                        .iter()
                        .position(|s| s == p)
                        .map_or(*p, |at| first + at as u32)
                })
                .collect()
        })
        .collect()
}

/// The edge of a face (its two corners, next to each other round its outline) whose middle is
/// nearest `to`, of the face whose corners are `corners` (any two-dimensional places: the screen's).
pub fn nearest_edge(corners: &[[f64; 2]], to: [f64; 2]) -> Option<[usize; 2]> {
    let n = corners.len();
    if !(3..=4).contains(&n) {
        return None;
    }
    let around = outline(n);
    (0..n)
        .map(|i| [around[i], around[(i + 1) % n]])
        .map(|[a, b]| {
            let m = [
                (corners[a][0] + corners[b][0]) / 2.0,
                (corners[a][1] + corners[b][1]) / 2.0,
            ];
            let d = (m[0] - to[0]) * (m[0] - to[0]) + (m[1] - to[1]) * (m[1] - to[1]);
            ([a, b], d)
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(edge, _)| edge)
}

/// The corners `a` and `b` of a face of `count` corners, if they are next to each other round its
/// outline.
pub fn is_edge(count: usize, a: usize, b: usize) -> bool {
    if !(3..=4).contains(&count) || a >= count || b >= count || a == b {
        return false;
    }
    let around = outline(count);
    let at = |k: usize| around.iter().position(|&c| c == k).unwrap_or(0);
    let (i, j) = (at(a), at(b));
    (i + 1) % count == j || (j + 1) % count == i
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    const M: i32 = 65536;

    fn panel() -> [Point; 4] {
        [[0, 0, 0], [2 * M, 0, 0], [0, M, 0], [2 * M, M, 0]]
    }

    #[test]
    fn a_panel_is_carried_on_across_each_of_its_edges() {
        let p = panel();
        // Across the edge 1-3 (x = 2): the next panel along x, corner 0 at the old corner 1.
        assert_eq!(
            extruded(&p, [3, 1]).unwrap(),
            vec![[2 * M, 0, 0], [4 * M, 0, 0], [2 * M, M, 0], [4 * M, M, 0]]
        );
        // Across the edge 0-2 (x = 0): the panel before it.
        assert_eq!(
            extruded(&p, [0, 2]).unwrap(),
            vec![[-2 * M, 0, 0], [0, 0, 0], [-2 * M, M, 0], [0, M, 0]]
        );
        // Across the top (2-3): a panel above it.
        assert_eq!(
            extruded(&p, [2, 3]).unwrap(),
            vec![[0, M, 0], [2 * M, M, 0], [0, 2 * M, 0], [2 * M, 2 * M, 0]]
        );
        // Not an edge (a diagonal), a corner twice or past the face: none.
        assert_eq!(extruded(&p, [0, 3]), None);
        assert_eq!(extruded(&p, [1, 1]), None);
        assert_eq!(extruded(&p, [1, 4]), None);
    }

    #[test]
    fn a_panel_near_the_end_of_the_course_numbers_is_carried_on_whole() {
        let far = panel().map(|[x, y, z]| [i32::MAX - 4 * M + x, y, z]);
        let next = extruded(&far, [3, 1]).unwrap();
        assert_eq!(next[1], [i32::MAX, 0, 0]);
    }

    #[test]
    fn a_triangle_is_turned_half_round_its_edge() {
        let t = [[0, 0, 0], [2 * M, 0, 0], [0, 0, 2 * M]];
        let next = extruded(&t, [1, 2]).unwrap();
        assert_eq!(next, vec![[2 * M, 0, 2 * M], [0, 0, 2 * M], [2 * M, 0, 0]]);
    }

    #[test]
    fn the_points_shared_with_faces_outside_are_split_off() {
        // Two faces of a tree wall over a fence: points 2 and 3 are shared with the fence below.
        let wall = vec![vec![2, 3, 4, 5], vec![3, 6, 5, 7]];
        let fence = [0u32, 1, 2, 3];
        let split = split_points(&wall, |p| fence.contains(&p));
        assert_eq!(split, vec![2, 3]);
        assert_eq!(
            split_corners(&wall, &split, 100),
            vec![vec![100, 101, 4, 5], vec![101, 6, 5, 7]]
        );
    }

    #[test]
    fn the_edge_nearest_a_place_and_whether_two_corners_make_an_edge() {
        let screen = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [10.0, 10.0]];
        assert_eq!(nearest_edge(&screen, [9.0, 5.0]), Some([1, 3]));
        assert_eq!(nearest_edge(&screen, [5.0, 0.5]), Some([0, 1]));
        assert!(is_edge(4, 0, 1) && is_edge(4, 3, 1) && is_edge(4, 2, 0));
        assert!(!is_edge(4, 0, 3) && !is_edge(4, 1, 2) && is_edge(3, 1, 2));
    }
}
