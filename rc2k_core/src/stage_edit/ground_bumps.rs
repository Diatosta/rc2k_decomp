//! Bumps in the ground: a noise of rises and dips laid over the ground's points within a mask, the
//! Sculpt tool's *Bumps* stroke.
//!
//! The noise (`Noise`) is gradient noise on a square lattice whose corners take their slope from a
//! hash of the seed and the corner's place, in up to four layers each half the size and half the
//! height of the one before. It is worked out with whole-number hashing and the four basic
//! operations of `f64` alone (no sines, no powers, no time), so the same settings give the same land
//! on every machine.
//!
//! Where the bumps go is a weight from 0 to 1 for each point (the mask): inside an outline (a box is
//! one of four corners), under the strokes of a brush, or in a band beside the roads at a distance
//! from their built edge (`Band`). Every mask eases to nothing at its border, so the bumps never
//! leave a step there; near the roads a further weight (`clear_weight`) brings them down to nothing
//! at the edge of what the roads lay.
//!
//! Which points may move (`movable`): the ground's, as the Sculpt tool's own rule has them, and in a
//! stage a road line made only those that the road line's own ground uses alone: the road, its
//! verges and sidewalks keep their points, and the ground beside them shares the points of their
//! edge, so it stays joined to them. Those are also the points an Apply of the road line carries over
//! to the ground it lays again (`sculpt::carry_heights`), so the bumps outlive it.

use super::image::{CourseImage, Point, PointUsers, UNIT, is_drawn};
use super::road_line::{RoadSide, TieRoad};
use super::sculpt::{self, Near};
use std::collections::{BTreeMap, HashMap};
use std::ops::RangeInclusive;

/// The heights of the bumps a player may give, in metres.
pub const HEIGHTS: RangeInclusive<f64> = 0.1..=30.0;
/// Their sizes (the side of a square of the noise's lattice), in metres.
pub const SIZES: RangeInclusive<f64> = 2.0..=500.0;
/// The layers of detail.
pub const DETAILS: RangeInclusive<u8> = 1..=4;
/// How far in from a mask's border the bumps take to come to their full height, in metres: never
/// nothing, so the border has no step.
pub const EDGES: RangeInclusive<f64> = 1.0..=200.0;
/// How far from the roads' built edge the bumps take to come to their full height, in metres (0:
/// only the points the roads share stay).
pub const CLEARS: RangeInclusive<f64> = 0.0..=100.0;
/// The distances from the roads' built edge a band may lie between, in metres.
pub const BAND: RangeInclusive<f64> = 0.0..=500.0;

/// The side of a cell of the roads' and the seams' indexes, in metres.
const CELL: f64 = 16.0;
/// A point this near (in metres, on the plan) an edge of a face it is not a corner of lies on that
/// edge: where two pieces of ground meet without sharing their points.
pub const SEAM: f64 = 0.15;
/// A point lies on an edge between its ends when it is this share of the edge's length from both.
const SEAM_END: f64 = 0.02;
/// The slopes a lattice corner may take: eight directions of unit length.
const SLOPES: [[f64; 2]; 8] = [
    [1.0, 0.0],
    [-1.0, 0.0],
    [0.0, 1.0],
    [0.0, -1.0],
    [
        std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    ],
    [
        -std::f64::consts::FRAC_1_SQRT_2,
        std::f64::consts::FRAC_1_SQRT_2,
    ],
    [
        std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ],
    [
        -std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ],
];

/// Which way the bumps go from the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Rises and dips alike: rolling land.
    #[default]
    Rolling,
    /// Rises only, the ground between them as it was.
    Mounds,
    /// Dips only.
    Hollows,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Rolling, Shape::Mounds, Shape::Hollows];

    /// The name the editor shows.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Rolling => "Rolling (up and down)",
            Shape::Mounds => "Mounds (up only)",
            Shape::Hollows => "Hollows (down only)",
        }
    }

    /// The share of the height (-1 to 1) a noise of `n` (-1 to 1) gives: mounds and hollows keep
    /// the noise's one side, eased so the ground between them is met without a crease.
    fn of(self, n: f64) -> f64 {
        match self {
            Shape::Rolling => n,
            Shape::Mounds => ease(n.max(0.0)),
            Shape::Hollows => -ease((-n).max(0.0)),
        }
    }
}

/// The bumps' settings: how high, how big, how much detail, which seed, which way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// The most a place rises or falls, in metres.
    pub height: f64,
    /// The side of a square of the lattice, in metres: about the width of a bump.
    pub size: f64,
    /// Layers of smaller bumps over the first (1: only the first).
    pub detail: u8,
    pub seed: u32,
    pub shape: Shape,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            height: 2.0,
            size: 40.0,
            detail: 2,
            seed: 1,
            shape: Shape::Rolling,
        }
    }
}

impl Noise {
    /// The rise (metres, up positive) the bumps give the place `at` (x and z, metres) at their full
    /// height.
    pub fn rise(&self, at: [f64; 2]) -> f64 {
        if self.size.is_nan() || self.size <= 0.0 || self.height == 0.0 {
            return 0.0;
        }
        let layers = self.detail.clamp(*DETAILS.start(), *DETAILS.end());
        let (mut sum, mut total, mut scale, mut share) = (0.0, 0.0, 1.0 / self.size, 1.0);
        for layer in 0..u32::from(layers) {
            sum += share * gradient(self.seed, layer, at[0] * scale, at[1] * scale);
            total += share;
            scale *= 2.0;
            share *= 0.5;
        }
        self.height * self.shape.of(sum / total)
    }
}

/// The gradient noise of one layer at the lattice place (x, z): -1 to 1, nothing at the lattice's
/// corners, smooth (its slope too) everywhere.
fn gradient(seed: u32, layer: u32, x: f64, z: f64) -> f64 {
    let (fx, fz) = (x.floor(), z.floor());
    let (tx, tz) = (x - fx, z - fz);
    let (ix, iz) = (fx as i64, fz as i64);
    let corner = |cx: i64, cz: i64, dx: f64, dz: f64| {
        let slope = SLOPES[(hash(seed, layer, cx, cz) & 7) as usize];
        slope[0] * dx + slope[1] * dz
    };
    let n00 = corner(ix, iz, tx, tz);
    let n10 = corner(ix.wrapping_add(1), iz, tx - 1.0, tz);
    let n01 = corner(ix, iz.wrapping_add(1), tx, tz - 1.0);
    let n11 = corner(ix.wrapping_add(1), iz.wrapping_add(1), tx - 1.0, tz - 1.0);
    let (u, v) = (fade(tx), fade(tz));
    let near = n00 + (n10 - n00) * u;
    let far = n01 + (n11 - n01) * u;
    // Two unit slopes give at most half the square root of two: brought to 1.
    ((near + (far - near) * v) * std::f64::consts::SQRT_2).clamp(-1.0, 1.0)
}

/// The fifth-order ease of the noise (level and unbent at 0 and 1).
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// A lattice corner's hash (the SplitMix64 finaliser over the seed, the layer and the place).
fn hash(seed: u32, layer: u32, x: i64, z: i64) -> u64 {
    let mix = |mut h: u64| {
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    };
    let mut h = mix((u64::from(seed) << 32) ^ u64::from(layer) ^ 0x9E37_79B9_7F4A_7C15);
    h = mix(h ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    mix(h ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
}

/// The smooth ease from 0 to 1 over `u` from 0 to 1 (level at both ends); 0 below, 1 above.
pub fn ease(u: f64) -> f64 {
    let u = if u.is_nan() { 0.0 } else { u.clamp(0.0, 1.0) };
    u * u * (3.0 - 2.0 * u)
}

/// A closed outline on the plan (x and z, metres): a box or one drawn corner by corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    corners: Vec<[f64; 2]>,
}

impl Outline {
    /// The outline of `corners` (closed from the last back to the first); refused with the reason
    /// when it has fewer than three corners or encloses nothing.
    pub fn new(corners: Vec<[f64; 2]>) -> Result<Self, String> {
        if corners.len() < 3 {
            return Err("an outline needs three corners at least".to_owned());
        }
        let outline = Self { corners };
        if outline.area().abs() < 1.0 {
            return Err("the outline encloses no ground (less than 1 square metre)".to_owned());
        }
        Ok(outline)
    }

    /// The box with corners `a` and `b`, its sides along x and z.
    pub fn boxed(a: [f64; 2], b: [f64; 2]) -> Result<Self, String> {
        Self::new(vec![a, [b[0], a[1]], b, [a[0], b[1]]])
    }

    pub fn corners(&self) -> &[[f64; 2]] {
        &self.corners
    }

    /// The area it encloses, in square metres (positive or negative by the way it is drawn).
    fn area(&self) -> f64 {
        let n = self.corners.len();
        (0..n)
            .map(|k| {
                let (a, b) = (self.corners[k], self.corners[(k + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    }

    /// The least and the most x and z of its corners.
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        self.corners.iter().fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(lo, hi), c| {
                (
                    [lo[0].min(c[0]), lo[1].min(c[1])],
                    [hi[0].max(c[0]), hi[1].max(c[1])],
                )
            },
        )
    }

    /// Whether `at` lies inside (by the crossings of a ray along x).
    pub fn contains(&self, at: [f64; 2]) -> bool {
        let n = self.corners.len();
        let mut inside = false;
        for k in 0..n {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % n]);
            if (a[1] > at[1]) != (b[1] > at[1]) {
                let x = a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if at[0] < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// How far `at` lies from the outline's nearest side, in metres.
    pub fn distance_to_border(&self, at: [f64; 2]) -> f64 {
        let n = self.corners.len();
        (0..n)
            .map(|k| segment_distance(at, self.corners[k], self.corners[(k + 1) % n]))
            .fold(f64::INFINITY, f64::min)
    }

    /// The mask's weight at `at`: nothing outside and on the border, rising over `edge` metres
    /// inside to 1.
    pub fn weight(&self, at: [f64; 2], edge: f64) -> f64 {
        if !self.contains(at) {
            return 0.0;
        }
        ease(self.distance_to_border(at) / edge.max(*EDGES.start()))
    }
}

/// How far `at` lies from the segment from `a` to `b`, in metres.
fn segment_distance(at: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let (px, pz) = (at[0] - a[0], at[1] - a[1]);
    let length_squared = dx * dx + dz * dz;
    let t = if length_squared > 0.0 {
        ((px * dx + pz * dz) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ez) = (px - t * dx, pz - t * dz);
    (ex * ex + ez * ez).sqrt()
}

/// The brush's mask: the points its strokes have passed over, each with the most weight a stamp
/// gave it. A stamp gives a point a smooth hill of weight: 1 under its middle, nothing at its rim.
pub fn stamp(weights: &mut BTreeMap<u32, f64>, found: &[Near], radius: i32) {
    if radius <= 0 {
        return;
    }
    let radius = f64::from(radius);
    for near in found {
        let out = (near.distance_squared as f64).sqrt() / radius;
        let w = ease(1.0 - out);
        if w > 0.0 {
            let had = weights.entry(near.point).or_insert(0.0);
            *had = had.max(w);
        }
    }
}

/// Which side of the roads a band lies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sides {
    #[default]
    Both,
    Left,
    Right,
}

impl Sides {
    pub const ALL: [Sides; 3] = [Sides::Both, Sides::Left, Sides::Right];

    pub fn name(self) -> &'static str {
        match self {
            Sides::Both => "Both sides",
            Sides::Left => "Left side",
            Sides::Right => "Right side",
        }
    }

    fn takes(self, side: RoadSide) -> bool {
        match self {
            Sides::Both => true,
            Sides::Left => side == RoadSide::Left,
            Sides::Right => side == RoadSide::Right,
        }
    }
}

/// A band beside a road: from `from` to `to` metres beyond the edge of what the road lays (its
/// surface, verges and sidewalks), on one side or both, eased over `edge` metres at both its sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub sides: Sides,
    pub from: f64,
    pub to: f64,
    pub edge: f64,
}

impl Default for Band {
    fn default() -> Self {
        Self {
            sides: Sides::Both,
            from: 2.0,
            to: 40.0,
            edge: 8.0,
        }
    }
}

impl Band {
    /// The weight of a place on the road's `side`, `beyond` metres beyond its built edge: nothing
    /// outside the band, rising from each of its sides to 1 (over `edge`, or half the band when it
    /// is narrower).
    pub fn weight(&self, side: RoadSide, beyond: f64) -> f64 {
        let width = self.to - self.from;
        if !self.sides.takes(side) || width.is_nan() || width <= 0.0 {
            return 0.0;
        }
        let edge = self.edge.max(*EDGES.start()).min(width / 2.0);
        ease((beyond - self.from) / edge) * ease((self.to - beyond) / edge)
    }

    /// The weight at `at` (x and z, metres) beside the nearest of `roads`.
    pub fn along(&self, roads: &[&TieRoad], at: [f64; 2]) -> f64 {
        beside(roads, at).map_or(0.0, |(side, beyond)| self.weight(side, beyond))
    }
}

/// The side of the nearest of `roads` that `at` (x and z, metres) lies on, and how far beyond the
/// edge of what that road lays (negative: on it). None without roads.
pub fn beside(roads: &[&TieRoad], at: [f64; 2]) -> Option<(RoadSide, f64)> {
    roads
        .iter()
        .map(|road| {
            let (_, side, beyond) = road.nearest_built(at);
            (side, beyond)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The edges of the faces the bumps keep clear of (what the roads lay: their surface, verges and
/// sidewalks), by place, to find how far a point lies from them.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    segments: Vec<[[f64; 2]; 2]>,
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl Kept {
    /// The edges of the faces `keep` says yes to.
    pub fn new(image: &CourseImage, keep: impl Fn(u32) -> bool) -> Self {
        let unit = f64::from(UNIT);
        let mut kept = Self::default();
        for (n, face) in image.faces.iter().enumerate() {
            if !is_drawn(face) || !keep(n as u32) {
                continue;
            }
            let corners: Vec<[f64; 2]> = ring(image, face)
                .into_iter()
                .map(|p| {
                    let at = image.points[p as usize];
                    [f64::from(at[0]) / unit, f64::from(at[2]) / unit]
                })
                .collect();
            for k in 0..corners.len() {
                kept.add([corners[k], corners[(k + 1) % corners.len()]]);
            }
        }
        kept
    }

    fn add(&mut self, segment: [[f64; 2]; 2]) {
        let number = self.segments.len() as u32;
        let (lo, hi) = (
            cell_of([
                segment[0][0].min(segment[1][0]),
                segment[0][1].min(segment[1][1]),
            ]),
            cell_of([
                segment[0][0].max(segment[1][0]),
                segment[0][1].max(segment[1][1]),
            ]),
        );
        for cx in lo.0..=hi.0 {
            for cz in lo.1..=hi.1 {
                self.cells.entry((cx, cz)).or_default().push(number);
            }
        }
        self.segments.push(segment);
    }

    /// Whether there is nothing to keep clear of.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// How far `at` lies from the nearest edge, if one lies within `within` metres.
    pub fn distance(&self, at: [f64; 2], within: f64) -> Option<f64> {
        let (lo, hi) = (
            cell_of([at[0] - within, at[1] - within]),
            cell_of([at[0] + within, at[1] + within]),
        );
        let mut nearest: Option<f64> = None;
        for cx in lo.0..=hi.0 {
            for cz in lo.1..=hi.1 {
                for &s in self.cells.get(&(cx, cz)).into_iter().flatten() {
                    let [a, b] = self.segments[s as usize];
                    let d = segment_distance(at, a, b);
                    if d <= within && nearest.is_none_or(|n| d < n) {
                        nearest = Some(d);
                    }
                }
            }
        }
        nearest
    }

    /// The weight that keeps the bumps clear of the edges: nothing at an edge (and within `SEAM` of
    /// one, so a point of the ground lying on a road's edge stays with it), rising to 1 at `clear`
    /// metres from it (1 everywhere else when `clear` is nothing).
    pub fn clear_weight(&self, at: [f64; 2], clear: f64) -> f64 {
        if self.distance(at, SEAM).is_some() {
            return 0.0;
        }
        if clear.is_nan() || clear <= 0.0 {
            return 1.0;
        }
        self.distance(at, clear).map_or(1.0, |d| ease(d / clear))
    }
}

/// The edges of the ground's faces by place, to find the points that lie on an edge of a face they
/// are not a corner of (a seam: two pieces of ground that meet without sharing their points). Flat,
/// such a seam is closed; once the ground is no longer flat, a point on one keeps it closed only by
/// taking the edge's height at its place (`join_seams`).
#[derive(Clone, Debug, Default)]
pub struct Seams {
    /// Each edge's two points.
    edges: Vec<[u32; 2]>,
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl Seams {
    /// The edges of the drawn faces `counts` says yes to, of `image`'s points as they lie now.
    pub fn new(image: &CourseImage, counts: impl Fn(u32) -> bool) -> Self {
        let mut seams = Self::default();
        for (n, face) in image.faces.iter().enumerate() {
            if !is_drawn(face) || !counts(n as u32) {
                continue;
            }
            let corners = ring(image, face);
            for k in 0..corners.len() {
                let edge = [corners[k], corners[(k + 1) % corners.len()]];
                let (a, b) = (
                    plan_of(image.points[edge[0] as usize]),
                    plan_of(image.points[edge[1] as usize]),
                );
                let number = seams.edges.len() as u32;
                let (lo, hi) = (
                    cell_of([a[0].min(b[0]) - SEAM, a[1].min(b[1]) - SEAM]),
                    cell_of([a[0].max(b[0]) + SEAM, a[1].max(b[1]) + SEAM]),
                );
                for cx in lo.0..=hi.0 {
                    for cz in lo.1..=hi.1 {
                        seams.cells.entry((cx, cz)).or_default().push(number);
                    }
                }
                seams.edges.push(edge);
            }
        }
        seams
    }

    /// The edge point `point` lies on, not at either of its ends, and how far along it (0 to 1).
    pub fn host(&self, points: &[Point], point: u32) -> Option<([u32; 2], f64)> {
        let at = plan_of(*points.get(point as usize)?);
        let cell = cell_of(at);
        self.cells.get(&cell)?.iter().find_map(|&e| {
            let edge = self.edges[e as usize];
            if edge.contains(&point) {
                return None;
            }
            let (a, b) = (
                plan_of(points[edge[0] as usize]),
                plan_of(points[edge[1] as usize]),
            );
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let length_squared = dx * dx + dz * dz;
            if length_squared <= 0.0 {
                return None;
            }
            let t = ((at[0] - a[0]) * dx + (at[1] - a[1]) * dz) / length_squared;
            let end = SEAM_END.max(SEAM / length_squared.sqrt());
            (t > end && t < 1.0 - end && segment_distance(at, a, b) <= SEAM).then_some((edge, t))
        })
    }
}

/// Each of the points `moved` that lies on a seam (`Seams::host`) takes the height the edge has at
/// its place, so the two pieces of ground stay joined; the points of the edge are taken as `points`
/// has them. Returns the points whose height changed, with their new place.
pub fn join_seams(points: &[Point], seams: &Seams, moved: &[u32]) -> Vec<(u32, Point)> {
    moved
        .iter()
        .filter_map(|&p| {
            let (edge, t) = seams.host(points, p)?;
            let (a, b) = (
                f64::from(points[edge[0] as usize][1]),
                f64::from(points[edge[1] as usize][1]),
            );
            let mut to = points[p as usize];
            to[1] = (a + (b - a) * t).round() as i32;
            (to != points[p as usize]).then_some((p, to))
        })
        .collect()
}

/// A drawn face's corner points in the order round its outline (a quad's run 0, 1, 3, 2).
fn ring(image: &CourseImage, face: &super::image::FaceBytes) -> Vec<u32> {
    let mut corners = image.corner_numbers(face);
    if corners.len() == 4 {
        corners.swap(2, 3);
    }
    corners
}

fn cell_of(at: [f64; 2]) -> (i64, i64) {
    ((at[0] / CELL).floor() as i64, (at[1] / CELL).floor() as i64)
}

/// Which of the course's points the bumps may move: those `eligible` (the Sculpt tool's rule) says
/// yes to and, when the stage's ground is known (`ground`, a road line's own ground faces by
/// number), only those no drawn face but the ground uses. `gone` says which faces are taken away.
pub fn movable(
    image: &CourseImage,
    users: &PointUsers,
    eligible: &[bool],
    ground: Option<&[bool]>,
    gone: impl Fn(u32) -> bool,
) -> Vec<bool> {
    (0..image.points.len())
        .map(|p| {
            eligible.get(p).copied().unwrap_or(false)
                && ground.is_none_or(|ground| {
                    users.of(p as u32).iter().all(|&f| {
                        gone(f)
                            || !image.faces.get(f as usize).is_some_and(is_drawn)
                            || ground.get(f as usize).copied().unwrap_or(false)
                    })
                })
        })
        .collect()
}

/// The place of a point on the plan, in metres.
pub fn plan_of(point: Point) -> [f64; 2] {
    let unit = f64::from(UNIT);
    [f64::from(point[0]) / unit, f64::from(point[2]) / unit]
}

/// Where the points of `weights` (a point and its mask's weight) go: each rises by the bumps at its
/// place times its weight. Points the bumps leave where they are are left out.
pub fn bumped(points: &[Point], weights: &[(u32, f64)], noise: &Noise) -> Vec<(u32, Point)> {
    weights
        .iter()
        .filter_map(|&(p, weight)| {
            let base = *points.get(p as usize)?;
            let by = sculpt::fixed(noise.rise(plan_of(base)) * weight);
            let mut to = base;
            to[1] = to[1].saturating_add(by);
            (to != base).then_some((p, to))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::super::lines::{Line, LinePoint, Spec};
    use super::super::look::Look;
    use super::super::road_line::{Road, tie_roads};
    use super::super::road_sections::RoadSection;
    use super::*;

    const M: i32 = UNIT;

    #[test]
    fn the_same_settings_give_the_same_land() {
        let noise = Noise {
            height: 3.0,
            size: 25.0,
            detail: 3,
            seed: 7,
            shape: Shape::Rolling,
        };
        // Fixed values, in 16.16 units: a change of the rule (or a machine that works it out
        // otherwise) shows here.
        let at = |x: f64, z: f64| sculpt::fixed(noise.rise([x, z]));
        let got = [
            at(0.0, 0.0),
            at(12.3, -4.5),
            at(-310.25, 77.5),
            at(1234.5, 2345.75),
        ];
        assert_eq!(got[0], 0, "a lattice corner of every layer has nothing");
        assert_eq!(got, GOLDEN, "{got:?}");
        // Again, the same.
        assert_eq!(at(12.3, -4.5), got[1]);
    }

    /// The noise's values at the test's places (see above).
    const GOLDEN: [i32; 4] = [0, 40749, -47098, -16670];

    #[test]
    fn the_seed_changes_the_land_and_the_height_bounds_it() {
        let base = Noise::default();
        let other = Noise { seed: 2, ..base };
        let places: Vec<[f64; 2]> = (0..400)
            .map(|k| {
                [
                    f64::from(k % 20) * 7.3 + 0.5,
                    f64::from(k / 20) * 6.1 + 0.25,
                ]
            })
            .collect();
        let differ = places
            .iter()
            .filter(|&&p| (base.rise(p) - other.rise(p)).abs() > 0.01)
            .count();
        assert!(differ > 300, "{differ}");
        let most = places
            .iter()
            .map(|&p| base.rise(p).abs())
            .fold(0.0, f64::max);
        assert!(most <= base.height && most > base.height * 0.3, "{most}");
    }

    #[test]
    fn the_noise_is_smooth_and_scales_with_its_size() {
        let noise = Noise::default();
        // A step of 1 cm moves the land by little.
        for k in 0..2000 {
            let x = f64::from(k) * 0.01;
            let jump = (noise.rise([x, 3.3]) - noise.rise([x + 0.01, 3.3])).abs();
            assert!(jump < 0.01, "{x}: {jump}");
        }
        // Twice the size at twice the distance: the same land (one layer, whole-metre places).
        let one = Noise { detail: 1, ..noise };
        let twice = Noise {
            size: one.size * 2.0,
            ..one
        };
        for k in 0..50 {
            let p = [f64::from(k) * 3.0, f64::from(k) * 1.5];
            let q = [p[0] * 2.0, p[1] * 2.0];
            assert!((one.rise(p) - twice.rise(q)).abs() < 1e-9);
        }
    }

    #[test]
    fn mounds_only_rise_and_hollows_only_fall() {
        let rolling = Noise::default();
        let mounds = Noise {
            shape: Shape::Mounds,
            ..rolling
        };
        let hollows = Noise {
            shape: Shape::Hollows,
            ..rolling
        };
        let mut saw = (false, false);
        for k in 0..500 {
            let p = [f64::from(k) * 3.7, f64::from(k % 13) * 5.1];
            assert!(mounds.rise(p) >= 0.0 && hollows.rise(p) <= 0.0);
            saw.0 |= mounds.rise(p) > 0.1;
            saw.1 |= hollows.rise(p) < -0.1;
        }
        assert!(saw.0 && saw.1);
    }

    #[test]
    fn an_outline_eases_to_nothing_at_its_border() {
        let outline = Outline::boxed([0.0, 0.0], [100.0, 50.0]).unwrap();
        let edge = 10.0;
        assert_eq!(outline.weight([-1.0, 20.0], edge), 0.0);
        assert_eq!(outline.weight([0.0, 20.0], edge), 0.0);
        assert_eq!(outline.weight([50.0, 25.0], edge), 1.0);
        assert!(outline.weight([5.0, 25.0], edge) > 0.0 && outline.weight([5.0, 25.0], edge) < 1.0);
        // Across the border in steps of 1 cm: no jump.
        let mut last = outline.weight([-5.0, 25.0], edge);
        for k in 0..2000 {
            let w = outline.weight([-5.0 + f64::from(k) * 0.01, 25.0], edge);
            assert!((w - last).abs() < 0.01, "{k}");
            last = w;
        }
        // Drawn corner by corner, the other way round: the same.
        let drawn =
            Outline::new(vec![[0.0, 0.0], [0.0, 50.0], [100.0, 50.0], [100.0, 0.0]]).unwrap();
        assert_eq!(
            drawn.weight([3.0, 4.0], edge),
            outline.weight([3.0, 4.0], edge)
        );
        assert!(Outline::new(vec![[0.0, 0.0], [1.0, 1.0]]).is_err());
        assert!(Outline::boxed([0.0, 0.0], [0.0, 30.0]).is_err());
    }

    #[test]
    fn a_brush_keeps_the_most_a_stamp_gave() {
        let mut weights = BTreeMap::new();
        let r = 10 * M;
        let near = |point, metres: i32| Near {
            point,
            distance_squared: (i128::from(metres * M) * i128::from(metres * M)) as u128,
        };
        stamp(&mut weights, &[near(1, 0), near(2, 5), near(3, 10)], r);
        assert_eq!(weights.get(&1), Some(&1.0));
        assert_eq!(weights.get(&2), Some(&0.5));
        assert_eq!(weights.get(&3), None, "the rim gives nothing");
        // A stamp farther off gives point 1 less: it keeps its 1; point 2 now nearer a middle.
        stamp(&mut weights, &[near(1, 5), near(2, 0)], r);
        assert_eq!(weights.get(&1), Some(&1.0));
        assert_eq!(weights.get(&2), Some(&1.0));
    }

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// A road along x at z 0, from x 0 to x 200 m, with its built width worked out.
    fn road_along_x() -> TieRoad {
        let road = Road {
            first: RoadSection {
                road: look(1),
                verge: look(2),
                ..RoadSection::default()
            },
            ground: look(3),
            main: true,
            ..Road::default()
        };
        let mut line = Line::new(1, Spec::Road(road));
        line.points = vec![
            LinePoint::new(0, 0),
            LinePoint::new(100_000, 0),
            LinePoint::new(200_000, 0),
        ];
        tie_roads(&[(&line, road)], &[]).unwrap().remove(0)
    }

    #[test]
    fn a_band_lies_beside_the_road_and_eases_at_both_its_sides() {
        let road = road_along_x();
        let band = Band {
            sides: Sides::Both,
            from: 2.0,
            to: 30.0,
            edge: 5.0,
        };
        let (_, _, edge_at) = road.nearest_built([100.0, 0.0]);
        let edge = -edge_at;
        assert!(edge > 1.0, "the road has a width: {edge}");
        let roads = [&road];
        let across = |z: f64| band.along(&roads, [100.0, z]);
        // On the road, at its edge and up to 2 m beyond: nothing.
        assert_eq!(across(0.0), 0.0);
        assert_eq!(across(edge + 1.0), 0.0);
        assert_eq!(across(-edge - 1.0), 0.0);
        // In the middle of the band, both sides: all.
        assert_eq!(across(edge + 16.0), 1.0);
        assert_eq!(across(-edge - 16.0), 1.0);
        // Past its far side: nothing.
        assert_eq!(across(edge + 31.0), 0.0);
        // No jump anywhere across it.
        let mut last = across(-60.0);
        for k in 0..12_000 {
            let w = across(-60.0 + f64::from(k) * 0.01);
            assert!((w - last).abs() < 0.01, "{k}");
            last = w;
        }
        // One side only.
        let left = Band {
            sides: Sides::Left,
            ..band
        };
        let right = Band {
            sides: Sides::Right,
            ..band
        };
        let l = [
            left.along(&roads, [100.0, edge + 16.0]),
            left.along(&roads, [100.0, -edge - 16.0]),
        ];
        let r = [
            right.along(&roads, [100.0, edge + 16.0]),
            right.along(&roads, [100.0, -edge - 16.0]),
        ];
        assert_eq!(l[0] + l[1], 1.0);
        assert_eq!(r[0] + r[1], 1.0);
        assert_eq!(l[0], r[1]);
    }

    /// Three quads in a row along x: quads 0 and 1 the ground, quad 2 a road sharing its first edge
    /// with the second edge of quad 1.
    fn ground_and_road() -> CourseImage {
        let mut image = straight(3, 0, 0);
        image.faces.truncate(3);
        super::super::image::set_dword_for_tests(&mut image.faces[2], 4, 5);
        super::super::image::set_dword_for_tests(&mut image.faces[2], 12, 7);
        image
    }

    #[test]
    fn the_road_and_the_points_it_shares_stay() {
        let image = ground_and_road();
        let users = image.point_users();
        let eligible: Vec<bool> = (0..image.points.len() as u32)
            .map(|p| !users.of(p).is_empty())
            .collect();
        // Faces 0 and 1 are the ground, face 2 is not.
        let ground = [true, true, false];
        let can = movable(&image, &users, &eligible, Some(&ground), |_| false);
        let road_points = image.face_points(&image.faces[2]);
        for p in 0..image.points.len() as u32 {
            let by_road = road_points.contains(&p);
            assert_eq!(can[p as usize], !by_road && eligible[p as usize], "{p}");
        }
        assert!(!can[5] && !can[7] && can[4] && can[6]);
        // Without a known ground, the Sculpt tool's rule alone.
        let all = movable(&image, &users, &eligible, None, |_| false);
        assert_eq!(all, eligible);
        // A face taken away counts for nothing: the road gone, its points are free.
        let freed = movable(&image, &users, &eligible, Some(&ground), |f| f == 2);
        assert!(road_points.iter().all(|&p| freed[p as usize]));
    }

    #[test]
    fn the_roads_are_kept_clear_of() {
        let image = ground_and_road();
        let kept = Kept::new(&image, |f| f == 2);
        assert!(!kept.is_empty());
        let road = image.corners(&image.faces[2]);
        let on = plan_of(road[0]);
        assert_eq!(kept.clear_weight(on, 5.0), 0.0);
        assert_eq!(kept.clear_weight([on[0] + 1000.0, on[1]], 5.0), 1.0);
        // Nothing to keep clear: only a point on the road's edge stays.
        assert_eq!(kept.clear_weight(on, 0.0), 0.0);
        assert_eq!(kept.clear_weight([on[0] - 1.0, on[1]], 0.0), 1.0);
        let none = Kept::new(&image, |_| false);
        assert_eq!(none.clear_weight(on, 5.0), 1.0);
    }

    /// A quad and a triangle beside it whose corner (point 8) lies half way along the quad's edge at
    /// x 8 m without being one of the quad's corners.
    fn seamed() -> CourseImage {
        let mut image = straight(2, 0, 0);
        image.points.truncate(8);
        // A triangle beside the first quad, one of its corners half way along the quad's edge at
        // x 8 m.
        image.points.push([8 * M, 50 * M, 0]);
        let mut triangle = image.faces[1];
        image.faces.truncate(1);
        super::super::image::set_dword_for_tests(&mut triangle, 4, 4);
        super::super::image::set_dword_for_tests(&mut triangle, 8, 5);
        super::super::image::set_dword_for_tests(&mut triangle, 12, 8);
        super::super::image::set_dword_for_tests(&mut triangle, 16, 8);
        image.faces.push(triangle);
        image
    }

    #[test]
    fn a_point_on_an_edge_of_another_piece_of_ground_keeps_the_seam_closed() {
        let mut image = seamed();
        let seams = Seams::new(&image, |_| true);
        // Point 8 lies on the quad's edge from point 1 to point 3 (x 8 m), half way.
        let (edge, t) = seams.host(&image.points, 8).expect("on the edge");
        assert_eq!(edge, [1, 3]);
        assert!((t - 0.5).abs() < 1e-9);
        // The corners of edges are no seam.
        assert!(seams.host(&image.points, 1).is_none());
        // The edge's ends rise by 2 m and 4 m, the middle point by 1 m: it takes the edge's 3 m.
        image.points[1][1] += 2 * M;
        image.points[3][1] += 4 * M;
        image.points[8][1] += M;
        let joined = join_seams(&image.points, &seams, &[8]);
        assert_eq!(joined, vec![(8, [8 * M, 53 * M, 0])]);
        // A point not moved is left.
        assert!(join_seams(&image.points, &seams, &[0]).is_empty());
    }

    #[test]
    fn a_point_on_a_roads_edge_is_kept_with_it() {
        let image = ground_and_road();
        let kept = Kept::new(&image, |f| f == 2);
        // Half way along the road's first edge (point 5 to point 7, x 16 m), 0.1 m off it.
        let on = [16.1, 0.0];
        assert_eq!(kept.clear_weight(on, 0.0), 0.0);
        assert_eq!(kept.clear_weight([16.5, 0.0], 0.0), 1.0);
    }

    #[test]
    fn bumps_raise_the_points_by_their_weight_and_outlive_a_stage_made_again() {
        let ground = Look {
            texture: 7,
            ..Look::default()
        };
        let build = || {
            let mut image = straight(4, 0, 0);
            image.faces.truncate(4);
            for face in image.faces.iter_mut() {
                ground.put(face);
            }
            image
        };
        let noise = Noise {
            height: 4.0,
            size: 3.0,
            ..Noise::default()
        };
        let mut old = build();
        // The quads' points (the markers' and the tree's are not the ground's).
        let weights: Vec<(u32, f64)> = (0..16).map(|p| (p, 1.0)).collect();
        let moved = bumped(&old.points, &weights, &noise);
        assert!(!moved.is_empty());
        for &(p, to) in &moved {
            let base = old.points[p as usize];
            assert_eq!(to[1] - base[1], sculpt::fixed(noise.rise(plan_of(base))));
        }
        // Half the weight: half the rise (give or take the rounding).
        let half: Vec<(u32, f64)> = weights.iter().map(|&(p, _)| (p, 0.5)).collect();
        for (&(p, full), &(q, halved)) in moved.iter().zip(&bumped(&old.points, &half, &noise)) {
            assert_eq!(p, q);
            let base = old.points[p as usize][1];
            assert!(((full[1] - base) / 2 - (halved[1] - base)).abs() <= 1);
        }
        for &(p, to) in &moved {
            old.points[p as usize] = to;
        }
        // The stage made again (the same ground, flat): the bumps come along.
        let mut new = build();
        let is_ground = |f: u32| Look::of(&old.faces[f as usize]) == ground;
        let flat = new.points[0][1];
        sculpt::carry_heights(&old, &is_ground, None, &ground, &mut new, &ground, flat);
        assert_eq!(new.points, old.points);
    }
}
