//! The pace a road allows, from the shape of its route: what a stage of a mod that sets no times
//! (`[times]`) has for its computer drivers, in place of the base stage's times scaled by length
//! alone.
//!
//! A car on the route is given a speed at each point: no more than a top speed, no more than a bend
//! lets it take (the speed at which the bend's radius gives the car's sideways grip), gained from a
//! standing start and out of each bend at its pull, and shed before each bend at its braking
//! (`ROAD_PACE`). The time that speed takes over the route is the route's **pace time**. A stage's
//! class times are then its base stage's scaled by its length and by its pace time a kilometre
//! over the base's (`BASE_PACE`, the game's 36 stages' figures): a stage as twisty as its base is
//! as fast a metre; one with more bends is slower in the measure its road is. The base's own times
//! carry what the route's shape does not tell: its surface, its climbs, the classes' own pace.
//!
//! The same speed gives the time at each timed place: a rival reaches a split in the share of the
//! stage the pace time has there, so a split after the start and an open bend comes in the time a
//! standing start and that bend take, not in the share of the stage's length.

use crate::stage_edit::check::{CHECK, TIMED, route};
use crate::stage_edit::image::{CHAIN, CourseImage, UNIT, dword};

/// What a car does on a road, in metres and seconds: one for every class (fitted on the game's 36
/// stages, a pace of each class's own fitted no better).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadPace {
    /// The top speed (metres a second).
    pub top: f64,
    /// The sideways grip a bend is taken at (metres a second squared).
    pub grip: f64,
    /// The pull from a standing start (metres a second squared), less as the speed nears the top.
    pub pull: f64,
    /// The braking before a bend (metres a second squared).
    pub braking: f64,
}

/// The pace the routes are timed at: fitted so that the pace time of each of the game's 36 stages,
/// set against the other stages of its rally, gives its class times best (the agreement is in
/// the `pace_survey` test's notes: some 4.6 per cent off on the mean, where the length alone is
/// some 7.6).
pub const ROAD_PACE: RoadPace = RoadPace {
    top: 80.0,
    grip: 14.0,
    pull: 3.0,
    braking: 3.0,
};

/// The spacing the route is read at, in metres.
const STEP: f64 = 4.0;

/// How many points of the read route before and after a point its bend's radius is taken over.
const SPAN: usize = 9;

/// The slowest a car is taken to go anywhere, in metres a second: a point the speed profile would
/// stop the car at still takes time to pass.
const CRAWL: f64 = 0.5;

/// A route as the pace reads it: its points from the start line to the finish (metres on the
/// ground plan), and the way along it of each timed place after the start (the splits, then the
/// finish).
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub points: Vec<[f64; 2]>,
    pub timed: Vec<f64>,
}

impl Route {
    /// The route of a course: the chain of its checkpoints from the start line (its first timed
    /// place) to the finish (its last). None when it has no start line and a timed place after it.
    pub fn of_course(image: &CourseImage) -> Option<Route> {
        let unit = f64::from(UNIT);
        let chain = route(image, CHAIN);
        let mut points = Vec::new();
        let mut marks = Vec::new();
        for &n in &chain {
            let face = image.faces.get(n as usize)?;
            let p = image.points.get(dword(face, 4) as usize)?;
            points.push([f64::from(p[0]) / unit, f64::from(p[2]) / unit]);
            marks.push(face[CHECK] == TIMED);
        }
        Route::from_marked(&points, &marks)
    }

    /// The route of `points` whose timed places are those `marks` marks: from the first to the
    /// last. None when there are not two.
    pub fn from_marked(points: &[[f64; 2]], marks: &[bool]) -> Option<Route> {
        let first = marks.iter().position(|&m| m)?;
        let last = marks.iter().rposition(|&m| m)?;
        if last <= first {
            return None;
        }
        let points = points[first..=last].to_vec();
        let mut way = 0.0;
        let mut timed = Vec::new();
        for k in 1..points.len() {
            way += distance(points[k - 1], points[k]);
            if marks[first + k] {
                timed.push(way);
            }
        }
        Some(Route { points, timed })
    }

    /// The route's length, start line to finish, in metres.
    pub fn length(&self) -> f64 {
        self.timed.last().copied().unwrap_or(0.0)
    }
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

/// The route read every `STEP` metres from its start line.
fn resampled(route: &Route) -> Vec<[f64; 2]> {
    let p = &route.points;
    let mut out = Vec::new();
    let mut want = 0.0;
    let mut way = 0.0;
    for k in 1..p.len() {
        let length = distance(p[k - 1], p[k]);
        while length > 0.0 && want <= way + length {
            let t = (want - way) / length;
            out.push([
                p[k - 1][0] + t * (p[k][0] - p[k - 1][0]),
                p[k - 1][1] + t * (p[k][1] - p[k - 1][1]),
            ]);
            want += STEP;
        }
        way += length;
    }
    if out.is_empty() {
        out.extend(p.first().copied());
    }
    out
}

/// The radius of the circle through `a`, `b` and `c` (a straight line: no limit).
fn radius(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    let cross = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
    if cross < 1e-9 {
        return f64::INFINITY;
    }
    distance(a, b) * distance(b, c) * distance(c, a) / (2.0 * cross)
}

/// The time at `pace`, in seconds, from the start line to each timed place of `route` (the splits,
/// then the finish).
pub fn pace_times(route: &Route, pace: &RoadPace) -> Vec<f64> {
    let points = resampled(route);
    let n = points.len();
    let limit: Vec<f64> = (0..n)
        .map(|i| {
            let r = radius(
                points[i.saturating_sub(SPAN)],
                points[i],
                points[(i + SPAN).min(n - 1)],
            );
            pace.top.min((pace.grip * r).sqrt())
        })
        .collect();
    let mut speed = vec![0.0f64; n];
    for i in 1..n {
        let pull = pace.pull * (1.0 - (speed[i - 1] / pace.top).powi(2)).max(0.0);
        speed[i] = limit[i].min((speed[i - 1].powi(2) + 2.0 * pull * STEP).sqrt());
    }
    for i in (0..n.saturating_sub(1)).rev() {
        speed[i] = speed[i].min((speed[i + 1].powi(2) + 2.0 * pace.braking * STEP).sqrt());
    }
    let mut at = vec![0.0f64; n];
    for i in 1..n {
        at[i] = at[i - 1] + 2.0 * STEP / (speed[i] + speed[i - 1]).max(2.0 * CRAWL);
    }
    route
        .timed
        .iter()
        .map(|&way| {
            let last = (n - 1) as f64 * STEP;
            if way >= last {
                // Past the last point read: on at its speed.
                return at[n - 1] + (way - last) / speed[n - 1].max(CRAWL);
            }
            let k = way / STEP;
            let below = k.floor() as usize;
            let t = k - k.floor();
            at[below] + t * (at[below + 1] - at[below])
        })
        .collect()
}

/// The pace time (`pace_times` at `ROAD_PACE`) over each of the game's 36 stages' routes (in the
/// order of `rally::COURSES`), the way the road was built, in hundredths of a second a kilometre:
/// what a stage of a mod is held against its base stage by. Made by the `pace_survey` test from the
/// game's courses with `ROAD_PACE` as it is; made again when either changes.
pub const BASE_PACE: [u32; 36] = [
    2_827, 2_790, 2_758, 2_811, 2_981, 3_086, 2_573, 2_857, 2_692, 2_532, 2_858, 2_640, 2_923,
    2_822, 2_757, 2_824, 2_855, 2_855, 2_617, 2_798, 2_383, 2_945, 3_078, 2_735, 2_822, 2_856,
    3_007, 2_927, 3_002, 2_789, 2_671, 2_738, 2_931, 2_851, 2_800, 2_362,
];

/// The unit `against_base` gives its proportion in: ten-thousandths.
pub const PROPORTION: u32 = 10_000;

/// The pace time over `route`, in hundredths of a second a kilometre (none for a route of no
/// length).
pub fn per_km(route: &Route) -> Option<u32> {
    let length = route.length();
    if length <= 0.0 {
        return None;
    }
    let finish = pace_times(route, &ROAD_PACE).last().copied()?;
    Some((finish * 100.0 * 1000.0 / length).round() as u32)
}

/// How much slower a metre of `route` is than a metre of the game's stage `base_course`, in
/// ten-thousandths (`PROPORTION`: as fast): what a stage's class times are its base's times scaled
/// by, beside the length. None for a base the table has no pace for, or a route of no length.
pub fn against_base(route: &Route, base_course: u32) -> Option<u32> {
    let track = super::rally::track_of_course(base_course)? as usize;
    let base = *BASE_PACE.get(track).filter(|&&p| p > 0)?;
    let own = per_km(route)?;
    Some(((u64::from(own) * u64::from(PROPORTION) + u64::from(base) / 2) / u64::from(base)) as u32)
}

/// The pace time at each timed place of `route` (the splits, then the finish), in seconds: what
/// the fastest rival's times are laid out by.
pub fn shares(route: &Route) -> Vec<f64> {
    pace_times(route, &ROAD_PACE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACE: RoadPace = RoadPace {
        top: 40.0,
        grip: 8.0,
        pull: 5.0,
        braking: 8.0,
    };

    /// A route of `points` with a timed place at the first, at `marked` and at the last.
    fn route(points: &[[f64; 2]], marked: &[usize]) -> Route {
        let mut marks = vec![false; points.len()];
        marks[0] = true;
        marks[points.len() - 1] = true;
        for &m in marked {
            marks[m] = true;
        }
        Route::from_marked(points, &marks).unwrap()
    }

    fn straight(metres: usize) -> Vec<[f64; 2]> {
        (0..=metres / 10).map(|k| [k as f64 * 10.0, 0.0]).collect()
    }

    #[test]
    fn a_straight_is_a_standing_start_then_the_top_speed() {
        let r = route(&straight(2000), &[10]);
        assert!((r.length() - 2000.0).abs() < 1e-9);
        assert_eq!(r.timed, vec![100.0, 2000.0]);
        let t = pace_times(&r, &PACE);
        // The first 100 m from a standing start take far longer than at the top speed.
        assert!(t[0] > 100.0 / PACE.top * 2.0, "{t:?}");
        // The rest goes at near the top speed.
        let rest = t[1] - t[0];
        assert!(
            rest > 1900.0 / PACE.top && rest < 1900.0 / PACE.top * 1.2,
            "{t:?}"
        );
    }

    #[test]
    fn a_hairpin_costs_time_and_a_faster_class_is_faster() {
        let mut bent = straight(1000);
        // A hairpin of 15 m radius, then back the other way.
        for k in 1..=10 {
            let a = std::f64::consts::PI * f64::from(k) / 10.0;
            let (sin, cos) = crate::math::portable::sin_cos(a);
            bent.push([1000.0 + 15.0 * sin, 15.0 - 15.0 * cos]);
        }
        bent.extend((1..=100).map(|k| [1000.0 - f64::from(k) * 10.0, 30.0]));
        let r = route(&bent, &[]);
        let flat = route(&straight(r.length() as usize), &[]);
        let (t, f) = (pace_times(&r, &PACE)[0], pace_times(&flat, &PACE)[0]);
        assert!(t > f + 3.0, "{t} {f}");
        let slow = RoadPace {
            top: 35.0,
            grip: 6.0,
            ..PACE
        };
        assert!(pace_times(&r, &slow)[0] > t);
        // The same road gives the same times every time.
        assert_eq!(pace_times(&r, &PACE), pace_times(&r, &PACE));
    }

    #[test]
    fn a_route_is_held_against_its_bases_pace_a_kilometre() {
        let r = route(&straight(2000), &[]);
        let own = per_km(&r).unwrap();
        // Port Soderick (course 21) is the 31st of the courses.
        let base = BASE_PACE[30];
        let against = against_base(&r, 21).unwrap();
        assert_eq!(
            against,
            ((u64::from(own) * 10_000 + u64::from(base) / 2) / u64::from(base)) as u32
        );
        // A straight is faster a metre than the game's twisty stages.
        assert!(against < PROPORTION, "{against}");
        // A course that is none of the game's has no pace to be held against.
        assert_eq!(against_base(&r, 5), None);
        assert!(BASE_PACE.iter().all(|&p| p > 0));
    }

    #[test]
    fn a_route_needs_a_start_and_a_place_after_it() {
        let p = straight(100);
        let mut marks = vec![false; p.len()];
        assert_eq!(Route::from_marked(&p, &marks), None);
        marks[3] = true;
        assert_eq!(Route::from_marked(&p, &marks), None);
        marks[5] = true;
        let r = Route::from_marked(&p, &marks).unwrap();
        assert_eq!(r.points.len(), 3);
        assert_eq!(r.timed, vec![20.0]);
    }
}
