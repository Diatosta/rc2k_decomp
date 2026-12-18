//! The eyedropper's rules: what a face's whole look is, and how it is given to other faces. A look
//! is the picture (the texture's entry, which also holds its repeat and mirror), how the picture
//! lies on the face (the type byte's low bits), the corner lights and the switches. The faces that
//! take it get only the parts the player left ticked.

use super::image::{FaceBytes, is_drawn};
use super::look::{Look, lights_of};

/// The low bits of a type byte: how the picture is turned on the face.
const LAY_BITS: u8 = 7;

/// A look taken from a drawn face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub look: Look,
    pub lights: [u8; 4],
}

impl Taken {
    /// The look of a drawn face; `None` for anything else.
    pub fn of(face: &FaceBytes) -> Option<Self> {
        is_drawn(face).then(|| Self {
            look: Look::of(face),
            lights: lights_of(face),
        })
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
}

impl Parts {
    pub const ALL: Parts = Parts {
        picture: true,
        lay: true,
        light: true,
        switches: true,
    };
    /// Only the picture, as Ctrl+T gives it: a picture over the face's own stays.
    pub const PICTURE_ONLY: Parts = Parts {
        picture: true,
        lay: false,
        light: false,
        switches: false,
    };
    /// What the first click of the eyedropper gives to start with: everything but the switches
    /// (making a ground face solid by a stray click is not wanted).
    pub const DEFAULT: Parts = Parts {
        picture: true,
        lay: true,
        light: true,
        switches: false,
    };

    pub fn is_empty(self) -> bool {
        !(self.picture || self.lay || self.light || self.switches)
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
    if kind == 0 {
        return Some(0);
    }
    let at = kinds.into_iter().skip(1).position(|k| k == kind)? + 1;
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
        let mut marker = [0u8; 0x40];
        marker[0] = super::super::image::MARKER;
        assert!(Taken::of(&marker).is_none());
    }
}
