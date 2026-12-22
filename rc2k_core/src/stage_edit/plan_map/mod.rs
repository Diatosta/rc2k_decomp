//! The exact planar map: line segments in whole numbers go in, the planar arrangement they make comes out
//! (every crossing a vertex, every face with the edges around it, each face tagged with the input regions
//! that cover it), and a face can be cut into triangles and four-cornered cells fit for the course.
//!
//! No decision here is made on a float and none uses a tolerance: every test is a sign of an integer
//! product, so the same input gives the same bytes on every machine, wasm32 included.
//!
//! # Unit and bounds
//!
//! A coordinate is a whole number of the course's own grid, 1/65536 m (the course format's fixed point,
//! `image`'s unit), so 1 unit is 15 micrometres and the largest allowed coordinate, 2^31 units, is 32.8 km
//! from the origin: wider than any stage. With coordinates at most 2^31 in size every difference is at most
//! 2^32, every product 2^64 and every crossing's numerators below 2^100, so all arithmetic is in `i128`
//! without overflow. Input past the bounds ([`COORD_LIMIT`], [`MAX_SEGMENTS`]) is refused with a reason,
//! as is a map that would grow past [`MAX_PIECES`] edges while crossings are resolved.
//!
//! # How crossings are made whole
//!
//! Crossing points are not whole numbers, so the arrangement is made by iterated snap rounding (Hobby,
//! Halperin and Packer): the points that matter (every end and every crossing, the latter rounded to the
//! nearest grid point, halves upward) are *hot*; every segment that passes through the unit square around a
//! hot point is bent through it; and this is repeated until no two edges meet other than at a shared end.
//! An edge therefore moves by at most about one unit (15 micrometres) where it is bent, and by nothing
//! where crossings fall on grid points. Segments that overlap, or whose end lies on another, are joined
//! the same way, and edges that become equal are one edge.
//!
//! # Regions
//!
//! A segment may belong to a region (an id of the caller's). A region is the set of its rings, each ring a
//! closed chain of segments with the region's inside on the *left* of the direction from `from` to `to`
//! (counter-clockwise for an outer ring, clockwise for a hole). A face is covered by a region where the
//! region's winding number around it is not zero. A segment with no region is only a cut: it splits faces
//! and covers nothing. A region whose segments do not close up is refused.

mod arrangement;
mod exact;
mod quadtree;
mod snap;
mod triangulate;

#[cfg(test)]
mod tests;

pub use arrangement::build;
pub use exact::orient;
pub use triangulate::{Cell, improve};

/// Largest absolute value of a coordinate, in grid units (2^31, 32.8 km).
pub const COORD_LIMIT: i64 = 1 << 31;
/// Most segments taken in.
pub const MAX_SEGMENTS: usize = 1 << 22;
/// Most edge pieces alive at once while crossings are resolved (the budget that stops a map whose crossings
/// would multiply without end).
pub const MAX_PIECES: usize = 1 << 24;
/// Most snap-rounding passes before the map is refused as not settling.
pub const MAX_PASSES: usize = 64;

/// A refusal, with its reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanError(pub &'static str);

/// A point of the grid. Ordered by x, then y.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pt {
    pub x: i64,
    pub y: i64,
}

impl Pt {
    pub const fn new(x: i64, y: i64) -> Pt {
        Pt { x, y }
    }
}

/// One input segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub from: Pt,
    pub to: Pt,
    /// The region whose inside is on the left of `from` to `to`; `None` for a cut.
    pub region: Option<u32>,
}

/// An edge of the map: a straight piece between two vertices, no vertex in between, no other edge across.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// Vertex ids, `from` the smaller point.
    pub from: u32,
    pub to: u32,
    /// The face on the left of `from` to `to`, `None` for the outside of everything.
    pub left: Option<u32>,
    /// The face on the right.
    pub right: Option<u32>,
    /// Per region, how much the winding number around the left face exceeds the right's (not zero, by region).
    pub regions: Vec<(u32, i32)>,
}

/// A bounded face: a region of the plane with no edge through it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    /// The outer boundary as vertex ids, counter-clockwise. A vertex the boundary touches twice, or a
    /// dangling edge inside the face, is listed as often as it is walked.
    pub outer: Vec<u32>,
    /// The boundaries of what lies inside the face and is not part of it (islands of other faces and of
    /// loose edges), clockwise.
    pub holes: Vec<Vec<u32>>,
    /// Twice the face's area, in grid units squared.
    pub area2: i128,
    /// The regions that cover the face, with the winding number around it (not zero), by region.
    pub cover: Vec<(u32, i32)>,
}

impl Face {
    /// Whether the region covers this face.
    pub fn covered_by(&self, region: u32) -> bool {
        self.cover.binary_search_by_key(&region, |c| c.0).is_ok()
    }
}

/// The planar map.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PlanMap {
    /// The vertices, sorted.
    pub vertices: Vec<Pt>,
    /// The edges, sorted by their vertices.
    pub edges: Vec<Edge>,
    /// The bounded faces, in the order their first edge comes.
    pub faces: Vec<Face>,
}

impl PlanMap {
    /// The face cut into triangles (counter-clockwise, vertex ids), using every vertex of its boundary.
    pub fn triangulate(&self, face: usize) -> Result<Vec<[u32; 3]>, PlanError> {
        triangulate::triangulate(self, face)
    }

    /// The face cut into four-cornered convex cells where two triangles make one and triangles where not.
    pub fn cells(&self, face: usize) -> Result<Vec<Cell>, PlanError> {
        let mut triangles = self.triangulate(face)?;
        triangulate::improve(&self.vertices, &mut triangles);
        Ok(triangulate::pair(&self.vertices, &triangles))
    }
}
