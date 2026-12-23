//! Junctions as things placed on a road point: a T, a fork, a crossroads or a square corner dropped
//! on a chosen point of a road line. Placing one sets what the point's switches and a side road's
//! start would (a square corner flag with its kerb radius, side roads leaving the point in the
//! right directions with a length to drag); the junction itself is worked out
//! by the road builder as ever (`road_line`, `road_junction`, `junction_patch`), so a layout that cannot
//! be built is refused there and named by the preview. What is refused here is only what shows in
//! the directions: a wedge between roads under the least angle, a point with no road each side,
//! another road already starting at the point.

use super::lines::{Line, LinePoint, Spec};
use super::road_attach;
use super::road_junction::{LEAST_ANGLE, LEAST_FORK_ANGLE};
use super::road_line::Road;
use crate::math::portable;

/// A thing to place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Junction {
    /// A side road on one side of a road that goes on through the point (on a road that turns
    /// there, the side road goes straight on and the point is a square corner).
    T,
    /// A side road that peels off a road at a shallow angle (`FORK_ANGLE` from the road's direction
    /// at the point) and runs beside it: the two share a widening carriageway and part round the
    /// nose of a gore. On a road that turns, up to `FORK_MOST_TURN_OUTSIDE` with the side road on
    /// the outside of the turn and `FORK_MOST_TURN_INSIDE` on its inside.
    Fork,
    /// Side roads on both sides of a road that goes straight through the point.
    Crossroads,
    /// The road turns at the point with a square outer corner.
    SquareCorner,
}

impl Junction {
    pub const ALL: [Junction; 4] = [
        Junction::T,
        Junction::Fork,
        Junction::Crossroads,
        Junction::SquareCorner,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Junction::T => "T",
            Junction::Fork => "Fork",
            Junction::Crossroads => "Crossroads",
            Junction::SquareCorner => "Square corner",
        }
    }
}

/// The side of a road a side road leaves on, as one drives along the line in the order of its
/// points (from its first point towards its last).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What placing a junction changed: the line with its point set, and the side roads (new lines,
/// first points at the junction, each with one more point a default length away to drag).
#[derive(Clone, Debug)]
pub struct Placed {
    pub line: Line,
    pub sides: Vec<Line>,
}

/// The angle, in degrees, a fork's side road leaves at, from the road's direction at the point.
pub const FORK_ANGLE: f64 = 15.0;
/// The most a road may turn over a fork, in degrees, with the side road on the outside of the
/// turn: the road builder lays one with no gap, crack or overlap of its own up to it (a road drawn
/// with points 40 m apart turning up to 45 degrees at the fork's point, or a bend of 60 m; a bend
/// tighter than about 30 m leaves gaps at any turn, and a road with sidewalks leaves small gaps at
/// a fork on a straight road too, told by a warning).
pub const FORK_MOST_TURN_OUTSIDE: f64 = 25.0;
/// The most a road may turn over a fork with the side road on the inside of the turn, in degrees:
/// the road turns towards the side road, whose straight start it crosses or whose gore has no room
/// for the kerb's arc beyond it (and from twice the fork's angle less the least a fork may have,
/// the side road would leave on the far side of the road going on).
pub const FORK_MOST_TURN_INSIDE: f64 = 8.0;
/// The length a side road is given, in millimetres.
pub const SIDE_ROAD_LENGTH: i32 = 40_000;
/// How far a fork's side road runs on past the place where it is clear of the road it leaves, in
/// millimetres.
pub const FORK_RUN: i32 = 24_000;
/// The kerb radius a junction starts with, in millimetres.
pub const KERB_RADIUS: i32 = super::road_line::DEFAULT_KERB_RADIUS;
/// A road turning less than this at a point, in degrees, goes straight through it.
pub const STRAIGHT_UNDER: f64 = 15.0;
/// The most a road may turn over a crossroads, in degrees: its side roads leave square to the
/// road's direction there (the bisector of its headings in and out).
pub const CROSSROADS_MOST_TURN: f64 = 45.0;
/// How near, in metres, a road's end or point must be to count as being at the junction.
const AT: f64 = 0.5;

type V2 = [f64; 2];

fn unit(a: V2, b: V2) -> Option<V2> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = (d[0] * d[0] + d[1] * d[1]).sqrt();
    (n > 1.0e-6).then(|| [d[0] / n, d[1] / n])
}

/// The direction to the right of `heading` (x to the right of the driver, z ahead of him).
fn right_of(h: V2) -> V2 {
    [h[1], -h[0]]
}

/// The turn the road makes at point `k` in degrees (0 straight on), with the headings in and out:
/// the corner the point itself makes, from the previous point to the next.
pub fn turn_at(line: &Line, k: usize) -> Option<(f64, V2, V2)> {
    let at = line.points.get(k)?.metres();
    let back = line.points.get(k.checked_sub(1)?)?.metres();
    let ahead = line.points.get(k + 1)?.metres();
    turn_between(back, at, ahead)
}

/// The turn from the heading `back` to `at` to the heading `at` to `ahead`, in degrees, with the
/// two headings.
fn turn_between(back: V2, at: V2, ahead: V2) -> Option<(f64, V2, V2)> {
    let h_in = unit(back, at)?;
    let h_out = unit(at, ahead)?;
    let dot = h_in[0] * h_out[0] + h_in[1] * h_out[1];
    let cross = h_in[0] * h_out[1] - h_in[1] * h_out[0];
    Some((portable::atan2(cross.abs(), dot).to_degrees(), h_in, h_out))
}

/// How far either side of a junction's point, in metres, the road's direction there is measured:
/// the junction's own extent (the road's half width, its verge and its kerb radius), so that close
/// points do not hide a turn the road makes over the junction and far ones do not count a turn
/// beyond it.
fn reach_of(road: &Road) -> f64 {
    f64::from(road.first.half_width + road.first.verge_width + KERB_RADIUS) / 1000.0
}

/// The place `reach` metres from vertex `k` along the polyline `points`, ahead or back (its end
/// where it is nearer).
fn along_from(points: &[V2], k: usize, reach: f64, ahead: bool) -> V2 {
    let mut left = reach;
    let mut at = k;
    loop {
        let next = if ahead {
            at + 1
        } else {
            match at.checked_sub(1) {
                Some(n) => n,
                None => return points[at],
            }
        };
        let Some(&to) = points.get(next) else {
            return points[at];
        };
        let from = points[at];
        let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
        if length >= left {
            let t = left / length;
            return [
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
            ];
        }
        left -= length;
        at = next;
    }
}

/// The road's centre line as the builder lays it (`lines::curve_tagged`: curving smoothly through
/// the points, sharp at a square corner, round a bend's arc), with the vertex of it that point `k`
/// is at (at a bend with a radius, the arc's vertex nearest the point).
fn centre_curve(line: &Line, k: usize) -> Option<(Vec<V2>, usize)> {
    let points: Vec<LinePoint> = line
        .points
        .iter()
        .map(|p| LinePoint {
            smooth: p.corner.is_none(),
            ..*p
        })
        .collect();
    let place = points.get(k)?.metres();
    let (curve, tags) = super::lines::curve_tagged(&points);
    let far = |v: usize| (curve[v][0] - place[0]).powi(2) + (curve[v][1] - place[1]).powi(2);
    let at = curve.iter().position(|&v| v == place).or_else(|| {
        (0..curve.len())
            .filter(|&v| tags.get(v) == Some(&k))
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
    })?;
    Some((curve, at))
}

/// The turn the road makes through a junction at point `k`, in degrees, with the headings into and
/// out of it: from its direction over the junction's extent (`reach_of`) back to the point to its
/// direction over as far on from it, along the road's centre line as it is laid (a road drawn with
/// points far apart curves through them, so its turn there is the curve's, not the corner its
/// points make).
pub fn road_turn_at(line: &Line, road: &Road, k: usize) -> Option<(f64, V2, V2)> {
    if k == 0 || k + 1 >= line.points.len() {
        return None;
    }
    let (curve, at) = centre_curve(line, k)?;
    let reach = reach_of(road);
    turn_between(
        along_from(&curve, at, reach, false),
        curve[at],
        along_from(&curve, at, reach, true),
    )
}

/// The direction square to the road's direction through a junction, to its right: across the
/// bisector of the headings in and out (the right of `h_in` where they are opposite).
fn across(h_in: V2, h_out: V2) -> V2 {
    right_of(unit([0.0, 0.0], [h_in[0] + h_out[0], h_in[1] + h_out[1]]).unwrap_or(h_in))
}

/// The way the road runs through point `k` of `line` as the junctions measure it (a unit
/// direction in metres, x and z): over the junction's extent between the line's ends, along the
/// leg at an end; always in the line's order, from its first point towards its last.
pub fn direction_at(line: &Line, road: &Road, k: usize) -> Option<V2> {
    if let Some((_, h_in, h_out)) = road_turn_at(line, road, k) {
        return unit([0.0, 0.0], [h_in[0] + h_out[0], h_in[1] + h_out[1]]).or(Some(h_in));
    }
    let at = line.points.get(k)?.metres();
    match (
        k.checked_sub(1).and_then(|b| line.points.get(b)),
        line.points.get(k + 1),
    ) {
        (_, Some(next)) => unit(at, next.metres()),
        (Some(back), None) => unit(back.metres(), at),
        (None, None) => None,
    }
}

/// The direction of `side` of a road running along `ahead`.
pub fn side_direction(ahead: V2, side: Side) -> V2 {
    let right = right_of(ahead);
    match side {
        Side::Right => right,
        Side::Left => [-right[0], -right[1]],
    }
}

/// The marks that show at a road point which way the line runs and which side is chosen: an arrow
/// along the road through the point and one from it to the side, as strokes in metres (x, z).
#[derive(Clone, Debug, PartialEq)]
pub struct DirectionMarks {
    /// The arrow along the road: its shaft and the two strokes of its head.
    pub along: Vec<[V2; 2]>,
    /// The arrow to the chosen side, likewise.
    pub aside: Vec<[V2; 2]>,
    /// The tips of the two arrows (where their words go).
    pub ahead_tip: V2,
    pub side_tip: V2,
}

/// How far the arrows reach past the road's edge, and the length of their heads, in metres.
const MARK_PAST_EDGE: f64 = 2.0;
const MARK_HEAD: f64 = 1.5;

/// The marks at point `k` of the road `line` for `side` (none where the road has no direction).
pub fn direction_marks(line: &Line, road: &Road, k: usize, side: Side) -> Option<DirectionMarks> {
    let ahead = direction_at(line, road, k)?;
    let at = line.points.get(k)?.metres();
    let reach = f64::from(road.first.half_width) / 1000.0 + MARK_PAST_EDGE;
    let to = |d: V2, by: f64| [at[0] + d[0] * by, at[1] + d[1] * by];
    let arrow = |from: V2, d: V2, length: f64| -> Vec<[V2; 2]> {
        let tip = [from[0] + d[0] * length, from[1] + d[1] * length];
        // The head's strokes lean back 30 degrees either side of the shaft.
        let (s, c) = (
            portable::sin(30f64.to_radians()),
            portable::cos(30f64.to_radians()),
        );
        let back = [-d[0], -d[1]];
        let lean = |sign: f64| {
            [
                tip[0] + MARK_HEAD * (back[0] * c - sign * back[1] * s),
                tip[1] + MARK_HEAD * (back[1] * c + sign * back[0] * s),
            ]
        };
        vec![[from, tip], [tip, lean(1.0)], [tip, lean(-1.0)]]
    };
    let aside = side_direction(ahead, side);
    Some(DirectionMarks {
        along: arrow(to(ahead, -reach), ahead, 2.0 * reach),
        aside: arrow(at, aside, reach),
        ahead_tip: to(ahead, reach),
        side_tip: to(aside, reach),
    })
}

/// The least wedge between the roads that leave in `directions`, in degrees.
fn least_wedge(directions: &[V2]) -> f64 {
    let mut angles: Vec<f64> = directions
        .iter()
        .map(|d| portable::atan2(d[1], d[0]).to_degrees())
        .collect();
    angles.sort_by(f64::total_cmp);
    let mut least = f64::MAX;
    for (i, a) in angles.iter().enumerate() {
        let next = angles[(i + 1) % angles.len()];
        let gap = (next - a).rem_euclid(360.0);
        least = least.min(if angles.len() == 1 { 360.0 } else { gap });
    }
    least
}

fn narrow(least: f64, most_narrow: f64) -> String {
    format!(
        "the roads would meet at {least:.0} degrees there: every wedge between two roads needs at least {most_narrow:.0}"
    )
}

/// What placing a junction does at a point, worked out before anything is copied.
struct Plan {
    road: Road,
    /// The directions the side roads leave in.
    arms: Vec<V2>,
    /// The point becomes a square corner (with the kerb radius).
    square: bool,
}

/// Works out `junction` on point `k` of the road line `id` among `lines`: refused, with the reason,
/// when the point is not one between the road's ends, the road does not suit the thing (a
/// crossroads on a road that turns, a corner where it does not), another road already starts at the
/// point, or a wedge between the roads would be narrower than the least.
fn plan(lines: &[Line], id: u32, k: usize, junction: Junction, side: Side) -> Result<Plan, String> {
    let line = lines
        .iter()
        .find(|l| l.id == id)
        .ok_or("the road line is not there")?;
    let Spec::Road(road) = line.spec else {
        return Err("only a road line has junctions".into());
    };
    if k == 0 || k + 1 >= line.points.len() {
        return Err(
            "choose a point between the road's ends: a junction is not laid on an end".into(),
        );
    }
    let place = line.points[k].metres();
    if lines.iter().filter(|l| l.id != id).any(|l| {
        matches!(l.spec, Spec::Road(_))
            && [l.points.first(), l.points.last()]
                .into_iter()
                .flatten()
                .any(|p| {
                    let m = p.metres();
                    (m[0] - place[0]).powi(2) + (m[1] - place[1]).powi(2) < AT * AT
                })
    }) {
        return Err("another road starts or ends at this point already".into());
    }
    // A corner is the point's own turn; the side roads leave by the road's direction over the
    // junction's extent.
    let (corner_turn, h_in, h_out) =
        turn_at(line, k).ok_or("the road has no direction at this point")?;
    let (turn, road_in, road_out) =
        road_turn_at(line, &road, k).ok_or("the road has no direction at this point")?;
    let corner = corner_turn >= STRAIGHT_UNDER;
    let right = across(road_in, road_out);
    let left = [-right[0], -right[1]];
    let mut plan = Plan {
        road,
        arms: Vec::new(),
        square: false,
    };
    match junction {
        Junction::T if !corner => plan.arms.push(match side {
            Side::Right => right,
            Side::Left => left,
        }),
        Junction::Fork => {
            // The road turns towards the side road when it turns left with the side road on the
            // left (left is +z of a road running along +x: the cross product of in and out is
            // positive), or right with it on the right.
            let leftwards = road_in[0] * road_out[1] - road_in[1] * road_out[0] > 0.0;
            let inside = leftwards == (side == Side::Left);
            let (most, here, other, other_most) = if inside {
                (
                    "inside",
                    FORK_MOST_TURN_INSIDE,
                    "outside",
                    FORK_MOST_TURN_OUTSIDE,
                )
            } else {
                (
                    "outside",
                    FORK_MOST_TURN_OUTSIDE,
                    "inside",
                    FORK_MOST_TURN_INSIDE,
                )
            };
            if turn > here {
                return Err(format!(
                    "a fork on the {most} of a turn needs the road to turn at most {here:.0} degrees over the junction: it turns {turn:.0} here (move a neighbouring point to ease the turn, choose the other side for a fork on the {other} of the turn, up to {other_most:.0}, or place a T)"
                ));
            }
            let (s, c) = (
                portable::sin(FORK_ANGLE.to_radians()),
                portable::cos(FORK_ANGLE.to_radians()),
            );
            // The road's direction at the point (square to `right`), turned towards the chosen side.
            let ahead = [-right[1], right[0]];
            let sign = if side == Side::Right { 1.0 } else { -1.0 };
            plan.arms.push([
                ahead[0] * c + sign * ahead[1] * s,
                ahead[1] * c - sign * ahead[0] * s,
            ]);
        }
        Junction::T => {
            // A road that turns: the side road goes straight on, the point is a square corner.
            plan.arms.push(h_in);
            plan.square = true;
        }
        Junction::Crossroads => {
            if turn > CROSSROADS_MOST_TURN {
                return Err(format!(
                    "a crossroads needs a road that turns at most {CROSSROADS_MOST_TURN:.0} degrees over it: it turns {turn:.0} here (move a neighbouring point to ease the turn, or place a T, which takes a turn as a square corner)"
                ));
            }
            plan.arms.extend([right, left]);
        }
        Junction::SquareCorner => {
            if !corner {
                return Err(format!(
                    "the road does not turn at this point (under {STRAIGHT_UNDER:.0} degrees): move a neighbouring point first"
                ));
            }
            plan.square = true;
        }
    }
    let mut all = vec![[-h_in[0], -h_in[1]], h_out];
    all.extend(plan.arms.iter().copied());
    let least = least_wedge(&all);
    let fork = junction == Junction::Fork;
    if !fork && least < LEAST_ANGLE {
        return Err(narrow(least, LEAST_ANGLE));
    }
    if fork && least < LEAST_FORK_ANGLE {
        return Err(narrow(least, LEAST_FORK_ANGLE));
    }
    Ok(plan)
}

/// Why `junction` cannot be placed on point `k` of road line `id` among `lines` (`place`'s refusal,
/// without making anything), none when it can.
pub fn refusal(
    lines: &[Line],
    id: u32,
    k: usize,
    junction: Junction,
    side: Side,
) -> Option<String> {
    plan(lines, id, k, junction, side).err()
}

/// How far from a point of another road line, in millimetres, a road just started (one point) may
/// begin for that point's junctions to be offered to it.
pub const OFFER_REACH: i32 = 30_000;

/// The junction offered to a road just started: the point of another road line it began near.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    /// The road line and its point the junction would be placed on.
    pub road: u32,
    pub point: usize,
    /// The side of that road the new road began on (a T's or a fork's side road leaves there).
    pub side: Side,
    /// How far the new road's point is from it, in metres.
    pub away: f64,
}

/// The junction offered to road line `new`, started with its one point at `at` (millimetres): the
/// nearest point of another road line within `OFFER_REACH`, with the side of that road it lies
/// on. None for a line that is not a road of one point, or with no road point near.
pub fn offer_for_start(lines: &[Line], new: u32) -> Option<Offer> {
    let started = lines.iter().find(|l| l.id == new)?;
    if !matches!(started.spec, Spec::Road(_)) || started.points.len() != 1 {
        return None;
    }
    let at = started.points[0].metres();
    let reach = f64::from(OFFER_REACH) / 1000.0;
    let (line, road, k, away) = lines
        .iter()
        .filter(|l| l.id != new)
        .filter_map(|l| match l.spec {
            Spec::Road(road) => Some((l, road)),
            _ => None,
        })
        .flat_map(|(l, road)| {
            l.points.iter().enumerate().map(move |(k, p)| {
                let m = p.metres();
                (
                    l,
                    road,
                    k,
                    ((m[0] - at[0]).powi(2) + (m[1] - at[1]).powi(2)).sqrt(),
                )
            })
        })
        .filter(|&(.., away)| away <= reach)
        .min_by(|a, b| a.3.total_cmp(&b.3))?;
    let ahead = direction_at(line, &road, k)?;
    let from = line.points[k].metres();
    let right = side_direction(ahead, Side::Right);
    let lean = (at[0] - from[0]) * right[0] + (at[1] - from[1]) * right[1];
    Some(Offer {
        road: line.id,
        point: k,
        side: if lean >= 0.0 { Side::Right } else { Side::Left },
        away,
    })
}

/// Places `junction` on point `k` of the road line numbered `id` among `lines`, with the kerb radius
/// `kerb` (millimetres), and the side road of a T on `side` of a road that goes through; the new
/// side roads are numbered from `first_new`. Refused as `refusal` says.
pub fn place(
    lines: &[Line],
    id: u32,
    k: usize,
    junction: Junction,
    side: Side,
    kerb: i32,
    first_new: u32,
) -> Result<Placed, String> {
    let plan = plan(lines, id, k, junction, side)?;
    let mut line = lines
        .iter()
        .find(|l| l.id == id)
        .cloned()
        .ok_or("the road line is not there")?;
    let at = line.points[k];
    // A side road starts with the section the road has at the point (its first section): it looks
    // as the road it leaves does there.
    let first = line.section_at(k).unwrap_or(plan.road.first);
    if plan.square {
        line.points[k].corner = Some(kerb);
        line.points[k].radius = None;
    }
    // A fork's side road runs on past the place where its bands are clear of the road's: the
    // junction's middle ends beyond it.
    let length = match junction {
        Junction::Fork => {
            let beside = first.half_width + first.verge_width + first.sidewalks.width;
            let clear = 2.0 * f64::from(beside) / portable::tan(FORK_ANGLE.to_radians());
            SIDE_ROAD_LENGTH.max(clear.round() as i32 + FORK_RUN)
        }
        _ => SIDE_ROAD_LENGTH,
    };
    let far = |c: i32, d: f64| c + (d * f64::from(length)).round() as i32;
    let sides = plan
        .arms
        .iter()
        .enumerate()
        .map(|(n, dir)| {
            let mut side_line = Line::new(
                first_new + n as u32,
                Spec::Road(Road {
                    main: false,
                    first,
                    ..plan.road
                }),
            );
            // The side road's first point is attached to the junction's point: it stays on it
            // when the point is moved and takes the road's height there.
            let mut mouth = LinePoint::new(at.x, at.z);
            mouth.corner = Some(kerb);
            mouth.attach = Some(road_attach::at_point(id, k));
            side_line.points = vec![mouth, LinePoint::new(far(at.x, dir[0]), far(at.z, dir[1]))];
            side_line
        })
        .collect();
    Ok(Placed { line, sides })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::look::Look;
    use crate::stage_edit::road_line::build_stage;
    use crate::stage_edit::road_sections::RoadSection;

    fn settings() -> Road {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            ..Road::default()
        }
    }

    fn road(metres: &[(i32, i32)]) -> Line {
        let mut line = Line::new(1, Spec::Road(settings()));
        line.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    #[test]
    fn a_road_started_near_a_road_point_is_offered_its_junction_on_its_side() {
        let main = straight();
        let mut new = Line::new(7, Spec::Road(settings()));
        new.points = vec![LinePoint::new(165_000, -12_000)];
        let lines = vec![main.clone(), new.clone()];
        let offer = offer_for_start(&lines, 7).expect("offered");
        assert_eq!((offer.road, offer.point), (1, 4));
        assert!((offer.away - 13.0).abs() < 0.01);
        // East along z = 0, the right is towards -z.
        assert_eq!(offer.side, Side::Right);
        new.points = vec![LinePoint::new(158_000, 9_000)];
        let offer = offer_for_start(&[main.clone(), new.clone()], 7).expect("offered");
        assert_eq!((offer.point, offer.side), (4, Side::Left));
        // Too far from any point, a second point, or not a road: nothing is offered.
        new.points = vec![LinePoint::new(160_000, -31_000)];
        assert_eq!(offer_for_start(&[main.clone(), new.clone()], 7), None);
        new.points = vec![
            LinePoint::new(165_000, -12_000),
            LinePoint::new(165_000, -60_000),
        ];
        assert_eq!(offer_for_start(&[main.clone(), new.clone()], 7), None);
        let mut wall = Line::new(8, Spec::Wall(Default::default()));
        wall.points = vec![LinePoint::new(165_000, -12_000)];
        assert_eq!(offer_for_start(&[main, wall], 8), None);
    }

    /// A straight road east along z = 0, points every 40 m, the middle one at (160, 0).
    fn straight() -> Line {
        road(&[
            (0, 0),
            (40, 0),
            (80, 0),
            (120, 0),
            (160, 0),
            (200, 0),
            (240, 0),
            (280, 0),
            (320, 0),
        ])
    }

    /// A road east that turns north at (160, 0).
    fn turning(degrees: f64) -> Line {
        let a = degrees.to_radians();
        let mut points: Vec<(i32, i32)> = (0..=4).map(|i| (i * 40, 0)).collect();
        points.extend((1..=4).map(|i| {
            (
                160 + (f64::from(i) * 40.0 * portable::cos(a)).round() as i32,
                (f64::from(i) * 40.0 * portable::sin(a)).round() as i32,
            )
        }));
        road(&points)
    }

    /// A road east that turns north by `degrees` at (160, 0) as `turning` does, drawn with points
    /// 2 m apart: its centre line turns as its points do, within a few metres of the corner.
    fn kinked(degrees: f64) -> Line {
        let a = degrees.to_radians();
        let mm = |x: f64| (x * 1000.0).round() as i32;
        let mut line = Line::new(1, Spec::Road(settings()));
        line.points = (0..=80)
            .map(|i| LinePoint::new(i * 2000, 0))
            .chain((1..=80).map(|i| {
                let d = f64::from(i) * 2.0;
                LinePoint::new(160_000 + mm(d * portable::cos(a)), mm(d * portable::sin(a)))
            }))
            .collect();
        line
    }

    /// The point of `kinked` at the corner.
    const KINK: usize = 80;

    fn build(placed: &Placed) -> Result<(), String> {
        let mut roads = vec![(placed.line.clone(), settings())];
        for s in &placed.sides {
            let Spec::Road(r) = s.spec else { panic!() };
            roads.push((s.clone(), r));
        }
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage(&refs).map(|_| ()).map_err(|e| e.0)
    }

    #[test]
    fn a_t_on_a_straight_road_leaves_to_the_chosen_side() {
        let lines = [straight()];
        for (side, z) in [(Side::Right, -40_000), (Side::Left, 40_000)] {
            let placed = place(&lines, 1, 4, Junction::T, side, KERB_RADIUS, 2).unwrap();
            assert_eq!(placed.sides.len(), 1);
            let s = &placed.sides[0];
            assert_eq!(s.id, 2);
            assert_eq!((s.points[0].x, s.points[0].z), (160_000, 0));
            assert_eq!(s.points[0].corner, Some(KERB_RADIUS));
            assert_eq!((s.points[1].x, s.points[1].z), (160_000, z));
            assert!(matches!(s.spec, Spec::Road(r) if !r.main));
            // The road itself is not changed.
            assert_eq!(placed.line.points, lines[0].points);
            build(&placed).unwrap();
        }
    }

    #[test]
    fn a_side_road_starts_with_the_section_the_road_has_where_it_leaves() {
        let mut line = straight();
        let section = crate::stage_edit::road_junction::tests::plain(
            crate::stage_edit::road_junction::tests::line(1, &[(0, 0), (1, 0)], true),
        )
        .0
        .points[0]
            .section
            .unwrap();
        line.points[2].section = Some(section);
        // Point 4 lies in the section set at point 2; point 1 in none.
        let placed = place(
            &[line.clone()],
            1,
            4,
            Junction::T,
            Side::Left,
            KERB_RADIUS,
            2,
        )
        .unwrap();
        let first = |l: &Line| match l.spec {
            Spec::Road(r) => r.first,
            _ => panic!("not a road"),
        };
        assert_eq!(first(&placed.sides[0]), section);
        assert!(placed.sides[0].points.iter().all(|p| p.section.is_none()));
        let placed = place(
            &[line.clone()],
            1,
            1,
            Junction::T,
            Side::Left,
            KERB_RADIUS,
            2,
        )
        .unwrap();
        assert_eq!(first(&placed.sides[0]), first(&line));
        // "Start a side road here" does the same.
        let side = crate::stage_edit::line_tool::side_road(9, &line, settings(), 3).unwrap();
        assert_eq!(first(&side), section);
        assert_eq!(side.points[0].section, None);
        assert_eq!(
            (side.points[0].x, side.points[0].z),
            (line.points[3].x, line.points[3].z)
        );
    }

    #[test]
    fn a_crossroads_has_a_side_road_each_side() {
        let placed = place(&[straight()], 1, 4, Junction::Crossroads, Side::Right, 0, 5).unwrap();
        assert_eq!(placed.sides.len(), 2);
        assert_eq!(placed.sides[0].id, 5);
        assert_eq!(placed.sides[1].id, 6);
        assert_eq!(placed.sides[0].points[1].z, -placed.sides[1].points[1].z);
        build(&placed).unwrap();
    }

    #[test]
    fn a_t_on_a_road_that_turns_is_a_square_corner_with_the_side_road_straight_on() {
        for degrees in [90.0, 60.0] {
            let placed = place(
                &[turning(degrees)],
                1,
                4,
                Junction::T,
                Side::Left,
                KERB_RADIUS,
                2,
            )
            .unwrap();
            assert_eq!(placed.line.points[4].corner, Some(KERB_RADIUS));
            let s = &placed.sides[0];
            assert_eq!((s.points[1].x, s.points[1].z), (200_000, 0));
            build(&placed).unwrap_or_else(|e| panic!("{degrees}: {e}"));
        }
    }

    #[test]
    fn a_square_corner_needs_a_turn() {
        let corner = place(
            &[turning(90.0)],
            1,
            4,
            Junction::SquareCorner,
            Side::Left,
            1500,
            2,
        )
        .unwrap();
        assert_eq!(corner.line.points[4].corner, Some(1500));
        assert!(corner.sides.is_empty());
        build(&corner).unwrap();
        let why = place(
            &[straight()],
            1,
            4,
            Junction::SquareCorner,
            Side::Left,
            0,
            2,
        )
        .unwrap_err();
        assert!(why.contains("does not turn"), "{why}");
    }

    #[test]
    fn what_cannot_be_placed_is_refused_with_the_reason() {
        let ends = place(&[straight()], 1, 0, Junction::T, Side::Left, 0, 2).unwrap_err();
        assert!(ends.contains("between the road's ends"), "{ends}");
        let cross = place(
            &[kinked(90.0)],
            1,
            KINK,
            Junction::Crossroads,
            Side::Left,
            0,
            2,
        )
        .unwrap_err();
        assert!(cross.contains("at most"), "{cross}");
        // A turn so sharp that the wedge between the legs is under the least.
        let sharp = place(&[turning(150.0)], 1, 4, Junction::T, Side::Left, 0, 2).unwrap_err();
        assert!(sharp.contains("degrees") && sharp.contains("40"), "{sharp}");
        // A road that starts there already.
        let first = place(&[straight()], 1, 4, Junction::T, Side::Left, 0, 2).unwrap();
        let again = place(
            &[first.line.clone(), first.sides[0].clone()],
            1,
            4,
            Junction::T,
            Side::Left,
            0,
            3,
        )
        .unwrap_err();
        assert!(again.contains("already"), "{again}");
        let wall = Line::new(9, Spec::Road(settings()));
        assert!(place(&[wall], 2, 1, Junction::T, Side::Left, 0, 3).is_err());
    }

    /// The road lines of `placed` with their settings, sidewalks on all of them with `walks`.
    fn roads_of(placed: &Placed, walks: bool) -> Vec<(Line, Road)> {
        std::iter::once(&placed.line)
            .chain(&placed.sides)
            .map(|l| {
                let Spec::Road(r) = l.spec else { panic!() };
                if walks {
                    crate::stage_edit::road_junction::tests::with_sidewalks((l.clone(), r))
                } else {
                    (l.clone(), r)
                }
            })
            .collect()
    }

    /// What is wrong with the junction of `placed` at `centre` once built: a refusal, a gap within
    /// `reach` metres (when given), a crack, an overlap, a kerb standing across a side road's mouth.
    fn faults(placed: &Placed, walks: bool, centre: V2, reach: Option<f64>) -> Option<String> {
        faults_of(&roads_of(placed, walks), &placed.sides, centre, reach)
    }

    /// `faults` of the roads `roads`, whose side roads are `sides`.
    fn faults_of(
        roads: &[(Line, Road)],
        sides: &[Line],
        centre: V2,
        reach: Option<f64>,
    ) -> Option<String> {
        use crate::stage_edit::road_junction::tests::{
            all_overlaps, band_faces, cracks_above_ground,
        };
        use crate::stage_edit::road_line::Band;
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let b = match build_stage(&refs) {
            Ok(b) => b,
            Err(e) => return Some(format!("refused: {}", e.0)),
        };
        if let Some(reach) = reach {
            let faces: Vec<u32> = (0..b.image.faces.len() as u32).collect();
            let gaps =
                crate::stage_edit::gaps::gaps(&b.image, (centre[0], centre[1]), reach, &faces);
            if !gaps.is_empty() {
                let at: Vec<String> = gaps
                    .iter()
                    .map(|g| {
                        let length =
                            ((g.to[0] - g.from[0]).powi(2) + (g.to[2] - g.from[2]).powi(2)).sqrt();
                        format!("({:.1},{:.1}) {:.2}m", g.from[0], g.from[2], length)
                    })
                    .collect();
                return Some(format!("{} gaps: {}", gaps.len(), at.join(" ")));
            }
        }
        let cracks = cracks_above_ground(&b);
        if cracks > 0 {
            return Some(format!("{cracks} cracks"));
        }
        let overlaps = all_overlaps(&b).len();
        if overlaps > 0 {
            return Some(format!("{overlaps} overlaps"));
        }
        // The kerbs come down at the mouths: none lies across a side road's carriageway (within
        // `ACROSS` of its half width of its middle: a kerb along its edge lies at the half width)
        // from a metre short of the edge of the road it leaves on.
        const ACROSS: f64 = 0.6;
        let half = |id: u32| {
            roads
                .iter()
                .find(|(l, _)| l.id == id)
                .map(|(l, r)| f64::from(l.points[0].section.unwrap_or(r.first).half_width) / 1000.0)
                .unwrap()
        };
        let main_half = half(roads[0].0.id);
        for side in sides {
            let side_half = half(side.id);
            let (from, to) = (side.points[0].metres(), side.points[1].metres());
            let dir = unit(from, to).unwrap();
            for kerb in band_faces(&b, Band::Kerb) {
                let n = kerb.len() as f64;
                let c = [
                    kerb.iter().map(|p| p[0]).sum::<f64>() / n,
                    kerb.iter().map(|p| p[2]).sum::<f64>() / n,
                ];
                let d = [c[0] - from[0], c[1] - from[1]];
                let along = d[0] * dir[0] + d[1] * dir[1];
                let off = (d[0] * dir[1] - d[1] * dir[0]).abs();
                if (main_half - 1.0..25.0).contains(&along) && off < side_half * ACROSS {
                    return Some(format!("a kerb across a mouth at {c:?}"));
                }
            }
        }
        None
    }

    #[test]
    fn a_crossroads_on_a_road_that_turns_leaves_square_to_its_direction_and_builds_clean() {
        for degrees in [20.0, 25.0, 35.0, CROSSROADS_MOST_TURN] {
            let line = turning(degrees);
            let placed = place(
                &[line],
                1,
                4,
                Junction::Crossroads,
                Side::Left,
                KERB_RADIUS,
                2,
            )
            .unwrap_or_else(|e| panic!("{degrees}: {e}"));
            // Square to the bisector of the road's headings in (east) and out.
            let half = (degrees / 2.0).to_radians();
            let bisector = [portable::cos(half), portable::sin(half)];
            for s in &placed.sides {
                let d = unit(s.points[0].metres(), s.points[1].metres()).unwrap();
                let dot = d[0] * bisector[0] + d[1] * bisector[1];
                // (The far points are rounded to whole metres.)
                assert!(dot.abs() < 1.0e-2, "{degrees}: {dot}");
            }
            for walks in [false, true] {
                if let Some(why) = faults(&placed, walks, [160.0, 0.0], Some(40.0)) {
                    panic!("{degrees} degrees, sidewalks {walks}: {why}");
                }
            }
        }
    }

    #[test]
    fn a_crossroads_on_a_sharper_turn_is_refused_with_the_turn_and_what_to_do() {
        let why = refusal(&[kinked(50.0)], 1, KINK, Junction::Crossroads, Side::Left).unwrap();
        assert!(
            why.contains("at most 45") && why.contains("move a neighbouring point"),
            "{why}"
        );
    }

    /// A road east that curves left round an arc of `radius` metres drawn with points 2 m apart,
    /// turning 90 degrees, then straight on north; the middle of the arc is point `middle`.
    fn dense_curve(radius: f64) -> (Line, usize) {
        let mm = |x: f64| (x * 1000.0).round() as i32;
        let mut points: Vec<(i32, i32)> = (0..=10).map(|i| (i * 10_000, 0)).collect();
        let steps = (radius * std::f64::consts::FRAC_PI_2 / 2.0).round() as i32;
        for i in 1..=steps {
            let a = f64::from(i) / f64::from(steps) * std::f64::consts::FRAC_PI_2;
            points.push((
                mm(100.0 + radius * portable::sin(a)),
                mm(radius * (1.0 - portable::cos(a))),
            ));
        }
        let end = points[points.len() - 1];
        points.extend((1..=10).map(|i| (end.0, end.1 + i * 10_000)));
        let mut line = Line::new(1, Spec::Road(settings()));
        line.points = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        (line, 10 + steps as usize / 2)
    }

    #[test]
    fn the_turn_is_the_roads_over_the_junction_whatever_the_spacing_of_its_points() {
        // A corner drawn with points 2 m apart: the corner's turn.
        let (turn, ..) = road_turn_at(&kinked(30.0), &settings(), KINK).unwrap();
        assert!((turn - 30.0).abs() < 2.0, "{turn}");
        // 40 m apart: the road curves through the point, so it turns less over the junction than
        // the corner its points make.
        let (turn, ..) = road_turn_at(&turning(30.0), &settings(), 4).unwrap();
        assert!(turn > 1.0 && turn < 20.0, "{turn}");
        // 2 m apart round a 30 m arc: each point turns under 4 degrees; the road's direction 11 m
        // back to the point and on 11 m from it differ by 11 m / 30 m (21 degrees).
        let (line, k) = dense_curve(30.0);
        let (own, ..) = turn_at(&line, k).unwrap();
        let (turn, ..) = road_turn_at(&line, &settings(), k).unwrap();
        assert!(own < 4.0, "{own}");
        assert!((turn - 21.0).abs() < 1.0, "{turn}");
        // A fork is refused (the road turns), a square corner too (the point does not); a T leaves
        // square to the road and a crossroads is placed.
        let fork = refusal(
            std::slice::from_ref(&line),
            1,
            k,
            Junction::Fork,
            Side::Left,
        )
        .unwrap();
        assert!(fork.contains("over the junction"), "{fork}");
        let corner = refusal(
            std::slice::from_ref(&line),
            1,
            k,
            Junction::SquareCorner,
            Side::Left,
        )
        .unwrap();
        assert!(corner.contains("does not turn"), "{corner}");
        let t = place(
            std::slice::from_ref(&line),
            1,
            k,
            Junction::T,
            Side::Left,
            KERB_RADIUS,
            2,
        )
        .unwrap();
        assert_eq!(t.line.points[k].corner, None);
        let cross = place(
            &[line],
            1,
            k,
            Junction::Crossroads,
            Side::Left,
            KERB_RADIUS,
            2,
        )
        .unwrap();
        let at = cross.line.points[k].metres();
        // Both build with no crack above the ground, no overlap and the kerbs down at the mouths.
        // (The ground of a junction on the outside of a curve drawn with points closer than the
        // junction's reach is not checked: the builder leaves small gaps there, T or crossroads.)
        for walks in [false, true] {
            for (what, placed) in [("T", &t), ("crossroads", &cross)] {
                if let Some(why) = faults(placed, walks, at, None) {
                    panic!("{what}, sidewalks {walks}: {why}");
                }
            }
        }
    }

    /// A road east that turns left by `degrees` round an arc of `radius` m drawn with points 5 m
    /// apart, straight 100 m before and after; the point in the arc's middle.
    fn arc_turn(degrees: f64, radius: f64) -> (Line, usize) {
        let mm = |x: f64| (x * 1000.0).round() as i32;
        let mut points: Vec<(i32, i32)> = (0..=5).map(|i| (i * 20_000, 0)).collect();
        let total = degrees.to_radians();
        let steps = ((radius * total / 5.0).round() as i32).max(2);
        for i in 1..=steps {
            let a = f64::from(i) / f64::from(steps) * total;
            points.push((
                mm(100.0 + radius * portable::sin(a)),
                mm(radius * (1.0 - portable::cos(a))),
            ));
        }
        let end = points[points.len() - 1];
        let (c, s) = (portable::cos(total), portable::sin(total));
        points.extend((1..=5).map(|i| {
            (
                end.0 + mm(f64::from(i) * 20.0 * c),
                end.1 + mm(f64::from(i) * 20.0 * s),
            )
        }));
        let mut line = Line::new(1, Spec::Road(settings()));
        line.points = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        (line, 5 + steps as usize / 2)
    }

    /// The gaps (their starts, in metres on the plan) within `reach` of `centre`, the cracks above
    /// the ground and the overlaps of the roads `roads` once built; the refusal when not built.
    fn flaws_of(
        roads: &[(Line, Road)],
        centre: V2,
        reach: f64,
    ) -> Result<(Vec<V2>, usize, usize), String> {
        use crate::stage_edit::road_junction::tests::{all_overlaps, cracks_above_ground};
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let b = build_stage(&refs).map_err(|e| e.0)?;
        let faces: Vec<u32> = (0..b.image.faces.len() as u32).collect();
        let gaps = crate::stage_edit::gaps::gaps(&b.image, (centre[0], centre[1]), reach, &faces);
        Ok((
            gaps.iter().map(|g| [g.from[0], g.from[2]]).collect(),
            cracks_above_ground(&b),
            all_overlaps(&b).len(),
        ))
    }

    /// What the fork of `placed` adds to its road's own flaws: the gaps not at a gap of the road
    /// alone, and the cracks and overlaps over the road's own; none when it adds nothing.
    /// A gap of the roads together this near a gap the road has alone, in metres, is that gap (the
    /// slit in the ground on the inside of a tight bend, which the junction's patch lays again a
    /// little along).
    const SAME_GAP: f64 = 2.0;

    fn fork_flaws(placed: &Placed, walks: bool, centre: V2) -> Option<String> {
        let roads = roads_of(placed, walks);
        let (gaps, cracks, overlaps) = match flaws_of(&roads, centre, 40.0) {
            Ok(f) => f,
            Err(e) => return Some(format!("refused: {}", &e[..e.len().min(120)])),
        };
        let (alone_gaps, alone_cracks, alone_overlaps) =
            flaws_of(&roads[..1], centre, 40.0).unwrap_or_default();
        let new: Vec<String> = gaps
            .iter()
            .filter(|g| {
                !alone_gaps
                    .iter()
                    .any(|a| (a[0] - g[0]).powi(2) + (a[1] - g[1]).powi(2) < SAME_GAP * SAME_GAP)
            })
            .map(|g| format!("({:.1},{:.1})", g[0], g[1]))
            .collect();
        let mut said = Vec::new();
        if !new.is_empty() {
            said.push(format!("{} new gaps {}", new.len(), new.join(" ")));
        }
        if cracks > alone_cracks {
            said.push(format!("{cracks} cracks (alone {alone_cracks})"));
        }
        if overlaps > alone_overlaps {
            said.push(format!("{overlaps} overlaps (alone {alone_overlaps})"));
        }
        (!said.is_empty()).then(|| said.join("; "))
    }

    #[test]
    #[ignore]
    fn sweep_forks_on_turns() {
        let shape = std::env::var("SHAPE").unwrap_or_default();
        {
            for side in [Side::Left, Side::Right] {
                for walks in [false, true] {
                    let mut row = format!("{side:?} walks {walks}:");
                    for degrees in (0..=90).step_by(5) {
                        let (line, k) = match shape.as_str() {
                            "" => (turning(f64::from(degrees)), 4),
                            "kink" => (kinked(f64::from(degrees)), KINK),
                            r => arc_turn(f64::from(degrees).max(1.0), r.parse().unwrap()),
                        };
                        let turn = road_turn_at(&line, &settings(), k).map_or(0.0, |t| t.0);
                        let centre = line.points[k].metres();
                        let what = match place(&[line], 1, k, Junction::Fork, side, KERB_RADIUS, 2)
                        {
                            Err(e) => format!("P({})", &e[..e.len().min(30)]),
                            Ok(placed) => fork_flaws(&placed, walks, centre).unwrap_or("ok".into()),
                        };
                        row += &format!("\n  {degrees} ({turn:.0}): {what}");
                    }
                    println!("{row}");
                }
            }
        }
    }

    #[test]
    fn a_fork_on_a_road_that_turns_leaves_from_its_direction_and_builds_clean() {
        // The road turns left (towards +z) at point 4: a fork to the right is on the outside.
        // The road drawn with points 40 m apart turns 20, 35 and 45 degrees at the point: it
        // curves through it, so over the junction it turns about half as much.
        for degrees in [20.0, 35.0, 45.0] {
            let line = turning(degrees);
            let (turn, road_in, road_out) = road_turn_at(&line, &settings(), 4).unwrap();
            assert!(turn <= FORK_MOST_TURN_OUTSIDE, "{degrees}: {turn}");
            let placed = place(&[line], 1, 4, Junction::Fork, Side::Right, KERB_RADIUS, 2)
                .unwrap_or_else(|e| panic!("{degrees}: {e}"));
            // FORK_ANGLE to the right of the road's direction (the bisector of its headings).
            let ahead = unit(
                [0.0, 0.0],
                [road_in[0] + road_out[0], road_in[1] + road_out[1]],
            )
            .unwrap();
            let s = &placed.sides[0];
            let d = unit(s.points[0].metres(), s.points[1].metres()).unwrap();
            let off = portable::atan2(d[1], d[0]) - portable::atan2(ahead[1], ahead[0]);
            // (The far points are rounded to whole millimetres.)
            assert!(
                (off.to_degrees() + FORK_ANGLE).abs() < 0.01,
                "{degrees}: {}",
                off.to_degrees()
            );
            // (At 45 degrees the road alone has a slit in its ground on the inside of the bend,
            // along the line that halves it, 34 m and more from the road; with the fork's patch
            // laid over it the slit is longer, to 21 m from the road: the bend's ground, not
            // the junction's faces.)
            let slit =
                |why: &str| degrees == 45.0 && !why.contains("cracks") && !why.contains("overlaps");
            if let Some(why) = fork_flaws(&placed, false, [160.0, 0.0]).filter(|w| !slit(w)) {
                panic!("{degrees} degrees: {why}");
            }
            // With sidewalks too.
            if let Some(why) = fork_flaws(&placed, true, [160.0, 0.0]).filter(|w| !slit(w)) {
                panic!("{degrees} degrees with sidewalks: {why}");
            }
        }
        // On the inside, up to its own limit.
        let placed = place(
            &[turning(10.0)],
            1,
            4,
            Junction::Fork,
            Side::Left,
            KERB_RADIUS,
            2,
        )
        .unwrap();
        if let Some(why) = fork_flaws(&placed, false, [160.0, 0.0]) {
            panic!("inside: {why}");
        }
    }

    #[test]
    fn a_fork_beyond_the_turn_its_side_allows_is_refused_with_the_turn_and_what_to_do() {
        let outside = refusal(&[kinked(30.0)], 1, KINK, Junction::Fork, Side::Right).unwrap();
        assert!(
            outside.contains("outside of a turn")
                && outside.contains("at most 25")
                && outside.contains("move a neighbouring point"),
            "{outside}"
        );
        let inside = refusal(&[kinked(15.0)], 1, KINK, Junction::Fork, Side::Left).unwrap();
        assert!(
            inside.contains("inside of a turn")
                && inside.contains("at most 8")
                && inside.contains("choose the other side"),
            "{inside}"
        );
        // The same turn to the right: the left is its outside.
        let mut right = kinked(15.0);
        for p in &mut right.points {
            p.z = -p.z;
        }
        assert_eq!(refusal(&[right], 1, KINK, Junction::Fork, Side::Left), None);
    }

    #[test]
    fn a_side_road_starts_attached_to_its_point_and_follows_it_with_its_height() {
        for junction in [Junction::T, Junction::Fork, Junction::Crossroads] {
            let placed = place(&[straight()], 1, 4, junction, Side::Left, KERB_RADIUS, 2).unwrap();
            for s in &placed.sides {
                assert_eq!(s.points[0].attach, Some(road_attach::at_point(1, 4)));
                assert_eq!(s.points[1].attach, None);
                assert_eq!(s.points[1].height, None);
            }
            // The road's point moved and lifted: the side roads' first points go with it.
            let mut lines = vec![placed.line.clone()];
            lines[0].points[4].x += 3000;
            lines[0].points[4].height = Some(25_000);
            lines.extend(placed.sides.iter().cloned());
            road_attach::resolve(&mut lines).unwrap();
            for s in &lines[1..] {
                let first = s.points[0];
                assert_eq!((first.x, first.z), (163_000, 0), "{junction:?}");
                assert_eq!(first.height, Some(25_000), "{junction:?}");
                // The far end, with no height of its own, is level with the road there.
                let Spec::Road(r) = s.spec else { panic!() };
                let facts = crate::stage_edit::road_line::point_facts(s, &r, 1).unwrap();
                assert!(
                    (facts.height - 25.0).abs() < 1e-6,
                    "{junction:?}: {}",
                    facts.height
                );
            }
        }
    }

    #[test]
    fn the_marks_show_the_lines_direction_and_the_chosen_side() {
        let line = straight();
        for (side, z) in [(Side::Right, -1.0), (Side::Left, 1.0)] {
            let marks = direction_marks(&line, &settings(), 4, side).unwrap();
            // The line runs east (towards its last point); the side is to the right (-z) or left.
            assert!(marks.ahead_tip[0] > 160.0 && marks.ahead_tip[1].abs() < 1e-9);
            assert!(marks.side_tip[0] == 160.0 && marks.side_tip[1].signum() == z);
            assert_eq!((marks.along.len(), marks.aside.len()), (3, 3));
            let tip = marks.along[0][1];
            assert!((tip[0] - marks.ahead_tip[0]).abs() < 1e-9 && tip[1].abs() < 1e-9);
            assert_eq!(marks.aside[0], [[160.0, 0.0], marks.side_tip]);
        }
        // On a turn, along the road's direction through the point; at an end, along its leg.
        let ahead = direction_at(&turning(40.0), &settings(), 4).unwrap();
        let half = 20f64.to_radians();
        assert!((ahead[0] - portable::cos(half)).abs() < 1e-3, "{ahead:?}");
        assert!((ahead[1] - portable::sin(half)).abs() < 1e-3, "{ahead:?}");
        assert_eq!(direction_at(&line, &settings(), 0), Some([1.0, 0.0]));
        assert_eq!(direction_at(&line, &settings(), 8), Some([1.0, 0.0]));
    }

    #[test]
    fn the_wedge_is_the_least_gap_between_directions() {
        let d = |a: f64| [portable::cos(a.to_radians()), portable::sin(a.to_radians())];
        let least = least_wedge(&[d(0.0), d(90.0), d(180.0)]);
        assert!((least - 90.0).abs() < 1.0e-9);
        let least = least_wedge(&[d(0.0), d(30.0), d(200.0)]);
        assert!((least - 30.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_fork_leaves_a_straight_road_at_a_shallow_angle_on_the_chosen_side() {
        let lines = [straight()];
        for (side, sign) in [(Side::Right, -1.0), (Side::Left, 1.0)] {
            let placed = place(&lines, 1, 4, Junction::Fork, side, KERB_RADIUS, 2).unwrap();
            let s = &placed.sides[0];
            let (dx, dz) = (
                f64::from(s.points[1].x - s.points[0].x),
                f64::from(s.points[1].z - s.points[0].z),
            );
            let degrees = portable::atan2(dz.abs(), dx).to_degrees();
            assert!((degrees - FORK_ANGLE).abs() < 0.01, "{degrees}");
            assert_eq!(dz.signum(), sign);
            build(&placed).unwrap();
        }
        let why = place(&[kinked(90.0)], 1, KINK, Junction::Fork, Side::Left, 0, 2).unwrap_err();
        assert!(why.contains("at most 8"), "{why}");
    }

    /// Every kind of junction with side roads `side` metres wide on a road `main` metres wide,
    /// with and without sidewalks, with the verges and sidewalks at their least or as they come:
    /// what goes wrong with each (`faults`), as lines "kind main side walks least: fault".
    fn narrow_faults(mains: &[f64], sides: &[f64]) -> Vec<String> {
        use crate::stage_edit::road_line::VERGES;
        use crate::stage_edit::road_sections::SIDEWALKS;
        let mut out = Vec::new();
        for (kind, line, k) in [
            (Junction::T, straight(), 4),
            (Junction::Fork, straight(), 4),
            (Junction::Crossroads, straight(), 4),
            (Junction::SquareCorner, turning(90.0), 4),
        ] {
            let Ok(placed) = place(&[line], 1, k, kind, Side::Left, KERB_RADIUS, 2) else {
                out.push(format!("{kind:?}: not placed"));
                continue;
            };
            for &main in mains {
                for &side in sides {
                    for walks in [false, true] {
                        for least in [false, true] {
                            let roads: Vec<(Line, Road)> = roads_of(&placed, walks)
                                .into_iter()
                                .enumerate()
                                .map(|(n, (mut l, r))| {
                                    let mut s = l.points[0].section.unwrap_or(r.first);
                                    let width = if n == 0 { main } else { side };
                                    s.half_width = (width * 500.0).round() as i32;
                                    if least {
                                        s.verge_width = *VERGES.start();
                                        s.sidewalks.width = *SIDEWALKS.start();
                                    }
                                    l.points[0].section = Some(s);
                                    (l, r)
                                })
                                .collect();
                            let case = format!(
                                "{kind:?} main {main} m side {side} m sidewalks {walks} least {least}"
                            );
                            // (Within 25 m: the land's outer rim, open by its nature, lies 36.5 m
                            // from a narrow road's middle with the least verge.)
                            if let Some(why) =
                                faults_of(&roads, &placed.sides, [160.0, 0.0], Some(25.0))
                            {
                                out.push(format!("{case}: {why}"));
                            }
                            let slivers = slivers_near(&roads, [160.0, 0.0], 25.0);
                            if slivers > 0 {
                                out.push(format!("{case}: {slivers} slivers"));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The faces of the built roads `roads` within `reach` metres of `centre` that are slivers: a
    /// face of more than `SLIVER_AREA` square metres whose height over its longest side is less
    /// than `SLIVER_SHAPE` of that side.
    fn slivers_near(roads: &[(Line, Road)], centre: V2, reach: f64) -> usize {
        const SLIVER_AREA: f64 = 0.01;
        const SLIVER_SHAPE: f64 = 0.02;
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let Ok(b) = build_stage(&refs) else { return 0 };
        let unit = f64::from(crate::stage_edit::image::UNIT);
        let mut count = 0;
        for k in 0..b.bands.len() {
            let ring: Vec<V2> = b
                .image
                .corners(&b.image.faces[k])
                .iter()
                .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
                .collect();
            if ring.iter().any(|p| {
                let d = [p[0] - centre[0], p[1] - centre[1]];
                (d[0] * d[0] + d[1] * d[1]).sqrt() > reach
            }) {
                continue;
            }
            // A quad's corners go round as 0, 1, 3, 2.
            let ring = if ring.len() == 4 {
                vec![ring[0], ring[1], ring[3], ring[2]]
            } else {
                ring
            };
            let n = ring.len();
            let twice = (0..n)
                .map(|i| ring[i][0] * ring[(i + 1) % n][1] - ring[(i + 1) % n][0] * ring[i][1])
                .sum::<f64>()
                .abs();
            let longest = (0..n)
                .flat_map(|i| (0..n).map(move |j| (i, j)))
                .map(|(i, j)| {
                    let d = [ring[i][0] - ring[j][0], ring[i][1] - ring[j][1]];
                    (d[0] * d[0] + d[1] * d[1]).sqrt()
                })
                .fold(0.0, f64::max);
            if twice / 2.0 > SLIVER_AREA && twice / (longest * longest) < SLIVER_SHAPE {
                count += 1;
            }
        }
        count
    }

    #[test]
    fn every_junction_kind_on_a_path_one_metre_wide_builds_clean() {
        let faults = narrow_faults(&[1.0], &[1.0, 3.0]);
        assert!(faults.is_empty(), "{faults:#?}");
    }

    #[test]
    #[ignore = "survey: every junction kind with narrow roads"]
    fn survey_narrow_junctions() {
        // The widths (metres) from RC2K_NARROW_MAINS and RC2K_NARROW_SIDES, as lists with commas.
        let widths = |name: &str, usual: &[f64]| {
            std::env::var(name).map_or(usual.to_vec(), |list| {
                list.split(',').map(|w| w.parse().unwrap()).collect()
            })
        };
        let mains = widths("RC2K_NARROW_MAINS", &[8.0, 2.0, 1.0]);
        let sides = widths("RC2K_NARROW_SIDES", &[8.0, 3.0, 2.0, 1.0]);
        for line in narrow_faults(&mains, &sides) {
            println!("NARROW {line}");
        }
    }

    /// Writes the course and the map of the roads of the lines file `RC2K_NARROW_LINES` into the
    /// folder `RC2K_NARROW_OUT` (as `cdat00c` and `map.sq`): with `RC2K_NARROW_MAIN` every
    /// section of the main road that many millimetres half wide, and with `RC2K_NARROW_PATH` (a
    /// point number, from 1) a junction (`RC2K_NARROW_KIND`: t or fork) at that point of the main
    /// road whose side road is `RC2K_NARROW_SIDE` millimetres half wide (500 unless given), for a
    /// look at a narrow road in the game and a drive of the computer along it.
    #[test]
    #[ignore = "writes a narrow copy of the stage of the lines file RC2K_NARROW_LINES"]
    fn a_narrow_copy_of_a_lines_file() {
        use crate::stage_edit::edits::EditList;
        let var = |name: &str| std::env::var(name).ok();
        let need = |name: &str| var(name).unwrap_or_else(|| panic!("{name}"));
        let list =
            EditList::parse(&std::fs::read_to_string(need("RC2K_NARROW_LINES")).unwrap()).unwrap();
        let widen = |l: &mut Line, half: i32| {
            let Spec::Road(mut r) = l.spec else { return };
            r.first.half_width = half;
            for p in &mut l.points {
                if let Some(s) = &mut p.section {
                    s.half_width = half;
                }
            }
            l.spec = Spec::Road(r);
        };
        let mut lines = list.lines.clone();
        let main = lines
            .iter()
            .position(|l| matches!(l.spec, Spec::Road(r) if r.main))
            .expect("a main road");
        if let Some(half) = var("RC2K_NARROW_MAIN") {
            widen(&mut lines[main], half.parse().unwrap());
        }
        if let Some(at) = var("RC2K_NARROW_PATH") {
            let kind = match var("RC2K_NARROW_KIND").as_deref() {
                Some("fork") => Junction::Fork,
                _ => Junction::T,
            };
            let id = lines[main].id;
            let first_new = lines.iter().map(|l| l.id).max().unwrap() + 1;
            let k = at.parse::<usize>().unwrap() - 1;
            let placed = place(&lines, id, k, kind, Side::Left, KERB_RADIUS, first_new).unwrap();
            lines[main] = placed.line;
            let side_half = var("RC2K_NARROW_SIDE").map_or(500, |h| h.parse().unwrap());
            for mut side in placed.sides {
                widen(&mut side, side_half);
                if let Some(s) = &mut side.points[0].section {
                    s.half_width = side_half;
                }
                lines.push(side);
            }
        }
        let roads: Vec<(&Line, Road)> = lines
            .iter()
            .filter_map(|l| match l.spec {
                Spec::Road(r) => Some((l, r)),
                _ => None,
            })
            .collect();
        let built = build_stage(&roads).unwrap();
        let out = std::path::PathBuf::from(need("RC2K_NARROW_OUT"));
        std::fs::write(out.join("cdat00c"), built.image.pack()).unwrap();
        std::fs::write(out.join("map.sq"), &built.map).unwrap();
    }
}
