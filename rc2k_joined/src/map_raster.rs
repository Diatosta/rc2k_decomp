//! The raster tools the road maps are drawn with: a seeded random source and smooth noise,
//! distances to the nearest seed with what the seed carries, a small blur, and a coverage plane
//! at `SUPER` times the picture's resolution that lines and shapes are drawn into and filtered
//! down from, so that their edges are smooth.
//!
//! Everything is plain arithmetic and `sqrt` (no platform maths functions), so the same bytes come
//! out on every machine.

/// How many times finer the coverage planes are than the picture, along each side.
pub const SUPER: usize = 4;

/// A seeded random source (xorshift64*).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number from 0 up to but not including 1.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number from `low` up to but not including `high`.
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    /// A whole number below `n` (`n` is not 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// A number from -1 to 1 for lattice point (`x`, `y`) of a noise with `seed`.
fn lattice(x: i64, y: i64, seed: u32) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ u64::from(seed).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// Smooth noise from -1 to 1 at (`x`, `y`), its features about `cell` pixels across.
pub fn noise(x: f64, y: f64, cell: f64, seed: u32) -> f64 {
    let (u, v) = (x / cell, y / cell);
    let (fu, fv) = (u.floor(), v.floor());
    let (a, b) = (u - fu, v - fv);
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (ease(a), ease(b));
    let (i, j) = (fu as i64, fv as i64);
    let top = lattice(i, j, seed) * (1.0 - a) + lattice(i + 1, j, seed) * a;
    let bottom = lattice(i, j + 1, seed) * (1.0 - a) + lattice(i + 1, j + 1, seed) * a;
    top * (1.0 - b) + bottom * b
}

/// The smooth step from 0 at 0 to 1 at 1, held outside.
pub fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number's power 1.25 (`sqrt` twice, so the same on every machine).
pub fn pow_1_25(a: f64) -> f64 {
    a * a.sqrt().sqrt()
}

/// For every cell, the distance to the nearest seed and what that seed carries (`None` seeds are
/// not seeds). The distance is Euclidean to within a few per cent (two scans with the eight
/// neighbours). Where there is no seed the distance is `f32::MAX`.
pub fn nearest<T: Copy>(w: usize, h: usize, seeds: &[Option<T>]) -> (Vec<f32>, Vec<Option<T>>) {
    const DIAGONAL: f32 = std::f32::consts::SQRT_2;
    let mut dist = vec![f32::MAX; w * h];
    let mut carry: Vec<Option<T>> = vec![None; w * h];
    for (i, s) in seeds.iter().enumerate() {
        if s.is_some() {
            dist[i] = 0.0;
            carry[i] = *s;
        }
    }
    let relax = |dist: &mut Vec<f32>, carry: &mut Vec<Option<T>>, i: usize, j: usize, step: f32| {
        let d = dist[j] + step;
        if d < dist[i] {
            dist[i] = d;
            carry[i] = carry[j];
        }
    };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if x > 0 {
                relax(&mut dist, &mut carry, i, i - 1, 1.0);
            }
            if y > 0 {
                relax(&mut dist, &mut carry, i, i - w, 1.0);
                if x > 0 {
                    relax(&mut dist, &mut carry, i, i - w - 1, DIAGONAL);
                }
                if x + 1 < w {
                    relax(&mut dist, &mut carry, i, i - w + 1, DIAGONAL);
                }
            }
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            if x + 1 < w {
                relax(&mut dist, &mut carry, i, i + 1, 1.0);
            }
            if y + 1 < h {
                relax(&mut dist, &mut carry, i, i + w, 1.0);
                if x + 1 < w {
                    relax(&mut dist, &mut carry, i, i + w + 1, DIAGONAL);
                }
                if x > 0 {
                    relax(&mut dist, &mut carry, i, i + w - 1, DIAGONAL);
                }
            }
        }
    }
    (dist, carry)
}

/// A plane blurred with a Gaussian of `sigma` pixels (a kernel of three sigma each way, edges held).
pub fn blur(w: usize, h: usize, plane: &[f32], sigma: f32) -> Vec<f32> {
    let reach = (sigma * 3.0).ceil().max(1.0) as isize;
    let kernel: Vec<f32> = (-reach..=reach)
        .map(|k| {
            let k = k as f32;
            // exp(-k^2 / 2 sigma^2) from a rational form that needs no platform maths: the
            // kernel is smooth and normalised below, which is all the blur needs.
            let q = k * k / (2.0 * sigma * sigma);
            1.0 / (1.0 + q + q * q / 2.0 + q * q * q / 6.0 + q * q * q * q / 24.0)
        })
        .collect();
    let total: f32 = kernel.iter().sum();
    let kernel: Vec<f32> = kernel.iter().map(|k| k / total).collect();
    let pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut sum = 0.0;
                for (n, k) in kernel.iter().enumerate() {
                    let d = n as isize - reach;
                    let (sx, sy) = if horizontal {
                        ((x as isize + d).clamp(0, w as isize - 1), y as isize)
                    } else {
                        (x as isize, (y as isize + d).clamp(0, h as isize - 1))
                    };
                    sum += k * src[sy as usize * w + sx as usize];
                }
                out[y * w + x] = sum;
            }
        }
        out
    };
    pass(&pass(plane, true), false)
}

/// A coverage plane at `SUPER` times the picture's resolution: shapes are drawn into it in the
/// picture's pixel units (fractions allowed) and it is filtered down to one alpha a pixel.
pub struct Cover {
    /// The picture's size in pixels.
    pub w: usize,
    pub h: usize,
    cells: Vec<u8>,
}

impl Cover {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: vec![0; w * h * SUPER * SUPER],
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(0);
    }

    fn row(&self) -> usize {
        self.w * SUPER
    }

    /// Raises a cell to `value` where it is less.
    fn raise(&mut self, x: usize, y: usize, value: u8) {
        let at = y * self.row() + x;
        if self.cells[at] < value {
            self.cells[at] = value;
        }
    }

    /// A line from `a` to `b` of `width` pixels with round ends, at strength `value` (0..=255).
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64), width: f64, value: u8) {
        let s = SUPER as f64;
        let (a, b) = ((a.0 * s, a.1 * s), (b.0 * s, b.1 * s));
        let half = width * s / 2.0;
        let (rows, cols) = (self.h * SUPER, self.w * SUPER);
        let x0 = (a.0.min(b.0) - half - 1.0).floor().max(0.0) as usize;
        let x1 = ((a.0.max(b.0) + half + 1.0).ceil().max(0.0) as usize).min(cols);
        let y0 = (a.1.min(b.1) - half - 1.0).floor().max(0.0) as usize;
        let y1 = ((a.1.max(b.1) + half + 1.0).ceil().max(0.0) as usize).min(rows);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length2 = dx * dx + dy * dy;
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let along = if length2 > 0.0 {
                    (((px - a.0) * dx + (py - a.1) * dy) / length2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (cx, cy) = (a.0 + dx * along, a.1 + dy * along);
                let d = ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt();
                let cover = (half - d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.raise(x, y, (cover * f64::from(value)).round() as u8);
                }
            }
        }
    }

    /// A filled triangle of three corners, at strength `value`.
    pub fn triangle(&mut self, p: [(f64, f64); 3], value: u8) {
        let s = SUPER as f64;
        let p = p.map(|(x, y)| (x * s, y * s));
        let (rows, cols) = (self.h * SUPER, self.w * SUPER);
        let y0 = p
            .iter()
            .map(|q| q.1)
            .fold(f64::MAX, f64::min)
            .floor()
            .max(0.0) as usize;
        let y1 = (p
            .iter()
            .map(|q| q.1)
            .fold(f64::MIN, f64::max)
            .ceil()
            .max(0.0) as usize)
            .min(rows);
        let edge = |a: (f64, f64), b: (f64, f64), x: f64, y: f64| {
            (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
        };
        let x0 = p
            .iter()
            .map(|q| q.0)
            .fold(f64::MAX, f64::min)
            .floor()
            .max(0.0) as usize;
        let x1 = (p
            .iter()
            .map(|q| q.0)
            .fold(f64::MIN, f64::max)
            .ceil()
            .max(0.0) as usize)
            .min(cols);
        for y in y0..y1 {
            for x in x0..x1 {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let (e0, e1, e2) = (
                    edge(p[0], p[1], fx, fy),
                    edge(p[1], p[2], fx, fy),
                    edge(p[2], p[0], fx, fy),
                );
                if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0) {
                    self.raise(x, y, value);
                }
            }
        }
    }

    /// One cell (of the fine plane) at strength `value`; none outside the plane.
    pub fn dot(&mut self, x: i64, y: i64, value: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w * SUPER && (y as usize) < self.h * SUPER {
            self.raise(x as usize, y as usize, value);
        }
    }

    /// The plane filtered down: each pixel's share covered, 0 to 1.
    pub fn alpha(&self) -> Vec<f32> {
        let row = self.row();
        let norm = 1.0 / (255.0 * (SUPER * SUPER) as f32);
        let mut out = vec![0.0f32; self.w * self.h];
        for y in 0..self.h {
            for x in 0..self.w {
                let mut sum = 0u32;
                for sy in 0..SUPER {
                    let base = (y * SUPER + sy) * row + x * SUPER;
                    sum += self.cells[base..base + SUPER]
                        .iter()
                        .map(|&c| u32::from(c))
                        .sum::<u32>();
                }
                out[y * self.w + x] = sum as f32 * norm;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_random_source_repeats() {
        let (mut a, mut b) = (Rng::new(5), Rng::new(5));
        for _ in 0..10 {
            assert_eq!(a.unit(), b.unit());
        }
        let u = Rng::new(7).unit();
        assert!((0.0..1.0).contains(&u));
        assert_ne!(noise(3.0, 4.0, 10.0, 1), noise(3.0, 4.0, 10.0, 2));
        assert_eq!(noise(3.0, 4.0, 10.0, 1), noise(3.0, 4.0, 10.0, 1));
    }

    #[test]
    fn distances_carry_the_nearest_seed() {
        let mut seeds = vec![None; 10 * 10];
        seeds[0] = Some(1u8);
        seeds[99] = Some(2u8);
        let (dist, carry) = nearest(10, 10, &seeds);
        assert_eq!(dist[0], 0.0);
        assert_eq!(carry[1], Some(1));
        assert_eq!(carry[98], Some(2));
        assert!((dist[5] - 5.0).abs() < 1e-4);
        let (_, none) = nearest::<u8>(3, 3, &[None; 9]);
        assert!(none.iter().all(Option::is_none));
    }

    #[test]
    fn a_line_covers_its_width() {
        let mut cover = Cover::new(20, 10);
        cover.line((2.0, 5.0), (18.0, 5.0), 2.0, 255);
        let alpha = cover.alpha();
        // The middle of a two-pixel line along a pixel boundary is fully covered.
        assert!((alpha[4 * 20 + 10] - 1.0).abs() < 1e-3);
        assert!((alpha[5 * 20 + 10] - 1.0).abs() < 1e-3);
        assert_eq!(alpha[2 * 20 + 10], 0.0);
        // A thin line off the grid gives partial cover: no jagged steps.
        cover.clear();
        cover.line((2.0, 5.5), (18.0, 5.5), 1.0, 255);
        let alpha = cover.alpha();
        assert!((alpha[5 * 20 + 10] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_blur_keeps_the_total() {
        let mut plane = vec![0.0f32; 21 * 21];
        plane[10 * 21 + 10] = 1.0;
        let out = blur(21, 21, &plane, 2.0);
        let total: f32 = out.iter().sum();
        assert!((total - 1.0).abs() < 1e-3);
        assert!(out[10 * 21 + 10] > out[10 * 21 + 12]);
    }
}
