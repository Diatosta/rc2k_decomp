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
//! the strongest road's. The parts of the other roads show the strongest road's picture over their
//! own, none of it at their end line and all of it where they reach the middle, so the pictures
//! turn into one another. A strip beside the road shows its arm's band's picture run along it.

use super::EditError;
use super::image::{Point, UNIT};
use super::junction_patch::{Input, Meeting, MeetingLeg, PieceTile, Tile, metres, tile_length};
use super::junction_piece::{self, Arm, ArmSide, Face, Lift, Piece, What};
use super::look::Look;
use super::new_stage::HEIGHT;
use super::road_line::{Band, DEFAULT_KERB_RADIUS, Laid, Mitre, Prep, V2, dist, side_of, sub};
use super::road_rivals::Footprint;

/// How near its wanted place a cut of a road must be to be the arm's end line, in metres (a cut
/// is laid at the wanted place, or one this near is moved there or left where it must be).
const END_SNAP: f64 = 1.0;
/// How many cuts further out an arm's end line is tried at when the piece cannot be laid with it.
const MOST_TRIES: usize = 3;
/// How near a square corner along its road an arm's end line is left without a cut of its own, in
/// metres (the road's cuts there are the corner's).
const MITRE_CLEAR: f64 = 12.0;
/// The strength of the piece's tiles among tiles of one band.
const PRIORITY: i8 = 2;
/// How much longer along its picture than the picture, or wider across it, a face may be, as a
/// share of the picture, before it is laid in two.
const ASLANT: f64 = 0.05;
/// How far past a picture's edge a face may reach, as a share of the picture, and still lie in it.
const FIT: f64 = 1.0e-6;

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

/// The way along its road each leg of each junction is to end at (by meeting, by leg): far enough
/// from the place the roads meet for the junction's middle, no further than its road runs and
/// no further than the next junction on the road leaves it (the two share the road between them
/// by what each needs).
pub(super) fn end_ways(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Vec<Vec<f64>> {
    let mut out: Vec<Vec<f64>> = meetings
        .iter()
        .map(|meeting| {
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
            let angles: Vec<f64> = legs.iter().map(|l| l.angle).collect();
            let radii: Vec<f64> = (0..n)
                .map(|k| radius_between(preps, mitres, &legs[k], &legs[(k + 1) % n]))
                .collect();
            let reach = junction_piece::reaches(&half, &outer, &walks, &angles, &radii);
            legs.iter()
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
                .collect()
        })
        .collect();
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
    out
}

/// The ways along each road where it is cut for the end lines of its junctions' arms, as
/// (road, way).
pub(super) fn end_cuts(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Vec<(usize, f64)> {
    let ways = end_ways(preps, feet, meetings, mitres);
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
    out
}

/// The stretches of each road that its junctions' middles take, as (from, to) ways in metres:
/// what the lines tied to the road are cut at.
pub(super) fn mouths(
    preps: &[Prep],
    feet: &[Footprint],
    meetings: &[Meeting],
    mitres: &[Vec<(Mitre, V2)>],
) -> Vec<Vec<(f64, f64)>> {
    let ways = end_ways(preps, feet, meetings, mitres);
    let mut out: Vec<Vec<(f64, f64)>> = vec![Vec::new(); preps.len()];
    for (meeting, ways) in meetings.iter().zip(ways) {
        for (leg, way) in meeting.legs.iter().zip(ways) {
            let (from, to) = (leg.way.min(way), leg.way.max(way));
            let list = &mut out[leg.road];
            // (A road that goes on through has two legs at the place: one stretch.)
            match list.iter_mut().find(|s| s.0 <= to && from <= s.1) {
                Some(s) => *s = (s.0.min(from), s.1.max(to)),
                None => list.push((from, to)),
            }
        }
    }
    for list in &mut out {
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    out
}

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

    /// Where the place `p` is across the face's picture (from its corner 0 to its corner 2).
    fn across(&self, p: V2) -> f64 {
        let s = sub(self.at[2], self.at[0]);
        let g = sub(p, self.at[0]);
        (g[0] * s[0] + g[1] * s[1]) / (s[0] * s[0] + s[1] * s[1]).max(1.0e-12)
    }
}

/// An arm at its end line.
struct End {
    road: usize,
    way: V2,
    zone: Zone,
    sides: [ArmSide; 2],
    /// The heights above the flat ground of the corners of `sides`, as laid.
    heights: [Vec<f64>; 2],
    /// The faces of the bands of `sides`.
    models: [Vec<Model>; 2],
    surface: Model,
    /// The usual length of the road's tiles.
    nominal: f64,
    /// The road as laid from the end line into the junction: how far in each of its cuts is (along
    /// the road's middle), its middle there and the direction across it, along the cut, towards
    /// the arm's clockwise side.
    run: Vec<(f64, V2, V2)>,
}

/// The arm of `leg` with its end line at the cut nearest `wanted`, or `further` cuts beyond it.
fn end_of(input: &Input, leg: &MeetingLeg, wanted: f64, further: usize) -> Result<End, EditError> {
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
    // The road's cuts from the end line inwards, as far as the place the roads meet and one more
    // (a square corner is the last: the leg runs straight to it).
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
                None => run.push((0.0, middle, across)),
                Some(&(depth, last, _)) if dist(last, middle) > SAME_CUT => {
                    run.push((depth + dist(last, middle), middle, across));
                }
                Some(_) => {}
            }
        }
        let past = if leg.forward {
            along[at] < leg.way
        } else {
            along[at] > leg.way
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
    Ok(End {
        road: leg.road,
        way,
        run,
        zone,
        sides,
        heights,
        models,
        surface,
        nominal: tile_length(along),
    })
}

impl End {
    /// Where the place `depth` metres into the junction from the end line and `out` metres to the
    /// arm's clockwise side lies on the road as it is laid: on the straight between the places
    /// its two cuts either side have that far out, and past its last cut straight on.
    fn laid_at(&self, depth: f64, out: f64) -> V2 {
        let of = |&(_, middle, across): &(f64, V2, V2)| -> V2 {
            [middle[0] + across[0] * out, middle[1] + across[1] * out]
        };
        let k = self
            .run
            .partition_point(|c| c.0 <= depth)
            .clamp(1, self.run.len().saturating_sub(1).max(1));
        let (Some(a), Some(b)) = (self.run.get(k - 1), self.run.get(k)) else {
            // (One cut: the road runs on straight from it.)
            let first = self.run.first().map_or([0.0, 0.0], of);
            return [
                first[0] - self.way[0] * depth,
                first[1] - self.way[1] * depth,
            ];
        };
        let (pa, pb) = (of(a), of(b));
        let t = (depth - a.0) / (b.0 - a.0);
        [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t]
    }
}

/// How far a road as laid must leave the straight line of its arm, in metres, for the middle to
/// be bent after it.
const BENT: f64 = 1.0e-4;
/// How near a corner of the piece is to the straight part of an arm to belong to it, in metres.
const ON_ARM: f64 = 1.0e-6;
/// Two cuts of a road nearer than this along it, in metres, are one place.
const SAME_CUT: f64 = 1.0e-6;

/// The piece with its corners moved onto the roads as they are laid: `junction_piece` lays each
/// arm straight on from its end line, and a road that curves through its junction leaves that
/// line. A corner on the straight part of an arm (between its end line and its tangent points,
/// no further out than its bands) goes to the same place of the laid road (`End::laid_at`), so
/// the arm's edges and bands lie on the laid road's own and the faces beside the middle meet
/// them. Every other corner (the corners' arcs, the core, a band's line past the tangent point)
/// is moved as each arm would move it, an arm weighing the more the nearer the corner is to its
/// straight part; of the arms a corner is on, the one whose end line is nearer weighs more, so a
/// corner on an end line stays on it. A piece whose roads are all straight is left as it is,
/// and so is one a face of which the move would turn over.
fn follow_roads(ends: &[End], piece: &mut Piece) {
    let mut bent = false;
    let moved: Vec<V2> = piece
        .points
        .iter()
        .map(|&p| {
            let (mut sum, mut weights) = ([0.0, 0.0], 0.0);
            for (k, end) in ends.iter().enumerate() {
                let Some(&(_, origin, across)) = end.run.first() else {
                    continue;
                };
                // Where the corner lies from the end line: how far in along the arm, and how
                // far along the end line from the road's middle (the line need not lie square
                // across).
                let g = sub(p, origin);
                let det = across[1] * end.way[0] - across[0] * end.way[1];
                if det.abs() < 1.0e-9 {
                    continue;
                }
                let out = (g[1] * end.way[0] - g[0] * end.way[1]) / det;
                let depth = (g[1] * across[0] - g[0] * across[1]) / det;
                let side = usize::from(out < 0.0);
                let reach = end.sides[side]
                    .points
                    .last()
                    .map_or(0.0, |&q| dist(q, origin));
                // How far the corner is from the arm's straight part.
                let off = (-depth).max(0.0)
                    + (depth - piece.depths[k][side]).max(0.0)
                    + (out.abs() - reach).max(0.0);
                let depth = depth.max(0.0);
                let weight = 1.0 / ((off + ON_ARM).powi(2) * (depth + ON_ARM));
                let to = end.laid_at(depth, out);
                sum = [
                    sum[0] + (to[0] - p[0]) * weight,
                    sum[1] + (to[1] - p[1]) * weight,
                ];
                weights += weight;
            }
            if weights <= 0.0 {
                return p;
            }
            let by = [sum[0] / weights, sum[1] / weights];
            bent |= (by[0] * by[0] + by[1] * by[1]).sqrt() > BENT;
            [p[0] + by[0], p[1] + by[1]]
        })
        .collect();
    if !bent {
        return;
    }
    // Twice the area of a face, signed by the way its outline runs.
    let area = |points: &[V2], face: &Face| -> f64 {
        let ring = [0, 1, 3, 2].map(|c| points[face.at[c].point]);
        (0..4)
            .map(|c| {
                let (a, b) = (ring[c], ring[(c + 1) % 4]);
                a[0] * b[1] - a[1] * b[0]
            })
            .sum()
    };
    let sound = piece.faces.iter().all(|face| {
        let (was, now) = (area(&piece.points, face), area(&moved, face));
        was * now > 0.0 && now.abs() > 0.25 * was.abs()
    });
    if sound {
        piece.points = moved;
    }
}

/// The places of a face's four corners in a picture (along it, then across), fitted into one copy
/// of it, which a face shows a part of and no more.
///
/// Along, the face begins where it lies in the picture when the whole of it fits from there, else
/// at the picture's start; a face longer than the picture shows the whole of it. Across, a face
/// beyond the picture's edge shows the picture turned over that edge; one that lies over an edge
/// shows as wide a part as it is, up to that edge, and one wider than the picture the whole of it.
fn fitted(places: [(f64, f64); 4]) -> [(f64, f64); 4] {
    let span = |of: fn(&(f64, f64)) -> f64| {
        (
            places.iter().map(of).fold(f64::INFINITY, f64::min),
            places.iter().map(of).fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let (least, most) = span(|p| p.0);
    let mut from = least.floor();
    if most - from > 1.0 + FIT {
        from = least;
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
    // The strongest road's arm: the middle shows its picture, and the other roads' turn into it.
    let strong = (0..n)
        .min_by_key(|&k| (input.rank[ends[k].road], k))
        .unwrap_or(0);
    // An arm of the strongest road that runs on from its strongest arm is laid as that arm is.
    let runs_on = |k: usize| {
        ends[k].road == ends[strong].road && {
            let (a, b) = (ends[k].way, ends[strong].way);
            (a[0] * b[1] - a[1] * b[0]).abs() < 0.2
        }
    };
    let in_picture = |k: usize, p: V2| {
        let model = &ends[k].surface;
        (model.along(p, ends[k].nominal), model.across(p))
    };
    // A four-cornered face of the road that is longer along its picture than the picture is, or
    // wider across it (one that lies aslant, or where a road steps aside), is laid as two
    // triangles, each of which is not, where its two middle corners that way lie across it from
    // one another.
    let mut faces: Vec<Face> = Vec::with_capacity(piece.faces.len());
    for face in &piece.faces {
        let arm = match face.what {
            What::Road { arm, .. } => arm,
            What::Core => strong,
            What::Strip { .. } => {
                faces.push(*face);
                continue;
            }
        };
        let places = face.at.map(|c| in_picture(arm, piece.points[c.point]));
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
            Some(halves) => faces.extend(halves.map(|half| Face {
                at: half.map(|k| face.at[k]),
                what: face.what,
            })),
            None => faces.push(*face),
        }
    }
    let mut tiles = Vec::with_capacity(faces.len());
    for face in &faces {
        let Face { at, what } = face;
        let places = at.map(|c| piece.points[c.point]);
        let (road, model, band, look, opacity, own, over) = match *what {
            What::Road { .. } | What::Core => {
                let arm = match *what {
                    What::Road { arm, .. } => arm,
                    _ => strong,
                };
                let model = &ends[arm].surface;
                let own = fitted(places.map(|p| in_picture(arm, p)));
                let strong_look = ends[strong].surface.look;
                // The strongest road's picture over a weaker road's part, where it has another.
                let turns = !matches!(what, What::Core)
                    && !runs_on(arm)
                    && model.look.second_texture == 0
                    && strong_look.texture != model.look.texture;
                if turns {
                    (
                        ends[arm].road,
                        model,
                        Band::Road,
                        model.look.with_second(strong_look.texture),
                        at.map(|c| (c.fade * 255.0).round() as u8),
                        own,
                        Some(fitted(places.map(|p| in_picture(strong, p)))),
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
                let (arm, side) = if second {
                    ((sector + 1) % n, 0)
                } else {
                    (sector, 1)
                };
                let end = &ends[arm];
                let Some(i) = end.sides[side].bands.iter().position(|&b| b == band) else {
                    continue;
                };
                let model = &end.models[side][i];
                // Along the picture from the arm's end line into the junction.
                let start = if model.far { 1.0 } else { 0.0 };
                let t = sub(model.at[1], model.at[0]);
                let inward = if t[0] * end.way[0] + t[1] * end.way[1] < 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let near = if model.inner_first { 0.0 } else { 1.0 };
                let own = fitted(at.map(|c| {
                    let from_end = if second { length - c.along } else { c.along };
                    (
                        start + inward * from_end / end.nominal,
                        near + c.across * (1.0 - 2.0 * near),
                    )
                }));
                let opacity = at.map(|c| {
                    let (a, b) = (f64::from(model.opacity[0]), f64::from(model.opacity[1]));
                    (a + (b - a) * c.across).round() as u8
                });
                (end.road, model, band, model.look, opacity, own, None)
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
            }),
        });
    }
    tiles
}

/// The middle of every junction, by meeting: the arms' end lines found among the roads' cuts,
/// the piece between them, and its tiles. A junction whose piece cannot be laid with the cuts
/// nearest the wanted end lines is tried with the cuts beyond them; when it still cannot, the
/// junction has no middle and says why (a road too short for its end line to be clear of the
/// others, say): its roads are then cut to one another as the patch cuts all that lies on
/// The grade between two arms' edges at their end lines, as the height between them over their
/// distance, past which a band only one of them has ends before their corner.
const STEEP_CORNER: f64 = 0.1;

/// another.
pub(super) fn middles(input: &Input) -> Result<Vec<Middle>, EditError> {
    let wanted = end_ways(input.preps, input.feet, input.meetings, input.mitres);
    let mut out = Vec::with_capacity(input.meetings.len());
    for (meeting, wanted) in input.meetings.iter().zip(&wanted) {
        let legs = &meeting.legs;
        let n = legs.len();
        let radii: Vec<f64> = (0..n)
            .map(|k| radius_between(input.preps, input.mitres, &legs[k], &legs[(k + 1) % n]))
            .collect();
        let mut tries = 0;
        let laid = loop {
            let ends = legs
                .iter()
                .zip(wanted)
                .map(|(leg, &way)| end_of(input, leg, way, tries))
                .collect::<Result<Vec<End>, EditError>>();
            let built = ends.map_err(|e| e.0).and_then(|ends| {
                let arms: Vec<Arm> = ends
                    .iter()
                    .map(|e| Arm {
                        way: e.way,
                        sides: e.sides.clone(),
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
                junction_piece::build(&arms, &radii, &short, row).map(|mut piece| {
                    follow_roads(&ends, &mut piece);
                    (ends, piece)
                })
            });
            match built {
                Ok(laid) => break Ok(laid),
                Err(why) if tries >= MOST_TRIES => break Err(why),
                Err(_) => tries += 1,
            }
        };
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
