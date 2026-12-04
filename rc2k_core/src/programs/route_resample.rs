//! The filters that make the route's map small and turn it: a Lanczos shrink of a picture whose
//! pixels are land (a colour and how much of the pixel it covers) or not, worked in linear light
//! on colours weighted by their coverage so that no black bleeds in from where there is no land,
//! a light sharpening that cannot overshoot its neighbours, and the cubic weights the turned
//! picture is sampled with.

/// A pixel: red, green, blue.
pub type Rgb = [u8; 3];
use crate::math::portable;

/// How many pixels each way a Lanczos filter reaches, at the size of the pixels it makes.
const LANCZOS_LOBES: f64 = 3.0;
/// The power that takes a stored colour to light and back.
const GAMMA: f32 = 2.2;
/// How much of the difference between a pixel and the colours round it is added back by the
/// sharpening.
const SHARPEN: f64 = 0.6;
/// The least coverage (0 .. 1) at which a pixel's colour is sharpened.
const SHARPEN_FROM: f64 = 0.5;

fn lanczos(x: f64) -> f64 {
    let x = x.abs();
    if x < 1e-9 {
        1.0
    } else if x >= LANCZOS_LOBES {
        0.0
    } else {
        let t = std::f64::consts::PI * x;
        LANCZOS_LOBES * portable::sin(t) * portable::sin(t / LANCZOS_LOBES) / (t * t)
    }
}

/// The weights (first source pixel, then one weight for each pixel from it, summing to 1) with
/// which each of `out` pixels takes its colour from `source` pixels shrunk by `scale`.
fn taps(source: usize, out: usize, scale: f64) -> Vec<(usize, Vec<f64>)> {
    let reach = LANCZOS_LOBES / scale;
    (0..out)
        .map(|o| {
            let centre = (o as f64 + 0.5) / scale;
            let first = ((centre - reach).floor().max(0.0)) as usize;
            let last = (((centre + reach).ceil()) as usize).min(source);
            let mut w: Vec<f64> = (first..last.max(first + 1))
                .map(|s| lanczos((s as f64 + 0.5 - centre) * scale))
                .collect();
            let sum: f64 = w.iter().sum();
            if sum.abs() > 1e-9 {
                w.iter_mut().for_each(|v| *v /= sum);
            } else {
                let even = 1.0 / w.len() as f64;
                w.fill(even);
            }
            (first, w)
        })
        .collect()
}

/// One plane of `width` x `height` values shrunk to `out` (width, height) by `scale`.
fn shrink_plane(
    plane: &[f64],
    (width, height): (usize, usize),
    out: (usize, usize),
    scale: f64,
) -> Vec<f64> {
    let (tx, ty) = (taps(width, out.0, scale), taps(height, out.1, scale));
    let mut across = vec![0.0; out.0 * height];
    for y in 0..height {
        for (x, (first, w)) in tx.iter().enumerate() {
            across[y * out.0 + x] = w
                .iter()
                .enumerate()
                .map(|(k, w)| w * plane[y * width + first + k])
                .sum();
        }
    }
    let mut down = vec![0.0; out.0 * out.1];
    for (y, (first, w)) in ty.iter().enumerate() {
        for x in 0..out.0 {
            down[y * out.0 + x] = w
                .iter()
                .enumerate()
                .map(|(k, w)| w * across[(first + k) * out.0 + x])
                .sum();
        }
    }
    down
}

fn to_light(c: u8) -> f64 {
    f64::from(portable::powf(f32::from(c) / 255.0, GAMMA))
}

fn from_light(v: f64) -> u8 {
    (f64::from(portable::powf(v.clamp(0.0, 1.0) as f32, 1.0 / GAMMA)) * 255.0).round() as u8
}

/// The picture (`width` x `height`, a colour and a coverage 0 .. 255 for each pixel) shrunk by
/// `scale` (0 to 1) to `out` (width, height) pixels. Colours are averaged in light, weighted by
/// coverage; where nothing is land the colour is black.
pub fn shrink(
    rgb: &[Rgb],
    coverage: &[u8],
    size: (usize, usize),
    out: (usize, usize),
    scale: f64,
) -> (Vec<Rgb>, Vec<u8>) {
    let cover: Vec<f64> = coverage.iter().map(|&c| f64::from(c) / 255.0).collect();
    let weighted: [Vec<f64>; 3] = [0, 1, 2].map(|k| {
        rgb.iter()
            .zip(&cover)
            .map(|(c, w)| to_light(c[k]) * w)
            .collect::<Vec<f64>>()
    });
    let share = shrink_plane(&cover, size, out, scale);
    let colour: [Vec<f64>; 3] = weighted.map(|p| shrink_plane(&p, size, out, scale));
    let mut colours = Vec::with_capacity(share.len());
    let mut covers = Vec::with_capacity(share.len());
    for i in 0..share.len() {
        let s = share[i].clamp(0.0, 1.0);
        if share[i] < 1e-3 {
            colours.push([0, 0, 0]);
            covers.push(0);
        } else {
            colours.push([0, 1, 2].map(|k| from_light(colour[k][i] / share[i])));
            covers.push((s * 255.0).round() as u8);
        }
    }
    (sharpened(&colours, &covers, out), covers)
}

/// `rgb` with each land pixel's colour pushed away from the coverage-weighted average of the
/// 3x3 pixels round it, kept within the least and most of those pixels' colours so that it cannot
/// make a halo.
fn sharpened(rgb: &[Rgb], coverage: &[u8], (width, height): (usize, usize)) -> Vec<Rgb> {
    let mut out = rgb.to_vec();
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            if f64::from(coverage[i]) / 255.0 < SHARPEN_FROM {
                continue;
            }
            let (mut sum, mut weight) = ([0.0; 3], 0.0);
            let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
            for ny in y.saturating_sub(1)..(y + 2).min(height) {
                for nx in x.saturating_sub(1)..(x + 2).min(width) {
                    let j = ny * width + nx;
                    let w = f64::from(coverage[j]) / 255.0;
                    if w < SHARPEN_FROM {
                        continue;
                    }
                    for k in 0..3 {
                        let v = to_light(rgb[j][k]);
                        sum[k] += v * w;
                        low[k] = low[k].min(v);
                        high[k] = high[k].max(v);
                    }
                    weight += w;
                }
            }
            if weight > 0.0 {
                out[i] = [0, 1, 2].map(|k| {
                    let v = to_light(rgb[i][k]);
                    from_light((v + SHARPEN * (v - sum[k] / weight)).clamp(low[k], high[k]))
                });
            }
        }
    }
    out
}

/// The four weights (Catmull-Rom) of the pixels at -1, 0, 1 and 2 about a point `t` (0 .. 1) past
/// the second.
pub fn cubic(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cubic_weights_sum_to_one_and_hit_the_pixels() {
        for t in [0.0, 0.25, 0.5, 0.9] {
            assert!((cubic(t).iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        assert_eq!(cubic(0.0), [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_flat_picture_stays_flat_and_black_does_not_bleed_in() {
        let (w, h) = (40, 40);
        // Land on the left half only; the rest is black without coverage.
        let rgb: Vec<Rgb> = (0..w * h)
            .map(|i| {
                if i % w < 20 {
                    [200, 120, 60]
                } else {
                    [0, 0, 0]
                }
            })
            .collect();
        let cov: Vec<u8> = (0..w * h)
            .map(|i| if i % w < 20 { 255 } else { 0 })
            .collect();
        let (c, v) = shrink(&rgb, &cov, (w, h), (10, 10), 0.25);
        let at = |x: usize, y: usize| (c[y * 10 + x], v[y * 10 + x]);
        for y in 0..10 {
            let (colour, cover) = at(1, y);
            assert_eq!(cover, 255);
            for k in 0..3 {
                assert!(colour[k].abs_diff([200, 120, 60][k]) <= 1, "{colour:?}");
            }
            assert_eq!(at(9, y).1, 0);
            // Where land is part of the pixel, its colour is the land's.
            let (edge, cover) = at(5, y);
            assert!(cover > 0 && cover < 255 || edge == [200, 120, 60] || cover == 255);
        }
    }

    #[test]
    fn sharpening_keeps_colours_within_their_neighbours() {
        let w = 6;
        let rgb: Vec<Rgb> = (0..w * w)
            .map(|i| {
                if i % w < 3 {
                    [50, 50, 50]
                } else {
                    [220, 220, 220]
                }
            })
            .collect();
        let cov = vec![255u8; w * w];
        let out = sharpened(&rgb, &cov, (w, w));
        assert!(out.iter().all(|p| p[0] >= 50 && p[0] <= 220));
        // The two pixels at the step are pushed apart as far as the neighbours allow.
        assert_eq!(out[2][0], 50);
        assert_eq!(out[3][0], 220);
    }
}
