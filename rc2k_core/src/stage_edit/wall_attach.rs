//! A wall line's end attached to an end of another wall line (`LinePoint::attach_end`): the point
//! stands exactly where the other line's end stands as it is laid (`laid_place`: a line that snaps
//! stands on the ground's corner, a line tied to a road where its tie puts it), with its foot at that
//! end's height (`foot_height`). It goes with that end in the same step (`resolve`); it is not
//! snapped, moved, lifted or taken away on its own while it is attached (`refusal`), and the rest of
//! its line is laid as before.
//!
//! What it can be attached to is any end of a run of the other line (`ends_of`): the line's start
//! and end, and, where the line is cut (a line tied to a road stops at the junctions' openings), the
//! two ends at each cut. An end at a cut is named by the cut's number, which is kept on the same
//! place when the line is laid again with more or fewer cuts (`follow_gaps`).
//!
//! An end depends on one other end only, not on the rest of that line: two walls may close a loop
//! by both their ends, and only ends attached to each other in a ring are refused.

use serde::{Deserialize, Serialize};

/// An end of a run of a line, as the line's points go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunEnd {
    Start,
    End,
}

/// An end of a wall line that another line's end is attached to: the line (its number) and its
/// start or its end; with `gap`, the end at that cut of the line (counted from 0) instead: `End` is
/// where the line stops before the cut, `Start` where it goes on after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachEnd {
    pub line: u32,
    pub end: RunEnd,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<u32>,
}
