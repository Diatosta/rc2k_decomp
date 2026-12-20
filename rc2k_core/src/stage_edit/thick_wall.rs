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

/// One band of a wall: a stack of them, from the ground up, makes a wall like the game's tree walls
/// (trunks below, leaves above), each with a picture of its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Band {
    /// The band's height, in units (metres).
    pub height: f64,
    /// The band's texture.
    pub texture: u16,
}

/// A wall's bands worked out: the height of each band's top above the feet (points' fixed point)
/// and each band's texture.
#[derive(Clone, Debug, PartialEq)]
pub struct Bands {
    pub tops: Vec<i32>,
    pub textures: Vec<u16>,
}

/// The bands of a wall whose first band is `height` high with `texture`, and `more` above it.
pub fn bands(height: f64, texture: u16, more: &[Band]) -> Result<Bands, EditError> {
    let mut out = Bands {
        tops: Vec::new(),
        textures: Vec::new(),
    };
    let mut up = 0.0;
    for (h, t) in
        std::iter::once((height, texture)).chain(more.iter().map(|b| (b.height, b.texture)))
    {
        if !(h.is_finite() && h > 0.0 && h < 10_000.0) {
            return Err(EditError::new("a wall's bands are each above 0 units high"));
        }
        up += h;
        if up >= 10_000.0 {
            return Err(EditError::new("a wall is lower than 10000 units"));
        }
        out.tops.push((up * f64::from(UNIT)).round() as i32);
        out.textures.push(t);
    }
    Ok(out)
}

/// Which part of the block a face is; the sides and ends belong to a band (0 is the lowest).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// One of the two upright sides of a band.
    Side(usize),
    /// The top, from side to side, on the highest band.
    Top,
    /// One of the two ends of a band.
    Cap(usize),
}

/// The block: its points and faces (indices into the points; the corners in the order the course's
/// faces take them, two along an edge and the two below or beside them).
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub points: Vec<Point>,
    pub faces: Vec<([usize; 4], Part)>,
    /// The piece of the path (between two feet, counted from 0) each face belongs to: a side's or
    /// the top's own, an end cap's the piece it closes.
    pub pieces: Vec<usize>,
    /// The block's foot on the ground, a ring: the left side's feet from the first to the last,
    /// then the right side's back to the first (`Point`s at the feet's heights).
    pub footprint: Vec<Point>,
}

/// The block along `feet` (the places on the ground along the path, two or more) as high as the last
/// of `tops` (the height of each band's top above the feet, points' fixed point, rising; one band
/// each) and `thickness` units thick, standing as `stands` says. Per foot the points are the left
/// side's, from the foot up through each band's top, then the right side's.
pub fn block(
    feet: &[Point],
    tops: &[i32],
    thickness: f64,
    stands: Stands,
) -> Result<Block, EditError> {
    if tops.is_empty() || tops.windows(2).any(|w| w[1] <= w[0]) || tops[0] <= 0 {
        return Err(EditError::new("a wall's bands are each above 0 high"));
    }
    let n = tops.len();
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
        for side in [1.0, -1.0] {
            block.points.push(at(side, 0));
            block.points.extend(tops.iter().map(|&t| at(side, t)));
        }
    }
    // The points of foot k: the left side's level l, then the right side's.
    let stride = 2 * (n + 1);
    let left = |k: usize, l: usize| stride * k + l;
    let right = |k: usize, l: usize| stride * k + n + 1 + l;
    for k in 0..feet.len() - 1 {
        for band in 0..n {
            // The corners: two along the upper edge, then the two below them.
            block.faces.push((
                [
                    left(k, band + 1),
                    left(k + 1, band + 1),
                    left(k, band),
                    left(k + 1, band),
                ],
                Part::Side(band),
            ));
            block.pieces.push(k);
            block.faces.push((
                [
                    right(k, band + 1),
                    right(k + 1, band + 1),
                    right(k, band),
                    right(k + 1, band),
                ],
                Part::Side(band),
            ));
            block.pieces.push(k);
        }
        block.faces.push((
            [left(k, n), left(k + 1, n), right(k, n), right(k + 1, n)],
            Part::Top,
        ));
        block.pieces.push(k);
    }
    let last = feet.len() - 1;
    block.footprint = (0..feet.len())
        .map(|k| block.points[left(k, 0)])
        .chain((0..feet.len()).rev().map(|k| block.points[right(k, 0)]))
        .collect();
    for band in 0..n {
        for k in [0, last] {
            block.faces.push((
                [
                    left(k, band + 1),
                    right(k, band + 1),
                    left(k, band),
                    right(k, band),
                ],
                Part::Cap(band),
            ));
            block.pieces.push(k.min(last - 1));
        }
    }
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
        let b = block(&[at(0, 0), at(10, 0)], &[3 * UNIT], 2.0, Stands::Centred).unwrap();
        assert_eq!(b.points.len(), 8);
        let count = |p: fn(Part) -> bool| b.faces.iter().filter(|f| p(f.1)).count();
        assert_eq!(
            (
                count(|p| matches!(p, Part::Side(_))),
                count(|p| p == Part::Top),
                count(|p| matches!(p, Part::Cap(_)))
            ),
            (2, 1, 2)
        );
        // The sides are a unit each way from the path, the top 3 above the foot.
        let ys: Vec<i32> = b.points.iter().map(|p| p[1]).collect();
        assert!(ys.contains(&(13 * UNIT)) && ys.contains(&(10 * UNIT)));
        let zs: Vec<i32> = b.points.iter().map(|p| p[2]).collect();
        assert!(zs.contains(&UNIT) && zs.contains(&-UNIT));
        // The foot is the ring of the four lower corners, the left side first.
        assert_eq!(
            b.footprint,
            vec![
                [0, 10 * UNIT, UNIT],
                [10 * UNIT, 10 * UNIT, UNIT],
                [10 * UNIT, 10 * UNIT, -UNIT],
                [0, 10 * UNIT, -UNIT]
            ]
        );
    }

    #[test]
    fn a_right_angle_is_mitred_without_a_gap() {
        let b = block(
            &[at(0, 0), at(10, 0), at(10, 10)],
            &[UNIT],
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
        assert!(
            block(
                &[at(0, 0), at(10, 0), at(0, 0)],
                &[UNIT],
                1.0,
                Stands::Centred
            )
            .is_err()
        );
        assert!(block(&[at(0, 0), at(0, 0)], &[UNIT], 1.0, Stands::Centred).is_err());
        assert!(block(&[at(0, 0), at(10, 0)], &[UNIT], 0.0, Stands::Centred).is_err());
    }

    #[test]
    fn a_block_to_one_side_has_its_inner_face_on_the_path() {
        // Walked along +x: the left normal is +z in this plane.
        let path = [at(0, 0), at(10, 0)];
        let zs = |stands| -> Vec<i32> {
            let b = block(&path, &[UNIT], 2.0, stands).unwrap();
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
        let b = block(&path, &[UNIT], 2.0, Stands::Left).unwrap();
        // Per foot the second point is the top of the right face: on the path, bend included.
        assert_eq!(b.points[7], [10 * UNIT, 11 * UNIT, 0]);
        assert_eq!(b.points[6], [10 * UNIT, 10 * UNIT, 0]);
    }

    #[test]
    fn bands_stack_with_their_own_sides_and_one_top() {
        let b = block(
            &[at(0, 0), at(10, 0)],
            &[UNIT, 3 * UNIT],
            2.0,
            Stands::Centred,
        )
        .unwrap();
        // Two feet, each with three points up each side.
        assert_eq!(b.points.len(), 12);
        let count = |f: &dyn Fn(Part) -> bool| b.faces.iter().filter(|x| f(x.1)).count();
        assert_eq!(count(&|p| p == Part::Side(0)), 2);
        assert_eq!(count(&|p| p == Part::Side(1)), 2);
        assert_eq!(count(&|p| p == Part::Top), 1);
        assert_eq!(count(&|p| matches!(p, Part::Cap(_))), 4);
        // The top is at the last band's top.
        let top = b.faces.iter().find(|f| f.1 == Part::Top).unwrap();
        assert!(top.0.iter().all(|&i| b.points[i][1] == 13 * UNIT));
        assert!(
            block(
                &[at(0, 0), at(10, 0)],
                &[2 * UNIT, UNIT],
                2.0,
                Stands::Centred
            )
            .is_err()
        );
    }
}
