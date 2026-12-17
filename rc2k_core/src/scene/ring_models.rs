//! The 3D models a mod's programs show on the rally modes menu's ring
//! (`rc2k_program::menu::MenuObject::Model`): the room the front end keeps for them, what a model
//! may name as its pictures, how far it is scaled, and whether the object memory has room.
//!
//! A model stands in an object slot after the slots of the cars with a model of their own, and its
//! pictures in the texture places before the cars' pictures: places the front end's scene
//! reserves when it is set up, as it cannot know the entries then.

use super::object_shape::{Added, ObjectShape};
use super::objects::{FACES, FIRST_MODEL_SLOT};
use crate::mods::added::{LOCAL_FLAG, PICTURE_FLAG};
use rc2k_program::menu::{MODEL_PICTURES, MODEL_ROOM};
use std::ops::Range;

/// The first texture kind of the cars' pictures: eight to a place, a place after another.
pub const CAR_PICTURES_KIND: u32 = 0x2BC;

/// The kinds a model's pictures are held in, reserved when the scene is set up: the places just
/// before the cars' (the place before them, -1, is left empty: it is the number that stands for
/// no place at all).
pub const RESERVED_KINDS: Range<u32> =
    CAR_PICTURES_KIND - 8 * (MODEL_ROOM as u32 + 1)..CAR_PICTURES_KIND;

/// The object slots models stand in.
pub const SLOTS: Range<u32> = FIRST_MODEL_SLOT..FIRST_MODEL_SLOT + MODEL_ROOM as u32;

/// The object slot of the model `n` (from 0).
pub fn slot(n: usize) -> u32 {
    SLOTS.start + n as u32
}

/// The place of the pictures of the model `n` (from 0), counted from the cars' first place
/// backwards, so as a number it is past the end of the table: -2, -3, ... as a whole number
/// of 32 bits. The carousel's pictures take it as they take a car's place.
pub fn picture_place(n: usize) -> u32 {
    0u32.wrapping_sub(2 + n as u32)
}

/// The texture kind of picture `k` (0 to 7) of the model `n`.
pub fn picture_kind(n: usize, k: usize) -> u32 {
    CAR_PICTURES_KIND.wrapping_add(picture_place(n) << 3) + k as u32
}

/// What a face's texture word names, if it is one a model's own list can hold: nothing (a plain
/// colour), or a place in the model's list of `listed` pictures.
fn check_face(word: u32, listed: usize) -> Result<(), String> {
    if word & PICTURE_FLAG != 0 && word & LOCAL_FLAG != 0 {
        let place = (word & (LOCAL_FLAG - 1)) as usize;
        if place >= listed {
            return Err(format!(
                "a face names its picture {place}, and the model lists {listed}"
            ));
        }
        return Ok(());
    }
    // A picture of the game's: by its number, with the flag or without.
    if word & PICTURE_FLAG != 0 || word & 0xFFFF >= FIRST_PICTURE {
        return Err(format!(
            "a face names the game's picture {}, which a menu cannot hold beside the model's own",
            word & 0xFFFF
        ));
    }
    Ok(())
}

/// The pictures a face's number names from this on are pictures; below it, a face is a plain colour.
const FIRST_PICTURE: u32 = 1000;

/// Whether the model's faces may be drawn on the menu: each is a plain colour or names one of the
/// `listed` pictures of the model. Refused, with the reason in words.
pub fn check_faces(shape: &ObjectShape, listed: usize) -> Result<(), String> {
    if listed > MODEL_PICTURES {
        return Err(format!(
            "the model lists {listed} pictures, and a menu holds {MODEL_PICTURES} for each"
        ));
    }
    shape
        .faces
        .iter()
        .try_for_each(|face| check_face(face.texture_word, listed))
}

/// The distance of the farthest of the `points` from the origin, in the points' own units, rounded
/// up; none when no point is off the origin (a model with no extent cannot be scaled to a size).
pub fn reach(points: &[[u32; 3]]) -> Option<u32> {
    let farthest = points
        .iter()
        .map(|p| p.map(|axis| f64::from(axis as i32)))
        .map(|[x, y, z]| (x * x + y * y + z * z).sqrt())
        .fold(0.0, f64::max);
    (farthest >= 1.0 && farthest < f64::from(u32::MAX / 2)).then(|| farthest.ceil() as u32)
}

/// The size (sixteenths of the model's own size, the way an object's size is set) that takes a
/// model of reach `reach` to `wanted` units of the scene; at least one sixteenth.
pub fn size_for(reach: u32, wanted: f64) -> u32 {
    (wanted * 16.0 / f64::from(reach.max(1)))
        .round()
        .clamp(1.0, f64::from(u32::MAX / 2)) as u32
}

/// How far from its middle, in pixels of the game's 800 by 600 screen, a model's farthest point is
/// when its entry is in front: half the side of the square a picture is fitted into.
pub const FIT_RADIUS_PIXELS: f64 = 95.0;

/// The scene units that stand for `pixels` of the 800 by 600 screen at the depth `depth` of a view of
/// scale `scale` (the pixels at which a unit of the scene seen one unit away is drawn). None for a view
/// with no scale or no depth in front of it.
pub fn scene_units(pixels: f64, depth: f64, scale: f64) -> Option<f64> {
    (depth > 0.0 && scale > 0.0).then(|| pixels * depth / scale)
}

/// What the objects' memory holds before a model is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Used {
    /// Points and normals together, as the memory counts them (the first point is 1).
    pub points: u32,
    /// Bytes of faces.
    pub face_bytes: u32,
    pub faces: u32,
}

/// The objects' memory in all: bytes for points and normals (12 each), bytes for faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub point_bytes: u32,
    pub face_bytes: u32,
}

/// Whether the shapes `added` (in order) fit the memory after `used`. Refused, with what runs out.
pub fn fits(used: Used, room: Room, added: &[Added]) -> Result<(), &'static str> {
    let (mut points, mut bytes, mut faces) = (
        u64::from(used.points),
        u64::from(used.face_bytes),
        u64::from(used.faces),
    );
    for one in added {
        points += (one.points + one.normals) as u64;
        bytes += one.face_bytes as u64;
        faces += one.faces as u64;
    }
    if points * 12 > u64::from(room.point_bytes) {
        return Err("the points");
    }
    if bytes > u64::from(room.face_bytes) {
        return Err("the faces' memory");
    }
    if faces >= u64::from(FACES) {
        return Err("the faces");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::object_shape::{ShapeFace, ShapeVertex};

    fn shape_with(words: &[u32]) -> ObjectShape {
        ObjectShape {
            file_points: 3,
            file_faces: words.len() as u32,
            file_normals: 0,
            face_taken: vec![true; words.len()],
            point_marks: Vec::new(),
            normal_marks: Vec::new(),
            points: vec![[0, 0, 0]; 3],
            normals: Vec::new(),
            faces: words
                .iter()
                .map(|&texture_word| ShapeFace {
                    vertex_count: 3,
                    texture_word,
                    third_word: 0,
                    normal: 0,
                    corners: vec![
                        ShapeVertex {
                            point: 0,
                            u: 0,
                            v: 0,
                            normal: 0,
                        };
                        3
                    ],
                })
                .collect(),
            has_normals: false,
            missing_normals: 0,
            lowest_texture: 0,
            highest_texture: 0,
            radius: 0,
            last_reach: None,
        }
    }

    const LOCAL: u32 = PICTURE_FLAG | LOCAL_FLAG;

    #[test]
    fn the_places_are_the_cars_places_backwards_and_never_the_empty_one() {
        assert_eq!(picture_place(0), u32::MAX - 1);
        assert_eq!(picture_place(2), u32::MAX - 3);
        for n in 0..MODEL_ROOM {
            assert_ne!(picture_place(n), u32::MAX);
        }
        // The eight kinds of a place are the ones before the cars' first, in order.
        assert_eq!(picture_kind(0, 0), CAR_PICTURES_KIND - 16);
        assert_eq!(picture_kind(0, 7), CAR_PICTURES_KIND - 9);
        assert_eq!(
            picture_kind(MODEL_ROOM - 1, 0),
            CAR_PICTURES_KIND - 8 * (MODEL_ROOM as u32 + 1)
        );
        for n in 0..MODEL_ROOM {
            for k in 0..8 {
                assert!(RESERVED_KINDS.contains(&picture_kind(n, k)));
            }
        }
        assert_eq!(
            RESERVED_KINDS.end - RESERVED_KINDS.start,
            8 * (MODEL_ROOM as u32 + 1)
        );
    }

    #[test]
    fn the_slots_follow_the_cars_own_and_stay_in_the_tables() {
        assert_eq!(slot(0), FIRST_MODEL_SLOT);
        const { assert!(SLOTS.end <= super::super::objects::SLOTS) };
        assert_eq!(SLOTS.len(), MODEL_ROOM);
    }

    #[test]
    fn a_face_is_a_plain_colour_or_one_of_the_models_own_pictures() {
        let ok = shape_with(&[5, 0x0100_0007, LOCAL, LOCAL | 2 | (3 << 24)]);
        assert_eq!(check_faces(&ok, 3), Ok(()));
        let why = check_faces(&ok, 2).unwrap_err();
        assert!(why.contains("picture 2, and the model lists 2"), "{why}");
        // A picture of the game's, with the flag or by its number alone.
        for word in [PICTURE_FLAG | 0x7D1, 0x7D1] {
            let why = check_faces(&shape_with(&[word]), 8).unwrap_err();
            assert!(why.contains("the game's picture 2001"), "{why}");
        }
        let why = check_faces(&shape_with(&[LOCAL]), MODEL_PICTURES + 1).unwrap_err();
        assert!(why.contains("lists 9 pictures"), "{why}");
        assert_eq!(check_faces(&shape_with(&[LOCAL | 7]), 8), Ok(()));
    }

    #[test]
    fn the_reach_is_the_farthest_point_and_a_model_without_extent_has_none() {
        assert_eq!(reach(&[]), None);
        assert_eq!(reach(&[[0, 0, 0]]), None);
        assert_eq!(reach(&[[3, 4, 0], [0, 0, 1]]), Some(5));
        // Points are signed numbers.
        assert_eq!(reach(&[[(-6i32) as u32, 0, (-8i32) as u32]]), Some(10));
        assert_eq!(reach(&[[1, 1, 1]]), Some(2));
    }

    #[test]
    fn the_size_takes_the_reach_to_the_wanted_units() {
        // A size of 16 leaves the model as it is.
        assert_eq!(size_for(100, 100.0), 16);
        assert_eq!(size_for(1000, 100.0), 2);
        assert_eq!(size_for(100, 400.0), 64);
        assert_eq!(size_for(u32::MAX / 2, 1.0), 1);
        assert_eq!(size_for(0, 4.0), 64);
    }

    #[test]
    fn pixels_become_scene_units_by_depth_and_scale() {
        assert_eq!(scene_units(95.0, 4000.0, 400.0), Some(950.0));
        assert_eq!(scene_units(95.0, 0.0, 400.0), None);
        assert_eq!(scene_units(95.0, -5.0, 400.0), None);
        assert_eq!(scene_units(95.0, 4000.0, 0.0), None);
    }

    #[test]
    fn the_memory_runs_out_by_points_by_bytes_or_by_faces() {
        let used = Used {
            points: 1,
            face_bytes: 0,
            faces: 0,
        };
        let room = Room {
            point_bytes: 12 * 11,
            face_bytes: 0x100,
        };
        let one = Added {
            points: 4,
            normals: 1,
            faces: 2,
            face_bytes: 0x40,
        };
        assert_eq!(fits(used, room, &[one, one]), Ok(()));
        assert_eq!(fits(used, room, &[one, one, one]), Err("the points"));
        let big = Added {
            face_bytes: 0x101,
            ..one
        };
        assert_eq!(fits(used, room, &[big]), Err("the faces' memory"));
        let many = Added {
            faces: FACES as usize,
            face_bytes: 0,
            ..one
        };
        assert_eq!(fits(used, room, &[many]), Err("the faces"));
    }
}
