//! The move handle's geometry: three axes at a place, which one the mouse grabs, and how far the
//! mouse has dragged along it. Places are in the course's units (1.0 is 65536 in the file's numbers).

use super::image::{Point, UNIT};
use super::pick::Ray;

/// One of the three axes; y is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// The axis's number in a place (0, 1, 2).
    pub fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y (up)",
            Axis::Z => "z",
        }
    }
}

/// The distance, on a flat screen, from `at` to the segment `a` .. `b`.
pub fn distance_to_segment(at: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let length2 = ab[0] * ab[0] + ab[1] * ab[1];
    let along = if length2 > 0.0 {
        (((at[0] - a[0]) * ab[0] + (at[1] - a[1]) * ab[1]) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let nearest = [a[0] + ab[0] * along, a[1] + ab[1] * along];
    ((at[0] - nearest[0]).powi(2) + (at[1] - nearest[1]).powi(2)).sqrt()
}

/// The axis whose segment on the screen (from the handle's `origin` to the axis's end) the mouse is
/// within `radius` pixels of, the nearest if several.
pub fn grabbed(
    origin: [f64; 2],
    ends: [[f64; 2]; 3],
    mouse: [f64; 2],
    radius: f64,
) -> Option<Axis> {
    Axis::ALL
        .into_iter()
        .map(|axis| (axis, distance_to_segment(mouse, origin, ends[axis.index()])))
        .filter(|&(_, d)| d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(axis, _)| axis)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Where along the axis line through `origin` the line of sight comes nearest to it, in units from
/// `origin`; `None` where the two are (nearly) parallel, which is the axis pointing at the eye.
pub fn along_axis(ray: &Ray, origin: [f64; 3], axis: Axis) -> Option<f64> {
    let mut d1 = [0.0; 3];
    d1[axis.index()] = 1.0;
    let d2 = ray.direction;
    let w = sub(origin, ray.origin);
    let (a, b, c) = (dot(d1, d1), dot(d1, d2), dot(d2, d2));
    let (d, e) = (dot(d1, w), dot(d2, w));
    let denominator = a * c - b * b;
    (denominator.abs() > 1e-6 * a * c).then(|| (b * e - c * d) / denominator)
}

/// `value` rounded to a multiple of `step` (unchanged for a step that is not above 0).
pub fn snap(value: f64, step: f64) -> f64 {
    if step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

/// A length in units as the file's whole numbers.
pub fn to_fixed(units: f64) -> i32 {
    (units * f64::from(UNIT))
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// Where the ray meets the plane through `origin` with the normal `normal` (units), if it does, in front
/// of the ray's start.
pub fn on_plane(ray: &Ray, origin: [f64; 3], normal: [f64; 3]) -> Option<[f64; 3]> {
    let across = dot(ray.direction, normal);
    if across.abs() < 1e-9 {
        return None;
    }
    let along = dot(sub(origin, ray.origin), normal) / across;
    (along > 0.0).then(|| std::array::from_fn(|k| ray.origin[k] + ray.direction[k] * along))
}

/// The least depth ahead of the view, in units, of the plane a grab follows the mouse on.
pub const LEAST_GRAB_DEPTH: f64 = 2.0;

/// The place the plane a grab moves on goes through (its normal is the way the view looks,
/// `normal`): the selection's middle `centre` while it lies ahead of `eye` (the mouse's line of
/// sight starts there), else a place as far ahead of the eye as the middle is behind it (at least
/// `LEAST_GRAB_DEPTH`). So a selection behind the view, or beside it, is moved by the mouse's motion
/// on a plane in front, as far for a pixel as if it stood there.
pub fn grab_plane(eye: [f64; 3], normal: [f64; 3], centre: [f64; 3]) -> [f64; 3] {
    let depth = dot(sub(centre, eye), normal);
    if depth >= LEAST_GRAB_DEPTH {
        return centre;
    }
    let ahead = depth.abs().max(LEAST_GRAB_DEPTH);
    std::array::from_fn(|k| eye[k] + normal[k] * ahead)
}

/// How far a grab has moved what it holds, from the place the mouse met the plane when it began
/// (`start`) to the place it meets it now (`hit`): all three ways, or only along `lock`.
pub fn grab_offset(start: [f64; 3], hit: [f64; 3], lock: Option<Axis>) -> [f64; 3] {
    std::array::from_fn(|k| match lock {
        Some(axis) if axis.index() != k => 0.0,
        _ => hit[k] - start[k],
    })
}

/// The way a place moves for `amount` units along `axis`.
pub fn delta(axis: Axis, amount: f64) -> Point {
    let mut d = [0; 3];
    d[axis.index()] = to_fixed(amount);
    d
}

/// The way a selection whose centre is `centre` moves when the centre's `axis` is set to `typed`
/// units: the panel's coordinates edited in place.
pub fn move_to(centre: Point, axis: Axis, typed: f64) -> Point {
    let mut d = [0; 3];
    d[axis.index()] = to_fixed(typed).saturating_sub(centre[axis.index()]);
    d
}

/// A place in units.
pub fn in_units(p: Point) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

/// The middle of some places (their bounding box's centre, so that the handle sits where the
/// selection is), in the file's numbers; `None` for none.
pub fn centre(places: &[Point]) -> Option<Point> {
    let first = places.first()?;
    let (mut low, mut high) = (*first, *first);
    for p in places {
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    Some(std::array::from_fn(|k| {
        ((i64::from(low[k]) + i64::from(high[k])) / 2) as i32
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_selection_behind_the_view_is_grabbed_on_a_plane_ahead() {
        use super::{LEAST_GRAB_DEPTH, Ray, grab_plane, on_plane};
        let eye = [0.0, 0.0, 0.0];
        let ahead = [0.0, 0.0, 1.0];
        // Ahead: its own middle.
        assert_eq!(grab_plane(eye, ahead, [1.0, 2.0, 30.0]), [1.0, 2.0, 30.0]);
        // Behind: as far ahead as it is behind, and a mouse ray from the eye meets that plane.
        let plane = grab_plane(eye, ahead, [5.0, 0.0, -12.0]);
        assert_eq!(plane, [0.0, 0.0, 12.0]);
        let ray = Ray {
            origin: eye,
            direction: [0.1, 0.0, 1.0],
        };
        assert!(on_plane(&ray, plane, ahead).is_some());
        // Beside the eye: at the least depth.
        assert_eq!(
            grab_plane(eye, ahead, [3.0, 0.0, 0.5]),
            [0.0, 0.0, LEAST_GRAB_DEPTH]
        );
    }

    #[test]
    fn typing_a_coordinate_moves_the_selection_along_that_axis_only() {
        use super::{Axis, to_fixed};
        let centre = [to_fixed(10.0), to_fixed(2.0), to_fixed(-4.0)];
        assert_eq!(super::move_to(centre, Axis::Y, 5.5), [0, to_fixed(3.5), 0]);
        assert_eq!(
            super::move_to(centre, Axis::X, 10.0),
            [0, 0, 0],
            "the same value moves nothing"
        );
    }

    #[test]
    fn a_ray_meets_the_plane_it_faces() {
        let ray = Ray {
            origin: [0.0, 0.0, 0.0],
            direction: [0.0, 0.0, 2.0],
        };
        assert_eq!(
            super::on_plane(&ray, [5.0, 5.0, 10.0], [0.0, 0.0, 1.0]),
            Some([0.0, 0.0, 10.0])
        );
        // Behind the ray, or along the plane.
        assert_eq!(
            super::on_plane(&ray, [0.0, 0.0, -3.0], [0.0, 0.0, 1.0]),
            None
        );
        assert_eq!(
            super::on_plane(&ray, [0.0, 0.0, 3.0], [1.0, 0.0, 0.0]),
            None
        );
    }

    #[test]
    fn a_grab_follows_the_mouse_or_only_along_its_lock() {
        let (start, hit) = ([1.0, 2.0, 3.0], [4.0, 6.0, 9.0]);
        assert_eq!(super::grab_offset(start, hit, None), [3.0, 4.0, 6.0]);
        assert_eq!(
            super::grab_offset(start, hit, Some(Axis::Y)),
            [0.0, 4.0, 0.0]
        );
        assert_eq!(
            super::grab_offset(start, hit, Some(Axis::Z)),
            [0.0, 0.0, 6.0]
        );
    }

    use super::*;

    #[test]
    fn the_nearest_axis_within_the_radius_is_grabbed() {
        let origin = [100.0, 100.0];
        let ends = [[160.0, 100.0], [100.0, 40.0], [130.0, 130.0]];
        assert_eq!(grabbed(origin, ends, [140.0, 102.0], 6.0), Some(Axis::X));
        assert_eq!(grabbed(origin, ends, [101.0, 60.0], 6.0), Some(Axis::Y));
        assert_eq!(grabbed(origin, ends, [120.0, 121.0], 6.0), Some(Axis::Z));
        assert_eq!(grabbed(origin, ends, [200.0, 200.0], 6.0), None);
        // Past an end is not on the axis.
        assert_eq!(grabbed(origin, ends, [180.0, 100.0], 6.0), None);
    }

    #[test]
    fn dragging_along_an_axis_follows_the_line_of_sight() {
        // The eye 10 units up the z axis looking at the origin: sight lines through (t, 0, 0).
        let through = |x: f64| Ray {
            origin: [0.0, 0.0, 10.0],
            direction: [x, 0.0, -10.0],
        };
        let at_origin = along_axis(&through(0.0), [0.0; 3], Axis::X).unwrap();
        let at_three = along_axis(&through(3.0), [0.0; 3], Axis::X).unwrap();
        assert!(at_origin.abs() < 1e-9);
        assert!((at_three - 3.0).abs() < 1e-9, "{at_three}");
        // From another origin the amount is from there.
        let from_two = along_axis(&through(3.0), [2.0, 0.0, 0.0], Axis::X).unwrap();
        assert!((from_two - 1.0).abs() < 1e-9);
        // A sight line along the axis cannot say.
        let along = Ray {
            origin: [-5.0, 0.0, 0.0],
            direction: [1.0, 0.0, 0.0],
        };
        assert_eq!(along_axis(&along, [0.0; 3], Axis::X), None);
    }

    #[test]
    fn amounts_snap_and_become_whole_numbers() {
        assert_eq!(snap(1.37, 0.25), 1.25);
        assert_eq!(snap(-0.9, 0.5), -1.0);
        assert_eq!(snap(1.37, 0.0), 1.37);
        assert_eq!(to_fixed(1.5), 98_304);
        assert_eq!(to_fixed(-0.25), -16_384);
        assert_eq!(to_fixed(1e12), i32::MAX);
        assert_eq!(delta(Axis::Y, 2.0), [0, 2 * UNIT, 0]);
        assert_eq!(in_units([UNIT, -UNIT / 2, 0]), [1.0, -0.5, 0.0]);
    }

    #[test]
    fn the_centre_is_the_middle_of_the_box() {
        assert_eq!(centre(&[]), None);
        assert_eq!(
            centre(&[[0, 10, 4], [10, 20, 8], [2, 30, 6]]),
            Some([5, 20, 6])
        );
        assert_eq!(
            centre(&[[i32::MAX, 0, 0], [i32::MAX, 0, 0]]),
            Some([i32::MAX, 0, 0])
        );
    }
}
