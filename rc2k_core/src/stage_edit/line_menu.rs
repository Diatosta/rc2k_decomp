//! The right-click menu of the Lines tool: what a right click there is on (a point of the line being
//! edited, a line's curve, or the ground), the commands of the table the menu lists for each, and
//! why one of them cannot be run on the line and the points chosen (greyed with that reason). The
//! editor runs them; the rules that do not depend on the view are here.

use super::commands::Cmd;
use super::favourites::Clicked;
use super::junction_place::{self, Junction, Side};
use super::lines::{Line, Spec};
use super::road_line::Road;
use super::road_route::{RoadEnds, RouteEnd};
use std::collections::BTreeSet;

/// The menu on a point of the line being edited, in order.
pub const ON_POINT: [Cmd; 15] = [
    Cmd::PointSplit,
    Cmd::PointStartLine,
    Cmd::PointFinishLine,
    Cmd::JunctionTLeft,
    Cmd::JunctionTRight,
    Cmd::JunctionForkLeft,
    Cmd::JunctionForkRight,
    Cmd::JunctionCrossroads,
    Cmd::JunctionSquareLeft,
    Cmd::JunctionSquareRight,
    Cmd::SideRoadHere,
    Cmd::SectionHere,
    Cmd::BendRadius,
    Cmd::DeletePoints,
    Cmd::PointBox,
];

/// The menu on a line's curve, in order.
pub const ON_LINE: [Cmd; 8] = [
    Cmd::JoinLines,
    Cmd::ReverseLine,
    Cmd::ApplyLine,
    Cmd::TakeLineAway,
    Cmd::SelectWholeLine,
    Cmd::WallAlongRoad,
    Cmd::TieStartHere,
    Cmd::TieEndHere,
];

/// The menu on the ground, in order: a new line of each kind started where it was clicked.
pub const ON_GROUND: [Cmd; 4] = [
    Cmd::StartRoad,
    Cmd::StartWalls,
    Cmd::StartPoles,
    Cmd::StartStream,
];

/// The commands the Lines tool's menu lists on what was right-clicked.
pub fn commands(clicked: Clicked) -> &'static [Cmd] {
    match clicked {
        Clicked::LinePoint => &ON_POINT,
        Clicked::Line => &ON_LINE,
        _ => &ON_GROUND,
    }
}

/// What a right click in the Lines tool is on: a point of the line being edited (its number, when
/// one is within reach of the click), else a line's curve (when one is), else the ground.
pub fn clicked(point: Option<usize>, curve: bool) -> Clicked {
    match (point, curve) {
        (Some(_), _) => Clicked::LinePoint,
        (None, true) => Clicked::Line,
        (None, false) => Clicked::Ground,
    }
}

/// The junction and the side a junction command places, when it is one.
pub fn junction_of(cmd: Cmd) -> Option<(Junction, Side)> {
    Some(match cmd {
        Cmd::JunctionTLeft => (Junction::T, Side::Left),
        Cmd::JunctionTRight => (Junction::T, Side::Right),
        Cmd::JunctionForkLeft => (Junction::Fork, Side::Left),
        Cmd::JunctionForkRight => (Junction::Fork, Side::Right),
        // A crossroads has a side road on both sides: the side does not count.
        Cmd::JunctionCrossroads => (Junction::Crossroads, Side::Right),
        Cmd::JunctionSquareLeft => (Junction::SquareCorner, Side::Left),
        Cmd::JunctionSquareRight => (Junction::SquareCorner, Side::Right),
        _ => return None,
    })
}

/// The route end a command marks, when it is one.
pub fn route_end_of(cmd: Cmd) -> Option<RouteEnd> {
    match cmd {
        Cmd::PointStartLine => Some(RouteEnd::Start),
        Cmd::PointFinishLine => Some(RouteEnd::Finish),
        _ => None,
    }
}

/// What a new line started from the ground's menu is called there (the table's label says the next
/// click starts one; the menu starts it where it was clicked).
pub fn ground_label(cmd: Cmd) -> Option<&'static str> {
    match cmd {
        Cmd::StartRoad => Some("Start a road line here"),
        Cmd::StartWalls => Some("Start a wall line here"),
        Cmd::StartPoles => Some("Start a pole line here"),
        Cmd::StartStream => Some("Start a stream line here"),
        _ => None,
    }
}

/// The lines, the line being edited and its chosen points.
#[derive(Clone, Copy, Debug)]
pub struct Chosen<'a> {
    pub lines: &'a [Line],
    pub current: Option<u32>,
    pub points: &'a BTreeSet<usize>,
}

impl<'a> Chosen<'a> {
    fn line(&self) -> Result<&'a Line, String> {
        let lines = self.lines;
        self.current
            .and_then(|id| lines.iter().find(|l| l.id == id))
            .ok_or_else(|| "no line is chosen: click a line first".to_owned())
    }

    /// The road line being edited and its one chosen point.
    fn road_point(&self) -> Result<(&'a Line, Road, usize), String> {
        let line = self.line()?;
        let Spec::Road(road) = line.spec else {
            return Err(format!("{} is not a road line", line.label()));
        };
        let mut chosen = self.points.iter();
        match (chosen.next(), chosen.next()) {
            (Some(&k), None) if k < line.points.len() => Ok((line, road, k)),
            (None, _) => Err("choose a point of the road line first".to_owned()),
            _ => Err("choose one point only".to_owned()),
        }
    }

    /// The main road being edited and its one chosen point.
    fn main_point(&self) -> Result<(&'a Line, Road, usize), String> {
        let (line, road, k) = self.road_point()?;
        if !road.main {
            return Err(
                "only the main road has a start, a finish and splits (a secondary road is not timed)"
                    .to_owned(),
            );
        }
        Ok((line, road, k))
    }
}

/// Why the Lines tool's command `cmd` cannot be run on `chosen`, or `None`. Only the commands of
/// the point's and the line's menus that are this module's own are judged here; any other gives
/// `None` (the editor has its rule).
pub fn why_not(cmd: Cmd, chosen: &Chosen) -> Option<String> {
    let why = |r: Result<(), String>| r.err();
    match cmd {
        Cmd::PointSplit => why(chosen.main_point().and_then(|(line, _, k)| {
            if k == 0 || k + 1 == line.points.len() {
                Err("the start and the finish are timed places already: choose a point between them"
                    .to_owned())
            } else {
                Ok(())
            }
        })),
        Cmd::PointStartLine | Cmd::PointFinishLine => {
            why(chosen.main_point().and_then(|(_, road, _)| {
                if road.ends == RoadEnds::AtPoints {
                    Ok(())
                } else {
                    Err("the road's start and finish are its first and last points: tick \"Road ends at its points\" in the Road tab to place them".to_owned())
                }
            }))
        }
        Cmd::JunctionTLeft
        | Cmd::JunctionTRight
        | Cmd::JunctionForkLeft
        | Cmd::JunctionForkRight
        | Cmd::JunctionCrossroads
        | Cmd::JunctionSquareLeft
        | Cmd::JunctionSquareRight => match chosen.road_point() {
            Err(why) => Some(why),
            Ok((line, _, k)) => {
                let (junction, side) = junction_of(cmd)?;
                junction_place::refusal(chosen.lines, line.id, k, junction, side)
            }
        },
        Cmd::SideRoadHere => why(chosen.road_point().map(|_| ())),
        Cmd::SectionHere => why(chosen.road_point().and_then(|(line, _, k)| {
            if line.section_from(k).is_some() {
                Err("a section starts at this point already: its Section tab has its looks".to_owned())
            } else {
                Ok(())
            }
        })),
        Cmd::BendRadius => why(chosen.road_point().and_then(|(line, _, k)| {
            if k == 0 || k + 1 == line.points.len() {
                Err("a line's end has no bend: choose a point between its ends".to_owned())
            } else if line.points[k].corner.is_some() {
                Err("the point is a square junction corner: it has a kerb radius, not a bend".to_owned())
            } else {
                Ok(())
            }
        })),
        Cmd::DeletePoints => why(chosen.line().and_then(|line| {
            if chosen.points.is_empty() {
                Err("choose points first (click one, or drag a box over some)".to_owned())
            } else if line.tie.is_some() {
                Err("the line is tied to a road, its points are worked out from it: untie it first"
                    .to_owned())
            } else {
                Ok(())
            }
        })),
        Cmd::TakeLineAway => why(chosen.line().map(|_| ())),
        Cmd::SelectWholeLine => why(chosen.line().and_then(|line| {
            if line.points.is_empty() {
                Err("the line has no points".to_owned())
            } else {
                Ok(())
            }
        })),
        Cmd::TieStartHere | Cmd::TieEndHere => why(chosen.line().and_then(|line| {
            if line.tie.is_none() {
                Err(format!(
                    "{} is not tied to a road: choose a tied line, then right-click it or its road",
                    line.label()
                ))
            } else {
                Ok(())
            }
        })),
        Cmd::WallAlongRoad => why(chosen.line().and_then(|line| {
            if !matches!(line.spec, Spec::Road(_)) {
                Err(format!(
                    "{} is not a road line: right-click a road line",
                    line.label()
                ))
            } else if line.points.len() < 2 {
                Err("the road line has no road yet: give it a second point".to_owned())
            } else {
                Ok(())
            }
        })),
        _ => None,
    }
}

/// What a switch of the point's menu is called now: one already on says it takes it off.
pub fn label_now(cmd: Cmd, chosen: &Chosen) -> Option<&'static str> {
    let (line, _, k) = chosen.main_point().ok()?;
    let p = line.points[k];
    match cmd {
        Cmd::PointSplit if p.split => Some("No split here"),
        Cmd::PointStartLine if p.route_end == Some(RouteEnd::Start) => {
            Some("Start line back to its run-up")
        }
        Cmd::PointFinishLine if p.route_end == Some(RouteEnd::Finish) => {
            Some("Finish line back to its run-out")
        }
        _ => None,
    }
}

/// Whether the switch `cmd` (a split, a start or a finish line) is on at the chosen point: the
/// command then takes it off.
pub fn is_on(cmd: Cmd, chosen: &Chosen) -> bool {
    label_now(cmd, chosen).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::favourites::applies;
    use crate::stage_edit::lines::{LinePoint, Wall};

    fn road(id: u32, main: bool, ends: RoadEnds, points: &[(i32, i32)]) -> Line {
        let mut line = Line::new(
            id,
            Spec::Road(Road {
                main,
                ends,
                ..Road::default()
            }),
        );
        line.points = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        line
    }

    fn straight(main: bool, ends: RoadEnds) -> Line {
        road(
            1,
            main,
            ends,
            &[
                (0, 0),
                (50_000, 0),
                (100_000, 0),
                (150_000, 0),
                (200_000, 0),
            ],
        )
    }

    fn at(lines: &[Line], points: &[usize]) -> (Vec<Line>, BTreeSet<usize>) {
        (lines.to_vec(), points.iter().copied().collect())
    }

    #[test]
    fn each_menu_lists_commands_about_what_was_clicked() {
        for (clicked, list) in [
            (Clicked::LinePoint, &ON_POINT[..]),
            (Clicked::Line, &ON_LINE[..]),
            (Clicked::Ground, &ON_GROUND[..]),
        ] {
            assert_eq!(commands(clicked), list);
            for &cmd in list {
                assert!(applies(cmd, clicked), "{cmd:?} on {clicked:?}");
            }
        }
        assert_eq!(commands(Clicked::Face), &ON_GROUND[..]);
        assert_eq!(clicked(Some(3), true), Clicked::LinePoint);
        assert_eq!(clicked(None, true), Clicked::Line);
        assert_eq!(clicked(None, false), Clicked::Ground);
        for cmd in ON_GROUND {
            assert!(ground_label(cmd).is_some_and(|l| l.ends_with("line here")));
        }
        assert_eq!(
            junction_of(Cmd::JunctionForkLeft),
            Some((Junction::Fork, Side::Left))
        );
        assert_eq!(junction_of(Cmd::SideRoadHere), None);
    }

    #[test]
    fn a_split_and_the_route_ends_need_one_inner_point_of_the_main_road() {
        let (lines, mid) = at(&[straight(true, RoadEnds::AtPoints)], &[2]);
        let chosen = Chosen {
            lines: &lines,
            current: Some(1),
            points: &mid,
        };
        for cmd in [Cmd::PointSplit, Cmd::PointStartLine, Cmd::PointFinishLine] {
            assert_eq!(why_not(cmd, &chosen), None, "{cmd:?}");
        }
        // An end is a timed place already.
        let end = BTreeSet::from([0]);
        let on_end = Chosen {
            points: &end,
            ..chosen
        };
        assert!(why_not(Cmd::PointSplit, &on_end).is_some_and(|w| w.contains("between them")));
        // Two points, none, or no line.
        let two = BTreeSet::from([1, 2]);
        assert_eq!(
            why_not(
                Cmd::PointSplit,
                &Chosen {
                    points: &two,
                    ..chosen
                }
            )
            .as_deref(),
            Some("choose one point only")
        );
        let none = BTreeSet::new();
        assert!(
            why_not(
                Cmd::PointSplit,
                &Chosen {
                    points: &none,
                    ..chosen
                }
            )
            .is_some()
        );
        assert!(
            why_not(
                Cmd::PointSplit,
                &Chosen {
                    current: None,
                    ..chosen
                }
            )
            .is_some()
        );
        // A secondary road is not timed; a road past its points has no start to place.
        let (side, _) = at(&[straight(false, RoadEnds::AtPoints)], &[2]);
        let secondary = Chosen {
            lines: &side,
            ..chosen
        };
        assert!(why_not(Cmd::PointSplit, &secondary).is_some_and(|w| w.contains("main road")));
        let (past, _) = at(&[straight(true, RoadEnds::PastPoints)], &[2]);
        let past = Chosen {
            lines: &past,
            ..chosen
        };
        assert!(why_not(Cmd::PointStartLine, &past).is_some_and(|w| w.contains("Road ends")));
        assert_eq!(why_not(Cmd::PointSplit, &past), None);
    }

    #[test]
    fn a_switch_that_is_on_says_it_takes_it_off() {
        let mut line = straight(true, RoadEnds::AtPoints);
        line.points[2].split = true;
        line.points[1].route_end = Some(RouteEnd::Start);
        let lines = vec![line];
        let two = BTreeSet::from([2]);
        let chosen = Chosen {
            lines: &lines,
            current: Some(1),
            points: &two,
        };
        assert_eq!(label_now(Cmd::PointSplit, &chosen), Some("No split here"));
        assert!(is_on(Cmd::PointSplit, &chosen));
        assert!(!is_on(Cmd::PointStartLine, &chosen));
        let one = BTreeSet::from([1]);
        let first = Chosen {
            points: &one,
            ..chosen
        };
        assert_eq!(
            label_now(Cmd::PointStartLine, &first),
            Some("Start line back to its run-up")
        );
        assert_eq!(label_now(Cmd::PointSplit, &first), None);
    }

    #[test]
    fn the_road_point_commands_are_refused_off_a_road_and_on_an_end() {
        let mut wall = Line::new(1, Spec::Wall(Wall::default()));
        wall.points = vec![LinePoint::new(0, 0), LinePoint::new(9000, 0)];
        let (walls, one) = at(&[wall], &[1]);
        let on_wall = Chosen {
            lines: &walls,
            current: Some(1),
            points: &one,
        };
        for cmd in [
            Cmd::JunctionTLeft,
            Cmd::SideRoadHere,
            Cmd::SectionHere,
            Cmd::BendRadius,
        ] {
            assert!(
                why_not(cmd, &on_wall).is_some_and(|w| w.contains("not a road line")),
                "{cmd:?}"
            );
        }
        // A wall's points can be deleted and the wall taken away or chosen whole.
        for cmd in [Cmd::DeletePoints, Cmd::TakeLineAway, Cmd::SelectWholeLine] {
            assert_eq!(why_not(cmd, &on_wall), None, "{cmd:?}");
        }
        let (roads, end) = at(&[straight(true, RoadEnds::AtPoints)], &[4]);
        let on_end = Chosen {
            lines: &roads,
            current: Some(1),
            points: &end,
        };
        assert!(why_not(Cmd::BendRadius, &on_end).is_some_and(|w| w.contains("end")));
        assert_eq!(why_not(Cmd::SideRoadHere, &on_end), None);
        // Section 1 starts at point 1: a new section is offered elsewhere.
        let first = BTreeSet::from([0]);
        assert!(
            why_not(
                Cmd::SectionHere,
                &Chosen {
                    points: &first,
                    ..on_end
                }
            )
            .is_some()
        );
        assert_eq!(why_not(Cmd::SectionHere, &on_end), None);
        // The junctions take the palette's own refusals (none on a line's end).
        assert!(why_not(Cmd::JunctionCrossroads, &on_end).is_some());
        let mid = BTreeSet::from([2]);
        assert_eq!(
            why_not(
                Cmd::JunctionTLeft,
                &Chosen {
                    points: &mid,
                    ..on_end
                }
            ),
            junction_place::refusal(&roads, 1, 2, Junction::T, Side::Left)
        );
        // Deleting needs chosen points.
        let none = BTreeSet::new();
        assert!(
            why_not(
                Cmd::DeletePoints,
                &Chosen {
                    points: &none,
                    ..on_end
                }
            )
            .is_some()
        );
    }
}
