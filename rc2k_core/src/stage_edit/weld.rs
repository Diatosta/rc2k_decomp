//! Merging corners of the stage into one place (the editor's "join"): two or more corners picked in
//! turn, and where the merged corner goes: at the first picked, at the last picked or at the middle.
//!
//! The merge is a move of points: every corner goes to the merged place, and the faces that use any
//! one follow (a face names its points, so a moved point moves every face that uses it), which
//! leaves the faces meeting exactly there. Upright faces whose end edges the corners are on
//! (a wall's end is a vertical edge) are merged along the whole edge: tops together, feet together.

use super::EditError;
use super::image::{CourseImage, Point, is_drawn};
use super::selection::{COINCIDENT, coincident};
use rc2k_program::pairing;
use std::collections::HashSet;

/// How far apart, in the course's fixed point, the two ends of an upright edge may be across (x and z).
const UPRIGHT: i32 = 1 << 8;

/// Where the merged corner goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// At the first corner picked.
    First,
    /// At the last corner picked.
    Last,
    /// At the middle of the corners (halfway, for two).
    Middle,
}

impl Place {
    /// The three, in the order the menu lists them.
    pub const ALL: [Place; 3] = [Place::First, Place::Last, Place::Middle];

    /// The menu's words for it.
    pub fn name(self) -> &'static str {
        match self {
            Place::First => "At first",
            Place::Last => "At last",
            Place::Middle => "At middle",
        }
    }
}

/// What a merge menu merges: the corners picked, the corners of two rows in pairs, or the shorter
/// edges of a strip of faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeKind {
    Corners,
    Pairs,
    Collapse,
}

impl MergeKind {
    /// The menu's words for the three places (`Place::ALL`), for this kind.
    pub fn names(self) -> [&'static str; 3] {
        match self {
            MergeKind::Corners => [
                Place::First.name(),
                Place::Last.name(),
                Place::Middle.name(),
            ],
            MergeKind::Pairs => [
                "Onto the row picked first",
                "Onto the row picked second",
                "To the middle",
            ],
            MergeKind::Collapse => ["Onto the top", "Onto the bottom", "To the middle"],
        }
    }
}

/// A corner picked: the face under the mouse and its corner (a point of the course) nearest to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub face: u32,
    pub point: u32,
}

/// The place the merged corner has, from the places of the points merged (in the order picked).
/// Halfway is rounded toward the first (sums past the numbers of a point fit an i64).
pub fn merged_place(places: &[Point], at: Place) -> Point {
    let (Some(&first), Some(&last)) = (places.first(), places.last()) else {
        return [0; 3];
    };
    match at {
        Place::First => first,
        Place::Last => last,
        Place::Middle => std::array::from_fn(|k| {
            let spread: i64 = places
                .iter()
                .map(|p| i64::from(p[k]) - i64::from(first[k]))
                .sum();
            (i64::from(first[k]) + spread / places.len() as i64) as i32
        }),
    }
}

/// The other end of the upright edge of `face` that `point` is an end of: a corner of the face over or
/// under it (the same place across, another height).
fn upright_partner(image: &CourseImage, face: u32, point: u32) -> Option<u32> {
    let bytes = image.faces.get(face as usize)?;
    let here = *image.points.get(point as usize)?;
    image
        .face_points(bytes)
        .into_iter()
        .filter(|&p| p != point)
        .find(|&p| {
            let there = image.points[p as usize];
            (there[0] - here[0]).abs() <= UPRIGHT
                && (there[2] - here[2]).abs() <= UPRIGHT
                && there[1] != here[1]
        })
}

/// The points to move, and where to, to merge the `picks` as `at` says (the order is the order
/// picked). Refused: fewer than two different corners, a corner that is not in the course.
pub fn merge_places(
    image: &CourseImage,
    picks: &[Corner],
    at: Place,
) -> Result<Vec<(u32, Point)>, EditError> {
    let place = |point: u32| {
        image
            .points
            .get(point as usize)
            .copied()
            .ok_or_else(|| EditError::new(format!("point {point} is not in the course")))
    };
    let mut points: Vec<u32> = Vec::new();
    for pick in picks {
        place(pick.point)?;
        if !points.contains(&pick.point) {
            points.push(pick.point);
        }
    }
    if points.len() < 2 {
        return Err(EditError::new(if picks.len() < 2 {
            "a merge needs two corners"
        } else {
            "the corners are the same point"
        }));
    }
    // Corners exactly at one place have nothing to merge; corners a little apart (a centimetre,
    // which the eye still sees) merge.
    let first = place(points[0])?;
    if points[1..]
        .iter()
        .map(|&p| place(p))
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .all(|&p| p == first)
    {
        return Err(EditError::new("the corners are at one place already"));
    }
    let mut groups = vec![points];
    // Upright faces at their end edges: tops together, feet together, whichever corners were picked.
    let partners: Vec<Option<u32>> = picks
        .iter()
        .map(|pick| upright_partner(image, pick.face, pick.point))
        .collect();
    if partners.iter().all(Option::is_some) {
        let height = |p: u32| image.points[p as usize][1];
        let (mut feet, mut tops) = (Vec::new(), Vec::new());
        for (pick, other) in picks.iter().zip(partners.into_iter().flatten()) {
            let (foot, top) = if height(pick.point) < height(other) {
                (pick.point, other)
            } else {
                (other, pick.point)
            };
            for (group, point) in [(&mut feet, foot), (&mut tops, top)] {
                if !group.contains(&point) {
                    group.push(point);
                }
            }
        }
        groups = vec![feet, tops];
    }
    let mut moves: Vec<(u32, Point)> = Vec::new();
    let mut moved = HashSet::new();
    for group in groups {
        if group.len() < 2 {
            continue;
        }
        let places = group
            .iter()
            .map(|&p| place(p))
            .collect::<Result<Vec<_>, _>>()?;
        let merged = merged_place(&places, at);
        for point in group {
            if moved.insert(point) {
                moves.push((point, merged));
            }
        }
    }
    Ok(moves)
}

/// What merging places in pairs or collapsing a strip does: the points that move and where to,
/// the faces left with no area (to take away), and the pairs of places that meet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collapse {
    pub moves: Vec<(u32, Point)>,
    pub remove: Vec<u32>,
    pub rungs: Vec<[Point; 2]>,
}

/// The corners picked paired along two rows (`pairing::pair_rows`): each pair of places is a place
/// of the row picked first and its partner of the other row, listed along the rows.
pub fn pair_picks(image: &CourseImage, picks: &[Corner]) -> Result<Vec<[Point; 2]>, EditError> {
    let places = picks
        .iter()
        .map(|pick| {
            image
                .points
                .get(pick.point as usize)
                .copied()
                .ok_or_else(|| EditError::new(format!("point {} is not in the course", pick.point)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let pairs = pairing::pair_rows(&places).map_err(EditError::new)?;
    Ok(pairs
        .into_iter()
        .map(|(a, b)| [places[a], places[b]])
        .collect())
}

/// The rungs of the strip of `faces` (`pairing::strip_rungs`): each a place and the place across,
/// the higher one first.
pub fn strip_places(image: &CourseImage, faces: &[u32]) -> Result<Vec<[Point; 2]>, EditError> {
    let corners = faces
        .iter()
        .map(|&face| {
            let bytes = image
                .faces
                .get(face as usize)
                .filter(|bytes| is_drawn(bytes))
                .ok_or_else(|| EditError::new(format!("face {face} is not a drawn face")))?;
            Ok(image
                .face_points(bytes)
                .into_iter()
                .map(|p| image.points[p as usize])
                .collect())
        })
        .collect::<Result<Vec<Vec<Point>>, EditError>>()?;
    pairing::strip_rungs(&corners).map_err(EditError::new)
}

/// The points to move, the faces to take away and the rungs, to merge each pair of places of
/// `rungs` as `at` says (the first place, the second, or the middle). Every point at either place
/// goes to the merged one; the faces that have no area after it (and had before) are to be taken
/// away, `gone` saying which faces are not there to count.
pub fn merge_rungs(
    image: &CourseImage,
    rungs: &[[Point; 2]],
    at: Place,
    gone: impl Fn(u32) -> bool,
) -> Result<Collapse, EditError> {
    let mut plan = Collapse::default();
    let mut by_place: Vec<(Point, Point)> = Vec::new();
    let mut moved = HashSet::new();
    for rung in rungs {
        let to = merged_place(rung, at);
        for place in rung {
            by_place.push((*place, to));
            for point in coincident(&image.points, *place, COINCIDENT) {
                if moved.insert(point) {
                    plan.moves.push((point, to));
                }
            }
        }
        plan.rungs.push(*rung);
    }
    if plan
        .moves
        .iter()
        .all(|&(p, to)| image.points[p as usize] == to)
    {
        return Err(EditError::new("the places are at one place already"));
    }
    let moved_points: Vec<u32> = plan.moves.iter().map(|m| m.0).collect();
    for (n, bytes) in image.faces.iter().enumerate() {
        let n = n as u32;
        if !is_drawn(bytes) || gone(n) {
            continue;
        }
        let used = image.face_points(bytes);
        if !used.iter().any(|p| moved_points.contains(p)) {
            continue;
        }
        let before: Vec<Point> = used.iter().map(|&p| image.points[p as usize]).collect();
        let after = pairing::moved(&before, &by_place);
        if !pairing::flat(&before) && pairing::flat(&after) {
            plan.remove.push(n);
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::super::image::{FACE, HEADER, UNIT, set_dword_for_tests};
    use super::*;

    fn quad(image: &mut CourseImage, corners: [u32; 4]) -> u32 {
        let mut face = [0u8; FACE];
        face[1] = 3;
        for (k, p) in corners.into_iter().enumerate() {
            set_dword_for_tests(&mut face, 4 + 4 * k, p);
        }
        image.faces.push(face);
        image.faces.len() as u32 - 1
    }

    fn at(x: i32, y: i32, z: i32) -> Point {
        [x * UNIT, y * UNIT, z * UNIT]
    }

    /// Two ground quads side by side that do not meet, and two upright quads (walls) end to end.
    fn course() -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        // 0 .. 3: a wall along x from 0 to 10, foot at y 0, top at 4 (points: foot 0, top 1 at x 0;
        // foot 2, top 3 at x 10).
        image
            .points
            .extend([at(0, 0, 0), at(0, 4, 0), at(10, 0, 0), at(10, 4, 0)]);
        // 4 .. 7: another wall from x 12 to 20 (foot 4, top 5 at x 12; foot 6, top 7 at x 20).
        image
            .points
            .extend([at(12, 1, 0), at(12, 5, 0), at(20, 1, 0), at(20, 5, 0)]);
        quad(&mut image, [0, 1, 2, 3]);
        quad(&mut image, [4, 5, 6, 7]);
        image
    }

    #[test]
    fn the_merged_place_is_one_of_the_two_or_between() {
        let (a, b) = (at(0, 0, 0), at(10, 4, -6));
        assert_eq!(merged_place(&[a, b], Place::First), a);
        assert_eq!(merged_place(&[a, b], Place::Last), b);
        assert_eq!(merged_place(&[a, b], Place::Middle), at(5, 2, -3));
    }

    #[test]
    fn more_places_have_the_first_the_last_and_the_centre() {
        let (a, b, c) = (at(0, 0, 0), at(6, 3, 0), at(0, 0, 9));
        assert_eq!(merged_place(&[a, b, c], Place::First), a);
        assert_eq!(merged_place(&[a, b, c], Place::Last), c);
        assert_eq!(merged_place(&[a, b, c], Place::Middle), at(2, 1, 3));
    }

    /// Two faces lying on one another between the same two places, a corner of one kept a
    /// centimetre and a half from the other's (the owner's fence at Clocaenog): the two corners
    /// merge, and the faces' points left at either place go with them.
    #[test]
    fn corners_a_centimetre_apart_merge_and_corners_at_one_place_are_refused() {
        use super::super::selection::with_coincident;
        let mut image = course();
        let off = UNIT / 100;
        // 8, 9: the two places; 10: the second face's corner a little off the first place; 11: its
        // own point at the second place.
        image.points.extend([
            at(0, 0, 5),
            at(0, 1, 13),
            [0, -off, 5 * UNIT - off],
            at(0, 1, 13),
        ]);
        let a = quad(&mut image, [8, 9, 8, 9]);
        let b = quad(&mut image, [8, 9, 10, 11]);
        let picks = [Corner { face: a, point: 8 }, Corner { face: b, point: 10 }];
        let moves = merge_places(&image, &picks, Place::First).unwrap();
        let moves = with_coincident(&image.points, moves);
        for (point, to) in &moves {
            image.points[*point as usize] = *to;
        }
        assert_eq!(image.points[10], image.points[8]);
        // Picked again, the corners are at one place: nothing to merge, said.
        let again = merge_places(&image, &picks, Place::First).unwrap_err();
        assert!(again.to_string().contains("one place already"), "{again}");
    }

    #[test]
    fn three_flat_corners_go_to_one_place() {
        let mut image = course();
        image
            .points
            .extend([at(0, 0, 5), at(3, 0, 5), at(3, 0, 8), at(0, 0, 8)]);
        let f = quad(&mut image, [8, 9, 11, 10]);
        let picks = [8, 9, 10].map(|point| Corner { face: f, point });
        let moves = merge_places(&image, &picks, Place::Last).unwrap();
        assert_eq!(
            moves,
            vec![(8, at(3, 0, 8)), (9, at(3, 0, 8)), (10, at(3, 0, 8))]
        );
    }

    #[test]
    fn two_corners_of_flat_faces_go_to_the_place_chosen() {
        let mut image = course();
        // Ground faces: points 8 .. 11 flat at one height, so no corner has an upright partner.
        image
            .points
            .extend([at(0, 0, 5), at(3, 0, 5), at(3, 0, 8), at(0, 0, 8)]);
        let a = quad(&mut image, [8, 9, 11, 10]);
        let b = quad(&mut image, [8, 9, 11, 10]);
        let plan = merge_places(
            &image,
            &[Corner { face: a, point: 8 }, Corner { face: b, point: 9 }],
            Place::Middle,
        )
        .unwrap();
        let middle = [3 * UNIT / 2, 0, 5 * UNIT];
        assert_eq!(plan, vec![(8, middle), (9, middle)]);
    }

    #[test]
    fn the_end_edges_of_two_walls_join_top_with_top_and_foot_with_foot() {
        let image = course();
        // The first wall's end foot (2) with the second wall's start TOP (5): the edges still join
        // foot to foot and top to top.
        let plan = merge_places(
            &image,
            &[Corner { face: 0, point: 2 }, Corner { face: 1, point: 5 }],
            Place::First,
        )
        .unwrap();
        assert_eq!(
            plan,
            vec![
                (2, at(10, 0, 0)),
                (4, at(10, 0, 0)),
                (3, at(10, 4, 0)),
                (5, at(10, 4, 0))
            ]
        );
    }

    #[test]
    fn the_same_point_or_a_missing_one_is_refused() {
        let image = course();
        let same = merge_places(
            &image,
            &[Corner { face: 0, point: 1 }, Corner { face: 1, point: 1 }],
            Place::First,
        );
        assert!(same.is_err());
        let missing = merge_places(
            &image,
            &[Corner { face: 0, point: 1 }, Corner { face: 1, point: 99 }],
            Place::First,
        );
        assert!(missing.is_err());
    }

    /// A strip of three faces across (x), its rung at each x of 0, 10, 20, 30 from the top (points
    /// 0 .. 3, y 2, z 0) to the bottom (4 .. 7, y 0, z 3); a face above each of its top edges (new
    /// faces 3 .. 5, points 8 .. 11) and one below each bottom edge (6 .. 8, points 12 .. 15).
    fn strip() -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        image.points.extend((0..4).map(|k| at(10 * k, 2, 0)));
        image.points.extend((0..4).map(|k| at(10 * k, 0, 3)));
        image.points.extend((0..4).map(|k| at(10 * k, 4, -4)));
        image.points.extend((0..4).map(|k| at(10 * k, -2, 7)));
        for k in 0..3 {
            quad(&mut image, [k, k + 1, k + 4, k + 5]);
        }
        for k in 0..3 {
            quad(&mut image, [k + 8, k + 9, k, k + 1]);
        }
        for k in 0..3 {
            quad(&mut image, [k + 4, k + 5, k + 12, k + 13]);
        }
        image
    }

    #[test]
    fn a_strip_collapses_onto_its_top_and_its_faces_go() {
        let image = strip();
        let rungs = strip_places(&image, &[0, 1, 2]).unwrap();
        assert_eq!(rungs.len(), 4);
        let plan = merge_rungs(&image, &rungs, Place::First, |_| false).unwrap();
        // The bottom row goes to the top row's places; the top row stays.
        assert_eq!(plan.moves.len(), 8);
        for k in 0..4u32 {
            assert!(plan.moves.contains(&(k + 4, at(10 * k as i32, 2, 0))));
        }
        // Only the strip's own faces lose their area; the faces beyond stay joined.
        assert_eq!(plan.remove, vec![0, 1, 2]);
    }

    #[test]
    fn a_strip_collapses_to_the_bottom_or_the_middle() {
        let image = strip();
        let rungs = strip_places(&image, &[0, 1, 2]).unwrap();
        let bottom = merge_rungs(&image, &rungs, Place::Last, |_| false).unwrap();
        assert!(bottom.moves.contains(&(0, at(0, 0, 3))));
        let middle = merge_rungs(&image, &rungs, Place::Middle, |_| false).unwrap();
        assert!(middle.moves.contains(&(0, [0, UNIT, 3 * UNIT / 2])));
        assert!(middle.moves.contains(&(4, [0, UNIT, 3 * UNIT / 2])));
        assert_eq!(middle.remove, vec![0, 1, 2]);
    }

    #[test]
    fn faces_already_away_do_not_count() {
        let image = strip();
        let rungs = strip_places(&image, &[0, 1, 2]).unwrap();
        let plan = merge_rungs(&image, &rungs, Place::First, |f| f == 1).unwrap();
        assert_eq!(plan.remove, vec![0, 2]);
    }

    #[test]
    fn rows_of_picked_corners_pair_and_collapse_whatever_the_order() {
        let image = strip();
        // 8 corners picked as a box gives them: the rows interleaved, the top row first.
        let order = [3, 7, 2, 1, 6, 0, 5, 4];
        let picks: Vec<Corner> = order
            .iter()
            .map(|&point| Corner { face: 0, point })
            .collect();
        let rungs = pair_picks(&image, &picks).unwrap();
        assert_eq!(rungs.len(), 4);
        for (k, rung) in rungs.iter().enumerate() {
            assert_eq!(rung[0], at(10 * k as i32, 2, 0));
            assert_eq!(rung[1], at(10 * k as i32, 0, 3));
        }
        let plan = merge_rungs(&image, &rungs, Place::First, |_| false).unwrap();
        assert_eq!(plan.moves.len(), 8);
        assert_eq!(plan.remove, vec![0, 1, 2]);
    }

    #[test]
    fn places_that_are_one_already_are_refused() {
        let image = strip();
        let one = [at(0, 2, 0), at(0, 2, 0)];
        assert!(merge_rungs(&image, &[one], Place::First, |_| false).is_err());
    }

    #[test]
    fn a_face_that_is_no_strip_is_refused() {
        let image = strip();
        assert!(strip_places(&image, &[0, 3]).is_err(), "not one strip");
        assert!(strip_places(&image, &[99]).is_err());
    }
}
