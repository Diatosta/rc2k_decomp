//! The columns of a wall line: a wall whose pictures repeat in a pattern along it (a tree wall of
//! two trunks and two crowns, say) lays piece 0 with the first column's pictures, piece 1 with the
//! second's, and so on round again. The first column's pictures are the wall's own (`Wall::texture`
//! and the bands above); the others, and how each picture is turned, are kept here.

use super::lines::MORE_BANDS;
use serde::{Deserialize, Serialize};

/// The layers a wall has most (the first and the bands above it).
pub const LAYERS: usize = 1 + MORE_BANDS;
/// The columns a pattern has most.
pub const MOST_COLUMNS: usize = 4;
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
}
