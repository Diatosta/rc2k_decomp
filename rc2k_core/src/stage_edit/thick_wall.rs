//! A wall with thickness: a solid block along a path, made of two upright sides the thickness
//! apart (centred on the path, or all to one side of it), a top and the two end caps. The corners are mitred, so that the
//! sides meet without gaps where the path bends. Shared by the New wall tool and the Lines tool's
//! fences.

use serde::{Deserialize, Serialize};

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
