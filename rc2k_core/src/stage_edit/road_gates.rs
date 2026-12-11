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
/// each timed place, standing on the road's level. The count of the posts laid. Refused when they
/// would make more faces than a course holds.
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
            continue;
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
    use super::super::image::FACE;
    use super::super::look::Look;
    use super::super::new_stage::{FlatSpec, flat};
    use super::*;

    fn post(slot: u8) -> FaceBytes {
        let mut record = [0u8; FACE];
        record[0] = super::super::image::MARKER;
        record[1] = slot;
        record
    }

    fn kit() -> GateKit {
        GateKit {
            start: post(40),
            split: post(41),
        }
    }

    fn stage() -> CourseImage {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        flat(FlatSpec {
            road: look(0x44),
            ground: look(0x57),
            span: 40,
        })
        .unwrap()
    }

    /// Two posts stand at each timed place, each beyond the road's edge on its own side, and the
    /// count told is the posts laid.
    #[test]
    fn two_posts_stand_at_each_timed_place() {
        let mut image = stage();
        let timed = {
            let chain = route(&image, CHAIN);
            chain
                .iter()
                .filter(|&&n| image.faces[n as usize][CHECK] == TIMED)
                .count()
        };
        assert!(timed >= 2, "a stage has at least a start and a finish");
        let faces = image.faces.len();
        let count = place(&mut image, &kit(), 4000).unwrap();
        assert_eq!(count, 2 * timed);
        assert_eq!(image.faces.len(), faces + count);
        // The start's and the finish's posts are of the start kind, turned half a turn apart.
        let laid = &image.faces[faces..];
        assert_eq!(laid.iter().filter(|f| f[1] == 40).count(), 4);
        assert_eq!(
            laid[0][OBJECT_YAW].wrapping_add(128),
            laid[laid.len() - 1][OBJECT_YAW]
        );
        // The two of a pair are on opposite sides of the road's middle.
        let (a, b) = (
            image.points[dword(&laid[0], 4) as usize],
            image.points[dword(&laid[1], 4) as usize],
        );
        assert_ne!((a[0], a[2]), (b[0], b[2]));
    }

    /// A course that would hold more faces than the game allows is refused, with nothing laid.
    #[test]
    fn posts_that_would_overfill_the_course_are_refused() {
        let mut image = stage();
        while image.faces.len() + 2 <= MOST_FACES {
            image.faces.push(post(40));
        }
        let faces = image.faces.len();
        let why = place(&mut image, &kit(), 4000).unwrap_err();
        assert!(why.0.contains("faces"), "{}", why.0);
        assert_eq!(image.faces.len(), faces);
    }
}
