//! Where the New face tool puts a corner clicked over empty space (a hole, the sky): on a corner or
//! an edge of the course a few pixels from the line of sight when there is one, else on the plane
//! of the corners already picked (three or more), else on the level of the last one. The editor
//! shows the place before the click.

use super::EditError;
use super::image::{CourseImage, Point, UNIT, is_drawn};
use super::pick::{Ray, units};

/// The farthest along the line of sight, in units, a corner over empty space is put.
pub const MOST_FREE: f64 = 2000.0;

/// How far from the line of sight, in units, a corner or an edge is near enough to take the click:
/// `at_eye` at the eye and `per_distance` more for each unit along the line (the reach of a few
/// pixels: in a perspective view it grows with the distance, in an orthographic one it stands).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub at_eye: f64,
    pub per_distance: f64,
}

/// Where a corner over empty space lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// On a point of the course (a corner of a face near the line of sight).
    Point(u32),
    /// On an edge of a face near the line of sight: a new point there.
    Edge(Point),
    /// On the plane of the corners picked, or the level of the last one: a new point there.
    Plane(Point),
}

impl Landing {
    /// The place it lands at (`image` gives a point's).
    pub fn place(&self, image: &CourseImage) -> Option<Point> {
        match *self {
            Landing::Point(n) => image.points.get(n as usize).copied(),
            Landing::Edge(p) | Landing::Plane(p) => Some(p),
        }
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

fn place_of(v: [f64; 3]) -> Point {
    v.map(|c| (c * f64::from(UNIT)).round() as i32)
}

/// The line of sight with a direction of length 1 (`None`: it has none).
fn unit_ray(ray: &Ray) -> Option<([f64; 3], [f64; 3])> {
    let length = dot(ray.direction, ray.direction).sqrt();
    (length > 0.0 && length.is_finite()).then(|| (ray.origin, ray.direction.map(|v| v / length)))
}

/// How far along the line of sight (`o`, `d` of length 1) the place `p` is, and how far off it.
fn off_line(o: [f64; 3], d: [f64; 3], p: [f64; 3]) -> (f64, f64) {
    let rel = sub(p, o);
    let t = dot(rel, d);
    let square = dot(rel, rel) - t * t;
    (t, square.max(0.0).sqrt())
}

/// The place on the segment `a`-`b` nearest the line of sight (`o`, `d` of length 1).
fn nearest_on_segment(o: [f64; 3], d: [f64; 3], a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    let e = sub(b, a);
    let w = sub(a, o);
    let (ee, ed) = (dot(e, e), dot(e, d));
    let denominator = ee - ed * ed;
    let s = if ee <= 0.0 {
        0.0
    } else if denominator <= 1e-12 * ee {
        // Along the line of sight: its nearer end.
        if dot(sub(a, o), d) <= dot(sub(b, o), d) {
            0.0
        } else {
            1.0
        }
    } else {
        ((dot(w, d) * ed - dot(w, e)) / denominator).clamp(0.0, 1.0)
    };
    [a[0] + e[0] * s, a[1] + e[1] * s, a[2] + e[2] * s]
}

/// Where a corner clicked along `ray` (no face under it) lands, with `corners` the places of the
/// corners picked so far: a corner of a face `usable` says may be snapped to, nearest the line of
/// sight within `reach`, else a place on such a face's edge, else the plane through the first
/// three corners picked (with fewer, or three in a line, the level of the last one). Refused: no
/// corner picked yet (the first is clicked on the course), or a line of sight that does not meet
/// the plane ahead within [`MOST_FREE`].
pub fn land(
    image: &CourseImage,
    ray: &Ray,
    corners: &[Point],
    reach: Reach,
    usable: &dyn Fn(u32) -> bool,
) -> Result<Landing, EditError> {
    let Some(last) = corners.last() else {
        return Err(EditError::new(
            "not picked: no face there; the first corner is clicked on the ground or a wall",
        ));
    };
    let (o, d) = unit_ray(ray).ok_or_else(|| EditError::new("not picked: no line of sight"))?;
    let within = |t: f64, off: f64| {
        t > 0.0 && t <= MOST_FREE && off <= reach.at_eye + reach.per_distance * t
    };
    // The nearest corner, then the nearest edge, by how far off the line they are for their
    // distance (a share of the reach).
    let mut corner: Option<(f64, u32)> = None;
    let mut edge: Option<(f64, [f64; 3])> = None;
    for (n, face) in image.faces.iter().enumerate() {
        if !is_drawn(face) || !usable(n as u32) {
            continue;
        }
        let numbers: Vec<u32> = image.corner_numbers_iter(face).collect();
        let places: Vec<[f64; 3]> = numbers
            .iter()
            .map(|&p| units(image.points[p as usize]))
            .collect();
        for (k, &p) in places.iter().enumerate() {
            let (t, off) = off_line(o, d, p);
            if within(t, off) {
                let share = off / (reach.at_eye + reach.per_distance * t).max(f64::MIN_POSITIVE);
                if corner.is_none_or(|(s, _)| share < s) {
                    corner = Some((share, numbers[k]));
                }
            }
        }
        if corner.is_some() {
            continue;
        }
        // The outline: 0, 1, 3, 2 for a quad.
        let ring: Vec<usize> = if places.len() == 4 {
            vec![0, 1, 3, 2]
        } else {
            (0..places.len()).collect()
        };
        for i in 0..ring.len() {
            let (a, b) = (places[ring[i]], places[ring[(i + 1) % ring.len()]]);
            let p = nearest_on_segment(o, d, a, b);
            let (t, off) = off_line(o, d, p);
            if within(t, off) {
                let share = off / (reach.at_eye + reach.per_distance * t).max(f64::MIN_POSITIVE);
                if edge.is_none_or(|(s, _)| share < s) {
                    edge = Some((share, p));
                }
            }
        }
    }
    if let Some((_, n)) = corner {
        return Ok(Landing::Point(n));
    }
    if let Some((_, p)) = edge {
        return Ok(Landing::Edge(place_of(p)));
    }
    let picked: Vec<[f64; 3]> = corners.iter().map(|&p| units(p)).collect();
    let level = [0.0, 1.0, 0.0];
    let normal = match picked.as_slice() {
        [a, b, c, ..] => {
            let n = cross(sub(*b, *a), sub(*c, *a));
            let length = dot(n, n).sqrt();
            // Three corners nearly in a line give no plane: the level is taken.
            let sides = dot(sub(*b, *a), sub(*b, *a)).sqrt() * dot(sub(*c, *a), sub(*c, *a)).sqrt();
            if length > 1e-6 * sides && length > 0.0 {
                n.map(|v| v / length)
            } else {
                level
            }
        }
        _ => level,
    };
    let at = if normal == level {
        units(*last)
    } else {
        picked[0]
    };
    let toward = dot(d, normal);
    if toward.abs() < 1e-9 {
        return Err(EditError::new(
            "not picked: the line of sight runs along the plane of the corners",
        ));
    }
    let t = dot(sub(at, o), normal) / toward;
    if !(t > 0.0 && t <= MOST_FREE) {
        return Err(EditError::new(format!(
            "not picked: the plane of the corners is not met ahead within {MOST_FREE} m"
        )));
    }
    Ok(Landing::Plane(place_of([
        o[0] + d[0] * t,
        o[1] + d[1] * t,
        o[2] + d[2] * t,
    ])))
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    const NONE: Reach = Reach {
        at_eye: 0.0,
        per_distance: 0.0,
    };

    /// A line of sight from (x, 100, z) straight down.
    fn down(x: f64, z: f64) -> Ray {
        Ray {
            origin: [x, 100.0, z],
            direction: [0.0, -1.0, 0.0],
        }
    }

    fn m(v: [f64; 3]) -> Point {
        place_of(v)
    }

    #[test]
    fn a_free_corner_lands_on_the_plane_of_three_corners_or_the_level_of_the_last() {
        let image = straight(0, 0, 0);
        // Three corners on a slope rising 1 in 10 along x.
        let picked = [
            m([0.0, 0.0, 0.0]),
            m([10.0, 1.0, 0.0]),
            m([10.0, 1.0, 10.0]),
        ];
        let got = land(&image, &down(20.0, 5.0), &picked, NONE, &|_| true).unwrap();
        assert_eq!(got, Landing::Plane(m([20.0, 2.0, 5.0])));
        // A line of sight at a slant meets it too, on the plane.
        let slant = Ray {
            origin: [0.0, 50.0, 0.0],
            direction: [1.0, -2.0, 0.5],
        };
        let Landing::Plane(p) = land(&image, &slant, &picked, NONE, &|_| true).unwrap() else {
            panic!("not on the plane");
        };
        let p = units(p);
        assert!((p[1] - p[0] / 10.0).abs() < 1e-4, "{p:?} off the plane");
        // Two corners: the level of the last.
        let two = &picked[..2];
        assert_eq!(
            land(&image, &down(3.0, 4.0), two, NONE, &|_| true).unwrap(),
            Landing::Plane(m([3.0, 1.0, 4.0]))
        );
        // Three in a line: the level of the last.
        let line = [m([0.0, 0.0, 0.0]), m([1.0, 0.0, 0.0]), m([2.0, 0.0, 0.0])];
        assert_eq!(
            land(&image, &down(3.0, 4.0), &line, NONE, &|_| true).unwrap(),
            Landing::Plane(m([3.0, 0.0, 4.0]))
        );
        // No corner yet, or a plane behind the eye: refused.
        assert!(land(&image, &down(3.0, 4.0), &[], NONE, &|_| true).is_err());
        let up = Ray {
            origin: [0.0, 100.0, 0.0],
            direction: [0.0, 1.0, 0.0],
        };
        assert!(land(&image, &up, two, NONE, &|_| true).is_err());
    }

    #[test]
    fn a_free_corner_snaps_to_a_corner_or_an_edge_near_the_line_of_sight() {
        // Three quads in a row along x, 8 units each, from z -4 to 4 at height 50.
        let image = straight(3, 0, 0);
        let picked = [m([0.0, 50.0, -20.0])];
        let reach = Reach {
            at_eye: 0.0,
            per_distance: 0.01,
        };
        // Half a unit beside the corner at (8, 50, 4), 50 units below the eye: within reach.
        let got = land(&image, &down(8.3, 4.3), &picked, reach, &|_| true).unwrap();
        let Landing::Point(n) = got else {
            panic!("{got:?}");
        };
        assert_eq!(image.points[n as usize], m([8.0, 50.0, 4.0]));
        // Beside the edge along z = 4, away from its corners: a new point on the edge.
        assert_eq!(
            land(&image, &down(12.0, 4.3), &picked, reach, &|_| true).unwrap(),
            Landing::Edge(m([12.0, 50.0, 4.0]))
        );
        // Out of reach of both: on the level of the last corner.
        assert_eq!(
            land(&image, &down(12.0, 9.0), &picked, reach, &|_| true).unwrap(),
            Landing::Plane(m([12.0, 50.0, 9.0]))
        );
        // Faces that may not be snapped to are passed by.
        assert_eq!(
            land(&image, &down(8.3, 4.3), &picked, reach, &|_| false).unwrap(),
            Landing::Plane(m([8.3, 50.0, 4.3]))
        );
    }
}
