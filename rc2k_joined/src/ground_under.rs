//! The ground under a place: the height a wall's foot is taken down to. The ground is the faces
//! that lie rather than stand (a road, a verge, the land), whatever their pictures.

/// How far above the place a face may lie and still be the ground under it, in metres (a foot that
/// is a hair into the ground stands on it).
const ABOVE: f64 = 0.05;
/// The least a face's normal points up, as a share of its length, for it to be ground: a bank
/// steeper than this is a wall.
const LEAST_FLAT: f64 = 0.2;

/// The triangles of a face of three or four corners, in the engine's order (a quad's ring runs
/// 0, 1, 3, 2).
fn triangles(corners: &[[f64; 3]]) -> Vec<[[f64; 3]; 3]> {
    match corners {
        [a, b, c] => vec![[*a, *b, *c]],
        [a, b, c, d] => vec![[*a, *b, *c], [*b, *d, *c]],
        _ => Vec::new(),
    }
}

/// How much of a triangle's normal points up (0 standing, 1 lying flat).
fn flatness(t: &[[f64; 3]; 3]) -> f64 {
    let u: [f64; 3] = std::array::from_fn(|k| t[1][k] - t[0][k]);
    let v: [f64; 3] = std::array::from_fn(|k| t[2][k] - t[0][k]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length > 0.0 {
        n[1].abs() / length
    } else {
        0.0
    }
}

/// The height of a triangle's plane over a place of the plan, when the place is inside it.
fn height_at(t: &[[f64; 3]; 3], x: f64, z: f64) -> Option<f64> {
    let (a, b, c) = (t[0], t[1], t[2]);
    let det = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if det.abs() < 1e-12 {
        return None;
    }
    let l1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / det;
    let l2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / det;
    let l3 = 1.0 - l1 - l2;
    let slack = -1e-9;
    (l1 >= slack && l2 >= slack && l3 >= slack).then(|| l1 * a[1] + l2 * b[1] + l3 * c[1])
}

/// The height of the ground under `p` (metres: x, up, z): the highest lying face of `faces` (each
/// its corners, in the engine's order) that is over the place on the plan and not above `p`.
pub fn ground_under<'a>(
    faces: impl IntoIterator<Item = &'a [[f64; 3]]>,
    p: [f64; 3],
) -> Option<f64> {
    let mut best: Option<f64> = None;
    for corners in faces {
        for t in triangles(corners) {
            if flatness(&t) < LEAST_FLAT {
                continue;
            }
            if let Some(y) = height_at(&t, p[0], p[2])
                && y <= p[1] + ABOVE
                && best.is_none_or(|b| y > b)
            {
                best = Some(y);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(y: f64, half: f64) -> Vec<[f64; 3]> {
        vec![
            [-half, y, -half],
            [half, y, -half],
            [-half, y, half],
            [half, y, half],
        ]
    }

    #[test]
    fn the_ground_is_the_highest_lying_face_not_above_the_place() {
        let (low, high, over) = (square(1.0, 5.0), square(2.0, 5.0), square(9.0, 5.0));
        let faces = [low.as_slice(), high.as_slice(), over.as_slice()];
        assert_eq!(ground_under(faces, [1.0, 4.0, 1.0]), Some(2.0));
        // A place a hair into a face stands on it.
        assert_eq!(ground_under(faces, [1.0, 1.98, 1.0]), Some(2.0));
        assert_eq!(ground_under(faces, [1.0, 1.5, 1.0]), Some(1.0));
        // Off the faces on the plan, or under them all: no ground.
        assert_eq!(ground_under(faces, [8.0, 4.0, 1.0]), None);
        assert_eq!(ground_under(faces, [1.0, 0.0, 1.0]), None);
    }

    #[test]
    fn a_standing_face_is_not_ground_and_a_slope_is() {
        let wall = vec![
            [0.0, 0.0, -5.0],
            [0.0, 0.0, 5.0],
            [0.01, 3.0, -5.0],
            [0.01, 3.0, 5.0],
        ];
        assert_eq!(ground_under([wall.as_slice()], [0.005, 5.0, 0.0]), None);
        let slope = vec![
            [-5.0, 0.0, -5.0],
            [5.0, 2.0, -5.0],
            [-5.0, 0.0, 5.0],
            [5.0, 2.0, 5.0],
        ];
        let y = ground_under([slope.as_slice()], [0.0, 5.0, 0.0]).unwrap();
        assert!((y - 1.0).abs() < 1e-9, "{y}");
    }
}
