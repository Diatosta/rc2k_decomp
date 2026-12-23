//! The corners of a junction as a line tied to a road meets them (`lines_tie`).
//!
//! Between two roads that are neighbours round a junction the road's edge turns the corner by an arc
//! of the corner's radius (`junction_piece`), and each band beside it (kerb, sidewalk, verge) by an
//! arc about the same middle, as much smaller as the band is further out; where that leaves too
//! little a band turns in one place. A tied line, a way out beyond the road's edge on each of the
//! two roads, is a line of the same kind: it leaves its road's straight where its own arc begins
//! (`Corner::path`), goes round by an arc about the corner's middle, and joins the other road's
//! line where the arc ends. On the outside of a road's own turn (a corner that is more than a half
//! turn round) the lines meet in one place.
//!
//! A corner is worked out from the corner's first arm (the arm before it round the junction) to its
//! second whichever road's line asks, so that two lines that meet at a corner come to one place.

use super::junction_spine::Spine;
use super::road_line::{RoadSide, V2};
use crate::math::portable;

/// A corner whose line's arc would have a radius under this, in metres, is turned in one place
/// (as a band's is).
const LEAST_RADIUS: f64 = 0.4;
/// The furthest a corner's arc reaches along an edge from the corner point, in metres (as the road
/// edge's arc is held: `junction_piece::MOST_TANGENT`).
const MOST_TANGENT: f64 = super::junction_piece::MOST_TANGENT;
/// The longest step along an arc between the line's points, in metres.
const ARC_STEP: f64 = 1.5;
/// The most steps an arc is laid in.
const MOST_ARC_STEPS: usize = 24;
/// Lengths under this are nothing, in metres.
const HAIR: f64 = 1.0e-6;

/// One arm of a corner: a road leaving the junction, as the corner's line runs beside it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CornerArm {
    /// The road's line number.
    pub road: u32,
    /// The road's side the corner is on.
    pub side: RoadSide,
    /// Where the roads meet, along the road (metres), and which way the arm leaves in along it:
    /// 1 towards larger ways, -1 towards smaller.
    pub meets: f64,
    pub outward: f64,
    /// The road from the place the roads meet outwards (`junction_middle`'s leg spine), and the
    /// sign of the offsets of the corner's side on it.
    pub spine: Spine,
    pub sign: f64,
    /// How far the road's edge is from its middle on the corner's side (with its sidewalk), and the
    /// half width of its surface, at the place the roads meet, in metres.
    pub edge: f64,
    pub half: f64,
}

impl CornerArm {
    /// The way along the arm's road `along` metres out from the place the roads meet.
    pub fn way(&self, along: f64) -> f64 {
        self.meets + self.outward * along
    }
}

/// A corner of a junction between two of its arms that are neighbours round it.
#[derive(Clone, Debug, PartialEq)]
pub struct Corner {
    /// The junction (its number among the stage's meetings) and the corner's number round it: two
    /// roads' lines at one corner name the same.
    pub place: (usize, usize),
    /// The arm before the corner round the junction, then the arm after it.
    pub(super) arms: [CornerArm; 2],
    /// The radius of the corner's road edge, in metres.
    pub(super) radius: f64,
    /// Whether the corner is less than a half turn round (the land between two roads); else it is
    /// the outside of a road's own turn.
    pub(super) convex: bool,
}

/// A tied line's way round a corner, from the line along the first arm's road to the line along
/// the second's.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerPath {
    /// The ways along each arm's road where the line leaves its straight run (`ends[0]`) and joins
    /// the other's (`ends[1]`).
    pub ends: [f64; 2],
    /// The places of the turn on the plan (metres), from the first arm's to the second's, the
    /// two places where the turn leaves the straight runs included (one place for a corner turned
    /// in one). There is an odd count of them: the middle one is the turn's middle.
    pub turn: Vec<V2>,
}

impl CornerPath {
    /// The place in the middle of the turn, where two lines that meet at the corner end.
    pub fn middle(&self) -> usize {
        self.turn.len() / 2
    }
}

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn scale(a: V2, k: f64) -> V2 {
    [a[0] * k, a[1] * k]
}

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn unit(a: V2) -> Option<V2> {
    let length = dot(a, a).sqrt();
    (length > HAIR).then(|| scale(a, 1.0 / length))
}

impl Corner {
    /// The arm `k`'s road, side and the way it leaves in (1 towards larger ways).
    pub fn arm(&self, k: usize) -> (u32, RoadSide, f64) {
        let a = &self.arms[k];
        (a.road, a.side, a.outward)
    }

    /// Where the roads meet along arm `k`'s road.
    pub fn meets(&self, k: usize) -> f64 {
        self.arms[k].meets
    }

    /// The way round the corner of the lines `distance` metres beyond each arm's road edge (the
    /// first arm's, then the second's). `None` where the two lines never cross near the junction.
    pub fn path(&self, distance: [f64; 2]) -> Option<CornerPath> {
        let [a, b] = &self.arms;
        let out = [a.edge + distance[0], b.edge + distance[1]];
        let all = a
            .spine
            .crossings(a.sign * out[0], &b.spine, b.sign * out[1]);
        // As the junction's own corners are found: the crossing out from the place the roads meet
        // nearest it, else (the outside of a turn, where the lines cross behind the place) the
        // furthest out.
        let ahead = all
            .iter()
            .copied()
            .filter(|c| c.0.min(c.1) >= -HAIR)
            .min_by(|x, y| x.0.max(x.1).total_cmp(&y.0.max(y.1)));
        let (sa, sb) = ahead.or_else(|| all.into_iter().max_by(|x, y| x.0.total_cmp(&y.0)))?;
        let x = a.spine.at(sa, a.sign * out[0]);
        let (ua, ub) = (a.spine.way(sa), b.spine.way(sb));
        // The angle between the two lines where they cross (a half turn for lines that run on).
        let angle = portable::atan2(cross(ua, ub).abs(), dot(ua, ub));
        let half = angle / 2.0;
        let sharp = CornerPath {
            ends: [a.way(sa), b.way(sb)],
            turn: vec![x],
        };
        if !self.convex || half <= HAIR {
            return Some(sharp);
        }
        // The road edge's arc, held to `MOST_TANGENT` along the edges, and the line's about the
        // same middle, as much smaller as the line is further out than the bands nearer the road.
        let tan = portable::tan(half);
        let edge_radius = self.radius.min(MOST_TANGENT * tan);
        let further = (out[0] - a.half).max(out[1] - b.half);
        let radius = edge_radius - further;
        if radius < LEAST_RADIUS {
            return Some(sharp);
        }
        let reach = radius / tan;
        let (ta, tb) = (sa + reach, sb + reach);
        let (pa, pb) = (
            a.spine.at(ta, a.sign * out[0]),
            b.spine.at(tb, b.sign * out[1]),
        );
        let bisector = unit(add(ua, ub))?;
        let middle = add(x, scale(bisector, radius / portable::sin(half)));
        let (from, to) = (sub(pa, middle), sub(pb, middle));
        let sweep = portable::atan2(cross(from, to), dot(from, to));
        // (An even count, for the turn's middle to be one of its places: two lines that meet at
        // the corner end there.)
        let steps = ((sweep.abs() * radius / ARC_STEP / 2.0).ceil() as usize)
            .clamp(1, MOST_ARC_STEPS / 2)
            * 2;
        let start = portable::atan2(from[1], from[0]);
        let mut turn = Vec::with_capacity(steps + 1);
        turn.push(pa);
        for k in 1..steps {
            let t = start + sweep * k as f64 / steps as f64;
            turn.push(add(
                middle,
                [radius * portable::cos(t), radius * portable::sin(t)],
            ));
        }
        turn.push(pb);
        Some(CornerPath {
            ends: [a.way(ta), b.way(tb)],
            turn,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A road leaving the place (0, 0) in `way`, its corner's side at `sign` (the spine's positive
    /// offsets clockwise of the way out).
    fn arm(road: u32, way: V2, sign: f64, edge: f64) -> CornerArm {
        CornerArm {
            road,
            side: RoadSide::Left,
            meets: 100.0,
            outward: 1.0,
            spine: Spine::straight([0.0, 0.0], way, [way[1], -way[0]]).unwrap(),
            sign,
            edge,
            half: edge,
        }
    }

    /// A square corner between a road leaving along +x and one leaving along +z, the land between.
    fn square(radius: f64) -> Corner {
        Corner {
            place: (0, 0),
            // Round the place from +x to +z: the first arm's anticlockwise side, the second's
            // clockwise.
            arms: [arm(1, [1.0, 0.0], -1.0, 4.0), arm(2, [0.0, 1.0], 1.0, 4.0)],
            radius,
            convex: true,
        }
    }

    #[test]
    fn a_line_beyond_the_edge_goes_round_an_arc_about_the_corner_s_middle() {
        let corner = square(10.0);
        let path = corner.path([2.0, 2.0]).unwrap();
        // The lines are 6 m out: they cross at (6, 6); the edge's arc (radius 10) about (14, 14),
        // the line's of radius 8 about the same middle, leaving the straights 8 m beyond (6, 6).
        let first = path.turn[0];
        let last = path.turn[path.turn.len() - 1];
        assert!(
            (first[0] - 14.0).abs() < 1.0e-9 && (first[1] - 6.0).abs() < 1.0e-9,
            "{first:?}"
        );
        assert!(
            (last[0] - 6.0).abs() < 1.0e-9 && (last[1] - 14.0).abs() < 1.0e-9,
            "{last:?}"
        );
        for p in &path.turn {
            let r = ((p[0] - 14.0).powi(2) + (p[1] - 14.0).powi(2)).sqrt();
            assert!((r - 8.0).abs() < 1.0e-9, "{p:?}");
        }
        assert!((path.ends[0] - 114.0).abs() < 1.0e-9 && (path.ends[1] - 114.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_line_too_far_out_for_an_arc_turns_in_one_place() {
        // The line 2 m beyond an edge of radius 2 would have an arc of radius 0.
        let path = square(2.0).path([2.0, 2.0]).unwrap();
        assert_eq!(path.turn.len(), 1);
        assert!((path.turn[0][0] - 6.0).abs() < 1.0e-9 && (path.turn[0][1] - 6.0).abs() < 1.0e-9);
        assert!((path.ends[0] - 106.0).abs() < 1.0e-9);
    }

    #[test]
    fn the_outside_of_a_turn_is_met_in_one_place() {
        let corner = Corner {
            convex: false,
            ..square(10.0)
        };
        assert_eq!(corner.path([2.0, 2.0]).unwrap().turn.len(), 1);
    }
}
