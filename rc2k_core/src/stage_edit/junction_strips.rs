//! A junction's middle piece laid in strips where the roads' pictures have drawn edges.
//!
//! A road's picture may have the road's edge drawn in it: grass, a snow bank, a painted line. Laid
//! across a mouth as the road runs, that edge would close the mouth. So at a mouth the drawn edge
//! leaves its road and follows the kerb round the corner, and the strip it would take of the road
//! there shows the clean road beside it. The rest of the road's width runs on as if no road left
//! there.

use std::collections::BTreeMap;

use super::drawn_edges::Across;
use super::junction_cut::{Cutter, Edge, Outline};
use super::junction_piece::{At, Face, Piece, What};
use super::road_line::V2;

/// How near the line a drawn edge ends at, as a share of the width, a corner is on it.
const STRIP_CLEAR: f64 = 0.005;
/// The least part of a picture a face is cut off for where the picture ends: a face that goes
/// further past it by less shows the picture pushed on by as much.
pub(super) const PICTURE_SPARE: f64 = 0.06;
/// The middle of a picture, as a share of its width: a place before it is on its side 0.
pub(super) const MIDDLE_LINE: f64 = 0.5;
/// How far past the picture's side a road's own edge may lie, as a share of the width, and still be
/// that side: the faces of a road that bends run straight from corner to corner.
const SIDE_SPARE: f64 = 0.05;
/// The most of the way in to a corner point a drawn edge along the kerb takes.
const FAN_FULL: f64 = 0.95;

/// What a face of the road shows of its picture's width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shows {
    /// The picture as the road runs.
    #[default]
    Road,
    /// The drawn edge, from the kerb to the line it ends at, round the corner point given.
    Edge(usize),
    /// The clean road beside a drawn edge, where that edge would be (`Across::inside`).
    Open,
}

/// A place of a rounded corner's fan.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RoundPlace {
    /// The corner point the fan spreads from.
    corner: usize,
    /// Whether it is on the kerb; else it is on the line the drawn edge along the kerb ends at.
    on_kerb: bool,
}

/// The rounded corners a drawn edge goes round.
#[derive(Default)]
struct Round {
    /// The places of their fans, by the arm whose half of a fan each is in.
    places: BTreeMap<(usize, usize), RoundPlace>,
    /// How much of the way in from the kerb to each corner point the drawn edge takes.
    taken: BTreeMap<usize, f64>,
}

/// A piece laid in strips.
pub(super) struct Strips {
    pub piece: Piece,
    /// What each of the piece's faces shows.
    pub shows: Vec<Shows>,
    round: Round,
    /// The edge each place made by a cut is on, and how far along it.
    on: BTreeMap<usize, (Edge, f64)>,
}

/// The roads of a piece as their pictures are laid on it; an arm is given by its number, the middle
/// as none.
pub(super) struct Pictures<'a> {
    /// The drawn edges an arm's part, or the middle, is laid by.
    pub edges: &'a dyn Fn(Option<usize>) -> Across,
    /// Where a place is in the picture there: along it, then across it, in pictures.
    pub place: &'a dyn Fn(Option<usize>, V2) -> (f64, f64),
    /// An arm's width in metres.
    pub width: &'a dyn Fn(usize) -> f64,
}

/// The part of the piece a face of the road's surface is of, as `Pictures` counts them; none for a
/// band beside the road.
fn part_of(what: What) -> Option<Option<usize>> {
    match what {
        What::Road { arm, .. } => Some(Some(arm)),
        What::Core => Some(None),
        What::Strip { .. } => None,
    }
}

/// The ends of the picture between `places` along it (in pictures), those near the first and last
/// left out.
fn picture_ends(places: impl Iterator<Item = f64>) -> Vec<f64> {
    let (least, most) = places.fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
        (least.min(at), most.max(at))
    });
    std::iter::successors(Some((least + PICTURE_SPARE).ceil()), |at| Some(at + 1.0))
        .take_while(|&at| at < most - PICTURE_SPARE)
        .collect()
}

/// Where across the picture a place of the road as it runs is that lies at `across`: its own edge
/// on the picture's side.
pub(super) fn to_side(across: f64) -> f64 {
    let side = across.clamp(0.0, 1.0);
    if (across - side).abs() <= SIDE_SPARE {
        side
    } else {
        across
    }
}

impl Strips {
    /// `piece` as it is, where no road's picture has a drawn edge.
    pub fn none(piece: &Piece) -> Self {
        Self {
            piece: piece.clone(),
            shows: vec![Shows::Road; piece.faces.len()],
            round: Round::default(),
            on: BTreeMap::new(),
        }
    }

    /// `piece` laid in strips for `pictures`. The roads outside the piece have its `end_lines` as
    /// they are.
    pub fn new(piece: &Piece, end_lines: &[[V2; 2]], pictures: &Pictures) -> Self {
        let mut cutter = Cutter::new(piece, end_lines);
        let round = by_kerbs(&mut cutter, &piece.mouth, pictures);
        let part = |what: What| part_of(what).unwrap_or(None);
        // The faces along an arm and the middle's are cut along the road at the line a drawn edge
        // ends at, so that only the strip outside it changes at a mouth.
        cutter.cut(
            STRIP_CLEAR,
            |what, p| (pictures.place)(part(what), p).1,
            |cutter, face| match (face.what, part_of(face.what)) {
                (What::Road { beside: true, .. }, _) | (_, None) => Vec::new(),
                (_, Some(part)) if opens(cutter, &round, face) => (pictures.edges)(part).lines(),
                _ => Vec::new(),
            },
        );
        edges_leave(&mut cutter, &round);
        // The clean road beside an edge is turned over at the ends of what there is of it.
        cutter.cut(
            STRIP_CLEAR,
            |what, p| (pictures.place)(part(what), p).1,
            |cutter, face| match part_of(face.what) {
                Some(part) if face.shows == Shows::Open => (pictures.edges)(part).turns(
                    face.ring
                        .iter()
                        .map(|c| (pictures.place)(part, cutter.place(c.point)).1),
                ),
                _ => Vec::new(),
            },
        );
        // Each face lies in one copy of the picture along it, so that the picture runs on from
        // face to face. (The edge along a kerb is not laid along its road.)
        cutter.cut(
            PICTURE_SPARE,
            |what, p| (pictures.place)(part(what), p).0,
            |cutter, face| match (face.what, part_of(face.what)) {
                (What::Road { beside: true, .. }, _) if matches!(face.shows, Shows::Edge(_)) => {
                    Vec::new()
                }
                (_, Some(part)) => picture_ends(
                    face.ring
                        .iter()
                        .map(|c| (pictures.place)(part, cutter.place(c.point)).0),
                ),
                _ => Vec::new(),
            },
        );
        let (piece, shows, on) = cutter.finish();
        Self {
            piece,
            shows,
            round,
            on,
        }
    }

    /// Where across the picture the corner `point` of a face is that shows a drawn edge, round the
    /// corner point `round` on arm `arm`'s side `side`: the kerb shows the picture's own side, the
    /// line the edge ends at the end of the edge, a place on an edge between two corners what is
    /// between theirs. `across` is where a place lies as the road runs.
    pub fn edge_across(
        &self,
        (arm, side, round): (usize, usize, usize),
        point: usize,
        edges: &Across,
        across: &dyn Fn(usize) -> f64,
    ) -> f64 {
        let place = self.round.places.get(&(arm, point));
        if let Some(place) = place.filter(|place| place.corner == round) {
            return edges
                .line(side)
                .filter(|_| !place.on_kerb)
                .unwrap_or(side as f64);
        }
        match self.on.get(&point) {
            // (On the way from the kerb to the corner point the edge ends where it is taken to.)
            Some(&((a, b), t)) if a == round || b == round => {
                let from_kerb = if a == round { 1.0 - t } else { t };
                let kerb = if a == round { b } else { a };
                let taken = self.round.taken.get(&round).copied().unwrap_or(1.0);
                let from = self.edge_across((arm, side, round), kerb, edges, across);
                let to = edges.line(side).unwrap_or(from);
                from + (to - from) * (from_kerb / taken).min(1.0)
            }
            Some(&((a, b), t)) => {
                let of = |p: usize| self.edge_across((arm, side, round), p, edges, across);
                of(a) + (of(b) - of(a)) * t
            }
            None => across(point),
        }
    }
}

/// Whether the drawn edge leaves the road on a face that reaches a mouth: at a rounded corner of the
/// face's arm, whose kerb it follows. At a square corner an arm's edge runs up to the corner and
/// ends there with the arm. The middle's always gives way to the mouth.
fn opens(cutter: &Cutter, round: &Round, face: &Outline) -> bool {
    let What::Road { arm, .. } = face.what else {
        return cutter.at_mouth(face);
    };
    round
        .places
        .range((arm, 0)..(arm + 1, 0))
        .any(|(_, place)| face.ring.iter().any(|c| c.point == place.corner))
}

/// Lays the fans of the rounded corners at `mouth`s in two: a strip along the kerb for the drawn
/// edge, and the road inside it.
fn by_kerbs(cutter: &mut Cutter, mouth: &BTreeMap<usize, f64>, pictures: &Pictures) -> Round {
    let fan = |face: &Outline| -> Option<(usize, [At; 3])> {
        let What::Road { arm, beside: true } = face.what else {
            return None;
        };
        let k = face
            .ring
            .iter()
            .position(|c| mouth.contains_key(&c.point))?;
        Some((arm, [0, 1, 2].map(|n| face.ring[(k + n) % face.ring.len()])))
    };
    // How wide the drawn edge of an arm is on the side a corner point is on, in metres.
    let strip = |arm: usize, corner: V2| {
        let side = usize::from((pictures.place)(Some(arm), corner).1 > MIDDLE_LINE);
        Some((pictures.edges)(Some(arm)).strip(side)? * (pictures.width)(arm))
    };
    // (As much of the way is taken for both arms of a corner, whose halves meet half way round.)
    let mut round = Round::default();
    for (arm, [corner, ..]) in cutter.faces.iter().filter_map(fan) {
        if let Some(strip) = strip(arm, cutter.place(corner.point)) {
            let t = (strip / mouth[&corner.point].max(strip)).min(FAN_FULL);
            let most = round.taken.entry(corner.point).or_insert(t);
            *most = most.max(t);
        }
    }
    for face in std::mem::take(&mut cutter.faces) {
        let what = face.what;
        let Some((arm, [corner, a, b])) = fan(&face) else {
            cutter.faces.push(face);
            continue;
        };
        let has_strip = strip(arm, cutter.place(corner.point)).is_some();
        let Some(&t) = round.taken.get(&corner.point).filter(|_| has_strip) else {
            cutter.faces.push(face);
            continue;
        };
        let [p, q] = [a, b].map(|c| cutter.between(c, corner, t));
        for (c, on_kerb) in [(a, true), (b, true), (p, false), (q, false)] {
            let corner = corner.point;
            round
                .places
                .insert((arm, c.point), RoundPlace { corner, on_kerb });
        }
        cutter.faces.push(Outline::new(
            vec![a, b, q, p],
            what,
            Shows::Edge(corner.point),
        ));
        cutter
            .faces
            .push(Outline::new(vec![corner, p, q], what, Shows::Open));
    }
    round
}

/// Lays the corner of an arm's faces where its drawn edge leaves the road for the kerb as a face of
/// its own, from the place the kerb begins to turn to the line the edge ends at, on the road and on
/// the corner's fan; what else reaches a mouth shows the clean road where the edge would be.
fn edges_leave(cutter: &mut Cutter, round: &Round) {
    cutter.join();
    for mut face in std::mem::take(&mut cutter.faces) {
        let (n, what) = (face.ring.len(), face.what);
        if part_of(what).is_none() || matches!(what, What::Road { beside: true, .. }) {
            cutter.faces.push(face);
            continue;
        }
        if opens(cutter, round, &face) {
            face.shows = Shows::Open;
        }
        let What::Road { arm, .. } = what else {
            cutter.faces.push(face);
            continue;
        };
        let place = |k: usize| round.places.get(&(arm, face.ring[k % n].point));
        let turn = (0..n).find_map(|k| {
            let at = place(k).filter(|at| at.on_kerb)?;
            [k + 1, k + n - 1]
                .iter()
                .any(|&beside| place(beside).is_some_and(|place| !place.on_kerb))
                .then_some((k, at.corner))
        });
        match turn {
            Some((k, round)) => {
                let corner = [k + n - 1, k, k + 1].map(|k| face.ring[k % n]).to_vec();
                cutter
                    .faces
                    .push(Outline::new(corner, what, Shows::Edge(round)));
                if n > 3 {
                    let rest = (1..n).map(|i| face.ring[(k + i) % n]).collect();
                    cutter.faces.push(Outline::new(rest, what, Shows::Open));
                }
            }
            None => cutter.faces.push(face),
        }
    }
}

/// A face of a piece laid in strips, with what it shows.
pub(super) type ShownFace = (Face, Shows);
