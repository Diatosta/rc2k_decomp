//! Where the route of a stage's main road lies along its line: the start line, the finish line and
//! the checkpoints between and around them.
//!
//! The route is the game's chain of checkpoints, about a tile apart: `RUN_UP` of them before the
//! start line (the cars of a race start that many back at the most: a car starts its number halved
//! checkpoints before the start line), the timed stretch, and `RUN_OUT` after the finish line (where
//! a car slows down). A road line lays them one of two ways (`RoadEnds`):
//!
//! - `PastPoints` (what a line from before this choice has): the start line is on the first point
//!   and the finish line on the last, and the road goes on straight beyond both for the run-up and
//!   the run-out;
//! - `AtPoints`: the road ends at the line's first and last points, and the run-up and the run-out
//!   are inside the line. The start line is a run-up's length after the first point and the finish
//!   line a run-out's length before the last, unless a point is marked as the start or the finish
//!   (`RouteEnd`), which then is. A line too short for that is refused with the length it needs.

use serde::{Deserialize, Serialize};

/// How a main road's ends lie against its line's first and last points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadEnds {
    /// The start line on the first point, the finish line on the last, the run-up and the run-out
    /// laid straight on beyond them. What a lines file that does not say has.
    #[default]
    PastPoints,
    /// The road ends at the first and last points; the run-up and the run-out are inside the line.
    AtPoints,
}

impl RoadEnds {
    pub fn is_default(&self) -> bool {
        *self == RoadEnds::PastPoints
    }
}

/// The end of the route a point of the main road is marked as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteEnd {
    /// The start line is here.
    Start,
    /// The finish line is here.
    Finish,
}
