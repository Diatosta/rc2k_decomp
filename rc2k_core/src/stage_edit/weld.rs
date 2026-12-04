//! Merging corners of the stage into one place (the editor's "join"): two or more corners picked in
//! turn, and where the merged corner goes: at the first picked, at the last picked or at the middle.
//!
//! The merge is a move of points: every corner goes to the merged place, and the faces that use any
//! one follow (a face names its points, so a moved point moves every face that uses it), which
//! leaves the faces meeting exactly there. Upright faces whose end edges the corners are on
//! (a wall's end is a vertical edge) are merged along the whole edge: tops together, feet together.

use super::EditError;
use super::image::{CourseImage, Point};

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
            if !moves.iter().any(|&(m, _)| m == point) {
                moves.push((point, merged));
            }
        }
    }
    Ok(moves)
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
}
