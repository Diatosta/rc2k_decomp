//! A line tied to a road line: a wall or a row of poles that runs along a road of a stage made by
//! the editor, at a distance from the road's edge. The tie is kept as the road's line number, the
//! side (or both sides), the stretch of road (the ways along it) and the distance; the line's points
//! are what the tie works out from the road as it is, so a road that moves takes its tied lines with
//! it when it is applied (`retie`). On both sides the line is two runs: the right side's, then the
//! left side's, each walked the way the road runs.
//!
//! The rule at the places a line may not run: where a road that meets this one on the line's side
//! takes its mouth, and where the road makes a ford, the line is cut (it stops short of the place
//! and goes on beyond it), so that a wall never stands across a road or in the water. On the side
//! no road leaves the line goes on along the road's edge, round a square corner of the road's own
//! by one corner of its own on either side. At a junction the line stops where the
//! corner begins to turn, at the line's own way out (`tie_corner`); a line that goes round the
//! corners (`Tie::round`) follows each corner round to the road that leaves there, and ends in the
//! corner's middle where a line of its kind tied to that road goes round the corner too (its mate),
//! else where the corner ends on that road. A stretch left between two such places that is shorter
//! than `LEAST_PIECE` is left out too.

use super::EditError;
use super::lines::{Line, LinePoint, MOST_POINTS};
use super::road_line::{RoadSide, TieRoad, V2};
use super::tie_corner::{Corner, CornerPath};
use serde::{Deserialize, Serialize};

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// How far apart the tied line's points are, in metres.
pub const STEP: f64 = 3.0;
/// The least length of a piece of a line that is left between cuts, in metres.
pub const LEAST_PIECE: f64 = 1.0;
/// A place of a tied line nearer than this to the one before it is that place, in metres.
const SAME_PLACE: f64 = 0.25;
/// How near the place where a road turns in one place a line on the outside of the turn runs along
/// each leg, in metres (at the place itself the road's way across is neither leg's).
const TURN_REACH: f64 = 0.01;
/// The most a line may be from the road's edge, in millimetres.
pub const MOST_DISTANCE: i32 = 100_000;

/// How far from a road's edge, in metres, both of a new line's first two points must be for the
/// editor to ask whether the line goes along the road.
pub const ASK_WITHIN: f64 = 12.0;
/// How much farther from the road one of the two points may be than the other, as a share of the
/// way along the road between them (a line that runs off the road is not along it).
const ASK_DRIFT: f64 = 0.5;

/// Whether a line whose first two points are `first` and `second` (metres) lies beside `road`: both
/// within `ASK_WITHIN` of its edge, on one side, a piece of road apart (`LEAST_PIECE`), and running
/// the road's way more than away from it. The distance from the road's edge of the nearer is
/// returned, for how near the line is.
pub fn lies_along(road: &TieRoad, first: [f64; 2], second: [f64; 2]) -> Option<f64> {
    let (a, side_a, away_a) = road.nearest(first);
    let (b, side_b, away_b) = road.nearest(second);
    let beside = |away: f64| (-LEAST_BESIDE..=ASK_WITHIN).contains(&away);
    let apart = (a - b).abs();
    (side_a == side_b
        && beside(away_a)
        && beside(away_b)
        && apart >= LEAST_PIECE
        && (away_a - away_b).abs() <= apart * ASK_DRIFT)
        .then_some(away_a.min(away_b))
}

/// How far over the road's edge a point may be and still be beside the road, in metres.
const LEAST_BESIDE: f64 = 0.5;

/// The side of the road a tied line runs on: one side, or both (the line is then a run on each).
/// The file writes it as the road's side is written, with `both` for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TieSide {
    Right,
    Left,
    Both,
}

impl TieSide {
    /// The three choices, in the order a panel lists them.
    pub const ALL: [TieSide; 3] = [TieSide::Right, TieSide::Left, TieSide::Both];

    pub fn label(self) -> &'static str {
        match self {
            TieSide::Right => "right",
            TieSide::Left => "left",
            TieSide::Both => "both",
        }
    }

    /// The road's sides the line runs on, in the order its runs are laid.
    pub fn sides(self) -> &'static [RoadSide] {
        match self {
            TieSide::Right => &[RoadSide::Right],
            TieSide::Left => &[RoadSide::Left],
            TieSide::Both => &[RoadSide::Right, RoadSide::Left],
        }
    }

    /// Whether the line runs on the road's side `side`.
    pub fn takes(self, side: RoadSide) -> bool {
        self.sides().contains(&side)
    }

    /// The side the tie's handles stand on: its own, the right for both.
    pub fn handles(self) -> RoadSide {
        self.sides()[0]
    }
}

impl From<RoadSide> for TieSide {
    fn from(side: RoadSide) -> Self {
        match side {
            RoadSide::Right => TieSide::Right,
            RoadSide::Left => TieSide::Left,
        }
    }
}

/// What a line is tied to: the road line, the side of the road (or both), the stretch (the ways
/// along the road it runs from and to, in millimetres) and the distance from the road's edge (from
/// its sidewalk's outer edge where it has one), in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tie {
    pub road: u32,
    pub side: TieSide,
    pub from: i32,
    pub to: i32,
    pub distance: i32,
    /// Whether the line goes round the corners of the junctions on its side (`retie`); else it
    /// stops where each corner begins to turn. A file that does not name it does not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
}

impl Tie {
    /// A tie along the whole of a road of `length` metres, `distance` millimetres from its edge,
    /// going round the junctions' corners.
    pub fn along_all(road: u32, side: impl Into<TieSide>, length: f64, distance: i32) -> Self {
        Self {
            road,
            side: side.into(),
            from: 0,
            to: (length * MM).floor() as i32,
            distance,
            round: true,
        }
    }

    /// Whether the tie's stretch holds the way `way` (metres) of its road.
    fn holds(&self, way: f64) -> bool {
        (f64::from(self.from) / MM..=f64::from(self.to) / MM).contains(&way)
    }

    /// Why the tie cannot be worked out, if it cannot.
    pub fn problem(&self, label: &str) -> Option<String> {
        // In 64 bits: a file's numbers may be the whole range apart.
        if i64::from(self.to) - i64::from(self.from) < (LEAST_PIECE * MM) as i64 {
            return Some(format!(
                "{label}: the stretch of road it is tied to is from {:.1} m to {:.1} m, it must be {LEAST_PIECE} m long at least",
                f64::from(self.from) / MM,
                f64::from(self.to) / MM
            ));
        }
        if !(0..=MOST_DISTANCE).contains(&self.distance) {
            return Some(format!(
                "{label}: it is {} mm from the road's edge, it must be 0 to {MOST_DISTANCE}",
                self.distance
            ));
        }
        None
    }
}

/// A line's points as a tie works them out on a road, with what is to be told.
#[derive(Clone, Debug, PartialEq)]
pub struct Tied {
    pub points: Vec<LinePoint>,
    pub notes: Vec<String>,
}

/// Where an end of a line tied on `side` of `road`, put at `way` metres along it, stands: a way
/// inside a junction's mouth or a ford open on one of its sides goes out to the nearer edge of that
/// stretch (where the line may stand); any other way stays.
pub fn clear_of_openings(way: f64, road: &TieRoad, side: TieSide) -> f64 {
    side.sides()
        .iter()
        .flat_map(|&s| road.cuts(s))
        .find(|&(a, b)| a < way && way < b)
        .map_or(way, |(a, b)| if way - a <= b - way { a } else { b })
}

/// The ties of the lines that may meet `line`'s at a junction's corner: the other lines of its kind
/// (walls with walls, poles with poles) tied to a road and going round the corners.
pub fn mates(lines: &[Line], line: &Line) -> Vec<Tie> {
    let kind = std::mem::discriminant(&line.spec);
    lines
        .iter()
        .filter(|l| l.id != line.id && std::mem::discriminant(&l.spec) == kind)
        .filter_map(|l| l.tie)
        .filter(|t| t.round)
        .collect()
}

/// The lines of `lines` that may meet line `id` at a corner (`mates`, its own kind going round the
/// corners), laid again for the ties as they are now: a tie changed or a line taken away changes
/// where its mates end. `road_of` gives a road line's worked road. The numbers of the lines whose
/// points changed are answered, and what could not be laid again (the line keeps its points).
pub fn retie_mates<'a>(
    lines: &mut [Line],
    kind: &super::lines::Spec,
    road_of: impl Fn(u32) -> Option<&'a TieRoad>,
) -> (Vec<u32>, Vec<String>) {
    let kind = std::mem::discriminant(kind);
    let all = lines.to_vec();
    let (mut changed, mut told) = (Vec::new(), Vec::new());
    for line in lines.iter_mut() {
        let Some(tie) = line.tie.filter(|t| t.round) else {
            continue;
        };
        if std::mem::discriminant(&line.spec) != kind {
            continue;
        }
        let Some(road) = road_of(tie.road) else {
            continue;
        };
        match retie(&tie, road, &line.label(), &mates(&all, line)) {
            Ok(tied) if tied.points != line.points => {
                line.points = tied.points;
                changed.push(line.id);
            }
            Ok(_) => {}
            Err(why) => told.push(why.0),
        }
    }
    (changed, told)
}

/// A piece of a tied line between two zones of its side (cuts or bends), as it is laid.
struct Piece {
    from: f64,
    to: f64,
    /// The corner it starts at and the one it ends at, where it meets one.
    start: Option<AtCorner>,
    end: Option<AtCorner>,
    /// Whether the corner it ends at is a bend of its own road, gone round always.
    bend: bool,
    /// The zones it starts after and ends before (indices into the side's zones).
    before: Option<usize>,
    after: Option<usize>,
}

/// How a piece of a line along the road ends at a junction's corner: the corner, the line's arm of
/// it, and the way round it.
struct AtCorner {
    path: CornerPath,
    /// The line's own arm of the corner (0 the first round the junction).
    own: usize,
    /// Whether a mate goes round the corner from the other arm (the line ends in the middle), or
    /// the other arm is the line's own road on its own side (a square corner of its own: it goes on
    /// round).
    mate: bool,
    through: bool,
}

impl AtCorner {
    /// The places the line turns by, leaving its road (`leaving`) or coming onto it, in the order
    /// the line runs.
    fn turn(&self, leaving: bool) -> Vec<V2> {
        let turn = &self.path.turn;
        let middle = self.path.middle();
        // The corner's places from the line's own arm outwards.
        let mut own: Vec<V2> = if self.own == 0 {
            turn.clone()
        } else {
            turn.iter().rev().copied().collect()
        };
        if self.mate {
            own.truncate(middle + 1);
        }
        if !leaving {
            own.reverse();
        }
        own
    }
}

/// The points of a line tied by `tie` to `road` (the line's name `label`), `mates` the ties of
/// the lines of its kind that go round the corners (`mates`): a point every `STEP` metres along
/// each piece of the stretch the cuts leave, the corners as `Tie::round` says, the first point of
/// a piece that does not run on from the one before marked as the start of a new run. The stretch
/// must lie on the road.
pub fn retie(tie: &Tie, road: &TieRoad, label: &str, mates: &[Tie]) -> Result<Tied, EditError> {
    if let Some(why) = tie.problem(label) {
        return Err(EditError::new(why));
    }
    let (from, to) = (f64::from(tie.from) / MM, f64::from(tie.to) / MM);
    if from < 0.0 || to > road.length() + 1.0e-6 {
        return Err(EditError::new(format!(
            "{label}: it is tied from {from:.1} m to {to:.1} m along its road, which is {:.1} m long: move its ends in",
            road.length()
        )));
    }
    let to = to.min(road.length());
    let distance = f64::from(tie.distance) / MM;
    let (mut cut, mut short) = (0, 0);
    let mut points: Vec<LinePoint> = Vec::new();
    let place = |at: V2, gap: bool, points: &mut Vec<LinePoint>| {
        let mut point = LinePoint::new((at[0] * MM).round() as i32, (at[1] * MM).round() as i32);
        // A run after the line's first starts with a gap.
        point.gap = gap && !points.is_empty();
        // (A corner's ends and the road's edge are worked out apart and may miss by centimetres:
        // a place that near the one before is that place, not a face a hair long turned back.)
        let joins = points.last().is_some_and(|p| {
            let [x, z] = p.metres();
            !point.gap && (x - at[0]).powi(2) + (z - at[1]).powi(2) < SAME_PLACE * SAME_PLACE
        });
        if !joins {
            points.push(point);
        }
    };
    for &side in tie.side.sides() {
        let cuts = road.cuts(side);
        let corners = road.corners_on(side);
        // The corner a cut ends a piece at (the line arrives along its road) or starts one at.
        let corner_at = |a: f64, b: f64, arriving: bool| -> Option<AtCorner> {
            let wanted = if arriving { -1.0 } else { 1.0 };
            corners
                .iter()
                .filter(|(c, k)| {
                    let (_, _, outward) = c.arm(*k);
                    outward == wanted && (a - 1.0e-6..=b + 1.0e-6).contains(&c.meets(*k))
                })
                .find_map(|&(c, k)| at_corner(c, k, tie, mates, distance))
        };
        // Where the road turns at a junction, or by a square corner, and nothing leaves on this
        // side, the edge as laid is the corner between the road's own two legs: the line goes round
        // it, gone round or not (beside a tight turn the line along the road would fold back on
        // itself, and on the outside of a square one cut across the road's corner). On the outside
        // of a turn the road makes in a curve the line follows the road.
        let in_one_place = |way: f64| {
            let a = road.place(side, way - TURN_REACH, distance);
            let b = road.place(side, way + TURN_REACH, distance);
            (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) > SAME_PLACE * SAME_PLACE
        };
        let bends: Vec<(f64, f64)> = corners
            .iter()
            .filter(|(c, k)| c.arm(*k).2 < 0.0)
            .filter_map(|&(c, k)| {
                let at = at_corner(c, k, tie, mates, distance)?;
                let (lo, hi) = (at.path.ends[k], at.path.ends[1 - k]);
                let outside = lo >= c.meets(k) - TURN_REACH;
                (at.through
                    && lo < hi
                    && (!outside || in_one_place(c.meets(k)))
                    && !cuts.iter().any(|&(a, b)| a <= hi && lo <= b))
                .then_some((lo, hi))
            })
            .collect();
        let mut zones: Vec<(f64, f64)> = cuts.iter().chain(&bends).copied().collect();
        zones.sort_by(|x, y| x.0.total_cmp(&y.0));
        let (pieces, cuts_here) = pieces_between(&zones, &bends, from, to);
        cut += cuts_here;
        let mut laid: Vec<Piece> = Vec::new();
        for (p, q) in pieces {
            let before = zones.iter().position(|c| (c.1 - p).abs() < 1.0e-9);
            let after = zones.iter().position(|c| (c.0 - q).abs() < 1.0e-9);
            let start = before.and_then(|z| corner_at(zones[z].0, zones[z].1, false));
            let end = after.and_then(|z| corner_at(zones[z].0, zones[z].1, true));
            let own_way = |c: &AtCorner| c.path.ends[c.own];
            let p = start.as_ref().map_or(p, |c| own_way(c).max(from));
            let q = end.as_ref().map_or(q, |c| own_way(c).min(to));
            if q - p < LEAST_PIECE {
                short += 1;
                continue;
            }
            laid.push(Piece {
                from: p,
                to: q,
                start,
                end,
                bend: after.is_some_and(|z| bends.contains(&zones[z])),
                before,
                after,
            });
        }
        if laid.is_empty() {
            return Err(EditError::new(format!(
                "{label}: nothing of the stretch from {from:.1} m to {to:.1} m on the road's {} is left outside the mouths of the roads that meet its road and its fords: tie it along another stretch",
                side.label()
            )));
        }
        // The zone the piece before ended at, when the line went on round its corner.
        let mut went_round: Option<usize> = None;
        for piece in &laid {
            let (p, q) = (piece.from, piece.to);
            // (Only into the piece that starts at the same corner: one left out as too short
            // between leaves a gap.)
            let runs_on = went_round.is_some() && went_round == piece.before;
            let mut gap = !runs_on;
            if let Some(c) = piece.start.as_ref().filter(|_| tie.round && !runs_on) {
                for at in c.turn(false) {
                    place(at, gap, &mut points);
                    gap = false;
                }
            }
            let count = ((q - p) / STEP).ceil().max(1.0) as usize;
            for k in 0..=count {
                let way = p + (q - p) * k as f64 / count as f64;
                place(road.place(side, way, distance), gap, &mut points);
                gap = false;
            }
            went_round = None;
            if let Some(c) = piece.end.as_ref().filter(|_| tie.round || piece.bend) {
                for at in c.turn(true) {
                    place(at, false, &mut points);
                }
                went_round = piece.after.filter(|_| c.through);
            }
        }
    }
    // A line holds so many points and no more: a tie that would make more is refused, for the
    // line could be saved and then not be read again.
    if points.len() > MOST_POINTS {
        return Err(EditError::new(format!(
            "{label}: tied from {from:.1} m to {to:.1} m along its road it would have {} points, a line holds {MOST_POINTS}: tie it along a shorter stretch (two lines can share the road)",
            points.len()
        )));
    }
    let mut notes = Vec::new();
    if cut > 0 {
        notes.push(format!(
            "{label}: cut at {cut} junction mouth(s) or ford(s) on its side(s) of its road, it stands on both sides and not in them"
        ));
    }
    if short > 0 {
        notes.push(format!(
            "{label}: {short} piece(s) shorter than {LEAST_PIECE} m left out between the cuts"
        ));
    }
    Ok(Tied { points, notes })
}

/// How the line tied by `tie` (`distance` metres out) meets corner `corner` at its arm `own`, with
/// `mates` the ties that may go round it from the other arm. `None` where the corner's lines do not
/// cross near the junction (the line is cut at the mouth as it is).
fn at_corner(
    corner: &Corner,
    own: usize,
    tie: &Tie,
    mates: &[Tie],
    distance: f64,
) -> Option<AtCorner> {
    let other = 1 - own;
    let (road, side, _) = corner.arm(other);
    let through = road == tie.road && tie.side.takes(side) && tie.holds(corner.meets(other));
    // (Only a line that goes round the corners meets another there.)
    let mate = (!through && tie.round)
        .then(|| {
            mates
                .iter()
                .find(|m| m.road == road && m.side.takes(side) && m.holds(corner.meets(other)))
        })
        .flatten();
    let mut distances = [distance; 2];
    if let Some(m) = mate {
        distances[other] = f64::from(m.distance) / MM;
    }
    let mut path = corner.path(distances)?;
    // On the outside of a turn the lines cross beyond the place the roads meet: each runs along its
    // road as far as that place, where the road turns away, and straight on from there.
    for (k, end) in path.ends.iter_mut().enumerate() {
        let (_, _, outward) = corner.arm(k);
        let nearest = corner.meets(k) + outward * TURN_REACH;
        *end = if outward > 0.0 {
            end.max(nearest)
        } else {
            end.min(nearest)
        };
    }
    Some(AtCorner {
        path,
        own,
        mate: mate.is_some(),
        through,
    })
}

/// The pieces of the stretch `from` .. `to` that `zones` (ascending, apart) leave, and how many of
/// the zones fall on it that are not among `bends` (the corners gone round, which cut nothing).
fn pieces_between(
    zones: &[(f64, f64)],
    bends: &[(f64, f64)],
    from: f64,
    to: f64,
) -> (Vec<(f64, f64)>, usize) {
    let mut pieces: Vec<(f64, f64)> = Vec::new();
    let (mut s, mut cut) = (from, 0);
    for &(a, b) in zones {
        if b <= s || a >= to {
            continue;
        }
        if !bends.contains(&(a, b)) {
            cut += 1;
        }
        if a > s {
            pieces.push((s, a));
        }
        s = s.max(b);
    }
    if s < to {
        pieces.push((s, to));
    }
    (pieces, cut)
}

#[cfg(test)]
mod tests {
    use super::super::lines::{Line, Spec};
    use super::super::look::Look;
    use super::super::road_line::{Road, tie_roads};
    use super::*;
    use crate::stage_edit::road_sections::RoadSection;

    /// A stretch whose ends are the whole range of a file's numbers apart is told, not a fault
    /// of the arithmetic.
    #[test]
    fn a_stretch_of_the_widest_numbers_is_a_problem_told() {
        let tie = Tie {
            road: 1,
            side: TieSide::Left,
            from: i32::MAX,
            to: i32::MIN,
            distance: 0,
            round: false,
        };
        assert!(tie.problem("line 1").unwrap().contains("1 m long at least"));
    }

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    fn road(main: bool) -> Road {
        Road {
            first: RoadSection {
                road: look(1),
                verge: look(2),
                ..RoadSection::default()
            },
            ground: look(3),
            main,
            ..Road::default()
        }
    }

    /// A road line along x at the stage's z `z`, from x 0 to x `length` (metres).
    fn along_x(id: u32, z: i32, length: i32, main: bool) -> (Line, Road) {
        let mut line = Line::new(id, Spec::Road(road(main)));
        line.points = vec![
            LinePoint::new(0, z * 1000),
            LinePoint::new(length / 2 * 1000, z * 1000),
            LinePoint::new(length * 1000, z * 1000),
        ];
        (line, road(main))
    }

    fn worked(roads: &[(Line, Road)]) -> Vec<TieRoad> {
        let list: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        tie_roads(&list, &[]).unwrap()
    }

    /// A tie along a road so long that the line would hold more points than a line may is refused:
    /// the editor would save the line and then refuse to read its own file.
    #[test]
    fn a_tie_that_would_make_more_points_than_a_line_holds_is_refused() {
        let roads = [along_x(1, 100, 13_000, true)];
        let tied = worked(&roads);
        let most = (MOST_POINTS - 1) as f64 * STEP;
        let fits = Tie {
            road: 1,
            side: TieSide::Left,
            from: 0,
            to: (most * MM) as i32,
            distance: 2000,
            round: false,
        };
        assert_eq!(
            retie(&fits, &tied[0], "wall", &[]).unwrap().points.len(),
            MOST_POINTS
        );
        let long = Tie {
            to: fits.to + 1000,
            ..fits
        };
        let why = retie(&long, &tied[0], "wall", &[]).unwrap_err().0;
        assert!(
            why.contains("4097 points") && why.contains("shorter"),
            "{why}"
        );
    }

    #[test]
    fn two_points_beside_a_road_along_it_lie_along_it() {
        let roads = [along_x(1, 100, 600, true)];
        let tied = worked(&roads);
        let half = f64::from(road(true).first.half_width) / MM;
        let at = |x: f64, away: f64| [x, 100.0 + half + away];
        // Five metres from the edge, 60 m apart: along it, and told how near.
        let near = lies_along(&tied[0], at(100.0, 5.0), at(160.0, 5.0)).unwrap();
        assert!((near - 5.0).abs() < 0.01, "{near}");
        // Too far, across the road, running off it, or too close together: not along it.
        assert_eq!(lies_along(&tied[0], at(100.0, 40.0), at(160.0, 40.0)), None);
        assert_eq!(
            lies_along(&tied[0], at(100.0, 5.0), [160.0, 100.0 - half - 5.0]),
            None
        );
        assert_eq!(lies_along(&tied[0], at(100.0, 2.0), at(110.0, 12.0)), None);
        assert_eq!(lies_along(&tied[0], at(100.0, 5.0), at(100.5, 5.0)), None);
    }

    #[test]
    fn a_tied_line_runs_beside_the_road_at_its_distance_from_the_edge() {
        let roads = [along_x(1, 100, 600, true)];
        let tied = worked(&roads);
        let half = f64::from(road(true).first.half_width) / MM;
        let tie = Tie::along_all(1, RoadSide::Right, tied[0].length(), 5000);
        let made = retie(&tie, &tied[0], "wall", &[]).unwrap();
        assert!(made.points.len() > 100);
        assert!(made.points.iter().all(|p| !p.gap));
        let first = made.points[0].metres();
        // A driver along +x has -z on the right.
        let side = 100.0 - first[1];
        assert!((side - (half + 5.0)).abs() < 0.01, "{side}");
        // The left side is the other way over the road.
        let left = retie(
            &Tie {
                side: TieSide::Left,
                ..tie
            },
            &tied[0],
            "wall",
            &[],
        )
        .unwrap();
        assert!(((left.points[0].metres()[1] - 100.0) - side).abs() < 0.01);
    }

    #[test]
    fn a_line_on_both_sides_runs_the_right_then_the_left_with_a_gap_between() {
        let roads = [along_x(1, 100, 600, true)];
        let tied = worked(&roads);
        let right = Tie::along_all(1, RoadSide::Right, tied[0].length(), 5000);
        let both = Tie {
            side: TieSide::Both,
            ..right
        };
        let one = retie(&right, &tied[0], "wall", &[]).unwrap().points;
        let left = retie(
            &Tie {
                side: TieSide::Left,
                ..right
            },
            &tied[0],
            "wall",
            &[],
        )
        .unwrap()
        .points;
        let made = retie(&both, &tied[0], "wall", &[]).unwrap().points;
        assert_eq!(made.len(), one.len() + left.len());
        assert_eq!(made[..one.len()], one[..]);
        // The left run starts with a gap: no wall across the road from the right's end.
        assert!(made[one.len()].gap);
        assert_eq!(made[one.len()].x, left[0].x);
        assert_eq!(made[one.len()].z, left[0].z);
        assert_eq!(made.iter().filter(|p| p.gap).count(), 1);
    }

    #[test]
    fn a_tie_side_is_written_as_a_word_and_the_old_words_still_read() {
        #[derive(Deserialize, Serialize)]
        struct File {
            tie: Tie,
        }
        let read = |side: &str| -> Tie {
            let text = format!(
                "[tie]\nroad = 1\nside = \"{side}\"\nfrom = 0\nto = 5000\ndistance = 3000\n"
            );
            toml::from_str::<File>(&text).unwrap().tie
        };
        assert_eq!(read("right").side, TieSide::Right);
        assert_eq!(read("left").side, TieSide::Left);
        assert_eq!(read("both").side, TieSide::Both);
        let both = read("both");
        let text = toml::to_string(&File { tie: both }).unwrap();
        assert!(text.contains("side = \"both\""), "{text}");
    }

    #[test]
    fn a_road_moved_sideways_or_up_takes_the_line_with_it() {
        let tie = Tie {
            from: 10_000,
            to: 500_000,
            ..Tie::along_all(1, RoadSide::Right, 600.0, 3000)
        };
        let before = retie(&tie, &worked(&[along_x(1, 100, 600, true)])[0], "wall", &[]).unwrap();
        let after = retie(&tie, &worked(&[along_x(1, 110, 600, true)])[0], "wall", &[]).unwrap();
        assert_eq!(before.points.len(), after.points.len());
        for (a, b) in before.points.iter().zip(&after.points) {
            assert_eq!(a.x, b.x);
            assert_eq!(b.z - a.z, 10_000);
        }
        // Heights are the ground's, whatever the road does: the line fixes none.
        assert!(after.points.iter().all(|p| p.height.is_none()));
    }

    #[test]
    fn the_stretch_starts_and_ends_where_it_is_tied() {
        let roads = [along_x(1, 100, 600, true)];
        let tie = Tie {
            from: 100_000,
            to: 220_000,
            ..Tie::along_all(1, RoadSide::Right, 600.0, 3000)
        };
        let made = retie(&tie, &worked(&roads)[0], "wall", &[]).unwrap();
        let (first, last) = (
            made.points[0].metres(),
            made.points[made.points.len() - 1].metres(),
        );
        assert!((first[0] - 100.0).abs() < 0.01 && (last[0] - 220.0).abs() < 0.01);
        let beyond = Tie { to: 700_000, ..tie };
        assert!(retie(&beyond, &worked(&roads)[0], "wall", &[]).is_err());
    }

    /// A road line through the places `at` (metres), not the main road.
    fn side_road(id: u32, at: &[(i32, i32)]) -> (Line, Road) {
        let mut line = Line::new(id, Spec::Road(road(false)));
        line.points = at
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        (line, road(false))
    }

    /// The main road along x at z 100, 600 m, and side roads.
    fn stage_of(sides: &[&[(i32, i32)]]) -> Vec<TieRoad> {
        let mut roads = vec![along_x(1, 100, 600, true)];
        for (k, at) in sides.iter().enumerate() {
            roads.push(side_road(2 + k as u32, at));
        }
        worked(&roads)
    }

    fn tie_on(side: TieSide, round: bool, road: &TieRoad, distance: i32) -> Tie {
        Tie {
            side,
            round,
            ..Tie::along_all(road.id(), RoadSide::Right, road.length(), distance)
        }
    }

    /// The runs of a line: the points between gaps, in metres.
    fn runs(points: &[LinePoint]) -> Vec<Vec<[f64; 2]>> {
        let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
        for p in points {
            if p.gap || out.is_empty() {
                out.push(Vec::new());
            }
            out.last_mut().unwrap().push(p.metres());
        }
        out
    }

    /// Nothing of the line stands on a road (its surface or sidewalk): every place along each run,
    /// every 0.25 m, is beyond the edge of every road (a hair's give), or beyond all a road builds.
    fn off_the_roads(points: &[LinePoint], roads: &[TieRoad]) {
        for run in runs(points) {
            // No face a hair long, none that turns straight back.
            for w in run.windows(3) {
                let a = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                let b = [w[2][0] - w[1][0], w[2][1] - w[1][1]];
                assert!(
                    a[0] * a[0] + a[1] * a[1] >= SAME_PLACE * SAME_PLACE,
                    "{w:?} has a face a hair long"
                );
                let turn = crate::math::portable::atan2(
                    a[0] * b[1] - a[1] * b[0],
                    a[0] * b[0] + a[1] * b[1],
                );
                assert!(turn.abs() < 170f64.to_radians(), "{w:?} turns back");
            }
            for pair in run.windows(2) {
                let length =
                    ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][1] - pair[0][1]).powi(2)).sqrt();
                let steps = (length / 0.25).ceil().max(1.0) as usize;
                for k in 0..=steps {
                    let t = k as f64 / steps as f64;
                    let at = [
                        pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                        pair[0][1] + (pair[1][1] - pair[0][1]) * t,
                    ];
                    for road in roads {
                        // (Beyond what is built, past the road's laid end too, is off it.)
                        if road.nearest_built(at).2 > 0.0 {
                            continue;
                        }
                        let (_, _, away) = road.nearest(at);
                        assert!(
                            away > -0.02,
                            "{at:?} is {away} m over the edge of road {}",
                            road.id()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_is_cut_only_on_the_side_a_road_leaves_on() {
        // A side road leaving on the left (+z of a road along +x), and one on the right.
        for (z, open) in [(300, RoadSide::Left), (-100, RoadSide::Right)] {
            let tied = stage_of(&[&[(300, 100), (300, (100 + z) / 2), (300, z)]]);
            assert_eq!(tied[0].cuts(open).len(), 1);
            assert_eq!(tied[0].cuts(open.other()), Vec::new());
            for round in [false, true] {
                let closed = retie(
                    &tie_on(open.other().into(), round, &tied[0], 3000),
                    &tied[0],
                    "wall",
                    &[],
                )
                .unwrap();
                // The closed side runs on whole, along the road's edge.
                assert_eq!(runs(&closed.points).len(), 1);
                assert!(closed.notes.is_empty(), "{:?}", closed.notes);
                let half = f64::from(road(true).first.half_width) / MM;
                for p in &closed.points {
                    assert!(((p.metres()[1] - 100.0).abs() - (half + 3.0)).abs() < 0.01);
                }
                let cut = retie(
                    &tie_on(open.into(), round, &tied[0], 3000),
                    &tied[0],
                    "wall",
                    &[],
                )
                .unwrap();
                assert_eq!(runs(&cut.points).len(), 2);
                assert!(
                    cut.notes.iter().any(|n| n.contains("cut at 1")),
                    "{:?}",
                    cut.notes
                );
                off_the_roads(&cut.points, &tied);
                off_the_roads(&closed.points, &tied);
            }
        }
    }

    #[test]
    fn a_line_stops_where_the_corner_begins_to_turn() {
        let tied = stage_of(&[&[(300, 100), (300, 200), (300, 300)]]);
        let (mouth_from, mouth_to) = tied[0].cuts(RoadSide::Left)[0];
        let made = retie(
            &tie_on(TieSide::Left, false, &tied[0], 2000),
            &tied[0],
            "wall",
            &[],
        )
        .unwrap();
        let runs = runs(&made.points);
        let (before, after) = (runs[0][runs[0].len() - 1], runs[1][0]);
        // Tighter than the junction's end lines, the opening's corners left free: the side road's
        // half width beyond its edges, and some of each corner's arc.
        let half = f64::from(road(false).first.half_width) / MM;
        assert!(
            before[0] > mouth_from + 0.5 && after[0] < mouth_to - 0.5,
            "{before:?} {after:?} {mouth_from} {mouth_to}"
        );
        assert!(before[0] < 300.0 - half - 2.0 && after[0] > 300.0 + half + 2.0);
        assert!(
            (300.0 - before[0] - (after[0] - 300.0)).abs() < 0.01,
            "the two corners alike"
        );
        off_the_roads(&made.points, &tied);
    }

    #[test]
    fn a_line_that_goes_round_follows_the_corners_to_the_side_road() {
        let tied = stage_of(&[&[(300, 100), (300, 200), (300, 300)]]);
        let made = retie(
            &tie_on(TieSide::Left, true, &tied[0], 2000),
            &tied[0],
            "wall",
            &[],
        )
        .unwrap();
        let runs = runs(&made.points);
        assert_eq!(runs.len(), 2);
        // Each run turns up the side road, beyond its edge: the run before ends on the side road's
        // right of x 300 (its left as it is laid, from the main road out), the one after starts on
        // its other side.
        let half = f64::from(road(false).first.half_width) / MM;
        let (end, start) = (runs[0][runs[0].len() - 1], runs[1][0]);
        assert!((300.0 - end[0] - (half + 2.0)).abs() < 0.05, "{end:?}");
        assert!((start[0] - 300.0 - (half + 2.0)).abs() < 0.05, "{start:?}");
        assert!(end[1] > 100.0 + half + 2.0 && start[1] > 100.0 + half + 2.0);
        off_the_roads(&made.points, &tied);
    }

    #[test]
    fn lines_that_go_round_meet_at_the_corners_middle_and_enclose_the_junction() {
        let tied = stage_of(&[&[(300, 100), (300, 200), (300, 300)]]);
        let main = tie_on(TieSide::Both, true, &tied[0], 2000);
        let side = tie_on(TieSide::Both, true, &tied[1], 3000);
        let main_made = retie(&main, &tied[0], "wall", &[side]).unwrap();
        let side_made = retie(&side, &tied[1], "wall", &[main]).unwrap();
        off_the_roads(&main_made.points, &tied);
        off_the_roads(&side_made.points, &tied);
        // Every end of a run at the junction is an end of a run of the other line, place on place.
        let ends = |points: &[LinePoint]| -> Vec<[i32; 2]> {
            let mut out = Vec::new();
            for k in 0..points.len() {
                let first = k == 0 || points[k].gap;
                let last = k + 1 == points.len() || points[k + 1].gap;
                if first || last {
                    out.push([points[k].x, points[k].z]);
                }
            }
            out
        };
        let (a, b) = (ends(&main_made.points), ends(&side_made.points));
        let near_junction =
            |p: &[i32; 2]| (p[0] / 1000 - 300).abs() < 40 && (p[1] / 1000 - 100).abs() < 40;
        let met: Vec<&[i32; 2]> = a.iter().filter(|p| near_junction(p)).collect();
        assert_eq!(met.len(), 2, "{a:?}");
        for p in met {
            assert!(
                b.contains(p),
                "{p:?} not an end of the side road's line {b:?}"
            );
        }
        // A mate is judged from the ties: the same however the two are taken.
        assert_eq!(retie(&main, &tied[0], "wall", &[side]).unwrap(), main_made);
    }

    /// A case of a stage: its name, the side roads' points and the cuts expected on the right and
    /// the left.
    type Case<'a> = (&'a str, Vec<&'a [(i32, i32)]>, [usize; 2]);

    #[test]
    fn crossroads_a_fork_a_slant_and_two_near_junctions() {
        let cases: [Case; 4] = [
            (
                "crossroads",
                vec![
                    &[(300, 100), (300, 200), (300, 300)],
                    &[(300, 100), (300, 0), (300, -100)],
                ],
                [1, 1],
            ),
            ("fork", vec![&[(300, 100), (400, 127), (500, 154)]], [0, 1]),
            ("slant", vec![&[(300, 100), (370, 170), (440, 240)]], [0, 1]),
            (
                "two near",
                vec![
                    &[(300, 100), (300, 200), (300, 300)],
                    &[(340, 100), (340, 200), (340, 300)],
                ],
                [0, 2],
            ),
        ];
        for (name, sides, [right, left]) in cases {
            let tied = stage_of(&sides);
            for (side, cuts) in [(RoadSide::Right, right), (RoadSide::Left, left)] {
                assert_eq!(tied[0].cuts(side).len(), cuts, "{name} {side:?}");
                for round in [false, true] {
                    let made = retie(
                        &tie_on(side.into(), round, &tied[0], 2000),
                        &tied[0],
                        "wall",
                        &[],
                    )
                    .unwrap();
                    assert_eq!(
                        runs(&made.points).len(),
                        cuts + 1,
                        "{name} {side:?} {round}"
                    );
                    off_the_roads(&made.points, &tied);
                }
            }
        }
    }

    #[test]
    fn a_line_along_a_bend_runs_on_past_a_road_on_the_other_side() {
        let mut main = along_x(1, 100, 600, true);
        main.0.points[1] = LinePoint::new(300_000, 160_000);
        let side = side_road(2, &[(300, 160), (300, 60), (300, -40)]);
        let tied = worked(&[main, side]);
        let open = if tied[0].cuts(RoadSide::Right).is_empty() {
            RoadSide::Left
        } else {
            RoadSide::Right
        };
        assert_eq!(tied[0].cuts(open.other()), Vec::new());
        let closed = retie(
            &tie_on(open.other().into(), true, &tied[0], 2000),
            &tied[0],
            "wall",
            &[],
        )
        .unwrap();
        assert_eq!(runs(&closed.points).len(), 1);
        for p in &closed.points {
            let (way, _, away) = tied[0].nearest(p.metres());
            assert!((away - 2.0).abs() < 0.05, "{p:?} at {way} is {away} m out");
        }
        off_the_roads(&closed.points, &tied);
    }

    /// Where the road turns at a junction and the other road leaves on the outside of the turn, a
    /// line on the inside goes round the corner between the road's own legs, without a gap and
    /// without folding back on itself, whether it goes round the corners or not.
    #[test]
    fn a_line_on_the_inside_of_a_turn_at_a_junction_goes_round_its_corner() {
        let mut main = along_x(1, 100, 600, true);
        main.0.points = [(0, 100), (300, 100), (300, 400)]
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        let side = side_road(2, &[(300, 100), (450, 100), (600, 100)]);
        let tied = worked(&[main, side]);
        let inside = if tied[0].cuts(RoadSide::Right).is_empty() {
            RoadSide::Right
        } else {
            RoadSide::Left
        };
        assert_eq!(tied[0].cuts(inside), Vec::new());
        assert_eq!(tied[0].cuts(inside.other()).len(), 1);
        for round in [false, true] {
            let line = retie(
                &tie_on(inside.into(), round, &tied[0], 4000),
                &tied[0],
                "wall",
                &[],
            )
            .unwrap();
            assert_eq!(runs(&line.points).len(), 1, "round {round}");
            let mut was = 0.0;
            for p in &line.points {
                let (way, _, away) = tied[0].nearest(p.metres());
                assert!(way > was - 0.5, "{p:?} at {way} m folds back from {was} m");
                assert!(away > 4.0 - 0.05, "{p:?} at {way} is {away} m out");
                was = way;
            }
            off_the_roads(&line.points, &tied);
        }
    }

    /// A square corner of the road's own is no opening: a line on either side of it is one run round
    /// it, by one corner, gone round or not, at its distance from the road all along.
    #[test]
    fn a_line_goes_round_a_square_corner_of_its_road_once_on_either_side() {
        let course = [(300, 100), (300, 200), (400, 200), (400, 300)];
        let mut turning = side_road(2, &course);
        // (One turn each way, so that each side is outside one and inside the other.)
        for k in [1, 2] {
            turning.0.points[k].corner = Some(3000);
        }
        let tied = worked(&[along_x(1, 100, 600, true), turning]);
        let road = &tied[1];
        // How far a place is from the road: its legs lie along the axes, each as long as to the
        // outer edge of the corners.
        let off_the_road = |at: [f64; 2], edge: f64| -> f64 {
            course
                .windows(2)
                .map(|leg| {
                    let beyond = |v: f64, a: i32, b: i32| {
                        (f64::from(a.min(b)) - v).max(v - f64::from(a.max(b))) - edge
                    };
                    beyond(at[0], leg[0].0, leg[1].0).max(beyond(at[1], leg[0].1, leg[1].1))
                })
                .fold(f64::INFINITY, f64::min)
        };
        for side in [RoadSide::Right, RoadSide::Left] {
            // (Only where the road leaves the main one.)
            assert_eq!(road.cuts(side).len(), 1, "{side:?}");
            for round in [false, true] {
                for distance in [0, 1000, 4000, 12_000] {
                    let told = format!("{side:?} round {round} at {distance}");
                    let line = retie(
                        &tie_on(side.into(), round, road, distance),
                        road,
                        "wall",
                        &[],
                    )
                    .unwrap();
                    assert_eq!(runs(&line.points).len(), 1, "{told}");
                    let mut was = 0.0;
                    for pair in line.points.windows(2) {
                        let [a, b] = [pair[0].metres(), pair[1].metres()];
                        for k in 0..=8 {
                            let t = f64::from(k) / 8.0;
                            let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                            let (way, _, _) = road.nearest(at);
                            let away = off_the_road(at, road.edge(side, way));
                            assert!(way > was - 0.05, "{told}: {at:?} folds back from {was} m");
                            assert!(
                                away > f64::from(distance) / MM - 0.05,
                                "{told}: {at:?} is {away} m out"
                            );
                            was = way;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_over_a_ford_is_cut_there() {
        let mut roads = [along_x(1, 100, 600, true)];
        roads[0].0.points[1].ford = Some(super::super::road_ford::Ford {
            water: look(5),
            ..super::super::road_ford::Ford::default()
        });
        let tied = worked(&roads);
        assert_eq!(tied[0].cuts(RoadSide::Left).len(), 1);
        assert_eq!(tied[0].cuts(RoadSide::Right).len(), 1);
        let tie = Tie::along_all(1, RoadSide::Right, tied[0].length(), 3000);
        let made = retie(&tie, &tied[0], "wall", &[]).unwrap();
        assert_eq!(made.points.iter().filter(|p| p.gap).count(), 1);
    }

    /// An end put inside the mouth of a road that leaves on the line's side goes out to the
    /// nearer edge of the mouth; on the closed side, or outside the mouth, it stays.
    #[test]
    fn an_end_put_in_an_opening_goes_to_its_nearer_edge() {
        let tied = stage_of(&[&[(300, 100), (300, 40), (300, -40)]]);
        let open = if tied[0].cuts(RoadSide::Right).is_empty() {
            RoadSide::Left
        } else {
            RoadSide::Right
        };
        let (a, b) = tied[0].cuts(open)[0];
        let side = TieSide::from(open);
        assert_eq!(clear_of_openings(a + 1.0, &tied[0], side), a);
        assert_eq!(clear_of_openings(b - 1.0, &tied[0], side), b);
        assert_eq!(clear_of_openings(a - 1.0, &tied[0], side), a - 1.0);
        assert_eq!(clear_of_openings(a + 1.0, &tied[0], TieSide::Both), a);
        let closed = TieSide::from(open.other());
        assert_eq!(clear_of_openings(a + 1.0, &tied[0], closed), a + 1.0);
    }

    #[test]
    fn the_nearest_way_and_side_of_a_place_are_found() {
        let tied = worked(&[along_x(1, 100, 600, true)]);
        let half = f64::from(road(true).first.half_width) / MM;
        let (way, side, away) = tied[0].nearest([250.0, 100.0 + half + 7.0]);
        assert!((way - 250.0).abs() < 0.01 && (away - 7.0).abs() < 0.01);
        // A driver along +x has +z on the left.
        assert_eq!(side, RoadSide::Left);
        let (_, other, _) = tied[0].nearest([250.0, 100.0 - half - 7.0]);
        assert_eq!(side.other(), other);
    }

    #[test]
    fn a_tie_that_asks_too_little_or_too_far_is_refused() {
        let tie = Tie::along_all(1, RoadSide::Right, 600.0, 3000);
        assert!(Tie { to: 500, ..tie }.problem("wall").is_some());
        assert!(
            Tie {
                distance: -1,
                ..tie
            }
            .problem("wall")
            .is_some()
        );
        assert!(tie.problem("wall").is_none());
    }
}
