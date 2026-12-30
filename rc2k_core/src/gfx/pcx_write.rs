//! PCX files of full colour, as the game reads them: three planes of 8 bits a row, run-length coded.

use super::pcx::HEADER_LEN;
use crate::Invalid;

/// The most bytes one run stands for.
const LONGEST_RUN: u8 = 63;
/// The two top bits of a run's count; a lone byte that has them both is written as a run of one.
const RUN: u8 = 0xC0;
/// The dots an inch the header names, which nothing reads.
const DOTS_AN_INCH: u16 = 72;

/// A PCX of `width` x `height` pixels, `rgb` holding red, green and blue of each, rows from the top.
/// Refused when it does not hold exactly that many or a side is not 1 to 65534.
pub fn encode_rgb(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, Invalid> {
    const SIDES: std::ops::RangeInclusive<u32> = 1..=0xFFFE;
    if !SIDES.contains(&width) || !SIDES.contains(&height) {
        return Err(Invalid("a PCX's sides are 1 to 65534 pixels"));
    }
    let row_bytes = 3 * width as usize;
    if rgb.len() != row_bytes * height as usize {
        return Err(Invalid("a picture's bytes are not its size"));
    }
    // A plane's row has an even length.
    let line = width.next_multiple_of(2) as u16;
    let mut out = vec![0u8; HEADER_LEN];
    // A PCX of version 5, run-length coded, 8 bits a plane.
    out[..4].copy_from_slice(&[10, 5, 1, 8]);
    for (at, value) in [
        (8, width as u16 - 1),
        (10, height as u16 - 1),
        (12, DOTS_AN_INCH),
        (14, DOTS_AN_INCH),
        (0x42, line),
        (0x44, 1),
    ] {
        out[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    out[0x41] = 3;
    let mut plane = vec![0u8; usize::from(line)];
    for row in rgb.chunks_exact(row_bytes) {
        for colour in 0..3 {
            for (to, pixel) in plane.iter_mut().zip(row.as_chunks::<3>().0) {
                *to = pixel[colour];
            }
            encode_line(&plane, &mut out);
        }
    }
    Ok(out)
}

/// One plane of a row, run-length coded onto `out`.
fn encode_line(line: &[u8], out: &mut Vec<u8>) {
    for same in line.chunk_by(|a, b| a == b) {
        for run in same.chunks(usize::from(LONGEST_RUN)) {
            if run.len() > 1 || run[0] >= RUN {
                out.push(RUN | run.len() as u8);
            }
            out.push(run[0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::big_picture::decode_pcx;

    #[test]
    fn what_is_written_is_read_back() {
        for (width, height) in [(1, 1), (5, 3), (64, 32), (200, 2)] {
            // Long runs, lone low bytes and lone high ones.
            let rgb: Vec<u8> = (0..width * height)
                .flat_map(|n| [if n % 90 < 80 { 7 } else { n as u8 }, (n * 37) as u8, 0xC5])
                .collect();
            let read = decode_pcx(&encode_rgb(width, height, &rgb).unwrap()).unwrap();
            assert_eq!((read.width, read.height), (width, height));
            let wanted: Vec<u32> = rgb
                .as_chunks::<3>()
                .0
                .iter()
                .map(|&[r, g, b]| u32::from_be_bytes([0xFF, r, g, b]))
                .collect();
            assert_eq!(read.pixels, wanted);
        }
    }

    #[test]
    fn a_picture_that_is_not_its_size_is_refused() {
        assert!(encode_rgb(2, 2, &[0; 11]).is_err());
        assert!(encode_rgb(0, 2, &[]).is_err());
        assert!(encode_rgb(0x1_0000, 1, &[0; 3 * 0x1_0000]).is_err());
    }
}
