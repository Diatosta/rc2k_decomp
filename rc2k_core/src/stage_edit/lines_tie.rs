//! A line tied to a road line: a wall or a row of poles that runs along a road of a stage made by
//! the editor, at a distance from the road's edge. The tie is kept as the road's line number, the
//! side (or both sides), the stretch of road (the ways along it) and the distance; the line's points
//! are what the tie works out from the road as it is, so a road that moves takes its tied lines with
//! it when it is applied (`retie`). On both sides the line is two runs: the right side's, then the
//! left side's, each walked the way the road runs.
//!
//! The rule at the places a line may not run: where a road that meets this one on the line's side
//! takes its mouth, and where the road makes a ford, the line is cut (it stops short of the place
//! and goes on beyond it), so that a wall never stands across a road or in the water. On the side
//! no road leaves the line goes on along the road's edge, round a square corner of the road's own
//! by one corner of its own on either side. At a junction the line stops where the
//! corner begins to turn, at the line's own way out (`tie_corner`); a line that goes round the
//! corners (`Tie::round`) follows each corner round to the road that leaves there, and ends in the
//! corner's middle where a line of its kind tied to that road goes round the corner too (its mate),
//! else where the corner ends on that road. A stretch left between two such places that is shorter
//! than `LEAST_PIECE` is left out too.

use super::road_line::RoadSide;
use serde::{Deserialize, Serialize};

/// The side of the road a tied line runs on: one side, or both (the line is then a run on each).
/// The file writes it as the road's side is written, with `both` for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TieSide {
    Right,
    Left,
    Both,
}

impl From<RoadSide> for TieSide {
    fn from(side: RoadSide) -> Self {
        match side {
            RoadSide::Right => TieSide::Right,
            RoadSide::Left => TieSide::Left,
        }
    }
}

/// What a line is tied to: the road line, the side of the road (or both), the stretch (the ways
/// along the road it runs from and to, in millimetres) and the distance from the road's edge (from
/// its sidewalk's outer edge where it has one), in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tie {
    pub road: u32,
    pub side: TieSide,
    pub from: i32,
    pub to: i32,
    pub distance: i32,
    /// Whether the line goes round the corners of the junctions on its side (`retie`); else it
    /// stops where each corner begins to turn. A file that does not name it does not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn a_tie_side_is_written_as_a_word_and_the_old_words_still_read() {
        #[derive(Deserialize, Serialize)]
        struct File {
            tie: Tie,
        }
        let read = |side: &str| -> Tie {
            let text = format!(
                "[tie]\nroad = 1\nside = \"{side}\"\nfrom = 0\nto = 5000\ndistance = 3000\n"
            );
            toml::from_str::<File>(&text).unwrap().tie
        };
        assert_eq!(read("right").side, TieSide::Right);
        assert_eq!(read("left").side, TieSide::Left);
        assert_eq!(read("both").side, TieSide::Both);
        let both = read("both");
        let text = toml::to_string(&File { tie: both }).unwrap();
        assert!(text.contains("side = \"both\""), "{text}");
    }
}
