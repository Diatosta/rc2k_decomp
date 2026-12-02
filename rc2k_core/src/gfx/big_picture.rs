//! Replacement pictures of any size: a PNG or a PCX read into 0xAARRGGBB pixels, and shrunk to
//! the size the game keeps for its own use.
//!
//! A PNG is 8 bits a channel (grey, grey and alpha, colour, colour and alpha, or a palette whose
//! `tRNS` chunk gives its alphas), not interlaced, with any number of data chunks; it keeps its
//! own alpha. A PCX is as the game's own pictures are (one plane with a palette at the end, or
//! three planes of red, green and blue) and is keyed as they are: magenta (by the top five bits
//! of each colour) is transparent, anything else opaque. Check sums are not looked at.

use crate::Invalid;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

/// The most pixels a picture may have (a side of 16384 squared): what a width and a height in a
/// header may ask for before any memory is made.
pub const MOST_PIXELS: u64 = 1 << 28;

/// A decoded picture: rows of `width` pixels of 0xAARRGGBB (alpha 0 transparent).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigPicture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

/// What the head of a file says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Pcx,
}

/// The kind of a file by its first bytes, if it is one the readers take.
pub fn kind(file: &[u8]) -> Option<Kind> {
    if file.starts_with(&super::png::SIGNATURE) {
        Some(Kind::Png)
    } else if file.len() > super::pcx::HEADER_LEN && file[0] == 0x0A {
        Some(Kind::Pcx)
    } else {
        None
    }
}

/// A picture file read, by what it is.
pub fn decode(file: &[u8]) -> Result<BigPicture, Invalid> {
    match kind(file) {
        Some(Kind::Png) => decode_png(file),
        Some(Kind::Pcx) => decode_pcx(file),
        None => Err(Invalid("a picture file that is neither a PNG nor a PCX")),
    }
}

/// The picture's size alone, read from the file's head (a PNG's header or a PCX's).
pub fn size_of(file: &[u8]) -> Result<(u32, u32), Invalid> {
    match kind(file) {
        Some(Kind::Png) => {
            let header = file
                .get(8..33)
                .filter(|h| &h[4..8] == b"IHDR")
                .ok_or(Invalid("a PNG without its header first"))?;
            Ok((be(header, 8), be(header, 12)))
        }
        Some(Kind::Pcx) => {
            let (width, height, ..) = pcx_head(file)?;
            Ok((width as u32, height as u32))
        }
        None => Err(Invalid("a picture file that is neither a PNG nor a PCX")),
    }
}

fn be(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn checked_pixels(width: u32, height: u32) -> Result<usize, Invalid> {
    if width == 0 || height == 0 {
        return Err(Invalid("a picture without width or height"));
    }
    let count = u64::from(width) * u64::from(height);
    if count > MOST_PIXELS {
        return Err(Invalid("a picture of more pixels than are taken"));
    }
    Ok(count as usize)
}

// ---- PNG ----

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let (pa, pb, pc) = (
        (p - i32::from(a)).abs(),
        (p - i32::from(b)).abs(),
        (p - i32::from(c)).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// `rows` rows of `row_bytes` (each after its filter byte) in `data` unfiltered, `step` bytes
/// being a pixel; the rows without their filter bytes.
fn unfilter(data: &[u8], row_bytes: usize, rows: usize, step: usize) -> Result<Vec<u8>, Invalid> {
    if data.len() < (row_bytes + 1) * rows {
        return Err(Invalid("a PNG with fewer rows than its header says"));
    }
    let mut out = vec![0u8; row_bytes * rows];
    for row in 0..rows {
        let line = &data[row * (row_bytes + 1)..(row + 1) * (row_bytes + 1)];
        let filter = line[0];
        let (before, now) = out.split_at_mut(row * row_bytes);
        let above: &[u8] = if row == 0 {
            &[]
        } else {
            &before[(row - 1) * row_bytes..]
        };
        let now = &mut now[..row_bytes];
        for i in 0..row_bytes {
            let raw = line[1 + i];
            let left = if i >= step { now[i - step] } else { 0 };
            let up = above.get(i).copied().unwrap_or(0);
            let up_left = if i >= step {
                above.get(i - step).copied().unwrap_or(0)
            } else {
                0
            };
            now[i] = match filter {
                0 => raw,
                1 => raw.wrapping_add(left),
                2 => raw.wrapping_add(up),
                3 => raw.wrapping_add(((u32::from(left) + u32::from(up)) >> 1) as u8),
                4 => raw.wrapping_add(paeth(left, up, up_left)),
                _ => return Err(Invalid("a PNG row filter above 4")),
            };
        }
    }
    Ok(out)
}

/// A PNG file read.
pub fn decode_png(file: &[u8]) -> Result<BigPicture, Invalid> {
    if !file.starts_with(&super::png::SIGNATURE) {
        return Err(Invalid("a file that is not a PNG"));
    }
    let mut at = 8usize;
    let mut header = None;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut transparency: Vec<u8> = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    loop {
        let head = file
            .get(at..at + 8)
            .ok_or(Invalid("a PNG that ends before its end chunk"))?;
        let length = be(head, 0) as usize;
        let start = at + 8;
        let body = start
            .checked_add(length)
            .and_then(|end| file.get(start..end))
            .ok_or(Invalid("a PNG chunk past the end of the file"))?;
        match &head[4..8] {
            b"IHDR" => {
                if body.len() < 13 || header.is_some() {
                    return Err(Invalid("a PNG header out of place"));
                }
                header = Some((be(body, 0), be(body, 4), body[8], body[9], body[12]));
            }
            b"PLTE" => {
                palette = body.as_chunks::<3>().0.to_vec();
            }
            b"tRNS" => transparency = body.to_vec(),
            b"IDAT" => {
                if header.is_none() {
                    return Err(Invalid("a PNG data chunk before the header"));
                }
                data.extend_from_slice(body);
            }
            b"IEND" => break,
            _ => {}
        }
        at = start + length + 4;
    }
    let (width, height, depth, colour_type, interlace) =
        header.ok_or(Invalid("a PNG without a header"))?;
    if depth != 8 {
        return Err(Invalid("a PNG bit depth other than 8"));
    }
    if interlace != 0 {
        return Err(Invalid("an interlaced PNG"));
    }
    let count = checked_pixels(width, height)?;
    let step = match colour_type {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        _ => return Err(Invalid("a PNG colour type that is not known")),
    };
    let row_bytes = step * width as usize;
    let expected = (row_bytes + 1) * height as usize;
    let raw = decompress_to_vec_zlib_with_limit(&data, expected)
        .map_err(|_| Invalid("PNG data that does not inflate cleanly"))?;
    let rows = unfilter(&raw, row_bytes, height as usize, step)?;
    let mut pixels = Vec::with_capacity(count);
    let argb = |a: u8, r: u8, g: u8, b: u8| {
        u32::from(a) << 24 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
    };
    for p in rows.chunks_exact(step) {
        pixels.push(match colour_type {
            0 => argb(255, p[0], p[0], p[0]),
            4 => argb(p[1], p[0], p[0], p[0]),
            2 => argb(255, p[0], p[1], p[2]),
            6 => argb(p[3], p[0], p[1], p[2]),
            _ => {
                let [r, g, b] = *palette
                    .get(p[0] as usize)
                    .ok_or(Invalid("a PNG pixel past its palette"))?;
                argb(
                    transparency.get(p[0] as usize).copied().unwrap_or(255),
                    r,
                    g,
                    b,
                )
            }
        });
    }
    Ok(BigPicture {
        width,
        height,
        pixels,
    })
}

// ---- PCX ----

/// A PCX's width, height, planes and bytes a plane's row, from its header.
fn pcx_head(file: &[u8]) -> Result<(usize, usize, usize, usize), Invalid> {
    let head = file
        .get(..super::pcx::HEADER_LEN)
        .ok_or(Invalid("a PCX shorter than its header"))?;
    let word = |at: usize| usize::from(u16::from_le_bytes([head[at], head[at + 1]]));
    if head[3] != 8 {
        return Err(Invalid("a PCX of other than 8 bits a plane"));
    }
    let width = word(8).wrapping_sub(word(4)).wrapping_add(1) & 0xFFFF;
    let height = word(10).wrapping_sub(word(6)).wrapping_add(1) & 0xFFFF;
    let planes = usize::from(head[0x41]);
    let line = word(0x42);
    if !matches!(planes, 1 | 3) {
        return Err(Invalid("a PCX of other than one or three planes"));
    }
    if line < width {
        return Err(Invalid("a PCX whose rows are shorter than its width"));
    }
    Ok((width, height, planes, line))
}

/// A PCX file read and keyed (magenta transparent).
pub fn decode_pcx(file: &[u8]) -> Result<BigPicture, Invalid> {
    let (width, height, planes, line) = pcx_head(file)?;
    let count = checked_pixels(width as u32, height as u32)?;
    let palette_at = file.len().checked_sub(0x301);
    let palette = match (planes, palette_at) {
        (1, Some(at)) if file[at] == 0x0C && at >= super::pcx::HEADER_LEN => Some(&file[at + 1..]),
        (1, _) => return Err(Invalid("a PCX of one plane without its palette")),
        _ => None,
    };
    let data =
        &file[super::pcx::HEADER_LEN..palette_at.unwrap_or(file.len()).max(super::pcx::HEADER_LEN)];
    let total = line * planes * height;
    let mut raw = Vec::with_capacity(total);
    let mut bytes = data.iter().copied();
    while raw.len() < total {
        let byte = bytes
            .next()
            .ok_or(Invalid("a PCX that ends before its rows"))?;
        if byte >= 0xC0 {
            let run = usize::from(byte - 0xC0);
            let value = bytes
                .next()
                .ok_or(Invalid("a PCX that ends before its rows"))?;
            raw.resize((raw.len() + run).min(total), value);
        } else {
            raw.push(byte);
        }
    }
    let mut pixels = Vec::with_capacity(count);
    for y in 0..height {
        let row = &raw[y * line * planes..(y + 1) * line * planes];
        for x in 0..width {
            let (r, g, b) = match palette {
                Some(palette) => {
                    let n = usize::from(row[x]) * 3;
                    (palette[n], palette[n + 1], palette[n + 2])
                }
                None => (row[x], row[line + x], row[2 * line + x]),
            };
            pixels.push(keyed(r, g, b));
        }
    }
    Ok(BigPicture {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}

/// A colour of a keyed picture: magenta (by the top five bits of each colour) is transparent.
fn keyed(r: u8, g: u8, b: u8) -> u32 {
    let colour = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
    if colour & 0xF8_F8F8 == 0xF8_00F8 {
        0
    } else {
        0xFF00_0000 | colour
    }
}

// ---- shrinking ----

/// `picture` resampled to `width` x `height`: each new pixel the mean of the source pixels it
/// covers (colours weighted by alpha, so a transparent pixel's colour does not stain its
/// neighbours); a source smaller than the new size repeats its pixels.
pub fn resample(picture: &BigPicture, width: u32, height: u32) -> Vec<u32> {
    let (sw, sh) = (picture.width as usize, picture.height as usize);
    let (dw, dh) = (width as usize, height as usize);
    let mut out = Vec::with_capacity(dw * dh);
    for y in 0..dh {
        let (y0, y1) = span(y, sh, dh);
        for x in 0..dw {
            let (x0, x1) = span(x, sw, dw);
            let (mut a, mut r, mut g, mut b) = (0u64, 0u64, 0u64, 0u64);
            for sy in y0..y1 {
                for &p in &picture.pixels[sy * sw + x0..sy * sw + x1] {
                    let alpha = u64::from(p >> 24);
                    a += alpha;
                    r += alpha * u64::from((p >> 16) & 0xFF);
                    g += alpha * u64::from((p >> 8) & 0xFF);
                    b += alpha * u64::from(p & 0xFF);
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u64;
            out.push(if a == 0 {
                0
            } else {
                let half = a / 2;
                ((a / n) as u32) << 24
                    | (((r + half) / a) as u32) << 16
                    | (((g + half) / a) as u32) << 8
                    | ((b + half) / a) as u32
            });
        }
    }
    out
}

/// The source columns (or rows) a new one covers, at least one.
fn span(at: usize, from: usize, to: usize) -> (usize, usize) {
    let first = at * from / to;
    (first, ((at + 1) * from / to).max(first + 1))
}

// ---- the game's copy ----

/// The PNG that may stand beside (or instead of) the picture file `original`: its name with the
/// four-character ending (`.pcx`) swapped for `.png`. None for a name too short to have an ending.
pub fn png_name(original: &[u8]) -> Option<Vec<u8>> {
    let stem = original.len().checked_sub(4).filter(|&n| n > 0)?;
    if original[stem] != b'.' {
        return None;
    }
    let mut name = original[..stem].to_vec();
    name.extend_from_slice(b".png");
    Some(name)
}

/// Whether a picture of `width` x `height` is bigger than a texture of `texture` size in either
/// direction: the case where the picture is the big one and the game keeps a shrunk copy.
pub fn is_bigger(width: u32, height: u32, texture: (u32, u32)) -> bool {
    width > texture.0 || height > texture.1
}

/// How big the page a big picture of `file` size is drawn on, when the game's own picture is
/// `picture` and its texture `texture`: a picture smaller than its texture sits in the texture's
/// top-left corner (a dial of 128 x 128 in a texture of 256 x 256), so the big picture, at the
/// same scale, takes the same share of a page as much bigger than itself as the texture is than
/// the game's picture.
pub fn page_size(file: (u32, u32), picture: (u32, u32), texture: (u32, u32)) -> (u32, u32) {
    let scaled = |file: u32, picture: u32, texture: u32| {
        (u64::from(file) * u64::from(texture)).div_ceil(u64::from(picture.max(1))) as u32
    };
    (
        scaled(file.0, picture.0, texture.0),
        scaled(file.1, picture.1, texture.1),
    )
}

/// `picture` put in the top-left corner of a page of `page` size (what the game leaves outside
/// its picture in the texture is blank: transparent black).
pub fn on_page(picture: BigPicture, page: (u32, u32)) -> BigPicture {
    if (picture.width, picture.height) == page {
        return picture;
    }
    let mut pixels = vec![0u32; page.0 as usize * page.1 as usize];
    let width = picture.width.min(page.0) as usize;
    for (y, row) in picture
        .pixels
        .chunks_exact(picture.width.max(1) as usize)
        .take(page.1 as usize)
        .enumerate()
    {
        pixels[y * page.0 as usize..][..width].copy_from_slice(&row[..width]);
    }
    BigPicture {
        width: page.0,
        height: page.1,
        pixels,
    }
}

/// A picture made into what the game keeps of a texture (`width` x `height`, its own size):
/// the colours as the game reads a picture's file, and, for a texture whose transparency comes
/// from a second picture, that picture's pixels (the inverse of the alpha in each pixel's first
/// byte). For a texture keyed by colour, a transparent pixel (alpha under half) becomes the key,
/// magenta, and an opaque pixel that looks like the key is nudged off it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameCopy {
    pub colours: Vec<u32>,
    pub second: Option<Vec<u32>>,
}

pub fn game_copy(picture: &BigPicture, width: u32, height: u32, second_picture: bool) -> GameCopy {
    let mut colours = if (picture.width, picture.height) == (width, height) {
        picture.pixels.clone()
    } else {
        resample(picture, width, height)
    };
    if second_picture {
        let second = colours
            .iter()
            .map(|p| u32::from(!((p >> 24) as u8)))
            .collect();
        for p in &mut colours {
            *p &= 0xFF_FFFF;
        }
        return GameCopy {
            colours,
            second: Some(second),
        };
    }
    for p in &mut colours {
        *p = if *p >> 24 < 0x80 {
            0xFF_FF00FF
        } else if *p & 0xF8_F8F8 == 0xF8_00F8 {
            // Green up by one step of the keying's five bits.
            0xFF00_0000 | (*p & 0xFF_FFFF) | 0x00_0800
        } else {
            0xFF00_0000 | (*p & 0xFF_FFFF)
        };
    }
    GameCopy {
        colours,
        second: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec_zlib;

    fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut c = (body.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(body);
        c.extend_from_slice(&[0; 4]);
        c
    }

    /// A PNG of `colour_type` with `rows` (already filtered, each starting with its filter byte)
    /// cut into two data chunks.
    fn png(width: u32, height: u32, colour_type: u8, rows: &[u8], extra: &[Vec<u8>]) -> Vec<u8> {
        let mut head = width.to_be_bytes().to_vec();
        head.extend_from_slice(&height.to_be_bytes());
        head.extend_from_slice(&[8, colour_type, 0, 0, 0]);
        let mut file = super::super::png::SIGNATURE.to_vec();
        file.extend(chunk(b"IHDR", &head));
        for e in extra {
            file.extend_from_slice(e);
        }
        let packed = compress_to_vec_zlib(rows, 6);
        let (a, b) = packed.split_at(packed.len() / 2);
        file.extend(chunk(b"IDAT", a));
        file.extend(chunk(b"IDAT", b));
        file.extend(chunk(b"IEND", &[]));
        file
    }

    #[test]
    fn a_picture_smaller_than_its_texture_sits_in_the_corner_of_a_scaled_page() {
        assert_eq!(page_size((512, 512), (128, 128), (256, 256)), (1024, 1024));
        assert_eq!(page_size((512, 512), (256, 256), (256, 256)), (512, 512));
        assert_eq!(page_size((300, 100), (100, 50), (200, 50)), (600, 100));
        let picture = BigPicture {
            width: 2,
            height: 1,
            pixels: vec![7, 8],
        };
        let page = on_page(picture, (3, 2));
        assert_eq!((page.width, page.height), (3, 2));
        assert_eq!(page.pixels, [7, 8, 0, 0, 0, 0]);
    }

    #[test]
    fn rgba_png_keeps_its_alpha() {
        let rows = [0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 9, 10, 11, 12, 13, 14, 15, 16];
        let p = decode(&png(2, 2, 6, &rows, &[])).unwrap();
        assert_eq!((p.width, p.height), (2, 2));
        assert_eq!(p.pixels[0], 0x04_010203);
        assert_eq!(p.pixels[3], 0x10_0D0E0F);
    }

    #[test]
    fn every_filter_is_undone() {
        // Four rows of one RGB pixel pair each, filtered 1 .. 4 over the rows 10 20 30 40 50 60,
        // 11 21 31 41 51 61, ...
        let truth: [[u8; 6]; 4] = [
            [10, 20, 30, 40, 50, 60],
            [15, 27, 31, 45, 52, 70],
            [20, 22, 40, 41, 60, 80],
            [30, 20, 33, 44, 59, 90],
        ];
        let mut rows = Vec::new();
        for (row, filter) in (0..4).zip(1u8..) {
            rows.push(filter);
            for i in 0..6 {
                let left = if i >= 3 { truth[row][i - 3] } else { 0 };
                let up = if row > 0 { truth[row - 1][i] } else { 0 };
                let up_left = if row > 0 && i >= 3 {
                    truth[row - 1][i - 3]
                } else {
                    0
                };
                let predicted = match filter {
                    1 => left,
                    2 => up,
                    3 => ((u32::from(left) + u32::from(up)) >> 1) as u8,
                    _ => paeth(left, up, up_left),
                };
                rows.push(truth[row][i].wrapping_sub(predicted));
            }
        }
        let p = decode_png(&png(2, 4, 2, &rows, &[])).unwrap();
        for (row, line) in truth.iter().enumerate() {
            for x in 0..2 {
                let c = &line[x * 3..x * 3 + 3];
                let want =
                    0xFF00_0000 | u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
                assert_eq!(p.pixels[row * 2 + x], want, "row {row} x {x}");
            }
        }
    }

    #[test]
    fn a_palette_png_takes_its_transparency() {
        let extra = [chunk(b"PLTE", &[1, 2, 3, 4, 5, 6]), chunk(b"tRNS", &[0x40])];
        let p = decode_png(&png(2, 1, 3, &[0, 0, 1], &extra)).unwrap();
        assert_eq!(p.pixels, [0x40_010203, 0xFF_040506]);
    }

    #[test]
    fn a_non_square_png_of_any_size() {
        let mut rows = Vec::new();
        for _ in 0..3 {
            rows.push(0);
            rows.extend(std::iter::repeat_n(7u8, 5));
        }
        let p = decode_png(&png(5, 3, 0, &rows, &[])).unwrap();
        assert_eq!((p.width, p.height, p.pixels.len()), (5, 3, 15));
        assert_eq!(size_of(&png(5, 3, 0, &rows, &[])), Ok((5, 3)));
    }

    #[test]
    fn damaged_pngs_are_refused() {
        let good = png(1, 1, 6, &[0, 1, 2, 3, 4], &[]);
        assert!(decode(&good[..good.len() - 20]).is_err());
        assert!(decode_png(&png(1, 1, 6, &[0, 1, 2], &[])).is_err());
        assert!(decode_png(&png(1, 1, 6, &[9, 1, 2, 3, 4], &[])).is_err());
        assert!(decode(b"plain text, not a picture").is_err());
        assert!(decode_png(&png(70000, 70000, 6, &[0], &[])).is_err());
    }

    fn pcx(width: u16, height: u16, planes: u8, rle: &[u8], palette: Option<&[u8]>) -> Vec<u8> {
        let mut f = vec![0u8; 0x80];
        f[0] = 0x0A;
        f[2] = 1;
        f[3] = 8;
        f[8..10].copy_from_slice(&(width - 1).to_le_bytes());
        f[10..12].copy_from_slice(&(height - 1).to_le_bytes());
        f[0x41] = planes;
        f[0x42..0x44].copy_from_slice(&width.to_le_bytes());
        f.extend_from_slice(rle);
        if let Some(p) = palette {
            f.push(0x0C);
            f.extend_from_slice(p);
        }
        f
    }

    #[test]
    fn a_palette_pcx_is_keyed() {
        let mut palette = vec![0u8; 0x300];
        palette[3..6].copy_from_slice(&[0xFF, 0, 0xFF]);
        palette[6..9].copy_from_slice(&[10, 20, 30]);
        // Row one: 0, 1; row two: 2 twice as a run.
        let file = pcx(2, 2, 1, &[0, 1, 0xC2, 2], Some(&palette));
        assert_eq!(size_of(&file), Ok((2, 2)));
        let p = decode(&file).unwrap();
        assert_eq!(p.pixels, [0xFF00_0000, 0, 0xFF0A141E, 0xFF0A141E]);
    }

    #[test]
    fn a_three_plane_pcx_and_a_short_one() {
        // One row of two pixels: reds 1 2, greens 3 4, blues 5 6.
        let file = pcx(2, 1, 3, &[1, 2, 3, 4, 5, 6], None);
        assert_eq!(decode(&file).unwrap().pixels, [0xFF010305, 0xFF020406]);
        assert!(decode(&pcx(2, 1, 3, &[1, 2, 3], None)).is_err());
        assert!(decode(&pcx(2, 1, 1, &[1, 2], None)).is_err());
    }

    #[test]
    fn shrinking_averages_and_spares_transparent_colours() {
        let p = BigPicture {
            width: 2,
            height: 2,
            pixels: vec![0xFF_000000, 0xFF_FFFFFF, 0xFF_FFFFFF, 0xFF_000000],
        };
        assert_eq!(resample(&p, 1, 1), [0xFF_808080]);
        let keyed = BigPicture {
            width: 2,
            height: 1,
            pixels: vec![0xFF_102030, 0x00_FF00FF],
        };
        // Half transparent, the colour that of the opaque pixel alone.
        assert_eq!(resample(&keyed, 1, 1), [0x7F_102030]);
        // Smaller than the new size: pixels repeat.
        assert_eq!(
            resample(&p, 4, 4)[..4],
            [0xFF_000000, 0xFF_000000, 0xFF_FFFFFF, 0xFF_FFFFFF]
        );
        // A non-square source onto a square.
        let wide = BigPicture {
            width: 4,
            height: 1,
            pixels: vec![0xFF_000000, 0xFF_000000, 0xFF_FFFFFF, 0xFF_FFFFFF],
        };
        assert_eq!(
            resample(&wide, 2, 2),
            [0xFF_000000, 0xFF_FFFFFF, 0xFF_000000, 0xFF_FFFFFF]
        );
    }

    #[test]
    fn the_png_beside_a_picture_swaps_the_ending() {
        assert_eq!(
            png_name(b"files\\a\\TX0900.PCX").unwrap(),
            b"files\\a\\TX0900.png"
        );
        assert!(png_name(b"abc").is_none());
        assert!(png_name(b"noending").is_none());
        assert!(is_bigger(512, 256, (256, 256)));
        assert!(is_bigger(256, 257, (256, 256)));
        assert!(!is_bigger(256, 256, (256, 256)));
        assert!(!is_bigger(128, 64, (256, 256)));
    }

    #[test]
    fn the_games_copy_by_how_the_texture_is_transparent() {
        let p = BigPicture {
            width: 2,
            height: 1,
            pixels: vec![0x10_102030, 0xFF_F800F8],
        };
        let keyed = game_copy(&p, 2, 1, false);
        assert_eq!(keyed.colours, [0xFF_FF00FF, 0xFF_F808F8]);
        let kept = game_copy(&p, 2, 1, true);
        assert_eq!(kept.colours, [0x00_102030, 0x00_F800F8]);
        assert_eq!(kept.second, Some(vec![0xEF, 0x00]));
        // Shrunk to the texture's size first.
        assert_eq!(game_copy(&p, 1, 1, true).colours.len(), 1);
    }
}
