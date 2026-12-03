//! A picture for a stage's own texture: a PCX or a PNG file turned into the PCX the game reads a
//! texture's picture from.

use super::EditError;
use crate::gfx::{pcx, png};
use crate::mods::looks;

/// The widest and highest picture a texture takes (the game's textures are 256 x 256).
pub const SIDE: u32 = 256;
/// The most bytes of a picture file taken.
const MOST_BYTES: usize = 4 << 20;

/// The PCX file for a stage's texture picture made from `file`, a PCX (kept as it is when the game
/// can use it) or a PNG (grey, colour or palette, 8 bits, not interlaced, no alpha). Refused, with
/// the reason: a file that is neither, one the game cannot use, a picture larger than a texture.
pub fn to_pcx(file: &[u8]) -> Result<Vec<u8>, EditError> {
    if file.len() > MOST_BYTES {
        return Err(EditError::new("the picture file is too large"));
    }
    if file.first() == Some(&0x0A) {
        looks::check("picture.pcx", file).map_err(EditError::new)?;
        let (w, h) = size_of(file);
        if w > SIDE || h > SIDE {
            return Err(EditError::new(format!(
                "the picture is {w} x {h} pixels, a texture is at most {SIDE} x {SIDE}"
            )));
        }
        return Ok(file.to_vec());
    }
    let (width, height, rgb) = decode_png(file)?;
    Ok(encode_pcx(width, height, &rgb))
}

/// The size, in pixels, of a PCX file `to_pcx` made or kept (its header's edges).
pub fn size_of(pcx_file: &[u8]) -> (u32, u32) {
    let word = |at: usize| u32::from(u16::from_le_bytes([pcx_file[at], pcx_file[at + 1]]));
    (word(8) - word(4) + 1, word(10) - word(6) + 1)
}

/// A PNG's size and pixels (red, green, blue a pixel, rows from the top).
fn decode_png(file: &[u8]) -> Result<(u32, u32, Vec<u8>), EditError> {
    let bad = |e: crate::Invalid| EditError::new(e.0);
    if file.len() >= 8 && file[..8] != png::SIGNATURE {
        return Err(EditError::new(
            "the file is neither a PCX nor a PNG picture",
        ));
    }
    let chunks = png::chunks(file).map_err(bad)?.ok_or(EditError::new(
        "the file is neither a PCX nor a PNG picture",
    ))?;
    let (Some(header), Some((start, length))) = (chunks.header, chunks.data) else {
        return Err(EditError::new("the PNG has no picture data"));
    };
    if file.get(0x1C) != Some(&0) {
        return Err(EditError::new("an interlaced PNG is not taken"));
    }
    if header.width > SIDE || header.height > SIDE {
        return Err(EditError::new(format!(
            "the picture is {} x {} pixels, a texture is at most {SIDE} x {SIDE}",
            header.width, header.height
        )));
    }
    let area = png::area_for(&header, MOST_BYTES).map_err(bad)?;
    let mut rows = vec![0u8; area];
    let data = file
        .get(start..start + length)
        .ok_or(EditError::new("the PNG's data is cut short"))?;
    png::inflate(data, &mut rows).map_err(bad)?;
    let (row_bytes, step) = png::row_layout(&header);
    png::unfilter(&mut rows, row_bytes, header.height, step, &|_| 0).map_err(bad)?;
    let palette = match (header.colour_type, chunks.palette) {
        (3, None) => return Err(EditError::new("a palette PNG without its palette")),
        (3, Some(at)) => Some(&file[at..at + 0x300]),
        _ => None,
    };
    let mut rgb = Vec::with_capacity(3 * (header.width * header.height) as usize);
    for row in rows.chunks(row_bytes).take(header.height as usize) {
        match (header.colour_type, palette) {
            (2, _) => rgb.extend_from_slice(row),
            (3, Some(palette)) => {
                for &index in row {
                    rgb.extend_from_slice(&palette[3 * usize::from(index)..][..3]);
                }
            }
            _ => rgb.extend(row.iter().flat_map(|&grey| [grey; 3])),
        }
    }
    Ok((header.width, header.height, rgb))
}

/// A 24-bit PCX (three planes, run-length coded) of `width` x `height` pixels of `rgb`.
fn encode_pcx(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let line = (width + width % 2) as usize;
    let mut out = vec![0u8; pcx::HEADER_LEN];
    out[..4].copy_from_slice(&[0x0A, 5, 1, 8]);
    out[8..10].copy_from_slice(&((width - 1) as u16).to_le_bytes());
    out[10..12].copy_from_slice(&((height - 1) as u16).to_le_bytes());
    out[0x41] = 3;
    out[0x42..0x44].copy_from_slice(&(line as u16).to_le_bytes());
    out[0x44] = 1;
    for y in 0..height as usize {
        for plane in 0..3 {
            let mut bytes: Vec<u8> = (0..width as usize)
                .map(|x| rgb[3 * (y * width as usize + x) + plane])
                .collect();
            bytes.resize(line, 0);
            let mut at = 0;
            while at < bytes.len() {
                let value = bytes[at];
                let run = bytes[at..]
                    .iter()
                    .take(63)
                    .take_while(|&&b| b == value)
                    .count();
                if run == 1 && value < 0xC0 {
                    out.push(value);
                } else {
                    out.push(0xC0 | run as u8);
                    out.push(value);
                }
                at += run;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PCX's pixels back: red, green, blue a pixel.
    fn decode(pcx_file: &[u8]) -> (u32, u32, Vec<u8>) {
        let word = |at: usize| usize::from(u16::from_le_bytes([pcx_file[at], pcx_file[at + 1]]));
        let (w, h, line) = (word(8) + 1, word(10) + 1, word(0x42));
        let mut data = pcx_file[pcx::HEADER_LEN..].iter().copied();
        let mut rgb = vec![0u8; 3 * w * h];
        for y in 0..h {
            for plane in 0..3 {
                let mut row = Vec::new();
                while row.len() < line {
                    let b = data.next().unwrap();
                    if b >= 0xC0 {
                        let v = data.next().unwrap();
                        row.extend(std::iter::repeat_n(v, usize::from(b & 0x3F)));
                    } else {
                        row.push(b);
                    }
                }
                assert_eq!(row.len(), line);
                for x in 0..w {
                    rgb[3 * (y * w + x) + plane] = row[x];
                }
            }
        }
        (w as u32, h as u32, rgb)
    }

    #[test]
    fn a_png_becomes_a_pcx_with_the_same_pixels() {
        // 5 wide (an odd width pads its planes), with runs, a high byte and singles.
        let rgb: Vec<u8> = (0..5 * 3 * 3)
            .map(|n| match n % 7 {
                0 | 1 => 0xFF,
                2 => 0xC0,
                _ => (n * 11) as u8,
            })
            .collect();
        let png = crate::gfx::png_write::encode_rgb(5, 3, &rgb);
        let made = to_pcx(&png).unwrap();
        assert_eq!(looks::check("a.pcx", &made), Ok(()));
        assert_eq!(decode(&made), (5, 3, rgb));
    }

    #[test]
    fn a_pcx_is_kept_and_what_cannot_be_used_is_refused() {
        let png = crate::gfx::png_write::encode_rgb(4, 2, &[9; 24]);
        let pcx_file = to_pcx(&png).unwrap();
        assert_eq!(to_pcx(&pcx_file).unwrap(), pcx_file);
        assert!(to_pcx(b"not a picture").is_err());
        let big = crate::gfx::png_write::encode_rgb(300, 2, &vec![0; 3 * 600]);
        assert!(to_pcx(&big).unwrap_err().0.contains("at most 256"));
        let mut cut = png.clone();
        cut.truncate(png.len() - 20);
        assert!(to_pcx(&cut).is_err());
    }
}
