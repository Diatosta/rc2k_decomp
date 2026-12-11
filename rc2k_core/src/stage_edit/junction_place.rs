//! Junctions as things placed on a road point: a T, a crossroads, a square corner or a plain bend
//! dropped on a chosen point of a road line. Placing one sets what the point's switches and a side
//! road's start would (a square corner flag with its kerb radius, side roads leaving the point in
//! the right directions with a length to drag, a bend radius); the junction itself is worked out
//! by the road builder as ever (`road_line`, `road_junction`, `road_hub`), so a layout that cannot
//! be built is refused there and named by the preview. What is refused here is only what shows in
//! the directions: a wedge between roads under the least angle, a point with no road each side,
//! another road already starting at the point.

use super::lines::{Line, LinePoint, Spec};
use super::road_junction::{LEAST_ANGLE, LEAST_FORK_ANGLE};
use super::road_line::{Road, least_radius};
use crate::math::portable;

/// A thing to place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Junction {
    /// A side road on one side of a road that goes on through the point (on a road that turns
    /// there, the side road goes straight on and the point is a square corner).
    T,
    /// A side road that peels off a straight road at a shallow angle (`FORK_ANGLE`) and runs beside
    /// it: the two share a widening carriageway and part round the nose of a gore.
    Fork,
    /// Side roads on both sides of a road that goes straight through the point.
    Crossroads,
    /// The road turns at the point with a square outer corner.
    SquareCorner,
    /// The road turns at the point round an arc.
    Bend,
}

impl Junction {
    pub const ALL: [Junction; 5] = [
        Junction::T,
        Junction::Fork,
        Junction::Crossroads,
        Junction::SquareCorner,
        Junction::Bend,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Junction::T => "T",
            Junction::Fork => "Fork",
            Junction::Crossroads => "Crossroads",
            Junction::SquareCorner => "Square corner",
            Junction::Bend => "Bend",
        }
    }

    /// Whether the thing has a kerb radius (the bend has its own radius).
    pub fn has_kerb(self) -> bool {
        self != Junction::Bend
    }
}

/// The side of a road a T's side road leaves on, looking along the road.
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

/// The angle, in degrees, a fork's side road leaves at.
pub const FORK_ANGLE: f64 = 15.0;
/// The length a side road is given, in millimetres.
pub const SIDE_ROAD_LENGTH: i32 = 40_000;
/// The kerb radius a junction starts with, in millimetres.
pub const KERB_RADIUS: i32 = 3000;
/// The bend radius a bend starts with, in millimetres (never under the road's least).
pub const BEND_RADIUS: i32 = 20_000;
/// A road turning less than this at a point, in degrees, goes straight through it.
pub const STRAIGHT_UNDER: f64 = 15.0;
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

/// The turn the road makes at point `k` in degrees (0 straight on), with the headings in and out.
pub fn turn_at(line: &Line, k: usize) -> Option<(f64, V2, V2)> {
    let at = line.points.get(k)?.metres();
    let back = line.points.get(k.checked_sub(1)?)?.metres();
    let ahead = line.points.get(k + 1)?.metres();
    let h_in = unit(back, at)?;
    let h_out = unit(at, ahead)?;
    let dot = h_in[0] * h_out[0] + h_in[1] * h_out[1];
    let cross = h_in[0] * h_out[1] - h_in[1] * h_out[0];
    Some((portable::atan2(cross.abs(), dot).to_degrees(), h_in, h_out))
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
    /// The point becomes a square corner (with the kerb radius) or a bend.
    square: bool,
    bend: bool,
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
    let (turn, h_in, h_out) = turn_at(line, k).ok_or("the road has no direction at this point")?;
    let straight = turn < STRAIGHT_UNDER;
    let right = right_of(h_in);
    let left = [-right[0], -right[1]];
    let mut plan = Plan {
        road,
        arms: Vec::new(),
        square: false,
        bend: false,
    };
    match junction {
        Junction::T if straight => plan.arms.push(match side {
            Side::Right => right,
            Side::Left => left,
        }),
        Junction::Fork => {
            if !straight {
                return Err(format!(
                    "a fork needs the road straight through the point: it turns {turn:.0} degrees here (a T takes a turn)"
                ));
            }
            let (s, c) = (
                portable::sin(FORK_ANGLE.to_radians()),
                portable::cos(FORK_ANGLE.to_radians()),
            );
            // The road's heading turned towards the chosen side.
            let sign = if side == Side::Right { 1.0 } else { -1.0 };
            plan.arms.push([
                h_in[0] * c + sign * h_in[1] * s,
                h_in[1] * c - sign * h_in[0] * s,
            ]);
        }
        Junction::T => {
            // A road that turns: the side road goes straight on, the point is a square corner.
            plan.arms.push(h_in);
            plan.square = true;
        }
        Junction::Crossroads => {
            if !straight {
                return Err(format!(
                    "a crossroads needs the road straight through the point: it turns {turn:.0} degrees here (a T takes a turn)"
                ));
            }
            plan.arms.extend([right, left]);
        }
        Junction::SquareCorner | Junction::Bend => {
            if straight {
                return Err(format!(
                    "the road does not turn at this point (under {STRAIGHT_UNDER:.0} degrees): move a neighbouring point first"
                ));
            }
            plan.square = junction == Junction::SquareCorner;
            plan.bend = junction == Junction::Bend;
        }
    }
    let mut all = vec![[-h_in[0], -h_in[1]], h_out];
    all.extend(plan.arms.iter().copied());
    let least = least_wedge(&all);
    let fork = junction == Junction::Fork;
    if !plan.bend && !fork && least < LEAST_ANGLE {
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
    if plan.square {
        line.points[k].corner = Some(kerb);
        line.points[k].radius = None;
    }
    if plan.bend {
        line.points[k].radius =
            Some(BEND_RADIUS.max(least_radius(&plan.road).ceil() as i32 * 1000));
        line.points[k].corner = None;
    }
    let far = |c: i32, d: f64| c + (d * f64::from(SIDE_ROAD_LENGTH)).round() as i32;
    let sides = plan
        .arms
        .iter()
        .enumerate()
        .map(|(n, dir)| {
            let mut side_line = Line::new(
                first_new + n as u32,
                Spec::Road(Road {
                    main: false,
                    ..plan.road
                }),
            );
            let mut mouth = LinePoint::new(at.x, at.z);
            mouth.corner = Some(kerb);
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

    fn settings() -> Road {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        Road {
            road: look(0x44),
            verge: look(0x50),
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
    fn a_square_corner_and_a_bend_need_a_turn() {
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
        let bend = place(&[turning(90.0)], 1, 4, Junction::Bend, Side::Left, 0, 2).unwrap();
        assert_eq!(bend.line.points[4].radius, Some(BEND_RADIUS));
        assert_eq!(bend.line.points[4].corner, None);
        build(&bend).unwrap();
        for j in [Junction::SquareCorner, Junction::Bend] {
            let why = place(&[straight()], 1, 4, j, Side::Left, 0, 2).unwrap_err();
            assert!(why.contains("does not turn"), "{why}");
        }
    }

    #[test]
    fn what_cannot_be_placed_is_refused_with_the_reason() {
        let ends = place(&[straight()], 1, 0, Junction::T, Side::Left, 0, 2).unwrap_err();
        assert!(ends.contains("between the road's ends"), "{ends}");
        let cross = place(
            &[turning(90.0)],
            1,
            4,
            Junction::Crossroads,
            Side::Left,
            0,
            2,
        )
        .unwrap_err();
        assert!(cross.contains("straight through"), "{cross}");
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
        let why = place(&[turning(90.0)], 1, 4, Junction::Fork, Side::Left, 0, 2).unwrap_err();
        assert!(why.contains("straight through the point"), "{why}");
    }
}
