//! The picture of a wall as it repeats, as the Wall tab draws it: every column of its pictures side
//! by side and every layer on top of each other, in the wall's own proportion (a column as wide as
//! the posts are apart, a layer as high as it is), the pattern going on to the right as far as there
//! is room. Lengths are in the units of the room given (pixels); the picture's origin is its top
//! left, and `v` runs down.

use super::lines_cut::{PICTURE_CORNER, picture_place};
use super::placement::{FaceAxis, Turn, flipped, turned_in_face};

/// The room a wall's picture may take: its whole width, its most height, and the most width of one
/// column (a wall of one column is not blown up to fill the panel: it is shown repeating).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub width: f32,
    pub height: f32,
    pub column: f32,
}

/// Where a wall's pictures are in its picture.
#[derive(Clone, Debug, PartialEq)]
pub struct WallPicture {
    /// The width of a column.
    pub column: f32,
    /// How many columns the wall's pattern has.
    pub columns: usize,
    /// How many columns are drawn, the pattern's repeats with them (the last may be cut at `width`).
    pub drawn: usize,
    /// Each layer's top and height, from the ground up.
    pub layers: Vec<[f32; 2]>,
    pub width: f32,
    pub height: f32,
}

impl WallPicture {
    /// The picture of a wall of `columns` columns `spacing` long with layers `heights` high (from
    /// the ground up), as large as fits in `room`.
    pub fn new(columns: usize, spacing: i32, heights: &[i32], room: Room) -> Self {
        let columns = columns.max(1);
        let long = spacing.max(1) as f32;
        let high: f32 = heights
            .iter()
            .map(|&h| h.max(1) as f32)
            .sum::<f32>()
            .max(1.0);
        // Pixels to a millimetre: whichever of the three fits least.
        let scale = (room.width / (long * columns as f32))
            .min(room.height / high)
            .min(room.column / long);
        let column = long * scale;
        let mut at = high * scale;
        let height = at;
        let layers = heights
            .iter()
            .map(|&h| {
                let own = h.max(1) as f32 * scale;
                at -= own;
                [at.max(0.0), own]
            })
            .collect();
        Self {
            column,
            columns,
            drawn: ((room.width / column).ceil() as usize).max(columns),
            layers,
            width: room.width,
            height,
        }
    }

    /// The column of the pattern and the layer at a place of the picture; none outside it.
    pub fn cell_at(&self, at: [f32; 2]) -> Option<(usize, usize)> {
        if !(0.0..self.width).contains(&at[0]) {
            return None;
        }
        let layer = self
            .layers
            .iter()
            .position(|&[top, high]| at[1] >= top && at[1] < top + high)?;
        Some(((at[0] / self.column) as usize % self.columns, layer))
    }
}

/// The places in the picture (u to the right, v down) of a wall's face laid with `order`, for its
/// corners as a wall line lists them: top left, top right, bottom left, bottom right.
pub fn face_places(order: u8) -> [[f32; 2]; 4] {
    std::array::from_fn(|corner| {
        picture_place(PICTURE_CORNER[usize::from(order & 7) * 4 + corner]).map(|v| v as f32)
    })
}

/// How a picture laid with `order` lies on the wall, in words.
pub fn lie_words(order: u8) -> &'static str {
    const UPRIGHT: [&str; 4] = ["as it comes", "turned right", "upside down", "turned left"];
    const MIRRORED: [&str; 4] = [
        "mirrored",
        "mirrored, turned right",
        "mirrored, upside down",
        "mirrored, turned left",
    ];
    let mut plain = 0;
    for turns in 0..UPRIGHT.len() {
        if plain == order & 7 {
            return UPRIGHT[turns];
        }
        if flipped(plain, FaceAxis::Side) == order & 7 {
            return MIRRORED[turns];
        }
        plain = turned_in_face(plain, Turn::Right);
    }
    unreachable!("the eight orders are four turns, each mirrored or not")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = Room {
        width: 400.0,
        height: 200.0,
        column: 150.0,
    };

    #[test]
    fn the_columns_fill_the_width_in_the_walls_own_proportion() {
        let p = WallPicture::new(4, 8000, &[10_000], ROOM);
        assert_eq!((p.column, p.drawn, p.height), (100.0, 4, 125.0));
        assert_eq!(p.layers, [[0.0, 125.0]]);
    }

    #[test]
    fn one_column_is_shown_repeating_not_blown_up() {
        let p = WallPicture::new(1, 8000, &[1600], ROOM);
        assert_eq!((p.column, p.drawn), (150.0, 3));
        assert!((p.height - 30.0).abs() < 1e-3);
        assert_eq!(p.cell_at([350.0, 10.0]), Some((0, 0)));
    }

    #[test]
    fn a_high_wall_is_held_to_the_height() {
        let p = WallPicture::new(2, 4000, &[10_000, 10_000], ROOM);
        assert_eq!(p.height, 200.0);
        assert_eq!(p.column, 40.0);
        assert_eq!(p.drawn, 10);
        // The first layer is the lowest.
        assert_eq!(p.layers, [[100.0, 100.0], [0.0, 100.0]]);
        assert_eq!(p.cell_at([45.0, 150.0]), Some((1, 0)));
        assert_eq!(p.cell_at([85.0, 20.0]), Some((0, 1)));
        assert_eq!(p.cell_at([85.0, 201.0]), None);
        assert_eq!(p.cell_at([401.0, 20.0]), None);
    }

    #[test]
    fn a_picture_laid_as_it_comes_is_upright() {
        assert_eq!(
            face_places(0),
            [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
        );
        // Every order takes each corner of the picture once.
        for order in 0..8 {
            let mut places = face_places(order).map(|p| p.map(|v| v as i32));
            places.sort_unstable();
            assert_eq!(places, [[0, 0], [0, 1], [1, 0], [1, 1]]);
        }
    }

    #[test]
    fn each_way_a_picture_lies_has_words_of_its_own() {
        let words: std::collections::BTreeSet<_> = (0..8).map(lie_words).collect();
        assert_eq!(words.len(), 8);
        assert_eq!(lie_words(0), "as it comes");
        assert_eq!(lie_words(flipped(0, FaceAxis::Side)), "mirrored");
        // Turned to the right the picture's left side is up: its bottom left corner is top left.
        let right = (0..8).find(|&o| lie_words(o) == "turned right").unwrap();
        assert_eq!(face_places(right)[0], [0.0, 1.0]);
    }
}
