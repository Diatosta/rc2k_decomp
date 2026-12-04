//! PNG files as the screenshots are written: 8-bit colour (type 2), no interlacing, every row
//! unfiltered, the pixel data deflated (`miniz_oxide`).

use miniz_oxide::deflate::compress_to_vec_zlib;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The CRC-32 table (the polynomial the chunks use, reflected), made when the program is built.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut crc = n as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[n] = crc;
        n += 1;
    }
    table
};

/// The CRC-32 the chunks carry (over a chunk's type and data).
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in parts.iter().flat_map(|part| part.iter()) {
        crc = CRC_TABLE[usize::from((crc as u8) ^ byte)] ^ (crc >> 8);
    }
    !crc
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
}

/// How each row of pixels is prepared for the compressor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// As it is.
    None,
    /// Each byte less the one a pixel before it.
    Sub,
    /// Each byte less the one above it.
    Up,
}

/// The bytes a pixel takes.
const PIXEL: usize = 3;

impl Filter {
    /// The byte a filtered row starts with.
    fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Sub => 1,
            Self::Up => 2,
        }
    }
}

/// A PNG of `width` x `height` pixels from `rgb`, three bytes (red, green, blue) a pixel, rows
/// from the top without padding. `rgb` must hold exactly `3 * width * height` bytes.
pub fn encode_rgb(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    encode_rgb_with(width, height, rgb, Filter::None, 6)
}

/// The deflate level of `encode_rgb_fast`.
pub const FAST_LEVEL: u8 = 2;

/// The filter of `encode_rgb_fast`.
pub const FAST_FILTER: Filter = Filter::Sub;

/// `encode_rgb` made for speed (a numbered picture for every frame of a video): a filter and a
/// deflate level that cost little time and give files somewhat smaller than none at all.
pub fn encode_rgb_fast(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    encode_rgb_with(width, height, rgb, FAST_FILTER, FAST_LEVEL)
}

/// A PNG as `encode_rgb` makes it, its rows filtered by `filter` and deflated at `level` (1 the
/// fastest, 10 the smallest).
pub fn encode_rgb_with(width: u32, height: u32, rgb: &[u8], filter: Filter, level: u8) -> Vec<u8> {
    let row = PIXEL * width as usize;
    assert_eq!(rgb.len(), row * height as usize, "the pixels' size");
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    let mut above: &[u8] = &[];
    for line in rgb.chunks(row.max(1)).take(height as usize) {
        raw.push(filter.code());
        match filter {
            Filter::None => raw.extend_from_slice(line),
            Filter::Sub => {
                raw.extend_from_slice(&line[..PIXEL.min(line.len())]);
                raw.extend((PIXEL..line.len()).map(|i| line[i].wrapping_sub(line[i - PIXEL])));
            }
            Filter::Up => {
                if above.is_empty() {
                    raw.extend_from_slice(line);
                } else {
                    raw.extend(line.iter().zip(above).map(|(a, b)| a.wrapping_sub(*b)));
                }
            }
        }
        above = line;
    }
    let mut head = Vec::with_capacity(13);
    head.extend_from_slice(&width.to_be_bytes());
    head.extend_from_slice(&height.to_be_bytes());
    head.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &compress_to_vec_zlib(&raw, level));
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::inflate::decompress_to_vec_zlib;

    #[test]
    fn the_check_sum_is_the_standard_one() {
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    }

    #[test]
    fn a_picture_reads_back() {
        let rgb: Vec<u8> = (0..3 * 5 * 3).map(|n: u8| n.wrapping_mul(7)).collect();
        let png = encode_rgb(5, 3, &rgb);
        assert_eq!(&png[..8], &SIGNATURE);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 5);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 3);
        let idat = 33;
        let len = u32::from_be_bytes(png[idat..idat + 4].try_into().unwrap()) as usize;
        assert_eq!(&png[idat + 4..idat + 8], b"IDAT");
        let raw = decompress_to_vec_zlib(&png[idat + 8..idat + 8 + len]).unwrap();
        assert_eq!(raw.len(), 3 * 16);
        for (y, line) in raw.chunks(16).enumerate() {
            assert_eq!(line[0], 0);
            assert_eq!(&line[1..], &rgb[15 * y..15 * y + 15]);
        }
        assert_eq!(&png[png.len() - 12..png.len() - 8], &[0, 0, 0, 0]);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }

    /// The pixels a PNG of this module holds, its row filters undone.
    fn decoded(png: &[u8], width: usize, height: usize) -> Vec<u8> {
        let len = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        let raw = decompress_to_vec_zlib(&png[41..41 + len]).unwrap();
        let row = 3 * width;
        assert_eq!(raw.len(), (row + 1) * height);
        let mut out: Vec<u8> = Vec::new();
        for (y, line) in raw.chunks(row + 1).enumerate() {
            for (i, &byte) in line[1..].iter().enumerate() {
                out.push(match line[0] {
                    0 => byte,
                    1 if i >= 3 => byte.wrapping_add(out[y * row + i - 3]),
                    1 => byte,
                    2 if y > 0 => byte.wrapping_add(out[(y - 1) * row + i]),
                    2 => byte,
                    other => panic!("filter {other}"),
                });
            }
        }
        out
    }

    #[test]
    fn every_filter_reads_back_to_the_pixels() {
        let (w, h) = (7usize, 5usize);
        let rgb: Vec<u8> = (0..3 * w * h)
            .map(|n| (n as u8).wrapping_mul(37) ^ (n / 5) as u8)
            .collect();
        for filter in [Filter::None, Filter::Sub, Filter::Up] {
            for level in [1, 2, 6] {
                let png = encode_rgb_with(w as u32, h as u32, &rgb, filter, level);
                assert_eq!(decoded(&png, w, h), rgb, "{filter:?} at level {level}");
            }
        }
        assert_eq!(
            decoded(&encode_rgb_fast(w as u32, h as u32, &rgb), w, h),
            rgb
        );
    }

    #[test]
    fn a_flat_picture_filtered_is_smaller() {
        let rgb: Vec<u8> = (0..3 * 64 * 64).map(|n| (n / 3 % 64) as u8).collect();
        let plain = encode_rgb_with(64, 64, &rgb, Filter::None, 2).len();
        let sub = encode_rgb_with(64, 64, &rgb, Filter::Sub, 2).len();
        assert!(sub < plain, "{sub} against {plain}");
    }
}
