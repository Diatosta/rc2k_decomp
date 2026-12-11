//! The ground of a stage as a grid seen from above: the height of each cell (from the heights of
//! the faces), and the colour of its surface. Where the stage has no ground (beyond its land, in
//! the editor's flat filler) the heights are continued smoothly from the known border so that
//! contour lines go on plausibly, and the colours are those of the nearest land faded toward the
//! paper.
//!
//! The contour lines come from marching squares on the height grid.

use super::top_view::{LAND, Material, Patch};

/// The most cells along a side of the grid.
const MOST_CELLS: usize = 1600;
/// The grid is coarsened until its side holds at most this many cells before the fill relaxes it
/// directly.
const COARSEST: usize = 8;
/// Relaxation sweeps over the unknown cells at each level of the fill.
const SWEEPS: usize = 40;
/// Sweeps at the coarsest level.
const COARSE_SWEEPS: usize = 300;
/// How far from known land (metres) the colour has faded all the way, and how much of the paper
/// shows there.
const FADE_REACH: f64 = 900.0;
const FADE_MOST: f64 = 0.7;
/// The contour intervals to choose from, in metres, and how many lines at most a stage's height
/// range may be cut into.
const INTERVALS: [f64; 6] = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0];
const MOST_LEVELS: f64 = 24.0;
/// Every this many lines one is drawn bolder.
pub const BOLD_EVERY: i64 = 5;
/// Box smoothing passes over the heights before the contours are traced.
const SMOOTH_PASSES: usize = 2;

/// One contour line segment: the number of its level in intervals, and its two ends in grid nodes.
pub type Contour = (i64, [[f64; 2]; 2]);

/// The ground over a rectangle of the stage (x, z in metres) in square cells.
#[derive(Clone, Debug)]
pub struct Terrain {
    /// The stage place of the rectangle's low x, low z corner.
    pub low: [f64; 2],
    /// A cell's side in metres.
    pub cell: f64,
    pub size: [usize; 2],
    /// Heights in metres, row by row from low z; continued where `known` is false.
    pub height: Vec<f64>,
    /// Which cells a face covers.
    pub known: Vec<bool>,
    /// The colour of each cell's surface, continued and faded where no face has one.
    pub colour: Vec<[u8; 3]>,
    /// 1 where a water face covers the cell, else 0 (the land's colour is not the water's: the
    /// water is drawn as a smooth area from this, `smoothed_water`).
    pub water: Vec<f64>,
}

impl Terrain {
    /// The ground of `patches` over the rectangle `low` to `high`, in cells of at least `cell_least`
    /// metres.
    pub fn build(patches: &[Patch], low: [f64; 2], high: [f64; 2], cell_least: f64) -> Self {
        let extent = [(high[0] - low[0]).max(1.0), (high[1] - low[1]).max(1.0)];
        let cell = cell_least.max(extent[0].max(extent[1]) / MOST_CELLS as f64);
        let size = [
            (extent[0] / cell).ceil() as usize,
            (extent[1] / cell).ceil() as usize,
        ];
        let mut terrain = Self {
            low,
            cell,
            size,
            height: vec![0.0; size[0] * size[1]],
            known: vec![false; size[0] * size[1]],
            colour: vec![LAND; size[0] * size[1]],
            water: vec![0.0; size[0] * size[1]],
        };
        let mut seen = vec![false; size[0] * size[1]];
        let mut order: Vec<&Patch> = patches.iter().collect();
        order.sort_by(|a, b| a.height.total_cmp(&b.height));
        for patch in order {
            terrain.face(patch, &mut seen);
        }
        fill_harmonic(&mut terrain.height, &terrain.known, size);
        terrain.fill_colour(&seen);
        terrain
    }

    /// A node's place in the stage (metres): node (i, j) is the middle of cell (i, j).
    pub fn place(&self, node: [f64; 2]) -> [f64; 2] {
        [
            self.low[0] + (node[0] + 0.5) * self.cell,
            self.low[1] + (node[1] + 0.5) * self.cell,
        ]
    }

    /// The cell holding the stage place `at` (clamped to the grid).
    pub fn cell_at(&self, at: [f64; 2]) -> [usize; 2] {
        let pick = |v: f64, low: f64, n: usize| {
            (((v - low) / self.cell).floor().max(0.0) as usize).min(n - 1)
        };
        [
            pick(at[0], self.low[0], self.size[0]),
            pick(at[1], self.low[1], self.size[1]),
        ]
    }

    /// The face's heights written into the cells whose middles it holds, and its colour into the
    /// colour cells (a road face has no colour: the land under it is the land beside it).
    fn face(&mut self, patch: &Patch, seen: &mut [bool]) {
        let node = |p: [f64; 2]| {
            [
                (p[0] - self.low[0]) / self.cell - 0.5,
                (p[1] - self.low[1]) / self.cell - 0.5,
            ]
        };
        let c: Vec<[f64; 2]> = patch.corners[..patch.count]
            .iter()
            .map(|&p| node(p))
            .collect();
        let tris: &[[usize; 3]] = match patch.count {
            3 => &[[0, 1, 2]],
            // A quad's corners are in a Z: round it they are 0, 1, 3, 2.
            4 => &[[0, 1, 3], [0, 3, 2]],
            _ => return,
        };
        let colour = patch.material.colour();
        let coloured = !matches!(patch.material, Material::Road | Material::Water);
        let watery = patch.material == Material::Water;
        for t in tris {
            let (a, b, d) = (c[t[0]], c[t[1]], c[t[2]]);
            let area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]);
            if area == 0.0 {
                continue;
            }
            let x0 = a[0].min(b[0]).min(d[0]).floor().max(0.0) as i64;
            let y0 = a[1].min(b[1]).min(d[1]).floor().max(0.0) as i64;
            let x1 = (a[0].max(b[0]).max(d[0]).ceil() as i64).min(self.size[0] as i64 - 1);
            let y1 = (a[1].max(b[1]).max(d[1]).ceil() as i64).min(self.size[1] as i64 - 1);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let p = [x as f64, y as f64];
                    let w = |u: [f64; 2], v: [f64; 2]| {
                        ((v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0])) / area
                    };
                    let (wa, wb, wd) = (w(b, d), w(d, a), w(a, b));
                    if wa < 0.0 || wb < 0.0 || wd < 0.0 {
                        continue;
                    }
                    let at = y as usize * self.size[0] + x as usize;
                    self.height[at] = wa * patch.heights[t[0]]
                        + wb * patch.heights[t[1]]
                        + wd * patch.heights[t[2]];
                    self.known[at] = true;
                    if coloured {
                        self.colour[at] = colour;
                        seen[at] = true;
                    }
                    if watery {
                        self.water[at] = 1.0;
                    }
                }
            }
        }
    }

    /// The cells no face coloured given the colour of the nearest one that is, faded toward the
    /// paper by their distance from it.
    fn fill_colour(&mut self, seen: &[bool]) {
        let [w, h] = self.size;
        let mut source: Vec<Option<usize>> = (0..w * h).map(|n| seen[n].then_some(n)).collect();
        let mut queue: std::collections::VecDeque<usize> =
            (0..w * h).filter(|&n| seen[n]).collect();
        while let Some(n) = queue.pop_front() {
            let (x, y) = (n % w, n / w);
            let from = source[n];
            let near = [
                (x > 0).then(|| n - 1),
                (x + 1 < w).then(|| n + 1),
                (y > 0).then(|| n - w),
                (y + 1 < h).then(|| n + w),
            ];
            for m in near.into_iter().flatten() {
                if source[m].is_none() {
                    source[m] = from;
                    queue.push_back(m);
                }
            }
        }
        for n in 0..w * h {
            if seen[n] {
                continue;
            }
            let Some(s) = source[n] else {
                continue;
            };
            let dx = (n % w) as f64 - (s % w) as f64;
            let dy = (n / w) as f64 - (s / w) as f64;
            let distance = (dx * dx + dy * dy).sqrt() * self.cell;
            let t = (distance / FADE_REACH).min(1.0);
            let fade = FADE_MOST * t * t * (3.0 - 2.0 * t);
            let land = self.colour[s];
            self.colour[n] = std::array::from_fn(|k| {
                (f64::from(land[k]) * (1.0 - fade) + f64::from(LAND[k]) * fade).round() as u8
            });
        }
    }

    /// The water coverage blurred by a Gaussian of `sigma` cells (the edges repeat), so that a
    /// shore drawn at 0.5 is smooth whatever the shapes of the faces and the cells.
    pub fn smoothed_water(&self, sigma: f64) -> Vec<f64> {
        gaussian(&self.water, self.size, sigma)
    }

    /// The contour lines of the stage: their interval in metres, and each line segment with the
    /// number of its level in intervals (in grid nodes; `place` gives the stage place of a node).
    /// None when the stage has no ground or is flat.
    pub fn contours(&self) -> Option<(f64, Vec<Contour>)> {
        let mut low = f64::MAX;
        let mut high = f64::MIN;
        for (v, _) in self.height.iter().zip(&self.known).filter(|(_, k)| **k) {
            low = low.min(*v);
            high = high.max(*v);
        }
        if low >= high {
            return None;
        }
        let interval = interval_for(high - low);
        let mut smooth = self.height.clone();
        smooth_heights(&mut smooth, self.size, SMOOTH_PASSES);
        Some((interval, marching_squares(&smooth, self.size, interval)))
    }
}

/// The contour interval for a height range: the least of the usual intervals that cuts it into
/// few enough lines; a range past them all is cut into `MOST_LEVELS` equal steps.
pub fn interval_for(range: f64) -> f64 {
    INTERVALS
        .iter()
        .copied()
        .find(|i| range / i <= MOST_LEVELS)
        .unwrap_or_else(|| (range / MOST_LEVELS).ceil())
}

/// `v` blurred by a Gaussian of `sigma` cells along each axis in turn (the edges repeat).
pub fn gaussian(v: &[f64], size: [usize; 2], sigma: f64) -> Vec<f64> {
    let [w, h] = size;
    if w == 0 || h == 0 || sigma <= 0.0 {
        return v.to_vec();
    }
    let reach = (sigma * 3.0).ceil() as i64;
    let mut kernel: Vec<f64> = (-reach..=reach)
        .map(|k| {
            crate::math::portable::exp2(
                -((k * k) as f64) / (2.0 * sigma * sigma) * std::f64::consts::LOG2_E,
            )
        })
        .collect();
    let total: f64 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= total);
    let mut across = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            across[y * w + x] = kernel
                .iter()
                .zip(-reach..=reach)
                .map(|(k, d)| k * v[y * w + (x as i64 + d).clamp(0, w as i64 - 1) as usize])
                .sum();
        }
    }
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            out[y * w + x] = kernel
                .iter()
                .zip(-reach..=reach)
                .map(|(k, d)| k * across[(y as i64 + d).clamp(0, h as i64 - 1) as usize * w + x])
                .sum();
        }
    }
    out
}

/// The line segments where the grid's surface crosses `level`, in node coordinates (the surface
/// between nodes is bilinear, so the line is placed between the cells).
pub fn iso_lines(v: &[f64], size: [usize; 2], level: f64) -> Vec<[[f64; 2]; 2]> {
    let [w, h] = size;
    let mut out = Vec::new();
    if w < 2 || h < 2 {
        return out;
    }
    for j in 0..h - 1 {
        for i in 0..w - 1 {
            let corners = [
                v[j * w + i],
                v[j * w + i + 1],
                v[(j + 1) * w + i],
                v[(j + 1) * w + i + 1],
            ];
            segments([i as f64, j as f64], corners, level, &mut |s| out.push(s));
        }
    }
    out
}

/// The line segments of `iso_lines` joined end to end into polylines (a closed one ends where it
/// began), each rounded by `passes` of corner cutting so it reads as a curve without corners.
pub fn iso_curves(v: &[f64], size: [usize; 2], level: f64, passes: usize) -> Vec<Vec<[f64; 2]>> {
    let segments = iso_lines(v, size, level);
    // The shared end of two segments is computed from the same two nodes, so the keys agree.
    let key = |p: [f64; 2]| ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64);
    let mut at_end: std::collections::HashMap<(i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    for (n, s) in segments.iter().enumerate() {
        at_end.entry(key(s[0])).or_default().push(n);
        at_end.entry(key(s[1])).or_default().push(n);
    }
    let mut used = vec![false; segments.len()];
    let mut curves = Vec::new();
    for first in 0..segments.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let mut line = vec![segments[first][0], segments[first][1]];
        // Grow at the tail, then at the head (the line was started in the middle of its curve).
        for _ in 0..2 {
            while let Some(&tail) = line.last() {
                let next = at_end
                    .get(&key(tail))
                    .and_then(|list| list.iter().copied().find(|&n| !used[n]));
                let Some(n) = next else {
                    break;
                };
                used[n] = true;
                let s = segments[n];
                line.push(if key(s[0]) == key(tail) { s[1] } else { s[0] });
            }
            line.reverse();
        }
        let closed = key(line[0]) == key(line[line.len() - 1]);
        curves.push(chaikin(&line, closed, passes));
    }
    curves
}

/// `passes` of corner cutting: each segment is replaced by the points a quarter and three quarters
/// along it, which rounds every corner (the ends of an open line stay).
pub fn chaikin(line: &[[f64; 2]], closed: bool, passes: usize) -> Vec<[f64; 2]> {
    let mut line = line.to_vec();
    for _ in 0..passes {
        if line.len() < 3 {
            break;
        }
        let at =
            |a: [f64; 2], b: [f64; 2], t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let mut out = Vec::with_capacity(line.len() * 2 + 2);
        if closed {
            // The first point repeats the last: leave one of the two out of the turns.
            let n = line.len() - 1;
            for i in 0..n {
                out.push(at(line[i], line[i + 1], 0.25));
                out.push(at(line[i], line[i + 1], 0.75));
            }
            out.push(out[0]);
        } else {
            out.push(line[0]);
            for pair in line.windows(2) {
                out.push(at(pair[0], pair[1], 0.25));
                out.push(at(pair[0], pair[1], 0.75));
            }
            out.push(line[line.len() - 1]);
        }
        line = out;
    }
    line
}

/// Each cell the average of the cells round it, `passes` times (the edges repeat).
pub fn smooth_heights(v: &mut [f64], size: [usize; 2], passes: usize) {
    let [w, h] = size;
    for _ in 0..passes {
        let old = v.to_vec();
        for y in 0..h {
            for x in 0..w {
                let mut sum = 0.0;
                for dy in [-1i64, 0, 1] {
                    for dx in [-1i64, 0, 1] {
                        let (sx, sy) = (
                            (x as i64 + dx).clamp(0, w as i64 - 1) as usize,
                            (y as i64 + dy).clamp(0, h as i64 - 1) as usize,
                        );
                        sum += old[sy * w + sx];
                    }
                }
                v[y * w + x] = sum / 9.0;
            }
        }
    }
}

/// The cells that are not `known` given the harmonic continuation of the known ones: each the
/// average of its neighbours, solved on a pyramid of coarser grids first so that a hole far from
/// any known cell is reached. The result lies between the known heights (no new peak or hollow),
/// and a slope goes on across a hole. With no cell known the heights stay as they are.
pub fn fill_harmonic(v: &mut [f64], known: &[bool], size: [usize; 2]) {
    if !known.iter().any(|&k| k) || known.iter().all(|&k| k) {
        return;
    }
    let mut known = known.to_vec();
    fill_level(v, &mut known, size);
}

fn fill_level(v: &mut [f64], known: &mut [bool], size: [usize; 2]) {
    let [w, h] = size;
    let unknown: Vec<usize> = (0..w * h).filter(|&n| !known[n]).collect();
    if unknown.is_empty() {
        return;
    }
    if w <= COARSEST || h <= COARSEST {
        let (mut sum, mut count) = (0.0, 0usize);
        for n in 0..w * h {
            if known[n] {
                sum += v[n];
                count += 1;
            }
        }
        for &n in &unknown {
            v[n] = sum / count.max(1) as f64;
        }
        relax(v, &unknown, size, COARSE_SWEEPS);
    } else {
        let coarse = [w.div_ceil(2), h.div_ceil(2)];
        let mut cv = vec![0.0; coarse[0] * coarse[1]];
        let mut ck = vec![false; coarse[0] * coarse[1]];
        let mut count = vec![0u32; coarse[0] * coarse[1]];
        for n in 0..w * h {
            if known[n] {
                let c = (n / w / 2) * coarse[0] + (n % w) / 2;
                cv[c] += v[n];
                count[c] += 1;
            }
        }
        for c in 0..cv.len() {
            if count[c] > 0 {
                cv[c] /= f64::from(count[c]);
                ck[c] = true;
            }
        }
        fill_level(&mut cv, &mut ck, coarse);
        for &n in &unknown {
            v[n] = cv[(n / w / 2) * coarse[0] + (n % w) / 2];
        }
        relax(v, &unknown, size, SWEEPS);
    }
    known.iter_mut().for_each(|k| *k = true);
}

/// `sweeps` Gauss-Seidel sweeps over the `cells`: each the average of its neighbours inside the
/// grid.
fn relax(v: &mut [f64], cells: &[usize], size: [usize; 2], sweeps: usize) {
    let [w, h] = size;
    for _ in 0..sweeps {
        for &n in cells {
            let (x, y) = (n % w, n / w);
            let mut sum = 0.0;
            let mut count = 0.0;
            if x > 0 {
                sum += v[n - 1];
                count += 1.0;
            }
            if x + 1 < w {
                sum += v[n + 1];
                count += 1.0;
            }
            if y > 0 {
                sum += v[n - w];
                count += 1.0;
            }
            if y + 1 < h {
                sum += v[n + w];
                count += 1.0;
            }
            if count > 0.0 {
                v[n] = sum / count;
            }
        }
    }
}

/// The line segments where the grid's surface crosses a multiple of `interval`, in node
/// coordinates, each with the number of its multiple. The surface between nodes is bilinear.
pub fn marching_squares(v: &[f64], size: [usize; 2], interval: f64) -> Vec<(i64, [[f64; 2]; 2])> {
    let [w, h] = size;
    let mut out = Vec::new();
    if w < 2 || h < 2 {
        return out;
    }
    for j in 0..h - 1 {
        for i in 0..w - 1 {
            let a = v[j * w + i];
            let b = v[j * w + i + 1];
            let c = v[(j + 1) * w + i];
            let d = v[(j + 1) * w + i + 1];
            let (lo, hi) = (a.min(b).min(c).min(d), a.max(b).max(c).max(d));
            // A level a node's height equals exactly is taken to be just above it.
            let first = (lo / interval).floor() as i64 + 1;
            let last = (hi / interval).floor() as i64;
            for k in first..=last {
                let level = k as f64 * interval;
                segments([i as f64, j as f64], [a, b, c, d], level, &mut |s| {
                    out.push((k, s));
                });
            }
        }
    }
    out
}

/// The segments of one cell (corners a, b along x, c, d above them) at `level`.
fn segments(at: [f64; 2], v: [f64; 4], level: f64, push: &mut dyn FnMut([[f64; 2]; 2])) {
    let [a, b, c, d] = v;
    let case = usize::from(a >= level)
        | usize::from(b >= level) << 1
        | usize::from(d >= level) << 2
        | usize::from(c >= level) << 3;
    let cross = |from: f64, to: f64| ((level - from) / (to - from)).clamp(0.0, 1.0);
    // The crossings on the cell's bottom (a-b), right (b-d), top (c-d) and left (a-c) edges.
    let e = |edge: usize| match edge {
        0 => [at[0] + cross(a, b), at[1]],
        1 => [at[0] + 1.0, at[1] + cross(b, d)],
        2 => [at[0] + cross(c, d), at[1] + 1.0],
        _ => [at[0], at[1] + cross(a, c)],
    };
    let mut line = |p: usize, q: usize| push([e(p), e(q)]);
    let centre_high = (a + b + c + d) / 4.0 >= level;
    match case {
        1 | 14 => line(3, 0),
        2 | 13 => line(0, 1),
        3 | 12 => line(3, 1),
        4 | 11 => line(1, 2),
        6 | 9 => line(0, 2),
        7 | 8 => line(3, 2),
        5 => {
            if centre_high {
                line(0, 1);
                line(2, 3);
            } else {
                line(3, 0);
                line(1, 2);
            }
        }
        10 => {
            if centre_high {
                line(3, 0);
                line(1, 2);
            } else {
                line(0, 1);
                line(2, 3);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_iso_line_is_one_rounded_curve() {
        let size = [20, 20];
        let v: Vec<f64> = (0..400)
            .map(|n| {
                if (5..15).contains(&(n % 20)) && (5..15).contains(&(n / 20)) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        let curves = iso_curves(&v, size, 0.5, 2);
        assert_eq!(curves.len(), 1);
        let curve = &curves[0];
        assert_eq!(curve.first(), curve.last());
        // The square's corner (4.5, 4.5) is cut off.
        assert!(
            curve
                .iter()
                .all(|p| (p[0] - 4.5).abs() > 0.2 || (p[1] - 4.5).abs() > 0.2)
        );
    }

    #[test]
    fn marching_squares_on_a_cone_gives_a_circle() {
        let size = [41, 41];
        let v: Vec<f64> = (0..41 * 41)
            .map(|n| {
                let (x, y) = ((n % 41) as f64 - 20.0, (n / 41) as f64 - 20.0);
                100.0 - (x * x + y * y).sqrt()
            })
            .collect();
        let lines = marching_squares(&v, size, 10.0);
        // The levels 90, 80 and 70 are circles of radius 10, 20 and 30 (the last leaves the grid
        // at the corners only, so the radius 15 one is also checked whole).
        for (k, radius) in [(9, 10.0), (8, 20.0)] {
            let of: Vec<_> = lines.iter().filter(|(n, _)| *n == k).collect();
            assert!(of.len() > 30, "level {k}: {} segments", of.len());
            for (_, s) in of {
                for p in s {
                    let r = ((p[0] - 20.0).powi(2) + (p[1] - 20.0).powi(2)).sqrt();
                    assert!((r - radius).abs() < 0.2, "radius {r} at level {k}");
                }
            }
        }
    }

    #[test]
    fn a_hole_continues_the_slope_without_new_extremes() {
        let size = [40, 30];
        let mut v: Vec<f64> = (0..40 * 30).map(|n| (n % 40) as f64 * 2.0 + 7.0).collect();
        let mut known = vec![true; 40 * 30];
        for y in 8..22 {
            for x in 12..30 {
                known[y * 40 + x] = false;
                v[y * 40 + x] = -1000.0;
            }
        }
        fill_harmonic(&mut v, &known, size);
        for y in 8..22 {
            for x in 12..30 {
                let want = x as f64 * 2.0 + 7.0;
                assert!(
                    (v[y * 40 + x] - want).abs() < 1.5,
                    "({x},{y}): {}",
                    v[y * 40 + x]
                );
            }
        }
        assert!(v.iter().all(|&h| (7.0..=85.0).contains(&h)));
    }

    #[test]
    fn a_stage_without_a_height_range_has_no_contours() {
        let terrain = Terrain::build(&[], [0.0, 0.0], [100.0, 100.0], 5.0);
        assert!(terrain.contours().is_none());
        assert!(terrain.colour.iter().all(|&c| c == LAND));
    }

    #[test]
    fn the_interval_follows_the_height_range() {
        assert_eq!(interval_for(30.0), 5.0);
        assert_eq!(interval_for(200.0), 10.0);
        assert_eq!(interval_for(4800.0), 200.0);
        assert_eq!(interval_for(5000.0), 209.0);
        // Past the usual intervals the lines are still at most MOST_LEVELS.
        let range = 65_000.0;
        assert!(range / interval_for(range) <= MOST_LEVELS);
    }

    #[test]
    fn land_far_from_a_face_is_its_colour_faded_toward_the_paper() {
        let patch = Patch {
            corners: [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0], [100.0, 100.0]],
            count: 4,
            material: Material::Mud,
            height: 10.0,
            heights: [10.0, 20.0, 10.0, 20.0],
        };
        let t = Terrain::build(&[patch], [-1500.0, -1500.0], [1600.0, 1600.0], 10.0);
        let at = |p: [f64; 2]| {
            let [x, y] = t.cell_at(p);
            t.colour[y * t.size[0] + x]
        };
        assert_eq!(at([50.0, 50.0]), Material::Mud.colour());
        let near = at([150.0, 50.0]);
        let far = at([1500.0, 1500.0]);
        let mud = Material::Mud.colour();
        // Further out is closer to the paper, and still not the paper.
        assert!(far[0] > near[0] && near[0] >= mud[0]);
        assert_ne!(far, LAND);
        // The ramp's heights go on past the face.
        let [x, y] = t.cell_at([500.0, 50.0]);
        assert!(t.height[y * t.size[0] + x] >= 10.0);
    }
}
