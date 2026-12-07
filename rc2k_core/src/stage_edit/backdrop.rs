//! A reference picture laid behind the stage's faces: the screen's pixels it covers, worked out
//! for any view (orthographic or perspective) from the line of sight through each pixel and the
//! plane the picture lies on. The editor writes the pixels under the scene, so the faces (and the
//! sky) are drawn over them.
//!
//! A picture seen small is read from a smaller copy of itself (a chain of halvings) so that it does
//! not shimmer; one seen large is read with a linear blend between its pixels.

use super::reference_picture::Rgba;
use super::references::Reference;
use super::view::Projection;

/// The side of the block of screen pixels that shares one estimate of how many of the picture's
/// pixels a screen pixel covers.
const BLOCK: usize = 8;

/// The picture and its halvings, from full size down to a pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mips {
    levels: Vec<Level>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Level {
    width: usize,
    height: usize,
    texels: Vec<[u8; 4]>,
}

impl Level {
    fn texel(&self, x: i64, y: i64) -> [f32; 4] {
        let x = x.clamp(0, self.width as i64 - 1) as usize;
        let y = y.clamp(0, self.height as i64 - 1) as usize;
        self.texels[y * self.width + x].map(f32::from)
    }

    /// The level read at a place (shares of its width and height from the top left), blended
    /// between the four pixels nearest.
    fn sample(&self, [s, t]: [f64; 2]) -> [f32; 4] {
        let x = s * self.width as f64 - 0.5;
        let y = t * self.height as f64 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (a, b) = (self.texel(x0, y0), self.texel(x0 + 1, y0));
        let (c, d) = (self.texel(x0, y0 + 1), self.texel(x0 + 1, y0 + 1));
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            top + (bottom - top) * fy
        })
    }
}

impl Mips {
    /// The chain of `picture` (not empty).
    pub fn new(picture: &Rgba) -> Self {
        let (width, height) = (
            picture.width.max(1) as usize,
            picture.height.max(1) as usize,
        );
        let mut texels: Vec<[u8; 4]> = picture.bytes.as_chunks::<4>().0.iter().copied().collect();
        texels.resize(width * height, [0; 4]);
        let mut levels = vec![Level {
            width,
            height,
            texels,
        }];
        loop {
            let last = levels.last().expect("the chain has its first level");
            if last.width == 1 && last.height == 1 {
                break;
            }
            let (w, h) = (last.width.div_ceil(2), last.height.div_ceil(2));
            let mut texels = Vec::with_capacity(w * h);
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0u32; 4];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let t = last.texel(
                            (2 * x + dx).min(last.width - 1) as i64,
                            (2 * y + dy).min(last.height - 1) as i64,
                        );
                        for k in 0..4 {
                            sum[k] += t[k] as u32;
                        }
                    }
                    texels.push(sum.map(|s| ((s + 2) / 4) as u8));
                }
            }
            levels.push(Level {
                width: w,
                height: h,
                texels,
            });
        }
        Self { levels }
    }

    /// The picture's size in pixels.
    pub fn size(&self) -> [usize; 2] {
        [self.levels[0].width, self.levels[0].height]
    }

    /// The colour (0 to 255 a part) at a place on the picture when a screen pixel covers `covered`
    /// of the picture's pixels (1 or less: the picture's own).
    fn sample(&self, at: [f64; 2], covered: f64) -> [f32; 4] {
        let level = if covered > 1.0 {
            (crate::math::portable::log2(covered).floor() as usize).min(self.levels.len() - 1)
        } else {
            0
        };
        self.levels[level].sample(at)
    }
}

/// The screen's pixels, `width` x `height`, as RGBA bytes (opaque): `base` where the picture is
/// not, the picture (at the reference's opacity, over `base`) where it is, as `projection` sees the
/// reference's plane.
pub fn compose(
    projection: &Projection,
    reference: &Reference,
    mips: &Mips,
    width: usize,
    height: usize,
    base: [u8; 3],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for _ in 0..width * height {
        out.extend_from_slice(&[base[0], base[1], base[2], 255]);
    }
    let [picture_w, picture_h] = mips.size();
    let aspect = picture_h as f64 / picture_w as f64;
    // Every part of a ray is a linear function of the pixel: the origin is in an orthographic view,
    // the direction in a perspective one.
    let (Some(r00), Some(r10), Some(r01)) = (
        projection.ray([0.5, 0.5]),
        projection.ray([1.5, 0.5]),
        projection.ray([0.5, 1.5]),
    ) else {
        return out;
    };
    let step = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| b[k] - a[k]) };
    let (origin_x, origin_y) = (step(r00.origin, r10.origin), step(r00.origin, r01.origin));
    let (direction_x, direction_y) = (
        step(r00.direction, r10.direction),
        step(r00.direction, r01.direction),
    );
    let place = |x: f64, y: f64| -> Option<[f64; 2]> {
        let origin = std::array::from_fn(|k| r00.origin[k] + x * origin_x[k] + y * origin_y[k]);
        let direction =
            std::array::from_fn(|k| r00.direction[k] + x * direction_x[k] + y * direction_y[k]);
        reference
            .plane_hit(origin, direction)
            .map(|on_plane| reference.picture_place(on_plane, aspect))
    };
    let opacity = reference.opacity.clamp(0.0, 1.0) as f32;
    let size = [picture_w as f64, picture_h as f64];
    for block_y in (0..height).step_by(BLOCK) {
        for block_x in (0..width).step_by(BLOCK) {
            // How many of the picture's pixels a screen pixel covers, read at the block's middle.
            let (mx, my) = ((block_x + BLOCK / 2) as f64, (block_y + BLOCK / 2) as f64);
            let covered = match (place(mx, my), place(mx + 1.0, my), place(mx, my + 1.0)) {
                (Some(a), Some(b), Some(c)) => {
                    let length = |p: [f64; 2]| {
                        (((p[0] - a[0]) * size[0]).powi(2) + ((p[1] - a[1]) * size[1]).powi(2))
                            .sqrt()
                    };
                    length(b).max(length(c))
                }
                _ => 1.0,
            };
            for y in block_y..(block_y + BLOCK).min(height) {
                for x in block_x..(block_x + BLOCK).min(width) {
                    let Some(at) = place(x as f64, y as f64) else {
                        continue;
                    };
                    if !(0.0..1.0).contains(&at[0]) || !(0.0..1.0).contains(&at[1]) {
                        continue;
                    }
                    let c = mips.sample(at, covered);
                    let share = c[3] / 255.0 * opacity;
                    let pixel = &mut out[(y * width + x) * 4..][..3];
                    for k in 0..3 {
                        pixel[k] = (f32::from(base[k]) * (1.0 - share) + c[k] * share)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::ortho::Side;

    /// A 2 x 2 picture: red, green over blue, white; all opaque.
    fn picture() -> Rgba {
        Rgba {
            width: 2,
            height: 2,
            bytes: vec![
                255, 0, 0, 255, 0, 255, 0, 255, //
                0, 0, 255, 255, 255, 255, 255, 255,
            ],
        }
    }

    /// An orthographic view with the eye's axes the course's, 10 pixels a metre, its middle at
    /// (40, 30) of an 80 x 60 screen.
    fn view() -> Projection {
        let mut matrix = [0.0f32; 16];
        matrix[0] = 1.0;
        matrix[5] = 1.0;
        matrix[10] = 1.0;
        Projection::new(matrix, 100.0, [40.0, 30.0]).with_divisor(65536.0 * 10.0)
    }

    fn at(pixels: &[u8], x: usize, y: usize) -> [u8; 3] {
        let p = &pixels[(y * 80 + x) * 4..];
        [p[0], p[1], p[2]]
    }

    #[test]
    fn the_chain_halves_down_to_one_pixel() {
        let mips = Mips::new(&picture());
        assert_eq!(mips.levels.len(), 2);
        // The average of the four colours.
        assert_eq!(mips.levels[1].texels[0], [128, 128, 128, 255]);
    }

    #[test]
    fn the_picture_is_where_the_plane_is_and_the_base_elsewhere() {
        let mut r = Reference::new(Side::Front, [0.0, 0.0]);
        r.width = 4.0;
        r.opacity = 1.0;
        let out = compose(&view(), &r, &Mips::new(&picture()), 80, 60, [9, 9, 9]);
        // The picture is 4 m wide and 4 m high: 40 pixels, in the middle of the screen. One
        // corner of it holds the red.
        let corners = [[25, 15], [55, 15], [25, 45], [55, 45]].map(|[x, y]| at(&out, x, y));
        let mut seen: Vec<_> = corners.to_vec();
        seen.sort();
        let mut want = vec![[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
        want.sort();
        assert_eq!(seen, want, "{corners:?}");
        // Outside it, the base.
        assert_eq!(at(&out, 2, 2), [9, 9, 9]);
        assert_eq!(at(&out, 77, 57), [9, 9, 9]);
    }

    #[test]
    fn the_opacity_mixes_the_picture_with_the_base() {
        let mut r = Reference::new(Side::Front, [0.0, 0.0]);
        r.width = 4.0;
        r.opacity = 0.5;
        let white = Rgba {
            width: 1,
            height: 1,
            bytes: vec![255, 255, 255, 255],
        };
        let out = compose(&view(), &r, &Mips::new(&white), 80, 60, [0, 0, 0]);
        assert_eq!(at(&out, 40, 30), [128, 128, 128]);
    }

    #[test]
    fn a_transparent_pixel_shows_the_base() {
        let mut r = Reference::new(Side::Front, [0.0, 0.0]);
        r.width = 4.0;
        r.opacity = 1.0;
        let clear = Rgba {
            width: 1,
            height: 1,
            bytes: vec![255, 255, 255, 0],
        };
        let out = compose(&view(), &r, &Mips::new(&clear), 80, 60, [7, 7, 7]);
        assert_eq!(at(&out, 40, 30), [7, 7, 7]);
    }
}
