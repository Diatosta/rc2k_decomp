//! The road network: the stage's road lines read into a graph before anything is laid.
//!
//! A *place* is where roads meet: centre lines cross, a road's end lies on another road, ends meet,
//! an end is attached to a road (`road_attach`), or a road simply ends (a dead end). A place has
//! *legs*, one for each way a road leaves it: a road passing through gives two, a road ending
//! there one. The legs say which road, which way along it, at which angle and whether it is the
//! road's end. The roads of a place are put in *claim order*: the main road first, then a road that
//! goes on through the place before one that ends there, and of two alike the older line (the lower
//! number); a place may name the road that runs through it, which goes first whatever the rule says
//! (`PlaceOverride`, kept by the lines file, keyed by a road and a way so that editing other lines
//! does not lose it). Only a road that goes on through the place can be named, and not where the
//! main road is: the main road always runs through.
//!
//! Places whose regions touch are one *patch*: the stretch of each road in which any band of it lies
//! on, or within the blend of, a band of another road, together with the outline of the stretches.
//! A road leaves a patch where nothing of another road reaches it any more.
//!
//! This only reads the lines: nothing here lays a face. Everything is worked out with the four
//! operations, square roots and the portable maths, so the same roads make the same network on
//! every machine.

/// What names a place in a lines file: a road and a way along it, in millimetres. The road is the
/// lowest line number of those at the place and the way is where the place is along it, so that
/// editing the other lines does not move the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceKey {
    pub road: u32,
    pub way_mm: i32,
}

/// What a place is told: the road that runs through it, whatever the order says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceOverride {
    pub at: PlaceKey,
    pub runs_through: u32,
}
