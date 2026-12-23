//! The ground's height at a place: the level faces of a stage as a height field, to measure how
//! the land lies beside a route (the rises and dips, and the height at a road's join).

use super::course::UNIT;
use super::maths;
use crate::cheap::Map as HashMap;

/// The metres a square of the grid is wide.
const SQUARE: f64 = 16.0;
/// A face is a wall (not land) when its normal's vertical share is under this.
pub const LAND_STEEPNESS: f64 = 0.4;

/// How wide the faces of the land beside the ground are: the stages' are 8 m wide (measured), one
/// picture over each.
pub const LAND_FACE: f64 = 8.0;
/// The metres beside the ground's edge over which the land's ripple grows from none to all.
pub const RIPPLE_GROWS: f64 = 8.0;
/// The standard deviation of the land's ripple for a ripple of one (the sum of its waves).
const RIPPLE_SPREAD: f64 = 0.69;

/// The standard deviation of the height the land has `offset` metres beyond the ground's edge from
/// the ripple (`ripple`) and the lumps (`roughness`) alone: the hills are what a stage's land has
/// beyond it.
pub fn land_spread(ripple: f64, roughness: f64, offset: f64) -> f64 {
    maths::hypot(ripple * RIPPLE_SPREAD, roughness) * smooth(offset / RIPPLE_GROWS)
}

/// Smooth from 0 at 0 to 1 at 1.
pub fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A triangle in metres: three points (x, height, z).
type Triangle = [[f64; 3]; 3];

/// The level triangles of a set of faces, found by place in the plan.
#[derive(Default)]
pub struct Land {
    squares: HashMap<(i32, i32), Vec<Triangle>>,
}

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn square_of(v: f64) -> i32 {
    (v / SQUARE).floor() as i32
}

impl Land {
    /// Adds a face's two triangles (corners 0, 1, 2 and 3, 2, 1) that are level enough to be land.
    pub fn add_face(&mut self, corners: &[[i32; 3]]) {
        if corners.len() < 4 {
            return;
        }
        let p: Vec<[f64; 3]> = corners.iter().map(|&c| metres(c)).collect();
        for t in [[0, 1, 2], [3, 2, 1]] {
            let tri = [p[t[0]], p[t[1]], p[t[2]]];
            if level(&tri) >= LAND_STEEPNESS {
                self.add(tri);
            }
        }
    }

    /// Whether a face's corners (0, 1, 2 and 3, 2, 1 are its triangles) lie level enough for either
    /// of its triangles to be land.
    pub fn is_level(corners: &[[i32; 3]]) -> bool {
        let mut probe = Land::default();
        probe.add_face(corners);
        !probe.squares.is_empty()
    }

    fn add(&mut self, tri: Triangle) {
        let xs = tri.map(|c| c[0]);
        let zs = tri.map(|c| c[2]);
        let (x0, x1) = (square_of(min(xs)), square_of(max(xs)));
        let (z0, z1) = (square_of(min(zs)), square_of(max(zs)));
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.squares.entry((x, z)).or_default().push(tri);
            }
        }
    }

    /// The highest land at the place, or none where there is none.
    pub fn top(&self, x: f64, z: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        for tri in self.squares.get(&(square_of(x), square_of(z)))? {
            if let Some(y) = height_in(tri, x, z)
                && best.is_none_or(|b| y > b)
            {
                best = Some(y);
            }
        }
        best
    }

    /// The land's height at the place that is nearest the height `near`, or none where there is
    /// no land.
    pub fn nearest(&self, x: f64, z: f64, near: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        for tri in self.squares.get(&(square_of(x), square_of(z)))? {
            if let Some(y) = height_in(tri, x, z)
                && best.is_none_or(|b| (y - near).abs() < (b - near).abs())
            {
                best = Some(y);
            }
        }
        best
    }
}

fn min(v: [f64; 3]) -> f64 {
    v.into_iter().fold(f64::MAX, f64::min)
}

fn max(v: [f64; 3]) -> f64 {
    v.into_iter().fold(f64::MIN, f64::max)
}

/// The vertical share of the triangle's normal.
fn level(t: &Triangle) -> f64 {
    let a = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
    let b = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length < 1e-9 {
        1.0
    } else {
        n[1].abs() / length
    }
}

/// The triangle's height over the place, when the place lies inside it.
fn height_in(t: &Triangle, x: f64, z: f64) -> Option<f64> {
    let d = (t[1][2] - t[2][2]) * (t[0][0] - t[2][0]) + (t[2][0] - t[1][0]) * (t[0][2] - t[2][2]);
    if d.abs() < 1e-9 {
        return None;
    }
    let l0 = ((t[1][2] - t[2][2]) * (x - t[2][0]) + (t[2][0] - t[1][0]) * (z - t[2][2])) / d;
    let l1 = ((t[2][2] - t[0][2]) * (x - t[2][0]) + (t[0][0] - t[2][0]) * (z - t[2][2])) / d;
    let l2 = 1.0 - l0 - l1;
    const EDGE: f64 = -1e-6;
    (l0 >= EDGE && l1 >= EDGE && l2 >= EDGE).then(|| l0 * t[0][1] + l1 * t[1][1] + l2 * t[2][1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f64, y: f64, z: f64) -> [i32; 3] {
        [
            (x * f64::from(UNIT)) as i32,
            (y * f64::from(UNIT)) as i32,
            (z * f64::from(UNIT)) as i32,
        ]
    }

    #[test]
    fn a_slope_gives_its_height_between_the_points() {
        let mut land = Land::default();
        land.add_face(&[
            pt(0.0, 0.0, 0.0),
            pt(8.0, 2.0, 0.0),
            pt(0.0, 0.0, 8.0),
            pt(8.0, 2.0, 8.0),
        ]);
        let y = land.top(4.0, 3.0).unwrap();
        assert!((y - 1.0).abs() < 1e-3, "{y}");
        assert!(land.top(20.0, 3.0).is_none());
    }

    #[test]
    fn the_highest_layer_counts_and_walls_do_not() {
        let mut land = Land::default();
        let flat = |y: f64| {
            [
                pt(0.0, y, 0.0),
                pt(8.0, y, 0.0),
                pt(0.0, y, 8.0),
                pt(8.0, y, 8.0),
            ]
        };
        land.add_face(&flat(0.0));
        land.add_face(&flat(3.0));
        // A wall over the same place is no land.
        land.add_face(&[
            pt(1.0, 0.0, 1.0),
            pt(1.0, 9.0, 1.0),
            pt(7.0, 0.0, 1.0),
            pt(7.0, 9.0, 1.0),
        ]);
        assert!((land.top(4.0, 4.0).unwrap() - 3.0).abs() < 1e-3);
    }
}
