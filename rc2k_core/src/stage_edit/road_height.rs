//! The height a road line has along it, from the points that fix a height.
//!
//! A fixed height is one of two kinds. A **slope** point is a knot of the road's height curve: the
//! road runs smoothly through it from the previous knot to the next, and between two knots the
//! curve is level at every crest and dip and never overshoots (a monotone cubic). The main road's
//! ends are knots at the stage's flat height unless they fix one (the route starts and finishes
//! there); a secondary road's end that fixes none is not a knot: the road runs level to it from its
//! nearest knot, so a side road attached to a road at its height stays at that height until a
//! point of it fixes another (`Ends`). A **bump** point leaves that curve alone
//! and lifts (or sinks) it: the height it fixes eases back to the height the road would have
//! without any bump, over its reach before and after it, with the same level-at-the-crest easing,
//! so the road beyond the reach is as it was.
//!
//! Bump points next to each other along the line (no point that fixes nothing, or slopes, between
//! them) make one stretch: the road runs smoothly between them, whatever the distance, and eases
//! back at the stretch's ends (the first point's reach before, the last point's reach after). Where
//! the reach of one stretch runs into the next stretch's, the two do not ease back to the ground
//! between them: the road runs smoothly from the one to the other, and so is never higher than the
//! highest bump nor lower than the lowest (nor are bumps ever added up).

use super::road_line::Profile;
use std::ops::RangeInclusive;

/// A bump's reach, in millimetres, unless the point says otherwise.
pub const DEFAULT_REACH: i32 = 30_000;
/// The least and the most a bump's reach may be, in millimetres.
pub const REACHES: RangeInclusive<i32> = 1000..=1_000_000;

/// Two ways along the road this close are one place.
pub(super) const SAME_PLACE: f64 = 1.0e-6;

/// What the road line has at one of its points, for the height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The way along the road, in metres.
    pub way: f64,
    /// The height the point fixes, in metres.
    pub height: Option<f64>,
    /// Whether the fixed height is a bump (else a slope).
    pub bump: bool,
    /// The bump's reach before and after the point, in metres.
    pub reach: [f64; 2],
}

/// What a road's ends that fix no height are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// Knots at the stage's flat height (the main road).
    Flat,
    /// No knots: the road runs level to them from its nearest knot (a secondary road).
    Level,
}

impl Ends {
    /// The ends of a road that is the main one or not.
    pub fn of(main: bool) -> Self {
        if main { Ends::Flat } else { Ends::Level }
    }
}

/// The road's height along it: `spots` are its points in order (the first and the last are the
/// line's ends), `base` is the stage's flat height, `ends` what its ends that fix no height are. A
/// road with no height fixed is flat at `base`.
pub(super) fn profile(spots: &[Spot], base: f64, ends: Ends) -> Profile {
    let Some(last) = spots.len().checked_sub(1) else {
        return Profile::new(vec![(0.0, base)]);
    };
    if spots.iter().all(|s| s.height.is_none()) {
        return Profile::new(vec![(0.0, base)]);
    }
    // The curve the slope points and the ends make.
    let mut knots: Vec<(f64, f64)> = Vec::new();
    for (n, s) in spots.iter().enumerate() {
        let height = match s.height {
            Some(h) if !s.bump => h,
            _ if (n == 0 || n == last) && ends == Ends::Flat => base,
            _ => continue,
        };
        match knots.last_mut() {
            Some(k) if s.way - k.0 < SAME_PLACE => k.1 = height,
            _ => knots.push((s.way, height)),
        }
    }
    if knots.is_empty() {
        // Only bumps: they lift the flat ground.
        knots.push((spots[0].way, base));
    }
    let curve = Profile::new(knots);
    let stretches = stretches(spots, &curve);
    if stretches.is_empty() {
        return curve;
    }
    // How much the bumps lift the curve: a profile of its own, level outside the stretches.
    let lift = Profile::new(lift_knots(&stretches, [spots[0].way, spots[last].way]));
    // Both are cubic between the knots of either, so their sum is one with the sum of the heights
    // and slopes at those knots.
    let mut ways: Vec<f64> = curve.knots.iter().chain(&lift.knots).map(|k| k.0).collect();
    ways.sort_by(f64::total_cmp);
    ways.dedup_by(|b, a| *b - *a < SAME_PLACE);
    let knots = ways
        .iter()
        .map(|&w| (w, curve.base_at(w) + lift.base_at(w)))
        .collect();
    let slopes = ways
        .iter()
        .map(|&w| curve.base_slope(w) + lift.base_slope(w))
        .collect();
    Profile::with_slopes(knots, slopes)
}

/// A run of bump points next to each other: the points as (way, lift over the curve), and the way
/// the lift has eased back to nothing before the first and after the last.
struct Stretch {
    points: Vec<(f64, f64)>,
    reach: [f64; 2],
}

/// The stretches of bump points of `spots`, with the lift each point makes over `curve`.
fn stretches(spots: &[Spot], curve: &Profile) -> Vec<Stretch> {
    let mut out: Vec<Stretch> = Vec::new();
    let mut open = false;
    for s in spots {
        let Some(height) = s.height.filter(|_| s.bump) else {
            open = false;
            continue;
        };
        let point = (s.way, height - curve.base_at(s.way));
        match out.last_mut() {
            Some(stretch) if open => {
                stretch.reach[1] = s.reach[1];
                match stretch.points.last_mut() {
                    Some(p) if s.way - p.0 < SAME_PLACE => *p = point,
                    _ => stretch.points.push(point),
                }
            }
            _ => out.push(Stretch {
                points: vec![point],
                reach: s.reach,
            }),
        }
        open = true;
    }
    out
}

/// The knots of the lift: each stretch's points, with a knot of no lift where its reach ends on each
/// side, kept within the line's ends `span`; except between two stretches whose reaches run into
/// each other, where there are none.
fn lift_knots(stretches: &[Stretch], span: [f64; 2]) -> Vec<(f64, f64)> {
    let eased = |s: &Stretch| {
        let first = s.points[0].0;
        let last = s.points[s.points.len() - 1].0;
        [
            (first - s.reach[0]).max(span[0]).min(first),
            (last + s.reach[1]).min(span[1]).max(last),
        ]
    };
    let ends: Vec<[f64; 2]> = stretches.iter().map(eased).collect();
    let mut knots = Vec::new();
    for (n, s) in stretches.iter().enumerate() {
        let (first, last) = (s.points[0].0, s.points[s.points.len() - 1].0);
        let meets_before = n > 0 && ends[n - 1][1] > ends[n][0];
        let meets_after = n + 1 < stretches.len() && ends[n][1] > ends[n + 1][0];
        // Where the reach is none (the line's end) the point itself is the end.
        // (Reaches that touch exactly share the one knot of no lift between them.)
        let twin = knots
            .last()
            .is_some_and(|k: &(f64, f64)| ends[n][0] - k.0 < SAME_PLACE);
        if !meets_before && !twin && first - ends[n][0] >= SAME_PLACE {
            knots.push((ends[n][0], 0.0));
        }
        knots.extend(&s.points);
        if !meets_after && ends[n][1] - last >= SAME_PLACE {
            knots.push((ends[n][1], 0.0));
        }
    }
    knots
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: f64 = 10.0;

    /// A road 1000 m long with a point every 100 m (11 points); `fix` gives the heights.
    fn spots(fix: &[(usize, f64, bool)]) -> Vec<Spot> {
        (0..11)
            .map(|n| {
                let found = fix.iter().find(|f| f.0 == n);
                Spot {
                    way: n as f64 * 100.0,
                    height: found.map(|f| f.1),
                    bump: found.is_some_and(|f| f.2),
                    reach: [30.0, 30.0],
                }
            })
            .collect()
    }

    fn at(spots: &[Spot], way: f64) -> f64 {
        profile(spots, BASE, Ends::Flat).at(way)
    }

    #[test]
    fn reaches_that_touch_exactly_share_one_knot() {
        let stretches = [
            Stretch {
                points: vec![(100.0, 2.0)],
                reach: [50.0, 100.0],
            },
            Stretch {
                points: vec![(300.0, 3.0)],
                reach: [100.0, 50.0],
            },
        ];
        let knots = lift_knots(&stretches, [0.0, 1000.0]);
        let ways: Vec<f64> = knots.iter().map(|k| k.0).collect();
        assert_eq!(ways, [50.0, 100.0, 200.0, 300.0, 350.0]);
        assert!(ways.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn a_road_with_no_height_is_flat() {
        let p = profile(&spots(&[]), BASE, Ends::Flat);
        assert_eq!(p.at(0.0), BASE);
        assert_eq!(p.at(512.0), BASE);
    }

    #[test]
    fn a_secondary_roads_end_with_no_height_is_level_with_the_road_not_at_the_flat_ground() {
        // A side road whose first point is at a road 40 m up: level at 40 m to its far end.
        let side = spots(&[(0, 40.0, false)]);
        let level = profile(&side, BASE, Ends::Level);
        for way in [0.0, 300.0, 1000.0] {
            assert!((level.at(way) - 40.0).abs() < 1e-9, "{way}");
        }
        // The main road's ends are at the flat ground.
        assert!((profile(&side, BASE, Ends::Flat).at(1000.0) - BASE).abs() < 1e-9);
        // A height fixed on the way: the side road climbs to it and runs level beyond.
        let climbing = profile(
            &spots(&[(0, 40.0, false), (5, 50.0, false)]),
            BASE,
            Ends::Level,
        );
        assert!((climbing.at(500.0) - 50.0).abs() < 1e-9);
        assert!((climbing.at(1000.0) - 50.0).abs() < 1e-9);
        // Bumps alone lift the flat ground, as on the main road.
        let bump = spots(&[(5, 12.0, true)]);
        for way in [0.0, 500.0, 1000.0] {
            let (flat, level) = (
                profile(&bump, BASE, Ends::Flat).at(way),
                profile(&bump, BASE, Ends::Level).at(way),
            );
            assert!((flat - level).abs() < 1e-9, "{way}: {flat} {level}");
        }
    }

    #[test]
    fn one_bump_leaves_the_road_beyond_its_reach_at_the_ground() {
        let s = spots(&[(5, 12.0, true)]);
        assert!((at(&s, 500.0) - 12.0).abs() < 1e-9);
        for way in [0.0, 100.0, 300.0, 469.0, 470.0, 530.0, 531.0, 800.0, 1000.0] {
            assert!((at(&s, way) - BASE).abs() < 1e-9, "{way}");
        }
        // It eases: between, always between the ground and the top, level at the top.
        for k in 0..=30 {
            let h = at(&s, 470.0 + f64::from(k));
            assert!((BASE - 1e-9..=12.0 + 1e-9).contains(&h), "{k}: {h}");
        }
        assert!((at(&s, 499.9) - 12.0).abs() < 1e-4);
        assert!((at(&s, 485.0) - 11.0).abs() < 1e-9);
        assert!(at(&s, 499.0) <= 12.0 + 1e-12);
    }

    #[test]
    fn a_bump_has_its_own_reach_each_side_and_can_be_a_dip() {
        let mut s = spots(&[(5, 7.0, true)]);
        s[5].reach = [10.0, 50.0];
        assert!((at(&s, 489.0) - BASE).abs() < 1e-9);
        assert!(at(&s, 495.0) < BASE);
        assert!(at(&s, 540.0) < BASE);
        assert!((at(&s, 551.0) - BASE).abs() < 1e-9);
        assert!((at(&s, 500.0) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn slope_points_are_the_old_curve() {
        let fix = [(1, 10.0), (3, 25.0), (5, 17.0), (7, 22.0)];
        let slope = profile(&spots(&fix.map(|f| (f.0, f.1, false))), BASE, Ends::Flat);
        let old = Profile::new(vec![
            (0.0, BASE),
            (100.0, 10.0),
            (300.0, 25.0),
            (500.0, 17.0),
            (700.0, 22.0),
            (1000.0, BASE),
        ]);
        for way in (0..=1000).step_by(7) {
            let way = f64::from(way);
            assert_eq!(slope.at(way), old.at(way), "{way}");
        }
        assert!(!slope.eased);
    }

    #[test]
    fn a_point_that_slopes_lifts_the_whole_road_a_bump_does_not() {
        let slope = spots(&[(5, 12.0, false)]);
        assert!(at(&slope, 100.0) > BASE + 0.1);
        let bump = spots(&[(5, 12.0, true)]);
        assert_eq!(at(&bump, 100.0), BASE);
    }

    #[test]
    fn a_bump_lifts_a_sloped_road_and_eases_back_onto_it() {
        // The road climbs from 10 m to 20 m at point 8; a bump of 2 m over it.
        let mut with = spots(&[(8, 20.0, false)]);
        let without = with.clone();
        with[4].height = Some(profile(&without, BASE, Ends::Flat).at(400.0) + 2.0);
        with[4].bump = true;
        assert!((at(&with, 400.0) - (at(&without, 400.0) + 2.0)).abs() < 1e-9);
        for way in [0.0, 200.0, 360.0, 440.0, 700.0, 1000.0] {
            assert!((at(&with, way) - at(&without, way)).abs() < 1e-9, "{way}");
        }
    }

    #[test]
    fn points_lifted_together_are_flat_on_top_with_eased_ends() {
        let s = spots(&[
            (2, 13.0, true),
            (3, 13.0, true),
            (4, 13.0, true),
            (5, 13.0, true),
        ]);
        for way in (200..=500).step_by(5) {
            assert!((at(&s, f64::from(way)) - 13.0).abs() < 1e-9, "{way}");
        }
        assert!((at(&s, 170.0) - BASE).abs() < 1e-9);
        assert!((at(&s, 530.0) - BASE).abs() < 1e-9);
        let mid = at(&s, 185.0);
        assert!(mid > BASE + 0.5 && mid < 13.0 - 0.5, "{mid}");
        assert!((at(&s, 515.0) - mid).abs() < 1e-9);
    }

    #[test]
    fn a_stretch_with_different_heights_slopes_between_its_points() {
        let s = spots(&[(4, 12.0, true), (5, 14.0, true)]);
        for k in 0..=100 {
            let h = at(&s, 400.0 + f64::from(k));
            assert!((12.0 - 1e-9..=14.0 + 1e-9).contains(&h), "{k}: {h}");
        }
    }

    #[test]
    fn a_stretch_is_broken_by_a_point_that_fixes_nothing_or_slopes() {
        // Points 4 and 6 are two bumps (point 5 between fixes nothing), 200 m apart.
        let s = spots(&[(4, 12.0, true), (6, 12.0, true)]);
        assert!((at(&s, 500.0) - BASE).abs() < 1e-9);
    }

    #[test]
    fn bumps_whose_reaches_meet_never_overshoot() {
        let mut s = spots(&[(4, 13.0, true), (6, 12.0, true)]);
        for p in &mut s {
            p.reach = [150.0, 150.0];
        }
        for k in 0..=1000 {
            let h = at(&s, f64::from(k));
            assert!((BASE - 1e-9..=13.0 + 1e-9).contains(&h), "{k}: {h}");
        }
        assert!((at(&s, 400.0) - 13.0).abs() < 1e-9);
        assert!((at(&s, 600.0) - 12.0).abs() < 1e-9);
        // Between them it never falls back to the ground.
        for k in 400..=600 {
            assert!(at(&s, f64::from(k)) >= 12.0 - 1e-9, "{k}");
        }
        // A bump and a dip close together stay between the two.
        let mut s = spots(&[(4, 13.0, true), (6, 8.0, true)]);
        for p in &mut s {
            p.reach = [150.0, 150.0];
        }
        for k in 0..=1000 {
            let h = at(&s, f64::from(k));
            assert!((8.0 - 1e-9..=13.0 + 1e-9).contains(&h), "{k}: {h}");
        }
    }

    #[test]
    fn a_bump_at_an_end_of_the_line_stays_within_it() {
        let s = spots(&[(0, 12.0, true)]);
        assert!((at(&s, 0.0) - 12.0).abs() < 1e-9);
        assert!((at(&s, 30.0) - BASE).abs() < 1e-9);
        let s = spots(&[(10, 6.0, true)]);
        assert!((at(&s, 1000.0) - 6.0).abs() < 1e-9);
        assert!((at(&s, 969.0) - BASE).abs() < 1e-9);
    }
}
