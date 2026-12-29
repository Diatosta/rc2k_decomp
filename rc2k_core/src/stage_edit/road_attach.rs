//! A road line's end attached to another road line: the end's point lies on the other road's
//! middle, anchored to one of that road's points (the last one at or before the place) and a way
//! from it along the road, at the road's height there. It follows the road when it is moved,
//! reshaped or given other heights, and above all follows its anchor point (`resolve`): moving the
//! point carries the end. The point is not moved, lifted or taken away on its own while it is
//! attached (`refusal`); detaching it (clearing `LinePoint::attach`) leaves it where it is. Points
//! are numbered by place in their line, so an edit that puts a point into the host road, takes
//! one away or turns it round keeps its attached ends on the same points (`renumber`).

use serde::{Deserialize, Serialize};

/// What a road line's end is attached to: the road line (its number), the point of it that
/// carries the end (counted from 0 in the line) and the way from that point along the road, in
/// millimetres (negative: back along it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attach {
    pub road: u32,
    pub point: u32,
    pub from: i32,
}
