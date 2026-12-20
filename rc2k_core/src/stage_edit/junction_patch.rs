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
use super::land_ease::{LandAlong, LandCut};
use super::lines::Line;
use super::look::Look;
use super::new_stage::HEIGHT;
use super::patch_corner::{Corner, MOST_NOSE_REACH};
use super::plan_map::{self, Cell, Pt, Segment};
use super::road_junction::Resolved;
use super::road_line::{
    Band, CornerFill, Laid, LaidFace, Mitre, Prep, Road, V2, dist, side_of, sub, unit,
};
use super::road_network::{NetRoad, Network, PlaceOverride, RoadEnd};
use super::road_rivals::Footprint;
use super::road_work::RoadWork;
use super::surface::Walk;
use super::surface::{Section, Surface, SurfaceRoad};
use crate::race::extended_course::{OVER_PICTURE, PictureCorners};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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

/// The order the roads claim places in, and which roads meet: from the places of the roads'
/// network. The order is each road's place from the strongest (0), found from the order at every
/// place (the main road first, a road that goes on through before one that ends there, the older
/// line first; or the road a place is told runs through); where places disagree the lower line
/// number goes first.
pub(super) fn claim_order(
    lines: &[&Line],
    preps: &[Prep],
    overrides: &[PlaceOverride],
) -> (Vec<usize>, Vec<Vec<bool>>, Vec<Meeting>) {
    let n = preps.len();
    let nets: Vec<NetRoad> = preps
        .iter()
        .zip(lines)
        .map(|(prep, line)| NetRoad::of(prep, line, preps))
        .collect();
    let net = Network::new(&nets, overrides);
    let index = |id: u32| preps.iter().position(|p| p.id == id);
    let mut joined = vec![vec![false; n]; n];
    // before[a][b]: a is stronger than b at some place.
    let mut before = vec![vec![false; n]; n];
    let mut meetings = Vec::new();
    for place in net.places.iter().filter(|p| p.is_meeting()) {
        let order: Vec<usize> = place.order.iter().filter_map(|&id| index(id)).collect();
        let first = order.first().copied();
        meetings.push(Meeting {
            legs: place
                .legs
                .iter()
                .filter_map(|leg| {
                    let road = index(leg.road)?;
                    Some(MeetingLeg {
                        road,
                        way: leg.way,
                        forward: leg.forward,
                        angle: leg.angle.to_radians(),
                        end: leg.end.map(|e| usize::from(e == RoadEnd::Finish)),
                        goes_on: Some(road) == first && leg.end.is_none(),
                    })
                })
                .collect(),
        });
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
    (rank, joined, meetings)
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
    /// The direction it leaves in, in radians from the x axis towards the z axis.
    pub angle: f64,
    /// The end of the road the leg is (0 its start, 1 its finish), when the road ends here.
    pub end: Option<usize>,
    /// Whether the leg is of the road that comes first at the place and goes on through it.
    pub goes_on: bool,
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

/// How far from the middle of a patch the gaps are looked for, in metres.
const GAP_REACH: f64 = 30.0;

/// A warning for each patch the built course has a gap in (where the sky may show), found by the
/// gap finder of the Gaps view: a face beside the road too steep for the gap finder's flat faces to
/// close it (a road far above or below its side road's ground).
pub(super) fn gap_warnings(
    image: &super::image::CourseImage,
    report: &Report,
    preps: &[Prep],
) -> Vec<super::trouble::Warning> {
    let drawn: Vec<u32> = (0..image.faces.len() as u32)
        .filter(|&n| super::image::is_drawn(&image.faces[n as usize]))
        .collect();
    report
        .spots
        .iter()
        .filter_map(|&(road, way, at)| {
            let prep = &preps[road];
            let found = super::gaps::gaps(image, (at[0], at[1]), GAP_REACH, &drawn);
            let first = found.first()?;
            let spot = prep.centre.spot(way.clamp(0.0, prep.length)).on(prep.id);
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
                blend: f64::from(preps[k].road.blend_length) / 1000.0,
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
    /// What the road surface inside the rounded corners shows.
    pub corner_fill: CornerFill,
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
    /// Where each patch is: the strongest road in it and the way along that road of the middle of
    /// its stretch, with the middle's place in metres.
    pub spots: Vec<(usize, f64, V2)>,
    /// Points of the roads' own faces that were joined into another's (the first goes into the
    /// second), as numbers among the points of all the roads.
    pub joins: Vec<(u32, u32)>,
}

/// A tile of a patch: a face of a road laid, with where it came from.
#[derive(Clone, Debug)]
struct Tile {
    road: usize,
    face: usize,
    /// The numbers of its corners among the road's points (none for a tile made for a square
    /// corner, which has no face of the road's).
    corners: Option<[u32; 4]>,
    /// Where its corners are.
    pts: [Point; 4],
    /// For a tile made for a square corner, the corners of the tile of the road it carries on:
    /// the picture runs on from it.
    proto: Option<[Point; 4]>,
    /// Where along its picture the tile's rows lie (its corners 0 and 1, or its proto's), in tiles:
    /// a tile a junction cut short shows a part of the picture (`row_parts`); none for a tile that
    /// shows its picture whole.
    rows: Option<(f64, f64)>,
    /// For a tile that fills a notch between two edges, its whole outline (it has more corners
    /// than four); empty for the others.
    fill: Vec<Point>,
    /// Lines that cut the plan where the tile's far edge runs (the corner's mitre line), in pieces,
    /// so that no edge of a face is long.
    cuts: Vec<[Point; 2]>,
    band: Band,
    look: Look,
    opacity: [u8; 4],
    /// Of two tiles of one band over a place, the one with the higher wins before the claim order:
    /// a rounded corner's band (1) wins over the roads' own (0), whose road wins over a corner's
    /// fill (-1).
    priority: i8,
    /// For a piece of a rounded corner, the corner and the tile of a road whose picture it shows
    /// (run round the arc).
    corner: Option<Rc<CornerTile>>,
}

/// What a piece of a rounded corner is laid from.
#[derive(Debug)]
struct CornerTile {
    corner: Rc<CornerInfo>,
    /// The leg whose road's picture the piece shows, and that road's tile the picture is laid by.
    leg: usize,
    source: Tile,
    lie: PictureLie,
}

/// How a piece of a rounded corner shows its leg's road's picture.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PictureLie {
    /// Run round the arc (the bands beyond the road's edge).
    Round,
    /// A piece of the fill: the road's picture as the road has it across its laid edge beside
    /// the piece (a place on that edge, and the edge's direction there), turned over the edge. Its
    /// picture is then as large as the road's and runs on from it at the edge, but its own edge
    /// does not follow the arc.
    Mirrored(V2, V2),
    /// A piece of the fill between a chord of the arc (its two ends) and the corner point: the
    /// edge of the road's picture along the chord, the picture as large as the road's. (Run round
    /// the arc as the bands are, the fill's pieces would show the picture squeezed: the fill is
    /// no strip.)
    Chord(V2, V2),
}

impl CornerTile {
    /// The place of the leg's road that `p` of the piece shows the picture of.
    fn stands_for(&self, p: V2) -> V2 {
        let (shape, most_in) = (&self.corner.shape, self.corner.most_in[self.leg]);
        match self.lie {
            PictureLie::Round => shape.unrolled(self.leg, p, most_in),
            PictureLie::Mirrored(on, way) => turned_over_edge(on, way, p),
            PictureLie::Chord(from, to) => shape.by_chord(self.leg, (from, to), p, most_in),
        }
    }
}

/// The place `p` turned over the line through `on` along `way` (unit).
fn turned_over_edge(on: V2, way: V2, p: V2) -> V2 {
    let g = sub(p, on);
    let along = g[0] * way[0] + g[1] * way[1];
    [
        2.0 * (on[0] + way[0] * along) - p[0],
        2.0 * (on[1] + way[1] * along) - p[1],
    ]
}

/// A rounded corner of a patch, with what its bands' heights need.
#[derive(Debug)]
struct CornerInfo {
    shape: Corner,
    /// Each leg's sidewalk on the corner's side (none: no sidewalk), by which the bands round the
    /// arc are lifted.
    walks: [Option<Walk>; 2],
    /// The deepest into a leg's road a place of the fill is taken to be for its picture, in metres.
    most_in: [f64; 2],
}

impl CornerInfo {
    /// How far above the roads' level the hard surface of the corner is at `p`: the sidewalk's
    /// kerb and top, eased round the arc from one leg's to the other's.
    fn lift(&self, p: V2) -> f64 {
        let (_, depth) = self.shape.along(0, p);
        let out = -depth;
        if out <= 0.0 {
            return 0.0;
        }
        let share = self.shape.share(p);
        let measure = |w: Option<Walk>| w.map_or((0.0, 0.0), |w| (w.kerb, w.run));
        let (k0, r0) = measure(self.walks[0]);
        let (k1, r1) = measure(self.walks[1]);
        let kerb = k0 + (k1 - k0) * share;
        let run = r0 + (r1 - r0) * share;
        if out < run { kerb * out / run } else { kerb }
    }

    /// How far above the roads' level the corner's sidewalk and verge are at `p`: the legs' kerb
    /// heights, eased round the arc from one to the other.
    fn top_lift(&self, p: V2) -> f64 {
        let share = self.shape.share(p);
        let kerb = |w: Option<Walk>| w.map_or(0.0, |w| w.kerb);
        kerb(self.walks[0]) + (kerb(self.walks[1]) - kerb(self.walks[0])) * share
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

fn metres(p: Point) -> V2 {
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
fn tile_length(along: &[f64]) -> f64 {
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
            let (ta, tb) = (reach(a), reach(b));
            if ta.abs().max(tb.abs()) > MOST_WEDGE {
                return Err(EditError::new(format!(
                    "a square corner at x {:.0} m, z {:.0} m turns too sharply: its wedge would reach {:.0} m along the road",
                    at[0],
                    at[1],
                    ta.abs().max(tb.abs())
                )));
            }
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
                corner: None,
            });
        }
    }
    Ok(out)
}

/// A rounded corner of a junction, as found: the roads of its two legs (the arc starts from the
/// first's edge), the side of each road's middle it is on (0 the positive offsets) and its shape.
#[derive(Clone, Debug)]
struct CornerSpec {
    roads: [usize; 2],
    sides: [usize; 2],
    shape: Corner,
}

/// A corner wider than a straight angle less this, in radians, is not rounded.
const CORNER_STRAIGHT: f64 = 0.05;
/// How far from where the legs' straight edges meet the roads' laid edges are looked at for the
/// corner point, in metres.
const CORNER_SEARCH: f64 = 15.0;
/// How far along an edge from the corner point anything that stops it is looked for, in metres.
const CORNER_LOOK: f64 = 60.0;
/// How far from a corner point or a tangent point along an edge a corner of the road's faces is
/// still that point, and how far off the leg's straight line it may be and still be on its edge,
/// in metres.
const EDGE_HAIR: f64 = 0.01;
const EDGE_OFF: f64 = 0.3;
/// How far off the chord from the corner point to a fitted arc's tangent point its bent edge may
/// lie, as a share of the chord.
const FITTED_EDGE_OFF: f64 = 0.25;
/// The most a leg's laid edge may turn within the corner's reach of the corner point (and
/// `CORNER_BEND_LOOK` metres more) for the corner to be rounded, in radians; a turn of more than
/// `CORNER_NOT_A_BEND` is a square corner's other leg, not a bend.
const CORNER_BEND: f64 = 0.1;
const CORNER_BEND_LOOK: f64 = 1.0;
const CORNER_NOT_A_BEND: f64 = 0.5;
/// A cut across a road that runs nearer than this to along it (the cosine of the angle between the
/// road and the cut's direction) does not split a rounded corner's arc.
const SPLIT_SLANT: f64 = 0.3;
/// How near a corner of a road's faces must be to a rounded corner's tangent point to be it, in
/// metres (the road is cut where the tangent point is, or by a cut this near moved there).
const TANGENT_SNAP: f64 = 1.0;
/// Two corners whose corner points are this close are one, in metres.
const SAME_CORNER: f64 = 0.05;

/// The edge of a road's road on side `side` (0 the positive offsets) as laid: a place at each cut.
fn edge_line(foot: &Footprint, side: usize) -> Vec<V2> {
    (0..foot.along.len())
        .map(|i| {
            let n = side_of(foot.ways[i]);
            let o = if side == 0 {
                foot.cross[i].half
            } else {
                -foot.cross[i].half
            };
            [foot.places[i][0] + n[0] * o, foot.places[i][1] + n[1] * o]
        })
        .collect()
}

/// Where the segments `p0 p1` and `q0 q1` cross, as the share of the way along each (0 to 1).
fn shares_of_crossing(p0: V2, p1: V2, q0: V2, q1: V2) -> Option<(f64, f64)> {
    let d = [p1[0] - p0[0], p1[1] - p0[1]];
    let e = [q1[0] - q0[0], q1[1] - q0[1]];
    let denom = d[0] * e[1] - d[1] * e[0];
    if denom.abs() < 1.0e-12 {
        return None;
    }
    let g = [q0[0] - p0[0], q0[1] - p0[1]];
    let t = (g[0] * e[1] - g[1] * e[0]) / denom;
    let u = (g[0] * d[1] - g[1] * d[0]) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// The way along a road (and the cut before it) of the place of its middle nearest to `p`.
fn way_on(foot: &Footprint, p: V2) -> (f64, usize) {
    let mut best = (f64::INFINITY, 0.0, 0usize);
    for i in 0..foot.along.len().saturating_sub(1) {
        let (a, b) = (foot.places[i], foot.places[i + 1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l2 = d[0] * d[0] + d[1] * d[1];
        let t = if l2 > 0.0 {
            (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [a[0] + d[0] * t, a[1] + d[1] * t];
        let away = dist(p, q);
        if away < best.0 {
            best = (
                away,
                foot.along[i] + (foot.along[i + 1] - foot.along[i]) * t,
                i,
            );
        }
    }
    (best.1, best.2)
}

/// Where two roads' edges meet near `near`: the place and the directions of each edge there,
/// turned the way of `towards` (each leg's direction away from the junction). For two edges of one
/// road (a square corner's inside), segments next to each other do not count as meeting.
fn edges_meet(
    first: &[V2],
    second: &[V2],
    same: bool,
    near: V2,
    towards: [V2; 2],
) -> Option<(V2, [V2; 2])> {
    let close = |a: V2, b: V2| dist(a, near).min(dist(b, near)) <= CORNER_SEARCH + dist(a, b);
    let mut best: Option<(f64, V2, [V2; 2])> = None;
    for i in 0..first.len().saturating_sub(1) {
        let (p0, p1) = (first[i], first[i + 1]);
        if dist(p0, p1) < 1.0e-9 || !close(p0, p1) {
            continue;
        }
        for j in 0..second.len().saturating_sub(1) {
            if same && i.abs_diff(j) <= 1 {
                continue;
            }
            let (q0, q1) = (second[j], second[j + 1]);
            if dist(q0, q1) < 1.0e-9 || !close(q0, q1) {
                continue;
            }
            let Some((t, _)) = shares_of_crossing(p0, p1, q0, q1) else {
                continue;
            };
            let at = [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
            let d = dist(at, near);
            if d > CORNER_SEARCH || best.as_ref().is_some_and(|b| b.0 <= d) {
                continue;
            }
            let along = |a: V2, b: V2, way: V2| {
                let u = super::road_line::unit(sub(b, a));
                if u[0] * way[0] + u[1] * way[1] < 0.0 {
                    [-u[0], -u[1]]
                } else {
                    u
                }
            };
            // (One road's edge crosses itself with either stretch first: each leg takes the one
            // that runs its way.)
            let lies = |a: V2, b: V2, way: V2| {
                let u = super::road_line::unit(sub(b, a));
                (u[0] * way[0] + u[1] * way[1]).abs()
            };
            let swapped = same
                && lies(p0, p1, towards[0]) + lies(q0, q1, towards[1])
                    < lies(q0, q1, towards[0]) + lies(p0, p1, towards[1]);
            let legs = if swapped {
                [along(q0, q1, towards[0]), along(p0, p1, towards[1])]
            } else {
                [along(p0, p1, towards[0]), along(q0, q1, towards[1])]
            };
            best = Some((d, at, legs));
        }
    }
    best.map(|(_, at, dirs)| (at, dirs))
}

/// How far the ray from `from` along `way` runs before it crosses an edge of a road other than the
/// ones in `skip` (an edge it starts on is not counted within `SAME_CORNER` metres), no further than
/// `CORNER_LOOK`.
fn room_along(edges: &[[Vec<V2>; 2]], from: V2, way: V2, skip: (usize, usize)) -> f64 {
    let to = [
        from[0] + way[0] * CORNER_LOOK,
        from[1] + way[1] * CORNER_LOOK,
    ];
    let mut room = CORNER_LOOK;
    for (k, sides) in edges.iter().enumerate() {
        for (side, line) in sides.iter().enumerate() {
            if (k, side) == skip {
                continue;
            }
            for w in line.windows(2) {
                if let Some((t, _)) = shares_of_crossing(from, to, w[0], w[1]) {
                    let d = t * CORNER_LOOK;
                    if d > SAME_CORNER {
                        room = room.min(d);
                    }
                }
            }
        }
    }
    room
}

/// The rounded corners of the junctions: between each two legs of a meeting next to one another
/// that leave less than a straight angle between them, and on the inside of each square corner of
/// a road. A corner is rounded by the kerb radius of the road that ends there (a point's own
/// `corner` before its road's), of the lesser of two that do, of a road that crosses by its first
/// point's (none by default), and of a square corner by its own; a fork's gore always ends in a
/// nose.
fn corner_specs(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Vec<CornerSpec> {
    let edges: Vec<[Vec<V2>; 2]> = feet
        .iter()
        .map(|f| [edge_line(f, 0), edge_line(f, 1)])
        .collect();
    let half_at = |k: usize, way: f64| {
        let foot = &feet[k];
        let c = foot
            .along
            .partition_point(|&w| w < way)
            .min(foot.along.len() - 1);
        foot.cross[c].half
    };
    let kerb_of = |leg: &MeetingLeg| -> (bool, f64) {
        let prep = &preps[leg.road];
        match leg.end {
            Some(end) => (
                true,
                prep.mouth[end].unwrap_or(f64::from(prep.road.kerb_radius) / 1000.0),
            ),
            None if leg.goes_on => (false, 0.0),
            None => (true, prep.mouth[0].unwrap_or(0.0)),
        }
    };
    let mitre_kerb = |k: usize, way: f64| {
        mitres[k]
            .iter()
            .find(|(m, _)| (m.way - way).abs() < 1.0)
            .map_or(0.0, |(m, _)| m.kerb)
    };
    let mut out: Vec<CornerSpec> = Vec::new();
    let push = |spec: CornerSpec, out: &mut Vec<CornerSpec>| {
        if !out
            .iter()
            .any(|o| dist(o.shape.v, spec.shape.v) < SAME_CORNER)
        {
            out.push(spec);
        }
    };
    let corner = |roads: [usize; 2],
                  sides: [usize; 2],
                  ways: [f64; 2],
                  dirs: [V2; 2],
                  radius: f64,
                  out: &mut Vec<CornerSpec>| {
        // Where the legs' straight edges meet, and where the laid edges do near it.
        let normal = |d: V2, ccw: bool| {
            if ccw { [-d[1], d[0]] } else { [d[1], -d[0]] }
        };
        let line = |leg: usize| {
            let c = preps[roads[leg]].centre.at(ways[leg]);
            let n = normal(dirs[leg], leg == 0);
            let h = half_at(roads[leg], ways[leg]);
            [c[0] + n[0] * h, c[1] + n[1] * h]
        };
        let (p, q) = (line(0), line(1));
        let denom = dirs[0][0] * dirs[1][1] - dirs[0][1] * dirs[1][0];
        if denom.abs() < 1.0e-9 {
            return;
        }
        let g = [q[0] - p[0], q[1] - p[1]];
        let s = (g[0] * dirs[1][1] - g[1] * dirs[1][0]) / denom;
        let near = [p[0] + dirs[0][0] * s, p[1] + dirs[0][1] * s];
        let same = roads[0] == roads[1] && sides[0] == sides[1];
        let (v, legs) = edges_meet(
            &edges[roads[0]][sides[0]],
            &edges[roads[1]][sides[1]],
            same,
            near,
            dirs,
        )
        .unwrap_or((near, dirs));
        let room = |leg: usize| {
            let k = roads[leg];
            let along = room_along(&edges, v, legs[leg], (k, sides[leg]));
            // (A leg runs no further than its road does.)
            let (way, _) = way_on(&feet[k], v);
            let ahead = legs[leg][0] * preps[k].centre.tangent(way)[0]
                + legs[leg][1] * preps[k].centre.tangent(way)[1]
                >= 0.0;
            let left = if ahead { preps[k].length - way } else { way };
            // Two corners may share a stretch of edge between them: each takes half.
            0.5 * along.min(left.max(0.0))
        };
        // Whether a leg has a kerb (a sidewalk) on the corner's side where it leaves the corner.
        let kerbed = (0..2).any(|leg| {
            let foot = &feet[roads[leg]];
            let (_, c) = way_on(foot, v);
            foot.cross[c].sides[sides[leg]].present
        });
        if let Some(mut shape) = Corner::new(v, legs, radius, [room(0), room(1)], kerbed) {
            // A leg whose edge bends within the corner's reach: an arc tangent to its straight
            // start would leave the bent edge, so the arc is fitted to the edges as laid (as the
            // hubs fit a mouth's kerb to a host's curved edge); where no arc of the radius touches
            // both, the corner stays sharp.
            let bends = (0..2).any(|leg| {
                // Every piece of the leg's laid edge within the corner's reach of the corner point,
                // against the leg's direction there: one turned more than a bend may is the other
                // leg of a square corner, not a bend.
                let line = &edges[roads[leg]][sides[leg]];
                let near = |p: V2| dist(p, v) <= shape.reach() + CORNER_BEND_LOOK;
                line.windows(2).any(|w| {
                    let d = dist(w[0], w[1]);
                    if d < 1.0e-6 || !(near(w[0]) || near(w[1])) {
                        return false;
                    }
                    let u = [(w[1][0] - w[0][0]) / d, (w[1][1] - w[0][1]) / d];
                    let cos = (u[0] * legs[leg][0] + u[1] * legs[leg][1]).abs();
                    cos < crate::math::portable::cos(CORNER_BEND)
                        && cos > crate::math::portable::cos(CORNER_NOT_A_BEND)
                })
            });
            if bends {
                let reach = MOST_NOSE_REACH.min(room(0)).min(room(1));
                let lines = [
                    edges[roads[0]][sides[0]].as_slice(),
                    edges[roads[1]][sides[1]].as_slice(),
                ];
                let fitted = fitted_corner(lines, v, legs, shape.radius, reach);
                match fitted {
                    Some(fitted) => shape = fitted,
                    None => return,
                }
            }
            // Each tangent point on the leg's laid edge: a corner of its faces when one is near
            // (the road is cut there), else the nearest place of the edge.
            let ends = [0, 1].map(|leg| {
                let line = &edges[roads[leg]][sides[leg]];
                let t = shape.tangent(leg);
                let corner = line
                    .iter()
                    .copied()
                    .filter(|&p| dist(p, t) < TANGENT_SNAP)
                    .min_by(|a, b| dist(*a, t).total_cmp(&dist(*b, t)));
                corner.unwrap_or_else(|| {
                    line.windows(2)
                        .map(|w| super::road_line::segment_nearest(t, w[0], w[1]))
                        .min_by(|a, b| dist(*a, t).total_cmp(&dist(*b, t)))
                        .unwrap_or(t)
                })
            });
            shape.end_at(ends);
            // The bands leave the arc's ends along the roads' own cuts there.
            let across = [0, 1].map(|leg| {
                let foot = &feet[roads[leg]];
                let (_, c) = way_on(foot, ends[leg]);
                let c = if c + 1 < foot.along.len()
                    && dist(foot.places[c + 1], ends[leg]) < dist(foot.places[c], ends[leg])
                {
                    c + 1
                } else {
                    c
                };
                let n = side_of(foot.ways[c]);
                let inward = sub(shape.centre, ends[leg]);
                if n[0] * inward[0] + n[1] * inward[1] < 0.0 {
                    [-n[0], -n[1]]
                } else {
                    n
                }
            });
            shape.bands_across(across);
            push(
                CornerSpec {
                    roads,
                    sides,
                    shape,
                },
                out,
            );
        }
    };
    for meeting in meetings {
        let legs = &meeting.legs;
        if legs.len() < 2 {
            continue;
        }
        for i in 0..legs.len() {
            let j = (i + 1) % legs.len();
            let (li, lj) = (&legs[i], &legs[j]);
            if li.road == lj.road && li.forward == lj.forward {
                continue;
            }
            let mut gap = lj.angle - li.angle;
            if gap <= 0.0 {
                gap += std::f64::consts::TAU;
            }
            if gap >= std::f64::consts::PI - CORNER_STRAIGHT {
                continue;
            }
            let dir = |a: f64| {
                let (s, c) = crate::math::portable::sin_cos(a);
                [c, s]
            };
            let radius = if li.road == lj.road {
                mitre_kerb(li.road, li.way)
            } else {
                match (kerb_of(li), kerb_of(lj)) {
                    ((true, a), (true, b)) => a.min(b),
                    ((true, a), (false, _)) => a,
                    ((false, _), (true, b)) => b,
                    ((false, _), (false, _)) => 0.0,
                }
            };
            // The edge of the first leg's road on the side towards the second leg (counter-
            // clockwise), and the second's on the side towards the first.
            let sides = [usize::from(!li.forward), usize::from(lj.forward)];
            corner(
                [li.road, lj.road],
                sides,
                [li.way, lj.way],
                [dir(li.angle), dir(lj.angle)],
                radius,
                &mut out,
            );
        }
    }
    // The insides of the square corners: every one but where another road leaves the corner on its
    // inside (there the corners are between that road and each leg, found above). A road that
    // leaves on the outside leaves the inside a corner of the road's own two edges.
    for (k, list) in mitres.iter().enumerate() {
        for (m, _) in list {
            let back = [-m.tin[0], -m.tin[1]];
            let inside = super::road_line::unit([back[0] + m.tout[0], back[1] + m.tout[1]]);
            let half_opening = back[0] * inside[0] + back[1] * inside[1];
            let met_inside = meetings
                .iter()
                .filter(|mt| {
                    mt.legs
                        .iter()
                        .any(|l| l.road == k && (l.way - m.way).abs() < 1.0)
                })
                .flat_map(|mt| mt.legs.iter())
                .filter(|l| l.road != k)
                .any(|l| {
                    let (s, c) = crate::math::portable::sin_cos(l.angle);
                    c * inside[0] + s * inside[1] > half_opening
                });
            if met_inside {
                continue;
            }
            // The inside is counter-clockwise from the leg back along the road when the road turns
            // left: the first leg is then the one back, else the one on.
            let (dirs, sides) = if m.left {
                ([m.tout, back], [0, 0])
            } else {
                ([back, m.tout], [1, 1])
            };
            corner([k, k], sides, [m.way, m.way], dirs, m.kerb, &mut out);
        }
    }
    out
}

/// How far a fitted arc's centre may be from either edge, as a share of the radius, and still touch
/// it.
const FIT_SLACK: f64 = 0.1;

/// The rounded corner at `v` whose arc of `radius` touches the two edges `lines` as laid (each a
/// road's edge, bending), between the legs that leave `v` along `legs`, its tangent points no
/// further than `reach` from `v`: the arc's centre is where the two edges pushed in towards each
/// other by the radius meet, nearest `v`. None where the pushed edges do not meet there.
fn fitted_corner(
    lines: [&[V2]; 2],
    v: V2,
    legs: [V2; 2],
    radius: f64,
    reach: f64,
) -> Option<Corner> {
    let look = reach + radius + CORNER_BEND_LOOK;
    // Each edge pushed in by the radius, place by place (square to the edge there, towards the
    // other leg).
    let pushed: Vec<Vec<V2>> = (0..2)
        .map(|k| {
            let line = lines[k];
            let other = legs[1 - k];
            (0..line.len())
                .map(|i| {
                    let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
                    let u = super::road_line::unit(sub(b, a));
                    let mut n = [-u[1], u[0]];
                    if n[0] * other[0] + n[1] * other[1] < 0.0 {
                        n = [-n[0], -n[1]];
                    }
                    [line[i][0] + n[0] * radius, line[i][1] + n[1] * radius]
                })
                .collect()
        })
        .collect();
    let inside = |c: V2| {
        let g = sub(c, v);
        (0..2).all(|k| {
            let other = legs[1 - k];
            let n = [-legs[k][1], legs[k][0]];
            let n = if n[0] * other[0] + n[1] * other[1] < 0.0 {
                [-n[0], -n[1]]
            } else {
                n
            };
            g[0] * n[0] + g[1] * n[1] > 0.0
        })
    };
    let mut best: Option<(f64, V2)> = None;
    for i in 0..pushed[0].len().saturating_sub(1) {
        let (p0, p1) = (pushed[0][i], pushed[0][i + 1]);
        if dist(p0, v).min(dist(p1, v)) > look + dist(p0, p1) {
            continue;
        }
        for j in 0..pushed[1].len().saturating_sub(1) {
            let (q0, q1) = (pushed[1][j], pushed[1][j + 1]);
            if dist(q0, v).min(dist(q1, v)) > look + dist(q0, q1) {
                continue;
            }
            let Some((t, _)) = shares_of_crossing(p0, p1, q0, q1) else {
                continue;
            };
            let c = [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
            if inside(c) && best.is_none_or(|(d, _)| dist(c, v) < d) {
                best = Some((dist(c, v), c));
            }
        }
    }
    let (_, centre) = best?;
    // Where the arc touches each edge, and the way the edge runs on from there away from `v`.
    let touch = |k: usize| -> Option<(V2, V2)> {
        let line = lines[k];
        let (_, foot, way) = line
            .windows(2)
            .map(|w| {
                let f = super::road_line::segment_nearest(centre, w[0], w[1]);
                (dist(f, centre), f, super::road_line::unit(sub(w[1], w[0])))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let off = dist(foot, centre);
        let ahead = sub(foot, v);
        let way = if way[0] * legs[k][0] + way[1] * legs[k][1] < 0.0 {
            [-way[0], -way[1]]
        } else {
            way
        };
        ((off - radius).abs() <= FIT_SLACK * radius
            && ahead[0] * legs[k][0] + ahead[1] * legs[k][1] > 0.0
            && dist(foot, v) <= reach)
            .then_some((foot, way))
    };
    let (t0, w0) = touch(0)?;
    let (t1, w1) = touch(1)?;
    Corner::fitted(v, [w0, w1], centre, radius, [t0, t1])
}

/// Where the rounded corners touch the roads' edges, as (road, way along it): its tangent points
/// and its corner point. The roads are cut there, so that a corner's fill meets the roads' own faces
/// in corners of both.
pub(super) fn corner_cuts(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Vec<(usize, f64)> {
    let mut out = Vec::new();
    for spec in corner_specs(preps, feet, meetings, mitres) {
        for leg in 0..2 {
            let road = spec.roads[leg];
            for p in [spec.shape.v, spec.shape.tangent(leg)] {
                let way = way_on(&feet[road], p).0;
                // (Near a square corner the road's cuts are the corner's: its wedge and the strip
                // between its legs' ground are laid from them.)
                let by_mitre = mitres[road]
                    .iter()
                    .any(|(m, _)| (m.way - way).abs() < MITRE_CLEAR);
                if !by_mitre {
                    out.push((road, way));
                }
            }
        }
    }
    out
}

/// How near a square corner along its road a rounded corner's tangent point or corner point is
/// left without a cut of its own, in metres.
const MITRE_CLEAR: f64 = 12.0;

/// The stretches of each road where another road meets it, as the lines tied to the road are cut
/// at (`lines_tie`): from where the first edge of a road that meets it (its road's, or a rounded
/// corner's tangent point) crosses its outer edges (its sidewalk's, where it has one) to the last,
/// a little beyond, as (from, to) ways in metres.
pub(super) fn patch_mouths(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Vec<Vec<(f64, f64)>> {
    /// Two places a road is met at that are further apart than this along it are two mouths, in
    /// metres.
    const APART: f64 = 20.0;
    /// How far beyond the outermost place a mouth reaches, in metres.
    const BEYOND: f64 = 0.5;
    let n = preps.len();
    let mut ways: Vec<Vec<f64>> = vec![Vec::new(); n];
    // The outer edges of each road (its road's edge, or its sidewalk's), and each road's edges.
    let outer = |foot: &Footprint, side: usize| -> Vec<V2> {
        (0..foot.along.len())
            .map(|i| {
                let nrm = side_of(foot.ways[i]);
                let o = if side == 0 {
                    foot.edge[i][0]
                } else {
                    -foot.edge[i][1]
                };
                [
                    foot.places[i][0] + nrm[0] * o,
                    foot.places[i][1] + nrm[1] * o,
                ]
            })
            .collect()
    };
    for k in 0..n {
        for j in (0..n).filter(|&j| j != k) {
            for side in 0..2 {
                let line = outer(&feet[k], side);
                for other in [edge_line(&feet[j], 0), edge_line(&feet[j], 1)] {
                    for (i, w) in line.windows(2).enumerate() {
                        for q in other.windows(2) {
                            if let Some((t, _)) = shares_of_crossing(w[0], w[1], q[0], q[1]) {
                                let along = &feet[k].along;
                                ways[k].push(along[i] + (along[i + 1] - along[i]) * t);
                            }
                        }
                    }
                }
            }
        }
    }
    for spec in corner_specs(preps, feet, meetings, mitres) {
        for leg in 0..2 {
            let k = spec.roads[leg];
            for p in [spec.shape.v, spec.shape.tangent(leg)] {
                ways[k].push(way_on(&feet[k], p).0);
            }
        }
    }
    ways.into_iter()
        .map(|mut list| {
            list.sort_by(f64::total_cmp);
            let mut out: Vec<(f64, f64)> = Vec::new();
            for w in list {
                match out.last_mut() {
                    Some(last) if w - last.1 <= APART => last.1 = w,
                    _ => out.push((w, w)),
                }
            }
            out.into_iter()
                .map(|(a, b)| (a - BEYOND, b + BEYOND))
                .collect()
        })
        .collect()
}

/// Whether `q` lies in the face with corners `pts` (the outline 0, 1, 3, 2; a triangle's 0, 1, 2),
/// in metres, or on its edge.
fn in_face(pts: &[Point; 4], q: V2) -> bool {
    let at = pts.map(metres);
    let ring: Vec<V2> = if pts[2] == pts[3] {
        vec![at[0], at[1], at[2]]
    } else {
        vec![at[0], at[1], at[3], at[2]]
    };
    let n = ring.len();
    let signs: Vec<f64> = (0..n)
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
        })
        .collect();
    signs.iter().all(|&s| s >= -1.0e-9) || signs.iter().all(|&s| s <= 1.0e-9)
}

/// How far inside a road's edge the place is by which the tile beside a chord of a rounded
/// corner's arc is found, in metres.
const INSIDE_EDGE: f64 = 0.1;
/// How far past the end of its tile's picture, as a share of the picture's length, a place of a
/// rounded corner's piece laid by its chord may lie (its picture ends there).
const PICTURE_END: f64 = 0.002;

/// The tile of road `road`'s band `band` whose picture a rounded corner's piece shows at the place
/// `q` (the piece's middle, unrolled onto the road): the tile of the patch over `q` (with the part of
/// the picture it shows), else the road's face over it, else the face of that band nearest it.
fn source_tile(input: &Input, tiles: &[Tile], road: usize, band: Band, q: V2) -> Option<Tile> {
    if let Some(t) = tiles
        .iter()
        .find(|t| t.road == road && t.band == band && t.corners.is_some() && in_face(&t.pts, q))
    {
        return Some(t.clone());
    }
    let laid = &input.laid[road];
    let pts_of = |f: usize| laid.faces[f].corners.map(|c| laid.points[c as usize]);
    let found = (0..laid.faces.len())
        .filter(|&f| laid.faces[f].band == band)
        .find(|&f| in_face(&pts_of(f), q))
        .or_else(|| {
            (0..laid.faces.len())
                .filter(|&f| laid.faces[f].band == band)
                .min_by(|&a, &b| {
                    let middle = |f: usize| {
                        let p = pts_of(f).map(metres);
                        [
                            (p[0][0] + p[1][0] + p[2][0] + p[3][0]) / 4.0,
                            (p[0][1] + p[1][1] + p[2][1] + p[3][1]) / 4.0,
                        ]
                    };
                    dist(middle(a), q).total_cmp(&dist(middle(b), q))
                })
        })?;
    let face = &laid.faces[found];
    Some(Tile {
        road,
        face: found,
        corners: Some(face.corners),
        pts: pts_of(found),
        proto: None,
        rows: tiles
            .iter()
            .find(|t| t.road == road && t.face == found)
            .and_then(|t| t.rows),
        fill: Vec::new(),
        cuts: Vec::new(),
        band: face.band,
        look: face.look,
        opacity: face.opacity,
        priority: 0,
        corner: None,
    })
}

/// The tiles of a rounded corner: its fill (road) and the bands beyond the road's edge going round
/// its arc, each piece showing the picture of the leg's road it lies along, run round the arc.
/// `tiles` are the patch's tiles of the roads' own faces.
fn corner_tiles(input: &Input, spec: &CornerSpec, tiles: &[Tile]) -> Vec<Tile> {
    let mut shape = spec.shape.clone();
    // A vertex of the arc where the place a piece stands for on a leg's road crosses one of that
    // road's cuts, so that every piece shows the picture of one tile of it.
    for leg in 0..2 {
        let foot = &input.feet[spec.roads[leg]];
        let from = shape.tangent(leg);
        let back = [-shape.legs[leg][0], -shape.legs[leg][1]];
        let lengths: Vec<f64> = (0..foot.along.len())
            .filter_map(|c| {
                let w = foot.ways[c];
                let den = back[0] * w[0] + back[1] * w[1];
                (den.abs() >= SPLIT_SLANT).then(|| {
                    let g = sub(foot.places[c], from);
                    (g[0] * w[0] + g[1] * w[1]) / den
                })
            })
            .collect();
        shape.split(leg, &lengths);
    }
    let shape = &shape;
    // Each leg's cross-section where the arc leaves it.
    let section = |leg: usize| {
        let foot = &input.feet[spec.roads[leg]];
        let (_, c) = way_on(foot, shape.tangent(leg));
        let side = spec.sides[leg];
        let cross = &foot.cross[c];
        let sec = Section::of(cross, foot.inner[c], [0.0, 0.0]);
        let walk = sec.walk[side];
        let verge_from = foot.edge[c][side] - cross.half;
        let verge_to = (foot.inner[c][side] - cross.half).max(verge_from);
        (cross.half, walk, verge_from, verge_to)
    };
    let sections = [section(0), section(1)];
    let info = Rc::new(CornerInfo {
        shape: shape.clone(),
        walks: [sections[0].1, sections[1].1],
        most_in: [sections[0].0, sections[1].0],
    });
    let stronger = usize::from(input.rank[spec.roads[1]] < input.rank[spec.roads[0]]);
    let middle = |ring: &[V2]| {
        let n = ring.len() as f64;
        [
            ring.iter().map(|p| p[0]).sum::<f64>() / n,
            ring.iter().map(|p| p[1]).sum::<f64>() / n,
        ]
    };
    let mut out = Vec::new();
    let mut lay = |ring: &[V2], leg: usize, band: Band, others: Option<usize>, lie: PictureLie| {
        let stands = |leg: usize| match lie {
            PictureLie::Mirrored(on, way) => turned_over_edge(on, way, middle(ring)),
            PictureLie::Round => shape.unrolled(leg, middle(ring), info.most_in[leg]),
            // (The tile beside the chord's middle: a place just inside the road's edge.)
            PictureLie::Chord(from, to) => shape.beside_chord(leg, (from, to), INSIDE_EDGE),
        };
        let source = source_tile(input, tiles, spec.roads[leg], band, stands(leg)).or_else(|| {
            let other = others?;
            source_tile(input, tiles, spec.roads[other], band, stands(other))
        });
        let Some(source) = source else {
            return;
        };
        let leg = if source.road == spec.roads[leg] {
            leg
        } else {
            1 - leg
        };
        let y = source.pts[0][1];
        let pt = |p: V2| -> Point {
            [
                (p[0] * f64::from(UNIT)).round() as i32,
                y,
                (p[1] * f64::from(UNIT)).round() as i32,
            ]
        };
        let (pts, fill) = match ring.len() {
            3 => (
                [pt(ring[0]), pt(ring[1]), pt(ring[2]), pt(ring[2])],
                Vec::new(),
            ),
            4 => (
                [pt(ring[0]), pt(ring[1]), pt(ring[3]), pt(ring[2])],
                Vec::new(),
            ),
            _ => (
                [pt(ring[0]), pt(ring[1]), pt(ring[2]), pt(ring[2])],
                ring.iter().map(|&p| pt(p)).collect(),
            ),
        };
        out.push(Tile {
            road: source.road,
            face: source.face,
            corners: None,
            pts,
            proto: None,
            rows: None,
            fill,
            cuts: Vec::new(),
            band,
            look: source.look,
            opacity: source.opacity,
            priority: if band == Band::Road { -1 } else { 1 },
            corner: Some(Rc::new(CornerTile {
                corner: info.clone(),
                leg,
                source,
                lie,
            })),
        });
    };
    // The fill: each piece's sides from the corner point to a tangent point follow the leg's laid
    // edge, through every corner of the road's faces on it.
    let edges = [0, 1].map(|leg| {
        let line = edge_line(&input.feet[spec.roads[leg]], spec.sides[leg]);
        let reach = dist(shape.v, shape.tangent(leg));
        // (Along the leg from the corner point; a fitted arc's leg bends, and its edge is looked
        // for along the chord to the tangent point, as far off it as the edge may bend.)
        let (way, off_most) = if shape.fitted {
            (
                super::road_line::unit(sub(shape.tangent(leg), shape.v)),
                EDGE_OFF.max(FITTED_EDGE_OFF * reach),
            )
        } else {
            (shape.legs[leg], EDGE_OFF)
        };
        let mut on: Vec<(f64, V2)> = line
            .into_iter()
            .filter_map(|p| {
                let g = sub(p, shape.v);
                let along = g[0] * way[0] + g[1] * way[1];
                let off = (g[0] * way[1] - g[1] * way[0]).abs();
                (along > EDGE_HAIR && along < reach - EDGE_HAIR && off < off_most)
                    .then_some((along, p))
            })
            .collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        on.dedup_by(|a, b| (a.0 - b.0).abs() < EDGE_HAIR);
        on.into_iter().map(|(_, p)| p).collect::<Vec<V2>>()
    });
    let (first, last) = (shape.tangent(0), shape.tangent(1));
    let narrow = shape.is_narrow();
    for piece in shape.fill() {
        // (The outline ends at the corner point: the piece that begins at the first tangent point
        // goes back to it along the first leg's edge, the one that ends at the second tangent point
        // comes to the corner point along the second's.)
        let mut ring = piece.ring.clone();
        let v = ring.pop().unwrap_or(shape.v);
        if ring.last() == Some(&last) {
            ring.extend(edges[1].iter().rev());
        }
        ring.push(v);
        if ring.first() == Some(&first) {
            ring.extend(edges[0].iter());
        }
        let leg = piece.leg.unwrap_or(stronger);
        // The piece is cut where the leg's road is, at each corner of its laid edge between the
        // corner point and the tangent point, and each part shows the picture of the road's tile
        // beside it, turned over the edge between them.
        let way = super::road_line::unit(sub(shape.tangent(leg), shape.v));
        let along = |p: V2| {
            let g = sub(p, shape.v);
            g[0] * way[0] + g[1] * way[1]
        };
        // (A corner of the edge nearer than a weld's reach to the stop before it, or to the
        // tangent point, cuts nothing: its part would be welded away.)
        let reach = along(shape.tangent(leg));
        let mut stops = vec![shape.v];
        let mut last_stop = 0.0;
        for &e in &edges[leg] {
            let at = along(e);
            if at - last_stop >= WELD && reach - at >= WELD {
                stops.push(e);
                last_stop = at;
            }
        }
        stops.push(shape.tangent(leg));
        // With its picture's edge along the arc, the piece is laid whole: its chord shows the
        // edge of the road's picture, the rest of it the picture in from the edge. It is laid so
        // where the picture allows: a corner deeper than the picture is wide to the road's middle
        // would show the middle's strip drawn out over it, and a piece that reaches past the end
        // of its tile's picture (a face's picture does not repeat) would show that end drawn out.
        // Those are mirrored.
        let depth = shape.along(leg, shape.v).1;
        if input.corner_fill == CornerFill::Arc && !narrow && depth <= info.most_in[leg] {
            let chord = (ring[0], ring[1]);
            let beside = shape.beside_chord(leg, chord, INSIDE_EDGE);
            let source = source_tile(input, tiles, spec.roads[leg], Band::Road, beside);
            let within = source.is_some_and(|source| {
                ring.iter().all(|&p| {
                    let shown = shape.by_chord(leg, chord, p, info.most_in[leg]);
                    let (s, _) = picture_place(&source, true, shown);
                    (-PICTURE_END..=1.0 + PICTURE_END).contains(&s)
                })
            });
            if within {
                lay(
                    &ring,
                    leg,
                    Band::Road,
                    None,
                    PictureLie::Chord(chord.0, chord.1),
                );
                continue;
            }
        }
        for (k, pair) in stops.windows(2).enumerate() {
            let mirror =
                PictureLie::Mirrored(pair[0], super::road_line::unit(sub(pair[1], pair[0])));
            // (A narrow corner's one piece is not cut: it is no fan, and shows the stretch of the
            // road by its corner point.)
            if narrow {
                lay(&ring, leg, Band::Road, None, mirror);
                break;
            }
            let from = (k > 0).then(|| along(pair[0]));
            let to = (k + 2 < stops.len()).then(|| along(pair[1]));
            let part = between(&ring, &along, from, to);
            if part.len() >= 3 {
                lay(&part, leg, Band::Road, None, mirror);
            }
        }
    }
    // The bands beyond the road's edge, each from where the one before it ends: the kerb's
    // lean, the sidewalk, the verge.
    let walk = |leg: usize| sections[leg].1;
    let run = [0, 1].map(|leg| walk(leg).map_or(0.0, |w| w.run));
    let width = [0, 1].map(|leg| walk(leg).map_or(0.0, |w| w.width));
    let bands = [
        (Band::Kerb, [0.0, 0.0], run),
        (Band::Sidewalk, run, width),
        (
            Band::Verge,
            [sections[0].2, sections[1].2],
            [sections[0].3, sections[1].3],
        ),
    ];
    for (band, from, to) in bands {
        if (0..2).all(|leg| to[leg] - from[leg] < 1.0e-3) {
            continue;
        }

        for piece in shape.band_pieces(from, to) {
            let leg = piece.leg.unwrap_or(stronger);
            // (A leg without the band lends its piece the other leg's picture.)
            let leg = if to[leg] - from[leg] < 1.0e-3 {
                1 - leg
            } else {
                leg
            };
            lay(&piece.ring, leg, band, Some(1 - leg), PictureLie::Round);
        }
    }
    out
}

/// The part of the outline `ring` (convex but for corners in a line) whose measure `along` is from
/// `from` to `to` (none: unbounded on that side). Corners within `EDGE_HAIR` of a bound lie on
/// it, and are in the parts on both its sides.
fn between(ring: &[V2], along: &impl Fn(V2) -> f64, from: Option<f64>, to: Option<f64>) -> Vec<V2> {
    // The part of `ring` on the side `side` (1: beyond, -1: before) of the bound `bound`. (Where
    // an edge crosses the bound is worked out from its ends in one order, whichever way round the
    // edge is met: the parts on the two sides of a bound then have that corner at one place.)
    let clip = |ring: Vec<V2>, bound: f64, side: f64| -> Vec<V2> {
        let mut part: Vec<V2> = Vec::new();
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let (sa, sb) = (along(a), along(b));
            let (da, db) = ((bound - sa) * side, (bound - sb) * side);
            if da <= EDGE_HAIR {
                part.push(a);
            }
            if (da > EDGE_HAIR && db < -EDGE_HAIR) || (da < -EDGE_HAIR && db > EDGE_HAIR) {
                let ((p, sp), (q, sq)) = if sa < sb {
                    ((a, sa), (b, sb))
                } else {
                    ((b, sb), (a, sa))
                };
                let t = (bound - sp) / (sq - sp);
                part.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        part
    };
    let mut part = ring.to_vec();
    if let Some(from) = from {
        part = clip(part, from, 1.0);
    }
    if let Some(to) = to {
        part = clip(part, to, -1.0);
    }
    // (Only a corner twice over is taken away: one moved onto a near one would open a slit
    // between this part and its neighbour.)
    part.dedup();
    if part.len() > 1 && part[0] == part[part.len() - 1] {
        part.pop();
    }
    part
}

/// The patches' faces laid again, and the roads' other faces as they were, as one set of points
/// and faces.
pub(super) fn assemble(input: &Input, work: &RoadWork) -> Result<(Resolved, Report), EditError> {
    let n = input.laid.len();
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
    // A rounded corner is laid with the stretches of its two roads that it lies beside.
    let specs = corner_specs(input.preps, input.feet, input.meetings, input.mitres);
    for spec in &specs {
        let mut first: Vec<(usize, usize)> = Vec::new();
        for leg in 0..2 {
            let road = spec.roads[leg];
            let foot = &input.feet[road];
            let reach: Vec<f64> = [spec.shape.v, spec.shape.tangent(leg)]
                .iter()
                .map(|&p| way_on(foot, p).0)
                .collect();
            let (lo, hi) = (
                reach.iter().copied().fold(f64::INFINITY, f64::min) - 1.0,
                reach.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 1.0,
            );
            let along = &input.laid[road].along;
            let cuts: Vec<usize> = (0..along.len().saturating_sub(1))
                .filter(|&c| along[c] <= hi && along[c + 1] >= lo)
                .collect();
            if let Some(&c) = cuts.first() {
                first.push((road, c));
            }
            for pair in cuts.windows(2) {
                links.push(((road, pair[0]), (road, pair[1])));
            }
            hit[road].extend(cuts);
        }
        if let [a, b] = first[..] {
            links.push((a, b));
        }
    }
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
    let mut report = Report::default();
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
                    corner: None,
                });
            }
            for (road, cap, extra) in &wedges {
                if *road == nd.road && nd.lo < *cap && *cap < nd.hi {
                    // The wedge's picture begins at the corner's row, as a new tile's would,
                    // ahead of it; behind it, it ends there, where the next leg's first tile
                    // begins: so it reaches no further than a tile's picture.
                    tiles.extend(extra.iter().map(|t| {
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
        // The rounded corners whose corner point lies in the patch.
        let mut rounded: Vec<Tile> = Vec::new();
        for spec in &specs {
            let (_, c) = way_on(&input.feet[spec.roads[0]], spec.shape.v);
            let inside = members.iter().any(|&k| {
                let nd = &nodes[k];
                nd.road == spec.roads[0] && nd.lo <= c && c <= nd.hi
            });
            if inside {
                rounded.extend(corner_tiles(input, spec, &tiles));
            }
        }
        report.corners += rounded.len();
        tiles.extend(rounded);
        report.patches += 1;
        report.tiles += tiles.len();
        if let Some(&k) = members.iter().min_by_key(|&&k| input.rank[nodes[k].road]) {
            let nd = &nodes[k];
            let along = &input.laid[nd.road].along;
            let way = 0.5 * (along[nd.lo] + along[(nd.hi + 1).min(along.len() - 1)]);
            let at = tiles
                .iter()
                .find(|t| t.road == nd.road)
                .map_or([0.0, 0.0], |t| {
                    let c = t.pts.map(metres);
                    [(c[0][0] + c[3][0]) / 2.0, (c[0][1] + c[3][1]) / 2.0]
                });
            report.spots.push((nd.road, way, at));
        }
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
            &tiles,
            &fixed_at,
            &offsets,
            &mut points,
            &mut made,
            &mut report,
        )?;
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
                corner: None,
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
            corner: None,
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
    if let Some(c) = &tile.corner {
        return match tile.band {
            Band::Kerb => c.corner.lift(p),
            _ => c.corner.top_lift(p),
        };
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

/// One patch laid: the faces that replace its tiles, with the face and the picture corners each
/// has, and the points they need added to `points`.
fn lay_patch(
    input: &Input,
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
        if matches!(tile.band, Band::Sidewalk | Band::Kerb) || tile.corner.is_some() {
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
        .filter(|&r| tiles[r as usize].band == Band::Kerb && tiles[r as usize].corner.is_some())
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
    let mut ups: BTreeMap<Pt, Option<f64>> = BTreeMap::new();
    for (&p, standing) in &stand {
        let up = if let Some(&(road, id)) = fixed_at.get(&p) {
            let laid = input.laid[road].points[id as usize][1];
            Some(f64::from(laid) / f64::from(UNIT) - f64::from(HEIGHT))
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
    // The road surface of the patch, piece by piece, with the road it is of: a weaker road's
    // surface fades into a stronger road's of another picture where it ends on it.
    let surfaces: Vec<RoadPiece> = cells
        .iter()
        .filter(|(r, _)| {
            let t = &tiles[*r as usize];
            t.band == Band::Road && t.look.second_texture == 0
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
        let outruns = tile.corner.is_none() && tile.proto.is_some() && {
            let (like, run_on) = picture_tile(tile);
            tile.pts.iter().any(|&p| {
                let (s, _) = picture_place(&like, run_on, metres(p));
                !(-PART_SLACK..=1.0 + PART_SLACK).contains(&s)
            })
        };
        // (A tile of ground on the inside of a road's corner is a slice of a fan, one of its ends
        // along the road a point beside the other: the whole picture on it is drawn out along
        // the slice.)
        let fanned = tile.band == Band::Ground
            && tile.corner.is_none()
            && tile.fill.is_empty()
            && tile.proto.is_none()
            && {
                let p = tile.pts.map(metres);
                let (near, far) = (dist(p[0], p[1]), dist(p[2], p[3]));
                near.min(far) < FAN_ENDS * near.max(far)
            };
        let framed = (tile.fill.is_empty()
            && !(tile.band == Band::Ground && tile.proto.is_some())
            && !outruns
            && !fanned)
            || tile.corner.is_some();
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
                && tile.corner.is_none()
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
                if framed && (tile.proto.is_some() || tile.rows.is_some() || tile.corner.is_some())
                {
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
                    face.opacity = std::array::from_fn(|k| match &tile.corner {
                        // (A corner's piece fades as the place of its leg's tile it stands for.)
                        Some(c) => {
                            let (s, t) = parameters(&c.source, c.stands_for(at4[k]));
                            mixed_opacity(&c.source, (s.clamp(0.0, 1.0), t.clamp(0.0, 1.0)))
                        }
                        None => {
                            let (s, t) = parameters(tile, at4[k]);
                            mixed_opacity(tile, (clamped(s), clamped(t)))
                        }
                    });
                }
                if fades {
                    fade_into(&mut face, &surfaces, input.rank[tile.road], &at4);
                }
                if framed {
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
    if let Some(c) = &tile.corner {
        // A rounded corner's piece shows its leg's picture. (A piece of the fill laid by its
        // chord reaches past its tile where the road is cut in rows beside the corner: it shows
        // the picture on into the next row, as the road does.)
        let run_on = matches!(c.lie, PictureLie::Chord(..));
        let places = at.map(|p| {
            let (s, t) = picture_place(&c.source, run_on, c.stands_for(p));
            (s.clamp(0.0, 1.0), t)
        });
        return window(whole, c.source.is_triangle(), places);
    }
    let (like, run_on) = picture_tile(tile);
    let places = at.map(|p| {
        let (s, t) = picture_place(&like, run_on, p);
        (s.clamp(0.0, 1.0), t)
    });
    window(whole, like.is_triangle(), places)
}

/// A tile of ground one of whose ends along the road is shorter than this share of the other is a
/// slice of a fan: it shows its picture evenly.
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
                    let beside_band = tiles[cells[nl].0 as usize].band;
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
    use super::super::image::is_drawn;
    use super::super::lines::LinePoint;
    use super::super::lines::Spec;
    use super::super::road_junction::tests as j;
    use super::super::road_line::{Built, JunctionBuild, Road, build_stage_pictured};
    use super::*;

    fn patched(mut roads: Vec<(Line, Road)>) -> Vec<(Line, Road)> {
        for (_, r) in &mut roads {
            r.junctions = JunctionBuild::Patch;
        }
        roads
    }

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
    /// and the faces under 5 cm wide and over half a metre long (a sliver). The ground's are not
    /// told: it is cut freely.
    fn needles(b: &Built, near: [f64; 2], reach: f64) -> (f64, usize, usize) {
        let (mut least, mut needles, mut slivers) = (180.0f64, 0, 0);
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
                slivers += 1;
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

    fn report(what: &str, roads: Vec<(Line, Road)>, at: [f64; 2], allow: usize) -> Vec<String> {
        let today = j::stage(&roads);
        let made = build(&patched(roads));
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
            let (least, count, slivers) = needles(b, at, 40.0);
            let count = count + slivers;
            // (Slivers are the faces under 5 cm wide: none is left.)
            let left = 0;
            if slivers > left {
                bad.push(format!("{what}: {slivers} slivers (at most {left})"));
            }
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
                    roads,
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
        // (The needles left lie between cuts across the road where it bends tightly at the
        // crossroads, as the patches before the rounded corners left them; the corners where a road's
        // edge bends within the arc's reach stay sharp.)
        for degrees in [20.0, 25.0, 35.0, 45.0] {
            for walks in [false, true] {
                bad.extend(report(
                    &format!("crossroads on a {degrees} degree turn, sidewalks {walks}"),
                    placed_on_a_turn(degrees, Junction::Crossroads, walks),
                    [160.0, 0.0],
                    if walks { 2 } else { 1 },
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
        let b = build(&patched(placed_on_a_turn(35.0, Junction::Crossroads, true))).unwrap();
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
    fn a_fills_piece_is_cut_at_its_bounds_with_one_corner_for_both_sides() {
        let ring = [[0.0, 0.0], [4.0, 0.0], [1.0, 3.0]];
        let along = |p: V2| p[0];
        let before = between(&ring, &along, None, Some(1.5));
        let after = between(&ring, &along, Some(1.5), None);
        // The cut's two corners are in both parts, at the same places.
        let on = |part: &[V2]| -> Vec<V2> {
            let mut on: Vec<V2> = part.iter().copied().filter(|p| p[0] == 1.5).collect();
            on.sort_by(|a, b| a[1].total_cmp(&b[1]));
            on
        };
        assert_eq!(on(&before), on(&after));
        assert_eq!(on(&before).len(), 2);
        let area = |part: &[V2]| -> f64 {
            (0..part.len())
                .map(|k| {
                    let (a, b) = (part[k], part[(k + 1) % part.len()]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>()
                .abs()
                / 2.0
        };
        assert!((area(&before) + area(&after) - 6.0).abs() < 1.0e-9);
        // A corner on a bound is in the parts on both its sides.
        let (left, right) = (
            between(&ring, &along, None, Some(1.0)),
            between(&ring, &along, Some(1.0), None),
        );
        assert!(left.contains(&[1.0, 3.0]) && right.contains(&[1.0, 3.0]));
    }

    #[test]
    fn the_same_roads_make_the_same_bytes() {
        let roads = patched(vec![
            j::main_road(),
            road(2, &[(300.0, 0.0), (330.0, 120.0)], false),
        ]);
        let (a, b) = (build(&roads).unwrap(), build(&roads).unwrap());
        assert_eq!(a.image.pack(), b.image.pack());
        assert_eq!(a.image.pictures, b.image.pictures);
    }

    #[test]
    fn an_l_with_a_square_corner() {
        let mut l = road(1, &[(0.0, 0.0), (150.0, 0.0), (150.0, 150.0)], true);
        l.0.points[1].corner = Some(0);
        let b = build(&patched(vec![l])).unwrap();
        if let Ok(dir) = std::env::var("P1_DRAW") {
            draw(&b, &format!("{dir}/l.svg"), [150.0, 0.0], 40.0);
        }
        eprintln!("faces {}", b.image.faces.len());
    }

    #[test]
    fn the_owners_track_with_its_square_corners_is_laid() {
        // (The owner's track as it is now: seven road lines, three more junctions than the
        // older copy the hub tests use.)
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
        let made = build(&patched(roads.clone()));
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
                draw(&today, &format!("{dir}/owner_{k}_hubs.svg"), place.at, 45.0);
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
                    "junction {k} at {:?}: gaps hubs {} patch {}, overlaps hubs {} patch {}",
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

    /// The owner's track of 19 December (roads raised up to 40 m over the flat ground, junctions of
    /// every kind) with its land following the roads, laid with patches and with hubs: it is built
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
        for junctions in [JunctionBuild::Patch, JunctionBuild::Hubs] {
            let roads: Vec<(Line, Road)> = list
                .lines
                .iter()
                .filter_map(|l| match &l.spec {
                    Spec::Road(r) => {
                        let road = Road { junctions, ..*r };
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
            let b = build_all(&roads);
            assert_eq!(course_problem(&b.image.pack()), None, "{junctions:?}");
            assert!(
                !b.notes.iter().any(|n| n.contains("whole of their picture")),
                "{:?}",
                b.notes
            );
            let air = ground_in_the_air(&b);
            eprintln!("{junctions:?}: {} edges in the air", air.len());
            assert!(
                air.len() <= 5,
                "{junctions:?}: {} edges in the air: {air:?}",
                air.len()
            );
            // With patches the surface has no gap within 40 m of any junction: the ground in the
            // gore between two roads (or the two legs of a square corner) at different levels
            // hangs from the roads' edges as the junction lays them, so no face of it stands steep
            // beside a verge (the gap finder takes a face that steep for a wall, and its
            // neighbour's edge for open).
            if junctions == JunctionBuild::Patch {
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
                // on the stage (the hubs' corners do, on this land), and the ground has no peak
                // and no hollow.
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
                    .collect();
                assert!(
                    stood.is_empty(),
                    "faces standing up, peaks and hollows: {stood:?}"
                );
                let cracks = t_cracks(&b);
                assert!(cracks.is_empty(), "{} cracks: {cracks:?}", cracks.len());
            }
            // About twice the banked stage's faces (13,186 with patches, 10,948 with hubs).
            assert!(
                b.image.faces.len() < 26_000,
                "{junctions:?}: {}",
                b.image.faces.len()
            );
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

    /// How far the ground's picture is drawn out of shape on each face of ground within `reach` of
    /// `near`: how many times longer than wide one picture lies on the face, against the middle
    /// of that over all the stage's faces of ground (the roads' own ground shows one picture per
    /// tile, as long as the tile and as wide as the ground). Each as its middle and how many times
    /// the middle it is; faces too small to see are left out.
    fn stretched(b: &Built, near: [f64; 2], reach: f64) -> Vec<([f64; 2], f64)> {
        let rec = all_records();
        let mut all: Vec<f64> = Vec::new();
        let mut found: Vec<([f64; 2], f64)> = Vec::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) || b.bands.get(n) != Some(&Band::Ground) {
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
            if det.abs() < 1.0e-9 || area < 2.0 * UNSEEN_AREA {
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
            let middle = [
                c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64,
                c.iter().map(|p| p[2]).sum::<f64>() / c.len() as f64,
            ];
            if (middle[0] - near[0]).abs() <= reach && (middle[1] - near[1]).abs() <= reach {
                found.push((middle, shape));
            }
        }
        all.sort_by(f64::total_cmp);
        let Some(&mid) = all.get(all.len() / 2) else {
            return Vec::new();
        };
        found.into_iter().map(|(m, l)| (m, l / mid)).collect()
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
        // The line file has the builder on (the main road's setting is the stage's).
        assert!(
            roads
                .iter()
                .any(|(_, r)| r.main && r.junctions == JunctionBuild::Patch)
        );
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
            if !gaps.is_empty() {
                bad.push(format!("{} gaps at {at:?}: {:?}", gaps.len(), gaps[0]));
            }
            {
                if std::env::var("P1_GAPS").is_ok() {
                    for g in &gaps {
                        eprintln!("  gap {:?} -> {:?} face {}", g.from, g.to, g.face);
                        {
                            let n = g.face;
                            let f = &b.image.faces[n as usize];
                            let c: Vec<(f64, f64, f64)> = b
                                .image
                                .corner_numbers(f)
                                .iter()
                                .map(|&q| {
                                    let p = b.image.points[q as usize]
                                        .map(|v| f64::from(v) / f64::from(UNIT));
                                    (p[0], p[2], p[1])
                                })
                                .collect();
                            eprintln!("    face {n} {:?} {c:?}", b.bands.get(n as usize));
                        }
                    }
                }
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
        bad.extend(
            found
                .iter()
                .map(|o| format!("faces on one another at {:?} ({} m2)", o.at, o.area)),
        );
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert_eq!(course_problem(&b.image.pack()), None);
    }

    /// The owner's track of 18 December with the edge of its rounded corners' road picture along
    /// the arc (`CornerFill::Arc`): it is as sound as with the picture mirrored (no crack, no face
    /// on another, every cut face with its part of the picture) and has no more faces, and no
    /// corner's picture is squeezed that was not.
    #[test]
    fn the_owners_december_track_with_its_corners_pictures_along_the_arc() {
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1218_lines.toml"
        ))
        .unwrap();
        let roads_with = |corner_fill: CornerFill| -> Vec<(Line, Road)> {
            list.lines
                .iter()
                .filter_map(|l| match &l.spec {
                    Spec::Road(r) => {
                        let road = Road { corner_fill, ..*r };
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
                .collect()
        };
        let mirrored = build_all(&roads_with(CornerFill::Mirrored));
        let b = build_all(&roads_with(CornerFill::Arc));
        assert_eq!(course_problem(&b.image.pack()), None);
        assert!(
            !b.notes.iter().any(|n| n.contains("whole picture")),
            "{:?}",
            b.notes
        );
        assert!(b.image.faces.len() <= mirrored.image.faces.len());
        assert_ne!(b.image.pictures, mirrored.image.pictures);
        let cracks = t_cracks(&b);
        assert!(cracks.is_empty(), "{} cracks: {cracks:?}", cracks.len());
        let found = j::all_overlaps(&b);
        assert!(found.is_empty(), "{:?}", found[0].at);
        assert!(turned_over(&b).len() <= turned_over(&mirrored).len());
        // (The stage's bends squeeze the road's own tiles here and there: those are not the
        // corners'.)
        let before = squeezed(&mirrored, [0.0, 0.0], f64::INFINITY);
        let wrong: Vec<([f64; 2], f64)> = squeezed(&b, [0.0, 0.0], f64::INFINITY)
            .into_iter()
            .filter(|w| !before.iter().any(|o| dist(o.0, w.0) < 0.01))
            .collect();
        assert!(wrong.is_empty(), "{} squeezed: {wrong:?}", wrong.len());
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

    /// What each junction of the owner's track of 19 December is made of, with patches and with
    /// hubs: a table for the eye (run with `--ignored --nocapture`; the lines begin with `JT`).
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
        let flat = f64::from(HEIGHT);
        for (q, (ground, [lowest, highest], n)) in round {
            let p = q.map(|v| f64::from(v) / f64::from(UNIT));
            if !ground || (p[0] - near[0]).abs() > reach || (p[2] - near[1]).abs() > reach {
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
        // (P1_TRACK=1218 measures the track of 18 December in place of the 19 December one.)
        let file = if std::env::var("P1_TRACK").as_deref() == Ok("1218") {
            include_str!("testdata/owner_track_1218_lines.toml")
        } else {
            include_str!("testdata/owner_track_1219_lines.toml")
        };
        let list = crate::stage_edit::edits::EditList::parse(file).unwrap();
        let roads_as = |junctions: JunctionBuild| -> Vec<(Line, Road)> {
            list.lines
                .iter()
                .filter_map(|l| match &l.spec {
                    Spec::Road(r) => {
                        // (P1_LAND_STEP=millimetres lays the land in faces of that size.)
                        let land_step = std::env::var("P1_LAND_STEP")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(r.land_step);
                        // (P1_FILL=arc runs the rounded corners' road picture round the arc.)
                        let corner_fill = match std::env::var("P1_FILL").as_deref() {
                            Ok("arc") => CornerFill::Arc,
                            _ => r.corner_fill,
                        };
                        let road = Road {
                            junctions,
                            corner_fill,
                            land_step,
                            ..*r
                        };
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
                .collect()
        };
        let roads = roads_as(JunctionBuild::Patch);
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
        let places: Vec<[f64; 2]> = net
            .places
            .iter()
            .filter(|p| p.is_meeting())
            .map(|p| p.at)
            .collect();
        eprintln!(
            "JT place            build faces gaps overlaps(m2) turned Tcracks steps needles slivers kerb(m) gaps-off-the-ground upright stretch stretched-faces"
        );
        for (name, junctions) in [
            ("patch", JunctionBuild::Patch),
            ("hubs", JunctionBuild::Hubs),
        ] {
            let b = build_all(&roads_as(junctions));
            let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                .collect();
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
                // How far out of shape the ground's picture is drawn at the worst, and on how
                // many faces it is more than twice as far out of shape as on the stage's ground.
                let drawn_out = stretched(&b, *at, 40.0);
                let worst = drawn_out.iter().map(|d| d.1).fold(0.0, f64::max);
                let many = drawn_out.iter().filter(|d| d.1 > 2.0).count();
                if std::env::var("P1_STRETCH").is_ok() {
                    for (m, r) in drawn_out.iter().filter(|d| d.1 > 2.0) {
                        eprintln!("  stretched {name}: {r:.2} at {m:?}");
                    }
                }
                eprintln!(
                    "JT [{:7.1},{:7.1}] {name:5} {faces:5} {:4} {:3}({:.2}) {turned_near:6} {cracked:7} {:5} {needle:7} {sliver:7} {kerb:6.0} {hard:3} {:7} {worst:7.2} {many:4}",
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
        assert!(
            roads
                .iter()
                .any(|(_, r)| r.main && r.junctions == JunctionBuild::Patch)
        );
        let b = build_all(&roads);
        assert_eq!(course_problem(&b.image.pack()), None);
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
            corner: None,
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

    /// A side road of another picture ends on a road: its surface shows the road's picture
    /// over its own, whole where it touches the road's surface and less with the distance from
    /// it, none 4 m away; the road it ends on is as it is with nothing meeting it. A side road
    /// of the road's own picture has no picture over its own.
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
        let same = build(&patched(vec![main(), side(None)])).unwrap();
        assert!(
            (0..same.image.faces.len())
                .filter(|&n| same.bands.get(n) == Some(&Band::Road))
                .all(|n| Look::of(&same.image.faces[n]).second_texture == 0)
        );
        let b = build(&patched(vec![main(), side(Some(OTHER))])).unwrap();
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
        let (mut whole, mut faded) = (0, 0);
        for (ring, over, opacity) in &weak {
            let want: Vec<u8> = ring
                .iter()
                .map(|&p| {
                    (255.0 * (1.0 - far(p) / MOUTH_FADE))
                        .round()
                        .clamp(0.0, 255.0) as u8
                })
                .collect();
            if want.iter().all(|&o| o == 0) {
                assert_eq!(*over, 0, "{ring:?}");
                continue;
            }
            faded += 1;
            assert_eq!(*over, 0x44, "{ring:?}");
            // (The fourth corner's byte holds the face's way bits too.)
            for k in 0..ring.len().min(3) {
                assert!(
                    opacity[k].abs_diff(want[k]) <= 1,
                    "{ring:?}: {opacity:?} against {want:?}"
                );
                whole += usize::from(opacity[k] == 255);
            }
        }
        assert!(faded >= 1 && whole >= 2, "{faded} faded, {whole} whole");
    }

    #[test]
    fn a_square_corner_runs_its_legs_pictures_on_over_its_wedge() {
        // An L, and the same corner with a side road leaving it: the wedge on the outside of the
        // corner shows each leg's picture run on, not a whole picture squeezed into it (the
        // outer leg's picture there lies below the first page, and is repeated on).
        let mut l = road(1, &[(0.0, 0.0), (150.0, 0.0), (150.0, 150.0)], true);
        l.0.points[1].corner = Some(0);
        let lb = build_all(&patched(vec![l.clone()]));
        assert_eq!(squeezed(&lb, [150.0, 0.0], 20.0), Vec::new());
        let mut t = l;
        t.0.points[1].corner = Some(3000);
        let side = road(2, &[(150.0, 0.0), (150.0, -150.0)], false);
        let tb = build_all(&patched(vec![t, side]));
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
}
