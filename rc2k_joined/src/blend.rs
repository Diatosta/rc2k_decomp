//! The texture fade on the generated road: over a stretch around the road's middle the first
//! stage's pictures turn into the second's in steps, so that the ground, verge, bank, wall and
//! terrain do not change at one line.
//!
//! A face names a texture, a (picture, row) pair: the row is a rectangle of the picture's 256 x 256
//! texture space, which the course info's record of the texture (`stage_files::KIND_RECORD` bytes)
//! gives by its four corners (the picture's own pixels lie at the top left of that space, so a
//! picture of 128 x 128 is the rectangle `0 ..= 0x8000`). A fade between the first stage's
//! texture and the second's is made of *sheets*, one for each step: a new picture of 256 x 256
//! pixels that holds, as the rows of its own (each row one pair of textures), the first texture
//! mixed with the second in the share the step has. A sheet is made when the race loads, from the
//! two stages' own pictures, by integer maths alone (`render`), so every machine makes the same
//! bytes. The records of the sheets' rows are the first texture's, with the corners moved to the
//! row's place in the sheet; the surface under the wheels (the record's surface bytes), which is
//! not to do with the picture but with the game, is the second's from the middle of the fade on,
//! changing where the banks do and not shading from one stage's into the other's. The rest of the
//! record is about the picture as the row lays it (the size word that scales the corners, the
//! see-through and two-sided bytes), so it stays the first's: the second's would lay the row in
//! the wrong scale. The rows are laid edge to edge (four quarters of the space make a
//! sheet), as the stages' own pictures hold their textures. A row's outermost pixels (its gutter) are
//! the texture's other side, as the texture repeats, and the record's corners are inside them: a
//! lookup that blends pixels beyond a face's edge (filtering, the smaller levels of a picture)
//! then reads the texture's own continuation and not the row beside it.
//!
//! What a mix of two pixels is (`mix_pixel`): the colours are weighted by the share of the step
//! and by each pixel's opacity, so a see-through pixel gives its place to the other's colour. The
//! opacity of two pixels that are both either solid or see-through (a tree wall's keyed pixels)
//! stays one of the two, never between them: the pixel takes the second's with the share of the
//! step by an ordered dither (a 4 x 4 pattern of the pixel's place), so the wall's edges are
//! broken up and not blurred; pixels with graded opacity are mixed in their opacity as in their
//! colour.

use super::BuildError;
use crate::game::{INFO_SIZE, KIND_RECORD};

/// The metres of road over which the textures fade, centred on the road's middle (where the banks
/// switch). The first stage's alone before it, the second's alone after it.
pub const FADE_LENGTH: f64 = 400.0;
/// The steps of the fade: each is a sheet of pictures (or more: see `plan_road`). Six steps of
/// about 67 metres: the share goes 1/12, 3/12 .. 11/12, a change of a sixth a step. A rally whose
/// roads would not fit the picture numbers there are room for (48 of them, and the extra kinds
/// the pictures take) fades in four steps (1/8, 3/8, 5/8, 7/8), or two (1/4, 3/4): `STEP_CHOICES`.
pub const STEPS: usize = 6;
/// The numbers of steps a rally's fades may have, the most first.
pub const STEP_CHOICES: [usize; 3] = [6, 4, 2];
/// The rows (textures) a sheet holds.
pub const ROWS: usize = 16;
/// The first picture number the sheets may take: the pictures of the course info's records are
/// 0 ..= 1999 (the two texture info files), and 2000 ..= `SHEETS_END` - 1 are records of a sheet's
/// own, laid in the course info beyond the files.
pub const SHEET_FIRST: u32 = 2000;
/// The picture number past the last that the course info has records for.
pub const SHEETS_END: u32 = (INFO_SIZE / KIND_RECORD / ROWS) as u32;
/// The side of a sheet, in pixels: the texture space of every picture.
pub const CANVAS: usize = 256;
/// How far (in 65536ths of the texture space) a corner may lie from the rectangle's.
const SLACK: i32 = 4;
/// The record's surface bytes: what the wheels read (the kinds of ground and their grip).
const SURFACE: std::ops::Range<usize> = 0x10..0x1C;
/// The record's mapping byte (above 0: the picture is laid by the world's coordinates, not by the
/// corners).
const MAPPING: usize = 0x2D;
/// The pixels at each edge of a row that hold the texture's other side (the next tile of the
/// texture, which repeats), for the longest rows; shorter rows have fewer (`gutter`).
const GUTTER: usize = 4;
/// The ordered dither's pattern.
const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// The share of the second picture in a step, in 256ths.
pub fn weight(step: usize, steps: usize) -> u32 {
    ((2 * step + 1) * 256 / (2 * steps)) as u32
}

/// `a` towards `b` by `weight` 256ths, rounded to the nearest.
pub fn lerp_byte(a: u8, b: u8, weight: u32) -> u8 {
    ((u32::from(a) * (256 - weight) + u32::from(b) * weight + 128) >> 8) as u8
}

/// The four bytes of a dword each mixed (a texture's tint).
pub fn lerp_dword(a: u32, b: u32, weight: u32) -> u32 {
    let (a, b) = (a.to_le_bytes(), b.to_le_bytes());
    u32::from_le_bytes(std::array::from_fn(|k| lerp_byte(a[k], b[k], weight)))
}

/// A picture as the loader holds it once it is ready (alpha made, graded): 32 bits a pixel, bytes
/// 0 .. 2 the colour and byte 3 the opacity, rows one after another; it lies at the top left of
/// the texture space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Image {
    /// The pixel at (x, y) of the texture space; nothing (see-through black) outside the picture.
    fn at(&self, x: i64, y: i64) -> [u8; 4] {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return [0; 4];
        }
        let at = (y as usize * self.width + x as usize) * 4;
        [
            self.pixels[at],
            self.pixels[at + 1],
            self.pixels[at + 2],
            self.pixels[at + 3],
        ]
    }
}

/// Where a texture lies in the texture space: its corner 0 and the steps along u and along v, in
/// 65536ths of the space (the course info's corner table; the texture is a rectangle with its
/// sides along the picture's). Corner 1 is a step along u from corner 0 and corner 2 a step along
/// v, or the other way round for a texture laid turned (`swap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub u0: i32,
    pub v0: i32,
    pub du: i32,
    pub dv: i32,
    /// Corner 1 lies along v from corner 0 and corner 2 along u.
    pub swap: bool,
}

impl Frame {
    /// The frame of a record. Refused: a record that is not a rectangle with its sides along the
    /// picture's, one of no extent, or a texture laid by the world's coordinates.
    pub fn of(record: &[u8]) -> Result<Self, BuildError> {
        let corner = |k: usize| {
            (
                i32::from(u16::from_le_bytes([record[4 * k], record[4 * k + 1]])),
                i32::from(u16::from_le_bytes([record[4 * k + 2], record[4 * k + 3]])),
            )
        };
        let [c0, c1, c2, c3] = [0, 1, 2, 3].map(corner);
        // A corner may be a unit or two off the rectangle (the files hold 16-bit corners that
        // were rounded one by one).
        let same = |a: i32, b: i32| (a - b).abs() <= SLACK;
        let upright = same(c1.1, c0.1)
            && same(c2.0, c0.0)
            && same(c3.0, c1.0)
            && same(c3.1, c2.1)
            && !same(c1.0, c0.0)
            && !same(c2.1, c0.1);
        let swapped = same(c1.0, c0.0)
            && same(c2.1, c0.1)
            && same(c3.0, c2.0)
            && same(c3.1, c1.1)
            && !same(c1.1, c0.1)
            && !same(c2.0, c0.0);
        if !upright && !swapped {
            return Err(BuildError::new(format!(
                "a texture to fade is not a rectangle along its picture (corners {c0:?} {c1:?} {c2:?} {c3:?})"
            )));
        }
        if record[MAPPING] != 0 {
            return Err(BuildError::new(
                "a texture to fade is laid by the world's coordinates",
            ));
        }
        Ok(Self {
            u0: c0.0,
            v0: c0.1,
            du: if upright { c1.0 } else { c2.0 } - c0.0,
            dv: if upright { c2.1 } else { c1.1 } - c0.1,
            swap: swapped,
        })
    }

    /// The pixels a row of this texture takes in a sheet, along x and along y: its extent rounded
    /// to an even number (the engine halves a sheet, so a pair of pixels stays a pair). A texture
    /// a little over or under a whole number of pixels is laid over that number.
    pub fn size(&self) -> (usize, usize) {
        let extent = |d: i32| {
            let pixels = ((d.unsigned_abs() as usize) + 128) >> 8;
            ((pixels + 1) & !1).clamp(2, CANVAS)
        };
        (extent(self.du), extent(self.dv))
    }

    /// The corners' (u, v) of a row of this size at `at` in a sheet, in the sense of this texture:
    /// the 16-bit coordinates of the texture's first and last pixel edge in the row, the first
    /// corner at the end the texture's own first corner is at. The texture lies inside the row's
    /// gutter (`gutter`), so that a lookup that blends pixels beside a face's edge (filtering,
    /// the smaller levels) reads the texture's other side and not the row beside it.
    fn corners_at(&self, at: (usize, usize)) -> [(u16, u16); 4] {
        let (w, h) = self.size();
        let ends = |at: usize, len: usize, d: i32| {
            let g = gutter(len);
            let (low, high) = (((at + g) * 256) as u16, ((at + len - g) * 256 - 1) as u16);
            if d >= 0 { (low, high) } else { (high, low) }
        };
        let (u, v) = (ends(at.0, w, self.du), ends(at.1, h, self.dv));
        let (ue, ve) = ([u.0, u.1], [v.0, v.1]);
        std::array::from_fn(|k| {
            let (along_u, along_v) = if self.swap {
                (k >> 1, k & 1)
            } else {
                (k & 1, k >> 1)
            };
            (ue[along_u], ve[along_v])
        })
    }
}

/// The pixels at each edge of a row `len` pixels long that are the texture's other side.
fn gutter(len: usize) -> usize {
    (len / 8).min(GUTTER)
}

/// A texture of a picture: where it lies in the picture's texture space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture {
    pub picture: u32,
    pub frame: Frame,
}

/// Two textures to fade (their numbers) and how the second lies against the first: a face's
/// picture is laid on its corners in their order, and the two stages order a face's corners
/// differently (`profile::Style::pattern`), so the fade's faces, laid as the first stage's are, show
/// the second texture's corner `turn[k]` where the first's corner `k` is, for the second to run
/// along the road as it does in its own stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pair {
    pub first: u32,
    pub second: u32,
    pub turn: [u8; 4],
}

/// The turn that leaves a texture as it is.
pub const NO_TURN: [u8; 4] = [0, 1, 2, 3];

/// One row of a sheet: the first texture mixed with the second, placed at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub first: Texture,
    pub second: Texture,
    /// The second's corner shown at each corner of the first (`Pair::turn`).
    pub turn: [u8; 4],
    /// The place of the row's first pixel in the sheet.
    pub at: (usize, usize),
}

/// A step's picture: the pictures' number, the second's share (256ths) and the rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub picture: u32,
    pub weight: u32,
    pub parts: Vec<Part>,
}

impl Sheet {
    /// The pictures the sheet is made from.
    pub fn sources(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .parts
            .iter()
            .flat_map(|p| [p.first.picture, p.second.picture])
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Two pixels mixed, the second's share `weight` (1 ..= 255 of 256) at the sheet's pixel (x, y).
pub fn mix_pixel(a: [u8; 4], b: [u8; 4], weight: u32, x: usize, y: usize) -> [u8; 4] {
    let (oa, ob) = (u32::from(a[3]), u32::from(b[3]));
    let solid = |o: u32| o == 0 || o == 255;
    let opacity = if oa == ob {
        a[3]
    } else if solid(oa) && solid(ob) {
        let threshold = u32::from(BAYER[(y & 3) * 4 + (x & 3)]) * 16 + 8;
        if threshold < weight { b[3] } else { a[3] }
    } else {
        lerp_byte(a[3], b[3], weight)
    };
    let (wa, wb) = ((256 - weight) * oa, weight * ob);
    let colour = |k: usize| {
        let sum = u32::from(a[k]) * wa + u32::from(b[k]) * wb + (wa + wb) / 2;
        // Both see-through: whatever colour, the first's.
        sum.checked_div(wa + wb).map_or(a[k], |c| c as u8)
    };
    [colour(0), colour(1), colour(2), opacity]
}

/// The sheet's pixels (`CANVAS` squared, 32 bits each), made from `image(picture)` for each
/// picture it names; the pixels no row covers are see-through black. Refused: a picture not given.
pub fn render<'a>(
    sheet: &Sheet,
    image: impl Fn(u32) -> Option<&'a Image>,
) -> Result<Vec<u8>, BuildError> {
    let mut out = vec![0u8; CANVAS * CANVAS * 4];
    for part in &sheet.parts {
        let (Some(first), Some(second)) = (image(part.first.picture), image(part.second.picture))
        else {
            return Err(BuildError::new("a picture of a fade is missing"));
        };
        let (a, b) = (part.first.frame, part.second.frame);
        let (width, height) = a.size();
        // Each pixel of the row stands for a place of the texture: the share of the way across
        // it from the first's corner 0 (the row lies in the first texture's sense), found in
        // the first texture's rectangle (the nearest pixel) and in the second's, where it is
        // laid by the turn: the second's corner `turn[k]` is at the first's corner `k`, the
        // places between those corners' by bilinear shares.
        let corner = |frame: Frame, j: u8| {
            let (along_u, along_v) = if frame.swap {
                (j >> 1, j & 1)
            } else {
                (j & 1, j >> 1)
            };
            (
                i64::from(frame.u0) + i64::from(along_u) * i64::from(frame.du),
                i64::from(frame.v0) + i64::from(along_v) * i64::from(frame.dv),
            )
        };
        let along = |n: usize, len: usize, d: i32| if d < 0 { len - 1 - n } else { n };
        // The texture lies inside the row's gutters; a gutter's pixels are the texture's other
        // side (its shares wrap), and the share is of the texture's own pixels.
        let (gx, gy) = (gutter(width), gutter(height));
        let (inner_w, inner_h) = ((width - 2 * gx) as i64, (height - 2 * gy) as i64);
        for y in 0..height {
            for x in 0..width {
                // The shares along u and along v in 1/(2 * size): the pixel's middle.
                let across = |n: usize, g: usize, inner: i64| {
                    (2 * (n as i64 - g as i64) + 1).rem_euclid(2 * inner)
                };
                let fu = across(along(x, width, a.du), gx, inner_w);
                let fv = across(along(y, height, a.dv), gy, inner_h);
                let (w2, h2) = (2 * inner_w, 2 * inner_h);
                // The shares from corner 0 towards corner 1 and towards corner 2, with their
                // sizes.
                let ((s, sd), (t, td)) = if a.swap {
                    ((fv, h2), (fu, w2))
                } else {
                    ((fu, w2), (fv, h2))
                };
                let at_first = |frame: i64, step: i64, n: i64, len2: i64| {
                    (frame + (n * step).div_euclid(len2)).div_euclid(256)
                };
                let (ua, va) = (
                    at_first(i64::from(a.u0), i64::from(a.du), fu, w2),
                    at_first(i64::from(a.v0), i64::from(a.dv), fv, h2),
                );
                let (mut ub, mut vb) = (0i64, 0i64);
                for (k, &turned) in part.turn.iter().enumerate() {
                    let across = if k & 1 == 1 { s } else { sd - s };
                    let down = if k >> 1 == 1 { t } else { td - t };
                    let (cu, cv) = corner(b, turned);
                    ub += across * down * cu;
                    vb += across * down * cv;
                }
                let (ub, vb) = (
                    ub.div_euclid(sd * td).div_euclid(256),
                    vb.div_euclid(sd * td).div_euclid(256),
                );
                let (px, py) = (part.at.0 + x, part.at.1 + y);
                let mixed = mix_pixel(first.at(ua, va), second.at(ub, vb), sheet.weight, px, py);
                let at = (py * CANVAS + px) * 4;
                out[at..at + 4].copy_from_slice(&mixed);
            }
        }
    }
    Ok(out)
}

/// A texture's record in the course info. Refused: one outside the info or with nothing in it.
pub fn record(info: &[u8], number: u32) -> Result<&[u8], BuildError> {
    let at = number as usize * KIND_RECORD;
    let record = info
        .get(at..at + KIND_RECORD)
        .ok_or_else(|| BuildError::new("a texture past the course info"))?;
    if record[..16].iter().all(|&b| b == 0) {
        return Err(BuildError::new(format!(
            "no texture info for texture {number:#x}"
        )));
    }
    Ok(record)
}

/// What the fade of one road is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadBlend {
    /// The sheets, a step each.
    pub sheets: Vec<Sheet>,
    /// The records of the sheets' rows: (texture number, record).
    pub records: Vec<(u32, [u8; KIND_RECORD])>,
    /// For each pair of textures, the number of its row's texture at each step.
    pub numbers: Vec<Vec<u32>>,
}

/// The places of rows of the sizes `size(k)` for the `rows` named, laid in shelves, the tallest
/// first or if they do not fit so the widest first; none if they do not fit in a sheet.
fn shelves(rows: &[usize], size: &dyn Fn(usize) -> (usize, usize)) -> Option<Vec<(usize, usize)>> {
    let lay = |order: &[usize]| {
        let mut at = vec![(0usize, 0usize); rows.len()];
        let (mut x, mut y, mut shelf) = (0usize, 0usize, 0usize);
        for &n in order {
            let (w, h) = size(rows[n]);
            if x + w > CANVAS {
                (x, y, shelf) = (0, y + shelf, 0);
            }
            if x + w > CANVAS || y + h > CANVAS {
                return None;
            }
            at[n] = (x, y);
            x += w;
            shelf = shelf.max(h);
        }
        Some(at)
    };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&n| std::cmp::Reverse((size(rows[n]).1, size(rows[n]).0)));
    lay(&order).or_else(|| {
        order.sort_by_key(|&n| std::cmp::Reverse((size(rows[n]).0, size(rows[n]).1)));
        lay(&order)
    })
}

/// Pairs' frames and the groups of pairs (their numbers) that each fit a sheet.
struct Grouped {
    frames: Vec<(Frame, Frame)>,
    groups: Vec<Vec<usize>>,
}

/// The pairs' frames and the groups of pairs that each fit a sheet: the biggest first, each in the
/// first group it fits. Refused: a texture of no record or of a shape the fade cannot lay, a row
/// too big for a sheet.
fn grouped(info: &[u8], pairs: &[Pair]) -> Result<Grouped, BuildError> {
    let mut frames = Vec::with_capacity(pairs.len());
    for &Pair { first, second, .. } in pairs {
        let frame = |number: u32| {
            Frame::of(record(info, number)?)
                .map_err(|e| BuildError::new(format!("texture {number:#x}: {e}")))
        };
        frames.push((frame(first)?, frame(second)?));
    }
    let size = |k: usize| frames[k].0.size();
    // The rows in groups that each fit a sheet: the biggest first, each in the first group it
    // fits.
    let mut order: Vec<usize> = (0..pairs.len()).collect();
    order.sort_by_key(|&k| std::cmp::Reverse((size(k).0 * size(k).1, k)));
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for k in order {
        let fitting = groups.iter_mut().find(|g| {
            g.len() < ROWS && {
                let with: Vec<usize> = g.iter().copied().chain(Some(k)).collect();
                shelves(&with, &size).is_some()
            }
        });
        match fitting {
            Some(group) => group.push(k),
            None if shelves(&[k], &size).is_some() => groups.push(vec![k]),
            None => {
                return Err(BuildError::new(format!(
                    "a texture to fade is too big for a sheet ({}x{})",
                    size(k).0,
                    size(k).1
                )));
            }
        }
    }
    Ok(Grouped { frames, groups })
}

/// The sheets for fading each of `pairs` (the numbers of a first stage's texture and a second's),
/// with `info` the course info the records are in and `next_picture` the numbers the sheets'
/// pictures take. The rows go in as few sheets as they fit in (each step has a sheet of each).
/// Refused: more pairs than a sheet has rows, a texture of no record or of a shape the fade cannot
/// lay, a row too big for a sheet, and what `next_picture` refuses.
pub fn plan_road(
    info: &[u8],
    pairs: &[Pair],
    steps: usize,
    next_picture: &mut dyn FnMut() -> Result<u32, BuildError>,
) -> Result<RoadBlend, BuildError> {
    let Grouped {
        frames,
        groups: layout,
    } = grouped(info, pairs)?;
    let size = |k: usize| frames[k].0.size();
    // Each row's place in its group's sheet, and its row number there.
    let mut place = vec![(0usize, (0usize, 0usize)); pairs.len()];
    for (g, group) in layout.iter().enumerate() {
        let at = shelves(group, &size).ok_or_else(|| BuildError::new("a sheet lost its rows"))?;
        for (&k, &at) in group.iter().zip(&at) {
            place[k] = (g, at);
        }
    }
    let mut blend = RoadBlend {
        sheets: Vec::with_capacity(steps * layout.len()),
        records: Vec::with_capacity(steps * pairs.len()),
        numbers: vec![vec![0; steps]; pairs.len()],
    };
    for step in 0..steps {
        let weight = weight(step, steps);
        for group in &layout {
            let picture = next_picture()?;
            let mut parts = Vec::with_capacity(group.len());
            for (row, &k) in group.iter().enumerate() {
                let Pair {
                    first,
                    second,
                    turn,
                } = pairs[k];
                let at = place[k].1;
                parts.push(Part {
                    first: Texture {
                        picture: first >> 4,
                        frame: frames[k].0,
                    },
                    second: Texture {
                        picture: second >> 4,
                        frame: frames[k].1,
                    },
                    turn,
                    at,
                });
                // The record: the first texture's, with its corners moved to the row's place; its
                // surface bytes are the second's from the middle on. (The rest of the record is
                // about the picture, laid in the first's sense whatever the step: the size word
                // that scales the corners, the see-through and two-sided bytes.)
                let mut rec = [0u8; KIND_RECORD];
                rec.copy_from_slice(record(info, first)?);
                if step >= steps / 2 {
                    rec[SURFACE].copy_from_slice(&record(info, second)?[SURFACE]);
                }
                for (k4, (u, v)) in frames[k].0.corners_at(at).into_iter().enumerate() {
                    rec[4 * k4..4 * k4 + 2].copy_from_slice(&u.to_le_bytes());
                    rec[4 * k4 + 2..4 * k4 + 4].copy_from_slice(&v.to_le_bytes());
                }
                let number = picture << 4 | row as u32;
                blend.records.push((number, rec));
                blend.numbers[k][step] = number;
            }
            blend.sheets.push(Sheet {
                picture,
                weight,
                parts,
            });
        }
    }
    Ok(blend)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A record of a texture whose rectangle runs from (u0, v0) by (du, dv).
    pub(crate) fn rect(u0: u16, v0: u16, du: i32, dv: i32) -> [u8; KIND_RECORD] {
        let mut rec = [0u8; KIND_RECORD];
        let (u1, v1) = ((i32::from(u0) + du) as u16, (i32::from(v0) + dv) as u16);
        for (k, (u, v)) in [(u0, v0), (u1, v0), (u0, v1), (u1, v1)]
            .into_iter()
            .enumerate()
        {
            rec[4 * k..4 * k + 2].copy_from_slice(&u.to_le_bytes());
            rec[4 * k + 2..4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
        rec[0x10..0x14].fill(0x80);
        rec
    }

    /// An info holding records at the kinds given.
    pub(crate) fn info(records: &[(u32, [u8; KIND_RECORD])]) -> Vec<u8> {
        let mut info = vec![0u8; INFO_SIZE];
        for (kind, rec) in records {
            let at = *kind as usize * KIND_RECORD;
            info[at..at + KIND_RECORD].copy_from_slice(rec);
        }
        info
    }

    fn solid(colour: [u8; 3], size: usize) -> Image {
        Image {
            width: size,
            height: size,
            pixels: (0..size * size)
                .flat_map(|_| [colour[0], colour[1], colour[2], 255])
                .collect(),
        }
    }

    #[test]
    fn the_steps_share_runs_from_nearly_none_to_nearly_all() {
        let w: Vec<u32> = (0..STEPS).map(|s| weight(s, STEPS)).collect();
        assert_eq!(w, [21, 64, 106, 149, 192, 234]);
    }

    #[test]
    fn the_sheet_numbers_fit_the_course_info() {
        assert_eq!(SHEETS_END, 2048);
        assert!(SHEETS_END - SHEET_FIRST >= 5 * STEPS as u32);
    }

    #[test]
    fn two_solid_pixels_mix_by_the_share() {
        let m = mix_pixel([200, 100, 0, 255], [0, 100, 200, 255], 64, 0, 0);
        assert_eq!(m, [150, 100, 50, 255]);
        let same = mix_pixel([9, 8, 7, 255], [9, 8, 7, 255], 200, 3, 3);
        assert_eq!(same, [9, 8, 7, 255]);
    }

    #[test]
    fn a_see_through_pixel_gives_its_place_and_the_edge_is_dithered() {
        let (solid, clear) = ([10, 20, 30, 255], [250, 250, 250, 0]);
        // Opaque or not by the dither, never half; the colour is the solid one's alone.
        let mut shown = 0;
        for y in 0..4 {
            for x in 0..4 {
                let m = mix_pixel(solid, clear, 128, x, y);
                assert!(m[3] == 0 || m[3] == 255);
                if m[3] == 255 {
                    shown += 1;
                    assert_eq!(&m[..3], &[10, 20, 30]);
                }
            }
        }
        // Half the share: half of the pattern shows the first's state.
        assert_eq!(shown, 8);
        let m = mix_pixel(clear, solid, 128, 0, 0);
        if m[3] == 255 {
            assert_eq!(&m[..3], &[10, 20, 30]);
        }
        // Both see-through stay so.
        assert_eq!(mix_pixel(clear, clear, 100, 1, 1)[3], 0);
        // A graded opacity is mixed like a colour.
        assert_eq!(mix_pixel([0, 0, 0, 100], [0, 0, 0, 200], 128, 0, 0)[3], 150);
    }

    #[test]
    fn a_frame_is_read_from_a_records_corners_and_flips_are_kept() {
        let f = Frame::of(&rect(0x8000, 0, 0x7FFF, 0x7FFF)).unwrap();
        assert_eq!((f.u0, f.v0, f.du, f.dv), (0x8000, 0, 0x7FFF, 0x7FFF));
        assert_eq!(f.size(), (128, 128));
        let flipped = Frame::of(&rect(0xB9FF, 0x7E80, -0x2AFF, 0x807F)).unwrap();
        assert_eq!(flipped.du, -0x2AFF);
        // 43 pixels and a bit across, 128.5 down: laid over even numbers.
        assert_eq!(flipped.size(), (44, 128));
        // A mapped texture or a turned one is refused.
        let mut mapped = rect(0, 0, 0x7FFF, 0x7FFF);
        mapped[MAPPING] = 1;
        assert!(Frame::of(&mapped).is_err());
        let mut turned = rect(0, 0, 0x7FFF, 0x7FFF);
        turned[2] = 5;
        assert!(Frame::of(&turned).is_err());
        assert!(Frame::of(&[0u8; KIND_RECORD]).is_err());
        // A fourth corner a unit off the rectangle (as a stage's 0x820 has it) is the rectangle.
        let mut sloppy = rect(0, 0x100, 0x7FFE, 0x46FF);
        sloppy[12..14].copy_from_slice(&0x7FFFu16.to_le_bytes());
        let f = Frame::of(&sloppy).unwrap();
        assert_eq!((f.du, f.dv), (0x7FFE, 0x46FF));
    }

    /// A record of a texture laid turned: corner 1 a step along v from corner 0, corner 2 a step
    /// along u.
    fn swapped_rect(u0: u16, v0: u16, du: u16, dv: u16) -> [u8; KIND_RECORD] {
        let mut rec = [0u8; KIND_RECORD];
        let (u1, v1) = (u0 + du, v0 + dv);
        for (k, (u, v)) in [(u0, v0), (u0, v1), (u1, v0), (u1, v1)]
            .into_iter()
            .enumerate()
        {
            rec[4 * k..4 * k + 2].copy_from_slice(&u.to_le_bytes());
            rec[4 * k + 2..4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
        rec[0x10..0x14].fill(0x80);
        rec
    }

    #[test]
    fn a_texture_laid_turned_is_a_frame_and_its_row_shows_the_picture_as_it_lies() {
        let frame = Frame::of(&swapped_rect(0x4000, 0x2000, 0x4000, 0x2000)).unwrap();
        assert!(frame.swap);
        assert_eq!((frame.du, frame.dv), (0x4000, 0x2000));
        assert_eq!(frame.size(), (64, 32));
        // Corner 1 is at the row's first u and last v, corner 2 at its last u and first v.
        let corners = frame.corners_at((10, 20));
        assert_eq!(corners[1].0, corners[0].0);
        assert_eq!(corners[2].1, corners[0].1);
        assert_ne!(corners[1].1, corners[0].1);
        assert_ne!(corners[2].0, corners[0].0);
        // Mixed with itself the row is the picture's own pixels, as an upright texture's is.
        let mut image = Image {
            width: 256,
            height: 256,
            pixels: vec![255; 256 * 256 * 4],
        };
        for y in 0..256 {
            for x in 0..256 {
                let at = (y * 256 + x) * 4;
                image.pixels[at] = x as u8;
                image.pixels[at + 1] = y as u8;
            }
        }
        let texture = Texture { picture: 1, frame };
        let sheet = Sheet {
            picture: 2000,
            weight: 128,
            parts: vec![Part {
                first: texture,
                second: texture,
                turn: NO_TURN,
                at: (0, 0),
            }],
        };
        let out = render(&sheet, |_| Some(&image)).unwrap();
        // The texture lies between the row's gutters (four pixels here, along each side): its
        // first and last pixels are the picture's, the gutters hold its other side.
        for ((x, y), (u, v)) in [
            ((4, 4), (64, 32)),
            ((59, 4), (127, 32)),
            ((4, 27), (64, 63)),
            ((59, 27), (127, 63)),
            ((3, 4), (127, 32)),
            ((60, 4), (64, 32)),
            ((30, 1), (94, 60)),
        ] {
            let at = (y * CANVAS + x) * 4;
            assert_eq!(out[at], u, "{x} {y}");
            assert_eq!(out[at + 1], v, "{x} {y}");
        }
    }

    #[test]
    fn rows_are_laid_apart_inside_the_sheet_and_their_records_move_with_them() {
        // Three textures: two of a quarter of the space and a thin flipped one.
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x1001, rect(0x8000, 0, 0x7FFF, 0x7FFF)),
            (0x2000, rect(0, 0x8000, 0x7FFF, 0x7FFF)),
            (0x2001, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x3000, rect(0xB9FF, 0x7EFF, -0x2AFF, 0x1F81)),
            (0x3001, rect(0, 0, 0x7FFF, 0x7FFF)),
        ]);
        let pairs = [
            pair(0x1000, 0x2000),
            pair(0x1001, 0x2001),
            pair(0x3000, 0x3001),
        ];
        let blend = plan_road(&info, &pairs, STEPS, &mut numbered(2000)).unwrap();
        assert_eq!(blend.sheets.len(), STEPS);
        assert_eq!(blend.records.len(), STEPS * 3);
        // The rows do not overlap, and lie inside the sheet.
        let parts = &blend.sheets[0].parts;
        let boxes: Vec<(usize, usize, usize, usize)> = parts
            .iter()
            .map(|p| {
                let (w, h) = p.first.frame.size();
                (p.at.0, p.at.1, w, h)
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(a.0 + a.2 <= CANVAS && a.1 + a.3 <= CANVAS);
            for b in &boxes[i + 1..] {
                let apart =
                    a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        // A row's record has its rectangle where the row is, of the first's size and sense.
        for (number, rec) in &blend.records {
            let k = (number & 15) as usize;
            let frame = Frame::of(rec).unwrap();
            let want = parts[k].first.frame;
            // The texture lies inside the row's gutters.
            let (w, h) = want.size();
            let (gx, gy) = (gutter(w), gutter(h));
            assert!(gx > 0 && gy > 0);
            assert_eq!(frame.du.unsigned_abs() as usize, (w - 2 * gx) * 256 - 1);
            assert_eq!(frame.dv.unsigned_abs() as usize, (h - 2 * gy) * 256 - 1);
            assert_eq!((frame.du < 0, frame.dv < 0), (want.du < 0, want.dv < 0));
            let low = |from: i32, step: i32| (from.min(from + step) >> 8) as usize;
            assert_eq!(
                (low(frame.u0, frame.du) - gx, low(frame.v0, frame.dv) - gy),
                parts[k].at
            );
        }
        assert_eq!(blend.numbers[1][3] >> 4, 2000 + 3);
    }

    #[test]
    fn the_second_texture_is_laid_by_the_turn_between_the_stages_corner_orders() {
        // The second texture's left half is red, its right half blue. Laid as it is, the row has
        // red on the left; with the turn of a mirror along x (the second's corner 1 where the
        // first's 0 is) it has blue on the left, and a half turn has it blue on the left and
        // upside down.
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x2000, rect(0, 0, 0x7FFF, 0x7FFF)),
        ]);
        let first = solid([0, 200, 0], 256);
        let mut second = solid([200, 0, 0], 256);
        for y in 0..256 {
            for x in 64..256 {
                let at = (y * 256 + x) * 4;
                second.pixels[at..at + 3].copy_from_slice(&[0, 0, 200]);
            }
            for x in 0..256 {
                if (64..128).contains(&y) {
                    let at = (y * 256 + x) * 4;
                    second.pixels[at + 1] = 90;
                }
            }
        }
        let images = |p: u32| match p {
            0x100 => Some(&first),
            0x200 => Some(&second),
            _ => None,
        };
        let row = |turn: [u8; 4]| {
            let pairs = [Pair {
                first: 0x1000,
                second: 0x2000,
                turn,
            }];
            let blend = plan_road(&info, &pairs, STEPS, &mut numbered(2000)).unwrap();
            let sheet = &blend.sheets[STEPS - 1];
            let out = render(sheet, images).unwrap();
            let (px, py) = sheet.parts[0].at;
            move |x: usize, y: usize| {
                let i = ((py + y) * CANVAS + px + x) * 4;
                [out[i], out[i + 1], out[i + 2]]
            }
        };
        // Step 7 is 240/256 the second: red or blue by what is under it.
        let plain = row(NO_TURN);
        assert!(plain(10, 10)[0] > plain(10, 10)[2]);
        assert!(plain(120, 10)[2] > plain(120, 10)[0]);
        let mirrored = row([1, 0, 3, 2]);
        assert!(mirrored(10, 10)[2] > mirrored(10, 10)[0]);
        // The second's rows 64 .. 127 (green 90) are the row's lower half in the plain laying and
        // its upper half turned over.
        assert!(plain(10, 70)[1] > plain(10, 10)[1]);
        let half_turn = row([3, 2, 1, 0]);
        assert!(half_turn(10, 10)[1] > half_turn(10, 120)[1]);
        assert!(half_turn(10, 10)[2] > half_turn(10, 10)[0]);
    }

    #[test]
    fn a_rows_record_is_the_first_textures_with_the_seconds_surface_after_the_middle() {
        // The physics reads the surface bytes of the record: they change at the middle, not
        // step by step; the picture's own bytes (the size word) stay the first's.
        let mut second = rect(0x8000, 0, 0x7FFF, 0x7FFF);
        second[0x10] = 0x11;
        second[0x18] = 7;
        second[0x20] = 0x90;
        let info = info(&[(0x1000, rect(0, 0, 0x7FFF, 0x7FFF)), (0x2000, second)]);
        let blend = plan_road(&info, &[pair(0x1000, 0x2000)], STEPS, &mut numbered(2000)).unwrap();
        for (step, number) in blend.numbers[0].iter().enumerate() {
            let rec = &blend.records.iter().find(|r| r.0 == *number).unwrap().1;
            let (surface, byte) = if step < STEPS / 2 {
                (0x80, 0)
            } else {
                (0x11, 7)
            };
            assert_eq!((rec[0x10], rec[0x18]), (surface, byte), "step {step}");
            assert_eq!(rec[0x20], 0, "step {step}");
        }
    }

    /// A pair of textures with no turn between them.
    fn pair(first: u32, second: u32) -> Pair {
        Pair {
            first,
            second,
            turn: NO_TURN,
        }
    }

    /// Picture numbers from `first` on.
    fn numbered(first: u32) -> impl FnMut() -> Result<u32, BuildError> {
        let mut next = first;
        move || {
            next += 1;
            Ok(next - 1)
        }
    }

    #[test]
    fn a_missing_record_or_no_more_numbers_is_refused() {
        let both = [
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x1001, rect(0, 0, 0x7FFF, 0x7FFF)),
        ];
        assert!(
            plan_road(
                &info(&[]),
                &[pair(0x1000, 0x1001)],
                STEPS,
                &mut numbered(2000)
            )
            .is_err()
        );
        let mut none = || Err(BuildError::new("no number"));
        assert!(plan_road(&info(&both), &[pair(0x1000, 0x1001)], STEPS, &mut none).is_err());
    }

    #[test]
    fn rows_that_do_not_fit_one_sheet_take_another() {
        // Five quarters of the space: four fill a sheet, the fifth has a sheet of its own.
        let mut records: Vec<(u32, [u8; KIND_RECORD])> = (0..5)
            .map(|k| (0x1000 + k, rect(0, 0, 0x7FFF, 0x7FFF)))
            .collect();
        records.push((0x2000, rect(0, 0, 0x7FFF, 0x7FFF)));
        let info = info(&records);
        let pairs: Vec<Pair> = (0..5).map(|k| pair(0x1000 + k, 0x2000)).collect();
        let blend = plan_road(&info, &pairs, STEPS, &mut numbered(2000)).unwrap();
        assert_eq!(blend.sheets.len(), 2 * STEPS);
        // The first step's two sheets: four rows and one.
        let rows: Vec<usize> = blend.sheets[..2].iter().map(|s| s.parts.len()).collect();
        assert_eq!(rows, [4, 1]);
        // Every pair has a texture of its own at every step.
        let all: std::collections::HashSet<u32> = blend.numbers.iter().flatten().copied().collect();
        assert_eq!(all.len(), 5 * STEPS);
        let pictures: std::collections::HashSet<u32> =
            blend.sheets.iter().map(|s| s.picture).collect();
        assert_eq!(pictures.len(), 2 * STEPS);
    }

    #[test]
    fn a_sheet_mixes_the_second_texture_laid_by_its_own_rectangle() {
        // The first texture is the top left quarter of a picture of red, the second the top
        // left quarter of a picture of blue, read upside down (a flipped corner order).
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x2000, rect(0, 0x7FFF, 0x7FFF, -0x7FFF)),
        ]);
        let blend = plan_road(&info, &[pair(0x1000, 0x2000)], STEPS, &mut numbered(2000)).unwrap();
        let red = solid([200, 0, 0], 256);
        let mut blue = solid([0, 0, 200], 256);
        // The second picture's top rows differ from its bottom ones, to show the flip.
        for y in 0..64 {
            for x in 0..256 {
                blue.pixels[(y * 256 + x) * 4 + 1] = 100;
            }
        }
        let images = |p: u32| match p {
            0x100 => Some(&red),
            0x200 => Some(&blue),
            _ => None,
        };
        let sheet = &blend.sheets[3];
        let out = render(sheet, images).unwrap();
        let (px, py) = sheet.parts[0].at;
        let at = |x: usize, y: usize| {
            let i = ((py + y) * CANVAS + px + x) * 4;
            [out[i], out[i + 1], out[i + 2], out[i + 3]]
        };
        // The share is 149/256: red 200 * 107/256 = 83.6 and blue 200 * 149/256 = 116.4.
        // The row's top is the second's bottom (no green); the row's bottom is its top rows
        // (green 100, of which the share is 58).
        let top = at(10, 4);
        let bottom = at(10, 123);
        assert_eq!(top, [84, 0, 116, 255]);
        assert_eq!(bottom[1], 58);
        // The same bytes every time.
        assert_eq!(render(sheet, images).unwrap(), out);
        // A missing picture is refused.
        assert!(render(sheet, |_| None).is_err());
    }
}
