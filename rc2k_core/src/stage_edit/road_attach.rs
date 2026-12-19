//! A road line's end attached to another road line: the end's point lies on the other road's
//! middle, anchored to one of that road's points (the last one at or before the place) and a way
//! from it along the road, at the road's height there. It follows the road when it is moved,
//! reshaped or given other heights, and above all follows its anchor point (`resolve`): moving the
//! point carries the end. The point is not moved, lifted or taken away on its own while it is
//! attached (`refusal`); detaching it (clearing `LinePoint::attach`) leaves it where it is. Points
//! are numbered by place in their line, so an edit that puts a point into the host road, takes
//! one away or turns it round keeps its attached ends on the same points (`renumber`).

use super::EditError;
use super::lines::{Line, LinePoint, Spec};
use super::road_line::{self, Road};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// How near along the road (metres) a place may be to a point of the road for an attachment made
/// there to be on the point exactly.
pub const SNAP: f64 = 0.5;

/// What a road line's end is attached to: the road line (its number), the point of it that
/// carries the end (counted from 0 in the line) and the way from that point along the road, in
/// millimetres (negative: back along it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attach {
    pub road: u32,
    pub point: u32,
    pub from: i32,
}

/// The attachment of an end to point `k` of road line `road`, exactly on it.
pub fn at_point(road: u32, k: usize) -> Attach {
    Attach {
        road,
        point: k as u32,
        from: 0,
    }
}

/// The attached ends of `line`: the point's number and what it is attached to.
pub fn ends(line: &Line) -> Vec<(usize, Attach)> {
    let last = line.points.len().saturating_sub(1);
    line.points
        .iter()
        .enumerate()
        .filter_map(|(k, p)| p.attach.map(|a| (k, a)))
        .filter(|&(k, _)| k == 0 || k == last)
        .collect()
}

/// Every attached point of `line` is an end of it.
fn only_on_ends(line: &Line) -> Option<String> {
    let last = line.points.len().saturating_sub(1);
    line.points
        .iter()
        .enumerate()
        .find(|&(k, p)| p.attach.is_some() && k != 0 && k != last)
        .map(|(k, _)| {
            format!(
                "{}: point {} is attached to a road, only the first or the last point of a line may be",
                line.label(),
                k + 1
            )
        })
}

/// The road of `line`.
fn road_of(line: &Line) -> Option<Road> {
    match line.spec {
        Spec::Road(r) => Some(r),
        _ => None,
    }
}

/// How far from another road's middle an end may be for the editor to offer attaching it, in metres.
pub const OFFER_WITHIN: f64 = 12.0;

/// The attachment of a place `at` (metres) to road line `host`, with how far the host's middle is
/// from it.
fn attachment_at(host: &Line, at: [f64; 2]) -> Option<(Attach, f64)> {
    let found = road_line::anchor_near(host, road_of(host)?, at, SNAP).ok()?;
    Some((
        Attach {
            road: host.id,
            point: found.point as u32,
            from: (found.from * MM).round() as i32,
        },
        found.away,
    ))
}

/// The roads end `end` of road line `line` can be attached to: the other road lines whose middle
/// passes within `OFFER_WITHIN` of the end, nearest first, each as the attachment it would be and
/// the distance.
pub fn offers(lines: &[Line], line: &Line, end: usize) -> Vec<(Attach, f64)> {
    let Some(point) = line.points.get(end) else {
        return Vec::new();
    };
    let at = point.metres();
    let mut found: Vec<(Attach, f64)> = lines
        .iter()
        .filter(|h| h.id != line.id && h.points.len() >= 2)
        .filter_map(|h| attachment_at(h, at))
        .filter(|&(_, away)| away <= OFFER_WITHIN)
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

/// The attachment `a` anchored to point `point` of its road instead, the end kept where it is: the
/// way from the new point is worked out from the place the old anchor gave. `lines` are the lines
/// as they are; `Err` with the reason when the road or the point is not there.
pub fn with_point(lines: &[Line], a: Attach, point: u32) -> Result<Attach, EditError> {
    let host = lines
        .iter()
        .find(|l| l.id == a.road)
        .ok_or_else(|| EditError::new(format!("Road line {} is gone", a.road)))?;
    let road = road_of(host)
        .ok_or_else(|| EditError::new(format!("{} is not a road line", host.label())))?;
    let here = road_line::place_from_point(host, road, a.point as usize, f64::from(a.from) / MM)?;
    let there = road_line::place_from_point(host, road, point as usize, 0.0)?;
    let (Some(here), Some(there)) = (here, there) else {
        return Err(EditError::new(format!(
            "{} has no point {} ({} points)",
            host.label(),
            point + 1,
            host.points.len()
        )));
    };
    Ok(Attach {
        point,
        from: ((here.way - there.way) * MM).round() as i32,
        ..a
    })
}

/// The attached ends of `lines` put on the roads they are attached to, the roads first (a road
/// attached to a road that is itself attached follows it): the point's place and height are the
/// road's at its anchor point and way from it (a way beyond the road's end is refused). Refused,
/// with the reason, when a road is not there, is not a road line, is the line itself, has not the
/// anchor point, or the attachments go in a ring.
pub fn resolve(lines: &mut [Line]) -> Result<(), EditError> {
    for l in lines.iter() {
        if let Some(why) = only_on_ends(l) {
            return Err(EditError::new(why));
        }
    }
    let mut todo: Vec<(usize, usize, Attach)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        for (k, a) in ends(l) {
            todo.push((i, k, a));
        }
    }
    while !todo.is_empty() {
        // A road whose own ends are all put first.
        let next = todo.iter().position(|&(_, _, a)| {
            lines
                .iter()
                .position(|l| l.id == a.road)
                .is_none_or(|h| todo.iter().all(|t| t.0 != h))
        });
        let Some(at) = next else {
            let (i, _, a) = todo[0];
            return Err(EditError::new(format!(
                "{} is attached to Road line {}, which is attached back to it through other roads: attached roads must not go in a ring",
                lines[i].label(),
                a.road
            )));
        };
        let (i, k, a) = todo.remove(at);
        let label = lines[i].label();
        let Some(host) = lines.iter().find(|l| l.id == a.road) else {
            return Err(EditError::new(format!(
                "{label} is attached to Road line {}, which is gone: detach it",
                a.road
            )));
        };
        let Some(road) = road_of(host) else {
            return Err(EditError::new(format!(
                "{label} is attached to {}, which is not a road line: detach it",
                host.label()
            )));
        };
        if host.id == lines[i].id {
            return Err(EditError::new(format!(
                "{label} is attached to itself: detach it"
            )));
        }
        if host.points.len() < 2 {
            return Err(EditError::new(format!(
                "{label} is attached to {}, which has no road yet",
                host.label()
            )));
        }
        let from = f64::from(a.from) / MM;
        let Some(found) = road_line::place_from_point(host, road, a.point as usize, from)? else {
            return Err(EditError::new(format!(
                "{label} is attached to point {} of {}, which has only {} points: detach it",
                a.point + 1,
                host.label(),
                host.points.len()
            )));
        };
        if found.way < -1.0e-6 || found.way > found.length + 1.0e-6 {
            return Err(EditError::new(format!(
                "{label} is attached {from:.1} m from point {} of {}, which puts it {:.1} m along a road {:.1} m long: move the attachment in, or detach it",
                a.point + 1,
                host.label(),
                found.way,
                found.length
            )));
        }
        let p = &mut lines[i].points[k];
        p.x = (found.place[0] * MM).round() as i32;
        p.z = (found.place[1] * MM).round() as i32;
        p.height = Some((found.height * MM).round() as i32);
    }
    Ok(())
}

/// How the points of a road line were changed, for `renumber`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renumber {
    /// A point was put in at this place (the ones from it on are one place later).
    Inserted(usize),
    /// The points of these places (as they were) were taken away.
    Removed(BTreeSet<usize>),
    /// The points were put the other way round.
    Reversed,
}

/// Keeps the ends attached to road line `host` on the same points of it after its points were
/// changed as `how` tells (`lines` hold the change already). A way from a point back or ahead is
/// kept with the point; an end whose anchor point was taken away is anchored again to the nearest
/// point of the road, where it is; an end between its anchor and a point put in is anchored to the
/// new point.
pub fn renumber(lines: &mut [Line], host: u32, how: &Renumber) {
    let Some(host_line) = lines.iter().find(|l| l.id == host).cloned() else {
        return;
    };
    let count = host_line.points.len();
    let last = count.saturating_sub(1) as u32;
    for line in lines.iter_mut().filter(|l| l.id != host) {
        let ends: Vec<(usize, Attach)> = ends(line)
            .into_iter()
            .filter(|(_, a)| a.road == host)
            .collect();
        for (k, a) in ends {
            let at = line.points[k].metres();
            let again = || attachment_at(&host_line, at).map(|(n, _)| n);
            let n = match how {
                Renumber::Inserted(place) => {
                    let place = *place as u32;
                    if a.point >= place {
                        Some(Attach {
                            point: a.point + 1,
                            ..a
                        })
                    } else if a.point + 1 == place && a.from > 0 {
                        again()
                    } else {
                        Some(a)
                    }
                }
                Renumber::Removed(gone) => {
                    if gone.contains(&(a.point as usize)) {
                        again()
                    } else {
                        let before = gone.iter().filter(|&&g| g < a.point as usize).count();
                        Some(Attach {
                            point: a.point - before as u32,
                            ..a
                        })
                    }
                }
                Renumber::Reversed => Some(Attach {
                    point: last.saturating_sub(a.point),
                    from: -a.from,
                    ..a
                }),
            };
            let mut n = n.unwrap_or(a);
            // No road is left to hold the end: it keeps to the last point there is.
            n.point = n.point.min(last);
            line.points[k].attach = Some(n);
        }
    }
}

/// Why the change from `before` to `after` is not allowed, if it is not: an attached point moved,
/// lifted or taken away on its own, or a road that has another attached taken away. (Changing
/// `attach` itself, to another anchor or to none, is the way to move it or let it go; letting go
/// leaves the point as it is.) Each end is judged as that end: the start by the line's first point,
/// the end by its last, so both may be attached to one road.
pub fn refusal(before: &[Line], after: &[Line]) -> Option<String> {
    for b in before {
        for (k, a) in ends(b) {
            let Some(l) = after.iter().find(|l| l.id == b.id) else {
                continue;
            };
            let at = b.points[k];
            let j = if k == 0 {
                0
            } else {
                l.points.len().saturating_sub(1)
            };
            let kept = l
                .points
                .get(j)
                .is_some_and(|p| p.attach.is_some_and(|n| n.road == a.road));
            let stays = |p: &LinePoint| p.x == at.x && p.z == at.z && p.height == at.height;
            let held = if kept {
                stays(&l.points[j])
            } else {
                // Let go: the point stays as it was.
                l.points.len() == b.points.len() && stays(&l.points[k])
            };
            if !held {
                return Some(format!(
                    "{}: its end is attached to Road line {}, so it is that road's: press Detach first to move, lift or take away the point",
                    b.label(),
                    a.road
                ));
            }
        }
    }
    for b in before {
        let hosted = before
            .iter()
            .any(|o| o.id != b.id && ends(o).iter().any(|(_, a)| a.road == b.id));
        if hosted && !after.iter().any(|l| l.id == b.id) {
            return Some(format!(
                "{} has a road attached to it: detach that road first",
                b.label()
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::line_tool;
    use crate::stage_edit::look::Look;
    use crate::stage_edit::road_sections::RoadSection;

    fn road_line(id: u32, main: bool, pts: &[(i32, i32)]) -> Line {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        let r = Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            main,
            ..Road::default()
        };
        let mut l = Line::new(id, Spec::Road(r));
        l.points = pts
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        l
    }

    fn straight(id: u32, main: bool) -> Line {
        road_line(id, main, &[(0, 0), (100, 0), (200, 0), (300, 0)])
    }

    fn on(road: u32, point: u32, from: i32) -> Option<Attach> {
        Some(Attach { road, point, from })
    }

    /// Road line 1 (straight) with road line 2 (two points) whose end is attached at `point` and
    /// `from`.
    fn pair(point: u32, from: i32) -> Vec<Line> {
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(150, 80), (150, 40)]),
        ];
        lines[1].points[1].attach = on(1, point, from);
        lines
    }

    fn end_of(lines: &[Line], id: u32, k: usize) -> (i32, i32) {
        let p = &lines.iter().find(|l| l.id == id).unwrap().points[k];
        (p.x, p.z)
    }

    #[test]
    fn an_attached_end_follows_the_road_and_takes_its_height() {
        let mut lines = pair(1, 50_000);
        resolve(&mut lines).unwrap();
        assert_eq!(end_of(&lines, 2, 1), (150_000, 0));
        let flat = lines[1].points[1].height;
        assert!(flat.is_some());
        // The host moves and rises: the end follows, exactly on it.
        for p in &mut lines[0].points {
            p.z += 10_000;
        }
        lines[0].points[2].height = Some(flat.unwrap() + 3_000);
        resolve(&mut lines).unwrap();
        assert_eq!(lines[1].points[1].z, 10_000);
        assert!(lines[1].points[1].height.unwrap() > flat.unwrap());
    }

    #[test]
    fn an_end_follows_the_point_it_is_anchored_to() {
        // Attached 4 m along from point 5's neighbour: moving that point carries the end with it,
        // at the same distance along the reshaped road (it does not stay at the old way).
        let mut lines = vec![
            road_line(
                1,
                true,
                &[(0, 0), (100, 0), (200, 0), (300, 0), (400, 0), (500, 0)],
            ),
            road_line(2, false, &[(402, 60), (402, 20)]),
        ];
        lines[1].points[1].attach = on(1, 4, 2_000);
        resolve(&mut lines).unwrap();
        assert_eq!(end_of(&lines, 2, 1), (402_000, 0));
        // Point 5 (number 4) is moved 30 m sideways and 20 m back.
        lines[0].points[4].x -= 20_000;
        lines[0].points[4].z += 30_000;
        resolve(&mut lines).unwrap();
        let (x, z) = end_of(&lines, 2, 1);
        let (px, pz) = (lines[0].points[4].x, lines[0].points[4].z);
        let (dx, dz) = (f64::from(x - px), f64::from(z - pz));
        let apart = (dx * dx + dz * dz).sqrt() / 1000.0;
        // Still 2 m along the road from the point (the road there is no longer straight, so the
        // straight distance is a little less), not left 402 m along the old road.
        assert!((1.5..=2.0).contains(&apart), "{apart}");
        assert!(z > 20_000, "{z}");
    }

    #[test]
    fn an_end_attached_at_a_point_stays_exactly_on_it() {
        let mut lines = pair(2, 0);
        resolve(&mut lines).unwrap();
        assert_eq!(end_of(&lines, 2, 1), (200_000, 0));
        lines[0].points[2].x += 7_000;
        lines[0].points[2].z += 25_000;
        let (px, pz) = (lines[0].points[2].x, lines[0].points[2].z);
        resolve(&mut lines).unwrap();
        assert_eq!(end_of(&lines, 2, 1), (px, pz));
    }

    #[test]
    fn an_attachment_near_a_point_snaps_to_it_and_far_from_one_does_not() {
        let lines = vec![straight(1, true), road_line(2, false, &[(0, 90), (101, 5)])];
        let near = offers(&lines, &lines[1], 1);
        assert_eq!(near.len(), 1);
        // 1 m past point 2 (number 1): outside the snap, so a way from that point.
        assert_eq!(near[0].0.point, 1);
        assert!((near[0].0.from - 1_000).abs() <= 2, "{:?}", near[0].0);
        let lines = vec![straight(1, true), road_line(2, false, &[(0, 90), (100, 5)])];
        let at = offers(&lines, &lines[1], 1);
        assert_eq!(
            at[0].0,
            Attach {
                road: 1,
                point: 1,
                from: 0
            }
        );
        let lines = vec![straight(1, true), road_line(2, false, &[(0, 90), (160, 5)])];
        let far = offers(&lines, &lines[1], 1);
        assert_eq!(far[0].0.point, 1);
        assert!((far[0].0.from - 60_000).abs() <= 2, "{:?}", far[0].0);
    }

    #[test]
    fn attachments_in_a_ring_are_refused() {
        let mut lines = vec![
            road_line(1, true, &[(0, 0), (100, 0), (200, 0), (300, 0)]),
            road_line(2, false, &[(0, 50), (100, 50), (200, 50)]),
        ];
        lines[0].points[0].attach = on(2, 0, 10_000);
        lines[1].points[0].attach = on(1, 0, 10_000);
        assert!(resolve(&mut lines).unwrap_err().0.contains("ring"));
    }

    #[test]
    fn a_way_beyond_the_road_a_missing_point_and_an_inner_point_are_refused() {
        let mut lines = pair(3, 900_000);
        assert!(resolve(&mut lines).unwrap_err().0.contains("long"));
        let mut lines = pair(9, 0);
        assert!(resolve(&mut lines).unwrap_err().0.contains("only 4 points"));
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(150, 80), (150, 60), (150, 40)]),
        ];
        lines[1].points[1].attach = on(1, 1, 0);
        assert!(resolve(&mut lines).is_err());
    }

    #[test]
    fn an_attached_point_is_not_moved_but_can_be_detached() {
        let mut lines = pair(1, 50_000);
        resolve(&mut lines).unwrap();
        let mut moved = lines.clone();
        moved[1].points[1].x += 500;
        assert!(refusal(&lines, &moved).unwrap().contains("Detach"));
        let mut lifted = lines.clone();
        lifted[1].points[1].height = Some(1);
        assert!(refusal(&lines, &lifted).is_some());
        let mut deleted = lines.clone();
        deleted[1].points.pop();
        assert!(refusal(&lines, &deleted).is_some());
        let mut host_gone = lines.clone();
        host_gone.remove(0);
        assert!(
            refusal(&lines, &host_gone)
                .unwrap()
                .contains("attached to it")
        );
        let mut freed = lines.clone();
        freed[1].points[1].attach = None;
        assert_eq!(refusal(&lines, &freed), None);
        // The anchor is the attachment's own to change; the host moving is fine.
        let mut slid = lines.clone();
        slid[1].points[1].attach = on(1, 1, 0);
        assert_eq!(refusal(&lines, &slid), None);
        let mut host_moved = lines.clone();
        host_moved[0].points[2].z += 5_000;
        assert_eq!(refusal(&lines, &host_moved), None);
    }

    /// A road line 2 with its start and end both on the straight road 1 (or the end on road 3).
    fn both_ends(end_road: u32) -> Vec<Line> {
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(50, 0), (50, 40), (250, 40), (250, 0)]),
            road_line(3, false, &[(250, 0), (250, -100)]),
        ];
        lines[1].points[0].attach = on(1, 0, 50_000);
        lines[1].points[3].attach = on(end_road, 0, 0);
        lines[2].points[0].attach = on(1, 2, 50_000);
        lines
    }

    #[test]
    fn both_ends_of_a_line_may_attach_to_one_road_or_to_two() {
        for end_road in [1, 3] {
            let mut lines = both_ends(end_road);
            if end_road == 1 {
                lines[1].points[3].attach = on(1, 2, 50_000);
            }
            resolve(&mut lines).unwrap();
            assert_eq!(end_of(&lines, 2, 0), (50_000, 0));
            // Nothing changing is allowed, with either end named by the road it is on.
            assert_eq!(refusal(&lines, &lines.clone()), None);
        }
    }

    #[test]
    fn attaching_the_start_when_the_end_is_on_the_same_road_is_allowed() {
        let mut before = both_ends(1);
        before[1].points[3].attach = on(1, 2, 50_000);
        before[1].points[0].attach = None;
        resolve(&mut before).unwrap();
        let mut after = before.clone();
        after[1].points[0].attach = on(1, 0, 50_000);
        assert_eq!(refusal(&before, &after), None);
        // And the end's own point still cannot move on its own.
        after[1].points[3].x += 1_000;
        assert!(refusal(&before, &after).is_some());
        // Two roads: the start on road 1 and the end on road 3, each kept by its end.
        let mut lines = both_ends(3);
        resolve(&mut lines).unwrap();
        let mut moved = lines.clone();
        moved[1].points[0].z += 1;
        assert!(refusal(&lines, &moved).is_some());
        let mut start_freed = lines.clone();
        start_freed[1].points[0].attach = None;
        assert_eq!(refusal(&lines, &start_freed), None);
    }

    #[test]
    fn a_point_put_into_the_host_keeps_the_end_on_its_point() {
        let mut chosen = BTreeSet::new();
        let mut put = |lines: &mut Vec<Line>, x: i32, at: usize| {
            line_tool::put_point(&mut lines[0], &mut chosen, LinePoint::new(x, 0), Some(at));
            renumber(lines, 1, &Renumber::Inserted(at));
        };
        // Before the anchor: the anchor is a place later, the end stays.
        let mut lines = pair(2, 30_000);
        resolve(&mut lines).unwrap();
        let end = end_of(&lines, 2, 1);
        put(&mut lines, 50_000, 1);
        assert_eq!(lines[1].points[1].attach, on(1, 3, 30_000));
        resolve(&mut lines).unwrap();
        assert_eq!(end_of(&lines, 2, 1), end);
        // After the end: nothing changes.
        let mut lines = pair(2, 30_000);
        resolve(&mut lines).unwrap();
        put(&mut lines, 250_000, 3);
        assert_eq!(lines[1].points[1].attach, on(1, 2, 30_000));
        // Between the anchor and the end: the end is anchored to the new point.
        let mut lines = pair(1, 80_000);
        resolve(&mut lines).unwrap();
        put(&mut lines, 150_000, 2);
        assert_eq!(lines[1].points[1].attach, on(1, 2, 30_000));
    }

    #[test]
    fn points_taken_from_the_host_renumber_the_anchor_or_move_it() {
        let mut lines = pair(2, 30_000);
        resolve(&mut lines).unwrap();
        let (x, z) = end_of(&lines, 2, 1);
        // A point before it goes: the anchor is a place earlier, the end stays.
        let mut chosen = BTreeSet::from([0]);
        line_tool::remove_points(&mut lines[0], &mut chosen);
        renumber(&mut lines, 1, &Renumber::Removed(BTreeSet::from([0])));
        assert_eq!(lines[1].points[1].attach, on(1, 1, 30_000));
        resolve(&mut lines).unwrap();
        assert_eq!(end_of(&lines, 2, 1), (x, z));
        // The anchor point itself goes: the nearest point is the anchor, the end stays where it is.
        let mut chosen = BTreeSet::from([1]);
        line_tool::remove_points(&mut lines[0], &mut chosen);
        renumber(&mut lines, 1, &Renumber::Removed(BTreeSet::from([1])));
        let a = lines[1].points[1].attach.unwrap();
        assert_eq!(a.point, 0);
        resolve(&mut lines).unwrap();
        let (nx, nz) = end_of(&lines, 2, 1);
        assert!((nx - x).abs() < 5 && (nz - z).abs() < 5, "{nx} {nz}");
        // Box delete: several at once, anchor among them.
        let mut lines = pair(2, 0);
        let gone = BTreeSet::from([1, 2]);
        let mut chosen = gone.clone();
        line_tool::remove_points(&mut lines[0], &mut chosen);
        renumber(&mut lines, 1, &Renumber::Removed(gone));
        let a = lines[1].points[1].attach.unwrap();
        assert!(a.point <= 1);
        resolve(&mut lines).unwrap();
    }

    #[test]
    fn turning_the_host_round_keeps_the_end_on_its_point() {
        let mut lines = pair(1, 30_000);
        resolve(&mut lines).unwrap();
        let at = end_of(&lines, 2, 1);
        line_tool::reverse(&mut lines[0]).unwrap();
        renumber(&mut lines, 1, &Renumber::Reversed);
        assert_eq!(lines[1].points[1].attach, on(1, 2, -30_000));
        resolve(&mut lines).unwrap();
        let now = end_of(&lines, 2, 1);
        assert!(
            (now.0 - at.0).abs() < 5 && (now.1 - at.1).abs() < 5,
            "{now:?}"
        );
    }

    #[test]
    fn the_anchor_can_be_changed_with_the_end_kept_where_it_is() {
        let mut lines = pair(1, 50_000);
        resolve(&mut lines).unwrap();
        let a = lines[1].points[1].attach.unwrap();
        let b = with_point(&lines, a, 2).unwrap();
        assert_eq!((b.point, b.from), (2, -50_000));
        assert!(with_point(&lines, a, 9).is_err());
    }
}
