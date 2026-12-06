//! A reference picture made ready for the screen: its pixels as RGBA bytes, shrunk by whole boxes
//! of pixels (each new pixel the average of the box it covers) when a side is more than a graphics
//! card is trusted with.

use crate::gfx::big_picture::BigPicture;

/// The longest side a picture is kept at, in pixels.
pub const MOST_SIDE: u32 = 4096;

/// A picture of RGBA bytes, rows from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// The picture as RGBA bytes with no side longer than `most`: the sides are divided by the same whole
/// number, the least that brings both within.
pub fn fitted(picture: &BigPicture, most: u32) -> Rgba {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let longest = picture.width.max(picture.height);
    let step = longest.div_ceil(most.max(1)).max(1) as usize;
    let (nw, nh) = (w.div_ceil(step).max(1), h.div_ceil(step).max(1));
    let mut bytes = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        for x in 0..nw {
            // The box: the pixels this one covers (the last may be narrower).
            let (x0, y0) = (x * step, y * step);
            let (x1, y1) = ((x0 + step).min(w), (y0 + step).min(h));
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for row in y0..y1 {
                for &p in &picture.pixels[row * w + x0..row * w + x1] {
                    // Colours weigh by their alpha, so that a clear pixel does not tint its box.
                    let a = u64::from(p >> 24);
                    sum[0] += u64::from((p >> 16) & 0xFF) * a;
                    sum[1] += u64::from((p >> 8) & 0xFF) * a;
                    sum[2] += u64::from(p & 0xFF) * a;
                    sum[3] += a;
                    count += 1;
                }
            }
            let alpha = sum[3];
            let colour = |s: u64| {
                if alpha == 0 {
                    0
                } else {
                    ((s + alpha / 2) / alpha) as u8
                }
            };
            bytes.extend_from_slice(&[
                colour(sum[0]),
                colour(sum[1]),
                colour(sum[2]),
                ((alpha + count / 2) / count.max(1)) as u8,
            ]);
        }
    }
    Rgba {
        width: nw as u32,
        height: nh as u32,
        bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32, pixel: impl Fn(u32, u32) -> u32) -> BigPicture {
        BigPicture {
            width,
            height,
            pixels: (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .map(|(x, y)| pixel(x, y))
                .collect(),
        }
    }

    #[test]
    fn a_picture_within_the_side_is_only_turned_to_bytes() {
        let p = picture(2, 1, |x, _| if x == 0 { 0xFF10_2030 } else { 0x8040_5060 });
        let r = fitted(&p, 4096);
        assert_eq!((r.width, r.height), (2, 1));
        assert_eq!(r.bytes, [0x10, 0x20, 0x30, 0xFF, 0x40, 0x50, 0x60, 0x80]);
    }

    #[test]
    fn a_large_picture_is_shrunk_by_boxes() {
        // 10 x 4 with a side at most 5: boxes of two. The first box has four pixels, two black and two
        // white.
        let p = picture(10, 4, |x, y| {
            if (x + y) % 2 == 0 {
                0xFF00_0000
            } else {
                0xFFFF_FFFF
            }
        });
        let r = fitted(&p, 5);
        assert_eq!((r.width, r.height), (5, 2));
        assert_eq!(&r.bytes[..4], &[128, 128, 128, 255]);
    }

    #[test]
    fn an_odd_side_keeps_its_last_narrow_box() {
        let p = picture(5, 1, |_, _| 0xFF11_2233);
        let r = fitted(&p, 3);
        assert_eq!((r.width, r.height), (3, 1));
        assert_eq!(&r.bytes[8..], &[0x11, 0x22, 0x33, 0xFF]);
    }

    #[test]
    fn a_clear_pixel_does_not_tint_its_box() {
        let p = picture(2, 1, |x, _| if x == 0 { 0x00FF_0000 } else { 0xFF00_00FF });
        let r = fitted(&p, 1);
        assert_eq!(r.bytes, [0, 0, 255, 128]);
    }
}
