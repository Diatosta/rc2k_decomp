//! A line tied to a road line: a wall or a row of poles that runs along a road of a stage made by
//! the editor, at a distance from the road's edge. The tie is kept as the road's line number, the
//! side (or both sides), the stretch of road (the ways along it) and the distance; the line's points
//! are what the tie works out from the road as it is, so a road that moves takes its tied lines with
//! it when it is applied (`retie`). On both sides the line is two runs: the right side's, then the
//! left side's, each walked the way the road runs.
//!
//! The rule at the places a line may not run: where a road that meets this one takes its mouth,
//! and where the road makes a ford, the line is cut (the line stops short of the place and goes on
//! beyond it), so that a wall never stands across a junction or in the water. A stretch left
//! between two such places that is shorter than `LEAST_PIECE` is left out too.

use super::EditError;
use super::lines::{LinePoint, MOST_POINTS};
use super::road_line::{RoadSide, TieRoad};
use serde::{Deserialize, Serialize};

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// How far apart the tied line's points are, in metres.
pub const STEP: f64 = 3.0;
/// The least length of a piece of a line that is left between cuts, in metres.
pub const LEAST_PIECE: f64 = 1.0;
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
}

impl Tie {
    /// A tie along the whole of a road of `length` metres, `distance` millimetres from its edge.
    pub fn along_all(road: u32, side: impl Into<TieSide>, length: f64, distance: i32) -> Self {
        Self {
            road,
            side: side.into(),
            from: 0,
            to: (length * MM).floor() as i32,
            distance,
        }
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

/// The points of a line tied by `tie` to `road` (the line's name `label`): a point every
/// `STEP` metres along each piece of the stretch the cuts leave, the first point of a piece after the
/// first marked as the start of a new run. The stretch must lie on the road.
pub fn retie(tie: &Tie, road: &TieRoad, label: &str) -> Result<Tied, EditError> {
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
    let mut pieces: Vec<(f64, f64)> = Vec::new();
    let mut s = from;
    let mut cut = 0;
    for (a, b) in road.cuts() {
        if b <= s || a >= to {
            continue;
        }
        cut += 1;
        if a > s {
            pieces.push((s, a));
        }
        s = s.max(b);
    }
    if s < to {
        pieces.push((s, to));
    }
    let (kept, short): (Vec<_>, Vec<_>) =
        pieces.into_iter().partition(|p| p.1 - p.0 >= LEAST_PIECE);
    if kept.is_empty() {
        return Err(EditError::new(format!(
            "{label}: nothing of the stretch from {from:.1} m to {to:.1} m is left outside the mouths of the roads that meet its road and its fords: tie it along another stretch"
        )));
    }
    // A line holds so many points and no more: a tie that would make more is refused here, for the
    // line could be saved and then not be read again.
    let sides = tie.side.sides();
    let steps = |&(p, q): &(f64, f64)| ((q - p) / STEP).ceil().max(1.0) as usize;
    let wanted: usize = sides.len() * kept.iter().map(|piece| steps(piece) + 1).sum::<usize>();
    if wanted > MOST_POINTS {
        return Err(EditError::new(format!(
            "{label}: tied from {from:.1} m to {to:.1} m along its road it would have {wanted} points, a line holds {MOST_POINTS}: tie it along a shorter stretch (two lines can share the road)"
        )));
    }
    let mut points: Vec<LinePoint> = Vec::with_capacity(wanted);
    for &side in sides {
        for piece in &kept {
            let (p, q) = *piece;
            let count = steps(piece);
            for k in 0..=count {
                let way = p + (q - p) * k as f64 / count as f64;
                let at = road.place(side, way, f64::from(tie.distance) / MM);
                let mut point =
                    LinePoint::new((at[0] * MM).round() as i32, (at[1] * MM).round() as i32);
                // Each piece after the line's first starts a run of its own.
                point.gap = !points.is_empty() && k == 0;
                points.push(point);
            }
        }
    }
    let mut notes = Vec::new();
    if cut > 0 {
        notes.push(format!(
            "{label}: cut at {cut} junction mouth(s) or ford(s) of its road, it stands on both sides and not in them"
        ));
    }
    if !short.is_empty() {
        notes.push(format!(
            "{label}: {} piece(s) shorter than {LEAST_PIECE} m left out between the cuts",
            short.len()
        ));
    }
    Ok(Tied { points, notes })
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
        };
        assert_eq!(
            retie(&fits, &tied[0], "wall").unwrap().points.len(),
            MOST_POINTS
        );
        let long = Tie {
            to: fits.to + 1000,
            ..fits
        };
        let why = retie(&long, &tied[0], "wall").unwrap_err().0;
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
        let made = retie(&tie, &tied[0], "wall").unwrap();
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
        let one = retie(&right, &tied[0], "wall").unwrap().points;
        let left = retie(
            &Tie {
                side: TieSide::Left,
                ..right
            },
            &tied[0],
            "wall",
        )
        .unwrap()
        .points;
        let made = retie(&both, &tied[0], "wall").unwrap().points;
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
        let before = retie(&tie, &worked(&[along_x(1, 100, 600, true)])[0], "wall").unwrap();
        let after = retie(&tie, &worked(&[along_x(1, 110, 600, true)])[0], "wall").unwrap();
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
        let made = retie(&tie, &worked(&roads)[0], "wall").unwrap();
        let (first, last) = (
            made.points[0].metres(),
            made.points[made.points.len() - 1].metres(),
        );
        assert!((first[0] - 100.0).abs() < 0.01 && (last[0] - 220.0).abs() < 0.01);
        let beyond = Tie { to: 700_000, ..tie };
        assert!(retie(&beyond, &worked(&roads)[0], "wall").is_err());
    }

    #[test]
    fn a_line_is_cut_where_a_road_meets_its_road() {
        let roads = [along_x(1, 100, 600, true), {
            let mut side = Line::new(2, Spec::Road(road(false)));
            side.points = vec![
                LinePoint::new(300_000, 100_000),
                LinePoint::new(300_000, 200_000),
                LinePoint::new(300_000, 300_000),
            ];
            (side, road(false))
        }];
        let tied = worked(&roads);
        let cuts = tied[0].cuts();
        assert_eq!(cuts.len(), 1);
        assert!(cuts[0].0 < 300.0 && cuts[0].1 > 300.0);
        let tie = Tie::along_all(1, RoadSide::Left, tied[0].length(), 3000);
        let made = retie(&tie, &tied[0], "wall").unwrap();
        let starts: Vec<usize> = (0..made.points.len())
            .filter(|&k| made.points[k].gap)
            .collect();
        assert_eq!(starts.len(), 1);
        let (before, after) = (
            made.points[starts[0] - 1].metres()[0],
            made.points[starts[0]].metres()[0],
        );
        assert!((before - cuts[0].0).abs() < 0.01 && (after - cuts[0].1).abs() < 0.01);
        assert!(made.notes.iter().any(|n| n.contains("cut at 1")));
        // The side road itself has its own mouth where it meets the main road.
        assert_eq!(tied[1].cuts().len(), 1);
    }

    #[test]
    fn a_line_over_a_ford_is_cut_there() {
        let mut roads = [along_x(1, 100, 600, true)];
        roads[0].0.points[1].ford = Some(super::super::road_ford::Ford {
            water: look(5),
            ..super::super::road_ford::Ford::default()
        });
        let tied = worked(&roads);
        assert_eq!(tied[0].cuts().len(), 1);
        let tie = Tie::along_all(1, RoadSide::Right, tied[0].length(), 3000);
        let made = retie(&tie, &tied[0], "wall").unwrap();
        assert_eq!(made.points.iter().filter(|p| p.gap).count(), 1);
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
