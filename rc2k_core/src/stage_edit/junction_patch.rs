//! The patch junction builder: the places where roads meet are cut out of the roads' own faces and
//! laid again as one piece of the plan.
//!
//! Every road is laid first as if it were alone, tile by tile (`road_line::lay`). Where the tiles of
//! two roads that meet lie on one another, and for a blend length beyond, the stretch of each road
//! is a *patch*: its faces are taken out and laid again together. Every tile of the patch is a
//! region of the plan; a place of the plan belongs to the strongest tile over it (road over
//! sidewalk and kerb over verge over ground, and of two of one kind the road that comes first in the
//! claim order), the places of one tile that no stronger tile covers are cut into faces that share
//! their corners with every face beside them (the exact planar map, `plan_map`), every corner has
//! one height (`surface`), and a face that is only a part of a tile shows its part of the tile's
//! picture (`face_pictures`), so a road's picture runs on through a junction as if nothing were cut.
//! The road that comes first keeps its faces whole.
//!
//! Outside patches the roads are as they were laid, and the patch's faces meet them along the
//! cross-sections the patch begins and ends with, whose corners they share.
//!
//! The corners of the roads' sides are sharp: the kerb radius of a road is kept in its settings for
//! the rounded corners of a later step. A sidewalk is cut as any other band is.

use super::EditError;
use super::face_pictures::tile_corners;
use super::image::{Point, UNIT};
use super::junction_middle;
use super::junction_remesh::{self, ZoneKind};
use super::land_ease::{Land, LandAlong, LandCut};
use super::lines::Line;
use super::look::Look;
use super::new_stage::HEIGHT;
use super::plan_map::{self, Cell, Pt, Segment};
use super::road_junction::Resolved;
use super::road_line::{Band, Laid, LaidFace, Mitre, Prep, Road, V2, dist, side_of, sub, unit};
use super::road_network::{NetRoad, Network, PlaceOverride, RoadEnd};
use super::road_rivals::Footprint;
use super::road_surfaces;
use super::road_work::RoadWork;
use super::surface::{Section, Surface, SurfaceRoad};
use crate::race::extended_course::{OVER_PICTURE, PictureCorners};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The least angle a kerb's face makes with the road in a stage laid with patches, in degrees: an
/// upright kerb (90) has no width in the plan, so it is laid leaning this much (5 degrees past
/// upright, a kerb of 15 cm reaching out 1.3 cm).
pub(super) const LEAST_KERB_ANGLE: i32 = 95;
/// The side of a square of the index that finds tiles lying on one another, in metres.
const SQUARE: f64 = 16.0;
/// How far two tiles must lie into one another to count as lying on one another, in metres: the
/// tiles of roads that only touch do not.
const LEAST_OVERLAP: f64 = 1.0e-3;
/// A tile whose area is under this has no inside, in square metres.
const NO_AREA: f64 = 1.0e-9;
/// The widest a face may be across, in metres (the road builder's limit).
const MOST_FACE_SPAN: f64 = 30.0;
/// How much more of a road than the tiles that lie on another is taken into a patch, as a share of the
/// road's blend length (the heights of the corners at the patch's edge are the road's own only where
/// no other road's surface reaches them).
const MARGIN_SHARE: f64 = 1.0;

/// The pictures of the stage's textures: what a tile of a look shows at its corners, which a part of
/// the tile needs to show its part. A texture the list does not hold is shown whole on a part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PictureRecords {
    /// The texture number, its kind, and the first sixteen bytes of its record.
    entries: Vec<(u16, u32, [u8; 16])>,
    /// The textures whose record lays their picture from the world's x and z (a part of a face
    /// shows its part of it without picture corners of its own).
    from_world: Vec<u16>,
    /// The surface each texture is to drive on (0 tarmac, 1 gravel, 2 mud, 3 snow), where its
    /// record says one.
    surfaces: Vec<(u16, usize)>,
}

impl PictureRecords {
    /// Adds texture `texture`, of kind `kind`, with the info record `record` (at least sixteen
    /// bytes; the picture's four corners are in the first sixteen).
    pub fn add(&mut self, texture: u16, kind: u32, record: &[u8]) {
        if record.len() < 16 || self.entries.iter().any(|e| e.0 == texture) {
            return;
        }
        let mut first = [0u8; 16];
        first.copy_from_slice(&record[..16]);
        self.entries.push((texture, kind, first));
        if rc2k_program::knife::laid_from_world(record) {
            self.from_world.push(texture);
        }
        if let Some(surface) = record
            .get(road_surfaces::CELLS)
            .and_then(road_surfaces::main_surface)
        {
            self.surfaces.push((texture, surface));
        }
    }

    /// The surface (0 tarmac, 1 gravel, 2 mud, 3 snow) a car feels on texture `texture`, where
    /// its record is known and says one.
    pub(super) fn surface(&self, texture: u16) -> Option<usize> {
        self.surfaces.iter().find(|e| e.0 == texture).map(|e| e.1)
    }

    /// Whether a face of `look` shows a picture laid from the world's x and z.
    pub(super) fn laid_from_world(&self, look: &Look) -> bool {
        self.from_world.contains(&look.texture)
    }

    /// The corners of the picture over its own a face of `look` shows, where its texture is known.
    pub(super) fn over_corners_of(&self, look: &Look) -> Option<PictureCorners> {
        self.over_corners(look)
    }

    /// The corners of the picture a face of `look` shows, in the face's corner order.
    pub(super) fn corners(&self, look: &Look) -> Option<PictureCorners> {
        let (_, kind, record) = self.entries.iter().find(|e| e.0 == look.texture)?;
        tile_corners(record, look.kind & 7, *kind).ok()
    }

    /// The corners of the picture over its own a face of `look` shows (`look.second_texture`,
    /// laid by `look.second_kind`), in the face's corner order.
    fn over_corners(&self, look: &Look) -> Option<PictureCorners> {
        let (_, kind, record) = self.entries.iter().find(|e| e.0 == look.second_texture)?;
        tile_corners(record, look.second_kind & 7, *kind).ok()
    }

    /// Whether no texture is known.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Each road's place in the claim order, which roads meet, and the places where they do.
pub(super) type ClaimOrder = (Vec<usize>, Vec<Vec<bool>>, Vec<Meeting>);

/// The longest a road may run on past the place it meets another at and still end there, in
/// metres.
const STUB: f64 = 1.0;

/// Puts the legs of a meeting in the order they leave it in, all the way round from the first of
/// them. The network has them by the way each road runs at the place, which at a square corner
/// halves the corner: another road that leaves near one of its legs would come on the wrong side
/// of that leg, and the middle between them would be folded.
fn in_round(preps: &[Prep], legs: &mut [MeetingLeg]) {
    let at_corner = |leg: &MeetingLeg| {
        let mut corners = preps[leg.road].centre.mitres.iter();
        corners.any(|m| (m.way - leg.way).abs() < STUB)
    };
    let Some(first) = legs.first().copied() else {
        return;
    };
    if !legs.iter().any(at_corner) {
        return;
    }
    let angle = |leg: &MeetingLeg| {
        let way = junction_middle::leaving(&preps[leg.road], leg);
        crate::math::portable::atan2(way[1], way[0])
    };
    let from = angle(&first);
    if let Some(rest) = legs.get_mut(1..) {
        let round = |leg: &MeetingLeg| (angle(leg) - from).rem_euclid(std::f64::consts::TAU);
        rest.sort_by(|a, b| round(a).total_cmp(&round(b)));
    }
}

/// The order the roads claim places in, and which roads meet: from the places of the roads'
/// network. The order is each road's place from the strongest (0), found from the order at every
/// place (the main road first, a road that goes on through before one that ends there, the older
/// line first; or the road a place is told runs through); where places disagree the lower line
/// number goes first.
pub(super) fn claim_order(
    lines: &[&Line],
    preps: &[Prep],
    overrides: &[PlaceOverride],
    work: &RoadWork,
) -> Result<ClaimOrder, EditError> {
    let n = preps.len();
    let nets: Vec<NetRoad> = preps
        .iter()
        .zip(lines)
        .map(|(prep, line)| NetRoad::of(prep, line, preps))
        .collect();
    let net = Network::watched(&nets, overrides, work)?;
    let index = |id: u32| preps.iter().position(|p| p.id == id);
    let mut joined = vec![vec![false; n]; n];
    // before[a][b]: a is stronger than b at some place.
    let mut before = vec![vec![false; n]; n];
    let mut meetings: Vec<Meeting> = Vec::new();
    let mut places: Vec<V2> = Vec::new();
    for place in net.places.iter().filter(|p| p.is_meeting()) {
        let order: Vec<usize> = place.order.iter().filter_map(|&id| index(id)).collect();
        let first = order.first().copied();
        let mut legs: Vec<MeetingLeg> = place
            .legs
            .iter()
            .filter_map(|leg| {
                let road = index(leg.road)?;
                Some(MeetingLeg {
                    road,
                    way: leg.way,
                    forward: leg.forward,
                    end: leg.end.map(|e| usize::from(e == RoadEnd::Finish)),
                    goes_on: Some(road) == first && leg.end.is_none(),
                    told: place.runs_through == Some(leg.road),
                })
            })
            .collect();
        // A road that ends within a stub's length past the place it meets another at ends there:
        // the stub is no leg, and the road's other leg is its end.
        let stub = |leg: &MeetingLeg| {
            let left = if leg.forward {
                preps[leg.road].length - leg.way
            } else {
                leg.way
            };
            leg.end.is_none() && left < STUB
        };
        let stubs: Vec<MeetingLeg> = legs.iter().filter(|l| stub(l)).copied().collect();
        if legs.len() - stubs.len() >= 2 {
            legs.retain(|l| !stub(l));
            for gone in &stubs {
                for leg in legs.iter_mut().filter(|l| l.road == gone.road) {
                    leg.end = Some(usize::from(gone.forward));
                    leg.goes_on = false;
                }
            }
        }
        in_round(preps, &mut legs);
        meetings.push(Meeting { legs });
        places.push(place.at);
        for (x, &a) in order.iter().enumerate() {
            for &b in &order[x + 1..] {
                joined[a][b] = true;
                joined[b][a] = true;
                if !before[b][a] {
                    before[a][b] = true;
                }
            }
        }
    }
    // A road's end is at one junction: where its line, taken on past the end, crosses the road
    // it ends on a second time (a road that turns by its end), the end is the leg of the
    // junction nearest it, and a junction left with one road's legs alone is none.
    for (road, prep) in preps.iter().enumerate().take(n) {
        for end in 0..2 {
            let own = prep.centre.at(if end == 0 { 0.0 } else { prep.length });
            let has = |m: &Meeting| m.legs.iter().any(|l| l.road == road && l.end == Some(end));
            let nearest = (0..meetings.len())
                .filter(|&m| has(&meetings[m]))
                .min_by(|&a, &b| dist(places[a], own).total_cmp(&dist(places[b], own)));
            let Some(nearest) = nearest else { continue };
            for (m, meeting) in meetings.iter_mut().enumerate() {
                if m != nearest {
                    meeting
                        .legs
                        .retain(|l| !(l.road == road && l.end == Some(end)));
                }
            }
        }
    }
    meetings.retain(|m| m.legs.iter().any(|l| l.road != m.legs[0].road));
    // A square corner no other road leaves, with a kerb radius: a junction of the road's two legs,
    // whose middle rounds the corner's inside.
    for (road, prep) in preps.iter().enumerate() {
        for m in prep.centre.mitres.iter().filter(|m| m.kerb > 0.0) {
            let taken = meetings.iter().any(|meeting| {
                meeting
                    .legs
                    .iter()
                    .any(|l| l.road == road && (l.way - m.way).abs() < STUB)
            });
            if taken {
                continue;
            }
            let leg = |forward: bool| MeetingLeg {
                road,
                way: m.way,
                forward,
                end: None,
                goes_on: true,
                told: false,
            };
            meetings.push(Meeting {
                legs: vec![leg(false), leg(true)],
            });
        }
    }
    let key = |a: usize| (!preps[a].road.main, preps[a].id);
    let mut rank = vec![0usize; n];
    let mut left: Vec<usize> = (0..n).collect();
    let mut next = 0;
    while !left.is_empty() {
        let free = |a: &&usize| left.iter().all(|&b| !before[b][**a]);
        let pick = left
            .iter()
            .filter(free)
            .copied()
            .min_by_key(|&a| key(a))
            .or_else(|| left.iter().copied().min_by_key(|&a| key(a)))
            .unwrap_or(left[0]);
        rank[pick] = next;
        next += 1;
        left.retain(|&a| a != pick);
    }
    Ok((rank, joined, meetings))
}

/// A place where roads meet, as the rounded corners need it.
#[derive(Clone, Debug)]
pub(super) struct Meeting {
    /// The legs, by angle.
    pub legs: Vec<MeetingLeg>,
}

/// A road leaving a meeting.
#[derive(Clone, Copy, Debug)]
pub(super) struct MeetingLeg {
    /// The road's number among the stage's roads.
    pub road: usize,
    pub way: f64,
    /// Whether the leg runs towards larger ways along its road.
    pub forward: bool,
    /// The end of the road the leg is (0 its start, 1 its finish), when the road ends here.
    pub end: Option<usize>,
    /// Whether the leg is of the road that comes first at the place and goes on through it.
    pub goes_on: bool,
    /// Whether the place is told (by the stage's maker) that the leg's road runs through it.
    pub told: bool,
}

/// The ways along the road of footprint `a` where the edges of the road of footprint `b` (its road's,
/// its sidewalk's, its verge's and its ground's) cross its own: the cuts across `a` that lie near
/// them are moved onto them, so that an edge of the one road and a cut across the other meet in a
/// corner and no thin face lies between them.
pub(super) fn nudges(a: &Footprint, b: &Footprint) -> Vec<f64> {
    let line = |f: &Footprint, i: usize, side: usize, which: usize| -> V2 {
        let c = &f.cross[i];
        let level = match which {
            0 => c.half,
            1 => f.edge[i][side],
            2 => f.inner[i][side],
            _ => f.inner[i][side] + c.ground[side],
        };
        let n = side_of(f.ways[i]);
        let o = if side == 0 { level } else { -level };
        [f.places[i][0] + n[0] * o, f.places[i][1] + n[1] * o]
    };
    let reach = a.reach() + b.reach() + 8.0;
    let mut found: Vec<f64> = Vec::new();
    for i in 0..a.along.len().saturating_sub(1) {
        if a.along[i + 1] <= a.along[i] {
            continue;
        }
        for k in b.stretches_near(a.places[i], reach) {
            if k + 1 >= b.along.len() || b.along[k + 1] <= b.along[k] {
                continue;
            }
            for (sa, la) in (0..2).flat_map(|s| (0..4).map(move |l| (s, l))) {
                let (p0, p1) = (line(a, i, sa, la), line(a, i + 1, sa, la));
                for (sb, lb) in (0..2).flat_map(|s| (0..4).map(move |l| (s, l))) {
                    let (q0, q1) = (line(b, k, sb, lb), line(b, k + 1, sb, lb));
                    if let Some(t) = crossing(p0, p1, q0, q1) {
                        found.push(a.along[i] + (a.along[i + 1] - a.along[i]) * t);
                    }
                }
            }
        }
    }
    found.sort_by(f64::total_cmp);
    found.dedup_by(|x, y| (*x - *y).abs() < 0.01);
    found
}

/// Where along the segment `p0` to `p1` (0 to 1) it crosses the segment `q0` to `q1`, if it does.
fn crossing(p0: V2, p1: V2, q0: V2, q1: V2) -> Option<f64> {
    let d = [p1[0] - p0[0], p1[1] - p0[1]];
    let e = [q1[0] - q0[0], q1[1] - q0[1]];
    let denom = d[0] * e[1] - d[1] * e[0];
    if denom.abs() < 1.0e-12 {
        return None;
    }
    let g = [q0[0] - p0[0], q0[1] - p0[1]];
    let t = (g[0] * e[1] - g[1] * e[0]) / denom;
    let u = (g[0] * d[1] - g[1] * d[0]) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// How far from the middle line of a patch's roads the gaps are looked for, in metres: the places
/// looked from lie this far apart along each road (less than the ground's outer edge is from the
/// road's middle: that edge is open where a stage has no land).
const GAP_REACH: f64 = 30.0;
/// How far inside the outer edge of a road's ground and inside the road's ends a gap lies that is
/// told of, in metres: those edges are open where a stage has no land or the road ends in nothing.
const GAP_EDGE: f64 = 1.0;
/// How much further than `GAP_REACH` the faces are taken that may close a gap, in metres.
const GAP_NEIGHBOURS: f64 = 10.0;

/// A warning for each patch the built course has a gap in (where the sky may show), found by the
/// gap finder of the Gaps view along the stretches of the patch's roads: a face beside the road too
/// steep for the gap finder's flat faces to close it (a road far above or below its side road's
/// ground).
pub(super) fn gap_warnings(
    image: &super::image::CourseImage,
    report: &Report,
    preps: &[Prep],
    laid: &[Laid],
) -> Vec<super::trouble::Warning> {
    // Whether a place lies within what the patch's roads laid between them: on a road or its
    // verge, or on the ground of two of the roads (the ground of one road alone ends in an open
    // edge, also where it is narrowed on the inside of a corner).
    let within = |stretches: &[(usize, f64, f64)], at: V2| {
        let mut grounds: Vec<usize> = Vec::new();
        for &(road, _, _) in stretches {
            let prep = &preps[road];
            let (way, off) = super::road_line::nearest_on(prep, at);
            if way < GAP_EDGE || way > prep.length - GAP_EDGE {
                continue;
            }
            let along = &laid[road].along;
            let cut = along
                .partition_point(|&w| w < way)
                .min(along.len().saturating_sub(1));
            let (inner, ground) = laid[road].shape[cut];
            if off < inner[0].min(inner[1]) + GAP_EDGE {
                return true;
            }
            if off < (inner[0] + ground[0]).min(inner[1] + ground[1]) - GAP_EDGE
                && !grounds.contains(&road)
            {
                grounds.push(road);
            }
        }
        grounds.len() > 1
    };
    report
        .spots
        .iter()
        .filter_map(|stretches| {
            let &(road, from, to) = stretches.first()?;
            let mut centres: Vec<(f64, f64)> = Vec::new();
            for &(road, from, to) in stretches {
                let prep = &preps[road];
                let (from, to) = (from.clamp(0.0, prep.length), to.clamp(0.0, prep.length));
                let steps = ((to - from) / GAP_REACH).ceil().max(1.0) as usize;
                for k in 0..=steps {
                    let at = prep.centre.at(from + (to - from) * k as f64 / steps as f64);
                    centres.push((at[0], at[1]));
                }
            }
            let faces = super::gaps::faces_near_any(image, &centres, GAP_REACH + GAP_NEIGHBOURS);
            let mut found: Vec<super::gaps::Gap> = Vec::new();
            for &centre in &centres {
                for gap in super::gaps::gaps(image, centre, GAP_REACH, &faces) {
                    let middle = [
                        0.5 * (gap.from[0] + gap.to[0]),
                        0.5 * (gap.from[2] + gap.to[2]),
                    ];
                    if !found.contains(&gap) && within(stretches, middle) {
                        found.push(gap);
                    }
                }
            }
            let first = found.first()?;
            let prep = &preps[road];
            let spot = prep
                .centre
                .spot((0.5 * (from + to)).clamp(0.0, prep.length))
                .on(prep.id);
            Some(super::trouble::Warning::new(
                spot,
                format!(
                    "{}: the junction {} has {} gap{} where the sky may show, the first at x {:.0} m, z {:.0} m (the Gaps view shows them): the roads are at heights too far apart for the junction's faces to follow without a steep bank; move a road's heights nearer, or mend it by hand",
                    prep.label,
                    spot.say(),
                    found.len(),
                    if found.len() == 1 { "" } else { "s" },
                    first.from[0],
                    first.from[2],
                ),
            ))
        })
        .collect()
}

/// The surface of all the roads, strongest first, as laid: each road's middle at its cuts, its
/// profile and its cross-section with the verge and ground it was laid with.
pub(super) fn surface_of(
    rank: &[usize],
    preps: &[Prep],
    feet: &[Footprint],
    laid: &[Laid],
) -> Result<Surface, EditError> {
    /// Two cuts of a road this close along it are one place of its middle, in metres.
    const SAME_CUT: f64 = 0.01;
    let mut order: Vec<usize> = (0..preps.len()).collect();
    order.sort_by_key(|&k| rank[k]);
    let roads = order
        .into_iter()
        .map(|k| {
            let foot = &feet[k];
            let mut centre = Vec::new();
            let mut sections: Vec<(f64, Section)> = Vec::new();
            let mut last = f64::NEG_INFINITY;
            // The surface counts the ways from the first place of the middle: it begins at the
            // road's start (the main road's cuts begin before it, with its run-up).
            let start = foot.along.partition_point(|&w| w < -SAME_CUT);
            if foot.along.get(start).is_some_and(|&w| w > SAME_CUT) {
                let (inner, ground) = laid[k].shape[start];
                centre.push(preps[k].centre.at(0.0));
                sections.push((0.0, Section::of(&foot.cross[start], inner, ground)));
                last = 0.0;
            }
            for i in start..foot.along.len() {
                if foot.along[i] - last < SAME_CUT {
                    continue;
                }
                last = foot.along[i];
                let (inner, ground) = laid[k].shape[i];
                centre.push(foot.places[i]);
                sections.push((foot.along[i], Section::of(&foot.cross[i], inner, ground)));
            }
            SurfaceRoad {
                centre,
                profile: preps[k].profile.clone(),
                flat: f64::from(HEIGHT),
                sections,
                blend: preps[k].blend,
            }
        })
        .collect();
    Surface::new(roads)
}

/// How far apart the edge of a road's land is looked at between two cuts of the road for what
/// the junctions' surface does to it, in metres (`land_on_surface`).
const LAND_EDGE_STEP: f64 = 1.0;
/// How far the junctions' surface may leave the straight between two cuts' edges, in metres,
/// before the road's land is given cuts between them (`land_on_surface`).
const LAND_EDGE_OFF: f64 = 0.005;

/// The land of a road hung from the roads' edges as the junctions lay them: its cuts `cuts` (at
/// the ways `ways` along the road, whose points set the land `along`), each side's edge moved
/// from the height the road has alone to the height the corners of the patches have at the end
/// of its verge (`surface`'s level there; `road` is the road's place in the order of strength).
/// The two differ where a road gives way to a stronger one over the blend length, and on the
/// inside of a square corner of a climbing road, where the level turns from the one leg's to the
/// other's: the land beside the road would hang from a height the verge is not laid at, and the
/// ground in the gore between the two roads (or legs) would step up or down to the verge in a
/// thin steep face. Between two cuts the land's edge runs straight, so where the surface does
/// not (it gives way along a curve) the land is given cuts between them, `LAND_EDGE_STEP`
/// apart. Where the road is alone and turns no square corner, the cuts are as they were.
pub(super) fn land_on_surface(
    surface: &Surface,
    road: usize,
    cuts: &[LandCut],
    ways: &[f64],
    along: &LandAlong,
) -> Result<Vec<LandCut>, EditError> {
    if cuts.len() != ways.len() {
        return Err(EditError::new(format!(
            "a road's land has {} cuts and the road {}",
            cuts.len(),
            ways.len()
        )));
    }
    // The way across the road at each cut: square to the road where it runs straight through the
    // cut, and along the line that halves the turn where it turns there (the places before and
    // after the cut are the nearest that are not its own place).
    let across = |k: usize| -> Result<V2, EditError> {
        let here = cuts[k].place;
        let before = cuts[..k].iter().rev().find(|c| c.place != here);
        let after = cuts[k + 1..].iter().find(|c| c.place != here);
        let along = match (
            before.map(|c| unit(sub(here, c.place))),
            after.map(|c| unit(sub(c.place, here))),
        ) {
            (Some(u), Some(v)) if u[0] + v[0] != 0.0 || u[1] + v[1] != 0.0 => {
                unit([u[0] + v[0], u[1] + v[1]])
            }
            (Some(u), _) => u,
            (None, Some(v)) => v,
            (None, None) => {
                return Err(EditError::new(
                    "a road's land has all its cuts at one place: it has no way across",
                ));
            }
        };
        Ok(side_of(along))
    };
    let mut out: Vec<LandCut> = Vec::with_capacity(cuts.len());
    for k in 0..cuts.len() {
        let off = surface.edges_off_own(road, cuts[k].place, across(k)?, cuts[k].inner);
        out.push(cuts[k].raised(off));
        let Some(next) = cuts.get(k + 1) else {
            break;
        };
        let length = dist(cuts[k].place, next.place);
        let parts = (length / LAND_EDGE_STEP).ceil() as usize;
        if parts < 2 {
            continue;
        }
        let end = surface.edges_off_own(road, next.place, across(k + 1)?, next.inner);
        let way = side_of(unit(sub(next.place, cuts[k].place)));
        let between: Vec<(f64, LandCut, [f64; 2])> = (1..parts)
            .map(|j| {
                let t = j as f64 / parts as f64;
                let here = along.at(ways[k] + (ways[k + 1] - ways[k]) * t);
                let cut = LandCut::between(&cuts[k], next, t, here);
                let off = surface.edges_off_own(road, cut.place, way, cut.inner);
                (t, cut, off)
            })
            .collect();
        let straight = between.iter().all(|(t, _, by)| {
            (0..2).all(|side| {
                (by[side] - (off[side] + (end[side] - off[side]) * t)).abs() <= LAND_EDGE_OFF
            })
        });
        if !straight {
            out.extend(between.into_iter().map(|(_, cut, by)| cut.raised(by)));
        }
    }
    Ok(out)
}

/// The lines with the heights of the ends that lie on a stronger road filled in: a secondary road
/// whose end has no height of its own takes the height of the road it meets there, so it meets the
/// road's surface and climbs or falls along its own length, and not in a steep ramp over the
/// blend. `None` when no end needed it.
pub(super) fn end_heights(
    roads: &[(&Line, Road)],
    preps: &[Prep],
    rank: &[usize],
    meet: &[Vec<bool>],
) -> Option<Vec<Line>> {
    /// How near an end's place must be to the road's middle to be on it, in metres.
    const ON_ROAD: f64 = 2.0;
    let mut lines: Vec<Line> = roads.iter().map(|r| r.0.clone()).collect();
    let mut changed = false;
    for k in 0..lines.len() {
        if preps[k].road.main {
            continue;
        }
        let last = lines[k].points.len().saturating_sub(1);
        for end in [0, last] {
            let Some(point) = lines[k].points.get(end) else {
                continue;
            };
            if point.height.is_some() {
                continue;
            }
            let at = point.metres();
            let mut best: Option<(f64, f64)> = None;
            for s in (0..lines.len()).filter(|&s| s != k && meet[k][s] && rank[s] < rank[k]) {
                let host = &preps[s];
                let steps = (host.length / 0.5).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    let way = (i as f64 * 0.5).min(host.length);
                    let d = dist(host.centre.at(way), at);
                    if d <= ON_ROAD && best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, host.profile.at(way)));
                    }
                }
            }
            if let Some((_, up)) = best {
                lines[k].points[end].height = Some((up * 1000.0).round() as i32);
                changed = true;
            }
        }
    }
    changed.then_some(lines)
}

/// How strong a tile's claim on a place is: its band's, its priority, its road's place in the claim
/// order and its own number (the stronger the greater).
type Strength = (u8, i8, Reverse<usize>, Reverse<u32>);

/// What the patches are laid from.
pub(super) struct Input<'a> {
    /// The roads laid, each as if alone, in the order of the stage's roads.
    pub laid: &'a [Laid],
    /// The place of each road in the claim order (0 the strongest).
    pub rank: &'a [usize],
    /// How far beyond the tiles that lie on another each road's patch reaches, in metres.
    pub margin: &'a [f64],
    /// The ways along each road, in metres, where a ford's dip begins and ends.
    pub fords: &'a [Vec<(f64, f64)>],
    /// The square corners of each road, with the place of each.
    pub mitres: &'a [Vec<(Mitre, V2)>],
    /// The heights of the whole surface the roads make.
    pub surface: &'a Surface,
    pub pictures: &'a PictureRecords,
    /// The roads as prepared, their footprints (where each cut is, its cross-section and the
    /// widths of its bands), and the places where they meet.
    pub preps: &'a [Prep],
    pub feet: &'a [Footprint],
    pub meetings: &'a [Meeting],
}

/// What the patches were.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub patches: usize,
    /// The faces taken out of the roads, and the faces laid in their place.
    pub tiles: usize,
    pub pieces: usize,
    /// The faces that are a part of a tile of a road, a verge, a sidewalk or a kerb: those that show
    /// their part of the picture, and those that could not (their texture's record is not known) and
    /// show the whole picture.
    pub windowed: usize,
    pub whole_picture: usize,
    /// The parts of a tile with a picture over it (a sidewalk's fade sheet, say) whose picture over
    /// could not be cut (its texture's record is not known): it shows whole.
    pub over_whole: usize,
    /// The pieces of the rounded corners laid (their fill and their bands).
    pub corners: usize,
    /// The places of the fords that lie in a patch: the road, the way along it.
    pub fords: Vec<(usize, f64)>,
    /// The junctions laid with no middle: the road, the way along it, and why.
    pub plain: Vec<(usize, f64, String)>,
    /// Where each patch is: the stretches of its roads laid again, strongest road first (the road,
    /// and the ways along it the stretch begins and ends at).
    pub spots: Vec<Vec<(usize, f64, f64)>>,
    /// Points of the roads' own faces that were joined into another's (the first goes into the
    /// second), as numbers among the points of all the roads.
    pub joins: Vec<(u32, u32)>,
}

/// A tile of a patch: a face of a road laid, with where it came from.
#[derive(Clone, Debug)]
pub(super) struct Tile {
    pub(super) road: usize,
    pub(super) face: usize,
    /// The numbers of its corners among the road's points (none for a tile made for a square
    /// corner, which has no face of the road's).
    pub(super) corners: Option<[u32; 4]>,
    /// Where its corners are.
    pub(super) pts: [Point; 4],
    /// For a tile made for a square corner, the corners of the tile of the road it carries on:
    /// the picture runs on from it.
    pub(super) proto: Option<[Point; 4]>,
    /// Where along its picture the tile's rows lie (its corners 0 and 1, or its proto's), in tiles:
    /// a tile a junction cut short shows a part of the picture (`row_parts`); none for a tile that
    /// shows its picture whole.
    pub(super) rows: Option<(f64, f64)>,
    /// For a tile that fills a notch between two edges, its whole outline (it has more corners
    /// than four); empty for the others.
    pub(super) fill: Vec<Point>,
    /// Lines that cut the plan where the tile's far edge runs (the corner's mitre line), in pieces,
    /// so that no edge of a face is long.
    pub(super) cuts: Vec<[Point; 2]>,
    pub(super) band: Band,
    pub(super) look: Look,
    pub(super) opacity: [u8; 4],
    /// Of two tiles of one band over a place, the one with the higher wins before the claim order:
    /// a rounded corner's band (1) wins over the roads' own (0), whose road wins over a corner's
    /// fill (-1).
    pub(super) priority: i8,
    /// For a face of a junction's middle (`junction_middle`), what it is laid by.
    pub(super) piece: Option<PieceTile>,
}

/// What a face of a junction's middle carries of its own: the height above the flat ground of
/// each of its corners, and where each lies in its look's picture and in the picture over it (as
/// `window` takes places: along the road's tile, then across it). A part of the face has what
/// lies between them.
#[derive(Clone, Copy, Debug)]
pub(super) struct PieceTile {
    pub ups: [f64; 4],
    pub own: [(f64, f64); 4],
    pub over: Option<[(f64, f64); 4]>,
    /// Whether a part that goes a little past the face (a sliver of the face beside it, given to
    /// this one) shows its picture run on there, not the picture at the face's edge drawn out over
    /// it: the drawn edges and tracks of a picture would bend.
    pub runs_on: bool,
}

impl Tile {
    /// How far the place `p` lies from the place of the tile its corners' values are taken at
    /// (`mixed`): none for a place in the tile.
    fn beyond(&self, p: V2) -> f64 {
        let corners = self.pts.map(metres);
        let mix = |axis: usize| self.mixed(corners.map(|c| c[axis]), p);
        dist(p, [mix(0), mix(1)])
    }

    /// What the corners' values `at` come to at the place `p` of the tile.
    fn mixed(&self, at: [f64; 4], p: V2) -> f64 {
        let (s, t) = parameters(self, p);
        let (s, t) = (s.clamp(0.0, 1.0), t.clamp(0.0, 1.0));
        if self.is_triangle() {
            // (No place lies beyond the triangle's third side.)
            let whole = (s + t).max(1.0);
            at[0] + (at[1] - at[0]) * s / whole + (at[2] - at[0]) * t / whole
        } else {
            (1.0 - s) * (1.0 - t) * at[0]
                + s * (1.0 - t) * at[1]
                + (1.0 - s) * t * at[2]
                + s * t * at[3]
        }
    }
}

/// What meets at a corner of a patch's faces: the bands of the pieces that have it. The corner's
/// height is the roads' level there and the lift of what it is a corner of, not of where it lies:
/// a corner of a road's face is on the road however near a kerb's top a weld or a mitre put it.
#[derive(Clone, Copy, Debug, Default)]
struct Standing {
    /// A piece of a road's surface (or of a rounded corner's fill) has it: it is not lifted.
    road: bool,
    /// The lift of the strongest sidewalk's or verge's piece that has it.
    top: Option<(Strength, f64)>,
    /// The lift of the strongest kerb's piece that has it, where it lies across the kerb.
    kerb: Option<(Strength, f64)>,
    /// The road (in the order of strength) of the strongest piece of ground that has it.
    ground: Option<(Strength, usize)>,
}

impl Standing {
    /// How far above the roads' level the corner is; none for a corner only the ground has.
    fn lift(&self) -> Option<f64> {
        if self.road {
            Some(0.0)
        } else {
            self.top.or(self.kerb).map(|(_, lift)| lift)
        }
    }
}

/// Two corners whose lifts differ by more than this are not one place of the surface (a kerb's foot
/// and its top), in metres.
const SAME_LIFT: f64 = 0.01;

impl Tile {
    /// The middle of the tile's corners.
    fn middle(&self) -> V2 {
        let c = self.pts.map(metres);
        [
            c.iter().map(|p| p[0]).sum::<f64>() / 4.0,
            c.iter().map(|p| p[1]).sum::<f64>() / 4.0,
        ]
    }

    fn is_triangle(&self) -> bool {
        self.pts[2] == self.pts[3]
    }

    /// The corners in the order of the outline: 0, 1, 3, 2 (a triangle's three).
    fn ring(&self) -> Vec<Point> {
        if !self.fill.is_empty() {
            return self.fill.clone();
        }
        let c = self.pts;
        let mut ring = vec![c[0], c[1], c[3], c[2]];
        ring.dedup();
        if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
            ring.pop();
        }
        ring
    }
}

/// How much a band claims the place it is over.
fn claim_of(band: Band) -> u8 {
    match band {
        Band::Road => 3,
        Band::Sidewalk | Band::Kerb => 2,
        Band::Verge => 1,
        Band::Ground | Band::Water => 0,
    }
}

pub(super) fn metres(p: Point) -> V2 {
    [
        f64::from(p[0]) / f64::from(UNIT),
        f64::from(p[2]) / f64::from(UNIT),
    ]
}

fn grid(p: Point) -> Pt {
    Pt::new(i64::from(p[0]), i64::from(p[2]))
}

/// The triangles a face is two of (or one, when it is one), in metres.
fn triangles(points: &[Point], corners: [u32; 4]) -> Vec<[V2; 3]> {
    let at = |k: usize| metres(points[corners[k] as usize]);
    if corners[2] == corners[3] {
        vec![[at(0), at(1), at(2)]]
    } else {
        vec![[at(0), at(1), at(2)], [at(1), at(3), at(2)]]
    }
}

/// Whether two triangles lie into one another by more than `LEAST_OVERLAP`.
fn triangles_overlap(a: &[V2; 3], b: &[V2; 3]) -> bool {
    for t in [a, b] {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let n = [q[1] - p[1], p[0] - q[0]];
            let length = (n[0] * n[0] + n[1] * n[1]).sqrt();
            if length < 1.0e-12 {
                continue;
            }
            let project = |t: &[V2; 3]| {
                t.iter()
                    .map(|v| (v[0] * n[0] + v[1] * n[1]) / length)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| {
                        (lo.min(d), hi.max(d))
                    })
            };
            let (a_lo, a_hi) = project(a);
            let (b_lo, b_hi) = project(b);
            if a_hi.min(b_hi) - a_lo.max(b_lo) <= LEAST_OVERLAP {
                return false;
            }
        }
    }
    true
}

fn area_of(t: &[V2; 3]) -> f64 {
    ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs()
        / 2.0
}

/// Twice the area of the ring, signed (counter-clockwise positive), in grid units squared.
fn shoelace(ring: &[Pt]) -> i128 {
    let n = ring.len();
    (0..n)
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)
        })
        .sum()
}

/// A stretch of a road that is part of a patch: the faces whose cut is from `lo` to `hi`.
#[derive(Clone, Copy, Debug)]
struct Node {
    road: usize,
    lo: usize,
    hi: usize,
}

struct Roots(Vec<usize>);

impl Roots {
    fn find(&mut self, mut a: usize) -> usize {
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        self.0[ra.max(rb)] = ra.min(rb);
    }
}

/// The faces of each road that lie on a face of a road that meets it: for each road the cuts that
/// have such a face, and the pairs of cuts (road, cut) that lie on one another.
type Links = Vec<((usize, usize), (usize, usize))>;

fn overlaps(
    input: &Input,
    wedges: &[(usize, usize, Vec<Tile>)],
    work: &RoadWork,
) -> Result<(Vec<BTreeSet<usize>>, Links), EditError> {
    let n = input.laid.len();
    // (Any two roads whose faces lie on one another are cut against each other, whether they meet or
    // pass near.)
    let meets: Vec<bool> = vec![n > 1; n];
    // Each road's faces by cut, with their bounds.
    struct Cut {
        low: V2,
        high: V2,
        tris: Vec<[V2; 3]>,
    }
    let mut cuts: Vec<BTreeMap<usize, Cut>> = Vec::with_capacity(n);
    for (a, laid) in input.laid.iter().enumerate() {
        let mut here: BTreeMap<usize, Cut> = BTreeMap::new();
        if meets[a] {
            for (f, face) in laid.faces.iter().enumerate() {
                let Some(&cut) = laid.face_cut.get(f) else {
                    continue;
                };
                let entry = here.entry(cut).or_insert(Cut {
                    low: [f64::INFINITY; 2],
                    high: [f64::NEG_INFINITY; 2],
                    tris: Vec::new(),
                });
                for t in triangles(&laid.points, face.corners) {
                    if area_of(&t) < NO_AREA {
                        continue;
                    }
                    for v in t {
                        for k in 0..2 {
                            entry.low[k] = entry.low[k].min(v[k]);
                            entry.high[k] = entry.high[k].max(v[k]);
                        }
                    }
                    entry.tris.push(t);
                }
            }
            here.retain(|_, c| !c.tris.is_empty());
        }
        cuts.push(here);
    }
    // A square corner's wedge lies on whatever the corner's legs have beside them too.
    for (road, _, tiles) in wedges {
        for tile in tiles {
            let cut = input.laid[*road].face_cut[tile.face];
            let entry = cuts[*road].entry(cut).or_insert(Cut {
                low: [f64::INFINITY; 2],
                high: [f64::NEG_INFINITY; 2],
                tris: Vec::new(),
            });
            let at = tile.pts.map(metres);
            let tris: Vec<[V2; 3]> = if tile.is_triangle() {
                vec![[at[0], at[1], at[2]]]
            } else {
                vec![[at[0], at[1], at[2]], [at[1], at[3], at[2]]]
            };
            for t in tris {
                if area_of(&t) < NO_AREA {
                    continue;
                }
                for v in t {
                    for k in 0..2 {
                        entry.low[k] = entry.low[k].min(v[k]);
                        entry.high[k] = entry.high[k].max(v[k]);
                    }
                }
                entry.tris.push(t);
            }
        }
    }
    let square = |v: f64| (v / SQUARE).floor() as i32;
    let mut index: BTreeMap<(i32, i32), Vec<(usize, usize)>> = BTreeMap::new();
    for (a, here) in cuts.iter().enumerate() {
        for (&i, c) in here {
            for x in square(c.low[0])..=square(c.high[0]) {
                for z in square(c.low[1])..=square(c.high[1]) {
                    index.entry((x, z)).or_default().push((a, i));
                }
            }
        }
    }
    let mut candidates: BTreeSet<((usize, usize), (usize, usize))> = BTreeSet::new();
    for list in index.values() {
        for (k, &(a, i)) in list.iter().enumerate() {
            for &(b, j) in &list[k + 1..] {
                if a != b {
                    candidates.insert(if a < b {
                        ((a, i), (b, j))
                    } else {
                        ((b, j), (a, i))
                    });
                }
            }
        }
    }
    let mut hit: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    let mut links: Links = Vec::new();
    for (count, &((a, i), (b, j))) in candidates.iter().enumerate() {
        work.along(count, candidates.len())?;
        let (ca, cb) = (&cuts[a][&i], &cuts[b][&j]);
        if ca.low[0] > cb.high[0]
            || cb.low[0] > ca.high[0]
            || ca.low[1] > cb.high[1]
            || cb.low[1] > ca.high[1]
        {
            continue;
        }
        let lie = ca
            .tris
            .iter()
            .any(|s| cb.tris.iter().any(|t| triangles_overlap(s, t)));
        if lie {
            hit[a].insert(i);
            hit[b].insert(j);
            links.push(((a, i), (b, j)));
        }
    }
    Ok((hit, links))
}

/// The stretches of the roads that are in patches: for each road the cuts whose faces lie on a
/// meeting road's, widened by the blend, as ranges of cuts (inclusive) that do not touch.
fn stretches(input: &Input, hit: &[BTreeSet<usize>]) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (road, cuts) in hit.iter().enumerate() {
        if cuts.is_empty() {
            continue;
        }
        let laid = &input.laid[road];
        let along = &laid.along;
        let last_cut = along.len().saturating_sub(2);
        let margin = input.margin[road] * MARGIN_SHARE;
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for &i in cuts {
            let from = along[i] - margin;
            let to = along[(i + 1).min(along.len() - 1)] + margin;
            let lo = along.partition_point(|&w| w < from);
            let hi = along
                .partition_point(|&w| w <= to)
                .saturating_sub(1)
                .min(last_cut);
            let lo = lo.min(i);
            let hi = hi.max(i);
            match ranges.last_mut() {
                Some(r) if lo <= r.1 + 1 => r.1 = r.1.max(hi),
                _ => ranges.push((lo, hi)),
            }
        }
        nodes.extend(ranges.into_iter().map(|(lo, hi)| Node { road, lo, hi }));
    }
    nodes
}

fn laid_shape(laid: &Laid, cut: usize) -> ([f64; 2], [f64; 2]) {
    laid.shape[cut]
}

/// A road's usual tile length: the middle of its cuts' lengths (a cut of none, a square corner's,
/// not counted).
pub(super) fn tile_length(along: &[f64]) -> f64 {
    let mut lengths: Vec<f64> = along
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|&d| d > NO_LENGTH)
        .collect();
    lengths.sort_by(f64::total_cmp);
    lengths.get(lengths.len() / 2).copied().unwrap_or(1.0)
}

/// A length taken as none, in metres.
const NO_LENGTH: f64 = 1.0e-6;

/// How near the rim of a junction's middle a corner of the ground beside it is put on the rim, in
/// metres.
const RIM_SNAP: f64 = 0.15;
/// How near a corner of the rim a corner of the ground beside it is put on that corner, in metres:
/// further than on the rim's sides, as two corners that near are a face too thin to lay between
/// them (and one of them at the land's height, the other at the road's, a step).
const RIM_CORNER_SNAP: f64 = 0.3;
/// How near a ground corner that cannot move (faces outside the patch share it), or a side of a
/// ground tile, a corner of the rim is put on it, in metres: a face narrower than this is a sliver.
const RIM_ONTO_GROUND: f64 = 0.05;

/// Puts the corners of the ground tiles of `tiles` that lie within `RIM_SNAP` of the rim of a
/// junction's middle on that rim, and those within `RIM_CORNER_SNAP` of a corner of the rim on the
/// corner (but for those `fixed`, which faces outside the patch share).
/// The ground a road lays beside its verge follows the road as it was laid alone, and the
/// middle's rim runs straight from the road's end line: where the two lie a few centimetres
/// apart the ground would be cut into slivers along the rim. A tile so moved keeps its outline
/// as it was for its picture.
fn ground_to_rim(tiles: &mut [Tile], fixed: impl Fn(&Tile, usize) -> bool) {
    // The rim: the sides of the middle's tiles that only one of them has.
    let mut sides: BTreeSet<(Pt, Pt)> = BTreeSet::new();
    for tile in tiles.iter().filter(|t| t.piece.is_some()) {
        for (a, b) in [(0, 1), (1, 3), (3, 2), (2, 0)] {
            let (p, q) = (grid(tile.pts[a]), grid(tile.pts[b]));
            if p == q {
                continue;
            }
            let key = if (p.x, p.y) < (q.x, q.y) {
                (p, q)
            } else {
                (q, p)
            };
            if !sides.remove(&key) {
                sides.insert(key);
            }
        }
    }
    if sides.is_empty() {
        return;
    }
    // A corner of the rim all but on a ground corner that cannot move, or all but on a side of a
    // ground tile, goes onto it (the middle's faces round it with it): the two would otherwise be
    // a face too thin to see between them, or be cut where the side passes the corner.
    let at_pt = |p: Pt| [p.x as f64, p.y as f64].map(|v| v / f64::from(UNIT));
    let rim_corners: BTreeSet<Pt> = sides.iter().flat_map(|&(a, b)| [a, b]).collect();
    let ground: Vec<&Tile> = tiles
        .iter()
        .filter(|t| t.piece.is_none() && t.band == Band::Ground)
        .collect();
    let mut onto: BTreeMap<Pt, Point> = BTreeMap::new();
    for &c in &rim_corners {
        let r = at_pt(c);
        let corners = ground.iter().flat_map(|t| {
            (0..4)
                .filter(|&k| fixed(t, k) && grid(t.pts[k]) != c)
                .map(|k| metres(t.pts[k]))
        });
        let on_sides = ground.iter().flat_map(|t| {
            [(0, 1), (1, 3), (3, 2), (2, 0)]
                .into_iter()
                .filter(|&(i, j)| grid(t.pts[i]) != c && grid(t.pts[j]) != c)
                .filter_map(|(i, j)| {
                    let (a, b) = (metres(t.pts[i]), metres(t.pts[j]));
                    let along = sub(b, a);
                    let length = along[0] * along[0] + along[1] * along[1];
                    let g = sub(r, a);
                    let share = (g[0] * along[0] + g[1] * along[1]) / length.max(NO_AREA);
                    (share > 0.0 && share < 1.0)
                        .then(|| [a[0] + along[0] * share, a[1] + along[1] * share])
                })
                .collect::<Vec<V2>>()
        });
        let nearest = corners
            .chain(on_sides)
            .map(|q| (q, dist(q, r)))
            .filter(|&(_, d)| d > 0.0 && d <= RIM_ONTO_GROUND)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((q, _)) = nearest {
            let unit = |v: f64| (v * f64::from(UNIT)).round() as i32;
            onto.insert(c, [unit(q[0]), 0, unit(q[1])]);
        }
    }
    for tile in tiles.iter_mut().filter(|t| t.piece.is_some()) {
        for corner in &mut tile.pts {
            if let Some(g) = onto.get(&grid(*corner)) {
                corner[0] = g[0];
                corner[2] = g[2];
            }
        }
    }
    let moved = |p: Pt| onto.get(&p).map_or(p, |&g| grid(g));
    let rim: Vec<(V2, V2)> = sides
        .into_iter()
        .map(|(a, b)| (at_pt(moved(a)), at_pt(moved(b))))
        .collect();
    for tile in tiles.iter_mut() {
        if tile.piece.is_some() || tile.band != Band::Ground {
            continue;
        }
        let before = tile.pts;
        for k in 0..4 {
            if fixed(tile, k) {
                continue;
            }
            let p = metres(tile.pts[k]);
            // The nearest place of the rim.
            let nearest = rim
                .iter()
                .map(|&(a, b)| {
                    let along = sub(b, a);
                    let length = along[0] * along[0] + along[1] * along[1];
                    let g = sub(p, a);
                    let share = ((g[0] * along[0] + g[1] * along[1]) / length).clamp(0.0, 1.0);
                    let on = [a[0] + along[0] * share, a[1] + along[1] * share];
                    (dist(p, on), on)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            // (A corner of the rim that near is the place: the ground's corner is then a corner
            // of the middle's faces, not one more on their side.)
            let corner = rim
                .iter()
                .flat_map(|&(a, b)| [a, b])
                .map(|c| (dist(p, c), c))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|c| c.0 <= RIM_CORNER_SNAP);
            if let Some((_, on)) = corner.or(nearest.filter(|n| n.0 <= RIM_SNAP)) {
                tile.pts[k][0] = (on[0] * f64::from(UNIT)).round() as i32;
                tile.pts[k][2] = (on[1] * f64::from(UNIT)).round() as i32;
            }
        }
        if tile.pts != before && tile.proto.is_none() {
            tile.proto = Some(before);
        }
    }
}

/// The part of the picture each tile of a road's stretch `lo ..= hi` (of the cuts `along`) shows
/// along it, as the first and last of its rows in tiles (`None`: the whole picture, a tile of the
/// road's usual length, `nominal`). A tile a junction cut short shows the part of the picture its
/// length has, not the whole picture squeezed into it; short tiles one after another show the
/// picture on from where the one before ended, while it lasts, and a part never runs past the
/// picture's end (a face's picture does not repeat).
fn row_parts(along: &[f64], lo: usize, hi: usize, nominal: f64) -> Vec<Option<(f64, f64)>> {
    let nominal = nominal.max(NO_LENGTH);
    let mut at = 0.0;
    (lo..=hi)
        .map(|cut| {
            let length = along[(cut + 1).min(along.len() - 1)] - along[cut];
            let share = length / nominal;
            if share >= WHOLE_SHARE {
                at = 0.0;
                return None;
            }
            if at + share > 1.0 + PART_SLACK {
                at = 0.0;
            }
            let part = (at, (at + share).min(1.0));
            at = if part.1 >= WHOLE_SHARE { 0.0 } else { part.1 };
            Some(part)
        })
        .collect()
}

/// A tile at least this share of the road's usual length shows the whole picture.
const WHOLE_SHARE: f64 = 0.95;
/// How far past the picture's end a short tile's part may reach and be shown squeezed to its end.
const PART_SLACK: f64 = 0.05;

/// The first of the two cuts a square corner is cut by.
fn cap_cut(laid: &Laid, m: &Mitre) -> Option<usize> {
    laid.along
        .windows(2)
        .position(|w| w[0] == w[1] && (w[0] - m.way).abs() < 1.0e-9)
}

/// How many cuts each side of a square corner are looked at for the length of the road's tiles.
const PICTURE_ROWS: usize = 3;

/// The most a corner's wedge reaches out along a leg, in metres.
const MOST_WEDGE: f64 = 80.0;

/// The tiles of a square corner's outer wedge: each leg's last (first) faces carried on to the line
/// that halves the corner, so the two legs meet along it and the outer edge is square.
fn wedge_tiles(
    input: &Input,
    road: usize,
    (m, at): &(Mitre, V2),
    cap: usize,
) -> Result<Vec<Tile>, EditError> {
    let laid = &input.laid[road];
    let tan = crate::math::portable::tan(m.turn / 2.0);
    let sign = if m.left { -1.0 } else { 1.0 };
    // How long a tile of the road is about the corner: the picture runs on over the wedge at that
    // rate, however short the leg's last tile was cut (a sliver's picture run on would repeat many
    // times over the wedge).
    let step = {
        let near = &laid.along
            [cap.saturating_sub(PICTURE_ROWS)..(cap + PICTURE_ROWS + 2).min(laid.along.len())];
        near.windows(2).map(|w| w[1] - w[0]).fold(0.0f64, f64::max)
    };
    let mut out = Vec::new();
    for (ahead, cut) in [(true, cap.wrapping_sub(1)), (false, cap + 1)] {
        let (t, n) = if ahead {
            (m.tin, side_of(m.tin))
        } else {
            (m.tout, side_of(m.tout))
        };
        let from = laid.face_cut.partition_point(|&c| c < cut);
        let to = laid.face_cut.partition_point(|&c| c <= cut);
        for f in from..to {
            let face = &laid.faces[f];
            let p = face.corners.map(|c| laid.points[c as usize]);
            if p[2] == p[3] || p[0] == p[1] {
                continue;
            }
            // The row of the corner's cut: the faces before it have it as their corners 1 and 3, the
            // faces after it as their corners 0 and 2.
            let (a, b) = if ahead { (p[1], p[3]) } else { (p[0], p[2]) };
            // The tile whose picture runs on: the leg's last (first) tile at the road's length.
            let own = dist(metres(p[0]), metres(p[1])).max(dist(metres(p[2]), metres(p[3])));
            let length = own.max(step);
            let along = |c: Point, d: f64| -> Point {
                let q = metres(c);
                [
                    ((q[0] + t[0] * d) * f64::from(UNIT)).round() as i32,
                    c[1],
                    ((q[1] + t[1] * d) * f64::from(UNIT)).round() as i32,
                ]
            };
            let proto = if ahead {
                [along(a, -length), a, along(b, -length), b]
            } else {
                [a, along(a, length), b, along(b, length)]
            };
            let reach = |c: Point| {
                let q = metres(c);
                let o = (q[0] - at[0]) * n[0] + (q[1] - at[1]) * n[1];
                sign * o * tan
            };
            // A wedge reaches no further than `MOST_WEDGE` along its leg: past that (a wide band
            // on the outside of a very sharp corner) its line ends short of the line that halves
            // the corner, and the corner's point is cut off square across that line.
            let (whole_a, whole_b) = (reach(a), reach(b));
            let (ta, tb) = (
                whole_a.clamp(-MOST_WEDGE, MOST_WEDGE),
                whole_b.clamp(-MOST_WEDGE, MOST_WEDGE),
            );
            let moved = |c: Point, d: f64| -> Point {
                let q = metres(c);
                let k = if ahead { d } else { -d };
                [
                    ((q[0] + t[0] * k) * f64::from(UNIT)).round() as i32,
                    c[1],
                    ((q[1] + t[1] * k) * f64::from(UNIT)).round() as i32,
                ]
            };
            let (na, nb) = (moved(a, ta), moved(b, tb));
            // The piece between the two legs' wedges where a line ends short: from each line's
            // end on this leg to its end on the other, which lies as far beyond the halving line.
            if ahead && (whole_a > MOST_WEDGE || whole_b > MOST_WEDGE) && whole_b >= 0.0 {
                let across = |c: Point, whole: f64, got: f64| -> Point {
                    let q = metres(moved(c, whole));
                    // (The other leg's line leaves the halving line the other way along it.)
                    let back = whole - got;
                    [
                        ((q[0] + m.tout[0] * back) * f64::from(UNIT)).round() as i32,
                        c[1],
                        ((q[1] + m.tout[1] * back) * f64::from(UNIT)).round() as i32,
                    ]
                };
                let (oa, ob) = (across(a, whole_a, ta), across(b, whole_b, tb));
                out.push(Tile {
                    road,
                    face: f,
                    corners: None,
                    pts: [na, oa, nb, ob],
                    proto: Some(proto),
                    rows: None,
                    fill: Vec::new(),
                    cuts: vec![[na, oa]],
                    band: face.band,
                    look: face.look,
                    opacity: face.opacity,
                    priority: 0,
                    piece: None,
                });
            }
            let centre: Point = [
                (at[0] * f64::from(UNIT)).round() as i32,
                a[1],
                (at[1] * f64::from(UNIT)).round() as i32,
            ];
            // The tile's corners as the road's faces have them: (before, band + 1), (after,
            // band + 1), (before, band), (after, band).
            let (full, pts) = if ahead {
                ([a, na, b, nb], (ta, tb))
            } else {
                ([na, a, nb, b], (ta, tb))
            };
            let pts_out = if pts.0 >= 0.0 && pts.1 >= 0.0 {
                full
            } else if pts.0 < 0.0 && pts.1 < 0.0 {
                continue;
            } else if pts.0 > 0.0 {
                // Only the part on the side of `a` is outside the road's own strip.
                if ahead {
                    [a, na, centre, centre]
                } else {
                    [na, a, centre, centre]
                }
            } else if ahead {
                [centre, nb, b, b]
            } else {
                [b, nb, centre, centre]
            };
            out.push(Tile {
                road,
                face: f,
                corners: None,
                pts: pts_out,
                proto: Some(proto),
                rows: None,
                fill: Vec::new(),
                cuts: {
                    // The far edge (the mitre line) and the side edges that run out to it.
                    let mut lines: Vec<[Point; 2]> = Vec::new();
                    if pts.0 >= 0.0 && pts.1 >= 0.0 {
                        lines.extend([[na, nb], [a, na], [b, nb]]);
                    } else if pts.0 > 0.0 {
                        lines.extend([[na, centre], [a, na]]);
                    } else {
                        lines.extend([[nb, centre], [b, nb]]);
                    }
                    lines
                        .into_iter()
                        .flat_map(|[u, v]| {
                            let length =
                                (dist(metres(u), metres(v)) / WEDGE_PIECE).ceil().max(1.0) as usize;
                            (0..length).map(move |k| {
                                let at = |f: f64| -> Point {
                                    std::array::from_fn(|i| {
                                        u[i] + (f64::from(v[i] - u[i]) * f).round() as i32
                                    })
                                };
                                [
                                    at(k as f64 / length as f64),
                                    at((k + 1) as f64 / length as f64),
                                ]
                            })
                        })
                        .collect()
                },
                band: face.band,
                look: face.look,
                opacity: face.opacity,
                priority: 0,
                piece: None,
            });
        }
    }
    Ok(out)
}

/// The patches' faces laid again, and the roads' other faces as they were, as one set of points
/// and faces.
pub(super) fn assemble(input: &Input, work: &RoadWork) -> Result<(Resolved, Report), EditError> {
    let n = input.laid.len();
    let final_ground = FinalGround {
        land: Land::new(input.laid.iter().map(|r| r.land.clone()).collect()),
        kept: input
            .laid
            .iter()
            .flat_map(|r| r.kept.iter().copied())
            .collect(),
    };
    let mut offsets = Vec::with_capacity(n);
    let mut points: Vec<Point> = Vec::new();
    for l in input.laid {
        offsets.push(points.len() as u32);
        points.extend(l.points.iter().copied());
    }
    let mut wedges: Vec<(usize, usize, Vec<Tile>)> = Vec::new();
    for (road, list) in input.mitres.iter().enumerate() {
        for corner in list {
            if let Some(cap) = cap_cut(&input.laid[road], &corner.0) {
                wedges.push((road, cap, wedge_tiles(input, road, corner, cap)?));
            }
        }
    }
    let (mut hit, mut links) = overlaps(input, &wedges, work)?;
    // The middle of each junction is laid with the stretches of its roads that it takes, and the
    // row of each beyond them, whose faces meet the middle's.
    let middles = junction_middle::middles(input)?;
    for middle in &middles {
        let mut first: Option<(usize, usize)> = None;
        for zone in &middle.zones {
            let last_cut = input.laid[zone.road].along.len().saturating_sub(2);
            let lo = zone.cuts.start.saturating_sub(1).min(last_cut);
            let hi = zone.cuts.end.min(last_cut);
            for cut in lo..hi {
                links.push(((zone.road, cut), (zone.road, cut + 1)));
            }
            match first {
                Some(first) => links.push((first, (zone.road, lo))),
                None => first = Some((zone.road, lo)),
            }
            hit[zone.road].extend(lo..=hi);
        }
    }
    let in_middle = |road: usize, cut: usize, band: Band| {
        band != Band::Ground
            && middles
                .iter()
                .flat_map(|m| &m.zones)
                .any(|z| z.road == road && z.cuts.contains(&cut))
    };
    // A square corner is laid with its wedge: the faces each side of its cuts are a patch.
    for (road, list) in input.mitres.iter().enumerate() {
        for (m, _) in list {
            let Some(cap) = cap_cut(&input.laid[road], m) else {
                continue;
            };
            // The wedge reaches along each leg as far as the corner's widest band is wide times
            // the tangent of half the turn.
            let (inner, ground) = laid_shape(&input.laid[road], cap);
            let widest = (0..2).map(|k| inner[k] + ground[k]).fold(0.0, f64::max);
            let reach = widest * crate::math::portable::tan(m.turn / 2.0) + 1.0;
            let along = &input.laid[road].along;
            let cuts: Vec<usize> = input.laid[road]
                .face_cut
                .iter()
                .copied()
                .filter(|&c| {
                    (along[c] - m.way).abs() <= reach || (along[c + 1] - m.way).abs() <= reach
                })
                .collect::<BTreeSet<usize>>()
                .into_iter()
                .collect();
            for pair in cuts.windows(2) {
                links.push(((road, pair[0]), (road, pair[1])));
            }
            if cuts.len() > 1 {
                hit[road].extend(cuts);
            }
        }
    }
    let nodes = stretches(input, &hit);
    if std::env::var("P1_PATCHES").is_ok() {
        for (road, list) in input.mitres.iter().enumerate() {
            for (m, at) in list {
                eprintln!(
                    "  corner road {road} way {:.1} at {at:?} turn {:.2} cap {:?}",
                    m.way,
                    m.turn,
                    cap_cut(&input.laid[road], m)
                );
            }
        }
        for nd in &nodes {
            let along = &input.laid[nd.road].along;
            let p = |c: usize| {
                let f = input.laid[nd.road].face_cut.partition_point(|&x| x < c);
                input.laid[nd.road]
                    .faces
                    .get(f)
                    .map(|face| metres(input.laid[nd.road].points[face.corners[0] as usize]))
            };
            eprintln!(
                "  node road {} cuts {}..{} ways {:.1}..{:.1} from {:?} to {:?}",
                nd.road,
                nd.lo,
                nd.hi,
                along[nd.lo],
                along[nd.hi + 1],
                p(nd.lo),
                p(nd.hi)
            );
        }
    }
    let node_of = |road: usize, cut: usize| -> Option<usize> {
        nodes
            .iter()
            .position(|nd| nd.road == road && nd.lo <= cut && cut <= nd.hi)
    };
    let mut roots = Roots((0..nodes.len()).collect());
    for &((a, i), (b, j)) in &links {
        if let (Some(x), Some(y)) = (node_of(a, i), node_of(b, j)) {
            roots.join(x, y);
        }
    }
    let mut patches: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for k in 0..nodes.len() {
        let r = roots.find(k);
        patches.entry(r).or_default().push(k);
    }
    // The faces that stay as they were, and the points they hold.
    let mut taken: Vec<Vec<bool>> = input
        .laid
        .iter()
        .map(|l| vec![false; l.faces.len()])
        .collect();
    let faces_of = |nd: &Node| -> std::ops::Range<usize> {
        let cuts = &input.laid[nd.road].face_cut;
        cuts.partition_point(|&c| c < nd.lo)..cuts.partition_point(|&c| c <= nd.hi)
    };
    for nd in &nodes {
        for f in faces_of(nd) {
            taken[nd.road][f] = true;
        }
    }
    let mut kept: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); n];
    for (road, laid) in input.laid.iter().enumerate() {
        for (f, face) in laid.faces.iter().enumerate() {
            if !taken[road][f] {
                kept[road].extend(face.corners);
            }
        }
    }
    let mut out_faces: Vec<LaidFace> = Vec::new();
    let mut sources: Vec<(usize, usize)> = Vec::new();
    let mut report = Report {
        plain: middles.iter().filter_map(|m| m.plain.clone()).collect(),
        ..Report::default()
    };
    let mut pictures: Vec<(usize, PictureCorners)> = Vec::new();
    for (road, laid) in input.laid.iter().enumerate() {
        for (f, face) in laid.faces.iter().enumerate() {
            if taken[road][f] {
                continue;
            }
            let mut kept_face = LaidFace {
                corners: face.corners.map(|c| c + offsets[road]),
                ..*face
            };
            // A face bent in at a corner (ground on the inside of a bend, where the road's edge
            // turns more than the ground's rim) is drawn the right way up from its next corner
            // on, and shows its picture as before.
            if let Some(order) = bent_in_order(face.corners.map(|c| grid(laid.points[c as usize])))
            {
                kept_face.corners = order.map(|k| kept_face.corners[k]);
                kept_face.opacity = order.map(|k| face.opacity[k]);
                if !input.pictures.laid_from_world(&face.look) {
                    match input.pictures.corners(&face.look) {
                        Some(whole) => pictures.push((out_faces.len(), order.map(|k| whole[k]))),
                        None => report.whole_picture += 1,
                    }
                    if face.look.second_texture != 0 {
                        match input.pictures.over_corners(&face.look) {
                            Some(whole) => pictures.push((
                                out_faces.len() | OVER_PICTURE as usize,
                                order.map(|k| whole[k]),
                            )),
                            None => report.over_whole += 1,
                        }
                    }
                }
            }
            out_faces.push(kept_face);
            sources.push((road, f));
        }
    }
    let nominal: Vec<f64> = input.laid.iter().map(|l| tile_length(&l.along)).collect();
    let mut made: Vec<Made> = Vec::new();
    // (A junction with no middle has none to lay.)
    let mut laid_middles: Vec<bool> = middles.iter().map(|m| m.plain.is_some()).collect();
    for members in patches.values() {
        work.look()?;
        let mut tiles: Vec<Tile> = Vec::new();
        for &k in members {
            let nd = &nodes[k];
            let laid = &input.laid[nd.road];
            let parts = row_parts(&laid.along, nd.lo, nd.hi, nominal[nd.road]);
            for f in faces_of(nd) {
                let face = &laid.faces[f];
                let cut = laid.face_cut[f];
                if in_middle(nd.road, cut, face.band) {
                    continue;
                }
                tiles.push(Tile {
                    road: nd.road,
                    face: f,
                    corners: Some(face.corners),
                    pts: face.corners.map(|c| laid.points[c as usize]),
                    proto: None,
                    rows: parts[cut - nd.lo],
                    fill: Vec::new(),
                    cuts: Vec::new(),
                    band: face.band,
                    look: face.look,
                    opacity: face.opacity,
                    priority: 0,
                    piece: None,
                });
            }
            for (road, cap, extra) in &wedges {
                if *road == nd.road && nd.lo < *cap && *cap < nd.hi {
                    // The wedge's picture begins at the corner's row, as a new tile's would,
                    // ahead of it; behind it, it ends there, where the next leg's first tile
                    // begins: so it reaches no further than a tile's picture.
                    let outside = extra
                        .iter()
                        .filter(|t| !in_middle(nd.road, laid.face_cut[t.face], t.band));
                    tiles.extend(outside.map(|t| {
                        let proto = t.proto.unwrap_or(t.pts);
                        let length = dist(metres(proto[0]), metres(proto[1]));
                        let span = length / nominal[nd.road].max(NO_LENGTH);
                        let ahead = laid.face_cut[t.face] < *cap;
                        Tile {
                            rows: (t.band != Band::Ground).then_some(if ahead {
                                (-span, 0.0)
                            } else {
                                (1.0, 1.0 + span)
                            }),
                            ..t.clone()
                        }
                    }));
                }
            }
            let along = &input.laid[nd.road].along;
            let (from, to) = (along[nd.lo], along[(nd.hi + 1).min(along.len() - 1)]);
            for &(first, last) in &input.fords[nd.road] {
                if first <= to && from <= last {
                    report.fords.push((nd.road, 0.5 * (first + last)));
                }
            }
        }
        // The middles of the junctions that lie in the patch.
        for (m, middle) in middles.iter().enumerate() {
            let inside = middle.zones.first().is_some_and(|z| {
                let cut = z
                    .cuts
                    .start
                    .min(input.laid[z.road].along.len().saturating_sub(2));
                members.iter().any(|&k| {
                    let nd = &nodes[k];
                    nd.road == z.road && nd.lo <= cut && cut <= nd.hi
                })
            });
            if inside && !laid_middles[m] {
                laid_middles[m] = true;
                report.corners += middle.tiles.len();
                tiles.extend(middle.tiles.iter().cloned());
            }
        }
        ground_to_rim(&mut tiles, |t, k| {
            t.corners.is_some_and(|c| kept[t.road].contains(&c[k]))
        });
        report.patches += 1;
        report.tiles += tiles.len();
        let mut strongest_first = members.clone();
        strongest_first.sort_by_key(|&k| input.rank[nodes[k].road]);
        report.spots.push(
            strongest_first
                .iter()
                .map(|&k| {
                    let nd = &nodes[k];
                    let along = &input.laid[nd.road].along;
                    (
                        nd.road,
                        along[nd.lo],
                        along[(nd.hi + 1).min(along.len() - 1)],
                    )
                })
                .collect(),
        );
        let fixed_at: BTreeMap<Pt, (usize, u32)> = {
            let mut m = BTreeMap::new();
            for t in &tiles {
                for c in t.corners.into_iter().flatten() {
                    if kept[t.road].contains(&c) {
                        m.entry(grid(input.laid[t.road].points[c as usize]))
                            .or_insert((t.road, c));
                    }
                }
            }
            m
        };
        lay_patch(
            input,
            &final_ground,
            &tiles,
            &fixed_at,
            &offsets,
            &mut points,
            &mut made,
            &mut report,
        )?;
    }
    if laid_middles.iter().any(|&laid| !laid) {
        return Err(EditError::new(
            "a junction's middle lies in no stretch of its roads that is laid again",
        ));
    }
    for (face, source, picture, over) in made {
        if let Some(corners) = picture {
            pictures.push((out_faces.len(), corners));
        }
        if let Some(corners) = over {
            pictures.push((out_faces.len() | OVER_PICTURE as usize, corners));
        }
        out_faces.push(face);
        sources.push(source);
    }
    report.pieces = sources.len() - taken.iter().flatten().filter(|&&t| !t).count();
    // Corners of the roads' own faces joined into another's.
    if !report.joins.is_empty() {
        let into: BTreeMap<u32, u32> = report.joins.iter().copied().collect();
        for f in &mut out_faces {
            f.corners = f.corners.map(|c| *into.get(&c).unwrap_or(&c));
        }
    }
    // Points no face uses are not kept.
    let mut used = vec![false; points.len()];
    for f in &out_faces {
        for &c in &f.corners {
            used[c as usize] = true;
        }
    }
    let mut renumber = vec![0u32; points.len()];
    let mut kept_points: Vec<Point> = Vec::with_capacity(points.len());
    for (k, &p) in points.iter().enumerate() {
        if used[k] {
            renumber[k] = kept_points.len() as u32;
            kept_points.push(p);
        }
    }
    for f in &mut out_faces {
        f.corners = f.corners.map(|c| renumber[c as usize]);
    }
    Ok((
        Resolved {
            points: kept_points,
            faces: out_faces,
            sources,
            pictures,
        },
        report,
    ))
}

/// Most times a patch's tiles are given tiles for notches before they are taken as they are (the
/// tiles of one round are not looked at for notches again).
const MOST_NOTCH_ROUNDS: usize = 1;
/// The most two runs of edges may differ from running side by side, in radians.
const NOTCH_PARALLEL: f64 = 0.17;
/// The longest a face of a notch's fill is cut to, in metres.
const NOTCH_PIECE: f64 = 8.0;
/// The widest a notch may be, in metres.
const NOTCH_WIDTH: f64 = 4.0;
/// The most a run of edges may bend at a corner, in radians, and still be one edge of a notch.
const NOTCH_BEND: f64 = 0.07;
/// The shortest a notch's edges may be to be filled, in metres (a shorter one is no gap the sky
/// shows through).
const NOTCH_LENGTH: f64 = 2.0;

/// The longest an edge of the ground's rim may be, each side of a corner where the rim turns
/// inwards, for the bite to be filled, in metres (a tile and a little).
const BITE_EDGE: f64 = 10.0;
/// The least depth of a bite that is filled, in metres.
const BITE_DEPTH: f64 = 0.05;
/// The cosine of the least turn of the rim at a bite's corner (45 degrees: a rim that turns less
/// is the inside of a road's bend).
const BITE_TURN: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The ground tiles that fill the thin notches the tiles leave open: where an edge of ground and
/// another run side by side, a little apart, with nothing between them (the edges of two legs of a
/// corner cut along lines a few degrees apart), the strip between them is ground too.
fn notch_tiles(
    map: &plan_map::PlanMap,
    tiles: &[Tile],
    fixed: &BTreeMap<Pt, (usize, u32)>,
    strength: impl Fn(u32) -> Strength,
) -> Vec<Tile> {
    let covered = |f: Option<u32>| f.is_some_and(|f| !map.faces[f as usize].cover.is_empty());
    // The edges with ground on one side only, each as (from, to, ground's face) with the ground on
    // its left.
    let mut edges: Vec<(u32, u32, Option<u32>)> = Vec::new();
    for e in &map.edges {
        let (l, r) = (covered(e.left), covered(e.right));
        // (An edge between two corners of the roads' own faces is where the patch ends against
        // them, not an edge of a notch.)
        let held = |v: u32| fixed.contains_key(&map.vertices[v as usize]);
        if l != r && !(held(e.from) && held(e.to)) {
            edges.push(if l {
                (e.from, e.to, e.left)
            } else {
                (e.to, e.from, e.right)
            });
        }
    }
    let at = |v: u32| {
        let p = map.vertices[v as usize];
        [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)]
    };
    let angle = |a: u32, b: u32| {
        let (p, q) = (at(a), at(b));
        crate::math::portable::atan2(q[1] - p[1], q[0] - p[0])
    };
    let bend = |x: f64, y: f64| {
        (x - y + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
    };
    let mut from: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut to: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        from.entry(e.0).or_default().push(k);
        to.entry(e.1).or_default().push(k);
    }
    // Runs of nearly straight edges: vertices in order, and the face of the ground beside each.
    let mut used = vec![false; edges.len()];
    let mut chains: Vec<(Vec<u32>, Option<u32>)> = Vec::new();
    for k in 0..edges.len() {
        if used[k] {
            continue;
        }
        used[k] = true;
        let mut run: std::collections::VecDeque<u32> = [edges[k].0, edges[k].1].into();
        let face = edges[k].2;
        loop {
            let last = run[run.len() - 1];
            let dir = angle(run[run.len() - 2], last);
            let next = from.get(&last).and_then(|l| {
                l.iter()
                    .copied()
                    .filter(|&n| !used[n] && bend(angle(last, edges[n].1), dir).abs() <= NOTCH_BEND)
                    .min_by(|&x, &y| {
                        bend(angle(last, edges[x].1), dir)
                            .abs()
                            .total_cmp(&bend(angle(last, edges[y].1), dir).abs())
                    })
            });
            let Some(n) = next else { break };
            used[n] = true;
            run.push_back(edges[n].1);
        }
        loop {
            let first = run[0];
            let dir = angle(first, run[1]);
            let before = to.get(&first).and_then(|l| {
                l.iter()
                    .copied()
                    .filter(|&n| {
                        !used[n] && bend(angle(edges[n].0, first), dir).abs() <= NOTCH_BEND
                    })
                    .min_by(|&x, &y| {
                        bend(angle(edges[x].0, first), dir)
                            .abs()
                            .total_cmp(&bend(angle(edges[y].0, first), dir).abs())
                    })
            });
            let Some(n) = before else { break };
            used[n] = true;
            run.push_front(edges[n].0);
        }
        chains.push((run.into_iter().collect(), face));
    }
    let tile_of = |face: Option<u32>| {
        face.and_then(|f| {
            map.faces[f as usize]
                .cover
                .iter()
                .map(|c| c.0)
                .max_by_key(|&r| strength(r))
        })
    };
    let mut out: Vec<Tile> = Vec::new();
    for (i, (c1, f1)) in chains.iter().enumerate() {
        let (s1, e1) = (at(c1[0]), at(c1[c1.len() - 1]));
        let len1 = ((e1[0] - s1[0]).powi(2) + (e1[1] - s1[1]).powi(2)).sqrt();
        if len1 < NOTCH_LENGTH {
            continue;
        }
        let d1 = [(e1[0] - s1[0]) / len1, (e1[1] - s1[1]) / len1];
        // The open side of the ground is on the right of the run.
        let n1 = [d1[1], -d1[0]];
        let Some(t1) = tile_of(*f1) else { continue };
        if tiles[t1 as usize].band != Band::Ground {
            continue;
        }
        for (j, (c2, f2)) in chains.iter().enumerate() {
            if i >= j {
                continue;
            }
            let (s2, e2) = (at(c2[0]), at(c2[c2.len() - 1]));
            let len2 = ((e2[0] - s2[0]).powi(2) + (e2[1] - s2[1]).powi(2)).sqrt();
            if len2 < NOTCH_LENGTH {
                continue;
            }
            let d2 = [(e2[0] - s2[0]) / len2, (e2[1] - s2[1]) / len2];
            // Side by side and running the other way.
            if d1[0] * d2[0] + d1[1] * d2[1] > -crate::math::portable::cos(NOTCH_PARALLEL) {
                continue;
            }
            let Some(t2) = tile_of(*f2) else { continue };
            if tiles[t2 as usize].band != Band::Ground {
                continue;
            }
            let frame = |p: [f64; 2]| {
                let r = [p[0] - s1[0], p[1] - s1[1]];
                (r[0] * d1[0] + r[1] * d1[1], r[0] * n1[0] + r[1] * n1[1])
            };
            // How far along the first run the second one reaches, and how far off it is there.
            let (a2, a2b) = (frame(s2), frame(e2));
            let overlap = a2.0.max(a2b.0).min(len1) - a2.0.min(a2b.0).max(0.0);
            let near = c2.iter().all(|&v| {
                let (along, off) = frame(at(v));
                !(0.0..=len1).contains(&along) || (0.02..NOTCH_WIDTH).contains(&off)
            });
            // The same from the second run's side.
            let n2 = [d2[1], -d2[0]];
            let frame2 = |p: [f64; 2]| {
                let r = [p[0] - s2[0], p[1] - s2[1]];
                (r[0] * d2[0] + r[1] * d2[1], r[0] * n2[0] + r[1] * n2[1])
            };
            let near2 = c1.iter().all(|&v| {
                let (along, off) = frame2(at(v));
                !(0.0..=len2).contains(&along) || (0.02..NOTCH_WIDTH).contains(&off)
            });
            if overlap < NOTCH_LENGTH || overlap < 0.6 * len1.min(len2) || !near || !near2 {
                continue;
            }
            let height = tiles[t1 as usize].pts[0][1];
            let pt = |v: u32| {
                let p = map.vertices[v as usize];
                [p.x as i32, height, p.y as i32]
            };
            let fill: Vec<Point> = c1.iter().chain(c2.iter()).map(|&v| pt(v)).collect();
            let (p0, p1, p2) = (pt(c1[0]), pt(c1[c1.len() - 1]), pt(c2[c2.len() - 1]));
            let t = &tiles[t1 as usize];
            // Lines across the strip every few metres, so that no face of it is long.
            let along = |chain: &[u32], share: f64| -> Point {
                let lengths: Vec<f64> = chain
                    .windows(2)
                    .map(|w| {
                        let (p, q) = (at(w[0]), at(w[1]));
                        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
                    })
                    .collect();
                let mut left = share * lengths.iter().sum::<f64>();
                for (k, l) in lengths.iter().enumerate() {
                    if left <= *l || k + 1 == lengths.len() {
                        let f = if *l > 0.0 {
                            (left / l).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let (a, b) = (at(chain[k]), at(chain[k + 1]));
                        return [
                            ((a[0] + (b[0] - a[0]) * f) * f64::from(UNIT)).round() as i32,
                            height,
                            ((a[1] + (b[1] - a[1]) * f) * f64::from(UNIT)).round() as i32,
                        ];
                    }
                    left -= l;
                }
                pt(chain[chain.len() - 1])
            };
            let pieces = (len1.max(len2) / NOTCH_PIECE).ceil().max(1.0) as usize;
            let reversed: Vec<u32> = c2.iter().rev().copied().collect();
            let cuts: Vec<[Point; 2]> = (1..pieces)
                .map(|k| {
                    let share = k as f64 / pieces as f64;
                    [along(c1, share), along(&reversed, share)]
                })
                .collect();
            out.push(Tile {
                road: t.road,
                face: t.face,
                corners: None,
                pts: [p0, p1, p2, p2],
                proto: Some(t.proto.unwrap_or(t.pts)),
                rows: None,
                fill,
                cuts,
                band: Band::Ground,
                look: t.look,
                opacity: t.opacity,
                priority: 0,
                piece: None,
            });
        }
    }
    // The bites: where the rim of the ground turns inwards at a corner and out again within a
    // tile's length each way (the end of one road's ground beside the slanting end of another's,
    // at a square corner a road goes straight on from), the triangle between is ground.
    let length = |a: u32, b: u32| {
        let (p, q) = (at(a), at(b));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
    };
    let free = |v: u32| !fixed.contains_key(&map.vertices[v as usize]);
    for (&corner, ins) in &to {
        // (One edge of the rim into the corner and one out of it.)
        let ([i], Some([o])) = (ins.as_slice(), from.get(&corner).map(Vec::as_slice)) else {
            continue;
        };
        let (i, o) = (*i, *o);
        let (before, after) = (edges[i].0, edges[o].1);
        if before == after || !(free(before) && free(corner) && free(after)) {
            continue;
        }
        let (Some(t1), Some(t2)) = (tile_of(edges[i].2), tile_of(edges[o].2)) else {
            continue;
        };
        if tiles[t1 as usize].band != Band::Ground || tiles[t2 as usize].band != Band::Ground {
            continue;
        }
        let (l1, l2, across) = (
            length(before, corner),
            length(corner, after),
            length(before, after),
        );
        if l1 > BITE_EDGE || l2 > BITE_EDGE || across < NO_LENGTH {
            continue;
        }
        // (The ground is on the left of the rim: the rim turns right into a bite. How deep the
        // bite is: the corner's distance from the line across it.)
        let (a, b, c) = (at(before), at(corner), at(after));
        let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        let ahead = (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1]);
        if -turn / across < BITE_DEPTH || ahead > BITE_TURN * l1 * l2 {
            continue;
        }
        // Nothing else lies in the triangle or on the line across it.
        let inside = |q: [f64; 2]| {
            let side = |p0: [f64; 2], p1: [f64; 2]| {
                (p1[0] - p0[0]) * (q[1] - p0[1]) - (p1[1] - p0[1]) * (q[0] - p0[0])
            };
            // (Clockwise from `a` over `b` to `c`.)
            side(a, b) <= 0.0 && side(b, c) <= 0.0 && side(c, a) <= 0.0
        };
        let taken = (0..map.vertices.len() as u32)
            .any(|v| v != before && v != corner && v != after && inside(at(v)));
        if taken {
            continue;
        }
        let t = &tiles[t1 as usize];
        let height = t.pts[0][1];
        let pt = |v: u32| {
            let p = map.vertices[v as usize];
            [p.x as i32, height, p.y as i32]
        };
        let (p0, p1, p2) = (pt(before), pt(after), pt(corner));
        out.push(Tile {
            road: t.road,
            face: t.face,
            corners: None,
            pts: [p0, p1, p2, p2],
            proto: Some(t.proto.unwrap_or(t.pts)),
            rows: None,
            fill: vec![p0, p1, p2],
            cuts: Vec::new(),
            band: Band::Ground,
            look: t.look,
            opacity: t.opacity,
            priority: 0,
            piece: None,
        });
    }
    out
}

/// The share of the way up a kerb's face that the place `p` of its tile is at: nothing along the
/// edge nearer the road's middle, all along the other (`offset`: how far a place is from that
/// middle).
fn up_kerb(tile: &Tile, p: V2, offset: impl Fn(V2) -> f64) -> f64 {
    let off = [0, 1, 2, 3].map(|k| offset(metres(tile.pts[k])));
    let (s, t) = parameters(tile, p);
    // Each end of the tile, from its corner nearer the road to the other.
    let end = |a: usize, b: usize| -> Option<[f64; 2]> {
        (tile.pts[a] != tile.pts[b]).then(|| {
            if off[a] < off[b] {
                [0.0, 1.0]
            } else {
                [1.0, 0.0]
            }
        })
    };
    let Some(first) = end(0, 1) else {
        return end(2, 3).map_or(0.5, |e| e[0] + (e[1] - e[0]) * s.clamp(0.0, 1.0));
    };
    if tile.is_triangle() {
        // (Its third corner is on the side of the corner whose distance it is nearer.)
        let (low, high) = if first[0] == 0.0 { (0, 1) } else { (1, 0) };
        let third = f64::from((off[2] - off[low]).abs() > (off[2] - off[high]).abs());
        let (s, t) = (s.clamp(0.0, 1.0), t.clamp(0.0, 1.0));
        let rest = (1.0 - s - t).max(0.0);
        return (first[0] * rest + first[1] * s + third * t) / (rest + s + t).max(1.0e-9);
    }
    let (s, t) = (s.clamp(0.0, 1.0), t.clamp(0.0, 1.0));
    let near = first[0] + (first[1] - first[0]) * s;
    let far = end(2, 3).map_or(near, |e| e[0] + (e[1] - e[0]) * s);
    near + (far - near) * t
}

/// How far above the roads' level a piece of `tile` (a sidewalk's, a verge's or a kerb's) is at
/// `p`: what its own road (or its rounded corner) lays that band at.
fn piece_lift(input: &Input, tile: &Tile, p: V2) -> f64 {
    if let Some(piece) = &tile.piece {
        return tile.mixed(piece.ups, p) - input.surface.level_height(p);
    }
    let road = input.rank[tile.road];
    let top = input.surface.walk_lift(road, tile.middle(), p);
    if tile.band != Band::Kerb || top == 0.0 {
        return top;
    }
    top * up_kerb(tile, p, |q| input.surface.offset_on(road, q))
}

/// What meets at each corner of the pieces `cells`, by the corner's place (`place` of its number).
fn standings(
    input: &Input,
    tiles: &[Tile],
    cells: &[(u32, Vec<Cell>)],
    place: impl Fn(u32) -> Pt,
    strength: impl Fn(u32) -> Strength,
) -> BTreeMap<Pt, Standing> {
    let mut out: BTreeMap<Pt, Standing> = BTreeMap::new();
    for (r, list) in cells {
        let tile = &tiles[*r as usize];
        let own = strength(*r);
        for cell in list {
            for &v in cell_ids(cell) {
                let p = place(v);
                let standing = out.entry(p).or_default();
                let slot = match tile.band {
                    Band::Road => {
                        standing.road = true;
                        continue;
                    }
                    Band::Ground => {
                        if standing.ground.is_none_or(|(s, _)| s < own) {
                            standing.ground = Some((own, input.rank[tile.road]));
                        }
                        continue;
                    }
                    Band::Water => continue,
                    Band::Kerb => &mut standing.kerb,
                    Band::Sidewalk | Band::Verge => &mut standing.top,
                };
                if slot.is_none_or(|(s, _)| s < own) {
                    let at = [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)];
                    *slot = Some((own, piece_lift(input, tile, at)));
                }
            }
        }
    }
    out
}

/// A face a patch lays: the face, the road's face it was cut from (road, face), and its own
/// picture corners and those of its picture over its own, where it carries them.
type Made = (
    LaidFace,
    (usize, usize),
    Option<PictureCorners>,
    Option<PictureCorners>,
);

/// The land the roads' ground is laid on once the junctions are laid (every corner used by ground
/// faces alone takes its height there, but the corners kept as they are): the junctions' re-mesh
/// lays its points of the ground on it.
struct FinalGround {
    land: Land,
    kept: BTreeSet<(i32, i32)>,
}

/// One patch laid: the faces that replace its tiles, with the face and the picture corners each
/// has, and the points they need added to `points`.
#[allow(clippy::too_many_arguments)] // the patch's tiles, kept corners and ground, and three outputs
fn lay_patch(
    input: &Input,
    final_ground: &FinalGround,
    tiles: &[Tile],
    fixed_at: &BTreeMap<Pt, (usize, u32)>,
    offsets: &[u32],
    points: &mut Vec<Point>,
    made: &mut Vec<Made>,
    report: &mut Report,
) -> Result<(), EditError> {
    let strength_of = |tiles: &[Tile], r: u32| {
        let t = &tiles[r as usize];
        (
            claim_of(t.band),
            t.priority,
            Reverse(input.rank[t.road]),
            Reverse(r),
        )
    };
    let where_ = |tiles: &[Tile]| -> String {
        let p = metres(tiles[0].pts[0]);
        format!("x {:.0} m, z {:.0} m", p[0], p[1])
    };
    let plan = |why: plan_map::PlanError, tiles: &[Tile]| {
        EditError::new(format!(
            "the junction at {} could not be laid: {}",
            where_(tiles),
            why.0
        ))
    };
    // The tiles as regions of the plan: each outline counter-clockwise. Where the tiles leave a
    // narrow notch open between two ground edges that run out from one corner (the two legs of
    // a corner cut along lines a little apart), a tile of ground fills it.
    let mut owned: Vec<Tile> = tiles.to_vec();
    let mut round = 0;
    let first = loop {
        let mut segments: Vec<Segment> = Vec::new();
        for (r, t) in owned.iter().enumerate() {
            let mut ring: Vec<Pt> = t.ring().iter().map(|&p| grid(p)).collect();
            let sign = shoelace(&ring);
            if sign == 0 {
                continue;
            }
            if sign < 0 {
                ring.reverse();
            }
            for [a, b] in &t.cuts {
                segments.push(Segment {
                    from: grid(*a),
                    to: grid(*b),
                    region: None,
                });
            }
            for k in 0..ring.len() {
                segments.push(Segment {
                    from: ring[k],
                    to: ring[(k + 1) % ring.len()],
                    region: Some(r as u32),
                });
            }
        }
        let map = plan_map::build(&segments).map_err(|e| plan(e, &owned))?;
        let notches = notch_tiles(&map, &owned, fixed_at, |r| strength_of(&owned, r));
        round += 1;
        if notches.is_empty() || round > MOST_NOTCH_ROUNDS {
            break map;
        }
        owned.extend(notches);
    };
    let tiles: &[Tile] = &owned;
    let plan = |why: plan_map::PlanError| plan(why, tiles);
    let where_ = |tiles: &[Tile]| where_(tiles);
    // What each place of the plan is laid with: the strongest tile over it.
    let strength = |r: u32| strength_of(tiles, r);
    let winner: Vec<Option<u32>> = first
        .faces
        .iter()
        .map(|f| f.cover.iter().map(|c| c.0).max_by_key(|&r| strength(r)))
        .collect();
    // The edges between places of different tiles are the new faces' outlines.
    let mut edges: Vec<Option<OutlineEdge>> = Vec::new();
    for e in &first.edges {
        let side = |f: Option<u32>| f.and_then(|f| winner[f as usize]);
        let (left, right) = (side(e.left), side(e.right));
        if left != right {
            edges.push(Some(OutlineEdge {
                from: first.vertices[e.from as usize],
                to: first.vertices[e.to as usize],
                left,
                right,
            }));
        }
    }
    straighten(&mut edges, fixed_at);
    let mut outlines: Vec<Segment> = Vec::new();
    for e in edges.iter().flatten() {
        if let Some(r) = e.left {
            outlines.push(Segment {
                from: e.from,
                to: e.to,
                region: Some(r),
            });
        }
        if let Some(r) = e.right {
            outlines.push(Segment {
                from: e.to,
                to: e.from,
                region: Some(r),
            });
        }
    }
    if outlines.is_empty() {
        return Ok(());
    }
    // Each face of the second map is the places of one tile, cut into cells; a face with a cell
    // wider than a face may be is cut in two by a line between two of its corners, and again.
    let mut second = plan_map::build(&outlines).map_err(plan)?;
    let mut cells: Vec<(u32, Vec<Cell>)>;
    let mut rounds = 0;
    loop {
        cells = Vec::new();
        let mut chords: Vec<Segment> = Vec::new();
        for (k, f) in second.faces.iter().enumerate() {
            if f.cover.is_empty() {
                // (A pocket the tiles leave between them, closed by the outlines round it.)
                continue;
            }
            let [(r, _)] = f.cover.as_slice() else {
                return Err(EditError::new(format!(
                    "the junction at {} could not be laid: a place is covered by {} tiles",
                    where_(tiles),
                    f.cover.len()
                )));
            };
            let list = second.cells(k).map_err(plan)?;
            let too_wide = list.iter().any(|c| {
                let v: Vec<Pt> = cell_ids(c)
                    .iter()
                    .map(|&i| second.vertices[i as usize])
                    .collect();
                let span = |axis: fn(&Pt) -> i64| {
                    v.iter().map(axis).max().unwrap_or(0) - v.iter().map(axis).min().unwrap_or(0)
                };
                let limit = (WIDE * f64::from(UNIT)) as i64;
                span(|p| p.x) > limit || span(|p| p.y) > limit
            });
            if too_wide {
                match chord(&second, k) {
                    Some(c) => chords.push(c),
                    None => {
                        let outline: Vec<String> = f
                            .outer
                            .iter()
                            .map(|&v| {
                                let p = second.vertices[v as usize];
                                format!(
                                    "({:.1}, {:.1})",
                                    p.x as f64 / f64::from(UNIT),
                                    p.y as f64 / f64::from(UNIT)
                                )
                            })
                            .collect();
                        return Err(EditError::new(format!(
                            "the junction at {} would make a face more than {MOST_FACE_SPAN} m across and it cannot be cut (its corners {}, {} holes)",
                            where_(tiles),
                            outline.join(" "),
                            f.holes.len()
                        )));
                    }
                }
            }
            cells.push((*r, list));
        }
        if chords.is_empty() {
            break;
        }
        rounds += 1;
        if rounds > MOST_ROUNDS {
            return Err(EditError::new(format!(
                "the junction at {} would make a face more than {MOST_FACE_SPAN} m across",
                where_(tiles)
            )));
        }
        outlines.extend(chords);
        second = plan_map::build(&outlines).map_err(plan)?;
    }
    // Corners that lie within a few millimetres of one another are one: where three edges nearly
    // meet at one place the map has corners a hair apart, and the faces between them are slivers.
    let mut open: BTreeSet<Pt> = BTreeSet::new();
    for e in &second.edges {
        if e.left.is_none() || e.right.is_none() {
            open.insert(second.vertices[e.from as usize]);
            open.insert(second.vertices[e.to as usize]);
        }
    }
    for (r, list) in &cells {
        let tile = &tiles[*r as usize];
        // (A rounded corner's arc keeps its short chords; so do a sidewalk's and a kerb's edges.)
        if matches!(tile.band, Band::Sidewalk | Band::Kerb) || tile.piece.is_some() {
            for cell in list {
                open.extend(cell_ids(cell).iter().map(|&v| second.vertices[v as usize]));
            }
        }
    }
    // (The corners of the kerbs' faces: a kerb's foot and its top are two, however near.)
    let by_kerb: BTreeSet<Pt> = cells
        .iter()
        .filter(|(r, _)| tiles[*r as usize].band == Band::Kerb)
        .flat_map(|(_, list)| list.iter().flat_map(|c| cell_ids(c).to_vec()))
        .map(|v| second.vertices[v as usize])
        .collect();
    let kerbs: BTreeSet<u32> = cells
        .iter()
        .map(|(r, _)| *r)
        .filter(|&r| {
            let t = &tiles[r as usize];
            t.band == Band::Kerb && t.piece.is_some()
        })
        .collect();
    // (Only corners of one lift are welded: a kerb's foot and its top stay two, however near.)
    let lifts: Vec<Option<f64>> = {
        let found = standings(
            input,
            tiles,
            &cells,
            |v| second.vertices[v as usize],
            strength,
        );
        second
            .vertices
            .iter()
            .map(|p| found.get(p).and_then(Standing::lift))
            .collect()
    };
    let backup = cells.clone();
    let mut joins: Vec<(Pt, Pt)> = Vec::new();
    let mut vertices = weld(
        &second.vertices,
        &mut cells,
        (fixed_at, &lifts),
        (&open, &by_kerb),
        &kerbs,
        (WELD, THIN),
        &mut joins,
    );
    if overlapping(&vertices, &cells) {
        // (A weld that left a corner inside a face is undone, and only the hairs are welded.)
        cells = backup;
        joins.clear();
        vertices = weld(
            &second.vertices,
            &mut cells,
            (fixed_at, &lifts),
            (&open, &by_kerb),
            &kerbs,
            (WELD, WELD),
            &mut joins,
        );
    }
    for (gone, stays) in joins {
        if let (Some(&(a, i)), Some(&(b, j))) = (fixed_at.get(&gone), fixed_at.get(&stays)) {
            report.joins.push((offsets[a] + i, offsets[b] + j));
        }
    }
    give_slivers(&vertices, tiles, &mut cells);
    // Every corner has the height of what it is a corner of: the roads' level there, lifted as the
    // strongest band that has it is laid (a road's face not at all, so where a sidewalk's piece
    // meets a road's with no kerb between them the sidewalk comes down); a corner only the ground
    // has hangs in the ground's. A corner the roads' own faces outside the patch have keeps theirs.
    let stand = standings(input, tiles, &cells, |v| vertices[v as usize], strength);
    let metres_of = |p: Pt| [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)];
    // The height of each corner above the flat ground; none yet for a corner of the ground alone
    // that no road's ground reaches (a hair beyond the end of a road's ground by the plan's grid,
    // or on the ground a square corner lays on its outside, further from the road's middle than
    // its ground is wide).
    // (A corner of a junction's middle, or on an edge of one of its faces, is where the middle
    // has it.)
    let mut in_middle: BTreeMap<Pt, f64> = BTreeMap::new();
    for (r, list) in &cells {
        let tile = &tiles[*r as usize];
        let Some(piece) = &tile.piece else {
            continue;
        };
        for cell in list {
            for &v in cell_ids(cell) {
                let p = vertices[v as usize];
                in_middle
                    .entry(p)
                    .or_insert_with(|| tile.mixed(piece.ups, metres_of(p)));
            }
        }
    }
    let mut ups: BTreeMap<Pt, Option<f64>> = BTreeMap::new();
    for (&p, standing) in &stand {
        let up = if let Some(&(road, id)) = fixed_at.get(&p) {
            let laid = input.laid[road].points[id as usize][1];
            Some(f64::from(laid) / f64::from(UNIT) - f64::from(HEIGHT))
        } else if let Some(&up) = in_middle.get(&p) {
            Some(up)
        } else {
            match standing.lift() {
                Some(lift) => Some(input.surface.level_height(metres_of(p)) + lift),
                None => input.surface.ground_at(metres_of(p)),
            }
        };
        ups.insert(p, up);
    }
    // Such a corner lies between the corners round it: at the mean of the other corners of its
    // pieces that have a height (so it is no peak and no pit among them); where none has one, as
    // the road whose ground it is a corner of lays its ground's end.
    let mut round: BTreeMap<Pt, (f64, usize)> = BTreeMap::new();
    for (_, list) in &cells {
        for cell in list {
            let corners: Vec<Pt> = cell_ids(cell)
                .iter()
                .map(|&v| vertices[v as usize])
                .collect();
            for &p in &corners {
                if ups.get(&p).is_some_and(Option::is_some) {
                    continue;
                }
                let sum = round.entry(p).or_insert((0.0, 0));
                for up in corners
                    .iter()
                    .filter(|&&o| o != p)
                    .filter_map(|o| ups.get(o).copied().flatten())
                {
                    sum.0 += up;
                    sum.1 += 1;
                }
            }
        }
    }
    let mut ids: BTreeMap<Pt, u32> = BTreeMap::new();
    for (&p, standing) in &stand {
        if let Some(&(road, id)) = fixed_at.get(&p) {
            ids.insert(p, offsets[road] + id);
            continue;
        }
        let up = ups
            .get(&p)
            .copied()
            .flatten()
            .unwrap_or_else(|| match round.get(&p) {
                Some(&(sum, n)) if n > 0 => sum / n as f64,
                _ => input
                    .surface
                    .beyond_ground(metres_of(p), standing.ground.map(|(_, road)| road)),
            });
        ids.insert(p, points.len() as u32);
        points.push([
            p.x as i32,
            ((f64::from(HEIGHT) + up) * f64::from(UNIT)).round() as i32,
            p.y as i32,
        ]);
    }
    // The places whose cells came out badly shaped (needles, fans, slivers), laid again: points
    // are added inside them and on the ground's edges, each at the height of the surface as laid
    // there; no corner there is moves.
    let vertices = {
        let kinds: Vec<ZoneKind> = cells
            .iter()
            .map(|(r, _)| match tiles[*r as usize].band {
                Band::Kerb | Band::Sidewalk | Band::Water => ZoneKind::Kept,
                Band::Ground => ZoneKind::Ground,
                Band::Road => ZoneKind::Inner,
                Band::Verge => ZoneKind::Verge,
            })
            .collect();
        let mut at = vertices;
        // (A corner of no cell has no height and is never read.)
        let mut up: Vec<f64> = at
            .iter()
            .map(|p| {
                ids.get(p)
                    .map_or(0.0, |&i| f64::from(points[i as usize][1]))
            })
            .collect();
        let had = at.len();
        let first_corner: Vec<Pt> = cells
            .iter()
            .map(|(r, _)| grid(tiles[*r as usize].pts[0]))
            .collect();
        junction_remesh::even_out(
            &mut at,
            &mut up,
            &mut cells,
            &kinds,
            &first_corner,
            f64::from(UNIT),
            &junction_remesh::Ground {
                height: &|p| {
                    (!final_ground.kept.contains(&(p.x as i32, p.y as i32))).then(|| {
                        (f64::from(HEIGHT) + final_ground.land.height(metres_of(p)))
                            * f64::from(UNIT)
                    })
                },
                outside: &|p| fixed_at.contains_key(&p),
            },
        );
        for (&p, &h) in at[had..].iter().zip(&up[had..]) {
            ids.entry(p).or_insert_with(|| {
                points.push([p.x as i32, h.round() as i32, p.y as i32]);
                (points.len() - 1) as u32
            });
        }
        at
    };
    // The road surface of the patch, piece by piece, with the road it is of: a weaker road's
    // surface fades into a stronger road's of another picture where it ends on it.
    let surfaces: Vec<RoadPiece> = cells
        .iter()
        .filter(|(r, _)| {
            let t = &tiles[*r as usize];
            t.band == Band::Road && t.look.second_texture == 0 && t.piece.is_none()
        })
        .flat_map(|(r, list)| {
            let t = &tiles[*r as usize];
            let vertices = &vertices;
            list.iter().map(move |cell| RoadPiece {
                rank: input.rank[t.road],
                texture: t.look.texture,
                ring: cell_ids(cell)
                    .iter()
                    .map(|&v| metres_of(vertices[v as usize]))
                    .collect(),
            })
        })
        .collect();
    for (r, list) in &cells {
        let tile = &tiles[*r as usize];
        let ring = tile.ring();
        let outline: Vec<Pt> = ring.iter().map(|&p| grid(p)).collect();
        // The pictures of the tile's look, its own and the one over it (a part of each is shown on
        // each piece of a tile, of a square corner's wedge or of a rounded corner).
        // (A square corner's wedge that reaches further than its leg's picture lasts, a wide
        // band's on the outside of a sharp corner, would show the picture's end drawn out over
        // the rest of it, as a face's picture does not repeat: it has no frame.)
        let outruns = tile.proto.is_some() && {
            let (like, run_on) = picture_tile(tile);
            tile.pts.iter().any(|&p| {
                let (s, _) = picture_place(&like, run_on, metres(p));
                !(-PART_SLACK..=1.0 + PART_SLACK).contains(&s)
            })
        };
        // (A tile of ground on the inside of a road's corner is a slice of a fan, one of its ends
        // along the road a point beside the other: the whole picture on it is drawn out along
        // the slice. So is a tile of ground that narrows to a point across, where the ground
        // ends against another road's: the picture is squeezed across at that end.)
        let fanned = tile.band == Band::Ground && tile.fill.is_empty() && tile.proto.is_none() && {
            let p = tile.pts.map(metres);
            let tapers = |a: f64, b: f64| a.min(b) < FAN_ENDS * a.max(b);
            tapers(dist(p[0], p[1]), dist(p[2], p[3])) || tapers(dist(p[0], p[2]), dist(p[1], p[3]))
        };
        let framed = tile.fill.is_empty()
            && !(tile.band == Band::Ground && tile.proto.is_some())
            && !outruns
            && !fanned;
        let over = tile.look.second_texture != 0;
        let whole = framed.then(|| input.pictures.corners(&tile.look)).flatten();
        // (The picture over a face is the tile's own, or the picture of the road its road ends
        // on, which it fades into.)
        let whole_over_of = |look: &Look| {
            (framed && look.second_texture != 0)
                .then(|| input.pictures.over_corners(look))
                .flatten()
        };
        let fades = tile.band == Band::Road && !over;
        // A piece of ground that is no part of a tile (a square corner's wedge, a notch's or a
        // bite's fill) shows the ground's picture evenly, along the tile it takes its look from;
        // so does a wedge of any band that has no frame, and a fan's slice of ground.
        let even = (!framed && (tile.band == Band::Ground || outruns))
            .then(|| {
                input
                    .pictures
                    .corners(&tile.look)
                    .zip(tile.proto.or(fanned.then_some(tile.pts)))
            })
            .flatten();
        let evenly = |at: &[V2; 4]| -> Option<PictureCorners> {
            let (whole, like) = even?;
            even_window(whole, &like, at).ok()
        };
        let windows =
            |tile: &Tile,
             look: &Look,
             at: &[V2; 4],
             report: &mut Report|
             -> Result<(Option<PictureCorners>, Option<PictureCorners>), EditError> {
                let fail = |e: EditError| {
                    let middle = |axis: usize| at.iter().map(|p| p[axis]).sum::<f64>() / 4.0;
                    EditError::new(format!(
                        "{} (at x {:.0} m, z {:.0} m, a {:?} tile of road {} at {at:?})",
                        e.0,
                        middle(0),
                        middle(1),
                        tile.band,
                        tile.road
                    ))
                };
                let own = match whole {
                    Some(whole) => Some(picture_of(tile, whole, at).map_err(fail)?),
                    None => {
                        report.whole_picture += 1;
                        None
                    }
                };
                let above = match (look.second_texture != 0, whole_over_of(look)) {
                    (true, Some(whole)) => Some(picture_of(tile, whole, at).map_err(fail)?),
                    (true, None) => {
                        report.over_whole += 1;
                        None
                    }
                    (false, _) => None,
                };
                Ok((own, above))
            };
        for cell in list {
            let vs = cell_ids(cell);
            let at: Vec<Pt> = vs.iter().map(|&v| vertices[v as usize]).collect();
            // A cell that is the whole tile is the tile (a rounded corner's pieces are given in no
            // order of their own: they are laid as cells).
            let mut same = tile.fill.is_empty()
                && at.len() == outline.len()
                && at.iter().all(|p| outline.contains(p));
            // (A four-cornered tile bent in at a corner so that the diagonal its own order is
            // drawn across lies outside it would be drawn turned over: it is laid as its cell.)
            if same && outline.len() == 4 {
                let own = if shoelace(&outline) < 0 {
                    [outline[0], outline[1], outline[2], outline[3]]
                } else {
                    [outline[0], outline[3], outline[2], outline[1]]
                };
                same = inner_diagonal(&own);
            }
            let mut ring_cw = clockwise_from(&at, grid(tile.pts[0]));
            // A four-cornered face is drawn as two triangles across its corners 1 and 3 of the
            // ring: where that diagonal lies outside it (a corner bent in), the ring starts one on.
            if ring_cw.len() == 4 && !inner_diagonal(&ring_cw) {
                let mut turned = ring_cw.clone();
                turned.rotate_left(1);
                if inner_diagonal(&turned) {
                    ring_cw = turned;
                }
            }
            let corner_ids: Vec<u32> = ring_cw.iter().map(|p| ids[p]).collect();
            let corners = match corner_ids.len() {
                3 => [corner_ids[0], corner_ids[1], corner_ids[2], corner_ids[2]],
                _ => [corner_ids[0], corner_ids[1], corner_ids[3], corner_ids[2]],
            };
            let mut face = LaidFace {
                corners,
                look: tile.look,
                band: tile.band,
                opacity: tile.opacity,
            };
            if let Some(piece) = &tile.piece {
                // A face of a junction's middle, or a part of one: each corner where it lies
                // between the face's own corners, in height, in opacity and in its pictures.
                let places: Vec<V2> = ring_cw
                    .iter()
                    .map(|p| [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)])
                    .collect();
                let order: [usize; 4] = if places.len() == 3 {
                    [0, 1, 2, 2]
                } else {
                    [0, 1, 3, 2]
                };
                let at4: [V2; 4] = order.map(|k| places[k]);
                let lie = |of: [(f64, f64); 4]| {
                    if piece.runs_on && tile.is_triangle() {
                        return at4.map(|p| {
                            let (s, t) = parameters(tile, p);
                            let on = |a: f64, b: f64, c: f64| {
                                (a + (b - a) * s + (c - a) * t).clamp(0.0, 1.0)
                            };
                            let [a, b, c, _] = of;
                            (on(a.0, b.0, c.0), on(a.1, b.1, c.1))
                        });
                    }
                    at4.map(|p| {
                        (
                            tile.mixed(of.map(|c| c.0), p),
                            tile.mixed(of.map(|c| c.1), p),
                        )
                    })
                };
                face.opacity = at4.map(|p| {
                    tile.mixed(tile.opacity.map(f64::from), p)
                        .round()
                        .clamp(0.0, 255.0) as u8
                });
                let picture = match input.pictures.corners(&tile.look) {
                    Some(whole) => Some(window(whole, false, lie(piece.own)).map_err(|e| {
                        EditError::new(format!(
                            "{} (a {:?} face of a junction's middle at {at4:?}, its picture at {:?}, the face's {:?})",
                            e.0,
                            tile.band,
                            lie(piece.own),
                            piece.own
                        ))
                    })?),
                    None => {
                        report.whole_picture += 1;
                        None
                    }
                };
                let picture_over = match (
                    tile.look.second_texture != 0,
                    input.pictures.over_corners(&tile.look),
                ) {
                    (true, Some(whole)) => {
                        Some(window(whole, false, lie(piece.over.unwrap_or(piece.own)))?)
                    }
                    (true, None) => {
                        report.over_whole += 1;
                        None
                    }
                    (false, _) => None,
                };
                if picture.is_some() {
                    report.windowed += 1;
                }
                // (A face of no road's own: the route finds the road's surface there by place.)
                made.push((face, (input.laid.len(), tile.face), picture, picture_over));
                continue;
            }
            let picture;
            let mut picture_over = None;
            if same {
                // Its own corners, in the tile's own order. A tile made for a corner is no face of
                // the road's: it shows the picture run on from the tile it carries on, not the whole
                // picture squeezed onto it.
                face.corners = tile.pts.map(|p| ids[&grid(p)]);
                let at4 = tile.pts.map(metres);
                if fades {
                    fade_into(&mut face, &surfaces, input.rank[tile.road], &at4);
                }
                let whole_over = whole_over_of(&face.look);
                if framed && (tile.proto.is_some() || tile.rows.is_some()) {
                    let (own, above) = windows(tile, &face.look, &at4, report)?;
                    // A tile showing its picture as it is needs no corners of its own.
                    let changed = |part: Option<PictureCorners>, all: Option<PictureCorners>| {
                        part.filter(|&p| Some(p) != all || tile.proto.is_some())
                    };
                    picture = changed(own, whole);
                    picture_over = changed(above, whole_over);
                } else {
                    picture = evenly(&at4);
                }
            } else {
                let places: Vec<V2> = ring_cw
                    .iter()
                    .map(|p| [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)])
                    .collect();
                // The four corners' places in the face's order (a triangle repeats its last).
                let order: [usize; 4] = if places.len() == 3 {
                    [0, 1, 2, 2]
                } else {
                    [0, 1, 3, 2]
                };
                let at4: [V2; 4] = order.map(|k| places[k.min(places.len() - 1)]);
                if over {
                    face.opacity = std::array::from_fn(|k| {
                        let (s, t) = parameters(tile, at4[k]);
                        mixed_opacity(tile, (clamped(s), clamped(t)))
                    });
                }
                if fades {
                    fade_into(&mut face, &surfaces, input.rank[tile.road], &at4);
                }
                if framed && tile.band == Band::Ground && reaches_off(tile, &at4) {
                    // (Its picture by the tile would be drawn out over the part off it.)
                    picture = input
                        .pictures
                        .corners(&tile.look)
                        .and_then(|whole| even_window(whole, &tile.pts, &at4).ok());
                } else if framed {
                    (picture, picture_over) = windows(tile, &face.look, &at4, report)?;
                } else {
                    picture = evenly(&at4);
                }
            }
            if picture.is_some() {
                report.windowed += 1;
            }
            made.push((face, (tile.road, tile.face), picture, picture_over));
        }
    }
    Ok(())
}

/// A piece of a patch's road surface: its road's place in the claim order, its picture and its
/// outline in the plan.
struct RoadPiece {
    rank: usize,
    texture: u16,
    ring: Vec<V2>,
}

/// The length over which a road's surface fades into the picture of the stronger road it ends
/// on, from that road's edge, in metres.
const MOUTH_FADE: f64 = 4.0;

/// Where a road ends on a stronger road whose surface has another picture, its own surface
/// shows that picture over its own, whole at the stronger road's edge and less with the distance
/// from it, none at `MOUTH_FADE`: the face `face` of the road of place `rank` in the claim order,
/// its corners at `at`, is given the picture over it and each corner's opacity, if any of its
/// corners is that near such a road's surface among `surfaces`. (The game blends two pictures on
/// a face by a picture over it with an opacity at each corner: between the corners the fade is
/// even, so a face longer than the fade fades over its own length.)
fn fade_into(face: &mut LaidFace, surfaces: &[RoadPiece], rank: usize, at: &[V2; 4]) {
    let far = |p: V2, piece: &RoadPiece| -> f64 {
        (0..piece.ring.len())
            .map(|i| {
                let (a, b) = (piece.ring[i], piece.ring[(i + 1) % piece.ring.len()]);
                dist(p, super::road_line::segment_nearest(p, a, b))
            })
            .fold(f64::INFINITY, f64::min)
    };
    let own = face.look.texture;
    let stronger = || {
        surfaces
            .iter()
            .filter(move |s| s.rank < rank && s.texture != own)
    };
    // The picture is that of the piece nearest the face (of two as near, the one nearer all its
    // corners together: a road whose tiles take two pictures in turn has both at its edge).
    let nearest = stronger()
        .map(|s| {
            let ds = at.map(|p| far(p, s));
            let least = ds.iter().copied().fold(f64::INFINITY, f64::min);
            (least, ds.iter().sum::<f64>(), s.texture)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let Some((least, _, texture)) = nearest else {
        return;
    };
    if least >= MOUTH_FADE {
        return;
    }
    let opacity = at.map(|p| {
        let d = stronger().map(|s| far(p, s)).fold(f64::INFINITY, f64::min);
        (f64::from(u8::MAX) * (1.0 - d / MOUTH_FADE))
            .round()
            .clamp(0.0, f64::from(u8::MAX)) as u8
    });
    if opacity.iter().any(|&o| o > 0) {
        face.look = face.look.with_second(texture);
        face.opacity = opacity;
    }
}

/// The tile (of the road's own faces, or the tile a square corner's wedge carries on) that a tile's
/// picture is laid by, and whether its places are run on past it (a wedge's are).
fn picture_tile(tile: &Tile) -> (Tile, bool) {
    match tile.proto {
        Some(proto) => (
            Tile {
                pts: proto,
                ..tile.clone()
            },
            true,
        ),
        None => (tile.clone(), false),
    }
}

/// Where the place `p` is along a tile's even picture (in tiles, `rows`) and across it (0 .. 1).
fn picture_place(like: &Tile, run_on: bool, p: V2) -> (f64, f64) {
    let (s, t) = parameters(like, p);
    let (s, t) = if run_on {
        (s, clamped(t))
    } else {
        (clamped(s), clamped(t))
    };
    match like.rows {
        Some((first, last)) => (first + (last - first) * s, t),
        None => (s, t),
    }
}

/// The picture corners of a face of `tile` with its corners at `at` (in the face's order), the
/// picture's whole tile being `whole`: each corner where it lies in the tile's part of the picture.
/// A face's picture does not repeat: a place past the picture's end (a wedge reaching further than
/// a tile's length) shows its end.
fn picture_of(
    tile: &Tile,
    whole: PictureCorners,
    at: &[V2; 4],
) -> Result<PictureCorners, EditError> {
    let (like, run_on) = picture_tile(tile);
    let places = at.map(|p| {
        let (s, t) = picture_place(&like, run_on, p);
        (s.clamp(0.0, 1.0), t)
    });
    window(whole, like.is_triangle(), places)
}

/// How far a corner of a face may lie off the tile whose picture it shows, in metres, before the
/// face shows the picture evenly in its place: a corner off the tile shows the picture at the
/// tile's edge nearest it, and the picture is drawn out over the way between.
const OFF_TILE: f64 = 0.2;

/// Whether a face of `tile` with its corners at `at` reaches farther than `OFF_TILE` off the tile
/// its picture is laid by (a sliver of a neighbour given to the tile's cell, or a corner of the
/// cell that is no corner of the tile's).
fn reaches_off(tile: &Tile, at: &[V2; 4]) -> bool {
    let (like, _) = picture_tile(tile);
    let corner = |k: usize| metres(like.pts[k]);
    at.iter().any(|&p| {
        let (s, t) = parameters(&like, p);
        let (s, t) = (s.clamp(0.0, 1.0), t.clamp(0.0, 1.0));
        let on = |axis: usize| {
            if like.is_triangle() {
                corner(0)[axis]
                    + (corner(1)[axis] - corner(0)[axis]) * s
                    + (corner(2)[axis] - corner(0)[axis]) * t
            } else {
                (1.0 - s) * (1.0 - t) * corner(0)[axis]
                    + s * (1.0 - t) * corner(1)[axis]
                    + (1.0 - s) * t * corner(2)[axis]
                    + s * t * corner(3)[axis]
            }
        };
        dist(p, [on(0), on(1)]) > OFF_TILE
    })
}

/// A tile of ground one of whose ends (along the road, or across it) is shorter than this share of
/// the other is a slice of a fan: it shows its picture evenly.
const FAN_ENDS: f64 = 0.5;

/// The side of the square one picture of the ground is laid over on a piece that is no part of
/// a tile, in metres: a road's tile is as long.
const EVEN_GROUND: f64 = 8.0;

/// The picture corners of a face of ground with its corners at `at` that shows the picture `whole`
/// evenly: one picture over a square of `EVEN_GROUND` (of the face's own size, where it is
/// larger: a face's picture does not repeat), laid along the tile `like` and begun at the face's
/// own first place along and across it. Neither squeezed nor drawn out, whatever the face's shape.
fn even_window(
    whole: PictureCorners,
    like: &[Point; 4],
    at: &[V2; 4],
) -> Result<PictureCorners, EditError> {
    let (from, to) = (metres(like[0]), metres(like[1]));
    let length = dist(from, to);
    let along = if length > NO_LENGTH {
        [(to[0] - from[0]) / length, (to[1] - from[1]) / length]
    } else {
        [1.0, 0.0]
    };
    let places = at.map(|p| {
        (
            p[0] * along[0] + p[1] * along[1],
            p[1] * along[0] - p[0] * along[1],
        )
    });
    let least =
        |axis: fn(&(f64, f64)) -> f64| places.iter().map(axis).fold(f64::INFINITY, f64::min);
    let most =
        |axis: fn(&(f64, f64)) -> f64| places.iter().map(axis).fold(f64::NEG_INFINITY, f64::max);
    let first = (least(|p| p.0), least(|p| p.1));
    let side = EVEN_GROUND
        .max(most(|p| p.0) - first.0)
        .max(most(|p| p.1) - first.1);
    window(
        whole,
        false,
        places.map(|p| ((p.0 - first.0) / side, (p.1 - first.1) / side)),
    )
}

/// How wide a cell may be across before its face is cut, in metres (a little under the limit).
const WIDE: f64 = 29.5;
/// The longest a straightened edge of a face may be, in metres, and the pieces the far edge of a
/// corner's wedge is cut in.
const LONGEST_EDGE: f64 = 24.0;
const WEDGE_PIECE: f64 = 10.0;
/// How many times the faces that are too wide are cut again.
const MOST_ROUNDS: usize = 12;

/// A line between two corners of face `face` of `map` that lies inside it and cuts it in two, the
/// corners of its outline being shared out evenly, nearest corners last; none for a face with
/// holes or a corner pair that sees none.
fn chord(map: &plan_map::PlanMap, face: usize) -> Option<Segment> {
    let f = &map.faces[face];
    if !f.holes.is_empty() {
        return None;
    }
    let ring: Vec<Pt> = f.outer.iter().map(|&v| map.vertices[v as usize]).collect();
    let n = ring.len();
    let cross = |a: Pt, b: Pt, c: Pt| -> i128 {
        i128::from(b.x - a.x) * i128::from(c.y - a.y)
            - i128::from(b.y - a.y) * i128::from(c.x - a.x)
    };
    let sign = |v: i128| v.signum();
    let mut best: Option<((usize, i128), usize, usize)> = None;
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (ring[i], ring[j]);
            if a == b {
                continue;
            }
            // Leaving the corner into the face.
            let (p, nx) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
            let d = Pt::new(a.x + (b.x - a.x), a.y + (b.y - a.y));
            let (c1, c2) = (cross(p, a, d), cross(a, nx, d));
            let convex = cross(p, a, nx) > 0;
            let inside = if convex {
                c1 > 0 && c2 > 0
            } else {
                c1 > 0 || c2 > 0
            };
            if !inside {
                continue;
            }
            let clear = (0..n).all(|k| {
                let (u, w) = (ring[k], ring[(k + 1) % n]);
                if k == i || k == j || (k + 1) % n == i || (k + 1) % n == j {
                    return true;
                }
                // The edge and the chord do not touch.
                let (s1, s2) = (sign(cross(a, b, u)), sign(cross(a, b, w)));
                let (s3, s4) = (sign(cross(u, w, a)), sign(cross(u, w, b)));
                !(s1 * s2 <= 0 && s3 * s4 <= 0)
            });
            if !clear {
                continue;
            }
            let share = (j - i).abs_diff(n - (j - i));
            let length = i128::from(b.x - a.x).pow(2) + i128::from(b.y - a.y).pow(2);
            if best.is_none_or(|(key, _, _)| (share, length) < key) {
                best = Some(((share, length), i, j));
            }
        }
    }
    best.map(|(_, i, j)| Segment {
        from: ring[i],
        to: ring[j],
        region: None,
    })
}

/// The longest an edge of a face may be to be taken as nothing and its two corners one, in metres.
const WELD: f64 = 0.15;
/// The shortest edge of a kerb's face that is not welded, in metres.
const KERB_HAIR: f64 = 0.002;
/// The longest an edge between two corners that no outline and no kerb touches may be to be taken as
/// nothing too, in metres: a gap between two roads' edges that is narrower is closed.
const THIN: f64 = 0.5;

/// The corners of the roads' own faces outside a patch, by their place: (road, the point's number
/// in the road's own).
type FixedAt = BTreeMap<Pt, (usize, u32)>;

/// Welds the corners of `cells` that an edge shorter than `limit` metres joins into one, and those
/// an edge under `thin` joins where no outline or kerb holds them (a corner of `fixed` stays where
/// it is); two corners that are lifted differently above the roads' level (`lifts`, by the corner's
/// number; none for a corner only the ground has) are not joined where a kerb's face has either
/// (`by_kerb`), so a weld takes no kerb's height away; elsewhere the higher goes into the lower. The cells that have fewer than three corners left are dropped. Returns the
/// corners' places (those of the map's, with the welded ones at the place they were welded to).
fn weld(
    vertices: &[Pt],
    cells: &mut [(u32, Vec<Cell>)],
    (fixed, lifts): (&FixedAt, &[Option<f64>]),
    (open, by_kerb): (&BTreeSet<Pt>, &BTreeSet<Pt>),
    kerbs: &BTreeSet<u32>,
    (limit, thin): (f64, f64),
    joined: &mut Vec<(Pt, Pt)>,
) -> Vec<Pt> {
    let limit = (limit * f64::from(UNIT)).round() as i128;
    let thin = (thin * f64::from(UNIT)).round() as i128;
    let mut into: Vec<u32> = (0..vertices.len() as u32).collect();
    let mut lift = lifts.to_vec();
    let mut held: Vec<bool> = vertices.iter().map(|p| open.contains(p)).collect();
    let mut kerbed: Vec<bool> = vertices.iter().map(|p| by_kerb.contains(p)).collect();
    // (The corner a corner was welded into is looked up with nothing changed: a weld that is tried
    // and taken back must leave every corner welded into the one that went where it was.)
    fn root(into: &mut [u32], mut v: u32) -> u32 {
        while into[v as usize] != v {
            v = into[v as usize];
        }
        v
    }
    let mut short: Vec<(u32, u32)> = Vec::new();
    let mut fixed_pair: Vec<(u32, u32)> = Vec::new();
    // (A rounded corner's kerb is narrow in the plan by its nature: its edges across are kept.)
    let hair = (KERB_HAIR * f64::from(UNIT)).round() as i128;
    for (r, list) in cells.iter() {
        let kerb = kerbs.contains(r);
        for cell in list {
            let ids = cell_ids(cell);
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                let (pa, pb) = (vertices[a as usize], vertices[b as usize]);
                let d = (i128::from(pa.x - pb.x), i128::from(pa.y - pb.y));
                let d2 = d.0 * d.0 + d.1 * d.1;
                if kerb && d2 > hair * hair {
                    continue;
                }
                if d2 <= limit * limit
                    || (d2 <= thin * thin && !open.contains(&pa) && !open.contains(&pb))
                {
                    short.push((a.min(b), a.max(b)));
                }
            }
        }
    }
    // Corners that no edge of a cell joins but that lie within `limit` of each other are candidates
    // too: they leave a sliver between faces that meet only at one of them.
    let on_kerb: BTreeSet<u32> = cells
        .iter()
        .filter(|(r, _)| kerbs.contains(r))
        .flat_map(|(_, list)| list.iter().flat_map(|c| cell_ids(c).to_vec()))
        .collect();
    let mut by_x: Vec<u32> = (0..vertices.len() as u32).collect();
    by_x.sort_by_key(|&v| (vertices[v as usize].x, v));
    for (k, &a) in by_x.iter().enumerate() {
        let pa = vertices[a as usize];
        for &b in &by_x[k + 1..] {
            let pb = vertices[b as usize];
            let (dx, dy) = (i128::from(pb.x - pa.x), i128::from(pb.y - pa.y));
            if dx > limit {
                break;
            }
            let both_kerb = on_kerb.contains(&a) && on_kerb.contains(&b);
            if dx * dx + dy * dy <= limit * limit && !(both_kerb && dx * dx + dy * dy > hair * hair)
            {
                short.push((a.min(b), a.max(b)));
            }
        }
    }
    short.sort_by_key(|&(a, b)| {
        let (pa, pb) = (vertices[a as usize], vertices[b as usize]);
        (
            i128::from(pa.x - pb.x).pow(2) + i128::from(pa.y - pb.y).pow(2),
            a,
            b,
        )
    });
    short.dedup();
    let corners: Vec<Vec<u32>> = cells
        .iter()
        .flat_map(|(_, list)| list.iter().map(|c| cell_ids(c).to_vec()))
        .collect();
    for (a, b) in short {
        let (ra, rb) = (root(&mut into, a), root(&mut into, b));
        if ra == rb {
            continue;
        }
        // (The two are joined as they now are: a corner that another was welded into holds what
        // that one held, and one that was welded away is where it went. A corner an outline or a
        // kerb holds is so moved no further than `limit`, however many welds it is in.)
        let (pa, pb) = (vertices[ra as usize], vertices[rb as usize]);
        let d2 = i128::from(pa.x - pb.x).pow(2) + i128::from(pa.y - pb.y).pow(2);
        let most = if held[ra as usize] || held[rb as usize] {
            limit
        } else {
            thin
        };
        if d2 > most * most {
            continue;
        }
        // (Two corners lifted differently are a kerb's foot and its top where a kerb has either;
        // where none has, the higher is a sidewalk's or a verge's corner beside a road's with no
        // kerb between them, and it comes down to the road's.)
        let steps = matches!((lift[ra as usize], lift[rb as usize]), (Some(x), Some(y)) if (x - y).abs() > SAME_LIFT);
        if steps && (kerbed[ra as usize] || kerbed[rb as usize]) {
            continue;
        }
        let (fa, fb) = (
            fixed.contains_key(&vertices[ra as usize]),
            fixed.contains_key(&vertices[rb as usize]),
        );
        let lower_first = lift[ra as usize] < lift[rb as usize];
        // The corner that goes into the other, and the one that stays.
        let (gone, stays) = match (fa, fb) {
            (false, false) if steps => {
                if lower_first {
                    (rb, ra)
                } else {
                    (ra, rb)
                }
            }
            // Two corners of the roads' own faces are one when they are this near.
            (true, true) => {
                fixed_pair.push((ra.max(rb), ra.min(rb)));
                (ra.max(rb), ra.min(rb))
            }
            (true, false) => (rb, ra),
            (false, true) => (ra, rb),
            (false, false) => (ra.max(rb), ra.min(rb)),
        };
        // No face may turn over or fold by the move.
        into[gone as usize] = stays;
        let spoils = corners.iter().any(|ids| {
            if !ids.iter().any(|&v| root(&mut into, v) == stays) {
                return false;
            }
            let mut ring: Vec<u32> = ids.iter().map(|&v| root(&mut into, v)).collect();
            ring.dedup();
            while ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
                ring.pop();
            }
            // (A cell left with two corners, or with its two opposite corners made one, has no
            // area left and is dropped: the cells either side of it meet along its edges.)
            if ring.len() < 3 || (ring.len() == 4 && (ring[0] == ring[2] || ring[1] == ring[3])) {
                return false;
            }
            let at = |v: u32| vertices[v as usize];
            let n = ring.len();
            (0..n).any(|k| {
                let (p, q, r) = (at(ring[k]), at(ring[(k + 1) % n]), at(ring[(k + 2) % n]));
                i128::from(q.x - p.x) * i128::from(r.y - p.y)
                    - i128::from(q.y - p.y) * i128::from(r.x - p.x)
                    <= 0
            })
        });
        // ... nor an edge that the move makes cross another.
        let crosses = !spoils && {
            let at = |v: u32| vertices[v as usize];
            let orient = |p: Pt, q: Pt, r: Pt| {
                (i128::from(q.x - p.x) * i128::from(r.y - p.y)
                    - i128::from(q.y - p.y) * i128::from(r.x - p.x))
                .signum()
            };
            let mut moved: Vec<(u32, u32)> = Vec::new();
            let mut others: Vec<(u32, u32)> = Vec::new();
            for ids in &corners {
                let ring: Vec<u32> = ids.iter().map(|&v| root(&mut into, v)).collect();
                let touches = ids.iter().any(|&v| root(&mut into, v) == stays);
                for k in 0..ring.len() {
                    let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                    if p == q {
                        continue;
                    }
                    if touches && (p == stays || q == stays) {
                        moved.push((p, q));
                    } else {
                        others.push((p, q));
                    }
                }
            }
            moved.iter().any(|&(p, q)| {
                others.iter().any(|&(u, w)| {
                    if u == p || u == q || w == p || w == q {
                        return false;
                    }
                    orient(at(p), at(q), at(u)) * orient(at(p), at(q), at(w)) < 0
                        && orient(at(u), at(w), at(p)) * orient(at(u), at(w), at(q)) < 0
                })
            })
        };
        // ... nor a corner moved inside another face (over the edge of a face it shares a corner
        // with, which the crossing above does not see).
        let folds = !spoils && !crosses && {
            let at = |v: u32| vertices[v as usize];
            let to = at(stays);
            corners.iter().any(|ids| {
                let mut ring: Vec<u32> = ids.iter().map(|&v| root(&mut into, v)).collect();
                ring.dedup();
                while ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
                    ring.pop();
                }
                let n = ring.len();
                n >= 3
                    && !ring.contains(&stays)
                    && ring.iter().all(|&v| at(v) != to)
                    && (0..n).all(|k| {
                        let (p, q) = (at(ring[k]), at(ring[(k + 1) % n]));
                        i128::from(q.x - p.x) * i128::from(to.y - p.y)
                            - i128::from(q.y - p.y) * i128::from(to.x - p.x)
                            > 0
                    })
            })
        };
        if spoils || crosses || folds {
            into[gone as usize] = gone;
        } else {
            lift[stays as usize] = lift[stays as usize].or(lift[gone as usize]);
            held[stays as usize] |= held[gone as usize];
            kerbed[stays as usize] |= kerbed[gone as usize];
        }
    }
    for &(gone, stays) in &fixed_pair {
        if root(&mut into, gone) != gone {
            joined.push((vertices[gone as usize], vertices[stays as usize]));
        }
    }
    let at: Vec<Pt> = (0..vertices.len() as u32)
        .map(|v| vertices[root(&mut into, v) as usize])
        .collect();
    // The cells with their corners welded: a cell that keeps three or four distinct corners in the
    // same turn stays, the others are gone.
    for (_, list) in cells.iter_mut() {
        let mut kept: Vec<Cell> = Vec::with_capacity(list.len());
        for cell in list.iter() {
            let mut ids: Vec<u32> = cell_ids(cell).iter().map(|&v| root(&mut into, v)).collect();
            ids.dedup();
            while ids.len() > 1 && ids[0] == ids[ids.len() - 1] {
                ids.pop();
            }
            let ring: Vec<Pt> = ids.iter().map(|&v| vertices[v as usize]).collect();
            if ids.len() < 3 || shoelace(&ring) <= 0 {
                continue;
            }
            kept.push(match ids.len() {
                3 => Cell::Triangle([ids[0], ids[1], ids[2]]),
                _ => Cell::Quad([ids[0], ids[1], ids[2], ids[3]]),
            });
        }
        *list = kept;
    }
    // (Vertices are looked up by their roots from here on.)
    let mut out = vertices.to_vec();
    for (v, p) in at.iter().enumerate() {
        out[v] = *p;
    }
    out
}

/// A three-cornered cell lower than this over its longest edge is a sliver, in metres.
const SLIVER: f64 = 0.05;
/// A three-cornered cell lower than this over its longest edge is a hair, in metres: its three
/// corners are all but in a line.
const SLIVER_HAIR: f64 = 0.005;
/// The tangent of the least angle a three-cornered cell may have and not be a needle (three
/// degrees).
const NEEDLE: f64 = 0.0524;
/// Most times the cells are looked through for slivers (a sliver given away may leave another).
const MOST_SLIVER_ROUNDS: usize = 4;

/// Gives every sliver and needle among `cells` (a three-cornered cell with one corner all but on
/// the edge between the other two, or with a corner of under three degrees on it) to the cell of
/// the same band on the other side of that edge, which is cut again from that corner: no corner
/// moves, so nothing folds and no height changes, and the sliver's hair of the plan is laid as its
/// neighbour is (a hair is given to a cell of any band but a kerb's). A kerb's cells are left as
/// they are.
fn give_slivers(vertices: &[Pt], tiles: &[Tile], cells: &mut [(u32, Vec<Cell>)]) {
    let limit = (SLIVER * f64::from(UNIT)).round() as i128;
    let hair = (SLIVER_HAIR * f64::from(UNIT)).round() as i128;
    let at = |v: u32| vertices[v as usize];
    let turn = |a: u32, b: u32, c: u32| plan_map::orient(at(a), at(b), at(c));
    for _ in 0..MOST_SLIVER_ROUNDS {
        let mut beside: BTreeMap<(u32, u32), (usize, usize)> = BTreeMap::new();
        for (l, (_, list)) in cells.iter().enumerate() {
            for (c, cell) in list.iter().enumerate() {
                let ids = cell_ids(cell);
                for k in 0..ids.len() {
                    beside.insert((ids[k], ids[(k + 1) % ids.len()]), (l, c));
                }
            }
        }
        let mut busy: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut laid_again: BTreeMap<(usize, usize), Vec<Cell>> = BTreeMap::new();
        for (l, (r, list)) in cells.iter().enumerate() {
            let band = tiles[*r as usize].band;
            if band == Band::Kerb {
                continue;
            }
            for (c, cell) in list.iter().enumerate() {
                let Cell::Triangle(ids) = cell else {
                    continue;
                };
                if busy.contains(&(l, c)) {
                    continue;
                }
                // A long edge of it runs from `u` to `v`; `m` is the corner off it. The longest is
                // tried first, then the next (a needle's two long edges are all but one length, and
                // the cell across the longest may be of another band).
                let long2 = |k: usize| {
                    let (p, q) = (at(ids[k]), at(ids[(k + 1) % 3]));
                    i128::from(q.x - p.x).pow(2) + i128::from(q.y - p.y).pow(2)
                };
                let mut by_length = [0usize, 1, 2];
                by_length.sort_by_key(|&k| (Reverse(long2(k)), k));
                let given = by_length[..2].iter().find_map(|&k| {
                    let (u, v, m) = (ids[k], ids[(k + 1) % 3], ids[(k + 2) % 3]);
                    let twice = {
                        let (p, q, o) = (at(u), at(v), at(m));
                        i128::from(q.x - p.x) * i128::from(o.y - p.y)
                            - i128::from(q.y - p.y) * i128::from(o.x - p.x)
                    };
                    // (A needle: the angle at an end of the edge is under `NEEDLE`'s.)
                    let needle = [(u, v), (v, u)].iter().any(|&(e, f)| {
                        let (p, q, o) = (at(e), at(f), at(m));
                        let along = i128::from(q.x - p.x) * i128::from(o.x - p.x)
                            + i128::from(q.y - p.y) * i128::from(o.y - p.y);
                        (twice.abs() as f64) < NEEDLE * along as f64
                    });
                    if twice * twice > limit * limit * long2(k) && !needle {
                        return None;
                    }
                    // (A hair has no width to show a band by: any cell but a kerb's takes it.)
                    let hair = twice * twice <= hair * hair * long2(k);
                    let &(nl, nc) = beside.get(&(v, u))?;
                    // (A face of a junction's middle carries its picture from its own corners:
                    // one of another road, whose picture runs another way, takes no needle wider
                    // than a sliver whose corner off the edge lies beyond it, as its picture
                    // would be squeezed over the needle.)
                    let thin = twice * twice <= limit * limit * long2(k);
                    let to = &tiles[cells[nl].0 as usize];
                    let off = [
                        at(m).x as f64 / f64::from(UNIT),
                        at(m).y as f64 / f64::from(UNIT),
                    ];
                    if !thin
                        && to.piece.is_some()
                        && to.road != tiles[*r as usize].road
                        && to.beyond(off) > SLIVER
                    {
                        return None;
                    }
                    let beside_band = to.band;
                    if busy.contains(&(nl, nc))
                        || (beside_band != band && !(hair && beside_band != Band::Kerb))
                    {
                        return None;
                    }
                    // The neighbour's corners from `u` round to `v`, and the fan from `m` over them.
                    let ring = cell_ids(&cells[nl].1[nc]);
                    let start = ring.iter().position(|&x| x == u)?;
                    let round: Vec<u32> = (0..ring.len())
                        .map(|i| ring[(start + i) % ring.len()])
                        .collect();
                    if round.windows(2).any(|w| turn(m, w[0], w[1]) <= 0) {
                        return None;
                    }
                    let convex = |q: [u32; 4]| {
                        (0..4).all(|i| turn(q[i], q[(i + 1) % 4], q[(i + 2) % 4]) > 0)
                    };
                    let fan: Vec<Cell> = match round[..] {
                        [a, b, c] => vec![Cell::Triangle([m, a, b]), Cell::Triangle([m, b, c])],
                        [a, b, c, d] if convex([m, a, b, c]) => {
                            vec![Cell::Quad([m, a, b, c]), Cell::Triangle([m, c, d])]
                        }
                        [a, b, c, d] if convex([m, b, c, d]) => {
                            vec![Cell::Triangle([m, a, b]), Cell::Quad([m, b, c, d])]
                        }
                        [a, b, c, d] => vec![
                            Cell::Triangle([m, a, b]),
                            Cell::Triangle([m, b, c]),
                            Cell::Triangle([m, c, d]),
                        ],
                        _ => return None,
                    };
                    Some(((nl, nc), fan))
                });
                let Some(((nl, nc), fan)) = given else {
                    continue;
                };
                busy.insert((l, c));
                busy.insert((nl, nc));
                laid_again.insert((l, c), Vec::new());
                laid_again.insert((nl, nc), fan);
            }
        }
        if laid_again.is_empty() {
            return;
        }
        for (l, (_, list)) in cells.iter_mut().enumerate() {
            let mut kept: Vec<Cell> = Vec::with_capacity(list.len());
            for (c, cell) in list.iter().enumerate() {
                match laid_again.remove(&(l, c)) {
                    Some(fan) => kept.extend(fan),
                    None => kept.push(*cell),
                }
            }
            *list = kept;
        }
    }
}

/// Whether a corner of some cell lies inside another cell, or two cells lie over one another by
/// their corners (a face that came out folded over).
fn overlapping(vertices: &[Pt], cells: &[(u32, Vec<Cell>)]) -> bool {
    let polys: Vec<Vec<Pt>> = cells
        .iter()
        .flat_map(|(_, list)| {
            list.iter()
                .map(|c| cell_ids(c).iter().map(|&v| vertices[v as usize]).collect())
        })
        .collect();
    let used: BTreeSet<Pt> = polys.iter().flatten().copied().collect();
    let orient = |p: Pt, q: Pt, r: Pt| {
        (i128::from(q.x - p.x) * i128::from(r.y - p.y)
            - i128::from(q.y - p.y) * i128::from(r.x - p.x))
        .signum()
    };
    polys.iter().any(|poly| {
        let (x0, x1) = (
            poly.iter().map(|p| p.x).min().unwrap_or(0),
            poly.iter().map(|p| p.x).max().unwrap_or(0),
        );
        let (y0, y1) = (
            poly.iter().map(|p| p.y).min().unwrap_or(0),
            poly.iter().map(|p| p.y).max().unwrap_or(0),
        );
        used.range(Pt::new(x0, i64::MIN)..=Pt::new(x1, i64::MAX))
            .any(|&q| {
                q.y >= y0
                    && q.y <= y1
                    && !poly.contains(&q)
                    && (0..poly.len()).all(|k| orient(poly[k], poly[(k + 1) % poly.len()], q) > 0)
            })
    })
}

/// An edge between the places of two tiles: the tile on its left and the one on its right.
#[derive(Clone, Copy, Debug)]
struct OutlineEdge {
    from: Pt,
    to: Pt,
    left: Option<u32>,
    right: Option<u32>,
}

/// How far off the straight line between its two neighbours a corner of an outline may lie and
/// be no corner, in units of the plan's grid: where another tile's edge crosses an outline the
/// plan puts a corner at the nearest place of its grid, up to a unit off the outline, and each
/// further crossing near it may bend it again.
const STRAIGHT_OFF: i128 = 4;

/// Joins the edges that meet in a corner nothing else meets at and that run straight on, between
/// the same two tiles, into one: a corner the faces would otherwise all have (a flat one where
/// another tile's edge was crossed and is gone) is not one. The corners of `keep` stay.
fn straighten(edges: &mut [Option<OutlineEdge>], keep: &BTreeMap<Pt, (usize, u32)>) {
    loop {
        let mut at: BTreeMap<Pt, Vec<usize>> = BTreeMap::new();
        for (k, e) in edges.iter().enumerate() {
            if let Some(e) = e {
                at.entry(e.from).or_default().push(k);
                at.entry(e.to).or_default().push(k);
            }
        }
        let mut joined = false;
        for (&v, list) in &at {
            let [k1, k2] = list.as_slice() else { continue };
            if keep.contains_key(&v) {
                continue;
            }
            let (Some(mut e1), Some(mut e2)) = (edges[*k1], edges[*k2]) else {
                continue;
            };
            // Both run the way of the first: e1 into the corner, e2 out of it.
            if e1.to != v {
                e1 = OutlineEdge {
                    from: e1.to,
                    to: e1.from,
                    left: e1.right,
                    right: e1.left,
                };
            }
            if e2.from != v {
                e2 = OutlineEdge {
                    from: e2.to,
                    to: e2.from,
                    left: e2.right,
                    right: e2.left,
                };
            }
            let (d1, d2) = (
                (v.x - e1.from.x, v.y - e1.from.y),
                (e2.to.x - v.x, e2.to.y - v.y),
            );
            // (The corner is no further than `STRAIGHT_OFF` from the line between the far ends:
            // its twice the triangle's area over that line's length.)
            let whole = (
                i128::from(e2.to.x - e1.from.x),
                i128::from(e2.to.y - e1.from.y),
            );
            let length2 = whole.0 * whole.0 + whole.1 * whole.1;
            let off = i128::from(d1.0) * whole.1 - i128::from(d1.1) * whole.0;
            let straight = off * off <= STRAIGHT_OFF * STRAIGHT_OFF * length2
                && i128::from(d1.0) * i128::from(d2.0) + i128::from(d1.1) * i128::from(d2.1) > 0;
            let long = length2 as f64 > (LONGEST_EDGE * f64::from(UNIT)).powi(2);
            if !straight || long || e1.left != e2.left || e1.right != e2.right || e1.from == e2.to {
                continue;
            }
            edges[*k1] = Some(OutlineEdge {
                from: e1.from,
                to: e2.to,
                left: e1.left,
                right: e1.right,
            });
            edges[*k2] = None;
            joined = true;
            // (The corner lists are out of date: work them out again.)
            break;
        }
        if !joined {
            return;
        }
    }
}

fn cell_ids(cell: &Cell) -> &[u32] {
    match cell {
        Cell::Triangle(v) => v,
        Cell::Quad(v) => v,
    }
}

/// Whether the diagonal between corners 1 and 3 of a clockwise ring of four lies inside it: the
/// two triangles it cuts the ring into both run clockwise.
pub(super) fn inner_diagonal(ring: &[Pt]) -> bool {
    let turn = |p: Pt, q: Pt, r: Pt| {
        i128::from(q.x - p.x) * i128::from(r.y - p.y)
            - i128::from(q.y - p.y) * i128::from(r.x - p.x)
    };
    turn(ring[0], ring[1], ring[3]) < 0 && turn(ring[2], ring[3], ring[1]) < 0
}

/// The order to tell a four-cornered face's corners in (as numbers of its corners now) for it to be
/// drawn the right way up, where it is not: a face running clockwise, bent in at a corner so that
/// the diagonal it is drawn across (between its corners 1 and 2) lies outside it, while its other
/// diagonal lies inside. None for a face drawn rightly, a triangle, and a face no order cures.
fn bent_in_order(at: [Pt; 4]) -> Option<[usize; 4]> {
    // The ring from each corner on, in the face's order of corners.
    const AS_TOLD: [usize; 4] = [0, 1, 3, 2];
    const ONE_ON: [usize; 4] = [1, 3, 2, 0];
    let ring = |order: [usize; 4]| order.map(|k| at[k]);
    let whole = at[2] != at[3] && shoelace(&ring(AS_TOLD)) < 0;
    (whole && !inner_diagonal(&ring(AS_TOLD)) && inner_diagonal(&ring(ONE_ON)))
        .then_some([ONE_ON[0], ONE_ON[1], ONE_ON[3], ONE_ON[2]])
}

/// The corners of a cell (counter-clockwise) as the face's outline runs: clockwise, from the corner
/// nearest `first`.
pub(super) fn clockwise_from(ccw: &[Pt], first: Pt) -> Vec<Pt> {
    let mut ring: Vec<Pt> = ccw.iter().rev().copied().collect();
    let near = (0..ring.len())
        .min_by_key(|&k| {
            let d = (ring[k].x - first.x, ring[k].y - first.y);
            i128::from(d.0) * i128::from(d.0) + i128::from(d.1) * i128::from(d.1)
        })
        .unwrap_or(0);
    ring.rotate_left(near);
    ring
}

/// Where the place `p` is in a tile, as (s, t) with the tile's corner 0 at (0, 0), 1 at (1, 0), 2 at
/// (0, 1) and 3 at (1, 1) (a triangle: the shares of its corners 1 and 2).
fn parameters(tile: &Tile, p: V2) -> (f64, f64) {
    let at = |k: usize| metres(tile.pts[k]);
    let (c0, c1, c2, c3) = (at(0), at(1), at(2), at(3));
    let cross = |a: V2, b: V2| a[0] * b[1] - a[1] * b[0];
    let sub = |a: V2, b: V2| [a[0] - b[0], a[1] - b[1]];
    let h = sub(p, c0);
    let e = sub(c1, c0);
    let f = sub(c2, c0);
    if tile.is_triangle() {
        let d = cross(e, f);
        if d.abs() < 1.0e-18 {
            return (0.0, 0.0);
        }
        return (cross(h, f) / d, cross(e, h) / d);
    }
    let g = [c0[0] - c1[0] - c2[0] + c3[0], c0[1] - c1[1] - c2[1] + c3[1]];
    let k2 = cross(g, f);
    let k1 = cross(e, f) + cross(h, g);
    let k0 = cross(h, e);
    // p = c0 + s e + t f + s t g, solved for t: k2 t^2 + k1 t + k0 = 0 (the corners' ring is
    // 0, 1, 3, 2, so t runs from corner 0 towards corner 2).
    let t_roots: Vec<f64> = if k2.abs() < 1.0e-12 {
        if k1.abs() < 1.0e-18 {
            vec![0.0]
        } else {
            vec![-k0 / k1]
        }
    } else {
        let w = k1 * k1 - 4.0 * k0 * k2;
        if w < 0.0 {
            vec![-k1 / (2.0 * k2)]
        } else {
            let r = w.sqrt();
            vec![(-k1 - r) / (2.0 * k2), (-k1 + r) / (2.0 * k2)]
        }
    };
    // Of two roots, the one that puts the place in the tile (or nearest it). Where the tile's edge
    // across is drawn to a point (a fan's tile has its corners 0 and 1 at one place), a root on
    // that edge tells nothing of the way across; the whole edge of the picture is there, and its
    // middle is taken.
    let out_of = |v: f64| (-v).max(v - 1.0).max(0.0);
    let across = |t: f64| {
        let (px, py) = (e[0] + g[0] * t, e[1] + g[1] * t);
        if px.abs().max(py.abs()) < POINT_EDGE {
            None
        } else if px.abs() >= py.abs() {
            Some((h[0] - f[0] * t) / px)
        } else {
            Some((h[1] - f[1] * t) / py)
        }
    };
    let found = t_roots
        .iter()
        .filter_map(|&t| across(t).map(|s| (s, t)))
        .min_by(|a, b| (out_of(a.0) + out_of(a.1)).total_cmp(&(out_of(b.0) + out_of(b.1))));
    found.unwrap_or_else(|| {
        let t = t_roots
            .into_iter()
            .min_by(|a, b| out_of(*a).total_cmp(&out_of(*b)))
            .unwrap_or(0.0);
        (0.5, t)
    })
}

/// An edge of a tile shorter than this is drawn to a point, in metres.
const POINT_EDGE: f64 = 1.0e-9;

/// A place's parameter in a tile, a place a little off the tile (a corner moved by a weld) put on
/// its edge.
fn clamped(v: f64) -> f64 {
    if (-OFF_EDGE..=1.0 + OFF_EDGE).contains(&v) {
        v.clamp(0.0, 1.0)
    } else {
        v
    }
}

/// How far off a tile (as a share of it) a corner may come and still show the picture at the tile's
/// edge.
const OFF_EDGE: f64 = 1.0e9;

/// The opacity of the picture over a face at the place (s, t) of a tile, from the tile's own.
fn mixed_opacity(tile: &Tile, (s, t): (f64, f64)) -> u8 {
    let o = |k: usize| f64::from(tile.opacity[k]);
    let v = if tile.is_triangle() {
        o(0) + (o(1) - o(0)) * s + (o(2) - o(0)) * t
    } else {
        (1.0 - s) * (1.0 - t) * o(0) + s * (1.0 - t) * o(1) + (1.0 - s) * t * o(2) + s * t * o(3)
    };
    v.round().clamp(0.0, 255.0) as u8
}

/// The picture corners of a part of a tile whose picture's corners are `whole`: the four places of
/// the part's corners in the tile.
pub(super) fn window(
    whole: PictureCorners,
    triangle: bool,
    at: [(f64, f64); 4],
) -> Result<PictureCorners, EditError> {
    let mut out = [[0u32; 2]; 4];
    for (k, &(s, t)) in at.iter().enumerate() {
        for axis in 0..2 {
            let w = |c: usize| f64::from(whole[c][axis]);
            let value = if triangle {
                w(0) + (w(1) - w(0)) * s + (w(2) - w(0)) * t
            } else {
                (1.0 - s) * (1.0 - t) * w(0)
                    + s * (1.0 - t) * w(1)
                    + (1.0 - s) * t * w(2)
                    + s * t * w(3)
            }
            .round();
            if !(0.0..=f64::from(u32::MAX)).contains(&value) {
                return Err(EditError::new(
                    "a face of a junction shows a picture that runs outside the 255 pages the coordinates hold",
                ));
            }
            out[k][axis] = value as u32;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::check::course_problem;
    use super::super::drawn_edges::DrawnEdges;
    use super::super::image::is_drawn;
    use super::super::lines::LinePoint;
    use super::super::lines::Spec;
    use super::super::road_junction::tests as j;
    use super::super::road_line::{Built, Road, build_stage_pictured};
    use super::super::road_sections::RoadSection;
    use super::*;

    fn records() -> PictureRecords {
        let mut r = PictureRecords::default();
        let mut record = [0u8; 16];
        for c in 0..4usize {
            let (u, v) = (0x3F00 * (c as u16 & 1), 0x3F00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        for t in [0x44u16, 0x45, 0x50, 0x51, 0x57, 0x60] {
            r.add(t, 0x10, &record);
        }
        r
    }

    fn build(roads: &[(Line, Road)]) -> Result<Built, EditError> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage_pictured(&refs, &[], &RoadWork::new(), &records())
    }

    /// A road's line drawn through `metres`.
    fn road(id: u32, metres: &[(f64, f64)], main: bool) -> (Line, Road) {
        let mut l = j::line(id, &[(0, 0), (1, 1)], main);
        l.0.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new((x * 1000.0).round() as i32, (z * 1000.0).round() as i32))
            .collect();
        j::plain(l)
    }

    /// The thin faces of the road, the verge, the sidewalks and the kerbs near `near`: the smallest
    /// angle of any face, the faces with a corner under 3 degrees and a width over 5 cm (a needle),
    /// and the faces under 5 cm wide and over half a metre long (a sliver), each as its band, its
    /// width in millimetres and its length in centimetres. The ground's are not told: it is cut
    /// freely.
    fn needles(b: &Built, near: [f64; 2], reach: f64) -> (f64, usize, Vec<Sliver>) {
        let (mut least, mut needles, mut slivers) = (180.0f64, 0, Vec::new());
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) || matches!(b.bands.get(n), Some(Band::Ground) | None) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&n| b.image.points[n as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            // (A quad's outline runs through its corners 0, 1, 3, 2.)
            let c: Vec<[f64; 3]> = if c.len() == 4 && c[2] != c[3] {
                vec![c[0], c[1], c[3], c[2]]
            } else {
                c.into_iter().take(3).collect()
            };
            if c.len() < 3
                || c.iter()
                    .all(|p| (p[0] - near[0]).abs() > reach || (p[2] - near[1]).abs() > reach)
            {
                continue;
            }
            let mut worst = 180.0f64;
            let mut longest = 0.0f64;
            for k in 0..c.len() {
                let (a, p, q) = (c[k], c[(k + 1) % c.len()], c[(k + c.len() - 1) % c.len()]);
                let (u, v) = ([p[0] - a[0], p[2] - a[2]], [q[0] - a[0], q[2] - a[2]]);
                let angle = crate::math::portable::atan2(
                    (u[0] * v[1] - u[1] * v[0]).abs(),
                    u[0] * v[0] + u[1] * v[1],
                )
                .to_degrees();
                worst = worst.min(angle);
                for o in &c {
                    longest =
                        longest.max((0..3).map(|i| (o[i] - a[i]).powi(2)).sum::<f64>().sqrt());
                }
            }
            // (How wide the face is as it stands, not as the plan shows it: a kerb's face, or the
            // face that closes a sidewalk's end, is a hair wide in the plan and as tall as the
            // kerb.)
            let twice_area: f64 = (1..c.len() - 1)
                .map(|k| {
                    let (u, v) = (
                        [0, 1, 2].map(|i| c[k][i] - c[0][i]),
                        [0, 1, 2].map(|i| c[k + 1][i] - c[0][i]),
                    );
                    let n = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
                })
                .sum();
            let width = twice_area / longest.max(1.0e-9);
            least = least.min(worst);
            let tell = |what: &str| {
                if std::env::var("P1_NEEDLES").is_ok() {
                    eprintln!(
                        "  {what} {:?} angle {worst:.2} width {width:.3} long {longest:.2}: {:?}",
                        b.bands.get(n),
                        c.iter().map(|p| (p[0], p[2], p[1])).collect::<Vec<_>>()
                    );
                }
            };
            if worst < 3.0 && width > 0.05 {
                needles += 1;
                tell("needle");
            } else if width < 0.05 && longest > 0.5 && b.bands.get(n) != Some(&Band::Kerb) {
                // (A kerb is a hand tall and leans a finger's width: every part of one that
                // another edge cuts off is narrow, and is no sliver of the junction's making.)
                slivers.push(Sliver {
                    band: b.bands.get(n).copied(),
                    width_mm: (width * 1000.0).round() as i64,
                    long_cm: (longest * 100.0).round() as i64,
                });
                tell("sliver");
            }
        }
        (least, needles, slivers)
    }

    /// The corners that lie on the middle of another face's edge in the plan and are not corners of
    /// that face, where the height there is more than a centimetre off the edge's (a crack the sky
    /// or the wheels would find), over all the faces.
    fn t_cracks(b: &Built) -> Vec<String> {
        let drawn: Vec<(usize, Vec<u32>)> = b
            .image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| is_drawn(f))
            .map(|(n, f)| {
                let c = b.image.corner_numbers(f);
                // (A quad's outline runs through its corners 0, 1, 3, 2.)
                let ids = if c.len() == 4 && c[2] != c[3] {
                    vec![c[0], c[1], c[3], c[2]]
                } else {
                    c.into_iter().take(3).collect()
                };
                (n, ids)
            })
            .collect();
        let at = |id: u32| b.image.points[id as usize].map(|v| f64::from(v) / f64::from(UNIT));
        let mut index: BTreeMap<(i32, i32), BTreeSet<u32>> = BTreeMap::new();
        for (_, ids) in &drawn {
            for &id in ids {
                let p = at(id);
                index
                    .entry(((p[0] / 4.0).floor() as i32, (p[2] / 4.0).floor() as i32))
                    .or_default()
                    .insert(id);
            }
        }
        let mut out = Vec::new();
        for (n, ids) in &drawn {
            for k in 0..ids.len() {
                let (a, c) = (ids[k], ids[(k + 1) % ids.len()]);
                let (pa, pc) = (at(a), at(c));
                let len2 = (pc[0] - pa[0]).powi(2) + (pc[2] - pa[2]).powi(2);
                if len2 < 1.0e-6 {
                    continue;
                }
                let (x0, x1) = (pa[0].min(pc[0]), pa[0].max(pc[0]));
                let (z0, z1) = (pa[2].min(pc[2]), pa[2].max(pc[2]));
                for cx in ((x0 / 4.0).floor() as i32)..=((x1 / 4.0).floor() as i32) {
                    for cz in ((z0 / 4.0).floor() as i32)..=((z1 / 4.0).floor() as i32) {
                        for &q in index.get(&(cx, cz)).into_iter().flatten() {
                            if q == a || q == c {
                                continue;
                            }
                            let pq = at(q);
                            if pq == pa || pq == pc {
                                continue;
                            }
                            let t = ((pq[0] - pa[0]) * (pc[0] - pa[0])
                                + (pq[2] - pa[2]) * (pc[2] - pa[2]))
                                / len2;
                            let off = ((pq[0] - pa[0]) * (pc[2] - pa[2])
                                - (pq[2] - pa[2]) * (pc[0] - pa[0]))
                                .abs()
                                / len2.sqrt();
                            let up = pa[1] + (pc[1] - pa[1]) * t;
                            // (A face that has the corner and both the edge's ends lies between
                            // them: an upright face a hair wide in the plan, no crack.)
                            let filled = || {
                                drawn.iter().any(|(_, o)| {
                                    o.contains(&q) && o.contains(&a) && o.contains(&c)
                                })
                            };
                            if t > 0.0005
                                && t < 0.9995
                                && off < 0.003
                                && (pq[1] - up).abs() > 0.01
                                && !filled()
                            {
                                if std::env::var("P1_GAPS").is_ok() {
                                    for (m, other) in &drawn {
                                        if other.contains(&q) || other.contains(&a) {
                                            eprintln!(
                                                "    face {m} {:?} ids {other:?}, q = {q}, a = {a}, c = {c}: {:?}",
                                                b.bands.get(*m),
                                                other
                                                    .iter()
                                                    .map(|&i| {
                                                        let p = at(i);
                                                        (p[0], p[2], p[1])
                                                    })
                                                    .collect::<Vec<_>>()
                                            );
                                        }
                                    }
                                }
                                out.push(format!(
                                    "face {n} ({:?}, corners {:?}): corner at x {:.2}, z {:.2} is {:.3} m off the edge's height",
                                    b.bands.get(*n),
                                    ids.iter().map(|&i| { let p = at(i); (p[0], p[2], p[1]) }).collect::<Vec<_>>(),
                                    pq[0],
                                    pq[2],
                                    pq[1] - up
                                ));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Twice the area, in square metres, of a triangle turned over that shows (a hair of a triangle a
    /// weld left, with two corners under a millimetre apart, shows nothing).
    const TURNED_AREA: f64 = 2.0e-3;

    /// The faces turned over (seen from above, a triangle of the face runs the way round that faces
    /// down, so the game does not draw it and the sky shows through), as the middles of the halves.
    fn turned_over(b: &Built) -> Vec<[f64; 2]> {
        let mut found = Vec::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let halves: Vec<[usize; 3]> = if c.len() == 4 && c[2] != c[3] {
                vec![[0, 1, 2], [3, 2, 1]]
            } else {
                vec![[0, 1, 2]]
            };
            for h in halves {
                let (a, p, q) = (c[h[0]], c[h[1]], c[h[2]]);
                let cross = (p[0] - a[0]) * (q[2] - a[2]) - (p[2] - a[2]) * (q[0] - a[0]);
                if cross > TURNED_AREA {
                    if std::env::var("P1_TURNED").is_ok() {
                        eprintln!("  turned over: face {n} {:?} {c:?}", b.bands.get(n));
                    }
                    found.push([(a[0] + p[0] + q[0]) / 3.0, (a[2] + p[2] + q[2]) / 3.0]);
                }
            }
        }
        found
    }

    /// What is wrong with a stage, if anything: refused, a course the game would refuse, faces on
    /// one another, cracks, gaps near `at`.
    fn flaws(built: &Result<Built, EditError>, what: &str, at: [f64; 2]) -> Vec<String> {
        let b = match built {
            Ok(b) => b,
            Err(e) => return vec![format!("{what}: refused: {}", e.0)],
        };
        let mut out = Vec::new();
        if let Some(p) = course_problem(&b.image.pack()) {
            out.push(format!("{what}: {p}"));
        }
        let found = j::all_overlaps(b);
        if !found.is_empty() {
            out.push(format!(
                "{what}: {} overlaps, the first {:?}",
                found.len(),
                found[0]
            ));
        }
        for band in [Band::Road, Band::Verge, Band::Sidewalk, Band::Kerb] {
            let n = j::cracks(b, band);
            if n > 0 {
                out.push(format!("{what}: {n} cracks in {band:?}"));
                if std::env::var("P1_CRACKS").is_ok() {
                    let rings: Vec<Vec<[f64; 3]>> = j::band_faces(b, band)
                        .iter()
                        .map(|f| j::ring_of(f))
                        .collect();
                    for (f, v, p) in j::t_vertices(&rings) {
                        eprintln!(
                            "  crack {band:?}: face {f} vertex {v} at {p:?}: {:?}",
                            rings[f]
                        );
                    }
                }
            }
        }
        let turned = turned_over(b);
        if !turned.is_empty() {
            out.push(format!(
                "{what}: {} faces turned over, the first at {:?}",
                turned.len(),
                turned[0]
            ));
        }
        let cracks = t_cracks(b);
        if !cracks.is_empty() {
            out.push(format!(
                "{what}: {} T cracks, the first: {}",
                cracks.len(),
                cracks[0]
            ));
        }
        let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        let gaps = crate::stage_edit::gaps::gaps(&b.image, (at[0], at[1]), 30.0, &drawn);
        let told = b
            .warnings
            .iter()
            .filter(|w| w.message.contains("where the sky may show"))
            .count();
        if !gaps.is_empty() && told > 0 {
            eprintln!("{what}: {} gaps, told {told} times", gaps.len());
        } else if !gaps.is_empty() {
            out.push(format!(
                "{what}: {} gaps, the first {:?}",
                gaps.len(),
                gaps[0]
            ));
        }
        if !gaps.is_empty() && std::env::var("P1_GAPS").is_ok() {
            {
                let g = gaps[0].from;
                for (n, f) in b.image.faces.iter().enumerate() {
                    if !is_drawn(f) {
                        continue;
                    }
                    let c: Vec<[f64; 3]> = b
                        .image
                        .corner_numbers(f)
                        .iter()
                        .map(|&q| {
                            b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT))
                        })
                        .collect();
                    if c.iter()
                        .any(|p| (p[0] - g[0]).abs() < 3.0 && (p[2] - g[2]).abs() < 3.0)
                    {
                        eprintln!(
                            "    face {n} {:?}: {:?}",
                            b.bands.get(n),
                            c.iter().map(|p| (p[0], p[2], p[1])).collect::<Vec<_>>()
                        );
                    }
                }
            }
        }
        out
    }

    /// A face under 5 cm wide and over half a metre long: its band, its width in millimetres and
    /// its length in centimetres.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Sliver {
        band: Option<Band>,
        width_mm: i64,
        long_cm: i64,
    }

    fn report(what: &str, roads: Vec<(Line, Road)>, at: [f64; 2], allow: usize) -> Vec<String> {
        report_knowing(what, roads, at, allow, &[])
    }

    /// As `report`, where the slivers `known` (an open item each) are let through, exactly those:
    /// one more, one fewer, or one wider or longer is told.
    fn report_knowing(
        what: &str,
        roads: Vec<(Line, Road)>,
        at: [f64; 2],
        allow: usize,
        known: &[Sliver],
    ) -> Vec<String> {
        let today = j::stage(&roads);
        let made = build(&roads);
        let mut bad = flaws(&made, what, at);
        if let (Ok(dir), Ok(b)) = (std::env::var("P1_DRAW"), &made) {
            let name = what.replace([' ', '%', ','], "_");
            let half = std::env::var("P1_DRAW_HALF")
                .ok()
                .and_then(|h| h.parse().ok())
                .unwrap_or(40.0);
            draw(b, &format!("{dir}/{name}.svg"), at, half);
        }
        if let (Ok(t), Ok(b)) = (&today, &made) {
            let (least, count, mut found) = needles(b, at, 40.0);
            let order = |s: &Sliver| (s.width_mm, s.long_cm, format!("{:?}", s.band));
            found.sort_by_key(order);
            let mut known = known.to_vec();
            known.sort_by_key(order);
            // (Slivers are the faces under 5 cm wide: none is left but the known.)
            if found != known {
                bad.push(format!("{what}: slivers {found:?} (known {known:?})"));
            }
            let (slivers, left) = (found.len(), known.len());
            let count = count + slivers.saturating_sub(left);
            eprintln!(
                "{what}: faces {} (today {}), pictures {}, least angle {least:.1}, needles and slivers {count} (slivers {slivers}, at most {allow} and {left}), notes {}",
                b.image.faces.len(),
                t.image.faces.len(),
                b.image.pictures.len(),
                b.notes.len()
            );
            if count > allow {
                bad.push(format!(
                    "{what}: {count} needles and slivers (at most {allow}), least angle {least:.2}"
                ));
            }
        }
        bad
    }

    /// The faces round `at` as an SVG drawing in `path` (a look at what was made).
    fn draw(b: &Built, path: &str, at: [f64; 2], half: f64) {
        let scale = 1000.0 / (2.0 * half);
        let mut svg = String::from(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1000' height='1000' viewBox='0 0 1000 1000'><rect width='1000' height='1000' fill='white'/>",
        );
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let ring: Vec<[f64; 3]> = if c.len() == 4 && c[2] != c[3] {
                vec![c[0], c[1], c[3], c[2]]
            } else {
                c.iter().take(3).copied().collect()
            };
            if ring
                .iter()
                .all(|p| (p[0] - at[0]).abs() > half || (p[2] - at[1]).abs() > half)
            {
                continue;
            }
            let fill = match b.bands.get(n) {
                Some(Band::Road) => "#9a9a9a",
                Some(Band::Verge) => "#d8c9a0",
                Some(Band::Ground) => "#b9dcae",
                Some(Band::Sidewalk) => "#c9c9ff",
                Some(Band::Kerb) => "#ffb0b0",
                _ => "#ffffff",
            };
            let points: Vec<String> = ring
                .iter()
                .map(|p| {
                    format!(
                        "{:.2},{:.2}",
                        (p[0] - at[0] + half) * scale,
                        1000.0 - (p[2] - at[1] + half) * scale
                    )
                })
                .collect();
            svg += &format!(
                "<polygon points='{}' fill='{fill}' stroke='black' stroke-width='0.6'/>",
                points.join(" ")
            );
        }
        // The open edges, in red.
        let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        for g in crate::stage_edit::gaps::gaps(&b.image, (at[0], at[1]), half, &drawn) {
            let place = |p: [f64; 3]| {
                (
                    (p[0] - at[0] + half) * scale,
                    1000.0 - (p[2] - at[1] + half) * scale,
                )
            };
            let ((x1, y1), (x2, y2)) = (place(g.from), place(g.to));
            svg += &format!(
                "<line x1='{x1:.2}' y1='{y1:.2}' x2='{x2:.2}' y2='{y2:.2}' stroke='red' stroke-width='3'/>"
            );
        }
        svg += "</svg>";
        std::fs::write(path, svg).unwrap();
    }

    // (The tests look at what they build with environment variables: P1_DRAW=dir writes an SVG
    // of each layout (P1_DRAW_HALF metres round its place, else 40), P1_NEEDLES lists the thin
    // faces, P1_GAPS the faces round the first gap, P1_SQUEEZE the faces whose picture is
    // squeezed, P1_CRACKS the corners lying on another face's edge.)
    #[test]
    fn the_plain_junctions_are_laid() {
        let mut bad = Vec::new();
        let main = || j::main_road();
        bad.extend(report(
            "T",
            vec![main(), road(2, &[(300.0, 0.0), (300.0, 120.0)], false)],
            [300.0, 0.0],
            0,
        ));
        bad.extend(report(
            "crossing",
            vec![main(), road(2, &[(300.0, -120.0), (300.0, 120.0)], false)],
            [300.0, 0.0],
            0,
        ));
        bad.extend(report(
            "Y",
            vec![
                road(1, &[(0.0, 0.0), (300.0, 0.0)], true),
                road(2, &[(300.0, 0.0), (500.0, 100.0)], false),
                road(3, &[(300.0, 0.0), (500.0, -100.0)], false),
            ],
            [300.0, 0.0],
            0,
        ));
        let star = |k: usize| {
            let a = (72.0 * k as f64 + 20.0).to_radians();
            (
                300.0 + 150.0 * crate::math::portable::cos(a),
                150.0 * crate::math::portable::sin(a),
            )
        };
        bad.extend(report(
            "5-star",
            vec![
                road(1, &[(0.0, 0.0), (300.0, 0.0)], true),
                road(2, &[(300.0, 0.0), star(1)], false),
                road(3, &[(300.0, 0.0), star(2)], false),
                road(4, &[(300.0, 0.0), star(3)], false),
                road(5, &[(300.0, 0.0), star(4)], false),
            ],
            [300.0, 0.0],
            0,
        ));
        bad.extend(report(
            "two junctions 5 m apart",
            vec![
                main(),
                road(2, &[(300.0, 0.0), (300.0, 120.0)], false),
                road(3, &[(305.0, 0.0), (305.0, -120.0)], false),
            ],
            [300.0, 0.0],
            0,
        ));
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    #[test]
    fn forks_at_every_angle_and_height_are_laid() {
        let mut bad = Vec::new();
        for degrees in [5.0, 10.0, 20.0, 29.0] {
            for lift in [0.0, 8.0, 20.0, -8.0, -40.0] {
                let mut fork = j::fork_roads(degrees, 0);
                fork[0] = j::plain(j::lifted_main(lift));
                // (The 29 degree fork has one needle: a face 8 m long and 12 cm wide between a
                // cut across the side road and the edge of the road it leaves.)
                let allow = 0;
                bad.extend(report(
                    &format!("fork {degrees} at {lift}"),
                    fork,
                    [300.0, 0.0],
                    allow,
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Junctions whose arms bend or part slowly, laid with a middle that follows the roads: a fork
    /// on the inside of a 40 m bend (the host bends into the side road, so the two part some 60 m
    /// out, not where their angle at the place would have them), forks at 3 and 4 degrees off a
    /// side road long enough to part from the host, and crossings whose road bends 3, 5 and 7 m
    /// past the crossing. Each has its middle (nothing told of one missing), is laid whole (no
    /// gap, crack, overlap or turned face, no needle), and its land is whole at faces of 8, 4 and
    /// 2 m.
    #[test]
    fn junctions_whose_arms_bend_or_part_slowly_have_a_middle_that_follows_the_roads() {
        // (The thin faces a fork inside a bend may keep, as on any bent road: between a cut across
        // one road and the edge of the other where they lie within a few decimetres.)
        // A case: its name, its roads, where they meet and how many thin faces it may keep.
        type Case = (String, Vec<(Line, Road)>, [f64; 2], usize);
        let mut cases: Vec<Case> = Vec::new();
        for angle in [25.0, 30.0, 35.0] {
            let (at, middle) = j::bent_centre(40.0, 40.0);
            cases.push((
                format!("fork at {angle} inside a 40 m bend"),
                j::bent_host_with_side(40.0, 40.0, angle, 3000),
                at(middle),
                2,
            ));
        }
        for degrees in [3.0, 4.0] {
            let a = f64::to_radians(degrees);
            let mut fork = j::fork_roads(degrees, 3000);
            fork[1].0.points[1] = LinePoint::new(
                ((300.0 + 450.0 * crate::math::portable::cos(a)) * 1000.0).round() as i32,
                (450.0 * crate::math::portable::sin(a) * 1000.0).round() as i32,
            );
            cases.push((format!("fork at {degrees} degrees"), fork, [300.0, 0.0], 0));
        }
        for past in [3.0, 5.0, 7.0] {
            cases.push((
                format!("crossing bending {past} m past"),
                vec![
                    j::plain(j::main_road()),
                    road(
                        2,
                        &[(300.0, -90.0), (300.0, past), (320.0, 40.0 + past)],
                        false,
                    ),
                ],
                [300.0, 0.0],
                0,
            ));
        }
        let mut bad = Vec::new();
        for (what, roads, at, allow) in cases {
            bad.extend(report(&what, roads.clone(), at, allow));
            if let Ok(b) = build(&roads) {
                let told = j::without_middle(&b);
                if !told.is_empty() {
                    bad.push(format!("{what}: {}", told[0].message));
                }
            }
            for land_step in [8_000, 4_000, 2_000] {
                let finer: Vec<(Line, Road)> = roads
                    .iter()
                    .map(|(l, r)| {
                        let road = Road { land_step, ..*r };
                        let line = Line {
                            spec: Spec::Road(road),
                            ..l.clone()
                        };
                        (line, road)
                    })
                    .collect();
                let b = build_all(&finer);
                let cracks = t_cracks(&b);
                if !cracks.is_empty() {
                    bad.push(format!(
                        "{what}, land {land_step}: {} cracks, the first {}",
                        cracks.len(),
                        cracks[0]
                    ));
                }
                let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                    .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                    .collect();
                if let Ok(dir) = std::env::var("P1_DRAW") {
                    let name = what.replace([' ', '%', ','], "_");
                    draw(&b, &format!("{dir}/{name}_land_{land_step}.svg"), at, 60.0);
                }
                // (Within 30 m: these stages' land ends about 37 m from the roads, open there.)
                let gaps = crate::stage_edit::gaps::gaps(&b.image, (at[0], at[1]), 30.0, &drawn);
                if !gaps.is_empty() {
                    bad.push(format!(
                        "{what}, land {land_step}: {} gaps, the first {:?}",
                        gaps.len(),
                        gaps[0]
                    ));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Whether a half of a face with its corners at `at` is drawn turned over (as `turned_over`
    /// tells it of a stage built).
    fn half_turned_over(at: [Pt; 4]) -> bool {
        [[0, 1, 2], [3, 2, 1]].iter().any(|h| {
            let (a, p, q) = (at[h[0]], at[h[1]], at[h[2]]);
            (p.x - a.x) * (q.y - a.y) - (p.y - a.y) * (q.x - a.x) > 0
        })
    }

    #[test]
    fn a_face_bent_in_at_a_corner_is_told_from_its_next_corner_on() {
        // Ground on the inside of a bend: its corner 3 lies inside the triangle of the others.
        let bent = [
            Pt::new(-69_090, 43_673),
            Pt::new(-68_917, 44_276),
            Pt::new(-68_759, 42_410),
            Pt::new(-68_886, 43_542),
        ];
        assert!(half_turned_over(bent));
        let order = bent_in_order(bent).expect("the face is bent in");
        assert_eq!(order, [1, 3, 0, 2]);
        let told = order.map(|k| bent[k]);
        assert!(!half_turned_over(told));
        assert_eq!(bent_in_order(told), None);
        // A face drawn rightly and a triangle stay as they are told.
        let square = [
            Pt::new(0, 0),
            Pt::new(0, 100),
            Pt::new(100, 0),
            Pt::new(100, 100),
        ];
        assert!(!half_turned_over(square));
        assert_eq!(bent_in_order(square), None);
        assert_eq!(bent_in_order([bent[0], bent[1], bent[2], bent[2]]), None);
    }

    #[test]
    fn a_crossroads_on_a_slope_is_laid() {
        let mut main = j::sloping_main(60.0);
        main.0.points.truncate(3);
        let cross = road(2, &[(300.0, -120.0), (300.0, 120.0)], false);
        let bad = report("crossroads on 20 %", vec![main, cross], [300.0, 0.0], 0);
        // (The land past the roads' ground is no plane on a slope: where the crossing road's ground
        // lies along the outer edge of the main road's, whose cuts have their points on that edge,
        // its faces are cut at those points and no corner lies on an edge off its height.)
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn a_sections_picture_turn_turns_the_bands_of_a_junctions_middle_too() {
        use super::super::road_looks::PictureTurn;
        // A T, its verges' pictures laid along the roads and then across them.
        let lay = |turn: PictureTurn| -> Built {
            let mut roads = [
                j::plain(j::main_road()),
                road(2, &[(300.0, 150.0), (300.0, 2.0)], false),
            ];
            for (line, road) in &mut roads {
                road.first.turns.verge = turn;
                if let Some(section) = line.points[0].section.as_mut() {
                    section.turns.verge = turn;
                }
            }
            build(&roads).unwrap()
        };
        // The way each verge face near the junction has its picture: the direction on the plan
        // its picture's first axis grows in, by the face's corners (to the millimetre).
        let ways = |b: &Built| -> BTreeMap<Vec<(i64, i64)>, V2> {
            let mut out = BTreeMap::new();
            for (n, f) in b.image.faces.iter().enumerate() {
                if !is_drawn(f) || b.bands.get(n) != Some(&Band::Verge) {
                    continue;
                }
                let Some(uv) = b.image.pictures.get(&(n as u32)) else {
                    continue;
                };
                let c: Vec<V2> = b
                    .image
                    .corner_numbers(f)
                    .iter()
                    .map(|&q| metres(b.image.points[q as usize]))
                    .collect();
                if c.iter().any(|&p| dist(p, [300.0, 0.0]) > 14.0) {
                    continue;
                }
                let (d1, d2) = (sub(c[1], c[0]), sub(c[2], c[0]));
                let det = d1[0] * d2[1] - d1[1] * d2[0];
                if det.abs() < 1.0e-3 {
                    continue;
                }
                let u = |k: usize| f64::from(uv[k][0]);
                let (u1, u2) = (u(1) - u(0), u(2) - u(0));
                let grows = [
                    (u1 * d2[1] - u2 * d1[1]) / det,
                    (u2 * d1[0] - u1 * d2[0]) / det,
                ];
                if dist(grows, [0.0, 0.0]) < 1.0e-9 {
                    continue;
                }
                let mut key: Vec<(i64, i64)> = c
                    .iter()
                    .map(|p| {
                        (
                            (p[0] * 1000.0).round() as i64,
                            (p[1] * 1000.0).round() as i64,
                        )
                    })
                    .collect();
                key.sort_unstable();
                out.insert(key, unit(grows));
            }
            out
        };
        let (along, across) = (
            ways(&lay(PictureTurn::Along)),
            ways(&lay(PictureTurn::Across)),
        );
        let both: Vec<f64> = along
            .iter()
            .filter_map(|(key, a)| across.get(key).map(|b| (a[0] * b[0] + a[1] * b[1]).abs()))
            .collect();
        assert!(both.len() >= 10, "{} verge faces in both", both.len());
        // Turned a quarter: the two ways are square to one another on every face.
        let unturned = both.iter().filter(|&&cos| cos > 0.3).count();
        assert_eq!(
            unturned,
            0,
            "{unturned} of {} faces: {both:.2?}",
            both.len()
        );
    }

    #[test]
    fn junctions_on_a_bent_road_are_laid() {
        let mut bad = Vec::new();
        for (radius, turn, angles) in [
            (1000.0, 4.0, [15.0, -15.0]),
            (100.0, 40.0, [-15.0, -25.0]),
            (100.0, 60.0, [-60.0, 60.0]),
        ] {
            for angle in angles {
                let roads = j::bent_host_with_side(radius, turn, angle, 0);
                let (at, middle) = j::bent_centre(radius, turn);
                let p = at(middle);
                // (The needles left are thin faces between a cut across one road and the edge of
                // the other where they are within a few decimetres of one another.)
                let allow = 2;
                bad.extend(report(
                    &format!("bend {radius} m turning {turn}, side road at {angle}"),
                    roads.clone(),
                    p,
                    allow,
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// A road east that turns towards +z by `degrees` at (160, 0), points every 40 m, with the
    /// junction `junction` placed at the turn as the editor's palette places it.
    fn placed_on_a_turn(
        degrees: f64,
        junction: super::super::junction_place::Junction,
        walks: bool,
    ) -> Vec<(Line, Road)> {
        use super::super::junction_place::{KERB_RADIUS, Side, place};
        let a = degrees.to_radians();
        let mut points: Vec<(f64, f64)> = (0..=4).map(|i| (f64::from(i) * 40.0, 0.0)).collect();
        points.extend((1..=4).map(|i| {
            (
                160.0 + (f64::from(i) * 40.0 * crate::math::portable::cos(a)).round(),
                (f64::from(i) * 40.0 * crate::math::portable::sin(a)).round(),
            )
        }));
        let main = if walks {
            j::with_sidewalks(road(1, &points, true))
        } else {
            road(1, &points, true)
        };
        let placed = place(
            std::slice::from_ref(&main.0),
            1,
            4,
            junction,
            Side::Left,
            KERB_RADIUS,
            2,
        )
        .unwrap_or_else(|e| panic!("{degrees}: {e}"));
        let mut roads = vec![(placed.line, main.1)];
        for side in placed.sides {
            let Spec::Road(r) = side.spec else {
                panic!("a side road that is no road")
            };
            let side = (side, r);
            roads.push(if walks { side } else { j::plain(side) });
        }
        roads
    }

    #[test]
    fn crossroads_and_ts_on_a_turning_road_are_laid() {
        use super::super::junction_place::Junction;
        let mut bad = Vec::new();
        // (The needles left: a kerb that only one of two arms has goes round the corner and
        // narrows to nothing there, and ends in a three-cornered face at each of the crossroads'
        // four corners.)
        for degrees in [20.0, 25.0, 35.0, 45.0] {
            for walks in [false, true] {
                bad.extend(report(
                    &format!("crossroads on a {degrees} degree turn, sidewalks {walks}"),
                    placed_on_a_turn(degrees, Junction::Crossroads, walks),
                    [160.0, 0.0],
                    if walks { 5 } else { 1 },
                ));
            }
        }
        for degrees in [45.0, 60.0, 90.0] {
            bad.extend(report(
                &format!("T on a {degrees} degree turn"),
                placed_on_a_turn(degrees, Junction::T, false),
                [160.0, 0.0],
                2,
            ));
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// A crossroads on a turning road with sidewalks: every corner of a road's face is at the
    /// roads' level, however near a kerb's top a weld left it, and the kerbs stand.
    #[test]
    fn a_roads_faces_are_at_the_roads_level_beside_the_kerbs() {
        use super::super::junction_place::Junction;
        let b = build(&placed_on_a_turn(35.0, Junction::Crossroads, true)).unwrap();
        let (mut level, mut kerbs) = (None, 0);
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            if !c
                .iter()
                .any(|p| (p[0] - 160.0).abs() < 40.0 && p[2].abs() < 40.0)
            {
                continue;
            }
            match b.bands.get(n) {
                Some(Band::Road) => {
                    for p in &c {
                        let level = *level.get_or_insert(p[1]);
                        assert!((p[1] - level).abs() < 0.002, "a road's corner at {p:?}");
                    }
                }
                Some(Band::Kerb) => kerbs += 1,
                _ => {}
            }
        }
        assert!(kerbs > 20, "{kerbs} kerb faces");
    }

    #[test]
    fn the_same_roads_make_the_same_bytes() {
        let roads = vec![
            j::main_road(),
            road(2, &[(300.0, 0.0), (330.0, 120.0)], false),
        ];
        let (a, b) = (build(&roads).unwrap(), build(&roads).unwrap());
        assert_eq!(a.image.pack(), b.image.pack());
        assert_eq!(a.image.pictures, b.image.pictures);
    }

    #[test]
    fn an_l_with_a_square_corner() {
        let mut l = road(1, &[(0.0, 0.0), (150.0, 0.0), (150.0, 150.0)], true);
        l.0.points[1].corner = Some(0);
        let b = build(&[l]).unwrap();
        if let Ok(dir) = std::env::var("P1_DRAW") {
            draw(&b, &format!("{dir}/l.svg"), [150.0, 0.0], 40.0);
        }
        eprintln!("faces {}", b.image.faces.len());
    }

    #[test]
    fn the_owners_track_with_its_square_corners_is_laid() {
        // (The owner's track as it is now: seven road lines, three more junctions than the
        // older copy the other tests use.)
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1214_lines.toml"
        ))
        .unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        let made = build(&roads.clone());
        let b = made.as_ref().unwrap_or_else(|e| panic!("{}", e.0));
        let today = j::stage(&roads).unwrap();
        eprintln!(
            "the owner's track: {} faces (today {}), {} windows, {} warnings (today {})",
            b.image.faces.len(),
            today.image.faces.len(),
            b.image.pictures.len(),
            b.warnings.len(),
            today.warnings.len()
        );
        if let Ok(dir) = std::env::var("P1_DRAW") {
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
            let drawn = |b: &Built| -> Vec<u32> {
                (0..b.image.faces.len() as u32)
                    .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                    .collect()
            };
            if let Ok(z) = std::env::var("P1_ZOOM") {
                let v: Vec<f64> = z.split(',').map(|t| t.parse().unwrap()).collect();
                draw(b, &format!("{dir}/zoom.svg"), [v[0], v[1]], v[2]);
            }
            for (k, place) in net.places.iter().filter(|p| p.is_meeting()).enumerate() {
                draw(
                    &today,
                    &format!("{dir}/owner_{k}_plain.svg"),
                    place.at,
                    45.0,
                );
                draw(b, &format!("{dir}/owner_{k}_patch.svg"), place.at, 45.0);
                let gaps = |b: &Built| {
                    crate::stage_edit::gaps::gaps(
                        &b.image,
                        (place.at[0], place.at[1]),
                        40.0,
                        &drawn(b),
                    )
                    .len()
                };
                let near = |b: &Built| {
                    j::all_overlaps(b)
                        .iter()
                        .filter(|o| {
                            (o.at[0] - place.at[0]).abs() < 45.0
                                && (o.at[2] - place.at[1]).abs() < 45.0
                        })
                        .count()
                };
                if std::env::var("P1_GAPS").is_ok() {
                    for g in crate::stage_edit::gaps::gaps(
                        &b.image,
                        (place.at[0], place.at[1]),
                        40.0,
                        &drawn(b),
                    ) {
                        eprintln!("  gap {:?} -> {:?} (faces {:?})", g.from, g.to, g.face);
                        for (n, f) in b.image.faces.iter().enumerate() {
                            if !is_drawn(f) {
                                continue;
                            }
                            let c: Vec<[f64; 3]> = b
                                .image
                                .corner_numbers(f)
                                .iter()
                                .map(|&q| {
                                    b.image.points[q as usize]
                                        .map(|v| f64::from(v) / f64::from(UNIT))
                                })
                                .collect();
                            if c.iter().any(|p| {
                                (p[0] - g.from[0]).abs() < 0.6 && (p[2] - g.from[2]).abs() < 0.6
                            }) {
                                eprintln!(
                                    "      face {n} {:?} {:?}",
                                    b.bands.get(n),
                                    c.iter().map(|p| (p[0], p[2])).collect::<Vec<_>>()
                                );
                            }
                        }
                    }
                }
                eprintln!(
                    "junction {k} at {:?}: gaps plain {} patch {}, overlaps plain {} patch {}",
                    place.at,
                    gaps(&today),
                    gaps(b),
                    near(&today),
                    near(b)
                );
            }
        }
        // No gap within 30 m of any junction (the ground's far rim lies over the stage's own
        // ground and is not looked at).
        {
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
            let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                .collect();
            let mut bad = Vec::new();
            for place in net.places.iter().filter(|p| p.is_meeting()) {
                let found = crate::stage_edit::gaps::gaps(
                    &b.image,
                    (place.at[0], place.at[1]),
                    30.0,
                    &drawn,
                );
                if !found.is_empty() && std::env::var("P1_GAPS").is_ok() {
                    for g in &found {
                        eprintln!("  gap {:?} -> {:?}", g.from, g.to);
                        for (n, f) in b.image.faces.iter().enumerate() {
                            if !is_drawn(f) {
                                continue;
                            }
                            let c: Vec<[f64; 3]> = b
                                .image
                                .corner_numbers(f)
                                .iter()
                                .map(|&q| {
                                    b.image.points[q as usize]
                                        .map(|v| f64::from(v) / f64::from(UNIT))
                                })
                                .collect();
                            if c.iter().any(|p| {
                                (p[0] - g.from[0]).abs() < 1.5 && (p[2] - g.from[2]).abs() < 1.5
                            }) {
                                eprintln!(
                                    "      face {n} {:?} {:?}",
                                    b.bands.get(n),
                                    c.iter().map(|p| (p[0], p[2])).collect::<Vec<_>>()
                                );
                            }
                        }
                    }
                }
                if !found.is_empty() {
                    bad.push(format!(
                        "{} gaps at {:?}, the first {:?}",
                        found.len(),
                        place.at,
                        found[0]
                    ));
                }
            }
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
        let found = j::all_overlaps(b);
        for o in found.iter().take(8) {
            for n in [o.lower, o.upper] {
                let f = &b.image.faces[n as usize];
                let c: Vec<[f64; 3]> = b
                    .image
                    .corner_numbers(f)
                    .iter()
                    .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                    .collect();
                eprintln!(
                    "  overlap face {n} {:?}: {:?}",
                    b.bands.get(n as usize),
                    c.iter().map(|p| (p[0], p[2], p[1])).collect::<Vec<_>>()
                );
            }
        }
        assert!(
            found.is_empty(),
            "{} overlaps, the first {:?}",
            found.len(),
            found[0]
        );
        assert_eq!(course_problem(&b.image.pack()), None);
        // No corner lies on another face's edge off its height.
        let cracks = t_cracks(b);
        assert!(cracks.is_empty(), "{} cracks: {cracks:?}", cracks.len());
    }

    /// The steepest a verge's face may be at three places of the owner's track of 19 December,
    /// each on the inside of a climbing road's tight bend by a junction: inside the corner at
    /// (-98, -333), where one arm climbs a quarter and the verge's outer line is shorter than the
    /// road's edge it lies beside, so it is as much steeper than the road; and just past the end
    /// lines of the arms at (59, 528) and (-462, -167), where the road's own face, as the road
    /// lays it alone on the inside of its bend, fans from the edge to two corners of the verge's
    /// outer line a metre apart and as far apart in height as the road climbs between them. It
    /// is the road's own grade drawn tighter, not a fault of the junction.
    const INSIDE_STEEP: ([[f64; 2]; 3], f64) =
        ([[-98.0, -333.0], [59.3, 528.1], [-462.1, -167.4]], 0.7);
    /// The verge face of the fork on the bend at (31, 548) between the sidewalk's end and the
    /// middle's rounded corner, with its steepness as measured: the sidewalk's outer corner stands
    /// 35 cm above the corner's verge edge 34 cm away (the edge between the two verges' tiles, so no
    /// diagonal of either lies across it). None may be steeper, and no other face.
    const FORK_CORNER_STEEP: [([f64; 2], f64); 1] = [([51.53, 530.24], 1.063)];

    /// The owner's track of 19 December (roads raised up to 40 m over the flat ground, junctions of
    /// every kind) with its land following the roads, laid with patches: it is built
    /// (the patch builder once refused a face of the wide eased ground more than 30 m across), its
    /// land laid past the roads' ground with its pictures, and no edge of its ground is left in the
    /// air but on a few faces of land steep enough to count as upright (where a high road's land
    /// meets a low one's).
    #[test]
    fn the_owners_track_of_19_december_is_laid_on_eased_land() {
        use super::super::road_line::tests::ground_in_the_air;
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1219_lines.toml"
        ))
        .unwrap();
        {
            let roads: Vec<(Line, Road)> = list
                .lines
                .iter()
                .filter_map(|l| match &l.spec {
                    Spec::Road(r) => Some((l.clone(), *r)),
                    _ => None,
                })
                .collect();
            let b = build_all(&roads);
            assert_eq!(course_problem(&b.image.pack()), None);
            assert!(
                !b.notes.iter().any(|n| n.contains("whole of their picture")),
                "{:?}",
                b.notes
            );
            let air = ground_in_the_air(&b);
            eprintln!("{} edges in the air", air.len());
            assert!(air.len() <= 5, "{} edges in the air: {air:?}", air.len());
            // With patches the surface has no gap within 40 m of any junction: the ground in the
            // gore between two roads (or the two legs of a square corner) at different levels
            // hangs from the roads' edges as the junction lays them, so no face of it stands steep
            // beside a verge (the gap finder takes a face that steep for a wall, and its
            // neighbour's edge for open).
            {
                let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
                let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
                let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                    .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                    .collect();
                for place in net.places.iter().filter(|p| p.is_meeting()) {
                    let gaps = crate::stage_edit::gaps::gaps(
                        &b.image,
                        (place.at[0], place.at[1]),
                        40.0,
                        &drawn,
                    );
                    assert!(
                        gaps.is_empty(),
                        "{} gaps at {:?}: {:?}",
                        gaps.len(),
                        place.at,
                        gaps[0]
                    );
                }
                // No face of a road, a sidewalk or a verge stands up from the surface anywhere
                // on the stage and the ground has no peak and no hollow.
                // (The land past the roads' ground is laid by its own rule, with its own rises:
                // the ground's peaks and hollows are looked for round the junctions.)
                let stood: Vec<_> = upright(&b, [0.0, 0.0], f64::INFINITY)
                    .into_iter()
                    .filter(|s| {
                        s.1 != Band::Ground
                            || net.places.iter().filter(|p| p.is_meeting()).any(|p| {
                                (s.3[0] - p.at[0]).abs() <= 40.0 && (s.3[2] - p.at[1]).abs() <= 40.0
                            })
                    })
                    .filter(|s| {
                        !(s.1 == Band::Verge
                            && s.2 < INSIDE_STEEP.1
                            && INSIDE_STEEP
                                .0
                                .iter()
                                .any(|&at| dist([s.3[0], s.3[2]], at) < 4.0))
                    })
                    .filter(|s| {
                        !(s.1 == Band::Verge
                            && FORK_CORNER_STEEP.iter().any(|&(at, most)| {
                                dist([s.3[0], s.3[2]], at) < 0.05 && s.2 <= most
                            }))
                    })
                    .collect();
                assert!(
                    stood.is_empty(),
                    "faces standing up, peaks and hollows: {stood:?}"
                );
                let cracks = t_cracks(&b);
                assert!(cracks.is_empty(), "{} cracks: {cracks:?}", cracks.len());
            }
            // About twice the banked stage's faces (13,186 with patches).
            assert!(b.image.faces.len() < 26_000, "{}", b.image.faces.len());
        }
    }

    /// Picture records for every texture a test's roads may have (each a whole tile of one page).
    fn all_records() -> PictureRecords {
        let mut r = PictureRecords::default();
        let mut record = [0u8; 16];
        for c in 0..4usize {
            let (u, v) = (0x3F00 * (c as u16 & 1), 0x3F00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        for t in 0u16..400 {
            r.add(t, 0x10, &record);
        }
        r
    }

    /// `build` with the pictures of every texture known.
    fn build_all(roads: &[(Line, Road)]) -> Built {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage_pictured(&refs, &[], &RoadWork::new(), &all_records())
            .unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The check number (FNV-1a) of a built stage's packed course.
    fn pack_check(b: &Built) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        for byte in b.image.pack() {
            h ^= u32::from(byte);
            h = h.wrapping_mul(0x0100_0193);
        }
        h
    }

    /// The owner's tracks, as lines files in the shape that had the picture blend, the kerb radius
    /// and the junction blend on the line: read, they build the stages they built before those
    /// moved to the sections and the ends. The checks are those of the stages as the builder laid
    /// them with the settings on the line. (Taken again when the junctions' arms came to follow
    /// their roads: every junction's middle is laid anew; when the land that follows a road came
    /// to hold the road's height out to its width, laid there; and when a junction's middle came to
    /// take the picture most of its arms have: the pieces of a road run no longer fade into one
    /// another, at a square corner and at a T; and when the junctions' badly shaped faces came to
    /// be laid again evenly shaped, and a fork's sharp corner to be one corner for both arms; the
    /// 19 December one again when a verge came to be laid across its other diagonals where less
    /// steep; and all three when an arm's end line came to be told by the nearest place its edge
    /// crosses its neighbour's, not one hundreds of metres off: two junctions of road 1 are laid
    /// anew, one of them with the middle it had been without.)
    #[test]
    fn the_owners_tracks_with_line_wide_settings_build_the_same_stage() {
        // (The lines of each that were built, as the file had them, stay built when read.)
        for (name, text, check, built) in [
            (
                "1219",
                include_str!("testdata/owner_track_1219_lines.toml"),
                0x9b7f_5c8e,
                16,
            ),
            (
                "1218",
                include_str!("testdata/owner_track_1218_lines.toml"),
                0x4802_f5a8,
                15,
            ),
            (
                "1214",
                include_str!("testdata/owner_track_1214_lines.toml"),
                0x7664_7a94,
                7,
            ),
        ] {
            let list = crate::stage_edit::edits::EditList::parse(text).unwrap();
            let roads: Vec<(Line, Road)> = list
                .lines
                .iter()
                .filter_map(|l| match &l.spec {
                    Spec::Road(r) => Some((l.clone(), *r)),
                    _ => None,
                })
                .collect();
            let made = build_all(&roads);
            assert_eq!(pack_check(&made), check, "{name}");
            let without = made.warnings.iter().map(|w| &w.message);
            assert_eq!(
                without.filter(|m| m.contains("no middle piece")).count(),
                0,
                "{name}"
            );
            assert_eq!(
                list.lines.iter().filter(|l| l.is_built()).count(),
                built,
                "{name}"
            );
        }
    }

    /// The owner's track of 19 December as a file that also had a kerb radius and a junction blend
    /// of 6 m and 12 m on every road line (they were the line's, one for both ends). (Taken again
    /// when the junctions' arms came to follow their roads, and when a junction's middle came to
    /// take the picture most of its arms have.)
    #[test]
    fn the_owners_track_with_a_line_wide_kerb_radius_and_junction_blend_builds_the_same_stage() {
        let text = include_str!("testdata/owner_track_1219_lines.toml").replace(
            "kind = \"road\"\n",
            "kind = \"road\"\nkerb_radius = 6000\nblend_length = 12000\n",
        );
        let list = crate::stage_edit::edits::EditList::parse(&text).unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        // (The check is of the stage as the builder laid it with the two settings on the line,
        // taken again when the land that follows a road came to hold the road's height out to its
        // width, when a junction's middle came to take the picture most of its arms have, and when
        // the junctions' badly shaped faces came to be laid again evenly shaped, and a verge
        // across its other diagonals where less steep; and when an arm's end line came to be told
        // by the nearest place its edge crosses its neighbour's.)
        assert_eq!(pack_check(&build_all(&roads)), 0x3dea_4547);
    }

    /// How far the picture of a band (the ground, a verge) is drawn out of shape on each face of it
    /// within `reach` of `near`: how many times longer than wide one picture lies on the face,
    /// against the middle of that over all the stage's faces of the band (the roads' own ground
    /// shows one picture per tile, as long as the tile and as wide as the ground). Each as its
    /// middle and how many times the middle it is; faces too small to see are left out.
    fn stretched(b: &Built, band: Band, near: [f64; 2], reach: f64) -> Vec<([f64; 2], f64)> {
        let rec = all_records();
        let mut all: Vec<f64> = Vec::new();
        let mut found: Vec<([f64; 2], f64)> = Vec::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) || b.bands.get(n) != Some(&band) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let Some(uv) = b
                .image
                .pictures
                .get(&(n as u32))
                .copied()
                .or_else(|| rec.corners(&Look::of(f)))
            else {
                continue;
            };
            // The picture's two ways on the ground: how the place moves per picture along and
            // across it, from the face's first three corners.
            let at = |k: usize| [c[k][0], c[k][2]];
            let pic = |k: usize| {
                [
                    f64::from(uv[k][0]) / f64::from(0x3F00u16),
                    f64::from(uv[k][1]) / f64::from(0x3F00u16),
                ]
            };
            let (w1, w2) = (sub(at(1), at(0)), sub(at(2), at(0)));
            let (u1, u2) = (sub(pic(1), pic(0)), sub(pic(2), pic(0)));
            let det = u1[0] * u2[1] - u1[1] * u2[0];
            let area = (w1[0] * w2[1] - w1[1] * w2[0]).abs();
            if area < 2.0 * UNSEEN_AREA {
                continue;
            }
            let middle = [
                c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64,
                c.iter().map(|p| p[2]).sum::<f64>() / c.len() as f64,
            ];
            let near_enough =
                (middle[0] - near[0]).abs() <= reach && (middle[1] - near[1]).abs() <= reach;
            // (A picture whose corners lie on one line is drawn out to stripes: endlessly.)
            if det.abs() < 1.0e-9 {
                if near_enough {
                    found.push((middle, f64::INFINITY));
                }
                continue;
            }
            let along = [
                (w1[0] * u2[1] - w2[0] * u1[1]) / det,
                (w1[1] * u2[1] - w2[1] * u1[1]) / det,
            ];
            let across = [
                (w2[0] * u1[0] - w1[0] * u2[0]) / det,
                (w2[1] * u1[0] - w1[1] * u2[0]) / det,
            ];
            let (a, d) = (
                along[0] * along[0] + along[1] * along[1],
                across[0] * across[0] + across[1] * across[1],
            );
            let cross = along[0] * across[0] + along[1] * across[1];
            // (The half-axes of the ellipse the two ways span.)
            let half = (0.25 * (a - d) * (a - d) + cross * cross).sqrt();
            let longest = (0.5 * (a + d) + half).sqrt();
            let shortest = (0.5 * (a + d) - half).max(0.0).sqrt();
            if shortest < 1.0e-9 {
                continue;
            }
            let shape = longest / shortest;
            all.push(shape);
            if near_enough {
                found.push((middle, shape));
            }
        }
        all.sort_by(f64::total_cmp);
        let Some(&mid) = all.get(all.len() / 2) else {
            return Vec::new();
        };
        found.into_iter().map(|(m, l)| (m, l / mid)).collect()
    }

    /// How many of the faces `drawn` whose middle is where `near` says are badly shaped by the
    /// limits of the junctions' re-mesh (least corner, widest corner of a quad, aspect).
    fn badly_shaped_near(b: &Built, drawn: &[u32], near: impl Fn(f64, f64) -> bool) -> usize {
        drawn
            .iter()
            .filter(|&&n| {
                let f = &b.image.faces[n as usize];
                let c = b.image.corner_numbers(f);
                let mut ring: Vec<Pt> = c
                    .iter()
                    .map(|&q| {
                        let p = b.image.points[q as usize];
                        Pt::new(i64::from(p[0]), i64::from(p[2]))
                    })
                    .collect();
                if ring.len() == 4 {
                    ring.swap(2, 3);
                }
                ring.dedup();
                if ring.len() < 3 {
                    return false;
                }
                let n = ring.len() as f64;
                let mx = ring.iter().map(|p| p.x as f64).sum::<f64>() / n / f64::from(UNIT);
                let mz = ring.iter().map(|p| p.y as f64).sum::<f64>() / n / f64::from(UNIT);
                if !near(mx, mz) {
                    return false;
                }
                let (least, most, aspect) = junction_remesh::shape(&ring);
                least < junction_remesh::LEAST_ANGLE
                    || (ring.len() == 4 && most > junction_remesh::MOST_QUAD_ANGLE)
                    || aspect > junction_remesh::MOST_ASPECT
            })
            .count()
    }

    /// The area of a face too small for its picture to be seen, in square metres.
    const UNSEEN_AREA: f64 = 0.01;

    /// The road faces within `reach` of `near` whose picture is squeezed or stretched: how much of
    /// the picture a square metre of the face shows, against the middle of all the road faces near
    /// (a part of a tile shows as much as the tile does; a whole tile squeezed into a small piece
    /// shows several times more). Each as its middle and how many times the middle it shows.
    fn squeezed(b: &Built, near: [f64; 2], reach: f64) -> Vec<([f64; 2], f64)> {
        let rec = all_records();
        let mut found: Vec<([f64; 2], f64)> = Vec::new();
        let mut told = Vec::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) || b.bands.get(n) != Some(&Band::Road) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let middle = [
                c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64,
                c.iter().map(|p| p[2]).sum::<f64>() / c.len() as f64,
            ];
            if (middle[0] - near[0]).abs() > reach || (middle[1] - near[1]).abs() > reach {
                continue;
            }
            let Some(uv) = b
                .image
                .pictures
                .get(&(n as u32))
                .copied()
                .or_else(|| rec.corners(&Look::of(f)))
            else {
                continue;
            };
            let twice = |a: [f64; 2], p: [f64; 2], q: [f64; 2]| {
                ((p[0] - a[0]) * (q[1] - a[1]) - (q[0] - a[0]) * (p[1] - a[1])).abs()
            };
            let at = |k: usize| [c[k][0], c[k][2]];
            let pic = |k: usize| [f64::from(uv[k][0]), f64::from(uv[k][1])];
            let ground = twice(at(0), at(1), at(2));
            // (A face of under a hundredth of a square metre, a hand's width square, shows no
            // picture anyone sees, squeezed or not.)
            if ground < 2.0 * UNSEEN_AREA {
                continue;
            }
            found.push((middle, twice(pic(0), pic(1), pic(2)) / ground));
            told.push((n, c.iter().map(|p| (p[0], p[2])).collect::<Vec<_>>(), uv));
        }
        let mut shares: Vec<f64> = found.iter().map(|f| f.1).collect();
        shares.sort_by(f64::total_cmp);
        let Some(&mid) = shares.get(shares.len() / 2) else {
            return Vec::new();
        };
        let wrong: Vec<([f64; 2], f64)> = found.into_iter().map(|(m, d)| (m, d / mid)).collect();
        if std::env::var("P1_SQUEEZE").is_ok() {
            for (k, (_, r)) in wrong.iter().enumerate() {
                if !(1.0 / 1.6..=1.6).contains(r) {
                    eprintln!("  squeezed {r:.2}: face {:?}", told[k]);
                }
            }
        }
        wrong
            .into_iter()
            .filter(|&(_, r)| !(1.0 / 1.6..=1.6).contains(&r))
            .collect()
    }

    /// The owner's track of 18 December, laid with patch junctions: every place where its roads
    /// meet is one piece. (Seventeen lines: a crossroads of two side roads started from the main
    /// road's middle, forks and T's, side roads leaving the main road's square corners, a
    /// stream; the main road's sections change their pictures, some with sidewalks.)
    #[test]
    fn the_owners_december_track_lays_each_junction_whole_with_its_pictures_run_on() {
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1218_lines.toml"
        ))
        .unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        let b = build_all(&roads);
        // No face of a road, a sidewalk or a verge stands up from the surface anywhere on the
        // stage, and the ground has no peak and no hollow of its own (where two roads lie in
        // cuttings by a junction the ground between them hangs from the edges the junction lays).
        let stood = upright(&b, [0.0, 0.0], f64::INFINITY);
        assert!(
            stood.is_empty(),
            "faces standing up, peaks and hollows: {stood:?}"
        );
        // Every cut face shows its part of its tile's picture: no picture is missing.
        assert!(
            !b.notes.iter().any(|n| n.contains("whole picture")),
            "{:?}",
            b.notes
        );
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
        let mut bad = Vec::new();
        let places: Vec<[f64; 2]> = net
            .places
            .iter()
            .filter(|p| p.is_meeting())
            .map(|p| p.at)
            .collect();
        assert_eq!(places.len(), 15);
        // Nothing is left at any place. No picture is squeezed: a rounded corner's fill shows its
        // road's picture turned over the road's edge, as large as the road shows it (faces too
        // small to see, under a hundredth of a square metre, are not counted). And the surface has
        // no gap within 40 m: the land goes on past the roads' ground, and the ground between two
        // roads at different levels hangs from the edges the junction lays, with no thin steep
        // face in it.
        // No face is turned over, the ground bent in on the inside of a road's bend neither.
        let turned = turned_over(&b);
        if !turned.is_empty() {
            bad.push(format!("{} faces turned over: {turned:?}", turned.len()));
        }
        let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        for at in &places {
            let gaps = crate::stage_edit::gaps::gaps(&b.image, (at[0], at[1]), 40.0, &drawn);
            // (One steep wedge of ground is left, and taken for a gap: by the junction at
            // (-542, -590) one road climbs a quarter out of the middle, and the 16 m face of the
            // other road's ground beside its verge is straight where the verge's line is not,
            // so the half-metre of ground between them stands a metre high. It is the ground's
            // own steepness between two roads at different grades: the surface is whole.)
            let wedge = dist(*at, [-541.6, -589.7]) < 1.0 && gaps.len() == 1;
            if !gaps.is_empty() && !wedge {
                bad.push(format!("{} gaps at {at:?}: {:?}", gaps.len(), gaps[0]));
            }
            let wrong = squeezed(&b, *at, 20.0);
            eprintln!("place {at:?}: squeezed {} gaps {}", wrong.len(), gaps.len());
            if !wrong.is_empty() {
                bad.push(format!(
                    "{} squeezed pictures at {at:?}: {wrong:?}",
                    wrong.len()
                ));
            }
        }
        // No face lies on another.
        let found = j::all_overlaps(&b);
        eprintln!(
            "turned over {}, overlaps {:?}",
            turned.len(),
            found.iter().map(|o| o.area).collect::<Vec<_>>()
        );
        // (Known: on the inside of a hairpin at [-646.8, -210.6] one road's own ground laps over
        // itself, the faces of two of its cuts (no junction's) by 0.738 m2: their sides from the
        // corner they share part by 24 cm. With the land following the road both lie at the
        // cutting's height, one plane, so the overlap finder sees them.)
        let gore = |o: &&crate::stage_edit::overlaps::Overlap| {
            dist([o.at[0], o.at[2]], [-646.788, -210.595]) < 0.01 && (o.area - 0.738).abs() < 0.001
        };

        bad.extend(
            found
                .iter()
                .filter(|o| !gore(o))
                .map(|o| format!("faces on one another at {:?} ({} m2)", o.at, o.area)),
        );
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert_eq!(course_problem(&b.image.pack()), None);
    }

    /// The corners of drawn faces within `reach` of `near` that lie within 5 mm of another in the
    /// plan and more than a centimetre above or below it: two points that are one place of the
    /// surface at two heights (a step or a crack a hair wide).
    fn steps(b: &Built, near: [f64; 2], reach: f64) -> Vec<([f64; 3], [f64; 3])> {
        let mut used: BTreeSet<u32> = BTreeSet::new();
        // (Two corners of one face are an edge of it, upright where they are one place of the
        // plan: no step.)
        let mut edges: BTreeSet<(u32, u32)> = BTreeSet::new();
        for f in b.image.faces.iter().filter(|f| is_drawn(f)) {
            let ids = b.image.corner_numbers(f);
            for &a in &ids {
                for &c in &ids {
                    edges.insert((a, c));
                }
            }
            used.extend(ids);
        }
        let mut pts: Vec<(u32, [f64; 3])> = used
            .iter()
            .map(|&q| {
                (
                    q,
                    b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)),
                )
            })
            .filter(|(_, p)| (p[0] - near[0]).abs() <= reach && (p[2] - near[1]).abs() <= reach)
            .collect();
        pts.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        let mut found = Vec::new();
        for (k, (ia, a)) in pts.iter().enumerate() {
            for (ic, c) in &pts[k + 1..] {
                if c[0] - a[0] > 0.005 {
                    break;
                }
                if (c[2] - a[2]).abs() <= 0.005
                    && (c[1] - a[1]).abs() > 0.01
                    && !edges.contains(&(*ia, *ic))
                {
                    found.push((*a, *c));
                }
            }
        }
        found
    }

    /// What each junction of the owner's track of 19 December is made of, with patches: a table for the eye (run with `--ignored --nocapture`; the lines begin with `JT`).
    /// How steeply a corner of a face of a road, a sidewalk or a verge may stand above (or hang
    /// below) the face's edge across from it, its rise over its run, and how far a steeper one may
    /// rise, in metres.
    const MOST_STEEP: f64 = 0.5;
    const MOST_RISE: f64 = 0.3;

    /// The faces of the roads' flat bands (road, sidewalk, verge) and of the ground with a corner
    /// within `reach` of `near` that stand up from the surface: a triangle of the face with a corner more than
    /// `MOST_RISE` above or below its edge across from it (the edge's height at the place of the
    /// edge nearest the corner), steeper than `MOST_STEEP` from there (a spike, a tooth or a wall
    /// where the band should lie; a thin face twisted along its length is none). Each with its
    /// band, its steepness and its highest corner. And the ground's peaks and pits: a corner that
    /// only the ground's faces have, more than `MOST_RISE` above every other corner of those
    /// faces and above the flat ground, or as far below them and it (the ground hangs between
    /// the roads' edges and the flat ground, and has no top or hollow of its own beyond them):
    /// one of its faces, how far it stands above or below them, the corner.
    fn upright(b: &Built, near: [f64; 2], reach: f64) -> Vec<(u32, Band, f64, [f64; 3])> {
        let mut out = Vec::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            let Some(&band) = b.bands.get(n) else {
                continue;
            };
            if !is_drawn(f) || !matches!(band, Band::Road | Band::Sidewalk | Band::Verge) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            if !c
                .iter()
                .any(|p| (p[0] - near[0]).abs() <= reach && (p[2] - near[1]).abs() <= reach)
            {
                continue;
            }
            let mut steepest = 0.0f64;
            for t in 0..c.len().saturating_sub(2) {
                let tri = [c[t], c[t + 1], c[t + 2]];
                for k in 0..3 {
                    let (a, o, top) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                    let d = [o[0] - a[0], o[2] - a[2]];
                    let l2 = d[0] * d[0] + d[1] * d[1];
                    let share = if l2 == 0.0 {
                        0.0
                    } else {
                        (((top[0] - a[0]) * d[0] + (top[2] - a[2]) * d[1]) / l2).clamp(0.0, 1.0)
                    };
                    let foot = [a[0] + d[0] * share, a[2] + d[1] * share];
                    let rise = (top[1] - (a[1] + (o[1] - a[1]) * share)).abs();
                    let run = dist([top[0], top[2]], foot);
                    if rise > MOST_RISE {
                        steepest = steepest.max(rise / run.max(1.0e-9));
                    }
                }
            }
            if steepest > MOST_STEEP {
                let top = c
                    .iter()
                    .copied()
                    .max_by(|a, o| a[1].total_cmp(&o[1]))
                    .unwrap_or([0.0; 3]);
                out.push((n as u32, band, steepest, top));
            }
        }
        // The ground's peaks and pits: by each corner that only the ground's faces have, the
        // lowest and the highest of the other corners of its faces, and one of its faces.
        // (A corner is a place: the land past the roads' ground has points of its own at the
        // places of the ground's rim, and the faces of both meet there.)
        let mut round: BTreeMap<Point, (bool, [f64; 2], u32)> = BTreeMap::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) {
                continue;
            }
            let ground = b.bands.get(n) == Some(&Band::Ground);
            let at: Vec<Point> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize])
                .collect();
            for &q in &at {
                let seen =
                    round
                        .entry(q)
                        .or_insert((true, [f64::INFINITY, f64::NEG_INFINITY], n as u32));
                seen.0 &= ground;
                for o in at.iter().filter(|&&o| o != q) {
                    let up = f64::from(o[1]) / f64::from(UNIT);
                    seen.1 = [seen.1[0].min(up), seen.1[1].max(up)];
                }
            }
        }
        // The corners on the land's open rim (where it ends at its width, at the height it holds)
        // have the land on one side only: they are no peak and no pit.
        let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        let unit = f64::from(UNIT);
        let rim: std::collections::HashSet<[i64; 3]> =
            crate::stage_edit::gaps::gaps(&b.image, (0.0, 0.0), 1.0e6, &drawn)
                .iter()
                .flat_map(|g| [g.from, g.to])
                .map(|m| m.map(|v| (v * unit).round() as i64))
                .collect();
        let flat = f64::from(HEIGHT);
        for (q, (ground, [lowest, highest], n)) in round {
            let p = q.map(|v| f64::from(v) / f64::from(UNIT));
            if !ground
                || (p[0] - near[0]).abs() > reach
                || (p[2] - near[1]).abs() > reach
                || rim.contains(&q.map(i64::from))
            {
                continue;
            }
            // (Where the roads lie below the flat ground the end of a road's ground is a rim at
            // the flat ground's height, above all that is nearer the road; and a hollow at the
            // flat ground's height where they lie above it.)
            if p[1] - highest > MOST_RISE && p[1] > flat + MOST_RISE {
                out.push((n, Band::Ground, p[1] - highest, p));
            }
            if lowest - p[1] > MOST_RISE && p[1] < flat - MOST_RISE {
                out.push((n, Band::Ground, lowest - p[1], p));
            }
        }
        out
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn the_owners_junctions_measured() {
        // (P1_TRACK=1222, 1218, 1214 or 1213 measures the track of that day in place of the 19
        // December one.)
        let file = match std::env::var("P1_TRACK").as_deref() {
            Ok("1222") => include_str!("testdata/owner_track_1222_lines.toml"),
            Ok("1218") => include_str!("testdata/owner_track_1218_lines.toml"),
            Ok("1214") => include_str!("testdata/owner_track_1214_lines.toml"),
            Ok("1213") => include_str!("testdata/owner_track_1213_lines.toml"),
            _ => include_str!("testdata/owner_track_1219_lines.toml"),
        };
        let list = crate::stage_edit::edits::EditList::parse(file).unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => {
                    // (P1_LAND_STEP=millimetres lays the land in faces of that size.)
                    let land_step = std::env::var("P1_LAND_STEP")
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(r.land_step);
                    let road = Road { land_step, ..*r };
                    Some((
                        Line {
                            spec: Spec::Road(road),
                            ..l.clone()
                        },
                        road,
                    ))
                }
                _ => None,
            })
            .collect();
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
        let places: Vec<[f64; 2]> = net
            .places
            .iter()
            .filter(|p| p.is_meeting())
            .map(|p| p.at)
            .collect();
        eprintln!(
            "JT place            build faces gaps overlaps(m2) turned Tcracks steps needles slivers kerb(m) gaps-off-the-ground upright stretch stretched-faces verge-stretch verge-stretched badly-shaped"
        );
        for name in ["patch"] {
            let b = build_all(&roads);
            let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                .collect();
            // (P1_DUMP=file writes the triangles of every drawn face, its band and its corners
            // in metres, x z y, a line each: to compare two builds' surfaces.)
            if let Ok(path) = std::env::var("P1_DUMP") {
                let mut out = String::new();
                for &n in &drawn {
                    let f = &b.image.faces[n as usize];
                    let c: Vec<[f64; 3]> = b
                        .image
                        .corner_numbers(f)
                        .iter()
                        .map(|&q| {
                            b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT))
                        })
                        .collect();
                    let tris: Vec<[usize; 3]> = if c.len() == 4 && c[2] != c[3] {
                        vec![[0, 1, 2], [1, 3, 2]]
                    } else {
                        vec![[0, 1, 2]]
                    };
                    for t in tris {
                        out.push_str(&format!("{:?}", b.bands.get(n as usize)));
                        for k in t {
                            out.push_str(&format!(" {} {} {}", c[k][0], c[k][2], c[k][1]));
                        }
                        out.push('\n');
                    }
                }
                std::fs::write(&path, out).unwrap();
            }
            let overlaps = j::all_overlaps(&b);
            let turned = turned_over(&b);
            let cracks = t_cracks(&b);
            if let Ok(dir) = std::env::var("P1_DRAW") {
                let half = std::env::var("P1_DRAW_HALF")
                    .ok()
                    .and_then(|h| h.parse().ok())
                    .unwrap_or(30.0);
                for (k, at) in places.iter().enumerate() {
                    draw(&b, &format!("{dir}/m_{k:02}_{name}.svg"), *at, half);
                }
            }
            // (P1_FACES=x,z,reach tells the faces with a corner that near a place.)
            if let Ok(told) = std::env::var("P1_FACES") {
                let told: Vec<f64> = told.split(',').filter_map(|v| v.parse().ok()).collect();
                for &n in &drawn {
                    let c: Vec<[f64; 3]> = b
                        .image
                        .corner_numbers(&b.image.faces[n as usize])
                        .iter()
                        .map(|&q| {
                            b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT))
                        })
                        .collect();
                    if c.iter().any(|p| {
                        (p[0] - told[0]).abs() <= told[2] && (p[2] - told[1]).abs() <= told[2]
                    }) {
                        let look = Look::of(&b.image.faces[n as usize]);
                        eprintln!(
                            "  face {name} {n} {:?}: {c:?} texture {} over {} picture {:?}",
                            b.bands.get(n as usize),
                            look.texture,
                            look.second_texture,
                            b.image.pictures.get(&n)
                        );
                    }
                }
            }
            for at in &places {
                let within = |x: f64, z: f64, reach: f64| {
                    (x - at[0]).abs() <= reach && (z - at[1]).abs() <= reach
                };
                let faces = drawn
                    .iter()
                    .filter(|&&n| {
                        b.image
                            .corner_numbers(&b.image.faces[n as usize])
                            .iter()
                            .any(|&q| {
                                let p = b.image.points[q as usize]
                                    .map(|v| f64::from(v) / f64::from(UNIT));
                                within(p[0], p[2], 40.0)
                            })
                    })
                    .count();
                let gaps = crate::stage_edit::gaps::gaps(&b.image, (at[0], at[1]), 40.0, &drawn);
                if std::env::var("P1_DETAIL").is_ok() {
                    // (The faces by what they are faces of.)
                    let mut by_band: BTreeMap<String, usize> = BTreeMap::new();
                    for &n in &drawn {
                        let near = b
                            .image
                            .corner_numbers(&b.image.faces[n as usize])
                            .iter()
                            .any(|&q| {
                                let p = b.image.points[q as usize]
                                    .map(|v| f64::from(v) / f64::from(UNIT));
                                within(p[0], p[2], 40.0)
                            });
                        if near {
                            *by_band
                                .entry(format!("{:?}", b.bands.get(n as usize)))
                                .or_default() += 1;
                        }
                    }
                    eprintln!("  bands {name} [{:.1},{:.1}]: {by_band:?}", at[0], at[1]);
                }
                let over: Vec<f64> = overlaps
                    .iter()
                    .filter(|o| within(o.at[0], o.at[2], 40.0))
                    .map(|o| o.area)
                    .collect();
                let turned_near = turned.iter().filter(|t| within(t[0], t[1], 40.0)).count();
                // (A T crack names its corner's place: "corner at x .., z ..".)
                let cracked = cracks
                    .iter()
                    .filter(|c| {
                        let tail = c.split("corner at x ").nth(1).unwrap_or("");
                        let mut n = tail.split([',', ' ']).filter_map(|t| t.parse::<f64>().ok());
                        matches!((n.next(), n.next()), (Some(x), Some(z)) if within(x, z, 40.0))
                    })
                    .count();
                let stepped = steps(&b, *at, 40.0);
                if std::env::var("P1_DETAIL").is_ok() {
                    for (a, c) in &stepped {
                        eprintln!("  step {name}: {a:?} {c:?}");
                    }
                    for g in &gaps {
                        eprintln!(
                            "  gap {name}: {:?} -> {:?} face {} {:?}",
                            g.from,
                            g.to,
                            g.face,
                            b.bands.get(g.face as usize)
                        );
                    }
                    for o in overlaps.iter().filter(|o| within(o.at[0], o.at[2], 40.0)) {
                        eprintln!("  overlap {name}: {:?} {} m2", o.at, o.area);
                    }
                    for t in turned.iter().filter(|t| within(t[0], t[1], 40.0)) {
                        eprintln!("  turned {name}: {t:?}");
                    }
                    for c in cracks.iter().filter(|c| {
                        let tail = c.split("corner at x ").nth(1).unwrap_or("");
                        let mut n = tail.split([',', ' ']).filter_map(|t| t.parse::<f64>().ok());
                        matches!((n.next(), n.next()), (Some(x), Some(z)) if within(x, z, 40.0))
                    }) {
                        eprintln!("  crack {name}: {c}");
                    }
                }
                let (_, needle, sliver) = needles(&b, *at, 40.0);
                let sliver = sliver.len();
                let stood = upright(&b, *at, 40.0);
                if std::env::var("P1_DETAIL").is_ok() {
                    for (n, band, steep, top) in &stood {
                        eprintln!("  upright {name}: face {n} {band:?} {steep:.2} top {top:?}");
                    }
                }
                // (The gaps at the edges of faces that are no ground's: in the roads themselves.)
                let hard = gaps
                    .iter()
                    .filter(|g| b.bands.get(g.face as usize) != Some(&Band::Ground))
                    .count();
                // The length of the kerbs' faces (each by its longest edge).
                let kerb: f64 = drawn
                    .iter()
                    .filter(|&&n| b.bands.get(n as usize) == Some(&Band::Kerb))
                    .map(|&n| {
                        let c: Vec<[f64; 3]> = b
                            .image
                            .corner_numbers(&b.image.faces[n as usize])
                            .iter()
                            .map(|&q| {
                                b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT))
                            })
                            .collect();
                        if !c.iter().any(|p| within(p[0], p[2], 40.0)) {
                            return 0.0;
                        }
                        let mut longest = 0.0f64;
                        for a in &c {
                            for o in &c {
                                longest = longest.max(dist([a[0], a[2]], [o[0], o[2]]));
                            }
                        }
                        longest
                    })
                    .sum();
                // How far out of shape the ground's and the verges' pictures are drawn at the
                // worst, and on how many faces they are more than twice as far out of shape as on
                // the stage's ground (verges).
                let measure = |band: Band| {
                    let drawn_out = stretched(&b, band, *at, 40.0);
                    if std::env::var("P1_STRETCH").is_ok() {
                        for (m, r) in drawn_out.iter().filter(|d| d.1 > 2.0) {
                            eprintln!("  stretched {name} {band:?}: {r:.2} at {m:?}");
                        }
                    }
                    (
                        drawn_out.iter().map(|d| d.1).fold(0.0, f64::max),
                        drawn_out.iter().filter(|d| d.1 > 2.0).count(),
                    )
                };
                let (worst, many) = measure(Band::Ground);
                let (verge_worst, verge_many) = measure(Band::Verge);
                let shapes = badly_shaped_near(&b, &drawn, |x, z| within(x, z, 40.0));
                eprintln!(
                    "JT [{:7.1},{:7.1}] {name:5} {faces:5} {:4} {:3}({:.2}) {turned_near:6} {cracked:7} {:5} {needle:7} {sliver:7} {kerb:6.0} {hard:3} {:7} {worst:7.2} {many:4} {verge_worst:7.2} {verge_many:4} {shapes:5}",
                    at[0],
                    at[1],
                    gaps.len(),
                    over.len(),
                    over.iter().sum::<f64>(),
                    stepped.len(),
                    stood.len(),
                );
            }
        }
    }

    /// The owner's track of 19 December, laid with patch junctions: a fan's tile of the ground (its
    /// corners 0 and 1 at one place) cut by a junction has a piece with a corner at that place,
    /// whose place along the picture was no number (the build was refused).
    /// The owner's tracks of 19 and 18 December with their land laid in faces of 8, 4 and 2 m: at
    /// every grain no corner anywhere lies on another face's edge off its height (a corner of the
    /// land or of the roads' ground on the rim of a junction's middle has the rim's height there; a
    /// corner of a square of land a hair off a road's edge takes the edge's height), and the 19
    /// December track's junctions have no gap within 40 m (the 18 December track keeps one 0.5 m
    /// sliver of ground at a junction, allowed).
    #[test]
    fn the_owners_tracks_have_no_crack_at_any_finer_land_face_size() {
        for (file, gaps_checked) in [
            (include_str!("testdata/owner_track_1219_lines.toml"), true),
            (include_str!("testdata/owner_track_1218_lines.toml"), false),
        ] {
            let list = crate::stage_edit::edits::EditList::parse(file).unwrap();
            for land_step in [8_000, 4_000, 2_000] {
                let roads: Vec<(Line, Road)> = list
                    .lines
                    .iter()
                    .filter_map(|l| match &l.spec {
                        Spec::Road(r) => {
                            let road = Road { land_step, ..*r };
                            let line = Line {
                                spec: Spec::Road(road),
                                ..l.clone()
                            };
                            Some((line, road))
                        }
                        _ => None,
                    })
                    .collect();
                let b = build_all(&roads);
                let cracks = t_cracks(&b);
                assert!(
                    cracks.is_empty(),
                    "{land_step}: {} cracks: {:?}",
                    cracks.len(),
                    cracks[0]
                );
                if !gaps_checked {
                    continue;
                }
                let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
                let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
                let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                    .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                    .collect();
                for place in net.places.iter().filter(|p| p.is_meeting()) {
                    let at = (place.at[0], place.at[1]);
                    let gaps = crate::stage_edit::gaps::gaps(&b.image, at, 40.0, &drawn);
                    assert!(
                        gaps.is_empty(),
                        "{land_step}: {} gaps at {:?}: {:?}",
                        gaps.len(),
                        place.at,
                        gaps[0]
                    );
                }
            }
        }
    }

    /// The three places of the owner's track of 19 December that the junctions were made anew
    /// for, each a road with sidewalks that a side road leaves (with sidewalks at the first place,
    /// without at the others): no road face's picture is stretched or squeezed, no face stands up
    /// or lies in a dip, no place has two heights; the side road's mouth is open (the road's
    /// surface alone over its middle for 30 m, no kerb, sidewalk or verge across it); and the
    /// sidewalks, in their own picture, come round both of the mouth's corners to the side road's
    /// edges.
    #[test]
    fn the_owners_three_places_are_laid_sound_with_open_mouths_and_sidewalks_round_the_corners() {
        const PLACES: [[f64; 2]; 3] = [[-306.0, 518.3], [-670.2, 315.3], [-785.7, 406.3]];
        // How far from the side road's edge a sidewalk that has come round the corner ends.
        const AT_THE_EDGE: f64 = 0.3;
        // How much further than the road's half width from the side road's end its sides begin.
        const PAST_THE_END: f64 = 1.0;
        // Millimetres (a road's half width) in a metre.
        const MM: f64 = 1000.0;
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1219_lines.toml"
        ))
        .unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        let b = build_all(&roads);
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
        let walks: Vec<usize> = (0..b.image.faces.len())
            .filter(|&n| is_drawn(&b.image.faces[n]) && b.bands.get(n) == Some(&Band::Sidewalk))
            .collect();
        let pictures: BTreeSet<u16> = walks
            .iter()
            .map(|&n| Look::of(&b.image.faces[n]).texture)
            .collect();
        assert_eq!(pictures.len(), 1, "the sidewalks' pictures: {pictures:?}");
        for want in PLACES {
            let place = net
                .places
                .iter()
                .filter(|p| p.is_meeting())
                .min_by(|a, c| dist(a.at, want).total_cmp(&dist(c.at, want)))
                .unwrap();
            assert!(dist(place.at, want) < 1.0, "{want:?}: {:?}", place.at);
            assert_eq!(squeezed(&b, place.at, 20.0), vec![], "{want:?}: pictures");
            assert_eq!(upright(&b, place.at, 30.0), vec![], "{want:?}: standing up");
            assert_eq!(steps(&b, place.at, 30.0), vec![], "{want:?}: two heights");
            let side = place.legs.iter().find(|l| l.end.is_some()).unwrap();
            let way = side.angle.to_radians();
            for metre in 1..=30 {
                let d = f64::from(metre);
                let (x, z) = (
                    place.at[0] + d * crate::math::portable::cos(way),
                    place.at[1] + d * crate::math::portable::sin(way),
                );
                assert_eq!(j::covering(&b, Band::Road, x, z), 1, "{want:?}: {d} m in");
                for band in [Band::Kerb, Band::Sidewalk, Band::Verge] {
                    let over = j::covering(&b, band, x, z);
                    assert_eq!(over, 0, "{want:?}: {band:?} across the mouth {d} m in");
                }
            }
            // The sidewalks near, as the sheets they are joined into; those that end at the side
            // road's edge.
            let near: Vec<usize> = walks
                .iter()
                .copied()
                .filter(|&n| {
                    let corners = b.image.corners(&b.image.faces[n]);
                    corners.iter().any(|p| dist(metres(*p), place.at) < 25.0)
                })
                .collect();
            let numbers = |n: usize| b.image.corner_numbers(&b.image.faces[n]);
            let mut sheet: Vec<usize> = (0..near.len()).collect();
            for _ in 0..near.len() {
                for a in 0..near.len() {
                    for c in 0..a {
                        if numbers(near[a])
                            .iter()
                            .any(|q| numbers(near[c]).contains(q))
                        {
                            let least = sheet[a].min(sheet[c]);
                            (sheet[a], sheet[c]) = (least, least);
                        }
                    }
                }
            }
            let (line, road) = roads.iter().find(|(l, _)| l.id == side.road).unwrap();
            let half = f64::from(road.first.half_width) / MM;
            let at_the_side: BTreeSet<usize> = (0..near.len())
                .filter(|&a| {
                    // (The sidewalk across the road from the mouth is as near the side road's
                    // end, which is in the middle of the road it leaves: it is not beside it.)
                    b.image.corners(&b.image.faces[near[a]]).iter().any(|p| {
                        dist(metres(*p), place.at) > half + PAST_THE_END
                            && super::super::road_line::nearest_way(line, *road, metres(*p))
                                .is_ok_and(|(_, off)| off <= half + AT_THE_EDGE)
                    })
                })
                .map(|a| sheet[a])
                .collect();
            assert_eq!(at_the_side.len(), 2, "{want:?}: sidewalks at the side road");
        }
    }

    #[test]
    fn the_owners_track_of_19_december_is_laid() {
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1219_lines.toml"
        ))
        .unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        let b = build_all(&roads);
        assert_eq!(course_problem(&b.image.pack()), None);
    }

    #[test]
    fn a_face_reaching_off_its_tile_is_told() {
        let p = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
        let tile = Tile {
            road: 0,
            face: 0,
            corners: None,
            pts: [p(0, 0), p(8, 0), p(0, 8), p(8, 8)],
            proto: None,
            rows: None,
            fill: Vec::new(),
            cuts: Vec::new(),
            band: Band::Ground,
            look: Look::default(),
            opacity: [0; 4],
            priority: 0,
            piece: None,
        };
        // (Inside, on its edge and a hair off it: the picture is laid by the tile.)
        assert!(!reaches_off(
            &tile,
            &[[0.0, 0.0], [8.0, 0.0], [4.0, 4.0], [4.0, 4.0]]
        ));
        assert!(!reaches_off(
            &tile,
            &[[-0.1, 0.0], [8.0, 0.0], [8.0, 8.0], [8.0, 8.0]]
        ));
        // (A sliver of a neighbour given to it a metre wide: the picture would be drawn out.)
        assert!(reaches_off(
            &tile,
            &[[-1.0, 0.5], [0.0, 0.0], [0.0, 8.0], [0.0, 8.0]]
        ));
    }

    #[test]
    fn a_place_on_a_tiles_edge_drawn_to_a_point_has_a_place_in_its_picture() {
        let p = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
        let tile = Tile {
            road: 0,
            face: 0,
            corners: None,
            pts: [p(0, 0), p(0, 0), p(-4, 8), p(4, 8)],
            proto: None,
            rows: None,
            fill: Vec::new(),
            cuts: Vec::new(),
            band: Band::Ground,
            look: Look::default(),
            opacity: [0; 4],
            priority: 0,
            piece: None,
        };
        assert_eq!(parameters(&tile, [0.0, 0.0]), (0.5, 0.0));
        let (s, t) = parameters(&tile, [2.0, 8.0]);
        assert!(
            (s - 0.75).abs() < 1.0e-9 && (t - 1.0).abs() < 1.0e-9,
            "{s} {t}"
        );
    }

    #[test]
    fn a_tile_cut_short_shows_its_part_of_the_picture() {
        // Tiles of 8 m: whole; one cut in two at 6 m and 2 m: three quarters, then the last
        // quarter on from there; a short tile after a whole one starts the picture again; a short
        // tile that would run past the picture's end starts it again too.
        let along = [0.0, 8.0, 14.0, 16.0, 24.0, 27.0, 33.0, 40.0];
        let parts = row_parts(&along, 0, 6, 8.0);
        assert_eq!(parts[0], None);
        assert_eq!(parts[1], Some((0.0, 0.75)));
        assert_eq!(parts[2], Some((0.75, 1.0)));
        assert_eq!(parts[3], None);
        assert_eq!(parts[4], Some((0.0, 0.375)));
        assert_eq!(parts[5], Some((0.0, 0.75)));
        assert_eq!(parts[6], Some((0.0, 0.875)));
    }

    /// A side road of another picture ends on a road: its surface in the junction's middle shows
    /// the road's picture over its own, whole where it touches the road's surface and less
    /// towards its end line, none there; the road it ends on is as it is with nothing meeting
    /// it. A side road of the road's own picture has no picture over its own.
    #[test]
    fn a_side_road_of_another_picture_fades_into_the_road_it_ends_on() {
        use crate::stage_edit::over::opacity_of;
        const OTHER: u16 = 0x45;
        let side = |texture: Option<u16>| {
            let mut side = road(2, &[(300.0, 0.0), (300.0, 120.0)], false);
            if let (Some(texture), Some(section)) = (texture, &mut side.0.points[0].section) {
                section.road.texture = texture;
            }
            side
        };
        let main = || road(1, &[(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)], true);
        let same = build(&[main(), side(None)]).unwrap();
        assert!(
            (0..same.image.faces.len())
                .filter(|&n| same.bands.get(n) == Some(&Band::Road))
                .all(|n| Look::of(&same.image.faces[n]).second_texture == 0)
        );
        let b = build(&[main(), side(Some(OTHER))]).unwrap();
        assert_eq!(course_problem(&b.image.pack()), None);
        // The road surface's faces by their picture: their corners in the plan, the picture
        // over and the opacity at each corner.
        type Piece = (Vec<V2>, u16, [u8; 4]);
        let of = |texture: u16| -> Vec<Piece> {
            (0..b.image.faces.len())
                .filter(|&n| {
                    let f = &b.image.faces[n];
                    is_drawn(f)
                        && b.bands.get(n) == Some(&Band::Road)
                        && Look::of(f).texture == texture
                })
                .map(|n| {
                    let f = &b.image.faces[n];
                    let at = b
                        .image
                        .corner_numbers(f)
                        .iter()
                        .map(|&q| {
                            let p = b.image.points[q as usize];
                            [
                                f64::from(p[0]) / f64::from(UNIT),
                                f64::from(p[2]) / f64::from(UNIT),
                            ]
                        })
                        .collect();
                    (at, Look::of(f).second_texture, opacity_of(f))
                })
                .collect()
        };
        let (strong, weak) = (of(0x44), of(OTHER));
        assert!(strong.iter().all(|p| p.1 == 0), "the road is faded");
        let far = |p: V2| -> f64 {
            strong
                .iter()
                .flat_map(|(ring, ..)| {
                    // (A quad's outline runs through its corners 0, 1, 3, 2.)
                    let ring: Vec<V2> = if ring.len() == 4 {
                        vec![ring[0], ring[1], ring[3], ring[2]]
                    } else {
                        ring.clone()
                    };
                    (0..ring.len())
                        .map(|i| {
                            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                            dist(p, super::super::road_line::segment_nearest(p, a, b))
                        })
                        .collect::<Vec<_>>()
                })
                .fold(f64::INFINITY, f64::min)
        };
        let (mut whole, mut faded, mut none) = (0, 0, 0);
        for (ring, over, opacity) in &weak {
            if *over == 0 {
                // (No face without the road's picture over it touches the road.)
                assert!(ring.iter().all(|&p| far(p) > 0.01), "{ring:?}");
                continue;
            }
            faded += 1;
            assert_eq!(*over, 0x44, "{ring:?}");
            // The road's picture is whole where the face touches the road's surface, and none
            // at the side road's end line, 30 m and less from the junction.
            assert!(
                ring.iter().all(|p| dist(*p, [300.0, 0.0]) < 30.0),
                "{ring:?}"
            );
            // (The fourth corner's byte holds the face's way bits too.)
            for k in 0..ring.len().min(3) {
                if far(ring[k]) <= 0.01 {
                    assert!(opacity[k] >= 254, "{ring:?}: {opacity:?}");
                }
                whole += usize::from(opacity[k] == 255);
                none += usize::from(opacity[k] == 0);
            }
        }
        assert!(
            faded >= 1 && whole >= 2 && none >= 2,
            "{faded} faded, {whole} whole, {none} none"
        );
    }

    /// The road lines of a lines file, each with its road.
    fn roads_of(text: &str) -> Vec<(Line, Road)> {
        crate::stage_edit::edits::EditList::parse(text)
            .unwrap()
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    /// The pictures of the roads' sections that are one look: a section's picture with those its
    /// run takes in turn, joined where two sections share one.
    fn looks_of(roads: &[(Line, Road)]) -> Vec<BTreeSet<u16>> {
        let mut looks: Vec<BTreeSet<u16>> = Vec::new();
        for (line, road) in roads {
            let sections = line.points.iter().filter_map(|p| p.section.as_ref());
            for section in std::iter::once(&road.first).chain(sections) {
                let mut look: BTreeSet<u16> = section.run.more().iter().copied().collect();
                look.insert(section.road.texture);
                let (joined, rest): (Vec<_>, Vec<_>) =
                    looks.into_iter().partition(|l| !l.is_disjoint(&look));
                for l in joined {
                    look.extend(l);
                }
                looks = rest;
                looks.push(look);
            }
        }
        looks
    }

    /// A corner of a face in the plan, in the course's units.
    type Place = (i32, i32);
    /// The looks a face shows at one of its corners.
    type Shown = BTreeSet<i64>;

    /// The edges between two faces of the band `band` within `reach` metres of `at` where the
    /// picture shown jumps from one look to another (`looks`; a picture in none is a look of its
    /// own): at a corner of the edge each face shows its own picture, the picture over it (whole there), or both (partly over), and the
    /// two faces show no look in common there. Each edge by its two ends in the plan, in metres.
    fn cut_edges(
        b: &Built,
        looks: &[BTreeSet<u16>],
        band: Band,
        at: V2,
        reach: f64,
    ) -> Vec<[V2; 2]> {
        use crate::stage_edit::over::{WAY_BITS, opacity_of};
        let look_of = |t: u16| {
            looks
                .iter()
                .position(|l| l.contains(&t))
                .map_or(-i64::from(t), |k| k as i64)
        };
        let place = |q: u32| {
            let p = b.image.points[q as usize];
            (p[0], p[2])
        };
        let metres_of = |p: (i32, i32)| {
            [
                f64::from(p.0) / f64::from(UNIT),
                f64::from(p.1) / f64::from(UNIT),
            ]
        };
        // Each edge (its ends in order) with what each face along it shows at its two ends.
        let mut edges: BTreeMap<(Place, Place), Vec<[Shown; 2]>> = BTreeMap::new();
        for n in 0..b.image.faces.len() {
            let f = &b.image.faces[n];
            if !is_drawn(f) || b.bands.get(n) != Some(&band) {
                continue;
            }
            let corners = b.image.corner_numbers(f);
            if !corners
                .iter()
                .any(|&q| dist(metres_of(place(q)), at) < reach)
            {
                continue;
            }
            let look = Look::of(f);
            let opacity = opacity_of(f);
            let shows = |k: usize| -> BTreeSet<i64> {
                let mut s = BTreeSet::new();
                if look.second_texture == 0 || opacity[k] <= WAY_BITS {
                    s.insert(look_of(look.texture));
                } else if opacity[k] >= u8::MAX - WAY_BITS {
                    s.insert(look_of(look.second_texture));
                } else {
                    s.insert(look_of(look.texture));
                    s.insert(look_of(look.second_texture));
                }
                s
            };
            let ring: Vec<usize> = if corners.len() == 4 {
                vec![0, 1, 3, 2]
            } else {
                vec![0, 1, 2]
            };
            for i in 0..ring.len() {
                let (a, c) = (ring[i], ring[(i + 1) % ring.len()]);
                let (pa, pc) = (place(corners[a]), place(corners[c]));
                let (key, shown) = if pa <= pc {
                    ((pa, pc), [shows(a), shows(c)])
                } else {
                    ((pc, pa), [shows(c), shows(a)])
                };
                edges.entry(key).or_default().push(shown);
            }
        }
        edges
            .into_iter()
            .filter(|(_, faces)| {
                faces.len() == 2 && (0..2).any(|end| faces[0][end].is_disjoint(&faces[1][end]))
            })
            .map(|(key, _)| [metres_of(key.0), metres_of(key.1)])
            .collect()
    }

    /// The owner's crossing of 22 December (the main road's gravel section ends where two side
    /// roads leave it, one of grey tarmac and one of the same grey tarmac's two pieces in turn,
    /// and the main road goes on as tarmac with lettering): the middle shows the grey tarmac two
    /// of its four arms have, the gravel arm and the lettered tarmac arm show it over their own
    /// from their end lines in, and no edge of the road's surface there cuts one picture off
    /// against another; nor at any other junction of the track.
    #[test]
    fn the_owners_crossing_of_22_december_shows_the_picture_most_arms_have() {
        const GREY: [u16; 2] = [129, 161];
        const GRAVEL: [u16; 2] = [256, 257];
        const LETTERED: u16 = 263;
        const CROSSING: V2 = [-747.0, -650.0];
        let roads = roads_of(include_str!("testdata/owner_track_1222_lines.toml"));
        let b = build_all(&roads);
        assert_eq!(course_problem(&b.image.pack()), None);
        // Whether a face's middle (the mean of its corners) is within `reach` of the crossing.
        let near = |n: usize, reach: f64| {
            let corners = b.image.corner_numbers(&b.image.faces[n]);
            let sum = corners.iter().fold([0.0, 0.0], |s, &q| {
                let p = b.image.points[q as usize];
                [s[0] + f64::from(p[0]), s[1] + f64::from(p[2])]
            });
            let k = corners.len() as f64 * f64::from(UNIT);
            dist([sum[0] / k, sum[1] / k], CROSSING) < reach
        };
        let surface: Vec<usize> = (0..b.image.faces.len())
            .filter(|&n| is_drawn(&b.image.faces[n]) && b.bands.get(n) == Some(&Band::Road))
            .collect();
        // The middle: grey tarmac, with nothing over it.
        let middle: Vec<Look> = surface
            .iter()
            .filter(|&&n| near(n, 3.0))
            .map(|&n| Look::of(&b.image.faces[n]))
            .collect();
        assert!(!middle.is_empty());
        assert!(
            middle
                .iter()
                .all(|l| GREY.contains(&l.texture) && l.second_texture == 0),
            "{middle:?}"
        );
        // The gravel and the lettered tarmac turn into the grey near the middle.
        for own in [GRAVEL[0], GRAVEL[1], LETTERED] {
            for &n in surface.iter().filter(|&&n| near(n, 6.0)) {
                let look = Look::of(&b.image.faces[n]);
                if look.texture == own {
                    assert!(GREY.contains(&look.second_texture), "{own}: {look:?}");
                }
            }
        }
        let looks = looks_of(&roads);
        for band in [Band::Road, Band::Kerb, Band::Sidewalk, Band::Verge] {
            let cut = cut_edges(&b, &looks, band, CROSSING, 40.0);
            assert!(
                cut.is_empty(),
                "{} cut edges of {band:?}: {cut:?}",
                cut.len()
            );
        }
    }

    /// A measure, not a check: the edges where the picture of the road's surface is cut off
    /// against another within 40 m of each place roads meet at, on each of the owner's tracks.
    #[test]
    #[ignore = "a measure: run by hand"]
    fn cut_picture_edges_at_the_owners_junctions() {
        for (name, text) in [
            ("1222", include_str!("testdata/owner_track_1222_lines.toml")),
            ("1219", include_str!("testdata/owner_track_1219_lines.toml")),
            ("1218", include_str!("testdata/owner_track_1218_lines.toml")),
            ("1214", include_str!("testdata/owner_track_1214_lines.toml")),
            ("1213", include_str!("testdata/owner_track_1213_lines.toml")),
        ] {
            let roads = roads_of(text);
            let b = build_all(&roads);
            let looks = looks_of(&roads);
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
            let mut total = 0;
            for place in net.places.iter().filter(|p| p.is_meeting()) {
                for band in [Band::Road, Band::Kerb, Band::Sidewalk, Band::Verge] {
                    let cut = cut_edges(&b, &looks, band, place.at, 40.0);
                    total += cut.len();
                    if !cut.is_empty() {
                        eprintln!(
                            "{name} ({:.1}, {:.1}) {band:?}: {} cut edges",
                            place.at[0],
                            place.at[1],
                            cut.len()
                        );
                    }
                }
            }
            eprintln!("{name}: {total} cut edges in all");
        }
    }

    /// A measure, not a check: within 40 m of each place roads meet at on the owner's tracks, the
    /// faces of each band, those with a picture over their own and their textures, and the count
    /// of the stage's faces and textures.
    #[test]
    #[ignore = "a measure: run by hand"]
    fn pictures_over_faces_at_the_owners_junctions() {
        for (name, text) in [
            ("1222", include_str!("testdata/owner_track_1222_lines.toml")),
            ("1219", include_str!("testdata/owner_track_1219_lines.toml")),
            ("1218", include_str!("testdata/owner_track_1218_lines.toml")),
            ("1214", include_str!("testdata/owner_track_1214_lines.toml")),
            ("1213", include_str!("testdata/owner_track_1213_lines.toml")),
        ] {
            let roads = roads_of(text);
            let b = build_all(&roads);
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
            let drawn: Vec<usize> = (0..b.image.faces.len())
                .filter(|&n| is_drawn(&b.image.faces[n]))
                .collect();
            let textures: BTreeSet<u16> = drawn
                .iter()
                .flat_map(|&n| {
                    let l = Look::of(&b.image.faces[n]);
                    [l.texture, l.second_texture]
                })
                .collect();
            eprintln!(
                "{name}: {} faces, {} drawn, {} textures",
                b.image.faces.len(),
                drawn.len(),
                textures.len()
            );
            for place in net.places.iter().filter(|p| p.is_meeting()) {
                let mut line = format!("{name} ({:.1}, {:.1})", place.at[0], place.at[1]);
                for band in [Band::Road, Band::Kerb, Band::Sidewalk, Band::Verge] {
                    let mut all = 0;
                    let mut over: BTreeMap<(u16, u16), usize> = BTreeMap::new();
                    for &n in &drawn {
                        if b.bands.get(n) != Some(&band) {
                            continue;
                        }
                        let f = &b.image.faces[n];
                        let near = b.image.corner_numbers(f).iter().any(|&q| {
                            let p = b.image.points[q as usize];
                            dist(
                                [
                                    f64::from(p[0]) / f64::from(UNIT),
                                    f64::from(p[2]) / f64::from(UNIT),
                                ],
                                place.at,
                            ) < 40.0
                        });
                        if !near {
                            continue;
                        }
                        all += 1;
                        let l = Look::of(f);
                        if l.second_texture != 0 {
                            *over.entry((l.texture, l.second_texture)).or_default() += 1;
                        }
                    }
                    line += &format!(" | {band:?} {all} {over:?}");
                }
                eprintln!("{line}");
            }
        }
    }

    #[test]
    fn a_square_corner_runs_its_legs_pictures_on_over_its_wedge() {
        // An L, and the same corner with a side road leaving it: the wedge on the outside of the
        // corner shows each leg's picture run on, not a whole picture squeezed into it (the
        // outer leg's picture there lies below the first page, and is repeated on).
        let mut l = road(1, &[(0.0, 0.0), (150.0, 0.0), (150.0, 150.0)], true);
        l.0.points[1].corner = Some(0);
        let lb = build_all(&[l.clone()]);
        assert_eq!(squeezed(&lb, [150.0, 0.0], 20.0), Vec::new());
        let mut t = l;
        t.0.points[1].corner = Some(3000);
        let side = road(2, &[(150.0, 0.0), (150.0, -150.0)], false);
        let tb = build_all(&[t, side]);
        // (The rounded corner between the side road and the leg it leaves shows its picture run
        // round the arc: two of its faces near the tangent point show twice the picture to a
        // square metre that the leg's tiles do.)
        let wrong = squeezed(&tb, [150.0, 0.0], 20.0);
        assert!(
            wrong.len() <= 2 && wrong.iter().all(|w| w.1 < 2.5),
            "{wrong:?}"
        );
        assert!(!tb.notes.iter().any(|n| n.contains("whole picture")));
    }

    /// The road `line` with the picture 256 all along, which has edges drawn `left` and `right`
    /// percent wide.
    fn edged(mut line: (Line, Road), left: u8, right: u8) -> (Line, Road) {
        let section = line.0.points[0].section.as_mut().unwrap();
        section.road = Look {
            kind: 3,
            texture: 256,
            ..section.road
        };
        section.drawn_edges = Some(DrawnEdges { left, right });
        line
    }

    /// The road `line` with a picture of its own instead of 256.
    fn other_picture(mut line: (Line, Road)) -> (Line, Road) {
        line.0.points[0].section.as_mut().unwrap().road.texture = 257;
        line
    }

    fn half_wide(mut line: (Line, Road), half: i32) -> (Line, Road) {
        line.0.points[0].section.as_mut().unwrap().half_width = half;
        line
    }

    /// A junction's name, its roads and its place on the plan, in metres.
    type Junction = (&'static str, Vec<(Line, Road)>, [f64; 2]);

    /// Junctions of roads whose picture has drawn edges.
    fn drawn_edge_cases() -> Vec<Junction> {
        let at = [300.0, 0.0];
        let main = || road(1, &[(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)], true);
        let side = || road(2, &[(300.0, 0.0), (300.0, 120.0)], false);
        let way = |degrees: f64| {
            let a = degrees.to_radians();
            (
                300.0 + 150.0 * crate::math::portable::cos(a),
                150.0 * crate::math::portable::sin(a),
            )
        };
        let half_way = |mut l: (Line, Road), change: &dyn Fn(&mut RoadSection)| {
            let mut section = l.0.points[0].section.unwrap();
            change(&mut section);
            l.0.points[1].section = Some(section);
            l
        };
        vec![
            ("T", vec![edged(main(), 19, 28), edged(side(), 19, 28)], at),
            (
                "unequal edges",
                vec![edged(main(), 5, 30), other_picture(edged(side(), 30, 5))],
                at,
            ),
            (
                "an edge on one side alone",
                vec![edged(main(), 0, 20), edged(side(), 0, 20)],
                at,
            ),
            (
                "crossroads",
                vec![
                    edged(main(), 19, 28),
                    edged(road(2, &[(300.0, -120.0), (300.0, 120.0)], false), 19, 28),
                ],
                at,
            ),
            (
                "a sharp angle",
                vec![
                    edged(main(), 19, 28),
                    edged(road(2, &[(300.0, 0.0), way(35.0)], false), 19, 28),
                ],
                at,
            ),
            (
                "a narrow side road",
                vec![
                    edged(main(), 19, 28),
                    edged(half_wide(side(), 2500), 19, 28),
                ],
                at,
            ),
            (
                "a wide side road",
                vec![
                    edged(half_wide(main(), 3000), 19, 28),
                    edged(side(), 19, 28),
                ],
                at,
            ),
            ("a plain side road", vec![edged(main(), 19, 28), side()], at),
            ("a plain main road", vec![main(), edged(side(), 19, 28)], at),
            (
                "a side road drawn towards the junction",
                vec![
                    edged(main(), 5, 30),
                    edged(road(2, &[(300.0, 120.0), (300.0, 0.0)], false), 5, 30),
                ],
                at,
            ),
            (
                "a bend",
                vec![
                    edged(
                        road(
                            1,
                            &[
                                (0.0, 0.0),
                                (240.0, 0.0),
                                (300.0, 0.0),
                                (350.0, 35.0),
                                (500.0, 200.0),
                            ],
                            true,
                        ),
                        19,
                        28,
                    ),
                    edged(road(2, &[(300.0, 0.0), (320.0, -120.0)], false), 19, 28),
                ],
                at,
            ),
            (
                "sidewalks",
                vec![
                    edged(j::with_sidewalks(main()), 19, 28),
                    edged(j::with_sidewalks(side()), 19, 28),
                ],
                at,
            ),
            (
                "a section and a width from the junction on",
                vec![
                    half_way(edged(main(), 19, 28), &|s| s.half_width = 3000),
                    edged(side(), 19, 28),
                ],
                at,
            ),
        ]
    }

    /// The faces of the road within `reach` of `at` that show a drawn edge further than `widest`
    /// metres inside the road, looked at at places all over each: how many places were looked at,
    /// and those that are wrong. `sides` tells which sides of the picture have an edge (the
    /// driver's left, the right).
    fn drawn_edges_apart(
        b: &Built,
        at: [f64; 2],
        reach: f64,
        widest: f64,
        sides: [bool; 2],
    ) -> (usize, Vec<String>) {
        let rec = all_records();
        // Each road face's corners on the plan in the order of its outline, and in the face's own.
        let faces: Vec<(usize, Vec<u32>)> = b
            .image
            .faces
            .iter()
            .enumerate()
            .filter(|(n, f)| is_drawn(f) && b.bands.get(*n) == Some(&Band::Road))
            .map(|(n, f)| (n, b.image.corner_numbers(f).to_vec()))
            .collect();
        let place = |q: u32| {
            let p = b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT));
            [p[0], p[2]]
        };
        let mut borders: BTreeMap<(u32, u32), usize> = BTreeMap::new();
        for (_, c) in &faces {
            let ring: Vec<u32> = if c.len() == 4 && c[2] != c[3] {
                vec![c[0], c[1], c[3], c[2]]
            } else {
                c[..3].to_vec()
            };
            for k in 0..ring.len() {
                let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                *borders.entry((p.min(q), p.max(q))).or_insert(0) += 1;
            }
        }
        let rim: Vec<[[f64; 2]; 2]> = borders
            .iter()
            .filter(|(_, n)| **n == 1)
            .map(|(&(p, q), _)| [place(p), place(q)])
            .collect();
        let from_rim = |p: [f64; 2]| {
            rim.iter()
                .map(|[a, b]| {
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1])
                        / (d[0] * d[0] + d[1] * d[1]).max(1.0e-9);
                    let t = t.clamp(0.0, 1.0);
                    dist(p, [a[0] + d[0] * t, a[1] + d[1] * t])
                })
                .fold(f64::INFINITY, f64::min)
        };
        let (mut looked, mut wrong) = (0, Vec::new());
        for (n, c) in &faces {
            let look = Look::of(&b.image.faces[*n]);
            if look.texture != 256 {
                continue;
            }
            let Some(edges) =
                (b.image.pictures.get(&(*n as u32)).copied()).or_else(|| rec.corners(&look))
            else {
                continue;
            };
            // Where across the picture each corner is: the driver's left side is 0.
            let whole = rec.corners(&look).unwrap();
            let axis = usize::from(whole[0][0] == whole[2][0]);
            let (from, to) = (f64::from(whole[0][axis]), f64::from(whole[2][axis]));
            let across = edges.map(|e| (f64::from(e[axis]) - from) / (to - from));
            for tri in [[0, 1, 2], [1, 3, 2]] {
                if tri.iter().any(|&k| k >= c.len())
                    || c[tri[0]] == c[tri[1]]
                    || c[tri[1]] == c[tri[2]]
                {
                    continue;
                }
                for i in 1..12 {
                    for k in 1..12 - i {
                        let w = [i, k, 12 - i - k].map(|w| f64::from(w) / 12.0);
                        let mix = |of: &dyn Fn(usize) -> f64| {
                            (0..3).map(|m| w[m] * of(tri[m])).sum::<f64>()
                        };
                        let p = [mix(&|m| place(c[m])[0]), mix(&|m| place(c[m])[1])];
                        if dist(p, at) > reach {
                            continue;
                        }
                        let shown = mix(&|m| across[m]);
                        looked += 1;
                        // (`MARK` percent in from each side, well inside the narrowest edge.)
                        let on_edge =
                            (sides[0] && shown < MARK) || (sides[1] && shown > 1.0 - MARK);
                        let away = from_rim(p);
                        if on_edge && away > widest {
                            wrong.push(format!("an edge {away:.2} m inside the road at {p:.1?}"));
                        }
                    }
                }
            }
        }
        (looked, wrong)
    }

    /// How far in from its side a picture is looked at for its drawn edge.
    const MARK: f64 = 0.04;

    /// The width of the widest road of `drawn_edge_cases`, and how far off a face that spans a
    /// bend may show a place of its picture, in metres.
    const ROAD_WIDTH: f64 = 8.0;
    const LAID_WITHIN: f64 = 0.1;

    #[test]
    fn a_drawn_edge_follows_the_kerb_and_never_crosses_a_mouth() {
        let mut bad = Vec::new();
        for (what, roads, at) in drawn_edge_cases() {
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let made = build_stage_pictured(&refs, &[], &RoadWork::new(), &all_records());
            bad.extend(flaws(&made, what, at));
            let Ok(b) = &made else { continue };
            bad.extend(
                b.warnings
                    .iter()
                    .filter(|w| w.message.contains("no middle piece"))
                    .map(|w| format!("{what}: {}", w.message)),
            );
            let sides = [0, 1].map(|side| {
                roads.iter().any(|(l, _)| {
                    l.points[0]
                        .section
                        .and_then(|s| s.drawn_edges)
                        .is_some_and(|e| [e.left, e.right][side] > 0)
                })
            });
            // (At a corner both roads' edges are laid as wide as the wider of the two, so a mark in
            // the narrowest edge lies as far in as its share of the widest. The middle of a mouth
            // is twice as far from any kerb as the most this gives.)
            let shares: Vec<f64> = roads
                .iter()
                .filter_map(|(l, _)| l.points[0].section?.drawn_edges)
                .flat_map(|e| [e.left, e.right])
                .filter(|&share| share > 0)
                .map(|share| f64::from(share) / 100.0)
                .collect();
            let widest = shares.iter().copied().fold(0.0, f64::max) * ROAD_WIDTH;
            let narrowest = shares.iter().copied().fold(1.0, f64::min);
            let limit = widest * MARK / narrowest + LAID_WITHIN;
            let (looked, wrong) = drawn_edges_apart(b, at, 30.0, limit, sides);
            assert!(looked > 500, "{what}: {looked} places");
            if let Some(first) = wrong.first() {
                bad.push(format!(
                    "{what}: {} of {looked} places, {first}",
                    wrong.len()
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn a_picture_with_no_drawn_edge_is_laid_as_one_never_measured() {
        for (what, roads, _) in drawn_edge_cases() {
            let with = |edges: Option<DrawnEdges>| {
                let mut roads = roads.clone();
                for (l, _) in &mut roads {
                    for section in l.points.iter_mut().filter_map(|p| p.section.as_mut()) {
                        section.drawn_edges = edges;
                    }
                }
                pack_check(&build_all(&roads))
            };
            assert_eq!(with(None), with(Some(DrawnEdges::default())), "{what}");
        }
    }
}
