//! The system textures' pictures: which picture a texture wants and whether it is loaded, the
//! picture's file names (`tx<number>.pcx`, four decimal digits, and the one numbered one
//! higher) and folder, and the size a picture is read at.

use crate::scene::textures::{PictureFolder, picture_folder};

/// The four characters of a picture's number as they go into its name: its decimal digits, the
/// thousands a letter from 10000 on (`scene::objects::number_digits`).
pub fn digits(number: u32) -> [u8; 4] {
    super::objects::number_digits(number)
}

/// The folders' names in the work block, in order: `files\a`, `files\m`, `files\b`,
/// `files\b\gravel`, `files\g\frnt`, `files\s\extr`.
pub const FOLDERS: usize = 6;
/// The gravel folder's place among them.
pub const GRAVEL: usize = 3;

/// The digits written into each folder's name and second name (`None`: left as it is). Kept:
/// the `files\m` name gets its third digit twice and the `files\s\extr` second name keeps
/// its `xxxx`.
pub fn names(number: u32) -> [([u8; 4], Option<[u8; 4]>); FOLDERS] {
    let (first, second) = (digits(number), digits(number.wrapping_add(1)));
    std::array::from_fn(|n| {
        let mut name = first;
        if n == 1 {
            name[3] = name[2];
        }
        (name, (n != 5).then_some(second))
    })
}

/// A folder's place among the names.
pub fn folder_place(folder: PictureFolder) -> usize {
    match folder {
        PictureFolder::A => 0,
        PictureFolder::M => 1,
        PictureFolder::B => 2,
        PictureFolder::Front => 4,
        PictureFolder::Extra => 5,
    }
}

/// The car a picture 1000 ..= 1999 is for: the texture less the cars' first texture, over 8,
/// when that is under the cars' count. Both are asked for only for such a picture.
pub fn picture_car(
    number: u32,
    texture: u32,
    first_car_texture: impl FnOnce() -> u32,
    cars: impl FnOnce() -> u32,
) -> Option<u32> {
    if !(1000..2000).contains(&number) {
        return None;
    }
    texture_car(texture, first_car_texture(), cars())
}

/// The car of a race of `cars` cars whose texture `texture` is, eight a car from `first_car_texture` on.
pub fn texture_car(texture: u32, first_car_texture: u32, cars: u32) -> Option<u32> {
    let car = texture.wrapping_sub(first_car_texture) >> 3;
    (car < cars).then_some(car)
}

/// Whether a car's gravel value (3 or more) takes its picture from `files\b\gravel` when
/// the file is there.
pub fn takes_gravel(gravel: u32) -> bool {
    gravel.wrapping_sub(3) as i32 >= 0
}

/// The folder of a picture: by its number, or the gravel one.
pub fn folder(number: u32, gravel: bool) -> usize {
    if gravel {
        GRAVEL
    } else {
        folder_place(picture_folder(number))
    }
}

/// No picture: what a texture's place or a kind's picture holds when it wants none.
pub const NONE: u32 = u32::MAX;

/// The picture to load into a texture, unless it wants none (`NONE` or 0) or holds it already
/// (`loaded` asked only then).
pub fn changed_picture(wanted: u32, loaded: impl FnOnce() -> u32) -> Option<u32> {
    (wanted != NONE && wanted != 0 && wanted != loaded()).then_some(wanted)
}

/// The picture a kind's first texture wants (its kind's picture, 0 made `NONE`).
pub fn kind_picture(picture: u32) -> u32 {
    if picture == 0 { NONE } else { picture }
}

/// The size (height, width) a picture is read at: 0x100 square for picture 0x3DE and
/// 0x706 .. 0x7CF, else the scene's.
pub fn read_size(picture: u32, scene: [u32; 2]) -> [u32; 2] {
    if picture == 0x3DE || (0x706..=0x7CF).contains(&picture) {
        [0x100, 0x100]
    } else {
        [scene[1], scene[0]]
    }
}

/// The bytes of a PCX file's head that `pcx_size` reads.
pub const PCX_HEAD: usize = 12;

/// The size (width, height) a PCX file's head gives (its first `PCX_HEAD` bytes or more); `None`
/// for one that is not a PCX's.
pub fn pcx_size(head: &[u8]) -> Option<(u32, u32)> {
    const MAKER: u8 = 0x0A;
    if head.len() < PCX_HEAD || head[0] != MAKER {
        return None;
    }
    let word = |at: usize| u32::from(u16::from_le_bytes([head[at], head[at + 1]]));
    let (width, height) = (
        word(8).checked_sub(word(4))? + 1,
        word(10).checked_sub(word(6))? + 1,
    );
    Some((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pcx_head_gives_its_size() {
        let mut head = [0u8; PCX_HEAD];
        head[0] = 0x0A;
        head[8..12].copy_from_slice(&[127, 0, 127, 0]);
        assert_eq!(pcx_size(&head), Some((128, 128)));
        head[4..6].copy_from_slice(&[1, 0]);
        head[8..10].copy_from_slice(&[0, 1]);
        assert_eq!(pcx_size(&head), Some((256, 128)));
        assert_eq!(pcx_size(&head[..PCX_HEAD - 1]), None);
        head[0] = 0x89;
        assert_eq!(pcx_size(&head), None);
        // Edges the wrong way round are no size.
        let mut wrong = [0u8; PCX_HEAD];
        wrong[0] = 0x0A;
        wrong[4] = 9;
        assert_eq!(pcx_size(&wrong), None);
    }

    #[test]
    fn pictures() {
        assert_eq!(&digits(1234), b"1234");
        assert_eq!(&digits(10_000), b"a000");
        assert_eq!(&digits(32_767), b"w767");
        let n = names(900);
        assert_eq!((&n[0].0, n[0].1), (b"0900", Some(*b"0901")));
        assert_eq!(&n[1].0, b"0900");
        assert_eq!(&names(1234)[1].0, b"1233");
        assert_eq!(n[5].1, None);
        assert_eq!(
            (folder(900, false), folder(901, false), folder(902, false)),
            (1, 1, 0)
        );
        assert_eq!(
            (
                folder(1500, false),
                folder(2999, false),
                folder(3000, false)
            ),
            (2, 4, 5)
        );
        assert_eq!(folder(1500, true), GRAVEL);
        let car = |number, texture| picture_car(number, texture, || 0x100, || 4);
        assert_eq!(car(1500, 0x118), Some(3));
        assert_eq!(car(1500, 0x120), None);
        assert_eq!(car(1500, 0xF8), None);
        assert_eq!(
            picture_car(999, 0x100, || unreachable!(), || unreachable!()),
            None
        );
        assert!(takes_gravel(3) && !takes_gravel(2) && !takes_gravel(0x8000_0003));
        // By the sign of the difference: 0x80000002 less 3 is positive.
        assert!(takes_gravel(0x8000_0002));
        assert_eq!(changed_picture(5, || 6), Some(5));
        assert_eq!(changed_picture(5, || 5), None);
        assert_eq!(changed_picture(0, || unreachable!()), None);
        assert_eq!(changed_picture(u32::MAX, || unreachable!()), None);
        assert_eq!((kind_picture(0), kind_picture(7)), (u32::MAX, 7));
        assert_eq!(read_size(0x3DE, [640, 480]), [0x100, 0x100]);
        assert_eq!(read_size(0x7D0, [640, 480]), [480, 640]);
    }
}
