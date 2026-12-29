//! The edges drawn in a road's picture: the grass, the dirt or the painted line a picture has along
//! its sides, as a share of the picture's width.
//!
//! A road that meets another shows its drawn edges only where the road has an edge: they follow the
//! kerbs round a junction's corners and none is drawn across the mouth of a side road
//! (`junction_middle`). The shares are measured from the picture once, when it is chosen, and kept
//! with the road's section: what a stage builds never depends on the pictures an install has.

use serde::{Deserialize, Serialize};

/// The most of a picture's width a drawn edge takes, in percent: some of the road's inside is left
/// between two.
pub const MOST: u8 = 40;

/// How much of the width of a section's road picture is a drawn edge, in percent, on the driver's
/// left and right (0 is none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "Text", into = "Text")]
pub struct DrawnEdges {
    pub left: u8,
    pub right: u8,
}

/// The edges as a file has them.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    left: u8,
    right: u8,
}

impl TryFrom<Text> for DrawnEdges {
    type Error = String;

    fn try_from(t: Text) -> Result<Self, String> {
        if t.left > MOST || t.right > MOST {
            return Err(format!(
                "a road picture's drawn edge is {MOST} percent of its width at the most, not {}",
                t.left.max(t.right)
            ));
        }
        Ok(Self {
            left: t.left,
            right: t.right,
        })
    }
}

impl From<DrawnEdges> for Text {
    fn from(e: DrawnEdges) -> Self {
        Self {
            left: e.left,
            right: e.right,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_keeps_the_edges_and_refuses_ones_too_wide() {
        let text = toml::to_string(&DrawnEdges { left: 7, right: 40 }).unwrap();
        let read: DrawnEdges = toml::from_str(&text).unwrap();
        assert_eq!(read, DrawnEdges { left: 7, right: 40 });
        let wrong = toml::from_str::<DrawnEdges>("left = 41\nright = 0").unwrap_err();
        assert!(wrong.to_string().contains("40 percent"), "{wrong}");
        assert!(toml::from_str::<DrawnEdges>("left = 4").is_err());
    }
}
