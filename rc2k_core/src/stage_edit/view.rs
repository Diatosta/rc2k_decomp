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
    pub fn project(&self, p: [i32; 3]) -> Option<[f64; 2]> {
        let [x, y, z] = self.eye(p.map(f64::from));
        (z >= NEAREST).then(|| {
            let s = self.scale / z;
            [self.centre[0] + x * s, self.centre[1] - y * s]
        })
    }

    /// The segment from `a` to `b` on the screen, with the part of it behind the near plane cut
    /// off (an outline stays drawn while the camera is close to it); `None` when all of it is
    /// behind.
    pub fn project_segment(&self, a: [i32; 3], b: [i32; 3]) -> Option<([f64; 2], [f64; 2])> {
        let (ea, eb) = (self.eye(a.map(f64::from)), self.eye(b.map(f64::from)));
        if ea[2] < NEAREST && eb[2] < NEAREST {
            return None;
        }
        // The end behind the plane is moved along the segment to where it meets the plane.
        let cut = |inside: [f64; 3], outside: [f64; 3]| -> [f64; 3] {
            let t = (NEAREST - inside[2]) / (outside[2] - inside[2]);
            std::array::from_fn(|k| inside[k] + (outside[k] - inside[k]) * t)
        };
        let (ea, eb) = if ea[2] < NEAREST {
            (cut(eb, ea), eb)
        } else if eb[2] < NEAREST {
            (ea, cut(ea, eb))
        } else {
            (ea, eb)
        };
        let flat = |e: [f64; 3]| {
            let s = self.scale / e[2];
            [self.centre[0] + e[0] * s, self.centre[1] - e[1] * s]
        };
        Some((flat(ea), flat(eb)))
    }

    /// Like `project`, with the depth (how far ahead of the eye, in whole 16.16 numbers) as the
    /// third number.
    pub fn project_deep(&self, p: [i32; 3]) -> Option<[f64; 3]> {
        let [x, y, z] = self.eye(p.map(f64::from));
        (z >= NEAREST).then(|| {
            let s = self.scale / z;
            [self.centre[0] + x * s, self.centre[1] - y * s, z]
        })
    }

    /// How long, in the course's units, a line at the point `p` across the view is for it to be
    /// `pixels` long on the screen; `None` where the point is not ahead.
    pub fn units_for_pixels(&self, p: [i32; 3], pixels: f64) -> Option<f64> {
        let [_, _, z] = self.eye(p.map(f64::from));
        (z >= NEAREST).then(|| pixels * z / self.scale / f64::from(UNIT))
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
}
