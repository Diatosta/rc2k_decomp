//! A small bridge where a stream line passes under a road: the road keeps its height and its faces
//! (they are the deck), the stream's channel runs on under them, dipped so that there is room under
//! the road, and the channel's two mouths at the road's edges are closed by stone walls with an arch
//! picture over the opening (the way the game's own culverts are made, as a picture whose arch is
//! see-through). Nothing under or beside the deck is driven on (the game's own bridges are the same).
//!
//! This module holds the rules that need no faces: where a stream crosses a road, whether a bridge
//! fits there (and if not, how far off it is), the deck's heights and how the water dips toward it.
//! `stream` lays the channel and the walls with them.

use super::look::Look;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// The headroom between the water and the road above it, in millimetres.
pub const HEADROOMS: RangeInclusive<i32> = 600..=4000;
/// The headroom a new bridge has, in millimetres.
pub const DEFAULT_HEADROOM: i32 = 1500;
/// How a stream passes under a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    /// How far above the water the road lies where the stream passes under it, in millimetres.
    pub headroom: i32,
    /// The picture over the opening of each mouth (its arch is see-through).
    pub arch: Look,
    /// The picture of the stone beside the opening.
    pub stone: Look,
}

impl Default for Bridge {
    fn default() -> Self {
        Self {
            headroom: DEFAULT_HEADROOM,
            arch: Look::default(),
            stone: Look::default(),
        }
    }
}

impl Bridge {
    /// Why the bridge's numbers are past what a bridge may have, if they are (the pictures are looked
    /// at by `problem`). The banks may be any width: a narrow bank is a steeper one.
    pub fn limit_problem(&self, label: &str) -> Option<String> {
        if !HEADROOMS.contains(&self.headroom) {
            return Some(format!(
                "{label}: the bridge's headroom is {} mm, it must be {} to {}",
                self.headroom,
                HEADROOMS.start(),
                HEADROOMS.end()
            ));
        }
        None
    }
}
