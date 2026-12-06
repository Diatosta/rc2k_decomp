//! Building new faces for the editor: a ground face from picked or new corners, and a wall (upright
//! two-sided faces along a run of ground points, with the ground faces beside it made solid). The
//! result is a plan of what to add (`Plan`), which the session adds as one step.

use super::EditError;
use super::describe::flatness;
use super::image::{CourseImage, FaceBytes, Point, PointUsers, UNIT, is_drawn};
use super::look::{AddedFace, Look, NO_LIGHT, NOT_DRIVEN_ON, WALL_A, WALL_B, is_object};
use std::collections::BTreeMap;

/// A face's kind bit that makes it two-sided (drawn from both sides, as the game's own fences are).
pub const TWO_SIDED: u8 = 8;

/// A face whose normal's height share is above this is flat ground (it faces up); below, it stands.
const FLAT_ABOVE: f64 = 0.5;

/// A corner of a new face: a point the course has, or one to be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Point(u32),
    New(Point),
}

/// What to add: new points, new faces (their corners numbered as the course will have them) and the
/// looks the course's own faces get (the ground made solid beside a wall).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub points: Vec<Point>,
    pub faces: Vec<AddedFace>,
    /// Faces of the course whose look changes, with the look they get.
    pub looks: Vec<(u32, Look)>,
    /// What the editor tells the player about the plan (a side of a wall that is not solid).
    pub notes: Vec<String>,
}

/// The course's point nearest `at` that is within `reach` of it (both in the points' fixed
/// point), if there is one.
pub fn nearest_point(image: &CourseImage, at: Point, reach: i32) -> Option<u32> {
    let reach2 = i128::from(reach) * i128::from(reach);
    image
        .points
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let d2: i128 = (0..3)
                .map(|k| {
                    let d = i128::from(p[k]) - i128::from(at[k]);
                    d * d
                })
                .sum();
            (d2 <= reach2).then_some((n as u32, d2))
        })
        .min_by_key(|&(_, d2)| d2)
        .map(|(n, _)| n)
}

/// The place of a corner.
fn place(image: &CourseImage, corner: Corner) -> Result<Point, EditError> {
    match corner {
        Corner::New(p) => Ok(p),
        Corner::Point(n) => image
            .points
            .get(n as usize)
            .copied()
            .ok_or_else(|| EditError::new(format!("point {n} is not in the course"))),
    }
}

/// The height share of the normal of the first triangle of corners (0 upright, 1 flat) and its
/// sign (whether it faces up): `None` for no area.
fn facing(points: [Point; 3]) -> Option<(f64, bool)> {
    let v = |a: usize, b: usize| -> [f64; 3] {
        std::array::from_fn(|k| f64::from(points[b][k]) - f64::from(points[a][k]))
    };
    let (u, w) = (v(0, 1), v(0, 2));
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (length > 0.0).then(|| (n[1].abs() / length, n[1] > 0.0))
}

/// The corners put in the numbers the course will have for them (new points after its own).
fn numbered(
    image: &CourseImage,
    corners: &[Corner],
    plan: &mut Plan,
) -> Result<Vec<u32>, EditError> {
    let mut numbers = Vec::with_capacity(corners.len());
    for &corner in corners {
        place(image, corner)?;
        numbers.push(match corner {
            Corner::Point(n) => n,
            Corner::New(p) => {
                // A new point twice at one place is one point.
                let at = plan.points.iter().position(|q| *q == p).unwrap_or_else(|| {
                    plan.points.push(p);
                    plan.points.len() - 1
                });
                (image.points.len() + at) as u32
            }
        });
    }
    Ok(numbers)
}

/// A ground face over three or four corners given in a ring (round the edge): a triangle, or a quad
/// the game's way (its triangles are corners 0, 1, 2 and 3, 2, 1). A flat face is turned to face
/// up. `like` is a face of the stage whose lights it takes. Refused: not three or four corners, two
/// corners at one place, no area.
pub fn ground_face(
    image: &CourseImage,
    ring: &[Corner],
    look: Look,
    like: Option<&FaceBytes>,
) -> Result<Plan, EditError> {
    if !(3..=4).contains(&ring.len()) {
        return Err(EditError::new("a face has three or four corners"));
    }
    let places: Vec<Point> = ring
        .iter()
        .map(|&c| place(image, c))
        .collect::<Result<_, _>>()?;
    for (k, p) in places.iter().enumerate() {
        if places[..k].contains(p) {
            return Err(EditError::new("two corners are at one place"));
        }
    }
    let game_order = |ring: &[Corner]| -> Vec<Corner> {
        match ring {
            [a, b, c, d] => vec![*a, *b, *d, *c],
            [a, b, c] => vec![*a, *b, *c],
            _ => ring.to_vec(),
        }
    };
    let mut order = game_order(ring);
    let first: Vec<Point> = order
        .iter()
        .take(3)
        .map(|&c| place(image, c))
        .collect::<Result<_, _>>()?;
    let (flat, up) = facing([first[0], first[1], first[2]])
        .ok_or_else(|| EditError::new("the corners enclose no area"))?;
    if flat > FLAT_ABOVE && !up {
        let mut turned = ring.to_vec();
        turned.reverse();
        order = game_order(&turned);
    }
    let mut plan = Plan::default();
    let n = numbered(image, &order, &mut plan)?;
    let points = [n[0], n[1], n[2], n.get(3).copied().unwrap_or(n[2])];
    plan.faces.push(AddedFace::new(look, points, like));
    Ok(plan)
}

/// A wall along `run`, points of the course in order (two or more): for each two neighbours a
/// two-sided upright face from the ground points up by `height` units. With `solid` the ground faces
/// on the two sides of each edge get the game's wall bits, so that a car crossing the edge meets a
/// wall (it needs a ground face on each side of the edge; an edge without is left a fence, and said
/// so in the plan's notes). `look` is the fence's: its switches are made "not driven on".
pub fn wall(
    image: &CourseImage,
    users: &PointUsers,
    run: &[u32],
    height: f64,
    look: Look,
    solid: bool,
) -> Result<Plan, EditError> {
    if run.len() < 2 {
        return Err(EditError::new("a wall needs two points or more"));
    }
    if !(height.is_finite() && height > 0.0 && height < 10_000.0) {
        return Err(EditError::new("a wall's height is above 0 units"));
    }
    let up = (height * f64::from(UNIT)).round() as i32;
    let ground: Vec<Point> = run
        .iter()
        .map(|&p| place(image, Corner::Point(p)))
        .collect::<Result<_, _>>()?;
    for pair in run.windows(2) {
        if pair[0] == pair[1] {
            return Err(EditError::new("a wall runs between two different points"));
        }
    }
    let mut plan = Plan::default();
    // The top of each ground point of the run: one new point, shared by the faces on its sides.
    let tops: Vec<u32> = ground
        .iter()
        .map(|p| {
            plan.points.push([p[0], p[1].saturating_add(up), p[2]]);
            (image.points.len() + plan.points.len() - 1) as u32
        })
        .collect();
    let fence_look = Look {
        kind: look.kind | TWO_SIDED,
        switches: (look.switches | NOT_DRIVEN_ON) & !(WALL_A | WALL_B),
        ..look
    };
    let mut bits: BTreeMap<u32, u16> = BTreeMap::new();
    for (k, pair) in run.windows(2).enumerate() {
        let face = AddedFace {
            lights: [NO_LIGHT; 4],
            back_lights: [NO_LIGHT; 4],
            fog: [0; 4],
            back_fog: [0; 4],
            ..AddedFace::new(fence_look, [tops[k], tops[k + 1], pair[0], pair[1]], None)
        };
        plan.faces.push(face);
        if solid {
            let beside: Vec<u32> = users
                .of(pair[0])
                .iter()
                .copied()
                .filter(|f| users.of(pair[1]).contains(f))
                .filter(|&f| {
                    image.faces.get(f as usize).is_some_and(|bytes| {
                        is_drawn(bytes)
                            && flatness(image, bytes).is_some_and(|share| share > FLAT_ABOVE)
                    })
                })
                .collect();
            if beside.len() == 2 {
                // Which is on the left of the way the wall runs, in the ground's plane (x, z).
                let (a, b) = (ground[k], ground[k + 1]);
                let side = |f: u32| -> f64 {
                    let bytes = &image.faces[f as usize];
                    let corners = image.corners(bytes);
                    let (cx, cz) = corners.iter().fold((0.0, 0.0), |(x, z), c| {
                        (
                            x + f64::from(c[0]) / corners.len() as f64,
                            z + f64::from(c[2]) / corners.len() as f64,
                        )
                    });
                    (f64::from(b[0]) - f64::from(a[0])) * (cz - f64::from(a[2]))
                        - (f64::from(b[2]) - f64::from(a[2])) * (cx - f64::from(a[0]))
                };
                let (left, right) = if side(beside[0]) > side(beside[1]) {
                    (beside[0], beside[1])
                } else {
                    (beside[1], beside[0])
                };
                *bits.entry(left).or_default() |= WALL_A;
                *bits.entry(right).or_default() |= WALL_B;
            } else {
                plan.notes.push(format!(
                    "the edge between points {} and {} has {} ground face(s) beside it, not two: \
                     that part of the wall is a fence only",
                    pair[0],
                    pair[1],
                    beside.len()
                ));
            }
        }
    }
    for (face, set) in bits {
        let before = Look::of(&image.faces[face as usize]);
        let after = before.with_switches(set, 0);
        if after != before {
            plan.looks.push((face, after));
        }
        if set == WALL_A | WALL_B {
            plan.notes.push(format!(
                "ground face {face} is on both sides of the wall: it is a wall on every side"
            ));
        }
    }
    Ok(plan)
}

/// The objects the stage has, to put another of: each slot a record stands for, with how many
/// there are and the first face number of one (in the slot's order).
pub fn object_slots(image: &CourseImage) -> Vec<ObjectSlot> {
    let mut slots: BTreeMap<u8, ObjectSlot> = BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_object(face) {
            continue;
        }
        slots
            .entry(face[1])
            .and_modify(|s| s.count += 1)
            .or_insert(ObjectSlot {
                slot: face[1],
                count: 1,
                first: n as u32,
            });
    }
    slots.into_values().collect()
}

/// An object slot the stage has objects of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectSlot {
    pub slot: u8,
    /// How many objects of the slot the stage has.
    pub count: usize,
    /// The first of them (a face number).
    pub first: u32,
}

/// A new object of `slot` standing at `at` (a place on the drawn face `ground`), turned `yaw` (a
/// full turn is 256): a new point and the record of an object of the slot the stage has, copied
/// (the slot's pictures are the stage's). Refused: a slot the stage has no object of (its record
/// cannot be known), a ground that is not a drawn face of the course.
pub fn object(
    image: &CourseImage,
    slot: u8,
    at: Point,
    yaw: u8,
    ground: u32,
) -> Result<Plan, EditError> {
    let like = object_slots(image)
        .into_iter()
        .find(|s| s.slot == slot)
        .and_then(|s| image.faces.get(s.first as usize))
        .ok_or_else(|| EditError::new(format!("the stage has no object of slot {slot} to copy")))?;
    if !image.faces.get(ground as usize).is_some_and(is_drawn) {
        return Err(EditError::new(format!(
            "face {ground} is not a drawn face of the course to stand on"
        )));
    }
    let point = image.points.len() as u32;
    Ok(Plan {
        points: vec![at],
        faces: vec![AddedFace::object(like, point, yaw, ground)],
        looks: Vec::new(),
        notes: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::image::{FACE, dword};
    use super::*;

    fn ground_look() -> Look {
        Look {
            texture: 3,
            ..Look::default()
        }
    }

    #[test]
    fn an_object_of_a_slot_the_stage_has_is_copied_to_the_place_clicked() {
        let image = straight(2, 0, 0);
        assert_eq!(
            object_slots(&image),
            [ObjectSlot {
                slot: 5,
                count: 1,
                first: image.faces.len() as u32 - 1,
            }]
        );
        let at = [3 * UNIT, 50 * UNIT, UNIT];
        let plan = object(&image, 5, at, 200, 1).unwrap();
        assert_eq!(plan.points, [at]);
        let record = plan.faces[0].to_bytes();
        assert_eq!((record[0], record[1], record[8]), (0xFF, 5, 200));
        assert_eq!(
            super::super::image::dword(&record, 4),
            image.points.len() as u32
        );
        assert_eq!(super::super::image::dword(&record, 0x3C), 1);
        // A slot with none to copy, and a ground that is a marker, are refused.
        assert!(object(&image, 6, at, 0, 1).is_err());
        assert!(object(&image, 5, at, 0, image.faces.len() as u32 - 1).is_err());
    }

    #[test]
    fn the_nearest_point_within_reach_is_found() {
        let image = straight(2, 0, 0);
        let p = image.points[3];
        let near = [p[0] + UNIT / 10, p[1], p[2]];
        assert_eq!(nearest_point(&image, near, UNIT / 2), Some(3));
        assert_eq!(nearest_point(&image, near, UNIT / 100), None);
        assert_eq!(nearest_point(&image, [i32::MAX; 3], UNIT), None);
    }

    #[test]
    fn a_ground_face_faces_up_whichever_way_it_was_picked_round() {
        let image = straight(1, 0, 0);
        let at = |x: i32, z: i32| Corner::New([x * UNIT, 70 * UNIT, z * UNIT]);
        for ring in [
            [at(0, 0), at(5, 0), at(5, 5), at(0, 5)],
            [at(0, 5), at(5, 5), at(5, 0), at(0, 0)],
        ] {
            let plan = ground_face(&image, &ring, ground_look(), None).unwrap();
            assert_eq!(plan.points.len(), 4);
            let face = &plan.faces[0];
            assert!(!face.is_triangle());
            // The first triangle's normal points up whichever way round the ring was picked.
            let mut copy = image.clone();
            copy.points.extend_from_slice(&plan.points);
            let bytes = face.to_bytes();
            let c = copy.corners(&bytes);
            let (u, w): (Vec<i64>, Vec<i64>) = (
                (0..3)
                    .map(|k| i64::from(c[1][k]) - i64::from(c[0][k]))
                    .collect(),
                (0..3)
                    .map(|k| i64::from(c[2][k]) - i64::from(c[0][k]))
                    .collect(),
            );
            assert!(u[2] * w[0] - u[0] * w[2] > 0, "faces down");
        }
    }

    #[test]
    fn a_face_takes_existing_points_and_makes_new_ones_once() {
        let image = straight(2, 0, 0);
        let n = image.points.len() as u32;
        let new = Corner::New([40 * UNIT, 50 * UNIT, 40 * UNIT]);
        let plan = ground_face(
            &image,
            &[Corner::Point(0), Corner::Point(1), new],
            ground_look(),
            None,
        )
        .unwrap();
        assert_eq!(plan.points.len(), 1);
        assert!(plan.faces[0].is_triangle());
        assert!(plan.faces[0].points.contains(&n));
        assert!(plan.faces[0].points.contains(&0));
        for bad in [
            vec![Corner::Point(0), Corner::Point(1)],
            vec![Corner::Point(0), Corner::Point(1), Corner::Point(1)],
            vec![Corner::Point(0), Corner::Point(1), Corner::Point(9999)],
            vec![Corner::Point(0); 5],
        ] {
            assert!(ground_face(&image, &bad, ground_look(), None).is_err());
        }
        // Three corners in a line enclose nothing.
        let line = [0, 1, 2].map(|k| Corner::New([k * UNIT, 50 * UNIT, 0]));
        assert!(ground_face(&image, &line, ground_look(), None).is_err());
    }

    /// Two ground quads side by side (x 0 .. 8 and 8 .. 16, z 0 .. 8), the points of their shared
    /// edge found by their places.
    fn two_quads() -> (CourseImage, [u32; 2]) {
        let at = |x: i32, z: i32| [x * UNIT, 10 * UNIT, -z * UNIT];
        let mut image = CourseImage {
            header: [0; super::super::image::HEADER],
            points: vec![at(0, 0), at(8, 0), at(0, 8), at(8, 8), at(16, 0), at(16, 8)],
            faces: Vec::new(),
        };
        for corners in [[0u32, 1, 2, 3], [1, 4, 3, 5]] {
            let mut face = [0u8; FACE];
            for (k, p) in corners.iter().enumerate() {
                face[4 + 4 * k..8 + 4 * k].copy_from_slice(&p.to_le_bytes());
            }
            face[1] = 3;
            image.faces.push(face);
        }
        (image, [1, 3])
    }

    #[test]
    fn a_wall_is_upright_two_sided_faces_over_the_run_and_marks_the_ground_beside_it() {
        let (image, edge) = two_quads();
        let users = image.point_users();
        let plan = wall(&image, &users, &edge, 3.0, ground_look(), true).unwrap();
        assert_eq!(plan.points.len(), 2);
        assert_eq!(plan.faces.len(), 1);
        let fence = plan.faces[0];
        assert_eq!(fence.look.kind & TWO_SIDED, TWO_SIDED);
        assert_eq!(fence.look.switches & NOT_DRIVEN_ON, NOT_DRIVEN_ON);
        // Its ground corners are the run's points; its tops are 3 units above them.
        assert_eq!(&fence.points[2..], &edge);
        let n = image.points.len() as u32;
        assert_eq!(&fence.points[..2], &[n, n + 1]);
        assert_eq!(plan.points[0][1], 13 * UNIT);
        // The two ground faces got one wall bit each, the two different ones.
        assert_eq!(plan.looks.len(), 2);
        let bits: Vec<u16> = plan.looks.iter().map(|(_, l)| l.switches & 0xC00).collect();
        assert!(bits.contains(&WALL_A) && bits.contains(&WALL_B), "{bits:?}");
        assert!(plan.notes.is_empty());
        // Without solid: the fence only.
        let fence_only = wall(&image, &users, &edge, 3.0, ground_look(), false).unwrap();
        assert!(fence_only.looks.is_empty());
        // The picked side does not depend on the order of the run's points.
        let back = wall(
            &image,
            &users,
            &[edge[1], edge[0]],
            3.0,
            ground_look(),
            true,
        )
        .unwrap();
        let by_face = |p: &Plan, f: u32| p.looks.iter().find(|(n, _)| *n == f).unwrap().1.switches;
        assert_ne!(by_face(&plan, 0), by_face(&back, 0));
    }

    #[test]
    fn a_wall_along_an_edge_without_ground_on_both_sides_is_a_fence_and_says_so() {
        let (image, _) = two_quads();
        let users = image.point_users();
        // The outer edge of the first quad has one face beside it.
        let plan = wall(&image, &users, &[0, 2], 2.0, ground_look(), true).unwrap();
        assert_eq!(plan.faces.len(), 1);
        assert!(plan.looks.is_empty());
        assert_eq!(plan.notes.len(), 1);
        assert!(plan.notes[0].contains("fence only"));
    }

    #[test]
    fn a_wall_runs_through_several_points_sharing_its_tops() {
        let image = straight(3, 0, 0);
        let users = image.point_users();
        let run = [0, 1, 3];
        let plan = wall(&image, &users, &run, 2.0, ground_look(), false).unwrap();
        assert_eq!(plan.points.len(), 3, "one top for each point of the run");
        assert_eq!(plan.faces.len(), 2);
        assert_eq!(plan.faces[0].points[1], plan.faces[1].points[0]);
        for bad in [
            (vec![0], 2.0),
            (vec![0, 0], 2.0),
            (vec![0, 1], 0.0),
            (vec![0, 1], f64::NAN),
            (vec![0, 9999], 2.0),
        ] {
            assert!(wall(&image, &users, &bad.0, bad.1, ground_look(), false).is_err());
        }
        // Everything it makes is addable as the course will number it.
        let mut copy = image.clone();
        copy.points.extend_from_slice(&plan.points);
        assert!(plan.faces.iter().all(|f| {
            f.points.iter().all(|&p| (p as usize) < copy.points.len())
                && dword(&f.to_bytes(), 4) == f.points[0]
        }));
    }
}
