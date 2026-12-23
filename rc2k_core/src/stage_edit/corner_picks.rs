//! The corners picked in the editor's corner mode: a place is picked once, whoever picks it (a click
//! on a face, a box, a mod's selection). The picks are points of the course in the order they were
//! picked, each with the face it was picked through; two points within `SAME_PLACE` of one another
//! are one place, however many faces use them or whether the course keeps them as one point or as
//! several. Points a few millimetres apart are places of their own (a crack between two faces is
//! two corners to merge).

use super::image::{Point, UNIT, distance_squared};
use super::selection::Combine;
use super::weld::Corner;
use std::collections::HashMap;

/// How near, in the course's fixed point, two points must be to be one place: a millimetre.
pub const SAME_PLACE: i32 = UNIT / 1000;

/// Whether two points stand at one place.
fn same_place(a: Point, b: Point) -> bool {
    distance_squared(a, b) <= i128::from(SAME_PLACE).pow(2)
}

/// Where `corner` stands (a point the course does not have stands nowhere).
fn at(points: &[Point], corner: &Corner) -> Option<Point> {
    points.get(corner.point as usize).copied()
}

/// Whether `picks` hold a corner at the place `place`.
pub fn holds(points: &[Point], picks: &[Corner], place: Point) -> bool {
    picks
        .iter()
        .filter_map(|c| at(points, c))
        .any(|p| same_place(p, place))
}

/// `found` added to `picks`, those standing at a place not picked yet and only the first of those
/// standing at one place. Returns how many were added.
pub fn add_new(points: &[Point], picks: &mut Vec<Corner>, found: &[Corner]) -> usize {
    let before = picks.len();
    for corner in found {
        if let Some(place) = at(points, corner)
            && !holds(points, picks, place)
        {
            picks.push(*corner);
        }
    }
    picks.len() - before
}

/// The picks that remain after an edit: those whose point is still in the course and is used
/// (`in_use`), each place once (an edit that merged corners leaves one pick at the merged place).
pub fn kept_after_edit(
    points: &[Point],
    picks: &[Corner],
    in_use: impl Fn(u32) -> bool,
) -> Vec<Corner> {
    let living: Vec<Corner> = picks
        .iter()
        .filter(|c| (c.point as usize) < points.len() && in_use(c.point))
        .copied()
        .collect();
    let mut kept = Vec::new();
    add_new(points, &mut kept, &living);
    kept
}

/// The picks that stand at a place of `found` taken away. Returns how many went.
pub fn take_away(points: &[Point], picks: &mut Vec<Corner>, found: &[Corner]) -> usize {
    let places: Vec<Point> = found.iter().filter_map(|c| at(points, c)).collect();
    let before = picks.len();
    picks.retain(|c| {
        at(points, c).is_none_or(|p| !places.iter().any(|&place| same_place(p, place)))
    });
    before - picks.len()
}

/// What a box that took the corners `found` does to `picks`: replaces them, adds to them (the places
/// not picked yet) or takes the places it covers away. Returns how many places the box changed.
pub fn apply_box(
    points: &[Point],
    picks: &mut Vec<Corner>,
    found: &[Corner],
    combine: Combine,
) -> usize {
    match combine {
        Combine::Replace => {
            picks.clear();
            add_new(points, picks, found)
        }
        Combine::Add => add_new(points, picks, found),
        Combine::Subtract => take_away(points, picks, found),
    }
}

/// For each of `targets`, the numbers of the points of `points` standing at it (within `reach`), in
/// the order of the points.
pub fn standing_at(points: &[Point], targets: &[Point], reach: i32) -> Vec<Vec<u32>> {
    let reach = reach.max(1);
    let cell = |p: Point| p.map(|v| v.div_euclid(reach));
    // Each cell a target can have points in (its own and its neighbours') names the target.
    let mut near: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (n, &t) in targets.iter().enumerate() {
        let c = cell(t);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let key = [
                        c[0].saturating_add(dx),
                        c[1].saturating_add(dy),
                        c[2].saturating_add(dz),
                    ];
                    near.entry(key).or_default().push(n);
                }
            }
        }
    }
    let limit = i128::from(reach).pow(2);
    let mut found: Vec<Vec<u32>> = vec![Vec::new(); targets.len()];
    for (number, &p) in points.iter().enumerate() {
        let Some(list) = near.get(&cell(p)) else {
            continue;
        };
        for &n in list {
            if distance_squared(p, targets[n]) <= limit && !found[n].contains(&(number as u32)) {
                found[n].push(number as u32);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(face: u32, point: u32) -> Corner {
        Corner { face, point }
    }

    /// Points 0 and 1 a hundredth of a millimetre apart (one place), 2 a metre away, 3 where 2 is,
    /// 4 a centimetre from 0 (a place of its own).
    fn points() -> Vec<Point> {
        vec![
            [0, 0, 0],
            [10, 0, 0],
            [UNIT, 0, 0],
            [UNIT, 0, 0],
            [UNIT / 100, 0, 0],
        ]
    }

    #[test]
    fn places_at_opposite_ends_of_the_course_are_two() {
        let end = i32::MAX;
        let points = [[-end, 0, -end], [end, 0, end]];
        let mut picks = Vec::new();
        assert_eq!(
            add_new(&points, &mut picks, &[corner(1, 0), corner(2, 1)]),
            2
        );
        assert_eq!(
            standing_at(&points, &points, SAME_PLACE),
            [vec![0], vec![1]]
        );
    }

    #[test]
    fn picks_kept_after_an_edit_are_those_still_used_and_each_place_once() {
        let points = points();
        let picks = [
            corner(1, 0),
            corner(2, 1),
            corner(3, 2),
            corner(4, 3),
            corner(5, 9),
        ];
        // Point 3 is no longer used by a face; point 9 is gone; 0 and 1 stand at one place.
        let kept = kept_after_edit(&points, &picks, |p| p != 3);
        assert_eq!(kept, vec![corner(1, 0), corner(3, 2)]);
        assert!(kept_after_edit(&points, &[], |_| true).is_empty());
    }

    #[test]
    fn a_place_is_picked_once_however_many_points_stand_there() {
        let points = points();
        let mut picks = Vec::new();
        let found = [
            corner(10, 0),
            corner(11, 1),
            corner(12, 2),
            corner(13, 3),
            corner(14, 4),
        ];
        assert_eq!(add_new(&points, &mut picks, &found), 3);
        // The point a centimetre off is its own place.
        assert_eq!(picks, vec![corner(10, 0), corner(12, 2), corner(14, 4)]);
    }

    #[test]
    fn a_box_adds_only_places_not_picked_yet() {
        let points = points();
        let mut picks = vec![corner(10, 1)];
        // The box takes the picked place again (by another of its points) and the one a metre away.
        let n = apply_box(
            &points,
            &mut picks,
            &[corner(11, 0), corner(12, 2)],
            Combine::Add,
        );
        assert_eq!(n, 1);
        assert_eq!(picks, vec![corner(10, 1), corner(12, 2)]);
    }

    #[test]
    fn a_plain_box_starts_the_picks_again_and_a_ctrl_box_takes_places_away() {
        let points = points();
        let mut picks = vec![corner(10, 0), corner(12, 2)];
        apply_box(&points, &mut picks, &[corner(11, 1)], Combine::Replace);
        assert_eq!(picks, vec![corner(11, 1)]);
        let mut picks = vec![corner(10, 0), corner(12, 2)];
        // Point 3 stands where point 2 does: that place goes.
        let gone = apply_box(&points, &mut picks, &[corner(13, 3)], Combine::Subtract);
        assert_eq!((gone, picks), (1, vec![corner(10, 0)]));
    }

    #[test]
    fn a_point_the_course_does_not_have_is_never_picked() {
        let points = points();
        let mut picks = Vec::new();
        assert_eq!(add_new(&points, &mut picks, &[corner(1, 99)]), 0);
        assert!(!holds(&points, &[corner(1, 99)], [0, 0, 0]));
    }

    #[test]
    fn the_points_standing_at_each_place_are_found_in_point_order() {
        let points = points();
        let found = standing_at(
            &points,
            &[[0, 0, 0], [UNIT, 0, 0], [5 * UNIT, 0, 0]],
            SAME_PLACE,
        );
        assert_eq!(found, vec![vec![0, 1], vec![2, 3], vec![]]);
        // A place on a cell's edge finds the points of the next cell too.
        let edge = [SAME_PLACE - 1, 0, 0];
        let near = vec![[SAME_PLACE + 1, 0, 0]];
        assert_eq!(standing_at(&near, &[edge], SAME_PLACE), vec![vec![0]]);
    }
}
