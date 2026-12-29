//! A board standing on a wall block's top, like the game's Road Closed barriers: one board of its
//! own size (never stretched), on the block's far edge (the side away from where the wall is read),
//! in the middle of the line or where the wall says. The game's barriers have one board each: of its
//! 538 Road Closed boards, 530 stand alone, whatever the road's width.

use serde::{Deserialize, Serialize};

/// The board of a wall: its two pictures (textures of the stage's table), how the pictures are laid
/// on the faces (`wall_pattern` orders), the height and the length of the board, and where along the
/// line its middle stands, in millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallBoard {
    /// The picture read from the wall's front.
    pub front: u16,
    /// The picture seen from behind.
    pub back: u16,
    /// How both pictures are laid on their faces.
    #[serde(default)]
    pub order: u8,
    pub height: i32,
    pub length: i32,
    /// How far along the line from its first point the board's middle stands; none: the middle of
    /// the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i32>,
}
