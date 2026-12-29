//! The blend where a road's pictures change: when a section gives the road, its verge or its
//! sidewalk a different picture from the section before, the faces just before the change can
//! show the new picture over their own, a little more with each cut across the road, so that the
//! change fades in instead of cutting. The game's own way to blend two pictures on one face is a
//! second picture with an opacity at each corner (`road_over`); this works out which picture and
//! how much of it each cut across the road has.
//!
//! The blend runs up to the section's start (the new picture is whole there, and the faces after
//! it have it as their own), over the blend length of that section or the section before,
//! whichever is shorter. A face that already has a picture over its own keeps it.

use serde::{Deserialize, Serialize};

/// The blend length a section's blend starts with, in millimetres.
pub const DEFAULT_BLEND_LENGTH: i32 = 6000;
/// A road line's setting for the blend where pictures change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureBlend {
    /// Whether the pictures blend where a section changes them.
    pub on: bool,
    /// The way along the road over which they blend, in millimetres.
    pub length: i32,
}

impl Default for PictureBlend {
    fn default() -> Self {
        Self {
            on: false,
            length: DEFAULT_BLEND_LENGTH,
        }
    }
}

impl PictureBlend {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
