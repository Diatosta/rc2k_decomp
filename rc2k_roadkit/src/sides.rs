//! How the sides of a stage's road look, measured, and the rules that make a generated road's sides
//! look the same: the land beside the ground is lumpy (its faces' heights differ by more than a
//! smooth ripple gives) and lit by its shape, the wall's distance and height wander along the
//! road, and its top is ragged from one face to the next.
//!
//! Everything here is a number taken from the stage's faces (`measure_*`) or a rule that turns
//! those numbers and a seed into the road's own (`Waves`, `normal`, `LandLight::draw`).

use super::maths;
use super::roadside::{Rng, mix};
use crate::cheap::Map as HashMap;
use std::collections::BTreeMap;

/// How many neighbours a vertex of the land's mesh has inside it (the four edges and the four
/// diagonals of the quads round it): the share of independent noise in its height that the mean of
/// its neighbours' heights keeps is one eighth of the noise's variance.
const NEIGHBOURS: f64 = 8.0;
/// The fewest vertices a land vertex must border to lie inside the land, and how far the middle of
/// those may be from it (the share of their mean distance): on the land's edge the neighbours
/// are all on one side, and their mean height is the land's slope, not its lumps.
const INSIDE_NEIGHBOURS: usize = 5;
const INSIDE_OFF_CENTRE: f64 = 0.35;
/// The fewest vertices the land's look is taken from.
const LAND_LEAST: usize = 60;
/// The fewest vertices the land's light is taken from, and the bins of its curvature.
const LIGHT_LEAST: usize = 200;
pub const LIGHT_BINS: usize = 5;
/// The fewest corners at the foot of the stage's walls the foot's light is taken from.
const FOOT_LEAST: usize = 40;
/// The places of a bin's light distribution that are kept (the least, the greatest and nine
/// between).
pub const LIGHT_PLACES: usize = 11;
/// The share of a bin's vertices, the darkest first, that the road's land takes no light from.
/// The dark of a stage's land is its shade (under its trees and walls, or the whole stage's dusk):
/// a road's open land with no tree over it is lit like the stage's open land, and a road that
/// meets a dark stage would otherwise darken its grass for a kilometre with nothing to shade it.
pub const LIGHT_SHADED: f64 = 0.5;
/// The factor from the median absolute deviation to the standard deviation of a normal spread.
const MAD_TO_SD: f64 = 1.4826;
/// The fewest stretches of wall the wander is taken from.
const WALL_LEAST: usize = 40;
/// The metres of route a stretch of wall (a face's length) takes.
pub const STRETCH: f64 = 8.0;
/// The distances, in stretches, at which the wall's likeness to itself is looked at.
const LAGS: [i64; 7] = [1, 2, 4, 8, 16, 32, 64];
/// The shortest and longest length, in metres, a wall's wander keeps its likeness over.
const SCALE_LEAST: f64 = 16.0;
const SCALE_MOST: f64 = 512.0;
/// A spread is cut at this many of its own standard deviations before the likeness is told.
const CUT_AT: f64 = 3.0;

/// The median absolute deviation of a list, as a standard deviation.
fn spread(values: &[f64]) -> f64 {
    let Some(middle) = median(values) else {
        return 0.0;
    };
    let away: Vec<f64> = values.iter().map(|v| (v - middle).abs()).collect();
    median(&away).unwrap_or(0.0) * MAD_TO_SD
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    Some(sorted[sorted.len() / 2])
}

/// How the land's mesh is lit by its shape: the light a vertex of the land has depends on how far
/// it stands over its neighbours (its curvature: the crests, the hollows, the flat), with the
/// spread of the stage's own open places (its shaded ones, `LIGHT_SHADED`, are left out).
#[derive(Clone, Debug, PartialEq)]
pub struct LandLight {
    /// The curvatures (metres) that divide the stage's land vertices into five equal shares.
    edges: [f64; LIGHT_BINS - 1],
    /// For each share, the light at the places of the open part of its distribution, least first.
    places: [[u8; LIGHT_PLACES]; LIGHT_BINS],
}

impl LandLight {
    /// A light that is `light` at every curvature and every place of the distribution.
    #[cfg(any(test, feature = "test-support"))]
    pub fn even(light: u8) -> Self {
        LandLight {
            edges: [0.0; LIGHT_BINS - 1],
            places: [[light; LIGHT_PLACES]; LIGHT_BINS],
        }
    }

    /// The light of a vertex of this curvature at `unit` (0 up to 1) of the way through the
    /// distribution of the stage's vertices of that curvature.
    pub fn draw(&self, curvature: f64, unit: f64) -> u8 {
        let bin = self.edges.iter().filter(|&&e| curvature >= e).count();
        let at = unit.clamp(0.0, 1.0) * (LIGHT_PLACES - 1) as f64;
        let low = (at.floor() as usize).min(LIGHT_PLACES - 2);
        let (a, b) = (
            f64::from(self.places[bin][low]),
            f64::from(self.places[bin][low + 1]),
        );
        (a + (b - a) * (at - low as f64)).round().clamp(0.0, 255.0) as u8
    }
}

/// The light of the land's vertices at the foot of the stage's walls and fences, where the stage's
/// baked shade lies: most of them dark, the rest as open land.
#[derive(Clone, Debug, PartialEq)]
pub struct FootShade {
    /// The light at the places of the distribution, least first.
    places: [u8; LIGHT_PLACES],
}

impl FootShade {
    /// The light of a wall's foot at `unit` (0 up to 1) of the way through the stage's.
    pub fn draw(&self, unit: f64) -> u8 {
        let at = unit.clamp(0.0, 1.0) * (LIGHT_PLACES - 1) as f64;
        let low = (at.floor() as usize).min(LIGHT_PLACES - 2);
        let (a, b) = (f64::from(self.places[low]), f64::from(self.places[low + 1]));
        (a + (b - a) * (at - low as f64)).round().clamp(0.0, 255.0) as u8
    }
}

/// The distribution of `lights`, the light at each corner of the stage's land that is the foot of a
/// wall; none where there are too few.
pub fn measure_foot(lights: &[u8]) -> Option<FootShade> {
    if lights.len() < FOOT_LEAST {
        return None;
    }
    let mut sorted = lights.to_vec();
    sorted.sort_unstable();
    let last = sorted.len() - 1;
    Some(FootShade {
        places: std::array::from_fn(|place| sorted[last * place / (LIGHT_PLACES - 1)]),
    })
}

/// What the stage's land looks like beside its ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandLook {
    /// How much the height of a vertex of the land differs by itself from what its neighbours
    /// have (the standard deviation, metres); none where too little land was seen.
    pub roughness: Option<f64>,
    pub light: Option<LandLight>,
    /// The light at the foot of its walls on each side (the left's first); none where a side has
    /// too few walls to tell.
    pub foot: [Option<FootShade>; 2],
}

/// One land face: its four points (the numbers in the course's point list) and the light at its
/// four corners.
pub type LandFace = ([usize; 4], [u8; 4]);

/// The roughness and the light of the land of `faces`, over the course's points (`point` gives a
/// point's place in metres: x, height, z): from the vertices inside the land.
pub fn measure_land(faces: &[LandFace], point: impl Fn(usize) -> [f64; 3]) -> LandLook {
    struct Vertex {
        neighbours: Vec<usize>,
        light: u8,
    }
    let mut vertices: HashMap<usize, Vertex> = HashMap::default();
    for (points, lights) in faces {
        for k in 0..4 {
            let v = vertices.entry(points[k]).or_insert_with(|| Vertex {
                neighbours: Vec::new(),
                light: lights[k],
            });
            for j in (0..4).filter(|&j| j != k && points[j] != points[k]) {
                v.neighbours.push(points[j]);
            }
        }
    }
    let mut curvatures = Vec::new();
    for (&index, v) in &mut vertices {
        v.neighbours.sort_unstable();
        v.neighbours.dedup();
        if v.neighbours.len() < INSIDE_NEIGHBOURS {
            continue;
        }
        let me = point(index);
        let around: Vec<[f64; 3]> = v.neighbours.iter().map(|&n| point(n)).collect();
        let count = around.len() as f64;
        let mean = |k: usize| around.iter().map(|p| p[k]).sum::<f64>() / count;
        let (cx, cz) = (mean(0) - me[0], mean(2) - me[2]);
        let reach = around
            .iter()
            .map(|p| ((p[0] - me[0]).powi(2) + (p[2] - me[2]).powi(2)).sqrt())
            .sum::<f64>()
            / count;
        if (cx * cx + cz * cz).sqrt() > INSIDE_OFF_CENTRE * reach {
            continue;
        }
        curvatures.push((me[1] - mean(1), v.light));
    }
    if curvatures.len() < LAND_LEAST {
        return LandLook::default();
    }
    let all: Vec<f64> = curvatures.iter().map(|c| c.0).collect();
    // Independent noise of standard deviation s leaves a curvature of s * sqrt(1 + 1/8).
    let roughness = spread(&all) / (1.0 + 1.0 / NEIGHBOURS).sqrt();
    let light = (curvatures.len() >= LIGHT_LEAST).then(|| {
        let mut sorted = curvatures.clone();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let n = sorted.len();
        let edges = std::array::from_fn(|k| sorted[n * (k + 1) / LIGHT_BINS].0);
        let places = std::array::from_fn(|bin| {
            let mut lights: Vec<u8> = sorted[n * bin / LIGHT_BINS..n * (bin + 1) / LIGHT_BINS]
                .iter()
                .map(|c| c.1)
                .collect();
            lights.sort_unstable();
            let last = lights.len() - 1;
            let first = (last as f64 * LIGHT_SHADED).round() as usize;
            std::array::from_fn(|place| lights[first + (last - first) * place / (LIGHT_PLACES - 1)])
        });
        LandLight { edges, places }
    });
    LandLook {
        roughness: Some(roughness),
        light,
        foot: [None, None],
    }
}

/// A stretch of wall beside a route: one side's stack of faces over `STRETCH` metres.
#[derive(Clone, Copy, Debug)]
pub struct WallSlice {
    pub stretch: i64,
    pub left: bool,
    /// Its metres from the route (the nearest face's).
    pub distance: f64,
    /// Its height from foot to top.
    pub height: f64,
    /// The highest point of any face of the wall in the stretch, over the route.
    pub top: f64,
}

/// How far a measure goes below and above its middle (metres), at the places a normal spread of
/// one standard deviation has: the stages' walls are nearer than their middle by less than they
/// are farther.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spread {
    pub down: f64,
    pub up: f64,
}

/// The shares of a list below which a normal spread has its values one standard deviation below
/// and above the middle.
const ONE_SD: (usize, usize) = (16, 84);

impl Spread {
    pub const NONE: Spread = Spread { down: 0.0, up: 0.0 };

    fn measure(values: &[f64]) -> Spread {
        if values.is_empty() {
            return Spread::NONE;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let at = |percent: usize| sorted[(sorted.len() * percent / 100).min(sorted.len() - 1)];
        let middle = at(50);
        Spread {
            down: middle - at(ONE_SD.0),
            up: at(ONE_SD.1) - middle,
        }
    }

    /// The distance from the middle of a draw of `unit` standard deviations (negative below).
    pub fn of(self, unit: f64) -> f64 {
        unit * if unit < 0.0 { self.down } else { self.up }
    }

    /// The spread between two, `t` of the way from the first.
    pub fn between(a: Spread, b: Spread, t: f64) -> Spread {
        Spread {
            down: a.down + (b.down - a.down) * t,
            up: a.up + (b.up - a.up) * t,
        }
    }

    /// The greater of the two sides.
    pub fn most(self) -> f64 {
        self.down.max(self.up)
    }
}

/// How a stage's wall wanders along its route.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wander {
    /// How far the wall's distance and its height vary, and the length (metres) over which each
    /// keeps half its likeness.
    pub distance: Spread,
    pub distance_scale: f64,
    pub height: Spread,
    pub height_scale: f64,
    /// How far the highest point of the wall differs from one stretch to the next by itself
    /// (the standard deviation of a stretch's own part, metres): the ragged crown.
    pub jitter: f64,
}

impl Wander {
    /// A wall that does not wander: it is as the road's rules have it.
    pub const NONE: Wander = Wander {
        distance: Spread::NONE,
        distance_scale: SCALE_LEAST,
        height: Spread::NONE,
        height_scale: SCALE_LEAST,
        jitter: 0.0,
    };

    /// The wander of a wall from its stretches: none where too few were seen.
    pub fn measure(slices: &[WallSlice]) -> Option<Wander> {
        if slices.len() < WALL_LEAST {
            return None;
        }
        let mut by_side: BTreeMap<bool, Vec<&WallSlice>> = BTreeMap::new();
        for s in slices {
            by_side.entry(s.left).or_default().push(s);
        }
        let all = |f: fn(&WallSlice) -> f64| -> Vec<f64> { slices.iter().map(f).collect() };
        let mut steps = Vec::new();
        for side in by_side.values_mut() {
            side.sort_by_key(|s| s.stretch);
            steps.extend(
                side.windows(2)
                    .filter(|w| w[1].stretch == w[0].stretch + 1)
                    .map(|w| w[1].top - w[0].top),
            );
        }
        let series = |f: fn(&WallSlice) -> f64| -> Vec<BTreeMap<i64, f64>> {
            by_side
                .values()
                .map(|side| side.iter().map(|s| (s.stretch, f(s))).collect())
                .collect()
        };
        let (distances, heights) = (all(|s| s.distance), all(|s| s.height));
        let (distance, height) = (Spread::measure(&distances), Spread::measure(&heights));
        Some(Wander {
            distance,
            distance_scale: scale_of(&series(|s| s.distance), distance.most()),
            height,
            height_scale: scale_of(&series(|s| s.height), height.most()),
            // Two neighbours' independent parts differ by the square root of two of one's own.
            jitter: spread(&steps) / std::f64::consts::SQRT_2,
        })
    }
}

/// The length, in metres, over which a wall's series (stretch to value, one per side) stays half
/// like itself: where the likeness between the stretches that far apart falls under a half.
fn scale_of(sides: &[BTreeMap<i64, f64>], spread: f64) -> f64 {
    if spread <= 1e-9 {
        return SCALE_LEAST;
    }
    let all: Vec<f64> = sides.iter().flat_map(|s| s.values().copied()).collect();
    let middle = median(&all).unwrap_or(0.0);
    let cut = |v: f64| (v - middle).clamp(-CUT_AT * spread, CUT_AT * spread);
    let mut before = (0.0, 1.0);
    for lag in LAGS {
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for side in sides {
            for (&k, &v) in side {
                if let Some(&w) = side.get(&(k + lag)) {
                    let (a, b) = (cut(v), cut(w));
                    ab += a * b;
                    aa += a * a;
                    bb += b * b;
                }
            }
        }
        let likeness = if aa * bb > 1e-12 {
            ab / (aa * bb).sqrt()
        } else {
            1.0
        };
        let at = lag as f64 * STRETCH;
        if likeness < 0.5 {
            let share = (before.1 - 0.5) / (before.1 - likeness).max(1e-9);
            return (before.0 + (at - before.0) * share).clamp(SCALE_LEAST, SCALE_MOST);
        }
        before = (at, likeness);
    }
    SCALE_MOST
}

/// The waves of a smooth wander along a road: three of fixed lengths and seeded phases, summing
/// to a standard deviation of one.
#[derive(Clone, Copy, Debug)]
pub struct Waves {
    waves: [(f64, f64, f64); 3],
    sd: f64,
}

/// The lengths of the three waves, as multiples of the longest, and their weights.
const WAVE_SHAPE: [(f64, f64); 3] = [(1.0, 1.0), (0.55, 0.7), (0.3, 0.45)];

impl Waves {
    /// The waves for a wander that keeps half its likeness over `scale` metres: the three lengths
    /// are scaled together until the waves' own likeness to themselves falls to a half there.
    pub fn new(seed: u64, scale: f64) -> Self {
        let weights: f64 = WAVE_SHAPE.iter().map(|w| w.1 * w.1).sum();
        // The likeness of the waves at `d` metres, for the longest wave one metre long.
        let likeness = |d: f64| {
            WAVE_SHAPE
                .iter()
                .map(|&(share, weight)| {
                    weight * weight * maths::cos(std::f64::consts::TAU * d / share)
                })
                .sum::<f64>()
                / weights
        };
        let mut half = 0.0;
        while likeness(half) > 0.5 && half < 1.0 {
            half += 0.0005;
        }
        let longest = scale / half.max(0.0005);
        let mut rng = Rng::new(seed);
        let waves = WAVE_SHAPE.map(|(share, weight)| {
            (
                std::f64::consts::TAU / (longest * share),
                rng.unit() * std::f64::consts::TAU,
                weight,
            )
        });
        let sd = (weights / 2.0).sqrt();
        Self { waves, sd }
    }

    /// The wander `along` metres from the road's start: about one either way.
    pub fn at(&self, along: f64) -> f64 {
        self.waves
            .iter()
            .map(|&(k, phase, weight)| weight * maths::sin(k * along + phase))
            .sum::<f64>()
            / self.sd
    }
}

/// The metres from the ground's edge at which the land's hills are measured.
pub const HILL_OFFSETS: [f64; 5] = [4.0, 10.0, 18.0, 28.0, 40.0];
/// The samples either side of a place (one per `STRETCH`) whose mean is the land's trend there:
/// what is left is the hills (2-5 m tall, 50-200 m long), not the slope of the route.
const HILL_HALF_WINDOW: usize = 25;
/// The fewest samples of that window that must have land for a place's residual to count, and the
/// fewest residuals a spread is taken from.
const HILL_WINDOW_LEAST: usize = 30;
const HILL_LEAST: usize = 40;
/// The length, in metres, over which the road's hills keep half their likeness to themselves.
pub const HILL_SCALE: f64 = 100.0;
/// The share of a hill wave's spread that the trend taken off leaves (measured on waves of
/// `HILL_SCALE`, see the tests): the spread to make is the spread measured over this.
const HILL_KEEP: f64 = 0.62;
/// The most the hills' spread is, metres (the standard deviation).
pub const HILL_MOST: f64 = 3.0;

/// How tall the hills of the land beside the road are, by how far from the ground's edge: the
/// standard deviation of the land's height about its trend along the route.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hills {
    /// (metres from the ground's edge, the spread there), nearest first.
    spreads: Vec<(f64, f64)>,
}

impl Hills {
    /// The hills of the land from its heights above the road, at each of `offsets`, one series
    /// per side of the road, a sample every `STRETCH` metres along it (`None` where there is no
    /// land): the spread of each sample about the mean of those around it. Stops at the first
    /// offset that too little land is seen at.
    pub fn measure(series: &[(f64, Vec<Vec<Option<f64>>>)]) -> Self {
        let mut spreads = Vec::new();
        for (offset, sides) in series {
            let mut residuals = Vec::new();
            for side in sides {
                for (k, height) in side.iter().enumerate() {
                    let Some(height) = height else { continue };
                    let around: Vec<f64> = side[k.saturating_sub(HILL_HALF_WINDOW)
                        ..(k + HILL_HALF_WINDOW + 1).min(side.len())]
                        .iter()
                        .flatten()
                        .copied()
                        .collect();
                    if around.len() >= HILL_WINDOW_LEAST {
                        residuals.push(height - around.iter().sum::<f64>() / around.len() as f64);
                    }
                }
            }
            if residuals.len() < HILL_LEAST {
                break;
            }
            let mean = residuals.iter().sum::<f64>() / residuals.len() as f64;
            let sd = (residuals
                .iter()
                .map(|r| (r - mean) * (r - mean))
                .sum::<f64>()
                / residuals.len() as f64)
                .sqrt();
            spreads.push((*offset, sd));
        }
        Self { spreads }
    }

    /// The hills left to make once the road's own ripple and lumps are there: at each offset
    /// the spread measured less `has(offset)` (the spread those already give), in quadrature, and
    /// scaled to what the trend taken off leaves of a hill wave.
    pub fn beyond(&self, has: impl Fn(f64) -> f64) -> Self {
        Self {
            spreads: self
                .spreads
                .iter()
                .map(|&(offset, sd)| {
                    let rest = (sd * sd - has(offset).powi(2)).max(0.0).sqrt();
                    (offset, (rest / HILL_KEEP).min(HILL_MOST))
                })
                .collect(),
        }
    }

    /// The spread `offset` metres from the ground's edge: none at the edge, rising evenly to the
    /// first place measured, between the places, and held beyond the last.
    pub fn at(&self, offset: f64) -> f64 {
        let mut before = (0.0, 0.0);
        for &(o, sd) in &self.spreads {
            if offset <= o {
                return before.1 + (sd - before.1) * (offset - before.0).max(0.0) / (o - before.0);
            }
            before = (o, sd);
        }
        before.1
    }
}

/// A number from a normal spread (a standard deviation of one, cut at three) for the places the
/// seed parts name: the sum of four draws.
pub fn normal(seed: &[u64]) -> f64 {
    let mut rng = Rng::new(mix(seed));
    let sum: f64 = (0..4).map(|_| rng.unit()).sum();
    // Four draws from 0 to 1 sum to a variance of one third.
    ((sum - 2.0) * 3.0f64.sqrt()).clamp(-CUT_AT, CUT_AT)
}

/// A number from 0 up to 1 for the places the seed parts name.
pub fn unit(seed: &[u64]) -> f64 {
    Rng::new(mix(seed)).unit()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The place of a grid's point: eight metres between neighbours.
    fn place(heights: &[f64]) -> impl Fn(usize) -> [f64; 3] + '_ {
        let side = (heights.len() as f64).sqrt() as usize;
        move |p| [8.0 * (p % side) as f64, heights[p], 8.0 * (p / side) as f64]
    }

    /// A grid of `n` by `n` quads whose points' heights are `height(x, z)`.
    fn grid(
        n: usize,
        height: impl Fn(usize, usize) -> f64,
        light: impl Fn(usize, usize) -> u8,
    ) -> (Vec<LandFace>, Vec<f64>) {
        let at = |x: usize, z: usize| z * (n + 1) + x;
        let mut heights = vec![0.0; (n + 1) * (n + 1)];
        for z in 0..=n {
            for x in 0..=n {
                heights[at(x, z)] = height(x, z);
            }
        }
        let mut faces = Vec::new();
        for z in 0..n {
            for x in 0..n {
                let p = [at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)];
                let l = [
                    light(x, z),
                    light(x + 1, z),
                    light(x, z + 1),
                    light(x + 1, z + 1),
                ];
                faces.push((p, l));
            }
        }
        (faces, heights)
    }

    #[test]
    fn a_smooth_slope_has_no_roughness_and_noise_has_its_own() {
        let (faces, heights) = grid(20, |x, z| 0.1 * x as f64 + 0.05 * z as f64, |_, _| 200);
        let look = measure_land(&faces, place(&heights));
        assert!(look.roughness.unwrap() < 1e-6);
        // Independent noise of 0.5 m is found again, near.
        let (faces, heights) = grid(
            40,
            |x, z| 0.5 * normal(&[1, x as u64, z as u64]),
            |_, _| 200,
        );
        let look = measure_land(&faces, place(&heights));
        let found = look.roughness.unwrap();
        assert!((found - 0.5).abs() < 0.08, "{found}");
    }

    #[test]
    fn the_foot_of_the_walls_is_measured_from_enough_corners_and_drawn_across_its_range() {
        assert_eq!(measure_foot(&[10; FOOT_LEAST - 1]), None);
        // A foot that is dark for seven in ten of its corners and open for the rest.
        let lights: Vec<u8> = (0..100).map(|k| if k < 70 { 40 } else { 250 }).collect();
        let foot = measure_foot(&lights).unwrap();
        assert_eq!(foot.draw(0.0), 40);
        assert_eq!(foot.draw(0.5), 40);
        assert_eq!(foot.draw(1.0), 250);
        assert!(foot.draw(0.2) <= foot.draw(0.8));
    }

    #[test]
    fn land_too_small_to_measure_gives_nothing() {
        let (faces, heights) = grid(4, |x, z| (x * z) as f64, |_, _| 100);
        assert_eq!(measure_land(&faces, place(&heights)), LandLook::default());
    }

    #[test]
    fn the_light_follows_the_curvature_of_the_stages_land() {
        // Crests (a point over its neighbours) dark, hollows bright: the road's draws do the same.
        let bump = |x: usize, z: usize| ((x * 7 + z * 13) % 5) as f64 * 0.4;
        let (faces, heights) = grid(40, bump, |x, z| (255 - 40 * ((x * 7 + z * 13) % 5)) as u8);
        let look = measure_land(&faces, place(&heights));
        let light = look.light.unwrap();
        let crest = light.draw(2.0, 0.5);
        let hollow = light.draw(-2.0, 0.5);
        assert!(hollow > crest, "{hollow} {crest}");
        assert!(light.draw(0.0, 0.0) <= light.draw(0.0, 1.0));
    }

    #[test]
    fn the_stages_shade_is_left_out_of_the_land_light() {
        // Half of a stage's flat land lit 255 and half under shade at 40: the road's land takes
        // the open light at every place of the distribution, not the shade.
        let (faces, heights) = grid(
            40,
            |_, _| 0.0,
            |x, z| if (x + z) % 2 == 0 { 255 } else { 40 },
        );
        let light = measure_land(&faces, place(&heights)).light.unwrap();
        for unit in [0.0, 0.3, 0.7, 1.0] {
            assert_eq!(light.draw(0.0, unit), 255, "{unit}");
        }
        // A darker open land still has its own spread, with the shade below it left out.
        let (faces, heights) = grid(40, |_, _| 0.0, |x, z| (60 + 10 * ((x + 3 * z) % 20)) as u8);
        let light = measure_land(&faces, place(&heights)).light.unwrap();
        assert!(light.draw(0.0, 0.0) >= 150, "{}", light.draw(0.0, 0.0));
        assert!(light.draw(0.0, 0.0) < light.draw(0.0, 1.0));
    }

    fn slices(distance: impl Fn(i64) -> f64, height: impl Fn(i64) -> f64) -> Vec<WallSlice> {
        (0..200)
            .map(|k| WallSlice {
                stretch: k,
                left: true,
                distance: distance(k),
                height: height(k),
                top: height(k) + 1.0,
            })
            .collect()
    }

    #[test]
    fn a_wall_that_stays_put_does_not_wander() {
        let wander = Wander::measure(&slices(|_| 12.0, |_| 8.0)).unwrap();
        assert!(wander.distance.most() < 1e-9 && wander.height.most() < 1e-9);
        assert!(wander.jitter < 1e-9);
        assert!(Wander::measure(&slices(|_| 12.0, |_| 8.0)[..10]).is_none());
    }

    #[test]
    fn a_slow_wander_is_measured_with_its_length() {
        let slow =
            |k: i64| 10.0 + 4.0 * maths::sin(k as f64 * STRETCH * std::f64::consts::TAU / 600.0);
        let wander = Wander::measure(&slices(slow, |_| 8.0)).unwrap();
        // A sine of 4 m is about 2.8 m from its middle at the places a normal spread has its
        // standard deviation (a few tenths more or less on a run that is not whole periods); it
        // is half like itself a sixth of 600 m on.
        assert!(
            (2.3..4.2).contains(&wander.distance.up),
            "{:?}",
            wander.distance
        );
        assert!(
            (2.3..4.2).contains(&wander.distance.down),
            "{:?}",
            wander.distance
        );
        assert!(
            (wander.distance_scale - 100.0).abs() < 30.0,
            "{}",
            wander.distance_scale
        );
        assert!(wander.jitter < 0.1, "{}", wander.jitter);
    }

    #[test]
    fn a_ragged_top_is_measured_as_jitter() {
        let mut s = slices(|_| 10.0, |_| 8.0);
        for slice in &mut s {
            slice.top += 0.8 * normal(&[9, slice.stretch as u64]);
        }
        let wander = Wander::measure(&s).unwrap();
        assert!((wander.jitter - 0.8).abs() < 0.2, "{}", wander.jitter);
    }

    #[test]
    fn waves_have_a_spread_of_one_and_repeat() {
        let waves = Waves::new(5, 100.0);
        let values: Vec<f64> = (0..4000).map(|k| waves.at(k as f64 * 3.0)).collect();
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let sd =
            (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt();
        assert!((sd - 1.0).abs() < 0.25, "{sd}");
        assert_eq!(waves.at(123.0), Waves::new(5, 100.0).at(123.0));
        assert_ne!(waves.at(123.0), Waves::new(6, 100.0).at(123.0));
    }

    #[test]
    fn waves_are_half_like_themselves_over_the_scale_asked() {
        for scale in [30.0, 80.0, 250.0] {
            let waves = Waves::new(11, scale);
            let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
            for k in 0..20000 {
                let x = k as f64 * 2.5;
                let (a, b) = (waves.at(x), waves.at(x + scale));
                ab += a * b;
                aa += a * a;
                bb += b * b;
            }
            let likeness = ab / (aa * bb).sqrt();
            assert!((likeness - 0.5).abs() < 0.1, "{scale}: {likeness}");
        }
    }

    #[test]
    fn normal_draws_have_a_spread_of_one_and_are_cut() {
        let values: Vec<f64> = (0..5000).map(|k| normal(&[3, k])).collect();
        let sd = (values.iter().map(|v| v * v).sum::<f64>() / values.len() as f64).sqrt();
        assert!((sd - 1.0).abs() < 0.05, "{sd}");
        assert!(values.iter().all(|v| v.abs() <= CUT_AT));
        assert_eq!(normal(&[3, 4]), normal(&[3, 4]));
    }

    /// A series along a road, a sample every `STRETCH` metres, of hills `tall` metres deep.
    fn hill_series(seed: u64, tall: f64, samples: usize) -> Vec<Option<f64>> {
        let waves = Waves::new(seed, HILL_SCALE);
        (0..samples)
            .map(|k| Some(tall * waves.at(k as f64 * STRETCH)))
            .collect()
    }

    #[test]
    fn hills_made_to_a_spread_measure_as_that_spread() {
        let mut found = Vec::new();
        for seed in 0..12 {
            let series = vec![(10.0, vec![hill_series(seed, 1.0, 1000)])];
            found.push(Hills::measure(&series).at(10.0));
        }
        let mean = found.iter().sum::<f64>() / found.len() as f64;
        assert!((mean - HILL_KEEP).abs() < 0.05, "{mean} {found:?}");
    }

    #[test]
    fn hills_left_to_make_leave_out_what_the_road_has() {
        let series = vec![
            (
                4.0,
                vec![hill_series(1, 0.5, 400), hill_series(2, 0.5, 400)],
            ),
            (
                10.0,
                vec![hill_series(3, 2.0, 400), hill_series(4, 2.0, 400)],
            ),
        ];
        let measured = Hills::measure(&series);
        let none = measured.beyond(|_| 10.0);
        assert_eq!(none.at(4.0), 0.0);
        assert_eq!(none.at(10.0), 0.0);
        let rest = measured.beyond(|_| 0.0);
        let half = measured.beyond(|_| measured.at(10.0));
        assert!((rest.at(10.0) - 2.0).abs() < 0.1, "{}", rest.at(10.0));
        assert!(half.at(4.0) <= rest.at(4.0));
        assert!(half.at(10.0) < 1e-9);
    }

    #[test]
    fn hills_grow_from_nothing_at_the_edge_and_hold_beyond_the_last_place() {
        let hills = Hills {
            spreads: vec![(4.0, 0.4), (10.0, 1.0)],
        };
        assert_eq!(hills.at(0.0), 0.0);
        assert!((hills.at(2.0) - 0.2).abs() < 1e-12);
        assert!((hills.at(7.0) - 0.7).abs() < 1e-12);
        assert_eq!(hills.at(30.0), 1.0);
        assert_eq!(Hills::default().at(5.0), 0.0);
    }

    #[test]
    fn hills_are_not_measured_where_there_is_too_little_land() {
        let sparse: Vec<Option<f64>> = (0..300).map(|k| (k % 9 == 0).then_some(k as f64)).collect();
        let series = vec![
            (4.0, vec![hill_series(1, 1.0, 400)]),
            (10.0, vec![sparse]),
            (18.0, vec![hill_series(1, 1.0, 400)]),
        ];
        let hills = Hills::measure(&series);
        assert!(hills.at(4.0) > 0.0);
        assert_eq!(hills.at(10.0), hills.at(4.0));
        assert_eq!(hills.spreads.len(), 1);
    }
}
