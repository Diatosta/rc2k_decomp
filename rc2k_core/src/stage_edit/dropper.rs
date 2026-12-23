//! The eyedropper's rules: what a face's whole look is, and how it is given to other faces. A look
//! is the picture (the texture's entry, which also holds its repeat and mirror), how the picture
//! lies on the face (the type byte's low bits, or the face's own picture corners), the picture over
//! it with its opacity at the four corners, the corner lights and the switches. The faces that
//! take it get only the parts the player left ticked.
//!
//! The values a face keeps at each of its four corners (the lights, the opacity of the picture
//! over) are given corner for corner: corner k of a face that takes them gets the taken face's
//! corner k. The picture over is given laid in the taken face's corner order, so corner k of both
//! faces shows the same corner of that picture and its opacity follows the picture: a fade across
//! a strip carries on along faces that lie the same way.

use super::image::{CourseImage, is_drawn};
use super::look::{Look, lights_of};
use super::over::opacity_of;
use super::placement::Record;
use crate::race::extended_course::{OVER_PICTURE, PictureCorners};

/// The low bits of a type byte: how the picture is turned on the face.
const LAY_BITS: u8 = 7;

/// A look taken from a drawn face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub look: Look,
    pub lights: [u8; 4],
    /// The opacity of the picture over the face's own at its four corners.
    pub opacity: [u8; 4],
    /// The face's own picture corners: its picture's, then the picture over's (none: laid by the
    /// texture's record).
    pub corners: [Option<PictureCorners>; 2],
    /// The record of the picture's texture entry when the entry is one of the course's own with a
    /// record of its own (its repeat and mirror among it); none for an entry laid by its kind's
    /// record.
    pub record: Option<Record>,
}

impl Taken {
    /// The look of the drawn face `face` of `image`; `None` for anything else. The entry's own
    /// record is not known here: `with_record` gives it.
    pub fn of(image: &CourseImage, face: u32) -> Option<Self> {
        let bytes = image.faces.get(face as usize).filter(|b| is_drawn(b))?;
        Some(Self {
            look: Look::of(bytes),
            lights: lights_of(bytes),
            opacity: opacity_of(bytes),
            corners: [
                image.pictures.get(&face).copied(),
                image.pictures.get(&(face | OVER_PICTURE)).copied(),
            ],
            record: None,
        })
    }

    /// The look with the record of its picture's texture entry.
    pub fn with_record(mut self, record: Option<Record>) -> Self {
        self.record = record;
        self
    }
}

/// Which parts of a taken look are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    /// The picture (its texture entry, with the repeat and mirror the entry holds), and the picture
    /// over it.
    pub picture: bool,
    /// How the picture lies on the face.
    pub lay: bool,
    /// The four corner lights.
    pub light: bool,
    /// The switches (solid wall, not driven on, wet, ...).
    pub switches: bool,
    /// The opacity of the picture over at the four corners (only when the taken face has a picture
    /// over, and only to faces that have one after the gift).
    pub opacity: bool,
}

impl Parts {
    pub const ALL: Parts = Parts {
        picture: true,
        lay: true,
        light: true,
        switches: true,
        opacity: true,
    };
    /// Only the picture, as Ctrl+T gives it: a picture over the face's own stays.
    pub const PICTURE_ONLY: Parts = Parts {
        picture: true,
        lay: false,
        light: false,
        switches: false,
        opacity: false,
    };
    /// What the first click of the eyedropper gives to start with: everything but the switches
    /// (making a ground face solid by a stray click is not wanted).
    pub const DEFAULT: Parts = Parts {
        picture: true,
        lay: true,
        light: true,
        switches: false,
        opacity: true,
    };

    pub fn is_empty(self) -> bool {
        !(self.picture || self.lay || self.light || self.switches || self.opacity)
    }
}

impl Taken {
    /// The look a face that has `before` gets. The picture replaces the first picture; the second
    /// (over the face's own) is replaced only when the lay is given with it, as the pair is one look
    /// (alone, a picture over the face's own stays). The lay turns the pictures the way the taken
    /// face's lie; the switches are the taken face's.
    pub fn given(&self, before: Look, parts: Parts) -> Look {
        let mut now = before;
        if parts.picture {
            now.texture = self.look.texture;
        }
        match self.over_given(parts) {
            OverGift::Stays => {}
            OverGift::TakenOff => now.second_texture = 0,
            OverGift::Given { texture, .. } => now.second_texture = texture,
        }
        if parts.lay {
            now.kind = (now.kind & !LAY_BITS) | (self.look.kind & LAY_BITS);
            now.second_kind = if now.second_texture == 0 {
                0
            } else {
                (now.second_kind & !LAY_BITS) | (self.look.second_kind & LAY_BITS)
            };
        }
        if parts.switches {
            now.switches = self.look.switches;
        }
        now
    }

    /// What becomes of the picture over a face's own when `parts` of the look are given: it is the
    /// taken face's (none there takes it off) when the picture and the lay are given together, as
    /// the pair is one look; otherwise the face keeps its own.
    pub fn over_given(&self, parts: Parts) -> OverGift {
        if !(parts.picture && parts.lay) {
            return OverGift::Stays;
        }
        match self.look.second_texture {
            0 => OverGift::TakenOff,
            texture => OverGift::Given {
                texture,
                order: self.look.second_kind & LAY_BITS,
            },
        }
    }

    /// The look with its textures at the places `first` and `second` of the table (the same
    /// pictures in a course whose table is numbered otherwise).
    pub fn with_textures(mut self, first: u16, second: u16) -> Self {
        self.look.texture = first;
        self.look.second_texture = second;
        self
    }

    /// The corner lights a face that has `before` gets.
    pub fn lights_given(&self, before: [u8; 4], parts: Parts) -> [u8; 4] {
        if parts.light { self.lights } else { before }
    }

    /// Whether the opacity of the picture over is given at all: ticked, and the taken face has a
    /// picture over (a face with none has no opacity to give).
    pub fn gives_opacity(&self, parts: Parts) -> bool {
        parts.opacity && self.look.second_texture != 0
    }

    /// The opacity of the picture over a face whose look after the gift is `after` gets: the taken
    /// face's, corner for corner, when it is given and the face has a picture over after the gift;
    /// `None` leaves the face's own.
    pub fn opacity_given(&self, after: Look, parts: Parts) -> Option<[u8; 4]> {
        (self.gives_opacity(parts) && after.second_texture != 0).then_some(self.opacity)
    }

    /// What becomes of a face's own picture corners (its picture's, then the picture over's): the
    /// picture's are the taken face's (or none, laid by the texture's record) when the picture and
    /// the lay are given together, as the picture over is; the picture over's follow it (given
    /// with it, taken away with it).
    pub fn corners_given(&self, parts: Parts) -> [CornersGift; 2] {
        let first = if parts.picture && parts.lay {
            CornersGift::Become(self.corners[0])
        } else {
            CornersGift::Stays
        };
        let over = match self.over_given(parts) {
            OverGift::Stays => CornersGift::Stays,
            OverGift::TakenOff => CornersGift::Become(None),
            OverGift::Given { .. } => CornersGift::Become(self.corners[1]),
        };
        [first, over]
    }
}

/// What a gift does to a face's own picture corners (of its picture, or of the picture over it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornersGift {
    /// The face keeps its own, or none.
    Stays,
    /// The face's own become these (none: the picture is laid by its texture's record).
    Become(Option<PictureCorners>),
}

/// What a gift does to the picture over a face's own (its second texture).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverGift {
    /// The face keeps the picture over it that it has, or none.
    Stays,
    /// The picture over the face is taken off (the taken face has none).
    TakenOff,
    /// The taken face's picture over: its texture, laid in the corner order `order` (the low bits
    /// of the second type byte).
    Given { texture: u16, order: u8 },
}

/// The place in a table of textures (`kinds`, place 0 first) of the first texture of kind `kind`:
/// 0 for kind 0 (no texture), which place 0 stands for; `None` when the table has none of it.
pub fn slot_of_kind(kinds: impl IntoIterator<Item = u32>, kind: u32) -> Option<u16> {
    slot_of_entry(kinds.into_iter().map(|k| (k, None)), kind, None)
}

/// The place in a table of textures (`entries`, each a kind with its own record or none, place 0
/// first) of the texture of kind `kind`: with `record`, the entry of that kind with that record;
/// without, the first of the kind. 0 for kind 0 (no texture), which place 0 stands for; `None`
/// when the table has no such entry.
pub fn slot_of_entry(
    entries: impl IntoIterator<Item = (u32, Option<Record>)>,
    kind: u32,
    record: Option<Record>,
) -> Option<u16> {
    if kind == 0 {
        return Some(0);
    }
    let at = entries
        .into_iter()
        .skip(1)
        .position(|(k, r)| k == kind && (record.is_none() || r == record))?
        + 1;
    u16::try_from(at).ok()
}

/// Which paint keys count: X held paints and I held takes a look, but never with Ctrl held and
/// never while a grab (G) has the keys: there X locks the axis and the typed distance, Shift and
/// the rest belong to the grab. Returns (painting, taking).
pub fn paint_keys(x_held: bool, i_held: bool, ctrl: bool, grabbing: bool) -> (bool, bool) {
    let free = !ctrl && !grabbing;
    (x_held && free, i_held && free)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_grab_keeps_the_paint_keys_off() {
        assert_eq!(paint_keys(true, true, false, false), (true, true));
        assert_eq!(paint_keys(true, true, true, false), (false, false));
        assert_eq!(paint_keys(true, true, false, true), (false, false));
    }

    use super::*;

    fn look(kind: u8, texture: u16, switches: u16) -> Look {
        Look {
            kind,
            texture,
            switches,
            second_kind: 0,
            second_texture: 0,
        }
    }

    fn taken() -> Taken {
        Taken {
            look: look(0x0B, 51, 0xC00),
            lights: [255, 250, 240, 255],
            opacity: [120, 120, 255, 255],
            corners: [None, None],
            record: None,
        }
    }

    #[test]
    fn only_the_ticked_parts_are_given() {
        let before = look(0x08, 7, 0x80);
        let all = taken().given(before, Parts::ALL);
        assert_eq!(all, taken().look);
        let picture = taken().given(before, Parts::PICTURE_ONLY);
        assert_eq!(picture, look(0x08, 51, 0x80));
        let lay = taken().given(
            before,
            Parts {
                picture: false,
                lay: true,
                light: false,
                switches: false,
                opacity: false,
            },
        );
        assert_eq!(lay, look(0x0B, 7, 0x80));
        let switches = taken().given(
            before,
            Parts {
                picture: false,
                lay: false,
                light: false,
                switches: true,
                opacity: false,
            },
        );
        assert_eq!(switches, look(0x08, 7, 0xC00));
    }

    #[test]
    fn the_type_bytes_other_bits_stay() {
        let got = taken().given(look(0x08, 7, 0), Parts::DEFAULT);
        assert_eq!(got.kind & !7, 0x08);
        let taken = Taken {
            look: look(0x02, 9, 0),
            ..taken()
        };
        assert_eq!(taken.given(look(0x0D, 7, 0), Parts::DEFAULT).kind, 0x0A);
    }

    #[test]
    fn a_picture_over_the_face_stays_when_only_the_picture_is_given() {
        let mut before = look(0, 7, 0);
        before.second_texture = 99;
        let got = taken().given(before, Parts::PICTURE_ONLY);
        assert_eq!((got.texture, got.second_texture), (51, 99));
        let got = taken().given(before, Parts::ALL);
        assert_eq!((got.texture, got.second_texture), (51, 0));
        assert_eq!(got.second_kind, 0);
    }

    #[test]
    fn the_picture_over_goes_with_the_picture_and_the_lay_only() {
        let none = taken();
        assert_eq!(none.over_given(Parts::PICTURE_ONLY), OverGift::Stays);
        assert_eq!(none.over_given(Parts::DEFAULT), OverGift::TakenOff);
        let lay_only = Parts {
            picture: false,
            ..Parts::DEFAULT
        };
        assert_eq!(none.over_given(lay_only), OverGift::Stays);
        let mut over = taken();
        over.look.second_texture = 7;
        over.look.second_kind = 0x0E;
        assert_eq!(
            over.over_given(Parts::ALL),
            OverGift::Given {
                texture: 7,
                order: 6
            }
        );
        // The plain stage's gift agrees: the face that had an over of its own gets the taken one,
        // laid as it lies on the taken face.
        let mut before = look(0x01, 3, 0);
        before.second_texture = 9;
        before.second_kind = 0x01;
        let got = over.given(before, Parts::DEFAULT);
        assert_eq!((got.texture, got.second_texture), (51, 7));
        assert_eq!(got.second_kind & 7, 6);
    }

    #[test]
    fn a_texture_is_found_again_by_its_kind() {
        let table = [7, 2992, 3004, 2992];
        assert_eq!(slot_of_kind(table, 2992), Some(1));
        assert_eq!(slot_of_kind(table, 3004), Some(2));
        assert_eq!(slot_of_kind(table, 0), Some(0));
        // Place 0 is no texture whatever kind the table lists there.
        assert_eq!(slot_of_kind(table, 7), None);
        assert_eq!(slot_of_kind(table, 55), None);
        let moved = taken().with_textures(3, 9);
        assert_eq!((moved.look.texture, moved.look.second_texture), (3, 9));
        assert_eq!(moved.lights, taken().lights);
    }

    #[test]
    fn lights_come_only_when_ticked() {
        let before = [1, 2, 3, 4];
        assert_eq!(taken().lights_given(before, Parts::PICTURE_ONLY), before);
        assert_eq!(taken().lights_given(before, Parts::ALL), taken().lights);
    }

    #[test]
    fn a_marker_has_no_look_to_take() {
        let mut image = super::super::image::tests::straight(2, 10, 10);
        image.faces[0][0] = super::super::image::MARKER;
        assert!(Taken::of(&image, 0).is_none());
        assert!(Taken::of(&image, 99).is_none());
    }

    /// The owner's case: a face with a picture over whose opacity fades from 120 to 255 across it.
    fn faded() -> Taken {
        let mut t = taken();
        t.look.second_texture = 115;
        t.look.second_kind = 0x03;
        t.opacity = [120, 255, 255, 120];
        t
    }

    #[test]
    fn the_opacity_goes_corner_for_corner_to_faces_with_a_picture_over() {
        let before = look(0x08, 22, 0);
        // The picture over is given with the picture and the lay: the faces get its opacity.
        let after = faded().given(before, Parts::DEFAULT);
        assert_eq!(after.second_texture, 115);
        assert_eq!(
            faded().opacity_given(after, Parts::DEFAULT),
            Some([120, 255, 255, 120])
        );
        // Unticked, the faces keep theirs.
        let off = Parts {
            opacity: false,
            ..Parts::DEFAULT
        };
        assert_eq!(faded().opacity_given(after, off), None);
        // A taken face with no picture over has no opacity to give, whatever is ticked.
        assert!(!taken().gives_opacity(Parts::ALL));
        assert_eq!(taken().opacity_given(after, Parts::ALL), None);
        // Opacity alone goes to a face that keeps a picture over of its own, not to one with none.
        let only = Parts {
            picture: false,
            lay: false,
            light: false,
            switches: false,
            opacity: true,
        };
        let mut own = before;
        own.second_texture = 9;
        let kept = faded().given(own, only);
        assert_eq!(kept.second_texture, 9);
        assert_eq!(faded().opacity_given(kept, only), Some(faded().opacity));
        assert_eq!(
            faded().opacity_given(faded().given(before, only), only),
            None
        );
        assert!(!only.is_empty());
    }

    #[test]
    fn own_picture_corners_go_with_the_picture_and_the_lay() {
        let cut = [[1, 2], [3, 4], [5, 6], [7, 8]];
        let over = [[9, 9], [8, 8], [7, 7], [6, 6]];
        let mut t = faded();
        t.corners = [Some(cut), Some(over)];
        assert_eq!(
            t.corners_given(Parts::DEFAULT),
            [
                CornersGift::Become(Some(cut)),
                CornersGift::Become(Some(over))
            ]
        );
        assert_eq!(
            t.corners_given(Parts::PICTURE_ONLY),
            [CornersGift::Stays, CornersGift::Stays]
        );
        // A taken face laid by its records takes a face's own corners away; with no picture over
        // the over's corners go with it.
        assert_eq!(
            taken().corners_given(Parts::ALL),
            [CornersGift::Become(None), CornersGift::Become(None)]
        );
    }

    #[test]
    fn a_look_is_taken_with_its_opacity_and_corners() {
        let mut image = super::super::image::tests::straight(4, 10, 10);
        let face = 1u32;
        let first = crate::race::faces::texture_of(&image.faces[1]);
        crate::race::faces::store_textures(&mut image.faces[1], first, 7);
        super::super::over::put_opacity(&mut image.faces[1], [120, 255, 255, 120]);
        let cut = [[1, 2], [3, 4], [5, 6], [7, 8]];
        image.pictures.insert(face | OVER_PICTURE, cut);
        let got = Taken::of(&image, face).expect("a drawn face");
        assert_eq!(got.opacity[..3], [120, 255, 255]);
        assert_eq!(got.corners, [None, Some(cut)]);
        assert_eq!(got.look.second_texture, 7);
        let record = [5u8; 0x80];
        assert_eq!(got.with_record(Some(record)).record, Some(record));
    }

    #[test]
    fn an_entry_with_its_own_record_is_found_again_by_kind_and_record() {
        let (plain, mirrored) = ([1u8; 0x80], [2u8; 0x80]);
        let table = [
            (0, None),
            (2992, None),
            (2992, Some(plain)),
            (2992, Some(mirrored)),
        ];
        assert_eq!(slot_of_entry(table, 2992, Some(mirrored)), Some(3));
        assert_eq!(slot_of_entry(table, 2992, Some(plain)), Some(2));
        assert_eq!(slot_of_entry(table, 2992, None), Some(1));
        assert_eq!(slot_of_entry(table, 2992, Some([3u8; 0x80])), None);
    }
}
