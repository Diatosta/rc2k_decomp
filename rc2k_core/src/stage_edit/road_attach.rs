//! A road line's end attached to another road line: the end's point lies on the other road's
//! middle at a way along it, at the road's height there, and follows the road when it is moved,
//! reshaped or given other heights (`resolve`). The point is not moved, lifted or taken away on its
//! own while it is attached (`refusal`); detaching it (clearing `LinePoint::attach`) leaves it
//! where it is.

use super::EditError;
use super::lines::{Line, LinePoint, Spec};
use super::road_line::{self, Road};
use serde::{Deserialize, Serialize};

/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// What a road line's end is attached to: the road line (its number) and the way along it, in
/// millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attach {
    pub road: u32,
    pub way: i32,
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

/// The roads end `end` of road line `line` can be attached to: the other road lines whose middle
/// passes within `OFFER_WITHIN` of the end, nearest first, each with the way along it and the
/// distance.
pub fn offers(lines: &[Line], line: &Line, end: usize) -> Vec<(u32, i32, f64)> {
    let Some(point) = line.points.get(end) else {
        return Vec::new();
    };
    let at = point.metres();
    let mut found: Vec<(u32, i32, f64)> = lines
        .iter()
        .filter(|h| h.id != line.id && h.points.len() >= 2)
        .filter_map(|h| {
            let (way, away) = road_line::nearest_way(h, road_of(h)?, at).ok()?;
            (away <= OFFER_WITHIN).then_some((h.id, (way * MM).round() as i32, away))
        })
        .collect();
    found.sort_by(|a, b| a.2.total_cmp(&b.2));
    found
}

/// The attached ends of `lines` put on the roads they are attached to, the roads first (a road
/// attached to a road that is itself attached follows it): the point's place and height are the
/// road's at its way (the way beyond the road's end is refused). Refused, with the reason, when a
/// road is not there, is not a road line, is the line itself, or the attachments go in a ring.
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
        let way = f64::from(a.way) / MM;
        let (place, height, length) = road_line::place_at(host, road, way)?;
        if way < 0.0 || way > length + 1.0e-6 {
            return Err(EditError::new(format!(
                "{label} is attached {way:.1} m along {}, which is {length:.1} m long: move the attachment in, or detach it",
                host.label()
            )));
        }
        let p = &mut lines[i].points[k];
        p.x = (place[0] * MM).round() as i32;
        p.z = (place[1] * MM).round() as i32;
        p.height = Some((height * MM).round() as i32);
    }
    Ok(())
}

/// Why the change from `before` to `after` is not allowed, if it is not: an attached point moved,
/// lifted or taken away on its own, or a road that has another attached taken away. (Changing
/// `attach` itself, to another way or to none, is the way to move it or let it go; letting go
/// leaves the point as it is.)
pub fn refusal(before: &[Line], after: &[Line]) -> Option<String> {
    for b in before {
        for (k, a) in ends(b) {
            let Some(l) = after.iter().find(|l| l.id == b.id) else {
                continue;
            };
            let at = b.points[k];
            let kept = l
                .points
                .iter()
                .position(|p| p.attach.is_some_and(|n| n.road == a.road));
            let stays = |p: &LinePoint| p.x == at.x && p.z == at.z && p.height == at.height;
            let held = match kept {
                Some(j) => (j == 0 || j + 1 == l.points.len()) && stays(&l.points[j]),
                // Let go: the point stays as it was.
                None => l.points.len() == b.points.len() && stays(&l.points[k]),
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
    use crate::stage_edit::look::Look;

    fn road_line(id: u32, main: bool, pts: &[(i32, i32)]) -> Line {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        let r = Road {
            road: look(0x44),
            verge: look(0x50),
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

    #[test]
    fn an_attached_end_follows_the_road_and_takes_its_height() {
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(150, 80), (150, 40)]),
        ];
        lines[1].points[1].attach = Some(Attach {
            road: 1,
            way: 150_000,
        });
        resolve(&mut lines).unwrap();
        assert_eq!((lines[1].points[1].x, lines[1].points[1].z), (150_000, 0));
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
        let (place, height, _) =
            road_line::place_at(&lines[0], road_of(&lines[0]).unwrap(), 150.0).unwrap();
        assert_eq!(lines[1].points[1].x, (place[0] * 1000.0).round() as i32);
        assert_eq!(
            lines[1].points[1].height,
            Some((height * 1000.0).round() as i32)
        );
    }

    #[test]
    fn attachments_in_a_ring_are_refused() {
        let mut lines = vec![
            road_line(1, true, &[(0, 0), (100, 0), (200, 0), (300, 0)]),
            road_line(2, false, &[(0, 50), (100, 50), (200, 50)]),
        ];
        lines[0].points[0].attach = Some(Attach {
            road: 2,
            way: 10_000,
        });
        lines[1].points[0].attach = Some(Attach {
            road: 1,
            way: 10_000,
        });
        assert!(resolve(&mut lines).unwrap_err().0.contains("ring"));
    }

    #[test]
    fn a_way_beyond_the_road_and_an_inner_point_are_refused() {
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(150, 80), (150, 40)]),
        ];
        lines[1].points[1].attach = Some(Attach {
            road: 1,
            way: 900_000,
        });
        assert!(resolve(&mut lines).unwrap_err().0.contains("long"));
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(150, 80), (150, 60), (150, 40)]),
        ];
        lines[1].points[1].attach = Some(Attach {
            road: 1,
            way: 100_000,
        });
        assert!(resolve(&mut lines).is_err());
    }

    #[test]
    fn an_attached_point_is_not_moved_but_can_be_detached() {
        let mut lines = vec![
            straight(1, true),
            road_line(2, false, &[(150, 80), (150, 40)]),
        ];
        lines[1].points[1].attach = Some(Attach {
            road: 1,
            way: 150_000,
        });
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
        // The way is the attachment's own to change; the host moving is fine.
        let mut slid = lines.clone();
        slid[1].points[1].attach = Some(Attach {
            road: 1,
            way: 100_000,
        });
        assert_eq!(refusal(&lines, &slid), None);
        let mut host_moved = lines.clone();
        host_moved[0].points[2].z += 5_000;
        assert_eq!(refusal(&lines, &host_moved), None);
    }
}
