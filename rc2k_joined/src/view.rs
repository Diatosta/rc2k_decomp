//! The view of the scene as the frame drew it, and picking in it: a point of the course on the
//! screen, the line of sight through a place on the screen, and which faces that line meets. The
//! join editor (the debug window's Joins tab) picks faces with them.
//!
//! The view is the frame's own: its matrix (a point's place in whole 16.16 numbers, times the
//! matrix's three columns, plus its fourth), its scale and its centre in the screen's own pixels.
//! A drawn face is two triangles (corners 0, 1, 2 and 3, 2, 1, or one where it is a triangle), met
//! from either side.

use super::course::{CourseImage, FaceBytes, Point, UNIT, is_geometry};
use super::inspect::face_corners;

/// The nearest a point may be before the eye (in whole 16.16 numbers) to be on the screen.
pub const NEAREST: f64 = 4096.0;

/// A line of sight: where it starts and which way it goes, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: [f64; 3],
    /// Not necessarily of length 1.
    pub direction: [f64; 3],
}

/// Where the ray meets the plane through `point` with the normal `normal`; `None` for a ray along
/// the plane.
pub fn plane_hit(ray: &Ray, point: [f64; 3], normal: [f64; 3]) -> Option<[f64; 3]> {
    let along = dot(ray.direction, normal);
    if along.abs() < 1e-9 {
        return None;
    }
    let t = dot(sub(point, ray.origin), normal) / along;
    Some(std::array::from_fn(|k| {
        ray.origin[k] + ray.direction[k] * t
    }))
}

/// Where along the line through `point` in the direction `axis` (of length 1) the ray passes
/// nearest to it, in metres from `point`; `None` for a ray along the line.
pub fn axis_param(ray: &Ray, point: [f64; 3], axis: [f64; 3]) -> Option<f64> {
    let w = sub(point, ray.origin);
    let (b, c) = (dot(axis, ray.direction), dot(ray.direction, ray.direction));
    let (d, e) = (dot(axis, w), dot(ray.direction, w));
    let denom = c - b * b;
    (denom.abs() > 1e-9).then(|| (b * e - c * d) / denom)
}

/// A face the ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub face: usize,
    /// How many lengths of the ray's direction from its origin.
    pub distance: f64,
}

/// A view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    /// The matrix in the frame's layout: element `4 * column + row` of the 3x3 part, the fourth
    /// four the translation.
    matrix: [f64; 16],
    scale: f64,
    centre: [f64; 2],
}

impl Projection {
    pub fn new(matrix: [f32; 16], scale: f32, centre: [f32; 2]) -> Self {
        Self {
            matrix: matrix.map(f64::from),
            scale: f64::from(scale),
            centre: centre.map(f64::from),
        }
    }

    /// The point turned into the eye's place: x right, y up, z ahead.
    fn eye(&self, p: [f64; 3]) -> [f64; 3] {
        let m = &self.matrix;
        std::array::from_fn(|n| m[n] * p[0] + m[n + 4] * p[1] + m[n + 8] * p[2] + m[n + 12])
    }

    /// Where a point of the course (whole 16.16 numbers) is on the screen, if it is ahead.
    pub fn project(&self, p: Point) -> Option<[f64; 2]> {
        let [x, y, z] = self.eye(p.map(f64::from));
        (z >= NEAREST).then(|| {
            let s = self.scale / z;
            [self.centre[0] + x * s, self.centre[1] - y * s]
        })
    }

    /// Where a point given in metres is on the screen, if it is ahead.
    pub fn project_metres(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        let units = f64::from(UNIT);
        let [x, y, z] = self.eye(p.map(|v| v * units));
        (z >= NEAREST).then(|| {
            let s = self.scale / z;
            [self.centre[0] + x * s, self.centre[1] - y * s]
        })
    }

    /// The screen's place of a point in the eye's place, which is ahead.
    fn screen(&self, eye: [f64; 3]) -> [f64; 2] {
        let s = self.scale / eye[2];
        [self.centre[0] + eye[0] * s, self.centre[1] - eye[1] * s]
    }

    /// The point of the line from `a` to `b` (in the eye's place) that is on the near plane.
    fn on_near_plane(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        let t = (NEAREST - a[2]) / (b[2] - a[2]);
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
    }

    /// Where the line between two points given in metres is on the screen: the part of it that is
    /// ahead, cut at the near plane; `None` when none of it is.
    pub fn project_segment(&self, a: [f64; 3], b: [f64; 3]) -> Option<([f64; 2], [f64; 2])> {
        let units = f64::from(UNIT);
        let (ea, eb) = (
            self.eye(a.map(|v| v * units)),
            self.eye(b.map(|v| v * units)),
        );
        let (near_a, near_b) = (ea[2] >= NEAREST, eb[2] >= NEAREST);
        match (near_a, near_b) {
            (true, true) => Some((self.screen(ea), self.screen(eb))),
            (true, false) => Some((self.screen(ea), self.screen(Self::on_near_plane(ea, eb)))),
            (false, true) => Some((self.screen(Self::on_near_plane(eb, ea)), self.screen(eb))),
            (false, false) => None,
        }
    }

    /// Where a flat polygon given in metres (round its outline) is on the screen: the part of it
    /// that is ahead, cut at the near plane; empty when none of it is.
    pub fn project_polygon(&self, ring: &[[f64; 3]]) -> Vec<[f64; 2]> {
        let units = f64::from(UNIT);
        let eyes: Vec<[f64; 3]> = ring
            .iter()
            .map(|p| self.eye(p.map(|v| v * units)))
            .collect();
        let mut out = Vec::with_capacity(eyes.len() + 1);
        for (k, &here) in eyes.iter().enumerate() {
            let before = eyes[(k + eyes.len() - 1) % eyes.len()];
            let (here_in, before_in) = (here[2] >= NEAREST, before[2] >= NEAREST);
            if here_in != before_in {
                out.push(self.screen(Self::on_near_plane(before, here)));
            }
            if here_in {
                out.push(self.screen(here));
            }
        }
        out
    }

    /// The line of sight through a place on the screen, in metres; `None` for a view whose matrix
    /// cannot be turned back.
    pub fn ray(&self, at: [f64; 2]) -> Option<Ray> {
        let m = &self.matrix;
        // Rows of the 3x3 part: eye = A p + t.
        let a = [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]];
        let inverse = invert(a)?;
        let apply = |v: [f64; 3]| -> [f64; 3] {
            std::array::from_fn(|r| {
                inverse[r][0] * v[0] + inverse[r][1] * v[1] + inverse[r][2] * v[2]
            })
        };
        let origin = apply([-m[12], -m[13], -m[14]]);
        let toward = [
            (at[0] - self.centre[0]) / self.scale,
            -(at[1] - self.centre[1]) / self.scale,
            1.0,
        ];
        let direction = apply(toward);
        let units = f64::from(UNIT);
        Some(Ray {
            origin: origin.map(|v| v / units),
            direction: direction.map(|v| v / units),
        })
    }
}

fn invert(a: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let c = |r: usize, s: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (s1, s2) = ((s + 1) % 3, (s + 2) % 3);
        a[r1][s1] * a[r2][s2] - a[r1][s2] * a[r2][s1]
    };
    let det = a[0][0] * c(0, 0) + a[0][1] * c(0, 1) + a[0][2] * c(0, 2);
    if det.abs() < 1e-30 {
        return None;
    }
    // The inverse is the cofactors' transpose over the determinant.
    Some(std::array::from_fn(|r| {
        std::array::from_fn(|s| c(s, r) / det)
    }))
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How far along the ray the triangle is met (Moller-Trumbore, both sides), if it is.
fn triangle(ray: &Ray, a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<f64> {
    const EPSILON: f64 = 1e-12;
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(ray.direction, e2);
    let det = dot(e1, p);
    if det.abs() < EPSILON {
        return None;
    }
    let inverse = 1.0 / det;
    let t = sub(ray.origin, a);
    let u = dot(t, p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(t, e1);
    let v = dot(ray.direction, q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = dot(e2, q) * inverse;
    (distance > 0.0).then_some(distance)
}

/// How far along the ray a face is met (geometry only: markers are never hit).
pub fn hit_face(image: &CourseImage, face: &FaceBytes, ray: &Ray) -> Option<f64> {
    if !is_geometry(face) {
        return None;
    }
    let c = face_corners(image, face);
    let first = (c.len() >= 3)
        .then(|| triangle(ray, c[0], c[1], c[2]))
        .flatten();
    let second = (c.len() == 4)
        .then(|| triangle(ray, c[3], c[2], c[1]))
        .flatten();
    match (first, second) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The faces the ray meets and `wanted` is true of, nearest first.
pub fn pick(image: &CourseImage, ray: &Ray, wanted: impl Fn(usize) -> bool) -> Vec<Hit> {
    let mut hits: Vec<Hit> = image
        .faces
        .iter()
        .enumerate()
        .filter(|(n, _)| wanted(*n))
        .filter_map(|(n, face)| {
            hit_face(image, face, ray).map(|distance| Hit { face: n, distance })
        })
        .collect();
    hits.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.face.cmp(&b.face)));
    hits
}

/// The face of `among` the ray meets first, if any.
pub fn nearest_among(image: &CourseImage, among: &[usize], ray: &Ray) -> Option<Hit> {
    among
        .iter()
        .filter_map(|&n| {
            let distance = hit_face(image, image.faces.get(n)?, ray)?;
            Some(Hit { face: n, distance })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance).then(a.face.cmp(&b.face)))
}

#[cfg(test)]
mod tests {
    use super::super::course::tests::straight;
    use super::*;
    use crate::portable::sin_cos;

    /// A view from (100, 50, -200) metres looking along +z, turned about y by `turn` radians.
    fn looking(turn: f64) -> Projection {
        let (sin, cos) = sin_cos(turn);
        // Rotation about y on the eye's x and z: x' = cos x - sin z, z' = sin x + cos z.
        let mut m = [0f32; 16];
        m[0] = cos as f32;
        m[8] = -sin as f32;
        m[5] = 1.0;
        m[2] = sin as f32;
        m[10] = cos as f32;
        let eye = [100.0 * 65536.0, 50.0 * 65536.0, -200.0 * 65536.0];
        let fixed = m;
        let t = |r: usize| -> f64 {
            -(f64::from(fixed[r]) * eye[0]
                + f64::from(fixed[r + 4]) * eye[1]
                + f64::from(fixed[r + 8]) * eye[2])
        };
        m[12] = t(0) as f32;
        m[13] = t(1) as f32;
        m[14] = t(2) as f32;
        Projection::new(m, 400.0, [400.0, 300.0])
    }

    #[test]
    fn a_point_straight_ahead_is_in_the_centre_and_behind_is_nowhere() {
        let view = looking(0.0);
        let ahead = [100 * 65536, 50 * 65536, 100 * 65536];
        let at = view.project(ahead).unwrap();
        assert!((at[0] - 400.0).abs() < 0.5 && (at[1] - 300.0).abs() < 0.5);
        assert!(
            view.project([100 * 65536, 50 * 65536, -300 * 65536])
                .is_none()
        );
        let by_metres = view.project_metres([100.0, 50.0, 100.0]).unwrap();
        assert!((by_metres[0] - at[0]).abs() < 1e-9 && (by_metres[1] - at[1]).abs() < 1e-9);
    }

    #[test]
    fn a_line_and_a_polygon_reaching_behind_the_eye_are_cut_at_the_near_plane() {
        let view = looking(0.0);
        // The eye is at z = -200 m; the near plane is a little ahead of it.
        let ahead = [100.0, 50.0, 100.0];
        let behind = [100.0, 50.0, -400.0];
        let (from, to) = view.project_segment(ahead, behind).unwrap();
        assert!((from[0] - 400.0).abs() < 1e-6 && (from[1] - 300.0).abs() < 1e-6);
        // The cut end is on the screen, in line with the first (it is straight ahead).
        assert!((to[0] - 400.0).abs() < 1e-6 && to[1].is_finite());
        assert!(
            view.project_segment(behind, [100.0, 50.0, -300.0])
                .is_none()
        );
        let both = view.project_segment(ahead, [110.0, 50.0, 90.0]).unwrap();
        assert_eq!(view.project_metres(ahead).unwrap(), both.0);
        // A square with one corner behind the eye keeps its other three and gains two where the
        // edges cross the near plane; one wholly behind gives nothing.
        let square = [
            [90.0, 50.0, 100.0],
            [110.0, 50.0, 100.0],
            [110.0, 50.0, 90.0],
            [90.0, 50.0, -400.0],
        ];
        assert!(
            square
                .iter()
                .filter(|c| view.project_metres(**c).is_none())
                .count()
                == 1
        );
        assert_eq!(view.project_polygon(&square).len(), 5);
        assert!(
            view.project_polygon(&square.map(|c| [c[0], c[1], -400.0]))
                .is_empty()
        );
        let whole = view.project_polygon(&square[..3]);
        assert_eq!(whole.len(), 3);
    }

    #[test]
    fn the_ray_through_a_projected_point_passes_through_it() {
        for turn in [0.0, 0.7, -1.9] {
            let view = looking(turn);
            let (s, c) = sin_cos(turn);
            let target = [
                100.0 + 7.0 * c + 60.0 * s,
                47.0,
                -200.0 - 7.0 * s + 60.0 * c,
            ];
            let at = view.project_metres(target).unwrap();
            let ray = view.ray(at).unwrap();
            let to = sub(target, ray.origin);
            let d = ray.direction;
            let along = dot(to, d) / dot(d, d);
            let off: [f64; 3] = std::array::from_fn(|k| to[k] - d[k] * along);
            assert!(dot(off, off).sqrt() < 0.2, "turn {turn}");
            assert!(along > 0.0);
        }
    }

    #[test]
    fn a_grab_follows_the_ray_on_a_plane_and_along_an_axis() {
        let ray = |x: f64| Ray {
            origin: [x, 10.0, 0.0],
            direction: [0.0, -1.0, 2.0],
        };
        // The plane z = 20 facing the eye along z: the ray from (x, 10, 0) meets it at y = -10.
        let at = plane_hit(&ray(3.0), [0.0, 0.0, 20.0], [0.0, 0.0, 1.0]).unwrap();
        assert!((at[0] - 3.0).abs() < 1e-9 && at[1].abs() < 1e-9);
        assert!((at[2] - 20.0).abs() < 1e-9);
        assert!(plane_hit(&ray(0.0), [0.0; 3], [0.0, 1.0, 0.0]).is_some());
        let flat = Ray {
            origin: [0.0, 5.0, 0.0],
            direction: [1.0, 0.0, 0.0],
        };
        assert!(plane_hit(&flat, [0.0; 3], [0.0, 1.0, 0.0]).is_none());
        // Along the x axis through the origin, a ray down from x = 7 passes nearest at 7.
        let down = Ray {
            origin: [7.0, 10.0, 0.0],
            direction: [0.0, -1.0, 0.0],
        };
        let s = axis_param(&down, [0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        assert!((s - 7.0).abs() < 1e-9);
        // A ray along the axis has no nearest point.
        assert!(axis_param(&flat, [0.0, 5.0, 0.0], [1.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn a_ray_down_meets_the_quad_under_it_and_the_nearest_comes_first() {
        let image = straight(6, 0, 0);
        let down = |x: f64, z: f64| Ray {
            origin: [x, 80.0, z],
            direction: [0.0, -1.0, 0.0],
        };
        let hits = pick(&image, &down(20.0, 1.0), |_| true);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].face, 2);
        assert!((hits[0].distance - 30.0).abs() < 1e-9);
        assert!(pick(&image, &down(20.0, 9.0), |_| true).is_empty());
        // Markers are never hit, and the filter is asked.
        assert!(pick(&image, &down(20.0, 1.0), |n| n != 2).is_empty());
    }
}
