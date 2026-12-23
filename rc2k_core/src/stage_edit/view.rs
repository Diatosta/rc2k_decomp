//! The view of the scene as the frame drew it: a point of the course on the screen, and the line
//! of sight through a place on the screen. The view is the frame's own: its matrix (a point's
//! place in whole 16.16 numbers, times the matrix's three columns, plus its fourth), its scale
//! and its centre in the screen's own pixels.

use super::image::UNIT;
use super::pick::Ray;

/// The nearest a point may be before the eye (in whole 16.16 numbers) to be on the screen.
pub const NEAREST: f64 = 4096.0;

/// A view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    /// The matrix in the frame's layout: element `4 * column + row` of the 3x3 part, the fourth
    /// four the translation.
    matrix: [f64; 16],
    scale: f64,
    centre: [f64; 2],
    /// An orthographic view's divisor, in place of the depth (whole 16.16 numbers): the picture is
    /// then the eye's x and y over it, whatever the depth is.
    divisor: Option<f64>,
}

impl Projection {
    pub fn new(matrix: [f32; 16], scale: f32, centre: [f32; 2]) -> Self {
        Self {
            matrix: matrix.map(f64::from),
            scale: f64::from(scale),
            centre: centre.map(f64::from),
            divisor: None,
        }
    }

    /// The same view drawn orthographically: the scene divided the eye's x and y by `divisor`
    /// (0 or less: not orthographic; the frame's own figure).
    pub fn with_divisor(mut self, divisor: f32) -> Self {
        self.divisor = (divisor > 0.0).then_some(f64::from(divisor));
        self
    }

    /// Whether the view is orthographic.
    #[cfg(test)]
    pub fn is_orthographic(&self) -> bool {
        self.divisor.is_some()
    }

    /// What a length across the view is multiplied by to be pixels at an eye depth `z`.
    fn pixels_per_unit(&self, z: f64) -> f64 {
        self.scale / self.divisor.unwrap_or(z)
    }

    /// The point turned into the eye's place: x right, y up, z ahead.
    fn eye(&self, p: [f64; 3]) -> [f64; 3] {
        let m = &self.matrix;
        std::array::from_fn(|n| m[n] * p[0] + m[n + 4] * p[1] + m[n + 8] * p[2] + m[n + 12])
    }

    /// Where a point of the course (whole 16.16 numbers) is on the screen, if it is ahead.
    pub fn project(&self, p: [i32; 3]) -> Option<[f64; 2]> {
        self.project_units(p.map(f64::from))
    }

    /// Like `project`, for a place in 16.16 numbers that is not whole.
    pub fn project_units(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        let [x, y, z] = self.eye(p);
        (z >= NEAREST).then(|| {
            let s = self.pixels_per_unit(z);
            [self.centre[0] + x * s, self.centre[1] - y * s]
        })
    }

    /// The segment from `a` to `b` on the screen, with the part of it behind the near plane cut
    /// off (an outline stays drawn while the camera is close to it); `None` when all of it is
    /// behind.
    pub fn project_segment(&self, a: [i32; 3], b: [i32; 3]) -> Option<([f64; 2], [f64; 2])> {
        self.project_segment_units(a.map(f64::from), b.map(f64::from))
    }

    /// Like `project_segment`, for places in 16.16 numbers that are not whole.
    pub fn project_segment_units(&self, a: [f64; 3], b: [f64; 3]) -> Option<([f64; 2], [f64; 2])> {
        let (ea, eb) = (self.eye(a), self.eye(b));
        if ea[2] < NEAREST && eb[2] < NEAREST {
            return None;
        }
        // The end behind the plane is moved along the segment to where it meets the plane.
        let (ea, eb) = if ea[2] < NEAREST {
            (meet_plane(eb, ea), eb)
        } else if eb[2] < NEAREST {
            (ea, meet_plane(ea, eb))
        } else {
            (ea, eb)
        };
        Some((self.flatten(ea), self.flatten(eb)))
    }

    /// The polygon with these corners (16.16 numbers) on the screen, with what is behind the near
    /// plane cut off (not dropped: the polygon stays as far as the plane lets it). The corners of
    /// the result follow the polygon's order; empty when all of it is behind, or less than a
    /// triangle is left.
    pub fn project_polygon_units(&self, corners: &[[f64; 3]]) -> Vec<[f64; 2]> {
        let eye: Vec<[f64; 3]> = corners.iter().map(|&c| self.eye(c)).collect();
        let mut clipped: Vec<[f64; 3]> = Vec::with_capacity(eye.len() + 1);
        for (k, &here) in eye.iter().enumerate() {
            let before = eye[(k + eye.len() - 1) % eye.len()];
            let (here_in, before_in) = (here[2] >= NEAREST, before[2] >= NEAREST);
            if here_in != before_in {
                // The edge from the previous corner crosses the plane: the polygon gets a corner there.
                clipped.push(if here_in {
                    meet_plane(here, before)
                } else {
                    meet_plane(before, here)
                });
            }
            if here_in {
                clipped.push(here);
            }
        }
        if clipped.len() < 3 {
            return Vec::new();
        }
        clipped.into_iter().map(|e| self.flatten(e)).collect()
    }

    /// The polygon with these corners (16.16 numbers, each with a picture place) on the screen, cut
    /// at the near plane as `project_polygon_units` cuts it: each corner with its place on the
    /// screen, how far ahead of the eye it is (whole 16.16 numbers) and its picture place (the
    /// ones of the corners cut at the plane worked out along the edge, as the polygon is flat).
    /// Empty when less than a triangle is left.
    pub fn project_textured(&self, corners: &[([f64; 3], [f64; 2])]) -> Vec<Seen> {
        let eye: Vec<([f64; 3], [f64; 2])> =
            corners.iter().map(|&(c, uv)| (self.eye(c), uv)).collect();
        let mut clipped: Vec<([f64; 3], [f64; 2])> = Vec::with_capacity(eye.len() + 1);
        for (k, &here) in eye.iter().enumerate() {
            let before = eye[(k + eye.len() - 1) % eye.len()];
            let (here_in, before_in) = (here.0[2] >= NEAREST, before.0[2] >= NEAREST);
            if here_in != before_in {
                clipped.push(if here_in {
                    meet_plane_with(here, before)
                } else {
                    meet_plane_with(before, here)
                });
            }
            if here_in {
                clipped.push(here);
            }
        }
        if clipped.len() < 3 {
            return Vec::new();
        }
        clipped
            .into_iter()
            .map(|(e, uv)| Seen {
                at: self.flatten(e),
                depth: e[2],
                uv,
            })
            .collect()
    }

    /// An eye-space place (ahead of the plane) on the screen.
    fn flatten(&self, e: [f64; 3]) -> [f64; 2] {
        let s = self.pixels_per_unit(e[2]);
        [self.centre[0] + e[0] * s, self.centre[1] - e[1] * s]
    }

    /// The matrix, scale and centre as the frame has them.
    pub fn parts(&self) -> ([f32; 16], f32, [f32; 2]) {
        (
            self.matrix.map(|v| v as f32),
            self.scale as f32,
            self.centre.map(|v| v as f32),
        )
    }

    /// Like `project`, with the depth (how far ahead of the eye, in whole 16.16 numbers) as the
    /// third number.
    pub fn project_deep(&self, p: [i32; 3]) -> Option<[f64; 3]> {
        let [x, y, z] = self.eye(p.map(f64::from));
        (z >= NEAREST).then(|| {
            let s = self.pixels_per_unit(z);
            [self.centre[0] + x * s, self.centre[1] - y * s, z]
        })
    }

    /// How long, in the course's units, a line at the point `p` across the view is for it to be
    /// `pixels` long on the screen; `None` where the point is not ahead.
    pub fn units_for_pixels(&self, p: [i32; 3], pixels: f64) -> Option<f64> {
        let [_, _, z] = self.eye(p.map(f64::from));
        (z >= NEAREST).then(|| pixels / self.pixels_per_unit(z) / f64::from(UNIT))
    }

    /// The line of sight through a place on the screen, in the course's units; `None` for a view
    /// whose matrix cannot be turned back.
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
        let (origin, direction) = match self.divisor {
            // The eye's plane under the place, and the way the eye looks.
            Some(divisor) => {
                let across = [
                    (at[0] - self.centre[0]) * divisor / self.scale - m[12],
                    -(at[1] - self.centre[1]) * divisor / self.scale - m[13],
                    -m[14],
                ];
                (apply(across), apply([0.0, 0.0, 1.0]))
            }
            None => {
                let toward = [
                    (at[0] - self.centre[0]) / self.scale,
                    -(at[1] - self.centre[1]) / self.scale,
                    1.0,
                ];
                (apply([-m[12], -m[13], -m[14]]), apply(toward))
            }
        };
        let units = f64::from(UNIT);
        Some(Ray {
            origin: origin.map(|v| v / units),
            direction: direction.map(|v| v / units),
        })
    }
}

/// A corner of a polygon as the screen shows it (`Projection::project_textured`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// Its place on the screen, in the screen's pixels.
    pub at: [f64; 2],
    /// How far ahead of the eye it is, in whole 16.16 numbers.
    pub depth: f64,
    /// Its place on the picture: shares of the width and the height from the top left.
    pub uv: [f64; 2],
}

/// `meet_plane` for a corner with its picture place.
fn meet_plane_with(
    inside: ([f64; 3], [f64; 2]),
    outside: ([f64; 3], [f64; 2]),
) -> ([f64; 3], [f64; 2]) {
    let t = (NEAREST - inside.0[2]) / (outside.0[2] - inside.0[2]);
    (
        std::array::from_fn(|k| inside.0[k] + (outside.0[k] - inside.0[k]) * t),
        std::array::from_fn(|k| inside.1[k] + (outside.1[k] - inside.1[k]) * t),
    )
}

/// The place on the segment from `inside` (ahead of the near plane) to `outside` (behind it) where
/// the segment meets the plane.
fn meet_plane(inside: [f64; 3], outside: [f64; 3]) -> [f64; 3] {
    let t = (NEAREST - inside[2]) / (outside[2] - inside[2]);
    std::array::from_fn(|k| inside[k] + (outside[k] - inside[k]) * t)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A view from (100, 50, -200) units looking along +z, turned about y by `turn` radians.
    fn looking(turn: f64) -> Projection {
        let (sin, cos) = crate::math::portable::sin_cos(turn);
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
    fn a_segment_is_cut_at_the_near_plane_not_dropped() {
        let mut m = [0f32; 16];
        (m[0], m[5], m[10]) = (1.0, 1.0, 1.0);
        let view = Projection::new(m, 100.0, [50.0, 40.0]);
        let ahead = [8192, 0, 8192];
        // Both ends ahead: as `project` has them.
        let other = [0, 0, 16384];
        let (a, b) = view.project_segment(ahead, other).unwrap();
        assert_eq!(Some(a), view.project(ahead));
        assert_eq!(Some(b), view.project(other));
        // One end behind the eye: that end is where the segment meets the plane (halfway).
        let (a, b) = view.project_segment(ahead, [8192, 0, 0]).unwrap();
        assert_eq!(a, view.project(ahead).unwrap());
        assert_eq!(b, [50.0 + 2.0 * 100.0, 40.0]);
        // Both behind: nothing.
        assert!(view.project_segment([0, 0, 0], [0, 0, -5000]).is_none());
    }

    #[test]
    fn a_polygon_is_cut_at_the_near_plane_not_dropped() {
        let mut m = [0f32; 16];
        (m[0], m[5], m[10]) = (1.0, 1.0, 1.0);
        let view = Projection::new(m, 100.0, [50.0, 40.0]);
        let z = |units: f64| units * 65536.0;
        // A triangle wholly ahead keeps its three corners, in order.
        let ahead = [
            [0.0, 0.0, z(2.0)],
            [z(1.0), 0.0, z(2.0)],
            [0.0, z(1.0), z(2.0)],
        ];
        let flat = view.project_polygon_units(&ahead);
        assert_eq!(flat.len(), 3);
        assert_eq!(Some(flat[1]), view.project_units(ahead[1]));
        // One corner behind the eye: a quad is left (two corners, and two where the edges meet the plane).
        let cut = [
            [0.0, 0.0, z(2.0)],
            [z(1.0), 0.0, z(2.0)],
            [0.0, z(1.0), z(-2.0)],
        ];
        let flat = view.project_polygon_units(&cut);
        assert_eq!(flat.len(), 4, "{flat:?}");
        assert!(flat.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
        // Two corners behind: a triangle is left. All behind, or a line: nothing.
        let two = [
            [0.0, 0.0, z(2.0)],
            [z(1.0), 0.0, z(-2.0)],
            [0.0, z(1.0), z(-2.0)],
        ];
        assert_eq!(view.project_polygon_units(&two).len(), 3);
        let behind = [
            [0.0, 0.0, z(-1.0)],
            [z(1.0), 0.0, z(-1.0)],
            [0.0, z(1.0), z(-1.0)],
        ];
        assert!(view.project_polygon_units(&behind).is_empty());
        assert!(view.project_polygon_units(&[]).is_empty());
    }

    #[test]
    fn a_textured_polygon_keeps_its_picture_places_where_it_is_cut() {
        let mut m = [0f32; 16];
        (m[0], m[5], m[10]) = (1.0, 1.0, 1.0);
        let view = Projection::new(m, 100.0, [50.0, 40.0]);
        let z = |units: f64| units * 65536.0;
        // A quad, the left edge ahead at 8 units and the right edge at 8 units behind the eye.
        let quad = [
            ([0.0, z(1.0), z(8.0)], [0.0, 0.0]),
            ([z(16.0), z(1.0), z(-8.0)], [1.0, 0.0]),
            ([z(16.0), z(-1.0), z(-8.0)], [1.0, 1.0]),
            ([0.0, z(-1.0), z(8.0)], [0.0, 1.0]),
        ];
        let seen = view.project_textured(&quad);
        assert_eq!(seen.len(), 4);
        // The cut edges end where the plane is: a little under half way along the picture.
        let cut = seen.iter().filter(|s| (s.depth - NEAREST).abs() < 1e-6);
        assert_eq!(cut.clone().count(), 2);
        assert!(
            cut.clone().all(|s| s.uv[0] > 0.4 && s.uv[0] < 0.5),
            "{seen:?}"
        );
        // The corners kept are as they were.
        assert_eq!(seen[0].at, view.project_units(quad[0].0).unwrap());
        assert_eq!(seen[0].uv, [0.0, 0.0]);
        // Wholly behind: nothing.
        let behind = quad.map(|(mut c, uv)| {
            c[2] = z(-1.0);
            (c, uv)
        });
        assert!(view.project_textured(&behind).is_empty());
    }

    #[test]
    fn whole_and_fractional_places_project_alike() {
        let view = looking(0.3);
        let p = [120 * 65536, 40 * 65536, 30 * 65536];
        assert_eq!(view.project_units(p.map(f64::from)), view.project(p));
        let q = [0, 0, 0];
        assert_eq!(
            view.project_segment_units(p.map(f64::from), q.map(f64::from)),
            view.project_segment(p, q)
        );
    }

    #[test]
    fn a_point_straight_ahead_is_in_the_centre_and_behind_is_nowhere() {
        let view = looking(0.0);
        let ahead = [100 * 65536, 50 * 65536, 100 * 65536];
        let at = view.project(ahead).unwrap();
        assert!(
            (at[0] - 400.0).abs() < 0.5 && (at[1] - 300.0).abs() < 0.5,
            "{at:?}"
        );
        assert!(
            view.project([100 * 65536, 50 * 65536, -300 * 65536])
                .is_none()
        );
    }

    #[test]
    fn the_ray_through_a_projected_point_passes_through_it() {
        for turn in [0.0, 0.7, -1.9] {
            let view = looking(turn);
            // A point 60 units ahead of the eye and a little off to each side.
            let (s, c) = crate::math::portable::sin_cos(turn);
            let ahead = |right: f64, up: f64, far: f64| -> [i32; 3] {
                // eye axes in the world: right = (c, 0, -s)... inverse of the matrix above.
                let units = 65536.0;
                [
                    ((100.0 + right * c + far * s) * units) as i32,
                    ((50.0 + up) * units) as i32,
                    ((-200.0 - right * s + far * c) * units) as i32,
                ]
            };
            let p = ahead(7.0, -3.0, 60.0);
            let at = view.project(p).unwrap();
            let ray = view.ray(at).unwrap();
            let target = p.map(|v| f64::from(v) / 65536.0);
            // The ray's point nearest the target is the target.
            let to: [f64; 3] = std::array::from_fn(|k| target[k] - ray.origin[k]);
            let d = ray.direction;
            let along = (to[0] * d[0] + to[1] * d[1] + to[2] * d[2])
                / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            let off: [f64; 3] = std::array::from_fn(|k| to[k] - d[k] * along);
            let miss = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
            assert!(miss < 0.2, "turn {turn}: missed by {miss} units");
            assert!(along > 0.0);
        }
    }

    #[test]
    fn an_orthographic_view_does_not_shrink_what_is_far() {
        let ortho = looking(0.3).with_divisor(65536.0 * 100.0);
        assert!(ortho.is_orthographic());
        let near = [100 * 65536, 50 * 65536, 10 * 65536];
        // The same place across the view at two depths along the way the camera looks: the same pixel.
        let ahead = |at: [i32; 3], depth: f64| -> [i32; 3] {
            let (sin, cos) = crate::math::portable::sin_cos(0.3);
            // The eye's z axis in the course: (-sin, 0, cos)... the matrix's third row is (sin, 0, cos).
            [
                (f64::from(at[0]) + depth * sin * 65536.0) as i32,
                at[1],
                (f64::from(at[2]) + depth * cos * 65536.0) as i32,
            ]
        };
        let a = ortho.project(ahead(near, 0.0)).unwrap();
        let b = ortho.project(ahead(near, 300.0)).unwrap();
        assert!(
            (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01,
            "{a:?} {b:?}"
        );
        // The perspective view puts them apart.
        let persp = looking(0.3);
        let (c, d) = (
            persp.project(ahead(near, 0.0)).unwrap(),
            persp.project(ahead(near, 300.0)).unwrap(),
        );
        assert!((c[0] - d[0]).abs() > 1.0 || (c[1] - d[1]).abs() > 1.0);
    }

    #[test]
    fn an_orthographic_ray_is_parallel_and_goes_through_what_is_drawn_there() {
        let ortho = looking(0.3).with_divisor(65536.0 * 50.0);
        let place = [120 * 65536, 40 * 65536, 30 * 65536];
        let at = ortho.project(place).unwrap();
        let ray = ortho.ray(at).unwrap();
        let other = ortho.ray([at[0] + 40.0, at[1] - 7.0]).unwrap();
        for k in 0..3 {
            assert!((ray.direction[k] - other.direction[k]).abs() < 1e-9);
        }
        // The place (metres) is on the ray.
        let metres = place.map(|v| f64::from(v) / 65536.0);
        let to = [0, 1, 2].map(|k| metres[k] - ray.origin[k]);
        let along = to[0] * ray.direction[0] + to[1] * ray.direction[1] + to[2] * ray.direction[2];
        let length = ray.direction.iter().map(|v| v * v).sum::<f64>();
        for k in 0..3 {
            assert!(
                (to[k] - ray.direction[k] * along / length).abs() < 0.01,
                "{to:?}"
            );
        }
    }

    #[test]
    fn pixels_in_metres_are_the_same_at_every_depth_when_orthographic() {
        let ortho = looking(0.0).with_divisor(65536.0 * 100.0);
        let p = [100 * 65536, 50 * 65536, 100 * 65536];
        let q = [100 * 65536, 50 * 65536, 400 * 65536];
        assert_eq!(
            ortho.units_for_pixels(p, 40.0),
            ortho.units_for_pixels(q, 40.0)
        );
        // 400 pixels of scale over 100 metres of divisor: 4 pixels a metre.
        assert!((ortho.units_for_pixels(p, 40.0).unwrap() - 10.0).abs() < 1e-9);
    }
}
