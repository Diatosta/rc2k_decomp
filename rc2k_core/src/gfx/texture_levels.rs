//! The smaller levels of a texture ("mip levels"), shared by the software rasteriser and both
//! GPU backends: each texel is the average of the four it covers in the level above (a box
//! filter), per channel, rounded to nearest (`(sum + 2) >> 2`).

/// One smaller level: four bytes a texel, rows without gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipLevel {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// How many levels a texture of `width` x `height` has, the full one included: halving each side
/// (to a least of 1) until both are 1.
pub fn level_count(width: usize, height: usize) -> usize {
    (usize::BITS - width.max(height).max(1).leading_zeros()) as usize
}

/// A level's side `level` steps down from `side`.
pub fn side_at(side: usize, level: usize) -> usize {
    (side >> level).max(1)
}

/// The levels below the full one of a picture of four-byte texels (`width` x `height`, all rows,
/// no gaps), the largest first. Empty when `bytes` holds less than the whole picture. The
/// average is taken byte by byte, so the order of a texel's channels does not matter.
pub fn lower_levels(bytes: &[u8], width: usize, height: usize) -> Vec<MipLevel> {
    let mut levels: Vec<MipLevel> = Vec::new();
    let (mut w, mut h) = (width.max(1), height.max(1));
    if bytes.len() < w * h * 4 {
        return levels;
    }
    for _ in 1..level_count(width, height) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let above: &[u8] = levels.last().map_or(bytes, |l| &l.pixels);
        let mut level = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let (x0, y0) = (x * 2, y * 2);
                let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                for channel in 0..4 {
                    let at = |x: usize, y: usize| u32::from(above[(y * w + x) * 4 + channel]);
                    let sum = at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1);
                    level.push(((sum + 2) >> 2) as u8);
                }
            }
        }
        levels.push(MipLevel {
            width: nw,
            height: nh,
            pixels: level,
        });
        (w, h) = (nw, nh);
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_levels_down_to_one_texel() {
        assert_eq!(level_count(256, 256), 9);
        assert_eq!(level_count(256, 64), 9);
        assert_eq!(level_count(1, 1), 1);
        assert_eq!(side_at(64, 8), 1);
    }

    #[test]
    fn averages_four_texels() {
        let bytes: Vec<u8> = [
            0u8, 4, 8, 255, 4, 8, 12, 255, 8, 12, 16, 255, 12, 16, 20, 255,
        ]
        .to_vec();
        let levels = lower_levels(&bytes, 2, 2);
        assert_eq!(
            levels,
            [MipLevel {
                width: 1,
                height: 1,
                pixels: vec![6, 10, 14, 255]
            }]
        );
    }

    #[test]
    fn a_wide_picture_keeps_one_row() {
        let bytes = vec![100u8; 4 * 4];
        let sizes: Vec<_> = lower_levels(&bytes, 4, 1)
            .iter()
            .map(|l| (l.width, l.height))
            .collect();
        assert_eq!(sizes, vec![(2, 1), (1, 1)]);
    }

    #[test]
    fn rounds_each_channel_to_nearest_and_works_on_the_levels_above() {
        // 4x2: the left 2x2 block holds 0, 0, 0, 0x60 in the first channel, the right 0xFF.
        let texels: [u32; 8] = [
            0xFF00_0000,
            0xFF00_0000,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFF00_0000,
            0xFF20_4060,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
        ];
        let bytes: Vec<u8> = texels.iter().flat_map(|p| p.to_le_bytes()).collect();
        let levels = lower_levels(&bytes, 4, 2);
        assert_eq!(levels.len(), 2);
        assert_eq!((levels[0].width, levels[0].height), (2, 1));
        let first: Vec<u32> = levels[0]
            .pixels
            .chunks(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        // (0 + 0 + 0 + 0x60 + 2) / 4 = 0x18 in blue; the right half stays white.
        assert_eq!(first, [0xFF08_1018, 0xFFFF_FFFF]);
        assert_eq!((levels[1].width, levels[1].height), (1, 1));
    }

    #[test]
    fn a_short_picture_has_no_levels() {
        assert!(lower_levels(&[0; 15], 2, 2).is_empty());
    }
}
