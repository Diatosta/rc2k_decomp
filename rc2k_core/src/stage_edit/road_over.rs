//! The picture over a road's strips and how it fades: a road line's road, verge, sidewalk top and
//! ground may each have a picture laid over their own (it is the look's second picture), shown by
//! an opacity at each corner of the strip's faces. A strip fades across its width: `Fade` is the
//! opacity at the strip's edge nearer the road and at the edge farther from it, so a sidewalk
//! that is clear at the kerb and full at its outer edge blends the picture in as it goes.
//!
//! The kerb's slope lives here too: `kerb_run` is how far out from the road's edge the kerb's top
//! lies for an angle between the road and the kerb's face.

use super::over::OPAQUE;
use serde::{Deserialize, Serialize};

/// The angle Port Soderick's kerbs have (their faces are 53 degrees from flat).
pub const DEFAULT_KERB_ANGLE: i32 = 127;

/// The opacity of the picture over a strip at its two long edges (0 clear .. 255 full): across
/// the strip it goes from one to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fade {
    /// At the edge nearer the road.
    pub inner: u8,
    /// At the edge farther from the road.
    pub outer: u8,
}

impl Default for Fade {
    /// The picture shows whole.
    fn default() -> Self {
        Self {
            inner: OPAQUE,
            outer: OPAQUE,
        }
    }
}

impl Fade {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The fades of a road's strips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fades {
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub road: Fade,
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub verge: Fade,
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub sidewalk: Fade,
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub ground: Fade,
}

impl Fades {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
