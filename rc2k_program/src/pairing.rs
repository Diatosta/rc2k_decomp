//! The geometry of the stage editor's merges, for a mode that takes them over
//! ([`HostEdits::MOVE_CORNERS`](crate::editor::mode::HostEdits::MOVE_CORNERS)): so that the
//! mode's entries merge the same corners the editor would.
//!
//! - [`pair_rows`]: corner places picked in two rows, paired along the rows
//!   ([`HostEditIn::MergePairs`](crate::editor::calls::HostEditIn::MergePairs)).
//! - [`strip_rungs`]: the shorter edges of a strip of faces, which collapsing the strip merges
//!   ([`HostEditIn::Collapse`](crate::editor::calls::HostEditIn::Collapse)).
//! - [`moved`] and [`flat`]: a face's corners after a merge, and whether the face is left with no
//!   area (the editor takes such faces away).
//!
//! Places are in course units (x, y up, z; 65 536 to a metre). Nothing here reads the course: a
//! mode asks for the places it needs ([`EditorQuery`](crate::editor::query::EditorQuery)).
//!
//! ```
//! use rc2k_program::pairing::pair_rows;
//!
//! // Two rows of two corners, 4 m apart; picked as one row, then the other.
//! let metre = 65_536;
//! let places = [[0, 0, 0], [0, 0, 10 * metre], [4 * metre, 0, 0], [4 * metre, 0, 10 * metre]];
//! let pairs = pair_rows(&places).expect("two rows of two");
//! // Each corner of the row picked first, with its partner across.
//! assert_eq!(pairs, vec![(0, 2), (1, 3)]);
//! ```

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// A place on the course: x, y (up) and z in course units.
pub type Point = [i32; 3];

/// The fewest places that make two rows (two places are merged with the plain merge).
pub const LEAST_ROWS: usize = 4;

/// Course units in a metre (the scale the geometry is worked at, so its numbers stay small).
const UNITS: f64 = 65536.0;

/// How near, relative to the sum, the two pairs of opposite sides of a face may be in length for
/// the face to count as having equally long sides.
const EQUAL_SIDES: f64 = 1e-6;

/// How many turns the power iteration takes to find a row's direction.
const TURNS: usize = 64;

fn metres(p: Point) -> [f64; 3] {
    p.map(|v| f64::from(v) / UNITS)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn near(a: Point, b: Point) -> f64 {
    let d = sub(metres(a), metres(b));
    dot(d, d)
}

fn magnitude(v: [f64; 3]) -> f64 {
    v.iter().fold(0.0, |m, &c| {
        let c = if c < 0.0 { -c } else { c };
        if c > m { c } else { m }
    })
}

/// The direction of most spread of `places` (their covariance's main axis), with the
/// component along `skip` taken out each turn when it is given. A vector, not unit length.
fn spread_axis(places: &[[f64; 3]], skip: Option<[f64; 3]>) -> [f64; 3] {
    let n = places.len() as f64;
    let mean = places.iter().fold([0.0; 3], |s, p| {
        [s[0] + p[0] / n, s[1] + p[1] / n, s[2] + p[2] / n]
    });
    let mut cov = [[0.0f64; 3]; 3];
    for p in places {
        let d = sub(*p, mean);
        for (i, row) in cov.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell += d[i] * d[j];
            }
        }
    }
    let mut axis = [1.0, 0.7, 0.3];
    for _ in 0..TURNS {
        if let Some(s) = skip {
            let k = dot(axis, s) / dot(s, s);
            axis = sub(axis, s.map(|c| c * k));
        }
        let next = [dot(cov[0], axis), dot(cov[1], axis), dot(cov[2], axis)];
        let m = magnitude(next);
        if m == 0.0 {
            break;
        }
        axis = next.map(|c| c / m);
    }
    axis
}

/// The pairs along two rows once the places are split into `first` (indices of one row) and
/// `second`: both rows sorted along `along`, the i-th with the i-th; `None` where a place's partner
/// is not its nearest one of the other row (and the other way round).
fn pair_split(
    places: &[Point],
    first: &[usize],
    second: &[usize],
    along: [f64; 3],
) -> Option<Vec<(usize, usize)>> {
    let key = |i: usize| dot(metres(places[i]), along);
    let sorted = |row: &[usize]| {
        let mut row = row.to_vec();
        row.sort_by(|&a, &b| key(a).total_cmp(&key(b)));
        row
    };
    let (a, b) = (sorted(first), sorted(second));
    if a.len() != b.len() {
        return None;
    }
    for (k, (&x, &y)) in a.iter().zip(&b).enumerate() {
        let d = near(places[x], places[y]);
        let nearer_b = b
            .iter()
            .enumerate()
            .any(|(j, &o)| j != k && near(places[x], places[o]) < d);
        let nearer_a = a
            .iter()
            .enumerate()
            .any(|(j, &o)| j != k && near(places[o], places[y]) < d);
        if nearer_b || nearer_a {
            return None;
        }
    }
    Some(a.into_iter().zip(b).collect())
}

/// The places (in the order picked) paired along two rows: each pair is the index of a place of the
/// row that holds the first one picked and the index of its partner in the other row, listed
/// along the rows. The rows are found from where the places lie (the row's direction is where
/// they spread most, the rows lie apart across it), or, when that does not pair cleanly, as the
/// first half and the second half of the picks. Refused, with the reason: an odd number or fewer
/// than four places, rows that do not pair one to one with each partner the nearest.
pub fn pair_rows(places: &[Point]) -> Result<Vec<(usize, usize)>, String> {
    let n = places.len();
    if n < LEAST_ROWS || !n.is_multiple_of(2) {
        return Err(format!(
            "{n} places do not make two rows: pick an even number, four or more (Ctrl+J merges two)"
        ));
    }
    let half = n / 2;
    let in_metres: Vec<[f64; 3]> = places.iter().copied().map(metres).collect();
    let along = spread_axis(&in_metres, None);
    let across = spread_axis(&in_metres, Some(along));
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| dot(in_metres[a], across).total_cmp(&dot(in_metres[b], across)));
    let (low, high) = order.split_at(half);
    let by_spread = pair_split(places, low, high, along).map(|pairs| {
        // The row holding the first pick is the first row.
        if low.contains(&0) {
            pairs
        } else {
            pairs.into_iter().map(|(a, b)| (b, a)).collect()
        }
    });
    if let Some(pairs) = by_spread {
        return Ok(pairs);
    }
    let first: Vec<usize> = (0..half).collect();
    let second: Vec<usize> = (half..n).collect();
    // Along the row from the first pick to the one nearest it in the other half.
    let start = places[0];
    let nearest = second
        .iter()
        .copied()
        .min_by(|&a, &b| near(start, places[a]).total_cmp(&near(start, places[b])))
        .unwrap_or(half);
    let rung = sub(metres(places[nearest]), metres(start));
    let mut along_picks = spread_axis(
        &first.iter().map(|&i| in_metres[i]).collect::<Vec<_>>(),
        Some(rung),
    );
    if magnitude(along_picks) == 0.0 {
        along_picks = along;
    }
    pair_split(places, &first, &second, along_picks).ok_or_else(|| {
        String::from(
            "the corners do not pair cleanly in two rows: each corner of a row must have the other row's corner across from it as its nearest (pick the rows' corners again)",
        )
    })
}

/// Whether corners (a face's, as places) have no area: fewer than three different places, or all
/// on one line.
pub fn flat(corners: &[Point]) -> bool {
    let mut distinct: Vec<Point> = Vec::with_capacity(corners.len());
    for &c in corners {
        if !distinct.contains(&c) {
            distinct.push(c);
        }
    }
    if distinct.len() < 3 {
        return true;
    }
    let d = |p: Point, q: Point| -> [i128; 3] {
        [0, 1, 2].map(|k| i128::from(p[k]) - i128::from(q[k]))
    };
    let (u, v) = (d(distinct[1], distinct[0]), d(distinct[2], distinct[0]));
    let c = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    if c != [0; 3] {
        return false;
    }
    // The first three on one line: the others must be on it too.
    distinct[3..].iter().all(|&w| {
        let e = d(w, distinct[0]);
        let c = [
            u[1] * e[2] - u[2] * e[1],
            u[2] * e[0] - u[0] * e[2],
            u[0] * e[1] - u[1] * e[0],
        ];
        c == [0; 3]
    })
}

/// A face's corners as they are once each place in `moves` (`(from, to)`) has gone to where it goes.
pub fn moved(corners: &[Point], moves: &[(Point, Point)]) -> Vec<Point> {
    corners
        .iter()
        .map(|c| moves.iter().find(|m| m.0 == *c).map_or(*c, |m| m.1))
        .collect()
}

/// The end of a rung that counts as its top: the higher one (more y), then by x and z so that
/// the choice does not depend on the order the corners came in.
fn higher(a: Point, b: Point) -> bool {
    (a[1], a[0], a[2]) >= (b[1], b[0], b[2])
}

/// The rungs of a strip: for each face (its corners as places, three or four, in the engine's order:
/// the corners 0 and 1, then 2 and 3, so that the ring round a quad is 0, 1, 3, 2) the
/// shorter pair of opposite sides (a triangle's shortest side), each as `[top, bottom]`, the higher
/// end first, listed once. Refused, with the reason, where a face's sides do not tell the shorter
/// ones, a place is an end of two rungs, or a face does not close once the rungs are collapsed (the
/// faces are not one strip).
pub fn strip_rungs(faces: &[Vec<Point>]) -> Result<Vec<[Point; 2]>, String> {
    let mut rungs: Vec<[Point; 2]> = Vec::new();
    for (n, face) in faces.iter().enumerate() {
        let ring: Vec<Point> = match face.as_slice() {
            [a, b, c, d] => vec![*a, *b, *d, *c],
            other => other.to_vec(),
        };
        let sides: Vec<[Point; 2]> = (0..ring.len())
            .map(|k| [ring[k], ring[(k + 1) % ring.len()]])
            .collect();
        let long = |side: &[Point; 2]| near(side[0], side[1]);
        let chosen: Vec<[Point; 2]> = match face.len() {
            4 => {
                let (a, b) = (
                    long(&sides[0]) + long(&sides[2]),
                    long(&sides[1]) + long(&sides[3]),
                );
                let gap = if a < b { b - a } else { a - b };
                if gap <= EQUAL_SIDES * (a + b) {
                    return Err(format!(
                        "face {} has sides as long as each other: its shorter edges cannot be told",
                        n + 1
                    ));
                }
                if a < b {
                    vec![sides[0], sides[2]]
                } else {
                    vec![sides[1], sides[3]]
                }
            }
            3 => {
                let mut by_length = sides.clone();
                by_length.sort_by(|x, y| long(x).total_cmp(&long(y)));
                if long(&by_length[0]) == long(&by_length[1]) {
                    return Err(format!(
                        "triangle {} has two shortest sides as long: its shorter edge cannot be told",
                        n + 1
                    ));
                }
                vec![by_length[0]]
            }
            other => {
                return Err(format!(
                    "face {} has {other} corners: only quads and triangles collapse",
                    n + 1
                ));
            }
        };
        for [a, b] in chosen {
            if a == b {
                continue;
            }
            let rung = if higher(a, b) { [a, b] } else { [b, a] };
            if !rungs.iter().any(|r| r[0] == rung[0] && r[1] == rung[1]) {
                rungs.push(rung);
            }
        }
    }
    if rungs.is_empty() {
        return Err(String::from("the faces have no edge to collapse"));
    }
    for (i, r) in rungs.iter().enumerate() {
        let clash = rungs
            .iter()
            .enumerate()
            .any(|(j, s)| j != i && (s[0] == r[0] || s[0] == r[1] || s[1] == r[0] || s[1] == r[1]));
        if clash {
            return Err(String::from(
                "the picked faces are not one strip: a corner is an end of two shorter edges",
            ));
        }
    }
    let moves: Vec<(Point, Point)> = rungs
        .iter()
        .flat_map(|r| [(r[0], r[0]), (r[1], r[0])])
        .collect();
    if let Some(n) = faces.iter().position(|f| !flat(&moved(f, &moves))) {
        return Err(format!(
            "face {} keeps an area when the shorter edges collapse: the picked faces are not one strip",
            n + 1
        ));
    }
    Ok(rungs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: i32 = 65536;

    fn at(x: i32, y: i32, z: i32) -> Point {
        [x * U, y * U, z * U]
    }

    /// Two rows of four places 3 m apart across (z), 10 m apart along (x), on a slope.
    fn rows() -> (Vec<Point>, Vec<Point>) {
        let top = (0..4).map(|k| at(10 * k, 2 + k, 0)).collect();
        let bottom = (0..4).map(|k| at(10 * k + 1, k, 3)).collect();
        (top, bottom)
    }

    #[test]
    fn rows_pair_whatever_the_order_picked() {
        let (top, bottom) = rows();
        // The order the owner's box gave: the rows' corners interleaved, right to left.
        let order = [
            (top[3], 0),
            (bottom[3], 1),
            (top[2], 0),
            (top[1], 0),
            (bottom[2], 1),
            (top[0], 0),
            (bottom[1], 1),
            (bottom[0], 1),
        ];
        let places: Vec<Point> = order.iter().map(|o| o.0).collect();
        let pairs = pair_rows(&places).unwrap();
        assert_eq!(pairs.len(), 4);
        for (a, b) in pairs {
            // The first picked is a top corner: the first row is the top.
            assert_eq!(order[a].1, 0);
            assert_eq!(order[b].1, 1);
            let k = places[a][0] / (10 * U);
            assert_eq!(places[b][0] / (10 * U), k);
        }
    }

    #[test]
    fn the_row_picked_first_is_the_first_row() {
        let (top, bottom) = rows();
        let mut places = bottom.clone();
        places.extend(top);
        let pairs = pair_rows(&places).unwrap();
        assert!(pairs.iter().all(|&(a, b)| a < 4 && b >= 4));
        assert!(pairs.iter().all(|&(a, b)| a + 4 == b));
    }

    #[test]
    fn the_rows_are_listed_along_the_rows() {
        let (top, bottom) = rows();
        let mut places = top.clone();
        places.extend(bottom);
        let pairs = pair_rows(&places).unwrap();
        assert!(
            pairs
                .windows(2)
                .all(|w| places[w[0].0][0] < places[w[1].0][0])
        );
    }

    #[test]
    fn a_pair_of_columns_pairs_by_the_picking_order() {
        // Two columns of two (a square of corners): the picks' halves are the rows.
        let places = vec![at(0, 0, 0), at(4, 0, 0), at(0, 0, 4), at(4, 0, 4)];
        let pairs = pair_rows(&places).unwrap();
        assert_eq!(pairs.len(), 2);
        for (a, b) in pairs {
            assert!(a < 2 && b >= 2);
            assert_eq!(places[a][0], places[b][0]);
        }
    }

    #[test]
    fn odd_or_few_places_are_refused() {
        let (top, _) = rows();
        assert!(pair_rows(&top[..3]).unwrap_err().contains("even number"));
        assert!(pair_rows(&top[..2]).is_err());
        assert!(pair_rows(&[]).is_err());
    }

    #[test]
    fn rows_that_do_not_pair_cleanly_are_refused() {
        let (top, mut bottom) = rows();
        // One bottom corner moved along so that it is nearer another top corner's partner.
        bottom[1] = at(24, 1, 3);
        let mut places = top;
        places.extend(bottom);
        assert!(pair_rows(&places).unwrap_err().contains("pair cleanly"));
    }

    #[test]
    fn flat_corners_have_no_area() {
        assert!(flat(&[at(0, 0, 0), at(0, 0, 0), at(1, 0, 0), at(1, 0, 0)]));
        assert!(flat(&[at(0, 0, 0), at(1, 1, 1), at(2, 2, 2)]));
        assert!(flat(&[at(0, 0, 0), at(1, 1, 1), at(2, 2, 2), at(5, 5, 5)]));
        assert!(!flat(&[at(0, 0, 0), at(1, 0, 0), at(1, 0, 1)]));
        assert!(!flat(&[at(0, 0, 0), at(1, 1, 1), at(2, 2, 2), at(5, 5, 6)]));
    }

    /// The quads of a strip of `n` faces across (x) 10 m each, 3 m high (z).
    fn strip(n: i32) -> Vec<Vec<Point>> {
        (0..n)
            .map(|k| {
                vec![
                    at(10 * k, 2, 0),
                    at(10 * k + 10, 2, 0),
                    at(10 * k, 0, 3),
                    at(10 * k + 10, 0, 3),
                ]
            })
            .collect()
    }

    #[test]
    fn a_strips_rungs_are_its_shorter_edges_the_higher_end_first() {
        let rungs = strip(3).pipe_rungs();
        assert_eq!(rungs.len(), 4);
        for (k, r) in rungs.iter().enumerate() {
            assert_eq!(r[0], at(10 * k as i32, 2, 0));
            assert_eq!(r[1], at(10 * k as i32, 0, 3));
        }
    }

    trait Pipe {
        fn pipe_rungs(&self) -> Vec<[Point; 2]>;
    }
    impl Pipe for Vec<Vec<Point>> {
        fn pipe_rungs(&self) -> Vec<[Point; 2]> {
            let mut r = strip_rungs(self).unwrap();
            r.sort();
            r
        }
    }

    #[test]
    fn a_triangle_at_the_end_collapses_its_shortest_side() {
        let mut faces = strip(1);
        faces.push(vec![at(10, 2, 0), at(14, 1, 1), at(10, 0, 3)]);
        let rungs = strip_rungs(&faces).unwrap();
        assert_eq!(rungs.len(), 2);
    }

    #[test]
    fn square_faces_and_blocks_of_faces_are_refused() {
        assert!(
            strip_rungs(&[vec![at(0, 0, 0), at(4, 0, 0), at(0, 0, 4), at(4, 0, 4)]])
                .unwrap_err()
                .contains("cannot be told")
        );
        // A block of two rows of faces: the middle row's corners are ends of two rungs.
        let mut block = strip(2);
        block.extend((0..2).map(|k| {
            vec![
                at(10 * k, 0, 3),
                at(10 * k + 10, 0, 3),
                at(10 * k, -2, 6),
                at(10 * k + 10, -2, 6),
            ]
        }));
        assert!(strip_rungs(&block).unwrap_err().contains("not one strip"));
    }

    #[test]
    fn moved_corners_follow_the_places_that_go() {
        let face = vec![at(0, 0, 0), at(1, 0, 0), at(1, 0, 1)];
        let to = moved(&face, &[(at(1, 0, 1), at(1, 0, 0))]);
        assert_eq!(to, vec![at(0, 0, 0), at(1, 0, 0), at(1, 0, 0)]);
        assert!(flat(&to));
    }
}
