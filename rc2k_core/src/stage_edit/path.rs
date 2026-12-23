//! Picking a row: the shortest way between two faces over the edges they share, or between two
//! corners over the edges of the faces (as Blender's "pick shortest path"). The ways are found
//! with Dijkstra's search, a step costing the distance between the centres of the two faces (or the
//! length of the edge), so of two ways with as many steps the shorter wins.

use super::image::{CourseImage, Point, UNIT, is_drawn};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

/// A node's place in the heap: the least cost first.
struct Entry {
    cost: f64,
    node: u32,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed: the heap gives its greatest, the nearest is wanted; equal costs by node number
        // so that the way found does not depend on the heap.
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.node.cmp(&self.node))
    }
}

/// The nodes of the cheapest way from `start` to `goal` (both ends included), over the steps
/// `steps` gives (the node reached and the step's cost, never negative); `None` when there is none.
pub fn shortest(
    start: u32,
    goal: u32,
    mut steps: impl FnMut(u32) -> Vec<(u32, f64)>,
) -> Option<Vec<u32>> {
    let mut cost: HashMap<u32, f64> = HashMap::from([(start, 0.0)]);
    let mut from: HashMap<u32, u32> = HashMap::new();
    let mut heap = BinaryHeap::from([Entry {
        cost: 0.0,
        node: start,
    }]);
    while let Some(Entry { cost: at, node }) = heap.pop() {
        if node == goal {
            let mut way = vec![goal];
            while let Some(&before) = from.get(way.last().expect("the way has the goal")) {
                way.push(before);
            }
            way.reverse();
            return Some(way);
        }
        if cost.get(&node).is_some_and(|&best| at > best) {
            continue;
        }
        for (next, step) in steps(node) {
            let through = at + step;
            if cost.get(&next).is_none_or(|&best| through < best) {
                cost.insert(next, through);
                from.insert(next, node);
                heap.push(Entry {
                    cost: through,
                    node: next,
                });
            }
        }
    }
    None
}

/// A drawn face's edges as pairs of corner positions in the order of its outline (a quad's corners
/// run 0, 1, 3, 2).
fn outline(image: &CourseImage, face: &[u8; 0x40]) -> Vec<[Point; 2]> {
    let corners = image.corners(face);
    let ring: Vec<Point> = match corners.len() {
        4 => vec![corners[0], corners[1], corners[3], corners[2]],
        _ => corners,
    };
    (0..ring.len())
        .map(|k| [ring[k], ring[(k + 1) % ring.len()]])
        .filter(|[a, b]| a != b)
        .collect()
}

/// The edges of the faces `usable` takes, each as the two positions (the smaller first) and the
/// faces that have it. Corners at one exact place are one corner, however many points the course
/// keeps there.
fn edges(image: &CourseImage, usable: impl Fn(u32) -> bool) -> BTreeMap<[Point; 2], Vec<u32>> {
    let mut found: BTreeMap<[Point; 2], Vec<u32>> = BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_drawn(face) || !usable(n as u32) {
            continue;
        }
        for [a, b] in outline(image, face) {
            let key = if a <= b { [a, b] } else { [b, a] };
            let users = found.entry(key).or_default();
            if !users.contains(&(n as u32)) {
                users.push(n as u32);
            }
        }
    }
    found
}

fn metres(p: Point) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// The faces on the shortest way from face `start` to face `goal` over the edges faces share (the
/// two ends included, in order), among the drawn faces `usable` takes. `None` when the two are
/// not joined by shared edges.
pub fn face_path(
    image: &CourseImage,
    start: u32,
    goal: u32,
    usable: impl Fn(u32) -> bool,
) -> Option<Vec<u32>> {
    if start == goal {
        return Some(vec![start]);
    }
    let by_edge = edges(image, &usable);
    let mut neighbours: HashMap<u32, Vec<u32>> = HashMap::new();
    for users in by_edge.values() {
        for &a in users {
            for &b in users {
                if a != b {
                    neighbours.entry(a).or_default().push(b);
                }
            }
        }
    }
    let centre = |f: u32| {
        let corners = image.corners(&image.faces[f as usize]);
        let n = corners.len().max(1) as f64;
        let mut sum = [0.0; 3];
        for c in corners {
            for (k, m) in metres(c).into_iter().enumerate() {
                sum[k] += m;
            }
        }
        sum.map(|v| v / n)
    };
    shortest(start, goal, |f| {
        neighbours
            .get(&f)
            .into_iter()
            .flatten()
            .map(|&g| (g, distance(centre(f), centre(g))))
            .collect()
    })
}

/// The corner positions on the shortest way from corner `start` to corner `goal` over the edges of
/// the faces `usable` takes (the two ends included, in order). `None` when the two are not
/// joined by edges.
pub fn corner_path(
    image: &CourseImage,
    start: Point,
    goal: Point,
    usable: impl Fn(u32) -> bool,
) -> Option<Vec<Point>> {
    if start == goal {
        return Some(vec![start]);
    }
    let all = edges(image, &usable);
    let mut ids: Vec<Point> = Vec::new();
    let mut number: HashMap<Point, u32> = HashMap::new();
    let mut id = |p: Point| {
        *number.entry(p).or_insert_with(|| {
            ids.push(p);
            ids.len() as u32 - 1
        })
    };
    let mut next: HashMap<u32, Vec<(u32, f64)>> = HashMap::new();
    for &[a, b] in all.keys() {
        let (ia, ib) = (id(a), id(b));
        let length = distance(metres(a), metres(b));
        next.entry(ia).or_default().push((ib, length));
        next.entry(ib).or_default().push((ia, length));
    }
    let (from, to) = (*number.get(&start)?, *number.get(&goal)?);
    let way = shortest(from, to, |n| next.get(&n).cloned().unwrap_or_default())?;
    Some(way.into_iter().map(|n| ids[n as usize]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::image::{FACE, HEADER, set_dword};

    /// A flat course of `nx` by `nz` quads of 4 metres from the origin, numbered row by row, the
    /// corners shared.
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
                    .push([i as i32 * 4 * UNIT, 50 * UNIT, j as i32 * 4 * UNIT]);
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

    #[test]
    fn the_way_between_two_nodes_is_the_cheapest() {
        // 0 - 1 - 2 costing 1 each, and 0 - 2 directly costing 5.
        let steps = |n: u32| match n {
            0 => vec![(1, 1.0), (2, 5.0)],
            1 => vec![(0, 1.0), (2, 1.0)],
            _ => vec![(1, 1.0), (0, 5.0)],
        };
        assert_eq!(shortest(0, 2, steps), Some(vec![0, 1, 2]));
        assert_eq!(shortest(0, 0, steps), Some(vec![0]));
        assert_eq!(shortest(0, 3, |_| vec![]), None);
    }

    #[test]
    fn faces_in_a_row_are_found_over_shared_edges() {
        let image = grid(5, 1);
        assert_eq!(face_path(&image, 0, 4, |_| true), Some(vec![0, 1, 2, 3, 4]));
        assert_eq!(face_path(&image, 3, 3, |_| true), Some(vec![3]));
        assert_eq!(face_path(&image, 4, 1, |_| true), Some(vec![4, 3, 2, 1]));
    }

    #[test]
    fn the_way_across_a_grid_has_as_many_faces_as_steps_and_one_more() {
        let image = grid(4, 3);
        // Face 0 is the top left, face 11 the bottom right: 3 + 2 steps, 6 faces.
        let way = face_path(&image, 0, 11, |_| true).unwrap();
        assert_eq!(way.len(), 6);
        assert_eq!((way[0], way[5]), (0, 11));
        // Each face is beside the one before it (numbers differ by 1 or 4).
        for pair in way.windows(2) {
            let d = pair[0].abs_diff(pair[1]);
            assert!(d == 1 || d == 4);
        }
    }

    #[test]
    fn a_face_taken_out_is_walked_round_and_a_wall_of_them_stops_the_way() {
        let image = grid(3, 2);
        // 0 1 2 / 3 4 5: without face 1 the way from 0 to 2 goes under it.
        assert_eq!(
            face_path(&image, 0, 2, |f| f != 1),
            Some(vec![0, 3, 4, 5, 2])
        );
        assert_eq!(face_path(&image, 0, 2, |f| f != 1 && f != 4), None);
    }

    #[test]
    fn faces_touching_only_at_a_corner_are_not_neighbours() {
        let image = grid(2, 2);
        // 0 1 / 2 3: faces 0 and 3 meet at one corner only; the way goes through 1 or 2.
        let way = face_path(&image, 0, 3, |_| true).unwrap();
        assert_eq!(way.len(), 3);
    }

    #[test]
    fn corners_are_found_along_the_edges() {
        let image = grid(3, 1);
        let m = |x: i32, z: i32| [x * 4 * UNIT, 50 * UNIT, z * 4 * UNIT];
        // Along the top edge of three faces, from one end to the other: four corners.
        let way = corner_path(&image, m(0, 0), m(3, 0), |_| true).unwrap();
        assert_eq!(way, vec![m(0, 0), m(1, 0), m(2, 0), m(3, 0)]);
        // A corner that is on no edge has no way.
        assert_eq!(corner_path(&image, m(0, 0), m(9, 9), |_| true), None);
    }

    #[test]
    fn the_cheapest_way_between_corners_is_the_straight_one() {
        let image = grid(2, 2);
        let m = |x: i32, z: i32| [x * 4 * UNIT, 50 * UNIT, z * 4 * UNIT];
        // From one corner of the square to the opposite one the edges give two steps of 4 m.
        let way = corner_path(&image, m(0, 0), m(2, 2), |_| true).unwrap();
        assert_eq!(way.len(), 5);
        assert_eq!((way[0], way[4]), (m(0, 0), m(2, 2)));
    }
}
