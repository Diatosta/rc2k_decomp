//! The view of the scene as the frame drew it: a point of the course on the screen, and the line
//! of sight through a place on the screen. The view is the frame's own: its matrix (a point's
//! place in whole 16.16 numbers, times the matrix's three columns, plus its fourth), its scale
//! and its centre in the screen's own pixels.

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

    /// The point (16.16 numbers) on the screen; none behind the near plane.
    pub fn project(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        let eye = self.eye(p);
        (eye[2] >= NEAREST).then(|| self.flatten(eye))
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
