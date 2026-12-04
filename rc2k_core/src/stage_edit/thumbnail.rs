//! A texture's thumbnail for the editor's texture browser: the part of its picture the texture is,
//! shrunk to fit a small square, and where each thumbnail lives in the pages (atlases) they are kept
//! in on the graphics side.

use crate::gfx::big_picture::{BigPicture, resample};

/// The side of a thumbnail's cell, in pixels.
pub const SIDE: u32 = 64;
/// The side of one page of thumbnails.
pub const PAGE_SIDE: u32 = 1024;
const PER_ROW: usize = (PAGE_SIDE / SIDE) as usize;
/// How many thumbnails a page holds.
pub const PER_PAGE: usize = PER_ROW * PER_ROW;
/// The widest and highest a game texture's picture is: a larger file is a replacement for one
/// of this size, which the texture's corners are scaled to.
const SHEET_SIDE: u32 = 256;
/// The bytes of the start of an info record the corners take (four pairs of 16-bit numbers).
const CORNER_BYTES: usize = 16;

/// The page and the top left corner (in pixels) of thumbnail number `index`.
pub fn cell(index: usize) -> (usize, u32, u32) {
    let at = index % PER_PAGE;
    (
        index / PER_PAGE,
        (at % PER_ROW) as u32 * SIDE,
        (at / PER_ROW) as u32 * SIDE,
    )
}

/// The part of a picture a texture is, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The part of a picture of `picture` pixels that the info record `record` names (its four
/// corners, in 256ths of a pixel), or `None` for a record that names nothing or lies outside the
/// picture. A picture larger than a game picture is a replacement of one: the corners are scaled to it.
pub fn region(record: &[u8], picture: (u32, u32)) -> Option<Region> {
    let corners: Vec<u32> = record
        .get(..CORNER_BYTES)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| u32::from(u16::from_le_bytes(b)))
        .collect();
    if corners.iter().all(|&c| c == 0) || picture.0 == 0 || picture.1 == 0 {
        return None;
    }
    let (us, vs): (Vec<u32>, Vec<u32>) = (
        corners.iter().step_by(2).copied().collect(),
        corners.iter().skip(1).step_by(2).copied().collect(),
    );
    let scale = |side: u32| side.div_ceil(SHEET_SIDE.min(side)).max(1);
    let (sx, sy) = (scale(picture.0), scale(picture.1));
    let span = |values: &[u32], scale: u32, limit: u32| {
        let first = (values.iter().min().copied()? >> 8) * scale;
        let last = ((values.iter().max().copied()? >> 8) + 1) * scale;
        (first < limit).then(|| (first, last.min(limit) - first))
    };
    let (x, width) = span(&us, sx, picture.0)?;
    let (y, height) = span(&vs, sy, picture.1)?;
    Some(Region {
        x,
        y,
        width,
        height,
    })
}

/// The thumbnail of `region` of `picture`: `SIDE` x `SIDE` pixels of red, green, blue and alpha
/// bytes, the region kept in shape and centred, with nothing (transparent) round it.
pub fn thumbnail(picture: &BigPicture, region: Region) -> Vec<u8> {
    let mut crop = BigPicture {
        width: region.width,
        height: region.height,
        pixels: Vec::with_capacity((region.width * region.height) as usize),
    };
    for row in region.y..region.y + region.height {
        let start = (row * picture.width + region.x) as usize;
        crop.pixels
            .extend_from_slice(&picture.pixels[start..start + region.width as usize]);
    }
    let longest = region.width.max(region.height).max(1);
    let fit = |side: u32| (side * SIDE / longest).clamp(1, SIDE);
    let (width, height) = (fit(region.width), fit(region.height));
    let small = resample(&crop, width, height);
    let mut out = vec![0u8; (SIDE * SIDE * 4) as usize];
    let (left, top) = ((SIDE - width) / 2, (SIDE - height) / 2);
    for y in 0..height {
        for x in 0..width {
            let p = small[(y * width + x) as usize];
            let at = (((top + y) * SIDE + left + x) * 4) as usize;
            out[at..at + 4].copy_from_slice(&[
                (p >> 16) as u8,
                (p >> 8) as u8,
                p as u8,
                (p >> 24) as u8,
            ]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(corners: [u16; 8]) -> Vec<u8> {
        let mut bytes: Vec<u8> = corners.iter().flat_map(|c| c.to_le_bytes()).collect();
        bytes.resize(0x80, 0);
        bytes
    }

    #[test]
    fn a_cell_is_found_by_its_number_page_after_page() {
        assert_eq!(cell(0), (0, 0, 0));
        assert_eq!(cell(1), (0, SIDE, 0));
        assert_eq!(cell(16), (0, 0, SIDE));
        assert_eq!(cell(PER_PAGE - 1), (0, PAGE_SIDE - SIDE, PAGE_SIDE - SIDE));
        assert_eq!(cell(PER_PAGE), (1, 0, 0));
        assert_eq!(cell(PER_PAGE + 17), (1, SIDE, SIDE));
    }

    #[test]
    fn a_texture_is_the_part_its_corners_name() {
        // The second texture on a 256 sheet: pixels 128 to 255 across, 0 to 127 down.
        let r = record([33024, 256, 65279, 256, 33024, 32511, 65279, 32511]);
        assert_eq!(
            region(&r, (256, 256)),
            Some(Region {
                x: 129,
                y: 1,
                width: 126,
                height: 126
            })
        );
        // The whole picture.
        let whole = record([0, 0, 32768, 0, 0, 32768, 32768, 32768]);
        assert_eq!(
            region(&whole, (128, 128)),
            Some(Region {
                x: 0,
                y: 0,
                width: 128,
                height: 128
            })
        );
    }

    #[test]
    fn a_record_with_nothing_or_outside_the_picture_has_no_region() {
        assert_eq!(region(&record([0; 8]), (256, 256)), None);
        assert_eq!(region(&[0; 4], (256, 256)), None);
        let outside = record([40000, 0, 41000, 0, 40000, 100, 41000, 100]);
        assert_eq!(region(&outside, (128, 128)), None);
        assert_eq!(region(&whole_record(), (0, 0)), None);
    }

    fn whole_record() -> Vec<u8> {
        record([0, 0, 32768, 0, 0, 32768, 32768, 32768])
    }

    #[test]
    fn a_replacement_of_twice_the_size_scales_the_corners() {
        let r = record([0, 0, 32511, 0, 0, 32511, 32511, 32511]);
        let got = region(&r, (512, 512)).unwrap();
        assert_eq!((got.x, got.y, got.width, got.height), (0, 0, 254, 254));
    }

    #[test]
    fn a_thumbnail_keeps_the_shape_and_is_centred() {
        // 8 wide, 2 high, all opaque red: a strip 64 x 16 in the middle of the cell.
        let picture = BigPicture {
            width: 8,
            height: 2,
            pixels: vec![0xFFFF_0000; 16],
        };
        let out = thumbnail(
            &picture,
            Region {
                x: 0,
                y: 0,
                width: 8,
                height: 2,
            },
        );
        assert_eq!(out.len(), (SIDE * SIDE * 4) as usize);
        let at = |x: u32, y: u32| &out[((y * SIDE + x) * 4) as usize..][..4];
        assert_eq!(at(0, 0), [0, 0, 0, 0]);
        assert_eq!(at(10, SIDE / 2), [255, 0, 0, 255]);
        assert_eq!(at(10, SIDE - 1), [0, 0, 0, 0]);
    }
}
