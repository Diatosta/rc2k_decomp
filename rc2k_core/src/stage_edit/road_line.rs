//! A road line: the line of points the whole road of a stage made by `new_stage` follows. Building
//! it makes the stage again: the road, its verges and the ground beside them laid along the line
//! on flat ground, the route (checkpoints, timed places, a run-up and a run-out), the replay cameras
//! and the route's map picture.
//!
//! The road's centre is the line's own curve (`lines::curve`); the main road's route lies along it as
//! `road_route` says (its run-up and run-out inside the line, or, for a road from before that choice,
//! straight on before its first point and after its last). Along it the road is cut across at places a face apart
//! (closer in bends, so that a bend is not a corner); at each place the cross-section is eight points
//! (the ground out to a skirt, the verge, the road, the same on the other side) and the faces are
//! the quadrilaterals between two places (a sidewalk on a side adds two points and two bands there: the
//! kerb's face and the sidewalk's top; `road_sections`). A face never spans more than `MOST_FACE_SPAN` metres, so
//! that the game finds the ground of a face from the cell the car is in.
//!
//! The ground each side is as wide as a bend and the rest of the road leave room for: on the inside of
//! a bend it cannot be wider than the bend's radius, and it is not laid where another part of the
//! road passes near. A line that bends so sharply, or comes so near itself, that not even the verge
//! has room is refused, with the place named.
//!
//! The road's height follows the line's points that fix one (`LinePoint::height`, metres above
//! nothing: the same measure as the stage's flat ground, `HEIGHT`). Between them the height is a
//! monotone cubic through the points (level at the ends and at every crest and dip, so no overshoot
//! and no kink), the road is level across, and the verge keeps the road's height. The land each
//! side goes from the verge's edge to the stage's flat height, or to the height its section sets,
//! as one surface with the land of the other roads (`land_ease`). A road may climb at any grade: only two points that fix
//! different heights at one place (a step with no way along it) are refused. A line with no height fixed is flat, as it always was. Everything is worked out with the four basic
//! operations and square roots, which every machine does alike, so the same line makes the same
//! course bytes everywhere.

use super::EditError;
use super::build::TWO_SIDED;
use super::check::{CHECK, FIRST, MOST_FACES, NEXT, TIMED};
use super::image::{
    CAMERA_FIRST, CAMERA_SECOND, CHAIN, CHAIN_BACK, CourseImage, Point, UNIT, dword, is_drawn,
};
use super::junction_patch::{self, PictureRecords};
use super::land_ease::{self, LandAlong, LandCut};
use super::land_fill;
use super::land_grain::{self, DEFAULT_LAND_STEP, Grain, land_reach_in_force};
use super::lines::{Line, LinePoint, Spec, bends, curve_tagged};
use super::look::{AddedFace, Look, switch};
use super::new_stage::{
    BEND, HEIGHT, MARK_18, MARK_24, MOST_SPAN, MOST_TIMED, RUN_UP, STRAIGHT, TILE, header, marker,
    plain,
};
use super::placement;
use super::road_blend::PictureBlend;
use super::road_ford::{self, Dip, FordPlan, MOST_LIFT, WET_FROM};
use super::road_fork_ground;
use super::road_height;
use super::road_hub;
use super::road_junction::{self, Plan};
use super::road_looks;
use super::road_network::PlaceOverride;
use super::road_over::{self, Fade};
use super::road_rivals::{Footprint, Rivals};
use super::road_route::{self, Placed, RoadEnds, RouteEnd};
use super::road_sections::{Along, Cross, EASE, RoadSection};
use super::road_work::RoadWork;
use super::route_map::{self, RouteDrawn};
use super::trouble::{self, Warning, Where};
use crate::math::portable;
use rc2k_roadkit::camera;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// The metres between two checkpoints, about (the stages' own).
const CHECKPOINT_STEP: f64 = TILE as f64;
/// The fewest and the most a road's half width, a verge and a split spacing are, in millimetres.
pub const HALF_WIDTHS: std::ops::RangeInclusive<i32> = 2000..=10_000;
pub const VERGES: std::ops::RangeInclusive<i32> = 500..=10_000;
/// The heights a point of a road line may fix, in millimetres: the stage's world box, as for the
/// ground plan (the course holds a height in the same 32 bits of 1/65536 metre).
pub const HEIGHTS: std::ops::RangeInclusive<i32> =
    -super::lines::MOST_DISTANCE..=super::lines::MOST_DISTANCE;
pub const LEAST_SPLIT: i32 = 100_000;
/// The kerb radius a road's junction corners may be given, in millimetres: none (a sharp corner) to
/// 60 m (about the most a corner can meet before the roads' edges that bound the arc run out), and
/// the radius a road has unless set.
pub const KERB_RADII: std::ops::RangeInclusive<i32> = 0..=60_000;
pub const DEFAULT_KERB_RADIUS: i32 = 3000;
/// The blend length a road's junctions may be given, in millimetres: 1 m (nearly abrupt) to 60 m
/// (a long easing), and the length a road has unless set.
pub const BLEND_LENGTHS: std::ops::RangeInclusive<i32> = 1000..=60_000;
pub const DEFAULT_BLEND_LENGTH: i32 = 8000;
/// The ground's width beyond the verge a road has unless a section says otherwise, in metres, and
/// the least of it where it is not none.
const SKIRT: f64 = 32.0;
const LEAST_GROUND: f64 = 1.0;
/// The most a face spans along either axis, in metres (a cell of the game's ground search is 32).
const MOST_FACE_SPAN: f64 = 30.0;
/// The most turn between two cuts, in radians, and the least and the most distance between cuts.
const MOST_TURN: f64 = 0.25;
/// The places within a step ahead where the bend is looked at for the next cut.
const LOOK_AHEAD: u32 = 8;
/// The metres beyond a bend's arc where its cuts are the arc's own, not the bend measured.
const ARC_MARGIN: f64 = 3.0;
/// The radius of the arc the route takes round a square junction corner, in metres, and the share
/// of a leg's length it may take.
const ROUTE_RADIUS: f64 = 8.0;
const ROUTE_ROOM: f64 = 0.4;
/// The most a square junction corner may turn, in radians (a mitre is that much wider than the road).
pub const MOST_MITRE_TURN: f64 = 2.4;
/// How far from the road the ground of a bend's legs reaches at the least, in metres (a road of the
/// usual widths, its verge and its skirt; a section wider than that widens the zone, `widen_zones`),
/// and the most run of leg either side of a bend whose ground meets.
const ZONE_REACH: f64 = SKIRT + 12.0;
const MOST_ZONE_RUN: f64 = 150.0;
/// The least the inner edge of the road at a bend is from the bend's centre, in metres (the road's
/// half width plus this is the least radius of a bend).
pub const CORNER_EDGE: f64 = 1.0;
/// How near a side road's end must be to a bend's point to start at the bend, in metres (a point put
/// down with the mouse is not exactly on another).
const STREET_REACH: f64 = 1.0;
const LEAST_CUT: f64 = 1.0;
/// A cut laid for a junction is not laid within this of another, in metres.
const FORCED_GAP: f64 = 0.25;
/// How far a cut may be moved onto the place a stronger road's edge crosses the road's middle, as a
/// share of the shorter tile beside it.
const NUDGE_SHARE: f64 = 0.3;
/// A cut of a junction's leg this far beyond where the next cut would be is the next cut, in metres.
const STATION_REACH: f64 = 2.0;
/// The most cuts a road has (seven faces each).
const MOST_CUTS: usize = 40_000;
/// The longest a road can be, in kilometres.
pub(super) const MOST_ROAD_KM: f64 = MOST_CUTS as f64 * CHECKPOINT_STEP / 1000.0;
/// How many cuts are laid between two looks at whether the build was cancelled.
const WORK_LOOK_EVERY: usize = 256;
/// The metres over which the direction is taken, and the bend measured.
const TANGENT_REACH: f64 = 0.5;
const BEND_REACH: f64 = 1.5;
/// Of the radius of a bend, the share the ground's inside edge may be at the most.
const INSIDE_SHARE: f64 = 0.95;
/// The faces of ground across each side of a junction's leg as its hub takes them, and of a side
/// whose land is level (as the banks lay them).
const HUB_GROUND_FACES: usize = 2;
/// The most radius of a bend a point may have, in metres.
pub const MOST_RADIUS: f64 = 1000.0;
/// A part of the road is another road when it is nearer than this share of the way along to it.
const OTHER_ROAD_SHARE: f64 = 0.6;
/// A piece of the road whose way makes more than 120 degrees with a cut's (the cosine) runs back
/// against it: the other leg of a hairpin.
const HAIRPIN_COS: f64 = -0.5;
/// The side of a square of the index the road's parts are looked up in, in metres.
const SQUARE: f64 = 32.0;
/// The checkpoints between two places on the map the markers give, about.
const MAP_ANCHOR_EVERY: usize = 16;
/// The most the road may leave a straight chord between two cuts at a crest or a dip, in metres.
const MOST_SAG: f64 = 0.05;
/// The most the road under a ford may be off the water's level, as a share of the ford's depth.
const MOST_OFF_LEVEL: f64 = 0.25;
/// The metres between the checks of the road along a ford.
const FORD_CHECK_STEP: f64 = 0.25;
/// The metres of road two fords have between them, at least.
const FORD_APART: f64 = 4.0;
/// The cuts across a ford's ramp, at least.
const FORD_CUTS: f64 = 6.0;
/// The widest a face of a ford's water is, in metres (a wide ford has several side by side).
const MOST_WATER_WIDTH: f64 = 24.0;
/// The share of a ford's weight at which the bank's top has been lifted to the water's level all the
/// way.
const LIFT_REACHED: f64 = 0.2;
/// The cross-section's points a cut has without sidewalks, and its bands (the faces between the
/// points).
const POINTS: usize = 8;
const BANDS: usize = POINTS - 1;

/// What a road line makes: its first section (the looks and widths the road has from its first
/// point until another section says otherwise), the ground's picture, and the settings that hold for
/// the whole line. The lines file writes the first section as the first point's `section`
/// (`road_file`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Road {
    /// The section that starts at the line's first point: the road's and the verge's looks, the
    /// widths, the sidewalks, the ground's widths, the pictures' turns and fades.
    pub first: RoadSection,
    /// The ground's picture beyond the verge, the whole line's: a section sets the ground's widths,
    /// fade and turn but not its picture (Apply lays the stage's land round the main road with it).
    pub ground: Look,
    /// The spacing of the splits, in millimetres.
    pub split_every: i32,
    /// Whether this is the stage's main road (one per stage: the route, the timed places, the
    /// cameras, the map and the computer drivers' line are its); a road that is not is a secondary
    /// road, laid with no route, which joins the roads it meets (`road_junction`).
    pub main: bool,
    /// Whether the pictures blend where a section changes them, and over how far.
    pub blend: PictureBlend,
    /// Whether the stage's timed places are given the game's own posts (`road_gates`): this road's
    /// start line, splits and finish line, when it is the main road.
    pub gates: bool,
    /// The radius, in millimetres, of the kerbs round the corners where this road starts or ends on
    /// another (a point's own `corner` overrides it); 0 is a sharp corner.
    pub kerb_radius: i32,
    /// The metres, in millimetres, over which this road eases between a junction's straight run and
    /// its drawn curve.
    pub blend_length: i32,
    /// How the stage's junctions are built (the main road's setting is the stage's).
    pub junctions: JunctionBuild,
    /// What the road surface inside a patch junction's rounded corners shows (the main road's
    /// setting is the stage's).
    pub corner_fill: CornerFill,
    /// For the main road: whether the road ends at its line's first and last points with its
    /// run-up and run-out inside the line, or goes on straight past them (`road_route`). A file
    /// that does not say is a road past its points, as it was built.
    pub ends: RoadEnds,
    /// The size of the faces the land beside the roads is laid in, in millimetres (one of
    /// `land_grain::LAND_STEPS`; the main road's setting is the stage's). A file that does not say
    /// has the land laid as it always was (`DEFAULT_LAND_STEP`).
    pub land_step: i32,
    /// How far past the roads' edges the land is laid at a finer face size, in millimetres
    /// (`land_grain::LAND_REACHES`; the main road's setting is the stage's): the ground the roads lay
    /// is laid so wherever it reaches. `None`: the reach the face size has by default
    /// (`land_grain::default_land_reach`).
    pub land_reach: Option<i32>,
}

/// How a stage's junctions are built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JunctionBuild {
    /// Hubs and claims, as the builder has always laid them.
    #[default]
    Hubs,
    /// Patches (`junction_patch`): the places where roads meet are cut out of the roads' own
    /// faces and laid again from one picture of the plan and one height for every place.
    Patch,
}

impl JunctionBuild {
    pub fn is_default(&self) -> bool {
        *self == JunctionBuild::Hubs
    }
}

/// What the road surface between two roads' edges and the arc that rounds their corner shows, in
/// a patch junction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CornerFill {
    /// The road's picture turned over the road's edge: it runs on from the road at the edge, as
    /// large as the road has it, and its own edge lies along the road's, not along the arc.
    #[default]
    Mirrored,
    /// The edge of the road's picture along the arc: each piece between a chord of the arc and
    /// the corner point shows the picture in from its edge, as large as the road has it, so the
    /// picture turns at each chord as a frame's does at a mitre. A corner deeper than the road's
    /// picture is wide to its middle is mirrored.
    Arc,
}

impl CornerFill {
    pub fn is_default(&self) -> bool {
        *self == CornerFill::Mirrored
    }
}

impl Default for Road {
    fn default() -> Self {
        Self {
            first: RoadSection::default(),
            ground: Look::default(),
            split_every: 240_000,
            main: true,
            blend: PictureBlend::default(),
            gates: true,
            kerb_radius: DEFAULT_KERB_RADIUS,
            blend_length: DEFAULT_BLEND_LENGTH,
            junctions: JunctionBuild::default(),
            corner_fill: CornerFill::default(),
            ends: RoadEnds::default(),
            land_step: DEFAULT_LAND_STEP,
            land_reach: None,
        }
    }
}

impl Road {
    /// Why the settings cannot make a road, if they cannot.
    /// (The first section is checked with the line's other sections, by point.)
    pub fn problem(&self, label: &str) -> Option<String> {
        if self.ground.texture == 0 {
            return Some(format!("{label}: choose the ground's picture first"));
        }
        self.limit_problem(label)
    }

    /// Why a number of the line's own settings (and its first section's widths) is past its limits,
    /// if it is (what a file is held to when it is read: a road not yet given its pictures is still
    /// read).
    pub fn limit_problem(&self, label: &str) -> Option<String> {
        if !HALF_WIDTHS.contains(&self.first.half_width) {
            return Some(format!(
                "{label}: the road's half width is {} mm, it must be {} to {}",
                self.first.half_width,
                HALF_WIDTHS.start(),
                HALF_WIDTHS.end()
            ));
        }
        if !VERGES.contains(&self.first.verge_width) {
            return Some(format!(
                "{label}: the verge is {} mm wide, it must be {} to {}",
                self.first.verge_width,
                VERGES.start(),
                VERGES.end()
            ));
        }
        if let Some(problem) = self.blend.problem(label) {
            return Some(problem);
        }
        if let Some(problem) = Grain::problem(
            self.land_step,
            land_reach_in_force(self.land_step, self.land_reach),
        ) {
            return Some(format!("{label}: {problem}"));
        }
        if !KERB_RADII.contains(&self.kerb_radius) {
            return Some(format!(
                "{label}: the kerb radius is {} mm, it must be {} to {}",
                self.kerb_radius,
                KERB_RADII.start(),
                KERB_RADII.end()
            ));
        }
        if !BLEND_LENGTHS.contains(&self.blend_length) {
            return Some(format!(
                "{label}: the blend length is {} mm, it must be {} to {}",
                self.blend_length,
                BLEND_LENGTHS.start(),
                BLEND_LENGTHS.end()
            ));
        }
        if self.split_every < LEAST_SPLIT {
            return Some(format!(
                "{label}: the splits are {} mm apart, at least {LEAST_SPLIT}",
                self.split_every
            ));
        }
        None
    }
}

/// What a band of the road's cross-section is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Ground,
    Verge,
    Road,
    Sidewalk,
    Kerb,
    /// The water of a ford (`road_ford`): a flat face laid at the water's level.
    Water,
}

/// A road line built: the course, the map picture that goes with it, and what there is to tell.
#[derive(Clone, Debug)]
pub struct Built {
    pub image: CourseImage,
    /// What each of the course's first faces (the road's, cut by cut) is, by face number; the faces
    /// after them are the route's and the cameras' markers.
    pub bands: Vec<Band>,
    /// The packed map file (`route_map`).
    pub map: Vec<u8>,
    /// The road's length between the start line and the finish line, in metres.
    pub length: f64,
    /// The checkpoints between the start line and the finish line, and the splits.
    pub span: usize,
    pub splits: usize,
    /// The junctions laid by claims where a curved hub was tried, with the reason.
    pub notes: Vec<String>,
    /// What the roads were laid with that may look or drive wrong, each with its place: the stage
    /// is built as asked all the same (the editor rings them).
    pub warnings: Vec<Warning>,
    /// The size of the faces of the land, in metres, where it was laid finer than it always was.
    pub land_face: Option<f64>,
}

/// The least radius a bend of a road may have where the verge reaches `inner` metres from its
/// middle (the road, its sidewalk and its verge), in metres: inside the bend the verge needs
/// `LEAST_GROUND` of ground and may fill `INSIDE_SHARE` of the radius.
pub(super) fn verge_bend_radius(inner: f64) -> f64 {
    (inner + LEAST_GROUND) / INSIDE_SHARE
}

/// The least radius of a bend of road `road`, in metres: the road's half width and `CORNER_EDGE`.
/// A bend tighter than the verge and the ground need has them end where the ground of the two legs
/// meets, as at a street corner of the game's stages.
pub fn least_radius(road: &Road) -> f64 {
    f64::from(road.first.half_width) / MM + CORNER_EDGE
}

pub(super) type V2 = [f64; 2];

pub(super) fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

pub(super) fn dist(a: V2, b: V2) -> f64 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

pub(super) fn unit(v: V2) -> V2 {
    let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if n == 0.0 {
        [1.0, 0.0]
    } else {
        [v[0] / n, v[1] / n]
    }
}

/// The side of the way the cross-section's positive offsets are on.
pub(super) fn side_of(t: V2) -> V2 {
    [-t[1], t[0]]
}

/// The place on the segment `a` .. `b` nearest to `p`.
pub(super) fn segment_nearest(p: V2, a: V2, b: V2) -> V2 {
    let d = sub(b, a);
    let length2 = d[0] * d[0] + d[1] * d[1];
    let t = if length2 == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0.0, 1.0)
    };
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// The road's centre line as a function of the way along it, with a straight run before and after.
#[derive(Clone, Debug)]
pub(super) struct Centre {
    poly: Vec<V2>,
    along: Vec<f64>,
    pub(super) total: f64,
    head: V2,
    tail: V2,
    /// The vertex of `poly` each point of the line is at (a bend with a radius: the arc's vertex
    /// nearest the point).
    point_vertex: Vec<usize>,
    /// The bends that have a radius, where each is along the road.
    pub(super) arcs: Vec<Arc>,
    /// The square junction corners, where each is along the road.
    pub(super) mitres: Vec<Mitre>,
    /// The stretches made straight for a junction (`straighten`), as ways along the road: no other
    /// junction's blend may bend them again.
    runs: Vec<(f64, f64)>,
}

/// A square junction corner of the road (`LinePoint::corner`): the strips of the two legs run
/// straight to it and meet along the line that halves the corner, so the outer edge is square. The
/// route alone rounds it, with a small arc.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mitre {
    /// How far along the road the corner is.
    pub way: f64,
    /// The directions of the legs into and out of the corner.
    pub tin: V2,
    pub tout: V2,
    /// The turn, in radians (always positive).
    pub turn: f64,
    /// Whether the corner turns to the left (its inside is on the positive offsets' side).
    pub left: bool,
    /// The radius of the kerb that rounds the corner's inside, in metres (0 for a sharp corner).
    pub kerb: f64,
    /// How far each leg runs straight to the corner from the previous corner or the end, in metres.
    pub room: f64,
}

impl Mitre {
    /// The direction of the halving line (the way the cut across the corner faces).
    pub(super) fn bisector(&self) -> V2 {
        unit([self.tin[0] + self.tout[0], self.tin[1] + self.tout[1]])
    }

    /// The side the corner's inside is on (0 the positive offsets).
    fn inside(&self) -> usize {
        usize::from(!self.left)
    }

    /// The radius of the route's arc round the corner, in metres, and the metres it reaches either
    /// side of the corner.
    fn route_arc(&self) -> (f64, f64) {
        let t = portable::tan(self.turn / 2.0);
        let reach = (ROUTE_RADIUS * t).min(ROUTE_ROOM * self.room);
        (reach / t, reach)
    }
}

/// What is too near a junction for the road to be made straight to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Blocker {
    /// A point of the line (counted from 0).
    Point(usize),
    /// The arc of a bend with a radius.
    Arc,
    /// The stretch another junction on the road needs straight.
    Junction,
}

/// Something along a road that is too near a junction for the road to be made straight to it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Blocked {
    pub what: Blocker,
    /// How far the point is along the road from the junction, in metres.
    pub gap: f64,
    /// How far it must be, in metres.
    pub need: f64,
}

/// The shortest a blend may be where the drawn road is next to straight there, in metres, and the
/// tightest radius a blend may bend the road with.
const LEAST_SHORT_BLEND: f64 = 1.5;
const LEAST_BEND_RADIUS: f64 = 6.0;
/// The tightest radius a blend may bend the road with where another junction's stretch is within reach.
const GENTLE_BEND_RADIUS: f64 = 30.0;
/// A point this near the junction's way is the junction's own (it is laid on the straight run), in
/// metres: a road drawn to end on a point of another road has the other's point about this near.
const AT_JUNCTION: f64 = 1.5;
pub(super) const MOST_BLEND: f64 = 20.0;

/// A bend of the road that has a radius (`lines::Bend`), as ways along the road: where its arc
/// begins and ends and how far the straight legs on either side reach.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arc {
    pub from: f64,
    pub to: f64,
    pub radius: f64,
    /// The straight run from the arc's end to the corner point (the arc's tangent length).
    pub reach: f64,
    /// The turn, in radians (always positive).
    pub turn: f64,
    /// The side the bend's inside is on (0 the positive offsets).
    pub inside: usize,
    /// The ways the bend's legs run over: from the start of the first to the end of the second.
    pub zone: (f64, f64),
}

impl Arc {
    /// The zone of the bend's legs where the ground reaches `ground_reach` metres from the road:
    /// the run of each leg beyond the arc to where the ground of the two legs meets along the line
    /// that halves the bend.
    fn set_zone(&mut self, ground_reach: f64) {
        let run =
            (ground_reach * portable::tan(self.turn / 2.0) - self.reach).clamp(0.0, MOST_ZONE_RUN);
        self.zone = (self.from - run, self.to + run);
    }
}

impl Centre {
    /// Widens the zone of each bend whose stretch of road has ground that reaches farther than
    /// `ZONE_REACH` (a wide road, verge, sidewalk and ground): the legs' ground then still meets
    /// along the halving line, not in doubled faces.
    pub(super) fn widen_zones(&mut self, sections: &Along) {
        for arc in &mut self.arcs {
            let reach = sections
                .widest_reach(arc.zone.0, arc.zone.1)
                .max(ZONE_REACH);
            arc.set_zone(reach);
        }
    }

    /// The centre line of the road a line's points make; the reason when it has none (every point
    /// in one place) or a point is nowhere on it.
    fn of(points: &[LinePoint]) -> Result<Self, String> {
        let (poly, tags) = curve_tagged(points);
        let mut vertex = 0;
        let mut point_vertex = Vec::with_capacity(points.len());
        for (k, p) in points.iter().enumerate() {
            let place = p.metres();
            let exact = poly[vertex.min(poly.len().saturating_sub(1))..]
                .iter()
                .position(|&v| v == place)
                .map(|i| i + vertex);
            vertex = exact
                .or_else(|| {
                    // A bend with a radius is not at its point: the arc's vertex nearest it.
                    (vertex..poly.len())
                        .filter(|&v| tags[v] == k)
                        .min_by(|&a, &b| dist(poly[a], place).total_cmp(&dist(poly[b], place)))
                })
                .ok_or_else(|| {
                    format!(
                        "point {} of the line is neither on the road's centre line nor on a bend's arc",
                        k + 1
                    )
                })?;
            point_vertex.push(vertex);
        }
        let mut centre =
            Self::new(poly).ok_or_else(|| "its points are all in one place".to_owned())?;
        centre.mitres = centre.mitres_of(points, &point_vertex);
        centre.point_vertex = point_vertex;
        let vertex_of = |p: V2| centre.poly.iter().position(|&v| v == p);
        let mut arcs: Vec<Arc> = bends(points)
            .into_iter()
            .filter_map(|b| {
                let (from, to) = (
                    centre.along[vertex_of(b.from)?],
                    centre.along[vertex_of(b.to)?],
                );
                // The legs' ground meets along the halving line as far as the ground reaches.
                let mut arc = Arc {
                    from,
                    to,
                    radius: b.radius,
                    reach: b.radius * portable::tan(b.sweep.abs() / 2.0),
                    turn: b.sweep.abs(),
                    inside: usize::from(b.sweep < 0.0),
                    zone: (from, to),
                };
                arc.set_zone(ZONE_REACH);
                Some(arc)
            })
            .collect();
        // A square corner is a bend of no radius: the ground of its legs meets along the line that
        // halves it.
        for m in &centre.mitres {
            let mut arc = Arc {
                from: m.way,
                to: m.way,
                radius: 0.0,
                reach: 0.0,
                turn: m.turn,
                inside: m.inside(),
                zone: (m.way, m.way),
            };
            arc.set_zone(ZONE_REACH);
            arcs.push(arc);
        }
        arcs.sort_by(|a, b| a.from.total_cmp(&b.from));
        centre.arcs = arcs;
        Ok(centre)
    }

    /// The square corners of the points (those with a `corner` that turn at all).
    fn mitres_of(&self, points: &[LinePoint], vertices: &[usize]) -> Vec<Mitre> {
        let mut out: Vec<Mitre> = Vec::new();
        for (k, p) in points.iter().enumerate() {
            let v = vertices[k];
            if p.corner.is_none() || v == 0 || v + 1 >= self.poly.len() {
                continue;
            }
            let (tin, tout) = (
                unit(sub(self.poly[v], self.poly[v - 1])),
                unit(sub(self.poly[v + 1], self.poly[v])),
            );
            let turn = portable::atan2(
                (tin[0] * tout[1] - tin[1] * tout[0]).abs(),
                tin[0] * tout[0] + tin[1] * tout[1],
            );
            if turn < 1.0e-3 {
                continue;
            }
            out.push(Mitre {
                way: self.along[v],
                tin,
                tout,
                turn,
                left: tin[0] * tout[1] - tin[1] * tout[0] > 0.0,
                kerb: f64::from(p.corner.unwrap_or(0)) / MM,
                room: 0.0,
            });
        }
        let ways: Vec<f64> = out.iter().map(|m| m.way).collect();
        for (k, m) in out.iter_mut().enumerate() {
            let before = if k > 0 { ways[k - 1] } else { 0.0 };
            let after = ways.get(k + 1).copied().unwrap_or(self.total);
            m.room = (m.way - before).min(after - m.way);
        }
        out
    }

    /// Makes the centre line run straight along `tangent` from the way `way` for `most` metres
    /// (towards larger ways if `forward`; as few as `least` where a point of the line is near),
    /// blended into the drawn curve beyond, so that the tangent goes on without a kink. The ways of
    /// the points and of everything laid along the road stay where they are, and the road still
    /// passes through every point. Refused, with what is in the way and the nearest it may be, where
    /// a point of the line is nearer than the straight run and the shortest blend the drawn curve's
    /// distance from the straight allows (a blend bends the road no tighter than `bend_radius`, at
    /// least `LEAST_BEND_RADIUS`). The run and its blend reach no farther than `limit`
    /// metres (where the stretch of the next junction on the road begins), nor into a stretch
    /// already made straight for another junction.
    #[allow(clippy::too_many_arguments)] // the run, its blend and the junction's limits are all of these
    pub(super) fn straighten(
        &mut self,
        way: f64,
        forward: bool,
        least: f64,
        most: f64,
        tangent: V2,
        limit: f64,
        bend_radius: f64,
    ) -> Result<(), Blocked> {
        let blocking = self
            .point_vertex
            .iter()
            .enumerate()
            .filter_map(|(k, &v)| {
                let gap = if forward {
                    self.along[v] - way
                } else {
                    way - self.along[v]
                };
                (gap > AT_JUNCTION).then_some((k, gap))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        // A bend with a radius is not made straight: its arc is in the way too.
        let arc = self
            .arcs
            .iter()
            .filter(|a| a.radius > 0.0)
            .filter_map(|a| {
                if forward {
                    (a.to > way).then(|| (a.from - way).max(0.0))
                } else {
                    (a.from < way).then(|| (way - a.to).max(0.0))
                }
            })
            .min_by(f64::total_cmp);
        // Another junction's straight stretch is not bent again: the nearest one ahead, or the
        // limit the caller gives for a junction that is still to be made straight.
        let junction = self
            .runs
            .iter()
            .filter_map(|&(lo, hi)| {
                if forward {
                    (lo >= way).then_some(lo - way)
                } else {
                    (hi <= way).then_some(way - hi)
                }
            })
            .fold(limit, f64::min);
        let (what, gap) = [
            blocking.map(|(k, g)| (Blocker::Point(k), g)),
            arc.map(|a| (Blocker::Arc, a)),
            junction
                .is_finite()
                .then_some((Blocker::Junction, junction)),
        ]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((Blocker::Arc, f64::INFINITY));
        let pivot = self.at(way);
        // How far the drawn road is from the straight run at `d` metres from the junction.
        let off_straight = |d: f64| {
            let drawn = self.at(if forward { way + d } else { way - d });
            let from = sub(drawn, pivot);
            (from[0] * tangent[1] - from[1] * tangent[0]).abs()
        };
        // The shortest blend that bends the road no tighter than `bend_radius` (the verge and the
        // sidewalks the road has need a wide bend: `verge_bend_radius`), over the
        // distance the drawn road is off the straight where the blend ends (an eased step of that
        // size over `b` metres turns at most `6 * off / b^2` a metre).
        let needed = |d: f64| {
            (6.0 * off_straight(d) * bend_radius.max(LEAST_BEND_RADIUS))
                .sqrt()
                .clamp(LEAST_SHORT_BLEND, MOST_BLEND)
        };
        // Where another junction's stretch is within reach the blend is a gentle one, whatever
        // ends it: the two junctions' faces lie along it, and a tight bend would fold them over
        // each other.
        let crowded = junction <= most + MOST_BLEND;
        let needed = |d: f64| {
            if crowded {
                needed(d).max(
                    (6.0 * off_straight(d) * GENTLE_BEND_RADIUS)
                        .sqrt()
                        .min(MOST_BLEND),
                )
            } else {
                needed(d)
            }
        };
        // The longest straight run that leaves room for its blend (a run of `most` where there is).
        let fits = |length: f64| {
            let blend = (gap - length).min(MOST_BLEND);
            (blend >= needed(length + blend.max(0.0))).then_some((length, blend))
        };
        let Some((length, blend)) = fits(most).or_else(|| fits(least)) else {
            return Err(Blocked {
                what,
                gap,
                need: least + needed(gap.min(most + MOST_BLEND)),
            });
        };
        // The points within the run and the blend (the ways ascend, so they are one stretch).
        let reach = length + blend;
        let stretch = if forward {
            self.along.partition_point(|a| a - way <= 0.0)
                ..self.along.partition_point(|a| a - way < reach)
        } else {
            self.along.partition_point(|a| way - a >= reach)
                ..self.along.partition_point(|a| way - a > 0.0)
        };
        for i in stretch {
            let a = &self.along[i];
            let d = if forward { a - way } else { way - a };
            let straight = [
                pivot[0] + tangent[0] * (a - way),
                pivot[1] + tangent[1] * (a - way),
            ];
            let t = ((d - length) / blend).clamp(0.0, 1.0);
            let w = t * t * (3.0 - 2.0 * t);
            let drawn = self.poly[i];
            self.poly[i] = [
                straight[0] + (drawn[0] - straight[0]) * w,
                straight[1] + (drawn[1] - straight[1]) * w,
            ];
        }
        let reach = 1.0f64.min(self.total / 2.0);
        self.head = unit(sub(self.at(reach), self.at(0.0)));
        self.tail = unit(sub(self.at(self.total), self.at(self.total - reach)));
        self.keep_straight(way, forward, length);
        Ok(())
    }

    /// Notes that the road runs straight for `length` metres from the way `way` for a junction
    /// there, so that no later blend bends it.
    pub(super) fn keep_straight(&mut self, way: f64, forward: bool, length: f64) {
        self.runs.push(if forward {
            (way, way + length)
        } else {
            (way - length, way)
        });
    }

    /// The corner the way `s` is at, or within `reach` metres of.
    fn mitre_near(&self, s: f64, reach: f64) -> Option<&Mitre> {
        // The corners are in order along the road: the first not wholly behind `s`.
        let first = self.mitres.partition_point(|m| s - m.way > reach);
        self.mitres
            .get(first)
            .filter(|m| (s - m.way).abs() <= reach)
    }

    /// The place the route takes `s` metres along the road: the centre line, but round a square
    /// corner a small arc.
    pub(super) fn route_at(&self, s: f64) -> V2 {
        let Some(m) = self.mitres.iter().find(|m| {
            let (_, reach) = m.route_arc();
            (s - m.way).abs() < reach
        }) else {
            return self.at(s);
        };
        let (radius, reach) = m.route_arc();
        let side = if m.left { 1.0 } else { -1.0 };
        let start = self.at(m.way - reach);
        let centre = [
            start[0] - side * m.tin[1] * radius,
            start[1] + side * m.tin[0] * radius,
        ];
        let sweep = side * m.turn * (s - (m.way - reach)) / (2.0 * reach);
        let (c, sn) = (portable::cos(sweep), portable::sin(sweep));
        let r = sub(start, centre);
        [
            centre[0] + r[0] * c - r[1] * sn,
            centre[1] + r[0] * sn + r[1] * c,
        ]
    }

    fn new(poly: Vec<V2>) -> Option<Self> {
        let mut along = vec![0.0];
        for pair in poly.windows(2) {
            along.push(along[along.len() - 1] + dist(pair[0], pair[1]));
        }
        let total = *along.last()?;
        if poly.len() < 2 || total <= 0.0 {
            return None;
        }
        let mut centre = Self {
            poly,
            along,
            total,
            head: [1.0, 0.0],
            tail: [1.0, 0.0],
            point_vertex: Vec::new(),
            arcs: Vec::new(),
            mitres: Vec::new(),
            runs: Vec::new(),
        };
        let reach = 1.0f64.min(total / 2.0);
        centre.head = unit(sub(centre.at(reach), centre.at(0.0)));
        centre.tail = unit(sub(centre.at(total), centre.at(total - reach)));
        Some(centre)
    }

    /// The place `s` metres along the road (before the first point and after the last it is on the
    /// straight the road starts and ends in).
    pub(super) fn at(&self, s: f64) -> V2 {
        if s <= 0.0 {
            let p = self.poly[0];
            return [p[0] + self.head[0] * s, p[1] + self.head[1] * s];
        }
        if s >= self.total {
            let p = self.poly[self.poly.len() - 1];
            let over = s - self.total;
            return [p[0] + self.tail[0] * over, p[1] + self.tail[1] * over];
        }
        let i = self.along.partition_point(|&a| a <= s).max(1);
        let (a, b) = (self.along[i - 1], self.along[i]);
        let t = (s - a) / (b - a);
        let (p, q) = (self.poly[i - 1], self.poly[i]);
        [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
    }

    /// The way along the road of each point of the line.
    pub(super) fn point_ways(&self) -> Vec<f64> {
        self.point_vertex
            .iter()
            .filter_map(|&v| self.along.get(v).copied())
            .collect()
    }

    /// The place `way` metres along the road, as a refusal tells it: the points either side of it
    /// and where it is on the ground.
    pub(super) fn spot(&self, way: f64) -> Where {
        let way = way.clamp(0.0, self.total);
        Where::along(&self.point_ways(), way, self.at(way))
    }

    /// Point `k` of the line, as a refusal tells it.
    pub(super) fn point_spot(&self, k: usize) -> Where {
        let way = self
            .point_vertex
            .get(k)
            .and_then(|&v| self.along.get(v))
            .copied()
            .unwrap_or(0.0);
        Where::point(k, self.at(way))
    }

    pub(super) fn tangent(&self, s: f64) -> V2 {
        if let Some(m) = self.mitre_near(s, TANGENT_REACH) {
            // At a square corner the legs are straight: the cut across it halves the corner.
            return if s == m.way {
                m.bisector()
            } else if s < m.way {
                m.tin
            } else {
                m.tout
            };
        }
        unit(sub(self.at(s + TANGENT_REACH), self.at(s - TANGENT_REACH)))
    }

    /// How much the road turns toward the positive side a metre: the inverse of the bend's radius,
    /// negative for a bend to the other side.
    fn bend(&self, s: f64) -> f64 {
        if self.mitre_near(s, BEND_REACH + TANGENT_REACH).is_some() {
            // A square corner has no curvature to give room for: its strips meet at a mitre.
            return 0.0;
        }
        let (a, b) = (self.tangent(s - BEND_REACH), self.tangent(s + BEND_REACH));
        let cross = a[0] * b[1] - a[1] * b[0];
        let dot = a[0] * b[0] + a[1] * b[1];
        if dot < 0.0 {
            // More than a quarter turn in three metres: as sharp as can be told.
            return cross.signum() * 1.0e3;
        }
        cross / (2.0 * BEND_REACH)
    }
}

/// The road's height as a function of the way along it: a monotone cubic through the knots (the
/// places the line's points fix), level before the first and after the last.
#[derive(Clone, Debug)]
pub(super) struct Profile {
    /// The knots: the way along, the height in metres. Strictly ascending along.
    pub(super) knots: Vec<(f64, f64)>,
    /// The slope at each knot.
    slopes: Vec<f64>,
    /// The dips of the road's bed below the knots' curve (fords).
    pub(super) dips: Vec<Dip>,
    /// Whether the slopes were given (a road with bumps: `road_height`), not worked out from the
    /// knots.
    pub(super) eased: bool,
}

impl Profile {
    pub(super) fn new(knots: Vec<(f64, f64)>) -> Self {
        let n = knots.len();
        let secant = |k: usize| (knots[k + 1].1 - knots[k].1) / (knots[k + 1].0 - knots[k].0);
        let mut slopes = vec![0.0; n];
        // A crest or a dip (the secants either side differ in sign, or one is level) is level; else the
        // weighted harmonic mean of the two, which never overshoots.
        for k in 1..n.saturating_sub(1) {
            let (before, after) = (secant(k - 1), secant(k));
            if before * after > 0.0 {
                let (hb, ha) = (knots[k].0 - knots[k - 1].0, knots[k + 1].0 - knots[k].0);
                let (w1, w2) = (2.0 * ha + hb, ha + 2.0 * hb);
                slopes[k] = (w1 + w2) / (w1 / before + w2 / after);
            }
        }
        Self {
            knots,
            slopes,
            dips: Vec::new(),
            eased: false,
        }
    }

    /// The profile through `knots` (the way along, the height) with the slope at each given.
    pub(super) fn with_slopes(knots: Vec<(f64, f64)>, slopes: Vec<f64>) -> Self {
        debug_assert_eq!(knots.len(), slopes.len());
        Self {
            knots,
            slopes,
            dips: Vec::new(),
            eased: true,
        }
    }

    /// The slope at each knot.
    pub(super) fn knot_slopes(&self) -> &[f64] {
        &self.slopes
    }

    /// The profile with the bed dipped by `dips`.
    pub(super) fn with_dips(mut self, dips: Vec<Dip>) -> Self {
        self.dips = dips;
        self
    }

    /// The segment `s` is in, as the knot before it (none before the first knot or after the last).
    fn segment(&self, s: f64) -> Option<usize> {
        let n = self.knots.len();
        if n < 2 || s <= self.knots[0].0 || s >= self.knots[n - 1].0 {
            return None;
        }
        Some(self.knots.partition_point(|k| k.0 <= s) - 1)
    }

    /// The road's height at `s` with the bed dipped by the fords.
    pub(super) fn at(&self, s: f64) -> f64 {
        self.dips.iter().fold(self.base_at(s), |h, d| h - d.drop(s))
    }

    /// The road's height at `s` without the fords' dips (the water's level, in a ford).
    pub(super) fn base_at(&self, s: f64) -> f64 {
        let Some(k) = self.segment(s) else {
            return match (self.knots.first(), self.knots.last()) {
                (Some(first), _) if s <= first.0 => first.1,
                (_, Some(last)) => last.1,
                _ => 0.0,
            };
        };
        let (a, b) = (self.knots[k], self.knots[k + 1]);
        // A level stretch is level exactly (the curve's terms would add up to the height but
        // for their rounding, and land a hair over the flat ground is land to lay).
        if a.1 == b.1 && self.slopes[k] == 0.0 && self.slopes[k + 1] == 0.0 {
            return a.1;
        }
        let h = b.0 - a.0;
        let t = (s - a.0) / h;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * a.1
            + (t3 - 2.0 * t2 + t) * h * self.slopes[k]
            + (-2.0 * t3 + 3.0 * t2) * b.1
            + (t3 - t2) * h * self.slopes[k + 1]
    }

    /// The grade at `s` (rise over the way along).
    pub(super) fn slope(&self, s: f64) -> f64 {
        self.dips
            .iter()
            .fold(self.base_slope(s), |g, d| g - d.slope(s))
    }

    pub(super) fn base_slope(&self, s: f64) -> f64 {
        let Some(k) = self.segment(s) else {
            return 0.0;
        };
        let (a, b) = (self.knots[k], self.knots[k + 1]);
        let h = b.0 - a.0;
        let t = (s - a.0) / h;
        let t2 = t * t;
        ((6.0 * t2 - 6.0 * t) * a.1
            + (3.0 * t2 - 4.0 * t + 1.0) * h * self.slopes[k]
            + (-6.0 * t2 + 6.0 * t) * b.1
            + (3.0 * t2 - 2.0 * t) * h * self.slopes[k + 1])
            / h
    }

    /// How fast the grade changes at `s`, a metre either side.
    fn curvature(&self, s: f64) -> f64 {
        (self.slope(s + 1.0) - self.slope(s - 1.0)) / 2.0
    }
}

/// The road's height profile (`road_height`): the line's points that fix a height slope or bump, and
/// the main road's first and last point are at the stage's flat height unless they slope to another
/// (`ends`; a secondary road runs level to an end that fixes none). A line with none fixed is flat. Points that fix a height at one place (the same way along) keep the last. A point is where the
/// centre line has it (`point_ways`: a bend with a radius at the middle of its arc), as for the
/// sections and the fords; a point the centre line has no place for is refused.
fn profile_of(
    points: &[LinePoint],
    centre: &Centre,
    ends: road_height::Ends,
) -> Result<Profile, EditError> {
    let base = f64::from(HEIGHT);
    if !points.iter().any(|p| p.height.is_some()) {
        return Ok(Profile::new(vec![(0.0, base)]));
    }
    Ok(road_height::profile(
        &height_spots(points, centre)?,
        base,
        ends,
    ))
}

/// What the ends of road line `line` that fix no height are: the main road's at the flat ground.
fn ends_of(line: &Line) -> road_height::Ends {
    road_height::Ends::of(matches!(line.spec, Spec::Road(r) if r.main))
}

/// What each point of the line fixes of the road's height, with its way along the road.
fn height_spots(
    points: &[LinePoint],
    centre: &Centre,
) -> Result<Vec<road_height::Spot>, EditError> {
    let ways = point_ways(points, centre);
    if ways.len() != points.len() {
        return Err(EditError::new(format!(
            "the road's heights cannot be placed: {} of its {} points are on its centre line",
            ways.len(),
            points.len()
        )));
    }
    let reach = |mm: Option<i32>| f64::from(mm.unwrap_or(road_height::DEFAULT_REACH)) / MM;
    let spots: Vec<road_height::Spot> = points
        .iter()
        .zip(ways)
        .map(|(p, way)| road_height::Spot {
            way,
            height: p.height.map(|mm| f64::from(mm) / MM),
            bump: p.bump,
            reach: [reach(p.reach_before), reach(p.reach_after)],
        })
        .collect();
    // The road's height is a function of the way along it: two points at one place cannot fix
    // two heights (a wall, not a road).
    let fixed: Vec<(usize, &road_height::Spot)> = spots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.height.is_some())
        .collect();
    for pair in fixed.windows(2) {
        let ((a, first), (b, second)) = (pair[0], pair[1]);
        let (low, high) = (first.height.unwrap_or(0.0), second.height.unwrap_or(0.0));
        if second.way - first.way < road_height::SAME_PLACE && (high - low).abs() > 1.0e-3 {
            return Err(EditError::new(format!(
                "points {} and {} are at the same place along the road ({:.3} m) but fix different heights ({low:.3} m and {high:.3} m): a road cannot be exactly vertical, move one of them along the road by a little",
                a + 1,
                b + 1,
                first.way
            )));
        }
    }
    Ok(spots)
}

/// What the road line's heights are made of, for mending them or drawing them side-on: its points'
/// fixed heights in the order of the line, the road's length and the stage's flat height.
pub(super) struct HeightView {
    pub spots: Vec<road_height::Spot>,
    pub length: f64,
    pub base: f64,
    pub ends: road_height::Ends,
}

/// The heights of road line `line`; none for a line that has no road (all its points in one place)
/// or whose points the centre line has no place for.
pub(super) fn height_view(line: &Line) -> Option<HeightView> {
    let points: Vec<LinePoint> = line
        .points
        .iter()
        .map(|p| LinePoint {
            smooth: p.corner.is_none(),
            ..*p
        })
        .collect();
    let centre = Centre::of(&points).ok()?;
    Some(HeightView {
        spots: height_spots(&points, &centre).ok()?,
        length: centre.total,
        base: f64::from(HEIGHT),
        ends: ends_of(line),
    })
}

/// The cuts across the road: the way along each, from the run-up's start to the run-out's end.
/// A way along the road where its sections change is cut twice (the end of the stretch before it and
/// the start of the next, which have their own looks and layout), and a cut never lies beyond one.
pub(super) fn cuts(
    prep: &Prep,
    plan: &Plan,
    from: f64,
    to: f64,
    step: f64,
    work: &RoadWork,
) -> Result<Vec<f64>, EditError> {
    let Prep {
        centre,
        profile,
        sections,
        fords,
        ..
    } = prep;
    // A junction's leg changes at its far mouth, where its verge and ground begin: cut twice there.
    let mut breaks: Vec<f64> = sections.breaks();
    breaks.extend(plan.splits());
    if plan.split_corners {
        breaks.extend(centre.mitres.iter().map(|m| m.way));
    }
    breaks.retain(|&b| b > from && b < to);
    breaks.sort_by(f64::total_cmp);
    breaks.dedup();
    let mut forced: Vec<f64> = plan
        .breaks()
        .into_iter()
        .filter(|&b| b > from + FORCED_GAP && b < to - FORCED_GAP)
        .collect();
    // A ford is cut across where its bottom and its ramps begin and end.
    for ford in fords {
        let (first, last) = ford.dip.span();
        for way in [first, first + ford.dip.ramp, last - ford.dip.ramp, last] {
            if way > from + FORCED_GAP && way < to - FORCED_GAP {
                forced.push(way);
            }
        }
    }
    // The pictures blend from a cut across the road where each blend begins.
    forced.extend(
        sections
            .blend_cuts()
            .into_iter()
            .filter(|&way| way > from + FORCED_GAP && way < to - FORCED_GAP),
    );
    // The legs of a junction are cut across at their mouths and a station step apart between them.
    let stations: Vec<f64> = plan
        .leg_cuts()
        .into_iter()
        .filter(|&way| way > from + FORCED_GAP && way < to - FORCED_GAP)
        .collect();
    forced.extend(&stations);
    forced.sort_by(f64::total_cmp);
    forced.dedup_by(|a, b| (*a - *b).abs() < FORCED_GAP);
    let mut out = vec![from];
    while out[out.len() - 1] < to - 1.0e-9 {
        let s = out[out.len() - 1];
        // The sharpest bend within a step ahead decides: a cut is not laid so far before a tight bend
        // that the next lands round it (the ground's outer edge would swing far between them).
        let k = (0..=LOOK_AHEAD)
            .map(|j| {
                centre
                    .bend(s + step * f64::from(j) / f64::from(LOOK_AHEAD))
                    .abs()
            })
            .fold(0.0, f64::max);
        let mut reach = if k > 0.0 {
            (MOST_TURN / k).min(step)
        } else {
            step
        };
        // A road with a junction's legs is cut so that a slanted face stays under the span limit.
        if !plan.legs.is_empty() {
            reach = reach.min(0.9 * MOST_FACE_SPAN);
        }
        // A crest or a dip is cut finely enough that a chord leaves it by `MOST_SAG` at the most.
        let sag = profile.curvature(s).abs();
        if sag > 0.0 {
            reach = reach.min((8.0 * MOST_SAG / sag).sqrt());
        }
        // A ramp is cut finely so that it is not a step.
        if let Some(fine) = sections.ease_step(s) {
            reach = reach.min(fine);
        }
        // A ford's ramps are cut finely so that the bed eases down and up without a step.
        if let Some(ford) = fords.iter().find(|f| {
            let (first, last) = f.dip.span();
            s >= first - 1.0e-9
                && s < last - 1.0e-9
                && (s - f.dip.middle).abs() >= f.dip.half - 1.0e-9
        }) {
            reach = reach.min(ford.dip.ramp / FORD_CUTS);
        }
        // Where roads meet the cut is finer, and cuts are laid where their edges meet.
        if let Some(fine) = plan.fine_step(s) {
            reach = reach.min(fine);
        }
        let mut next = s + reach.max(LEAST_CUT);
        if next > to - LEAST_CUT * 0.5 {
            next = to;
        }
        if let Some(f) = forced
            .iter()
            .copied()
            .find(|&f| f > s + FORCED_GAP && f <= next + FORCED_GAP)
        {
            next = f;
        } else if let Some(f) = stations
            .iter()
            .copied()
            .find(|&f| f > s + FORCED_GAP && f <= next + STATION_REACH)
        {
            // (A cut just short of a leg's would leave a sliver of a face across the whole road.)
            next = f;
        }
        let at_break = breaks
            .iter()
            .copied()
            .find(|&b| b > s + 1.0e-9 && b <= next + 1.0e-6);
        if let Some(b) = at_break {
            next = b;
            out.push(b);
        }
        out.push(next);
        if out.len() % WORK_LOOK_EVERY == 0 {
            work.look()?;
        }
        if out.len() > MOST_CUTS {
            return Err(EditError::new(format!(
                "the road would need more than {MOST_CUTS} cuts across it: it is too long or bends too much"
            )));
        }
    }
    // A cut near the place a stronger road's edge crosses the road's middle is moved onto it, unless
    // it is one the road needs where it is.
    let fixed = |way: f64| {
        breaks
            .iter()
            .chain(&forced)
            .any(|&b| (b - way).abs() < FORCED_GAP)
    };
    let mut moved = vec![false; out.len()];
    for &way in &plan.nudges {
        let Some(k) = (1..out.len().saturating_sub(1))
            .filter(|&k| !moved[k])
            .min_by(|&a, &b| (out[a] - way).abs().total_cmp(&(out[b] - way).abs()))
        else {
            continue;
        };
        let room = (out[k] - out[k - 1]).min(out[k + 1] - out[k]);
        if out[k - 1] == out[k]
            || out[k + 1] == out[k]
            || fixed(out[k])
            || (out[k] - way).abs() > NUDGE_SHARE * room
        {
            continue;
        }
        out[k] = way;
        moved[k] = true;
    }
    // Where a rounded corner touches the road's edge it is cut: a cut near it (not one the road
    // needs where it is, nor one already moved) is moved there, else one is added; a place with a
    // cut nearer than that, which may not move, is left as it is (two cuts a hair apart would make
    // a sliver of a face).
    for &way in &plan.corner_cuts {
        if way <= from || way >= to {
            continue;
        }
        let k = out.partition_point(|&w| w < way);
        let nearest = [k.checked_sub(1), Some(k)]
            .into_iter()
            .flatten()
            .filter(|&i| i < out.len())
            .min_by(|&a, &b| (out[a] - way).abs().total_cmp(&(out[b] - way).abs()));
        if let Some(i) = nearest
            && (out[i] - way).abs() < CORNER_CUT_SNAP
        {
            let movable = i > 0
                && i + 1 < out.len()
                && !moved[i]
                && out[i - 1] != out[i]
                && out[i + 1] != out[i]
                && !fixed(out[i]);
            if movable && out[i - 1] < way && way < out[i + 1] {
                out[i] = way;
                moved[i] = true;
            }
            continue;
        }
        out.insert(k, way);
        moved.insert(k, true);
    }
    Ok(out)
}

/// How near a cut must be to where a rounded corner touches the road's edge to be moved there
/// rather than another added, in metres.
const CORNER_CUT_SNAP: f64 = 1.0;

/// Where the road is nearest to another part of itself (the way along there), for the ground each
/// side to leave clear.
#[derive(Debug)]
pub(super) struct Squares {
    cell: HashMap<(i32, i32), Vec<usize>>,
}

fn square_of(p: V2) -> (i32, i32) {
    (
        (p[0] / SQUARE).floor() as i32,
        (p[1] / SQUARE).floor() as i32,
    )
}

impl Squares {
    pub(super) fn new(places: &[V2]) -> Self {
        let mut cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (j, pair) in places.windows(2).enumerate() {
            let mid = [
                (pair[0][0] + pair[1][0]) / 2.0,
                (pair[0][1] + pair[1][1]) / 2.0,
            ];
            cell.entry(square_of(mid)).or_default().push(j);
        }
        Self { cell }
    }

    /// The segments whose middle is within `reach` of `p`.
    pub(super) fn near(&self, p: V2, reach: f64) -> impl Iterator<Item = usize> + '_ {
        let (cx, cz) = square_of(p);
        let n = (reach / SQUARE).ceil() as i32 + 1;
        (cx - n..=cx + n)
            .flat_map(move |x| (cz - n..=cz + n).map(move |z| (x, z)))
            .filter_map(|c| self.cell.get(&c))
            .flatten()
            .copied()
    }
}

/// What limits the ground at a cut.
#[derive(Clone, Copy)]
enum Limit {
    Free,
    /// A bend of this radius.
    Bend(f64),
    /// Another part of the road this far away, at this way along.
    Near(f64, f64),
    /// Another road, that does not meet this one, this far away.
    Other(f64),
}

/// The middle of the stretch cut `i` is in, which is the road's one stretch with one set of looks
/// and one layout (a cut at a break is two, the end of one stretch and the start of the next).
pub(super) fn stretch_middle(along: &[f64], i: usize) -> f64 {
    if i + 1 < along.len() && along[i + 1] > along[i] {
        (along[i] + along[i + 1]) / 2.0
    } else if i > 0 {
        (along[i - 1] + along[i]) / 2.0
    } else {
        along[i]
    }
}

/// The way along the road of each point of the line (as many as the points; a bend with a radius
/// is at the middle of its arc).
fn point_ways(points: &[LinePoint], centre: &Centre) -> Vec<f64> {
    centre
        .point_vertex
        .iter()
        .take(points.len())
        .filter_map(|&v| centre.along.get(v).copied())
        .collect()
}

/// The ways of the points marked as the start line and the finish line (the first of each), given
/// the way of each point (`point_ways`).
fn placed_ends(points: &[LinePoint], ways: &[f64]) -> Placed {
    let placed_at = |end: RouteEnd| {
        ways.iter()
            .zip(points)
            .find_map(|(&way, p)| (p.route_end == Some(end)).then_some(way))
    };
    Placed {
        start: placed_at(RouteEnd::Start),
        finish: placed_at(RouteEnd::Finish),
    }
}

/// The way along the road of each point that starts a section, with the section.
fn section_ways(points: &[LinePoint], centre: &Centre) -> Vec<(f64, RoadSection)> {
    point_ways(points, centre)
        .into_iter()
        .zip(points)
        .filter_map(|(way, p)| p.section.map(|s| (way, s)))
        .collect()
}

/// What a road line has at one of its points: the height there, whether the point fixes it, the
/// way along the road and the road's cross-section (looks and measures, in metres): a point that
/// starts a section has the section's whole measures, not the ones the ease has reached there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointFacts {
    pub height: f64,
    pub fixed: bool,
    pub way: f64,
    pub cross: Cross,
}

/// What road line `line` (with the settings `road`) has at its point `k`; none for a point that is
/// not there or a line that has no road (all its points in one place).
pub fn point_facts(line: &Line, road: &Road, k: usize) -> Option<PointFacts> {
    let points: Vec<LinePoint> = line
        .points
        .iter()
        .map(|p| LinePoint {
            smooth: p.corner.is_none(),
            ..*p
        })
        .collect();
    let centre = Centre::of(&points).ok()?;
    let profile = profile_of(&points, &centre, road_height::Ends::of(road.main)).ok()?;
    let way = *point_ways(&points, &centre).get(k)?;
    let sections = Along::new(road, &section_ways(&points, &centre));
    Some(PointFacts {
        height: profile.at(way),
        fixed: points[k].height.is_some(),
        way,
        // The section that starts at the point is the one it is in.
        cross: sections.at(
            if points[k].section.is_some() {
                way + EASE
            } else {
                way
            },
            way + 1.0e-6,
        ),
    })
}

/// How far apart the worked-out curve of a road line is sampled along its straight stretches, in
/// metres.
const WORKED_STEP: f64 = 2.0;

/// The height a road line has at each of its points, and along its centre line, as the build gives
/// it: what the editor shows before the line is applied.
#[derive(Clone, Debug, PartialEq)]
pub struct Worked {
    /// The height of each point of the line in metres (the stage's flat ground is 10): the fixed
    /// height where it has one, else the one the road's slope works out.
    pub heights: Vec<f64>,
    /// The centre line as places (metres) with the height of the road there, a place at every
    /// bend of the line and at least every `WORKED_STEP` metres between.
    pub curve: Vec<(V2, f64)>,
    /// For the main road: where its start and finish lines are, or why the line has no room for
    /// its route (`road_route::plan`).
    pub route: Option<Result<RouteShown, String>>,
}

/// Where a main road's start line and finish line lie, as the editor shows them before Apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteShown {
    pub start: TimedLine,
    pub finish: TimedLine,
    /// The metres between them, and the checkpoints.
    pub length: f64,
    pub span: usize,
}

/// A start or finish line: the road's middle there (metres), the road's height there, its
/// direction along the road and the road's half width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedLine {
    pub at: V2,
    pub height: f64,
    pub along: V2,
    pub half_width: f64,
}

/// The heights of road line `line` worked out as the build does (`profile_of`); none for a line
/// that has no road (all its points in one place) or whose points the centre line has no place for.
pub fn worked(line: &Line) -> Option<Worked> {
    let points: Vec<LinePoint> = line
        .points
        .iter()
        .map(|p| LinePoint {
            smooth: p.corner.is_none(),
            ..*p
        })
        .collect();
    let centre = Centre::of(&points).ok()?;
    let profile = profile_of(&points, &centre, ends_of(line)).ok()?;
    let ways = point_ways(&points, &centre);
    if ways.len() != points.len() {
        return None;
    }
    let heights = ways.into_iter().map(|way| profile.at(way)).collect();
    let mut curve: Vec<(V2, f64)> = Vec::with_capacity(centre.poly.len());
    for (k, (&place, &way)) in centre.poly.iter().zip(&centre.along).enumerate() {
        if k > 0 {
            let before = centre.along[k - 1];
            let parts = ((way - before) / WORKED_STEP).ceil().max(1.0) as usize;
            for part in 1..parts {
                let s = before + (way - before) * part as f64 / parts as f64;
                curve.push((centre.at(s), profile.at(s)));
            }
        }
        curve.push((place, profile.at(way)));
    }
    let route = match line.spec {
        Spec::Road(road) if road.main => Some(route_shown(line, &road, &points, &centre, &profile)),
        _ => None,
    };
    Some(Worked {
        heights,
        curve,
        route,
    })
}

/// Where the start and finish lines of main road `line` (settings `road`; its `points`, centre line
/// and heights worked out) lie, or why its line has no room for the route.
fn route_shown(
    line: &Line,
    road: &Road,
    points: &[LinePoint],
    centre: &Centre,
    profile: &Profile,
) -> Result<RouteShown, String> {
    let placed = placed_ends(points, &point_ways(points, centre));
    let route = road_route::plan(&line.label(), centre.total, road.ends, placed)?;
    let sections = Along::new(road, &section_ways(points, centre));
    let timed = |way: f64| TimedLine {
        at: centre.route_at(way),
        height: profile.at(way),
        along: centre.tangent(way),
        half_width: sections.at(way, way).half,
    };
    Ok(RouteShown {
        start: timed(route.start),
        finish: timed(route.finish()),
        length: route.length(),
        span: route.span,
    })
}

/// The points of a cut across the road, from the one side's outer edge to the other's, as the
/// distance along the cross-section (positive to the right of the way) and the height above the
/// stage's flat ground, with the look of each band between two and which band is the road.
pub(super) struct Layout {
    pub(super) points: Vec<(f64, f64)>,
    looks: Vec<(Look, Band)>,
    road_band: usize,
    /// For each band, whether a face of it is wet where the road is under water (the road, the
    /// verge and the ground up to the bank's top).
    wet: Vec<bool>,
    /// For a cut of a road that has fords: how far out each side's bank's top is (the water's
    /// edge), the negative side's first, as distances along the cross-section, and the most the
    /// banks' tops had to be lifted to the water's level.
    water: Option<WaterEdge>,
}

/// Where the water of a ford ends each side of a cut, and how far the banks' tops were lifted.
#[derive(Clone, Copy, Debug)]
struct WaterEdge {
    negative: f64,
    positive: f64,
    lifted: f64,
}

/// What the ground of a cut has of a ford: the road has fords, so every cut has a point where the
/// bank's top is.
#[derive(Clone, Copy, Debug)]
pub(super) struct BankCut {
    /// The width of the bank each side (positive side first), in metres.
    run: [f64; 2],
    /// The water's level above the stage's flat ground, where the cut is in a ford, and how much of
    /// the bank's top the lift to it has reached (0 to 1).
    water: Option<(f64, f64)>,
}

/// How many faces of ground each side of a road whose land is `land` has across it, its ground as
/// wide as `ground` at its cuts.
fn faces_across(land: &[LandCut], ground: &[[f64; 2]]) -> [usize; 2] {
    std::array::from_fn(|side| {
        land_ease::ground_faces(
            land,
            side,
            ground.iter().map(|g| g[side]).fold(0.0, f64::max),
        )
    })
}

/// Every point of the ground of the roads laid (`roads`), one that only ground faces use, takes
/// the height the stage's land has there (`land_ease::Land`), but those a ford's banks set. Faces
/// share their corners, so the land has no crack where they meet. The stage's land, for the land
/// past the roads' ground to be laid by.
fn settle_land(
    resolved: &mut road_junction::Resolved,
    roads: &[Laid],
    kept: &std::collections::HashSet<(i32, i32)>,
) -> land_ease::Land {
    let land = land_ease::Land::new(roads.iter().map(|r| r.land.clone()).collect());
    // Whether each point is used by ground faces only (none: by no face).
    let mut ground: Vec<Option<bool>> = vec![None; resolved.points.len()];
    for face in &resolved.faces {
        let is_ground = face.band == Band::Ground;
        for &c in &face.corners {
            if let Some(g) = ground.get_mut(c as usize) {
                *g = Some(g.unwrap_or(true) && is_ground);
            }
        }
    }
    let unit = f64::from(UNIT);
    for (point, only) in resolved.points.iter_mut().zip(ground) {
        if only != Some(true) || kept.contains(&(point[0], point[2])) {
            continue;
        }
        let up = land.height([f64::from(point[0]) / unit, f64::from(point[2]) / unit]);
        point[1] = ((f64::from(HEIGHT) + up) * unit).round() as i32;
    }
    land
}

/// The land of road `prep` (whose land's settings are `land`) at its cut `way` metres along it, at
/// `place`, its verges ending at `inner` and its cross-section `cross` (the ground the
/// section lays): the land at each side's edge is at the road's height without a ford's dip, on the
/// sidewalk's top where there is one, and goes from there to the flat ground or to the height the
/// side's section sets (over the road's own height there, or a level of the stage).
pub(super) fn land_cut(
    prep: &Prep,
    land: &LandAlong,
    way: f64,
    place: V2,
    inner: [f64; 2],
    cross: &Cross,
) -> LandCut {
    let level = prep.profile.base_at(way) - f64::from(HEIGHT);
    let side = |n: usize| {
        let walk = cross.sides[n];
        level + if walk.present { walk.kerb } else { 0.0 }
    };
    let flat = f64::from(HEIGHT);
    LandCut::new(place, inner, [side(0), side(1)], cross.ground, land.at(way))
        .with_side(0, &cross.land[0], level, flat)
        .with_side(1, &cross.land[1], level, flat)
}

/// The land of a cut: its heights, and how many faces of ground each side has across it.
#[derive(Clone, Copy, Debug)]
pub(super) struct CutLand {
    pub cut: LandCut,
    pub faces: [usize; 2],
}

/// The cross-section at a cut: `inner` is where each side's verge ends and the ground begins,
/// `ground` the width of each side's ground and `level` the road's height. A side with a sidewalk
/// has the kerb's face standing on the road's edge and the sidewalk's top at the kerb's height; its
/// verge and ground begin from that height, the ground following `land` out to its edge in rows. In
/// a road that has fords `bank` says where the bank's top is, a point more of the ground each side
/// that is on the land's own line (the land is laid from the road's height without the dip) except
/// in a ford, where it is lifted to the water.
pub(super) fn cross_section(
    cross: &Cross,
    ground_look: Look,
    inner: [f64; 2],
    ground: [f64; 2],
    level: f64,
    bank: Option<BankCut>,
    land: CutLand,
) -> Layout {
    let mut lifted = 0.0f64;
    // One side from the road's edge outwards: the distance, the height, the look of the band
    // that ends at each point (the road's for the edge itself, where no band ends: it is not used)
    // and whether a face of that band is wet in a ford.
    let mut side = |n: usize| -> Vec<(f64, f64, Look, Band, bool)> {
        let walk = cross.sides[n];
        let kerb = if walk.present { walk.kerb } else { 0.0 };
        let shoulder = level + kerb;
        let mut points = vec![(cross.half, level, cross.road, Band::Road, true)];
        if walk.present {
            let kerb = Look {
                kind: walk.kerb_look.kind | TWO_SIDED,
                ..walk.kerb_look
            };
            // The kerb's face leans out by its angle: the sidewalk's top begins that far from the
            // road's edge (no further than the sidewalk reaches).
            let run = road_over::kerb_run(walk.kerb, walk.angle, walk.width);
            points.push((cross.half + run, level + walk.kerb, kerb, Band::Kerb, true));
            points.push((
                cross.half + walk.width,
                shoulder,
                walk.look,
                Band::Sidewalk,
                true,
            ));
        }
        points.push((inner[n], shoulder, cross.verge, Band::Verge, true));
        let mut run = 0.0;
        if let Some(b) = bank {
            run = b.run[n];
            // The land's own line at the bank's top.
            let natural = land.cut.height(n, run);
            let top = match b.water {
                Some((water, share)) => {
                    let lift = (water - natural).max(0.0);
                    lifted = lifted.max(lift);
                    natural + lift * share
                }
                None => natural,
            };
            points.push((inner[n] + run, top, ground_look, Band::Ground, true));
        }
        // The land follows its curve out to the ground's edge, in rows.
        let faces = land.faces[n];
        for k in 1..=faces {
            let beyond = land.cut.row(n, k, faces, run, ground[n]);
            points.push((
                inner[n] + beyond,
                land.cut.height(n, beyond),
                ground_look,
                Band::Ground,
                false,
            ));
        }
        points
    };
    let (positive, negative) = (side(0), side(1));
    let water = bank.map(|b| WaterEdge {
        negative: -(inner[1] + b.run[1]),
        positive: inner[0] + b.run[0],
        lifted,
    });
    let mut points = Vec::with_capacity(positive.len() + negative.len());
    let mut looks = Vec::with_capacity(positive.len() + negative.len() - 1);
    let mut wet = Vec::with_capacity(positive.len() + negative.len() - 1);
    // The negative side from its outer edge in (the band at each point is the one beyond it).
    for k in (0..negative.len()).rev() {
        points.push((-negative[k].0, negative[k].1));
        if k > 0 {
            looks.push((negative[k].2, negative[k].3));
            wet.push(negative[k].4);
        }
    }
    let road_band = looks.len();
    looks.push((cross.road, Band::Road));
    wet.push(true);
    for (k, &(distance, up, look, band, is_wet)) in positive.iter().enumerate() {
        points.push((distance, up));
        if k > 0 {
            looks.push((look, band));
            wet.push(is_wet);
        }
    }
    Layout {
        points,
        looks,
        road_band,
        wet,
        water,
    }
}

/// The fade of the picture over the strip of band `band` on `side` of the road (0 the driver's right).
fn strip_fade(cross: &Cross, band: Band, side: usize) -> Fade {
    let fades = &cross.fades;
    match band {
        Band::Road => fades.road,
        Band::Verge => fades.verge,
        Band::Sidewalk => cross.sides[side].fade,
        Band::Ground => fades.ground,
        Band::Kerb | Band::Water => Fade::default(),
    }
}

/// `look` with the picture over its own laid the way its own is turned (the picture over is laid
/// after the face's placement is settled).
fn over_laid(look: Look) -> Look {
    if look.second_texture == 0 {
        look
    } else {
        look.with_second(look.second_texture)
    }
}

/// The first-timed checkpoints: the start line, the splits and the finish line. The splits are the
/// ones `split_every` metres apart along the road (filling the road) and the ones the player placed
/// (`placed`: their ways from the start line, in metres), which are always kept: a spaced split
/// closer than `LEAST_SPLIT` to a placed one (or to a spaced one before it) is left out.
///
/// Refused, with the metres to move: a placed split before the start line or after the finish
/// line, or nearer than `LEAST_SPLIT` to the start, the finish or another placed split; and more
/// timed places than a stage has.
fn timed_places(
    span: usize,
    length: f64,
    step: f64,
    split_every: f64,
    placed: &[f64],
    spot: &dyn Fn(f64) -> Option<Where>,
) -> Result<Vec<usize>, EditError> {
    let least = f64::from(LEAST_SPLIT) / MM;
    let start = RUN_UP;
    let finish = RUN_UP + span;
    let mut ways: Vec<f64> = placed.to_vec();
    ways.sort_by(f64::total_cmp);
    let mut before = 0.0;
    for (n, &way) in ways.iter().enumerate() {
        let near = |other: f64, what: &str| -> Result<(), EditError> {
            if (way - other).abs() < least {
                let reason = format!(
                    "the split {way:.0} m along the road is {:.0} m from {what}, splits are at least {least:.0} m apart: move it {:.0} m further away",
                    (way - other).abs(),
                    least - (way - other).abs()
                );
                Err(match spot(way) {
                    Some(place) => EditError::at(place, reason),
                    None => EditError::new(reason),
                })
            } else {
                Ok(())
            }
        };
        if way < 0.0 || way > length {
            let (what, off) = if way < 0.0 {
                ("before the start line", -way)
            } else {
                ("after the finish line", way - length)
            };
            let reason = format!(
                "a split is {off:.0} m {what}: the splits are between the start and the finish line (move it, take its mark off, or place the {} elsewhere)",
                if way < 0.0 {
                    "start line"
                } else {
                    "finish line"
                }
            );
            return Err(match spot(way) {
                Some(place) => EditError::at(place, reason),
                None => EditError::new(reason),
            });
        }
        near(0.0, "the start")?;
        near(length, "the finish")?;
        if n > 0 {
            near(before, "the split before it")?;
        }
        before = way;
    }
    let place_of = |way: f64| (start + (way / step).round() as usize).clamp(start + 1, finish - 1);
    let mut places = vec![start];
    let mut m = 1.0;
    let mut spaced = Vec::new();
    while m * split_every < length - 2.0 * step {
        let way = m * split_every;
        // The spacing fills: a place near a placed split is left out.
        if ways.iter().all(|&w| (w - way).abs() >= least) {
            spaced.push(place_of(way));
        }
        m += 1.0;
    }
    let mut all: Vec<usize> = spaced
        .into_iter()
        .chain(ways.iter().map(|&w| place_of(w)))
        .collect();
    all.sort_unstable();
    all.dedup();
    for k in all {
        if k > *places.last().unwrap_or(&start) && k + 1 < finish {
            places.push(k);
        }
    }
    places.push(finish);
    if places.len() > MOST_TIMED {
        return Err(EditError::new(format!(
            "the splits {:.0} m apart and the {} placed make {} timed places of the road's {:.0} m, a stage has at most {MOST_TIMED} (the start, the splits and the finish): space them at least {:.0} m apart or take placed splits away",
            split_every,
            ways.len(),
            places.len(),
            length,
            length / (MOST_TIMED as f64 - 1.0)
        )));
    }
    Ok(places)
}

/// A face of a road laid: its corners (points of the road's own list; a triangle repeats the last),
/// the look it is made with and what band of the cross-section it is.
#[derive(Clone, Copy, Debug)]
pub(super) struct LaidFace {
    pub corners: [u32; 4],
    pub look: Look,
    pub band: Band,
    /// The opacity of the picture over the face's own (`look.second_texture`) at each corner; none
    /// where the look has no such picture.
    pub opacity: [u8; 4],
}

/// A road laid as points and faces, before the stage is put together.
#[derive(Clone, Debug)]
pub(super) struct Laid {
    /// The cross-sections of the legs of junctions the road has, as the hub of each needs them (the
    /// leg's number in the plan, and the cut).
    pub stations: Vec<(usize, road_hub::Station)>,
    pub points: Vec<Point>,
    pub faces: Vec<LaidFace>,
    /// The face that is the road after each cut (none after the last, or between the two cuts at
    /// one place).
    pub road_face: Vec<Option<usize>>,
    /// The way along the road of each cut.
    pub along: Vec<f64>,
    /// The water of the road's fords: its points and its faces (corners are numbers among these
    /// points). It is laid over the road after the roads are put together, so no junction cuts it.
    pub water_points: Vec<Point>,
    pub water_faces: Vec<LaidFace>,
    /// The cut each face lies after (the strip between cut `i` and the next), by face number; the
    /// faces of a hub or a mouth have none.
    pub face_cut: Vec<usize>,
    /// Where each cut's verge ends and how wide its ground is as laid (the room the ground had
    /// left it), by cut.
    pub shape: Vec<([f64; 2], [f64; 2])>,
    /// What the road laid may leave wrong, each with its place (a trouble that lasts over several
    /// cuts in a row is told once).
    pub warnings: Vec<Warning>,
    /// On a stage whose land follows its roads: the land of each cut, its verges as laid (none
    /// else).
    pub land: Vec<LandCut>,
    /// The places on the plan (16.16) of the ground points whose heights a ford's banks set, which
    /// the stage's land leaves as they are.
    pub kept: Vec<(i32, i32)>,
    /// The cuts whose ground the road's own bends or another part of it cut short, where the
    /// faces may leave a hole between them (`land_fill::close_holes`).
    pub squeezes: Vec<land_fill::Squeeze>,
}

/// The warnings of a road's cuts: a trouble of one kind that lasts over cuts next to one another is
/// told once, at its first cut.
#[derive(Default)]
pub(super) struct CutWarnings {
    /// The kind (what it is, and the side of the road it is on), the last cut it was seen at and the
    /// warning.
    told: Vec<(Kind, usize, Warning)>,
}

/// What a warning of a cut is about and on which side of the road (0 or 1; 0 where it has none).
pub(super) type Kind = (&'static str, usize);

impl CutWarnings {
    /// Trouble of `kind` at cut `cut`; `warning` makes the words, when it is not the continuation of
    /// the trouble of the cut before.
    pub(super) fn at(&mut self, kind: Kind, cut: usize, warning: impl FnOnce() -> Warning) {
        if let Some(last) = self
            .told
            .iter_mut()
            .rev()
            .find(|(k, last, _)| *k == kind && cut <= *last + 1)
        {
            last.1 = cut;
            return;
        }
        self.told.push((kind, cut, warning()));
    }

    fn into_list(self) -> Vec<Warning> {
        self.told.into_iter().map(|(_, _, w)| w).collect()
    }
}

/// A road ready to be laid: its line's curve, height profile and sections.
#[derive(Clone, Debug)]
pub(super) struct Prep {
    /// The check number of the line.
    pub id: u32,
    pub label: String,
    pub road: Road,
    pub centre: Centre,
    pub profile: Profile,
    pub sections: Along,
    /// The fords the road has (the profile's dips are theirs).
    pub fords: Vec<FordPlan>,
    pub length: f64,
    /// The way along the road, in metres, of each point the player made a split (`LinePoint::split`).
    pub placed_splits: Vec<f64>,
    /// The ways of the points the player marked as the start line and the finish line
    /// (`LinePoint::route_end`; the first of each).
    pub placed_ends: Placed,
    /// The radius of the kerbs at the mouth where the road starts and where it ends, in metres: the
    /// `corner` of its first and last points where it meets another road (None where the point has
    /// none set: the junction palette's radius is taken).
    pub mouth: [Option<f64>; 2],
    /// The places of the line's points, in metres.
    pub drawn: Vec<V2>,
    /// What the line asks that the road may not be laid well with, told before it is laid.
    pub warnings: Vec<Warning>,
    /// The settings of the land beside the road, from the points that set them.
    pub land: LandAlong,
}

/// The fords the points of a road make, ready to be laid; the profile has no dips yet. All are
/// laid; a warning goes to `warnings` for a ford that does not fit on the road, two that overlap,
/// one where the road is not level enough to hold water.
fn fords_of(
    label: &str,
    points: &[LinePoint],
    centre: &Centre,
    profile: &Profile,
    warnings: &mut Vec<Warning>,
) -> Vec<FordPlan> {
    let mut plans: Vec<(usize, FordPlan)> = Vec::new();
    for (k, way) in point_ways(points, centre).into_iter().enumerate() {
        let Some(ford) = points[k].ford else { continue };
        let plan = FordPlan::new(&ford, way, profile.base_at(way));
        let (first, last) = plan.dip.span();
        if first < 0.0 || last > centre.total {
            warnings.push(Warning::new(
                centre.spot(way),
                format!(
                    "{label}: the ford at point {} needs {:.0} m of road each side of the point (its bottom and two ramps) and has {:.0} m, so its dip runs off the end of the road: move the ford in, make it shallower or shorter",
                    k + 1,
                    (last - first) / 2.0,
                    way.min(centre.total - way).max(0.0)
                ),
            ));
        }
        // The water is flat: the road under it may not rise or fall by more than a quarter of the
        // ford's depth over it, or the water would hang over the lower end.
        let mut s = first;
        while s <= last {
            let off = (profile.base_at(s) - plan.level).abs();
            if off > plan.dip.depth * MOST_OFF_LEVEL {
                let spot = centre.spot(s);
                warnings.push(Warning::new(
                    spot,
                    format!(
                        "{label}: the ford at point {} is too steep or uneven for water: the road is {off:.2} m higher or lower {} than at the point, the most is {:.2} m (a quarter of the ford's depth), so the water hangs over the lower end: fix the heights of the points level there, or make the ford deeper",
                        k + 1,
                        spot.say(),
                        plan.dip.depth * MOST_OFF_LEVEL
                    ),
                ));
                break;
            }
            s += FORD_CHECK_STEP;
        }
        plans.push((k, plan));
    }
    for pair in plans.windows(2) {
        let (a, b) = (pair[0].1.dip.span(), pair[1].1.dip.span());
        if b.0 < a.1 + FORD_APART {
            warnings.push(Warning::new(
                centre.spot((a.1 + b.0) / 2.0),
                format!(
                    "{label}: the fords at points {} and {} are too near each other (their ramps and bottoms need {:.0} m and {:.0} m, and {FORD_APART:.0} m of road between), so their dips run into one another: move one or make them shorter",
                    pair[0].0 + 1,
                    pair[1].0 + 1,
                    a.1 - a.0,
                    b.1 - b.0
                ),
            ));
        }
    }
    plans.into_iter().map(|(_, p)| p).collect()
}

/// The roads' preparations. A secondary road that starts or ends at a point of another road that
/// has a bend radius (within `STREET_REACH` of it) starts there on the bend's arc, at its middle (a
/// side road's mouth on the outside of a street corner), and the bend is a street corner (`CORNER_EDGE`).
fn preps_of(roads: &[(&Line, Road)], work: &RoadWork) -> Result<Vec<Prep>, EditError> {
    let mut lines: Vec<Line> = roads.iter().map(|(line, _)| (*line).clone()).collect();
    // The bends of each road as drawn, worked out once (only a secondary road's ends ask).
    let drawn_bends: Vec<Vec<_>> = if roads.iter().any(|r| !r.1.main) {
        roads.iter().map(|(line, _)| bends(&line.points)).collect()
    } else {
        Vec::new()
    };
    for k in 0..roads.len() {
        if roads[k].1.main {
            continue;
        }
        for end in [0, lines[k].points.len().saturating_sub(1)] {
            let Some(here) = lines[k].points.get(end).map(LinePoint::metres) else {
                continue;
            };
            for (j, others) in drawn_bends.iter().enumerate() {
                if j == k {
                    continue;
                }
                if let Some(bend) = others.iter().find(|b| dist(b.at, here) <= STREET_REACH) {
                    let middle = bend.middle();
                    lines[k].points[end].x = (middle[0] * MM).round() as i32;
                    lines[k].points[end].z = (middle[1] * MM).round() as i32;
                    break;
                }
            }
            // A road that starts or ends within `STREET_REACH` of another road's square corner
            // starts exactly at the corner's point, so that it is a leg of that corner's hub.
            let corner = lines
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != k)
                .flat_map(|(_, line)| line.points.iter())
                .filter(|p| p.corner.is_some())
                .map(|p| (dist(p.metres(), here), p.x, p.z))
                .filter(|c| c.0 <= STREET_REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, x, z)) = corner {
                lines[k].points[end].x = x;
                lines[k].points[end].z = z;
            }
        }
    }
    let mut preps: Vec<Prep> = Vec::with_capacity(roads.len());
    let mut cuts = 0usize;
    for (k, (_, road)) in roads.iter().enumerate() {
        work.reached(PREPARING * k as f64 / roads.len() as f64)?;
        let prep = Prep::new(&lines[k], road).map_err(|e| e.on_line(lines[k].id))?;
        // The cuts the roads need together, counted as each is prepared: a stage of roads that
        // cannot be held is refused before the next road is looked at.
        cuts += least_cuts(prep.length);
        if cuts * LEAST_FACES_PER_CUT > MOST_FACES {
            return Err(EditError::new(format!(
                "the stage's roads are too long together: up to {} of them ({:.1} km) need at least {cuts} cuts across them, which is {} faces at the least, and the game holds {MOST_FACES} (shorten the roads or take some away)",
                k + 1,
                preps.iter().chain([&prep]).map(|p| p.length).sum::<f64>() / 1000.0,
                cuts * LEAST_FACES_PER_CUT
            )));
        }
        preps.push(prep);
    }
    for (prep, line) in preps.iter_mut().zip(&lines) {
        let knots = point_ways(&line.points, &prep.centre)
            .into_iter()
            .zip(&line.points)
            .filter_map(|(way, p)| p.land.map(|land| (way, land)))
            .collect();
        prep.land = LandAlong::new(knots);
    }
    Ok(preps)
}

/// The share of a build the roads' preparation is.
const PREPARING: f64 = 0.1;
/// The share the roads' joining (where they meet) is, and the laying of the roads.
const JOINING: f64 = 0.3;
const LAYING: f64 = 0.5;

/// The faces a cut across a road makes at the least (its road surface).
const LEAST_FACES_PER_CUT: usize = 1;

/// The length in kilometres of the road's control points taken in a straight line, when that alone
/// is more than the cuts a road may have (no curve through the points is shorter). Looked at before
/// the curve is sampled, so a road thousands of kilometres long is refused at once.
pub(super) fn chords_too_long(points: &[LinePoint]) -> Option<f64> {
    let metres: f64 = points
        .windows(2)
        .map(|w| {
            let (dx, dz) = (
                f64::from(w[1].x) - f64::from(w[0].x),
                f64::from(w[1].z) - f64::from(w[0].z),
            );
            (dx * dx + dz * dz).sqrt() / MM
        })
        .sum();
    (least_cuts(metres) > MOST_CUTS).then_some(metres / 1000.0)
}

/// The cuts a road of `length` metres needs at the least: a cut is never further from the last
/// than the step (about a checkpoint's distance), so the road is cut at least as many times as
/// there are steps (more where it bends, rises or meets another road).
fn least_cuts(length: f64) -> usize {
    (length / CHECKPOINT_STEP).round().max(1.0) as usize
}

impl Prep {
    pub(super) fn new(line: &Line, road: &Road) -> Result<Self, EditError> {
        let label = line.label();
        if let Some(why) = line.problem() {
            return Err(EditError::new(why));
        }
        let mut warnings = Vec::new();
        for (n, p) in line.points.iter().enumerate() {
            let Some(mm) = p.radius else { continue };
            let least = least_radius(road);
            if f64::from(mm) / MM < least - 1.0e-6 {
                warnings.push(Warning::new(
                    Where::point(n, p.metres()),
                    format!(
                        "{label}, point {}: the bend's radius is {:.1} m, the road needs at least {least:.1} m (its half width and {CORNER_EDGE:.0} m): the road's inner edge is squeezed there",
                        n + 1,
                        f64::from(mm) / MM
                    ),
                ));
            }
        }
        let points: Vec<LinePoint> = line
            .points
            .iter()
            .map(|p| LinePoint {
                smooth: p.corner.is_none(),
                ..*p
            })
            .collect();
        let mut centre =
            Centre::of(&points).map_err(|why| EditError::new(format!("{label}: {why}")))?;
        // Before anything is worked out a metre at a time along the road: a road that would need
        // more cuts across it than the game can hold is refused by its length. The main road is
        // also bound by the checkpoints a stage has.
        let cuts = least_cuts(centre.total);
        if cuts > MOST_CUTS {
            return Err(EditError::new(format!(
                "{label} is {:.1} km long: it needs at least {cuts} cuts across it (one every {CHECKPOINT_STEP:.0} m at the most) and a road has at most {MOST_CUTS}, about {:.0} km",
                centre.total / 1000.0,
                MOST_CUTS as f64 * CHECKPOINT_STEP / 1000.0
            )));
        }
        // A road that ends at its points has its run-up and run-out between them.
        if road.main && cuts > MOST_SPAN + road_route::inside_checkpoints(road.ends) {
            return Err(EditError::new(road_route::length_problem(
                &label,
                centre.total,
                road.ends,
            )));
        }
        for m in centre.mitres.iter().filter(|m| m.turn > MOST_MITRE_TURN) {
            let spot = centre.spot(m.way);
            warnings.push(Warning::new(
                spot,
                format!(
                    "{label}: the square corner {} turns {:.0} degrees, past {:.0}: its mitre is far wider than the road",
                    spot.say(),
                    m.turn.to_degrees(),
                    MOST_MITRE_TURN.to_degrees()
                ),
            ));
        }
        let profile = profile_of(&points, &centre, road_height::Ends::of(road.main))
            .map_err(|e| EditError(format!("{label}: {}", e.0), e.1))?;
        let fords = fords_of(&label, &points, &centre, &profile, &mut warnings);
        let profile = profile.with_dips(fords.iter().map(|f| f.dip).collect());
        let corners: Vec<f64> = centre.mitres.iter().map(|m| m.way).collect();
        let sections =
            Along::new(road, &section_ways(&points, &centre)).with_abrupt_starts_at(&corners);
        centre.widen_zones(&sections);
        let length = centre.total;
        let ways = point_ways(&points, &centre);
        let placed_splits = ways
            .iter()
            .zip(&points)
            .filter_map(|(&way, p)| p.split.then_some(way))
            .collect();
        let placed_ends = placed_ends(&points, &ways);
        Ok(Self {
            id: line.id,
            label,
            road: *road,
            centre,
            profile,
            sections,
            fords,
            length,
            placed_splits,
            placed_ends,
            drawn: line.points.iter().map(LinePoint::metres).collect(),
            warnings: warnings
                .into_iter()
                .map(|w| Warning {
                    place: w.place.on(line.id),
                    ..w
                })
                .collect(),
            mouth: [line.points.first(), line.points.last()]
                .map(|p| p.and_then(|p| p.corner).map(|mm| f64::from(mm) / MM)),
            land: LandAlong::default(),
        })
    }
}

/// Where the route lies along the main road `prep` (`road_route::plan`): refused, at the line, when
/// the line has no room for it.
fn route_of(prep: &Prep) -> Result<road_route::RoutePlan, EditError> {
    road_route::plan(&prep.label, prep.length, prep.road.ends, prep.placed_ends).map_err(|why| {
        let at = prep.placed_ends.start.or(prep.placed_ends.finish);
        match at {
            Some(way) => EditError::at(prep.centre.spot(way).on(prep.id), why),
            None => EditError::new(why),
        }
    })
}

/// The ways each road is laid between and the cuts across it, about, apart: the main road as its
/// ends lie (`road_route::laid_range`, with cuts `step` apart), a secondary road along its length.
fn laying_ranges(preps: &[Prep], main: usize, step: f64) -> Vec<(f64, f64, f64)> {
    preps
        .iter()
        .enumerate()
        .map(|(k, prep)| {
            if k == main {
                let (from, to) = road_route::laid_range(prep.length, prep.road.ends, step);
                (from, to, step)
            } else {
                (0.0, prep.length, secondary_step(prep.length))
            }
        })
        .collect()
}

/// A side of a road: the right of the way it is laid in (the positive offsets of its cross-section)
/// or the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoadSide {
    Right,
    Left,
}

impl RoadSide {
    pub fn label(self) -> &'static str {
        match self {
            RoadSide::Right => "right",
            RoadSide::Left => "left",
        }
    }

    pub fn other(self) -> Self {
        match self {
            RoadSide::Right => RoadSide::Left,
            RoadSide::Left => RoadSide::Right,
        }
    }
}

/// A ford of a road as a line crossing the road needs it: the ways along the road the water (with its
/// ramps) lies between, the width of its bank beyond the road's edge, and the height of its water
/// in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FordSpan {
    pub from: f64,
    pub to: f64,
    pub bank: f64,
    pub level: f64,
}

/// A road worked out far enough for a line tied to it (`lines_tie`): where its edges are along it,
/// and the stretches where a line may not run (a junction's mouth, a ford).
#[derive(Clone, Debug)]
pub struct TieRoad {
    prep: Prep,
    mouths: Vec<(f64, f64)>,
    /// The ways the road is laid between: a secondary road its length (on to the middle of a road
    /// it ends on), the main road as its ends lie (`road_route::laid_range`).
    laid: (f64, f64),
}

impl TieRoad {
    /// The road's length, in metres.
    pub fn length(&self) -> f64 {
        self.prep.length
    }

    /// How far the road's edge is from its centre at the way `s`, on `side`: the road's half width,
    /// and with a sidewalk on that side its width too (the outer edge of what is built for walking).
    pub fn edge(&self, side: RoadSide, s: f64) -> f64 {
        let cross = self.prep.sections.at(s, s);
        let walk = cross.sides[side as usize];
        cross.half + if walk.present { walk.width } else { 0.0 }
    }

    /// The place `distance` metres beyond the road's edge on `side` at the way `s` (before the
    /// road's start and after its end, along the straight the road goes on in).
    pub fn place(&self, side: RoadSide, s: f64, distance: f64) -> [f64; 2] {
        let at = self.prep.centre.at(s);
        let across = side_of(self.prep.centre.tangent(s));
        let off = self.edge(side, s) + distance;
        let off = if side == RoadSide::Right { off } else { -off };
        [at[0] + across[0] * off, at[1] + across[1] * off]
    }

    /// Half the width of the road's surface (its asphalt, without verge or sidewalk) at the way `s`.
    pub fn half_width(&self, s: f64) -> f64 {
        self.prep.sections.at(s, s).half
    }

    /// How far the road's built width reaches from its centre at the way `s`, on `side`: the road, its
    /// verge and its sidewalk (what a ford's water covers; the ground beyond is the stage's).
    pub fn built_edge(&self, side: RoadSide, s: f64) -> f64 {
        let cross = self.prep.sections.at(s, s);
        let walk = cross.sides[side as usize];
        cross.half + cross.verge_width + if walk.present { walk.width } else { 0.0 }
    }

    /// The way along the road nearest to the place `at`, and how far it lies from the road's edge
    /// (beyond it is positive) on the side it is on.
    pub fn nearest(&self, at: [f64; 2]) -> (f64, RoadSide, f64) {
        self.nearest_by(at, |side, way| self.edge(side, way))
    }

    /// `nearest`, with the distance taken from the edge of the road's built width (`built_edge`).
    /// The road is built only between the ends it is laid to: a place past one is beyond the road
    /// by how far it lies past the end (and beside it), however near the line the road would go on
    /// in it lies.
    pub fn nearest_built(&self, at: [f64; 2]) -> (f64, RoadSide, f64) {
        let (way, side, beside) = self.nearest_by(at, |side, way| self.built_edge(side, way));
        let past = self.past_laid_end(at, way);
        let beyond = if past <= 0.0 {
            beside
        } else if beside <= 0.0 {
            past
        } else {
            (past * past + beside * beside).sqrt()
        };
        (way, side, beyond)
    }

    /// How far, in metres, the place `at` (whose nearest way along the road is `way`) lies along
    /// the road past the end it is laid to (0 or less: not past it). Only a place nearest an end of
    /// the road's middle can be past it.
    fn past_laid_end(&self, at: [f64; 2], way: f64) -> f64 {
        // The way of an end, give or take the rounding of the sum of the segments' lengths.
        const AT_END: f64 = 1.0e-6;
        let centre = &self.prep.centre;
        let (Some(&first), Some(&last)) = (centre.poly.first(), centre.poly.last()) else {
            return 0.0;
        };
        let along = |from: V2, way: V2| {
            let d = sub(at, from);
            d[0] * way[0] + d[1] * way[1]
        };
        if way <= AT_END {
            along(first, [-centre.head[0], -centre.head[1]]) + self.laid.0.min(0.0)
        } else if way >= centre.total - AT_END {
            along(last, centre.tail) - (self.laid.1 - centre.total).max(0.0)
        } else {
            0.0
        }
    }

    fn nearest_by(
        &self,
        at: [f64; 2],
        edge: impl Fn(RoadSide, f64) -> f64,
    ) -> (f64, RoadSide, f64) {
        let centre = &self.prep.centre;
        let mut best = (f64::INFINITY, 0.0, 0.0);
        for (k, pair) in centre.poly.windows(2).enumerate() {
            let q = segment_nearest(at, pair[0], pair[1]);
            let d = dist(at, q);
            if d < best.0 {
                let t = dist(pair[0], q);
                let side = side_of(unit(sub(pair[1], pair[0])));
                let lateral = (at[0] - q[0]) * side[0] + (at[1] - q[1]) * side[1];
                best = (d, centre.along[k] + t, lateral);
            }
        }
        let (_, way, lateral) = best;
        let side = if lateral >= 0.0 {
            RoadSide::Right
        } else {
            RoadSide::Left
        };
        (way, side, lateral.abs() - edge(side, way))
    }

    /// The place of the road's middle at the way `s` (held to the road), in metres.
    pub fn centre(&self, s: f64) -> [f64; 2] {
        self.prep.centre.at(s.clamp(0.0, self.prep.length))
    }

    /// The direction the road runs in at the way `s`: a unit vector on the plan.
    pub fn direction(&self, s: f64) -> [f64; 2] {
        self.prep.centre.tangent(s)
    }

    /// The road's fords: where the water lies along the road and how far beyond the road's edge the
    /// ford's bank reaches.
    pub fn fords(&self) -> Vec<FordSpan> {
        self.prep
            .fords
            .iter()
            .map(|f| {
                let (from, to) = f.dip.span();
                FordSpan {
                    from,
                    to,
                    bank: f.bank,
                    level: f.level,
                }
            })
            .collect()
    }

    /// The stretches, as `(from, to)` ways ascending, where a line along the road is cut: the
    /// mouths of the roads that meet it and the fords' water, with their ramps.
    pub fn cuts(&self) -> Vec<(f64, f64)> {
        let mut zones = self.cut_zones();
        zones.sort_by(|a, b| a.0.total_cmp(&b.0));
        let out: Vec<(f64, f64)> = zones.into_iter().map(|(from, to, _)| (from, to)).collect();
        Self::merged(out)
    }

    /// Each stretch `cuts` merges, as `(from, to, junction)`: a junction's zone (the mouths of the
    /// road that meets this one, with its kerbs) or a ford's water with its ramps.
    pub fn cut_zones(&self) -> Vec<(f64, f64, bool)> {
        let mut out: Vec<(f64, f64, bool)> = self
            .mouths
            .iter()
            .map(|&(from, to)| (from, to, true))
            .collect();
        out.extend(self.prep.fords.iter().map(|f| {
            let (from, to) = f.dip.span();
            (from, to, false)
        }));
        out
    }

    fn merged(mut out: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for c in out {
            match merged.last_mut() {
                Some(last) if c.0 <= last.1 => last.1 = last.1.max(c.1),
                _ => merged.push(c),
            }
        }
        merged
    }
}

/// The square corners of each road, with the place of each.
fn square_corners(preps: &[Prep]) -> Vec<Vec<(Mitre, V2)>> {
    preps
        .iter()
        .map(|p| {
            p.centre
                .mitres
                .iter()
                .map(|m| (*m, p.centre.at(m.way)))
                .collect()
        })
        .collect()
}

/// The stage's roads worked out for the lines tied to them, in the order of `roads` (as
/// `build_stage` takes them): refused, with the reason, as it refuses a stage whose roads cannot be
/// laid. `told` says which road runs through the places where roads meet.
pub fn tie_roads(
    roads: &[(&Line, Road)],
    told: &[PlaceOverride],
) -> Result<Vec<TieRoad>, EditError> {
    let work = RoadWork::new();
    let mut preps = preps_of(roads, &work)?;
    let mut plans: Vec<Plan> = vec![Plan::default(); preps.len()];
    // A stage of one road lays it as its main road.
    let main = match roads.iter().position(|r| r.1.main) {
        Some(main) => main,
        None if preps.len() == 1 => 0,
        None => return Err(EditError::new("the stage has no main road")),
    };
    let step = preps[main].length / (preps[main].length / CHECKPOINT_STEP).round().max(1.0);
    let mut ranges = laying_ranges(&preps, main, step);
    // A stage whose junctions are patches cuts its tied lines where the patches' roads and rounded
    // corners meet each road.
    if preps.len() > 1 && roads[main].1.junctions == JunctionBuild::Patch {
        let lines: Vec<&Line> = roads.iter().map(|r| r.0).collect();
        let (_, _, meetings) = junction_patch::claim_order(&lines, &preps, told);
        let feet = (0..preps.len())
            .map(|k| {
                let (from, to, step) = ranges[k];
                Footprint::new(&preps[k], &Plan::default(), from, to, step, &work)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mitres = square_corners(&preps);
        let mouths = junction_patch::patch_mouths(&preps, &feet, &meetings, &mitres);
        return Ok(preps
            .into_iter()
            .zip(mouths)
            .zip(ranges)
            .map(|((prep, mouths), (from, to, _))| TieRoad {
                prep,
                mouths,
                laid: (from, to),
            })
            .collect());
    }
    if preps.len() > 1 {
        plans = road_junction::plan(&mut preps, main, &mut ranges, told, &work)?.plans;
    }
    Ok(preps
        .into_iter()
        .zip(plans)
        .zip(ranges)
        .map(|((prep, plan), (from, to, _))| TieRoad {
            prep,
            mouths: plan
                .mouths
                .iter()
                .map(|&(way, zone)| (way - zone, way + zone))
                .collect(),
            laid: (from, to),
        })
        .collect())
}

/// Where a road line's middle is `way` metres along it and its height there: the place in metres
/// and the height in the measure of the points' heights, and the road's length. The road alone is
/// worked out (no junction), so it is what a road attached to it can be put on whatever the
/// junctions say.
pub fn place_at(line: &Line, road: Road, way: f64) -> Result<(V2, f64, f64), EditError> {
    let preps = preps_of(&[(line, road)], &RoadWork::new())?;
    let prep = &preps[0];
    let way = way.clamp(0.0, prep.length);
    Ok((prep.centre.at(way), prep.profile.at(way), prep.length))
}

/// A place on a road line's middle given as a point of the line and a way from it: what
/// `place_from_point` finds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointPlace {
    /// The place, in metres.
    pub place: V2,
    /// The road's height there, in the measure of the points' heights.
    pub height: f64,
    /// The way along the whole road, in metres (not held to the road: a way past its end shows).
    pub way: f64,
    /// The road's length.
    pub length: f64,
}

/// Where a road line's middle is `from` metres along it from its point `point` (negative: back
/// from it), worked out as `place_at`. The way of a point is where the road's middle passes it
/// (a bend with a radius: the arc's vertex nearest the point). `None` when the line has no such
/// point.
pub fn place_from_point(
    line: &Line,
    road: Road,
    point: usize,
    from: f64,
) -> Result<Option<PointPlace>, EditError> {
    let preps = preps_of(&[(line, road)], &RoadWork::new())?;
    let prep = &preps[0];
    let Some(&at_point) = prep.centre.point_ways().get(point) else {
        return Ok(None);
    };
    let way = at_point + from;
    let held = way.clamp(0.0, prep.length);
    Ok(Some(PointPlace {
        place: prep.centre.at(held),
        height: prep.profile.at(held),
        way,
        length: prep.length,
    }))
}

/// `place_from_point` for many places of one road (worked out once): each a point of the line and
/// a way from it in metres.
pub fn places_from_points(
    line: &Line,
    road: Road,
    anchors: &[(usize, f64)],
) -> Result<Vec<Option<PointPlace>>, EditError> {
    let preps = preps_of(&[(line, road)], &RoadWork::new())?;
    let prep = &preps[0];
    let ways = prep.centre.point_ways();
    Ok(anchors
        .iter()
        .map(|&(point, from)| {
            let way = ways.get(point)? + from;
            let held = way.clamp(0.0, prep.length);
            Some(PointPlace {
                place: prep.centre.at(held),
                height: prep.profile.at(held),
                way,
                length: prep.length,
            })
        })
        .collect())
}

/// `anchor_near` for many places near one road (worked out once).
pub fn anchors_near(
    line: &Line,
    road: Road,
    places: &[V2],
    snap: f64,
) -> Result<Vec<PointAnchor>, EditError> {
    let preps = preps_of(&[(line, road)], &RoadWork::new())?;
    Ok(places
        .iter()
        .map(|&at| anchor_on(&preps[0], at, snap))
        .collect())
}

/// A place on a road line's middle as a point of the line and a way from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointAnchor {
    /// The point: the last one at or before the place (the first when the place is before all).
    pub point: usize,
    /// Metres along the road from the point to the place.
    pub from: f64,
    /// How far the road's middle is from the place asked for, in metres.
    pub away: f64,
}

/// The place on the middle of road line `line` nearest to `at` (metres), as a point of the line and
/// the way from it. A place within `snap` metres (along the road) of a point is that point exactly
/// (`from` is 0), so that it is carried with it exactly.
pub fn anchor_near(line: &Line, road: Road, at: V2, snap: f64) -> Result<PointAnchor, EditError> {
    let preps = preps_of(&[(line, road)], &RoadWork::new())?;
    Ok(anchor_on(&preps[0], at, snap))
}

/// `anchor_near` on a road already prepared.
fn anchor_on(prep: &Prep, at: V2, snap: f64) -> PointAnchor {
    let (way, away) = nearest_on(prep, at);
    let ways = prep.centre.point_ways();
    let near = ways
        .iter()
        .enumerate()
        .map(|(k, &w)| (k, (w - way).abs()))
        .filter(|&(_, d)| d <= snap)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let point = match near {
        Some((k, _)) => k,
        None => ways.partition_point(|&w| w <= way).saturating_sub(1),
    };
    let from = if near.is_some() {
        0.0
    } else {
        way - ways.get(point).copied().unwrap_or(0.0)
    };
    PointAnchor { point, from, away }
}

/// The way along a road line's middle nearest to `at` (metres) and how far the middle is from it,
/// found every half metre and then closed in on (the road alone, as `place_at`).
pub fn nearest_way(line: &Line, road: Road, at: V2) -> Result<(f64, f64), EditError> {
    let preps = preps_of(&[(line, road)], &RoadWork::new())?;
    Ok(nearest_on(&preps[0], at))
}

/// `nearest_way` on a road already prepared.
fn nearest_on(prep: &Prep, at: V2) -> (f64, f64) {
    let steps = (prep.length / 0.5).ceil().max(1.0) as usize;
    let near = |w: f64| dist(prep.centre.at(w.clamp(0.0, prep.length)), at);
    let mut best = (0.0, near(0.0));
    for k in 1..=steps {
        let w = (k as f64 * 0.5).min(prep.length);
        let d = near(w);
        if d < best.1 {
            best = (w, d);
        }
    }
    let mut span = 0.5;
    while span > 1.0e-4 {
        for w in [best.0 - span, best.0 + span] {
            let d = near(w);
            if d < best.1 {
                best = (w.clamp(0.0, prep.length), d);
            }
        }
        span /= 2.0;
    }
    best
}

/// The metres between two cross-sections of a secondary road, about (the main road's are its
/// checkpoints').
fn secondary_step(length: f64) -> f64 {
    length / (length / CHECKPOINT_STEP).round().max(1.0)
}

/// A place and a height as a point of the course (the height above nothing: the stage's flat
/// height plus `up`).
pub(super) fn fixed_point(p: V2, up: f64) -> Point {
    let unit_fixed = f64::from(UNIT);
    [
        (p[0] * unit_fixed).round() as i32,
        ((f64::from(HEIGHT) + up) * unit_fixed).round() as i32,
        (p[1] * unit_fixed).round() as i32,
    ]
}

/// The road `prep` laid from the way `from` to the way `to` along it, cut across about `step`
/// metres apart, as the plan the roads it meets make asks. Refused, with the reason: a climb too steep, a
/// bend with no room for the verge, a road that comes too near itself, a face that would be too
/// big.
pub(super) fn lay(
    prep: &Prep,
    plan: &Plan,
    rivals: &Rivals,
    me: usize,
    work: &RoadWork,
) -> Result<Laid, EditError> {
    let Prep {
        label,
        road,
        centre,
        profile,
        fords,
        length,
        ..
    } = prep;
    let length = *length;
    let mut told = CutWarnings::default();
    let foot = &rivals.feet[me];
    let along = foot.along.clone();
    let n = along.len();
    // The road at each cut: its looks and measures (the kerbs come down where roads meet), and how
    // far out each side's verge begins.
    let mut cross: Vec<Cross> = foot.cross.clone();
    let mut inner: Vec<[f64; 2]> = foot.inner.clone();
    let widest: Vec<f64> = inner.iter().map(|w| w[0].max(w[1])).collect();
    // The road's height at each cut.
    let rise: Vec<f64> = along.iter().map(|&s| profile.at(s)).collect();
    // The ford each cut is in (an index of `fords`) and whether the road is under its water there.
    let in_ford: Vec<Option<usize>> = along
        .iter()
        .map(|&s| {
            fords.iter().position(|f| {
                let (first, last) = f.dip.span();
                s >= first - 1.0e-9 && s <= last + 1.0e-9
            })
        })
        .collect();
    let wet: Vec<bool> = (0..n)
        .map(|i| in_ford[i].is_some_and(|f| fords[f].level - rise[i] >= WET_FROM))
        .collect();
    for i in 0..n {
        work.along(i, n)?;
        if in_ford[i].is_some()
            && cross[i]
                .sides
                .iter()
                .any(|side| side.present && side.kerb > 0.0)
        {
            let spot = centre.spot(along[i]);
            return Err(EditError::at(
                spot,
                format!(
                    "{label}: the ford {} has a sidewalk beside the road: a ford is laid where the section has none (end the sidewalk before it or start it after)",
                    spot.say()
                ),
            ));
        }
    }
    let places: Vec<V2> = foot.places.clone();
    let ways: Vec<V2> = foot.ways.clone();
    // The cuts in the zone of a leg of a junction: the strip leaves out the sides facing another leg
    // there (the junction's hub lays them), and the cuts take no part in the room the ground has.
    let in_zone: Vec<Option<usize>> = (0..n).map(|i| plan.zone_of_cut(&along, i)).collect();
    // The room the ground has each side of each cut: the bends and the other parts of the road.
    let mut room = vec![[(f64::INFINITY, Limit::Free); 2]; n];
    // The bend with a radius each cut is in the zone of: the ground of its legs meets along the
    // line that halves the corner, and its arc's cuts all end at the arc's centre.
    let zone_of: Vec<Option<usize>> = along
        .iter()
        .map(|&s| {
            centre
                .arcs
                .iter()
                .position(|a| s >= a.zone.0 - 1.0e-9 && s <= a.zone.1 + 1.0e-9)
        })
        .collect();
    for (i, &s) in along.iter().enumerate() {
        work.along(i, n)?;
        let k = centre.bend(s);
        let side = usize::from(k < 0.0);
        let at_arc = zone_of[i].is_some_and(|a| {
            s >= centre.arcs[a].from - ARC_MARGIN && s <= centre.arcs[a].to + ARC_MARGIN
        });
        if k != 0.0 && !at_arc {
            let radius = 1.0 / k.abs();
            room[i][side] = (INSIDE_SHARE * radius, Limit::Bend(radius));
        }
    }
    // Beyond a junction's far mouth the ground on the inside of a sharp corner is no wider than where
    // the two legs' ground meet, so it widens again as the legs part.
    for (i, &s) in along.iter().enumerate() {
        work.along(i, n)?;
        if in_zone[i].is_some() {
            continue;
        }
        for z in &plan.legs {
            let d = if z.forward { s - z.way } else { z.way - s };
            if d < z.far - 1.0e-9 {
                continue;
            }
            for side in 0..2 {
                let width = plan.parting_width(z, side, d).unwrap_or(d * z.slope[side]);
                if z.inside[side] && z.slope[side] > 0.0 && width < room[i][side].0 {
                    room[i][side] = (width, Limit::Free);
                }
            }
        }
    }
    // A bend's limit holds a cut either side of it too (the ground's edge does not jump).
    let bends = room.clone();
    for (i, here) in room.iter_mut().enumerate() {
        for (side, limit) in here.iter_mut().enumerate() {
            for j in [i.saturating_sub(1), (i + 1).min(n - 1)] {
                if matches!(bends[j][side].1, Limit::Bend(_)) && bends[j][side].0 < limit.0 {
                    *limit = bends[j][side];
                }
            }
        }
    }
    for (i, &s) in along.iter().enumerate() {
        work.along(i, n)?;
        let Some(a) = zone_of[i].map(|a| centre.arcs[a]) else {
            continue;
        };
        if in_zone[i].is_some() {
            continue;
        }
        // (A junction's corner whose ground a near junction cut back unevenly parts its ground
        // by its own line.)
        if a.radius == 0.0 && plan.uneven_corner(a.from) {
            continue;
        }
        let cap = if s < a.from {
            (a.from - s + a.reach) / portable::tan(a.turn / 2.0)
        } else if s > a.to {
            (s - a.to + a.reach) / portable::tan(a.turn / 2.0)
        } else {
            a.radius
        };
        if cap < room[i][a.inside].0 {
            room[i][a.inside] = (cap, Limit::Bend(a.radius));
        }
    }
    // A bend may be tighter than the verge and the ground allow: inside it the verge ends, and the
    // ground is none, where the ground of the two legs meets, so that the road's inner edge keeps a
    // small arc of its own.
    for (i, &s) in along.iter().enumerate() {
        work.along(i, n)?;
        let Some(a) = zone_of[i].map(|a| centre.arcs[a]) else {
            continue;
        };
        if in_zone[i].is_some() {
            continue;
        }
        let side = a.inside;
        let (cap, _) = room[i][side];
        if cap >= inner[i][side] + LEAST_GROUND {
            continue;
        }
        let walk = if cross[i].sides[side].present {
            cross[i].sides[side].width
        } else {
            0.0
        };
        let edge = cross[i].half + walk;
        // (A corner with no bend to it, a radius of the half width or less, is a junction's: its
        // hub lays what the road has room for.)
        if a.radius > cross[i].half && cap < edge + CORNER_EDGE.min(a.radius - cross[i].half) {
            told.at(("tight bend", side), i, || {
                let spot = centre.spot(s);
                Warning::new(
                    spot,
                    format!(
                        "{label} bends with a radius of {:.1} m, {}: a bend needs the road's half width ({:.1} m) and its sidewalk, plus {CORNER_EDGE:.0} m, so the road's inner edge is squeezed there",
                        a.radius,
                        spot.say(),
                        cross[i].half
                    ),
                )
            });
        }
        inner[i][side] = inner[i][side].min(cap).max(edge.min(inner[i][side]));
        // (What ground the halving line leaves beyond the verge is laid, however little: the legs'
        // ground meets along that line, with no slit between.)
        cross[i].ground[side] = (cap - inner[i][side]).clamp(0.0, cross[i].ground[side]);
    }
    // Just beyond a junction's leg its straight run turns back into the drawn road, in a bend
    // that may be tighter than the verge allows: inside it the verge is as wide as the bend
    // leaves, and the ground is none (as inside a corner with a radius), where the road's edge
    // (and its sidewalk) and a little more still fit.
    for i in 0..n {
        if in_zone[i].is_some() || !plan.beyond_leg(along[i]) {
            continue;
        }
        for side in 0..2 {
            let (cap, why) = room[i][side];
            if !matches!(why, Limit::Bend(_)) || cap >= inner[i][side] + LEAST_GROUND {
                continue;
            }
            let walk = if cross[i].sides[side].present {
                cross[i].sides[side].width
            } else {
                0.0
            };
            if cap >= cross[i].half + walk + CORNER_EDGE {
                inner[i][side] = inner[i][side].min(cap);
                cross[i].ground[side] = 0.0;
            }
        }
    }
    let skirts: Vec<f64> = cross.iter().map(|c| c.ground[0].max(c.ground[1])).collect();
    let reach_all = widest
        .iter()
        .zip(&skirts)
        .map(|(w, g)| w + g)
        .fold(0.0, f64::max);
    let squares = Squares::new(&places);
    let mid: Vec<f64> = along.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
    // How many bends with a radius the road takes between cut `i` and the middle of its piece `j`.
    let arcs_between = |i: usize, j: usize| {
        let (lo, hi) = (along[i].min(mid[j]), along[i].max(mid[j]));
        centre
            .arcs
            .iter()
            .filter(|a| a.to > lo && a.from < hi)
            .count()
    };
    for i in 0..n {
        work.along(i, n)?;
        let reach_most = widest[i] + skirts[i];
        let least_between = 2.0 * (widest[i] + LEAST_GROUND) + 8.0;
        // The nearest other part of the road each side (the side the part lies on has the room cut).
        let a = side_of(ways[i]);
        let mut nearest: [Option<(f64, f64)>; 2] = [None, None];
        for j in squares.near(places[i], 2.0 * reach_all + 8.0) {
            let way = (along[i] - mid[j]).abs();
            // A piece running back against the cut (more than 120 degrees from it) is the other leg
            // of a hairpin, however near along the road: its ground and this one's meet halfway.
            let back = {
                let (t, u) = (unit(ways[i]), unit(sub(places[j + 1], places[j])));
                t[0] * u[0] + t[1] * u[1] < HAIRPIN_COS
            };
            if !back && way < least_between {
                continue;
            }
            // (Within one bend's zone the bend's own halving line parts its legs; a hairpin of two
            // bends is parted by the line halfway between its legs.)
            if zone_of[i].is_some() && zone_of[i] == zone_of[j] && (!back || arcs_between(i, j) < 2)
            {
                continue;
            }
            // The legs of one junction are as near each other as they are, and the junction's far
            // mouths are where their ground stops meeting.
            if let (Some(a), Some(b)) = (plan.hub_at(along[i]), plan.hub_at(mid[j]))
                && a == b
            {
                continue;
            }
            let there = segment_nearest(places[i], places[j], places[j + 1]);
            let d = dist(places[i], there);
            if d < OTHER_ROAD_SHARE * way && d < 2.0 * reach_most {
                let to = sub(there, places[i]);
                let side = usize::from(to[0] * a[0] + to[1] * a[1] < 0.0);
                if nearest[side].is_none_or(|(best, _)| d < best) {
                    nearest[side] = Some((d, mid[j]));
                }
            }
        }
        for side in 0..2 {
            if let Some((d, at)) = nearest[side]
                && d / 2.0 < room[i][side].0
            {
                room[i][side] = (d / 2.0, Limit::Near(d, at));
            }
        }
    }
    // The roads that do not meet this one: the ground and the verge of the two meet along the line
    // halfway between their edges, and the roads themselves may not touch.
    let caps = rivals.caps(me, work, &mut told)?;
    for i in 0..n {
        if in_zone[i].is_some() {
            continue;
        }
        for side in 0..2 {
            if let Some((cap, d)) = caps[i][side]
                && cap < room[i][side].0
            {
                room[i][side] = (cap, Limit::Other(d));
            }
        }
    }
    // Where the other road leaves less than the verge, the verge is narrowed to what it leaves and
    // the ground is none there (as inside a tight bend).
    for i in 0..n {
        for side in 0..2 {
            let (cap, why) = room[i][side];
            if matches!(why, Limit::Other(_)) && cap < inner[i][side] + LEAST_GROUND {
                inner[i][side] = cap.min(inner[i][side]);
                cross[i].ground[side] = 0.0;
            }
        }
    }
    let mut ground = vec![[0.0f64; 2]; n];
    // The verges narrowed to the room they have: the cut, the side and the new reach.
    let mut narrowed: Vec<(usize, usize, f64)> = Vec::new();
    let mut squeezes: Vec<land_fill::Squeeze> = Vec::new();
    for i in 0..n {
        work.along(i, n)?;
        for side in 0..2 {
            let (cap, why) = room[i][side];
            let inner = inner[i][side];
            let want = cross[i].ground[side];
            if let Some(z) = in_zone[i] {
                ground[i][side] = plan.legs[z].ground[side].map_or(want, |g| g.min(want));
                continue;
            }
            if matches!(why, Limit::Near(..) | Limit::Bend(_)) && cap <= inner + want + 1.0e-6 {
                squeezes.push(land_fill::Squeeze {
                    at: places[i],
                    reach: widest[i] + skirts[i],
                });
            }
            // (Beside a squeezed junction the ground may be as narrow as the junction lays it.)
            let least = match why {
                Limit::Free => road_hub::TIGHT_GROUND,
                _ => LEAST_GROUND,
            }
            .min(want);
            if cap + 1.0e-6 < inner + least {
                let spot = centre.spot(along[i]);
                let kind = match why {
                    Limit::Bend(_) => "no room, bend",
                    Limit::Near(..) => "no room, near",
                    Limit::Other(_) => "no room, other",
                    Limit::Free => "no room, free",
                };
                told.at((kind, side), i, || {
                    Warning::new(
                        spot,
                        match why {
                            Limit::Bend(radius) => format!(
                                "{label} bends with a radius of {radius:.1} m, {}: the road and its verge need a radius of {:.1} m, so the verge is narrowed and the ground is none there (to make a tight corner, give its point a bend radius of at least {:.1} m, or make it a square junction corner)",
                                spot.say(),
                                verge_bend_radius(inner),
                                cross[i].half + CORNER_EDGE
                            ),
                            Limit::Near(d, at) => format!(
                                "{label} comes within {d:.1} m of itself, {} and {:.0} m along it: two parts of the road need {:.1} m between them, so their verges are narrowed and the ground is none there",
                                spot.say(),
                                at.clamp(0.0, length),
                                2.0 * (inner + LEAST_GROUND)
                            ),
                            Limit::Other(d) => format!(
                                "{label}: no room beside the road {} for another road {d:.1} m away: the verge is narrowed and the ground is none there",
                                spot.say()
                            ),
                            Limit::Free => format!(
                                "{label}: no room for the road {} (side {side}: {:.2} m of room, {:.2} m taken by the road and its verge): the verge is narrowed and the ground is none there",
                                spot.say(),
                                cap,
                                inner
                            ),
                        },
                    )
                });
                // The verge keeps what room there is (never less than the road and its sidewalk
                // take), and no ground is laid.
                let walk = if cross[i].sides[side].present {
                    cross[i].sides[side].width
                } else {
                    0.0
                };
                let edge = cross[i].half + walk;
                narrowed.push((i, side, cap.max(edge).min(inner)));
                ground[i][side] = 0.0;
                continue;
            }
            ground[i][side] = (cap.min(inner + want) - inner).clamp(least, want);
        }
    }
    for (i, side, reach) in narrowed {
        inner[i][side] = reach;
    }
    clip_crossings(
        plan,
        label,
        length,
        &CutLines {
            centre,
            places: &places,
            ways: &ways,
            along: &along,
            inner: &inner,
            zone_of: &zone_of,
        },
        &mut ground,
        &mut told,
        work,
    )?;
    // The road's ground is laid as wide as the section lays it (the land past it is laid with the
    // stage's, `land_fill`), in faces no wider than the land's step.
    let faces_across = faces_across(&foot.land, &ground);
    // The cross-sections: the points of each cut (eight, and two more for each side that has a
    // sidewalk), the one side's ground (positive) and the other's (negative) as wide as each cut has
    // room for.
    let mut points: Vec<Point> = Vec::with_capacity(n * POINTS);
    let mut faces: Vec<LaidFace> = Vec::with_capacity((n - 1) * BANDS);
    let unit_fixed = f64::from(UNIT);
    // Where each cut's points and the faces after it begin, and which of those is the road.
    let mut first_point = Vec::with_capacity(n);
    let mut layouts: Vec<Layout> = Vec::with_capacity(n);
    // The strips beside the road keep the road's own pictures, laid by the faces' corners like the
    // road's; a junction's hub takes the same pictures, turned along each face's own road.
    let ground_look = road.ground;
    let mut stations: Vec<(usize, road_hub::Station)> = Vec::new();
    // The faces of ground across each side, and the land of each cut as the stage's land is made
    // of (its verges as laid).
    let cut_land = |i: usize| CutLand {
        cut: foot.land[i],
        faces: faces_across,
    };
    let land: Vec<LandCut> = foot
        .land
        .iter()
        .zip(&inner)
        .map(|(cut, &inner)| LandCut { inner, ..*cut })
        .collect();
    let mut kept: Vec<(i32, i32)> = Vec::new();
    for i in 0..n {
        work.along(i, n)?;
        let a = side_of(ways[i]);
        let (mut inner_i, mut ground_i) = (inner[i], ground[i]);
        let mut walks_off = [false; 2];
        if let Some(z) = in_zone[i] {
            // What the cut is, for the hub to lay what the strip leaves out ...
            let full = cross_section(
                &cross[i],
                ground_look,
                inner_i,
                ground_i,
                rise[i] - f64::from(HEIGHT),
                None,
                // The hub pairs the lines of its legs' sides one to one: they keep the ground's
                // two faces across, as every road's have when the land is level.
                CutLand {
                    faces: [HUB_GROUND_FACES; 2],
                    ..cut_land(i)
                },
            );
            let looks = road_hub::Looks {
                road: cross[i].road,
                verge: cross[i].verge,
                ground: ground_look,
                kerb: cross[i].sides.map(|s| Look {
                    kind: s.kerb_look.kind | TWO_SIDED,
                    ..s.kerb_look
                }),
                sidewalk: cross[i].sides.map(|s| s.look),
                verge_turn: cross[i].turns.verge,
                sidewalk_turn: cross[i].sides.map(|s| s.turn),
                kerb_turn: cross[i].sides.map(|s| s.kerb_turn),
                ground_turn: cross[i].turns.ground,
                fades: cross[i].fades,
                sidewalk_fade: cross[i].sides.map(|s| s.fade),
            };
            stations.push((
                z,
                station_of(
                    &full,
                    (along[i] - plan.legs[z].way).abs(),
                    places[i],
                    a,
                    looks,
                ),
            ));
            // ... and the strip has no kerb, sidewalk, verge or ground on the sides that are the
            // inside of a corner: the hub lays them round it.
            for side in 0..2 {
                if plan.legs[z].inside[side] {
                    inner_i[side] = cross[i].half;
                    ground_i[side] = 0.0;
                    walks_off[side] = true;
                }
            }
        }
        let bank = bank_cut(fords, in_ford[i], along[i], ground_i);
        let mut strip_cross = cross[i];
        for side in 0..2 {
            if walks_off[side] {
                strip_cross.sides[side].present = false;
            }
        }
        let layout = cross_section(
            &strip_cross,
            ground_look,
            inner_i,
            ground_i,
            rise[i] - f64::from(HEIGHT),
            bank,
            cut_land(i),
        );
        if let (Some(f), Some(water)) = (in_ford[i], layout.water)
            && water.lifted > MOST_LIFT
        {
            let spot = centre.spot(along[i]);
            told.at(("ford bank", 0), i, || {
                Warning::new(
                    spot,
                    format!(
                        "{label}: the ground beside the ford {} falls away {:.1} m below the water's level, so the water has no bank (a ford is laid where the road is within about {:.1} m of the flat ground, the most the bank can be lifted): lower the road there",
                        spot.say(),
                        water.lifted,
                        MOST_LIFT + fords[f].dip.depth
                    ),
                )
            });
        }
        first_point.push(points.len());
        if plan.inside_gap(along[i]) {
            layouts.push(layout);
            continue;
        }
        for &(o, up) in &layout.points {
            let at = [places[i][0] + a[0] * o, places[i][1] + a[1] * o];
            let point = fixed_point(at, up);
            // The ground of a ford's cut keeps the heights its banks have here (the water's edge
            // is on them): the stage's land does not move it.
            if in_ford[i].is_some() && !land.is_empty() && (o > inner_i[0] || o < -inner_i[1]) {
                kept.push((point[0], point[2]));
            }
            points.push(point);
        }
        layouts.push(layout);
    }
    let mut road_face: Vec<Option<usize>> = vec![None; n];
    let mut face_cut: Vec<usize> = Vec::with_capacity((n - 1) * BANDS);
    let shape: Vec<([f64; 2], [f64; 2])> = (0..n).map(|i| (inner[i], ground[i])).collect();
    // The road's faces counted from the start of the section in force: the run's picture each takes.
    let mut run_at = 0usize;
    let mut run_from = None;
    for (i, &way) in along.iter().enumerate().take(n - 1) {
        if along[i + 1] == way {
            // The end of one stretch and the start of the next, at one place: no faces between.
            continue;
        }
        if plan.omits(way, along[i + 1]) {
            continue;
        }
        let layout = &layouts[i];
        // The faces between two cuts pair the cuts' bands one to one: cuts that are laid with
        // other numbers of bands cannot be joined, in any build.
        if layout.looks.len() != layouts[i + 1].looks.len() {
            let spot = centre.spot(way);
            return Err(EditError::at(
                spot,
                format!(
                    "{label}: its cuts {i} and {} ({}) have {} and {} bands and cannot be joined",
                    i + 1,
                    spot.say(),
                    layout.looks.len(),
                    layouts[i + 1].looks.len()
                ),
            ));
        }
        for (band, &(look, what)) in layout.looks.iter().enumerate() {
            let at = |cut: usize, k: usize| (first_point[cut] + k) as u32;
            let mut corners = [
                at(i, band + 1),
                at(i + 1, band + 1),
                at(i, band),
                at(i + 1, band),
            ];
            // The picture over the strip fades from the edge nearer the road to the one farther
            // from it (the road's own, from its left edge to its right).
            // The bands before the road's are the left side's.
            let side = usize::from(band < layout.road_band);
            let fade = strip_fade(&cross[i], what, side);
            let (near, far) = (fade.at(false), fade.at(true));
            let mut opacity = if band >= layout.road_band {
                [far, far, near, near]
            } else {
                [near, near, far, far]
            };
            // Where a section ahead changes the strip's picture, the picture ahead shows over the
            // face's own, more with each cut (`road_blend`): the same at both edges of the strip.
            let towards = |cut: usize| -> Option<(u16, u8)> {
                let ahead = cross[cut].ahead?;
                let texture = match what {
                    Band::Road => ahead.road,
                    Band::Verge => ahead.verge,
                    Band::Sidewalk => ahead.sidewalk[side],
                    _ => None,
                }?;
                Some((texture, ahead.amount))
            };
            let (first, last) = (towards(i), towards(i + 1));
            let blend_texture = last.or(first).map(|(texture, _)| texture);
            let amount = |at: Option<(u16, u8)>| at.map_or(0, |(_, amount)| amount);
            let mut blend_opacity = [amount(first), amount(last), amount(first), amount(last)];
            let place = |c: u32| points[c as usize];
            // A band with no width where a ramp starts or ends is a triangle (or nothing).
            match (
                place(corners[0]) == place(corners[2]),
                place(corners[1]) == place(corners[3]),
            ) {
                (true, true) => continue,
                (true, false) => {
                    corners = [corners[1], corners[3], corners[2], corners[2]];
                    opacity = [opacity[1], opacity[3], opacity[2], opacity[2]];
                    blend_opacity = [
                        blend_opacity[1],
                        blend_opacity[3],
                        blend_opacity[2],
                        blend_opacity[2],
                    ];
                }
                (false, true) => {
                    corners = [corners[0], corners[1], corners[2], corners[2]];
                    opacity = [opacity[0], opacity[1], opacity[2], opacity[2]];
                    blend_opacity = [
                        blend_opacity[0],
                        blend_opacity[1],
                        blend_opacity[2],
                        blend_opacity[2],
                    ];
                }
                (false, false) => {}
            }
            let bound = |axis: usize| {
                let xs: Vec<i32> = corners.iter().map(|&c| points[c as usize][axis]).collect();
                let (low, high) = (xs.iter().min().copied(), xs.iter().max().copied());
                f64::from(high.unwrap_or(0) - low.unwrap_or(0)) / unit_fixed
            };
            if bound(0) > MOST_FACE_SPAN || bound(2) > MOST_FACE_SPAN {
                let spot = centre.spot(way);
                return Err(EditError::at(
                    spot,
                    format!(
                        "{label}: a face of the road {} would span more than {MOST_FACE_SPAN} m",
                        spot.say()
                    ),
                ));
            }
            if band == layout.road_band {
                road_face[i] = Some(faces.len());
            }
            let look = if band == layout.road_band {
                if run_from != Some(cross[i].run_from) {
                    run_from = Some(cross[i].run_from);
                    run_at = 0;
                }
                // Only the picture changes: the turn and the rest are the section's.
                let texture = cross[i].run.texture_at(look.texture, run_at);
                run_at += 1;
                Look { texture, ..look }
            } else {
                look
            };
            // Under the water of a ford the wheels take the face as a wet surface.
            let look = if (wet[i] || wet[i + 1]) && layout.wet[band] {
                look.with_switches(switch::WET, 0)
            } else {
                look
            };
            // The strips beside the road have their pictures' edges on the road's side (as the game's
            // stages lay theirs), the far side mirrored; the ground has no side. The stretch's turns
            // (`PictureTurn`) turn them against the road.
            let turns = cross[i].turns;
            let corner_points = corners.map(|c| points[c as usize]);
            let look = match what {
                Band::Verge | Band::Sidewalk | Band::Kerb => {
                    let base = if band > layout.road_band {
                        road_looks::ROAD_SIDE_ORDER
                    } else {
                        road_looks::FAR_SIDE_ORDER
                    };
                    let turn = match what {
                        Band::Verge => turns.verge,
                        Band::Sidewalk => cross[i].sides[side].turn,
                        _ => cross[i].sides[side].kerb_turn,
                    };
                    // An upright kerb is turned in its own plane, the others on the ground.
                    let order = if what == Band::Kerb {
                        turn.order_in_face(base)
                    } else {
                        turn.order(base, corner_points)
                    };
                    Look {
                        kind: placement::kind_with_order(look.kind, order),
                        ..look
                    }
                }
                Band::Ground => {
                    let base = road_looks::strip_look(look);
                    Look {
                        kind: placement::kind_with_order(
                            base.kind,
                            turns
                                .ground
                                .order(road_looks::ROAD_SIDE_ORDER, corner_points),
                        ),
                        ..base
                    }
                }
                _ => look,
            };
            // A face that has a picture over its own already keeps it.
            let (look, opacity) = match blend_texture {
                Some(texture)
                    if look.second_texture == 0
                        && texture != look.texture
                        && blend_opacity.iter().any(|&o| o > 0) =>
                {
                    (look.with_second(texture), blend_opacity)
                }
                _ => (look, opacity),
            };
            face_cut.push(i);
            faces.push(LaidFace {
                corners,
                look,
                band: what,
                opacity: if look.second_texture == 0 {
                    [0; 4]
                } else {
                    opacity
                },
            });
        }
    }
    let (water_points, water_faces) =
        lay_water(fords, &in_ford, &wet, &layouts, &along, &places, &ways);
    Ok(Laid {
        points,
        faces,
        face_cut,
        shape,
        road_face,
        along,
        water_points,
        water_faces,
        stations,
        warnings: told.into_list(),
        land,
        kept,
        squeezes,
    })
}

/// The cross-section of a leg at a cut as the hub needs it: the lines of each side from the road's
/// edge outwards (a line is where the cross-section's points are; the band beyond it is its look),
/// lines at one place as one.
fn station_of(
    layout: &Layout,
    s: f64,
    place: V2,
    side: V2,
    looks: road_hub::Looks,
) -> road_hub::Station {
    let negative = layout.road_band + 1;
    let positive = layout.points.len() - negative;
    let lines = |count: usize, point: &dyn Fn(usize) -> usize, band: &dyn Fn(usize) -> Band| {
        let mut out: Vec<road_hub::Line> = Vec::with_capacity(count);
        for k in 0..count {
            let (lateral, up) = layout.points[point(k)];
            let line = road_hub::Line {
                lateral: lateral.abs(),
                up,
                band: if k + 1 < count { band(k) } else { Band::Ground },
            };
            match out.last_mut() {
                Some(last)
                    if (last.lateral - line.lateral).abs() < 1.0e-9
                        && (last.up - line.up).abs() < 1.0e-9 =>
                {
                    *last = line;
                }
                _ => out.push(line),
            }
        }
        out
    };
    road_hub::Station {
        s,
        place,
        side,
        lines: [
            lines(positive, &|k| negative + k, &|k| {
                layout.looks[layout.road_band + 1 + k].1
            }),
            lines(negative, &|k| negative - 1 - k, &|k| {
                layout.looks[negative - 2 - k].1
            }),
        ],
        looks,
    }
}

/// Where the cuts across a road are: their places, directions, ways along and where each side's
/// verge ends.
#[derive(Clone, Copy)]
struct CutLines<'a> {
    centre: &'a Centre,
    places: &'a [V2],
    ways: &'a [V2],
    along: &'a [f64],
    inner: &'a [[f64; 2]],
    /// The bend each cut is in the zone of, if any.
    zone_of: &'a [Option<usize>],
}

/// The ground of cuts whose lines across the road cross each other is cut short where they cross
/// (a bend's inside, where the ground of the legs meets): each cut's ground ends at the nearest
/// place another cut's line crosses it, so the ground of two parts of the road meets along the
/// line between them and no place has two faces. A cut with no room left for the verge and a metre
/// of ground is told, and has what ground there is room for (none at the least).
fn clip_crossings(
    plan: &Plan,
    label: &str,
    length: f64,
    cuts: &CutLines,
    ground: &mut [[f64; 2]],
    told: &mut CutWarnings,
    work: &RoadWork,
) -> Result<(), EditError> {
    let CutLines {
        centre,
        places,
        ways,
        along,
        inner,
        zone_of,
    } = *cuts;
    let n = places.len();
    // The line across each cut, from the negative side's end to the positive side's.
    let ends: Vec<[V2; 2]> = (0..n)
        .map(|i| {
            let a = side_of(ways[i]);
            let far = |side: usize| inner[i][side] + ground[i][side];
            [
                [places[i][0] - a[0] * far(1), places[i][1] - a[1] * far(1)],
                [places[i][0] + a[0] * far(0), places[i][1] + a[1] * far(0)],
            ]
        })
        .collect();
    let reach: f64 = ground
        .iter()
        .zip(inner)
        .map(|(g, w)| (g[0] + w[0]).max(g[1] + w[1]))
        .fold(0.0, f64::max);
    let squares = Squares::new(places);
    // The least length each side of each cut allows, and what limits it.
    let mut limit: Vec<[(f64, Option<usize>); 2]> = vec![[(f64::INFINITY, None); 2]; n];
    for i in 0..n {
        work.along(i, n)?;
        let a = side_of(ways[i]);
        let mut seen: Vec<usize> = Vec::new();
        for j in squares.near(places[i], 2.0 * reach + 8.0) {
            for k in [j, j + 1] {
                if k == i || seen.contains(&k) || (zone_of[i].is_some() && zone_of[i] == zone_of[k])
                {
                    continue;
                }
                // The legs of one junction cross each other's lines: the hub lays that ground.
                if let (Some(a), Some(b)) = (plan.hub_at(along[i]), plan.hub_at(along[k]))
                    && a == b
                {
                    continue;
                }
                seen.push(k);
                let (p, d) = (places[i], sub(ends[i][1], ends[i][0]));
                let (q, e) = (ends[k][0], sub(ends[k][1], ends[k][0]));
                let denom = d[0] * e[1] - d[1] * e[0];
                if denom.abs() < 1.0e-9 * (dist([0.0, 0.0], d) * dist([0.0, 0.0], e)) {
                    continue;
                }
                let from = sub(q, ends[i][0]);
                let t = (from[0] * e[1] - from[1] * e[0]) / denom;
                let u = (from[0] * d[1] - from[1] * d[0]) / denom;
                if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let x = [ends[i][0][0] + d[0] * t, ends[i][0][1] + d[1] * t];
                let offset = (x[0] - p[0]) * a[0] + (x[1] - p[1]) * a[1];
                let side = usize::from(offset < 0.0);
                // Where the other cut's line crosses mine, and on which of its sides.
                let ak = side_of(ways[k]);
                let theirs = (x[0] - places[k][0]) * ak[0] + (x[1] - places[k][1]) * ak[1];
                let their_side = usize::from(theirs < 0.0);
                let mine_in = offset.abs() < inner[i][side];
                let theirs_in = theirs.abs() < inner[k][their_side];
                let reach_here = match (mine_in, theirs_in) {
                    // My ground is cut short before it enters the other cut's road and verge.
                    (false, true) => {
                        let slant = (unit(d)[0] * ak[0] + unit(d)[1] * ak[1]).abs();
                        offset.abs() - (inner[k][their_side] - theirs.abs()) / slant.max(1.0e-3)
                    }
                    // The other cut's ground is the one cut short there.
                    (true, false) => continue,
                    (true, true) | (false, false) => offset.abs(),
                };
                if reach_here < limit[i][side].0 {
                    limit[i][side] = (reach_here, Some(k));
                }
            }
        }
    }
    for i in 0..n {
        for side in 0..2 {
            let (cap, other) = limit[i][side];
            let Some(k) = other else { continue };
            if cap >= inner[i][side] + ground[i][side] {
                continue;
            }
            if cap < inner[i][side] + LEAST_GROUND {
                let spot = centre.spot(along[i]);
                told.at(("within itself", side), i, || {
                    Warning::new(
                        spot,
                        format!(
                            "{label} comes within {:.1} m of itself, {} and {:.0} m along it: two parts of the road need {:.1} m between them, so there is no ground between them",
                            dist(places[i], places[k]),
                            spot.say(),
                            along[k].clamp(0.0, length),
                            2.0 * (inner[i][side] + LEAST_GROUND)
                        ),
                    )
                });
                ground[i][side] = (cap - inner[i][side]).max(0.0);
                continue;
            }
            ground[i][side] = cap - inner[i][side];
        }
    }
    Ok(())
}

/// What the ground of cut `s` has of the road's fords (`cross_section`): none for a road with no
/// ford. `in_ford` is the ford the cut is in.
fn bank_cut(
    fords: &[FordPlan],
    in_ford: Option<usize>,
    s: f64,
    ground: [f64; 2],
) -> Option<BankCut> {
    // Outside a ford the bank's top lies on the ground's own line, of the width of the nearest ford's.
    let near = in_ford.map(|f| &fords[f]).or_else(|| {
        fords.iter().min_by(|a, b| {
            (s - a.dip.middle)
                .abs()
                .total_cmp(&(s - b.dip.middle).abs())
        })
    })?;
    let flat = f64::from(HEIGHT);
    Some(BankCut {
        run: [
            near.bank.min(ground[0] / 4.0),
            near.bank.min(ground[1] / 4.0),
        ],
        water: in_ford.map(|f| {
            let share = (fords[f].dip.weight(s) / LIFT_REACHED).min(1.0);
            (fords[f].level - flat, road_ford::smooth(share))
        }),
    })
}

/// The water of the road's fords laid as points and faces: a flat face at the water's level
/// between two cuts across the road that are in a ford and wet at either, over the road and out
/// to the banks' tops (a wide ford has several faces side by side).
fn lay_water(
    fords: &[FordPlan],
    in_ford: &[Option<usize>],
    wet: &[bool],
    layouts: &[Layout],
    along: &[f64],
    places: &[V2],
    ways: &[V2],
) -> (Vec<Point>, Vec<LaidFace>) {
    let mut points: Vec<Point> = Vec::new();
    let mut faces: Vec<LaidFace> = Vec::new();
    // How many faces side by side each ford's water has: as many as its widest cut needs.
    let strips: Vec<usize> = (0..fords.len())
        .map(|f| {
            let widest = (0..along.len())
                .filter(|&i| in_ford[i] == Some(f))
                .filter_map(|i| layouts[i].water)
                .map(|w| w.positive - w.negative)
                .fold(0.0, f64::max);
            ((widest / MOST_WATER_WIDTH).ceil() as usize).max(1)
        })
        .collect();
    // The first point of the water's row across each cut, once laid.
    let mut row: Vec<Option<usize>> = vec![None; along.len()];
    let mut lay_row = |i: usize, f: usize, points: &mut Vec<Point>| -> Option<usize> {
        if let Some(at) = row[i] {
            return Some(at);
        }
        let water = layouts[i].water?;
        let a = side_of(ways[i]);
        let up = fords[f].level - f64::from(HEIGHT);
        let first = points.len();
        for k in 0..=strips[f] {
            let o =
                water.negative + (water.positive - water.negative) * k as f64 / strips[f] as f64;
            points.push(fixed_point(
                [places[i][0] + a[0] * o, places[i][1] + a[1] * o],
                up,
            ));
        }
        row[i] = Some(first);
        Some(first)
    };
    for i in 0..along.len().saturating_sub(1) {
        if along[i + 1] == along[i] || !(wet[i] || wet[i + 1]) {
            continue;
        }
        let Some(f) = in_ford[i].or(in_ford[i + 1]) else {
            continue;
        };
        let (Some(here), Some(next)) = (lay_row(i, f, &mut points), lay_row(i + 1, f, &mut points))
        else {
            continue;
        };
        let look = road_ford::water_look(fords[f].water);
        for k in 0..strips[f] {
            faces.push(LaidFace {
                corners: [
                    (here + k + 1) as u32,
                    (next + k + 1) as u32,
                    (here + k) as u32,
                    (next + k) as u32,
                ],
                look,
                band: Band::Water,
                opacity: [road_ford::OPAQUE; 4],
            });
        }
    }
    (points, faces)
}

/// The road line `line` built as a stage's course with the settings `road`. Refused, with the
/// reason: a line or settings that cannot make a road, a road too long or too short for a stage, a
/// bend with no room for the verge, a road that comes too near itself, one that makes more faces than
/// the game holds.
pub fn build(line: &Line, road: &Road) -> Result<Built, EditError> {
    build_stage(&[(line, *road)])
}

/// A stage's roads built as its course: the main road makes the route, the timed places, the
/// cameras and the map, and every other road is laid beside it, joined to the roads it meets
/// (`road_junction`). Refused, with the reason, as `build` refuses, and a stage with no main road
/// or two, a road that comes too near another, a junction that cannot be made.
pub fn build_stage(roads: &[(&Line, Road)]) -> Result<Built, EditError> {
    build_stage_with(roads, &[], &RoadWork::new())
}

/// `build_stage`, with the roads the places where roads meet were `told` run through them, watched
/// and stoppable from another thread through `work`: it says how far the build has come and refuses
/// (`road_work::was_cancelled`) when it is cancelled.
pub fn build_stage_with(
    roads: &[(&Line, Road)],
    told: &[PlaceOverride],
    work: &RoadWork,
) -> Result<Built, EditError> {
    build_stage_pictured(roads, told, work, &PictureRecords::default())
}

/// `build_stage_with`, with the pictures of the stage's textures (`pictures`) for the junctions a
/// stage has laid as patches: a face cut out of a tile shows its part of the tile's picture. Without
/// them the cut faces show the whole picture, and the build says so.
pub fn build_stage_pictured(
    roads: &[(&Line, Road)],
    told: &[PlaceOverride],
    work: &RoadWork,
    pictures: &PictureRecords,
) -> Result<Built, EditError> {
    let mains: Vec<usize> = (0..roads.len()).filter(|&k| roads[k].1.main).collect();
    let main = match mains.as_slice() {
        [one] => *one,
        [] => {
            return Err(EditError::new(
                "the stage has no main road: choose which road line is the main road",
            ));
        }
        _ => {
            return Err(EditError::new(
                "the stage has more than one main road: only one road line is the main road, the others are secondary roads",
            ));
        }
    };
    let mut preps = preps_of(roads, work)?;
    let label = preps[main].label.clone();
    let route_plan = route_of(&preps[main])?;
    let (span, step, length) = (route_plan.span, route_plan.step, route_plan.length());
    let count = route_plan.count();
    let mut ranges = laying_ranges(&preps, main, step);
    work.window(PREPARING, PREPARING + JOINING);
    let patch = roads[main].1.junctions == JunctionBuild::Patch;
    let junctions = if patch {
        road_junction::Junctions::none(preps.len())
    } else if roads.len() > 1 || preps.iter().any(|p| !p.centre.mitres.is_empty()) {
        road_junction::plan(&mut preps, main, &mut ranges, told, work)?
    } else {
        road_junction::Junctions::none(1)
    };
    let (rank, meet, meetings) = if patch {
        let lines: Vec<&Line> = roads.iter().map(|r| r.0).collect();
        junction_patch::claim_order(&lines, &preps, &[])
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    if patch && let Some(lines) = junction_patch::end_heights(roads, &preps, &rank, &meet) {
        let refs: Vec<(&Line, Road)> = lines.iter().zip(roads).map(|(l, r)| (l, r.1)).collect();
        preps = preps_of(&refs, work)?;
    }
    work.reached(PREPARING + JOINING)?;
    // Each note once, in the order they were told (a junction told twice by two of its meetings).
    let mut notes: Vec<String> = Vec::with_capacity(junctions.notes.len());
    for note in &junctions.notes {
        if !notes.contains(note) {
            notes.push(note.clone());
        }
    }
    let mut warnings: Vec<Warning> = preps.iter().flat_map(|p| p.warnings.clone()).collect();
    warnings.extend(junctions.warnings.iter().cloned());
    let mut junctions = junctions;
    let mut feet: Vec<Footprint> = Vec::with_capacity(preps.len());
    let mitres = square_corners(&preps);
    if patch {
        // Laid once as they come, then again with each road's cuts moved onto the places where the
        // edges of the roads it meets cross its own.
        for plan in &mut junctions.plans {
            plan.split_corners = true;
        }
        let build = |junctions: &road_junction::Junctions| -> Result<Vec<Footprint>, EditError> {
            (0..preps.len())
                .map(|k| {
                    let (from, to, step) = ranges[k];
                    let mut foot =
                        Footprint::new(&preps[k], &junctions.plans[k], from, to, step, work)?;
                    // Roads that meet are laid whole and cut against one another afterwards: they
                    // share no ground between them.
                    foot.by_junction.fill(true);
                    Ok(foot)
                })
                .collect()
        };
        let first = build(&junctions)?;
        for k in 0..preps.len() {
            for s in 0..preps.len() {
                if s != k && meet[k][s] {
                    let ways = junction_patch::nudges(&first[k], &first[s]);
                    junctions.plans[k].nudges.extend(ways);
                }
            }
            junctions.plans[k].nudges.sort_by(f64::total_cmp);
        }
        for (k, way) in junction_patch::corner_cuts(&preps, &first, &meetings, &mitres) {
            junctions.plans[k].corner_cuts.push(way);
        }
        for plan in &mut junctions.plans {
            plan.corner_cuts.sort_by(f64::total_cmp);
        }
        feet.extend(build(&junctions)?);
        // An upright kerb has no width in the plan a patch is cut in: it leans a little.
        for foot in &mut feet {
            for cross in &mut foot.cross {
                for side in &mut cross.sides {
                    side.angle = side.angle.max(junction_patch::LEAST_KERB_ANGLE);
                }
            }
        }
    } else {
        for k in 0..preps.len() {
            let (from, to, step) = ranges[k];
            feet.push(Footprint::new(
                &preps[k],
                &junctions.plans[k],
                from,
                to,
                step,
                work,
            )?);
        }
    }
    let mut joined = vec![vec![false; preps.len()]; preps.len()];
    if patch {
        joined.clone_from(&meet);
    }
    let mut join = |a: usize, b: usize| {
        joined[a][b] = true;
        joined[b][a] = true;
    };
    for (h, row) in junctions.hosts.iter().enumerate() {
        for (a, &yes) in row.iter().enumerate() {
            if yes {
                join(h, a);
            }
        }
    }
    for hub in &junctions.hubs {
        for &(a, _) in &hub.refs {
            for &(b, _) in &hub.refs {
                join(a, b);
            }
        }
    }
    for patch in &junctions.patches {
        join(patch.roads[0], patch.roads[1]);
    }
    let rivals = Rivals { feet, joined };
    let mut laid: Vec<Laid> = Vec::with_capacity(preps.len());
    let mut laid_faces = 0usize;
    for k in 0..preps.len() {
        let share = |k: usize| PREPARING + JOINING + LAYING * k as f64 / preps.len() as f64;
        work.reached(share(k))?;
        work.window(share(k), share(k + 1));
        let road_laid = lay(&preps[k], &junctions.plans[k], &rivals, k, work)
            .map_err(|e| e.on_line(preps[k].id))?;
        laid_faces += road_laid.faces.len();
        warnings.extend(road_laid.warnings.iter().map(|w| Warning {
            place: w.place.on(preps[k].id),
            ..w.clone()
        }));
        // The faces counted as each road is laid: the rest are not laid once the game cannot hold
        // what is made.
        if laid_faces > MOST_FACES {
            return Err(EditError::new(format!(
                "the roads laid so far make {laid_faces} faces, the game holds {MOST_FACES}: shorten the roads or narrow their ground"
            )));
        }
        laid.push(road_laid);
    }
    work.reached(PREPARING + JOINING + LAYING)?;
    let mut patch_report: Option<junction_patch::Report> = None;
    let patched = if patch {
        let surface = junction_patch::surface_of(&rank, &preps, &rivals.feet, &laid)?;
        // The land hangs from the roads' edges as the junctions lay them.
        for (k, road) in laid.iter_mut().enumerate() {
            road.land = junction_patch::land_on_surface(
                &surface,
                rank[k],
                &road.land,
                &road.along,
                &preps[k].land,
            )?;
        }
        let margin: Vec<f64> = preps
            .iter()
            .map(|p| f64::from(p.road.blend_length) / MM)
            .collect();
        let fords: Vec<Vec<(f64, f64)>> = preps
            .iter()
            .map(|p| p.fords.iter().map(|f| f.dip.span()).collect())
            .collect();
        let (resolved, report) = junction_patch::assemble(
            &junction_patch::Input {
                laid: &laid,
                rank: &rank,
                margin: &margin,
                fords: &fords,
                mitres: &mitres,
                surface: &surface,
                pictures,
                preps: &preps,
                feet: &rivals.feet,
                meetings: &meetings,
                corner_fill: preps[main].road.corner_fill,
            },
            work,
        )?;
        for &(road, way) in &report.fords {
            warnings.push(Warning::new(
                preps[road].centre.spot(way).on(preps[road].id),
                format!(
                    "{}: a ford lies in a junction: the junction is laid on the surface of the roads, which has no ford's dip, so the road is not sunk under the water there",
                    preps[road].label
                ),
            ));
        }
        if report.over_whole > 0 {
            notes.push(format!(
                "{} faces cut out at junctions show the whole of the picture over their own (the pictures of the stage's textures were not at hand)",
                report.over_whole
            ));
        }
        if report.whole_picture > 0 {
            notes.push(format!(
                "{} faces cut out at junctions show the whole picture of their tile (the pictures of the stage's textures were not at hand)",
                report.whole_picture
            ));
        }
        patch_report = Some(report);
        Some(resolved)
    } else {
        None
    };
    // The rounded corners at the junctions' mouths and the junctions' hubs are laid as roads of their
    // own after the others.
    let roads = laid.len();
    let resolved = match patched {
        Some(resolved) => resolved,
        None => {
            let hubs = junctions
                .hubs
                .iter()
                .map(|h| h.laid(&laid))
                .collect::<Result<Vec<_>, _>>()?;
            laid.extend(junctions.patches.iter().map(road_junction::Patch::laid));
            laid.extend(hubs);
            let mut hosts = junctions.hosts.clone();
            for row in &mut hosts {
                row.resize(laid.len(), false);
            }
            hosts.resize(laid.len(), vec![false; laid.len()]);
            // A mouth's verge is over the verges of the two roads it is at.
            for (k, patch) in junctions.patches.iter().enumerate() {
                for road in patch.roads {
                    hosts[roads + k][road] = true;
                }
            }
            // Roads that do not meet: where their grounds (or verges) lie on each other after all (the line
            // between them is laid through the roads' cuts, so it is a few cut-lengths' chord off), the
            // earlier road's is the one that stays.
            for a in 0..roads {
                for b in a + 1..roads {
                    if !rivals.joined[a][b] {
                        hosts[a][b] = true;
                    }
                }
            }
            let mut resolved = road_junction::resolve(
                &laid,
                &hosts,
                roads,
                junctions.patches.len(),
                junctions.claimed,
            )?;
            road_fork_ground::lay_on_surface(
                &mut resolved,
                &junctions.forks,
                &junctions.hubs,
                &preps,
                &rivals.feet,
            )?;
            resolved
        }
    };
    let mut resolved = resolved;
    let kept: std::collections::HashSet<(i32, i32)> = laid[..roads]
        .iter()
        .flat_map(|r| r.kept.iter().copied())
        .collect();
    let land = settle_land(&mut resolved, &laid[..roads], &kept);
    let grain = Grain::of(
        preps[main].road.land_step,
        land_reach_in_force(preps[main].road.land_step, preps[main].road.land_reach),
    );
    // The roads' own ground cut as finely as the land is laid; with patch junctions its faces
    // meet at their corners at every face size.
    let divided = land_grain::divide(&mut resolved, &land, grain, pictures, &kept, patch)?;
    // The land past the roads' own ground, as one surface with it.
    let filled = land_fill::fill(
        &mut resolved,
        &land,
        grain,
        preps[main].road.ground,
        pictures,
        laid.len(),
        work,
    )?;
    // The holes the roads' ground leaves where a road comes back on itself, closed.
    let squeezes: Vec<land_fill::Squeeze> = laid[..roads]
        .iter()
        .flat_map(|r| r.squeezes.iter().copied())
        .collect();
    let closed = land_fill::close_holes(
        &mut resolved,
        &land,
        &squeezes,
        preps[main].road.ground,
        pictures,
        laid.len(),
        work,
    )?;
    if resolved.faces.len() > MOST_FACES {
        let finer = if grain.is_coarse() {
            String::new()
        } else {
            format!(
                ", or lay the land in larger faces (its faces are {} m)",
                grain.step()
            )
        };
        return Err(EditError::new(format!(
            "the roads and the land beside them make {} faces, the game holds {MOST_FACES}: shorten the roads, lower them or shorten their land's ease{finer}",
            resolved.faces.len()
        )));
    }
    let whole = filled.whole_picture + divided.whole_picture + closed.whole_picture;
    if whole > 0 {
        notes.push(format!(
            "{whole} faces of the land beside the roads show the whole of their picture (the pictures of the stage's textures were not at hand)"
        ));
    }
    let (centre, profile, road, along) = (
        &preps[main].centre,
        &preps[main].profile,
        &preps[main].road,
        &laid[main].along,
    );
    let n = along.len();
    let mut image = CourseImage {
        pictures: Default::default(),
        header: header(),
        points: resolved.points.clone(),
        faces: Vec::with_capacity(resolved.faces.len() + 2 * count),
    };
    image.points.reserve(2 * count);
    let mut bands: Vec<Band> = Vec::with_capacity(resolved.faces.len());
    for face in &resolved.faces {
        let mut added = AddedFace::new(over_laid(plain(face.look)), face.corners, None);
        added.fog = road_over::face_bytes(face.opacity);
        // The faces under a ford's water are dimly lit, as the game's fords' are.
        if face.look.switches & switch::WET != 0 {
            added.lights = [road_ford::BED_LIGHT; 4];
        }
        image.faces.push(added.to_bytes());
        bands.push(face.band);
    }
    for &(face, corners) in &resolved.pictures {
        image.pictures.insert(face as u32, corners);
    }
    // The water of every ford, over the roads put together.
    for road_laid in &laid {
        let first = image.points.len() as u32;
        image.points.extend(road_laid.water_points.iter().copied());
        for face in &road_laid.water_faces {
            let corners = face.corners.map(|c| c + first);
            let mut water = AddedFace::new(plain(face.look), corners, None);
            water.fog = [road_ford::OPAQUE; 4];
            water.lights = [road_ford::WATER_LIGHT; 4];
            image.faces.push(water.to_bytes());
            bands.push(Band::Water);
        }
    }
    // The face under each cut: a road face that was split at a corner has several, one of which is
    // under the middle of the road.
    // The faces each road face of the main road was split into, found in one pass.
    let mut derived_of: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, source) in resolved.sources.iter().enumerate() {
        if source.0 == main {
            derived_of.entry(source.1).or_default().push(k);
        }
    }
    let road_face: Vec<Option<u32>> = laid[main]
        .road_face
        .iter()
        .enumerate()
        .map(|(cut, face)| {
            let f = (*face)?;
            let derived: &[usize] = derived_of.get(&f).map_or(&[], Vec::as_slice);
            let middle = preps[main]
                .centre
                .at(0.5 * (along[cut] + along[(cut + 1).min(along.len() - 1)]));
            let under = derived.iter().copied().find(|&k| {
                let corners = resolved.faces[k].corners;
                let at = |c: u32| {
                    let p = resolved.points[c as usize];
                    [f64::from(p[0]), f64::from(p[2])]
                };
                let scale = f64::from(UNIT);
                let m = [middle[0] * scale, middle[1] * scale];
                road_junction::covers(
                    &[
                        at(corners[0]),
                        at(corners[1]),
                        at(corners[2]),
                        at(corners[3]),
                    ],
                    corners[2] == corners[3],
                    m,
                )
            });
            under.or_else(|| derived.first().copied()).map(|k| k as u32)
        })
        .collect();
    let fixed = fixed_point;
    // The route: the checkpoints of both ways, at `step` metres apart along the road.
    let checkpoint_way = |k: usize| route_plan.checkpoint_way(k);
    // The road's face under a way along (the one after the last cut at or before it; at a junction's
    // hub, the hub's road face under the place).
    // The road faces of the junctions' hubs, the ones a place with no road face of the main road's
    // own is looked for among.
    let hub_road_faces: Vec<usize> = (0..resolved.faces.len())
        .filter(|&k| resolved.sources[k].0 >= roads && resolved.faces[k].band == Band::Road)
        .collect();
    let road_face_under = |s: f64| -> Result<u32, EditError> {
        let cut = along.partition_point(|&a| a <= s).clamp(1, n - 1) - 1;
        road_face[cut]
            .or_else(|| {
                let at = centre.route_at(s);
                let scale = f64::from(UNIT);
                let m = [at[0] * scale, at[1] * scale];
                hub_road_faces
                    .iter()
                    .copied()
                    .find(|&k| {
                        let face = &resolved.faces[k];
                        let p = |c: u32| {
                            let p = resolved.points[c as usize];
                            [f64::from(p[0]), f64::from(p[2])]
                        };
                        road_junction::covers(
                            &[
                                p(face.corners[0]),
                                p(face.corners[1]),
                                p(face.corners[2]),
                                p(face.corners[3]),
                            ],
                            face.corners[2] == face.corners[3],
                            m,
                        )
                    })
                    .map(|k| k as u32)
            })
            .or_else(|| {
                // Where the place is in no road face (a mitred corner's hub has its own), the road
                // face whose middle is nearest to it.
                let at = centre.route_at(s);
                let scale = f64::from(UNIT);
                let spot = [at[0] * scale, at[1] * scale];
                let middle = |k: usize| {
                    let face = &resolved.faces[k];
                    let sum = face.corners.iter().fold([0.0, 0.0], |acc, &c| {
                        let p = resolved.points[c as usize];
                        [acc[0] + f64::from(p[0]), acc[1] + f64::from(p[2])]
                    });
                    let n = face.corners.len() as f64;
                    [sum[0] / n, sum[1] / n]
                };
                hub_road_faces
                    .iter()
                    .copied()
                    .min_by(|&a, &b| {
                        dist(middle(a), spot).total_cmp(&dist(middle(b), spot))
                    })
                    .map(|k| k as u32)
            })
            .ok_or_else(|| {
                let at = centre.route_at(s);
                EditError::new(format!(
                    "{label}: no face of the road is under the place {:.1} m, {:.1} m (a marker of the route needs one)",
                    at[0], at[1]
                ))
            })
    };
    let timed = timed_places(
        span,
        length,
        step,
        f64::from(road.split_every) / MM,
        &preps[main]
            .placed_splits
            .iter()
            .map(|way| way - route_plan.start)
            .collect::<Vec<f64>>(),
        &|way| {
            Some(
                preps[main]
                    .centre
                    .spot(route_plan.start + way)
                    .on(preps[main].id),
            )
        },
    )?;
    let chain_places: Vec<V2> = (0..count)
        .map(|k| centre.route_at(checkpoint_way(k)))
        .collect();
    let timed_places_xz: Vec<V2> = timed.iter().map(|&k| chain_places[k]).collect();
    let frame = route_map::frame_for(&chain_places)?;
    let anchor = |k: usize| k == 0 || k + 1 == count || k.is_multiple_of(MAP_ANCHOR_EVERY);
    let route = |image: &mut CourseImage, kind: u8, order: &[usize]| -> Result<(), EditError> {
        let timed_in_order: Vec<usize> = order
            .iter()
            .enumerate()
            .filter(|&(_, k)| timed.contains(k))
            .map(|(r, _)| r)
            .collect();
        let base = image.faces.len();
        for (r, &k) in order.iter().enumerate() {
            let place = chain_places[k];
            image.points.push(fixed(
                place,
                profile.at(checkpoint_way(k)) - f64::from(HEIGHT),
            ));
            let point = (image.points.len() - 1) as u32;
            let mut face = marker(kind, point, road_face_under(checkpoint_way(k))?);
            face[BEND] = STRAIGHT;
            face[BEND + 1] = STRAIGHT;
            face[0x18] = MARK_18;
            face[0x24] = MARK_24;
            let next = if r + 1 < order.len() {
                base + r + 1
            } else {
                base + r
            };
            face[NEXT..NEXT + 4].copy_from_slice(&(next as u32).to_le_bytes());
            face[CHECK] = match r {
                0 => FIRST,
                _ if timed_in_order.contains(&r) => TIMED,
                _ => 0,
            };
            if anchor(k) {
                let [x, y] = frame.words(place);
                face[0x2C..0x2E].copy_from_slice(&x.to_le_bytes());
                face[0x2E..0x30].copy_from_slice(&y.to_le_bytes());
            }
            image.faces.push(face);
        }
        Ok(())
    };
    let forward: Vec<usize> = (0..count).collect();
    let backward: Vec<usize> = (0..count).rev().collect();
    let route_start = image.faces.len();
    route(&mut image, CHAIN, &forward)?;
    route(&mut image, CHAIN_BACK, &backward)?;
    // The replay cameras, both sets, by the road kit's rule (the connected rally's roads have the
    // same): along the route on the ground the roads laid, where they see the checkpoints they serve.
    let scene = camera::Scene {
        faces: image
            .faces
            .iter()
            .filter(|f| is_drawn(f))
            .map(|f| {
                let c = image.corner_numbers(f);
                let at = |k: usize| image.points[c[k.min(c.len() - 1)] as usize];
                ([at(0), at(1), at(2), at(3)], true)
            })
            .collect(),
        cameras: [Some(Vec::new()), Some(Vec::new())],
    };
    let checkpoints: Vec<Point> = (0..count)
        .map(|k| image.points[dword(&image.faces[route_start + k], 4) as usize])
        .collect();
    // The whole route is the one road the cameras are laid along.
    let placed = camera::place(&scene, &checkpoints, std::slice::from_ref(&(0..count)));
    for &(set, at, k) in &placed.laid {
        image.points.push(at);
        let point = (image.points.len() - 1) as u32;
        let kind = [CAMERA_FIRST, CAMERA_SECOND][set];
        image
            .faces
            .push(marker(kind, point, road_face_under(checkpoint_way(k))?));
    }
    if image.faces.len() > MOST_FACES {
        return Err(EditError::new(format!(
            "{label} makes {} faces, the game holds {MOST_FACES}: shorten the road or narrow its ground",
            image.faces.len()
        )));
    }
    let map = route_map::picture(
        &frame,
        &RouteDrawn {
            route: &chain_places,
            timed: &timed_places_xz,
        },
    )?;
    warnings.extend(road_fork_ground::gap_warnings(
        &image,
        &junctions.forks,
        &preps,
    ));
    if let Some(report) = &patch_report {
        warnings.extend(junction_patch::gap_warnings(&image, report, &preps));
    }
    work.reached(1.0)?;
    Ok(Built {
        image,
        bands,
        map,
        length,
        span,
        splits: timed.len() - 2,
        notes,
        warnings: Warning::once_each(warnings, trouble::STRETCH),
        land_face: (!grain.is_coarse()).then(|| grain.step()),
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::check::{course_problem, route};
    use super::super::image::{FaceBytes, MARKER, dword, is_drawn};
    use super::super::land_ease::{LandFrom, SetLand};
    use super::super::line_tool;
    use super::super::lines::Spec;
    use super::super::new_stage::{LEAST_SPAN, RUN_OUT};
    use super::super::over;
    use super::*;
    use crate::stage_edit::road_network::PlaceKey;

    fn settings() -> Road {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            ..Road::default()
        }
    }

    fn line(metres: &[(i32, i32)]) -> Line {
        let mut line = Line::new(1, Spec::Road(settings()));
        line.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    /// An S: out, round to one side, back across, round to the other.
    fn s_bend() -> Line {
        line(&[
            (0, 0),
            (40, 35),
            (80, 61),
            (120, 70),
            (160, 61),
            (200, 35),
            (240, 0),
            (280, -35),
            (320, -61),
            (360, -70),
            (400, -61),
            (440, -35),
            (480, 0),
            (520, 35),
            (560, 61),
            (600, 70),
            (640, 61),
            (680, 35),
            (720, 0),
            (760, -35),
        ])
    }

    /// A hairpin: along, a half circle of radius 14 m, back beside it.
    fn hairpin() -> Line {
        line(&[
            (0, 0),
            (60, 0),
            (120, 0),
            (129, 2),
            (136, 9),
            (138, 18),
            (136, 27),
            (129, 34),
            (120, 36),
            (60, 36),
            (0, 36),
        ])
    }

    fn built(l: &Line) -> Built {
        build(l, &settings()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn metres(image: &CourseImage, point: u32) -> [f64; 3] {
        image.points[point as usize].map(|v| f64::from(v) / f64::from(UNIT))
    }

    #[test]
    fn a_road_line_is_a_course_the_game_can_run() {
        for l in [s_bend(), hairpin()] {
            let made = built(&l);
            let file = made.image.pack();
            assert_eq!(course_problem(&file), None);
            let again = CourseImage::parse(&file).unwrap();
            let count = RUN_UP + made.span + RUN_OUT + 1;
            for kind in [CHAIN, CHAIN_BACK] {
                assert_eq!(route(&again, kind).len(), count, "kind {kind:#x}");
            }
            for kind in [CAMERA_FIRST, CAMERA_SECOND] {
                assert!(again.faces.iter().any(|f| f[0] == MARKER && f[1] == kind));
            }
            assert!(super::super::new_stage::made_here(&again));
        }
    }

    /// The S bend with its ends at its points (`RoadEnds::AtPoints`).
    fn s_bend_at_points() -> Line {
        let mut l = s_bend();
        line_tool::set_ends_at_points(&mut l, true);
        l
    }

    /// The places (metres, across the ground) of the forward route's checkpoints of `made`, and which
    /// of them are timed.
    fn route_places(made: &Built) -> (Vec<V2>, Vec<usize>) {
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let chain = route(&again, CHAIN);
        let places = chain
            .iter()
            .map(|&n| {
                let p = metres(&again, dword(&again.faces[n as usize], 4));
                [p[0], p[2]]
            })
            .collect();
        let timed = chain
            .iter()
            .enumerate()
            .filter(|&(_, &n)| again.faces[n as usize][CHECK] == TIMED)
            .map(|(k, _)| k)
            .collect();
        (places, timed)
    }

    /// The farthest any point of the stage's faces lies past the line's last point along the road's
    /// last direction, in metres.
    fn reach_past_the_end(made: &Built, l: &Line) -> f64 {
        let n = l.points.len();
        let (last, before) = (l.points[n - 1].metres(), l.points[n - 2].metres());
        let along = unit(sub(last, before));
        made.image
            .points
            .iter()
            .map(|p| {
                let at = [
                    f64::from(p[0]) / f64::from(UNIT),
                    f64::from(p[2]) / f64::from(UNIT),
                ];
                let d = sub(at, last);
                d[0] * along[0] + d[1] * along[1]
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    #[test]
    fn a_road_at_its_points_ends_on_them_with_the_route_inside_the_line() {
        let l = s_bend_at_points();
        let made = build(&l, &road_of(&l)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(course_problem(&made.image.pack()), None);
        let (places, timed) = route_places(&made);
        assert_eq!(places.len(), RUN_UP + made.span + RUN_OUT + 1);
        let first = l.points[0].metres();
        let last = l.points[l.points.len() - 1].metres();
        // The route's first checkpoint is on the first point and its last on the last (the run-up
        // and the run-out follow the line's own curve).
        assert!(dist(places[0], first) < 0.01, "{:?}", places[0]);
        assert!(dist(places[places.len() - 1], last) < 0.01);
        assert_eq!(timed.first(), Some(&RUN_UP));
        assert_eq!(timed.last(), Some(&(RUN_UP + made.span)));
        // The start line is a run-up after the first point, along the curve.
        let centre = Centre::of(&l.points).unwrap();
        let step = centre.total / (made.span + RUN_UP + RUN_OUT) as f64;
        assert!((made.length - (centre.total - 14.0 * step)).abs() < 1.0e-6);
        assert!(dist(places[RUN_UP], centre.at(7.0 * step)) < 0.01);
        // Nothing is laid on past the last point (the old road ran a run-out of 56 m beyond it): the
        // ground beside the road's end reaches past it only as its own end's width.
        let past = reach_past_the_end(&made, &l);
        assert!(past < 1.0, "{past}");
        let old = built(&s_bend());
        assert!(reach_past_the_end(&old, &s_bend()) > 50.0);
    }

    #[test]
    fn a_road_at_its_points_too_short_for_its_run_up_and_run_out_is_refused() {
        let mut l = line(&[(0, 0), (150, 0)]);
        line_tool::set_ends_at_points(&mut l, true);
        let why = build(&l, &road_of(&l)).unwrap_err().to_string();
        assert!(why.contains("at least 176 m"), "{why}");
        let least = (LEAST_SPAN + RUN_UP + RUN_OUT) as i32 * TILE;
        let mut long_enough = line(&[(0, 0), (least, 0)]);
        line_tool::set_ends_at_points(&mut long_enough, true);
        assert!(build(&long_enough, &road_of(&long_enough)).is_ok());
    }

    fn road_of(l: &Line) -> Road {
        match l.spec {
            Spec::Road(r) => r,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_start_and_a_finish_placed_by_hand_are_where_the_points_are() {
        let mut l = s_bend_at_points();
        line_tool::set_route_end(&mut l, 2, RouteEnd::Start, true);
        line_tool::set_route_end(&mut l, 17, RouteEnd::Finish, true);
        let made = build(&l, &road_of(&l)).unwrap_or_else(|e| panic!("{e}"));
        let (places, timed) = route_places(&made);
        let start = places[timed[0]];
        let finish = places[*timed.last().unwrap()];
        assert!(dist(start, l.points[2].metres()) < 0.01, "{start:?}");
        assert!(dist(finish, l.points[17].metres()) < 0.01, "{finish:?}");
        // The run-up and the run-out lie inside the line, the road still ends at its points.
        assert!(reach_past_the_end(&made, &l) < 1.0);
    }

    #[test]
    fn a_placed_start_with_no_room_for_the_run_up_is_refused_at_the_point() {
        let mut l = s_bend_at_points();
        line_tool::set_route_end(&mut l, 1, RouteEnd::Start, true);
        let err = build(&l, &road_of(&l)).unwrap_err();
        assert!(
            err.0.contains("run-up") && err.0.contains("move the start line"),
            "{err}"
        );
        assert!(err.1.is_some());
        // A road past its points takes no placed start.
        let mut old = s_bend();
        old.points[5].route_end = Some(RouteEnd::Start);
        let why = build(&old, &road_of(&old)).unwrap_err().to_string();
        assert!(why.contains("Road ends at its points"), "{why}");
    }

    #[test]
    fn the_view_is_told_where_the_start_and_finish_lines_will_be() {
        let mut l = s_bend_at_points();
        let shown = worked(&l).unwrap().route.unwrap().unwrap();
        let made = build(&l, &road_of(&l)).unwrap();
        let (places, timed) = route_places(&made);
        assert!(dist(shown.start.at, places[timed[0]]) < 0.01);
        assert!(dist(shown.finish.at, places[*timed.last().unwrap()]) < 0.01);
        assert!((shown.start.half_width - 4.0).abs() < 1.0e-9);
        assert_eq!((shown.length, shown.span), (made.length, made.span));
        // A line with no room for its route is told why; a secondary road has no route.
        line_tool::set_route_end(&mut l, 1, RouteEnd::Start, true);
        assert!(worked(&l).unwrap().route.unwrap().is_err());
        l.spec = Spec::Road(Road {
            main: false,
            ..road_of(&l)
        });
        assert_eq!(worked(&l).unwrap().route, None);
    }

    #[test]
    fn a_road_file_from_before_the_choice_is_a_road_past_its_points() {
        use super::super::road_file::RoadText;
        let old: RoadText = toml::from_str(
            "road = { kind = 4, texture = 1, switches = 0, second_kind = 0, second_texture = 0 }\n\
             verge = { kind = 4, texture = 1, switches = 0, second_kind = 0, second_texture = 0 }\n\
             ground = { kind = 4, texture = 1, switches = 0, second_kind = 0, second_texture = 0 }\n\
             half_width = 4000\nverge_width = 4000\nsplit_every = 240000\n",
        )
        .unwrap();
        assert_eq!(old.ends, RoadEnds::PastPoints);
        let road = Road {
            ground: old.ground,
            ..Road::default()
        };
        let text = toml::to_string(&RoadText::of(&road)).unwrap();
        assert!(!text.contains("ends"), "{text}");
        let new = Road {
            ends: RoadEnds::AtPoints,
            ..road
        };
        let text = toml::to_string(&RoadText::of(&new)).unwrap();
        assert!(text.contains("ends = \"at_points\""), "{text}");
        assert_eq!(
            toml::from_str::<RoadText>(&text).unwrap(),
            RoadText::of(&new)
        );
    }

    #[test]
    fn a_split_before_the_placed_start_is_refused() {
        let mut l = s_bend_at_points();
        l.points[3].split = true;
        line_tool::set_route_end(&mut l, 8, RouteEnd::Start, true);
        let why = build(&l, &road_of(&l)).unwrap_err().to_string();
        assert!(why.contains("before the start line"), "{why}");
    }

    #[test]
    fn the_game_can_make_pace_notes_for_a_short_road() {
        // The shortest road the editor allows has no face of kind 2 (where the pace notes start):
        // the stage has no notes, and loading it does not refuse.
        let made = build(&line(&[(0, 0), (70, 0)]), &settings()).unwrap();
        assert_eq!(super::super::check::pace_notes_work(&made.image), Ok(()));
    }

    #[test]
    fn the_checkpoints_are_a_step_apart_along_the_road_and_the_timed_places_are_spaced() {
        let l = s_bend();
        let made = built(&l);
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let chain = route(&again, CHAIN);
        let places: Vec<[f64; 3]> = chain
            .iter()
            .map(|&n| metres(&again, dword(&again.faces[n as usize], 4)))
            .collect();
        for pair in places.windows(2) {
            let d = ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][2] - pair[0][2]).powi(2)).sqrt();
            assert!((6.0..=8.6).contains(&d), "{d}");
        }
        let timed: Vec<usize> = chain
            .iter()
            .enumerate()
            .filter(|&(_, &n)| again.faces[n as usize][CHECK] == TIMED)
            .map(|(k, _)| k)
            .collect();
        assert_eq!(timed.first(), Some(&RUN_UP));
        assert_eq!(timed.last(), Some(&(RUN_UP + made.span)));
        assert_eq!(timed.len(), made.splits + 2);
        assert!(made.splits >= 1, "the road is long enough for a split");
        // The backward route has the same places, mirrored.
        let back = route(&again, CHAIN_BACK);
        let back_timed: Vec<usize> = back
            .iter()
            .enumerate()
            .filter(|&(_, &n)| again.faces[n as usize][CHECK] == TIMED)
            .map(|(k, _)| k)
            .collect();
        let mirrored: Vec<usize> = timed.iter().rev().map(|&k| chain.len() - 1 - k).collect();
        assert_eq!(back_timed, mirrored);
    }

    #[test]
    fn the_courses_timed_places_and_ways_are_read_back() {
        let made = built(&s_bend());
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let at = super::super::check::timing(&again).expect("a route");
        assert_eq!(at.len(), made.splits + 1);
        assert!(at.windows(2).all(|w| w[0] < w[1]));
        // The finish is about the road's length from the start.
        let last = *at.last().unwrap();
        assert!((200.0..2000.0).contains(&last), "{last}");
    }

    #[test]
    fn a_placed_split_is_kept_and_the_spacing_fills_round_it() {
        // 1000 m of road, a checkpoint each 7.7 m or so; the spacing is 240 m.
        let (span, length) = (130usize, 1000.0);
        let step = length / span as f64;
        let spaced = timed_places(span, length, step, 240.0, &[], &|_| None).unwrap();
        assert_eq!(spaced.len(), 2 + 4);
        // A split at 500 m is kept, and the spaced one at 480 m (20 m away) is left out.
        let placed = timed_places(span, length, step, 240.0, &[500.0], &|_| None).unwrap();
        assert!(placed.contains(&(RUN_UP + (500.0 / step).round() as usize)));
        assert_eq!(placed.len(), 2 + 4);
        assert!(placed.windows(2).all(|w| w[0] < w[1]));
        // Only placed splits: the spacing is larger than the road.
        let only = timed_places(span, length, step, 5000.0, &[300.0, 700.0], &|_| None).unwrap();
        assert_eq!(only.len(), 4);
    }

    #[test]
    fn placed_splits_too_close_are_refused_with_the_metres() {
        let (span, length) = (130usize, 1000.0);
        let step = length / span as f64;
        let near_start = timed_places(span, length, step, 5000.0, &[60.0], &|_| None).unwrap_err();
        assert!(
            near_start.to_string().contains("from the start"),
            "{near_start}"
        );
        assert!(near_start.to_string().contains("move it 40 m further"));
        let near_end = timed_places(span, length, step, 5000.0, &[950.0], &|_| None).unwrap_err();
        assert!(near_end.to_string().contains("from the finish"));
        let two = timed_places(span, length, step, 5000.0, &[500.0, 560.0], &|_| None).unwrap_err();
        assert!(two.to_string().contains("the split before it"));
        // Too many timed places.
        let many: Vec<f64> = (1..=16).map(|k| k as f64 * 110.0).collect();
        let err =
            timed_places(span, 2000.0, 2000.0 / span as f64, 5000.0, &many, &|_| None).unwrap_err();
        assert!(err.to_string().contains("at most 16"));
    }

    #[test]
    fn a_split_placed_on_a_point_is_a_timed_place_of_the_built_road() {
        let mut l = s_bend();
        let plain = built(&l);
        l.points[6].split = true;
        let made = built(&l);
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let timed = route(&again, CHAIN)
            .iter()
            .filter(|&&n| again.faces[n as usize][CHECK] == TIMED)
            .count();
        assert_eq!(timed, made.splits + 2);
        assert!(made.splits >= plain.splits);
        // A line file with no `split` has none, and one with it round-trips.
        let text = toml::to_string(&l.points[6]).unwrap();
        assert!(text.contains("split = true"), "{text}");
        let back: LinePoint = toml::from_str(&text).unwrap();
        assert!(back.split);
        let old: LinePoint = toml::from_str("x = 1\nz = 2\n").unwrap();
        assert!(!old.split);
    }

    #[test]
    fn the_cross_section_is_the_roads_width_with_a_verge_each_side() {
        let l = line(&[(0, 0), (200, 0)]);
        let made = built(&l);
        let image = &made.image;
        // A cut in the middle: its eight points are all at one x, the road's two between +-4 m.
        let middle = image.points.len().min(8 * 12);
        let cut: Vec<[f64; 3]> = (middle - 8..middle)
            .map(|p| metres(image, p as u32))
            .collect();
        assert!(cut.iter().all(|p| (p[0] - cut[0][0]).abs() < 1e-3));
        let z: Vec<f64> = cut.iter().map(|p| p[2]).collect();
        let mut sorted = z.clone();
        sorted.sort_by(f64::total_cmp);
        let gaps: Vec<f64> = sorted.windows(2).map(|w| w[1] - w[0]).collect();
        // Ground, ground, verge (4 m), road (8 m), verge, ground, ground.
        assert!(
            (gaps[2] - 4.0).abs() < 1e-3
                && (gaps[3] - 8.0).abs() < 1e-3
                && (gaps[4] - 4.0).abs() < 1e-3
        );
        assert!((gaps[0] - 16.0).abs() < 1e-3 && (gaps[6] - 16.0).abs() < 1e-3);
        assert!(cut.iter().all(|p| p[1] == f64::from(HEIGHT)));
    }

    #[test]
    fn faces_look_up_and_are_smaller_than_a_cell() {
        for l in [s_bend(), hairpin()] {
            let made = built(&l);
            for face in made.image.faces.iter().filter(|f| is_drawn(f)) {
                let c = made.image.corners(face);
                for axis in [0, 2] {
                    let low = c.iter().map(|p| p[axis]).min().unwrap();
                    let high = c.iter().map(|p| p[axis]).max().unwrap();
                    assert!(f64::from(high - low) <= MOST_FACE_SPAN * f64::from(UNIT));
                }
                let m: Vec<[f64; 3]> = c.iter().map(|p| p.map(f64::from)).collect();
                let (u, w) = (
                    [m[1][0] - m[0][0], m[1][2] - m[0][2]],
                    [m[2][0] - m[0][0], m[2][2] - m[0][2]],
                );
                // The game's order of corners faces up when this is negative in the plan.
                assert!(u[0] * w[1] - u[1] * w[0] < 0.0, "a face faces down");
            }
        }
    }

    #[test]
    fn a_road_laid_either_way_has_its_picture_along_the_road() {
        // Left to right and right to left (and turned about): every face has its corner 0 to 1
        // along the line's way and its corner 0 to 2 across, with the same order for the picture,
        // so the picture runs along the road whichever way the road is laid.
        let ways: [&[(i32, i32)]; 3] = [
            &[(0, 0), (60, 0), (120, 20)],
            &[(120, 20), (60, 0), (0, 0)],
            &[(0, 0), (0, 60), (20, 120)],
        ];
        for metres_of in ways {
            let l = line(metres_of);
            let made = built(&l);
            let (first, last) = (metres_of[0], metres_of[metres_of.len() - 1]);
            let way = [f64::from(last.0 - first.0), f64::from(last.1 - first.1)];
            let mut roads = 0;
            for face in made.image.faces.iter().filter(|f| is_drawn(f)) {
                let look = Look::of(face);
                if look.texture != 0x44 {
                    continue;
                }
                roads += 1;
                assert_eq!(look.kind & 7, 4, "the order is the line's own");
                let m: Vec<[f64; 3]> = made
                    .image
                    .corners(face)
                    .iter()
                    .map(|p| p.map(f64::from))
                    .collect();
                let along = [m[1][0] - m[0][0], m[1][2] - m[0][2]];
                assert!(
                    along[0] * way[0] + along[1] * way[1] > 0.0,
                    "corner 1 is ahead"
                );
            }
            assert!(roads > 0);
        }
    }

    /// The textures of the faces whose plan covers a place.
    fn covering(image: &CourseImage, x: f64, z: f64) -> Vec<u8> {
        let unit = f64::from(UNIT);
        let inside = |tri: [[f64; 2]; 3]| {
            let side =
                |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let (d1, d2, d3) = (
                side(tri[0], tri[1]),
                side(tri[1], tri[2]),
                side(tri[2], tri[0]),
            );
            (d1 > 1e-9 && d2 > 1e-9 && d3 > 1e-9) || (d1 < -1e-9 && d2 < -1e-9 && d3 < -1e-9)
        };
        image
            .faces
            .iter()
            .filter(|f| is_drawn(f))
            .filter(|f| {
                let c: Vec<[f64; 2]> = image
                    .corners(f)
                    .iter()
                    .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                    .collect();
                // (A triangle, such as a piece of ground closing a hole, has three corners.)
                inside([c[0], c[1], c[2]]) || (c.len() == 4 && inside([c[3], c[2], c[1]]))
            })
            .map(|f| f[1])
            .collect()
    }

    #[test]
    fn no_place_has_two_faces_over_it_in_bends_and_hairpins() {
        for l in [s_bend(), hairpin()] {
            let made = built(&l);
            let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for p in &made.image.points {
                let (x, z) = (
                    f64::from(p[0]) / f64::from(UNIT),
                    f64::from(p[2]) / f64::from(UNIT),
                );
                x0 = x0.min(x);
                x1 = x1.max(x);
                z0 = z0.min(z);
                z1 = z1.max(z);
            }
            let mut z = z0 + 0.37;
            // A road or a verge is never under another face; the ground of two parts of the road
            // that face each other overlaps a little, so that no crack shows between them.
            let mut worst = 0;
            while z < z1 {
                let mut x = x0 + 0.41;
                while x < x1 {
                    let under = covering(&made.image, x, z);
                    worst = worst.max(under.len());
                    if under.len() > 1 {
                        assert!(under.iter().all(|&t| t == 0x57), "{under:?} at {x}, {z}");
                    }
                    x += 1.3;
                }
                z += 1.3;
            }
            assert!(worst <= 2, "a place is under {worst} faces");
        }
    }

    #[test]
    fn a_checkpoint_has_the_road_face_under_it() {
        let made = built(&s_bend());
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        for kind in [CHAIN, CHAIN_BACK] {
            for n in route(&again, kind) {
                let marker = &again.faces[n as usize];
                let at = metres(&again, dword(marker, 4));
                let road = &again.faces[dword(marker, super::super::new_stage::NAMED) as usize];
                assert!(is_drawn(road));
                assert_eq!(road[1], 0x44, "the road's texture");
                assert!(
                    covering_or_edge(&again, road, at[0], at[2]),
                    "{at:?} not in {:?}",
                    again.corners(road)
                );
            }
        }
    }

    /// Whether (x, z) is in the plan of the face's corners (or on its edge, within a hair).
    fn covering_or_edge(image: &CourseImage, face: &FaceBytes, x: f64, z: f64) -> bool {
        let unit = f64::from(UNIT);
        let c: Vec<[f64; 2]> = image
            .corners(face)
            .iter()
            .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
            .collect();
        let near = |a: [f64; 2], b: [f64; 2], c3: [f64; 2]| {
            let side =
                |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]) * (z - p[1]) - (q[1] - p[1]) * (x - p[0]);
            let (d1, d2, d3) = (side(a, b), side(b, c3), side(c3, a));
            let eps = 0.05;
            (d1 >= -eps && d2 >= -eps && d3 >= -eps) || (d1 <= eps && d2 <= eps && d3 <= eps)
        };
        near(c[0], c[1], c[2]) || near(c[3], c[2], c[1])
    }

    #[test]
    fn the_same_line_makes_the_same_bytes() {
        let a = built(&s_bend()).image.pack();
        let b = built(&s_bend()).image.pack();
        assert_eq!(a, b);
        // A golden for the fixed line: the bytes may change only on purpose.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in &a {
            h = (h ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        assert_eq!((a.len(), h), GOLDEN_S_BEND, "the S bend's course changed");
    }

    /// The length and the check number of the S bend's packed course.
    const GOLDEN_S_BEND: (usize, u64) = (94512, 8_337_800_573_873_621_453);

    #[test]
    fn a_bend_too_tight_for_the_verge_is_built_and_warned_of_at_its_place() {
        let tight = line(&[
            (0, 0),
            (60, 0),
            (120, 0),
            (122, 1),
            (124, 2),
            (125, 5),
            (124, 7),
            (122, 9),
            (120, 10),
            (60, 10),
            (0, 10),
        ]);
        let made = build(&tight, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "tight bend");
        let why = &made.warnings.first().expect("a warning").message;
        assert!(
            why.contains("Road line 1") && why.contains(" m along it"),
            "{why}"
        );
        // A corner of the line is a bend the road is rounded in: wide verges leave it no room.
        let corner = line(&[(0, 0), (100, 0), (100, 100)]);
        assert!(build(&corner, &settings()).unwrap().warnings.is_empty());
        let mut wide = settings();
        wide.first.half_width = 10_000;
        wide.first.verge_width = 10_000;
        let made = build(&corner, &wide).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "wide corner");
        let why = &told(&made, "radius").first().expect("a warning").message;
        assert!(why.contains("Road line 1"), "{why}");
    }

    #[test]
    fn a_bend_warning_carries_its_place_and_the_points_either_side() {
        let tight = line(&[
            (0, 0),
            (60, 0),
            (120, 0),
            (122, 1),
            (124, 2),
            (125, 5),
            (124, 7),
            (122, 9),
            (120, 10),
            (60, 10),
            (0, 10),
        ]);
        let made = build(&tight, &settings()).unwrap_or_else(|e| panic!("{e}"));
        let warning = made.warnings.first().expect("a warning");
        let place = warning.place;
        assert_eq!(place.line, Some(1));
        let (a, b) = place.between;
        assert!(a <= b && b < tight.points.len(), "{place:?}");
        // The message tells the place with its points, and the place is where the road is (this
        // road comes back to within 10 m of its own start, which is what is warned of).
        assert!(place.along_m().is_some(), "{place:?}");
        assert!(
            warning
                .message
                .contains(&format!("between points {} and {}", a + 1, b + 1)),
            "{}",
            warning.message
        );
    }

    #[test]
    fn a_bend_radius_that_the_sidewalk_leaves_no_room_for_is_warned_of_at_the_bend() {
        let mut l = corner(100.0, Some(5.5));
        for p in &mut l.points {
            p.section = None;
        }
        l.points[0].section = Some(town());
        let made = build(&l, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "bend with a sidewalk");
        let warnings = told(&made, "radius");
        let warning = warnings.first().expect("a warning");
        assert_eq!(warning.place.line, Some(1));
        // The bend is at point 5 (the corner's helper puts its points round it).
        let (a, b) = warning.place.between;
        assert!(a <= 4 && b >= 4, "{:?}", warning.place);
    }

    #[test]
    fn junction_refusals_carry_the_road_they_are_on_and_the_place() {
        // Two roads that meet at 30 degrees: the arm road's place, between its points.
        let refused = stage_of(&crossing(30.0, 0)).unwrap_err();
        let place = refused.place().expect("a place for the sharp angle");
        assert!(
            place.line.is_some() && place.along_mm.is_some(),
            "{place:?}"
        );
        assert!(
            refused.0.contains("between points") || refused.0.contains("at point"),
            "{refused}"
        );
        // Two side roads whose road surfaces run into each other: built, and a place on one of them.
        let roads = side_roads_along(&[(157, 1), (163, 1)], 3000);
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{e}"));
        let warning = made
            .warnings
            .first()
            .expect("a warning for the close junctions");
        assert!(warning.place.line.is_some(), "{:?}", warning.place);
    }

    #[test]
    fn a_road_that_crosses_itself_is_built_and_warned_of_and_one_beside_itself_is_not() {
        let crossing = line(&[(0, 0), (200, 0), (200, 80), (100, 80), (100, -80)]);
        let made = build(&crossing, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "crossing itself");
        assert!(
            made.warnings
                .iter()
                .any(|w| w.message.contains("itself") || w.message.contains("radius")),
            "{:?}",
            made.warnings
        );
        // The hairpin's arms are 36 m apart: room for each road's verge and ground between them.
        assert!(build(&hairpin(), &settings()).unwrap().warnings.is_empty());
        // Wide verges need more room: the same hairpin with 10 m of verge each side is built,
        // and its parts that come within their own width are told.
        let mut wide = settings();
        wide.first.verge_width = 10_000;
        wide.first.half_width = 10_000;
        let made = build(&hairpin(), &wide).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "wide hairpin");
        assert!(
            !told(&made, "comes within").is_empty(),
            "{:?}",
            made.warnings
        );
    }

    #[test]
    fn a_road_too_short_or_too_long_for_a_stage_is_refused() {
        assert!(
            build(&line(&[(0, 0), (30, 0)]), &settings())
                .unwrap_err()
                .0
                .contains("long")
        );
        let long = line(&[(0, 0), (20_000, 0)]);
        assert!(build(&long, &settings()).is_err());
    }

    /// A zigzag of `passes` runs across the stage's world box, in metres (a winding road).
    fn zigzag(passes: usize, id: u32) -> Line {
        let half = 31_000;
        let points: Vec<(i32, i32)> = (0..passes)
            .flat_map(|k| {
                let z = -half + (k as i32) * 100;
                let (a, b) = if k % 2 == 0 {
                    (-half, half)
                } else {
                    (half, -half)
                };
                [(a, z), (b, z)]
            })
            .collect();
        let mut road = line(&points);
        if let Spec::Road(r) = &mut road.spec {
            r.main = false;
        }
        road.id = id;
        road
    }

    /// A winding road of 1000 km inside the world box is refused by the cuts it needs, with its
    /// reason and before anything is worked out along it; roads together are refused by the faces
    /// they need at the least. Neither holds up the build.
    #[test]
    fn a_road_too_long_for_the_course_is_refused_at_once_with_the_reason() {
        let mut secondary = settings();
        secondary.main = false;
        let main = line(&[(0, 0), (2100, 0)]);
        let long = zigzag(17, 2);
        let started = std::time::Instant::now();
        let why = build_stage(&[(&main, settings()), (&long, secondary)])
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert!(
            why.contains("1054.0 km") || why.contains("km long"),
            "{why}"
        );
        assert!(why.contains("cuts across it"), "{why}");
        // The points' own distances tell it, before any curve is sampled through them.
        let why = long.problem().unwrap();
        assert!(why.contains("km long between its points"), "{why}");
        // Many roads each within a road's most are too many together.
        let many: Vec<Line> = (0..20).map(|k| zigzag(5, 10 + k)).collect();
        let mut roads: Vec<(&Line, Road)> = vec![(&main, settings())];
        roads.extend(many.iter().map(|l| (l, secondary)));
        let why = build_stage(&roads).map(|_| ()).unwrap_err().to_string();
        assert!(why.contains("too long together"), "{why}");
        assert!(
            started.elapsed().as_secs() < 5,
            "the refusals took too long"
        );
    }

    /// A smooth winding road of 266 km (which the build takes half a minute to find too near
    /// itself) is stopped by a cancel while it is being laid, and its progress shows meanwhile.
    #[test]
    fn a_build_that_runs_long_is_stopped_by_a_cancel_and_shows_its_progress() {
        let mut secondary = settings();
        secondary.main = false;
        let mut main = line(&[(-9000, -2000), (0, 2000), (9000, -2000)]);
        let mut long = zigzag(5, 2);
        for p in main.points.iter_mut().chain(long.points.iter_mut()) {
            p.smooth = true;
        }
        let work = std::sync::Arc::new(RoadWork::new());
        let job = {
            let work = work.clone();
            std::thread::spawn(move || {
                let refs: Vec<(&Line, Road)> = vec![(&main, settings()), (&long, secondary)];
                build_stage_with(&refs, &[], &work).map(|_| ())
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let shown = work.progress();
        let cancelled_at = std::time::Instant::now();
        work.cancel();
        let why = job.join().unwrap().unwrap_err();
        assert!(super::super::road_work::was_cancelled(&why), "{why}");
        assert!(
            cancelled_at.elapsed() < std::time::Duration::from_secs(5),
            "the cancel took {:?}",
            cancelled_at.elapsed()
        );
        assert!(shown > 0.0, "no progress shown");
    }

    /// A road of 100 km (a zigzag across the box) is built, and a build that is cancelled ends
    /// at once with its own refusal.
    #[test]
    fn a_very_long_road_is_built_and_a_build_can_be_cancelled() {
        let mut secondary = settings();
        secondary.main = false;
        let main = line(&[(0, 0), (2100, 0)]);
        let long = zigzag(2, 2);
        let started = std::time::Instant::now();
        let work = RoadWork::new();
        let built = build_stage_with(&[(&main, settings()), (&long, secondary)], &[], &work);
        eprintln!(
            "100 km road: {:?}, {:?}",
            started.elapsed(),
            built.as_ref().map(|b| b.image.faces.len())
        );
        assert!(built.is_ok(), "{:?}", built.err());
        assert!(work.progress() > 0.99);
        let work = RoadWork::new();
        work.cancel();
        let why = build_stage_with(&[(&main, settings()), (&long, secondary)], &[], &work)
            .map(|_| ())
            .unwrap_err();
        assert!(super::super::road_work::was_cancelled(&why), "{why}");
    }

    #[test]
    fn too_many_splits_are_refused_and_settings_without_pictures_are_too() {
        let l = line(&[(0, 0), (2100, 0)]);
        let mut many = settings();
        many.split_every = 100_000;
        assert!(build(&l, &many).unwrap_err().0.contains("timed places"));
        let mut none = settings();
        none.first.verge.texture = 0;
        assert!(none.first.problem("x").unwrap().contains("verge"));
        none.ground.texture = 0;
        assert!(none.problem("x").unwrap().contains("ground"));
        let mut wide = settings();
        wide.first.half_width = 12_000;
        assert!(wide.problem("x").unwrap().contains("half width"));
    }

    #[test]
    fn a_road_line_is_kept_in_the_edit_lists_text() {
        let mut l = s_bend();
        l.made_for = Some(l.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&l)).unwrap();
        assert!(text.contains("kind = \"road\""), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), l);
        assert!(l.is_built());
        // Another look makes it a line that is not built.
        let mut other = l.clone();
        let Spec::Road(mut r) = other.spec else {
            unreachable!()
        };
        r.ground.texture = 0x58;
        other.spec = Spec::Road(r);
        assert!(!other.is_built());
    }

    #[test]
    fn a_secondary_road_is_kept_in_the_edit_lists_text_and_a_main_road_says_nothing_of_it() {
        let mut main = s_bend();
        main.made_for = Some(main.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&main)).unwrap();
        assert!(
            !text.contains("main"),
            "a main road writes no `main` key: {text}"
        );
        let mut side = s_bend();
        let Spec::Road(mut r) = side.spec else {
            unreachable!()
        };
        r.main = false;
        side.spec = Spec::Road(r);
        side.made_for = Some(side.fingerprint());
        assert_ne!(side.fingerprint(), main.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&side)).unwrap();
        assert!(text.contains("main = false"), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), side);
        // A list with no `main` key is a main road.
        let old: super::super::lines::LineText =
            toml::from_str(&toml::to_string(&super::super::lines::LineText::of(&main)).unwrap())
                .unwrap();
        let Spec::Road(read) = old.into_line(0..0).unwrap().spec else {
            unreachable!()
        };
        assert!(read.main);
    }

    #[test]
    fn a_stage_made_of_a_road_line_is_saved_whole_and_opened_with_its_line() {
        use super::super::edits::EditList;
        use super::super::line_sidecar;
        use crate::race::extended_course::Extras;
        let mut l = s_bend();
        l.made_for = Some(l.fingerprint());
        let made = built(&l);
        let extras = Extras::default();
        let file = made.image.to_file(&extras).unwrap();
        let mut list = EditList::new(73);
        list.lines = vec![l.clone()];
        let side = line_sidecar::make(&made.image, &list, &extras, &file)
            .unwrap()
            .expect("a stage with a line has a sidecar");
        let (mut image, _, listed) = line_sidecar::open(&side, &file).unwrap();
        assert_eq!(listed.lines, vec![l]);
        listed.apply_keeping_removed(&mut image).unwrap();
        // The stage opened again is the stage the line built: the same course file.
        assert_eq!(image.to_file(&extras).unwrap(), file);
    }

    #[test]
    fn a_fence_line_can_be_built_again_on_the_ground_of_the_new_road() {
        use super::super::lines::{Ground, Wall, build_wall};
        let made = built(&s_bend());
        // A fence along the road's verge edge, laid where the stage had no ground before the road.
        let mut fence = Line::new(
            2,
            Spec::Wall(Wall {
                texture: 0x50,
                solid: false,
                ..Wall::default()
            }),
        );
        fence.points = vec![
            LinePoint::new(80_000, 50_000),
            LinePoint::new(120_000, 58_000),
        ];
        let ground = Ground::new(&made.image, |_| true);
        let Spec::Wall(f) = fence.spec else {
            unreachable!()
        };
        let f = super::super::lines::Wall { snap: false, ..f };
        let none = std::collections::HashSet::new();
        let again = build_wall(&fence, &f, &ground, &made.image, &|_| false, &none)
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(!again.faces.is_empty());
    }

    #[test]
    fn the_markers_carry_places_on_the_map_that_match_the_picture() {
        let made = built(&s_bend());
        let again = CourseImage::parse(&made.image.pack()).unwrap();
        let chain = route(&again, CHAIN);
        let word = |n: u32, at: usize| {
            u16::from_le_bytes([again.faces[n as usize][at], again.faces[n as usize][at + 1]])
        };
        // The first and the last are anchors; those between are at the anchor spacing.
        assert_ne!((word(chain[0], 0x2C), word(chain[0], 0x2E)), (0, 0));
        let last = chain[chain.len() - 1];
        assert_ne!((word(last, 0x2C), word(last, 0x2E)), (0, 0));
        let anchors = chain
            .iter()
            .filter(|&&n| (word(n, 0x2C), word(n, 0x2E)) != (0, 0))
            .count();
        assert_eq!(anchors, 2 + (chain.len() - 2) / MAP_ANCHOR_EVERY);
        // Between two anchors the map's pixels run as the course's metres at the game's scale.
        let (a, b) = (chain[0], chain[MAP_ANCHOR_EVERY]);
        let (pa, pb) = (
            metres(&again, dword(&again.faces[a as usize], 4)),
            metres(&again, dword(&again.faces[b as usize], 4)),
        );
        let on_map = |n: u32| {
            [
                f64::from(word(n, 0x2C)) / 4.0,
                f64::from(word(n, 0x2E)) / 4.0,
            ]
        };
        let (ma, mb) = (on_map(a), on_map(b));
        assert!(((mb[0] - ma[0]) - (pb[0] - pa[0]) * route_map::SCALE).abs() < 0.3);
        assert!(((mb[1] - ma[1]) + (pb[2] - pa[2]) * route_map::SCALE).abs() < 0.3);
        assert_eq!(&made.map[..4], b"SQSM");
    }

    /// A road with a 15 m climb, a dip and a smaller rise again: the heights are of the points
    /// along a gentle curve, in metres.
    fn hills() -> Line {
        let mut l = line(&[
            (0, 0),
            (100, 0),
            (175, 20),
            (250, 30),
            (325, 20),
            (400, 0),
            (475, -20),
            (550, -30),
            (625, -20),
            (700, 0),
        ]);
        for (n, height) in [(1, 10.0), (3, 25.0), (5, 17.0), (7, 22.0)] {
            l.points[n].height = Some((height * 1000.0) as i32);
        }
        l
    }

    /// The road's two edge points of each cut: (the way along the cut, the height of each, metres).
    fn cut_count(made: &Built) -> usize {
        made.bands.iter().filter(|b| **b == Band::Road).count() + 1
    }

    fn road_heights(made: &Built) -> Vec<[f64; 3]> {
        let image = &made.image;
        let mut out = Vec::new();
        for cut in 0..cut_count(made) {
            let (a, b) = (
                metres(image, (cut * POINTS + 3) as u32),
                metres(image, (cut * POINTS + 4) as u32),
            );
            out.push([(a[0] + b[0]) / 2.0, a[1], b[1]]);
        }
        out
    }

    #[test]
    fn a_profile_goes_through_its_knots_and_never_overshoots_them() {
        let p = Profile::new(vec![
            (0.0, 10.0),
            (100.0, 10.0),
            (250.0, 25.0),
            (400.0, 17.0),
        ]);
        for (way, height) in [(0.0, 10.0), (100.0, 10.0), (250.0, 25.0), (400.0, 17.0)] {
            assert!((p.at(way) - height).abs() < 1e-9, "{way}");
        }
        // Level at the crest, at the dip's end and before and after the knots.
        assert_eq!(p.slope(250.0), 0.0);
        assert_eq!(p.slope(-30.0), 0.0);
        assert_eq!(p.at(-30.0), 10.0);
        assert_eq!(p.at(900.0), 17.0);
        let mut last = p.at(100.0);
        for k in 1..=150 {
            let h = p.at(100.0 + f64::from(k));
            assert!(h >= last - 1e-12 && h <= 25.0 + 1e-12, "{k}: {h}");
            last = h;
        }
        // The grade is the derivative: a metre's rise is the slope within a little.
        let rise = p.at(176.0) - p.at(175.0);
        assert!((rise - p.slope(175.5)).abs() < 1e-3);
    }

    #[test]
    fn a_road_with_heights_climbs_dips_and_is_level_across() {
        let made = built(&hills());
        let heights = road_heights(&made);
        assert!(heights.len() > 100);
        let top = heights.iter().map(|h| h[1]).fold(f64::MIN, f64::max);
        let bottom = heights.iter().map(|h| h[1]).fold(f64::MAX, f64::min);
        assert!((top - 25.0).abs() < 0.05, "{top}");
        assert!((bottom - 10.0).abs() < 0.05, "{bottom}");
        // The road is level across.
        for h in &heights {
            assert!((h[1] - h[2]).abs() < 1e-3);
        }
        // The dip is lower than the climb before it and the rise after it.
        let at = |x: f64| {
            heights
                .iter()
                .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
                .map(|h| h[1])
                .unwrap_or(0.0)
        };
        assert!(at(250.0) > at(400.0) + 5.0 && at(550.0) > at(400.0) + 3.0);
    }

    #[test]
    fn the_verge_keeps_the_roads_height_and_the_ground_eases_to_the_flat_skirt() {
        let made = built(&hills());
        let base = f64::from(HEIGHT);
        let mut eased = 0;
        for cut in 0..cut_count(&made) {
            let at = |k: usize| metres(&made.image, (cut * POINTS + k) as u32);
            // The verge's two edges are the road's height.
            for k in [2, 5] {
                assert!((at(k)[1] - at(3)[1]).abs() < 1e-3);
            }
            // Each ground point is between the road's height and the flat height, going out.
            let road = at(3)[1];
            for (middle, outer) in [(1, 0), (6, 7)] {
                let (m, o) = (at(middle)[1], at(outer)[1]);
                let (low, high) = (road.min(base) - 1e-3, road.max(base) + 1e-3);
                assert!((low..=high).contains(&m) && (low..=high).contains(&o));
                assert!((o - base).abs() <= (m - base).abs() + 1e-3 || (road - base).abs() < 1e-3);
                if (o - road).abs() > 1.0 {
                    eased += 1;
                }
            }
        }
        assert!(eased > 100);
    }

    /// Each ground point of a built stage (one only ground faces use), in metres.
    fn ground_points(made: &Built) -> Vec<[f64; 3]> {
        let mut only: Vec<Option<bool>> = vec![None; made.image.points.len()];
        for (face, band) in made.image.faces.iter().zip(&made.bands) {
            for c in made.image.corner_numbers(face) {
                if let Some(o) = only.get_mut(c as usize) {
                    *o = Some(o.unwrap_or(true) && *band == Band::Ground);
                }
            }
        }
        (0..made.image.points.len())
            .filter(|&k| only[k] == Some(true))
            .map(|k| metres(&made.image, k as u32))
            .collect()
    }

    /// The steepest ground face of a built stage: the most its height changes over the plan's
    /// distance between two of its corners.
    fn steepest_ground(made: &Built) -> f64 {
        let mut steepest: f64 = 0.0;
        for (face, band) in made.image.faces.iter().zip(&made.bands) {
            if *band != Band::Ground {
                continue;
            }
            let corners: Vec<[f64; 3]> = made
                .image
                .corner_numbers(face)
                .into_iter()
                .map(|c| metres(&made.image, c))
                .collect();
            for a in &corners {
                for b in &corners {
                    let run = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                    if run > 0.5 {
                        steepest = steepest.max((a[1] - b[1]).abs() / run);
                    }
                }
            }
        }
        steepest
    }

    #[test]
    fn a_raised_road_stands_on_slopes_not_a_wall() {
        let mut high = line(&[(0, 0), (150, 0), (300, 0), (450, 0)]);
        for n in [1, 2] {
            high.points[n].height = Some(35_000);
        }
        let made = build(&high, &settings()).unwrap();
        // The land is a broad hill (a bank over the ground's 32 m would fall 25 m in them).
        let steep = steepest_ground(&made);
        assert!(steep < 0.75, "{steep}");
        // It reaches the flat ground: the far ground is at the flat height.
        let flat = f64::from(HEIGHT);
        assert!(
            ground_points(&made)
                .iter()
                .any(|p| (p[1] - flat).abs() < 1e-3 && p[2].abs() > 70.0)
        );
        assert_eq!(course_problem(&made.image.pack()), None);
    }

    #[test]
    fn the_land_is_the_same_bytes_every_time() {
        let mut l = hills();
        l.spec = Spec::Road(settings());
        assert_eq!(
            build(&l, &settings()).unwrap().image.pack(),
            build(&l, &settings()).unwrap().image.pack()
        );
    }

    #[test]
    fn two_roads_at_different_heights_share_their_land_with_no_step() {
        // A raised main road and a flat secondary road beside it, 60 m apart, not meeting.
        let mut main = line(&[(0, 0), (150, 0), (300, 0), (450, 0)]);
        main.spec = Spec::Road(settings());
        for n in [1, 2] {
            main.points[n].height = Some(25_000);
        }
        let mut side = line(&[(100, 60), (350, 60)]);
        side.id = 2;
        let secondary = Road {
            main: false,
            ..settings()
        };
        side.spec = Spec::Road(secondary);
        let made = build_stage(&[(&main, settings()), (&side, secondary)]).unwrap();
        let points = ground_points(&made);
        // Ground points close together on the plan (where the two roads' grounds meet) are at
        // heights close together: the land is one surface.
        let mut checked = 0;
        for (i, a) in points.iter().enumerate() {
            for b in &points[i + 1..] {
                let run = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                if run < 0.3 {
                    assert!((a[1] - b[1]).abs() < 0.25, "{a:?} {b:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 0);
        // Between the roads the land is over the flat ground (the raised road's land reaches it)
        // and under the raised road.
        let flat = f64::from(HEIGHT);
        let between: Vec<&[f64; 3]> = points
            .iter()
            .filter(|p| p[0] > 180.0 && p[0] < 270.0 && p[2] > 10.0 && p[2] < 50.0)
            .collect();
        assert!(!between.is_empty());
        for p in between {
            assert!(p[1] > flat - 1e-3 && p[1] < flat + 25.0 + 1e-3, "{p:?}");
        }
        assert!(steepest_ground(&made) < 1.0, "{}", steepest_ground(&made));
    }

    /// The open edges of a built stage's ground (edges no other face goes on from, `gaps`) that
    /// end above the flat ground, by more than `LEVEL_BY`, in metres: those standing in the air.
    pub(in crate::stage_edit) fn ground_in_the_air(made: &Built) -> Vec<super::super::gaps::Gap> {
        const LEVEL_BY: f64 = 0.05;
        let faces: Vec<u32> = (0..made.bands.len() as u32)
            .filter(|&n| made.bands[n as usize] != Band::Water)
            .collect();
        let flat = f64::from(HEIGHT);
        super::super::gaps::gaps(&made.image, (0.0, 0.0), 1.0e6, &faces)
            .into_iter()
            .filter(|g| {
                made.bands[g.face as usize] == Band::Ground
                    && (g.from[1] - flat).max(g.to[1] - flat) > LEVEL_BY
            })
            .collect()
    }

    /// The open edges of a built stage's ground that end off the flat ground, above it or below, by
    /// more than 5 cm: the land's edge with nothing beyond it, where it is not at the flat height.
    pub(in crate::stage_edit) fn ground_off_the_flat(made: &Built) -> Vec<super::super::gaps::Gap> {
        const LEVEL_BY: f64 = 0.05;
        let faces: Vec<u32> = (0..made.bands.len() as u32)
            .filter(|&n| made.bands[n as usize] != Band::Water)
            .collect();
        let flat = f64::from(HEIGHT);
        super::super::gaps::gaps(&made.image, (0.0, 0.0), 1.0e6, &faces)
            .into_iter()
            .filter(|g| {
                made.bands[g.face as usize] == Band::Ground
                    && (g.from[1] - flat).abs().max((g.to[1] - flat).abs()) > LEVEL_BY
            })
            .collect()
    }

    /// Whether some face (not water) of a built stage lies over `p` on the plan.
    fn covered(made: &Built, p: V2) -> bool {
        (0..made.bands.len() as u32)
            .filter(|&n| made.bands[n as usize] != Band::Water)
            .any(|n| {
                let c: Vec<[f64; 3]> = made
                    .image
                    .corner_numbers(&made.image.faces[n as usize])
                    .into_iter()
                    .map(|k| metres(&made.image, k))
                    .collect();
                let tris: Vec<[usize; 3]> = if c.len() == 4 {
                    vec![[0, 1, 2], [1, 3, 2]]
                } else {
                    vec![[0, 1, 2]]
                };
                tris.iter().any(|t| {
                    let turn = |a: [f64; 3], b: [f64; 3]| {
                        (b[0] - a[0]) * (p[1] - a[2]) - (b[2] - a[2]) * (p[0] - a[0])
                    };
                    let s = [
                        turn(c[t[0]], c[t[1]]),
                        turn(c[t[1]], c[t[2]]),
                        turn(c[t[2]], c[t[0]]),
                    ];
                    s.iter().all(|&v| v >= -1.0e-9) || s.iter().all(|&v| v <= 1.0e-9)
                })
            })
    }

    #[test]
    fn eased_land_leaves_no_edge_of_ground_in_the_air() {
        // A road raised 35 m: its land eases down to the flat ground far past the ground its
        // section lays; the land past that ground is laid with it, and every edge of ground left
        // open is at the flat height.
        let mut high = line(&[(0, 0), (150, 0), (300, 0), (450, 0)]);
        high.spec = Spec::Road(settings());
        for n in [1, 2] {
            high.points[n].height = Some(35_000);
        }
        let made = build(&high, &settings()).unwrap();
        let air = ground_in_the_air(&made);
        assert!(
            air.is_empty(),
            "{} edges in the air: {:?}",
            air.len(),
            &air[..air.len().min(4)]
        );
        // Beside the middle of the road the land is laid out to where it reaches the flat ground.
        for z in [20.0, 40.0, 60.0, 80.0, -20.0, -40.0, -60.0, -80.0] {
            assert!(covered(&made, [225.0, z]), "no land at z {z}");
        }
        assert_eq!(course_problem(&made.image.pack()), None);
    }

    #[test]
    fn two_close_roads_at_different_heights_fill_the_land_between_them() {
        // A main road raised 25 m and a secondary road raised 10 m beside it, 45 m apart: each lays
        // its section's ground, and the land between them is laid too, as one surface with no hole
        // and no edge left in the air.
        let mut main = line(&[(0, 0), (150, 0), (300, 0), (450, 0)]);
        main.spec = Spec::Road(settings());
        for n in [1, 2] {
            main.points[n].height = Some(25_000);
        }
        let mut side = line(&[(80, 45), (370, 45)]);
        side.id = 2;
        for p in &mut side.points {
            p.height = Some(10_000);
        }
        let secondary = Road {
            main: false,
            ..settings()
        };
        side.spec = Spec::Road(secondary);
        let roads = [(&main, settings()), (&side, secondary)];
        let made = build_stage(&roads).unwrap();
        let air = ground_in_the_air(&made);
        assert!(
            air.is_empty(),
            "{} edges in the air: {:?}",
            air.len(),
            &air[..air.len().min(4)]
        );
        for x in [120.0, 180.0, 225.0, 270.0, 330.0] {
            for z in [10.0, 18.0, 22.5, 27.0, 35.0] {
                assert!(covered(&made, [x, z]), "a hole at x {x}, z {z}");
            }
        }
        assert!(steepest_ground(&made) < 1.5, "{}", steepest_ground(&made));
        // The same roads make the same bytes every time.
        assert_eq!(made.image.pack(), build_stage(&roads).unwrap().image.pack());
        assert_eq!(course_problem(&made.image.pack()), None);
    }

    #[test]
    fn a_point_s_land_settings_shape_the_land_from_it_on() {
        let mut l = line(&[(0, 0), (150, 0), (300, 0), (450, 0)]);
        l.spec = Spec::Road(settings());
        for n in [1, 2] {
            l.points[n].height = Some(20_000);
        }
        let plain = build(&l, &settings()).unwrap();
        for p in &mut l.points {
            p.land = Some(land_ease::PointLand {
                ease: Some(10_000),
                shape: land_ease::EaseShape::Linear,
                offset: -1000,
            });
        }
        let short = build(&l, &settings()).unwrap();
        // Ten metres up eased over 10 m is a steeper land than the default's 32 m.
        assert!(steepest_ground(&short) > steepest_ground(&plain) + 0.1);
    }

    #[test]
    fn the_route_and_the_cameras_follow_the_roads_height() {
        let made = built(&hills());
        let image = &made.image;
        let chain = route(image, CHAIN);
        let height = |n: u32| metres(image, dword(&image.faces[n as usize], 4))[1];
        let ys: Vec<f64> = chain.iter().map(|&n| height(n)).collect();
        // The stage's start and end are on the flat height, the middle climbs.
        assert!((ys[0] - f64::from(HEIGHT)).abs() < 0.01);
        assert!((ys[ys.len() - 1] - f64::from(HEIGHT)).abs() < 0.01);
        assert!(ys.iter().copied().fold(f64::MIN, f64::max) > 24.0);
        // A checkpoint is on the road's surface: within a face's rise of the road face beneath it.
        let heights = road_heights(&made);
        for &n in &chain {
            let [x, y, z] = metres(image, dword(&image.faces[n as usize], 4));
            let near = heights
                .iter()
                .map(|h| (h[0] - x).abs() + h[1] - h[1])
                .fold(f64::MAX, f64::min);
            assert!(near < 40.0 && y > 5.0 && z.abs() < 80.0);
        }
        for face in image.faces.iter().filter(|f| f[0] == MARKER) {
            let [_, y, _] = metres(image, dword(face, 4));
            assert!(y > 5.0 && y < 40.0);
        }
        assert_eq!(course_problem(&image.pack()), None);
    }

    /// A road with a climb of `rise` metres over the 20 m between its second and third point.
    fn climb_of(rise: f64, sidewalks: bool) -> Line {
        let mut l = line(&[(0, 0), (150, 0), (170, 0), (400, 0)]);
        l.points[1].height = Some(HEIGHT * 1000);
        l.points[2].height = Some(HEIGHT * 1000 + (rise * 1000.0) as i32);
        if sidewalks {
            l.points[0].section = Some(town());
        }
        l
    }

    #[test]
    fn a_climb_of_any_grade_is_built_without_a_fold() {
        // 50 %, 100 % and 500 % over the 20 m, plain and with sidewalks and a kerb.
        for (rise, sidewalks) in [
            (10.0, false),
            (20.0, false),
            (100.0, false),
            (10.0, true),
            (20.0, true),
            (100.0, true),
        ] {
            let made = built(&climb_of(rise, sidewalks));
            assert_eq!(course_problem(&made.image.pack()), None, "{rise}");
            if sidewalks {
                // The cut's points are the kerb's and the sidewalk's: the strip is looked at plain.
                continue;
            }
            let heights = road_heights(&made);
            let mut steepest = 0.0f64;
            for pair in heights.windows(2) {
                let run = pair[1][0] - pair[0][0];
                assert!(run > 0.0, "{rise}: the road folds back: {pair:?}");
                assert!(
                    (pair[1][1] - pair[0][1]).abs() < rise + 0.01,
                    "{rise}: {pair:?}"
                );
                steepest = steepest.max((pair[1][1] - pair[0][1]).abs() / run);
            }
            // The road really climbs at (about) the grade asked for, or more at its middle.
            assert!(steepest >= rise / 20.0 * 0.9, "{rise}: {steepest}");
            let top = heights.iter().map(|h| h[1]).fold(f64::MIN, f64::max);
            assert!(
                (top - f64::from(HEIGHT) - rise).abs() < 0.05,
                "{rise}: {top}"
            );
        }
    }

    #[test]
    fn two_points_at_one_place_fixing_two_heights_are_refused_with_the_numbers() {
        let mut l = line(&[(0, 0), (150, 0), (150, 0), (400, 0)]);
        l.points[1].height = Some(10_000);
        l.points[2].height = Some(30_000);
        let why = build(&l, &settings()).unwrap_err().0;
        assert!(
            why.contains("points 2 and 3")
                && why.contains("10.000 m")
                && why.contains("30.000 m")
                && why.contains("vertical"),
            "{why}"
        );
    }

    #[test]
    fn heights_out_of_range_are_a_problem_of_the_line() {
        let mut l = hills();
        l.points[2].height = Some(40_000_000);
        assert!(l.problem().unwrap().contains("point 3"));
        l.points[2].height = Some(20_000);
        assert!(l.problem().is_none());
    }

    #[test]
    fn a_line_without_heights_is_flat() {
        let mut l = s_bend();
        // Fixing every point at the flat height changes nothing at all.
        let flat = built(&l).image.pack();
        for p in &mut l.points {
            p.height = Some(10_000);
        }
        assert_eq!(built(&l).image.pack(), flat);
    }

    #[test]
    fn the_same_line_with_heights_makes_the_same_bytes() {
        let a = built(&hills()).image.pack();
        assert_eq!(a, built(&hills()).image.pack());
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in &a {
            h = (h ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        assert_eq!((a.len(), h), GOLDEN_HILLS, "the hills' course changed");
    }

    // ---- sections ----

    fn section_look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// Tarmac with both sidewalks: a half width of 5 m, a verge of 1 m, sidewalks 2 m wide with a
    /// kerb of 150 mm.
    fn town() -> RoadSection {
        RoadSection {
            run: Default::default(),
            road: section_look(0x45),
            verge: section_look(0x51),
            half_width: 5000,
            verge_width: 1000,
            sidewalks: super::super::road_sections::Sidewalks {
                sides: super::super::road_sections::Sides::Both,
                kerb: 150,
                kerb_angle: 90,
                width: 2000,
                look: section_look(0x60),
                kerb_look: None,
                left: None,
            },
            ground_right: super::super::road_sections::DEFAULT_GROUND,
            ground_left: super::super::road_sections::DEFAULT_GROUND,
            land_right: None,
            land_left: None,
            turns: Default::default(),
            fades: Default::default(),
        }
    }

    /// A straight road along x with the town between its second and third point: gravel, tarmac
    /// with sidewalks from x = 200 to x = 400, gravel again.
    fn gravel_town_gravel() -> Line {
        let mut l = line(&[(0, 0), (200, 0), (400, 0), (600, 0)]);
        l.points[1].section = Some(town());
        l.points[2].section = Some(settings().first);
        l
    }

    /// The cuts across the road at a way along x (the points of the image at that x, as (z, up)).
    fn cut_at(image: &CourseImage, x: f64, from: usize) -> Vec<(f64, f64)> {
        let at: Vec<usize> = (from..image.points.len())
            .take_while(|&k| k < image.points.len())
            .filter(|&k| (metres(image, k as u32)[0] - x).abs() < 1.0e-3)
            .collect();
        at.iter()
            .map(|&k| {
                let m = metres(image, k as u32);
                (m[2], m[1] - f64::from(HEIGHT))
            })
            .collect()
    }

    #[test]
    fn a_section_with_sidewalks_makes_the_kerb_and_the_sidewalk_between_the_road_and_the_verge() {
        let made = built(&gravel_town_gravel());
        let image = &made.image;
        assert_eq!(course_problem(&image.pack()), None);
        // A cut in the middle of the town: 12 points; the road's edges at +-5 m with the kerb's top
        // above each, the sidewalks to +-7 m at the kerb's height, the verge to +-8 m.
        let cut = cut_at(image, 300.0, 0);
        let mut z: Vec<(f64, f64)> = cut.clone();
        z.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        assert_eq!(z.len(), 12, "{z:?}");
        let near = |a: f64, b: f64| (a - b).abs() < 1.0e-3;
        let expected = [
            (-8.0, 0.15),
            (-7.0, 0.15),
            (-5.0, 0.0),
            (-5.0, 0.15),
            (5.0, 0.0),
            (5.0, 0.15),
            (7.0, 0.15),
            (8.0, 0.15),
        ];
        for (zz, up) in expected {
            assert!(
                z.iter().any(|p| near(p.0, zz) && near(p.1, up)),
                "no point at {zz}, {up}: {z:?}"
            );
        }
        // The kerb's face stands on the road's edge: upright, two-sided, with the sidewalk's picture,
        // and the faces under it have no wall bits (the car climbs it as a step).
        let kerbs: Vec<&[u8; 64]> = image
            .faces
            .iter()
            .filter(|f| is_drawn(f) && Look::of(f).texture == 0x60 && f[0] & 8 != 0)
            .collect();
        assert!(!kerbs.is_empty());
        for face in &kerbs {
            // Upright across the road: every corner at one distance from the middle (where the
            // road is its full width: the ramps widen it).
            let c = image.corners(face);
            let whole = c.iter().all(|p| {
                let x = f64::from(p[0]) / f64::from(UNIT);
                (212.0..=400.0).contains(&x)
            });
            assert!(!whole || c.iter().all(|p| p[2] == c[0][2]), "{c:?}");
            assert_eq!(Look::of(face).switches & 0xC00, 0, "no wall bits");
        }
        let tops: Vec<&[u8; 64]> = image
            .faces
            .iter()
            .filter(|f| is_drawn(f) && Look::of(f).texture == 0x60 && f[0] & 8 == 0)
            .collect();
        assert!(!tops.is_empty());
    }

    /// The town's line with the kerb at `angle` degrees and the pictures over its sidewalk and
    /// verge, faded as Port Soderick's are.
    fn town_with(angle: i32, over: bool) -> Line {
        let mut section = town();
        section.sidewalks.kerb_angle = angle;
        if over {
            section.sidewalks.look.second_texture = 0x70;
            section.verge.second_texture = 0x71;
            section.fades.sidewalk = road_over::SIDEWALK_FADE;
            section.fades.verge = road_over::VERGE_FADE;
        }
        let mut l = line(&[(0, 0), (200, 0), (400, 0), (600, 0)]);
        l.points[1].section = Some(section);
        l.points[2].section = Some(settings().first);
        l
    }

    #[test]
    fn the_kerbs_face_leans_out_by_its_angle_and_the_sidewalk_begins_where_it_ends() {
        for (angle, run) in [
            (90, 0.0),
            (127, 0.15 * portable::tan(37.0f64.to_radians())),
            (180, 2.0),
        ] {
            let made = built(&town_with(angle, false));
            assert_eq!(course_problem(&made.image.pack()), None, "{angle}");
            // A cut in the middle of the town: the kerb's top is `run` out from the road's edge at
            // +-5 m, at the kerb's height; the sidewalk reaches +-7 m, the verge +-8 m.
            let cut = cut_at(&made.image, 300.0, 0);
            for side in [-1.0, 1.0] {
                for (z, up) in [
                    (side * 5.0, 0.0),
                    (side * (5.0 + run), 0.15),
                    (side * 7.0, 0.15),
                    (side * 8.0, 0.15),
                ] {
                    assert!(
                        cut.iter()
                            .any(|c| (c.0 - z).abs() < 1.0e-3 && (c.1 - up).abs() < 1.0e-3),
                        "angle {angle}: no point at {z}, {up}: {cut:?}"
                    );
                }
            }
            // A kerb lying flat leaves the sidewalk's top no width at all.
            if angle == 180 {
                let whole = |f: &FaceBytes| {
                    made.image
                        .corners(f)
                        .iter()
                        .all(|p| (250.0..350.0).contains(&(f64::from(p[0]) / f64::from(UNIT))))
                };
                assert!(
                    faces_of(&made, Band::Sidewalk).iter().all(|f| !whole(f)),
                    "a flat kerb leaves no sidewalk top"
                );
            }
        }
    }

    #[test]
    fn sidewalks_that_differ_are_laid_with_each_sides_pictures() {
        let mut section = town();
        section.set_sides_differ(true);
        let mut left = section.walk(1);
        left.look = section_look(0x62);
        left.kerb_look = Some(section_look(0x63));
        section.set_walk(1, left);
        let mut l = line(&[(0, 0), (200, 0), (400, 0), (600, 0)]);
        l.points[1].section = Some(section);
        l.points[2].section = Some(settings().first);
        let made = built(&l);
        assert_eq!(course_problem(&made.image.pack()), None);
        // In the town, the right side (z > 0) has the shared pictures and the left side its own.
        let mut seen = std::collections::BTreeSet::new();
        for band in [Band::Sidewalk, Band::Kerb] {
            for face in faces_of(&made, band) {
                let corners = made.image.corners(&face);
                let x_in = corners
                    .iter()
                    .all(|p| (230.0..390.0).contains(&(f64::from(p[0]) / f64::from(UNIT))));
                if !x_in {
                    continue;
                }
                let right = corners.iter().all(|p| p[2] > 0);
                seen.insert((band == Band::Sidewalk, right, Look::of(&face).texture));
            }
        }
        assert_eq!(
            seen,
            [
                (true, true, 0x60),
                (true, false, 0x62),
                (false, true, 0x60),
                (false, false, 0x63)
            ]
            .into_iter()
            .collect()
        );
    }

    /// A line whose road changes from the picture 0x44 to 0x45 (and its verge from 0x50 to 0x51) at
    /// 400 m, with the blend of `blend` metres (none: off).
    fn switching(blend: Option<i32>) -> (Line, Road) {
        let mut section = settings().first;
        section.road = section_look(0x45);
        section.verge = section_look(0x51);
        let mut l = line(&[(0, 0), (200, 0), (400, 0), (600, 0)]);
        l.points[2].section = Some(section);
        let road = Road {
            blend: PictureBlend {
                on: blend.is_some(),
                length: blend.map_or(PictureBlend::default().length, |m| m * 1000),
            },
            ..settings()
        };
        l.spec = Spec::Road(road);
        (l, road)
    }

    fn built_switching(blend: Option<i32>) -> Built {
        let (l, road) = switching(blend);
        build(&l, &road).unwrap_or_else(|e| panic!("{e}"))
    }

    /// A face's own picture, the picture over it and each corner's x (metres) with its opacity.
    type BlendedFace = (u16, u16, Vec<(f64, u8)>);

    /// The faces of `band` with the second picture they show and their opacity at each corner's
    /// way along x (metres), sorted along the road.
    fn blended(made: &Built, band: Band) -> Vec<BlendedFace> {
        let mut out: Vec<_> = faces_of(made, band)
            .iter()
            .map(|face| {
                let look = Look::of(face);
                let corners = made.image.corners(face);
                let opacity = super::super::over::opacity_of(face);
                let at: Vec<(f64, u8)> = corners
                    .iter()
                    .zip(opacity)
                    .map(|(p, o)| (f64::from(p[0]) / f64::from(UNIT), o))
                    .collect();
                (look.texture, look.second_texture, at)
            })
            .collect();
        out.sort_by(|a, b| a.2[0].0.total_cmp(&b.2[0].0));
        out
    }

    #[test]
    fn a_road_blends_into_the_next_picture_over_the_blend_length_before_the_section() {
        let off = built_switching(None);
        assert!(blended(&off, Band::Road).iter().all(|f| f.1 == 0));
        let made = built_switching(Some(8));
        assert_eq!(course_problem(&made.image.pack()), None);
        for (band, own, next) in [(Band::Road, 0x44, 0x45), (Band::Verge, 0x50, 0x51)] {
            let faces = blended(&made, band);
            let mut shown = 0;
            for (texture, over, corners) in &faces {
                let x_far = corners.iter().map(|c| c.0).fold(f64::MIN, f64::max);
                let x_near = corners.iter().map(|c| c.0).fold(f64::MAX, f64::min);
                if *over == 0 {
                    // Nothing laid over: far before the switch or after it (the next picture's own).
                    assert!(
                        x_far <= 392.0 + 1.0e-3 || x_near >= 400.0 - 1.0e-3 || *texture == next,
                        "{band:?} {x_near}..{x_far}"
                    );
                    continue;
                }
                shown += 1;
                assert_eq!((*texture, *over), (own, next), "{band:?}");
                assert!(
                    x_near >= 392.0 - 1.0e-3 && x_far <= 400.0 + 1.0e-3,
                    "{band:?} {corners:?}"
                );
                // The opacity is the share of the blend each corner is along it (the fourth
                // corner's byte keeps two bits for the face's way, so it is within 6 of it).
                for &(x, o) in corners {
                    let want = ((x - 392.0) / 8.0 * 255.0).round();
                    assert!(
                        (f64::from(o) - want).abs() <= 6.0,
                        "{band:?} x {x} opacity {o} want {want}"
                    );
                }
            }
            assert!(shown >= 1, "{band:?} has blended faces");
            // Whole where the section starts: the last blended face ends at 255.
            let last = faces.iter().rfind(|f| f.1 != 0).unwrap();
            assert!(last.2.iter().any(|&(x, o)| x > 399.9 && o >= 249));
        }
    }

    #[test]
    fn a_face_with_a_picture_over_its_own_keeps_it_in_a_blend() {
        let (l, mut road) = switching(Some(8));
        road.first.road.second_texture = 0x60;
        let made = build(&l, &road).unwrap_or_else(|e| panic!("{e}"));
        for (_, over, _) in blended(&made, Band::Road) {
            assert!(over == 0 || over == 0x60);
        }
    }

    #[test]
    fn a_blend_cut_is_laid_where_it_begins() {
        let made = built_switching(Some(8));
        let cut = cut_at(&made.image, 392.0, 0);
        assert!(
            !cut.is_empty(),
            "a cut across the road at the blend's start"
        );
    }

    #[test]
    fn the_picture_over_a_strip_fades_from_its_inner_edge_to_its_outer_edge() {
        let made = built(&town_with(road_over::DEFAULT_KERB_ANGLE, true));
        assert_eq!(course_problem(&made.image.pack()), None);
        let run = 0.15 * portable::tan(37.0f64.to_radians());
        let mut seen = [0usize; 2];
        for (band, want) in [
            (Band::Sidewalk, [(5.0 + run, 0u8), (7.0, 144)]),
            (Band::Verge, [(7.0, 255), (8.0, 0)]),
        ] {
            for face in faces_of(&made, band) {
                let corners = made.image.corners(&face);
                // The faces across the town's full width, away from the ramps.
                let x_in = corners
                    .iter()
                    .all(|p| (230.0..390.0).contains(&(f64::from(p[0]) / f64::from(UNIT))));
                if !x_in {
                    continue;
                }
                let look = Look::of(&face);
                assert_eq!(
                    look.second_texture,
                    if band == Band::Sidewalk { 0x70 } else { 0x71 }
                );
                assert_eq!(look.second_kind, look.kind & 7);
                let opacity = over::opacity_of(&face);
                for (k, (p, o)) in corners.iter().zip(opacity).enumerate() {
                    let z = (f64::from(p[2]) / f64::from(UNIT)).abs();
                    let (_, expected) = want
                        .iter()
                        .copied()
                        .find(|(edge, _)| (edge - z).abs() < 1.0e-3)
                        .unwrap_or_else(|| panic!("{band:?} corner at {z}"));
                    // The fourth corner's byte is the face's flags too: its way bits are not opacity.
                    let expected = if k == 3 {
                        expected & !over::WAY_BITS
                    } else {
                        expected
                    };
                    assert_eq!(o, expected, "{band:?} corner at {z}");
                }
                seen[usize::from(band == Band::Verge)] += 1;
            }
        }
        assert!(seen.iter().all(|&n| n >= 4), "{seen:?}");
        // The road and the faces with no picture over them show none.
        for face in faces_of(&made, Band::Road) {
            assert_eq!(over::opacity_of(&face), [0; 4]);
        }
    }

    #[test]
    fn the_looks_change_at_a_cut_across_and_nothing_of_the_town_is_outside_it() {
        let made = built(&gravel_town_gravel());
        let image = &made.image;
        let x_of = |face: &[u8; 64]| -> (f64, f64) {
            let xs: Vec<f64> = image
                .corners(face)
                .iter()
                .map(|p| f64::from(p[0]) / f64::from(UNIT))
                .collect();
            (
                xs.iter().copied().fold(f64::MAX, f64::min),
                xs.iter().copied().fold(f64::MIN, f64::max),
            )
        };
        let mut roads = (f64::MAX, f64::MIN);
        let mut gravel = Vec::new();
        for face in image.faces.iter().filter(|f| is_drawn(f)) {
            let (low, high) = x_of(face);
            match Look::of(face).texture {
                0x45 => roads = (roads.0.min(low), roads.1.max(high)),
                0x44 => gravel.push((low, high)),
                _ => {}
            }
        }
        // The tarmac road begins at x = 200 exactly and ends at x = 400 exactly.
        assert!(
            (roads.0 - 200.0).abs() < 1.0e-3 && (roads.1 - 400.0).abs() < 1.0e-3,
            "{roads:?}"
        );
        // No gravel road face lies in the town.
        assert!(
            gravel
                .iter()
                .all(|&(low, high)| high <= 200.001 || low >= 399.999)
        );
        // The sidewalks are there from x = 200 to x = 412 at the most (the ramp out), and nowhere else.
        let mut walks = (f64::MAX, f64::MIN);
        for face in image
            .faces
            .iter()
            .filter(|f| is_drawn(f) && Look::of(f).texture == 0x60)
        {
            let (low, high) = x_of(face);
            walks = (walks.0.min(low), walks.1.max(high));
        }
        assert!((walks.0 - 200.0).abs() < 1.0e-3, "{walks:?}");
        assert!(walks.1 > 411.9 && walks.1 < 412.1, "{walks:?}");
    }

    #[test]
    fn the_kerb_and_the_widths_ease_in_and_out_over_a_ramp() {
        let made = built(&gravel_town_gravel());
        let image = &made.image;
        // The kerb's height at the sidewalk's outer point of each cut along the way in, growing from
        // nothing at x = 200 to the whole at x = 212, never falling.
        let mut kerb_at: Vec<(f64, f64)> = Vec::new();
        for face in image
            .faces
            .iter()
            .filter(|f| is_drawn(f) && Look::of(f).texture == 0x60 && f[0] & 8 != 0)
        {
            for p in image.corners(face) {
                let (x, up, z) = (
                    f64::from(p[0]) / f64::from(UNIT),
                    f64::from(p[1]) / f64::from(UNIT) - f64::from(HEIGHT),
                    f64::from(p[2]) / f64::from(UNIT),
                );
                if z < 0.0 && up > 1.0e-6 && !kerb_at.iter().any(|k| k.0 == x) {
                    kerb_at.push((x, up));
                }
            }
        }
        kerb_at.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rising: Vec<&(f64, f64)> = kerb_at.iter().filter(|k| k.0 < 212.0 - 1.0e-6).collect();
        assert!(rising.len() >= 3, "a ramp of several cuts: {kerb_at:?}");
        assert!(rising.windows(2).all(|w| w[1].1 >= w[0].1 - 1.0e-9));
        assert!(rising[0].1 < 0.1, "starts low: {rising:?}");
        // The half width eases from 4 m to 5 m: the tarmac's edge at the first cut is 4 m out, at
        // x = 212 it is 5 m.
        let edge = |x: f64| {
            image
                .faces
                .iter()
                .filter(|f| is_drawn(f) && Look::of(f).texture == 0x45)
                .flat_map(|f| image.corners(f))
                .filter(|p| (f64::from(p[0]) / f64::from(UNIT) - x).abs() < 1.0e-3)
                .map(|p| (f64::from(p[2]) / f64::from(UNIT)).abs())
                .fold(0.0, f64::max)
        };
        assert!((edge(200.0) - 4.0).abs() < 1.0e-3, "{}", edge(200.0));
        assert!((edge(212.0) - 5.0).abs() < 1.0e-3, "{}", edge(212.0));
        assert!((edge(300.0) - 5.0).abs() < 1.0e-3);
    }

    #[test]
    fn a_line_with_a_section_is_a_course_the_game_runs_and_the_road_has_no_gap_in_it() {
        let l = gravel_town_gravel();
        let made = built(&l);
        let file = made.image.pack();
        assert_eq!(course_problem(&file), None);
        let again = CourseImage::parse(&file).unwrap();
        let all: Vec<u32> = (0..again.faces.len() as u32).collect();
        let open = super::super::gaps::gaps(&again, (300.0, 0.0), 400.0, &all);
        // Only the ground's outer edge and the run-up's and run-out's ends are open: nothing within
        // the road, the kerbs, the sidewalks and the verges.
        let inside: Vec<_> = open
            .iter()
            .filter(|g| {
                (g.from[2].abs() < 9.0 && g.to[2].abs() < 9.0)
                    && g.from[0] > 0.0
                    && g.from[0] < 600.0
            })
            .collect();
        assert!(inside.is_empty(), "{inside:?}");
        // The route's markers stand on faces that exist and are the road.
        let chain = route(&again, CHAIN);
        assert_eq!(chain.len(), RUN_UP + made.span + RUN_OUT + 1);
        for &n in &chain {
            let under = dword(&again.faces[n as usize], super::super::new_stage::NAMED) as usize;
            let look = Look::of(&again.faces[under]);
            assert!(matches!(look.texture, 0x44 | 0x45), "{look:?}");
        }
    }

    #[test]
    fn a_road_with_one_sidewalk_has_it_on_that_side_only() {
        use super::super::road_sections::Sides;
        for (sides, side) in [(Sides::Right, 1.0), (Sides::Left, -1.0)] {
            let mut l = line(&[(0, 0), (200, 0), (400, 0), (600, 0)]);
            let mut section = town();
            section.sidewalks.sides = sides;
            l.points[1].section = Some(section);
            let made = built(&l);
            let cut = cut_at(&made.image, 300.0, 0);
            assert_eq!(cut.len(), 10, "{cut:?}");
            // The sidewalk's outer edge at the kerb's height is on the chosen side of the road.
            let raised = cut
                .iter()
                .filter(|p| p.1 > 0.1)
                .map(|p| p.0)
                .collect::<Vec<_>>();
            assert!(raised.iter().all(|&z| z * side > 0.0), "{raised:?}");
        }
    }

    #[test]
    fn a_section_is_the_lines_looks_where_the_lines_own_settings_say() {
        // A section equal to the line's own settings with no sidewalks makes the road the same as
        // having none, but for the cuts at its start.
        let mut l = line(&[(0, 0), (200, 0), (400, 0)]);
        l.points[1].section = Some(settings().first);
        let with = built(&l);
        let without = built(&line(&[(0, 0), (200, 0), (400, 0)]));
        let drawn = |b: &Built| {
            let mut roads: Vec<[i32; 3]> = b
                .image
                .faces
                .iter()
                .filter(|f| is_drawn(f) && Look::of(f).texture == 0x44)
                .flat_map(|f| b.image.corners(f))
                .collect();
            roads.sort_unstable();
            roads.dedup();
            roads
        };
        assert_eq!(drawn(&with).first(), drawn(&without).first());
        assert!(with.image.faces.len() >= without.image.faces.len());
    }

    #[test]
    fn sections_round_trip_through_the_edit_lists_text() {
        let mut l = gravel_town_gravel();
        l.made_for = Some(l.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&l)).unwrap();
        assert!(text.contains("sidewalks"), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), l);
        // A line with no section of its own writes its first, on its first point, and only that.
        let plain = line(&[(0, 0), (200, 0)]);
        let text = toml::to_string(&super::super::lines::LineText::of(&plain)).unwrap();
        assert_eq!(text.matches("[points.section]").count(), 1, "{text}");
        // Its check number changes with the first section.
        let mut with = plain.clone();
        if let Some(s) = with.section_from_mut(0) {
            *s = town();
        }
        assert_ne!(plain.fingerprint(), with.fingerprint());
        let mut kerbed = with.clone();
        if let Some(s) = kerbed.section_from_mut(0) {
            s.sidewalks.kerb = 160;
        }
        assert_ne!(with.fingerprint(), kerbed.fingerprint());
    }

    /// A straight road with a section at its second point whose road runs through four pictures.
    fn run_line(run: &[u16]) -> Line {
        let mut l = line(&[(0, 0), (200, 0), (400, 0)]);
        let (first, more) = super::super::road_sections::RoadRun::of_textures_run(run);
        l.points[1].section = Some(RoadSection {
            road: section_look(first),
            run: more,
            ..settings().first
        });
        l
    }

    /// The textures of the road's faces from the way `from` on, in order along the road.
    fn road_run_of(made: &Built, from: f64) -> Vec<u16> {
        let mut faces: Vec<(f64, u16)> = faces_of(made, Band::Road)
            .iter()
            .map(|f| {
                let c = made.image.corners(f);
                let x = c.iter().map(|p| f64::from(p[0])).sum::<f64>() / 4.0 / f64::from(UNIT);
                (x, Look::of(f).texture)
            })
            .filter(|&(x, _)| x > from)
            .collect();
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        faces.into_iter().map(|(_, t)| t).collect()
    }

    #[test]
    fn a_roads_run_lays_its_pictures_one_after_another_along_the_road_and_round_again() {
        let run = [0x45, 0x46, 0x47, 0x48];
        let made = built(&run_line(&run));
        assert_eq!(course_problem(&made.image.pack()), None);
        let along = road_run_of(&made, 200.0);
        assert!(along.len() > 12, "{along:?}");
        for (k, t) in along.iter().enumerate() {
            assert_eq!(*t, run[k % 4], "face {k}: {along:?}");
        }
        // Before the section the road has the line's own picture, as it did.
        assert!(road_run_of(&made, -1.0).iter().take(3).all(|&t| t == 0x44));
        // The same line makes the same bytes every time.
        assert_eq!(made.image.pack(), built(&run_line(&run)).image.pack());
    }

    #[test]
    fn a_run_of_one_picture_is_the_road_as_it_was() {
        let one = built(&run_line(&[0x45]));
        let mut plain = line(&[(0, 0), (200, 0), (400, 0)]);
        plain.points[1].section = Some(RoadSection {
            road: section_look(0x45),
            ..settings().first
        });
        assert_eq!(one.image.pack(), built(&plain).image.pack());
    }

    #[test]
    fn a_new_section_starts_its_run_again_from_the_first_picture() {
        let mut l = run_line(&[0x45, 0x46, 0x47]);
        let (first, more) = super::super::road_sections::RoadRun::of_textures_run(&[0x61, 0x62]);
        l.points[2].section = Some(RoadSection {
            road: section_look(first),
            run: more,
            ..settings().first
        });
        let made = built(&l);
        let tail = road_run_of(&made, 400.0 - 1.0e-3);
        // Not the later section's start exactly (the last cut): the faces before it are the first
        // section's, in its order.
        let first_part: Vec<u16> = road_run_of(&made, 200.0)
            .into_iter()
            .take_while(|t| [0x45, 0x46, 0x47].contains(t))
            .collect();
        assert!(first_part.len() > 6, "{first_part:?} {tail:?}");
        for (k, t) in first_part.iter().enumerate() {
            assert_eq!(*t, [0x45, 0x46, 0x47][k % 3]);
        }
    }

    #[test]
    fn faces_picked_along_a_road_give_their_pictures_in_order_and_the_turn_that_meets_end_to_end() {
        use super::super::road_picked::run_of_faces;
        let run = [0x45, 0x46, 0x47, 0x48];
        let made = built(&run_line(&run));
        let mut road: Vec<(f64, u32)> = made
            .bands
            .iter()
            .enumerate()
            .filter(|&(_, &b)| b == Band::Road)
            .map(|(k, _)| {
                let c = made.image.corners(&made.image.faces[k]);
                let x = c.iter().map(|p| f64::from(p[0])).sum::<f64>() / 4.0 / f64::from(UNIT);
                (x, k as u32)
            })
            .filter(|&(x, _)| x > 230.0)
            .collect();
        road.sort_by(|a, b| a.0.total_cmp(&b.0));
        let row: Vec<u32> = road.iter().take(4).map(|&(_, k)| k).collect();
        // Picked in any order, the faces are read along the road, from the end with the smaller x.
        let shuffled = [row[2], row[0], row[3], row[1]];
        let got = run_of_faces(&made.image, &shuffled, &|_| None).unwrap();
        let first = Look::of(&made.image.faces[row[0] as usize]).texture;
        let at = run.iter().position(|&t| t == first).unwrap();
        let wanted: Vec<u16> = (0..4).map(|k| run[(at + k) % 4]).collect();
        assert_eq!(got.textures, wanted);
        assert_eq!(
            got.order,
            Look::of(&made.image.faces[row[0] as usize]).kind & 7
        );
        // With the route's ranks saying the other way, the row is read the other way.
        let reversed = run_of_faces(&made.image, &row, &|f| {
            Some(10 - row.iter().position(|&r| r == f).unwrap())
        })
        .unwrap();
        assert_eq!(
            reversed.textures,
            wanted.iter().rev().copied().collect::<Vec<_>>()
        );
        // Two faces far apart are not one row, and nine are more than a run holds.
        let far = [row[0], road[road.len() - 1].1];
        assert!(
            run_of_faces(&made.image, &far, &|_| None)
                .unwrap_err()
                .0
                .contains("one row")
        );
        let many: Vec<u32> = road.iter().take(9).map(|&(_, k)| k).collect();
        assert!(
            run_of_faces(&made.image, &many, &|_| None)
                .unwrap_err()
                .0
                .contains("at the most")
        );
        assert!(run_of_faces(&made.image, &[], &|_| None).is_err());
    }

    #[test]
    fn a_run_is_kept_in_the_edit_lists_text_and_old_text_without_one_reads_as_before() {
        let mut l = run_line(&[0x45, 0x46, 0x47]);
        l.made_for = Some(l.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&l)).unwrap();
        assert!(text.contains("run = [70, 71]"), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), l);
        let plain = run_line(&[0x45]);
        let text = toml::to_string(&super::super::lines::LineText::of(&plain)).unwrap();
        assert!(!text.contains("run"), "{text}");
        // A run longer than the most is refused, with the reason.
        let long = text.replace(
            "[points.section]",
            "[points.section]\nrun = [1,2,3,4,5,6,7,8]",
        );
        let refused = toml::from_str::<super::super::lines::LineText>(&long);
        assert!(
            refused.is_err_and(|e| e.to_string().contains("8 pictures at the most")),
            "{long}"
        );
        // The run's pictures are all needed: a zero is a problem of the section.
        let mut bad = run_line(&[0x45, 0x46]);
        bad.points[1].section.as_mut().unwrap().run =
            super::super::road_sections::RoadRun::new(&[0]).unwrap();
        assert!(
            build(&bad, &settings())
                .is_err_and(|e| e.0.contains("every picture of the road's run"))
        );
    }

    #[test]
    fn a_section_that_cannot_make_a_road_is_a_problem_of_the_line() {
        let mut l = gravel_town_gravel();
        assert!(l.problem().is_none());
        if let Some(s) = l.points[1].section.as_mut() {
            s.sidewalks.width = 100;
        }
        assert!(
            l.problem().unwrap().contains("point 2"),
            "{:?}",
            l.problem()
        );
    }

    #[test]
    fn a_points_height_and_width_are_told() {
        let l = gravel_town_gravel();
        let first = point_facts(&l, &settings(), 0).unwrap();
        assert_eq!((first.height, first.fixed, first.way), (10.0, false, 0.0));
        assert_eq!(first.cross.half, 4.0);
        // A point that starts a section has the section's measures.
        let town_point = point_facts(&l, &settings(), 1).unwrap();
        assert_eq!(town_point.way, 200.0);
        assert_eq!(town_point.cross.half, 5.0);
        assert!(town_point.cross.sides[0].present);
        assert_eq!(town_point.cross.sides[1].width, 2.0);
        // The road is back to its own after the last section.
        assert_eq!(point_facts(&l, &settings(), 3).unwrap().cross.half, 4.0);
        assert_eq!(point_facts(&l, &settings(), 4), None);
        let mut high = l.clone();
        high.points[2].height = Some(12_500);
        let facts = point_facts(&high, &settings(), 2).unwrap();
        assert_eq!((facts.height, facts.fixed), (12.5, true));
    }

    #[test]
    fn applying_a_road_with_sections_again_keeps_the_hand_work_on_its_ground() {
        use super::super::road_carry::carry_work;
        // The stage as the line made it, with one ground face given another picture by hand.
        let line = gravel_town_gravel();
        let reference = built(&line).image;
        let mut stage = reference.clone();
        let ground = road_looks::strip_look(settings().ground);
        let edited = stage
            .faces
            .iter()
            .position(|f| {
                is_drawn(f) && Look::of(f) == ground && {
                    let c = stage.corners(f);
                    c.iter().all(|p| {
                        let x = f64::from(p[0]) / f64::from(UNIT);
                        (300.0..330.0).contains(&x)
                    })
                }
            })
            .expect("a ground face in the town");
        let changed = Look {
            texture: 0x58,
            ..ground
        };
        changed.put(&mut stage.faces[edited]);
        // The line changed (a higher kerb, wider sidewalks): the new stage keeps the change on
        // the new face under the same place.
        let mut again = line.clone();
        if let Some(s) = again.points[1].section.as_mut() {
            s.sidewalks.kerb = 220;
            s.sidewalks.width = 3000;
        }
        let mut new = built(&again).image;
        let carried = carry_work(&stage, &|_| false, &reference, (ground, ground), &mut new);
        assert!(!carried.unfit, "{carried:?}");
        assert!(carried.looks >= 1, "{carried:?}");
        assert!(carried.unplaced.is_empty(), "{carried:?}");
        let kept = new
            .faces
            .iter()
            .filter(|f| is_drawn(f) && Look::of(f).texture == 0x58)
            .count();
        assert!(kept >= 1);
    }

    #[test]
    fn a_road_with_sections_is_made_the_same_bytes_every_time() {
        let a = built(&gravel_town_gravel()).image.pack();
        assert_eq!(a, built(&gravel_town_gravel()).image.pack());
    }

    /// The length and the check number of the hills' packed course.
    const GOLDEN_HILLS: (usize, u64) = (108724, 3_774_616_998_001_665_127);

    #[test]
    fn what_a_road_was_made_from_is_kept_in_the_edit_lists_text() {
        let mut l = hills();
        l.made_for = Some(l.fingerprint());
        let Spec::Road(road) = l.spec else {
            unreachable!()
        };
        l.built_from = Some(super::super::lines::RoadMade {
            points: l.points.clone(),
            road,
        });
        let text = toml::to_string(&super::super::lines::LineText::of(&l)).unwrap();
        assert!(text.contains("built_from"), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), l);
        // A list with no heights opens as it is.
        let mut old = l.clone();
        old.built_from = None;
        let text = toml::to_string(&super::super::lines::LineText::of(&old)).unwrap();
        assert!(!text.contains("built_from"));
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), old);
    }

    /// The check number of some bytes (FNV-1a, 64 bits).
    fn fnv64(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    #[test]
    fn main_roads_are_made_the_same_bytes() {
        // (course, map, faces, banded faces) of the main roads laid alone. (All were taken again
        // when the replay cameras came to be laid by the road kit's rule: the courses and their
        // face counts hold the cameras.)
        type Made = (u64, u64, usize, usize);
        let golden: [(&str, Line, Made); 4] = [
            (
                "s",
                s_bend(),
                (0x73b5_d172_45c9_09cd, 0x81ff_60ac_746f_296d, 1165, 889),
            ),
            // (The hairpin's ground has 16 faces more since the holes between its legs and in its
            // bend's eye are closed.)
            (
                "hairpin",
                hairpin(),
                (0x66f1_b2bc_67f4_7a5b, 0xcb8d_d4b1_60ce_a2a0, 546, 436),
            ),
            (
                "hills",
                hills(),
                (0x3462_2229_310a_6467, 0x17ab_d5c6_fd2f_c7ec, 1342, 1115),
            ),
            (
                "town",
                gravel_town_gravel(),
                (0x79b4_2e8a_325a_484e, 0x1d14_de3a_24ac_4108, 988, 793),
            ),
        ];
        for (name, l, want) in golden {
            let b = built(&l);
            let got = (
                fnv64(&b.image.pack()),
                fnv64(&b.map),
                b.image.faces.len(),
                b.bands.len(),
            );
            assert_eq!(got, want, "the {name} road's bytes changed");
        }
    }

    // ---- fords ----

    const WATER: u16 = 0x70;

    fn water_ford() -> super::super::road_ford::Ford {
        super::super::road_ford::Ford {
            water: Look {
                kind: 4,
                texture: WATER,
                ..Look::default()
            },
            ..super::super::road_ford::Ford::default()
        }
    }

    /// A straight level road along x with a ford at x = 300.
    fn forded() -> Line {
        let mut l = line(&[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)]);
        l.points[2].ford = Some(water_ford());
        l
    }

    fn forded_road() -> Road {
        settings()
    }

    fn faces_of(made: &Built, band: Band) -> Vec<FaceBytes> {
        made.bands
            .iter()
            .enumerate()
            .filter(|&(_, &b)| b == band)
            .map(|(k, _)| made.image.faces[k])
            .collect()
    }

    #[test]
    fn the_verge_and_ground_have_their_pictures_edge_on_the_roads_side() {
        // Verge faces: turn 0 on the side whose road edge is corners 2 and 3 (after the road's band),
        // turn 2 on the other; ground faces turn 0 on both, so the ground is one look.
        let mut road = settings();
        road.first.road.kind = 0x25;
        road.first.verge.kind = 0x31;
        road.ground.kind = 0x32;
        let made = build(&s_bend(), &road).unwrap_or_else(|e| panic!("{e}"));
        let verge: Vec<u8> = faces_of(&made, Band::Verge)
            .iter()
            .map(|f| Look::of(f).kind & 7)
            .collect();
        assert!(verge.contains(&0) && verge.contains(&2));
        assert!(verge.iter().all(|o| [0, 2].contains(o)));
        for face in faces_of(&made, Band::Ground) {
            let look = Look::of(&face);
            assert_eq!((look.texture, look.kind), (0x57, 0x30));
        }
    }

    #[test]
    fn the_kerbs_picture_stands_upright_as_port_sodericks_kerb_faces_do() {
        // Port Soderick's kerb faces (picture 542's kerb kind) have order 0 with the kerb's top at
        // corners 0 and 1 and its foot at 2 and 3 (measured on faces 29611 to 29615 of stage 21).
        // The road line lays the kerb the same way on the side where corners 2 and 3 are the road's
        // (order 0) and mirrored on the other (order 2), whatever the kind the look was given.
        let made = built(&town_with(road_over::DEFAULT_KERB_ANGLE, false));
        let (mut upright, mut mirrored) = (0, 0);
        for face in faces_of(&made, Band::Kerb) {
            let heights = corner_heights(&made.image, &face);
            // The ramps at the ends of the town have triangles: only the quads are looked at.
            if heights.len() != 4 {
                continue;
            }
            let order = Look::of(&face).kind & 7;
            let (top, foot) = match order {
                0 => (&heights[0..2], &heights[2..4]),
                2 => (&heights[2..4], &heights[0..2]),
                other => panic!("a kerb face has order {other}"),
            };
            assert!(
                top.iter().all(|t| foot.iter().all(|f| t >= f)),
                "{heights:?}"
            );
            if order == 0 {
                upright += 1;
            } else {
                mirrored += 1;
            }
        }
        assert!(upright > 0 && mirrored > 0);
        // A turn of the kerb's picture changes the order: across turns it a quarter.
        let mut section = town();
        section.turns.kerb = road_looks::PictureTurn::Across;
        let mut l = line(&[(0, 0), (200, 0), (400, 0), (600, 0)]);
        l.points[1].section = Some(section);
        let turned = built(&l);
        assert!(
            faces_of(&turned, Band::Kerb)
                .iter()
                .any(|f| ![0, 2].contains(&(Look::of(f).kind & 7)))
        );
    }

    fn corner_heights(image: &CourseImage, face: &FaceBytes) -> Vec<f64> {
        image
            .corners(face)
            .iter()
            .map(|p| f64::from(p[1]) / f64::from(UNIT) - f64::from(HEIGHT))
            .collect()
    }

    #[test]
    fn a_ford_dips_the_bed_and_lays_flat_water_at_the_level_over_the_road_and_the_banks() {
        let made = build(&forded(), &forded_road()).unwrap_or_else(|e| panic!("{e}"));
        let file = made.image.pack();
        assert_eq!(course_problem(&file), None);
        let water = faces_of(&made, Band::Water);
        assert!(!water.is_empty());
        for face in &water {
            // Flat at the level of the road (0), with no picture of its own and the water's over
            // it, shown whole, not driven on.
            for h in corner_heights(&made.image, face) {
                assert!(h.abs() < 1.0e-3, "{h}");
            }
            assert_eq!(super::super::look::Look::of(face).texture, 0);
            assert_eq!(super::super::look::Look::of(face).second_texture, WATER);
            assert_eq!(super::super::over::opacity_of(face)[0], 0xFF);
            assert_eq!(face[2] as u16 & 0x80, 0x80);
            assert_eq!(face[2] as u16 & 0x1000, 0, "the water is not a wet face");
            // Shaded as the game's water is: lit in full it shows as plain white.
            assert_eq!(super::super::look::lights_of(face), [0x50; 4]);
        }
        // The water covers the road's width and the verge's and the bank's: 4 + 4 + 3 m each side.
        let (low, high) = water
            .iter()
            .flat_map(|f| made.image.corners(f))
            .map(|p| f64::from(p[2]) / f64::from(UNIT))
            .fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        assert!(
            (high - 11.0).abs() < 0.05 && (low + 11.0).abs() < 0.05,
            "{low} {high}"
        );
        // And along the road: the bottom's 8 m and a ramp of 8 m each side, about.
        let (from, to) = water
            .iter()
            .flat_map(|f| made.image.corners(f))
            .map(|p| f64::from(p[0]) / f64::from(UNIT))
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        assert!(to - from > 14.0 && to - from < 25.0, "{from} {to}");
        assert!(((from + to) / 2.0 - 300.0).abs() < 0.5);
        // The deepest bed is 0.8 m under the water; the road away from the ford is as it was.
        let deepest = faces_of(&made, Band::Road)
            .iter()
            .flat_map(|f| corner_heights(&made.image, f))
            .fold(0.0f64, f64::min);
        assert!((deepest + 0.8).abs() < 1.0e-3, "{deepest}");
        let plain = build(
            &line(&[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)]),
            &settings(),
        )
        .unwrap();
        // Away from the ford the road's edges and the ground's far edges are the plain road's.
        let far = |image: &CourseImage| -> Vec<[i32; 3]> {
            let mut points: Vec<[i32; 3]> = image
                .points
                .iter()
                .copied()
                .filter(|p| {
                    let x = f64::from(p[0]) / f64::from(UNIT);
                    let z = (f64::from(p[2]) / f64::from(UNIT)).abs();
                    x < 270.0 && ((3.9..4.1).contains(&z) || z > 39.0)
                })
                .collect();
            points.sort_unstable();
            points
        };
        assert!(far(&made.image).len() > 20);
        assert_eq!(far(&made.image), far(&plain.image));
    }

    #[test]
    fn the_faces_under_the_water_are_wet_and_no_others() {
        let made = build(&forded(), &forded_road()).unwrap();
        let wet = |f: &FaceBytes| u16::from_le_bytes([f[2], f[3]]) & 0x1000 != 0;
        let mut under = 0;
        for (k, band) in made.bands.iter().enumerate() {
            let face = &made.image.faces[k];
            let low = corner_heights(&made.image, face)
                .into_iter()
                .fold(f64::MAX, f64::min);
            match band {
                Band::Road => {
                    assert_eq!(wet(face), low < -0.01 || wet(face), "road {k}");
                    if low < -0.02 {
                        assert!(wet(face), "a road face under the water is wet");
                        under += 1;
                    }
                    // A wet face is dimly lit as the game's fords' beds are; the others are not.
                    let lit = super::super::look::lights_of(face);
                    assert_eq!(wet(face), lit == [road_ford::BED_LIGHT; 4], "road {k}");
                }
                Band::Water => assert!(!wet(face)),
                _ => {}
            }
        }
        assert!(under > 4, "{under}");
        // Far from the ford nothing is wet.
        for (k, face) in made.image.faces.iter().enumerate().take(made.bands.len()) {
            let x = made
                .image
                .corners(face)
                .iter()
                .map(|p| f64::from(p[0]) / f64::from(UNIT))
                .fold(0.0f64, f64::max);
            if x < 270.0 || x > 330.0 {
                assert!(!wet(&made.image.faces[k]), "face {k} at {x}");
            }
        }
    }

    #[test]
    fn the_bank_rises_from_the_verge_to_the_waters_level_and_the_ground_beyond_is_the_same() {
        let made = build(&forded(), &forded_road()).unwrap();
        let plain = build(
            &line(&[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)]),
            &settings(),
        )
        .unwrap();
        // At the middle of the ford the verge's edge is 0.8 m under the water, the bank's top 3 m
        // beyond it is at the water's level, and the ground's far edge is the ground's own.
        let at = |image: &CourseImage, x: f64| -> Vec<(f64, f64)> {
            let mut v: Vec<(f64, f64)> = image
                .points
                .iter()
                .map(|p| {
                    let m = p.map(|v| f64::from(v) / f64::from(UNIT));
                    (m[0], m[2], m[1] - f64::from(HEIGHT))
                })
                .filter(|m| (m.0 - x).abs() < 0.01)
                .map(|m| (m.1, m.2))
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.dedup();
            v
        };
        let cut = at(&made.image, 296.0);
        let verge_edge = cut.iter().find(|p| (p.0 - 8.0).abs() < 0.01).unwrap();
        assert!((verge_edge.1 + 0.8).abs() < 1.0e-3, "{verge_edge:?}");
        let top = cut.iter().find(|p| (p.0 - 11.0).abs() < 0.01).unwrap();
        assert!(top.1.abs() < 1.0e-3, "{top:?}");
        let far_edge = |cut: &[(f64, f64)]| *cut.last().unwrap();
        assert_eq!(far_edge(&cut), far_edge(&at(&plain.image, 296.0)));
    }

    #[test]
    fn a_ford_is_a_course_the_game_can_run_and_the_route_runs_through_the_bed() {
        let made = build(&forded(), &forded_road()).unwrap();
        let file = made.image.pack();
        assert_eq!(course_problem(&file), None);
        let again = CourseImage::parse(&file).unwrap();
        let chain = route(&again, CHAIN);
        let lows: Vec<f64> = chain
            .iter()
            .map(|&n| metres(&again, dword(&again.faces[n as usize], 4))[1] - f64::from(HEIGHT))
            .collect();
        let deepest = lows.iter().copied().fold(0.0f64, f64::min);
        assert!(deepest < -0.5, "{deepest}");
        assert!(lows[0].abs() < 1.0e-9 && lows[lows.len() - 1].abs() < 1.0e-9);
    }

    #[test]
    fn a_ford_round_trips_through_the_edit_lists_text_and_a_line_with_no_ford_writes_none() {
        let mut l = forded();
        l.made_for = Some(l.fingerprint());
        let text = toml::to_string(&super::super::lines::LineText::of(&l)).unwrap();
        assert!(text.contains("ford"), "{text}");
        let back: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(back.into_line(0..0).unwrap(), l);
        let plain = line(&[(0, 0), (200, 0)]);
        let text = toml::to_string(&super::super::lines::LineText::of(&plain)).unwrap();
        assert!(!text.contains("ford"), "{text}");
        // The line's check number tells when the ford changes.
        let mut deeper = l.clone();
        deeper.points[2].ford.as_mut().unwrap().depth = 900;
        assert_ne!(l.fingerprint(), deeper.fingerprint());
        let mut none = l.clone();
        none.points[2].ford = None;
        assert_ne!(l.fingerprint(), none.fingerprint());
    }

    #[test]
    fn a_wide_ford_has_water_side_by_side_none_wider_than_a_face_may_be() {
        let mut road = settings();
        road.first.half_width = 10_000;
        road.first.verge_width = 10_000;
        let mut l = line(&[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)]);
        l.points[2].ford = Some(water_ford());
        if let Spec::Road(r) = &mut l.spec {
            *r = road;
        }
        let made = build(&l, &road).unwrap_or_else(|e| panic!("{e}"));
        let water = faces_of(&made, Band::Water);
        assert!(water.len() > 2);
        for face in &water {
            let zs: Vec<f64> = made
                .image
                .corners(face)
                .iter()
                .map(|p| f64::from(p[2]) / f64::from(UNIT))
                .collect();
            let span = zs.iter().copied().fold(f64::MIN, f64::max)
                - zs.iter().copied().fold(f64::MAX, f64::min);
            assert!(span <= 24.0 + 1.0e-6, "{span}");
        }
    }

    #[test]
    fn applying_a_road_with_a_ford_again_keeps_the_hand_work_and_the_same_line_the_same_bytes() {
        use super::super::road_carry::carry_work;
        let line = forded();
        assert_eq!(
            build(&line, &settings()).unwrap().image.pack(),
            build(&line, &settings()).unwrap().image.pack()
        );
        let reference = built(&line).image;
        let mut stage = reference.clone();
        let ground = road_looks::strip_look(settings().ground);
        // A ground face beside the ford given another picture by hand.
        let edited = stage
            .faces
            .iter()
            .position(|f| {
                is_drawn(f) && Look::of(f) == ground && {
                    let c = stage.corners(f);
                    c.iter().all(|p| {
                        let x = f64::from(p[0]) / f64::from(UNIT);
                        (360.0..420.0).contains(&x)
                    })
                }
            })
            .expect("a ground face past the ford");
        Look {
            texture: 0x58,
            ..ground
        }
        .put(&mut stage.faces[edited]);
        // The ford made deeper and longer: the new stage keeps the change.
        let mut again = line.clone();
        let ford = again.points[2].ford.as_mut().unwrap();
        ford.depth = 1000;
        ford.bottom = 12_000;
        let mut new = built(&again).image;
        let carried = carry_work(&stage, &|_| false, &reference, (ground, ground), &mut new);
        assert!(!carried.unfit, "{carried:?}");
        assert!(carried.unplaced.is_empty(), "{carried:?}");
        assert!(carried.looks >= 1, "{carried:?}");
    }

    fn refusal(l: &Line) -> String {
        match build(l, &settings()) {
            Ok(_) => String::new(),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn a_ford_that_does_not_fit_is_built_and_warned_of_with_its_reason() {
        // Too near the road's end: its bottom and ramps need 12 m each side.
        let mut near_end = forded();
        near_end.points[2].ford = None;
        near_end.points[1].ford = Some(water_ford());
        near_end.points[1].x = 5_000;
        let made = build(&near_end, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "ford near the end");
        let warnings = told(&made, "needs");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        assert!(warnings[0].message.contains("point 2"));
        // The place is the ford's point.
        assert_eq!(warnings[0].place.line, Some(1));
        let (a, b) = warnings[0].place.between;
        assert!(a <= 1 && b >= 1, "{:?}", warnings[0].place);
        assert_eq!(warnings[0].place.at[0], 5_000);
        // Too deep.
        let mut deep = forded();
        deep.points[2].ford.as_mut().unwrap().depth = 5000;
        assert!(deep.problem().unwrap().contains("too deep"));
        // No water picture.
        let mut dry = forded();
        dry.points[2].ford.as_mut().unwrap().water.texture = 0;
        assert!(dry.problem().unwrap().contains("water's picture"));
        // On a hill: the road is not level under the water.
        let mut hill = line(&[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)]);
        hill.points[0].height = Some(0);
        hill.points[4].height = Some(30_000);
        hill.points[2].ford = Some(water_ford());
        let made = build(&hill, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "ford on a hill");
        let warnings = told(&made, "too steep or uneven");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        let at = warnings[0].place.at[0];
        assert!((240_000..=360_000).contains(&at), "{at}");
        // Two fords too near each other.
        let mut two = forded();
        two.points[3].ford = Some(water_ford());
        two.points[3].x = 310_000;
        let made = build(&two, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "two fords");
        let warnings = told(&made, "too near each other");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        assert!((290_000..=330_000).contains(&warnings[0].place.at[0]));
        // With a sidewalk beside it: a refusal still (the sidewalk would run into the water).
        let mut walk = forded();
        walk.points[0].section = Some(town());
        assert!(refusal(&walk).contains("sidewalk"), "{}", refusal(&walk));
    }

    #[test]
    fn a_ford_on_a_junction_is_built_and_warned_of_at_the_junction() {
        let mut main = forded();
        main.points[2].x = 300_000;
        let mut side = line(&[(300, -150), (300, -30), (300, 0)]);
        if let Spec::Road(r) = &mut side.spec {
            r.main = false;
        }
        side.id = 2;
        let mut secondary = settings();
        secondary.main = false;
        let made = build_stage(&[(&main, settings()), (&side, secondary)])
            .unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "ford on a junction");
        let warnings = told(&made, "ford");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        assert!(warnings[0].message.contains("junction"));
        assert_eq!(warnings[0].place.line, Some(1));
        assert!((285_000..=315_000).contains(&warnings[0].place.at[0]));
    }

    #[test]
    fn a_ford_on_a_road_with_hills_follows_them_and_is_level_where_the_water_is() {
        // A road that climbs a hill before the ford and falls after it, level at the ford itself.
        let mut l = line(&[
            (0, 0),
            (100, 0),
            (200, 0),
            (300, 0),
            (400, 0),
            (500, 0),
            (600, 0),
        ]);
        for (n, h) in [(1, 6000), (2, 0), (3, 0), (4, 0), (5, 6000), (6, 0)] {
            l.points[n].height = Some(h);
        }
        l.points[3].ford = Some(water_ford());
        let made = build(&l, &settings()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(course_problem(&made.image.pack()), None);
        let water = faces_of(&made, Band::Water);
        assert!(!water.is_empty());
        let level = corner_heights(&made.image, &water[0])[0];
        for face in &water {
            for h in corner_heights(&made.image, face) {
                assert!((h - level).abs() < 1.0e-3);
            }
        }
    }

    /// The faces of a road built, as the faces the overlap and gap finders are given.
    fn road_faces(made: &Built) -> Vec<u32> {
        (0..made.bands.len() as u32).collect()
    }

    /// The overlaps among the road's faces.
    fn doubled(made: &Built) -> Vec<super::super::overlaps::Overlap> {
        super::super::overlaps::overlaps(&made.image, (0.0, 0.0), 1.0e6, &road_faces(made))
    }

    /// The overlaps of the road's faces other than ground on ground (the grounds of roads that
    /// come near one another reach across each other, as the one road's own ground does where it
    /// bends: the same ground twice).
    fn solid_overlaps(made: &Built) -> Vec<super::super::overlaps::Overlap> {
        doubled(made)
            .into_iter()
            .filter(|o| {
                !(matches!(made.bands[o.lower as usize], Band::Ground)
                    && matches!(made.bands[o.upper as usize], Band::Ground))
            })
            .collect()
    }

    /// The gaps along the road's faces that are nearer than `far` metres to its centre line (the
    /// ground's outer edge is open by its nature).
    fn gaps_near_the_road(made: &Built, l: &Line, far: f64) -> Vec<super::super::gaps::Gap> {
        gaps_near_the_road_touching(made, l, far, super::super::gaps::TOUCHING)
    }

    /// The gaps near a road, a neighbour within `touch` metres of a face's edge taken as touching it.
    fn gaps_near_the_road_touching(
        made: &Built,
        l: &Line,
        far: f64,
        touch: f64,
    ) -> Vec<super::super::gaps::Gap> {
        let rules = super::super::gaps::Rules {
            touch,
            ..Default::default()
        };
        let centre = lines_path(l);
        let near = |p: [f64; 3]| {
            centre
                .windows(2)
                .map(|w| dist([p[0], p[2]], segment_nearest([p[0], p[2]], w[0], w[1])))
                .fold(f64::MAX, f64::min)
        };
        super::super::gaps::gaps_with(&made.image, (0.0, 0.0), 1.0e6, &road_faces(made), rules)
            .into_iter()
            .filter(|g| near(g.from) < far || near(g.to) < far)
            .collect()
    }

    fn lines_path(l: &Line) -> Vec<V2> {
        super::super::lines::curve(&l.points)
    }

    /// Six points: a straight run east, then a corner of `turn` degrees at the fifth and a leg on;
    /// the corner has `radius` metres if given.
    fn corner(turn: f64, radius: Option<f64>) -> Line {
        let mut l = line(&[(0, 0), (40, 0), (80, 0), (120, 0), (160, 0)]);
        let a = turn.to_radians();
        l.points.push(LinePoint::new(
            160_000 + (80_000.0 * portable::cos(a)).round() as i32,
            (80_000.0 * portable::sin(a)).round() as i32,
        ));
        l.points[4].radius = radius.map(|r| (r * 1000.0).ceil() as i32);
        l
    }

    /// A section as wide as a road gets: 10 m of road, 10 m of verge, sidewalks and 48 m of ground.
    fn widest() -> RoadSection {
        let mut section = town();
        section.half_width = 10_000;
        section.verge_width = 10_000;
        section.sidewalks.width = 8000;
        section.ground_right = 48_000;
        section.ground_left = 48_000;
        section
    }

    #[test]
    fn the_zone_of_a_bend_follows_the_widest_section_round_it() {
        let mut l = corner(120.0, Some(10.0));
        let plain = Centre::of(&l.points).unwrap();
        let [arc] = plain.arcs.as_slice() else {
            panic!("one bend")
        };
        let run = |a: &Arc| a.zone.1 - a.to;
        l.points[0].section = Some(widest());
        let mut wide = Centre::of(&l.points).unwrap();
        // The zone is the usual one until the sections are looked at, then it is the widest's.
        assert_eq!(wide.arcs[0].zone, arc.zone);
        let sections = Along::new(&settings(), &section_ways(&l.points, &wide));
        wide.widen_zones(&sections);
        assert!(
            run(&wide.arcs[0]) > run(arc) + 10.0,
            "{:?} {:?}",
            wide.arcs[0].zone,
            arc.zone
        );
        // A road of the usual widths keeps its zone.
        let mut usual = Centre::of(&l.points).unwrap();
        l.points[0].section = Some(town());
        usual.widen_zones(&Along::new(&settings(), &section_ways(&l.points, &usual)));
        assert_eq!(usual.arcs[0].zone, arc.zone);
    }

    #[test]
    fn a_bend_on_a_road_wider_than_the_zone_is_clean_ground() {
        // 10 m of road, 10 m of verge, 8 m of sidewalk and 36 m of ground: 64 m from the centre.
        for turn in [60.0, 90.0] {
            let mut l = corner(turn, Some(25.0));
            let mut section = widest();
            section.ground_right = 36_000;
            section.ground_left = 36_000;
            l.points[0].section = Some(section);
            let made = built(&l);
            assert_eq!(doubled(&made), vec![], "turn {turn}: faces on faces");
        }
    }

    #[test]
    fn a_bend_with_a_radius_is_clean_ground_for_any_turn() {
        for turn in [90.0, 100.0, 120.0, 150.0] {
            let l = corner(turn, Some(10.0));
            let made = built(&l);
            assert_eq!(doubled(&made), vec![], "turn {turn}: faces on faces");
            assert_eq!(
                gaps_near_the_road(&made, &l, 30.0),
                vec![],
                "turn {turn}: gaps"
            );
        }
        let l = corner(100.0, Some(30.0));
        let made = built(&l);
        assert_eq!(doubled(&made), vec![]);
        assert_eq!(gaps_near_the_road(&made, &l, 30.0), vec![]);
    }

    #[test]
    fn a_bend_of_least_radius_and_a_hairpin_have_no_doubled_faces() {
        let least = least_radius(&settings());
        let l = corner(100.0, Some(least));
        assert_eq!(doubled(&built(&l)), vec![]);
        // (A hairpin has no room for the ground between its legs at the least radius: twice it.)
        let least = 2.0 * least;
        let l = hairpin();
        // (A hairpin made by the spline leaves a small hole in the ground at the bend's centre.)
        assert_eq!(doubled(&built(&l)), vec![]);
        // A bend of 170 degrees round the least radius, the legs 30 m apart at the far end.
        let mut u = line(&[(0, 0), (150, 0), (2, 26)]);
        u.points[1].radius = Some((least * 1000.0).ceil() as i32);
        let made = built(&u);
        assert_eq!(doubled(&made), vec![]);
        assert_eq!(gaps_near_the_road(&made, &u, 30.0), vec![]);
    }

    #[test]
    fn a_radius_below_the_least_is_built_and_warned_of_with_the_least_stated() {
        let l = corner(100.0, Some(4.5));
        let made = build(&l, &settings()).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "radius below the least");
        let warnings = told(&made, "the bend's radius");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        let why = &warnings[0].message;
        assert!(why.contains("point 5") && why.contains("5.0"), "{why}");
        // The place is the point itself.
        assert_eq!(warnings[0].place.between, (4, 4));
        assert_eq!(warnings[0].place.line, Some(1));
    }

    #[test]
    fn legs_too_short_for_the_arc_are_refused() {
        let l = corner(100.0, Some(60.0));
        let why = build(&l, &settings()).unwrap_err().0;
        assert!(why.contains("point 5") && why.contains("straight"), "{why}");
    }

    #[test]
    fn the_arc_is_tangent_to_its_legs_and_the_point_is_on_it() {
        let l = corner(100.0, Some(10.0));
        let poly = lines_path(&l);
        // The straight leg runs along z = 0 up to the arc's start (160 - 10 tan 50 degrees).
        let reach = 10.0 * portable::tan(50.0f64.to_radians());
        assert!(
            poly.iter()
                .any(|p| (p[0] - (160.0 - reach)).abs() < 1e-3 && p[1].abs() < 1e-3)
        );
        assert!(
            poly.iter()
                .all(|p| p[1].abs() < 1e-9 || p[0] > 160.0 - reach - 1e-6 || p[1] > 10.0)
        );
        let centre = Centre::of(&l.points).unwrap();
        let at = centre.along[*centre.point_vertex.get(4).unwrap()];
        let arc = centre.arcs[0];
        assert!(arc.from < at && at < arc.to);
        assert!((arc.to - arc.from - 10.0 * 100.0f64.to_radians()).abs() < 0.05);
    }

    /// A point with a bend radius is not a vertex of the centre line (the arc stands for it): its
    /// height is at the middle of the arc, and the heights of the points after it are kept.
    #[test]
    fn a_height_on_a_rounded_point_and_the_heights_after_it_are_kept() {
        let mut l = corner(100.0, Some(10.0));
        l.points[4].height = Some(14_000);
        l.points[5].height = Some(18_000);
        let centre = Centre::of(&l.points).unwrap();
        let profile = profile_of(&l.points, &centre, road_height::Ends::Flat).unwrap();
        let ways = point_ways(&l.points, &centre);
        assert!((profile.at(ways[0]) - f64::from(HEIGHT)).abs() < 1e-9);
        assert!(
            (profile.at(ways[4]) - 14.0).abs() < 1e-9,
            "the rounded point"
        );
        assert!(
            (profile.at(ways[5]) - 18.0).abs() < 1e-9,
            "the point after it"
        );
        // The same is told of the point (the Lines panel's facts).
        let facts = point_facts(&l, &settings(), 4).unwrap();
        assert!((facts.height - 14.0).abs() < 1e-9, "{}", facts.height);
    }

    /// The heights the editor shows for a road line's points before it is applied are the heights
    /// the build gives the road there, the points that fix none included.
    #[test]
    fn the_worked_out_heights_are_the_ones_the_build_gives() {
        let mut l = line(&[(0, 0), (100, 0), (200, 0), (300, 0), (400, 0), (500, 0)]);
        l.points[1].height = Some(14_000);
        l.points[4].height = Some(16_000);
        let shown = worked(&l).unwrap();
        assert_eq!(shown.heights.len(), 6);
        assert!((shown.heights[1] - 14.0).abs() < 1e-9);
        assert!((shown.heights[4] - 16.0).abs() < 1e-9);
        // The points between follow the slope: strictly between the two fixed heights.
        for k in [2, 3] {
            assert!(shown.heights[k] > 14.0 && shown.heights[k] < 16.0, "{k}");
        }
        assert!(shown.heights[2] < shown.heights[3]);
        let made = build(&l, &settings()).unwrap_or_else(|e| panic!("{e}"));
        // Every corner of the built road between the first and the last point is at the height the
        // worked-out curve has at its place.
        let on_curve = |x: f64| {
            let k = shown
                .curve
                .partition_point(|c| c.0[0] <= x)
                .clamp(1, shown.curve.len() - 1);
            let (a, b) = (shown.curve[k - 1], shown.curve[k]);
            a.1 + (b.1 - a.1) * (x - a.0[0]) / (b.0[0] - a.0[0])
        };
        let mut checked = 0;
        for (f, _) in made
            .bands
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == Band::Road)
        {
            for c in made.image.corners(&made.image.faces[f]) {
                let x = f64::from(c[0]) / f64::from(UNIT);
                if !(0.0..=500.0).contains(&x) {
                    continue;
                }
                let built = f64::from(c[1]) / f64::from(UNIT);
                assert!((built - on_curve(x)).abs() < 0.02, "x {x}: {built}");
                checked += 1;
            }
        }
        assert!(checked > 100, "{checked}");
        // The curve runs through the same heights, and is sampled at least every WORKED_STEP.
        assert!(shown.curve.windows(2).all(|w| {
            // The road runs along x.
            w[1].0[0] - w[0].0[0] <= WORKED_STEP + 1e-9
        }));
        let at = |x: f64| {
            shown
                .curve
                .iter()
                .find(|c| (c.0[0] - x).abs() < 1e-6)
                .unwrap()
                .1
        };
        assert!((at(100.0) - 14.0).abs() < 1e-9);
        assert!((at(200.0) - shown.heights[2]).abs() < 1e-9);
    }

    /// The owner's street: the main road runs east along `corner`'s legs and turns `turn` degrees at
    /// point 5 with `radius`; a side road starts at point 5 and goes straight on east for 60 m.
    fn street(turn: f64, radius: f64) -> (Line, Line) {
        let main = corner(turn, Some(radius));
        let mut side = line(&[(160, 0), (220, 0)]);
        side.id = 2;
        let mut road = settings();
        road.main = false;
        side.spec = Spec::Road(road);
        (main, side)
    }

    #[test]
    fn a_side_road_at_a_street_corner_is_laid_on_the_bends_arc_without_doubled_faces() {
        for (turn, radius) in [(100.0, 6.0), (120.0, 6.0), (100.0, 10.0), (90.0, 5.0)] {
            let (main, side) = street(turn, radius);
            let mut road = settings();
            road.main = false;
            let made = build_stage(&[(&main, settings()), (&side, road)])
                .unwrap_or_else(|e| panic!("turn {turn} radius {radius}: {e}"));
            assert_eq!(doubled(&made), vec![], "turn {turn} radius {radius}");
        }
        let (main, side) = street(100.0, 4.5);
        let mut road = settings();
        road.main = false;
        let made =
            build_stage(&[(&main, settings()), (&side, road)]).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "street corner radius 4.5");
        let why = &told(&made, "the bend's radius")[0].message;
        assert!(why.contains("5.0") && why.contains("half width"), "{why}");
    }

    /// The owner's T: the main road comes east along `corner`'s legs and turns `turn` degrees at
    /// point 5, a square corner; with `side` a secondary road of 60 m starts there leaving at
    /// `leave` degrees (0 straight on east, the main road's own turn runs it back along its second
    /// leg: `turn + 180`).
    fn square_t(turn: f64, kerb: i32, side: Option<f64>) -> Vec<(Line, Road)> {
        square_t_with(turn, kerb, kerb, side)
    }

    /// `square_t` with the kerb radius of the main road's corner and the side road's mouth apart.
    fn square_t_with(turn: f64, kerb: i32, mouth: i32, side: Option<f64>) -> Vec<(Line, Road)> {
        let mut main = corner(turn, None);
        main.points[4].corner = Some(kerb);
        let mut out = vec![(main, settings())];
        if let Some(leave) = side {
            let a = leave.to_radians();
            let mut arm = line(&[(160, 0)]);
            arm.points.push(LinePoint::new(
                160_000 + (60_000.0 * portable::cos(a)).round() as i32,
                (60_000.0 * portable::sin(a)).round() as i32,
            ));
            arm.id = 2;
            arm.points[0].corner = Some(mouth);
            let mut road = settings();
            road.main = false;
            arm.spec = Spec::Road(road);
            out.push((arm, road));
        }
        out
    }

    /// The warnings of a build whose words hold `with`.
    fn told<'a>(made: &'a Built, with: &str) -> Vec<&'a Warning> {
        made.warnings
            .iter()
            .filter(|w| w.message.contains(with))
            .collect()
    }

    /// A build the game can load, with nothing in it a number cannot hold.
    fn loads(made: &Built, what: &str) {
        assert_eq!(course_problem(&made.image.pack()), None, "{what}");
    }

    fn stage_of(roads: &[(Line, Road)]) -> Result<Built, EditError> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage(&refs)
    }

    #[test]
    fn the_inside_of_a_square_corner_is_rounded_by_its_kerb_radius() {
        for turn in [90.0, 60.0, 120.0] {
            for kerb in [1.0, 3.0, 8.0] {
                let roads = square_t(turn, (kerb * 1000.0) as i32, None);
                let made =
                    stage_of(&roads).unwrap_or_else(|e| panic!("turn {turn} kerb {kerb}: {e}"));
                assert_eq!(
                    doubled(&made),
                    vec![],
                    "turn {turn} kerb {kerb}: faces on faces"
                );
                assert_eq!(
                    gaps_near_the_road(&made, &roads[0].0, 20.0),
                    vec![],
                    "turn {turn} kerb {kerb}: gaps"
                );
                // The nearest the road's inside edge comes to the corner is the arc's middle: a kerb
                // radius from the arc's centre.
                let a = turn.to_radians();
                let half = f64::from(settings().first.half_width) / MM;
                let (tin, tout) = ([1.0, 0.0], [portable::cos(a), portable::sin(a)]);
                let bisector = unit([tin[0] + tout[0], tin[1] + tout[1]]);
                let inward = [-bisector[1], bisector[0]];
                let middle = (half + kerb) / portable::cos(a / 2.0) - kerb;
                let at = [160.0 + inward[0] * middle, inward[1] * middle];
                let on_road = (0..made.image.points.len() as u32).any(|p| {
                    dist(at, [metres(&made.image, p)[0], metres(&made.image, p)[2]]) < 0.01
                });
                assert!(
                    on_road,
                    "turn {turn} kerb {kerb}: no point at the arc's middle {at:?}"
                );
            }
        }
    }

    /// A straight main road east along y = 0 with side roads of 60 m leaving its middle point
    /// (160, 0) at the given headings, each with a kerb radius `mouth` metres at its mouth.
    fn crossroads(leaving: &[f64], mouth: i32) -> Vec<(Line, Road)> {
        let main = line(&[
            (0, 0),
            (40, 0),
            (80, 0),
            (120, 0),
            (160, 0),
            (200, 0),
            (240, 0),
            (280, 0),
            (320, 0),
        ]);
        let mut out = vec![(main, settings())];
        for (k, &leave) in leaving.iter().enumerate() {
            let a = leave.to_radians();
            let mut arm = line(&[(160, 0)]);
            arm.points.push(LinePoint::new(
                160_000 + (60_000.0 * portable::cos(a)).round() as i32,
                (60_000.0 * portable::sin(a)).round() as i32,
            ));
            arm.id = 2 + k as u32;
            arm.points[0].corner = Some(mouth);
            let mut road = settings();
            road.main = false;
            arm.spec = Spec::Road(road);
            out.push((arm, road));
        }
        out
    }

    /// The crossroads' main road with a side road of 120 m drawn as one line across it at (160, 0),
    /// running at `heading` degrees, its first point's kerb radius `mouth` (in millimetres).
    fn crossing(heading: f64, mouth: i32) -> Vec<(Line, Road)> {
        let mut out = crossroads(&[], 0);
        let a = heading.to_radians();
        let at = |d: f64| {
            LinePoint::new(
                160_000 + (d * portable::cos(a)).round() as i32,
                (d * portable::sin(a)).round() as i32,
            )
        };
        let mut across = line(&[(160, 0)]);
        across.points = vec![at(-60_000.0), at(0.0), at(60_000.0)];
        across.id = 2;
        across.points[0].corner = Some(mouth);
        let mut road = settings();
        road.main = false;
        across.spec = Spec::Road(road);
        out.push((across, road));
        out
    }

    /// The faces within `reach` metres of (160, 0) of the bands given that are thinner than
    /// `least` (the height of the face over its longest side) and larger than `area` square metres.
    fn thin_faces_near_the_junction(
        made: &Built,
        reach: f64,
        bands: &[Band],
        least: f64,
        area: f64,
    ) -> Vec<(usize, f64)> {
        let unit = f64::from(UNIT);
        let mut out = Vec::new();
        for (k, band) in made.bands.iter().enumerate() {
            if !bands.contains(band) {
                continue;
            }
            let pts = made.image.corners(&made.image.faces[k]);
            let v: Vec<[f64; 2]> = pts
                .iter()
                .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                .collect();
            if v.iter().any(|p| dist(*p, [160.0, 0.0]) > reach) {
                continue;
            }
            let ring: Vec<[f64; 2]> = if v.len() == 4 {
                vec![v[0], v[1], v[3], v[2]]
            } else {
                v
            };
            let n = ring.len();
            let twice: f64 = (0..n)
                .map(|i| ring[i][0] * ring[(i + 1) % n][1] - ring[(i + 1) % n][0] * ring[i][1])
                .sum::<f64>()
                .abs();
            let longest = (0..n)
                .flat_map(|i| (0..n).map(move |j| (i, j)))
                .map(|(i, j)| dist(ring[i], ring[j]))
                .fold(0.0, f64::max);
            let shape = twice / (longest * longest);
            if twice / 2.0 > area && shape < least {
                out.push((k, shape));
            }
        }
        out
    }

    #[test]
    fn a_crossroads_is_laid_clean_with_square_corners_at_any_angle() {
        let mut problems: Vec<String> = Vec::new();
        for leaving in [
            vec![90.0, 270.0],
            vec![60.0, 240.0],
            vec![90.0, 240.0],
            vec![60.0, 270.0],
        ] {
            for mouth in [0, 3000] {
                let roads = crossroads(&leaving, mouth);
                let case = format!("leaving {leaving:?} mouth {mouth}");
                let made = match stage_of(&roads) {
                    Ok(made) => made,
                    Err(e) => {
                        problems.push(format!("{case}: {e}"));
                        continue;
                    }
                };
                for k in faces_facing_down(&made).iter().take(3) {
                    problems.push(format!("{case}: face {k} faces down"));
                }
                // The ground is as wide as it was (a full ground width of the junction is covered).
                let reach = if leaving[0] == 90.0 && leaving.len() == 2 {
                    34.0
                } else {
                    22.0
                };
                for h in holes_round_the_junction(&made, reach, 0.7).iter().take(3) {
                    problems.push(format!("{case}: hole at {h:?}"));
                }
                for o in doubled(&made).iter().take(3) {
                    problems.push(format!("{case}: faces over faces at {:?}", o.at));
                }
                let gaps: Vec<_> = gaps_near_the_road(&made, &roads[0].0, 20.0)
                    .into_iter()
                    .filter(|g| {
                        made.bands.get(g.face as usize).is_some_and(|b| {
                            matches!(b, Band::Road | Band::Kerb | Band::Sidewalk | Band::Verge)
                        })
                    })
                    .collect();
                if !gaps.is_empty() {
                    problems.push(format!("{case}: {} gaps", gaps.len()));
                }
                assert_eq!(course_problem(&made.image.pack()), None, "{case}");
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_road_drawn_across_another_is_laid_as_a_clean_crossroads() {
        let mut problems: Vec<String> = Vec::new();
        for (heading, mouth) in [(90.0, 0), (90.0, 3000), (60.0, 3000), (120.0, 0)] {
            let roads = crossing(heading, mouth);
            let case = format!("heading {heading} mouth {mouth}");
            let made = match stage_of(&roads) {
                Ok(made) => made,
                Err(e) => {
                    problems.push(format!("{case}: {e}"));
                    continue;
                }
            };
            for k in faces_facing_down(&made).iter().take(3) {
                problems.push(format!("{case}: face {k} faces down"));
            }
            // The ground is as wide as it was: a full ground width of the junction is covered.
            let reach = if heading == 90.0 { 34.0 } else { 22.0 };
            for h in holes_round_the_junction(&made, reach, 0.7).iter().take(3) {
                problems.push(format!("{case}: hole at {h:?}"));
            }
            for o in doubled(&made).iter().take(3) {
                problems.push(format!("{case}: faces over faces at {:?}", o.at));
            }
            let thin =
                thin_faces_near_the_junction(&made, 15.0, &[Band::Road, Band::Verge], 0.02, 0.5);
            if !thin.is_empty() {
                problems.push(format!("{case}: thin faces {thin:?}"));
            }
            let gaps: Vec<_> = gaps_near_the_road(&made, &roads[0].0, 20.0)
                .into_iter()
                .filter(|g| {
                    made.bands.get(g.face as usize).is_some_and(|b| {
                        matches!(b, Band::Road | Band::Kerb | Band::Sidewalk | Band::Verge)
                    })
                })
                .collect();
            if !gaps.is_empty() {
                problems.push(format!("{case}: {} gaps", gaps.len()));
            }
            assert_eq!(course_problem(&made.image.pack()), None, "{case}");
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_crossing_too_sharp_is_refused_naming_the_roads() {
        let why = stage_of(&crossing(30.0, 0)).unwrap_err().0;
        assert!(
            why.contains("Secondary road line 2") && why.contains("30 degrees"),
            "{why}"
        );
    }

    #[test]
    fn a_road_that_bends_inside_a_crossing_is_made_straight_there() {
        let mut roads = crossing(90.0, 0);
        roads[1].0.points = vec![
            LinePoint::new(160_000, -90_000),
            LinePoint::new(160_000, -40_000),
            LinePoint::new(160_000, 0),
            LinePoint::new(164_000, 40_000),
            LinePoint::new(180_000, 90_000),
        ];
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(doubled(&made), vec![]);
        let gaps: Vec<_> = gaps_near_the_road(&made, &roads[1].0, 9.0)
            .into_iter()
            .filter(|g| dist([g.from[0], g.from[2]], [160.0, 0.0]) < 40.0)
            .collect();
        assert_eq!(gaps, vec![]);
    }

    #[test]
    fn a_bend_too_near_a_crossing_is_refused_naming_the_point_and_the_metres() {
        let mut roads = crossing(90.0, 0);
        roads[1].0.points = vec![
            LinePoint::new(160_000, -90_000),
            LinePoint::new(160_000, 0),
            LinePoint::new(163_000, 6_000),
            LinePoint::new(180_000, 40_000),
        ];
        let why = stage_of(&roads).unwrap_err().0;
        assert!(
            why.contains("Secondary road line 2")
                && why.contains("point 3 is 6 m from it")
                && why.contains("m further away"),
            "{why}"
        );
    }

    #[test]
    fn a_hubs_verge_and_ground_pictures_lie_along_the_road_edge_they_border_and_follow_the_turn() {
        use super::road_looks::PictureTurn;
        let world = |mut roads: Vec<(Line, Road)>, turn: PictureTurn| {
            for (_, road) in &mut roads {
                road.first.turns.verge = turn;
                road.first.turns.ground = turn;
            }
            roads
        };
        let sets: Vec<(&str, Vec<(Line, Road)>)> = vec![
            ("T 90", crossroads(&[270.0], 3000)),
            ("T 60", crossroads(&[240.0], 3000)),
            ("cross 90", crossroads(&[90.0, 270.0], 3000)),
            ("cross 60", crossroads(&[60.0, 240.0], 3000)),
            ("corner", square_t_with(90.0, 3000, 3000, Some(270.0))),
        ];
        for (case, roads) in sets {
            for (turn, along) in [(PictureTurn::Along, true), (PictureTurn::Across, false)] {
                let made =
                    stage_of(&world(roads.clone(), turn)).unwrap_or_else(|e| panic!("{case}: {e}"));
                let faces = road_junction::picture_cosines(&made);
                assert!(faces.len() > 10, "{case}: {} faces checked", faces.len());
                // A face in the corner of two road edges lies right to one of them at least.
                let wrong: Vec<&Vec<f64>> = faces
                    .iter()
                    .filter(|f| f.iter().all(|c| if along { *c < 0.7 } else { *c > 0.7 }))
                    .collect();
                assert!(
                    wrong.len() * 10 <= faces.len(),
                    "{case} {turn:?}: {} of {} faces",
                    wrong.len(),
                    faces.len()
                );
            }
        }
    }

    #[test]
    fn a_junction_in_a_stretch_of_a_section_follows_its_picture_turn() {
        use super::road_looks::PictureTurn;
        let mut roads = crossroads(&[270.0], 3000);
        let along = stage_of(&roads).unwrap();
        // The main road's first section sets the verge across: the stretch has the junction.
        let mut section = roads[0].1.first;
        section.turns.verge = PictureTurn::Across;
        roads[0].0.points[0].section = Some(section);
        let across = stage_of(&roads).unwrap();
        let verge_orders = |b: &Built| -> Vec<u8> {
            b.bands
                .iter()
                .enumerate()
                .filter(|&(n, &band)| band == Band::Verge && is_drawn(&b.image.faces[n]))
                .map(|(n, _)| Look::of(&b.image.faces[n]).kind & 7)
                .collect()
        };
        assert_ne!(verge_orders(&along), verge_orders(&across));
    }

    #[test]
    fn a_stretch_set_across_turns_a_straight_roads_verge_and_ground_faces() {
        use super::road_looks::PictureTurn;
        let mut l = line(&[(0, 0), (100, 0), (200, 0), (300, 0)]);
        let mut section = settings().first;
        section.turns.verge = PictureTurn::Across;
        section.turns.ground = PictureTurn::AlongMirrored;
        l.points[1].section = Some(section);
        // From the second point on the turn holds; the first stretch has none.
        let mut plain = settings();
        let orders = |b: &Built, band: Band, from: f64, to: f64| -> Vec<u8> {
            b.bands
                .iter()
                .enumerate()
                .filter(|&(n, &x)| x == band && is_drawn(&b.image.faces[n]))
                .filter(|&(n, _)| {
                    let xs: Vec<f64> = b
                        .image
                        .corners(&b.image.faces[n])
                        .iter()
                        .map(|p| f64::from(p[0]) / f64::from(UNIT))
                        .collect();
                    xs.iter().all(|x| *x >= from && *x <= to)
                })
                .map(|(n, _)| Look::of(&b.image.faces[n]).kind & 7)
                .collect()
        };
        let made = build(&l, &plain).unwrap();
        let first = orders(&made, Band::Verge, 0.0, 90.0);
        let second = orders(&made, Band::Verge, 110.0, 290.0);
        assert!(!first.is_empty() && !second.is_empty());
        // The strips on the two sides lie with orders 0 and 2 along; across turns each a quarter.
        assert!(first.iter().all(|o| *o == 0 || *o == 2), "{first:?}");
        assert!(second.iter().all(|o| *o != 0 && *o != 2), "{second:?}");
        let ground_first = orders(&made, Band::Ground, 0.0, 90.0);
        let ground_second = orders(&made, Band::Ground, 110.0, 290.0);
        assert!(ground_first.iter().all(|o| *o == 0), "{ground_first:?}");
        assert!(ground_second.iter().all(|o| *o == 1), "{ground_second:?}");
        // The default is what the line alone made.
        plain.first.turns = Default::default();
        let alone = build(&line(&[(0, 0), (100, 0), (200, 0), (300, 0)]), &plain).unwrap();
        assert!(
            orders(&alone, Band::Verge, 0.0, 300.0)
                .iter()
                .all(|o| *o == 0 || *o == 2)
        );
    }

    #[test]
    fn a_side_road_from_a_square_corner_point_on_a_straight_road_is_a_hub_or_a_fork() {
        // The owner's layout: the main road's point has the square corner flag on a straight
        // stretch and a side road starts there and leaves slantwise.
        for leave in [90.0, 60.0, 45.0, 41.0, 35.0, 30.0] {
            let mut roads = crossroads(&[leave], 0);
            roads[0].0.points[4].corner = Some(0);
            // (Under 40 degrees the side road forks off the road instead of meeting it as a T.)
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("leaving {leave}: {e}"));
            let doubled = doubled(&made);
            if leave >= 40.0 {
                assert_eq!(doubled, vec![], "leaving {leave}");
            } else {
                // (A fork's claims may leave a sliver of one face over another's: under half a
                // square metre.)
                let area: f64 = doubled.iter().map(|o| o.area).sum();
                assert!(area < 0.5, "leaving {leave}: {doubled:?}");
            }
        }
    }

    /// The owner's stage's main road (points in millimetres) with a side road that starts
    /// `gap` metres from its sharp point 8 and runs in line with the leg 8 -> 9 reversed.
    fn owners_t(
        corner: Option<i32>,
        arm_from: (i32, i32),
        more: &[(i32, i32)],
    ) -> Vec<(Line, Road)> {
        let mut main = Line::new(1, Spec::Road(settings()));
        main.points = [
            (93_700, 387_772),
            (60_355, 462_078),
            (42_726, 532_286),
            (-37_070, 575_896),
            (-301_492, 531_220),
            (-455_392, 436_949),
            (-609_788, 359_999),
            (-671_329, 314_865),
            (-622_159, 272_409),
            (-566_241, 125_436),
        ]
        .iter()
        .map(|&(x, z)| LinePoint::new(x, z))
        .collect();
        main.points[7].corner = corner;
        let mut arm = Line::new(2, Spec::Road(settings()));
        arm.points = std::iter::once(arm_from)
            .chain([(-720_650, 353_157)])
            .chain(more.iter().copied())
            .map(|(x, z)| LinePoint::new(x, z))
            .collect();
        let mut road = settings();
        road.main = false;
        arm.spec = Spec::Road(road);
        vec![(main, settings()), (arm, road)]
    }

    #[test]
    fn a_side_road_at_the_owners_sharp_square_corner_is_a_t_exactly_on_the_point_or_off_it() {
        for (case, from) in [
            ("on the point", (-671_329, 314_865)),
            ("0.8 m off", (-672_140, 314_967)),
            ("0.9 m off the other way", (-670_600, 315_300)),
        ] {
            let roads = owners_t(Some(3000), from, &[]);
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{case}: {e}"));
            assert_eq!(near_the_owners_corner(&made), vec![], "{case}");
        }
    }

    /// The faces on faces within 30 m of the owner's corner (the main road's own curve further on
    /// has some ground of its own on ground, which is not the junction's).
    fn near_the_owners_corner(made: &Built) -> Vec<super::super::overlaps::Overlap> {
        doubled(made)
            .into_iter()
            .filter(|o| dist([o.at[0], o.at[2]], [-671.329, 314.865]) < 30.0)
            .collect()
    }

    #[test]
    fn a_side_road_at_the_owners_corner_in_line_with_the_other_leg_is_a_t_too() {
        // The side road in line with the leg 7 -> 8 reversed: the stem is the leg 8 -> 9.
        let mut roads = owners_t(Some(3000), (-672_140, 314_967), &[]);
        roads[1].0.points[1] = LinePoint::new(-671_329 - 61_541, 314_865 - 45_134);
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(near_the_owners_corner(&made), vec![]);
    }

    #[test]
    fn a_side_road_in_line_with_a_leg_of_a_turn_without_a_square_corner_offers_one() {
        // A main road that turns 8 degrees at its fifth point (a smooth bend, which the side road
        // meets at half that), and a side road that starts half a metre from the point and runs
        // in line with the second leg, reversed.
        let mut roads = vec![(corner(8.0, None), settings())];
        let mut arm = line(&[]);
        arm.id = 2;
        let a = 8.0_f64.to_radians();
        arm.points = vec![
            LinePoint::new(160_400, -300),
            LinePoint::new(
                160_400 - (50_000.0 * portable::cos(a)).round() as i32,
                -300 - (50_000.0 * portable::sin(a)).round() as i32,
            ),
        ];
        let mut road = settings();
        road.main = false;
        arm.spec = Spec::Road(road);
        roads.push((arm, road));
        let why = stage_of(&roads).unwrap_err().0;
        assert!(
            why.contains("degrees")
                && why.contains("point 5")
                && why.contains("square junction corner"),
            "{why}"
        );
    }

    #[test]
    fn a_junctions_road_and_verge_are_made_of_well_shaped_faces() {
        // No road or verge face of the junction (within 15 m of it) is a thin sliver of any size,
        // for a T (the owner's, at 90 and 60 degrees) and a crossroads.
        let mut sets: Vec<(String, Vec<(Line, Road)>)> = Vec::new();
        for leave in [270.0, 240.0] {
            sets.push((format!("T {leave}"), crossroads(&[leave], 3000)));
        }
        sets.push(("cross 90".into(), crossroads(&[90.0, 270.0], 3000)));
        sets.push(("cross 60".into(), crossroads(&[60.0, 240.0], 3000)));
        sets.push((
            "corner".into(),
            square_t_with(90.0, 3000, 3000, Some(270.0)),
        ));
        for (case, roads) in sets {
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{case}: {e}"));
            let thin =
                thin_faces_near_the_junction(&made, 15.0, &[Band::Road, Band::Verge], 0.02, 0.5);
            assert!(thin.is_empty(), "{case}: {thin:?}");
            // The junction is a bounded number of faces, not a fan of long ones.
            let near = (0..made.bands.len())
                .filter(|&k| {
                    let unit = f64::from(UNIT);
                    made.image.corners(&made.image.faces[k]).iter().all(|p| {
                        dist(
                            [f64::from(p[0]) / unit, f64::from(p[2]) / unit],
                            [160.0, 0.0],
                        ) < 30.0
                    })
                })
                .count();
            assert!(near < 400, "{case}: {near} faces within 30 m");
        }
    }

    #[test]
    fn a_side_road_that_bends_at_a_square_corner_is_made_straight_there() {
        let mut main = line(&[
            (-60, 10),
            (60, 10),
            (180, 10),
            (300, 10),
            (300, 110),
            (300, 200),
        ]);
        main.points[3].corner = Some(1500);
        let mut arm = line(&[(300, 10), (330, -52), (360, -104), (400, -173)]);
        arm.id = 2;
        arm.points[0].corner = Some(3000);
        let mut road = settings();
        road.main = false;
        arm.spec = Spec::Road(road);
        let roads = [(main, settings()), (arm, road)];
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(doubled(&made), vec![]);
    }

    /// The owner's road: a gentle curve into a square corner of `kerb` mm, a turn to the left of
    /// about 90 degrees with a slight bend `after` metres on.
    fn curve_into_a_square_corner(kerb: i32, after: i32) -> Vec<(Line, Road)> {
        let mut main = line(&[(0, 60), (50, 25), (100, 6), (160, 0)]);
        main.points.push(LinePoint::new(163_000, after * 1000));
        main.points
            .push(LinePoint::new(150_000, (after + 50) * 1000));
        main.points
            .push(LinePoint::new(140_000, (after + 110) * 1000));
        main.points[3].corner = Some(kerb);
        vec![(main, settings())]
    }

    #[test]
    fn a_curve_into_a_square_corner_is_made_straight_by_the_corner() {
        for (kerb, after) in [(0, 45), (0, 25), (3000, 45), (0, 60)] {
            let roads = curve_into_a_square_corner(kerb, after);
            let made =
                stage_of(&roads).unwrap_or_else(|e| panic!("kerb {kerb} bend {after} m on: {e}"));
            assert_eq!(doubled(&made), vec![], "kerb {kerb} after {after}");
            assert_eq!(
                gaps_near_the_road(&made, &roads[0].0, 12.0),
                vec![],
                "kerb {kerb} after {after}"
            );
        }
    }

    #[test]
    fn a_bend_too_near_a_square_corner_is_refused_naming_the_point_and_the_metres() {
        let why = stage_of(&curve_into_a_square_corner(0, 9)).unwrap_err().0;
        assert!(
            why.contains("Road line 1")
                && why.contains("point 5 is 9 m from it")
                && why.contains("m further away"),
            "{why}"
        );
        // The least it names is real: a point that far from the corner is laid.
        let least = least_named(&why);
        stage_of(&curve_into_a_square_corner(0, least.ceil() as i32 + 1))
            .unwrap_or_else(|e| panic!("the least {least} m named: {}", e.0));
    }

    /// The least distance from the junction a refusal asks for ("move it at least N m"), in metres.
    fn least_named(why: &str) -> f64 {
        why.split("at least ")
            .nth(1)
            .and_then(|t| t.split(" m").next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("no least distance in: {why}"))
    }

    /// The owner's side road: it leaves at an angle, turns a square corner of 3 m kerb 50 m on and
    /// has its next point `near` mm from the corner, the road going on south with a slight bend.
    fn angled_road_with_a_corner(near: i32) -> Vec<(Line, Road)> {
        let mut road = line(&[]);
        road.points = [
            (-306_032, 518_309),
            (-256_890, 510_963),
            (-256_890, 510_963 - near),
            (-256_890 + 30_000, 510_963 - near - 80_000),
            (-256_890 + 60_000, 510_963 - near - 160_000),
        ]
        .iter()
        .map(|&(x, z)| LinePoint::new(x, z))
        .collect();
        road.points[1].corner = Some(3000);
        vec![(road, settings())]
    }

    #[test]
    fn a_point_near_a_square_corner_is_bent_through_or_refused_with_the_real_minimum() {
        // The owner's case (a point 14.7 m on) and nearer ones down to the least the junction's
        // straight run and a blend need.
        for near in [40_000, 20_000, 14_666, 13_500] {
            let made = stage_of(&angled_road_with_a_corner(near))
                .unwrap_or_else(|e| panic!("near {near}: {}", e.0));
            assert_eq!(solid_overlaps(&made), vec![], "near {near}");
        }
        for near in [12_000, 6_000] {
            let why = stage_of(&angled_road_with_a_corner(near)).unwrap_err().0;
            assert!(
                why.contains("Road line 1") && why.contains("point 3"),
                "{why}"
            );
            // The least it names is real: a point that far from the corner is laid.
            let least = least_named(&why);
            assert!(
                (12.0..15.0).contains(&least),
                "the least is {least} m: {why}"
            );
            let near = ((least + 0.3) * 1000.0).ceil() as i32;
            stage_of(&angled_road_with_a_corner(near))
                .unwrap_or_else(|e| panic!("the least {least} m named, {near} mm: {}", e.0));
        }
    }

    /// The junctions of every kind the hub lays, by name: all have their centre at (160, 0).
    fn junction_kinds() -> Vec<(&'static str, Vec<(Line, Road)>)> {
        vec![
            ("corner_sharp", square_t(90.0, 0, None)),
            ("corner_kerb", square_t(90.0, 3000, None)),
            ("corner_curved", curve_into_a_square_corner(0, 45)),
            ("corner_curved_kerb", curve_into_a_square_corner(3000, 25)),
            ("t_90", crossroads(&[270.0], 3000)),
            ("t_90_sharp", crossroads(&[270.0], 0)),
            ("t_60", crossroads(&[240.0], 3000)),
            ("t_curved", t_with_a_curved_side_road()),
            ("cross_90", crossroads(&[90.0, 270.0], 3000)),
            ("cross_90_sharp", crossroads(&[90.0, 270.0], 0)),
            ("cross_60", crossroads(&[60.0, 240.0], 3000)),
            ("cross_120", crossroads(&[120.0, 300.0], 3000)),
            ("cross_curved", crossing_of_a_curved_road()),
            ("owner", square_t_with(-90.0, 1500, 3000, Some(60.0))),
        ]
    }

    /// The least angle a corner of a junction's face may have, in degrees.
    const LEAST_FACE_ANGLE: f64 = 12.0;
    /// The most a corner of a junction's quad may open, in degrees (wider is two faces in a line).
    const MOST_QUAD_ANGLE: f64 = 168.0;
    /// The most a junction's face may be long for its width: its longest side squared over its
    /// area (twice the area for a triangle), so a square is 1.
    const MOST_FACE_ASPECT: f64 = 8.0;
    /// The least area of a junction's face, in square metres.
    const LEAST_FACE_AREA: f64 = 0.1;
    /// The least share of a junction's faces that are quads, as the game's own stages are mostly.
    const LEAST_QUAD_SHARE: f64 = 0.6;
    /// How far from a junction's centre its faces are measured, in metres.
    const QUALITY_REACH: f64 = 45.0;

    /// What the faces of a junction are like: how many, how many of them quads, and the worst of
    /// each measure with the faces that break a limit.
    #[derive(Debug, Default)]
    struct MeshQuality {
        faces: usize,
        quads: usize,
        least_angle: f64,
        most_aspect: f64,
        least_area: f64,
        problems: Vec<String>,
    }

    /// The measures of the faces whose middle is within `QUALITY_REACH` of `centre`.
    fn mesh_quality(made: &Built, centre: [f64; 2]) -> MeshQuality {
        let unit = f64::from(UNIT);
        let mut q = MeshQuality {
            least_angle: 180.0,
            least_area: f64::MAX,
            ..MeshQuality::default()
        };
        for (k, band) in made.bands.iter().enumerate() {
            let corners = made.image.corners(&made.image.faces[k]);
            let v: Vec<[f64; 2]> = corners
                .iter()
                .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                .collect();
            let ring: Vec<[f64; 2]> = if v.len() == 4 {
                vec![v[0], v[1], v[3], v[2]]
            } else {
                v
            };
            let n = ring.len();
            let middle = [
                ring.iter().map(|p| p[0]).sum::<f64>() / n as f64,
                ring.iter().map(|p| p[1]).sum::<f64>() / n as f64,
            ];
            if dist(middle, centre) > QUALITY_REACH {
                continue;
            }
            let area = (0..n)
                .map(|i| ring[i][0] * ring[(i + 1) % n][1] - ring[(i + 1) % n][0] * ring[i][1])
                .sum::<f64>()
                .abs()
                / 2.0;
            let longest = (0..n)
                .map(|i| dist(ring[i], ring[(i + 1) % n]))
                .fold(0.0, f64::max);
            let aspect = longest * longest / if n == 3 { 2.0 * area } else { area };
            let (mut least, mut most) = (180.0f64, 0.0f64);
            for i in 0..n {
                let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
                let (u, w) = ([a[0] - b[0], a[1] - b[1]], [c[0] - b[0], c[1] - b[1]]);
                let angle =
                    portable::atan2((u[0] * w[1] - u[1] * w[0]).abs(), u[0] * w[0] + u[1] * w[1])
                        .to_degrees();
                least = least.min(angle);
                most = most.max(angle);
            }
            q.faces += 1;
            q.quads += usize::from(n == 4);
            q.least_angle = q.least_angle.min(least);
            q.most_aspect = q.most_aspect.max(aspect);
            q.least_area = q.least_area.min(area);
            let mut why: Vec<String> = Vec::new();
            if least < LEAST_FACE_ANGLE {
                why.push(format!("angle {least:.1}"));
            }
            if n == 4 && most > MOST_QUAD_ANGLE {
                why.push(format!("quad corner {most:.1}"));
            }
            if aspect > MOST_FACE_ASPECT {
                why.push(format!("aspect {aspect:.1}"));
            }
            if area < LEAST_FACE_AREA {
                why.push(format!("area {area:.3}"));
            }
            if !why.is_empty() {
                q.problems.push(format!(
                    "{band:?} face at {:.1}, {:.1}: {}",
                    middle[0],
                    middle[1],
                    why.join(", ")
                ));
            }
        }
        q
    }

    #[test]
    fn every_kind_of_junction_is_made_of_well_shaped_faces() {
        let mut problems: Vec<String> = Vec::new();
        for (name, roads) in junction_kinds() {
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{name}: {e}"));
            let q = mesh_quality(&made, [160.0, 0.0]);
            let share = q.quads as f64 / q.faces.max(1) as f64;
            println!(
                "{name}: {} faces, {:.0}% quads, least angle {:.1}, most aspect {:.1}, least area {:.2}, {} bad",
                q.faces,
                share * 100.0,
                q.least_angle,
                q.most_aspect,
                q.least_area,
                q.problems.len()
            );
            if share < LEAST_QUAD_SHARE {
                problems.push(format!(
                    "{name}: only {:.0}% of the faces are quads",
                    share * 100.0
                ));
            }
            problems.extend(q.problems.iter().take(6).map(|p| format!("{name}: {p}")));
            if q.problems.len() > 6 {
                problems.push(format!("{name}: ... {} in all", q.problems.len()));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// `roads` with the road and the verge of its second road given other pictures and the road
    /// the half width `half` (in millimetres).
    fn with_another_look(mut roads: Vec<(Line, Road)>, half: i32) -> Vec<(Line, Road)> {
        let (arm, road) = &mut roads[1];
        road.first.road.texture = 0x45;
        road.first.verge.texture = 0x51;
        road.first.half_width = half;
        arm.spec = Spec::Road(*road);
        roads
    }

    /// The pictures of the faces (of three or four corners) over the place (x, z).
    fn pictures_over(made: &Built, x: f64, z: f64) -> Vec<u16> {
        let unit = f64::from(UNIT);
        made.image
            .faces
            .iter()
            .filter(|f| is_drawn(f))
            .filter(|f| {
                let c: Vec<[f64; 2]> = made
                    .image
                    .corners(f)
                    .iter()
                    .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                    .collect();
                let ring: Vec<[f64; 2]> = if c.len() == 4 {
                    vec![c[0], c[1], c[3], c[2]]
                } else {
                    c
                };
                let n = ring.len();
                let sides: Vec<f64> = (0..n)
                    .map(|k| {
                        let (a, b) = (ring[k], ring[(k + 1) % n]);
                        (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0])
                    })
                    .collect();
                sides.iter().all(|s| *s > 1e-9) || sides.iter().all(|s| *s < -1e-9)
            })
            .map(|f| Look::of(f).texture)
            .collect()
    }

    #[test]
    fn a_junctions_road_has_the_look_most_of_the_road_round_it_has() {
        // A T: two legs of the main road and one of the side road, so the main road's look.
        let made = stage_of(&with_another_look(crossroads(&[270.0], 3000), 4000)).unwrap();
        assert_eq!(pictures_over(&made, 160.5, 0.5), vec![0x44], "T");
        // The verge of each leg has its own road's look, the side road's along the side road.
        assert_eq!(
            pictures_over(&made, 145.0, -6.0),
            vec![0x50],
            "T, main verge"
        );
        assert_eq!(
            pictures_over(&made, 154.0, -20.0),
            vec![0x51],
            "T, side verge"
        );
        // A crossing of two roads as wide as each other: the road that goes on, the main road's.
        let made = stage_of(&with_another_look(crossing(90.0, 0), 4000)).unwrap();
        assert_eq!(pictures_over(&made, 160.5, 0.5), vec![0x44], "crossing");
        // A wider road across: its look, as most of the road round the junction is its.
        let made = stage_of(&with_another_look(crossing(90.0, 0), 5000)).unwrap();
        assert_eq!(
            pictures_over(&made, 160.5, 0.5),
            vec![0x45],
            "wide crossing"
        );
    }

    /// Writes the faces of every kind of junction as top views (SVG: the whole junction and its
    /// middle from near) into the folder the variable `FJ1_SHOTS` names; a test run without it
    /// does nothing.
    #[test]
    fn top_views_of_the_junctions() {
        let Ok(dir) = std::env::var("FJ1_SHOTS") else {
            return;
        };
        // A shot: its name, the roads and the part of the ground it shows (least x, z, most x, z).
        type Shot = (String, Vec<(Line, Road)>, [f64; 4]);
        let mut cases: Vec<Shot> = Vec::new();
        for (name, roads) in junction_kinds() {
            cases.push((name.to_string(), roads.clone(), [100.0, -60.0, 220.0, 60.0]));
            cases.push((format!("{name}_near"), roads, [138.0, -22.0, 182.0, 22.0]));
        }
        for (name, roads, view) in cases {
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{name}: {e}"));
            let (w, h) = (view[2] - view[0], view[3] - view[1]);
            let mut svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {w} {h}' width='1200' height='{}'><rect x='{}' y='{}' width='{w}' height='{h}' fill='#223'/>",
                view[0],
                view[1],
                (1200.0 * h / w) as i32,
                view[0],
                view[1]
            );
            for (k, band) in made.bands.iter().enumerate() {
                let colour = match band {
                    Band::Road => "#888",
                    Band::Verge => "#a96",
                    _ => "#4a5",
                };
                let corners = made.image.corners(&made.image.faces[k]);
                let order: Vec<usize> = if corners.len() == 4 {
                    vec![0, 1, 3, 2]
                } else {
                    (0..corners.len()).collect()
                };
                let pts: Vec<String> = order
                    .iter()
                    .map(|&i| &corners[i])
                    .map(|p| {
                        let u = f64::from(UNIT);
                        format!("{},{}", f64::from(p[0]) / u, f64::from(p[2]) / u)
                    })
                    .collect();
                svg.push_str(&format!(
                    "<polygon points='{}' fill='{colour}' fill-opacity='0.8' stroke='#000' stroke-width='{}'/>",
                    pts.join(" "),
                    w / 1500.0
                ));
            }
            svg.push_str("</svg>");
            std::fs::write(format!("{dir}/{name}.svg"), svg).unwrap();
        }
    }

    /// A T: the straight main road with a side road that curves away from it.
    fn t_with_a_curved_side_road() -> Vec<(Line, Road)> {
        let mut roads = crossroads(&[90.0], 3000);
        roads[1].0.points = vec![
            LinePoint::new(160_000, 0),
            LinePoint::new(163_000, 25_000),
            LinePoint::new(172_000, 50_000),
            LinePoint::new(190_000, 80_000),
        ];
        roads[1].0.points[0].corner = Some(3000);
        roads
    }

    /// Two roads crossing at (160, 0), the one drawn bending after the crossing.
    fn crossing_of_a_curved_road() -> Vec<(Line, Road)> {
        let mut roads = crossing(90.0, 0);
        roads[1].0.points = vec![
            LinePoint::new(160_000, -90_000),
            LinePoint::new(160_000, -40_000),
            LinePoint::new(160_000, 0),
            LinePoint::new(164_000, 40_000),
            LinePoint::new(180_000, 90_000),
        ];
        roads
    }

    /// A road line from points in metres (smooth, with the square corner radius of a point in
    /// millimetres when given), as the owner's street mod has them.
    fn drawn(id: u32, main: bool, points: &[(f64, f64, Option<i32>)]) -> (Line, Road) {
        let mut line = Line::new(id, Spec::Road(settings()));
        line.points = points
            .iter()
            .map(|&(x, z, corner)| {
                let mut p =
                    LinePoint::new((x * 1000.0).round() as i32, (z * 1000.0).round() as i32);
                p.smooth = true;
                p.corner = corner;
                p
            })
            .collect();
        let mut road = settings();
        road.main = main;
        road.first.half_width = 4000;
        road.first.verge_width = 4000;
        line.spec = Spec::Road(road);
        (line, road)
    }

    #[test]
    fn the_owners_street_mod_is_laid() {
        let roads = vec![
            drawn(
                1,
                true,
                &[
                    (98.883, 386.491, None),
                    (63.497, 452.733, None),
                    (24.286, 550.762, None),
                    (-161.741, 573.427, None),
                    (-314.776, 524.957, None),
                    (-455.377, 438.423, None),
                    (-610.087, 360.615, None),
                    (-671.284, 315.156, Some(3000)),
                    (-624.018, 271.969, None),
                    (-567.923, 127.648, None),
                    (-519.281, -8.996, None),
                    (-466.999, -99.945, None),
                    (-452.839, -172.919, Some(3000)),
                    (-509.478, -177.821, None),
                    (-556.859, -168.018, None),
                    (-608.052, -193.614, None),
                ],
            ),
            drawn(
                2,
                false,
                &[
                    (-452.839, -172.919, Some(3000)),
                    (-391.403, -201.034, None),
                    (-344.175, -234.849, None),
                    (-318.521, -255.483, None),
                    (-221.146, -374.622, None),
                ],
            ),
            drawn(
                3,
                false,
                &[
                    (-671.284, 315.156, Some(3000)),
                    (-719.365, 351.74, Some(3000)),
                    (-747.638, 328.581, None),
                ],
            ),
            drawn(
                4,
                false,
                &[
                    (-719.365, 351.74, Some(3000)),
                    (-787.96, 408.262, Some(3000)),
                    (-688.99, 457.554, None),
                    (-672.694, 452.22, None),
                    (-610.055, 360.493, None),
                ],
            ),
            drawn(
                5,
                false,
                &[(-787.96, 408.262, Some(3000)), (-857.556, 379.091, None)],
            ),
        ];
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("owner's streets: {e}"));
        assert_eq!(solid_overlaps(&made), vec![], "owner's streets");
    }

    /// The crossroads' straight main road with side roads of 60 m leaving it at the given places
    /// along it (metres) on the given sides (1 up, -1 down), each with a kerb radius of `mouth`
    /// millimetres at its mouth.
    fn side_roads_along(leaving: &[(i32, i32)], mouth: i32) -> Vec<(Line, Road)> {
        let mut out = crossroads(&[], 0);
        for (k, &(at, side)) in leaving.iter().enumerate() {
            let mut arm = line(&[(at, 0), (at, 60 * side)]);
            arm.id = 2 + k as u32;
            arm.points[0].corner = Some(mouth);
            let mut road = settings();
            road.main = false;
            arm.spec = Spec::Road(road);
            out.push((arm, road));
        }
        out
    }

    #[test]
    fn side_roads_close_together_along_a_road_are_each_laid_whole_when_they_fit() {
        // (the places of the side roads along the main road, their sides)
        let cases: [(&str, &[(i32, i32)]); 7] = [
            ("opposite sides 22 m apart", &[(149, 1), (171, -1)]),
            ("same side 22 m apart", &[(149, 1), (171, 1)]),
            ("same side 25 m apart", &[(148, 1), (173, 1)]),
            ("same side 40 m apart", &[(140, 1), (180, 1)]),
            ("opposite sides 76 m apart", &[(122, 1), (198, -1)]),
            ("three side roads", &[(132, 1), (160, -1), (188, 1)]),
            (
                "a crossroads and a side road",
                &[(150, 1), (150, -1), (185, 1)],
            ),
        ];
        let mut problems: Vec<String> = Vec::new();
        for (case, leaving) in cases {
            for mouth in [0, 3000] {
                let roads = side_roads_along(leaving, mouth);
                let made = match stage_of(&roads) {
                    Ok(made) => made,
                    Err(e) => {
                        problems.push(format!("{case} kerb {mouth}: {e}"));
                        continue;
                    }
                };
                let solid = solid_overlaps(&made);
                if !solid.is_empty() {
                    problems.push(format!(
                        "{case} kerb {mouth}: {} faces on faces",
                        solid.len()
                    ));
                }
                let down = faces_facing_down(&made);
                if !down.is_empty() {
                    problems.push(format!("{case} kerb {mouth}: {} faces down", down.len()));
                }
                let holes = holes_round_the_junction(&made, 8.0, 0.7);
                if !holes.is_empty() {
                    problems.push(format!(
                        "{case} kerb {mouth}: holes {:?}",
                        &holes[..holes.len().min(3)]
                    ));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// Two side roads of the one road, `apart` metres apart along it, on the given sides of it
    /// (1 away from the bend's middle, -1 the other way), with or without sidewalks, on a straight road or a bend of radius 60 m
    /// (its middle at (160, 0); the roads that leave it inwards are 25 m long, the others 60 m).
    fn close_pair(
        apart: f64,
        side: i32,
        mouth: i32,
        sidewalks: bool,
        bent: bool,
    ) -> Vec<(Line, Road)> {
        const R: f64 = 60.0;
        let places = [-apart / 2.0, apart / 2.0];
        // Which way each side road leaves: 1 away from the bend's middle, -1 towards it.
        let sides = [1, side];
        let mut main = Line::new(1, Spec::Road(settings()));
        let mut arms = Vec::new();
        let mut road = settings();
        road.main = false;
        // (The place along the road, and for a bend the angle, with the side road's start.)
        let mut stations: Vec<(f64, Option<usize>)> = Vec::new();
        for k in -3..=3 {
            let d = f64::from(k) * 24.0;
            if places.iter().all(|p| (p - d).abs() > 9.0) {
                stations.push((d, None));
            }
        }
        for (k, p) in places.iter().enumerate() {
            stations.push((*p, Some(k)));
        }
        stations.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, arm) in stations {
            let (at, out) = if bent {
                let phi = d / R;
                let (sin, cos) = (portable::sin(phi), portable::cos(phi));
                ([160.0 + R * sin, R - R * cos], [sin, -cos])
            } else {
                ([160.0 + d, 0.0], [0.0, -1.0])
            };
            let mut point = LinePoint::new(
                (at[0] * 1000.0).round() as i32,
                (at[1] * 1000.0).round() as i32,
            );
            point.smooth = bent;
            main.points.push(point);
            if let Some(k) = arm {
                let (dir, length) = if sides[k] > 0 {
                    (out, 60.0)
                } else {
                    ([-out[0], -out[1]], if bent { 25.0 } else { 60.0 })
                };
                let mut arm = line(&[(0, 0)]);
                arm.points = vec![
                    LinePoint::new(point.x, point.z),
                    LinePoint::new(
                        point.x + (dir[0] * length * 1000.0).round() as i32,
                        point.z + (dir[1] * length * 1000.0).round() as i32,
                    ),
                ];
                arm.points[0].corner = Some(mouth);
                arm.id = 2 + k as u32;
                arm.spec = Spec::Road(road);
                arms.push(arm);
            }
        }
        if sidewalks {
            main.points[0].section = Some(town());
            for arm in &mut arms {
                arm.points[0].section = Some(town());
            }
        }
        let mut out = vec![(main, settings())];
        out.extend(arms.into_iter().map(|a| (a, road)));
        out
    }

    /// The longest side of any face within 40 m of the junctions' middle, in metres.
    fn longest_face(made: &Built) -> f64 {
        let unit = f64::from(UNIT);
        let mut longest: f64 = 0.0;
        for face in &made.image.faces {
            let pts = made.image.corners(face);
            let near = pts.iter().all(|p| {
                dist(
                    [f64::from(p[0]) / unit, f64::from(p[2]) / unit],
                    [160.0, 0.0],
                ) < 40.0
            });
            if !near {
                continue;
            }
            for (i, a) in pts.iter().enumerate() {
                for b in &pts[i + 1..] {
                    let d = dist(
                        [f64::from(a[0]) / unit, f64::from(a[2]) / unit],
                        [f64::from(b[0]) / unit, f64::from(b[2]) / unit],
                    );
                    longest = longest.max(d);
                }
            }
        }
        longest
    }

    #[test]
    fn side_roads_close_together_are_one_laid_junction_area_without_overlaps_or_cracks() {
        let mut problems: Vec<String> = Vec::new();
        for bent in [false, true] {
            for sidewalks in [false, true] {
                for apart in [10.0, 15.0, 20.0, 30.0] {
                    for side in [1, -1] {
                        for mouth in [0, 3000] {
                            let case = format!(
                                "bent {bent} sidewalks {sidewalks} {apart} m apart side {side} kerb {mouth}"
                            );
                            let roads = close_pair(apart, side, mouth, sidewalks, bent);
                            let made = match stage_of(&roads) {
                                Ok(made) => made,
                                // Side roads whose road surfaces and sidewalks run into each
                                // other cannot be laid: refused, naming them.
                                Err(e) if sidewalks && apart < 12.0 && e.0.contains("apart") => {
                                    continue;
                                }
                                Err(e) => {
                                    problems.push(format!("{case}: {e}"));
                                    continue;
                                }
                            };
                            // (A sliver of the land past the roads' ground laid along the foot of
                            // a kerb's leaning face lies under that face on the plan: the kerb
                            // stands on it.)
                            let solid: Vec<_> = solid_overlaps(&made)
                                .into_iter()
                                .filter(|o| {
                                    let bands = [
                                        made.bands[o.lower as usize],
                                        made.bands[o.upper as usize],
                                    ];
                                    !(bands.contains(&Band::Kerb) && bands.contains(&Band::Ground))
                                })
                                .collect();
                            if !solid.is_empty() {
                                problems.push(format!("{case}: {} faces on faces", solid.len()));
                            }
                            if !faces_facing_down(&made).is_empty() {
                                problems.push(format!("{case}: faces down"));
                            }
                            let holes = holes_round_the_junction(&made, 8.0, 0.7);
                            if !holes.is_empty() {
                                problems.push(format!(
                                    "{case}: holes {:?}",
                                    &holes[..holes.len().min(3)]
                                ));
                            }
                            let longest = longest_face(&made);
                            if longest > 30.5 {
                                problems.push(format!("{case}: a face {longest:.1} m long"));
                            }
                        }
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// The stretches of the host's kerb on its far side (z about -5) that are missing between the
    /// first and the last kerb face, as (from, to) along the road.
    fn kerb_gaps(made: &Built) -> Vec<(f64, f64)> {
        let unit = f64::from(UNIT);
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for k in 0..made.bands.len() {
            if made.bands[k] != Band::Kerb {
                continue;
            }
            let c: Vec<[f64; 2]> = made
                .image
                .corners(&made.image.faces[k])
                .iter()
                .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                .collect();
            if c.iter().all(|p| p[1] < -4.0 && p[1] > -6.0) {
                let lo = c.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
                let hi = c.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
                spans.push((lo, hi));
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        spans
            .windows(2)
            .filter(|w| w[1].0 > w[0].1 + 0.01)
            .map(|w| (w[0].1, w[1].0))
            .collect()
    }

    #[test]
    fn the_kerb_between_two_close_mouths_comes_down_once_along_both() {
        // Side roads with sidewalks 15 and 20 m apart on one side of a road with sidewalks: the
        // kerb comes down along both mouths as one stretch (a hump of kerb a few metres long
        // between two ramps is not laid), and stands again beyond.
        for apart in [15.0, 20.0] {
            let roads = close_pair(apart, 1, 3000, true, false);
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{apart} m apart: {e}"));
            let gaps = kerb_gaps(&made);
            assert_eq!(gaps.len(), 1, "{apart} m apart: {gaps:?}");
            let (from, to) = gaps[0];
            assert!(
                from < 160.0 - apart / 2.0 && to > 160.0 + apart / 2.0,
                "{apart} m apart: {gaps:?}"
            );
            assert!(solid_overlaps(&made).is_empty(), "{apart} m apart");
            assert!(faces_facing_down(&made).is_empty(), "{apart} m apart");
        }
    }

    #[test]
    fn side_roads_whose_mouths_cross_are_built_and_warned_of_naming_the_place() {
        // 6 m apart on one side the two roads' road surfaces run into each other.
        let roads = close_pair(6.0, 1, 0, false, false);
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{e}"));
        loads(&made, "side roads 6 m apart");
        let warnings = told(&made, "apart");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        assert!(warnings[0].place.line.is_some(), "{:?}", warnings[0].place);
        // The place is at the two side roads' mouths, beside the main road's middle (160, 0).
        let [x, z] = warnings[0].place.at;
        assert!(
            (x - 160_000).abs() <= 20_000 && z.abs() <= 70_000,
            "{x} {z}"
        );
    }

    #[test]
    fn a_t_with_a_curved_side_road_and_a_crossroads_of_curved_roads_are_laid() {
        let roads = t_with_a_curved_side_road();
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("T: {e}"));
        assert_eq!(doubled(&made), vec![], "T");
        let mut roads = crossing(90.0, 0);
        roads[1].0.points = vec![
            LinePoint::new(150_000, -100_000),
            LinePoint::new(158_000, -40_000),
            LinePoint::new(160_000, 0),
            LinePoint::new(163_000, 40_000),
            LinePoint::new(172_000, 100_000),
        ];
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("crossroads: {e}"));
        assert_eq!(doubled(&made), vec![], "crossroads");
    }

    /// The crossroads' main road with a secondary road laid along `points` (metres), not joined to it.
    fn main_with_a_road_apart(points: &[(i32, i32)]) -> Vec<(Line, Road)> {
        let mut out = crossroads(&[], 0);
        let mut apart = line(points);
        apart.id = 2;
        let mut road = settings();
        road.main = false;
        apart.spec = Spec::Road(road);
        out.push((apart, road));
        out
    }

    #[test]
    fn two_roads_side_by_side_that_do_not_meet_share_the_ground_between_them_at_the_midline() {
        for apart in [20, 26, 40] {
            let roads = main_with_a_road_apart(&[(40, apart), (160, apart), (280, apart)]);
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{apart} m apart: {e}"));
            assert_eq!(doubled(&made), vec![], "{apart} m apart: faces on faces");
            // The ground of both roads ends on the midline (nothing of the main road's ground is
            // past it where the other road is beside it).
            let unit = f64::from(UNIT);
            let past = made
                .image
                .faces
                .iter()
                .zip(&made.bands)
                .filter(|(_, band)| matches!(band, Band::Ground))
                .flat_map(|(face, _)| made.image.corners(face))
                .filter(|p| {
                    let (x, z) = (f64::from(p[0]) / unit, f64::from(p[2]) / unit);
                    (40.0..=280.0).contains(&x) && z > 0.0 && z < f64::from(apart)
                })
                .map(|p| f64::from(p[2]) / unit)
                .fold(f64::NAN, f64::max);
            // (The main road's ground is cut at the midline, so the farthest it reaches into the
            // gap is the midline; the other road's ground reaches back the same.)
            assert!(
                past.is_nan()
                    || past <= f64::from(apart) - f64::from(apart) / 2.0 + 1.0e-3
                    || past >= f64::from(apart) / 2.0 - 1.0e-3,
                "{apart} m apart: ground at {past}"
            );
            // (The ground is open at the other road's ends, not along the midline between them.)
            let open: Vec<_> = gaps_near_the_road(&made, &roads[1].0, 20.0)
                .into_iter()
                .filter(|g| {
                    (60.0..=260.0).contains(&g.from[0]) || (60.0..=260.0).contains(&g.to[0])
                })
                .collect();
            assert_eq!(open, vec![], "{apart} m apart: gaps");
        }
    }

    #[test]
    fn two_roads_that_do_not_meet_but_cross_paths_near_each_other_have_no_faces_on_faces() {
        // Roads that pass the main road's end at an angle, and a road that crosses its line beyond the
        // end, without touching it.
        for (name, points) in [
            ("slanting", vec![(300, 30), (340, 20), (380, 10), (420, 0)]),
            (
                "far slanting",
                vec![(300, 60), (340, 50), (380, 40), (420, 30)],
            ),
            ("across", vec![(380, 60), (385, 20), (390, -20), (395, -60)]),
        ] {
            let roads = main_with_a_road_apart(&points);
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(doubled(&made), vec![], "{name}");
        }
    }

    #[test]
    fn two_roads_whose_surfaces_would_touch_without_meeting_are_built_and_warned_of_with_where() {
        let roads = main_with_a_road_apart(&[(40, 8), (160, 8), (280, 8)]);
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{}", e.0));
        loads(&made, "roads that touch");
        assert_eq!(made.warnings.len(), 1, "{:?}", made.warnings);
        let warning = &made.warnings[0];
        assert!(
            warning.message.contains("along it") && warning.place.line.is_some(),
            "{warning:?}"
        );
        // The roads are 8 m apart for the whole of the second road: the place is on it.
        assert!(
            (40_000..=280_000).contains(&warning.place.at[0]),
            "{warning:?}"
        );
    }

    #[test]
    fn the_legs_of_a_roads_own_u_turn_do_not_overlap() {
        // (One road's own legs are not rivals of each other: the hairpin's rule holds.)
        let made = build(&hairpin(), &settings()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(solid_overlaps(&made), vec![]);
        assert_eq!(course_problem(&made.image.pack()), None);
    }

    #[test]
    fn a_square_corner_turning_past_the_most_is_built_and_warned_of_at_the_corner() {
        // 142 degrees is past the 137 the mitre is told from, and the two legs still leave at over
        // 30 degrees to each other.
        let made = stage_of(&square_t(142.0, 3000, None)).unwrap_or_else(|e| panic!("{}", e.0));
        loads(&made, "square corner of 142 degrees");
        let warnings = told(&made, "the square corner");
        assert_eq!(warnings.len(), 1, "{:?}", made.warnings);
        assert_eq!(warnings[0].place.line, Some(1));
        // The corner is point 5 of the line (the helper's points round it), 160 m along the road.
        let (a, b) = warnings[0].place.between;
        assert!(a <= 4 && b >= 4, "{:?}", warnings[0].place);
        assert!(
            warnings[0].message.contains("142"),
            "{}",
            warnings[0].message
        );
        // A corner under the most has none.
        let made = stage_of(&square_t(120.0, 3000, None)).unwrap();
        assert!(told(&made, "the square corner").is_empty());
    }

    #[test]
    fn a_square_corner_is_a_mitre_with_the_route_rounded() {
        for turn in [90.0, 60.0, 120.0] {
            let roads = square_t(turn, 0, None);
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("turn {turn}: {e}"));
            assert_eq!(doubled(&made), vec![], "turn {turn}: faces on faces");
            assert_eq!(
                gaps_near_the_road(&made, &roads[0].0, 20.0),
                vec![],
                "turn {turn}: gaps"
            );
            // The road's outer edge turns at a sharp mitre: its corner is a point of the road.
            let a = turn.to_radians();
            let half = f64::from(settings().first.half_width) / MM;
            let (tin, tout) = ([1.0, 0.0], [portable::cos(a), portable::sin(a)]);
            let bisector = unit([tin[0] + tout[0], tin[1] + tout[1]]);
            let reach = half / portable::cos(a / 2.0);
            let outer = [160.0 + bisector[1] * reach, -bisector[0] * reach];
            let on_road = (0..made.image.points.len() as u32).any(|p| {
                dist(
                    outer,
                    [metres(&made.image, p)[0], metres(&made.image, p)[2]],
                ) < 0.01
            });
            assert!(
                on_road,
                "turn {turn}: no point at the outer corner {outer:?}"
            );
            let centre = Centre::of(&roads[0].0.points).unwrap();
            let m = centre.mitres[0];
            // The route is on the legs far from the corner and cuts it near it.
            let (_, reach) = m.route_arc();
            let at = centre.route_at(m.way);
            let corner_point = centre.at(m.way);
            let cut = dist(at, corner_point);
            assert!(
                cut > 0.5 && cut < reach,
                "turn {turn}: route {cut} m from corner"
            );
            assert_eq!(
                centre.route_at(m.way - reach - 1.0),
                centre.at(m.way - reach - 1.0)
            );
        }
    }

    #[test]
    fn a_side_road_at_a_square_corner_makes_a_t_without_doubled_faces_or_gaps() {
        // (the main road's turn, the side road's heading): the side road goes on straight, back along
        // the main road's second leg (the owner's T), and slantwise either side of that.
        let mut problems: Vec<String> = Vec::new();
        for (turn, leave) in [
            (90.0, 0.0),
            (90.0, 270.0),
            (90.0, -30.0),
            (90.0, 30.0),
            (60.0, 0.0),
            (60.0, 240.0),
            (120.0, 0.0),
        ] {
            for (kerb, mouth) in [(0, 0), (1500, 0), (0, 1500), (1500, 1500)] {
                let roads = square_t_with(turn, kerb, mouth, Some(leave));
                let case = format!("turn {turn} side {leave} kerb {kerb} mouth {mouth}");
                let made = match stage_of(&roads) {
                    Ok(made) => made,
                    Err(e) => {
                        problems.push(format!("{case}: {e}"));
                        continue;
                    }
                };
                for k in faces_facing_down(&made).iter().take(3) {
                    problems.push(format!("{case}: face {k} faces down"));
                }
                for h in holes_round_the_junction(&made, 22.0, 0.7).iter().take(3) {
                    problems.push(format!("{case}: hole at {h:?}"));
                }
                for o in doubled(&made).iter().take(4) {
                    problems.push(format!(
                        "{case}: {:?} over {:?} {:.2} m2 at {:.1},{:.1}",
                        made.bands[o.upper as usize],
                        made.bands[o.lower as usize],
                        o.area,
                        o.at[0],
                        o.at[2]
                    ));
                }
                for g in gaps_near_the_road(&made, &roads[0].0, 20.0)
                    .iter()
                    .filter(|g| {
                        made.bands.get(g.face as usize).is_some_and(|b| {
                            matches!(b, Band::Road | Band::Kerb | Band::Sidewalk | Band::Verge)
                        })
                    })
                    .take(4)
                {
                    problems.push(format!("{case}: gap {} {:?} {:?}", g.face, g.from, g.to));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// The faces whose outline runs the wrong way round seen from above (the game draws one side).
    fn faces_facing_down(made: &Built) -> Vec<usize> {
        faces_facing_down_over(made, 1.0e-3)
    }

    /// The faces that face down with more than `least` square metres (twice) of area.
    fn faces_facing_down_over(made: &Built, least: f64) -> Vec<usize> {
        let unit = f64::from(UNIT);
        (0..made.bands.len())
            .filter(|&k| {
                let pts = made.image.corners(&made.image.faces[k]);
                let at = |i: usize| {
                    let p = pts[i.min(pts.len() - 1)];
                    [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
                };
                let ring = [at(0), at(1), at(3), at(2)];
                let area: f64 = (0..4)
                    .map(|i| ring[i][0] * ring[(i + 1) % 4][1] - ring[(i + 1) % 4][0] * ring[i][1])
                    .sum();
                // (Not the slivers of a cut that have no width to speak of.)
                area > least
            })
            .collect()
    }

    /// The places round the junction at (160, 0), within `reach` metres of it, no face of the road covers
    /// (a hole in the ground), on a grid of `step` metres.
    fn holes_round_the_junction(made: &Built, reach: f64, step: f64) -> Vec<[f64; 2]> {
        let unit = f64::from(UNIT);
        let faces: Vec<([[f64; 2]; 4], bool)> = made
            .bands
            .iter()
            .enumerate()
            .map(|(k, _)| {
                let pts = made.image.corners(&made.image.faces[k]);
                let at = |i: usize| {
                    let p = pts[i.min(pts.len() - 1)];
                    [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
                };
                ([at(0), at(1), at(2), at(3)], pts.len() < 4)
            })
            .collect();
        let mut holes = Vec::new();
        let n = (2.0 * reach / step) as i32;
        for i in 0..=n {
            for j in 0..=n {
                let at = [
                    160.0 - reach + f64::from(i) * step,
                    -reach + f64::from(j) * step,
                ];
                let bare = !faces
                    .iter()
                    .any(|(c, triangle)| super::road_junction::covers(c, *triangle, at));
                if bare {
                    holes.push(at);
                }
            }
        }
        holes
    }

    /// The places within `reach` metres of `at` that are within `width` metres of one of the
    /// roads' drawn centre lines and that no face covers (a hole in the ground), on a grid of
    /// `step` metres.
    fn holes_beside_the_roads(
        made: &Built,
        roads: &[(Line, Road)],
        at: [f64; 2],
        reach: f64,
        width: f64,
        step: f64,
    ) -> Vec<[f64; 2]> {
        let paths: Vec<Vec<V2>> = roads.iter().map(|(l, _)| lines_path(l)).collect();
        let unit = f64::from(UNIT);
        let faces: Vec<([[f64; 2]; 4], bool)> = (0..made.bands.len())
            .map(|k| {
                let pts = made.image.corners(&made.image.faces[k]);
                let p = |i: usize| {
                    let p = pts[i.min(pts.len() - 1)];
                    [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
                };
                ([p(0), p(1), p(2), p(3)], pts.len() < 4)
            })
            .collect();
        let mut holes = Vec::new();
        let n = (2.0 * reach / step) as i32;
        for i in 0..=n {
            for j in 0..=n {
                let p = [
                    at[0] - reach + f64::from(i) * step,
                    at[1] - reach + f64::from(j) * step,
                ];
                let near = paths
                    .iter()
                    .flat_map(|path| path.windows(2))
                    .map(|w| dist(p, segment_nearest(p, w[0], w[1])))
                    .fold(f64::MAX, f64::min);
                if near <= width
                    && !faces
                        .iter()
                        .any(|(c, t)| super::road_junction::covers(c, *t, p))
                {
                    holes.push(p);
                }
            }
        }
        holes
    }

    #[test]
    fn a_junction_of_bending_roads_has_no_hole_in_its_ground() {
        // The ground is there out to its width on every side of the junction: the inside of a
        // corner (where the grounds of two legs meet) and its outer corner included.
        let cases: Vec<(&str, Vec<(Line, Road)>)> = vec![
            ("corner", curve_into_a_square_corner(0, 45)),
            ("corner kerb", curve_into_a_square_corner(3000, 25)),
            ("T", t_with_a_curved_side_road()),
            ("crossing", crossing_of_a_curved_road()),
        ];
        for (case, roads) in cases {
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{case}: {e}"));
            let holes = holes_beside_the_roads(&made, &roads, [160.0, 0.0], 34.0, 30.0, 1.0);
            assert!(
                holes.is_empty(),
                "{case}: {} holes, e.g. {:?}",
                holes.len(),
                &holes[..holes.len().min(5)]
            );
        }
    }

    #[test]
    fn a_mouth_wider_than_the_verge_has_the_verge_round_its_arc() {
        for (turn, leave) in [(90.0, 270.0), (90.0, 0.0), (-90.0, 60.0), (90.0, -60.0)] {
            let roads = square_t_with(turn, 1500, 6000, Some(leave));
            let case = format!("turn {turn} side {leave}");
            let made = stage_of(&roads).unwrap_or_else(|e| panic!("{case}: {e}"));
            assert_eq!(doubled(&made), vec![], "{case}: faces on faces");
            assert!(
                holes_round_the_junction(&made, 22.0, 0.7).is_empty(),
                "{case}: holes"
            );
            assert_eq!(
                faces_facing_down(&made),
                Vec::<usize>::new(),
                "{case}: face down"
            );
            let gaps: Vec<_> = gaps_near_the_road(&made, &roads[0].0, 20.0)
                .into_iter()
                .filter(|g| {
                    made.bands.get(g.face as usize).is_some_and(|b| {
                        matches!(b, Band::Road | Band::Kerb | Band::Sidewalk | Band::Verge)
                    })
                })
                .collect();
            assert_eq!(gaps, vec![], "{case}: gaps");
        }
    }

    #[test]
    fn the_owners_sketch_junction_is_laid_clean_with_its_own_kerb_radii() {
        // The main road comes down and turns right (the corner between its legs has a small kerb);
        // the side road leaves to the lower right at 30 degrees from the second leg's line with a
        // larger kerb at its mouth.
        let roads = square_t_with(-90.0, 1500, 3000, Some(60.0));
        let made = stage_of(&roads).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(doubled(&made), vec![]);
        assert!(
            holes_round_the_junction(&made, 22.0, 0.7).is_empty(),
            "holes"
        );
        assert_eq!(faces_facing_down(&made), Vec::<usize>::new(), "face down");
        let gaps: Vec<_> = gaps_near_the_road(&made, &roads[0].0, 30.0)
            .into_iter()
            .filter(|g| {
                made.bands.get(g.face as usize).is_some_and(|b| {
                    matches!(b, Band::Road | Band::Kerb | Band::Sidewalk | Band::Verge)
                })
            })
            .collect();
        assert_eq!(gaps, vec![]);
        // The route is a course the game can run: its checkpoints follow the arc, not the corner.
        assert_eq!(course_problem(&made.image.pack()), None);
    }

    /// What a bend of the least radius through `turn` degrees lays: no faces on faces, and (for the
    /// turns that are laid right) no gaps.
    fn tight_bend(turn: f64, gaps_too: bool) {
        let least = least_radius(&settings());
        assert!((least - 5.0).abs() < 1e-9, "{least}");
        let l = corner(turn, Some(least));
        let made = built(&l);
        assert_eq!(doubled(&made), vec![], "turn {turn}: faces on faces");
        if gaps_too {
            assert_eq!(
                gaps_near_the_road(&made, &l, 30.0),
                vec![],
                "turn {turn}: gaps"
            );
        }
    }

    #[test]
    fn a_free_bend_may_be_as_tight_as_the_road_needs_for_any_turn() {
        for turn in [90.0, 100.0, 110.0, 150.0] {
            tight_bend(turn, false);
        }
        // (The ground inside the bend ends on the line that halves it: no gap along it.)
        for turn in [90.0, 100.0] {
            tight_bend(turn, true);
        }
    }

    #[test]
    #[ignore = "known: the ground of a tight bend of 110 degrees or more leaves a slit along the line that halves it (the ground of the first leg is narrower than the line, 2 m at the far end)"]
    fn a_free_bend_of_a_wide_turn_has_no_gaps_inside() {
        for turn in [110.0, 150.0] {
            tight_bend(turn, true);
        }
    }

    #[test]
    fn a_side_road_slantwise_to_a_street_corner_is_a_fork_and_one_under_five_degrees_is_refused() {
        // A bend of 60 degrees: the side road straight on meets the road's middle at 30 degrees,
        // a fork.
        let (main, side) = street(60.0, 10.0);
        let mut road = settings();
        road.main = false;
        let made = build_stage(&[(&main, settings()), (&side, road)]).unwrap();
        assert_eq!(doubled(&made), vec![]);
        // A bend of 8 degrees leaves it at 4: refused with the angle.
        let (main, side) = street(8.0, 10.0);
        let why = build_stage(&[(&main, settings()), (&side, road)])
            .unwrap_err()
            .0;
        assert!(
            why.contains("degrees") && why.contains("at least 5"),
            "{why}"
        );
    }

    #[test]
    fn a_section_can_narrow_the_ground_to_none_without_doubled_faces() {
        let mut l = line(&[(0, 0), (400, 0)]);
        let mut narrow = settings().first;
        narrow.ground_right = 0;
        narrow.ground_left = 8_000;
        l.points[0].section = None;
        l.points.insert(1, LinePoint::new(200_000, 0));
        l.points[1].section = Some(narrow);
        let made = built(&l);
        assert_eq!(doubled(&made), vec![]);
        // Past the section's ease the ground has the width asked for: none on the right, 8 m on the left.
        let at = |x: f64| -> Vec<[f64; 3]> {
            (0..made.image.points.len())
                .map(|p| metres(&made.image, p as u32))
                .filter(|p| (p[0] - x).abs() < 1e-3)
                .collect()
        };
        let cut = at(300.0);
        let zs: Vec<f64> = cut.iter().map(|p| p[2]).collect();
        let (lowest, highest) = (
            zs.iter().copied().fold(f64::MAX, f64::min),
            zs.iter().copied().fold(f64::MIN, f64::max),
        );
        // The verge's edge is 8 m from the middle; the ground goes on 8 m one way and none the other.
        assert!(
            (lowest + 16.0).abs() < 1e-3 || (highest - 16.0).abs() < 1e-3,
            "{zs:?}"
        );
        assert!(
            (lowest.abs() - 8.0).abs() < 1e-3 || (highest.abs() - 8.0).abs() < 1e-3,
            "{zs:?}"
        );
    }

    /// The crossroads' main road with a side road of 60 m that ENDS at (160, 0), coming from the
    /// heading `from` degrees, its last point's kerb radius `mouth` (millimetres).
    fn ending(from: f64, mouth: Option<i32>) -> Vec<(Line, Road)> {
        let mut out = crossroads(&[], 0);
        let a = from.to_radians();
        let mut arm = line(&[(160, 0)]);
        arm.points.insert(
            0,
            LinePoint::new(
                160_000 + (60_000.0 * portable::cos(a)).round() as i32,
                (60_000.0 * portable::sin(a)).round() as i32,
            ),
        );
        arm.id = 2;
        arm.points[1].corner = mouth;
        let mut road = settings();
        road.main = false;
        arm.spec = Spec::Road(road);
        out.push((arm, road));
        out
    }

    /// The faces of the bands with their corners' places, sorted, as the stage's whole shape.
    fn faces_by_place(made: &Built) -> Vec<Vec<[i32; 3]>> {
        let mut all: Vec<Vec<[i32; 3]>> = (0..made.bands.len())
            .map(|k| {
                let mut pts = made.image.corners(&made.image.faces[k]);
                pts.sort();
                pts
            })
            .collect();
        all.sort();
        all
    }

    #[test]
    fn a_road_ending_on_another_is_laid_with_a_hub_like_one_starting_on_it() {
        let mut problems: Vec<String> = Vec::new();
        for from in [90.0, 60.0, 45.0] {
            let start = stage_of(&crossroads(&[from], 3000)).unwrap();
            let end = stage_of(&ending(from, Some(3000))).unwrap();
            // The same road drawn the other way round is laid with the same hub (the land beside
            // the roads is cut into its pieces from the roads' faces, a few more or fewer).
            let laid = |made: &Built| made.bands.iter().filter(|b| **b != Band::Ground).count();
            if laid(&start) != laid(&end) {
                problems.push(format!(
                    "from {from}: start {} faces, end {}",
                    laid(&start),
                    laid(&end)
                ));
            }
            for (what, made) in [("start", &start), ("end", &end)] {
                if !solid_overlaps(made).is_empty() || !faces_facing_down(made).is_empty() {
                    problems.push(format!("from {from} {what}: faces on faces or facing down"));
                }
                let holes = holes_round_the_junction(made, 8.0, 0.7);
                if !holes.is_empty() {
                    problems.push(format!(
                        "from {from} {what}: holes {:?}",
                        &holes[..holes.len().min(3)]
                    ));
                }
            }
            // An end with no kerb radius set takes the palette's 3 m, one with 0 is sharp.
            let unset = stage_of(&ending(from, None)).unwrap();
            if faces_by_place(&unset) != faces_by_place(&end) {
                problems.push(format!("from {from}: an unset end is not 3 m"));
            }
            let sharp = stage_of(&ending(from, Some(0))).unwrap();
            if faces_by_place(&sharp) == faces_by_place(&end) {
                problems.push(format!("from {from}: a 0 m end is rounded"));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_road_ending_on_another_too_sharply_is_refused_with_the_angle() {
        let why = stage_of(&ending(3.0, Some(3000)))
            .map(|_| ())
            .unwrap_err()
            .0;
        assert!(
            why.contains("at 3 degrees") && why.contains("at least 5"),
            "{why}"
        );
    }

    /// A road that leaves the main road at (80, 0) with a T and comes back to end on it at (240, 0)
    /// at about 58 degrees, its last point's kerb radius `end`.
    fn loop_road(end: Option<i32>) -> Vec<(Line, Road)> {
        let mut out = crossroads(&[], 0);
        let mut arm = line(&[
            (80, 0),
            (80, 100),
            (160, 180),
            (260, 200),
            (330, 150),
            (290, 80),
            (240, 0),
        ]);
        for p in &mut arm.points {
            p.smooth = true;
        }
        arm.id = 2;
        arm.points[0].corner = Some(3000);
        arm.points[6].corner = end;
        let mut road = settings();
        road.main = false;
        arm.spec = Spec::Road(road);
        out.push((arm, road));
        out
    }

    #[test]
    fn a_road_that_leaves_a_road_and_ends_on_it_again_has_a_hub_at_both() {
        let sharp = stage_of(&loop_road(Some(0))).unwrap_or_else(|e| panic!("sharp: {e}"));
        let round = stage_of(&loop_road(Some(3000))).unwrap_or_else(|e| panic!("round: {e}"));
        let unset = stage_of(&loop_road(None)).unwrap_or_else(|e| panic!("unset: {e}"));
        assert_eq!(solid_overlaps(&round), vec![]);
        assert_eq!(faces_facing_down(&round), Vec::<usize>::new());
        // The end's kerb radius rounds its mouth: the faces differ from the sharp end's, and an
        // end with none set is the 3 m one.
        assert_ne!(faces_by_place(&sharp), faces_by_place(&round));
        assert_eq!(faces_by_place(&unset), faces_by_place(&round));
    }

    #[test]
    fn a_road_turned_round_keeps_its_bumps_with_the_reaches_turned() {
        let mut roads = loop_road(Some(3000));
        let (arm, _) = &mut roads[0];
        arm.points[2].height = Some(12_000);
        arm.points[2].bump = true;
        arm.points[2].reach_before = Some(20_000);
        let last = arm.points.len() - 1;
        line_tool::reverse(arm).unwrap();
        let p = arm.points[last - 2];
        assert_eq!((p.height, p.bump), (Some(12_000), true));
        assert_eq!((p.reach_before, p.reach_after), (None, Some(20_000)));
    }

    #[test]
    fn a_road_turned_round_is_the_same_road() {
        let roads = loop_road(Some(3000));
        let mut turned = roads.clone();
        let (main, _) = &mut turned[0];
        let before = main.points.clone();
        line_tool::reverse(main).unwrap();
        let mut back = before.clone();
        back.reverse();
        assert_eq!(main.points, back);
        let first = stage_of(&roads).unwrap();
        let second = stage_of(&turned).unwrap();
        let extent = |m: &Built| {
            let faces = faces_by_place(m);
            let mut low = [i32::MAX; 3];
            let mut high = [i32::MIN; 3];
            for p in faces.iter().flatten() {
                for a in 0..3 {
                    low[a] = low[a].min(p[a]);
                    high[a] = high[a].max(p[a]);
                }
            }
            (low, high)
        };
        // (The cuts across the road are counted from the other end: a few thousandths of a metre.)
        let (a, b) = (extent(&first), extent(&second));
        for axis in 0..3 {
            assert!((a.0[axis] - b.0[axis]).abs() < 655 && (a.1[axis] - b.1[axis]).abs() < 655);
        }
        assert_eq!(solid_overlaps(&second), vec![]);
        let (main, _) = &mut turned[0];
        line_tool::reverse(main).unwrap();
        assert_eq!(main.points, before);
    }

    /// How many legs of hubs each road of `roads` has (a road that starts and ends at hubs has two).
    fn hub_legs(roads: &[(Line, Road)]) -> Vec<usize> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let work = RoadWork::new();
        let mut preps = preps_of(&refs, &work).unwrap();
        let main = refs.iter().position(|r| r.1.main).unwrap();
        let step = preps[main].length / (preps[main].length / CHECKPOINT_STEP).round().max(1.0);
        let mut ranges = laying_ranges(&preps, main, step);
        let plans = road_junction::plan(&mut preps, main, &mut ranges, &[], &work).unwrap();
        plans.plans.iter().map(|p| p.legs.len()).collect()
    }

    /// The side roads' ways in hubs: `(road's line number, whether it is the hub's arm)` for each
    /// leg of each hub, with the places told which road runs through them (`told`).
    fn hub_arms(roads: &[(Line, Road)], told: &[PlaceOverride]) -> Vec<(u32, bool)> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let work = RoadWork::new();
        let mut preps = preps_of(&refs, &work).unwrap();
        let main = refs.iter().position(|r| r.1.main).unwrap();
        let step = preps[main].length / (preps[main].length / CHECKPOINT_STEP).round().max(1.0);
        let mut ranges = laying_ranges(&preps, main, step);
        let junctions = road_junction::plan(&mut preps, main, &mut ranges, told, &work).unwrap();
        let mut legs: Vec<(u32, bool)> = junctions
            .hubs
            .iter()
            .flat_map(|h| h.hub.legs.iter().map(|l| (preps[l.road].id, l.arm)))
            .collect();
        legs.sort_unstable();
        legs
    }

    /// A numbered side road through `metres`.
    fn side_road(id: u32, metres: &[(i32, i32)]) -> (Line, Road) {
        let mut line = line(metres);
        line.id = id;
        let mut road = settings();
        road.main = false;
        line.spec = Spec::Road(road);
        (line, road)
    }

    /// A main road far from two side roads that cross, and the place they cross at.
    fn two_crossing() -> (Vec<(Line, Road)>, PlaceKey) {
        let mut main = line(&[(0, 0), (300, 0), (600, 0)]);
        main.id = 1;
        let roads = vec![
            (main, settings()),
            side_road(2, &[(300, 100), (300, 200), (300, 300)]),
            side_road(3, &[(200, 200), (300, 200), (400, 200)]),
        ];
        let key = PlaceKey {
            road: 2,
            way_mm: 100_000,
        };
        (roads, key)
    }

    #[test]
    fn the_older_of_two_roads_that_cross_hosts_unless_the_place_is_told_otherwise() {
        let (roads, key) = two_crossing();
        // The older road's legs are the host's, the other's the arm's.
        let plain = hub_arms(&roads, &[]);
        assert_eq!(
            plain,
            [(2, false), (2, false), (3, true), (3, true)],
            "the lower line number hosts"
        );
        let told = [PlaceOverride {
            at: key,
            runs_through: 3,
        }];
        let flipped = hub_arms(&roads, &told);
        assert_eq!(flipped, [(2, true), (2, true), (3, false), (3, false)]);
        // Naming the road that already hosts changes nothing, nor does a place that is not there.
        let same = [PlaceOverride {
            at: key,
            runs_through: 2,
        }];
        assert_eq!(hub_arms(&roads, &same), plain);
        let elsewhere = [PlaceOverride {
            at: PlaceKey {
                road: 2,
                way_mm: 250_000,
            },
            runs_through: 3,
        }];
        assert_eq!(hub_arms(&roads, &elsewhere), plain);
    }

    #[test]
    fn a_road_that_ends_at_a_place_cannot_be_told_to_run_through_it() {
        // A T and a fork off the older road: the road that ends is the arm whatever it is told.
        for ending in [
            side_road(3, &[(300, 300), (300, 200), (300, 140)]),
            side_road(3, &[(100, 300), (240, 200)]),
        ] {
            let (mut roads, key) = two_crossing();
            roads[2] = ending;
            roads[1] = side_road(2, &[(100, 200), (300, 200), (500, 200)]);
            let plain = hub_arms(&roads, &[]);
            let told = [PlaceOverride {
                at: key,
                runs_through: 3,
            }];
            assert_eq!(hub_arms(&roads, &told), plain);
            assert!(plain.iter().filter(|l| l.0 == 3).all(|l| l.1));
        }
    }

    /// A main road with a square corner at (80, 0): out of the west along y = 0, then south to
    /// (80, -160); and a side road that leaves the corner to the north-east, loops round and ends on
    /// the south leg at (80, -80) from the east.
    fn corner_loop() -> Vec<(Line, Road)> {
        let mut main = line(&[
            (0, 0),
            (40, 0),
            (80, 0),
            (80, -40),
            (80, -80),
            (80, -120),
            (80, -160),
        ]);
        main.points[2].corner = Some(3000);
        let mut arm = line(&[
            (80, 0),
            (140, 40),
            (220, 40),
            (260, -30),
            (220, -90),
            (150, -80),
            (80, -80),
        ]);
        arm.id = 2;
        arm.points[0].corner = Some(3000);
        for p in &mut arm.points {
            p.smooth = true;
        }
        let mut road = settings();
        road.main = false;
        arm.spec = Spec::Road(road);
        vec![(main, settings()), (arm, road)]
    }

    #[test]
    fn a_road_that_leaves_a_square_corner_and_ends_on_the_same_road_has_a_hub_at_both() {
        let roads = corner_loop();
        // The arm's start hub and its end hub: one leg each.
        assert_eq!(hub_legs(&roads)[1], 2);
        let made = stage_of(&roads).unwrap();
        assert_eq!(solid_overlaps(&made), vec![]);
    }

    #[test]
    fn a_drawn_point_close_to_a_junction_is_its_own_and_does_not_stop_the_hub() {
        // The owner's case: the main road's drawn point is a metre from where the side road ends.
        let mut roads = ending(60.0, Some(3000));
        roads[0].0.points[4] = LinePoint::new(161_000, 400);
        assert_eq!(hub_legs(&roads)[1], 1);
        let made = stage_of(&roads).unwrap();
        assert_eq!(solid_overlaps(&made), vec![]);
    }

    /// The roads of the owner's track of 2026-12-14.
    fn owner_1214_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/owner_track_1214_hubs_lines.toml");
        let list = super::super::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    /// The gaps within 60 m of each hub of the owner's track, with the ground of hubs laid on the
    /// surface and without: the surface opens none the old build did not have.
    #[test]
    fn the_surface_of_hubs_opens_no_gap_the_plain_build_did_not_have() {
        let roads = owner_1214_roads();
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let work = RoadWork::new();
        let mut preps = preps_of(&refs, &work).unwrap();
        let main = refs.iter().position(|r| r.1.main).unwrap();
        let step = preps[main].length / (preps[main].length / CHECKPOINT_STEP).round().max(1.0);
        let mut ranges = laying_ranges(&preps, main, step);
        let plans = road_junction::plan(&mut preps, main, &mut ranges, &[], &work).unwrap();
        let centres: Vec<V2> = plans.hubs.iter().map(|h| h.hub.centre).collect();
        assert!(!centres.is_empty());
        let list = |b: &Built, c: V2| {
            let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                .collect();
            crate::stage_edit::gaps::gaps(&b.image, (c[0], c[1]), 60.0, &drawn)
        };
        let with = build_stage(&refs).unwrap();
        super::road_fork_ground::tests::NO_HUBS.with(|f| f.set(true));
        let without = build_stage(&refs).unwrap();
        super::road_fork_ground::tests::NO_HUBS.with(|f| f.set(false));
        // The surface moves heights only: it must not leave more gaps (where the sky shows)
        // within 60 m of a hub than the plain build has.
        let mut worse = Vec::new();
        for c in centres {
            let (kept, plain) = (list(&with, c), list(&without, c));
            if kept.len() > plain.len() {
                let places: Vec<String> = kept
                    .iter()
                    .map(|g| format!("({:.1}, {:.1})", g.from[0], g.from[2]))
                    .collect();
                worse.push(format!(
                    "hub at {c:.1?}: {} gaps with the surface, {} without; with at {}",
                    kept.len(),
                    plain.len(),
                    places.join(" ")
                ));
            }
        }
        // The ground at the left horizon of the owner's first camera shows no sky behind it: where
        // it is below the flat height (the land there is one surface with a lower road's, so the
        // edge of this road's own ground is under it too) the land goes on past it, and no edge
        // of ground off the flat height is left open.
        let low = with.image.faces.iter().filter(|f| is_drawn(f)).any(|f| {
            with.image.corners(f).into_iter().any(|p| {
                let (x, y, z) = (
                    f64::from(p[0]) / 65536.0,
                    f64::from(p[1]) / 65536.0,
                    f64::from(p[2]) / 65536.0,
                );
                (-271.0..=-260.0).contains(&x) && (469.0..=470.5).contains(&z) && y < 9.99
            })
        });
        assert!(
            low,
            "the rim is at the flat height again: check it as it was checked"
        );
        for g in ground_off_the_flat(&with) {
            if (-290.0..=-240.0).contains(&g.from[0]) && (450.0..=490.0).contains(&g.from[2]) {
                worse.push(format!(
                    "face {}: an open edge at ({:.1}, {:.1}), {:.2} m high",
                    g.face, g.from[0], g.from[2], g.from[1]
                ));
            }
        }
        assert!(worse.is_empty(), "{worse:?}");
    }

    /// The roads of the owner's track of 2026-12-12 (`road_junction`'s tests lay them).
    fn owner_1212_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/owner_track_1212_lines.toml");
        let list = super::super::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn every_junction_of_the_owners_track_is_a_hub_with_rounded_kerbs_on_every_corner() {
        let roads = owner_1212_roads();
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let work = RoadWork::new();
        let mut preps = preps_of(&refs, &work).unwrap();
        let main = refs.iter().position(|r| r.1.main).unwrap();
        let step = preps[main].length / (preps[main].length / CHECKPOINT_STEP).round().max(1.0);
        let mut ranges = laying_ranges(&preps, main, step);
        let plans = road_junction::plan(&mut preps, main, &mut ranges, &[], &work).unwrap();
        // The fork, the corner next to it, the square corner and the three T's.
        assert_eq!(plans.hubs.len(), 6, "{:?}", plans.notes);
        for h in &plans.hubs {
            // (A road that goes through a junction with a slight bend has no corner to round.)
            let corners: Vec<(f64, f64)> = h
                .hub
                .corners()
                .into_iter()
                .filter(|&(turn, _)| turn > 20.0)
                .collect();
            assert!(!corners.is_empty());
            assert!(
                corners.iter().all(|&(_, radius)| radius > 0.0),
                "a sharp corner at {:?}: {corners:?}",
                h.hub.centre
            );
        }
    }

    /// `roads` with their land following them at `step` millimetres out to `reach` past their
    /// edges, each point raised by `rise` millimetres (none where 0), built with every texture's
    /// picture known.
    fn grained(roads: &[(Line, Road)], rise: i32, step: i32, reach: i32) -> Built {
        let roads: Vec<(Line, Road)> = roads
            .iter()
            .map(|(l, r)| {
                let road = Road {
                    land_step: step,
                    land_reach: Some(reach),
                    ..*r
                };
                let mut line = l.clone();
                line.spec = Spec::Road(road);
                if rise != 0 {
                    let n = line.points.len();
                    for (k, p) in line.points.iter_mut().enumerate() {
                        // The ends stay on the flat ground (the stage's start and finish are on it).
                        if road.main && (k == 0 || k + 1 == n) {
                            continue;
                        }
                        p.height = Some(HEIGHT * 1000 + rise);
                    }
                }
                (line, road)
            })
            .collect();
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage_pictured(
            &refs,
            &[],
            &RoadWork::new(),
            &super::super::land_grain::tests::records(),
        )
        .unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The faces of a built stage's ground and land, and how far each of those that share no point
    /// with the roads, verges, sidewalks and kerbs (whose edges the ground does not cut) spans, in
    /// metres, with its area on the plan in square metres.
    fn ground_faces_and_spans(made: &Built) -> (usize, Vec<(f64, f64)>) {
        let roads: std::collections::HashSet<u32> = made
            .image
            .faces
            .iter()
            .enumerate()
            .filter(|(n, f)| is_drawn(f) && made.bands.get(*n).is_some_and(|b| *b != Band::Ground))
            .flat_map(|(_, f)| made.image.corner_numbers(f))
            .collect();
        let mut count = 0;
        let mut spans = Vec::new();
        for (n, face) in made.image.faces.iter().enumerate() {
            if made.bands.get(n) != Some(&Band::Ground) || !is_drawn(face) {
                continue;
            }
            count += 1;
            let corners = made.image.corner_numbers(face);
            if corners.iter().any(|c| roads.contains(c)) {
                continue;
            }
            let c: Vec<[f64; 3]> = corners.iter().map(|&k| metres(&made.image, k)).collect();
            let span = c
                .iter()
                .flat_map(|a| c.iter().map(move |b| (a, b)))
                .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt())
                .fold(0.0, f64::max);
            // The plan's area, round the outline (a quad's corners 0, 1, 3, 2).
            let ring: Vec<[f64; 3]> = if c.len() == 4 {
                vec![c[0], c[1], c[3], c[2]]
            } else {
                c.clone()
            };
            let area = (0..ring.len())
                .map(|k| {
                    let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                    a[0] * b[2] - b[0] * a[2]
                })
                .sum::<f64>()
                .abs()
                / 2.0;
            spans.push((span, area));
        }
        (count, spans)
    }

    /// `l` with the section that starts at its point `k` having the land `right` and `left`.
    fn with_land(mut l: Line, k: usize, right: Option<SetLand>, left: Option<SetLand>) -> Line {
        let mut section = l.points[k].section.unwrap_or(settings().first);
        (section.land_right, section.land_left) = (right, left);
        l.points[k].section = Some(section);
        l
    }

    fn over_road(metres: i32, ease: i32) -> Option<SetLand> {
        Some(SetLand {
            height: metres * 1000,
            from: LandFrom::Road,
            ease: ease * 1000,
        })
    }

    /// The heights over the flat ground of the ground's points of a built stage within `x` along
    /// the plan and `z` across it, in metres.
    fn land_heights(made: &Built, x: [f64; 2], z: [f64; 2]) -> Vec<f64> {
        ground_points(made)
            .iter()
            .filter(|p| p[0] >= x[0] && p[0] <= x[1] && p[2] >= z[0] && p[2] <= z[1])
            .map(|p| p[1] - f64::from(HEIGHT))
            .collect()
    }

    fn highest(heights: &[f64]) -> f64 {
        heights.iter().copied().fold(f64::MIN, f64::max)
    }

    fn lowest(heights: &[f64]) -> f64 {
        heights.iter().copied().fold(f64::MAX, f64::min)
    }

    #[test]
    fn a_road_cut_into_a_hillside_has_its_land_over_it_on_one_side_and_under_it_on_the_other() {
        use super::super::land_grain::tests::cracks;
        // A level road along x, its verges ending 8 m from its middle: the left (towards -z) 6 m
        // over the road within 12 m, the right 6 m under it within 16 m.
        let road = with_land(
            line(&[(0, 0), (150, 0), (300, 0), (450, 0)]),
            0,
            over_road(-6, 16),
            over_road(6, 12),
        );
        for step in [16_000, 4_000] {
            let made = grained(&[(road.clone(), settings())], 0, step, 50_000);
            assert_eq!(course_problem(&made.image.pack()), None, "{step}");
            // The top of the rise 12 m out on the left, the foot of the drop 16 m out on the
            // right, at the set heights; nothing over or under them.
            let left = land_heights(&made, [100.0, 350.0], [-20.05, -19.95]);
            let right = land_heights(&made, [100.0, 350.0], [23.95, 24.05]);
            assert!(!left.is_empty() && !right.is_empty(), "{step}");
            assert!(
                left.iter().all(|h| (h - 6.0).abs() < 0.01),
                "{step}: {left:?}"
            );
            assert!(
                right.iter().all(|h| (h + 6.0).abs() < 0.01),
                "{step}: {right:?}"
            );
            let all = land_heights(&made, [-100.0, 550.0], [-100.0, 100.0]);
            assert!(highest(&all) < 6.01 && lowest(&all) > -6.01, "{step}");
            // Each side keeps to its side of the flat ground, and comes back to it beyond.
            assert!(lowest(&land_heights(&made, [100.0, 350.0], [-100.0, -8.0])) > -0.01);
            assert!(highest(&land_heights(&made, [100.0, 350.0], [8.0, 100.0])) < 0.01);
            assert!(
                land_heights(&made, [100.0, 350.0], [-100.0, -40.0])
                    .iter()
                    .any(|h| h.abs() < 1.0e-3)
            );
            // One surface: no crack, and no edge of land off the flat ground with nothing beyond
            // it, above or below.
            assert_eq!(cracks(&made).len(), 0, "{step}: cracks");
            let open = ground_off_the_flat(&made);
            assert!(open.is_empty(), "{step}: {:?}", &open[..open.len().min(3)]);
            // (Behind the road's ends the land goes round from the one side to the other, 12 m
            // apart in height.)
            assert!(
                steepest_ground(&made) < 2.0,
                "{step}: {}",
                steepest_ground(&made)
            );
        }
    }

    #[test]
    fn a_fixed_level_stays_while_land_over_the_road_climbs_with_it() {
        // A road climbing 8 m between x = 100 and x = 400: the right 3 m over the road, the left
        // at the level 20 m (10 m over the flat ground), both within 10 m.
        let mut road = line(&[(0, 0), (100, 0), (400, 0), (500, 0)]);
        road.points[1].height = Some(10_000);
        road.points[2].height = Some(18_000);
        let road = with_land(
            road,
            0,
            over_road(3, 10),
            Some(SetLand {
                height: 20_000,
                from: LandFrom::Stage,
                ease: 10_000,
            }),
        );
        let made = build(&road, &settings()).unwrap();
        assert_eq!(course_problem(&made.image.pack()), None);
        // The road's height over the flat ground at its corner nearest `x` along it.
        let road_corners: Vec<[f64; 3]> = made
            .image
            .faces
            .iter()
            .zip(&made.bands)
            .filter(|(_, band)| **band == Band::Road)
            .flat_map(|(face, _)| made.image.corner_numbers(face))
            .map(|k| metres(&made.image, k))
            .collect();
        let road_at = |x: f64| {
            road_corners
                .iter()
                .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
                .map(|p| p[1] - f64::from(HEIGHT))
                .unwrap()
        };
        for x in [150.0, 250.0, 350.0] {
            let left = land_heights(&made, [x - 4.5, x + 4.5], [-18.05, -17.95]);
            let right = land_heights(&made, [x - 4.5, x + 4.5], [17.95, 18.05]);
            assert!(!left.is_empty() && !right.is_empty(), "{x}");
            assert!(
                left.iter().all(|h| (h - 10.0).abs() < 0.01),
                "{x}: {left:?}"
            );
            // (The road's height is read at its cut nearest `x`, a cut or so of a climb of up to
            // 4 % from the land's point.)
            let over = road_at(x) + 3.0;
            assert!(
                right.iter().all(|h| (h - over).abs() < 0.4),
                "{x}: {right:?}"
            );
        }
        let open = ground_off_the_flat(&made);
        assert!(open.is_empty(), "{:?}", &open[..open.len().min(4)]);
    }

    #[test]
    fn the_land_eases_along_the_road_where_a_section_changes_it() {
        // From x = 240 a section 6 m over the road on both sides, after one that follows the
        // road: the land beside the road climbs to it over the section's ease, with no step.
        let road = with_land(
            line(&[(0, 0), (120, 0), (240, 0), (360, 0), (480, 0)]),
            2,
            over_road(6, 12),
            over_road(6, 12),
        );
        let made = build(&road, &settings()).unwrap();
        assert_eq!(course_problem(&made.image.pack()), None);
        let before = land_heights(&made, [100.0, 230.0], [-60.0, 60.0]);
        assert!(highest(&before) < 1.0e-3 && lowest(&before) > -1.0e-3);
        let after = land_heights(&made, [270.0, 400.0], [19.95, 20.05]);
        assert!(!after.is_empty() && after.iter().all(|h| (h - 6.0).abs() < 0.01));
        let easing = land_heights(&made, [241.0, 251.0], [12.0, 30.0]);
        assert!(easing.iter().any(|h| *h > 0.2 && *h < 5.8), "{easing:?}");
        // No face of the land is steeper than the land of the section itself (6 m over 12 m on
        // the smooth curve: 3 in 4 at its steepest).
        assert!(steepest_ground(&made) < 1.2, "{}", steepest_ground(&made));
        assert!(ground_off_the_flat(&made).is_empty());
    }

    #[test]
    fn a_junction_of_roads_with_different_land_is_one_surface_with_both_builders() {
        use super::super::land_grain::tests::cracks;
        // A main road in a cutting (6 m over it on both sides) and a side road leaving it at a
        // right angle on an embankment (4 m under it on both sides).
        for junctions in [JunctionBuild::Hubs, JunctionBuild::Patch] {
            let mut roads = crossroads(&[90.0], 3000);
            roads[0].0 = with_land(roads[0].0.clone(), 0, over_road(6, 12), over_road(6, 12));
            roads[1].0 = with_land(roads[1].0.clone(), 0, over_road(-4, 8), over_road(-4, 8));
            for (l, r) in &mut roads {
                r.junctions = junctions;
                l.spec = Spec::Road(*r);
            }
            let plain = {
                let mut plain = crossroads(&[90.0], 3000);
                for (l, r) in &mut plain {
                    r.junctions = junctions;
                    l.spec = Spec::Road(*r);
                }
                // (Raised 6 m: where the land is not level a hub's ground has points half way
                // along the rows of the roads' ground it meets, off the rows' straight edges.)
                grained(&plain, 6000, 16_000, 50_000)
            };
            for step in [16_000, 4_000] {
                let what = format!("{junctions:?} {step}");
                let made = grained(&roads, 0, step, 50_000);
                assert_eq!(course_problem(&made.image.pack()), None, "{what}");
                // Far from the junction each road has its own land.
                let cutting = land_heights(&made, [20.0, 80.0], [-20.05, -19.95]);
                assert!(
                    !cutting.is_empty() && cutting.iter().all(|h| (h - 6.0).abs() < 0.02),
                    "{what}: {cutting:?}"
                );
                let bank = land_heights(&made, [175.5, 176.5], [40.0, 55.0]);
                assert!(
                    !bank.is_empty() && bank.iter().all(|h| (h + 4.0).abs() < 0.3),
                    "{what}: {bank:?}"
                );
                // Between them the land stays between the two set heights (to the few hundredths
                // two set sides may stand over their height where they overlap) and has no step.
                let all = land_heights(&made, [-100.0, 420.0], [-120.0, 160.0]);
                assert!(highest(&all) < 6.001 && lowest(&all) > -4.001, "{what}");
                assert!(
                    steepest_ground(&made) < 2.0,
                    "{what}: {}",
                    steepest_ground(&made)
                );
                // One surface: no more cracks than the same roads have 6 m up with land that
                // follows them, and no edge of land off the flat ground with nothing beyond it.
                assert!(
                    cracks(&made).len() <= cracks(&plain).len(),
                    "{what}: {} cracks, {} with land that follows the roads 6 m up",
                    cracks(&made).len(),
                    cracks(&plain).len()
                );
                let open = ground_off_the_flat(&made);
                assert!(open.is_empty(), "{what}: {:?}", &open[..open.len().min(3)]);
            }
        }
    }

    #[test]
    fn finer_land_is_one_surface_with_the_roads_on_straights_bends_hairpins_junctions_and_close_roads()
     {
        use super::super::land_grain::tests::cracks;
        use super::super::overlaps;
        let one = |l: Line| vec![(l, settings())];
        let close = {
            let main = line(&[(0, 0), (150, 0), (300, 0), (450, 0)]);
            let mut side = line(&[(80, 45), (370, 45)]);
            side.id = 2;
            let secondary = Road {
                main: false,
                ..settings()
            };
            side.spec = Spec::Road(secondary);
            vec![(main, settings()), (side, secondary)]
        };
        let patched = |mut roads: Vec<(Line, Road)>| {
            for (l, r) in &mut roads {
                r.junctions = JunctionBuild::Patch;
                l.spec = Spec::Road(*r);
            }
            roads
        };
        type Stage<'a> = (&'a str, Vec<(Line, Road)>, i32);
        let stages: Vec<Stage> = vec![
            (
                "straight",
                one(line(&[(0, 0), (150, 0), (300, 0), (450, 0)])),
                12_000,
            ),
            ("s bend", one(s_bend()), 8_000),
            ("hairpin", one(hairpin()), 6_000),
            ("t junction", crossroads(&[90.0], 0), 0),
            (
                "patched crossroads",
                patched(crossroads(&[90.0, 270.0], 0)),
                0,
            ),
            ("close roads", close, 10_000),
        ];
        let overlapping = |b: &Built| {
            let all: Vec<u32> = (0..b.bands.len() as u32)
                .filter(|&n| b.bands[n as usize] != Band::Water)
                .collect();
            overlaps::overlaps(&b.image, (0.0, 0.0), 1.0e6, &all).len()
        };
        for (name, roads, rise) in &stages {
            let coarse = grained(roads, *rise, 16_000, 50_000);
            let (coarse_faces, _) = ground_faces_and_spans(&coarse);
            let air = ground_in_the_air(&coarse).len();
            let laps = overlapping(&coarse);
            let cracked = cracks(&coarse).len();
            for step in [4_000, 2_000] {
                let fine = grained(roads, *rise, step, 200_000);
                assert_eq!(course_problem(&fine.image.pack()), None, "{name} {step}");
                let (faces, spans) = ground_faces_and_spans(&fine);
                assert!(faces > coarse_faces, "{name} {step}: {faces} faces");
                // The faces of ground away from the roads span about the grain's diagonal (a piece
                // bent round a hairpin a little more; thin pieces fanned to an edge that is not
                // cut, where the ground meets a junction's, more): all but a little of the land can
                // be shaped at the grain.
                let most = f64::from(step) / 1000.0 * 1.75;
                let area: f64 = spans.iter().map(|s| s.1).sum();
                let over: f64 = spans.iter().filter(|s| s.0 > most).map(|s| s.1).sum();
                assert!(
                    over * 50.0 <= area,
                    "{name} {step}: {over:.0} m2 of {area:.0} in faces spanning more than {most} m",
                );
                let fine_air = ground_in_the_air(&fine);
                assert!(
                    fine_air.len() <= air,
                    "{name} {step}: {} edges in the air, {air} before: {:?}",
                    fine_air.len(),
                    &fine_air[..fine_air.len().min(3)]
                );
                assert!(
                    overlapping(&fine) <= laps,
                    "{name} {step}: {} overlaps, {laps} before",
                    overlapping(&fine)
                );
                let fine_cracks = cracks(&fine);
                assert!(
                    fine_cracks.len() <= cracked,
                    "{name} {step}: {} cracks, {cracked} before: {:?}",
                    fine_cracks.len(),
                    &fine_cracks[..fine_cracks.len().min(4)]
                );
                // The same roads make the same bytes every time.
                assert_eq!(
                    fine.image.pack(),
                    grained(roads, *rise, step, 200_000).image.pack(),
                    "{name} {step}"
                );
            }
        }
    }

    #[test]
    fn a_hairpin_lays_one_surface_with_no_hole_and_no_face_on_a_road() {
        use super::super::land_grain::tests::cracks;
        // Hairpins drawn by points (a spline) and by two bends with a radius, tight and wide, of
        // two road widths: on flat land the ground between the legs and in the bend's eye is all
        // laid (no hole, no gap, no crack), neither leg's ground lies on the other's road or verge,
        // with either junction builder and at either face size; raised, no edge of the land stands
        // in the air.
        let mut problems = Vec::new();
        for builder in [JunctionBuild::Hubs, JunctionBuild::Patch] {
            for step in [16_000, 4_000] {
                for half in [4_000, 6_000] {
                    for (kind, radius) in [
                        ("spline", 9.0),
                        ("spline", 12.0),
                        ("spline", 18.0),
                        ("spline", 30.0),
                        ("bends", 9.0),
                        ("bends", 12.0),
                        ("bends", 18.0),
                    ] {
                        let mut l = if kind == "spline" {
                            spline_hairpin(radius)
                        } else {
                            radius_hairpin(radius)
                        };
                        let mut road = settings();
                        road.junctions = builder;
                        road.first.half_width = half;
                        l.spec = Spec::Road(road);
                        let roads = vec![(l.clone(), road)];
                        let case = format!("{builder:?} {step} half {half} {kind} {radius}");
                        let flat = grained(&roads, 0, step, 50_000);
                        let reach = f64::from(half) / MM + 4.0 + 6.0;
                        let holes = holes_beside_the_roads(
                            &flat,
                            &roads,
                            [160.0, radius],
                            40.0,
                            reach,
                            0.5,
                        );
                        if !holes.is_empty() {
                            problems.push(format!(
                                "{case}: {} holes, e.g. {:?}",
                                holes.len(),
                                holes[0]
                            ));
                        }
                        let gaps = gaps_near_the_road(&flat, &l, reach);
                        if !gaps.is_empty() {
                            problems.push(format!("{case}: {} gaps", gaps.len()));
                        }
                        if !cracks(&flat).is_empty() {
                            problems.push(format!("{case}: {} cracks", cracks(&flat).len()));
                        }
                        // (Where the inside of the bend folds its narrowed verge, or the two legs'
                        // ground meet by the eye, a few faces may lie a little over each other.)
                        let laps = doubled(&flat);
                        let area: f64 = laps.iter().map(|o| o.area).sum();
                        let on_road = laps.iter().any(|o| {
                            [o.lower, o.upper]
                                .iter()
                                .any(|&f| flat.bands[f as usize] == Band::Road)
                        });
                        if area > 1.5 || on_road {
                            problems
                                .push(format!("{case}: {} overlaps of {area:.1} m2", laps.len()));
                        }
                        let raised = grained(&roads, 6_000, step, 50_000);
                        let air = ground_off_the_flat(&raised);
                        let holes = holes_beside_the_roads(
                            &raised,
                            &roads,
                            [160.0, radius],
                            40.0,
                            reach,
                            0.5,
                        );
                        if !air.is_empty() || !holes.is_empty() {
                            problems.push(format!(
                                "{case} raised: {} edges in the air, {} holes",
                                air.len(),
                                holes.len()
                            ));
                        }
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// A spline hairpin: along 160 m, a half circle of `radius` metres drawn by points 30 degrees
    /// apart, back 160 m beside it.
    fn spline_hairpin(radius: f64) -> Line {
        let mut l = line(&[(0, 0), (80, 0), (160, 0)]);
        for k in 1..6 {
            let a = (f64::from(k) * 30.0 - 90.0).to_radians();
            l.points.push(LinePoint::new(
                160_000 + (radius * 1000.0 * portable::cos(a)).round() as i32,
                (radius * 1000.0 * (1.0 + portable::sin(a))).round() as i32,
            ));
        }
        let back = (2.0 * radius * 1000.0).round() as i32;
        l.points.push(LinePoint::new(160_000, back));
        l.points.push(LinePoint::new(80_000, back));
        l.points.push(LinePoint::new(0, back));
        l
    }

    /// A hairpin of two bends of `radius` metres: along 160 m, across `2 radius`, back.
    fn radius_hairpin(radius: f64) -> Line {
        let across = (2.0 * radius * 1000.0).round() as i32;
        let mut l = line(&[(0, 0), (80, 0), (160, 0)]);
        l.points[2].x = 160_000 + across / 2;
        l.points.push(LinePoint::new(160_000 + across / 2, across));
        l.points.push(LinePoint::new(80_000, across));
        l.points.push(LinePoint::new(0, across));
        let r = Some((radius * 1000.0).round() as i32);
        l.points[2].radius = r;
        l.points[3].radius = r;
        l
    }
}
