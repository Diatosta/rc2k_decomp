//! A secondary road closed to cars where it ends on another road, as the game's stages close the
//! roads that leave their route: a Road Closed barrier across the road a few metres in from the
//! junction, read from the junction. The barrier is the road's own (`LinePoint::closed` on the end
//! point): it is made again from the road as it is at every Apply, so no line of its own has to be
//! kept in step with the road.
//!
//! The game's barrier (stage 26, Cringle, the model; the others are alike): a concrete bar 1.0 m
//! high and 0.57 m thick across the road, and on its far edge one Road Closed board 4 m long and
//! 1.5 m high, whatever the road's width (530 of the game's 538 boards stand alone); a loose row of
//! traffic cones (object kind `CONE`) a few metres in front of it on some stages. Here the bar runs
//! straight across and each end goes on to the wall that lines that side of the road (a fence, a
//! wall, a tree wall), or stops just past the road's edge where there is none. Its look is the
//! built-in wall look "Road closed" (`wall_preset`); the board is the wall's own (`wall_board`).

use serde::{Deserialize, Serialize};

/// A road's end closed to cars: how far from the edge of the road met the barrier stands (none is
/// `DEFAULT_FROM_EDGE`), in millimetres, and whether traffic cones stand in front of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_edge: Option<i32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub cones: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}
