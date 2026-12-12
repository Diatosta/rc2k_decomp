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
            if parts.lay {
                now.second_texture = self.look.second_texture;
            }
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

    /// The corner lights a face that has `before` gets.
    pub fn lights_given(&self, before: [u8; 4], parts: Parts) -> [u8; 4] {
        if parts.light { self.lights } else { before }
    }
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
