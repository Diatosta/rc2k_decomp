//! The looks a road line's stage is laid with. A picture laid from the world's x and z does not turn
//! with a road: the road's own picture is given a texture laid by the corners (`turned_look`). The
//! textures made for it are the stage's own, past the first 256, each made once. Also the turns of
//! the pictures beside a road (`PictureTurn`).

use serde::{Deserialize, Serialize};

/// How a picture beside a road is turned against the road, as the game's own stages turn theirs:
/// `Along` is how a road line lays them unless asked otherwise (the picture's right along the road,
/// its edge on the road's side), the others turn or mirror that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureTurn {
    #[default]
    Along,
    /// The picture turned a quarter, so that its right runs across the road.
    Across,
    /// Along, the picture reversed along the road.
    AlongMirrored,
    /// Across, with the picture reversed along the road before it is turned.
    AcrossMirrored,
}

/// The turns of the pictures beside a road: the verge's, the sidewalk's, the ground's and the kerb's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureTurns {
    pub verge: PictureTurn,
    pub sidewalk: PictureTurn,
    pub ground: PictureTurn,
    pub kerb: PictureTurn,
}

impl PictureTurns {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
