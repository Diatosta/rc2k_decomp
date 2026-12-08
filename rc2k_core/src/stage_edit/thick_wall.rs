//! A wall with thickness: a solid block along a path, made of two upright sides the thickness
//! apart (centred on the path, or all to one side of it), a top and the two end caps. The corners are mitred, so that the
//! sides meet without gaps where the path bends. Shared by the New wall tool and the Lines tool's
//! fences.

use super::EditError;
use super::image::{Point, UNIT};
use serde::{Deserialize, Serialize};

/// The sharpest turn a block's path may take: the mitre of a bend is at most this many half
/// thicknesses long (a path that turns back on itself has no mitre).
const MOST_MITRE: f64 = 4.0;

/// Where the block stands in relation to its path, as walked from the path's first point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stands {
    /// Half its thickness on each side of the path.
    #[default]
    Centred,
    /// All on the left of the path: its right side is on the path.
    Left,
    /// All on the right of the path: its left side is on the path.
    Right,
}

impl Stands {
    /// The three choices, in the order a panel lists them.
    pub const ALL: [Stands; 3] = [Stands::Centred, Stands::Left, Stands::Right];

    /// How far the block's middle is from the path, in half thicknesses, towards the left.
    fn shift(self) -> f64 {
        match self {
            Stands::Centred => 0.0,
            Stands::Left => 1.0,
            Stands::Right => -1.0,
        }
    }

    /// The choice's name in a panel.
    pub fn label(self) -> &'static str {
        match self {
            Stands::Centred => "centred on the line",
            Stands::Left => "to the left of the line",
            Stands::Right => "to the right of the line",
        }
    }
}

/// Which part of the block a face is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// One of the two upright sides.
    Side,
    /// The top, from side to side.
    Top,
    /// One of the two ends.
    Cap,
}

/// The block: its points and faces (indices into the points; the corners in the order the course's
/// faces take them, two along an edge and the two below or beside them).
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub points: Vec<Point>,
    pub faces: Vec<([usize; 4], Part)>,
}

/// The block along `feet` (the places on the ground along the path, two or more) `height` high
/// (points' fixed point) and `thickness` units thick, standing as `stands` says.
pub fn block(
    feet: &[Point],
    height: i32,
    thickness: f64,
    stands: Stands,
) -> Result<Block, EditError> {
    if feet.len() < 2 {
        return Err(EditError::new("a wall needs two points or more"));
    }
    if !(thickness.is_finite() && thickness > 0.0) {
        return Err(EditError::new("a thick wall's thickness is above 0 units"));
    }
    let unit = f64::from(UNIT);
    // The unit direction of each piece and its left normal, in the ground's plane (x, z).
    let mut way: Vec<[f64; 2]> = Vec::with_capacity(feet.len() - 1);
    for pair in feet.windows(2) {
        let d = [
            f64::from(pair[1][0]) - f64::from(pair[0][0]),
            f64::from(pair[1][2]) - f64::from(pair[0][2]),
        ];
        let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if length < 1.0 {
            return Err(EditError::new("a wall runs between two different places"));
        }
        way.push([d[0] / length, d[1] / length]);
    }
    let normal = |d: [f64; 2]| [-d[1], d[0]];
    let half = thickness / 2.0 * unit;
    let mut block = Block::default();
    for (k, foot) in feet.iter().enumerate() {
        let before = k.checked_sub(1).map(|j| normal(way[j]));
        let after = way.get(k).map(|&d| normal(d));
        let (n, scale) = match (before, after) {
            (Some(a), Some(b)) => {
                let m = [a[0] + b[0], a[1] + b[1]];
                let length = (m[0] * m[0] + m[1] * m[1]).sqrt();
                if length < 1.0e-9 {
                    return Err(EditError::new("a wall cannot turn back on itself"));
                }
                let m = [m[0] / length, m[1] / length];
                let along = m[0] * a[0] + m[1] * a[1];
                if 1.0 / along > MOST_MITRE {
                    return Err(EditError::new(
                        "a bend of the wall is too sharp for its thickness: use a gentler bend",
                    ));
                }
                (m, 1.0 / along)
            }
            (Some(n), None) | (None, Some(n)) => (n, 1.0),
            (None, None) => unreachable!("two feet make a piece"),
        };
        let off = [n[0] * half * scale, n[1] * half * scale];
        let shift = stands.shift();
        let at = |side: f64, up: i32| -> Point {
            [
                (f64::from(foot[0]) + (side + shift) * off[0]).round() as i32,
                foot[1].saturating_add(up),
                (f64::from(foot[2]) + (side + shift) * off[1]).round() as i32,
            ]
        };
        // Per foot: top left, top right, bottom left, bottom right.
        block
            .points
            .extend([at(1.0, height), at(-1.0, height), at(1.0, 0), at(-1.0, 0)]);
    }
    let [tl, tr, bl, br] = [0, 1, 2, 3];
    for k in 0..feet.len() - 1 {
        let (a, b) = (4 * k, 4 * k + 4);
        block
            .faces
            .push(([a + tl, b + tl, a + bl, b + bl], Part::Side));
        block
            .faces
            .push(([a + tr, b + tr, a + br, b + br], Part::Side));
        block
            .faces
            .push(([a + tl, b + tl, a + tr, b + tr], Part::Top));
    }
    let last = 4 * (feet.len() - 1);
    block.faces.push(([tl, tr, bl, br], Part::Cap));
    block
        .faces
        .push(([last + tl, last + tr, last + bl, last + br], Part::Cap));
    Ok(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, z: i32) -> Point {
        [x * UNIT, 10 * UNIT, z * UNIT]
    }

    #[test]
    fn a_straight_block_is_two_sides_a_top_and_two_caps() {
        let b = block(&[at(0, 0), at(10, 0)], 3 * UNIT, 2.0, Stands::Centred).unwrap();
        assert_eq!(b.points.len(), 8);
        let count = |p| b.faces.iter().filter(|f| f.1 == p).count();
        assert_eq!(
            (count(Part::Side), count(Part::Top), count(Part::Cap)),
            (2, 1, 2)
        );
        // The sides are a unit each way from the path, the top 3 above the foot.
        let ys: Vec<i32> = b.points.iter().map(|p| p[1]).collect();
        assert!(ys.contains(&(13 * UNIT)) && ys.contains(&(10 * UNIT)));
        let zs: Vec<i32> = b.points.iter().map(|p| p[2]).collect();
        assert!(zs.contains(&UNIT) && zs.contains(&-UNIT));
    }

    #[test]
    fn a_right_angle_is_mitred_without_a_gap() {
        let b = block(
            &[at(0, 0), at(10, 0), at(10, 10)],
            UNIT,
            2.0,
            Stands::Centred,
        )
        .unwrap();
        // The outer and inner corners of the bend are a unit along each side of both pieces.
        let corner: Vec<Point> = b.points[4..8].to_vec();
        let xs: Vec<i32> = corner.iter().map(|p| p[0]).collect();
        assert!(
            xs.contains(&(9 * UNIT)) && xs.contains(&(11 * UNIT)),
            "{corner:?}"
        );
    }

    #[test]
    fn a_turn_back_or_a_repeated_place_is_refused() {
        assert!(block(&[at(0, 0), at(10, 0), at(0, 0)], UNIT, 1.0, Stands::Centred).is_err());
        assert!(block(&[at(0, 0), at(0, 0)], UNIT, 1.0, Stands::Centred).is_err());
        assert!(block(&[at(0, 0), at(10, 0)], UNIT, 0.0, Stands::Centred).is_err());
    }

    #[test]
    fn a_block_to_one_side_has_its_inner_face_on_the_path() {
        // Walked along +x: the left normal is +z in this plane.
        let path = [at(0, 0), at(10, 0)];
        let zs = |stands| -> Vec<i32> {
            let b = block(&path, UNIT, 2.0, stands).unwrap();
            let mut zs: Vec<i32> = b.points.iter().map(|p| p[2]).collect();
            zs.sort_unstable();
            zs.dedup();
            zs
        };
        assert_eq!(zs(Stands::Centred), vec![-UNIT, UNIT]);
        assert_eq!(zs(Stands::Left), vec![0, 2 * UNIT]);
        assert_eq!(zs(Stands::Right), vec![-2 * UNIT, 0]);
    }

    #[test]
    fn a_mitred_bend_to_one_side_keeps_its_inner_face_on_the_path() {
        let path = [at(0, 0), at(10, 0), at(10, 10)];
        let b = block(&path, UNIT, 2.0, Stands::Left).unwrap();
        // Per foot the second point is the top of the right face: on the path, bend included.
        assert_eq!(b.points[5], [10 * UNIT, 11 * UNIT, 0]);
        assert_eq!(b.points[7], [10 * UNIT, 10 * UNIT, 0]);
    }
}
