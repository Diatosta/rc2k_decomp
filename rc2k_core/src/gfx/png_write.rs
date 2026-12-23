//! PNG files as the screenshots are written: 8-bit colour (type 2), no interlacing, every row
//! unfiltered, the pixel data deflated (`miniz_oxide`).

use crate::Invalid;
use miniz_oxide::deflate::compress_to_vec_zlib;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

use crate::checksum::crc32_parts as crc32;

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
/// from the top without padding. Refused when `rgb` does not hold exactly `3 * width * height` bytes.
pub fn encode_rgb(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, Invalid> {
    encode_rgb_with(width, height, rgb, Filter::None, 6)
}

/// The deflate level of `encode_rgb_fast`.
pub const FAST_LEVEL: u8 = 2;

/// The filter of `encode_rgb_fast`.
pub const FAST_FILTER: Filter = Filter::Sub;

/// `encode_rgb` made for speed (a numbered picture for every frame of a video): a filter and a
/// deflate level that cost little time and give files somewhat smaller than none at all.
pub fn encode_rgb_fast(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, Invalid> {
    encode_rgb_with(width, height, rgb, FAST_FILTER, FAST_LEVEL)
}

/// A PNG as `encode_rgb` makes it, its rows filtered by `filter` and deflated at `level` (1 the
/// fastest, 10 the smallest).
pub fn encode_rgb_with(
    width: u32,
    height: u32,
    rgb: &[u8],
    filter: Filter,
    level: u8,
) -> Result<Vec<u8>, Invalid> {
    encode_with(width, height, rgb, (PIXEL, 2), filter, level, &[])
}

/// A PNG of `width` x `height` pixels from `rgba`, four bytes (red, green, blue, alpha) a pixel,
/// rows from the top without padding. Refused when `rgba` does not hold exactly `4 * width * height`
/// bytes.
pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, Invalid> {
    encode_with(width, height, rgba, (4, 6), Filter::None, 6, &[])
}

/// `encode_rgba` with text chunks (`tEXt`: a key of 1 to 79 ASCII characters, a value of ASCII
/// characters, neither with a NUL) before the data. Refused when a text is not so.
pub fn encode_rgba_with_text(
    width: u32,
    height: u32,
    rgba: &[u8],
    text: &[(&str, &str)],
) -> Result<Vec<u8>, Invalid> {
    encode_with(width, height, rgba, (4, 6), Filter::None, 6, text)
}

/// The value of the text chunk `key` of a PNG file, if it has one (the first of that key).
pub fn text_of(file: &[u8], key: &str) -> Option<String> {
    let mut at = SIGNATURE.len();
    while let Some(head) = file.get(at..at + 8) {
        let length = u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
        let body = file.get(at + 8..(at + 8).checked_add(length)?)?;
        if &head[4..] == b"tEXt" {
            let (name, value) = body.split_once_at_nul()?;
            if name == key.as_bytes() {
                return Some(String::from_utf8_lossy(value).into_owned());
            }
        }
        if &head[4..] == b"IDAT" || &head[4..] == b"IEND" {
            return None;
        }
        at += 12 + length;
    }
    None
}

trait SplitNul {
    fn split_once_at_nul(&self) -> Option<(&[u8], &[u8])>;
}

impl SplitNul for [u8] {
    fn split_once_at_nul(&self) -> Option<(&[u8], &[u8])> {
        let at = self.iter().position(|&b| b == 0)?;
        Some((&self[..at], &self[at + 1..]))
    }
}

/// The PNG of pixels of the `(bytes, colour)` given: the bytes a pixel takes and the PNG colour type
/// (2 or 6).
fn encode_with(
    width: u32,
    height: u32,
    rgb: &[u8],
    (bytes, colour): (usize, u8),
    filter: Filter,
    level: u8,
    text: &[(&str, &str)],
) -> Result<Vec<u8>, Invalid> {
    let row = bytes * width as usize;
    if row.checked_mul(height as usize) != Some(rgb.len()) {
        return Err(Invalid(
            "the pixels of a PNG are not the size its header says",
        ));
    }
    for (key, value) in text {
        if !(1..=MOST_KEY).contains(&key.chars().count()) || !text_is_plain(key) {
            return Err(Invalid("a PNG text key of 1 to 79 ASCII characters"));
        }
        if !text_is_plain(value) {
            return Err(Invalid("a PNG text value that is not ASCII or holds a NUL"));
        }
    }
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    let mut above: &[u8] = &[];
    for line in rgb.chunks(row.max(1)).take(height as usize) {
        raw.push(filter.code());
        match filter {
            Filter::None => raw.extend_from_slice(line),
            Filter::Sub => {
                raw.extend_from_slice(&line[..bytes.min(line.len())]);
                raw.extend((bytes..line.len()).map(|i| line[i].wrapping_sub(line[i - bytes])));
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
    head.extend_from_slice(&[8, colour, 0, 0, 0]);
    let mut out = SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &head);
    for (key, value) in text {
        chunk(
            &mut out,
            b"tEXt",
            &[key.as_bytes(), &[0], value.as_bytes()].concat(),
        );
    }
    chunk(&mut out, b"IDAT", &compress_to_vec_zlib(&raw, level));
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// The most characters of a text chunk's key.
const MOST_KEY: usize = 79;

/// Whether `text` is ASCII with no NUL (a `tEXt` chunk holds its characters one to a byte).
fn text_is_plain(text: &str) -> bool {
    text.is_ascii() && !text.contains('\0')
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::inflate::decompress_to_vec_zlib;

    #[test]
    fn a_picture_with_alpha_reads_back() {
        let rgba = [10, 20, 30, 0, 40, 50, 60, 255];
        let png = encode_rgba(2, 1, &rgba).unwrap();
        let read = crate::gfx::big_picture::decode_png(&png).unwrap();
        assert_eq!((read.width, read.height), (2, 1));
        assert_eq!(read.pixels, vec![0x000A_141E, 0xFF28_323C]);
    }

    #[test]
    fn a_text_chunk_is_written_and_found_and_the_picture_still_reads() {
        let png = encode_rgba_with_text(1, 1, &[1, 2, 3, 4], &[("note", "a b c")]).unwrap();
        assert_eq!(text_of(&png, "note").as_deref(), Some("a b c"));
        assert_eq!(text_of(&png, "other"), None);
        assert_eq!(text_of(&encode_rgba(1, 1, &[0; 4]).unwrap(), "note"), None);
        assert_eq!(
            crate::gfx::big_picture::decode_png(&png).unwrap().pixels,
            vec![0x0401_0203]
        );
    }

    #[test]
    fn the_check_sum_is_the_standard_one() {
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    }

    #[test]
    fn a_picture_reads_back() {
        let rgb: Vec<u8> = (0..3 * 5 * 3).map(|n: u8| n.wrapping_mul(7)).collect();
        let png = encode_rgb(5, 3, &rgb).unwrap();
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
                let png = encode_rgb_with(w as u32, h as u32, &rgb, filter, level).unwrap();
                assert_eq!(decoded(&png, w, h), rgb, "{filter:?} at level {level}");
            }
        }
        assert_eq!(
            decoded(&encode_rgb_fast(w as u32, h as u32, &rgb).unwrap(), w, h),
            rgb
        );
    }

    #[test]
    fn a_flat_picture_filtered_is_smaller() {
        let rgb: Vec<u8> = (0..3 * 64 * 64).map(|n| (n / 3 % 64) as u8).collect();
        let plain = encode_rgb_with(64, 64, &rgb, Filter::None, 2)
            .unwrap()
            .len();
        let sub = encode_rgb_with(64, 64, &rgb, Filter::Sub, 2).unwrap().len();
        assert!(sub < plain, "{sub} against {plain}");
    }

    #[test]
    fn pixels_of_the_wrong_size_and_texts_a_chunk_cannot_hold_are_refused() {
        assert!(encode_rgb(2, 2, &[0; 11]).is_err());
        assert!(encode_rgb(2, 2, &[0; 13]).is_err());
        assert!(encode_rgba(2, 2, &[0; 12]).is_err());
        assert!(encode_rgb(0, 0, &[]).is_ok());
        let pixels = [0u8; 4];
        let with = |key: &str, value: &str| encode_rgba_with_text(1, 1, &pixels, &[(key, value)]);
        assert!(with("note", "a b").is_ok());
        assert!(with("", "a").is_err());
        assert!(with(&"k".repeat(79), "a").is_ok());
        assert!(with(&"k".repeat(80), "a").is_err());
        assert!(with("no\0pe", "a").is_err());
        assert!(with("note", "no\0pe").is_err());
        assert!(with("not\u{e9}", "a").is_err());
        assert!(with("note", "\u{e9}").is_err());
    }
}
