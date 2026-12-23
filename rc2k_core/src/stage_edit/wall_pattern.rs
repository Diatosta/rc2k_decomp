//! The columns of a wall line: a wall whose pictures repeat in a pattern along it (a tree wall of
//! two trunks and two crowns, say) lays piece 0 with the first column's pictures, piece 1 with the
//! second's, and so on round again. The first column's pictures are the wall's own (`Wall::texture`
//! and the bands above); the others, and how each picture is turned, are kept here.

use super::EditError;
use super::lines::{MORE_BANDS, Wall, WallBand};
use serde::{Deserialize, Serialize};

/// The layers a wall has most (the first and the bands above it).
pub const LAYERS: usize = 1 + MORE_BANDS;
/// The columns a pattern has most.
pub const MOST_COLUMNS: usize = 4;
/// The orders a picture may be laid with (the low three bits of a face's type byte).
pub const ORDERS: u8 = 8;

/// The height a layer added to a wall starts with, in millimetres.
pub const NEW_LAYER: i32 = 1000;

/// A wall's pictures as they are seen on it: each layer's height and, by column along the wall and
/// from the ground up, each picture's texture and order. A wall taken apart so (`Wall::grid`) can
/// have its columns and layers moved, added and taken away as wholes, and is put together again by
/// `Wall::with_grid`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    /// The height of each layer from the ground up, in millimetres.
    pub heights: Vec<i32>,
    /// By column, the (texture, order) of each layer.
    pub columns: Vec<Vec<(u16, u8)>>,
}

impl Grid {
    /// The layers the grid has.
    pub fn layers(&self) -> usize {
        self.heights.len()
    }

    /// Another column after `column`, with its pictures; false when the wall has as many as it can.
    pub fn repeat_column(&mut self, column: usize) -> bool {
        if self.columns.len() >= MOST_COLUMNS || column >= self.columns.len() {
            return false;
        }
        self.columns
            .insert(column + 1, self.columns[column].clone());
        true
    }

    /// The column taken away; false when it is the only one.
    pub fn take_column(&mut self, column: usize) -> bool {
        if self.columns.len() < 2 || column >= self.columns.len() {
            return false;
        }
        self.columns.remove(column);
        true
    }

    /// The columns `a` and `b` change places; false when either is not there.
    pub fn swap_columns(&mut self, a: usize, b: usize) -> bool {
        let there = a.max(b) < self.columns.len();
        if there {
            self.columns.swap(a, b);
        }
        there
    }

    /// A layer of `texture` in every column put over `layer`, `NEW_LAYER` high; false when the wall
    /// has as many as it can.
    pub fn add_layer_over(&mut self, layer: usize, texture: u16) -> bool {
        if self.layers() >= LAYERS || layer >= self.layers() {
            return false;
        }
        self.heights.insert(layer + 1, NEW_LAYER);
        for column in &mut self.columns {
            column.insert(layer + 1, (texture, 0));
        }
        true
    }

    /// The layer taken away, those above it coming down; false when it is the only one.
    pub fn take_layer(&mut self, layer: usize) -> bool {
        if self.layers() < 2 || layer >= self.layers() {
            return false;
        }
        self.heights.remove(layer);
        for column in &mut self.columns {
            column.remove(layer);
        }
        true
    }

    /// The layers `a` and `b` change places, each with its height; false when either is not there.
    pub fn swap_layers(&mut self, a: usize, b: usize) -> bool {
        let there = a.max(b) < self.layers();
        if there {
            self.heights.swap(a, b);
            for column in &mut self.columns {
                column.swap(a, b);
            }
        }
        there
    }
}

/// How a wall's pictures repeat along it. The default is no pattern: one column, every picture laid
/// as it comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    /// The columns along the wall (0 and 1 are one column).
    #[serde(default)]
    pub columns: u8,
    /// The textures of the second column on and, in each, of each layer from the ground up.
    #[serde(default)]
    pub across: [[u16; LAYERS]; MOST_COLUMNS - 1],
    /// How each picture is laid (its order, 0 to 7: the way it turns and flips on the face), by
    /// column and layer.
    #[serde(default)]
    pub orders: [[u8; LAYERS]; MOST_COLUMNS],
}

impl Pattern {
    /// The columns the pattern has.
    pub fn count(&self) -> usize {
        usize::from(self.columns).clamp(1, MOST_COLUMNS)
    }

    /// Whether the wall's pictures are all laid as they come, in one column.
    pub fn is_plain(&self) -> bool {
        self.count() == 1 && self.orders.iter().flatten().all(|&o| o == 0)
    }

    /// The column piece `piece` of the wall is laid with.
    pub fn column_of(&self, piece: usize) -> usize {
        piece % self.count()
    }
}

impl Wall {
    /// The wall's layers and pictures taken apart.
    pub fn grid(&self) -> Grid {
        let layers = self.layer_count();
        Grid {
            heights: (0..layers).map(|l| self.layer_height(l)).collect(),
            columns: (0..self.columns())
                .map(|c| {
                    (0..layers)
                        .map(|l| (self.texture_at(l, c), self.order_at(l, c)))
                        .collect()
                })
                .collect(),
        }
    }

    /// The wall with the layers and pictures of `grid` (at most `LAYERS` and `MOST_COLUMNS` of
    /// them, every column with every layer); the rest of the wall stays.
    pub fn with_grid(mut self, grid: &Grid) -> Self {
        self.more = [WallBand::default(); MORE_BANDS];
        self.pattern = Pattern {
            columns: grid.columns.len() as u8,
            ..Pattern::default()
        };
        for (layer, &height) in grid.heights.iter().enumerate() {
            self = self.with_layer_height(layer, height);
        }
        for (c, column) in grid.columns.iter().enumerate() {
            for (l, &(texture, order)) in column.iter().enumerate() {
                self = self.with_texture_at(l, c, texture);
                self.pattern.orders[c][l] = order;
            }
        }
        self
    }

    /// The height of `layer` (0 is the lowest), in millimetres.
    pub fn layer_height(&self, layer: usize) -> i32 {
        match layer {
            0 => self.height,
            _ => self.more[layer - 1].height,
        }
    }

    /// The wall with `layer`'s height set.
    pub fn with_layer_height(mut self, layer: usize, height: i32) -> Self {
        match layer {
            0 => self.height = height,
            _ => self.more[layer - 1].height = height,
        }
        self
    }

    /// The columns the wall's pictures make along it.
    pub fn columns(&self) -> usize {
        self.pattern.count()
    }

    /// The layers the wall has: the first and the bands above it.
    pub fn layer_count(&self) -> usize {
        1 + self.more_bands().len()
    }

    /// The texture of `layer` (0 is the lowest) in `column` (0 is the wall's own).
    pub fn texture_at(&self, layer: usize, column: usize) -> u16 {
        match (column, layer) {
            (0, 0) => self.texture,
            (0, _) => self.more[layer - 1].texture,
            _ => self.pattern.across[column - 1][layer],
        }
    }

    /// The wall with `layer`'s texture in `column` set.
    pub fn with_texture_at(mut self, layer: usize, column: usize, texture: u16) -> Self {
        match (column, layer) {
            (0, 0) => self.texture = texture,
            (0, _) => self.more[layer - 1].texture = texture,
            _ => self.pattern.across[column - 1][layer] = texture,
        }
        self
    }

    /// How `layer`'s picture in `column` is laid.
    pub fn order_at(&self, layer: usize, column: usize) -> u8 {
        self.pattern.orders[column][layer]
    }

    /// The wall with the number of columns set (the new ones start with the first column's
    /// pictures, laid as its are).
    pub fn with_columns(mut self, columns: usize) -> Self {
        let columns = columns.clamp(1, MOST_COLUMNS);
        let before = self.columns();
        self.pattern.columns = columns as u8;
        for column in before..columns {
            for layer in 0..LAYERS {
                let first = self.texture_at(layer, 0);
                self = self.with_texture_at(layer, column, first);
                self.pattern.orders[column][layer] = self.pattern.orders[0][layer];
            }
        }
        self
    }

    /// Why the pictures of the wall's columns cannot be laid, if they cannot: a column with no
    /// texture in a layer the wall has, or an order out of range.
    pub fn check_pattern(&self) -> Result<(), EditError> {
        let layers = self.layer_count();
        if usize::from(self.pattern.columns) > MOST_COLUMNS {
            return Err(EditError::new(format!(
                "a wall has {MOST_COLUMNS} columns at most"
            )));
        }
        for column in 0..self.columns() {
            for layer in 0..layers {
                if column > 0 && self.texture_at(layer, column) == 0 {
                    return Err(EditError::new(format!(
                        "column {} has no texture in layer {}",
                        column + 1,
                        layer + 1
                    )));
                }
                if self.order_at(layer, column) >= ORDERS {
                    return Err(EditError::new(format!(
                        "the picture of column {} in layer {} is laid with order {}, 0 to {} are the orders",
                        column + 1,
                        layer + 1,
                        self.order_at(layer, column),
                        ORDERS - 1
                    )));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Wall {
        let mut wall = Wall {
            texture: 5,
            height: 3000,
            ..Wall::default()
        };
        wall.more[0] = WallBand {
            height: 3000,
            texture: 6,
        };
        wall
    }

    #[test]
    fn a_plain_wall_has_one_column_and_no_pattern() {
        let wall = tree();
        assert_eq!(wall.columns(), 1);
        assert!(wall.pattern.is_plain());
        assert_eq!(wall.layer_count(), 2);
        assert_eq!(wall.texture_at(1, 0), 6);
        assert!(wall.check_pattern().is_ok());
    }

    #[test]
    fn new_columns_start_like_the_first_and_pieces_cycle() {
        let wall = tree().with_columns(2).with_texture_at(0, 1, 9);
        assert_eq!(wall.columns(), 2);
        assert_eq!(wall.texture_at(0, 1), 9);
        assert_eq!(wall.texture_at(1, 1), 6);
        let columns: Vec<usize> = (0..5).map(|k| wall.pattern.column_of(k)).collect();
        assert_eq!(columns, [0, 1, 0, 1, 0]);
        assert!(!wall.pattern.is_plain());
    }

    #[test]
    fn a_column_without_a_texture_or_with_a_bad_order_is_refused() {
        let wall = tree().with_columns(3).with_texture_at(1, 2, 0);
        assert!(wall.check_pattern().unwrap_err().0.contains("column 3"));
        let mut wall = tree();
        wall.pattern.orders[0][1] = 9;
        assert!(wall.check_pattern().unwrap_err().0.contains("order 9"));
    }

    #[test]
    fn a_layer_the_wall_lacks_needs_no_texture() {
        let wall = Wall {
            texture: 5,
            ..Wall::default()
        }
        .with_columns(2);
        assert_eq!(wall.layer_count(), 1);
        assert!(wall.check_pattern().is_ok());
    }

    /// Two columns of two layers, every cell its own picture and order.
    fn grid() -> Grid {
        Grid {
            heights: vec![3000, 2000],
            columns: vec![vec![(5, 0), (6, 1)], vec![(7, 2), (8, 3)]],
        }
    }

    #[test]
    fn a_wall_taken_apart_and_put_together_is_the_same_wall() {
        let wall = tree().with_grid(&grid());
        assert_eq!(wall.grid(), grid());
        assert_eq!(wall.with_grid(&wall.grid()), wall);
        assert!(wall.check_pattern().is_ok());
        // One plain column stays what it was built as.
        let plain = tree();
        assert!(plain.with_grid(&plain.grid()).pattern.is_plain());
    }

    #[test]
    fn columns_are_repeated_taken_away_and_moved_with_all_their_layers() {
        let mut g = grid();
        assert!(g.repeat_column(0));
        assert_eq!(g.columns[1], g.columns[0]);
        assert!(g.swap_columns(1, 2));
        assert_eq!(g.columns[1], vec![(7, 2), (8, 3)]);
        assert!(g.take_column(0));
        assert_eq!(g.columns, [vec![(7, 2), (8, 3)], vec![(5, 0), (6, 1)]]);
        assert!(g.take_column(0) && !g.take_column(0));
        while g.columns.len() < MOST_COLUMNS {
            assert!(g.repeat_column(0));
        }
        assert!(!g.repeat_column(0));
        assert!(!g.swap_columns(0, MOST_COLUMNS));
    }

    #[test]
    fn layers_are_added_taken_away_and_moved_in_every_column() {
        let mut g = grid();
        assert!(g.add_layer_over(0, 9));
        assert_eq!(g.heights, [3000, NEW_LAYER, 2000]);
        assert_eq!(g.columns[1], [(7, 2), (9, 0), (8, 3)]);
        assert!(g.swap_layers(0, 2));
        assert_eq!(g.heights, [2000, NEW_LAYER, 3000]);
        assert_eq!(g.columns[0], [(6, 1), (9, 0), (5, 0)]);
        assert!(g.take_layer(1));
        assert_eq!(g.columns[0], [(6, 1), (5, 0)]);
        assert!(g.take_layer(1) && !g.take_layer(0));
        while g.layers() < LAYERS {
            assert!(g.add_layer_over(0, 1));
        }
        assert!(!g.add_layer_over(0, 1));
    }
}
