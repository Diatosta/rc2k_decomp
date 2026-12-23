//! A wall line's end attached to an end of another wall line (`LinePoint::attach_end`): the point
//! stands exactly where the other line's end stands as it is laid (`laid_place`: a line that snaps
//! stands on the ground's corner, a line tied to a road where its tie puts it), with its foot at that
//! end's height (`foot_height`). It goes with that end in the same step (`resolve`); it is not
//! snapped, moved, lifted or taken away on its own while it is attached (`refusal`), and the rest of
//! its line is laid as before.
//!
//! What it can be attached to is any end of a run of the other line (`ends_of`): the line's start
//! and end, and, where the line is cut (a line tied to a road stops at the junctions' openings), the
//! two ends at each cut. An end at a cut is named by the cut's number, which is kept on the same
//! place when the line is laid again with more or fewer cuts (`follow_gaps`).
//!
//! An end depends on one other end only, not on the rest of that line: two walls may close a loop
//! by both their ends, and only ends attached to each other in a ring are refused.

use super::image::CourseImage;
use super::line_tool::snapping;
use super::lines::{Line, LinePoint, Spec};
use super::lines_follow::nearest_corner;
use serde::{Deserialize, Serialize};

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// How far from an end of another wall line an end may be for the editor to offer attaching it, in
/// metres (as far as a road's end is offered another road).
pub const OFFER_WITHIN: f64 = super::road_attach::OFFER_WITHIN;
/// How far, in metres, a cut may be from where one was for it to be the same one, when a line laid
/// again has another number of cuts.
const SAME_GAP_WITHIN: f64 = 50.0;

/// An end of a run of a line, as the line's points go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunEnd {
    Start,
    End,
}

impl RunEnd {
    pub fn name(self) -> &'static str {
        match self {
            RunEnd::Start => "start",
            RunEnd::End => "end",
        }
    }
}

/// An end of a wall line that another line's end is attached to: the line (its number) and its
/// start or its end; with `gap`, the end at that cut of the line (counted from 0) instead: `End` is
/// where the line stops before the cut, `Start` where it goes on after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachEnd {
    pub line: u32,
    pub end: RunEnd,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<u32>,
}

impl AttachEnd {
    /// What the end is called: "Wall line 3's start", "Wall line 3's end before gap 1".
    pub fn label(&self) -> String {
        let at = match (self.gap, self.end) {
            (None, _) => String::new(),
            (Some(g), RunEnd::End) => format!(" before gap {}", g + 1),
            (Some(g), RunEnd::Start) => format!(" after gap {}", g + 1),
        };
        format!("Wall line {}'s {}{at}", self.line, self.end.name())
    }
}

/// The numbers of the points of `line` that start a new run (the first point starts the line).
fn cuts(line: &Line) -> impl Iterator<Item = usize> + '_ {
    line.points
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, p)| p.gap)
        .map(|(k, _)| k)
}

/// The ends of `host` another line can be attached to, each with the point that is there.
pub fn ends_of(host: &Line) -> Vec<(AttachEnd, usize)> {
    if host.points.len() < 2 || !matches!(host.spec, Spec::Wall(_)) {
        return Vec::new();
    }
    let at = |end, gap| AttachEnd {
        line: host.id,
        end,
        gap,
    };
    let mut ends = vec![
        (at(RunEnd::Start, None), 0),
        (at(RunEnd::End, None), host.points.len() - 1),
    ];
    for (g, k) in cuts(host).enumerate() {
        let gap = Some(g as u32);
        ends.push((at(RunEnd::End, gap), k - 1));
        ends.push((at(RunEnd::Start, gap), k));
    }
    ends
}

/// The point of `host` that is its end `at`, if it has that end.
fn point_of(host: &Line, at: &AttachEnd) -> Option<usize> {
    ends_of(host)
        .into_iter()
        .find(|(end, _)| end == at)
        .map(|(_, k)| k)
}

/// The attached ends of `line`: the point's number and what it is attached to.
pub fn attached(line: &Line) -> Vec<(usize, AttachEnd)> {
    let last = line.points.len().saturating_sub(1);
    line.points
        .iter()
        .enumerate()
        .filter(|&(k, _)| k == 0 || k == last)
        .filter_map(|(k, p)| Some((k, p.attach_end?)))
        .collect()
}

/// Whether any end of `lines` is attached to a wall's end.
pub fn any(lines: &[Line]) -> bool {
    lines.iter().any(|l| !attached(l).is_empty())
}

/// The ends of `lines` attached to line `host`: the line, its point, and the end of `host`.
pub fn attached_to(lines: &[Line], host: u32) -> Vec<(u32, usize, AttachEnd)> {
    lines
        .iter()
        .flat_map(|l| attached(l).into_iter().map(|(k, at)| (l.id, k, at)))
        .filter(|(_, _, at)| at.line == host)
        .collect()
}

/// Why an attachment `line` holds has no place on it, if one has not: it is not a wall, it is tied
/// to a road (the tie places its ends), or the point is not an end of it.
pub fn misplaced(line: &Line) -> Option<String> {
    let k = line.points.iter().position(|p| p.attach_end.is_some())?;
    let label = line.label();
    if !matches!(line.spec, Spec::Wall(_)) {
        return Some(format!(
            "{label}: point {} is attached to a wall line's end, only a wall line's ends may be",
            k + 1
        ));
    }
    if line.tie.is_some() {
        return Some(format!(
            "{label}: point {} is attached to another wall line, but the line is tied to a road, which places its ends",
            k + 1
        ));
    }
    let last = line.points.len() - 1;
    line.points
        .iter()
        .enumerate()
        .find(|&(k, p)| p.attach_end.is_some() && k != 0 && k != last)
        .map(|(k, _)| {
            format!(
                "{label}: point {} is attached to another wall line, only the first or the last point of a line may be",
                k + 1
            )
        })
}

/// Why end `k` of `line`, attached to `at`, cannot be put there, if it cannot.
fn end_fault(lines: &[Line], line: &Line, k: usize, at: &AttachEnd) -> Option<String> {
    let label = line.label();
    if at.line == line.id {
        return Some(format!("{label} is attached to itself: detach it"));
    }
    let Some(host) = lines.iter().find(|l| l.id == at.line) else {
        return Some(format!(
            "{label} is attached to Wall line {}, which is gone: detach it",
            at.line
        ));
    };
    if !matches!(host.spec, Spec::Wall(_)) {
        return Some(format!(
            "{label} is attached to {}, which is not a wall line: detach it",
            host.label()
        ));
    }
    if point_of(host, at).is_none() {
        return Some(match at.gap {
            Some(_) => format!(
                "{label} is attached to {}, which has {} gap(s): detach it",
                at.label(),
                cuts(host).count()
            ),
            None => format!(
                "{label} is attached to {}, which has no two points yet",
                host.label()
            ),
        });
    }
    // The ends one hangs on after the other: back at this one is a ring.
    let mut now = *at;
    for _ in 0..=2 * lines.len() {
        let host = lines.iter().find(|l| l.id == now.line)?;
        let j = point_of(host, &now)?;
        if (host.id, j) == (line.id, k) {
            return Some(format!(
                "{label} is attached to {}, which is attached back to it: attached ends must not go in a ring",
                at.label()
            ));
        }
        now = attached(host).into_iter().find(|&(e, _)| e == j)?.1;
    }
    Some(format!(
        "{label} is attached to {}, which hangs on ends attached in a ring",
        at.label()
    ))
}

/// Why the attached ends of `line` cannot be put where they are attached, if they cannot.
pub fn fault(lines: &[Line], line: &Line) -> Option<String> {
    misplaced(line).or_else(|| {
        attached(line)
            .iter()
            .find_map(|(k, at)| end_fault(lines, line, *k, at))
    })
}

/// Where point `k` of `line` stands as the line is laid on `image`, in millimetres: the ground's
/// corner near it for a point that snaps (`cuttable` the faces the line may cut, as its build is
/// given them), else where the point is.
pub fn laid_place(
    line: &Line,
    k: usize,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
) -> [i32; 2] {
    let p = &line.points[k];
    let corner = snapping(line)
        .filter(|_| !p.stays())
        .and_then(|wall| nearest_corner(image, cuttable, p.metres(), f64::from(wall.reach) / MM));
    corner.map_or([p.x, p.z], |c| c.map(|v| (v * MM).round() as i32))
}

/// Where point `k` of a line is, whatever the ground: what `resolve` takes where the lines are not
/// laid on their ground yet.
pub fn drawn_place(line: &Line, k: usize) -> [i32; 2] {
    [line.points[k].x, line.points[k].z]
}

fn apart(a: [i32; 2], b: [i32; 2]) -> f64 {
    let (dx, dz) = (
        f64::from(a[0]) - f64::from(b[0]),
        f64::from(a[1]) - f64::from(b[1]),
    );
    (dx * dx + dz * dz).sqrt() / MM
}

/// The wall ends that end `end` of wall line `line` can be attached to: those of the other wall
/// lines within `OFFER_WITHIN` of it as they are laid (`laid`: `laid_place`), nearest first, with how
/// far each is. None for a line tied to a road, and none that would make a ring.
pub fn offers(
    lines: &[Line],
    line: &Line,
    end: usize,
    laid: &dyn Fn(&Line, usize) -> [i32; 2],
) -> Vec<(AttachEnd, f64)> {
    let is_end = end == 0 || end + 1 == line.points.len();
    if !matches!(line.spec, Spec::Wall(_)) || line.tie.is_some() || line.points.len() < 2 || !is_end
    {
        return Vec::new();
    }
    let here = laid(line, end);
    // (A corner is looked for only where the end may be near enough with it.)
    let reach = |host: &Line| snapping(host).map_or(0.0, |w| f64::from(w.reach) / MM);
    let mut found: Vec<(AttachEnd, f64)> = lines
        .iter()
        .filter(|host| host.id != line.id)
        .flat_map(|host| {
            ends_of(host)
                .into_iter()
                .filter(|&(_, k)| apart(drawn_place(host, k), here) <= OFFER_WITHIN + reach(host))
                .map(|(at, k)| (at, apart(laid(host, k), here)))
        })
        .filter(|(at, away)| *away <= OFFER_WITHIN && end_fault(lines, line, end, at).is_none())
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

/// The height the foot of `line` has at its point `k`, an end of a run, when the line's points fix
/// one there (`lines::sample_heights`); none: it stands on the ground.
pub fn foot_height(line: &Line, k: usize) -> Option<i32> {
    let p = line.points.get(k)?;
    if p.attach_end.is_some() || p.height.is_some() {
        return p.height;
    }
    let first = (0..=k).rev().find(|&j| j == 0 || line.points[j].gap)?;
    let after = (k + 1..line.points.len())
        .find(|&j| line.points[j].gap)
        .unwrap_or(line.points.len());
    let own = |p: &LinePoint| p.height.filter(|_| p.attach_end.is_none());
    let run = &line.points[first..after];
    if k == first {
        run.iter().find_map(own)
    } else {
        run.iter().rev().find_map(own)
    }
}

/// The attached ends of `lines` put on the ends they are attached to (`laid` tells where a point of
/// a line stands: `laid_place`), an end that is attached itself first. An end that cannot be put
/// (`fault`) stays where it is.
pub fn resolve(lines: &mut [Line], laid: &dyn Fn(&Line, usize) -> [i32; 2]) {
    let mut todo: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if misplaced(line).is_some() {
            continue;
        }
        for (k, at) in attached(line) {
            if end_fault(lines, line, k, &at).is_none()
                && let Some(h) = lines.iter().position(|l| l.id == at.line)
                && let Some(j) = point_of(&lines[h], &at)
            {
                todo.push((i, k, h, j));
            }
        }
    }
    // Each hangs on one end and none on itself: there is always one whose host is put already.
    while let Some(next) = todo
        .iter()
        .position(|&(_, _, h, j)| todo.iter().all(|&(i, k, _, _)| (i, k) != (h, j)))
    {
        let (i, k, h, j) = todo.remove(next);
        let [x, z] = laid(&lines[h], j);
        let height = foot_height(&lines[h], j);
        let p = &mut lines[i].points[k];
        (p.x, p.z, p.height) = (x, z, height);
    }
}

/// Keeps the ends attached at a cut of a line on the same cut when the line was laid again
/// (`before` and `after` its change) with another number of cuts: the cut nearest to where it was.
/// With none near it the junction is gone: the end is let go where it is, and what is to be told of
/// it is answered.
pub fn follow_gaps(before: &[Line], after: &mut [Line]) -> Vec<String> {
    let mut told = Vec::new();
    let mut set: Vec<(usize, usize, Option<AttachEnd>)> = Vec::new();
    for (i, line) in after.iter().enumerate() {
        for (k, at) in attached(line) {
            let host = |lines: &'_ [Line]| lines.iter().position(|l| l.id == at.line);
            let (Some(was), Some(now)) = (host(before), host(after)) else {
                continue;
            };
            let (was, now) = (&before[was], &after[now]);
            if at.gap.is_none() || cuts(was).count() == cuts(now).count() {
                continue;
            }
            let Some(j) = point_of(was, &at) else {
                continue;
            };
            let stood = drawn_place(was, j);
            let nearest = ends_of(now)
                .into_iter()
                .filter(|(end, _)| end.gap.is_some() && end.end == at.end)
                .map(|(end, j)| (end, apart(drawn_place(now, j), stood)))
                .filter(|(_, away)| *away <= SAME_GAP_WITHIN)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if nearest.is_none() {
                told.push(format!(
                    "{}: it was attached to {}, a gap that is gone, so it is let go where it is",
                    line.label(),
                    at.label()
                ));
            }
            set.push((i, k, nearest.map(|n| n.0)));
        }
    }
    for (i, k, at) in set {
        match at {
            Some(at) => after[i].points[k].attach_end = Some(at),
            None => detach(&mut after[i], k),
        }
    }
    told
}

/// Lets go of the attached end `k` of `line`, where it is. The height it took from the other line
/// goes too, unless the line has heights of its own: alone it would be the whole line's.
pub fn detach(line: &mut Line, k: usize) {
    let own = has_own_heights(&line.points);
    if let Some(p) = line.points.get_mut(k) {
        p.attach_end = None;
        if !own {
            p.height = None;
        }
    }
}

/// Whether a point that is not attached fixes a height.
pub fn has_own_heights(points: &[LinePoint]) -> bool {
    points
        .iter()
        .any(|p| p.height.is_some() && p.attach_end.is_none())
}

/// Why the change from `before` to `after` is not allowed, if it is not: an attached end moved,
/// lifted or taken away on its own (`detach` is the way to let it go), or a line taken away that
/// has another attached.
pub fn refusal(before: &[Line], after: &[Line]) -> Option<String> {
    for b in before {
        for (k, at) in attached(b) {
            let Some(l) = after.iter().find(|l| l.id == b.id) else {
                continue;
            };
            let was = b.points[k];
            let j = if k == 0 {
                0
            } else {
                l.points.len().saturating_sub(1)
            };
            let stays = |p: &LinePoint| p.x == was.x && p.z == was.z;
            let held = match l.points.get(j) {
                Some(p) if p.attach_end.is_some() => stays(p) && p.height == was.height,
                // Let go: the point stays as it was.
                Some(p) => l.points.len() == b.points.len() && stays(p),
                None => false,
            };
            if !held || l.tie.is_some() {
                return Some(format!(
                    "{}: its {} is attached to {}, which places it: press Detach first",
                    b.label(),
                    if k == 0 { "start" } else { "end" },
                    at.label()
                ));
            }
        }
    }
    before
        .iter()
        .filter(|b| !after.iter().any(|l| l.id == b.id))
        .find_map(|b| host_refusal(before, b.id))
}

/// Why line `id` cannot be taken away, if it cannot: another wall line's end is attached to it.
pub fn host_refusal(lines: &[Line], id: u32) -> Option<String> {
    let label = |id: u32| {
        lines
            .iter()
            .find(|l| l.id == id)
            .map_or_else(String::new, Line::label)
    };
    attached_to(lines, id)
        .into_iter()
        .find(|(by, _, _)| *by != id)
        .map(|(by, _, _)| {
            format!(
                "{} has an end attached to {}: detach that end first",
                label(by),
                label(id)
            )
        })
}

/// The lines whose ends hang on line `id`, one after the other: those attached to it, then those
/// attached to them.
pub fn followers(lines: &[Line], id: u32) -> Vec<u32> {
    let mut found = vec![id];
    let mut next = 0;
    while let Some(&host) = found.get(next) {
        for (by, _, _) in attached_to(lines, host) {
            if !found.contains(&by) {
                found.push(by);
            }
        }
        next += 1;
    }
    found.remove(0);
    found
}

/// The line numbers `order` with each line after those its ends are attached to, else as they
/// were (lines that hang on each other in a loop by different ends keep their order).
pub fn hosts_first(lines: &[Line], order: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(order.len());
    let mut begun: Vec<u32> = Vec::new();
    for &id in order {
        // The line and the hosts it still waits for, the last to be laid first.
        let mut waiting = vec![id];
        while let Some(&id) = waiting.last() {
            let host = (!out.contains(&id))
                .then(|| lines.iter().find(|l| l.id == id))
                .flatten()
                .and_then(|line| {
                    attached(line)
                        .into_iter()
                        .map(|(_, at)| at.line)
                        .find(|h| !begun.contains(h) && order.contains(h) && *h != id)
                });
            begun.push(id);
            match host {
                Some(host) => waiting.push(host),
                None => {
                    if !out.contains(&id) {
                        out.push(id);
                    }
                    waiting.pop();
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::EditError;
    use super::super::edits::{Base, EditList};
    use super::super::line_join;
    use super::super::line_tool::other_lines::{self, StageTables};
    use super::super::line_tool::{cuttable, ground_for, wall_made};
    use super::super::lines::{LineText, Wall};
    use super::super::lines_follow::CornerGraph;
    use super::super::lines_tie::{Tie, TieSide, retie};
    use super::super::look::Look;
    use super::super::new_stage::{self, FlatSpec};
    use super::super::road_line::{Road, TieRoad, tie_roads};
    use super::super::road_sections::RoadSection;
    use super::super::session::Session;
    use super::*;
    use crate::race::extended_course::Extras;
    use crate::race::faces::BYTE_TEXTURES;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// A flat stage as New stage makes it.
    fn stage() -> (CourseImage, Session) {
        let image = new_stage::flat(FlatSpec {
            road: look(0x44),
            ground: look(0x57),
            span: 40,
        })
        .unwrap();
        let session = Session::new(EditList::new(3), Base::of(&image));
        (image, session)
    }

    /// A place of the stage's ground beside its road, in millimetres.
    fn beside(image: &CourseImage) -> (i32, i32) {
        // The middle of what the stage's points span, off the road's own strip.
        let of = |axis: usize| {
            let values: Vec<i32> = image.points.iter().map(|p| p[axis]).collect();
            let (low, high) = (values.iter().min().unwrap(), values.iter().max().unwrap());
            (f64::from(*low), f64::from(*high))
        };
        let unit = f64::from(super::super::image::UNIT);
        let ((x0, x1), (z0, z1)) = (of(0), of(2));
        (
            ((x0 + (x1 - x0) * 0.25) / unit * MM) as i32,
            ((z0 + (z1 - z0) * 0.25) / unit * MM) as i32,
        )
    }

    fn plain() -> Wall {
        Wall {
            texture: 0x50,
            snap: false,
            solid: false,
            ..Wall::default()
        }
    }

    fn snaps() -> Wall {
        Wall {
            snap: true,
            reach: 20_000,
            ..plain()
        }
    }

    fn wall(id: u32, look: Wall, points: &[(i32, i32)]) -> Line {
        let mut line = Line::new(id, Spec::Wall(look));
        line.points = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        line
    }

    fn on(line: u32, end: RunEnd) -> Option<AttachEnd> {
        Some(AttachEnd {
            line,
            end,
            gap: None,
        })
    }

    fn at_gap(line: u32, end: RunEnd, gap: u32) -> Option<AttachEnd> {
        Some(AttachEnd {
            line,
            end,
            gap: Some(gap),
        })
    }

    fn place(line: &Line, k: usize) -> [i32; 2] {
        drawn_place(line, k)
    }

    fn apply(image: &mut CourseImage, session: &mut Session, id: u32) -> Result<String, EditError> {
        let base: Vec<u32> = (0..BYTE_TEXTURES as u32).map(|n| 1000 + n).collect();
        let extras = Extras::default();
        let tables = StageTables {
            base: &base,
            extras: &extras,
            prefs: &[],
            edits: false,
            program: false,
        };
        other_lines::apply(image, session, tables, &|_| Err("no poles".into()), id)
            .map(|done| done.message)
    }

    /// The feet of the first and the last post of wall `line` as it is built.
    fn end_feet(image: &CourseImage, session: &Session, line: &Line) -> [[i32; 3]; 2] {
        let Spec::Wall(wall) = line.spec else {
            unreachable!()
        };
        let made = wall_made(image, session, line, &wall).unwrap();
        // The row of feet is laid first, then as many tops.
        let posts = made.points.len() / 2;
        [made.points[0], made.points[posts - 1]]
    }

    #[test]
    fn a_free_wall_attached_to_a_free_one_stands_at_its_end_and_follows_it() {
        let (mut image, mut session) = stage();
        let (x, z) = beside(&image);
        let host = wall(1, plain(), &[(x, z), (x + 20_000, z)]);
        let mut other = wall(2, plain(), &[(x + 40_000, z + 9000), (x + 23_000, z + 700)]);
        let lines = [host.clone(), other.clone()];
        let near = offers(&lines, &other, 1, &drawn_place);
        assert_eq!(
            near.iter().map(|n| n.0).collect::<Vec<_>>(),
            [on(1, RunEnd::End).unwrap()]
        );
        assert!((near[0].1 - 3.081).abs() < 0.001, "{}", near[0].1);
        assert_eq!(offers(&lines, &other, 0, &drawn_place), []);
        other.points[1].attach_end = on(1, RunEnd::End);
        session.set_lines(&mut image, vec![host, other]).unwrap();
        assert_eq!(place(session.line(2).unwrap(), 1), [x + 20_000, z]);
        // The posts stand at one place, foot to foot.
        let feet =
            |session: &Session, id: u32| end_feet(&image, session, session.line(id).unwrap())[1];
        assert_eq!(feet(&session, 1), feet(&session, 2));
        // The host's end moved: the other follows in the same step, and back with one undo.
        let steps = session.steps();
        let mut lines = session.lines().to_vec();
        lines[0].points[1] = LinePoint::new(x + 21_000, z - 4000);
        session.set_lines(&mut image, lines).unwrap();
        assert_eq!(place(session.line(2).unwrap(), 1), [x + 21_000, z - 4000]);
        assert_eq!(session.steps(), steps + 1);
        session.undo(&mut image).unwrap();
        assert_eq!(place(session.line(1).unwrap(), 1), [x + 20_000, z]);
        assert_eq!(place(session.line(2).unwrap(), 1), [x + 20_000, z]);
    }

    #[test]
    fn an_end_stands_where_a_snapping_wall_is_laid_and_is_not_snapped_itself() {
        let (mut image, mut session) = stage();
        let (x, z) = beside(&image);
        // The host's end is off the ground's corners: it is laid at the one near it.
        let host = wall(1, snaps(), &[(x, z), (x + 60_700, z + 1300)]);
        let mut other = wall(2, snaps(), &[(x + 90_000, z + 50_000), (x + 61_000, z)]);
        other.points[1].attach_end = on(1, RunEnd::End);
        session.set_lines(&mut image, vec![host, other]).unwrap();
        let (host, other) = (session.line(1).unwrap(), session.line(2).unwrap());
        let graph = CornerGraph::new(&image, &cuttable(&image, &session, host));
        let corner = graph.corner_near(host.points[1].metres(), 20.0).unwrap().1;
        assert_eq!(
            place(other, 1),
            corner.map(|v| (v * MM).round() as i32),
            "at the corner the host is laid at"
        );
        assert_ne!(place(other, 1), place(host, 1));
        let (a, b) = (
            end_feet(&image, &session, host)[1],
            end_feet(&image, &session, other)[1],
        );
        // Within the millimetre a line's points are kept to.
        let millimetre = super::super::image::UNIT / 1000 + 1;
        assert!(
            a.iter().zip(&b).all(|(p, q)| (p - q).abs() <= millimetre),
            "{a:?} {b:?}"
        );
        // The rest of the line snaps as before: its first point goes to a corner.
        let first = graph.corner_near(other.points[0].metres(), 20.0).unwrap().1;
        assert_eq!(
            end_feet(&image, &session, other)[0][0],
            (first[0] * f64::from(super::super::image::UNIT)).round() as i32
        );
    }

    #[test]
    fn the_nearest_corner_is_the_one_the_grounds_graph_finds() {
        let (image, session) = stage();
        let (x, z) = beside(&image);
        let line = wall(1, snaps(), &[(x, z), (x + 60_000, z)]);
        let may = cuttable(&image, &session, &line);
        let graph = CornerGraph::new(&image, &may);
        for step in 0..12 {
            let from = [
                f64::from(x + step * 3700) / MM,
                f64::from(z - step * 2300) / MM,
            ];
            for reach in [0.5, 6.0, 20.0, 500.0] {
                assert_eq!(
                    nearest_corner(&image, &may, from, reach),
                    graph.corner_near(from, reach).map(|c| c.1),
                    "{from:?} {reach}"
                );
            }
        }
    }

    #[test]
    fn the_feet_meet_at_the_hosts_height_and_the_rest_stays_on_the_ground() {
        let (mut image, mut session) = stage();
        let (x, z) = beside(&image);
        let mut host = wall(1, plain(), &[(x, z), (x + 20_000, z)]);
        host.points[0].height = Some(9000);
        let mut other = wall(2, plain(), &[(x + 60_000, z), (x + 30_000, z)]);
        other.points[1].attach_end = on(1, RunEnd::End);
        session
            .set_lines(&mut image, vec![host, other.clone()])
            .unwrap();
        let now = session.line(2).unwrap().clone();
        let [first, last] = end_feet(&image, &session, &now);
        assert_eq!(
            last,
            end_feet(&image, &session, session.line(1).unwrap())[1]
        );
        assert_eq!(last[1], 9 * super::super::image::UNIT);
        let ground = ground_for(&image, &session, &now);
        let under = ground.at(now.points[0].metres()[0], now.points[0].metres()[1]);
        assert_eq!(
            first[1],
            (under.unwrap().0 * f64::from(super::super::image::UNIT)).round() as i32,
            "the other end stays on the ground"
        );
        // Let go, the height goes: alone it would be the whole line's.
        let mut lines = session.lines().to_vec();
        detach(&mut lines[1], 1);
        assert_eq!(refusal(session.lines(), &lines), None);
        assert_eq!(
            (lines[1].points[1].height, place(&lines[1], 1)),
            (None, [x + 20_000, z])
        );
        // A line with heights of its own meets a host on the ground at the ground.
        let mut host = wall(1, plain(), &[(x, z), (x + 20_000, z)]);
        host.points[0].attach_end = None;
        other.points[0].height = Some(12_000);
        session.set_lines(&mut image, vec![host, other]).unwrap();
        assert_eq!(
            end_feet(&image, &session, session.line(1).unwrap())[1],
            end_feet(&image, &session, session.line(2).unwrap())[1]
        );
    }

    #[test]
    fn a_ring_is_refused_and_a_loop_of_two_walls_is_not() {
        let mut a = wall(1, plain(), &[(0, 0), (20_000, 0)]);
        let mut b = wall(2, plain(), &[(500, 9000), (20_500, 1000)]);
        // By both ends, each on the other line: a loop.
        a.points[1].attach_end = on(2, RunEnd::End);
        b.points[0].attach_end = on(1, RunEnd::Start);
        let mut lines = vec![a.clone(), b.clone()];
        assert_eq!((fault(&lines, &a), fault(&lines, &b)), (None, None));
        resolve(&mut lines, &drawn_place);
        assert_eq!(place(&lines[0], 1), [20_500, 1000]);
        assert_eq!(place(&lines[1], 0), [0, 0]);
        // The end that A's end stands at, on A's end: a ring, neither offered nor moved.
        assert!(
            offers(&lines, &lines[1], 1, &drawn_place)
                .iter()
                .all(|o| o.0 != on(1, RunEnd::End).unwrap())
        );
        b.points[1].attach_end = on(1, RunEnd::End);
        let mut lines = vec![a.clone(), b.clone()];
        let why = fault(&lines, &b).unwrap();
        assert!(why.contains("ring"), "{why}");
        resolve(&mut lines, &drawn_place);
        assert_eq!(place(&lines[1], 1), [20_500, 1000]);
        // One that hangs on a ring is refused too, and so are its own end and a line gone.
        let mut c = wall(3, plain(), &[(0, 0), (1000, 0)]);
        c.points[0].attach_end = on(1, RunEnd::End);
        let hung = [a, b, c.clone()];
        assert!(fault(&hung, &hung[2]).unwrap().contains("ring"));
        c.points[0].attach_end = on(3, RunEnd::End);
        assert!(fault(&[c.clone()], &c).unwrap().contains("itself"));
        c.points[0].attach_end = on(9, RunEnd::End);
        assert!(fault(&[c.clone()], &c).unwrap().contains("gone"));
    }

    #[test]
    fn a_chain_of_attached_ends_follows_its_first_host_whatever_the_order() {
        let host = wall(5, plain(), &[(0, 0), (20_000, 0)]);
        let mut b = wall(2, plain(), &[(25_000, 0), (50_000, 0)]);
        b.points[0].attach_end = on(5, RunEnd::End);
        let mut c = wall(1, plain(), &[(26_000, 0), (26_000, 9000)]);
        c.points[0].attach_end = on(2, RunEnd::Start);
        let mut lines = vec![c, b, host];
        resolve(&mut lines, &drawn_place);
        assert_eq!(place(&lines[0], 0), [20_000, 0]);
        assert_eq!(followers(&lines, 5), [2, 1]);
        assert_eq!(followers(&lines, 1), Vec::<u32>::new());
        assert_eq!(hosts_first(&lines, &[1, 2, 5]), [5, 2, 1]);
        assert_eq!(hosts_first(&lines, &[2, 1]), [2, 1]);
    }

    #[test]
    fn moving_deleting_lifting_and_joining_are_refused_until_it_is_let_go() {
        let host = wall(1, plain(), &[(0, 0), (20_000, 0)]);
        let mut other = wall(2, plain(), &[(20_000, 0), (30_000, 0), (40_000, 0)]);
        other.points[0].attach_end = on(1, RunEnd::End);
        let before = vec![host, other];
        let with = |change: &dyn Fn(&mut Vec<Line>)| {
            let mut after = before.clone();
            change(&mut after);
            refusal(&before, &after)
        };
        let refused = |why: Option<String>| {
            let why = why.expect("refused");
            assert!(why.to_lowercase().contains("detach"), "{why}");
        };
        refused(with(&|l| l[1].points[0].x += 1));
        refused(with(&|l| l[1].points[0].height = Some(1)));
        refused(with(&|l| {
            l[1].points.remove(0);
        }));
        refused(with(&|l| l[1].points.insert(0, LinePoint::new(1, 1))));
        refused(with(&|l| {
            l.remove(0);
        }));
        // The rest of the line, the host and the line itself are free to change.
        assert_eq!(with(&|l| l[1].points[2].x += 1), None);
        assert_eq!(with(&|l| l[0].points[1].x += 1), None);
        assert_eq!(
            with(&|l| {
                l.remove(1);
            }),
            None
        );
        assert_eq!(with(&|l| detach(&mut l[1], 0)), None);
        for (first, second) in [(1, 2), (2, 1)] {
            let why = line_join::joined(&before, first, second, None).unwrap_err();
            assert!(why.contains("detach it first"), "{why}");
        }
    }

    #[test]
    fn an_attachment_is_kept_in_the_file_and_an_old_line_reads_as_it_was() {
        let mut line = wall(2, plain(), &[(0, 0), (20_000, 0)]);
        let old = toml::to_string(&LineText::of(&line)).unwrap();
        assert!(!old.contains("attach"), "{old}");
        let read = |text: &str| {
            toml::from_str::<LineText>(text)
                .unwrap()
                .into_line(0..0)
                .unwrap()
        };
        assert_eq!(read(&old), line);
        line.points[0].attach_end = at_gap(4, RunEnd::End, 1);
        line.points[1].attach_end = on(3, RunEnd::Start);
        let text = toml::to_string(&LineText::of(&line)).unwrap();
        assert!(
            text.contains("line = 4\nend = \"end\"\ngap = 1"),
            "as the wiki writes it: {text}"
        );
        assert_eq!(read(&text), line);
    }

    #[test]
    fn only_the_ends_of_an_untied_wall_may_be_attached() {
        let mut line = wall(2, plain(), &[(0, 0), (20_000, 0), (30_000, 0)]);
        line.points[1].attach_end = on(1, RunEnd::End);
        assert!(line.problem().unwrap().contains("first or the last"));
        line.points[1].attach_end = None;
        line.points[2].attach_end = on(1, RunEnd::End);
        assert_eq!(line.problem(), None);
        line.tie = Some(tie(TieSide::Right, 4000));
        assert!(line.problem().unwrap().contains("tied to a road"));
        let host = wall(1, plain(), &[(30_000, 0), (50_000, 0)]);
        assert_eq!(
            offers(&[host, line.clone()], &line, 2, &drawn_place),
            [],
            "a tied line's own ends are the tie's"
        );
    }

    fn tie(side: TieSide, distance: i32) -> Tie {
        Tie {
            road: 1,
            side,
            from: 20_000,
            to: 580_000,
            distance,
            round: false,
        }
    }

    fn road(id: u32, main: bool, at: &[(i32, i32)]) -> (Line, Road) {
        let road = Road {
            first: RoadSection {
                road: look(1),
                verge: look(2),
                ..RoadSection::default()
            },
            ground: look(3),
            main,
            ..Road::default()
        };
        let mut line = Line::new(id, Spec::Road(road));
        line.points = at
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        (line, road)
    }

    /// The main road along x, with a road leaving it on its left at each of `sides`, worked.
    fn roads(sides: &[i32]) -> Vec<(Line, Road)> {
        let mut roads = vec![road(1, true, &[(0, 100), (300, 100), (600, 100)])];
        for (n, &x) in sides.iter().enumerate() {
            roads.push(road(10 + n as u32, false, &[(x, 100), (x, 200), (x, 300)]));
        }
        roads
    }

    fn worked(roads: &[(Line, Road)]) -> Vec<TieRoad> {
        let list: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        tie_roads(&list, &[]).unwrap()
    }

    /// Wall line 3 tied to the left of the main road of `roads`, as its tie lays it.
    fn tied(roads: &[(Line, Road)], distance: i32) -> Line {
        let tie = tie(TieSide::Left, distance);
        let mut line = wall(3, snaps(), &[]);
        line.points = retie(&tie, &worked(roads)[0], "wall", &[]).unwrap().points;
        line.tie = Some(tie);
        line
    }

    #[test]
    fn a_tied_walls_ends_at_a_junctions_opening_are_offered_and_followed() {
        let (mut image, mut session) = stage();
        let host = tied(&roads(&[300]), 4000);
        // The wall stops before the opening at x 300 and goes on after it: the ends seen there.
        let ends = ends_of(&host);
        assert_eq!(ends.len(), 4);
        let (stop, on_again) = (host.points[ends[2].1], host.points[ends[3].1]);
        assert!(stop.x < 300_000 && on_again.x > 300_000 && on_again.gap);
        assert_eq!(ends[2].0.label(), "Wall line 3's end before gap 1");
        assert_eq!(ends[3].0.label(), "Wall line 3's start after gap 1");
        let mut other = wall(
            4,
            plain(),
            &[(stop.x + 1000, stop.z + 2000), (stop.x, stop.z + 60_000)],
        );
        let near = offers(&[host.clone(), other.clone()], &other, 0, &drawn_place);
        assert_eq!(near[0].0, at_gap(3, RunEnd::End, 0).unwrap());
        other.points[0].attach_end = Some(near[0].0);
        session
            .set_lines(&mut image, vec![host.clone(), other])
            .unwrap();
        assert_eq!(place(session.line(4).unwrap(), 0), [stop.x, stop.z]);
        // The tie's distance changed: the end moves with the wall's in the one step.
        let farther = tied(&roads(&[300]), 9000);
        let mut lines = session.lines().to_vec();
        lines[0] = farther.clone();
        session.set_lines(&mut image, lines).unwrap();
        let now = farther.points[ends_of(&farther)[2].1];
        assert_eq!(place(session.line(4).unwrap(), 0), [now.x, now.z]);
        assert_ne!((now.x, now.z), (stop.x, stop.z));
    }

    #[test]
    fn an_end_at_a_gap_keeps_to_it_when_junctions_come_and_go() {
        let one = tied(&roads(&[300]), 4000);
        let two = tied(&roads(&[120, 300]), 4000);
        let mut other = wall(4, plain(), &[(0, 0), (300_000, 160_000)]);
        other.points[0].attach_end = at_gap(3, RunEnd::Start, 0);
        let before = vec![one.clone(), other];
        // A junction made before it: the gap is the second now.
        let mut after = vec![two.clone(), before[1].clone()];
        assert_eq!(follow_gaps(&before, &mut after), Vec::<String>::new());
        assert_eq!(after[1].points[0].attach_end, at_gap(3, RunEnd::Start, 1));
        resolve(&mut after, &drawn_place);
        // And back.
        let mut back = vec![one, after[1].clone()];
        assert_eq!(follow_gaps(&after, &mut back), Vec::<String>::new());
        assert_eq!(back[1].points[0].attach_end, at_gap(3, RunEnd::Start, 0));
        // Its own junction gone: let go where it is, and told.
        let mut gone = vec![tied(&roads(&[120]), 4000), after[1].clone()];
        let told = follow_gaps(&after, &mut gone);
        assert_eq!(told.len(), 1);
        assert!(told[0].contains("let go"), "{told:?}");
        assert_eq!(gone[1].points[0].attach_end, None);
        assert_eq!(place(&gone[1], 0), place(&after[1], 0));
    }

    #[test]
    fn an_apply_builds_the_walls_attached_to_it_again_in_one_step() {
        let (mut image, mut session) = stage();
        let original = image.clone();
        let (x, z) = beside(&image);
        let solid = Wall {
            solid: true,
            ..plain()
        };
        let host = wall(1, solid, &[(x, z), (x + 20_000, z)]);
        let mut other = wall(2, solid, &[(x + 60_000, z + 9000), (x + 23_000, z + 700)]);
        other.points[1].attach_end = on(1, RunEnd::End);
        let draft = wall(3, plain(), &[(x, z + 30_000), (x + 9000, z + 30_000)]);
        session
            .set_lines(&mut image, vec![host, other, draft])
            .unwrap();
        // One never built stays a drawing until its own Apply.
        apply(&mut image, &mut session, 1).unwrap();
        assert!(!session.line(2).unwrap().is_built());
        apply(&mut image, &mut session, 2).unwrap();
        let mut lines = session.lines().to_vec();
        lines[0].points[1].z += 5000;
        session.set_lines(&mut image, lines).unwrap();
        assert!(!session.line(2).unwrap().is_built());
        let (steps, before) = (session.steps(), image.clone());
        let said = apply(&mut image, &mut session, 1).unwrap();
        assert!(said.contains("Wall line 2, attached to it"), "{said}");
        assert!(session.line(1).unwrap().is_built() && session.line(2).unwrap().is_built());
        assert_eq!(session.steps(), steps + 1);
        let built = image.clone();
        session.undo(&mut image).unwrap();
        assert_eq!(image.faces, before.faces);
        session.redo(&mut image).unwrap();
        assert_eq!((&image.faces, &image.points), (&built.faces, &built.points));
        // Taken away again, the ground is as it was.
        for id in [2, 1] {
            session.remove_line(&mut image, id).unwrap();
        }
        assert_eq!(image.faces, original.faces);
        // A refused Apply changes nothing.
        let mut lines = session.lines().to_vec();
        lines[0].points[0].attach_end = on(9, RunEnd::End);
        session.set_lines(&mut image, lines).unwrap();
        let (steps, before) = (session.steps(), image.clone());
        let why = apply(&mut image, &mut session, 3).unwrap_err().0;
        assert!(
            why.starts_with("not applied: ") && why.contains("gone"),
            "{why}"
        );
        assert_eq!((session.steps(), &image.faces), (steps, &before.faces));
        assert!(session.can_undo() && !session.can_redo());
    }
}
