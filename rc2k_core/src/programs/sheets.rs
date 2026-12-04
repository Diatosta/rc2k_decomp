//! A fade sheet made: a picture the game makes when the race loads, whose rows are one texture of
//! a picture mixed with another's, in a share (`rc2k_program::built::Sheet`). Integer maths alone
//! (so every machine makes the same bytes), no reading of files: the pictures it mixes are given.
//!
//! A row is laid in the first texture's sense: each pixel stands for a place of the texture, found
//! in the first texture's rectangle (the nearest pixel) and in the second's, where it is laid by
//! the row's turn (the second's corner `turn[k]` at the first's corner `k`, the places between by
//! bilinear shares). A row's outermost pixels (its gutter) are the texture's other side, as the
//! texture repeats, so a lookup that blends pixels beyond a face's edge reads the texture's own
//! continuation and not the row beside it.
//!
//! What a mix of two pixels is (`mix_pixel`): the colours are weighted by the share and by each
//! pixel's opacity, so a see-through pixel gives its place to the other's colour. The opacity of two
//! pixels that are both either solid or see-through stays one of the two, never between them: the
//! pixel takes the second's with the share by an ordered dither, so a wall's keyed edges are broken
//! up and not blurred; pixels with graded opacity are mixed in their opacity as in their colour.

use super::Refusal;
use rc2k_program::built::{Sheet, SheetTexture};

/// The side of a sheet, in pixels: the texture space of every picture.
pub const CANVAS: usize = 256;
/// The pixels at each edge of a row that hold the texture's other side, for the longest rows.
const GUTTER: usize = 4;
/// The ordered dither's pattern.
const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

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

/// The pictures a sheet is made from, each once, in order.
pub fn sources(sheet: &Sheet) -> Vec<u32> {
    let mut out: Vec<u32> = sheet
        .parts
        .iter()
        .flat_map(|p| [p.first.picture, p.second.picture])
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The pixels a row of `texture` takes along x and along y: its extent rounded to an even number
/// (the engine halves a sheet, so a pair of pixels stays a pair).
fn size(texture: &SheetTexture) -> (usize, usize) {
    let extent = |d: i32| {
        let pixels = ((d.unsigned_abs() as usize) + 128) >> 8;
        ((pixels + 1) & !1).clamp(2, CANVAS)
    };
    (extent(texture.du), extent(texture.dv))
}

/// The pixels at each edge of a row `len` pixels long that are the texture's other side.
fn gutter(len: usize) -> usize {
    (len / 8).min(GUTTER)
}

/// `a` towards `b` by `weight` 256ths, rounded to the nearest.
fn lerp_byte(a: u8, b: u8, weight: u32) -> u8 {
    ((u32::from(a) * (256 - weight) + u32::from(b) * weight + 128) >> 8) as u8
}

/// Two pixels mixed, the second's share `weight` (1 ..= 255 of 256) at the sheet's pixel (x, y).
fn mix_pixel(a: [u8; 4], b: [u8; 4], weight: u32, x: usize, y: usize) -> [u8; 4] {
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

/// The corner `j` of a texture, in 65536ths of the texture space.
fn corner(texture: &SheetTexture, j: u8) -> (i64, i64) {
    let (along_u, along_v) = if texture.swap {
        (j >> 1, j & 1)
    } else {
        (j & 1, j >> 1)
    };
    (
        i64::from(texture.u0) + i64::from(along_u) * i64::from(texture.du),
        i64::from(texture.v0) + i64::from(along_v) * i64::from(texture.dv),
    )
}

/// The sheet's pixels (`CANVAS` squared, 32 bits each), made from `image(picture)` for each
/// picture it names; the pixels no row covers are see-through black. Refused: a picture not given,
/// a row that does not lie inside the sheet, a share that is none.
pub fn render<'a>(
    sheet: &Sheet,
    image: impl Fn(u32) -> Option<&'a Image>,
) -> Result<Vec<u8>, Refusal> {
    if !(1..=255).contains(&sheet.weight) {
        return Err(Refusal::new(format!(
            "has a fade sheet with a share of {} of 256",
            sheet.weight
        )));
    }
    let mut out = vec![0u8; CANVAS * CANVAS * 4];
    for part in &sheet.parts {
        let (Some(first), Some(second)) = (image(part.first.picture), image(part.second.picture))
        else {
            return Err(Refusal::new("has a fade whose picture is missing"));
        };
        let (a, b) = (&part.first, &part.second);
        let (width, height) = size(a);
        let (at_x, at_y) = (part.at[0] as usize, part.at[1] as usize);
        if at_x + width > CANVAS || at_y + height > CANVAS {
            return Err(Refusal::new("has a fade row outside its sheet"));
        }
        let along = |n: usize, len: usize, d: i32| if d < 0 { len - 1 - n } else { n };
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
                // The shares from corner 0 towards corner 1 and towards corner 2, with their sizes.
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
                let (px, py) = (at_x + x, at_y + y);
                let mixed = mix_pixel(first.at(ua, va), second.at(ub, vb), sheet.weight, px, py);
                let at = (py * CANVAS + px) * 4;
                out[at..at + 4].copy_from_slice(&mixed);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::built::SheetPart;

    fn picture(seed: u8, side: usize) -> Image {
        let pixels = (0..side * side * 4)
            .map(|n| (n as u8).wrapping_mul(seed).wrapping_add((n >> 8) as u8))
            .collect();
        Image {
            width: side,
            height: side,
            pixels,
        }
    }

    fn texture(picture: u32, swap: bool, du: i32) -> SheetTexture {
        SheetTexture {
            picture,
            u0: 0x1000,
            v0: 0x2000,
            du,
            dv: 0x4000,
            swap,
        }
    }

    fn sheet(rows: Vec<SheetPart>, weight: u32) -> Sheet {
        Sheet {
            picture: 2000,
            weight,
            parts: rows,
        }
    }

    fn row(first: SheetTexture, second: SheetTexture, at: [u32; 2]) -> SheetPart {
        SheetPart {
            first,
            second,
            turn: [0, 1, 2, 3],
            at,
        }
    }

    #[test]
    fn a_sheet_is_the_same_as_the_builders_own_rendering_of_it() {
        use rc2k_joined::blend as theirs;
        let (one, two) = (picture(3, 128), picture(7, 128));
        let rows = vec![
            row(texture(1, false, 0x4000), texture(2, false, 0x4000), [0, 0]),
            row(
                texture(1, true, -0x3000),
                texture(2, false, 0x2000),
                [64, 0],
            ),
            row(
                texture(2, false, 0x5000),
                texture(1, true, -0x4000),
                [0, 64],
            ),
        ];
        let ours = sheet(rows.clone(), 85);
        let frame = |t: &SheetTexture| theirs::Frame {
            u0: t.u0,
            v0: t.v0,
            du: t.du,
            dv: t.dv,
            swap: t.swap,
        };
        let theirs_sheet = theirs::Sheet {
            picture: 2000,
            weight: 85,
            parts: rows
                .iter()
                .map(|r| theirs::Part {
                    first: theirs::Texture {
                        picture: r.first.picture,
                        frame: frame(&r.first),
                    },
                    second: theirs::Texture {
                        picture: r.second.picture,
                        frame: frame(&r.second),
                    },
                    turn: r.turn,
                    at: (r.at[0] as usize, r.at[1] as usize),
                })
                .collect(),
        };
        let image = |n: u32| (n == 1).then_some(&one).or((n == 2).then_some(&two));
        let theirs_image = |image: &Image| theirs::Image {
            width: image.width,
            height: image.height,
            pixels: image.pixels.clone(),
        };
        let (a, b) = (theirs_image(&one), theirs_image(&two));
        let theirs_pixels = theirs::render(&theirs_sheet, |n| match n {
            1 => Some(&a),
            2 => Some(&b),
            _ => None,
        })
        .unwrap();
        assert_eq!(render(&ours, image).unwrap(), theirs_pixels);
        assert_eq!(sources(&ours), [1, 2]);
    }

    #[test]
    fn a_sheet_with_a_missing_picture_a_bad_share_or_a_row_outside_is_refused() {
        let one = picture(3, 64);
        let image = |n: u32| (n == 1).then_some(&one);
        let ok = row(texture(1, false, 0x4000), texture(1, false, 0x4000), [0, 0]);
        assert!(render(&sheet(vec![ok], 100), image).is_ok());
        let missing = row(texture(1, false, 0x4000), texture(9, false, 0x4000), [0, 0]);
        assert!(
            render(&sheet(vec![missing], 100), image)
                .unwrap_err()
                .0
                .contains("missing")
        );
        for weight in [0, 256] {
            assert!(render(&sheet(vec![ok], weight), image).is_err());
        }
        let outside = row(
            texture(1, false, 0x4000),
            texture(1, false, 0x4000),
            [250, 0],
        );
        assert!(
            render(&sheet(vec![outside], 100), image)
                .unwrap_err()
                .0
                .contains("outside")
        );
    }
}
