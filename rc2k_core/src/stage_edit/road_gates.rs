//! The gates of a road line's stage: the posts the game's own stages stand each side of the road at
//! the start line, at every split and at the finish line.
//!
//! All 36 stages of the game do the same: a pair of start posts (object kind `START_POST`) on the
//! start line and another pair on the finish line, and a pair of split posts (`SPLIT_POST`) on each
//! split, every post just beyond the road's edge on its side, the pair turned along the road (the
//! finish pair turned back, to be read by the cars coming to it). A stage a road line builds has the
//! same posts at its timed places, standing on the route's markers: they are the road line's own
//! (`Road::gates` turns them off), laid again with every Apply, and one the player moved or took
//! away is the player's work (`road_carry`).

use super::EditError;
use super::check::{CHECK, MOST_FACES, TIMED, route};
use super::image::{CHAIN, CourseImage, FaceBytes, Point, UNIT, dword};
use super::look::{OBJECT_GROUND, OBJECT_YAW};
use crate::math::portable;

/// The kind of the posts at the start line and the finish line.
pub const START_POST: u32 = 146;
/// The kind of the posts at a split.
pub const SPLIT_POST: u32 = 148;
/// How far beyond the road's edge a post stands, in metres.
const BEYOND_EDGE: f64 = 0.5;
/// A turn of an object's record.
const TURN: f64 = 256.0;

/// The records of the two kinds of post, each with the slot of the stage's table that holds its
/// kind: what a post is laid by (its place, turn and ground are replaced).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateKit {
    pub start: FaceBytes,
    pub split: FaceBytes,
}

/// The posts of a stage whose route is `image`'s, for a road `half_width` millimetres wide: two at
/// each timed place, standing on the road's level. The count of the posts laid. Refused when a
/// timed place has no heading, or when they would make more faces than a course holds.
pub fn place(image: &mut CourseImage, kit: &GateKit, half_width: i32) -> Result<usize, EditError> {
    let chain = route(image, CHAIN);
    let timed: Vec<usize> = (0..chain.len())
        .filter(|&k| image.faces[chain[k] as usize][CHECK] == TIMED)
        .collect();
    let beyond = f64::from(half_width) / 1000.0 + BEYOND_EDGE;
    let at = |k: usize| -> Option<Point> { image.corner(&image.faces[chain[k] as usize], 0) };
    let mut posts: Vec<(FaceBytes, Point, u8, u32)> = Vec::new();
    for (n, &k) in timed.iter().enumerate() {
        let (Some(here), Some(before), Some(after)) = (
            at(k),
            at(k.saturating_sub(1)),
            at((k + 1).min(chain.len() - 1)),
        ) else {
            continue;
        };
        let (dx, dz) = (
            f64::from(after[0]) - f64::from(before[0]),
            f64::from(after[2]) - f64::from(before[2]),
        );
        let length = (dx * dx + dz * dz).sqrt();
        if length == 0.0 {
            return Err(EditError::new(format!(
                "the gate at timed place {} of the route (the start is 1; at x {:.1} m, z {:.1} m) has no heading: the route's markers before and after it are at one point, so its gate cannot be turned along the road; move the road's points apart there or take the gates off",
                n + 1,
                f64::from(here[0]) / f64::from(UNIT),
                f64::from(here[2]) / f64::from(UNIT)
            )));
        }
        let (tx, tz) = (dx / length, dz / length);
        let last = n + 1 == timed.len();
        let (record, back) = match n {
            0 => (kit.start, false),
            _ if last => (kit.start, true),
            _ => (kit.split, false),
        };
        // The turn the game's posts have: against the heading's angle, the finish's the other way.
        let heading = portable::atan2(tx, tz);
        let mut yaw = (-heading / std::f64::consts::TAU * TURN).round();
        if back {
            yaw += TURN / 2.0;
        }
        let yaw = yaw.rem_euclid(TURN) as u8;
        let ground = dword(&image.faces[chain[k] as usize], OBJECT_GROUND);
        for side in [-1.0, 1.0] {
            let reach = side * beyond * f64::from(UNIT);
            posts.push((
                record,
                [
                    here[0] + (tz * reach).round() as i32,
                    here[1],
                    here[2] - (tx * reach).round() as i32,
                ],
                yaw,
                ground,
            ));
        }
    }
    if image.faces.len() + posts.len() > MOST_FACES {
        return Err(EditError::new(format!(
            "the gates' {} posts would make the course hold more than {MOST_FACES} faces: shorten the road or take the gates off",
            posts.len()
        )));
    }
    let count = posts.len();
    for (mut record, point, yaw, ground) in posts {
        record[4..8].copy_from_slice(&(image.points.len() as u32).to_le_bytes());
        record[OBJECT_YAW] = yaw;
        record[OBJECT_GROUND..OBJECT_GROUND + 4].copy_from_slice(&ground.to_le_bytes());
        image.points.push(point);
        image.faces.push(record);
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::check::{FIRST, NEXT};
    use crate::stage_edit::image::{FACE, HEADER, MARKER};

    /// A route of markers at the given points, all timed, each naming the next.
    fn route_image(points: &[Point]) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: points.to_vec(),
            faces: Vec::new(),
        };
        for k in 0..points.len() {
            let mut face = [0u8; FACE];
            face[0] = MARKER;
            face[1] = CHAIN;
            face[4..8].copy_from_slice(&(k as u32).to_le_bytes());
            face[NEXT..NEXT + 4].copy_from_slice(&(k as u32 + 1).to_le_bytes());
            face[CHECK] = if k == 0 { FIRST } else { TIMED };
            image.faces.push(face);
        }
        image
    }

    fn kit() -> GateKit {
        GateKit {
            start: [0; FACE],
            split: [0; FACE],
        }
    }

    #[test]
    fn a_gate_with_a_heading_is_laid_and_one_without_is_refused_with_its_place() {
        let m = UNIT;
        let mut apart = route_image(&[[0, 0, 0], [0, 0, 10 * m], [0, 0, 20 * m]]);
        assert_eq!(place(&mut apart, &kit(), 5000), Ok(4));
        // The markers before and after the middle timed place are at one point.
        let mut same = route_image(&[[0, 0, 0], [0, 0, 10 * m], [0, 0, 0]]);
        let why = place(&mut same, &kit(), 5000).unwrap_err().0;
        assert!(
            why.contains("timed place 1") && why.contains("z 10.0 m"),
            "{why}"
        );
    }

    /// A course that would hold more faces than the game allows is refused, with nothing laid.
    #[test]
    fn posts_that_would_overfill_the_course_are_refused() {
        let m = UNIT;
        let mut image = route_image(&[[0, 0, 0], [0, 0, 10 * m], [0, 0, 20 * m]]);
        while image.faces.len() + 2 <= MOST_FACES {
            image.faces.push([0u8; FACE]);
        }
        let faces = image.faces.len();
        let why = place(&mut image, &kit(), 5000).unwrap_err();
        assert!(why.0.contains("faces"), "{}", why.0);
        assert_eq!(image.faces.len(), faces);
    }
}
