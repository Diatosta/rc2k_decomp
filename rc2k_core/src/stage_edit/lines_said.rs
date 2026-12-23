//! What changed between two states of a stage's lines, in a few words: what an undo or a redo of a
//! line's step tells ("Road line 1: section started at point 6"), where "the lines changed" told
//! nothing.

use super::lines::{Line, LinePoint};
use super::road_route::RouteEnd;

/// The change from the lines `before` to the lines `after`, named by the first thing found to
/// differ: a line that came or went, then the first line whose points or settings differ. None:
/// they do not differ in anything said here (the same lines, points and settings).
pub fn changed(before: &[Line], after: &[Line]) -> Option<String> {
    let by_id = |lines: &[Line], id: u32| lines.iter().find(|l| l.id == id).cloned();
    let added: Vec<&Line> = after
        .iter()
        .filter(|l| by_id(before, l.id).is_none())
        .collect();
    let gone: Vec<&Line> = before
        .iter()
        .filter(|l| by_id(after, l.id).is_none())
        .collect();
    match (added.as_slice(), gone.as_slice()) {
        ([], []) => {}
        ([one], []) => return Some(format!("{} added", one.label())),
        ([], [one]) => return Some(format!("{} deleted", one.label())),
        // Two lines made one: the line that stays is told.
        ([], gone) => return Some(format!("{} lines deleted", gone.len())),
        (added, []) => return Some(format!("{} lines added", added.len())),
        (added, gone) => {
            return Some(format!(
                "{} lines added and {} deleted",
                added.len(),
                gone.len()
            ));
        }
    }
    after.iter().find_map(|line| {
        let was = by_id(before, line.id)?;
        let what = line_change(&was, line)?;
        Some(format!("{}: {what}", line.label()))
    })
}

/// What differs between two states of one line; none when its points, settings and tie are the
/// same.
fn line_change(was: &Line, now: &Line) -> Option<String> {
    if was.points.len() != now.points.len() {
        let (more, count) = (
            now.points.len() > was.points.len(),
            now.points.len().abs_diff(was.points.len()),
        );
        let word = if more { "added" } else { "deleted" };
        if count > 1 {
            return Some(format!("{count} points {word}"));
        }
        // The one point that came or went: the first place the two rows part.
        let (long, short) = if more {
            (&now.points, &was.points)
        } else {
            (&was.points, &now.points)
        };
        let at = (0..short.len())
            .find(|&k| place(&long[k]) != place(&short[k]))
            .unwrap_or(short.len());
        return Some(format!("point {} {word}", at + 1));
    }
    let differ: Vec<usize> = (0..now.points.len())
        .filter(|&k| was.points[k] != now.points[k])
        .collect();
    match differ.as_slice() {
        [] => {}
        [k] => return Some(point_change(&was.points[*k], &now.points[*k], k + 1)),
        many => {
            // The start or the finish line put on another point: the point it left differs too.
            let ends_only = many.iter().all(|&k| {
                let mut put = was.points[k];
                put.route_end = now.points[k].route_end;
                put == now.points[k]
            });
            let end_now = many
                .iter()
                .find_map(|&k| now.points[k].route_end.map(|end| (k, end)));
            if let (true, Some((k, end))) = (ends_only, end_now) {
                return Some(format!("{} moved to point {}", end_name(end), k + 1));
            }
            let moved_only = many.iter().all(|&k| {
                let mut put = was.points[k];
                (put.x, put.z) = place(&now.points[k]);
                put == now.points[k]
            });
            return Some(format!(
                "{} points {}",
                many.len(),
                if moved_only { "moved" } else { "changed" }
            ));
        }
    }
    if was.spec != now.spec {
        return Some("settings changed".to_owned());
    }
    (was.tie != now.tie).then(|| "its tie to a road changed".to_owned())
}

fn end_name(end: RouteEnd) -> &'static str {
    match end {
        RouteEnd::Start => "start line",
        RouteEnd::Finish => "finish line",
    }
}

fn place(point: &LinePoint) -> (i32, i32) {
    (point.x, point.z)
}

/// What differs between two states of point `number` (from 1), by the first of its parts found to
/// differ.
fn point_change(was: &LinePoint, now: &LinePoint, number: usize) -> String {
    let came = |on: bool| if on { "set" } else { "taken off" };
    if place(was) != place(now) {
        return format!("point {number} moved");
    }
    if was.section != now.section {
        return match (was.section.is_some(), now.section.is_some()) {
            (false, true) => format!("section started at point {number}"),
            (true, false) => format!("section at point {number} deleted"),
            _ => format!("section at point {number} changed"),
        };
    }
    if was.route_end != now.route_end {
        return match (was.route_end, now.route_end) {
            (_, Some(end)) => format!("{} at point {number}", end_name(end)),
            (Some(end), None) => format!("{} taken off point {number}", end_name(end)),
            (None, None) => format!("point {number} changed"),
        };
    }
    if was.split != now.split {
        return format!("split at point {number} {}", came(now.split));
    }
    if was.height != now.height {
        return match now.height {
            Some(mm) => format!(
                "height of point {number} fixed at {:.2} m",
                f64::from(mm) / 1000.0
            ),
            None => format!("height of point {number} let go"),
        };
    }
    if was.ford != now.ford {
        return match (was.ford.is_some(), now.ford.is_some()) {
            (false, true) => format!("ford made at point {number}"),
            (true, false) => format!("ford at point {number} deleted"),
            _ => format!("ford at point {number} changed"),
        };
    }
    if was.radius != now.radius || was.corner != now.corner {
        return format!("bend at point {number} changed");
    }
    if was.attach != now.attach {
        return format!(
            "point {number} {}",
            if now.attach.is_some() {
                "attached to a road"
            } else {
                "detached"
            }
        );
    }
    if was.attach_end != now.attach_end {
        return match now.attach_end {
            Some(at) => format!("point {number} attached to {}", at.label()),
            None => format!("point {number} detached"),
        };
    }
    format!("point {number} changed")
}

#[cfg(test)]
mod tests {
    use super::super::lines::{Spec, Wall};
    use super::super::road_line::Road;
    use super::*;

    fn road(id: u32, points: &[(i32, i32)]) -> Line {
        let mut line = Line::new(id, Spec::Road(Road::default()));
        line.points = points
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    fn base() -> Vec<Line> {
        vec![
            road(1, &[(0, 0), (50, 0), (100, 10), (150, 10)]),
            Line::new(2, Spec::Wall(Wall::default())),
        ]
    }

    /// The lines after `change` to the first line.
    fn with(change: impl Fn(&mut Line)) -> Vec<Line> {
        let mut lines = base();
        change(&mut lines[0]);
        lines
    }

    fn said(after: &[Line]) -> String {
        changed(&base(), after).unwrap()
    }

    #[test]
    fn lines_that_come_and_go_are_named() {
        assert_eq!(changed(&base(), &base()), None);
        let mut more = base();
        more.push(road(7, &[(0, 0)]));
        assert_eq!(said(&more), "Road line 7 added");
        assert_eq!(changed(&more, &base()).unwrap(), "Road line 7 deleted");
        assert_eq!(said(&base()[..1]), "Wall line 2 deleted");
        assert_eq!(changed(&[], &base()).unwrap(), "2 lines added");
    }

    #[test]
    fn a_points_change_is_named_by_what_changed_at_it() {
        assert_eq!(
            said(&with(|l| l.points[2].x += 500)),
            "Road line 1: point 3 moved"
        );
        assert_eq!(
            said(&with(|l| l.points[1].height = Some(12_000))),
            "Road line 1: height of point 2 fixed at 12.00 m"
        );
        let fixed = with(|l| l.points[1].height = Some(12_000));
        assert_eq!(
            changed(&fixed, &base()).unwrap(),
            "Road line 1: height of point 2 let go"
        );
        assert_eq!(
            said(&with(|l| l.points[2].route_end = Some(RouteEnd::Finish))),
            "Road line 1: finish line at point 3"
        );
        let ended = with(|l| l.points[2].route_end = Some(RouteEnd::Start));
        assert_eq!(
            changed(&ended, &base()).unwrap(),
            "Road line 1: start line taken off point 3"
        );
        // Moved from one point to another, two points differ: the line's new place is told.
        let moved = with(|l| l.points[1].route_end = Some(RouteEnd::Start));
        assert_eq!(
            changed(&ended, &moved).unwrap(),
            "Road line 1: start line moved to point 2"
        );
        assert_eq!(
            said(&with(|l| l.points[1].split = true)),
            "Road line 1: split at point 2 set"
        );
        let section = with(|l| l.points[1].section = l.section_from(0));
        assert_eq!(said(&section), "Road line 1: section started at point 2");
        assert_eq!(
            changed(&section, &base()).unwrap(),
            "Road line 1: section at point 2 deleted"
        );
        assert_eq!(
            said(&with(|l| l.points[1].radius = Some(20_000))),
            "Road line 1: bend at point 2 changed"
        );
    }

    #[test]
    fn points_added_deleted_and_moved_together_are_counted() {
        assert_eq!(
            said(&with(|l| l.points.insert(1, LinePoint::new(25_000, 0)))),
            "Road line 1: point 2 added"
        );
        assert_eq!(
            said(&with(|l| {
                l.points.pop();
            })),
            "Road line 1: point 4 deleted"
        );
        assert_eq!(
            said(&with(|l| l.points.truncate(2))),
            "Road line 1: 2 points deleted"
        );
        assert_eq!(
            said(&with(|l| l.points.iter_mut().for_each(|p| p.z += 1000))),
            "Road line 1: 4 points moved"
        );
        assert_eq!(
            said(&with(|l| {
                l.points[0].split = true;
                l.points[1].x += 1;
            })),
            "Road line 1: 2 points changed"
        );
    }

    #[test]
    fn settings_are_told_when_no_point_differs() {
        let gates = with(|l| {
            if let Spec::Road(r) = &mut l.spec {
                r.gates = !r.gates;
            }
        });
        assert_eq!(said(&gates), "Road line 1: settings changed");
    }
}
