//! Joining two lines of one kind into one: the rules the Lines tool's "Join these lines" follows.
//! Two lines whose ends meet become one line whose points run on from the first to the second, the
//! two meeting points welded into one.

use super::line_tool;
use super::lines::{Line, LinePoint, MOST_POINTS, Spec, nearest_segment};
use super::road_line::Road;
use super::road_sections::RoadSection;
use super::wall_attach;

/// How near, in millimetres, an end of one line is to an end of the other for the two to meet.
pub const MEETING: i32 = 1000;
/// How far apart, in millimetres, two ends the player chose may be: they are welded where the
/// first one in the joined line is.
pub const MOST_CHOSEN_APART: i32 = 20_000;

const MM: f64 = 1000.0;

/// An end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    Finish,
}

/// The ends of two lines that are joined: one of the first line and one of the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ends {
    pub first: End,
    pub second: End,
}

/// A joined line and what the join did not carry over.
#[derive(Clone, Debug, PartialEq)]
pub struct Joined {
    pub line: Line,
    /// What changed on the ground that the player should be told, if anything.
    pub note: Option<String>,
}

fn end_point(line: &Line, end: End) -> Option<&LinePoint> {
    match end {
        End::Start => line.points.first(),
        End::Finish => line.points.last(),
    }
}

fn apart(a: &LinePoint, b: &LinePoint) -> f64 {
    let (dx, dz) = (f64::from(a.x - b.x), f64::from(a.z - b.z));
    (dx * dx + dz * dz).sqrt()
}

/// The ends of `first` and `second` that meet (the nearest pair within `MEETING`), if any do.
pub fn meeting(first: &Line, second: &Line) -> Option<Ends> {
    let mut best: Option<(f64, Ends)> = None;
    for (e1, e2) in [
        (End::Start, End::Start),
        (End::Start, End::Finish),
        (End::Finish, End::Start),
        (End::Finish, End::Finish),
    ] {
        let (Some(p), Some(q)) = (end_point(first, e1), end_point(second, e2)) else {
            continue;
        };
        let d = apart(p, q);
        if d <= f64::from(MEETING) && best.is_none_or(|b| d < b.0) {
            best = Some((
                d,
                Ends {
                    first: e1,
                    second: e2,
                },
            ));
        }
    }
    best.map(|b| b.1)
}

/// The end of line `first` that is its chosen point, when the points chosen on it are one point
/// and it is an end (`chosen`: the places of the chosen points).
pub fn chosen_end(first: &Line, chosen: &[usize]) -> Option<End> {
    match chosen {
        [k] if first.points.len() >= 2 && *k == 0 => Some(End::Start),
        [k] if first.points.len() >= 2 && *k + 1 == first.points.len() => Some(End::Finish),
        _ => None,
    }
}

/// The ends to join when the player chose `end` of line `first` and then line `second`: that end
/// and whichever end of `second` is nearer to it.
pub fn ends_from_choice(first: &Line, end: End, second: &Line) -> Option<Ends> {
    let p = end_point(first, end)?;
    let (s, f) = (
        end_point(second, End::Start)?,
        end_point(second, End::Finish)?,
    );
    Some(Ends {
        first: end,
        second: if apart(p, s) <= apart(p, f) {
            End::Start
        } else {
            End::Finish
        },
    })
}

/// The kind of a line, for telling whether two are of one.
fn kind(line: &Line) -> &'static str {
    match line.spec {
        Spec::Road(_) => "road",
        Spec::Wall(_) => "wall",
        Spec::Poles(_) => "pole",
        Spec::Stream(_) => "stream",
    }
}

/// The lines of `lines` that line `id` could be joined to: of its kind, one of their ends meeting
/// one of its ends.
pub fn partners(lines: &[Line], id: u32) -> Vec<u32> {
    let Some(line) = lines.iter().find(|l| l.id == id) else {
        return Vec::new();
    };
    lines
        .iter()
        .filter(|l| l.id != id && kind(l) == kind(line) && meeting(line, l).is_some())
        .map(|l| l.id)
        .collect()
}

/// A line's points the other way round, its way of being turned round by kind.
fn turned(line: &Line) -> Result<Line, String> {
    let mut line = line.clone();
    match line.spec {
        Spec::Road(_) => line_tool::turn_round(&mut line)?,
        Spec::Stream(_) => {
            let n = line.points.len();
            let gaps: Vec<bool> = line.points.iter().map(|p| p.gap).collect();
            line.points.reverse();
            for p in &mut line.points {
                p.gap = false;
                std::mem::swap(&mut p.reach_before, &mut p.reach_after);
            }
            for k in 1..n {
                line.points[n - k].gap = gaps[k];
            }
        }
        Spec::Wall(_) | Spec::Poles(_) => {
            return Err(format!(
                "{} cannot be turned round (it stands on one side of its way)",
                line.label()
            ));
        }
    }
    Ok(line)
}

/// The two lines in the order they run in the joined line, each turned round where its meeting
/// end is not the one the join needs: the first line of the pair meets at its finish, the second at
/// its start. The main road is not turned (its start stays the start of the race). Walls and poles
/// are not turned either.
fn in_order(a: &Line, b: &Line, ends: Ends) -> Result<(Line, Line), String> {
    let main = |l: &Line| matches!(l.spec, Spec::Road(r) if r.main);
    // Whether `l` runs first when it meets at `end`, with the number of lines turned round.
    let turns_for = |first: &Line, fe: End, second: &Line, se: End| {
        let mut turns = 0;
        let mut allowed = true;
        if fe == End::Start {
            turns += 1;
            allowed &= !main(first);
        }
        if se == End::Finish {
            turns += 1;
            allowed &= !main(second);
        }
        (allowed, turns)
    };
    let ab = turns_for(a, ends.first, b, ends.second);
    let ba = turns_for(b, ends.second, a, ends.first);
    let a_first = match (ab.0, ba.0) {
        (true, true) => ab.1 <= ba.1,
        (true, false) => true,
        (false, true) => false,
        (false, false) => {
            return Err("the main road would have to be turned round to be joined that way: its start is the race's start".to_owned());
        }
    };
    let flat = matches!(a.spec, Spec::Wall(_) | Spec::Poles(_));
    let (first, fe, second, se) = if a_first {
        (a, ends.first, b, ends.second)
    } else {
        (b, ends.second, a, ends.first)
    };
    if flat && (fe == End::Start || se == End::Finish) {
        return Err(format!(
            "the two {} lines run against each other at the meeting: turn one of them round first (a {} line stands on one side of its way)",
            kind(a),
            kind(a)
        ));
    }
    let first = if fe == End::Start {
        turned(first)?
    } else {
        first.clone()
    };
    let second = if se == End::Finish {
        turned(second)?
    } else {
        second.clone()
    };
    Ok((first, second))
}

/// The point the two meeting points are welded into: the first's place, the height and bump of
/// whichever fixes one (the first's when both do), the bump's reach before from the first and after
/// from the second, the section the second's side needs, and a ford or split either has. A bend
/// radius or a junction corner is not on an interior point.
fn welded(first: &LinePoint, second: &LinePoint, section: Option<RoadSection>) -> LinePoint {
    let heart = if first.height.is_some() || second.height.is_none() {
        first
    } else {
        second
    };
    LinePoint {
        x: first.x,
        z: first.z,
        height: heart.height,
        bump: heart.bump,
        reach_before: first.reach_before.or(second.reach_before),
        reach_after: second.reach_after.or(first.reach_after),
        smooth: first.smooth || second.smooth,
        section,
        ford: first.ford.or(second.ford),
        radius: None,
        corner: None,
        junction_blend: None,
        gap: first.gap,
        split: first.split || second.split,
        route_end: first.route_end.or(second.route_end),
        attach: None,
        attach_end: None,
        free: first.free,
        land: first.land.or(second.land),
        // A road closed at an end is not closed where its ends are welded.
        closed: None,
    }
}

fn road_of(line: &Line) -> Option<Road> {
    match line.spec {
        Spec::Road(r) => Some(r),
        _ => None,
    }
}

/// Line `second` joined to line `first` of `lines`, at `ends` (or at the ends that meet, when
/// none are given): one line that has `first`'s number and line-wide settings. Refused with the
/// reason when the two cannot be joined.
///
/// The points run from the line that comes first (the main road's start stays the start; otherwise
/// the way that turns fewest lines round) to the other, the two meeting points one. A road's
/// section starts at the weld when the second line's looks, widths or sidewalks differ from where
/// the first leaves off, and at the start when the first chosen line is not the one that begins, so
/// that nothing changes on the ground.
pub fn joined(
    lines: &[Line],
    first: u32,
    second: u32,
    ends: Option<Ends>,
) -> Result<Joined, String> {
    if first == second {
        return Err("a line cannot be joined to itself".to_owned());
    }
    let find = |id: u32| {
        lines
            .iter()
            .find(|l| l.id == id)
            .ok_or_else(|| format!("line {id} is not on the stage"))
    };
    let (a, b) = (find(first)?, find(second)?);
    if kind(a) != kind(b) {
        return Err(format!(
            "{} and {} are of different kinds: only two {} lines or two {} lines can be joined",
            a.label(),
            b.label(),
            kind(a),
            kind(b)
        ));
    }
    for l in [a, b] {
        let hosted = lines.iter().any(|o| {
            super::road_attach::ends(o)
                .iter()
                .any(|(_, at)| at.road == l.id)
        });
        if !super::road_attach::ends(l).is_empty() || hosted {
            return Err(format!(
                "{} has an end attached to a road, or a road attached to it: detach it first",
                l.label()
            ));
        }
    }
    for l in [a, b] {
        if !wall_attach::attached(l).is_empty() || !wall_attach::attached_to(lines, l.id).is_empty()
        {
            return Err(format!(
                "{} has an end attached to a wall line, or a wall line attached to it: detach it first",
                l.label()
            ));
        }
    }
    if a.points.len() < 2 || b.points.len() < 2 {
        return Err("a line with fewer than two points has no end to join".to_owned());
    }
    let ends = match ends {
        Some(ends) => {
            let (Some(p), Some(q)) = (end_point(a, ends.first), end_point(b, ends.second)) else {
                return Err("an end chosen is not on its line".to_owned());
            };
            if apart(p, q) > f64::from(MOST_CHOSEN_APART) {
                return Err(format!(
                    "the two ends chosen are {:.1} m apart: move them within {} m of each other first",
                    apart(p, q) / MM,
                    MOST_CHOSEN_APART / 1000
                ));
            }
            ends
        }
        None => meeting(a, b).ok_or_else(|| {
            format!(
                "an end of {} and an end of {} do not meet (within {} m)",
                a.label(),
                b.label(),
                MEETING / 1000
            )
        })?,
    };
    if let Some(tied) = lines.iter().find(|l| {
        l.tie
            .as_ref()
            .is_some_and(|t| t.road == first || t.road == second)
            || ((l.id == first || l.id == second) && l.tie.is_some())
    }) {
        return Err(format!(
            "{} is tied to a road, a line the join would change: take the tie off first",
            tied.label()
        ));
    }
    let (p1, p2) = in_order(a, b, ends)?;
    let total = p1.points.len() + p2.points.len() - 1;
    if total > MOST_POINTS {
        return Err(format!(
            "the joined line would have {total} points, the most a line has is {MOST_POINTS}"
        ));
    }
    let n1 = p1.points.len();
    let (last, head) = (&p1.points[n1 - 1], &p2.points[0]);
    if matches!(a.spec, Spec::Road(_)) {
        let at = [f64::from(last.x) / MM, f64::from(last.z) / MM];
        if let Some(other) = lines.iter().find(|l| {
            l.id != first
                && l.id != second
                && matches!(l.spec, Spec::Road(_))
                && nearest_segment(&l.points, at).is_some_and(|(_, d)| d < 1.0)
        }) {
            return Err(format!(
                "{} has a junction at the weld: join the lines where no road meets them",
                other.label()
            ));
        }
    }

    let mut note = None;
    let mut points: Vec<LinePoint> = p1.points[..n1 - 1].to_vec();
    let spec = match (a.spec, b.spec) {
        (Spec::Road(ra), Spec::Road(rb)) => {
            let main = [ra, rb].into_iter().find(|r| r.main);
            let mut base = ra;
            base.main = main.is_some();
            if let Some(main) = main {
                // Only the main road has gates and splits.
                base.gates = main.gates;
                base.split_every = main.split_every;
            }
            let (r1, r2) = (road_of(&p1).unwrap_or(base), road_of(&p2).unwrap_or(base));
            // The part that begins the line keeps its looks: its first section is the line's.
            base.first = r1.first;
            let leaving = line_tool::section_in_force(&p1, r1, n1 - 1);
            // (Where the looks are the same, the blend into them is moot: no section is needed.)
            let arriving = RoadSection {
                blend: leaving.blend,
                ..r2.first
            };
            let section = (leaving != arriving).then_some(arriving);
            points.push(welded(last, head, section));
            Spec::Road(base)
        }
        (spec, other) => {
            if spec != other {
                note = Some(format!("the joined line has the settings of {}", a.label()));
            }
            points.push(welded(last, head, None));
            spec
        }
    };
    points.extend_from_slice(&p2.points[1..]);
    let mut line = Line::new(first, spec);
    line.points = points;
    Ok(Joined { line, note })
}

#[cfg(test)]
mod tests {
    use super::super::lines::{Poles, Wall};
    use super::super::look::Look;
    use super::super::stream::Stream;
    use super::*;

    fn at(x: i32) -> LinePoint {
        LinePoint::new(x * 1000, 0)
    }

    fn road(id: u32, main: bool, xs: &[i32]) -> Line {
        let mut line = Line::new(
            id,
            Spec::Road(Road {
                main,
                ..Road::default()
            }),
        );
        line.points = xs.iter().map(|&x| at(x)).collect();
        line
    }

    fn xs(line: &Line) -> Vec<i32> {
        line.points.iter().map(|p| p.x / 1000).collect()
    }

    fn join(lines: &[Line]) -> Result<Joined, String> {
        joined(lines, lines[0].id, lines[1].id, None)
    }

    #[test]
    fn two_lines_end_to_end_become_one_with_the_meeting_points_welded() {
        let j = join(&[road(1, true, &[0, 10, 20]), road(2, false, &[20, 30, 40])]).unwrap();
        assert_eq!(j.line.id, 1);
        assert_eq!(xs(&j.line), [0, 10, 20, 30, 40]);
        assert!(j.line.points.iter().all(|p| p.section.is_none()));
    }

    #[test]
    fn a_line_that_runs_the_other_way_is_turned_round() {
        let j = join(&[road(1, false, &[0, 10, 20]), road(2, false, &[40, 30, 20])]).unwrap();
        assert_eq!(xs(&j.line), [0, 10, 20, 30, 40]);
        // Both ends are starts: the first chosen is turned round instead of the second.
        let j = join(&[road(1, false, &[20, 10, 0]), road(2, false, &[20, 30, 40])]).unwrap();
        assert_eq!(xs(&j.line), [0, 10, 20, 30, 40]);
        // The second chosen can come first.
        let j = join(&[road(1, false, &[20, 30, 40]), road(2, false, &[0, 10, 20])]).unwrap();
        assert_eq!(xs(&j.line), [0, 10, 20, 30, 40]);
        assert_eq!(j.line.id, 1);
    }

    #[test]
    fn ends_within_a_metre_meet_and_ends_farther_apart_do_not() {
        let mut near = road(2, false, &[20, 30]);
        near.points[0].x += 900;
        assert!(join(&[road(1, false, &[0, 20]), near.clone()]).is_ok());
        near.points[0].x += 200;
        let why = join(&[road(1, false, &[0, 20]), near]).unwrap_err();
        assert!(why.contains("do not meet"), "{why}");
    }

    #[test]
    fn each_point_keeps_its_own_settings() {
        let mut a = road(1, false, &[0, 10, 20]);
        a.points[1].height = Some(3000);
        a.points[1].radius = Some(12_000);
        let mut b = road(2, false, &[20, 30, 40]);
        b.points[1].bump = true;
        b.points[1].height = Some(500);
        b.points[1].split = true;
        b.points[2].corner = Some(4000);
        let j = join(&[a, b]).unwrap().line;
        assert_eq!(j.points[1].height, Some(3000));
        assert_eq!(j.points[1].radius, Some(12_000));
        assert!(j.points[3].bump && j.points[3].split);
        assert_eq!(j.points[4].corner, Some(4000));
    }

    #[test]
    fn the_weld_takes_a_height_either_end_fixes() {
        let a = road(1, false, &[0, 20]);
        let mut b = road(2, false, &[20, 40]);
        b.points[0].height = Some(2000);
        b.points[0].reach_after = Some(9000);
        let j = join(&[a, b]).unwrap().line;
        assert_eq!(j.points[1].height, Some(2000));
        assert_eq!(j.points[1].reach_after, Some(9000));
    }

    fn wide(mut line: Line, half: i32) -> Line {
        if let Spec::Road(r) = &mut line.spec {
            r.first.half_width = half;
            r.first.road = Look {
                texture: 9,
                ..Look::default()
            };
        }
        line
    }

    #[test]
    fn different_settings_start_a_section_at_the_weld() {
        let a = road(1, true, &[0, 10, 20]);
        let b = wide(road(2, false, &[20, 30, 40]), 6000);
        let second = road_of(&b).unwrap().first;
        let j = join(&[a, b]).unwrap().line;
        assert_eq!(j.points[2].section, Some(second));
        assert!(
            j.points
                .iter()
                .enumerate()
                .all(|(k, p)| k == 2 || p.section.is_none())
        );
        assert_eq!(road_of(&j).unwrap().first.half_width, 4000);
    }

    #[test]
    fn equal_settings_start_no_section() {
        let j = join(&[
            wide(road(1, false, &[0, 20]), 5000),
            wide(road(2, false, &[20, 40]), 5000),
        ])
        .unwrap();
        assert!(j.line.points.iter().all(|p| p.section.is_none()));
    }

    #[test]
    fn a_first_chosen_line_that_comes_second_keeps_the_start_in_the_first_section() {
        // The first chosen (wide) is placed after the second chosen (default): the line's first
        // section is the start part's, and the first chosen line's looks start at the weld.
        let a = wide(road(1, false, &[20, 40]), 6000);
        let b = road(2, false, &[0, 20]);
        let own = road_of(&b).unwrap().first;
        let j = join(&[a.clone(), b]).unwrap().line;
        assert_eq!(xs(&j), [0, 20, 40]);
        assert!(j.points[0].section.is_none());
        assert_eq!(road_of(&j).unwrap().first, own);
        assert_eq!(j.points[1].section, Some(road_of(&a).unwrap().first));
        assert_eq!(j.points[1].section.map(|s| s.half_width), Some(6000));
    }

    #[test]
    fn the_main_road_stays_main_and_keeps_its_start() {
        // The main road starts at the meeting: the other line runs before it.
        let j = join(&[road(1, false, &[40, 20]), road(2, true, &[20, 0])]).unwrap();
        assert_eq!(xs(&j.line), [40, 20, 0]);
        assert!(road_of(&j.line).unwrap().main);
        // The main road ends at the meeting: the other follows it.
        let j = join(&[road(1, false, &[20, 40]), road(2, true, &[0, 20])]).unwrap();
        assert_eq!(xs(&j.line), [0, 20, 40]);
        assert!(road_of(&j.line).unwrap().main);
    }

    #[test]
    fn the_main_roads_gates_and_splits_come_with_it() {
        let mut main = road(2, true, &[0, 20]);
        if let Spec::Road(r) = &mut main.spec {
            r.gates = false;
            r.split_every = 100_000;
        }
        let j = join(&[road(1, false, &[20, 40]), main]).unwrap();
        let r = road_of(&j.line).unwrap();
        assert!(r.main && !r.gates && r.split_every == 100_000);
    }

    #[test]
    fn lines_of_different_kinds_are_refused() {
        let mut wall = Line::new(2, Spec::Wall(Wall::default()));
        wall.points = vec![at(20), at(40)];
        let why = join(&[road(1, false, &[0, 20]), wall]).unwrap_err();
        assert!(why.contains("different kinds"), "{why}");
    }

    #[test]
    fn a_junction_at_the_weld_is_refused() {
        let mut across = road(3, false, &[0, 0]);
        across.points = vec![LinePoint::new(20_000, -30_000), LinePoint::new(20_000, 0)];
        let why = joined(
            &[road(1, true, &[0, 20]), road(2, false, &[20, 40]), across],
            1,
            2,
            None,
        )
        .unwrap_err();
        assert!(why.contains("junction at the weld"), "{why}");
    }

    #[test]
    fn a_road_beyond_the_weld_is_no_junction() {
        let mut far = road(3, false, &[0, 0]);
        far.points = vec![LinePoint::new(5000, -30_000), LinePoint::new(5000, -5000)];
        assert!(
            joined(
                &[road(1, true, &[0, 20]), road(2, false, &[20, 40]), far],
                1,
                2,
                None
            )
            .is_ok()
        );
    }

    #[test]
    fn a_line_cannot_be_joined_to_itself_or_a_line_that_is_not_there() {
        let lines = [road(1, true, &[0, 20])];
        assert!(joined(&lines, 1, 1, None).is_err());
        assert!(joined(&lines, 1, 9, None).is_err());
    }

    #[test]
    fn walls_run_on_but_are_not_turned_round() {
        let wall = |id: u32, xs: &[i32]| {
            let mut l = Line::new(id, Spec::Wall(Wall::default()));
            l.points = xs.iter().map(|&x| at(x)).collect();
            l
        };
        let j = join(&[wall(1, &[0, 20]), wall(2, &[20, 40])]).unwrap().line;
        assert_eq!(xs(&j), [0, 20, 40]);
        let j = join(&[wall(1, &[20, 40]), wall(2, &[0, 20])]).unwrap().line;
        assert_eq!(xs(&j), [0, 20, 40]);
        let why = join(&[wall(1, &[0, 20]), wall(2, &[40, 20])]).unwrap_err();
        assert!(why.contains("turn one of them round"), "{why}");
    }

    #[test]
    fn walls_of_different_settings_take_the_first_ones_and_say_so() {
        let wall = |id: u32, height: i32, xs: &[i32]| {
            let mut l = Line::new(
                id,
                Spec::Wall(Wall {
                    height,
                    ..Wall::default()
                }),
            );
            l.points = xs.iter().map(|&x| at(x)).collect();
            l
        };
        let j = join(&[wall(1, 1500, &[0, 20]), wall(2, 3000, &[20, 40])]).unwrap();
        assert!(matches!(j.line.spec, Spec::Wall(w) if w.height == 1500));
        assert!(j.note.is_some());
        let same = join(&[wall(1, 1500, &[0, 20]), wall(2, 1500, &[20, 40])]).unwrap();
        assert!(same.note.is_none());
    }

    #[test]
    fn poles_and_streams_join_and_a_stream_may_be_turned_round() {
        let mut p1 = Line::new(1, Spec::Poles(Poles::default()));
        p1.points = vec![at(0), at(20)];
        let mut p2 = Line::new(2, Spec::Poles(Poles::default()));
        p2.points = vec![at(20), at(40)];
        assert_eq!(xs(&join(&[p1, p2]).unwrap().line), [0, 20, 40]);
        let stream = |id: u32, xs: &[i32]| {
            let mut l = Line::new(id, Spec::Stream(Stream::default()));
            l.points = xs.iter().map(|&x| at(x)).collect();
            l
        };
        let j = join(&[stream(1, &[0, 20]), stream(2, &[40, 20])])
            .unwrap()
            .line;
        assert_eq!(xs(&j), [0, 20, 40]);
    }

    #[test]
    fn a_line_tied_to_a_joined_road_is_refused() {
        let mut wall = Line::new(3, Spec::Wall(Wall::default()));
        wall.points = vec![at(0), at(5)];
        wall.tie = Some(super::super::lines_tie::Tie::along_all(
            2,
            super::super::road_line::RoadSide::Left,
            10.0,
            1000,
        ));
        let why = joined(
            &[road(1, true, &[0, 20]), road(2, false, &[20, 40]), wall],
            1,
            2,
            None,
        )
        .unwrap_err();
        assert!(why.contains("tied"), "{why}");
    }

    #[test]
    fn the_player_may_choose_ends_that_are_not_where_they_meet() {
        let a = road(1, false, &[0, 10]);
        let b = road(2, false, &[15, 30]);
        let ends = Ends {
            first: End::Finish,
            second: End::Start,
        };
        let j = joined(&[a.clone(), b.clone()], 1, 2, Some(ends))
            .unwrap()
            .line;
        assert_eq!(xs(&j), [0, 10, 30]);
        let far = road(3, false, &[500, 600]);
        assert!(joined(&[a, far], 1, 3, Some(ends)).is_err());
    }

    #[test]
    fn a_chosen_end_point_gives_the_ends_to_join() {
        let a = road(1, false, &[0, 10]);
        let b = road(2, false, &[50, 15]);
        assert_eq!(chosen_end(&a, &[1]), Some(End::Finish));
        assert_eq!(chosen_end(&a, &[0]), Some(End::Start));
        assert_eq!(chosen_end(&road(3, false, &[0, 5, 10]), &[1]), None);
        assert_eq!(chosen_end(&a, &[0, 1]), None);
        assert_eq!(
            ends_from_choice(&a, End::Finish, &b),
            Some(Ends {
                first: End::Finish,
                second: End::Finish
            })
        );
    }

    #[test]
    fn partners_are_the_lines_of_a_kind_that_meet() {
        let lines = [
            road(1, true, &[0, 20]),
            road(2, false, &[20, 40]),
            road(3, false, &[100, 120]),
        ];
        assert_eq!(partners(&lines, 1), [2]);
        assert!(partners(&lines, 3).is_empty());
    }

    #[test]
    fn a_main_road_is_not_turned_round_by_a_join_that_needs_it() {
        // Both meet at their starts: the main road keeps its direction, the other is turned round
        // and runs before it.
        let j = join(&[road(1, true, &[20, 40]), road(2, false, &[20, 0])]).unwrap();
        assert_eq!(xs(&j.line), [0, 20, 40]);
    }
}
