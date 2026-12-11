//! Replacement pictures of any size: a PNG or a PCX read into 0xAARRGGBB pixels, and shrunk to
//! the size the game keeps for its own use.
//!
//! A PNG is 8 bits a channel (grey, grey and alpha, colour, colour and alpha, or a palette whose
//! `tRNS` chunk gives its alphas), not interlaced, with any number of data chunks; it keeps its
//! own alpha, and a PNG with none is keyed as a PCX is (`has_alpha` tells which it is). A PCX is as the game's own pictures are (one plane with a palette at the end, or
//! three planes of red, green and blue) and is keyed as they are: magenta (by the top five bits
//! of each colour) is transparent, anything else opaque. Check sums are not looked at.

use crate::Invalid;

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

impl BigPicture {
    /// A picture of `side` squared pixels, all opaque white: what the game's texture holds when
    /// the picture file it asks for cannot be read (the texture's pixels start as white).
    pub fn white(side: u32) -> Self {
        Self {
            width: side,
            height: side,
            pixels: vec![0xFFFF_FFFF; side as usize * side as usize],
        }
    }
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

/// Whether the PNG whose first bytes are `head` has an alpha of its own: a colour type with an
/// alpha channel, or a palette with a `tRNS` chunk (found among the chunks `head` holds, which
/// come before the picture's data). A PCX, or a head that ends before it can be told, has none.
pub fn has_alpha(head: &[u8]) -> bool {
    if !head.starts_with(&super::png::SIGNATURE) {
        return false;
    }
    let mut at = 8usize;
    let mut colour_type = None;
    while let Some(chunk) = head.get(at..at + 8) {
        let length = be(chunk, 0) as usize;
        match &chunk[4..8] {
            b"IHDR" => colour_type = head.get(at + 8 + 9).copied(),
            b"tRNS" => return colour_type == Some(3),
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
        at = match (at + 12).checked_add(length) {
            Some(next) => next,
            None => break,
        };
    }
    matches!(colour_type, Some(4 | 6))
}

fn be(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The most bytes of a picture file read whole (a PNG that large holds a picture the game's
/// pixel limit already bounds; this stops a file read before its header is looked at).
pub const MOST_PICTURE_FILE_BYTES: u64 = 256 << 20;

/// An empty list with room for `count` pixels, or why the room cannot be had (a picture of
/// the size the limits allow can still be more than a 32-bit program can hold).
fn pixel_room(count: usize) -> Result<Vec<u32>, Invalid> {
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(count)
        .map_err(|_| Invalid("a picture too large for the memory there is"))?;
    Ok(pixels)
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

/// The Paeth predictor, without branches (the data decides which of the three it is, and
/// photographs make that unpredictable).
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (i16::from(a), i16::from(b), i16::from(c));
    // |p - a|, |p - b|, |p - c| for p = a + b - c.
    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    let take_a = pa <= pb && pa <= pc;
    let take_b = !take_a && pb <= pc;
    let picked = if take_a {
        a
    } else if take_b {
        b
    } else {
        c
    };
    picked as u8
}

/// One row of `B`-byte pixels unfiltered in `cur`, given the row above it (`prev`, already
/// unfiltered; zeros for the first row).
fn unfilter_row<const B: usize>(filter: u8, cur: &mut [u8], prev: &[u8]) -> Result<(), Invalid> {
    let mut left = [0u8; B];
    let mut up_left = [0u8; B];
    match filter {
        0 => {}
        1 => {
            for pixel in cur.as_chunks_mut::<B>().0.iter_mut() {
                for c in 0..B {
                    pixel[c] = pixel[c].wrapping_add(left[c]);
                }
                left = *pixel;
            }
        }
        2 => {
            for (c, u) in cur.iter_mut().zip(prev) {
                *c = c.wrapping_add(*u);
            }
        }
        3 => {
            for (pixel, up) in cur
                .as_chunks_mut::<B>()
                .0
                .iter_mut()
                .zip(prev.as_chunks::<B>().0)
            {
                for c in 0..B {
                    let mean = ((u16::from(left[c]) + u16::from(up[c])) >> 1) as u8;
                    pixel[c] = pixel[c].wrapping_add(mean);
                }
                left = *pixel;
            }
        }
        4 => {
            for (pixel, up) in cur
                .as_chunks_mut::<B>()
                .0
                .iter_mut()
                .zip(prev.as_chunks::<B>().0)
            {
                for c in 0..B {
                    pixel[c] = pixel[c].wrapping_add(paeth(left[c], up[c], up_left[c]));
                }
                left = *pixel;
                up_left = *up;
            }
        }
        _ => return Err(Invalid("a PNG row filter above 4")),
    }
    Ok(())
}

/// `rows` rows of `row_bytes` (each after its filter byte) in `data` unfiltered in place, `step`
/// bytes being a pixel; the rows stay where they are, each with its filter byte before it.
fn unfilter(data: &mut [u8], row_bytes: usize, rows: usize, step: usize) -> Result<(), Invalid> {
    let stride = row_bytes + 1;
    if data.len() < stride * rows {
        return Err(Invalid("a PNG with fewer rows than its header says"));
    }
    let zeros = vec![0u8; row_bytes];
    for row in 0..rows {
        let (done, rest) = data.split_at_mut(row * stride);
        let prev = match row {
            0 => &zeros[..],
            _ => &done[(row - 1) * stride + 1..],
        };
        let (filter, cur) = (rest[0], &mut rest[1..stride]);
        match step {
            1 => unfilter_row::<1>(filter, cur, prev)?,
            2 => unfilter_row::<2>(filter, cur, prev)?,
            3 => unfilter_row::<3>(filter, cur, prev)?,
            _ => unfilter_row::<4>(filter, cur, prev)?,
        }
    }
    Ok(())
}

/// How many bytes at the start of a PNG hold its signature and its header chunk.
pub const PNG_HEADER_BYTES: usize = 8 + 8 + 13;

/// Whether the start of a PNG (`PNG_HEADER_BYTES` of it) is a header `decode_png` takes: the
/// picture's size, bit depth, colour type and lack of interlacing, without reading its data.
pub fn check_png_header(head: &[u8]) -> Result<(), Invalid> {
    if !head.starts_with(&super::png::SIGNATURE) {
        return Err(Invalid("a file that is not a PNG"));
    }
    let chunk = head
        .get(8..PNG_HEADER_BYTES)
        .filter(|chunk| &chunk[4..8] == b"IHDR" && be(chunk, 0) >= 13)
        .ok_or(Invalid("a PNG that does not begin with its header"))?;
    let body = &chunk[8..];
    checked_pixels(be(body, 0), be(body, 4))?;
    if body[8] != 8 {
        return Err(Invalid("a PNG bit depth other than 8"));
    }
    if body[12] != 0 {
        return Err(Invalid("an interlaced PNG"));
    }
    if !matches!(body[9], 0 | 2 | 3 | 4 | 6) {
        return Err(Invalid("a PNG colour type that is not known"));
    }
    Ok(())
}

/// A PNG file read (a pixel without alpha is keyed as a PCX's: magenta is transparent).
pub fn decode_png(file: &[u8]) -> Result<BigPicture, Invalid> {
    decode_png_keyed(file, true)
}

/// A PNG file read as it is: no colour is a transparent one, and a pixel with no alpha is opaque.
pub fn decode_png_unkeyed(file: &[u8]) -> Result<BigPicture, Invalid> {
    decode_png_keyed(file, false)
}

/// `decode_png`, magenta keyed as transparent in a pixel of no alpha when `keying`.
fn decode_png_keyed(file: &[u8], keying: bool) -> Result<BigPicture, Invalid> {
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
    let stride = row_bytes + 1;
    let expected = stride * height as usize;
    let Ok(mut raw) = fdeflate::decompress_to_vec_bounded(&data, expected + 1) else {
        return Err(Invalid("PNG data that does not inflate cleanly"));
    };
    if raw.len() > expected {
        return Err(Invalid("PNG data with more rows than its header says"));
    }
    unfilter(&mut raw, row_bytes, height as usize, step)?;
    let argb = |a: u8, r: u8, g: u8, b: u8| {
        u32::from(a) << 24 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
    };
    // A PNG without alpha is keyed as a PCX is: magenta is the picture's transparent colour.
    let opaque = transparency.is_empty();
    let keyed = |r: u8, g: u8, b: u8| {
        if keying {
            keyed(r, g, b)
        } else {
            argb(255, r, g, b)
        }
    };
    let mut pixels = pixel_room(count)?;
    for row in raw.chunks_exact(stride) {
        let row = &row[1..];
        match colour_type {
            0 => pixels.extend(row.iter().map(|&g| argb(255, g, g, g))),
            4 => pixels.extend(
                row.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| argb(p[1], p[0], p[0], p[0])),
            ),
            2 => pixels.extend(
                row.as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| keyed(p[0], p[1], p[2])),
            ),
            6 => pixels.extend(
                row.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| argb(p[3], p[0], p[1], p[2])),
            ),
            _ => {
                for &index in row {
                    let [r, g, b] = *palette
                        .get(index as usize)
                        .ok_or(Invalid("a PNG pixel past its palette"))?;
                    pixels.push(if opaque {
                        keyed(r, g, b)
                    } else {
                        argb(
                            transparency.get(index as usize).copied().unwrap_or(255),
                            r,
                            g,
                            b,
                        )
                    });
                }
            }
        }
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

/// The most bytes of a row one byte of a PCX's data can stand for (a run's count has six bits,
/// and its value is a second byte: this bound is the looser, simpler one).
const PCX_MOST_RUN: usize = 63;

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
    // The picture's data ends where a palette begins; a file of three planes has none.
    let data_end = match palette {
        Some(_) => palette_at.unwrap_or(file.len()),
        None => file.len(),
    };
    let data = &file[super::pcx::HEADER_LEN..data_end.max(super::pcx::HEADER_LEN)];
    // A row may be longer than the picture is wide (the header says both), so the rows' bytes
    // are bounded apart from the pixels: by the pixel limit, and by what the file's data can
    // make at all, before any room is taken for them.
    checked_pixels(line as u32, height as u32)?;
    let total = line * planes * height;
    if total > data.len().saturating_mul(PCX_MOST_RUN) {
        return Err(Invalid("a PCX that ends before its rows"));
    }
    let mut raw: Vec<u8> = Vec::new();
    raw.try_reserve_exact(total)
        .map_err(|_| Invalid("a picture too large for the memory there is"))?;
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
    let mut pixels = pixel_room(count)?;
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

/// Where a picture file of a texture comes from, for `png_wins`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// There is no such file.
    Missing,
    /// The game's own folders (the replacement PNGs installed beside the originals included).
    Game,
    /// A mod in force, by its place in the order of the mods (0 first, which wins).
    Mod(usize),
}

/// Whether the PNG of a texture is the file to use rather than its PCX: the one from the upper
/// layer wins (a mod's file over the game's, an earlier mod's over a later one's), and a PNG wins
/// over the PCX of the same layer.
pub fn png_wins(png: Layer, pcx: Layer) -> bool {
    match (png, pcx) {
        (Layer::Missing, _) => false,
        (_, Layer::Missing) => true,
        (Layer::Game, Layer::Game) => true,
        (Layer::Game, Layer::Mod(_)) => false,
        (Layer::Mod(_), Layer::Game) => true,
        (Layer::Mod(png), Layer::Mod(pcx)) => png <= pcx,
    }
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
///
/// Refused when the page would be of more pixels than a picture may have (`MOST_PIXELS`): a small
/// file of a large declared size over a picture in the corner of its texture would otherwise ask
/// for a page many times the file's own size.
pub fn page_size(
    file: (u32, u32),
    picture: (u32, u32),
    texture: (u32, u32),
) -> Result<(u32, u32), Invalid> {
    let scaled = |file: u32, picture: u32, texture: u32| {
        (u64::from(file) * u64::from(texture)).div_ceil(u64::from(picture.max(1)))
    };
    let width = scaled(file.0, picture.0, texture.0);
    let height = scaled(file.1, picture.1, texture.1);
    match (u32::try_from(width), u32::try_from(height)) {
        (Ok(width), Ok(height)) if u64::from(width) * u64::from(height) <= MOST_PIXELS => {
            Ok((width, height))
        }
        _ => Err(Invalid(PAGE_TOO_LARGE)),
    }
}

/// Why a big picture whose page is past `MOST_PIXELS` is refused.
pub const PAGE_TOO_LARGE: &str =
    "a picture that, at the scale of the game's own, needs a page of more pixels than are taken";

/// `picture` put in the top-left corner of a page of `page` size (what the game leaves outside
/// its picture in the texture is blank: transparent black). Refused when the page is past the
/// pixel limit or the memory for it cannot be had.
pub fn on_page(picture: BigPicture, page: (u32, u32)) -> Result<BigPicture, Invalid> {
    if (picture.width, picture.height) == page {
        return Ok(picture);
    }
    let count = checked_pixels(page.0, page.1).map_err(|_| Invalid(PAGE_TOO_LARGE))?;
    let mut pixels = pixel_room(count)?;
    pixels.resize(count, 0u32);
    let width = picture.width.min(page.0) as usize;
    for (y, row) in picture
        .pixels
        .chunks_exact(picture.width.max(1) as usize)
        .take(page.1 as usize)
        .enumerate()
    {
        pixels[y * page.0 as usize..][..width].copy_from_slice(&row[..width]);
    }
    Ok(BigPicture {
        width: page.0,
        height: page.1,
        pixels,
    })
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
    finish_game_copy(shrink(picture, width, height), second_picture)
}

/// `picture`'s pixels at `width` x `height`: as they are when it is that size, else resampled.
pub fn shrink(picture: &BigPicture, width: u32, height: u32) -> Vec<u32> {
    if (picture.width, picture.height) == (width, height) {
        picture.pixels.clone()
    } else {
        resample(picture, width, height)
    }
}

/// A picture file read, with the alpha of `mask` when the file has none of its own (a PNG with
/// alpha keeps it; a PNG without, or a PCX, takes the mask's, where there is one).
pub fn decode_masked(file: &[u8], mask: Option<&AlphaMask>) -> Result<BigPicture, Invalid> {
    let mut picture = decode(file)?;
    if let Some(mask) = mask
        && !has_alpha(file)
    {
        mask.apply(&mut picture);
    }
    Ok(picture)
}

/// `game_copy` of a picture already shrunk to the texture's size (`colours`, 0xAARRGGBB).
pub fn finish_game_copy(mut colours: Vec<u32>, second_picture: bool) -> GameCopy {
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

// ---- the second picture's alpha ----

/// The transparency of a texture whose alpha is a second picture (the HUD's pages), as a plane
/// of alphas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlphaMask {
    pub width: u32,
    pub height: u32,
    pub alpha: Vec<u8>,
}

impl AlphaMask {
    /// The mask a second picture makes: the inverse of each pixel's blue (the picture is grey).
    pub fn from_second_picture(picture: &BigPicture) -> Self {
        Self {
            width: picture.width,
            height: picture.height,
            alpha: picture.pixels.iter().map(|p| !(*p as u8)).collect(),
        }
    }

    /// `picture`'s alpha made the mask's, stretched to the picture's size (a bilinear stretch,
    /// so that the edge of a shape stays soft at any size).
    pub fn apply(&self, picture: &mut BigPicture) {
        let (w, h) = (picture.width as usize, picture.height as usize);
        let (mw, mh) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || mw == 0 || mh == 0 || self.alpha.len() < mw * mh {
            return;
        }
        let columns: Vec<(usize, usize, u32)> = (0..w).map(|x| taps(x, w, mw)).collect();
        for (y, row) in picture.pixels.chunks_exact_mut(w).enumerate() {
            let (y0, y1, fy) = taps(y, h, mh);
            for (pixel, &(x0, x1, fx)) in row.iter_mut().zip(&columns) {
                let at = |sx: usize, sy: usize| u32::from(self.alpha[sy * mw + sx]);
                let top = at(x0, y0) * (256 - fx) + at(x1, y0) * fx;
                let bottom = at(x0, y1) * (256 - fx) + at(x1, y1) * fx;
                let alpha = (top * (256 - fy) + bottom * fy + (1 << 15)) >> 16;
                *pixel = (*pixel & 0xFF_FFFF) | alpha.min(255) << 24;
            }
        }
    }
}

/// The two source cells and the weight (of the second, out of 256) of destination cell `at` of
/// `to`, stretching `from` cells over them.
fn taps(at: usize, to: usize, from: usize) -> (usize, usize, u32) {
    // The cell's centre, in 1/256 of a source cell, measured from the first cell's centre.
    let centre = (((2 * at + 1) * from * 256) / (2 * to)) as i64 - 128;
    let centre = centre.clamp(0, ((from - 1) * 256) as i64) as usize;
    let first = centre / 256;
    (first, (first + 1).min(from - 1), (centre % 256) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec_zlib;

    #[test]
    fn a_white_picture_is_opaque_white_all_over() {
        let white = BigPicture::white(4);
        assert_eq!((white.width, white.height), (4, 4));
        assert_eq!(white.pixels.len(), 16);
        assert!(white.pixels.iter().all(|&p| p == 0xFFFF_FFFF));
    }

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
    fn the_upper_layers_file_wins_and_a_png_wins_a_tie() {
        use Layer::{Game, Missing, Mod};
        assert!(png_wins(Game, Game));
        assert!(png_wins(Game, Missing));
        assert!(!png_wins(Missing, Game));
        // A mod's PCX is above the game's PNG; a mod's PNG above the game's PCX.
        assert!(!png_wins(Game, Mod(2)));
        assert!(png_wins(Mod(2), Game));
        assert!(png_wins(Mod(1), Mod(1)));
        assert!(png_wins(Mod(0), Mod(1)));
        assert!(!png_wins(Mod(1), Mod(0)));
    }

    #[test]
    fn a_picture_smaller_than_its_texture_sits_in_the_corner_of_a_scaled_page() {
        assert_eq!(
            page_size((512, 512), (128, 128), (256, 256)),
            Ok((1024, 1024))
        );
        assert_eq!(
            page_size((512, 512), (256, 256), (256, 256)),
            Ok((512, 512))
        );
        assert_eq!(page_size((300, 100), (100, 50), (200, 50)), Ok((600, 100)));
        let picture = BigPicture {
            width: 2,
            height: 1,
            pixels: vec![7, 8],
        };
        let page = on_page(picture, (3, 2)).unwrap();
        assert_eq!((page.width, page.height), (3, 2));
        assert_eq!(page.pixels, [7, 8, 0, 0, 0, 0]);
    }

    #[test]
    fn a_page_of_more_pixels_than_a_picture_may_have_is_refused() {
        // A file within the pixel limit over a picture in the corner of its texture: the page
        // would be sixteen times the file.
        assert_eq!(
            page_size((8192, 8192), (64, 64), (256, 256)),
            Err(Invalid(PAGE_TOO_LARGE))
        );
        // A side past what a width can say.
        assert_eq!(
            page_size((u32::MAX, 1), (1, 1), (256, 1)),
            Err(Invalid(PAGE_TOO_LARGE))
        );
        // The largest page taken is still given.
        assert_eq!(
            page_size((8192, 8192), (128, 128), (256, 256)),
            Ok((16384, 16384))
        );
        let picture = BigPicture {
            width: 1,
            height: 1,
            pixels: vec![1],
        };
        assert_eq!(
            on_page(picture, (32768, 32768)).map(|page| page.width),
            Err(Invalid(PAGE_TOO_LARGE))
        );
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
    fn a_pcx_whose_header_asks_for_more_than_its_data_holds_is_refused_before_room_is_taken() {
        // 65535 bytes a row of three planes, 65535 rows, one pixel wide: 12 GB of rows from a
        // file of a few bytes.
        let mut file = pcx(1, 0xFFFF, 3, &[0xFF, 0], None);
        file[0x42..0x44].copy_from_slice(&0xFFFFu16.to_le_bytes());
        assert_eq!(size_of(&file), Ok((1, 0xFFFF)));
        assert!(decode(&file).is_err());
        // Rows within the pixel limit that the data still cannot fill.
        let mut file = pcx(1, 4096, 3, &[0xFF, 0], None);
        file[0x42..0x44].copy_from_slice(&0xFFFFu16.to_le_bytes());
        assert_eq!(
            decode(&file),
            Err(Invalid("a PCX that ends before its rows"))
        );
        // The widest and tallest a header can say, with a palette.
        let file = pcx(0xFFFF, 0xFFFF, 1, &[0xFF, 0], Some(&[0; 0x300]));
        assert!(decode(&file).is_err());
        // A header of no size at all, and coordinates the wrong way round.
        let mut file = pcx(1, 1, 1, &[0], Some(&[0; 0x300]));
        file[4..12].copy_from_slice(&[9, 0, 9, 0, 0, 0, 0, 0]);
        assert!(decode(&file).is_err());
    }

    #[test]
    fn a_png_whose_header_asks_for_more_than_is_taken_is_refused_by_its_head_alone() {
        for (width, height) in [
            (u32::MAX, u32::MAX),
            (0x8000_0000, 1),
            (1, 0x8000_0000),
            (0x1_0000, 0x1_0000),
            (0, 0),
            (0, 16),
        ] {
            let file = png(width, height, 6, &[0], &[]);
            assert!(check_png_header(&file[..PNG_HEADER_BYTES]).is_err());
            assert!(decode(&file).is_err(), "{width} x {height}");
        }
        // The largest picture taken, with no data to speak of: refused without its pixels' room.
        let file = png(1 << 14, 1 << 14, 6, &[0], &[]);
        assert!(check_png_header(&file[..PNG_HEADER_BYTES]).is_ok());
        assert!(decode(&file).is_err());
        // Chunks that say they are longer than the file, and a file of nothing but its signature.
        let mut long = png(1, 1, 6, &[0, 1, 2, 3, 4], &[]);
        long[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(decode(&long).is_err());
        // The walk over the chunks ends at the one that reaches past the file.
        assert!(has_alpha(&long));
        assert!(decode(&crate::gfx::png::SIGNATURE).is_err());
        // A palette picture whose pixels point past its palette.
        assert!(decode(&png(1, 1, 3, &[0, 200], &[chunk(b"PLTE", &[1, 2, 3])])).is_err());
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
    fn a_three_plane_pcx_longer_than_a_palette_is_read_to_its_end() {
        // 300 pixels of one colour, a file longer than the 769 bytes a palette takes.
        let rows: Vec<u8> = (0..900).map(|at| if at < 600 { 1 } else { 7 }).collect();
        let picture = decode(&pcx(300, 1, 3, &rows, None)).unwrap();
        assert!(picture.pixels.iter().all(|&p| p == 0xFF_010107));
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

    /// The PNG specification's own definition of the filters, a byte at a time.
    fn reference_unfilter(data: &[u8], row_bytes: usize, rows: usize, step: usize) -> Vec<u8> {
        let mut out = vec![0u8; row_bytes * rows];
        for row in 0..rows {
            let line = &data[row * (row_bytes + 1)..][..row_bytes + 1];
            for i in 0..row_bytes {
                let at = |r: usize, j: isize| -> u8 {
                    if j < 0 {
                        0
                    } else {
                        out[r * row_bytes + j as usize]
                    }
                };
                let left = at(row, i as isize - step as isize);
                let (up, up_left) = if row == 0 {
                    (0, 0)
                } else {
                    (
                        at(row - 1, i as isize),
                        at(row - 1, i as isize - step as isize),
                    )
                };
                let predicted = match line[0] {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((u32::from(left) + u32::from(up)) / 2) as u8,
                    _ => paeth(left, up, up_left),
                };
                out[row * row_bytes + i] = line[1 + i].wrapping_add(predicted);
            }
        }
        out
    }

    #[test]
    fn every_filter_at_every_pixel_size_is_undone_as_the_specification_says() {
        let mut seed = 0x1234_5678u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        for step in 1..=4usize {
            let (width, rows) = (7usize, 9usize);
            let row_bytes = width * step;
            let mut data = Vec::new();
            for row in 0..rows {
                data.push((row % 5) as u8);
                data.extend((0..row_bytes).map(|_| next()));
            }
            let want = reference_unfilter(&data, row_bytes, rows, step);
            let mut got = data.clone();
            unfilter(&mut got, row_bytes, rows, step).unwrap();
            let rows_only: Vec<u8> = got
                .chunks_exact(row_bytes + 1)
                .flat_map(|r| r[1..].to_vec())
                .collect();
            assert_eq!(rows_only, want, "pixels of {step} bytes");
        }
    }

    #[test]
    fn a_png_without_alpha_is_keyed_and_one_with_alpha_is_not() {
        // Two colour pixels: magenta and a blue.
        let rows = [0, 0xFF, 0x00, 0xFF, 1, 2, 3];
        let opaque = png(2, 1, 2, &rows, &[]);
        assert!(!has_alpha(&opaque));
        assert_eq!(decode(&opaque).unwrap().pixels, [0, 0xFF_010203]);
        let with = png(1, 1, 6, &[0, 0xFF, 0, 0xFF, 0xFF], &[]);
        assert!(has_alpha(&with));
        assert_eq!(decode(&with).unwrap().pixels, [0xFF_FF00FF]);
        let palette = [chunk(b"PLTE", &[0xFF, 0, 0xFF, 4, 5, 6])];
        let plain = png(2, 1, 3, &[0, 0, 1], &palette);
        assert!(!has_alpha(&plain));
        assert_eq!(decode(&plain).unwrap().pixels, [0, 0xFF_040506]);
        let tinted = png(
            2,
            1,
            3,
            &[0, 0, 1],
            &[palette[0].clone(), chunk(b"tRNS", &[0x40])],
        );
        assert!(has_alpha(&tinted));
        assert_eq!(decode(&tinted).unwrap().pixels, [0x40_FF00FF, 0xFF_040506]);
        assert!(!has_alpha(&png(1, 1, 2, &[0, 1, 2, 3], &[])[..20]));
        assert!(!has_alpha(b"not a picture"));
    }

    #[test]
    fn a_second_picture_makes_the_alpha_of_a_bigger_picture() {
        // A mask of two columns: opaque on the left (grey 0), transparent on the right (255).
        let second = BigPicture {
            width: 2,
            height: 1,
            pixels: vec![0xFF_000000, 0xFF_FFFFFF],
        };
        let mask = AlphaMask::from_second_picture(&second);
        assert_eq!(mask.alpha, [255, 0]);
        let mut big = BigPicture {
            width: 8,
            height: 2,
            pixels: vec![0xFF_102030; 16],
        };
        mask.apply(&mut big);
        let row = &big.pixels[..8];
        assert!(row.iter().all(|p| p & 0xFF_FFFF == 0x10_2030));
        assert_eq!(row[0] >> 24, 255);
        assert_eq!(row[7] >> 24, 0);
        // Soft in between, and never rising from left to right.
        let alphas: Vec<u32> = row.iter().map(|p| p >> 24).collect();
        assert!(alphas.windows(2).all(|w| w[0] >= w[1]));
        assert!(alphas.iter().any(|&a| a > 0 && a < 255));
        assert_eq!(big.pixels[8..], big.pixels[..8]);
        // A mask the picture's own size changes nothing but the alpha.
        let mut same = BigPicture {
            width: 2,
            height: 1,
            pixels: vec![0xFF_010101, 0xFF_020202],
        };
        mask.apply(&mut same);
        assert_eq!(same.pixels, [0xFF_010101, 0x00_020202]);
    }
}
