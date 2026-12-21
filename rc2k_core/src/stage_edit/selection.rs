//! Choosing by a rectangle on the screen (a box) and by place: which corners or faces a box takes
//! (those inside it that are not hidden behind other faces), how a box changes what is chosen, and
//! the corners that stand at one place.
//!
//! What is hidden is found with a depth map of the box: every face that can be seen is drawn into
//! it, nearest depth kept, and a point is seen where nothing nearer was drawn over it.

use super::image::{Point, UNIT};
use std::collections::{BTreeSet, HashSet};

/// How near, in the course's fixed point, corners must be to count as one place: 2 cm.
pub const COINCIDENT: i32 = UNIT / 50;

/// How much farther than the nearest face drawn over it a point may be and still be seen: the
/// share of its depth, for the depth map takes the depth at the middle of a pixel.
const DEPTH_SLACK: f64 = 0.01;

/// The points that stand within `reach` of `target` (a point's number each, in order), the target's
/// own among them if it is one of `points`.
pub fn coincident(points: &[Point], target: Point, reach: i32) -> Vec<u32> {
    let limit = i64::from(reach) * i64::from(reach);
    points
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let squared: i64 = (0..3)
                .map(|k| {
                    let d = i64::from(p[k]) - i64::from(target[k]);
                    d * d
                })
                .sum();
            squared <= limit
        })
        .map(|(n, _)| n as u32)
        .collect()
}

/// `moves` (a point and where it goes) with every other point that stands at the same place as a
/// moved one going along to the same place, so corners kept apart at one spot stay together.
pub fn with_coincident(points: &[Point], moves: Vec<(u32, Point)>) -> Vec<(u32, Point)> {
    let mut all = moves.clone();
    let mut present: HashSet<u32> = moves.iter().map(|&(m, _)| m).collect();
    for (point, to) in moves {
        let Some(&at) = points.get(point as usize) else {
            continue;
        };
        for other in coincident(points, at, COINCIDENT) {
            if present.insert(other) {
                all.push((other, to));
            }
        }
    }
    all
}

/// A rectangle of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl Rect {
    /// The rectangle between two corners, whichever way they lie.
    pub fn between(a: [f64; 2], b: [f64; 2]) -> Self {
        Self {
            min: [a[0].min(b[0]), a[1].min(b[1])],
            max: [a[0].max(b[0]), a[1].max(b[1])],
        }
    }

    pub fn contains(&self, at: [f64; 2]) -> bool {
        (self.min[0]..=self.max[0]).contains(&at[0]) && (self.min[1]..=self.max[1]).contains(&at[1])
    }
}

/// A point on the screen: its pixel and its depth (how far ahead of the eye).
pub type Seen = [f64; 3];

/// The nearest depth drawn at each pixel of a rectangle.
struct Depth {
    /// The pixel of the first column and of the first row.
    first: [i64; 2],
    size: [usize; 2],
    nearest: Vec<f64>,
}

impl Depth {
    fn new(rect: Rect) -> Self {
        let first = rect.min.map(|v| v.floor() as i64);
        let last = rect.max.map(|v| v.floor() as i64);
        let size = [
            (last[0] - first[0] + 1) as usize,
            (last[1] - first[1] + 1) as usize,
        ];
        Self {
            first,
            size,
            nearest: vec![f64::INFINITY; size[0] * size[1]],
        }
    }

    fn index(&self, pixel: [i64; 2]) -> Option<usize> {
        let x = usize::try_from(pixel[0] - self.first[0]).ok()?;
        let y = usize::try_from(pixel[1] - self.first[1]).ok()?;
        (x < self.size[0] && y < self.size[1]).then(|| y * self.size[0] + x)
    }

    /// A triangle drawn: at each pixel whose middle it covers, the depth is kept if nearer. The
    /// depth is taken from the reciprocal, which is what runs straight across the screen.
    fn draw(&mut self, t: [Seen; 3]) {
        let edge = |a: Seen, b: Seen, x: f64, y: f64| {
            (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
        };
        let area = edge(t[0], t[1], t[2][0], t[2][1]);
        if area == 0.0 {
            return;
        }
        let low = |k: usize| t.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let high = |k: usize| t.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        let from = [
            (low(0).floor() as i64).max(self.first[0]),
            (low(1).floor() as i64).max(self.first[1]),
        ];
        let to = [
            (high(0).floor() as i64).min(self.first[0] + self.size[0] as i64 - 1),
            (high(1).floor() as i64).min(self.first[1] + self.size[1] as i64 - 1),
        ];
        for py in from[1]..=to[1] {
            for px in from[0]..=to[0] {
                let (x, y) = (px as f64 + 0.5, py as f64 + 0.5);
                let w = [
                    edge(t[1], t[2], x, y) / area,
                    edge(t[2], t[0], x, y) / area,
                    edge(t[0], t[1], x, y) / area,
                ];
                if w.iter().any(|&v| v < 0.0) {
                    continue;
                }
                let inverse: f64 = (0..3).map(|k| w[k] / t[k][2]).sum();
                if inverse <= 0.0 {
                    continue;
                }
                if let Some(i) = self.index([px, py]) {
                    self.nearest[i] = self.nearest[i].min(1.0 / inverse);
                }
            }
        }
    }

    /// Whether nothing nearer than the point was drawn over it, but for `through` (a depth): a
    /// point that far behind the nearest face, or less, counts as on it.
    fn shows(&self, p: Seen, through: f64) -> bool {
        self.index([p[0].floor() as i64, p[1].floor() as i64])
            .is_some_and(|i| p[2] <= self.nearest[i] * (1.0 + DEPTH_SLACK) + through)
    }
}

/// The items inside the rectangle that are seen, in the order given. An item is a number and its
/// place on the screen with its depth; `faces` are the triangles that hide what is behind them
/// (their corners as `Seen`; a triangle with a corner behind the eye is left out by the caller).
pub fn box_pick(
    rect: Rect,
    items: impl IntoIterator<Item = (u32, Seen)>,
    faces: impl IntoIterator<Item = [Seen; 3]>,
) -> Vec<u32> {
    box_pick_through(rect, items, faces, 0.0)
}

/// `box_pick`, an item counting as seen too when it lies at most `through` (a depth, as the items'
/// are) behind the nearest face over it: the corners of a fence stand behind the faces of the fence
/// beside them and are still what the box means.
pub fn box_pick_through(
    rect: Rect,
    items: impl IntoIterator<Item = (u32, Seen)>,
    faces: impl IntoIterator<Item = [Seen; 3]>,
    through: f64,
) -> Vec<u32> {
    let inside: Vec<(u32, Seen)> = items
        .into_iter()
        .filter(|(_, at)| rect.contains([at[0], at[1]]))
        .collect();
    if inside.is_empty() {
        return Vec::new();
    }
    let mut depth = Depth::new(rect);
    for triangle in faces {
        depth.draw(triangle);
    }
    inside
        .into_iter()
        .filter(|(_, at)| depth.shows(*at, through))
        .map(|(n, _)| n)
        .collect()
}

/// How a box changes what is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combine {
    /// What the box took is the choice (a plain drag).
    Replace,
    /// What the box took is added (Shift).
    Add,
    /// What the box took is taken away (Ctrl).
    Subtract,
}

impl Combine {
    /// From the keys held: Ctrl takes away, Shift adds, neither replaces.
    pub fn of_keys(shift: bool, ctrl: bool) -> Self {
        if ctrl {
            Combine::Subtract
        } else if shift {
            Combine::Add
        } else {
            Combine::Replace
        }
    }

    /// `chosen` changed by what the box `took`.
    pub fn apply(self, chosen: &BTreeSet<u32>, took: &[u32]) -> BTreeSet<u32> {
        match self {
            Combine::Replace => took.iter().copied().collect(),
            Combine::Add => chosen.iter().chain(took).copied().collect(),
            Combine::Subtract => chosen
                .iter()
                .copied()
                .filter(|n| !took.contains(n))
                .collect(),
        }
    }
}

/// `chosen` with `face` added, or taken out when it is in already (a Shift+click on a face).
pub fn toggled(chosen: &BTreeSet<u32>, face: u32) -> BTreeSet<u32> {
    let mut next = chosen.clone();
    if !next.remove(&face) {
        next.insert(face);
    }
    next
}

/// The faces chosen after a click on a corner of `face`: that face alone, or with `add` (Shift)
/// the faces chosen before and that one. A command on "the picked faces" (Hide, say) then acts
/// on the face of every corner clicked, not only the last.
pub fn after_corner_click(chosen: &BTreeSet<u32>, face: u32, add: bool) -> BTreeSet<u32> {
    let mut next = if add { chosen.clone() } else { BTreeSet::new() };
    next.insert(face);
    next
}

/// The faces that have every one of their corners among `corners` (points picked in Corner mode,
/// with the points standing at the same places): what Delete takes away there. A face with only
/// some corners picked stays; a marker (one point) goes when its point is picked. `users` names the
/// faces using a point, `corners_of` the points of a face; a face with no corner is never named.
pub fn faces_with_all_corners(
    corners: &[u32],
    users: impl Fn(u32) -> Vec<u32>,
    corners_of: impl Fn(u32) -> Vec<u32>,
) -> BTreeSet<u32> {
    let picked: HashSet<u32> = corners.iter().copied().collect();
    let mut found = BTreeSet::new();
    for &point in corners {
        for face in users(point) {
            if found.contains(&face) {
                continue;
            }
            let own = corners_of(face);
            if !own.is_empty() && own.iter().all(|p| picked.contains(p)) {
                found.insert(face);
            }
        }
    }
    found
}

/// The faces chosen after Alt+click again went on from the face `left` to `now` (the next face
/// under the click): that face alone, or with `add` (Shift) the faces chosen before with `left`
/// swapped for it.
pub fn after_cycle(
    chosen: &BTreeSet<u32>,
    left: Option<u32>,
    now: Option<u32>,
    add: bool,
) -> BTreeSet<u32> {
    let mut next = if add { chosen.clone() } else { BTreeSet::new() };
    if let Some(left) = left {
        next.remove(&left);
    }
    next.extend(now);
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect::between([10.0, 10.0], [50.0, 40.0])
    }

    /// A triangle that covers the whole rectangle at one depth.
    fn wall(depth: f64) -> [Seen; 3] {
        [[0.0, 0.0, depth], [200.0, 0.0, depth], [0.0, 200.0, depth]]
    }

    fn wide() -> [Seen; 3] {
        [[0.0, 0.0, 3.0], [60.0, 0.0, 3.0], [0.0, 60.0, 3.0]]
    }

    #[test]
    fn a_rectangle_is_the_same_whichever_way_it_is_drawn() {
        assert_eq!(Rect::between([50.0, 40.0], [10.0, 10.0]), rect());
        assert!(rect().contains([10.0, 40.0]));
        assert!(!rect().contains([9.9, 20.0]));
    }

    #[test]
    fn the_box_takes_what_is_inside_it() {
        let items = [
            (1, [20.0, 20.0, 5.0]),
            (2, [60.0, 20.0, 5.0]),
            (3, [30.0, 30.0, 5.0]),
        ];
        assert_eq!(box_pick(rect(), items, []), vec![1, 3]);
    }

    #[test]
    fn what_is_behind_a_face_is_not_taken() {
        let items = [
            (1, [20.0, 20.0, 5.0]),
            (2, [30.0, 30.0, 20.0]),
            (3, [31.0, 30.0, 10.0]),
        ];
        // The face is at depth 10: the item at 5 is before it, the one at 10 is on it.
        assert_eq!(box_pick(rect(), items, [wall(10.0)]), vec![1, 3]);
    }

    #[test]
    fn a_face_that_does_not_cover_the_item_hides_nothing() {
        let small = [[0.0, 0.0, 3.0], [15.0, 0.0, 3.0], [0.0, 15.0, 3.0]];
        let items = [(1, [30.0, 30.0, 20.0]), (2, [11.0, 11.0, 20.0])];
        // The triangle's corner (15, 0) and (0, 15): (11, 11) is outside it, so both are seen.
        assert_eq!(box_pick(rect(), items, [small]), vec![1, 2]);
        // Over it, the one behind is hidden.
        assert!(box_pick(rect(), [(3, [12.0, 12.0, 20.0])], [wide()]).is_empty());
    }

    #[test]
    fn a_slanted_face_hides_by_its_depth_at_the_item() {
        // Depth 2 at the left edge of the triangle, 12 at x = 100 (the reciprocal runs straight).
        let slant = [[0.0, 0.0, 2.0], [100.0, 0.0, 12.0], [0.0, 200.0, 2.0]];
        // At x = 30, 1/z = 1/2 + (1/12 - 1/2) * 0.3 = 0.375: z = 2.67.
        let items = [(1, [30.0, 20.0, 2.5]), (2, [30.0, 21.0, 3.5])];
        assert_eq!(box_pick(rect(), items, [slant]), vec![1]);
    }

    #[test]
    fn an_item_just_behind_a_face_is_taken_when_the_box_looks_through_that_far() {
        let items = [(1, [30.0, 30.0, 10.4]), (2, [31.0, 30.0, 12.0])];
        assert!(box_pick(rect(), items, [wall(10.0)]).is_empty());
        // Half a unit of depth behind the face at depth 10: the first is taken, the second not.
        assert_eq!(box_pick_through(rect(), items, [wall(10.0)], 0.5), vec![1]);
    }

    #[test]
    fn the_nearest_face_counts() {
        let items = [(1, [30.0, 30.0, 6.0])];
        assert!(box_pick(rect(), items, [wall(10.0), wall(4.0)]).is_empty());
    }

    #[test]
    fn a_box_changes_the_choice_by_the_keys() {
        let chosen: BTreeSet<u32> = [1, 2, 3].into();
        assert_eq!(Combine::of_keys(false, false), Combine::Replace);
        assert_eq!(Combine::of_keys(true, false), Combine::Add);
        assert_eq!(Combine::of_keys(true, true), Combine::Subtract);
        assert_eq!(Combine::Replace.apply(&chosen, &[3, 4]), [3, 4].into());
        assert_eq!(Combine::Add.apply(&chosen, &[3, 4]), [1, 2, 3, 4].into());
        assert_eq!(Combine::Subtract.apply(&chosen, &[3, 4]), [1, 2].into());
    }

    #[test]
    fn a_move_takes_the_points_at_the_same_place_along() {
        let points = [[0, 0, 0], [1, 0, 0], [UNIT, 0, 0], [0, UNIT / 2, 0]];
        let moved = with_coincident(&points, vec![(0, [9, 9, 9])]);
        assert_eq!(moved, vec![(0, [9, 9, 9]), (1, [9, 9, 9])]);
        // A point already in the moves keeps its own place.
        let moved = with_coincident(&points, vec![(0, [9, 9, 9]), (1, [7, 7, 7])]);
        assert_eq!(moved, vec![(0, [9, 9, 9]), (1, [7, 7, 7])]);
    }

    #[test]
    fn corners_within_two_centimetres_are_one_place() {
        let at = |x: i32| [x, 0, 0];
        let points = [
            at(0),
            at(COINCIDENT),
            at(COINCIDENT + 1),
            [0, UNIT, 0],
            at(-COINCIDENT),
        ];
        assert_eq!(coincident(&points, at(0), COINCIDENT), vec![0, 1, 4]);
        assert_eq!(coincident(&points, [0, UNIT, 0], COINCIDENT), vec![3]);
        // The 2 cm are a distance, not a box: the corner of the cube is farther.
        let diagonal = [COINCIDENT * 3 / 4; 3];
        assert_eq!(
            coincident(&[diagonal], at(0), COINCIDENT),
            Vec::<u32>::new()
        );
    }

    fn faces(of: &[u32]) -> BTreeSet<u32> {
        of.iter().copied().collect()
    }

    #[test]
    fn a_toggled_face_joins_the_choice_or_leaves_it() {
        assert_eq!(toggled(&faces(&[1, 2]), 3), faces(&[1, 2, 3]));
        assert_eq!(toggled(&faces(&[1, 2, 3]), 2), faces(&[1, 3]));
        assert_eq!(toggled(&faces(&[]), 7), faces(&[7]));
    }

    #[test]
    fn corner_clicks_with_shift_keep_the_face_of_each_corner() {
        // Two objects' corners clicked one after the other: both faces are chosen, so that Delete
        // takes both away.
        let first = after_corner_click(&faces(&[9]), 4, false);
        assert_eq!(first, faces(&[4]));
        assert_eq!(after_corner_click(&first, 6, true), faces(&[4, 6]));
        // The same face twice is chosen once; a click with no Shift starts again.
        assert_eq!(after_corner_click(&faces(&[4, 6]), 6, true), faces(&[4, 6]));
        assert_eq!(after_corner_click(&faces(&[4, 6]), 8, false), faces(&[8]));
    }

    #[test]
    fn cycling_to_the_next_face_swaps_only_the_face_it_leaves() {
        let chosen = faces(&[3, 10, 20]);
        assert_eq!(
            after_cycle(&chosen, Some(10), Some(11), true),
            faces(&[3, 11, 20])
        );
        assert_eq!(
            after_cycle(&chosen, Some(10), Some(11), false),
            faces(&[11])
        );
        // No face under the click leaves the others (or nothing) chosen.
        assert_eq!(after_cycle(&chosen, Some(10), None, true), faces(&[3, 20]));
        assert!(after_cycle(&chosen, Some(10), None, false).is_empty());
    }

    #[test]
    fn delete_in_corner_mode_takes_the_faces_whose_corners_are_all_picked() {
        // Face 0: a quad on points 0..4; face 1: a quad on 2,3,4,5 (shares two points with 0);
        // face 2: a marker on point 6; face 3: a marker on 7.
        let faces: [&[u32]; 4] = [&[0, 1, 2, 3], &[2, 3, 4, 5], &[6], &[7]];
        let users = |p: u32| -> Vec<u32> {
            (0..4u32)
                .filter(|&f| faces[f as usize].contains(&p))
                .collect()
        };
        let corners_of = |f: u32| faces[f as usize].to_vec();
        let named = |picked: &[u32]| -> Vec<u32> {
            faces_with_all_corners(picked, users, corners_of)
                .into_iter()
                .collect()
        };
        // Only some corners of the quads: they stay; a picked marker goes.
        assert_eq!(named(&[0, 1, 2]), Vec::<u32>::new());
        assert_eq!(named(&[2, 3]), Vec::<u32>::new());
        assert_eq!(named(&[6]), vec![2]);
        // All four corners of face 0 take it, not face 1 beside it.
        assert_eq!(named(&[0, 1, 2, 3]), vec![0]);
        // Both quads and a marker, in any order.
        assert_eq!(named(&[7, 5, 4, 3, 2, 1, 0]), vec![0, 1, 3]);
        // Nothing picked, nothing named; a face with no corner is never named.
        assert_eq!(named(&[]), Vec::<u32>::new());
        let none = faces_with_all_corners(&[0], |_| vec![9], |_| Vec::new());
        assert!(none.is_empty());
    }
}
