//! A fence line that snaps to the ground's corners: each point of the line goes to the nearest
//! corner of the ground within a reach, and between two such corners the line follows the ground's
//! own edges, so that the wall stands on edges the faces already have and divides nothing
//! (`lines_snap`). Points that stand at one place (a builder's own copies of a corner) are one corner.
//! The way between two corners is the one over edges that keeps nearest to the drawn line, inside a
//! corridor as wide as the reach on each side of it, the shortest of those; where the corridor holds
//! none it is widened to half the stretch's length, and only where no way over edges joins the two
//! corners at all is the stretch refused (`Refused`): a snapped wall never stands across faces.
//! A point the line leaves free (`LinePoint::free`) stays where it is, and the stretches to and
//! from it run straight, as a wall that does not snap (they may cross faces); so does a point no
//! corner is within reach of (`Followed::laid`), which the editor tells.

/// The default reach, in millimetres, within which a point of a line is taken to a corner.
pub const DEFAULT_REACH: i32 = 3000;
/// The least and the most reach, in millimetres.
pub const LEAST_REACH: i32 = 100;
pub const MOST_REACH: i32 = 20_000;
