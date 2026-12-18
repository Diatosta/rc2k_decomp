//! The faces that close a stage's route at its start and its finish: the fences, with their
//! gates, and the walls a stage ends in. Where a road joins two stages the car drives through
//! them (they are drawn, not solid), so the builder takes them away.
//!
//! What closes a route is a fence: low wall pieces, joined end to end across the route, that
//! cover its way from side to side (the gate is one of them), from just past the timed line to a
//! little beyond the route's end. Tall walls, the walls either side of an opening, the fences
//! and the crowd beside the route, and the timed line's own banner are not part of it.

use super::course::{CourseImage, is_geometry};
use super::maths;
use super::profile::{End, RoutePoint, steepness};

/// The metres either side of the route's line that are the road's way: fence pieces that cover
/// it from side to side close it.
const WAY_HALF_WIDTH: f64 = 1.5;

/// The metres past the timed line from which closing faces are looked for: what stands on the
/// line itself (the line's own banner) is part of the timing and stays.
const LINE_CLEAR: f64 = 2.0;

/// The metres beyond the route's end that are searched for what closes it (the ground and
/// scenery further out are cut by the builder).
const BEYOND_END: f64 = 12.0;

/// How level a face may lie and still be a wall (see `profile::steepness`).
const WALL_LEVEL: f64 = 0.2;

/// The height up to which a wall joined to a closing face is a fence piece, in metres; the
/// taller walls beside the route are its hedges and trees.
const FENCE_HEIGHT: f64 = 3.5;

/// How far across the route a fence piece joined to the closing face may stand, in metres.
const FENCE_REACH: f64 = 20.0;

/// How near two faces' corners are when they are joined, in metres.
const JOINED: f64 = 0.3;

/// The metres the lane runs on straight past the route's end, enough to tell what is far beyond.
const LANE_PROLONGED: f64 = 200.0;

/// A straight stretch of the lane.
struct Segment {
    from: [f64; 2],
    /// The unit direction.
    direction: [f64; 2],
    length: f64,
    /// The metres of the lane before it.
    before: f64,
}

/// The route from the timed line outwards, as segments, the last prolonged past the route's end.
struct Lane {
    segments: Vec<Segment>,
    /// The metres from the line to the route's end.
    to_end: f64,
}

/// A place by the lane: the metres along it from the timed line and to its left, with the metres
/// from the lane.
struct Placed {
    along: f64,
    left: f64,
    away: f64,
}

impl Lane {
    /// The lane out of `route`'s point `line` (the timed line) through the end `end`.
    fn new(route: &[RoutePoint], end: End, line: usize) -> Self {
        let place = |p: &RoutePoint| [p.place.0, p.place.1];
        let points: Vec<[f64; 2]> = match end {
            End::Finish => route[line..].iter().map(place).collect(),
            End::Start => route[..=line].iter().rev().map(place).collect(),
        };
        let mut segments = Vec::new();
        let mut walked = 0.0;
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = maths::hypot(b[0] - a[0], b[1] - a[1]);
            if length > 1e-9 {
                segments.push(Segment {
                    from: a,
                    direction: [(b[0] - a[0]) / length, (b[1] - a[1]) / length],
                    length,
                    before: walked,
                });
                walked += length;
            }
        }
        // Past the end the lane runs on the way the route ended.
        let outward = match end {
            End::Finish => route[route.len() - 1].tangent,
            End::Start => (-route[0].tangent.0, -route[0].tangent.1),
        };
        if let Some(&end_point) = points.last() {
            segments.push(Segment {
                from: end_point,
                direction: [outward.0, outward.1],
                length: LANE_PROLONGED,
                before: walked,
            });
        }
        Self {
            segments,
            to_end: walked,
        }
    }

    /// Where `p` lies by the lane, measured from the nearest of its segments.
    fn place(&self, p: [f64; 2]) -> Option<Placed> {
        let mut best: Option<Placed> = None;
        for s in &self.segments {
            let (dx, dz) = (p[0] - s.from[0], p[1] - s.from[1]);
            let t = s.direction;
            let ahead = dx * t[0] + dz * t[1];
            let along = ahead.clamp(0.0, s.length);
            let left = -dx * t[1] + dz * t[0];
            let away = maths::hypot(ahead - along, left);
            if best.as_ref().is_none_or(|b| away < b.away) {
                best = Some(Placed {
                    along: s.before + along,
                    left,
                    away,
                });
            }
        }
        best
    }

    /// Whether a place along the lane is where closing faces are looked for.
    fn is_searched(&self, along: f64) -> bool {
        (LINE_CLEAR..=self.to_end + BEYOND_END).contains(&along)
    }
}

/// A wall face: its footprint and its height.
struct Wall {
    face: usize,
    /// The corners in the plan and their heights.
    corners: [[f64; 3]; 4],
    height: f64,
}

/// The faces that stand up (walls, whether or not the car takes them for ground) near the lane.
fn walls_near(image: &CourseImage, lane: &Lane) -> Vec<Wall> {
    let unit = f64::from(super::course::UNIT);
    // The lane's extent, with room for a face's own size.
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for s in &lane.segments {
        let end = [
            s.from[0] + s.direction[0] * s.length,
            s.from[1] + s.direction[1] * s.length,
        ];
        for p in [s.from, end] {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let room = FENCE_REACH + 40.0;
    let mut out = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) {
            continue;
        }
        let points: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        let corners: [[f64; 3]; 4] =
            std::array::from_fn(|k| points[k].map(|v| f64::from(v) / unit));
        if corners[0][0] < lo[0] - room
            || corners[0][0] > hi[0] + room
            || corners[0][2] < lo[1] - room
            || corners[0][2] > hi[1] + room
            || steepness(&points) >= WALL_LEVEL
        {
            continue;
        }
        let low = corners.iter().map(|c| c[1]).fold(f64::MAX, f64::min);
        let high = corners.iter().map(|c| c[1]).fold(f64::MIN, f64::max);
        out.push(Wall {
            face: n,
            corners,
            height: high - low,
        });
    }
    out
}

/// A wall's corners placed by the lane.
fn placed_corners(wall: &Wall, lane: &Lane) -> Vec<Placed> {
    wall.corners
        .iter()
        .filter_map(|c| lane.place([c[0], c[2]]))
        .collect()
}

/// Whether two walls have a corner each within `JOINED` of the other's.
fn joined(a: &Wall, b: &Wall) -> bool {
    a.corners.iter().any(|p| {
        b.corners
            .iter()
            .any(|q| maths::hypot(maths::hypot(p[0] - q[0], p[2] - q[2]), p[1] - q[1]) <= JOINED)
    })
}

/// A wall as a fence piece across the route: its metres to the left of the lane, from the least
/// to the most, when it is one.
fn piece_across(wall: &Wall, lane: &Lane) -> Option<(f64, f64)> {
    let placed = placed_corners(wall, lane);
    let (mut along, mut left) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for p in &placed {
        along = (along.0.min(p.along), along.1.max(p.along));
        left = (left.0.min(p.left), left.1.max(p.left));
    }
    let across = left.1 - left.0 >= along.1 - along.0;
    let searched = placed.iter().any(|p| lane.is_searched(p.along));
    let near = left.0.abs().min(left.1.abs()) <= FENCE_REACH || (left.0 < 0.0 && left.1 > 0.0);
    (wall.height <= FENCE_HEIGHT && across && searched && near).then_some(left)
}

/// Whether the pieces' stretches to the left of the lane cover the road's way without a gap.
fn covers_the_way(mut stretches: Vec<(f64, f64)>) -> bool {
    stretches.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered = -WAY_HALF_WIDTH;
    for (from, to) in stretches {
        if from > covered + JOINED {
            break;
        }
        covered = covered.max(to);
    }
    covered >= WAY_HALF_WIDTH
}

/// The faces that close the route at `end`: `route` is the stage's route, `line` the point of it
/// that is the timed line (the first timed place for the start, the last for the finish).
///
/// They are the fence pieces (low walls across the route, joined end to end) that cover the
/// road's way from side to side: a fence with its gate shut. Tall walls, and the walls that
/// stand each side of an opening wide enough to drive through, stay.
pub fn closing_faces(
    image: &CourseImage,
    route: &[RoutePoint],
    end: End,
    line: usize,
) -> Vec<usize> {
    if route.len() < 2 || line >= route.len() {
        return Vec::new();
    }
    let lane = Lane::new(route, end, line);
    let walls = walls_near(image, &lane);
    let stretches: Vec<Option<(f64, f64)>> = walls.iter().map(|w| piece_across(w, &lane)).collect();
    let pieces: Vec<usize> = (0..walls.len())
        .filter(|&i| stretches[i].is_some())
        .collect();
    // The pieces joined to one another, as runs.
    let mut taken = vec![false; walls.len()];
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for &start in &pieces {
        if taken[start] {
            continue;
        }
        let mut run = vec![start];
        taken[start] = true;
        let mut next = 0;
        while next < run.len() {
            let at = run[next];
            next += 1;
            for &other in &pieces {
                if !taken[other] && joined(&walls[at], &walls[other]) {
                    taken[other] = true;
                    run.push(other);
                }
            }
        }
        runs.push(run);
    }
    let mut out: Vec<usize> = runs
        .iter()
        .filter(|run| covers_the_way(run.iter().filter_map(|&i| stretches[i]).collect()))
        .flatten()
        .map(|&i| walls[i].face)
        .collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, UNIT, set_dword};

    /// A straight route along x, 8 m between points, from x = 0 to x = 96 (z = 0), the timed
    /// line at x = 32 (point 4) for the finish and x = 64 (point 8) for the start.
    fn route() -> Vec<RoutePoint> {
        (0..13)
            .map(|i| RoutePoint {
                place: (8.0 * f64::from(i), 0.0),
                height: 0.0,
                tangent: (1.0, 0.0),
            })
            .collect()
    }

    /// A wall's two ends in the plan and its height.
    type Fence = ((f64, f64), (f64, f64), f64);

    /// An image of wall faces: each (from, to) in the plan, `height` high.
    fn walls(list: &[Fence]) -> CourseImage {
        let mut image = CourseImage {
            header: [0; 0x100],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        let unit = f64::from(UNIT);
        for &((x0, z0), (x1, z1), height) in list {
            let base = image.points.len() as u32;
            for (x, y, z) in [
                (x0, 0.0, z0),
                (x1, 0.0, z1),
                (x0, height, z0),
                (x1, height, z1),
            ] {
                image
                    .points
                    .push([(x * unit) as i32, (y * unit) as i32, (z * unit) as i32]);
            }
            let mut face = [0u8; FACE];
            face[2..4].copy_from_slice(&0x80u16.to_le_bytes());
            for k in 0..4 {
                set_dword(&mut face, 4 + 4 * k, base + k as u32);
            }
            image.faces.push(face);
        }
        image
    }

    fn finish(image: &CourseImage) -> Vec<usize> {
        closing_faces(image, &route(), End::Finish, 4)
    }

    #[test]
    fn a_fence_across_the_way_closes_it() {
        // Three pieces end to end, the middle one the gate, 4 m beyond the route's end; another
        // piece joined at the left end going on to the hedge.
        let image = walls(&[
            ((100.0, -8.0), (100.0, -2.0), 1.5),
            ((100.0, -2.0), (100.0, 2.0), 1.5),
            ((100.0, 2.0), (100.0, 8.0), 1.5),
            ((100.0, 8.0), (101.0, 14.0), 3.0),
        ]);
        assert_eq!(finish(&image), [0, 1, 2, 3]);
    }

    #[test]
    fn a_fence_is_found_between_the_line_and_the_end() {
        let image = walls(&[
            ((60.0, -8.0), (60.0, 0.0), 1.5),
            ((60.0, 0.0), (60.0, 8.0), 1.5),
        ]);
        assert_eq!(finish(&image), [0, 1]);
    }

    #[test]
    fn walls_either_side_of_an_opening_stay() {
        let image = walls(&[
            ((100.0, -8.0), (100.0, -3.0), 1.5),
            ((100.0, 3.0), (100.0, 8.0), 1.5),
        ]);
        assert!(finish(&image).is_empty());
    }

    #[test]
    fn a_fence_with_a_hole_in_it_is_not_closed() {
        let image = walls(&[
            ((100.0, -8.0), (100.0, -1.0), 1.5),
            ((100.0, 1.0), (100.0, 8.0), 1.5),
        ]);
        assert!(finish(&image).is_empty());
    }

    #[test]
    fn tall_walls_and_walls_along_the_route_stay() {
        let image = walls(&[
            // A hedge across the way.
            ((100.0, -8.0), (100.0, 8.0), 8.0),
            // A fence along the route, beside it.
            ((70.0, 7.0), (90.0, 7.0), 1.5),
            ((70.0, -7.0), (90.0, -7.0), 1.5),
        ]);
        assert!(finish(&image).is_empty());
    }

    #[test]
    fn what_stands_far_beyond_the_end_or_on_the_line_stays() {
        let image = walls(&[
            // 30 m beyond the end: the ground there is cut by the builder.
            ((126.0, -8.0), (126.0, 8.0), 1.5),
            // On the timed line itself: its banner.
            ((32.5, -8.0), (32.5, 8.0), 1.5),
            // Before the line, in the stage.
            ((20.0, -8.0), (20.0, 8.0), 1.5),
        ]);
        assert!(finish(&image).is_empty());
    }

    #[test]
    fn the_start_is_searched_behind_the_route() {
        let image = walls(&[
            // 4 m behind the route's start.
            ((-4.0, -8.0), (-4.0, 8.0), 1.5),
            // At the far end of the route: not the start's.
            ((100.0, -8.0), (100.0, 8.0), 1.5),
        ]);
        assert_eq!(closing_faces(&image, &route(), End::Start, 8), [0]);
    }

    #[test]
    fn a_route_bend_is_followed() {
        // The route turns left (towards +z) after x = 48; the fence is across the way there.
        let mut route = route();
        for (i, p) in route.iter_mut().enumerate().skip(7) {
            p.place = (48.0, 8.0 * (i - 6) as f64);
            p.tangent = (0.0, 1.0);
        }
        route[6].tangent = (
            std::f64::consts::FRAC_1_SQRT_2,
            std::f64::consts::FRAC_1_SQRT_2,
        );
        let image = walls(&[((40.0, 54.0), (56.0, 54.0), 1.5)]);
        assert_eq!(closing_faces(&image, &route, End::Finish, 4), [0]);
    }

    #[test]
    fn the_way_is_covered_by_stretches_end_to_end() {
        assert!(covers_the_way(vec![(-3.0, 0.0), (0.0, 3.0)]));
        assert!(covers_the_way(vec![(1.0, 9.0), (-9.0, 1.0)]));
        assert!(!covers_the_way(vec![(-3.0, -1.0), (1.0, 3.0)]));
        assert!(!covers_the_way(vec![(-3.0, 0.5)]));
        assert!(!covers_the_way(vec![(0.5, 9.0)]));
        assert!(!covers_the_way(Vec::new()));
    }
}
