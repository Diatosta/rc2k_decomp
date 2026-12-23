//! Where the route of a stage's main road lies along its line: the start line, the finish line and
//! the checkpoints between and around them.
//!
//! The route is the game's chain of checkpoints, about a tile apart: `RUN_UP` of them before the
//! start line (the cars of a race start that many back at the most: a car starts its number halved
//! checkpoints before the start line), the timed stretch, and `RUN_OUT` after the finish line (where
//! a car slows down). A road line lays them one of two ways (`RoadEnds`):
//!
//! - `PastPoints` (what a line from before this choice has): the start line is on the first point
//!   and the finish line on the last, and the road goes on straight beyond both for the run-up and
//!   the run-out;
//! - `AtPoints`: the road ends at the line's first and last points, and the run-up and the run-out
//!   are inside the line. The start line is a run-up's length after the first point and the finish
//!   line a run-out's length before the last, unless a point is marked as the start or the finish
//!   (`RouteEnd`), which then is. A line too short for that is refused with the length it needs.

use super::new_stage::{LEAST_SPAN, MOST_SPAN, RUN_OUT, RUN_UP, TILE};
use serde::{Deserialize, Serialize};

/// The metres between two checkpoints, about.
const STEP: f64 = TILE as f64;
/// How much short of the room a run-up or a run-out needs is still room enough, in metres (what the
/// sums of the ways along leave over).
const ROOM_SLACK: f64 = 1.0e-6;

/// How a main road's ends lie against its line's first and last points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadEnds {
    /// The start line on the first point, the finish line on the last, the run-up and the run-out
    /// laid straight on beyond them. What a lines file that does not say has.
    #[default]
    PastPoints,
    /// The road ends at the first and last points; the run-up and the run-out are inside the line.
    AtPoints,
}

impl RoadEnds {
    pub fn is_default(&self) -> bool {
        *self == RoadEnds::PastPoints
    }
}

/// The end of the route a point of the main road is marked as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouteEnd {
    /// The start line is here.
    Start,
    /// The finish line is here.
    Finish,
}

impl RouteEnd {
    /// The other end (a road turned round has its start where its finish was).
    pub fn other(self) -> Self {
        match self {
            RouteEnd::Start => RouteEnd::Finish,
            RouteEnd::Finish => RouteEnd::Start,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RouteEnd::Start => "start line",
            RouteEnd::Finish => "finish line",
        }
    }
}

/// Where the route lies along the main road: the way of its start line (metres along the line from
/// its first point), the checkpoints between the start and the finish line and the metres between
/// two checkpoints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutePlan {
    pub start: f64,
    pub span: usize,
    pub step: f64,
}

impl RoutePlan {
    /// The way of the finish line.
    pub fn finish(&self) -> f64 {
        self.start + self.length()
    }

    /// The metres between the start line and the finish line.
    pub fn length(&self) -> f64 {
        self.span as f64 * self.step
    }

    /// How many checkpoints the route has: the run-up, the timed stretch and the run-out.
    pub fn count(&self) -> usize {
        RUN_UP + self.span + RUN_OUT + 1
    }

    /// The way of checkpoint `k` (the start line is checkpoint `RUN_UP`).
    pub fn checkpoint_way(&self, k: usize) -> f64 {
        self.start + (k as f64 - RUN_UP as f64) * self.step
    }
}

/// The ways a main road `total` metres long between its first and last points is laid between,
/// with checkpoints about `step` metres apart: with its ends past its points, from its run-up's
/// start before the first point to its run-out's end after the last; at its points, between them.
pub fn laid_range(total: f64, ends: RoadEnds, step: f64) -> (f64, f64) {
    match ends {
        RoadEnds::PastPoints => (-(RUN_UP as f64) * step, total + RUN_OUT as f64 * step),
        RoadEnds::AtPoints => (0.0, total),
    }
}

/// Why the main road `label`, `length` metres long between its points with its ends as `ends`, is
/// not as long as a stage's route.
pub fn length_problem(label: &str, length: f64, ends: RoadEnds) -> String {
    let inside = inside_checkpoints(ends);
    format!(
        "{label} is {length:.0} m long: a stage's main road is {:.0} m to {:.0} m{} (the checkpoints a stage holds)",
        (LEAST_SPAN + inside) as f64 * STEP,
        (MOST_SPAN + inside) as f64 * STEP,
        if inside > 0 {
            " with its run-up and run-out between its points"
        } else {
            ""
        }
    )
}

/// The checkpoints of the run-up and the run-out that lie between a main road's points when its
/// ends are as `ends`.
pub fn inside_checkpoints(ends: RoadEnds) -> usize {
    match ends {
        RoadEnds::PastPoints => 0,
        RoadEnds::AtPoints => RUN_UP + RUN_OUT,
    }
}

/// The start and finish lines placed by hand, as ways along the line (metres from its first
/// point).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placed {
    pub start: Option<f64>,
    pub finish: Option<f64>,
}

/// Where the route of the main road `label`, `total` metres long between its first and last
/// points, lies; refused, with the length needed or the metres to move a placed line, when the
/// line has no room for it.
pub fn plan(label: &str, total: f64, ends: RoadEnds, placed: Placed) -> Result<RoutePlan, String> {
    let least = |checkpoints: usize| checkpoints as f64 * STEP;
    let in_range = |span: i64, length: f64| -> Result<usize, String> {
        if span < LEAST_SPAN as i64 {
            return Err(format!(
                "{label}: the start and the finish line are {length:.0} m apart, a stage's are at least {:.0} m apart (the checkpoints a stage holds)",
                least(LEAST_SPAN)
            ));
        }
        if span > MOST_SPAN as i64 {
            return Err(format!(
                "{label}: the start and the finish line are {length:.0} m apart, a stage's are at most {:.0} m apart (the checkpoints a stage holds)",
                least(MOST_SPAN)
            ));
        }
        Ok(span as usize)
    };
    match ends {
        RoadEnds::PastPoints => {
            if let Some(end) = [
                placed.start.map(|_| RouteEnd::Start),
                placed.finish.map(|_| RouteEnd::Finish),
            ]
            .into_iter()
            .flatten()
            .next()
            {
                return Err(format!(
                    "{label}: a point is marked as the {}, but the road's start and finish are its first and last points (tick \"Road ends at its points\" in the road's settings to place them)",
                    end.name()
                ));
            }
            let span = (total / STEP).round() as i64;
            if !(LEAST_SPAN as i64..=MOST_SPAN as i64).contains(&span) {
                return Err(length_problem(label, total, RoadEnds::PastPoints));
            }
            let span = span as usize;
            Ok(RoutePlan {
                start: 0.0,
                span,
                step: total / span as f64,
            })
        }
        RoadEnds::AtPoints => at_points(label, total, placed, in_range),
    }
}

/// `plan` for a road that ends at its points.
fn at_points(
    label: &str,
    total: f64,
    placed: Placed,
    in_range: impl Fn(i64, f64) -> Result<usize, String>,
) -> Result<RoutePlan, String> {
    let up = RUN_UP as f64;
    let out = RUN_OUT as f64;
    let round = |metres: f64| (metres / STEP).round() as i64;
    // The checkpoints between the start line and the finish line, and between two.
    let (start, span, step) = match (placed.start, placed.finish) {
        (None, None) => {
            // The whole line is the route: its first checkpoint on the first point, its last on
            // the last.
            let span = round(total) - (RUN_UP + RUN_OUT) as i64;
            if span < LEAST_SPAN as i64 {
                let need = (LEAST_SPAN + RUN_UP + RUN_OUT) as f64 * STEP;
                return Err(format!(
                    "{label} is {total:.0} m long: with its run-up ({RUN_UP} checkpoints, about {:.0} m after its first point) and its run-out ({RUN_OUT}, about {:.0} m before its last) between its points it must be at least {need:.0} m long: draw it {:.0} m longer",
                    up * STEP,
                    out * STEP,
                    (need - total).max(1.0)
                ));
            }
            let span = in_range(span, total - (up + out) * STEP)?;
            let step = total / (span + RUN_UP + RUN_OUT) as f64;
            (up * step, span, step)
        }
        (Some(start), None) => {
            let after = total - start;
            let span = round(after) - RUN_OUT as i64;
            if span < LEAST_SPAN as i64 {
                let need = (LEAST_SPAN + RUN_OUT) as f64 * STEP;
                return Err(format!(
                    "{label}: the start line is {after:.0} m before the line's last point: with the run-out ({RUN_OUT} checkpoints, about {:.0} m) before the last point it must be at least {need:.0} m before it: move the start line {:.0} m back or draw the line on",
                    out * STEP,
                    (need - after).max(1.0)
                ));
            }
            let span = in_range(span, after - out * STEP)?;
            let step = after / (span + RUN_OUT) as f64;
            (start, span, step)
        }
        (None, Some(finish)) => {
            let span = round(finish) - RUN_UP as i64;
            if span < LEAST_SPAN as i64 {
                let need = (LEAST_SPAN + RUN_UP) as f64 * STEP;
                return Err(format!(
                    "{label}: the finish line is {finish:.0} m after the line's first point: with the run-up ({RUN_UP} checkpoints, about {:.0} m) after the first point it must be at least {need:.0} m after it: move the finish line {:.0} m on or draw the line further back",
                    up * STEP,
                    (need - finish).max(1.0)
                ));
            }
            let span = in_range(span, finish - up * STEP)?;
            let step = finish / (span + RUN_UP) as f64;
            (finish - span as f64 * step, span, step)
        }
        (Some(start), Some(finish)) => {
            if finish <= start {
                return Err(format!(
                    "{label}: the start line ({start:.0} m along the line) is not before the finish line ({finish:.0} m along it): mark them the other way round or turn the road round"
                ));
            }
            let length = finish - start;
            let span = in_range(round(length), length)?;
            (start, span, length / span as f64)
        }
    };
    let route = RoutePlan { start, span, step };
    let before = route.checkpoint_way(0);
    if before < -ROOM_SLACK {
        return Err(format!(
            "{label}: the start line is {start:.1} m after the line's first point, and its run-up ({RUN_UP} checkpoints) needs {:.1} m before it: move the start line {:.1} m on or draw the line further back",
            up * step,
            -before
        ));
    }
    let after = total - route.checkpoint_way(route.count() - 1);
    if after < -ROOM_SLACK {
        return Err(format!(
            "{label}: the finish line is {:.1} m before the line's last point, and its run-out ({RUN_OUT} checkpoints) needs {:.1} m after it: move the finish line {:.1} m back or draw the line on",
            total - route.finish(),
            out * step,
            -after
        ));
    }
    Ok(route)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = "Road 1";

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1.0e-9
    }

    #[test]
    fn a_road_past_its_points_starts_on_the_first_and_finishes_on_the_last() {
        let route = plan(LABEL, 800.0, RoadEnds::PastPoints, Placed::default()).unwrap();
        assert_eq!((route.span, route.step), (100, 8.0));
        assert!(near(route.start, 0.0) && near(route.finish(), 800.0));
        assert!(near(route.checkpoint_way(0), -56.0));
        assert!(near(route.checkpoint_way(route.count() - 1), 856.0));
        let (from, to) = laid_range(800.0, RoadEnds::PastPoints, route.step);
        assert!(near(from, -56.0) && near(to, 856.0));
    }

    #[test]
    fn a_road_past_its_points_takes_no_placed_start_or_finish() {
        for placed in [
            Placed {
                start: Some(100.0),
                finish: None,
            },
            Placed {
                start: None,
                finish: Some(500.0),
            },
        ] {
            let why = plan(LABEL, 800.0, RoadEnds::PastPoints, placed).unwrap_err();
            assert!(why.contains("Road ends at its points"), "{why}");
        }
    }

    #[test]
    fn a_road_at_its_points_has_its_run_up_and_run_out_inside_the_line() {
        let total = 803.0;
        let route = plan(LABEL, total, RoadEnds::AtPoints, Placed::default()).unwrap();
        // 100 checkpoint steps along the whole line: 7 of run-up, 86 timed, 7 of run-out.
        assert_eq!(route.span, 86);
        assert!(near(route.step, total / 100.0));
        assert!(near(route.checkpoint_way(0), 0.0));
        assert!(near(route.checkpoint_way(route.count() - 1), total));
        assert!(near(route.start, 7.0 * route.step));
        assert!(near(route.finish(), total - 7.0 * route.step));
        let (from, to) = laid_range(total, RoadEnds::AtPoints, route.step);
        assert!(near(from, 0.0) && near(to, total));
    }

    #[test]
    fn a_line_too_short_for_the_run_up_and_run_out_is_refused_with_the_length_it_needs() {
        // 22 steps of 8 m are the least: 7 + 8 + 7.
        assert!(plan(LABEL, 176.0, RoadEnds::AtPoints, Placed::default()).is_ok());
        let why = plan(LABEL, 150.0, RoadEnds::AtPoints, Placed::default()).unwrap_err();
        assert!(
            why.contains("at least 176 m") && why.contains("26 m longer"),
            "{why}"
        );
        // The same road past its points has room (its run-up and run-out are added).
        assert!(plan(LABEL, 150.0, RoadEnds::PastPoints, Placed::default()).is_ok());
    }

    #[test]
    fn a_placed_start_keeps_its_place_and_the_finish_is_a_run_out_before_the_end() {
        let placed = Placed {
            start: Some(200.0),
            finish: None,
        };
        let route = plan(LABEL, 1000.0, RoadEnds::AtPoints, placed).unwrap();
        assert!(near(route.start, 200.0));
        assert!(near(route.checkpoint_way(route.count() - 1), 1000.0));
        assert_eq!(route.span, 93);
        assert!(near(route.step, 8.0));
    }

    #[test]
    fn a_placed_finish_keeps_its_place_and_the_start_is_a_run_up_after_the_first_point() {
        let placed = Placed {
            start: None,
            finish: Some(600.0),
        };
        let route = plan(LABEL, 1000.0, RoadEnds::AtPoints, placed).unwrap();
        assert!(near(route.finish(), 600.0));
        assert!(near(route.checkpoint_way(0), 0.0));
        assert!(near(route.start, 56.0));
    }

    #[test]
    fn both_placed_lay_the_timed_stretch_between_them_and_the_rest_is_left_over() {
        let placed = Placed {
            start: Some(100.0),
            finish: Some(500.0),
        };
        let route = plan(LABEL, 1000.0, RoadEnds::AtPoints, placed).unwrap();
        assert!(near(route.start, 100.0) && near(route.finish(), 500.0));
        assert_eq!(route.span, 50);
        assert!(route.checkpoint_way(0) > 0.0);
        assert!(route.checkpoint_way(route.count() - 1) < 1000.0);
    }

    #[test]
    fn a_placed_line_with_no_room_for_its_run_up_or_run_out_is_refused_with_the_metres_to_move() {
        let early = Placed {
            start: Some(30.0),
            finish: Some(500.0),
        };
        let why = plan(LABEL, 1000.0, RoadEnds::AtPoints, early).unwrap_err();
        assert!(
            why.contains("run-up") && why.contains("move the start line"),
            "{why}"
        );
        let late = Placed {
            start: Some(100.0),
            finish: Some(980.0),
        };
        let why = plan(LABEL, 1000.0, RoadEnds::AtPoints, late).unwrap_err();
        assert!(
            why.contains("run-out") && why.contains("move the finish line"),
            "{why}"
        );
        let start_too_late = Placed {
            start: Some(950.0),
            finish: None,
        };
        let why = plan(LABEL, 1000.0, RoadEnds::AtPoints, start_too_late).unwrap_err();
        assert!(why.contains("at least 120 m before it"), "{why}");
        let finish_too_early = Placed {
            start: None,
            finish: Some(60.0),
        };
        let why = plan(LABEL, 1000.0, RoadEnds::AtPoints, finish_too_early).unwrap_err();
        assert!(why.contains("at least 120 m after it"), "{why}");
    }

    #[test]
    fn a_start_after_the_finish_is_refused() {
        let placed = Placed {
            start: Some(600.0),
            finish: Some(300.0),
        };
        let why = plan(LABEL, 1000.0, RoadEnds::AtPoints, placed).unwrap_err();
        assert!(why.contains("not before the finish line"), "{why}");
    }

    #[test]
    fn a_route_end_turned_round_is_the_other() {
        assert_eq!(RouteEnd::Start.other(), RouteEnd::Finish);
        assert_eq!(RouteEnd::Finish.other(), RouteEnd::Start);
    }
}
