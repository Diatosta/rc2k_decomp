//! What a drawn face looks and acts like apart from its corners (`Look`), and a face the editor
//! adds (`AddedFace`): its look, its corner points and the per-corner light bytes the game keeps in
//! the record. Both are read from and written into the 64-byte face record.

use super::image::{FACE, FIRST_OBJECT, FaceBytes, LAST_OBJECT, MARKER, dword};
use crate::race::extended_course::PictureCorners;
use crate::race::faces::{second_texture_of, store_textures, texture_of};
use serde::{Deserialize, Serialize};

/// The record's bytes: the type byte, the texture (the game calls it the object), the switches
/// word, the corners, the second triangle's type and texture, and the four-byte rows of light and
/// fog.
mod at {
    pub const KIND: usize = 0;
    pub const SWITCHES: usize = 2;
    pub const CORNERS: usize = 4;
    pub const LIGHTS: usize = 0x14;
    pub const SECOND_KIND: usize = 0x20;
    pub const FOG: usize = 0x22;
    pub const BACK_LIGHTS: usize = 0x28;
    pub const BACK_FOG: usize = 0x2C;
}

/// The light bytes of a drawn face's four corners (the shade each is drawn with, 0 dark to 255).
pub fn lights_of(face: &FaceBytes) -> [u8; 4] {
    std::array::from_fn(|k| face[at::LIGHTS + k])
}

/// Puts the light bytes of a drawn face's four corners.
pub fn put_lights(face: &mut FaceBytes, lights: [u8; 4]) {
    face[at::LIGHTS..at::LIGHTS + 4].copy_from_slice(&lights);
}

/// The corners of a drawn face as the light bytes number them: the point each of its four corners
/// is at (the fourth of a triangle is its third).
pub fn corner_points(face: &FaceBytes) -> [u32; 4] {
    std::array::from_fn(|k| dword(face, at::CORNERS + 4 * k))
}

/// The light bytes of a corner that has none.
pub const NO_LIGHT: u8 = 0xFF;

/// The switches bit of a face the car does not drive on.
pub const NOT_DRIVEN_ON: u16 = 0x80;
/// The switches bits that make the border between two faces a wall: a probe passing between two
/// faces that have both bits between them has met a wall.
pub const WALL_A: u16 = 0x400;
pub const WALL_B: u16 = 0x800;

/// A drawn face's look: what an edit can change without moving its corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// The type byte (low three bits: how the texture is turned).
    pub kind: u8,
    /// The texture of the first triangle (of the whole face when the second has none of its own).
    pub texture: u16,
    pub switches: u16,
    pub second_kind: u8,
    pub second_texture: u16,
}

/// The switches of a drawn face the editor names (bits of its switches word).
pub mod switch {
    /// A solid wall: a car crossing it meets a wall (both bits).
    pub const SOLID_WALL: u16 = 0xC00;
    /// The car does not drive on it.
    pub const NO_DRIVE: u16 = 0x80;
    /// The wheels take it as a wet surface (its grip), whatever its texture is.
    pub const WET: u16 = 0x1000;
}

impl Look {
    pub fn of(face: &FaceBytes) -> Self {
        Self {
            kind: face[at::KIND],
            texture: texture_of(face),
            switches: u16::from_le_bytes([face[at::SWITCHES], face[at::SWITCHES + 1]]),
            second_kind: face[at::SECOND_KIND],
            second_texture: second_texture_of(face),
        }
    }

    pub fn put(&self, face: &mut FaceBytes) {
        face[at::KIND] = self.kind;
        store_textures(face, self.texture, self.second_texture);
        face[at::SWITCHES..at::SWITCHES + 2].copy_from_slice(&self.switches.to_le_bytes());
        face[at::SECOND_KIND] = self.second_kind;
    }

    /// The look with the texture changed: both triangles take it when the face has a second
    /// texture of its own.
    pub fn with_texture(mut self, texture: u16) -> Self {
        self.texture = texture;
        if self.second_texture != 0 {
            self.second_texture = texture;
        }
        self
    }

    /// The look with only the first picture changed (a second picture over it stays).
    pub fn with_first_texture(mut self, texture: u16) -> Self {
        self.texture = texture;
        self
    }

    /// The look with `texture` as the picture over the face's own, laid the way the face's own is.
    pub fn with_second(mut self, texture: u16) -> Self {
        self.second_texture = texture;
        self.second_kind = self.kind & 7;
        self
    }

    /// The look without a picture over the face's own.
    pub fn without_second(mut self) -> Self {
        self.second_texture = 0;
        self.second_kind = 0;
        self
    }

    /// The look with `bits` of the switches set.
    pub fn with_switches(mut self, set: u16, clear: u16) -> Self {
        self.switches = (self.switches & !clear) | set;
        self
    }
}

/// A face the editor adds: its look, the numbers of its corner points (a triangle's fourth names
/// the third) and the light bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedFace {
    pub look: Look,
    pub points: [u32; 4],
    pub lights: [u8; 4],
    pub fog: [u8; 4],
    pub back_lights: [u8; 4],
    pub back_fog: [u8; 4],
    /// For an object standing on the course (not a drawn face): its whole record, which the look
    /// and the light rows then have no part in; every corner names the point it stands at.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "marker_hex")]
    pub marker: Option<FaceBytes>,
    /// Where its corners lie on its picture, when it carries picture corners of its own (a piece
    /// the knife cut out of a face: see `extended_course::PictureCorners`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<PictureCorners>,
    /// Where its corners lie on its picture over its own, when that picture has corners of its own
    /// (else it is laid by `picture`, or by its texture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_picture: Option<PictureCorners>,
}

/// The marker's record in the list's file: its bytes in hexadecimal.
mod marker_hex {
    use super::{FACE, FaceBytes};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &Option<FaceBytes>, s: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(bytes) => {
                let text: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                s.serialize_str(&text)
            }
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<FaceBytes>, D::Error> {
        let Some(text) = Option::<String>::deserialize(d)? else {
            return Ok(None);
        };
        if text.len() != FACE * 2 || !text.is_ascii() {
            return Err(serde::de::Error::custom(format!(
                "an object's record is {} hexadecimal digits",
                FACE * 2
            )));
        }
        let bytes = rc2k_program::hex::hex_to_array(&text).ok_or_else(|| {
            serde::de::Error::custom("an object's record has a non-hexadecimal digit")
        })?;
        Ok(Some(bytes))
    }
}

/// Where an object's record keeps its yaw (a turn is 256) and the ground face it stands on.
pub const OBJECT_YAW: usize = 8;
pub const OBJECT_GROUND: usize = 0x3C;
/// Where an object's record keeps how far it leans (a turn is 256) and the heading of the line it
/// leans about (a turn is 256): a record of no lean leaves both 0.
pub const OBJECT_LEAN: usize = 0xC;
pub const OBJECT_LEAN_HEADING: usize = 0x10;
/// Where an object's record keeps its size, in sixteenths of the model as it is modelled.
pub const OBJECT_SIZE: usize = 0x18;
/// Where an object's record keeps how far it stands from its point (three whole numbers, 16.16
/// fixed point): the game's stages leave it 0, a race moves it when a car knocks the object.
pub const OBJECT_SHIFT: usize = 0x30;

/// The yaw an object's record has (a turn is 256).
pub fn object_yaw(record: &FaceBytes) -> u8 {
    record[OBJECT_YAW]
}

/// The ground face an object's record says it stands on.
pub fn object_ground(record: &FaceBytes) -> u32 {
    u32::from_le_bytes([
        record[OBJECT_GROUND],
        record[OBJECT_GROUND + 1],
        record[OBJECT_GROUND + 2],
        record[OBJECT_GROUND + 3],
    ])
}

/// The record of an object turned to `yaw`.
pub fn turned_object(record: &FaceBytes, yaw: u8) -> FaceBytes {
    let mut turned = *record;
    turned[OBJECT_YAW] = yaw;
    turned
}

/// The object slots after the stage table's own (the course's table gets kinds of models there: an
/// object a mod's program puts for a model no stage has takes one).
const EXTRA_SLOTS: [std::ops::RangeInclusive<u8>; 6] = [
    0x41..=0x4F,
    0xAB..=0xAB,
    0xBF..=0xBF,
    0xD3..=0xD3,
    0xE7..=0xE7,
    0xFB..=0xFB,
];

/// Whether object slot `slot` is one of the slots past the game's own (past `0x64`) that a built
/// course's objects borrow from the blocks of cars the race does not hold: such an object stands on
/// the course like any other and has no car.
pub fn is_borrowed_slot(slot: u32) -> bool {
    slot > LAST_DESCRIBED_SLOT
        && EXTRA_SLOTS
            .iter()
            .any(|slots| u8::try_from(slot).is_ok_and(|s| slots.contains(&s)))
}

/// The last object slot the game's own courses draw a described object from.
pub const LAST_DESCRIBED_SLOT: u32 = 0x64;

/// Whether a record is an object standing on the course.
pub fn is_object(face: &FaceBytes) -> bool {
    face[0] == MARKER
        && ((FIRST_OBJECT..=LAST_OBJECT).contains(&face[1])
            || EXTRA_SLOTS.iter().any(|slots| slots.contains(&face[1])))
}

impl AddedFace {
    /// A face with `look` over `points`, taking the light rows of `like` (a face of the stage
    /// that is lit the way the new one should be) or the game's plain ones.
    pub fn new(look: Look, points: [u32; 4], like: Option<&FaceBytes>) -> Self {
        let row = |from: usize, plain: u8| -> [u8; 4] {
            like.map_or([plain; 4], |f| {
                [f[from], f[from + 1], f[from + 2], f[from + 3]]
            })
        };
        Self {
            look,
            points,
            lights: row(at::LIGHTS, NO_LIGHT),
            fog: row(at::FOG, 0),
            back_lights: row(at::BACK_LIGHTS, 0),
            back_fog: row(at::BACK_FOG, 0),
            marker: None,
            picture: None,
            over_picture: None,
        }
    }

    /// A new object: a copy of the record `like` (an object of the same slot the stage has) set
    /// at `point` with `yaw`, standing on the ground face `ground`.
    pub fn object(like: &FaceBytes, point: u32, yaw: u8, ground: u32) -> Self {
        let mut record = *like;
        record[4..8].copy_from_slice(&point.to_le_bytes());
        record[OBJECT_YAW] = yaw;
        record[OBJECT_GROUND..OBJECT_GROUND + 4].copy_from_slice(&ground.to_le_bytes());
        Self::of(&record)
    }

    /// How many corners name points: one for an object, three for a triangle, else four.
    pub fn corners(&self) -> usize {
        if self.marker.is_some() {
            1
        } else if self.is_triangle() {
            3
        } else {
            4
        }
    }

    /// Whether the face is a triangle (its fourth corner names its third).
    pub fn is_triangle(&self) -> bool {
        self.points[3] == self.points[2]
    }

    /// The face's record.
    pub fn to_bytes(&self) -> FaceBytes {
        if let Some(record) = self.marker {
            return record;
        }
        let mut face = [0u8; FACE];
        self.look.put(&mut face);
        for (k, p) in self.points.iter().enumerate() {
            face[at::CORNERS + 4 * k..at::CORNERS + 4 * k + 4].copy_from_slice(&p.to_le_bytes());
        }
        for (from, row) in [
            (at::LIGHTS, self.lights),
            (at::FOG, self.fog),
            (at::BACK_LIGHTS, self.back_lights),
            (at::BACK_FOG, self.back_fog),
        ] {
            face[from..from + 4].copy_from_slice(&row);
        }
        face
    }

    /// The added face a record is.
    pub fn of(face: &FaceBytes) -> Self {
        if is_object(face) {
            return Self {
                look: Look::default(),
                points: [dword(face, at::CORNERS); 4],
                lights: [0; 4],
                fog: [0; 4],
                back_lights: [0; 4],
                back_fog: [0; 4],
                marker: Some(*face),
                picture: None,
                over_picture: None,
            };
        }
        let row = |from: usize| [face[from], face[from + 1], face[from + 2], face[from + 3]];
        Self {
            look: Look::of(face),
            points: std::array::from_fn(|k| dword(face, at::CORNERS + 4 * k)),
            lights: row(at::LIGHTS),
            fog: row(at::FOG),
            back_lights: row(at::BACK_LIGHTS),
            back_fog: row(at::BACK_FOG),
            marker: None,
            picture: None,
            over_picture: None,
        }
    }

    /// The added face face `n` of `image` is: its record, with the picture corners it carries.
    pub fn of_image(image: &super::image::CourseImage, n: usize) -> Option<Self> {
        let face = image.faces.get(n)?;
        let key = n as u32;
        Some(Self {
            picture: image.pictures.get(&key).copied(),
            over_picture: image
                .pictures
                .get(&(key | crate::race::extended_course::OVER_PICTURE))
                .copied(),
            ..Self::of(face)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_read_and_put_back() {
        let mut face = [0u8; FACE];
        let look = Look {
            kind: 8,
            texture: 157,
            switches: 0x0480,
            second_kind: 3,
            second_texture: 9,
        };
        look.put(&mut face);
        assert_eq!(Look::of(&face), look);
        assert_eq!(face[2..4], [0x80, 0x04]);
        // A texture change follows the second triangle only where it has one.
        assert_eq!(look.with_texture(5).second_texture, 5);
        let plain = Look {
            second_texture: 0,
            ..look
        };
        assert_eq!(plain.with_texture(5).second_texture, 0);
        assert_eq!(look.with_switches(WALL_A, 0x80).switches, 0x0400);
    }

    #[test]
    fn an_added_face_round_trips_through_its_record() {
        let look = Look {
            kind: 8,
            texture: 3,
            switches: NOT_DRIVEN_ON,
            ..Look::default()
        };
        let face = AddedFace::new(look, [10, 11, 12, 13], None);
        assert!(!face.is_triangle());
        assert_eq!(face.lights, [NO_LIGHT; 4]);
        let bytes = face.to_bytes();
        assert_eq!(AddedFace::of(&bytes), face);
        let triangle = AddedFace::new(look, [10, 11, 12, 12], Some(&bytes));
        assert!(triangle.is_triangle());
        assert_eq!(triangle.lights, face.lights);
    }

    #[test]
    fn the_slots_a_built_course_borrows_are_the_ones_past_the_games_own_drawn_range() {
        for slot in [0xAB, 0xBF, 0xD3, 0xE7, 0xFB] {
            assert!(is_borrowed_slot(slot), "{slot:#x}");
        }
        // Slots the game's own objects (and the table's extension below the cars) use are not.
        for slot in [0, 0x37, 0x41, 0x4F, 0x50, 0x64, 0xAA, 0xAC, 0x100] {
            assert!(!is_borrowed_slot(slot), "{slot:#x}");
        }
    }
}
