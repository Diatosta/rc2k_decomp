//! Sharp scaling: a small picture enlarged to the screen so that its pixels stay crisp where a
//! whole share of the screen covers them and are blended only across their edges, in the
//! band that a scale which is not a whole number cannot give the pixels alike. The nearest pixel
//! alone makes some pixels wider than others (a 75 percent 3D picture staircases); a plain
//! bilinear filter blurs every pixel. Each axis is worked out apart, so the picture's two axes may
//! be scaled by different amounts.
//!
//! The graphics shaders do the same arithmetic (`sharp_rules.glsl`); the software renderer takes
//! its taps from here.

/// How a screen pixel reads a row or column of the small picture: the weighted mean of two
/// neighbouring pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    /// The first pixel read.
    pub first: usize,
    /// The pixel after it (the same one at an edge).
    pub second: usize,
    /// The share of `second` in the mean, 0 to 1.
    pub weight: f32,
}

/// The place in the small picture (`small` pixels across) that the screen pixel `at` (of `full`
/// pixels across) reads, in pixels with the first pixel's middle at 0.5: its own place, held
/// where the scale makes the pixel's whole width one colour and moved across the edge between two
/// pixels in the one screen pixel's width that blends them.
pub fn sharp_position(at: usize, full: usize, small: usize) -> f32 {
    let scale = full as f32 / small as f32;
    let place = (at as f32 + 0.5) / scale;
    let whole = place.floor();
    // A pixel keeps its colour for the middle of its width; what is outside that blends towards
    // the neighbour as quickly as the screen pixels allow.
    let blend_start = 0.5 - 0.5 / scale;
    let from_middle = place - whole - 0.5;
    let moved = from_middle - from_middle.clamp(-blend_start, blend_start);
    (whole + 0.5 + moved * scale).clamp(0.5, small as f32 - 0.5)
}

/// The two pixels of the small picture and the weight of the second that the screen pixel `at`
/// reads (`sharp_position`). A weight of 0 or 1 may come out as the other pixel's with the other
/// weight, a rounding apart: the mean is the same.
pub fn sharp_tap(at: usize, full: usize, small: usize) -> Tap {
    let from = sharp_position(at, full, small) - 0.5;
    let first = from.floor();
    let last = small.saturating_sub(1);
    Tap {
        first: (first as usize).min(last),
        second: (first as usize + 1).min(last),
        weight: from - first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_scale_is_the_nearest_pixel() {
        for scale in [1usize, 2, 3, 4] {
            for at in 0..16 * scale {
                let tap = sharp_tap(at, 16 * scale, 16);
                let read = if tap.weight > 0.5 {
                    tap.second
                } else {
                    tap.first
                };
                assert_eq!(read, at / scale, "scale {scale} at {at}: {tap:?}");
                // Never a blend: the pixel itself or its neighbour, whole.
                assert!(
                    tap.weight < 1e-4 || tap.weight > 1.0 - 1e-4 || tap.second == tap.first,
                    "scale {scale} at {at}: {tap:?}"
                );
            }
        }
    }

    #[test]
    fn a_scale_between_whole_numbers_blends_only_at_the_edges() {
        // 4 pixels to 6: a scale of 1.5, so every other pixel is 1 or 2 screen pixels wide.
        let taps: Vec<Tap> = (0..6).map(|at| sharp_tap(at, 6, 4)).collect();
        // The screen pixel at the middle of a small pixel reads that pixel alone; the one on the
        // edge of two reads half of each.
        assert_eq!((taps[0].first, taps[0].weight), (0, 0.0));
        assert_eq!((taps[1].first, taps[1].second, taps[1].weight), (0, 1, 0.5));
        assert_eq!((taps[2].first, taps[2].weight), (1, 0.0));
        assert!(taps.iter().all(|t| (0.0..=1.0).contains(&t.weight)));
        // Pixels pass from one to the next, never backwards.
        let places: Vec<f32> = (0..6).map(|at| sharp_position(at, 6, 4)).collect();
        assert!(places.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn the_edges_of_the_picture_read_inside_it() {
        for (full, small) in [(1366, 1025), (2560, 1920), (640, 480), (7, 3)] {
            for at in [0, full - 1] {
                let tap = sharp_tap(at, full, small);
                assert!(tap.first < small && tap.second < small);
                assert!((0.0..=1.0).contains(&tap.weight));
            }
        }
    }

    #[test]
    fn a_smaller_picture_than_the_screen_is_the_only_use() {
        // At a scale of exactly 1 nothing blends.
        for at in 0..8 {
            let tap = sharp_tap(at, 8, 8);
            assert_eq!(tap.first, at);
            assert!(tap.weight.abs() < 1e-6);
        }
    }
}
