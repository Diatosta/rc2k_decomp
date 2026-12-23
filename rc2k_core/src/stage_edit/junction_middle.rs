//! The middle of each junction, laid as one piece between the end lines of the roads that meet.
//!
//! Every road that leaves a place where roads meet (an *arm*) ends at one of its own cuts, far
//! enough out that its edges, kerbs, sidewalks and verges are clear of its neighbours'
//! (`junction_piece::reaches`); the roads are cut there (`end_cuts`). Between those end lines the
//! arms' own road, kerb, sidewalk and verge faces are not laid: the piece (`junction_piece`) is,
//! as tiles of the patch the junction lies in, stronger than anything under them. The arms'
//! ground stays, and is cut round the piece as it is cut round a road.
//!
//! Heights: every corner of the piece is on the roads' level there (`Surface::level_height`),
//! lifted as the arms' own end lines are (a kerb's top, a sidewalk, a verge), the lift eased from
//! the one arm's to the other's along each strip; the corners on an end line are the arm's own.
//!
//! Pictures: each arm's part of the road surface carries on the arm's own picture, as large as
//! the arm has it and turned over the road's edge where it lies beside the road; the middle shows
//! the surface most of the arms have at their end lines (tarmac, gravel, mud or snow, as a car
//! feels it) and, of that surface, the picture most of those arms have (`middle_arm`). The parts of the arms of
//! another picture show the middle's over their own, none of it at their end line and all of it
//! where they reach the middle, so the pictures turn into one another. A strip beside the road
//! shows its arm's band's picture run along it; where the two arms of a corner have the band in
//! two pictures, the one more of the junction's arms have it in (`band_picture`) is laid over the
//! other's half of the strip in the same way, none at that arm's end line and all of it where
//! the halves meet.

use super::EditError;
use super::drawn_edges::Across;
use super::image::{Point, UNIT};
use super::junction_patch::{Input, Meeting, MeetingLeg, PieceTile, Tile, metres, tile_length};
use super::junction_piece::{self, Arm, ArmSide, Face, Lift, Piece, What};
use super::junction_spine::Spine;
use super::junction_strips::{
    MIDDLE_LINE, PICTURE_SPARE, Pictures, ShownFace, Shows, Strips, to_side,
};
use super::look::Look;
use super::new_stage::HEIGHT;
use super::road_line::{
    Band, DEFAULT_KERB_RADIUS, Laid, Mitre, Mouth, Prep, RoadSide, V2, dist, side_of, sub,
};
use super::road_rivals::Footprint;
use super::tie_corner::{Corner, CornerArm};
use std::cmp::Reverse;

/// How near its wanted place a cut of a road must be to be the arm's end line, in metres (a cut
/// is laid at the wanted place, or one this near is moved there or left where it must be).
const END_SNAP: f64 = 1.0;
/// How many cuts further out an arm's end line is tried at when the piece cannot be laid with it.
const MOST_TRIES: usize = 3;
/// How near a square corner along its road an arm's end line is left without a cut of its own, in
/// metres (the road's cuts there are the corner's).
const MITRE_CLEAR: f64 = 12.0;
/// How far past the most an arm reaches a leg's road is followed for its end line, in metres.
const SPINE_MARGIN: f64 = 20.0;
/// Two cuts of a road nearer than this along it, in metres, are one place.
const SAME_CUT: f64 = 1.0e-6;
/// The strength of the piece's tiles among tiles of one band.
const PRIORITY: i8 = 2;
/// How much longer along its picture than the picture, or wider across it, a face may be, as a
/// share of the picture, before it is laid in two.
const ASLANT: f64 = 0.05;
/// How far past a picture's edge a face may reach, as a share of the picture, and still lie in it.
const FIT: f64 = 1.0e-6;
/// A share of the way round a corner under this is none (where a strip's half has no length).
const HAIR_SHARE: f64 = 1.0e-6;

/// The faces of a road the middle of a junction is laid in place of: those of every band but the
/// ground whose cut is one of `cuts`.
#[derive(Clone, Debug)]
pub(super) struct Zone {
    pub road: usize,
    pub cuts: std::ops::Range<usize>,
}

/// The middle of a junction, ready to be laid with the patch it is in.
pub(super) struct Middle {
    pub zones: Vec<Zone>,
    pub tiles: Vec<Tile>,
    /// For a junction that has no middle: the road and the way along it of the place, and why
    /// none could be laid. Its roads are cut to one another as they lie (the stronger whole).
    pub plain: Option<(usize, f64, String)>,
}

/// The direction a leg leaves its junction in at the cut `cut` of its road.
fn outward(foot: &Footprint, leg: &MeetingLeg, cut: usize) -> V2 {
    let t = foot.ways[cut];
    if leg.forward { t } else { [-t[0], -t[1]] }
}

/// The side of a road's cross-section (0 the positive offsets) that lies clockwise of the
/// direction `way` (x towards z).
fn clockwise_side(foot: &Footprint, cut: usize, way: V2) -> usize {
    let positive = side_of(foot.ways[cut]);
    usize::from(positive[0] * way[1] - positive[1] * way[0] <= 0.0)
}

/// The radius of the corner between two legs that are neighbours round a junction: a square
/// corner of one road has its own; else the larger of the radii of the roads that start or end
/// there (a road that goes on through has none).
fn radius_between(
    preps: &[Prep],
    mitres: &[Vec<(Mitre, V2)>],
    a: &MeetingLeg,
    b: &MeetingLeg,
) -> f64 {
    if a.road == b.road
        && let Some((m, _)) = mitres[a.road]
            .iter()
            .find(|(m, _)| (m.way - a.way).abs() < 1.0)
    {
        return m.kerb;
    }
    let of = |leg: &MeetingLeg| -> f64 {
        let prep = &preps[leg.road];
        match leg.end {
            Some(end) => prep.mouth[end].unwrap_or(f64::from(DEFAULT_KERB_RADIUS) / 1000.0),
            None if leg.goes_on => 0.0,
            None => prep.mouth[0].unwrap_or(0.0),
        }
    };
    of(a).max(of(b))
}

/// How far out from the meeting the way a leg leaves in is taken, in metres.
const LEAVING_STEP: f64 = 1.0e-6;

/// The way a leg leaves its meeting in: at a square corner on the meeting the road's way there
/// halves the corner, and the leg runs along its own side of it.
pub(super) fn leaving(prep: &Prep, leg: &MeetingLeg) -> V2 {
    let sign = if leg.forward { 1.0 } else { -1.0 };
    let t = prep.centre.tangent(leg.way + sign * LEAVING_STEP);
    [t[0] * sign, t[1] * sign]
}

/// The road of a leg as it runs out from the place the roads meet: 0 at the place, along the road
/// away from it, the positive offsets on the side clockwise of the way out; straight on behind the
/// place in the way the leg leaves in there, and past the road's last cut on its way there.
fn leg_spine(prep: &Prep, foot: &Footprint, leg: &MeetingLeg) -> Result<Spine, EditError> {
    let sign = if leg.forward { 1.0 } else { -1.0 };
    let outward = |t: V2| [t[0] * sign, t[1] * sign];
    let clockwise = |t: V2| [t[1], -t[0]];
    let leaving = leaving(prep, leg);
    let mut places = vec![(0.0, prep.centre.at(leg.way), clockwise(leaving))];
    let mut cuts: Vec<usize> = (0..foot.along.len())
        .filter(|&i| (foot.along[i] - leg.way) * sign > 0.0)
        .filter(|&i| (foot.along[i] - leg.way).abs() <= junction_piece::MOST_REACH + SPINE_MARGIN)
        .collect();
    if !leg.forward {
        cuts.reverse();
    }
    // (Past the last cut followed, the road runs on in its way there.)
    let tail = cuts.last().map_or(leaving, |&i| outward(foot.ways[i]));
    for i in cuts {
        let out = outward(foot.ways[i]);
        places.push((
            (foot.along[i] - leg.way) * sign,
            foot.places[i],
            clockwise(out),
        ));
    }
    let at = prep.centre.at(leg.way);
    Spine::new(places, leaving, tail).ok_or_else(|| {
        EditError::new(format!(
            "{}: the way the road runs where it meets another at x {:.0} m, z {:.0} m cannot be told",
            prep.label, at[0], at[1]
        ))
    })
}

/// The way along its road each leg of each junction is to end at (by meeting, by leg): far enough
/// from the place the roads meet for the junction's middle, no further than its road runs and
/// no further than the next junction on the road leaves it (the two share the road between them
/// by what each needs).
pub(super) fn end_ways(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Result<Vec<Vec<f64>>, EditError> {
    let mut out: Vec<Vec<f64>> = meetings
        .iter()
        .map(|meeting| -> Result<Vec<f64>, EditError> {
            let legs = &meeting.legs;
            let n = legs.len();
            let mut half = Vec::with_capacity(n);
            let mut outer = Vec::with_capacity(n);
            let mut walks = Vec::with_capacity(n);
            for leg in legs {
                let foot = &feet[leg.road];
                let cut = foot
                    .along
                    .partition_point(|&w| w < leg.way)
                    .min(foot.along.len() - 1);
                let first = clockwise_side(foot, cut, outward(foot, leg, cut));
                let cross = &foot.cross[cut];
                half.push([cross.half; 2]);
                outer.push([foot.inner[cut][first], foot.inner[cut][1 - first]]);
                walks.push([cross.sides[first].present, cross.sides[1 - first].present]);
            }
            let radii: Vec<f64> = (0..n)
                .map(|k| radius_between(preps, mitres, &legs[k], &legs[(k + 1) % n]))
                .collect();
            let spines = legs
                .iter()
                .map(|leg| leg_spine(&preps[leg.road], &feet[leg.road], leg))
                .collect::<Result<Vec<Spine>, EditError>>()?;
            let reach = junction_piece::reaches(&spines, &half, &outer, &walks, &radii);
            Ok(legs
                .iter()
                .zip(reach)
                .map(|(leg, reach)| {
                    let along = &feet[leg.road].along;
                    let (first, last) = (along[0], along[along.len() - 1]);
                    if leg.forward {
                        (leg.way + reach).min(last)
                    } else {
                        (leg.way - reach).max(first)
                    }
                })
                .collect())
        })
        .collect::<Result<_, EditError>>()?;
    // Two junctions on one road whose legs towards one another would pass each other end at one
    // place between them.
    let mut ends: Vec<(usize, f64, bool, usize, usize)> = Vec::new();
    for (m, meeting) in meetings.iter().enumerate() {
        for (l, leg) in meeting.legs.iter().enumerate() {
            ends.push((leg.road, leg.way, leg.forward, m, l));
        }
    }
    for &(road, way, forward, m, l) in &ends {
        if !forward {
            continue;
        }
        let next = ends
            .iter()
            .filter(|e| e.0 == road && !e.2 && e.1 > way + 1.0e-6 && e.3 != m)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some(&(_, other, _, om, ol)) = next
            && out[m][l] > out[om][ol]
        {
            // (Each has of the road between them the share of what it wanted.)
            let (mine, theirs) = (out[m][l] - way, other - out[om][ol]);
            let between = way + (other - way) * mine / (mine + theirs);
            out[m][l] = between;
            out[om][ol] = between;
        }
    }
    Ok(out)
}

/// The ways along each road where it is cut for the end lines of its junctions' arms, as
/// (road, way).
pub(super) fn end_cuts(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Result<Vec<(usize, f64)>, EditError> {
    let ways = end_ways(preps, feet, meetings, mitres)?;
    let mut out = Vec::new();
    for (meeting, ways) in meetings.iter().zip(ways) {
        for (leg, way) in meeting.legs.iter().zip(ways) {
            let by_mitre = mitres[leg.road]
                .iter()
                .any(|(m, _)| (m.way - way).abs() < MITRE_CLEAR);
            if !by_mitre {
                out.push((leg.road, way));
            }
        }
    }
    Ok(out)
}

/// The stretches of each road that its junctions' middles take, each with the sides of the road
/// it opens on: what the lines tied to the road are cut at, on those sides.
///
/// A road that ends at the place, or turns at a square corner of its own, opens on both sides. A road
/// that goes on through the place opens on the side each other road leaves on, by the driver's
/// hand (`RoadSide::of_offset` of the other road's way out against this road's way); a road that
/// leaves dead ahead or behind is on neither hand and opens both.
pub(super) fn mouths(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Result<Vec<Vec<Mouth>>, EditError> {
    let ways = end_ways(preps, feet, meetings, mitres)?;
    let mut out: Vec<Vec<Mouth>> = vec![Vec::new(); preps.len()];
    // The way a leg leaves the place, on the plan.
    let out_of = |leg: &MeetingLeg| -> V2 {
        let t = preps[leg.road].centre.tangent(leg.way);
        if leg.forward { t } else { [-t[0], -t[1]] }
    };
    for (meeting, ways) in meetings.iter().zip(ways) {
        for (leg, way) in meeting.legs.iter().zip(ways) {
            let (from, to) = (leg.way.min(way), leg.way.max(way));
            // (A square corner of one road has no other road at the place: nothing leaves there, so
            // neither side opens.)
            let alone = meeting.legs.iter().all(|o| o.road == leg.road);
            let open = if alone {
                [false, false]
            } else if leg.end.is_some() {
                [true, true]
            } else {
                let ahead = preps[leg.road].centre.tangent(leg.way);
                let across = side_of(ahead);
                let mut open = [false, false];
                for other in meeting.legs.iter().filter(|o| o.road != leg.road) {
                    let d = out_of(other);
                    let offset = d[0] * across[0] + d[1] * across[1];
                    if offset.abs() <= DEAD_AHEAD {
                        open = [true, true];
                    } else {
                        open[RoadSide::of_offset(offset).index()] = true;
                    }
                }
                open
            };
            let list = &mut out[leg.road];
            // (A road that goes on through has two legs at the place: one stretch.)
            match list.iter_mut().find(|m| m.from <= to && from <= m.to) {
                Some(m) => {
                    m.from = m.from.min(from);
                    m.to = m.to.max(to);
                    m.open = [m.open[0] || open[0], m.open[1] || open[1]];
                }
                None => list.push(Mouth { from, to, open }),
            }
        }
    }
    for list in &mut out {
        list.sort_by(|a, b| a.from.total_cmp(&b.from));
    }
    Ok(out)
}

/// The corners of each junction, by road: for each road, every corner beside it (`tie_corner`),
/// the corners between two arms that run on from one another left out (the edge runs straight
/// there). `ids` are the roads' line numbers.
pub(super) fn tie_corners(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
    ids: &[u32],
) -> Result<Vec<Vec<Corner>>, EditError> {
    let mut out: Vec<Vec<Corner>> = vec![Vec::new(); preps.len()];
    for (m, meeting) in meetings.iter().enumerate() {
        let legs = &meeting.legs;
        let n = legs.len();
        if n < 2 {
            continue;
        }
        let spines = legs
            .iter()
            .map(|leg| leg_spine(&preps[leg.road], &feet[leg.road], leg))
            .collect::<Result<Vec<Spine>, EditError>>()?;
        // Each leg's sides as the corners take them: the clockwise side's (towards the leg before
        // round the place), then the other's.
        let arm = |k: usize, side: usize| -> CornerArm {
            let leg = &legs[k];
            let foot = &feet[leg.road];
            let cut = foot
                .along
                .partition_point(|&w| w < leg.way)
                .min(foot.along.len() - 1);
            let first = clockwise_side(foot, cut, outward(foot, leg, cut));
            let at = if side == 0 { first } else { 1 - first };
            let cross = &foot.cross[cut];
            let walk = &cross.sides[at];
            CornerArm {
                road: ids[leg.road],
                side: if RoadSide::Right.cross_side() == at {
                    RoadSide::Right
                } else {
                    RoadSide::Left
                },
                meets: leg.way,
                outward: if leg.forward { 1.0 } else { -1.0 },
                spine: spines[k].clone(),
                sign: if side == 0 { 1.0 } else { -1.0 },
                edge: cross.half + if walk.present { walk.width } else { 0.0 },
                half: cross.half,
            }
        };
        for k in 0..n {
            let next = (k + 1) % n;
            let theta = match turn_between(spines[k].way(0.0), spines[next].way(0.0)) {
                t if t <= 0.0 => std::f64::consts::TAU,
                t => t,
            };
            if (theta - std::f64::consts::PI).abs() < junction_piece::STRAIGHT {
                continue;
            }
            let corner = Corner {
                place: (m, k),
                arms: [arm(k, 1), arm(next, 0)],
                radius: radius_between(preps, mitres, &legs[k], &legs[next]),
                convex: theta < std::f64::consts::PI,
            };
            out[legs[k].road].push(corner.clone());
            if legs[next].road != legs[k].road {
                out[legs[next].road].push(corner);
            }
        }
    }
    Ok(out)
}

/// The turn from the way `a` to the way `b`, anticlockwise on the plan, 0 to a whole turn.
fn turn_between(a: V2, b: V2) -> f64 {
    let angle = crate::math::portable::atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
    if angle < 0.0 {
        angle + std::f64::consts::TAU
    } else {
        angle
    }
}

/// How far to a side (the sine of the angle) a road that meets another must leave it to be on
/// that side of it; nearer dead ahead or behind it is on neither.
const DEAD_AHEAD: f64 = 1.0e-3;

/// A face of an arm's row at its end line that the piece's faces take their look from.
#[derive(Clone, Copy)]
struct Model {
    face: usize,
    look: Look,
    /// The face's corners on the plan, in metres.
    at: [V2; 4],
    /// The opacity of the picture over the face's own at its two corners on the end line: the one
    /// nearer the road's middle, then the other.
    opacity: [u8; 2],
    /// Whether the end line is the face's far end along the road (its corners 1 and 3; else 0
    /// and 2), and whether the corner nearer the road's middle is the first of the two.
    far: bool,
    inner_first: bool,
}

impl Model {
    /// Where the place `p` is along the face's picture (from its corners 0 and 2 to its corners 1
    /// and 3, the way the road runs), in tiles of `nominal` metres.
    fn along(&self, p: V2, nominal: f64) -> f64 {
        let t = sub(self.at[1], self.at[0]);
        let length = (t[0] * t[0] + t[1] * t[1]).sqrt().max(1.0e-9);
        let g = sub(p, self.at[0]);
        (g[0] * t[0] + g[1] * t[1]) / length / nominal
    }

    /// Where a place `from_end` metres into the junction from the end line of an arm that leaves in
    /// `way` is along the face's picture.
    fn along_from_end(&self, from_end: f64, way: V2, nominal: f64) -> f64 {
        let start = if self.far { 1.0 } else { 0.0 };
        let t = sub(self.at[1], self.at[0]);
        let inward = if t[0] * way[0] + t[1] * way[1] < 0.0 {
            1.0
        } else {
            -1.0
        };
        start + inward * from_end / nominal
    }

    /// Where the place `p` is across the face's picture (from its corner 0 to its corner 2).
    fn across(&self, p: V2) -> f64 {
        let s = sub(self.at[2], self.at[0]);
        let g = sub(p, self.at[0]);
        (g[0] * s[0] + g[1] * s[1]) / (s[0] * s[0] + s[1] * s[1]).max(1.0e-12)
    }
}

/// How an arm's road stands when arms tie for the picture of their junction's middle, the
/// strongest the greatest: the road the place is told runs through (the maker's choice there),
/// then the main road, then the wider road, then the road that goes on through the junction (the
/// first in the claim order there), then the lower line number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Precedence {
    /// Whether the place is told the arm's road runs through it.
    pub told: bool,
    pub main: bool,
    /// The road's width at the arm's end line, in millimetres.
    pub width: i64,
    /// Whether the arm is of the road that goes on through the junction.
    pub through: bool,
    pub line: Reverse<u32>,
}

/// An arm's road picture, for the choice of the picture its junction's middle shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ArmPicture {
    /// The texture of the arm's road surface at its end line.
    pub entry: u16,
    /// The textures of the road's look there: the section's picture and those its run takes in
    /// turn (`entry` among them). Two arms show the same picture when one's look has the other's
    /// texture: the pieces of one run are one picture, however the run falls at each end line.
    pub look: Vec<u16>,
    /// The surface a car feels on `entry` (0 tarmac, 1 gravel, 2 mud, 3 snow: of a texture with
    /// quarters of several, the one most are of); none where the texture's record is not known
    /// or is on no road surface, and the arms with none count as one surface.
    pub surface: Option<usize>,
    pub precedence: Precedence,
}

impl ArmPicture {
    /// Whether the arm's road shows the picture `texture`.
    pub fn shows(&self, texture: u16) -> bool {
        self.look.contains(&texture)
    }
}

/// The arm whose picture the middle of a junction shows. First the surface: the one most of its
/// arms have at their end lines, of surfaces as many arms have the one a stronger road has
/// (`Precedence`). Then, among the arms of that surface, the picture most of them show; of
/// pictures as many show, the one a stronger road shows; of arms with such a picture, the
/// stronger road's, else the first round the junction (one road's two arms; the pieces of one
/// run). `None` for no arms.
pub(super) fn middle_arm(arms: &[ArmPicture]) -> Option<usize> {
    (0..arms.len()).max_by_key(|&a| {
        let alike = arms.iter().filter(|b| b.surface == arms[a].surface);
        let surface_votes = alike.clone().count();
        let surface_strongest = alike.clone().map(|b| b.precedence).max();
        let showing = alike.filter(|b| b.shows(arms[a].entry));
        let votes = showing.clone().count();
        let strongest = showing.map(|b| b.precedence).max();
        (
            surface_votes,
            surface_strongest,
            votes,
            strongest,
            arms[a].precedence,
            Reverse(a),
        )
    })
}

/// Of two pictures `a` and `b` of one band beside the road at the two arms of a corner, the one
/// the band turns into round the corner: the one more of the junction's arms have in that band
/// (`held`: each arm's textures of the band, on either side, with its road's precedence), else
/// the one a stronger road has, else `a`.
pub(super) fn band_picture(held: &[(Vec<u16>, Precedence)], a: u16, b: u16) -> u16 {
    let weight = |t: u16| {
        let holders = held.iter().filter(|(textures, _)| textures.contains(&t));
        (holders.clone().count(), holders.map(|h| h.1).max())
    };
    if weight(b) > weight(a) { b } else { a }
}

/// An arm at its end line.
struct End {
    road: usize,
    way: V2,
    /// The arm's road picture and standing, for the middle's picture.
    picture: ArmPicture,
    zone: Zone,
    sides: [ArmSide; 2],
    /// The heights above the flat ground of the corners of `sides`, as laid.
    heights: [Vec<f64>; 2],
    /// The faces of the bands of `sides`.
    models: [Vec<Model>; 2],
    surface: Model,
    /// The edges drawn in the road's picture, and the road's width at the end line in metres.
    edges: Across,
    width: f64,
    /// The usual length of the road's tiles.
    nominal: f64,
    /// The road as laid from the end line into the junction and on through it: how far in each of
    /// its cuts is (along the road's middle), its middle there and the direction across it, along
    /// the cut, towards the arm's clockwise side.
    spine: Spine,
    /// How far in along `spine` the place the roads meet is.
    meets: f64,
}

impl End {
    /// Where the place `depth` in along the arm's road and `out` across it is in the road's
    /// picture, as the picture runs on from the arm's end line (which may lie aslant) between the
    /// road's edges.
    fn unrolled(&self, depth: f64, out: f64) -> (f64, f64) {
        let [first, second] = [0, 1].map(|side| self.spine.locate(self.sides[side].points[0]));
        let share = (out - first.1) / (second.1 - first.1);
        let from_end = depth - (first.0 + (second.0 - first.0) * share.clamp(0.0, 1.0));
        let model = &self.surface;
        let across = if model.across(self.sides[0].points[0]) < MIDDLE_LINE {
            share
        } else {
            1.0 - share
        };
        let along = model.along_from_end(from_end, self.way, self.nominal);
        (along, across)
    }
}

/// The arm of `leg` with its end line at the cut nearest `wanted`, or `further` cuts beyond it, its
/// road followed into the junction as far as `through` metres past the place the roads meet.
fn end_of(
    input: &Input,
    leg: &MeetingLeg,
    wanted: f64,
    further: usize,
    through: f64,
) -> Result<End, EditError> {
    let (laid, foot): (&Laid, &Footprint) = (&input.laid[leg.road], &input.feet[leg.road]);
    let along = &laid.along;
    let last = along.len() - 1;
    let label = &input.preps[leg.road].label;
    // The cut: the one nearest the wanted place when it is near enough, else the first beyond.
    let nearest = (0..=last)
        .min_by(|&a, &b| {
            (along[a] - wanted)
                .abs()
                .total_cmp(&(along[b] - wanted).abs())
        })
        .unwrap_or(0);
    let mut cut = if (along[nearest] - wanted).abs() <= END_SNAP {
        nearest
    } else if leg.forward {
        along.partition_point(|&w| w < wanted).min(last)
    } else {
        along.partition_point(|&w| w <= wanted).saturating_sub(1)
    };
    // (Of two cuts at one place the outer is the end line; then the cuts further out.)
    let outer_of = |mut cut: usize| {
        if leg.forward {
            while cut < last && along[cut + 1] - along[cut] < 1.0e-6 {
                cut += 1;
            }
        } else {
            while cut > 0 && along[cut] - along[cut - 1] < 1.0e-6 {
                cut -= 1;
            }
        }
        cut
    };
    cut = outer_of(cut);
    for _ in 0..further {
        cut = outer_of(if leg.forward {
            (cut + 1).min(last)
        } else {
            cut.saturating_sub(1)
        });
    }
    // The cut whose row the place the roads meet lies in.
    let meets = along
        .partition_point(|&w| w <= leg.way)
        .saturating_sub(1)
        .min(last);
    let zone = Zone {
        road: leg.road,
        cuts: if leg.forward {
            let from = if leg.end == Some(0) { 0 } else { meets };
            from..cut.max(from)
        } else {
            let to = if leg.end == Some(1) {
                last + 1
            } else {
                meets + 1
            };
            cut.min(to)..to
        },
    };
    let way = outward(foot, leg, cut);
    let middle = foot.places[cut];
    // The row the arm's faces at the end line are taken from: the one beyond the end line, or,
    // where the road has none there, the last of the junction's own.
    let has_row =
        |row: usize| row < last && laid.face_cut.contains(&row) && along[row + 1] > along[row];
    let beyond = if leg.forward {
        Some(cut)
    } else {
        cut.checked_sub(1)
    };
    let within = if leg.forward {
        cut.checked_sub(1)
    } else {
        Some(cut)
    };
    let row = beyond
        .filter(|&r| has_row(r))
        .or(within.filter(|&r| has_row(r)))
        .ok_or_else(|| {
            EditError::new(format!(
                "{label}: the road has no faces where it meets another at x {:.0} m, z {:.0} m",
                middle[0], middle[1]
            ))
        })?;
    let clockwise = [way[1], -way[0]];
    // Each face of the row: its two corners on the end line, the nearer the road's middle first.
    let model = |f: usize| -> (Model, [u32; 2]) {
        let face = &laid.faces[f];
        let at = face.corners.map(|c| metres(laid.points[c as usize]));
        let off = |k: usize| {
            let g = sub(at[k], middle);
            (g[0] * way[0] + g[1] * way[1]).abs()
        };
        let far = off(1) + off(3) < off(0) + off(2);
        let pair = if far { [1, 3] } else { [0, 2] };
        let out = |k: usize| {
            let g = sub(at[k], middle);
            (g[0] * clockwise[0] + g[1] * clockwise[1]).abs()
        };
        let inner_first = out(pair[0]) <= out(pair[1]);
        let (near, other) = if inner_first {
            (pair[0], pair[1])
        } else {
            (pair[1], pair[0])
        };
        (
            Model {
                face: f,
                look: face.look,
                at,
                opacity: [face.opacity[near], face.opacity[other]],
                far,
                inner_first,
            },
            [face.corners[near], face.corners[other]],
        )
    };
    let row_faces: Vec<usize> = (0..laid.faces.len())
        .filter(|&f| laid.face_cut[f] == row)
        .collect();
    let missing = || {
        EditError::new(format!(
            "{label}: the road's faces at x {:.0} m, z {:.0} m are not laid as a junction needs them",
            middle[0], middle[1]
        ))
    };
    let road_face = row_faces
        .iter()
        .copied()
        .find(|&f| laid.faces[f].band == Band::Road)
        .ok_or_else(missing)?;
    let (surface, edge) = model(road_face);
    // The arm leaves along its own faces at the end line (a hair off the road's direction at
    // the cut, which the faces between two cuts do not follow), so that its edges in the piece
    // run on from the edges it has outside it.
    let way = {
        let along = |a: usize, b: usize| {
            let t = sub(surface.at[b], surface.at[a]);
            let length = dist(surface.at[a], surface.at[b]).max(1.0e-9);
            [t[0] / length, t[1] / length]
        };
        let (near, far) = (along(0, 1), along(2, 3));
        let mean = [near[0] + far[0], near[1] + far[1]];
        let length = (mean[0] * mean[0] + mean[1] * mean[1]).sqrt();
        let turned = mean[0] * way[0] + mean[1] * way[1] < 0.0;
        if length < 1.0e-9 {
            way
        } else if turned {
            [-mean[0] / length, -mean[1] / length]
        } else {
            [mean[0] / length, mean[1] / length]
        }
    };
    let clockwise = [way[1], -way[0]];
    let side_of_corner = |c: u32| {
        let g = sub(metres(laid.points[c as usize]), middle);
        g[0] * clockwise[0] + g[1] * clockwise[1] > 0.0
    };
    let height =
        |c: u32| f64::from(laid.points[c as usize][1]) / f64::from(UNIT) - f64::from(HEIGHT);
    let mut sides = [0, 1].map(|_| ArmSide {
        points: Vec::new(),
        bands: Vec::new(),
    });
    let mut heights: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    let mut models: [Vec<Model>; 2] = [Vec::new(), Vec::new()];
    for side in 0..2 {
        // (Side 0 lies clockwise of the arm's direction.)
        let start = *edge
            .iter()
            .find(|&&c| side_of_corner(c) == (side == 0))
            .ok_or_else(missing)?;
        sides[side].points.push(metres(laid.points[start as usize]));
        heights[side].push(height(start));
        let mut at = start;
        for band in [Band::Kerb, Band::Sidewalk, Band::Verge] {
            let found = row_faces.iter().copied().find_map(|f| {
                let (m, pair) = model(f);
                (laid.faces[f].band == band && pair[0] == at).then_some((m, pair[1]))
            });
            if let Some((m, outer)) = found {
                // (A band of no width is none.)
                if dist(
                    metres(laid.points[outer as usize]),
                    metres(laid.points[at as usize]),
                ) < 1.0e-4
                {
                    continue;
                }
                sides[side].points.push(metres(laid.points[outer as usize]));
                sides[side].bands.push(band);
                heights[side].push(height(outer));
                models[side].push(m);
                at = outer;
            }
        }
    }
    // The road's cuts from the end line inwards, through the place the roads meet and on as far as
    // `through` past it and one more (a square corner is the last: the leg runs straight to it).
    let edges_at = |at: usize| -> Option<[V2; 2]> {
        let after = laid
            .road_face
            .get(at)
            .copied()
            .flatten()
            .map(|f| (f, [0, 2]));
        let before = || {
            let f = laid.road_face.get(at.checked_sub(1)?).copied().flatten()?;
            Some((f, [1, 3]))
        };
        let (f, pair) = after.or_else(before)?;
        Some(pair.map(|c| metres(laid.points[laid.faces[f].corners[c] as usize])))
    };
    let mut run: Vec<(f64, V2, V2)> = Vec::new();
    // How far in each cut of `run` is along the road, as a way along it.
    let mut ways: Vec<f64> = Vec::new();
    let mut at = cut;
    loop {
        let corner = at != cut
            && input.mitres[leg.road]
                .iter()
                .any(|(m, _)| (m.way - along[at]).abs() < SAME_CUT);
        if let Some([a, b]) = edges_at(at).filter(|_| !corner) {
            let middle = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
            let width = dist(a, b).max(1.0e-9);
            let mut across = [(b[0] - a[0]) / width, (b[1] - a[1]) / width];
            if across[0] * clockwise[0] + across[1] * clockwise[1] < 0.0 {
                across = [-across[0], -across[1]];
            }
            match run.last() {
                None => {
                    run.push((0.0, middle, across));
                    ways.push(along[at]);
                }
                Some(&(depth, last, _)) if dist(last, middle) > SAME_CUT => {
                    run.push((depth + dist(last, middle), middle, across));
                    ways.push(along[at]);
                }
                Some(_) => {}
            }
        }
        let past = if leg.forward {
            along[at] < leg.way - through
        } else {
            along[at] > leg.way + through
        };
        let next = if leg.forward {
            at.checked_sub(1)
        } else {
            (at < last).then_some(at + 1)
        };
        match next {
            Some(next) if !past && !corner => at = next,
            _ => break,
        }
    }
    // How far in the place the roads meet is: between the cuts either side of it, as far as it is
    // between them along the road.
    let meets = (1..ways.len())
        .find(|&i| (ways[i] - leg.way) * (ways[i - 1] - leg.way) <= 0.0)
        .map_or_else(
            || run.last().map_or(0.0, |r| r.0),
            |i| {
                let span = ways[i] - ways[i - 1];
                let t = if span.abs() < SAME_CUT {
                    0.0
                } else {
                    (leg.way - ways[i - 1]) / span
                };
                run[i - 1].0 + (run[i].0 - run[i - 1].0) * t
            },
        );
    let inward = [-way[0], -way[1]];
    // (Past its last cut the road runs on as it ran to it.)
    let tail = run
        .windows(2)
        .rev()
        .map(|w| sub(w[1].1, w[0].1))
        .find(|&t| dist([0.0, 0.0], t) > SAME_CUT)
        .unwrap_or(inward);
    let spine = Spine::new(run, inward, tail).ok_or_else(missing)?;
    let prep = &input.preps[leg.road];
    let cross = prep.sections.at(
        (along[row] + along[row + 1]) / 2.0,
        (along[row] + along[row + 1]) / 2.0,
    );
    let mut look = vec![surface.look.texture, cross.road.texture];
    look.extend_from_slice(cross.run.more());
    let width = dist(sides[0].points[0], sides[1].points[0]);
    // (The picture's side 0 is on the driver's left where its corners 0 and 2 run from the
    // positive offsets to the negative.)
    let left_first = {
        let across = sub(surface.at[2], surface.at[0]);
        let left = side_of(foot.ways[cut]);
        across[0] * left[0] + across[1] * left[1] < 0.0
    };
    let picture = ArmPicture {
        entry: surface.look.texture,
        look,
        surface: input.pictures.surface(surface.look.texture),
        precedence: Precedence {
            told: leg.told,
            main: prep.road.main,
            width: (width * 1000.0).round() as i64,
            through: leg.goes_on,
            line: Reverse(prep.id),
        },
    };
    Ok(End {
        road: leg.road,
        way,
        picture,
        spine,
        meets,
        zone,
        sides,
        heights,
        models,
        surface,
        edges: Across::new(cross.drawn_edges, left_first),
        width,
        nominal: tile_length(along),
    })
}

/// The places of a face's four corners in a picture (along it, then across), fitted into one copy
/// of it, which a face shows a part of and no more.
///
/// Along, the face begins where it lies in the picture when the whole of it fits from there, else
/// at the picture's start; a face longer than the picture shows the whole of it, and one that goes
/// past an end of the picture by no more than `spare` is as good as within it. Across, a face
/// beyond the picture's edge shows the picture turned over that edge; one that lies over an edge
/// shows as wide a part as it is, up to that edge, and one wider than the picture the whole of it.
fn fitted(places: [(f64, f64); 4], spare: f64) -> [(f64, f64); 4] {
    let span = |of: fn(&(f64, f64)) -> f64| {
        (
            places.iter().map(of).fold(f64::INFINITY, f64::min),
            places.iter().map(of).fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let (least, most) = span(|p| p.0);
    let mut from = least.floor();
    if most - from > 1.0 + FIT {
        // (One that goes a little past an end of the picture is as good as within it.)
        from = if least > from + 1.0 - spare {
            from + 1.0
        } else if most <= from + 1.0 + spare {
            from
        } else {
            least
        };
    }
    let drawn_out = (most - least).max(1.0);
    let (low, high) = span(|p| p.1);
    let wide = high - low;
    let one_copy = (low + FIT).floor() == (high - FIT).floor() || wide < 2.0 * FIT;
    places.map(|(along, across)| {
        let across = if one_copy {
            let turn = across.rem_euclid(2.0);
            if turn > 1.0 { 2.0 - turn } else { turn }
        } else if wide >= 1.0 {
            (across - low) / wide
        } else {
            (low - low.floor()).min(1.0 - wide) + (across - low)
        };
        (
            ((along - from) / drawn_out).clamp(0.0, 1.0),
            across.clamp(0.0, 1.0),
        )
    })
}

/// The tiles of the piece `piece` laid between `ends`.
fn tiles_of(input: &Input, ends: &[End], piece: &Piece) -> Vec<Tile> {
    let n = ends.len();
    // The arm whose picture the middle shows; the parts of the arms whose roads show another
    // turn into it.
    let pictures: Vec<ArmPicture> = ends.iter().map(|e| e.picture.clone()).collect();
    let strong = middle_arm(&pictures).unwrap_or(0);
    let drawn = ends.iter().any(|e| !e.edges.is_none());
    // Where a place is in an arm's road's picture. On the arm's own part of the piece the arm's
    // road is unrolled straight on from its end line, so the picture runs along the road as it
    // bends; the middle, and a picture laid over another arm's part, run straight on from the end
    // line (a place far across a bending road has no one place along it).
    let in_picture = |k: usize, p: V2, own: bool| {
        let end = &ends[k];
        if !own {
            return (end.surface.along(p, end.nominal), end.surface.across(p));
        }
        let (depth, out) = end.spine.locate(p);
        if drawn {
            return end.unrolled(depth, out);
        }
        let origin = end.spine.at(0.0, 0.0);
        let straight = [
            origin[0] - end.way[0] * depth + end.way[1] * out,
            origin[1] - end.way[1] * depth - end.way[0] * out,
        ];
        let model = &end.surface;
        (model.along(straight, end.nominal), model.across(straight))
    };
    let spare = if drawn { PICTURE_SPARE } else { 0.0 };
    let fit = |places: [(f64, f64); 4]| fitted(places, spare);
    // Whether the middle's picture is laid over the part of an arm: its road shows another, with
    // none over it.
    let turns_into_middle = |arm: usize| {
        ends[arm].surface.look.second_texture == 0
            && !ends[arm].picture.shows(ends[strong].surface.look.texture)
    };
    // An arm that turns into the middle's picture shows that alone at the mouth: it is laid by the
    // edges drawn in that one, where it has any.
    let laid_by = |arm: Option<usize>| match arm {
        Some(arm) if !ends[strong].edges.is_none() && turns_into_middle(arm) => ends[strong].edges,
        Some(arm) => ends[arm].edges,
        None => ends[strong].edges,
    };
    // The middle shows its road's picture straight on from that road's end line; one with drawn
    // edges follows the road, as the edge does where no road leaves on that side.
    let bends = !ends[strong].edges.is_none();
    let strips = if drawn {
        let end_lines: Vec<[V2; 2]> = ends
            .iter()
            .map(|e| [e.sides[0].points[0], e.sides[1].points[0]])
            .collect();
        Strips::new(
            piece,
            &end_lines,
            &Pictures {
                edges: &laid_by,
                place: &|arm, p| in_picture(arm.unwrap_or(strong), p, arm.is_some() || bends),
                width: &|arm| ends[arm].width,
            },
        )
    } else {
        Strips::none(piece)
    };
    let piece = &strips.piece;
    let level = |p: V2| input.surface.level_height(p);
    // How far above the road's edge each line of each sector's strips lies at its two arms' end
    // lines: a kerb's top and a sidewalk as the arm has them; a verge as high as what it lies
    // beside (the roads' faces round a junction are laid so, whatever the land does to a verge
    // further out).
    let above_edge = |k: usize, second: bool| -> Vec<f64> {
        let (arm, side) = if second { ((k + 1) % n, 0) } else { (k, 1) };
        let heights = &ends[arm].heights[side];
        let mut out = vec![0.0];
        for &band in &piece.bands[k] {
            let last = out[out.len() - 1];
            let own = ends[arm].sides[side].bands.iter().position(|&b| b == band);
            out.push(match own {
                Some(i) => heights[i + 1] - heights[0],
                _ => last,
            });
        }
        out
    };
    let above: Vec<[Vec<f64>; 2]> = (0..n)
        .map(|k| [above_edge(k, false), above_edge(k, true)])
        .collect();
    // The road's surface and its edges are on the roads' level; a corner of a band stands as far
    // above the edge beside it as the arms have its line above their edges, so the bands keep
    // the roads' cross-section whatever the level does under them.
    let up = |i: usize| -> f64 {
        match piece.lifts[i] {
            Some(Lift {
                sector,
                line,
                share,
                beside: Some(edge),
            }) => {
                let [first, second] = [above[sector][0][line], above[sector][1][line]];
                level(piece.points[edge]) + first + (second - first) * share
            }
            _ => level(piece.points[i]),
        }
    };
    let ups: Vec<f64> = (0..piece.points.len()).map(up).collect();
    let point = |i: usize| -> Point {
        let p = piece.points[i];
        [
            (p[0] * f64::from(UNIT)).round() as i32,
            ((f64::from(HEIGHT) + ups[i]) * f64::from(UNIT)).round() as i32,
            (p[1] * f64::from(UNIT)).round() as i32,
        ]
    };
    // Where a corner of a face of arm `k`'s part is in a picture with the drawn edges `edges` that
    // runs along the arm's road.
    let along_arm = |k: usize, (face, shows): &ShownFace, c: junction_piece::At, edges: &Across| {
        let end = &ends[k];
        let place = |point: usize| in_picture(k, piece.points[point], true);
        let (along, across) = place(c.point);
        let corner = match shows {
            Shows::Road if drawn => return (along, to_side(across)),
            Shows::Road => return (along, across),
            Shows::Open => return (along, edges.inside(across)),
            &Shows::Edge(corner) => corner,
        };
        let side = usize::from(place(corner).1 > MIDDLE_LINE);
        let across = strips.edge_across((k, side, corner), c.point, edges, &|point| place(point).1);
        if matches!(face.what, What::Road { beside: false, .. }) {
            return (along, across);
        }
        // Along the kerb: as far as its share of the way from the end line to the corner point.
        let (deep, out) = end.spine.locate(piece.points[corner]);
        let from = end
            .spine
            .locate(end.sides[usize::from(out < 0.0)].points[0])
            .0;
        (end.unrolled(from + (deep - from) * c.fade, out).0, across)
    };
    let in_own = |shown: &ShownFace, c: junction_piece::At| match shown.0.what {
        What::Road { arm, .. } => along_arm(arm, shown, c, &ends[arm].edges),
        _ => {
            let (along, across) = in_picture(strong, piece.points[c.point], bends);
            match shown.1 {
                Shows::Open => (along, ends[strong].edges.inside(across)),
                _ if drawn => (along, to_side(across)),
                _ => (along, across),
            }
        }
    };
    // A four-cornered face of the road that is longer along its picture than the picture is, or
    // wider across it (one that lies aslant, or where a road steps aside), is laid as two
    // triangles, each of which is not, where its two middle corners that way lie across it from
    // one another.
    let mut faces: Vec<ShownFace> = Vec::with_capacity(piece.faces.len());
    for shown in piece
        .faces
        .iter()
        .copied()
        .zip(strips.shows.iter().copied())
    {
        let (face, shows) = shown;
        if matches!(face.what, What::Strip { .. }) {
            faces.push(shown);
            continue;
        }
        let places = face.at.map(|c| in_own(&shown, c));
        let halves = [places.map(|p| p.0), places.map(|p| p.1)]
            .into_iter()
            .find_map(|at| {
                let mut order = [0, 1, 2, 3];
                order.sort_by(|&a, &b| at[a].total_cmp(&at[b]));
                if at[order[3]] - at[order[0]] <= 1.0 + ASLANT {
                    return None;
                }
                match (order[1].min(order[2]), order[1].max(order[2])) {
                    (0, 3) => Some([[0, 1, 3, 3], [0, 3, 2, 2]]),
                    (1, 2) => Some([[0, 1, 2, 2], [1, 3, 2, 2]]),
                    _ => None,
                }
            })
            .filter(|_| !face.is_triangle());
        match halves {
            Some(halves) => faces.extend(halves.map(|half| {
                let at = half.map(|k| face.at[k]);
                (Face { at, ..face }, shows)
            })),
            None => faces.push(shown),
        }
    }
    // The arm and its side each half of a corner's strips is of: the corner's first arm's side
    // after it, or its second arm's side before it.
    let strip_arm = |sector: usize, second: bool| {
        if second {
            ((sector + 1) % n, 0)
        } else {
            (sector, 1)
        }
    };
    let band_model = |arm: usize, side: usize, band: Band| -> Option<&Model> {
        let i = ends[arm].sides[side]
            .bands
            .iter()
            .position(|&b| b == band)?;
        Some(&ends[arm].models[side][i])
    };
    // Where a place of a strip is in an arm's picture of its band: along it from the arm's end
    // line (`from_end` metres) into the junction, across it from the band's line nearer the road.
    let strip_place = |arm: usize, model: &Model, from_end: f64, c: junction_piece::At| {
        let end = &ends[arm];
        let near = if model.inner_first { 0.0 } else { 1.0 };
        (
            model.along_from_end(from_end, end.way, end.nominal),
            near + c.across * (1.0 - 2.0 * near),
        )
    };
    // Each arm's textures of a band, on either side, with its road's precedence.
    let held = |band: Band| -> Vec<(Vec<u16>, Precedence)> {
        ends.iter()
            .map(|e| {
                let textures = (0..2)
                    .filter_map(|side| {
                        let i = e.sides[side].bands.iter().position(|&b| b == band)?;
                        Some(e.models[side][i].look.texture)
                    })
                    .collect();
                (textures, e.picture.precedence)
            })
            .collect()
    };
    // Where the halves of a corner's strip of a band meet, as shares of the way from the corner's
    // first arm to its second: the furthest corner of the first half's faces, the nearest of the
    // second's.
    let halves_meet = |sector: usize, band: Band| -> (f64, f64) {
        let mut meet = (0.0_f64, 1.0_f64);
        for (face, _) in &faces {
            if let What::Strip {
                sector: k,
                band: b,
                second,
                ..
            } = face.what
                && k == sector
                && b == band
            {
                for c in &face.at {
                    if second {
                        meet.1 = meet.1.min(c.fade);
                    } else {
                        meet.0 = meet.0.max(c.fade);
                    }
                }
            }
        }
        meet
    };
    let mut tiles = Vec::with_capacity(faces.len());
    for shown in &faces {
        let Face { at, what } = &shown.0;
        let (road, model, band, look, opacity, own, over) = match *what {
            What::Road { .. } | What::Core => {
                let arm = match *what {
                    What::Road { arm, .. } => arm,
                    _ => strong,
                };
                let model = &ends[arm].surface;
                let own = fit(at.map(|c| in_own(shown, c)));
                let strong_look = ends[strong].surface.look;
                // The middle's picture over the part of an arm whose road shows another.
                let turns = !matches!(what, What::Core) && turns_into_middle(arm);
                if turns {
                    let mut turned = model.look.with_second(strong_look.texture);
                    if drawn {
                        // (A picture with drawn edges is laid along the road the way its own road
                        // lays it, however the picture under it lies on its page.)
                        turned.second_kind = strong_look.kind & 7;
                    }
                    (
                        ends[arm].road,
                        model,
                        Band::Road,
                        turned,
                        at.map(|c| (c.fade * 255.0).round() as u8),
                        own,
                        // (A picture with drawn edges runs along the arm it is laid over: run
                        // straight on from its own road it would show them across the arm.)
                        Some(fit(at.map(|c| {
                            if ends[strong].edges.is_none() {
                                in_picture(strong, piece.points[c.point], false)
                            } else {
                                along_arm(arm, shown, c, &ends[strong].edges)
                            }
                        }))),
                    )
                } else {
                    (
                        ends[arm].road,
                        model,
                        Band::Road,
                        model.look,
                        [model.opacity[0]; 4],
                        own,
                        None,
                    )
                }
            }
            What::Strip {
                sector,
                band,
                second,
                length,
            } => {
                // The arm whose half of the strip the face is in, and the other arm of the corner.
                let (arm, side) = strip_arm(sector, second);
                let (other, other_side) = strip_arm(sector, !second);
                let Some(model) = band_model(arm, side, band) else {
                    continue;
                };
                let end = &ends[arm];
                let from_end = |c: junction_piece::At, first: bool| {
                    if first { c.along } else { length - c.along }
                };
                let own = fit(at.map(|c| strip_place(arm, model, from_end(c, !second), c)));
                // The other arm's picture of the band over this half, where the band turns into
                // it round the corner.
                let turns_into = band_model(other, other_side, band).filter(|o| {
                    model.look.second_texture == 0
                        && o.look.texture != model.look.texture
                        && band_picture(&held(band), o.look.texture, model.look.texture)
                            == o.look.texture
                });
                match turns_into {
                    Some(o) => {
                        let (first_meets, second_meets) = halves_meet(sector, band);
                        let opacity = at.map(|c| {
                            let gone = if second {
                                (1.0 - c.fade) / (1.0 - second_meets).max(HAIR_SHARE)
                            } else {
                                c.fade / first_meets.max(HAIR_SHARE)
                            };
                            (gone.clamp(0.0, 1.0) * 255.0).round() as u8
                        });
                        let over = fit(at.map(|c| strip_place(other, o, from_end(c, second), c)));
                        (
                            end.road,
                            model,
                            band,
                            model.look.with_second(o.look.texture),
                            opacity,
                            own,
                            Some(over),
                        )
                    }
                    None => {
                        let opacity = at.map(|c| {
                            let (a, b) = (f64::from(model.opacity[0]), f64::from(model.opacity[1]));
                            (a + (b - a) * c.across).round() as u8
                        });
                        (end.road, model, band, model.look, opacity, own, None)
                    }
                }
            }
        };
        let pts = at.map(|c| point(c.point));
        tiles.push(Tile {
            road,
            face: model.face,
            corners: None,
            pts,
            proto: None,
            rows: None,
            fill: Vec::new(),
            cuts: Vec::new(),
            band,
            look,
            opacity,
            priority: PRIORITY,
            piece: Some(PieceTile {
                ups: at.map(|c| ups[c.point]),
                own,
                over,
                runs_on: drawn,
            }),
        });
    }
    tiles
}

/// The grade between two arms' edges at their end lines, as the height between them over their
/// distance, past which a band only one of them has ends before their corner.
const STEEP_CORNER: f64 = 0.1;

/// The least an arm runs from its end line before it turns into a corner where a drawn edge is to
/// leave it, in metres.
const TURN_ROOM: f64 = 1.0;

/// Whether the arm of `leg`, laid as `end`, can begin a cut further out and still leave the next
/// place on its road the half of the way between the two.
fn further_is_free(input: &Input, leg: &MeetingLeg, end: &End) -> bool {
    let along = &input.laid[leg.road].along;
    let cut = if leg.forward {
        end.zone.cuts.end.checked_add(1)
    } else {
        end.zone.cuts.start.checked_sub(1)
    };
    let Some(&way) = cut.and_then(|cut| along.get(cut)) else {
        return false;
    };
    let on = |other: f64| {
        if leg.forward {
            other - leg.way
        } else {
            leg.way - other
        }
    };
    input
        .meetings
        .iter()
        .flat_map(|meeting| &meeting.legs)
        .filter(|other| other.road == leg.road && on(other.way) > END_SNAP)
        .all(|other| on(way) <= on(other.way) / 2.0)
}

/// The middle of every junction, by meeting: the arms' end lines found among the roads' cuts,
/// the piece between them, and its tiles. A junction whose piece cannot be laid with the cuts
/// nearest the wanted end lines is tried with the cuts beyond them; when it still cannot, the
/// junction has no middle and says why (a road too short for its end line to be clear of the
/// others, say): its roads are then cut to one another as the patch cuts all that lies on
/// another.
pub(super) fn middles(input: &Input) -> Result<Vec<Middle>, EditError> {
    let wanted = end_ways(input.preps, input.feet, input.meetings, input.mitres)?;
    let mut out = Vec::with_capacity(input.meetings.len());
    for (meeting, wanted) in input.meetings.iter().zip(&wanted) {
        let legs = &meeting.legs;
        let n = legs.len();
        let radii: Vec<f64> = (0..n)
            .map(|k| radius_between(input.preps, input.mitres, &legs[k], &legs[(k + 1) % n]))
            .collect();
        // (Each arm's road is followed through the place as far as any arm reaches, so that the
        // edge between two arms that run on from one another follows it.)
        let through = legs
            .iter()
            .zip(wanted)
            .map(|(leg, &way)| (way - leg.way).abs())
            .fold(0.0, f64::max)
            + SPINE_MARGIN;
        // The piece with each arm's end line so many cuts `further` out than wanted.
        let lay = |further: &[usize]| -> Result<(Vec<End>, Piece), String> {
            let ends = legs
                .iter()
                .zip(wanted)
                .zip(further)
                .map(|((leg, &way), &further)| end_of(input, leg, way, further, through))
                .collect::<Result<Vec<End>, EditError>>();
            ends.map_err(|e| e.0).and_then(|ends| {
                let drawn = ends.iter().any(|e| !e.edges.is_none());
                let arms: Vec<Arm> = ends
                    .iter()
                    .map(|e| Arm {
                        way: e.way,
                        sides: e.sides.clone(),
                        spine: e.spine.clone(),
                        meets: e.meets,
                        // (An edge drawn in a picture shows where the picture starts anew.)
                        tile: drawn.then_some(e.nominal),
                    })
                    .collect();
                // (No row longer than the shortest of the roads' tiles: a face shows one picture.)
                let row = ends.iter().map(|e| e.nominal).fold(f64::INFINITY, f64::min);
                // A corner between two arms far apart in height for their distance: a band
                // only one of them has would be squeezed steep round it, and ends before it.
                let short: Vec<bool> = (0..n)
                    .map(|k| {
                        let (a, b) = (
                            ends[k].sides[1].points[0],
                            ends[(k + 1) % n].sides[0].points[0],
                        );
                        let level = |p: V2| input.surface.level_height(p);
                        let apart = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
                        (level(a) - level(b)).abs() > STEEP_CORNER * apart
                    })
                    .collect();
                junction_piece::build(&arms, &radii, &short, row).map(|piece| (ends, piece))
            })
        };
        let mut tries = 0;
        let laid = loop {
            match lay(&vec![tries; n]) {
                Ok(laid) => break Ok(laid),
                Err(why) if tries >= MOST_TRIES => break Err(why),
                Err(_) => tries += 1,
            }
        };
        // An edge drawn in a picture needs a stretch of an arm to leave the road on: an arm
        // that turns into a rounded corner at its very end line begins a cut further out, where
        // that lays the piece as well.
        let laid = laid.map(|(ends, piece)| {
            let drawn = ends.iter().any(|e| !e.edges.is_none());
            let further: Vec<usize> = (0..n)
                .map(|k| {
                    let turns = drawn && piece.depths[k].iter().any(|&d| d < TURN_ROOM);
                    tries + usize::from(turns && further_is_free(input, &legs[k], &ends[k]))
                })
                .collect();
            if further.iter().all(|&f| f == tries) {
                return (ends, piece);
            }
            lay(&further).unwrap_or((ends, piece))
        });
        out.push(match laid {
            Ok((ends, piece)) => Middle {
                zones: ends.iter().map(|e| e.zone.clone()).collect(),
                tiles: tiles_of(input, &ends, &piece),
                plain: None,
            },
            Err(why) => Middle {
                zones: Vec::new(),
                tiles: Vec::new(),
                plain: Some((legs[0].road, legs[0].way, why)),
            },
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An arm of the line `line` showing `entry` at its end line, of a look of `look`.
    fn arm(line: u32, entry: u16, look: &[u16]) -> ArmPicture {
        ArmPicture {
            entry,
            look: look.to_vec(),
            surface: None,
            precedence: Precedence {
                told: false,
                main: false,
                width: 8000,
                through: false,
                line: Reverse(line),
            },
        }
    }

    fn main_road(mut a: ArmPicture) -> ArmPicture {
        a.precedence.main = true;
        a.precedence.through = true;
        a
    }

    const GRAVEL: u16 = 256;
    const TARMAC: u16 = 161;
    const OTHER_TARMAC: u16 = 263;

    #[test]
    fn the_middle_shows_the_picture_most_arms_have() {
        // Three tarmac arms and a gravel one: the middle is tarmac, whichever road is the main.
        let arms = [
            main_road(arm(1, GRAVEL, &[GRAVEL])),
            arm(9, TARMAC, &[TARMAC]),
            arm(10, TARMAC, &[TARMAC]),
            main_road(arm(1, TARMAC, &[TARMAC])),
        ];
        assert_eq!(middle_arm(&arms), Some(3));
        // Two gravel arms of a road going on through and one tarmac side road: gravel.
        let arms = [
            main_road(arm(1, GRAVEL, &[GRAVEL])),
            main_road(arm(1, GRAVEL, &[GRAVEL])),
            arm(15, TARMAC, &[TARMAC]),
        ];
        assert_eq!(middle_arm(&arms).map(|k| arms[k].entry), Some(GRAVEL));
        assert_eq!(middle_arm(&[]), None);
    }

    #[test]
    fn the_pieces_of_one_run_are_one_picture() {
        // The owner's crossing of 22 December: a gravel main road that goes on as another tarmac,
        // a side road of grey tarmac and one of the grey tarmac's two pieces in turn (its other
        // piece at its end line): the grey tarmac two arms show wins.
        let arms = [
            main_road(arm(1, GRAVEL, &[GRAVEL, GRAVEL, 257])),
            arm(9, TARMAC, &[TARMAC, TARMAC]),
            arm(10, 129, &[129, 129, TARMAC]),
            main_road(arm(1, OTHER_TARMAC, &[OTHER_TARMAC, OTHER_TARMAC])),
        ];
        let k = middle_arm(&arms).unwrap();
        assert_eq!(k, 1, "the arm whose end line has the picture itself");
        assert!(
            arms[2].shows(arms[k].entry),
            "the run's other piece fades not"
        );
        assert!(!arms[0].shows(arms[k].entry) && !arms[3].shows(arms[k].entry));
        // All of one run's pieces: the stronger road's arm, then the first.
        let mut through = arm(26, 264, &[263, 264]);
        through.precedence.through = true;
        let arms = [arm(27, 263, &[263, 264]), through.clone(), through];
        assert_eq!(middle_arm(&arms), Some(1));
    }

    #[test]
    fn a_tie_goes_to_the_main_road_then_the_wider_then_the_road_through_then_the_lower_line() {
        // Main road.
        let arms = [
            arm(3, TARMAC, &[TARMAC]),
            main_road(arm(5, GRAVEL, &[GRAVEL])),
        ];
        assert_eq!(middle_arm(&arms), Some(1));
        let arms = [
            arm(3, TARMAC, &[TARMAC]),
            arm(4, TARMAC, &[TARMAC]),
            main_road(arm(5, GRAVEL, &[GRAVEL])),
            main_road(arm(5, GRAVEL, &[GRAVEL])),
        ];
        assert_eq!(middle_arm(&arms).map(|k| arms[k].entry), Some(GRAVEL));
        // Wider.
        let mut wide = arm(7, GRAVEL, &[GRAVEL]);
        wide.precedence.width = 10_000;
        let arms = [arm(3, TARMAC, &[TARMAC]), wide];
        assert_eq!(middle_arm(&arms), Some(1));
        // Going on through.
        let mut through = arm(7, GRAVEL, &[GRAVEL]);
        through.precedence.through = true;
        let arms = [arm(3, TARMAC, &[TARMAC]), through];
        assert_eq!(middle_arm(&arms), Some(1));
        // The lower line number.
        let arms = [arm(7, GRAVEL, &[GRAVEL]), arm(3, TARMAC, &[TARMAC])];
        assert_eq!(middle_arm(&arms), Some(1));
        // One road's section changing at the junction, its two arms alike: the first arm.
        let arms = [
            main_road(arm(1, GRAVEL, &[GRAVEL])),
            main_road(arm(1, TARMAC, &[TARMAC])),
        ];
        assert_eq!(middle_arm(&arms), Some(0));
    }

    /// `a` on the surface `surface` (0 tarmac, 1 gravel).
    fn on(surface: usize, mut a: ArmPicture) -> ArmPicture {
        a.surface = Some(surface);
        a
    }

    const GREY_TARMAC: u16 = 129;
    const OTHER_GRAVEL: u16 = 257;

    #[test]
    fn the_surface_most_arms_have_comes_before_the_picture() {
        // Three tarmac arms of three different pictures and a gravel main road: tarmac, never
        // the gravel by a tie of pictures; of the tarmacs (one arm each) the lower line's.
        let arms = [
            on(1, main_road(arm(1, GRAVEL, &[GRAVEL]))),
            on(0, arm(9, TARMAC, &[TARMAC])),
            on(0, arm(4, OTHER_TARMAC, &[OTHER_TARMAC])),
            on(0, arm(10, GREY_TARMAC, &[GREY_TARMAC])),
        ];
        assert_eq!(middle_arm(&arms), Some(2));
        // Three tarmacs of different pictures against two gravel arms of one: still tarmac.
        let arms = [
            on(1, main_road(arm(1, GRAVEL, &[GRAVEL]))),
            on(1, main_road(arm(1, GRAVEL, &[GRAVEL]))),
            on(0, arm(9, TARMAC, &[TARMAC])),
            on(0, arm(4, OTHER_TARMAC, &[OTHER_TARMAC])),
            on(0, arm(10, GREY_TARMAC, &[GREY_TARMAC])),
        ];
        assert_eq!(middle_arm(&arms), Some(3));
        // Among the tarmac arms the picture most of them show.
        let arms = [
            on(1, main_road(arm(1, GRAVEL, &[GRAVEL]))),
            on(0, arm(4, OTHER_TARMAC, &[OTHER_TARMAC])),
            on(0, arm(9, TARMAC, &[TARMAC])),
            on(0, arm(10, TARMAC, &[TARMAC])),
        ];
        assert_eq!(middle_arm(&arms), Some(2));
    }

    #[test]
    fn two_surfaces_two_arms_each_go_to_the_stronger_road() {
        // Two tarmac arms (two pictures) and two gravel arms (two pictures): the main road's
        // surface, then the main road's picture.
        let arms = [
            on(0, arm(3, TARMAC, &[TARMAC])),
            on(0, arm(4, GREY_TARMAC, &[GREY_TARMAC])),
            on(1, main_road(arm(5, GRAVEL, &[GRAVEL]))),
            on(1, arm(6, OTHER_GRAVEL, &[OTHER_GRAVEL])),
        ];
        assert_eq!(middle_arm(&arms), Some(2));
        // The same with the main road on tarmac.
        let arms = [
            on(0, arm(3, TARMAC, &[TARMAC])),
            on(0, main_road(arm(4, GREY_TARMAC, &[GREY_TARMAC]))),
            on(1, arm(5, GRAVEL, &[GRAVEL])),
            on(1, arm(6, GRAVEL, &[GRAVEL])),
        ];
        assert_eq!(middle_arm(&arms), Some(1));
        // No main road, roads alike: the lower line's surface and picture.
        let arms = [
            on(1, arm(5, GRAVEL, &[GRAVEL])),
            on(1, arm(6, GRAVEL, &[GRAVEL])),
            on(0, arm(3, TARMAC, &[TARMAC])),
            on(0, arm(4, TARMAC, &[TARMAC])),
        ];
        assert_eq!(middle_arm(&arms), Some(2));
    }

    #[test]
    fn in_a_tie_the_road_the_place_is_told_runs_through_comes_first() {
        let mut told = arm(9, TARMAC, &[TARMAC]);
        told.precedence.told = true;
        // Surfaces two and two: the told road's before the main road's.
        let arms = [
            on(1, main_road(arm(1, GRAVEL, &[GRAVEL]))),
            on(1, main_road(arm(1, GRAVEL, &[GRAVEL]))),
            on(0, told.clone()),
            on(0, told.clone()),
        ];
        assert_eq!(middle_arm(&arms), Some(2));
        // Pictures one and one on one surface: the told road's before the wider.
        let mut wide = arm(2, OTHER_TARMAC, &[OTHER_TARMAC]);
        wide.precedence.width = 12_000;
        let arms = [on(0, wide), on(0, told.clone())];
        assert_eq!(middle_arm(&arms), Some(1));
        // A count is no tie: three gravel arms against the told tarmac road's two.
        let arms = [
            on(1, arm(5, GRAVEL, &[GRAVEL])),
            on(1, arm(6, GRAVEL, &[GRAVEL])),
            on(1, arm(7, GRAVEL, &[GRAVEL])),
            on(0, told.clone()),
            on(0, told),
        ];
        assert_eq!(middle_arm(&arms).map(|k| arms[k].entry), Some(GRAVEL));
    }

    #[test]
    fn a_band_turns_into_the_picture_more_arms_have_it_in() {
        let p = |line: u32| arm(line, 0, &[]).precedence;
        let mut main = p(1);
        main.main = true;
        const GRASS: u16 = 39;
        const MOSS: u16 = 40;
        // Two arms of grass, one of moss: a corner between grass and moss turns into grass.
        let held = [(vec![GRASS], p(2)), (vec![GRASS], p(3)), (vec![MOSS], p(4))];
        assert_eq!(band_picture(&held, MOSS, GRASS), GRASS);
        assert_eq!(band_picture(&held, GRASS, MOSS), GRASS);
        // A tie: the main road's picture.
        let held = [(vec![GRASS], p(2)), (vec![MOSS, MOSS], main)];
        assert_eq!(band_picture(&held, GRASS, MOSS), MOSS);
        // A tie of roads that stand alike: the corner's first arm's.
        let held = [(vec![GRASS], p(2)), (vec![MOSS], p(2))];
        assert_eq!(band_picture(&held, GRASS, MOSS), GRASS);
    }
}
