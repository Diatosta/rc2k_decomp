//! Choosing by the picture: the box dragged over it (every corner or face inside it that can be
//! seen), how a box joins, adds to or takes from what is chosen, and the corners of several faces
//! that lie at one place. The stage editor's words and numbers are the same.

use super::course::CourseImage;
use super::view::{Ray, nearest_among};

/// Corners within this many metres of each other are at one place (a seam where faces meet keeps
/// a point of each face there).
pub const SAME_PLACE: f64 = 0.02;

/// The pixels the mouse must move with the button down for the press to be a box, not a click.
pub const DRAG_MIN: f64 = 4.0;

/// How far in front of a point, in metres, a face may be met by the line of sight to it and the
/// point still count as seen (the face the point is on is met at the point itself).
pub const SEEN_TOLERANCE: f64 = 0.05;

/// A box on the screen, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenBox {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl ScreenBox {
    /// The box with the two points as opposite corners, in either order.
    pub fn between(a: [f64; 2], b: [f64; 2]) -> Self {
        Self {
            min: [a[0].min(b[0]), a[1].min(b[1])],
            max: [a[0].max(b[0]), a[1].max(b[1])],
        }
    }

    pub fn contains(&self, at: [f64; 2]) -> bool {
        (0..2).all(|k| at[k] >= self.min[k] && at[k] <= self.max[k])
    }

    /// Whether the mouse moved too little between the corners for this to be more than a click.
    pub fn is_click(&self) -> bool {
        ((self.max[0] - self.min[0]).powi(2) + (self.max[1] - self.min[1]).powi(2)).sqrt()
            < DRAG_MIN
    }
}

/// How a box changes what is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxOp {
    /// What is in the box becomes the choice.
    Replace,
    /// Shift: what is in the box joins the choice.
    Add,
    /// Ctrl: what is in the box leaves the choice.
    Remove,
}

impl BoxOp {
    /// The operation the keys held ask for (Ctrl wins over Shift, as Blender's does).
    pub fn of_keys(shift: bool, ctrl: bool) -> Self {
        if ctrl {
            BoxOp::Remove
        } else if shift {
            BoxOp::Add
        } else {
            BoxOp::Replace
        }
    }

    /// A word for a message.
    pub fn word(self) -> &'static str {
        match self {
            BoxOp::Replace => "chosen",
            BoxOp::Add => "added",
            BoxOp::Remove => "taken away",
        }
    }
}

/// What is chosen after `found` in a box is applied to `current` as `op` says (the order of
/// `current` kept, new ones after it in the order found).
pub fn combine<K: Copy + PartialEq>(current: &[K], found: &[K], op: BoxOp) -> Vec<K> {
    combine_by(current, found, op, |a, b| a == b)
}

/// `combine`, with `same` saying whether two items are the same one (places of corners are, when
/// they lie at one place).
pub fn combine_by<K: Clone>(
    current: &[K],
    found: &[K],
    op: BoxOp,
    same: impl Fn(&K, &K) -> bool,
) -> Vec<K> {
    let dedup = |all: &[K]| {
        let mut out: Vec<K> = Vec::with_capacity(all.len());
        for k in all {
            if !out.iter().any(|o| same(o, k)) {
                out.push(k.clone());
            }
        }
        out
    };
    match op {
        BoxOp::Replace => dedup(found),
        BoxOp::Add => dedup(&[current, found].concat()),
        BoxOp::Remove => current
            .iter()
            .filter(|k| !found.iter().any(|f| same(f, k)))
            .cloned()
            .collect(),
    }
}

/// A thing that may be chosen by a box: a face or a place of corners, with where it is on the
/// screen (`None` behind the eye) and whether the line of sight to it is clear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate<K> {
    pub key: K,
    pub screen: Option<[f64; 2]>,
    pub seen: bool,
}

/// The keys of the candidates inside the box that are in front of the eye and seen, in the order
/// given.
pub fn box_pick<K: Copy>(area: &ScreenBox, candidates: &[Candidate<K>]) -> Vec<K> {
    candidates
        .iter()
        .filter(|c| c.seen && c.screen.is_some_and(|at| area.contains(at)))
        .map(|c| c.key)
        .collect()
}

/// Whether the point `target` is seen from `eye`: no face of `among` (the faces that may hide it)
/// is met on the way, but the faces the point lies on, which are met at the point itself.
pub fn seen_from(image: &CourseImage, among: &[usize], eye: [f64; 3], target: [f64; 3]) -> bool {
    let direction: [f64; 3] = std::array::from_fn(|k| target[k] - eye[k]);
    let length = direction.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length < 1e-9 {
        return true;
    }
    let ray = Ray {
        origin: eye,
        direction,
    };
    // The ray's own length reaches the target at 1.
    nearest_among(image, among, &ray)
        .is_none_or(|hit| hit.distance >= 1.0 - SEEN_TOLERANCE / length)
}

/// The indices of `points` within `SAME_PLACE` of `at`.
pub fn coincident(points: &[[f64; 3]], at: [f64; 3]) -> Vec<usize> {
    points
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            (0..3).map(|k| (p[k] - at[k]).powi(2)).sum::<f64>() <= SAME_PLACE * SAME_PLACE
        })
        .map(|(n, _)| n)
        .collect()
}

/// The places among `points`: groups of the indices of points at one place (`coincident`), each
/// point in one group, in the order of their first points.
pub fn places(points: &[[f64; 3]]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut taken = vec![false; points.len()];
    for first in 0..points.len() {
        if taken[first] {
            continue;
        }
        let mut group = vec![first];
        taken[first] = true;
        for n in coincident(points, points[first]) {
            if !taken[n] {
                taken[n] = true;
                group.push(n);
            }
        }
        groups.push(group);
    }
    groups
}

/// The middle of some points.
pub fn middle(points: &[[f64; 3]]) -> [f64; 3] {
    let n = points.len().max(1) as f64;
    std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / n)
}

#[cfg(test)]
mod tests {
    use super::super::course::{UNIT, tests::straight};
    use super::*;

    #[test]
    fn a_box_takes_what_is_inside_seen_and_ahead_of_the_eye() {
        let area = ScreenBox::between([100.0, 80.0], [20.0, 10.0]);
        assert_eq!(area.min, [20.0, 10.0]);
        let candidates = [
            Candidate {
                key: 1,
                screen: Some([50.0, 50.0]),
                seen: true,
            },
            Candidate {
                key: 2,
                screen: Some([50.0, 50.0]),
                seen: false,
            },
            Candidate {
                key: 3,
                screen: Some([150.0, 50.0]),
                seen: true,
            },
            Candidate {
                key: 4,
                screen: None,
                seen: true,
            },
            Candidate {
                key: 5,
                screen: Some([100.0, 10.0]),
                seen: true,
            },
        ];
        assert_eq!(box_pick(&area, &candidates), vec![1, 5]);
    }

    #[test]
    fn a_press_that_hardly_moved_is_a_click() {
        assert!(ScreenBox::between([10.0, 10.0], [12.0, 11.0]).is_click());
        assert!(!ScreenBox::between([10.0, 10.0], [30.0, 11.0]).is_click());
    }

    #[test]
    fn shift_adds_ctrl_takes_away_and_a_plain_box_replaces() {
        assert_eq!(BoxOp::of_keys(false, false), BoxOp::Replace);
        assert_eq!(BoxOp::of_keys(true, false), BoxOp::Add);
        assert_eq!(BoxOp::of_keys(true, true), BoxOp::Remove);
        let current = [1, 2, 3];
        assert_eq!(combine(&current, &[3, 4, 4], BoxOp::Replace), vec![3, 4]);
        assert_eq!(combine(&current, &[3, 4], BoxOp::Add), vec![1, 2, 3, 4]);
        assert_eq!(combine(&current, &[2, 9], BoxOp::Remove), vec![1, 3]);
        assert_eq!(combine(&current, &[], BoxOp::Replace), Vec::<i32>::new());
        // Items the caller calls the same are one: tens of the same place.
        let near = |a: &i32, b: &i32| a / 10 == b / 10;
        assert_eq!(
            combine_by(&[11, 25], &[13, 31], BoxOp::Add, near),
            vec![11, 25, 31]
        );
        assert_eq!(combine_by(&[11, 25], &[13], BoxOp::Remove, near), vec![25]);
    }

    #[test]
    fn corners_within_two_centimetres_are_one_place() {
        let points = [
            [0.0, 0.0, 0.0],
            [0.015, 0.0, 0.0],
            [0.03, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [5.0, 0.0, 0.01],
        ];
        assert_eq!(coincident(&points, points[0]), vec![0, 1]);
        assert_eq!(coincident(&points, points[2]), vec![1, 2]);
        assert_eq!(places(&points), vec![vec![0, 1], vec![2], vec![3, 4]]);
        let mid = middle(&[[0.0, 2.0, 4.0], [2.0, 4.0, 8.0]]);
        assert_eq!(mid, [1.0, 3.0, 6.0]);
    }

    #[test]
    fn a_face_in_front_hides_a_point_and_the_face_it_lies_on_does_not() {
        // Two ground quads (0, 1) side by side at y = 50; the quad `near` is a roof 10 m over the
        // first one.
        let mut image = straight(2, 0, 0);
        let on_ground = [4.0, 50.0, 0.0];
        let eye = [4.0, 60.0, 0.0];
        assert!(seen_from(&image, &[0, 1], eye, on_ground));
        let base = image.points.len() as u32;
        let roof = [[0, 55, -4], [0, 55, 4], [8, 55, -4], [8, 55, 4]];
        image
            .points
            .extend(roof.map(|[x, y, z]| [x * UNIT, y * UNIT, z * UNIT]));
        let mut face = image.faces[0];
        for k in 0..4 {
            super::super::course::set_dword(&mut face, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(face);
        let roof_at = image.faces.len() - 1;
        assert!(!seen_from(&image, &[0, 1, roof_at], eye, on_ground));
        // Not among the faces looked at: it does not hide.
        assert!(seen_from(&image, &[0, 1], eye, on_ground));
    }
}
