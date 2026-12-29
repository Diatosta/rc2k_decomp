//! The picture over a face's own: a drawn face may carry a second picture, laid over the first as
//! the first is, that shows through by an opacity at each of the face's four corners (0 clear
//! .. 255 full; a face whose four are 0 shows none). The opacities are the bytes at 0x22 .. 0x25;
//! the last of them is also the face's flags byte, whose way bits stay the face's own (so the
//! opacity there is within a few of what is asked).

use super::image::FaceBytes;

/// Where the four corners' opacities are.
const AT: usize = 0x22;
/// The bits of the flags byte (the fourth opacity's byte) that name the one direction a face is for.
pub const WAY_BITS: u8 = 0x06;
/// The opacity of a corner that shows the picture whole.
pub const OPAQUE: u8 = 0xFF;

/// The opacity of a face's four corners as the face keeps it (the fourth without the way bits).
pub fn opacity_of(face: &FaceBytes) -> [u8; 4] {
    let mut o: [u8; 4] = std::array::from_fn(|k| face[AT + k]);
    o[3] &= !WAY_BITS;
    o
}

/// Puts the opacity of a face's four corners; the face's way bits stay.
pub fn put_opacity(face: &mut FaceBytes, opacity: [u8; 4]) {
    let way = face[AT + 3] & WAY_BITS;
    face[AT..AT + 4].copy_from_slice(&opacity);
    face[AT + 3] = (face[AT + 3] & !WAY_BITS) | way;
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn the_flags_of_the_fourth_byte_stay() {
        let mut face = [0u8; 0x40];
        face[0x25] = 0x04;
        put_opacity(&mut face, [1, 2, 3, 0xFF]);
        assert_eq!(&face[0x22..0x26], &[1, 2, 3, 0xF9 | 0x04]);
        assert_eq!(opacity_of(&face), [1, 2, 3, 0xF9]);
    }
}
