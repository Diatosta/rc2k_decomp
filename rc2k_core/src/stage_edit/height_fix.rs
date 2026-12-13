//! Mending a road's heights, and showing them side-on.
//!
//! When the road builder refuses a road for its heights (`trouble::HeightTrouble`: a climb that is
//! too steep, a road that is not level where another meets it) the editor offers what the author
//! would do by hand: **set the reach** of the bump that causes it to the least (or, for a junction,
//! the most) that mends it, and **level the road here**, which lets go the fixed heights that
//! reach the place. Both are worked out on the road's own height profile, so what is offered
//! mends the refusal or is not offered. The side-on `strip` is the same profile, sampled, with the
//! points that fix a height as its handles.

use super::line_tool::{self, ReachSide};
use super::lines::Line;
use super::road_height::{self, Spot};
use super::road_junction::LEVEL;
use super::road_line::{self, MOST_GRADE, Profile};
use super::trouble::{HeightTrouble, Where};
use std::collections::BTreeSet;

/// A mended climb is this share of the steepest grade allowed at the most, so that the build's own
/// finer look never finds it a little too steep.
const GRADE_MARGIN: f64 = 0.97;
/// A mended junction is this share of the level change allowed at the most.
const LEVEL_MARGIN: f64 = 0.9;
/// How far apart the road is looked at, in metres.
const LOOK_STEP: f64 = 1.0;
/// The reaches are bisected to this many metres, then rounded to a whole metre.
const BISECT_TO: f64 = 0.25;

/// A reach to set: the bump at `point` has `mm` millimetres of reach on `side`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachFix {
    pub point: usize,
    pub side: ReachSide,
    pub mm: i32,
}

/// What the editor offers for a refusal about heights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The reaches of one bump that mend the refusal (the side the place is on and, for a climb,
    /// the other side when it is as steep), when a bump's reach does.
    pub reach: Vec<ReachFix>,
    /// The points whose fixed heights reach the place: "Level the road here" lets them go. Empty
    /// when none does.
    pub level: Vec<usize>,
}

impl Offer {
    /// Whether there is anything to offer.
    pub fn is_empty(&self) -> bool {
        self.reach.is_empty() && self.level.is_empty()
    }
}

/// How far a point's fixed height reaches along the road, as the ways it covers: a bump its reach
/// each side, a slope the point alone.
fn influence(s: &Spot) -> (f64, f64) {
    if s.bump {
        (s.way - s.reach[0], s.way + s.reach[1])
    } else {
        (s.way, s.way)
    }
}

/// The offer for the refusal at `place` of road line `line`: none for a refusal that is not about
/// heights, or when nothing mends it.
pub fn offer(line: &Line, place: &Where) -> Option<Offer> {
    let trouble = place.height?;
    let way = place.along_m()?;
    let view = road_line::height_view(line)?;
    let spots = &view.spots;
    let fixed = |k: usize| spots.get(k).is_some_and(|s| s.height.is_some());
    let bump = |k: usize| fixed(k) && spots[k].bump;
    let (reach, window): (Vec<ReachFix>, (f64, f64)) = match trouble {
        HeightTrouble::Steep { .. } => {
            let (a, b) = place.between;
            let mut tries: Vec<(usize, ReachSide)> = Vec::new();
            for t in [
                (a, ReachSide::After),
                (b, ReachSide::Before),
                (a, ReachSide::Before),
                (b, ReachSide::After),
            ] {
                if bump(t.0) && !tries.contains(&t) {
                    tries.push(t);
                }
            }
            let ways = |k: usize| spots.get(k).map_or(way, |s| s.way);
            let window = (ways(a).min(way), ways(b).max(way));
            let reach = tries.into_iter().find_map(|(k, side)| {
                let first = steep_reach(&view, k, side)?;
                // The bump's other side is as steep, as often as not: both are set at once.
                let other = steep_reach(&view, k, opposite(side));
                Some(std::iter::once(first).chain(other).collect::<Vec<_>>())
            });
            (reach.unwrap_or_default(), window)
        }
        HeightTrouble::Uneven { zone_mm } => {
            let zone = f64::from(zone_mm) / 1000.0;
            let window = (way - zone, way + zone);
            let mut near: Vec<usize> = (0..spots.len())
                .filter(|&k| bump(k))
                .filter(|&k| {
                    let (from, to) = influence(&spots[k]);
                    to >= window.0 && from <= window.1
                })
                .collect();
            near.sort_by(|&x, &y| {
                (spots[x].way - way)
                    .abs()
                    .total_cmp(&(spots[y].way - way).abs())
            });
            let reach = near.into_iter().find_map(|k| {
                let side = if spots[k].way <= way {
                    ReachSide::After
                } else {
                    ReachSide::Before
                };
                uneven_reach(&view, k, side, way, zone)
            });
            (reach.into_iter().collect(), window)
        }
    };
    let level: Vec<usize> = (0..spots.len())
        .filter(|&k| fixed(k))
        .filter(|&k| {
            let (from, to) = influence(&spots[k]);
            to >= window.0 && from <= window.1
        })
        .collect();
    let found = Offer { reach, level };
    (!found.is_empty()).then_some(found)
}

fn reach_of(spots: &[Spot], k: usize, side: ReachSide) -> f64 {
    spots[k].reach[side_index(side)]
}

fn opposite(side: ReachSide) -> ReachSide {
    match side {
        ReachSide::Before => ReachSide::After,
        ReachSide::After => ReachSide::Before,
    }
}

fn side_index(side: ReachSide) -> usize {
    match side {
        ReachSide::Before => 0,
        ReachSide::After => 1,
    }
}

/// The profile of the road with the reach of point `k` on `side` set to `metres`.
fn with_reach(view: &road_line::HeightView, k: usize, side: ReachSide, metres: f64) -> Profile {
    let mut spots = view.spots.clone();
    spots[k].reach[side_index(side)] = metres;
    road_height::profile(&spots, view.base)
}

/// Whether the road is no steeper than the most allowed (with a margin) anywhere from `from` to
/// `to` metres along it.
fn gentle(profile: &Profile, length: f64, from: f64, to: f64) -> bool {
    let mut s = from.max(0.0);
    let end = to.min(length);
    while s <= end {
        if profile.slope(s).abs() > MOST_GRADE * GRADE_MARGIN {
            return false;
        }
        s += LOOK_STEP;
    }
    profile.slope(end).abs() <= MOST_GRADE * GRADE_MARGIN
}

/// The whole metres of reach, as millimetres.
fn whole_metres(metres: f64) -> i32 {
    (metres.round() * 1000.0) as i32
}

/// The shortest reach of bump `k` on `side`, longer than it has, that makes the climb on that side
/// gentle enough, in whole metres; none when it is gentle already or no reach does.
fn steep_reach(view: &road_line::HeightView, k: usize, side: ReachSide) -> Option<ReachFix> {
    let most = f64::from(*road_height::REACHES.end()) / 1000.0;
    // Only the side the reach is of is looked at: the bump's other side is a call of its own.
    let ok = |metres: f64| {
        let at = view.spots[k].way;
        let (from, to) = match side {
            ReachSide::Before => (at - metres, at),
            ReachSide::After => (at, at + metres),
        };
        gentle(&with_reach(view, k, side, metres), view.length, from, to)
    };
    let (mut low, mut high) = (reach_of(&view.spots, k, side), most);
    // A side that is gentle already needs nothing; one no reach mends is not offered.
    if ok(low) || !ok(high) {
        return None;
    }
    while high - low > BISECT_TO {
        let mid = (low + high) / 2.0;
        if ok(mid) {
            high = mid;
        } else {
            low = mid;
        }
    }
    let metres = high.ceil();
    ok(metres).then(|| ReachFix {
        point: k,
        side,
        mm: whole_metres(metres),
    })
}

/// The longest reach of bump `k` on `side`, shorter than it has, that makes the road level within
/// `zone` metres each side of `way`, in whole metres; none when no reach does.
fn uneven_reach(
    view: &road_line::HeightView,
    k: usize,
    side: ReachSide,
    way: f64,
    zone: f64,
) -> Option<ReachFix> {
    let least = f64::from(*road_height::REACHES.start()) / 1000.0;
    let ok = |metres: f64| {
        let profile = with_reach(view, k, side, metres);
        let here = profile.at(way);
        [-zone, zone]
            .iter()
            .all(|d| (profile.at(way + d) - here).abs() <= LEVEL * LEVEL_MARGIN)
    };
    let (mut low, mut high) = (least, reach_of(&view.spots, k, side));
    if !ok(low) {
        return None;
    }
    while high - low > BISECT_TO {
        let mid = (low + high) / 2.0;
        if ok(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    let metres = low.floor().max(least);
    ok(metres).then(|| ReachFix {
        point: k,
        side,
        mm: whole_metres(metres),
    })
}

/// Sets the reaches `fixes` tell on `line`.
pub fn apply_reach(line: &mut Line, fixes: &[ReachFix]) {
    for fix in fixes {
        line_tool::set_reach(line, &BTreeSet::from([fix.point]), fix.side, fix.mm);
    }
}

/// Lets go the fixed heights of `points` of `line`.
pub fn apply_level(line: &mut Line, points: &[usize]) {
    line_tool::set_height(line, &points.iter().copied().collect(), None);
}

/// A point that fixes a height, as the side-on strip shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub point: usize,
    /// The way along the road, in metres, and the height it fixes, in metres.
    pub way: f64,
    pub height: f64,
    pub bump: bool,
    /// A bump's reach before and after, in metres.
    pub reach: [f64; 2],
}

/// The road's height along it, side-on: the profile sampled from its start to its end, and the
/// points that fix a height.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    /// The road's length, in metres.
    pub length: f64,
    /// The way along and the height, in metres, `samples` of them from 0 to `length`.
    pub samples: Vec<(f64, f64)>,
    pub handles: Vec<Handle>,
    /// The points that fix no height, with the height the road works out for them.
    pub followers: Vec<Follower>,
}

/// A point that fixes no height: it follows the road's slope, at the height the profile gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follower {
    pub point: usize,
    /// The way along the road and the height there, in metres.
    pub way: f64,
    pub height: f64,
}

impl Strip {
    /// The lowest and the highest height the strip has to show, handles and bumps' tops included.
    pub fn range(&self) -> (f64, f64) {
        let all = self
            .samples
            .iter()
            .map(|s| s.1)
            .chain(self.handles.iter().map(|h| h.height))
            .chain(self.followers.iter().map(|f| f.height));
        let low = all.clone().fold(f64::INFINITY, f64::min);
        let high = all.fold(f64::NEG_INFINITY, f64::max);
        (low, high)
    }
}

/// The side-on strip of road line `line`, sampled `count` times (at least 2); none for a line that
/// has no road.
pub fn strip(line: &Line, count: usize) -> Option<Strip> {
    let view = road_line::height_view(line)?;
    let profile = road_height::profile(&view.spots, view.base);
    let count = count.max(2);
    let samples = (0..count)
        .map(|n| {
            let way = view.length * n as f64 / (count - 1) as f64;
            (way, profile.base_at(way))
        })
        .collect();
    let handles = view
        .spots
        .iter()
        .enumerate()
        .filter_map(|(point, s)| {
            Some(Handle {
                point,
                way: s.way,
                height: s.height?,
                bump: s.bump,
                reach: s.reach,
            })
        })
        .collect();
    let followers = view
        .spots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.height.is_none())
        .map(|(point, s)| Follower {
            point,
            way: s.way,
            height: profile.at(s.way),
        })
        .collect();
    Some(Strip {
        length: view.length,
        samples,
        handles,
        followers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::lines::{LinePoint, Spec};
    use crate::stage_edit::road_line::Road;

    /// A straight road 600 m long with a point every 100 m (z = 0, x along).
    fn line() -> Line {
        let mut line = Line::new(1, Spec::Road(Road::default()));
        line.points = (0..7).map(|n| LinePoint::new(n * 100_000, 0)).collect();
        line
    }

    fn bump(line: &mut Line, k: usize, metres: f64, reach: i32) {
        let p = &mut line.points[k];
        p.height = Some(line_tool::typed_millimetres(metres));
        p.bump = true;
        p.reach_before = Some(reach);
        p.reach_after = Some(reach);
    }

    fn place_of(line: &Line, way: f64, trouble: HeightTrouble) -> Where {
        let view = road_line::height_view(line).unwrap();
        let ways: Vec<f64> = view.spots.iter().map(|s| s.way).collect();
        Where::along(&ways, way, [way, 0.0]).with_height(trouble)
    }

    #[test]
    fn a_steep_bump_is_offered_a_longer_reach_that_mends_it() {
        let mut line = line();
        // 10 m above the flat ground (10 m) over a 10 m reach: the climb is about 150%.
        bump(&mut line, 3, 20.0, 10_000);
        let place = place_of(&line, 295.0, HeightTrouble::Steep { grade: 1500 });
        let offer = offer(&line, &place).unwrap();
        let fix = offer.reach[0];
        assert_eq!(fix.point, 3);
        // The after side is as steep: it is set too, to the same reach.
        assert_eq!(offer.reach.len(), 2);
        assert_eq!(offer.reach[1].side, ReachSide::After);
        assert_eq!(offer.reach[1].mm, fix.mm);
        assert_eq!(fix.mm % 1000, 0);
        // 1.5 * 10 m / 0.2 is 75 m at the least.
        assert!(fix.mm >= 75_000 && fix.mm < 80_000, "{}", fix.mm);
        // On the side it is of (the bump is at 300 m), the climb is gentle; five metres of reach
        // less would not have been enough.
        let steepest = |mm: i32| {
            let mut changed = line.clone();
            apply_reach(&mut changed, &[ReachFix { mm, ..fix }]);
            let view = road_line::height_view(&changed).unwrap();
            let profile = road_height::profile(&view.spots, view.base);
            let from = 300 - mm / 1000;
            (from..300)
                .map(|s| profile.slope(f64::from(s)).abs())
                .fold(0.0, f64::max)
        };
        assert!(steepest(fix.mm) <= MOST_GRADE);
        assert!(steepest(fix.mm - 5000) > MOST_GRADE);
    }

    #[test]
    fn leveling_lets_go_the_heights_that_reach_the_place() {
        let mut line = line();
        bump(&mut line, 3, 20.0, 10_000);
        bump(&mut line, 5, 13.0, 10_000);
        let place = place_of(&line, 295.0, HeightTrouble::Steep { grade: 1500 });
        let offer = offer(&line, &place).unwrap();
        assert_eq!(offer.level, [3]);
        let mut mended = line.clone();
        apply_level(&mut mended, &offer.level);
        assert_eq!(mended.points[3].height, None);
        assert_eq!(mended.points[5].height, line.points[5].height);
    }

    #[test]
    fn a_junction_on_a_bump_is_offered_a_shorter_reach() {
        let mut line = line();
        // A small bump (0.3 m) at point 3 whose long reach runs under a junction at 360 m.
        bump(&mut line, 3, 10.3, 100_000);
        let place = place_of(&line, 360.0, HeightTrouble::Uneven { zone_mm: 20_000 });
        let offer = offer(&line, &place).unwrap();
        assert_eq!(offer.reach.len(), 1);
        let fix = offer.reach[0];
        assert_eq!((fix.point, fix.side), (3, ReachSide::After));
        assert!(fix.mm < 100_000 && fix.mm >= 1000, "{}", fix.mm);
        let mut mended = line.clone();
        apply_reach(&mut mended, &[fix]);
        let view = road_line::height_view(&mended).unwrap();
        let profile = road_height::profile(&view.spots, view.base);
        let here = profile.at(360.0);
        for d in [-20.0, 20.0] {
            assert!((profile.at(360.0 + d) - here).abs() <= LEVEL);
        }
        assert_eq!(offer.level, [3]);
    }

    #[test]
    fn nothing_is_offered_where_no_height_is_fixed() {
        let line = line();
        let place = place_of(&line, 300.0, HeightTrouble::Steep { grade: 300 });
        assert_eq!(offer(&line, &place), None);
        let mut other = place;
        other.height = None;
        assert_eq!(offer(&line, &other), None);
    }

    #[test]
    fn the_strip_has_the_profile_and_the_points_that_fix_a_height() {
        let mut line = line();
        bump(&mut line, 3, 14.0, 30_000);
        let strip = strip(&line, 61).unwrap();
        assert_eq!(strip.samples.len(), 61);
        assert_eq!(strip.samples[0].0, 0.0);
        assert!((strip.samples[60].0 - strip.length).abs() < 1e-9);
        assert_eq!(strip.handles.len(), 1);
        assert_eq!(strip.handles[0].point, 3);
        assert!((strip.handles[0].height - 14.0).abs() < 1e-9);
        assert!(strip.handles[0].bump);
        let (low, high) = strip.range();
        assert!(low <= strip.samples[0].1 && high >= 14.0);
        // The other six points follow the road: each is on the profile.
        assert_eq!(strip.followers.len(), 6);
        assert!(strip.followers.iter().all(|f| f.point != 3));
        let profile = {
            let view = road_line::height_view(&line).unwrap();
            road_height::profile(&view.spots, view.base)
        };
        for f in &strip.followers {
            assert!((f.height - profile.at(f.way)).abs() < 1e-9);
        }
    }
}
