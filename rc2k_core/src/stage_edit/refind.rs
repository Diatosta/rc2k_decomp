//! The picks found again after an edit that changes the course's numbers: a mod's program building
//! the course again, the stage made again from its file, faces added or deleted. A picked face is
//! named by its number and by the places of its corners as the editor showed them (the edit's own
//! moves in), a picked corner by its face, its corner of the face and its place; each is found
//! again in the course after the edit:
//!
//! - a face whose number the edit keeps (`follow` says where it went) is that face while the course
//!   still has it; one the edit took away is gone, and the faces the edit made within it (it was
//!   cut) are picked instead (an object the edit stood again elsewhere is the object standing at
//!   its place);
//! - a face whose number the edit does not keep is the face standing at the same places, else the
//!   faces the edit made within its outline (it was cut), else the face whose outline holds its
//!   centre (its pieces were made one again: a cut taken back);
//! - a corner is its face's same corner while the face is kept, else the corner standing at its
//!   place.

use super::image::{Point, UNIT};
use super::weld::Corner;
use std::collections::{BTreeSet, HashMap};

/// How near a face's corner must stand to where its name has it to be that corner: two
/// centimetres (a mod's document keeps places to a millimetre and a made face's centre to a
/// centimetre).
pub const REFIND_WITHIN: i32 = UNIT / 50;

/// How far from a face's plane a place may lie and still be on the face, in course units: ten
/// centimetres.
const ON_FACE: f64 = UNIT as f64 / 10.0;

/// How far past a face's edge a place may lie and still be within it, as a share of the edge's
/// triangle (a place on the edge is within).
const EDGE_SLACK: f64 = 1e-6;

/// The side of a cell of the index of the faces' centres, in course units: eight metres.
const CELL: i64 = 8 * UNIT as i64;

/// A picked face as the course before the edit had it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceName {
    /// Its number before the edit.
    pub number: u32,
    /// Where its corners were shown, in the face's order.
    pub corners: Vec<Point>,
    /// Whether it was taken away when it was picked (picked from the list of those taken away): it
    /// stays picked while it is still taken away.
    pub away: bool,
}

/// A picked corner as the course before the edit had it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CornerName {
    /// The face it was picked through, by its number before the edit.
    pub face: u32,
    /// Which corner of the face it is (`None`: the point is none of the face's corners).
    pub corner: Option<usize>,
    /// Where it was shown.
    pub place: Point,
}

/// A face of the course after the edit, as the rule reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Its corner points, in its order (an object has one: the point it stands at).
    pub corners: Vec<u32>,
    /// Whether it is taken away.
    pub away: bool,
}

/// The course after the edit.
pub struct After<'a> {
    /// The points.
    pub points: &'a [Point],
    /// How many faces it has.
    pub count: u32,
    /// A face's shape; `None` for a face that cannot be picked (no such face, or nothing drawn).
    pub shape: &'a dyn Fn(u32) -> Option<Shape>,
    /// Whether the edit made the face (its number is past the faces the course had before).
    pub fresh: &'a dyn Fn(u32) -> bool,
}

/// What the course after an edit is searched by: each pickable face's corner places and the
/// centres of the faces in cells.
struct Index {
    places: Vec<Option<(Vec<Point>, bool)>>,
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl Index {
    fn of(after: &After) -> Index {
        let mut places = Vec::with_capacity(after.count as usize);
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for n in 0..after.count {
            let shape = (after.shape)(n).and_then(|s| {
                let corners: Option<Vec<Point>> = s
                    .corners
                    .iter()
                    .map(|&p| after.points.get(p as usize).copied())
                    .collect();
                corners.map(|c| (c, s.away))
            });
            if let Some((corners, _)) = &shape
                && let Some(c) = centre(corners)
            {
                cells.entry(cell(c)).or_default().push(n);
            }
            places.push(shape);
        }
        Index { places, cells }
    }

    /// The faces whose centres lie in the cells about `from` .. `to` (x and z).
    fn near(&self, from: [f64; 3], to: [f64; 3]) -> impl Iterator<Item = u32> + '_ {
        let (a, b) = (cell(from), cell(to));
        (a.0 - 1..=b.0 + 1)
            .flat_map(move |x| (a.1 - 1..=b.1 + 1).map(move |z| (x, z)))
            .filter_map(|key| self.cells.get(&key))
            .flatten()
            .copied()
    }

    /// The face's corner places, if it may be picked by a name that was (`away`) taken away or not.
    fn living(&self, n: u32, away: bool) -> Option<&Vec<Point>> {
        match self.places.get(n as usize)? {
            Some((corners, is_away)) if away || !is_away => Some(corners),
            _ => None,
        }
    }
}

/// The cell of the index a place is in.
fn cell(p: [f64; 3]) -> (i64, i64) {
    (
        (p[0] as i64).div_euclid(CELL),
        (p[2] as i64).div_euclid(CELL),
    )
}

/// The middle of the places (`None` for none).
fn centre(places: &[Point]) -> Option<[f64; 3]> {
    if places.is_empty() {
        return None;
    }
    let n = places.len() as f64;
    Some(std::array::from_fn(|k| {
        places.iter().map(|p| f64::from(p[k])).sum::<f64>() / n
    }))
}

fn as_f64(p: Point) -> [f64; 3] {
    p.map(f64::from)
}

/// The least and the most of the places, axis by axis.
fn bounds(places: &[Point]) -> ([f64; 3], [f64; 3]) {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for p in places {
        for k in 0..3 {
            low[k] = low[k].min(f64::from(p[k]));
            high[k] = high[k].max(f64::from(p[k]));
        }
    }
    (low, high)
}

/// How far apart two places are, squared.
fn squared(a: Point, b: Point) -> i64 {
    (0..3)
        .map(|k| {
            let d = i64::from(a[k]) - i64::from(b[k]);
            d * d
        })
        .sum()
}

/// How far the corners of a face stand from a name's, summed, when each corner of the name has a
/// corner of the face within `REFIND_WITHIN` (taken once) and the two have as many: else `None`.
fn standing_apart(name: &[Point], face: &[Point]) -> Option<i64> {
    if name.len() != face.len() {
        return None;
    }
    let reach = i64::from(REFIND_WITHIN) * i64::from(REFIND_WITHIN);
    let mut taken = vec![false; face.len()];
    let mut total = 0;
    for &want in name {
        let (k, d) = face
            .iter()
            .enumerate()
            .filter(|(k, _)| !taken[*k])
            .map(|(k, &p)| (k, squared(p, want)))
            .min_by_key(|&(_, d)| d)?;
        if d > reach {
            return None;
        }
        taken[k] = true;
        total += d;
    }
    Some(total)
}

/// The triangles a face is drawn as: corners 0, 1, 2 and 3, 2, 1 (one for a triangle).
fn triangles(corners: &[Point]) -> Vec<[[f64; 3]; 3]> {
    let c = |k: usize| as_f64(corners[k]);
    match corners.len() {
        3 => vec![[c(0), c(1), c(2)]],
        4 => vec![[c(0), c(1), c(2)], [c(3), c(2), c(1)]],
        _ => Vec::new(),
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// How far `p` is from the plane of a face drawn on `corners`, when it lies within the face's
/// outline seen square to a triangle's plane (`None`: outside, or the face has no area).
fn on_face(corners: &[Point], p: [f64; 3]) -> Option<f64> {
    triangles(corners)
        .into_iter()
        .filter_map(|[a, b, c]| {
            let normal = cross(sub(b, a), sub(c, a));
            let area = dot(normal, normal);
            if area <= 0.0 {
                return None;
            }
            // The place's share of each corner, across the triangle's plane.
            let w = sub(p, a);
            let s = dot(cross(w, sub(c, a)), normal) / area;
            let t = dot(cross(sub(b, a), w), normal) / area;
            let inside = s >= -EDGE_SLACK && t >= -EDGE_SLACK && s + t <= 1.0 + EDGE_SLACK;
            inside.then(|| (dot(w, normal) / area.sqrt()).abs())
        })
        .min_by(f64::total_cmp)
}

/// What the names were found to be after an edit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The faces, in the names' order, each once.
    pub faces: Vec<u32>,
    /// How many names were found as nothing: their faces are gone (taken away by the edit, or
    /// standing nowhere the rule can find).
    pub lost: usize,
}

/// The faces the names are, after the edit: each name's face, or the faces that took its place,
/// in the names' order, each face once. `follow` gives the number a face of the course before the
/// edit has after it when the edit keeps its number (`None`: the edit does not keep it).
pub fn faces(names: &[FaceName], follow: &dyn Fn(u32) -> Option<u32>, after: &After) -> Vec<u32> {
    found(names, follow, after).faces
}

/// `faces`, with how many names were found as nothing.
pub fn found(names: &[FaceName], follow: &dyn Fn(u32) -> Option<u32>, after: &After) -> Found {
    if names.is_empty() {
        return Found::default();
    }
    let index = Index::of(after);
    let mut found: Vec<u32> = Vec::new();
    let mut taken: BTreeSet<u32> = BTreeSet::new();
    let mut lost = 0;
    for name in names {
        let mut these: Vec<u32> = Vec::new();
        match follow(name.number) {
            Some(n) => {
                if index.living(n, name.away).is_some() {
                    these.push(n);
                } else if name.corners.len() < 3 {
                    // A marker the edit stood anew (a moved object is put again elsewhere).
                    these.extend(same_places(&index, name, &taken));
                } else {
                    these = within(&index, name, after);
                }
            }
            None => {
                if let Some(n) = same_places(&index, name, &taken) {
                    these.push(n);
                } else {
                    these = within(&index, name, after);
                    if these.is_empty() {
                        these.extend(holding(&index, name));
                    }
                }
            }
        }
        if these.is_empty() {
            lost += 1;
        }
        for n in these {
            if taken.insert(n) {
                found.push(n);
            }
        }
    }
    Found { faces: found, lost }
}

/// The face standing where the name's corners stand (the nearest when several do), not one taken
/// already.
fn same_places(index: &Index, name: &FaceName, taken: &BTreeSet<u32>) -> Option<u32> {
    let middle = centre(&name.corners)?;
    index
        .near(middle, middle)
        .filter(|n| !taken.contains(n))
        .filter_map(|n| {
            let corners = index.living(n, name.away)?;
            Some((n, standing_apart(&name.corners, corners)?))
        })
        .min_by_key(|&(n, d)| (d, n))
        .map(|(n, _)| n)
}

/// The faces the edit made whose centres lie on the name's face: its pieces, rising.
fn within(index: &Index, name: &FaceName, after: &After) -> Vec<u32> {
    if name.corners.len() < 3 {
        return Vec::new();
    }
    let (low, high) = bounds(&name.corners);
    let mut found: Vec<u32> = index
        .near(low, high)
        .filter(|&n| (after.fresh)(n))
        .filter(|&n| {
            index
                .living(n, false)
                .filter(|c| c.len() >= 3)
                .and_then(|c| centre(c))
                .and_then(|middle| on_face(&name.corners, middle))
                .is_some_and(|d| d <= ON_FACE)
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The face whose outline holds the name's centre (the nearest to its plane), when the name is of a
/// drawn face.
fn holding(index: &Index, name: &FaceName) -> Option<u32> {
    if name.corners.len() < 3 {
        return None;
    }
    let middle = centre(&name.corners)?;
    index
        .places
        .iter()
        .enumerate()
        .filter_map(|(n, shape)| {
            let (corners, away) = shape.as_ref()?;
            if *away || corners.len() < 3 {
                return None;
            }
            let (low, high) = bounds(corners);
            let reach = ON_FACE;
            let inside =
                (0..3).all(|k| middle[k] >= low[k] - reach && middle[k] <= high[k] + reach);
            if !inside {
                return None;
            }
            let d = on_face(corners, middle)?;
            (d <= ON_FACE).then_some((n as u32, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        .map(|(n, _)| n)
}

/// The corners the names are, after the edit, in the names' order (a place may come more than once:
/// `corner_picks::add_new` keeps each place once). `follow` is as for `faces`.
pub fn corners(
    names: &[CornerName],
    follow: &dyn Fn(u32) -> Option<u32>,
    after: &After,
) -> Vec<Corner> {
    let mut found = Vec::with_capacity(names.len());
    // The corners standing near each place that is looked for by its place.
    let mut by_place: Option<HashMap<(i64, i64, i64), Vec<Corner>>> = None;
    let reach = i64::from(REFIND_WITHIN);
    let key = |p: Point| {
        (
            i64::from(p[0]).div_euclid(reach),
            i64::from(p[1]).div_euclid(reach),
            i64::from(p[2]).div_euclid(reach),
        )
    };
    for name in names {
        let kept = follow(name.face).and_then(|face| {
            let shape = (after.shape)(face).filter(|s| !s.away)?;
            let point = *shape.corners.get(name.corner?)?;
            Some(Corner { face, point })
        });
        if let Some(corner) = kept {
            found.push(corner);
            continue;
        }
        let places = by_place.get_or_insert_with(|| {
            let mut map: HashMap<(i64, i64, i64), Vec<Corner>> = HashMap::new();
            for face in 0..after.count {
                let Some(shape) = (after.shape)(face).filter(|s| !s.away) else {
                    continue;
                };
                for point in shape.corners {
                    if let Some(&p) = after.points.get(point as usize) {
                        map.entry(key(p)).or_default().push(Corner { face, point });
                    }
                }
            }
            map
        });
        let (x, y, z) = key(name.place);
        let nearest = (x - 1..=x + 1)
            .flat_map(|x| {
                (y - 1..=y + 1).flat_map(move |y| (z - 1..=z + 1).map(move |z| (x, y, z)))
            })
            .filter_map(|k| places.get(&k))
            .flatten()
            .map(|c| (*c, squared(after.points[c.point as usize], name.place)))
            .filter(|&(_, d)| d <= reach * reach)
            .min_by_key(|&(c, d)| (d, c.face, c.point));
        if let Some((corner, _)) = nearest {
            found.push(corner);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i32 = UNIT;

    /// A course of faces given by their corner places, each corner a point of its own.
    struct Course {
        points: Vec<Point>,
        faces: Vec<Vec<u32>>,
        away: BTreeSet<u32>,
    }

    impl Course {
        fn of(faces: &[Vec<Point>]) -> Course {
            let mut points = Vec::new();
            let mut numbered = Vec::new();
            for face in faces {
                let mut corners = Vec::new();
                for &p in face {
                    corners.push(points.len() as u32);
                    points.push(p);
                }
                numbered.push(corners);
            }
            Course {
                points,
                faces: numbered,
                away: BTreeSet::new(),
            }
        }

        fn name(&self, n: u32) -> FaceName {
            FaceName {
                number: n,
                corners: self.faces[n as usize]
                    .iter()
                    .map(|&p| self.points[p as usize])
                    .collect(),
                away: false,
            }
        }

        fn faces(
            &self,
            names: &[FaceName],
            follow: &dyn Fn(u32) -> Option<u32>,
            fresh_from: u32,
        ) -> Vec<u32> {
            self.found(names, follow, fresh_from).faces
        }

        fn found(
            &self,
            names: &[FaceName],
            follow: &dyn Fn(u32) -> Option<u32>,
            fresh_from: u32,
        ) -> Found {
            let shape = |n: u32| {
                Some(Shape {
                    corners: self
                        .faces
                        .get(n as usize)
                        .filter(|c| !c.is_empty())?
                        .clone(),
                    away: self.away.contains(&n),
                })
            };
            let fresh = |n: u32| n >= fresh_from;
            found(
                names,
                follow,
                &After {
                    points: &self.points,
                    count: self.faces.len() as u32,
                    shape: &shape,
                    fresh: &fresh,
                },
            )
        }

        fn corners(
            &self,
            names: &[CornerName],
            follow: &dyn Fn(u32) -> Option<u32>,
        ) -> Vec<Corner> {
            let shape = |n: u32| {
                Some(Shape {
                    corners: self
                        .faces
                        .get(n as usize)
                        .filter(|c| !c.is_empty())?
                        .clone(),
                    away: self.away.contains(&n),
                })
            };
            let fresh = |_: u32| false;
            corners(
                names,
                follow,
                &After {
                    points: &self.points,
                    count: self.faces.len() as u32,
                    shape: &shape,
                    fresh: &fresh,
                },
            )
        }
    }

    /// A level square face of `side` metres with its corner 0 at (x, 0, z) metres, corners in the
    /// engine's order (0, 1 along x, 2, 3 a row on along z).
    fn square(x: i32, z: i32, side: i32) -> Vec<Point> {
        vec![
            [x * M, 0, z * M],
            [(x + side) * M, 0, z * M],
            [x * M, 0, (z + side) * M],
            [(x + side) * M, 0, (z + side) * M],
        ]
    }

    fn unknown(_: u32) -> Option<u32> {
        None
    }

    fn kept(n: u32) -> Option<u32> {
        Some(n)
    }

    #[test]
    fn a_face_whose_number_is_kept_stays_picked_wherever_its_corners_went() {
        let before = Course::of(&[square(0, 0, 4), square(4, 0, 4)]);
        let names = [before.name(1), before.name(0)];
        // Its corners moved far off: the number holds it.
        let mut after = Course::of(&[square(0, 0, 4), square(40, 0, 4)]);
        assert_eq!(after.faces(&names, &kept, 2), vec![1, 0]);
        // One taken away by the edit is let go.
        after.away.insert(1);
        assert_eq!(after.faces(&names, &kept, 2), vec![0]);
        // One that was picked from the list of those taken away stays while it is taken away.
        let picked_away = FaceName {
            away: true,
            ..before.name(1)
        };
        assert_eq!(after.faces(&[picked_away], &kept, 2), vec![1]);
    }

    #[test]
    fn a_face_numbered_otherwise_is_found_where_its_corners_stand() {
        let before = Course::of(&[square(0, 0, 4), square(4, 0, 4), square(8, 0, 4)]);
        // The course made again with the faces in another order and the second face's corners a
        // centimetre off (a document's rounding); the third is gone.
        let mut moved = square(4, 0, 4);
        moved[2][0] += M / 100;
        let after = Course::of(&[square(20, 0, 4), moved, square(0, 0, 4)]);
        let names = [before.name(0), before.name(1), before.name(2)];
        assert_eq!(after.faces(&names, &unknown, 3), vec![2, 1]);
        // A face a little off its places holds the name's centre: it is taken for it. One a metre
        // off is not the face.
        let mut off = square(4, 0, 4);
        off[0][1] += M / 10;
        let after = Course::of(&[off]);
        assert_eq!(after.faces(&[before.name(1)], &unknown, 1), vec![0]);
        let mut far = square(4, 0, 4);
        for p in &mut far {
            p[1] += M;
        }
        let after = Course::of(&[far]);
        assert_eq!(
            after.faces(&[before.name(1)], &unknown, 1),
            Vec::<u32>::new()
        );
    }

    #[test]
    fn an_object_stood_anew_is_found_at_its_place() {
        let before = Course::of(&[square(0, 0, 4), vec![[M, 0, M]]]);
        let name = FaceName {
            corners: vec![[2 * M, 0, M]],
            ..before.name(1)
        };
        // The object's own number now draws nothing; the object stands as a new face where the
        // name has it.
        let after = Course::of(&[square(0, 0, 4), Vec::new(), vec![[2 * M, 0, M]]]);
        assert_eq!(after.faces(&[name], &kept, 3), vec![2]);
    }

    #[test]
    fn twin_faces_at_one_place_are_each_found_once() {
        let before = Course::of(&[square(0, 0, 4), square(0, 0, 4)]);
        let names = [before.name(0), before.name(1)];
        let after = Course::of(&[square(0, 0, 4), square(0, 0, 4)]);
        assert_eq!(after.faces(&names, &unknown, 2), vec![0, 1]);
    }

    /// The square of `square(0, 0, 4)` cut across x at 1 metre: the pieces.
    fn pieces() -> [Vec<Point>; 2] {
        [
            vec![[0, 0, 0], [M, 0, 0], [0, 0, 4 * M], [M, 0, 4 * M]],
            vec![[M, 0, 0], [4 * M, 0, 0], [M, 0, 4 * M], [4 * M, 0, 4 * M]],
        ]
    }

    #[test]
    fn a_face_cut_is_followed_by_its_pieces_and_a_cut_taken_back_by_the_face() {
        let before = Course::of(&[square(8, 0, 4), square(0, 0, 4)]);
        let [a, b] = pieces();
        // Cut: the face keeps its number but is taken away, its pieces are new faces.
        let mut cut = Course::of(&[square(8, 0, 4), square(0, 0, 4), a, b]);
        cut.away.insert(1);
        assert_eq!(cut.faces(&[before.name(1)], &kept, 2), vec![2, 3]);
        // A face that was there before and lies on it is not a piece.
        let mut with_old = Course::of(&[square(8, 0, 4), square(0, 0, 4), pieces()[0].clone()]);
        with_old.away.insert(1);
        assert_eq!(
            with_old.faces(&[before.name(1)], &kept, 3),
            Vec::<u32>::new()
        );
        // A course made again, the cut face named by its places only: its pieces.
        let rebuilt = Course::of(&[square(8, 0, 4), pieces()[1].clone(), pieces()[0].clone()]);
        assert_eq!(rebuilt.faces(&[before.name(1)], &unknown, 1), vec![1, 2]);
        // The cut taken back: the pieces' names find the face they were cut from, once.
        let names = [cut.name(2), cut.name(3)];
        let back = Course::of(&[square(8, 0, 4), square(0, 0, 4)]);
        assert_eq!(back.faces(&names, &unknown, 2), vec![1]);
        // Not a face above or below it.
        let mut high = square(0, 0, 4);
        for p in &mut high {
            p[1] += M;
        }
        let other = Course::of(&[high]);
        assert_eq!(other.faces(&names, &unknown, 1), Vec::<u32>::new());
        assert_eq!(other.found(&names, &unknown, 1).lost, 2);
    }

    #[test]
    fn many_picks_and_markers_are_all_found_again_in_a_course_numbered_anew() {
        // A thousand faces and a thousand one-point markers (a lamp, a sound, a camera: any marker
        // can be picked), each picked, then the course made again in the other order.
        let count = 1000;
        let mut shapes: Vec<Vec<Point>> = Vec::new();
        for n in 0..count {
            let (x, z) = ((n % 40) * 4, (n / 40) * 4);
            shapes.push(square(x, z, 4));
            shapes.push(vec![[x * M + M, 2 * M, z * M + M]]);
        }
        let before = Course::of(&shapes);
        let names: Vec<FaceName> = (0..shapes.len() as u32).map(|n| before.name(n)).collect();
        let reversed: Vec<Vec<Point>> = shapes.iter().rev().cloned().collect();
        let after = Course::of(&reversed);
        let found = after.found(&names, &unknown, u32::MAX);
        assert_eq!(found.lost, 0);
        assert_eq!(found.faces.len(), shapes.len());
        let last = shapes.len() as u32 - 1;
        assert_eq!(found.faces[0], last);
        assert_eq!(found.faces[1], last - 1);
        // Half of them taken away by the edit: those are counted as lost.
        let mut halved = Course::of(&reversed);
        for n in 0..count as u32 {
            halved.away.insert(2 * n);
        }
        assert_eq!(
            halved.found(&names, &unknown, u32::MAX).lost,
            count as usize
        );
    }

    #[test]
    fn a_corner_is_its_faces_same_corner_while_the_face_is_kept_else_the_one_at_its_place() {
        let before = Course::of(&[square(0, 0, 4), square(4, 0, 4)]);
        let names = [
            CornerName {
                face: 0,
                corner: Some(1),
                place: before.points[1],
            },
            CornerName {
                face: 1,
                corner: Some(2),
                place: before.points[6],
            },
        ];
        // Moved, its face kept: the face's corner, wherever it went.
        let mut moved = square(0, 0, 4);
        moved[1][1] += 3 * M;
        let after = Course::of(&[moved, square(4, 0, 4)]);
        assert_eq!(
            after.corners(&names, &kept),
            vec![Corner { face: 0, point: 1 }, Corner { face: 1, point: 6 }]
        );
        // Its face renumbered: the corner standing at its place.
        let swapped = Course::of(&[square(4, 0, 4), square(0, 0, 4)]);
        let found = swapped.corners(&names, &unknown);
        assert_eq!(found.len(), 2);
        assert_eq!(swapped.points[found[0].point as usize], before.points[1]);
        assert_eq!(swapped.points[found[1].point as usize], before.points[6]);
        // Its face taken away and nothing at its place: gone.
        let mut gone = Course::of(&[square(0, 0, 4), square(40, 0, 4)]);
        gone.away.insert(0);
        assert_eq!(gone.corners(&names[..1], &kept), Vec::<Corner>::new());
    }
}
