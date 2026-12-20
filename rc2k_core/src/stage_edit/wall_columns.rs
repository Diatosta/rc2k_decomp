//! The look of a wall of the course read from picked faces: the layers of each stack of faces
//! picked and, when several stacks side by side are picked, the pictures along the wall in order
//! (a tree wall's trunks and crowns repeat along it in two columns, say), each picture with the
//! order that lays it as the wall line's faces lay theirs (a face's corners listed top left, top
//! right, bottom left, bottom right, left and right as the wall is walked).

use super::EditError;
use super::build::{PickedBands, bands_of_wall};
use super::image::{CourseImage, PointUsers, UNIT};
use super::lines::{Wall, WallBand};
use super::look::Look;
use super::placement::order_for_listing;
use super::wall_pattern::{LAYERS, MOST_COLUMNS, Pattern};

/// How much the height of a layer in one column may differ from the columns' mean, as a share of
/// the mean: a wall built over sloping ground has pieces of different heights, where a pattern of
/// another wall would have other layers.
const HEIGHT_SLACK: f64 = 0.35;

/// What the picked faces show of a wall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    /// The height of each layer, from the ground up, in millimetres.
    pub heights: Vec<i32>,
    /// By column along the wall, the texture and order of each layer.
    pub cells: Vec<Vec<(u16, u8)>>,
    /// Whether no picked face is drawn from both sides.
    pub one_sided: bool,
}

impl Picked {
    /// `base` with the layers and pictures the picked faces have, as a thin wall (a wall of the
    /// game is a row of thin faces); the rest of `base` stays.
    pub fn onto(&self, base: Wall) -> Wall {
        let mut wall = Wall {
            thickness: 0,
            more: [WallBand::default(); super::lines::MORE_BANDS],
            pattern: Pattern::default(),
            height: self.heights[0],
            one_sided: self.one_sided,
            ..base
        };
        for (n, &height) in self.heights.iter().enumerate().skip(1) {
            wall.more[n - 1].height = height;
        }
        wall.pattern.columns = self.cells.len() as u8;
        for (column, cells) in self.cells.iter().enumerate() {
            for (layer, &(texture, order)) in cells.iter().enumerate() {
                wall = wall.with_texture_at(layer, column, texture);
                wall.pattern.orders[column][layer] = order;
            }
        }
        wall
    }
}

fn plan(image: &CourseImage, point: u32) -> [f64; 2] {
    let p = image.points[point as usize];
    [
        f64::from(p[0]) / f64::from(UNIT),
        f64::from(p[2]) / f64::from(UNIT),
    ]
}

/// The look of the wall the upright `faces` are: each stack of faces (found from any of its faces)
/// is a column, in order along the wall. Refused, with the reason, when the faces are not one
/// wall's stacks side by side (at most `MOST_COLUMNS`), or the stacks differ in their layers.
pub fn columns_of(
    image: &CourseImage,
    users: &PointUsers,
    faces: &[u32],
) -> Result<Picked, EditError> {
    let mut stacks: Vec<PickedBands> = Vec::new();
    for &face in faces {
        if stacks.iter().any(|s| s.faces.contains(&face)) {
            continue;
        }
        let stack = bands_of_wall(image, users, face)
            .map_err(|e| EditError::new(format!("face {face}: {}", e.0)))?;
        if stack.cut {
            return Err(EditError::new(format!(
                "face {face} stands in a wall of more than {LAYERS} layers, which a wall line cannot make"
            )));
        }
        stacks.push(stack);
    }
    if stacks.is_empty() {
        return Err(EditError::new("no wall faces are picked"));
    }
    if stacks.len() > MOST_COLUMNS {
        return Err(EditError::new(format!(
            "the faces picked are {} stacks side by side, a pattern has {MOST_COLUMNS} columns at most",
            stacks.len()
        )));
    }
    // The stacks in order along the wall: those whose feet share a point are neighbours.
    let near = |a: &PickedBands, b: &PickedBands| a.foot.iter().any(|p| b.foot.contains(p));
    let order = chain(stacks.len(), |i, j| near(&stacks[i], &stacks[j])).ok_or_else(|| {
        EditError::new("the faces picked are not stacks side by side along one wall")
    })?;
    let mut stacks: Vec<PickedBands> = order.iter().map(|&i| stacks[i].clone()).collect();
    let middle = |s: &PickedBands| {
        let (a, b) = (plan(image, s.foot[0]), plan(image, s.foot[1]));
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    };
    // The wall is read from its end with the smaller x (then z), whatever order the faces were
    // picked in, so that the same faces always give the same pattern.
    if stacks.len() > 1 && precedes(middle(&stacks[stacks.len() - 1]), middle(&stacks[0])) {
        stacks.reverse();
    }
    let mid: Vec<[f64; 2]> = stacks.iter().map(middle).collect();
    let mm = |m: f64| (m * 1000.0).round() as i32;
    let heights = |s: &PickedBands| -> Vec<i32> {
        std::iter::once(mm(s.height))
            .chain(s.more.iter().map(|b| mm(b.height)))
            .map(|h| h.max(1))
            .collect()
    };
    let all: Vec<Vec<i32>> = stacks.iter().map(heights).collect();
    let layers = all[0].len();
    if all.iter().any(|h| h.len() != layers) {
        return Err(EditError::new(
            "the stacks picked have different numbers of layers: pick stacks of one pattern",
        ));
    }
    // Each layer's height is the columns' mean.
    let first: Vec<i32> = (0..layers)
        .map(|l| {
            (all.iter().map(|h| f64::from(h[l])).sum::<f64>() / all.len() as f64).round() as i32
        })
        .collect();
    if all.iter().any(|h| {
        h.iter()
            .zip(&first)
            .any(|(&a, &m)| f64::from((a - m).abs()) > HEIGHT_SLACK * f64::from(m))
    }) {
        return Err(EditError::new(
            "the stacks picked differ much in the heights of their layers: pick stacks of one pattern",
        ));
    }
    let mut cells = Vec::with_capacity(stacks.len());
    for (n, stack) in stacks.iter().enumerate() {
        // The way the wall goes at this stack: from the stack before to the one after.
        let (a, b) = if mid.len() == 1 {
            let (a, b) = (plan(image, stack.foot[0]), plan(image, stack.foot[1]));
            if precedes(b, a) { (b, a) } else { (a, b) }
        } else {
            (mid[n.saturating_sub(1)], mid[(n + 1).min(mid.len() - 1)])
        };
        let way = [b[0] - a[0], b[1] - a[1]];
        let mut column = Vec::with_capacity(stack.faces.len());
        for &face in &stack.faces {
            let bytes = &image.faces[face as usize];
            let look = Look::of(bytes);
            let order = laid_as_a_line_lays(image, face, way, look.kind & 7)?;
            column.push((look.texture, order));
        }
        cells.push(column);
    }
    let one_sided = stacks
        .iter()
        .flat_map(|s| &s.faces)
        .all(|&f| image.faces[f as usize][0] & super::build::TWO_SIDED == 0);
    Ok(Picked {
        heights: first,
        cells,
        one_sided,
    })
}

/// Whether place `a` of the ground plan comes before `b` (smaller x, then smaller z).
fn precedes(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] < b[0] || (a[0] == b[0] && a[1] < b[1])
}

/// The stacks `0..count` in a row, each next to the one before (`near`), from one end; `None` when
/// they make no row (a fork, a ring, two apart).
pub(super) fn chain(count: usize, near: impl Fn(usize, usize) -> bool) -> Option<Vec<usize>> {
    if count == 1 {
        return Some(vec![0]);
    }
    let neighbours =
        |i: usize| -> Vec<usize> { (0..count).filter(|&j| j != i && near(i, j)).collect() };
    if (0..count).any(|i| neighbours(i).len() > 2) {
        return None;
    }
    let start = (0..count).find(|&i| neighbours(i).len() == 1)?;
    let mut row = vec![start];
    while let Some(&last) = row.last() {
        match neighbours(last).into_iter().find(|j| !row.contains(j)) {
            Some(next) => row.push(next),
            None => break,
        }
    }
    (row.len() == count).then_some(row)
}

/// The order that lays the face's picture, as `order` does now, when the face's corners are listed
/// as a wall line lists them: top left, top right, bottom left, bottom right, with the wall walked
/// along `way` (on the ground plan).
pub(super) fn laid_as_a_line_lays(
    image: &CourseImage,
    face: u32,
    way: [f64; 2],
    order: u8,
) -> Result<u8, EditError> {
    let bad = || {
        EditError::new(format!(
            "face {face} has no top and bottom pair of corners along the wall to take its picture's turn from"
        ))
    };
    let corners = image.corner_numbers(&image.faces[face as usize]);
    if corners.len() != 4 {
        return Err(bad());
    }
    let side = |c: u32| {
        let p = plan(image, c);
        p[0] * way[0] + p[1] * way[1]
    };
    let height = |c: u32| image.points[c as usize][1];
    let mean_side = corners.iter().map(|&c| side(c)).sum::<f64>() / 4.0;
    let mean_height = corners.iter().map(|&c| f64::from(height(c))).sum::<f64>() / 4.0;
    let mut listing = [usize::MAX; 4];
    for (k, &c) in corners.iter().enumerate() {
        let right = side(c) > mean_side;
        let low = f64::from(height(c)) < mean_height;
        let place = usize::from(low) * 2 + usize::from(right);
        if listing[place] != usize::MAX {
            return Err(bad());
        }
        listing[place] = k;
    }
    order_for_listing(order, listing).ok_or_else(bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::build::TWO_SIDED;
    use crate::stage_edit::image::{FACE, HEADER, Point};
    use crate::stage_edit::look::AddedFace;

    /// A wall of `pieces` pieces 2 m long, 2 layers of 3 m, the pieces' pictures and orders given by
    /// `cell(piece, layer)`, the corners of each face listed as a wall line lists them (top left, top
    /// right, bottom left, bottom right as the wall is walked along +x).
    fn wall(pieces: usize, cell: impl Fn(usize, usize) -> (u16, u8)) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        for row in 0..3 {
            for k in 0..=pieces {
                let x = k as i32 * 2;
                image.points.push([x * UNIT, row * 3 * UNIT, 0] as Point);
            }
        }
        let at = |row: usize, k: usize| (row * (pieces + 1) + k) as u32;
        for k in 0..pieces {
            for layer in 0..2 {
                let (texture, order) = cell(k, layer);
                let look = Look {
                    kind: TWO_SIDED | order,
                    texture,
                    ..Look::default()
                };
                let corners = [
                    at(layer + 1, k),
                    at(layer + 1, k + 1),
                    at(layer, k),
                    at(layer, k + 1),
                ];
                let bytes = AddedFace::new(look, corners, None).to_bytes();
                debug_assert_eq!(bytes.len(), FACE);
                image.faces.push(bytes);
            }
        }
        image
    }

    fn cell(piece: usize, layer: usize) -> (u16, u8) {
        // Two columns, two layers: textures 10 + 10 * layer + column, the second column flipped.
        let column = piece % 2;
        (
            10 + 10 * layer as u16 + column as u16,
            if column == 1 { 5 } else { 0 },
        )
    }

    #[test]
    fn two_columns_of_two_layers_are_read_in_order_with_their_orders() {
        let image = wall(4, cell);
        let users = image.point_users();
        // Faces 0 and 1 are piece 0's layers, 2 and 3 piece 1's: pick the middle ones, out of order.
        let picked = columns_of(&image, &users, &[3, 0]).unwrap();
        assert_eq!(picked.heights, [3000, 3000]);
        assert_eq!(
            picked.cells,
            vec![vec![(10, 0), (20, 0)], vec![(11, 5), (21, 5)]]
        );
        let wall = picked.onto(Wall::default());
        assert_eq!(wall.columns(), 2);
        assert_eq!(wall.texture_at(1, 1), 21);
        assert_eq!(wall.order_at(0, 1), 5);
        assert_eq!(wall.layer_count(), 2);
        assert_eq!(wall.thickness, 0);
    }

    #[test]
    fn the_same_faces_give_the_same_pattern_whatever_order_they_were_picked_in() {
        let image = wall(4, cell);
        let users = image.point_users();
        let there = columns_of(&image, &users, &[0, 2]).unwrap();
        let back = columns_of(&image, &users, &[2, 0]).unwrap();
        assert_eq!(there, back);
        let three = columns_of(&image, &users, &[4, 1, 2]).unwrap();
        assert_eq!(three.cells.len(), 3);
        assert_eq!(three.cells[2], vec![(10, 0), (20, 0)]);
    }

    #[test]
    fn a_wall_on_a_slope_has_the_mean_height_and_walls_of_other_layers_are_refused() {
        let mut image = wall(2, cell);
        // The top row's last point (row 2, third place) is raised: the second piece's upper layer is
        // a little taller, as on a slope.
        let top_last = 2 * 3 + 2;
        image.points[top_last][1] += UNIT * 3 / 5;
        let users = image.point_users();
        let picked = columns_of(&image, &users, &[0, 2]).unwrap();
        assert_eq!(picked.heights[0], 3000);
        assert!(
            (3100..=3200).contains(&picked.heights[1]),
            "{:?}",
            picked.heights
        );
        // Raised far more, the second piece is no column of the same pattern.
        image.points[top_last][1] += UNIT * 9;
        let why = columns_of(&image, &users, &[0, 2]).unwrap_err();
        assert!(why.0.contains("differ much"), "{}", why.0);
    }

    #[test]
    fn faces_that_are_not_a_wall_or_not_side_by_side_are_refused() {
        let image = wall(4, cell);
        let users = image.point_users();
        assert!(columns_of(&image, &users, &[]).is_err());
        // Pieces 0 and 2 are not neighbours.
        let apart = columns_of(&image, &users, &[0, 4]).unwrap_err();
        assert!(apart.0.contains("side by side"), "{}", apart.0);
        // Five stacks are more than a pattern has columns.
        let long = wall(6, cell);
        let users = long.point_users();
        let many = columns_of(&long, &users, &[0, 2, 4, 6, 8]).unwrap_err();
        assert!(many.0.contains("columns"), "{}", many.0);
    }
}
