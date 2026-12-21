//! The land past the roads' own ground.
//!
//! Each road lays ground beside it only as wide as its section lays it. Past that, wherever a
//! road's land reaches (`land_ease::Land::sample`: not past the end of a side set to a height, whose
//! land ends there open) and the stage's land stands off the flat ground, above it or below it, the
//! land is laid here as one piece: the plan is cut into squares (`CELL` on a side, halved where the
//! land bends more than two triangles of a square can follow), the places the roads' faces cover are taken out of them (with
//! the exact planar map, `plan_map`), and what is left is laid at the land's heights. A corner of a
//! piece on the edge of a road's face takes that face's height there, so the land meets the roads
//! with no step and no slit: the land between roads near one another is one surface, and no edge of
//! a road's ground is left standing off the flat ground with nothing beyond it.
//!
//! A finer grain (`land_grain::Grain`) halves every square within its reach of the roads' edges down
//! to the grain, the picture still laid over the whole square (`CELL`), so the land's picture
//! repeats as before; the squares past the reach are laid as in the coarse grain, and the planar map
//! joins the two sizes as it joins squares halved where the land bends.
//!
//! The squares are taken a tile at a time (`TILE` squares on a side) so that each planar map stays
//! small. The squares beside a tile cut its edge as they cut their own, so the pieces either side of
//! a tile's edge share their corners.
//!
//! On flat land nothing is laid past the roads, but where a road comes back beside itself (a
//! hairpin, a tight bend) the narrow holes its own room leaves between its faces are closed
//! (`close_holes`).
//!
//! Every piece of a square shows its part of one picture laid over the square, so the land's
//! picture runs on from piece to piece however the roads cut it (where the stage's pictures are at
//! hand; else each piece shows the whole picture).

use super::EditError;
use super::image::{Point, UNIT};
use super::junction_patch::{PictureRecords, clockwise_from, inner_diagonal, window};
use super::land_ease::{self, Land};
use super::land_grain::Grain;
use super::look::Look;
use super::new_stage::HEIGHT;
use super::plan_map::{self, Cell, Pt, Segment};
use super::road_junction::Resolved;
use super::road_line::{Band, LaidFace, V2};
use super::road_work::RoadWork;
use crate::race::extended_course::PictureCorners;
use std::collections::{BTreeMap, BTreeSet};

/// The side of a square of land, in metres: the most a piece of it spans (in the coarse grain), and
/// the square one picture of the ground is laid over.
const CELL: f64 = 16.0;
/// How many times a square may be halved where the land bends (to a quarter of `CELL`).
const HALVINGS: u32 = 2;
/// The side of a square where the land comes down to the flat ground is halved to at least, in
/// metres.
const EDGE_SIDE: f64 = 8.0;
/// The most the land may stand off the two triangles of a square, in metres, before the square is
/// halved.
const BEND: f64 = 0.5;
/// The squares on a side of a tile of the plan laid at a time (for the coarse grain; a finer one
/// lays smaller tiles, of about as many pieces).
const TILE: i64 = 8;
/// How near a corner of a piece must lie to the edge of a road's face to be on it, in metres. A
/// corner of the land's squares can fall a hair off the edge of a road's ground without lying on
/// it (the planar map keeps it a corner of its own, with a sliver of land between it and the
/// edge); at the land's height it would stand a step off the edge's, a few centimetres high in
/// a millimetre, so it takes the edge's height as a corner on it does. The same reach as
/// `land_grain` takes a point to lie on an edge by; a corner this near is off by no more than the
/// land's slope over a centimetre.
const ON_EDGE_METRES: f64 = 0.01;
/// The same, in grid units of the plan.
const ON_EDGE: f64 = ON_EDGE_METRES * UNIT as f64;
/// How near a corner lies to an edge to be taken as exactly on it, in grid units of the plan (the
/// planar map moves an edge by about one unit where it bends it through a crossing). Edges this
/// near are all the edges the corner is on (two roads' edges crossing, one over the other); else
/// the nearest edge within `ON_EDGE` is the one.
const ON_EDGE_EXACT: f64 = 4.0;
/// How many squares away the ground of a road is looked for to give a square its look.
const LOOK_REACH: i64 = 16;
/// How far past a squeezed place's reach the holes round it are looked for, in metres.
const HOLE_MARGIN: f64 = 8.0;
/// The widest hole closed (`hole_width`), in metres: the holes a road's room leaves inside its own
/// bends are narrow (a slit between two legs' ground, the eye of a bend no wider than a few metres);
/// land a loop of road closes round, wider, is the stage's as it was laid.
const HOLE_MOST_WIDTH: f64 = 4.0;
/// The planar map's region of the squares of land, and that of the roads' faces.
const LAND: u32 = 1;
const ROADS: u32 = 0;

/// What the land laid here came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Filled {
    /// The faces laid.
    pub faces: usize,
    /// Of them, those that show their look's whole picture (its corners were not at hand).
    pub whole_picture: usize,
}

/// A square of the plan, by its least corner and its side, in steps of the finest square, and the
/// part of it laid: the whole, or one of the two triangles a diagonal cuts it into (the other lying
/// at the flat height at all its corners, where the land has come down to the flat ground).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Square {
    x: i64,
    z: i64,
    side: i64,
    /// The corners of the triangle laid (of the four counter-clockwise from the least); none for
    /// the whole square.
    triangle: Option<[usize; 3]>,
}

/// A square's corners in the order `Square::ring` takes them, as steps from its least corner.
const CORNERS: [(i64, i64); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];

/// The two ways a diagonal cuts a square into triangles (corners as `CORNERS` numbers them).
const DIAGONALS: [[[usize; 3]; 2]; 2] = [[[0, 1, 2], [0, 2, 3]], [[0, 1, 3], [1, 2, 3]]];

impl Square {
    /// Its outline on the plan's grid, counter-clockwise from the least corner (`laying` the
    /// squares' sizes).
    fn ring(&self, laying: &Laying) -> Vec<Pt> {
        let at = |k: usize| {
            let (a, b) = CORNERS[k];
            Pt::new(
                laying.grid_of(self.x + a * self.side),
                laying.grid_of(self.z + b * self.side),
            )
        };
        match self.triangle {
            None => (0..4).map(at).collect(),
            Some(t) => t.iter().map(|&k| at(k)).collect(),
        }
    }

    /// Whether it lies in or touches the rectangle of the plan between the steps `low` and `high`.
    fn touches(&self, low: (i64, i64), high: (i64, i64)) -> bool {
        self.x <= high.0
            && self.x + self.side >= low.0
            && self.z <= high.1
            && self.z + self.side >= low.1
    }
}

/// The sizes the squares of land are laid in, for a grain.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Laying {
    /// How many times a square may be halved: the finest square's side is `CELL` halved so often.
    halvings: u32,
    /// The side, in steps of the finest square, every square of land is halved to at least (the
    /// grain; the whole square in the coarse grain).
    most: i64,
    /// The side, in steps of the finest square, a square where the land comes down to the flat
    /// ground is halved to at least (`EDGE_SIDE`).
    edge: i64,
    /// The squares on a side of a tile.
    tile: i64,
    /// How far past the roads' edges the squares are halved to the grain, in metres.
    reach: f64,
}

impl Laying {
    fn of(grain: Grain) -> Laying {
        // The finest square: the grain, or a quarter of `CELL` where the land bends, the finer.
        let finest = grain.step().min(CELL / f64::from(1u32 << HALVINGS));
        // The steps are halvings of `CELL`, so the ratio is a power of two.
        let halvings = ((CELL / finest).round() as u32).trailing_zeros();
        let in_steps = |metres: f64| ((metres / finest).round() as i64).max(1);
        Laying {
            halvings,
            most: in_steps(grain.step()),
            edge: in_steps(EDGE_SIDE),
            tile: ((TILE as f64 * grain.step() / CELL).round() as i64).max(1),
            reach: grain.reach(),
        }
    }

    /// The finest square's side, in metres.
    fn step(&self) -> f64 {
        CELL / f64::from(1u32 << self.halvings)
    }

    /// The finest squares on a side of a square of land.
    fn per_cell(&self) -> i64 {
        1i64 << self.halvings
    }

    /// The place on the plan's grid of the finest squares' step `i`.
    fn grid_of(&self, i: i64) -> i64 {
        // A step is a whole number of metres, and a metre a whole number of grid units.
        i * (self.step() as i64) * i64::from(UNIT)
    }
}

fn metres_of(p: Pt) -> V2 {
    [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)]
}

/// The land's height over the flat ground at the steps of the finest squares, each worked out once.
struct Heights<'a> {
    land: &'a Land,
    laying: Laying,
    /// The height at each step, and whether a road's land reaches it (`Land::sample`).
    known: BTreeMap<(i64, i64), (f64, bool)>,
    /// Whether the square of land being laid is within the grain's reach of the roads.
    near: bool,
}

impl Heights<'_> {
    fn sample(&mut self, i: i64, j: i64) -> (f64, bool) {
        let land = self.land;
        let step = self.laying.step();
        *self
            .known
            .entry((i, j))
            .or_insert_with(|| land.sample([i as f64 * step, j as f64 * step]))
    }

    fn at(&mut self, i: i64, j: i64) -> f64 {
        self.sample(i, j).0
    }

    /// Whether the land at a corner of the grid is laid: a road's land reaches it (past the end
    /// of a side set to a height nothing is laid: its edge is open), and it stands above the flat
    /// ground (by any height, as it always was), or below it (by a height the course can hold), or
    /// it lies between land above the flat ground and land below it (at the flat height on the
    /// line where the one goes over to the other). A square is laid when any corner of it is, so
    /// the open rim of the land is at the flat height where the land comes down to it, and at the
    /// held height where a set side's land ends.
    fn off_flat(&mut self, i: i64, j: i64) -> bool {
        let (height, reached) = self.sample(i, j);
        if !reached {
            return false;
        }
        if height > 0.0 || height <= -land_ease::FLAT_WITHIN {
            return true;
        }
        let step = self.laying.step();
        self.land.between([i as f64 * step, j as f64 * step])
    }

    /// How far the land stands off the two triangles of the square (`x`, `z`, its side `side` in
    /// finest steps, an even number) at the middles of its sides and its middle.
    fn bend(&mut self, x: i64, z: i64, side: i64) -> f64 {
        let h = side / 2;
        let (c00, c10, c01, c11) = (
            self.at(x, z),
            self.at(x + side, z),
            self.at(x, z + side),
            self.at(x + side, z + side),
        );
        let middle = self.at(x + h, z + h);
        [
            (self.at(x + h, z) - (c00 + c10) / 2.0).abs(),
            (self.at(x + h, z + side) - (c01 + c11) / 2.0).abs(),
            (self.at(x, z + h) - (c00 + c01) / 2.0).abs(),
            (self.at(x + side, z + h) - (c10 + c11) / 2.0).abs(),
            (middle - (c00 + c11) / 2.0).abs(),
            (middle - (c10 + c01) / 2.0).abs(),
        ]
        .into_iter()
        .fold(0.0, f64::max)
    }

    /// The squares of land the square of land (`cx`, `cz`) is laid in: none where the land is at
    /// the flat height all over it, else itself, halved where the land bends.
    fn squares(&mut self, cx: i64, cz: i64, out: &mut Vec<Square>) {
        let n = self.laying.per_cell();
        let (x, z) = (cx * n, cz * n);
        // Near the roads when some of the square may be: its middle no further past their edges
        // than the reach and half its diagonal.
        let middle = [(cx as f64 + 0.5) * CELL, (cz as f64 + 0.5) * CELL];
        self.near = self.laying.most < n
            && self.land.past_edge(middle)
                <= self.laying.reach + CELL * std::f64::consts::FRAC_1_SQRT_2;
        let raised = (0..=n)
            .flat_map(|a| (0..=n).map(move |b| (a, b)))
            .any(|(a, b)| self.off_flat(x + a, z + b));
        if raised {
            self.halve(x, z, n, out);
        }
    }

    /// Whether the land stands above the flat ground at a corner of the square of land (`cx`,
    /// `cz`), at the grain it is laid in.
    fn above(&mut self, cx: i64, cz: i64) -> bool {
        let n = self.laying.per_cell();
        let (x, z) = (cx * n, cz * n);
        (0..=n)
            .flat_map(|a| (0..=n).map(move |b| (a, b)))
            .any(|(a, b)| self.at(x + a, z + b) > 0.0)
    }

    fn halve(&mut self, x: i64, z: i64, side: i64, out: &mut Vec<Square>) {
        let raised = CORNERS.map(|(a, b)| self.off_flat(x + a * side, z + b * side));
        // Where the land comes down to the flat ground the squares are halved once more than their
        // bend asks, so that the land's edge follows it more closely.
        let edge = raised.contains(&true) && raised.contains(&false);
        let edge_side = self.laying.edge;
        if side > 1
            && ((self.near && side > self.laying.most)
                || self.bend(x, z, side) > BEND
                || (edge && side > edge_side))
        {
            let h = side / 2;
            for (a, b) in [(0, 0), (h, 0), (0, h), (h, h)] {
                self.halve(x + a, z + b, h, out);
            }
            return;
        }
        let square = Square {
            x,
            z,
            side,
            triangle: None,
        };
        if !raised.contains(&false) {
            out.push(square);
            return;
        }
        // A triangle whose corners are all at the flat height is left out (the land there is
        // flat); of the two diagonals, the one that leaves out more.
        let kept = |t: &[usize; 3]| t.iter().any(|&k| raised[k]);
        let best = DIAGONALS
            .iter()
            .min_by_key(|d| d.iter().filter(|t| kept(t)).count())
            .expect("two diagonals");
        let laid: Vec<[usize; 3]> = best.iter().copied().filter(kept).collect();
        match laid.as_slice() {
            [] => {}
            [one] => out.push(Square {
                triangle: Some(*one),
                ..square
            }),
            _ => out.push(square),
        }
    }
}

/// A face of the roads on the plan: its outline counter-clockwise, the heights of its corners, its
/// band and look.
struct RoadFace {
    ring: Vec<Pt>,
    ys: Vec<i32>,
    band: Band,
    look: Look,
}

impl RoadFace {
    fn of(resolved: &Resolved, face: &LaidFace) -> Option<RoadFace> {
        // The outline runs 0, 1, 3, 2 (a triangle repeats its last corner).
        let mut corners: Vec<u32> = Vec::with_capacity(4);
        for k in [0, 1, 3, 2] {
            let c = face.corners[k];
            if corners.last() != Some(&c) && corners.first() != Some(&c) {
                corners.push(c);
            }
        }
        let points: Vec<Point> = corners
            .iter()
            .map(|&c| resolved.points[c as usize])
            .collect();
        let mut ring: Vec<Pt> = Vec::with_capacity(4);
        let mut ys: Vec<i32> = Vec::with_capacity(4);
        for p in &points {
            let at = Pt::new(i64::from(p[0]), i64::from(p[2]));
            if ring.last() != Some(&at) && ring.first() != Some(&at) {
                ring.push(at);
                ys.push(p[1]);
            }
        }
        if ring.len() < 3 {
            return None;
        }
        let twice: i128 = (0..ring.len())
            .map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)
            })
            .sum();
        if twice == 0 {
            // Upright (a kerb standing on the road's edge): it covers nothing of the plan.
            return None;
        }
        if twice < 0 {
            ring.reverse();
            ys.reverse();
        }
        Some(RoadFace {
            ring,
            ys,
            band: face.band,
            look: face.look,
        })
    }

    /// The least and the most corner of the rectangle round it.
    fn frame(&self) -> (Pt, Pt) {
        let xs = self.ring.iter().map(|p| p.x);
        let zs = self.ring.iter().map(|p| p.y);
        (
            Pt::new(xs.clone().min().unwrap_or(0), zs.clone().min().unwrap_or(0)),
            Pt::new(xs.max().unwrap_or(0), zs.max().unwrap_or(0)),
        )
    }
}

/// The tiles (or squares of land, by `size` in grid units) a rectangle of the plan touches.
fn spanned(low: Pt, high: Pt, size: i64) -> impl Iterator<Item = (i64, i64)> {
    let (x0, x1) = (low.x.div_euclid(size), high.x.div_euclid(size));
    let (z0, z1) = (low.y.div_euclid(size), high.y.div_euclid(size));
    (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
}

/// The roads' faces' edges, found by the place they pass.
struct Edges {
    /// Each edge's ends and their heights.
    edges: Vec<(Pt, Pt, i32, i32)>,
    /// The edges passing near each square of the index.
    near: BTreeMap<(i64, i64), Vec<u32>>,
    /// The side of a square of the index, in grid units.
    cell: i64,
}

impl Edges {
    /// The edges of `faces`, found by the squares of side `cell` (grid units) they pass.
    fn new(faces: &[RoadFace], cell: i64) -> Edges {
        let reach = ON_EDGE.ceil() as i64;
        let mut edges = Vec::new();
        let mut near: BTreeMap<(i64, i64), Vec<u32>> = BTreeMap::new();
        for face in faces {
            let n = face.ring.len();
            for k in 0..n {
                let (a, b) = (face.ring[k], face.ring[(k + 1) % n]);
                let id = edges.len() as u32;
                edges.push((a, b, face.ys[k], face.ys[(k + 1) % n]));
                let low = Pt::new(a.x.min(b.x) - reach, a.y.min(b.y) - reach);
                let high = Pt::new(a.x.max(b.x) + reach, a.y.max(b.y) + reach);
                for key in spanned(low, high, cell) {
                    near.entry(key).or_default().push(id);
                }
            }
        }
        Edges { edges, near, cell }
    }

    /// The heights of the roads' faces at `p` where it lies on an edge of one, in grid units: those
    /// of the edges it is exactly on (`ON_EDGE_EXACT`), else that of the one edge nearest within
    /// `ON_EDGE`. (Two edges a hair apart, one a face's own and one the next face's bending away,
    /// give the nearer.)
    fn heights_at(&self, p: Pt) -> Vec<f64> {
        let cell = self.cell;
        let key = (p.x.div_euclid(cell), p.y.div_euclid(cell));
        let Some(list) = self.near.get(&key) else {
            return Vec::new();
        };
        // Each edge within the reach: its distance from `p` and its height there.
        let mut near: Vec<(f64, f64)> = Vec::new();
        for &id in list {
            let (a, b, ya, yb) = self.edges[id as usize];
            let (dx, dz) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
            let (px, pz) = ((p.x - a.x) as f64, (p.y - a.y) as f64);
            let long = dx * dx + dz * dz;
            let t = if long > 0.0 {
                ((px * dx + pz * dz) / long).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (ox, oz) = (px - t * dx, pz - t * dz);
            let off = (ox * ox + oz * oz).sqrt();
            if off <= ON_EDGE {
                near.push((off, f64::from(ya) + t * (f64::from(yb) - f64::from(ya))));
            }
        }
        let nearest = near.iter().map(|n| n.0).fold(f64::INFINITY, f64::min);
        let reach = nearest.max(ON_EDGE_EXACT);
        near.into_iter()
            .filter(|n| n.0 <= reach)
            .map(|n| n.1)
            .collect()
    }
}

/// A square of land's side in grid units.
fn cell_units() -> i64 {
    CELL as i64 * i64::from(UNIT)
}

/// Lays the land past the roads' faces of `resolved` wherever the stage's land `land` stands above
/// the flat ground, as faces of ground added to it (each with `source` as the road it came of). Each
/// square of land has the look of the ground of the roads nearest it (`fallback` where no road lays
/// ground), its picture laid over the square when `pictures` has its corners. The squares are halved
/// down to `grain`.
pub(super) fn fill(
    resolved: &mut Resolved,
    land: &Land,
    grain: Grain,
    fallback: Look,
    pictures: &PictureRecords,
    source: usize,
    work: &RoadWork,
) -> Result<Filled, EditError> {
    let mut filled = Filled::default();
    let Some((low, high)) = land.bounds() else {
        return Ok(filled);
    };
    let laying = Laying::of(grain);
    let tile = laying.tile;
    let mut heights = Heights {
        land,
        laying,
        known: BTreeMap::new(),
        near: false,
    };
    // The squares of land, by the tile they lie in.
    let cells_of = |v: f64| (v / CELL).floor() as i64;
    let mut tiles: BTreeMap<(i64, i64), Vec<Square>> = BTreeMap::new();
    let mut by_cell: BTreeMap<(i64, i64), Vec<Square>> = BTreeMap::new();
    // The squares with land above the flat ground: the rest are laid for land below it alone.
    let mut above: BTreeSet<(i64, i64)> = BTreeSet::new();
    for cx in cells_of(low[0])..=cells_of(high[0]) {
        for cz in cells_of(low[1])..=cells_of(high[1]) {
            let mut squares = Vec::new();
            heights.squares(cx, cz, &mut squares);
            if squares.is_empty() {
                continue;
            }
            if heights.above(cx, cz) {
                above.insert((cx, cz));
            }
            tiles
                .entry((cx.div_euclid(tile), cz.div_euclid(tile)))
                .or_default()
                .extend(squares.iter().copied());
            by_cell.insert((cx, cz), squares);
        }
    }
    if tiles.is_empty() {
        return Ok(filled);
    }

    let faces: Vec<RoadFace> = resolved
        .faces
        .iter()
        .filter(|f| f.band != Band::Water)
        .filter_map(|f| RoadFace::of(resolved, f))
        .collect();
    // (The index of the edges is as fine as the finest squares, four to a side of its own.)
    let edges = Edges::new(&faces, laying.grid_of(4));
    let tile_units = tile * cell_units();
    // A road's face is taken into every tile it lies in or touches: one whose edge lies on a tile's
    // edge cuts the squares on both sides of it.
    let touch = ON_EDGE.ceil() as i64;
    let mut faces_by_tile: BTreeMap<(i64, i64), Vec<u32>> = BTreeMap::new();
    for (k, face) in faces.iter().enumerate() {
        let (a, b) = face.frame();
        let (a, b) = (
            Pt::new(a.x - touch, a.y - touch),
            Pt::new(b.x + touch, b.y + touch),
        );
        for key in spanned(a, b, tile_units) {
            faces_by_tile.entry(key).or_default().push(k as u32);
        }
    }
    let looks = ground_looks(&faces, &by_cell, fallback);
    let mut ids: BTreeMap<Pt, u32> = BTreeMap::new();
    let count = tiles.len();
    for (done, (&(tx, tz), squares)) in tiles.iter().enumerate() {
        work.along(done, count)?;
        let mut segments: Vec<Segment> = Vec::new();
        let ring_segments = |ring: &[Pt], region: Option<u32>, out: &mut Vec<Segment>| {
            for k in 0..ring.len() {
                out.push(Segment {
                    from: ring[k],
                    to: ring[(k + 1) % ring.len()],
                    region,
                });
            }
        };
        for s in squares {
            ring_segments(&s.ring(&laying), Some(LAND), &mut segments);
        }
        // The squares of the tiles beside that touch this one cut its edge as they cut their own.
        let n = laying.per_cell();
        let (low_step, high_step) = (
            (tx * tile * n, tz * tile * n),
            ((tx + 1) * tile * n, (tz + 1) * tile * n),
        );
        for cx in tx * tile - 1..=(tx + 1) * tile {
            for cz in tz * tile - 1..=(tz + 1) * tile {
                let inside = (tx * tile..(tx + 1) * tile).contains(&cx)
                    && (tz * tile..(tz + 1) * tile).contains(&cz);
                if inside {
                    continue;
                }
                for s in by_cell.get(&(cx, cz)).into_iter().flatten() {
                    if s.touches(low_step, high_step) {
                        ring_segments(&s.ring(&laying), None, &mut segments);
                    }
                }
            }
        }
        for &k in faces_by_tile.get(&(tx, tz)).into_iter().flatten() {
            ring_segments(&faces[k as usize].ring, Some(ROADS), &mut segments);
        }
        let map = plan_map::build(&segments).map_err(|e| refusal(tx, tz, tile, e))?;
        for (k, face) in map.faces.iter().enumerate() {
            if !face.covered_by(LAND) || face.covered_by(ROADS) {
                continue;
            }
            for cell in map.cells(k).map_err(|e| refusal(tx, tz, tile, e))? {
                let at: Vec<Pt> = match &cell {
                    Cell::Triangle(v) => v.iter().map(|&i| map.vertices[i as usize]).collect(),
                    Cell::Quad(v) => v.iter().map(|&i| map.vertices[i as usize]).collect(),
                };
                let mut ring = clockwise_from(&at, at[0]);
                if ring.len() == 4 && !inner_diagonal(&ring) {
                    ring.rotate_left(1);
                }
                // The square of land the piece lies in: the one its middle is in.
                let middle = {
                    let m = |axis: usize| {
                        ring.iter().map(|p| metres_of(*p)[axis]).sum::<f64>() / ring.len() as f64
                    };
                    [m(0), m(1)]
                };
                let square = (cells_of(middle[0]), cells_of(middle[1]));
                // Where a road below the flat ground has its land back at the flat height at the
                // edge of its own ground, what is left of a square that edge runs through is flat
                // ground: it closes nothing and is not laid. (A square with land above the flat
                // ground is laid whole, as it always was.)
                let flat = HEIGHT * UNIT;
                if !above.contains(&square)
                    && ring.iter().all(|&p| height_at(&edges, land, p) == flat)
                {
                    continue;
                }
                let corner_ids: Vec<u32> = ring
                    .iter()
                    .map(|&p| point_id(resolved, &mut ids, &edges, land, p))
                    .collect();
                let order: [usize; 4] = if ring.len() == 3 {
                    [0, 1, 2, 2]
                } else {
                    [0, 1, 3, 2]
                };
                let corners = order.map(|k| corner_ids[k]);
                let look = looks.get(&square).copied().unwrap_or(fallback);
                let picture = match pictures.corners(&look) {
                    Some(whole) => {
                        let place = |p: Pt| {
                            let m = metres_of(p);
                            (m[0] / CELL - square.0 as f64, m[1] / CELL - square.1 as f64)
                        };
                        let places = order.map(|k| place(ring[k]));
                        Some(window(whole, false, places).map_err(|e| {
                            EditError::new(format!(
                                "{} (the land at x {:.0} m, z {:.0} m)",
                                e.0, middle[0], middle[1]
                            ))
                        })?)
                    }
                    None => {
                        filled.whole_picture += 1;
                        None
                    }
                };
                push_face(resolved, corners, look, picture, source);
                filled.faces += 1;
            }
        }
    }
    Ok(filled)
}

/// A place where a road's own bends or another part of it cut its ground short: the road's middle
/// there (metres on the plan) and how far its cross-section would reach (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Squeeze {
    pub at: V2,
    pub reach: f64,
}

/// Closes the holes the roads' faces leave where a road's ground was cut short by the road itself
/// (`squeezes`: inside a tight bend, between the legs of a hairpin): each part of the plan that the
/// roads' faces enclose all round and do not cover, lying wholly near such a place, is laid as ground
/// at the land's height (a corner on the edge of a road's face at the face's height there), with the
/// look of the nearest ground and its part of the picture of the square of land it lies in. A place
/// with land off the flat ground was laid already (`fill`); a hole never reaches past the roads'
/// faces, so nothing beyond the roads' ground is laid.
pub(super) fn close_holes(
    resolved: &mut Resolved,
    land: &Land,
    squeezes: &[Squeeze],
    fallback: Look,
    pictures: &PictureRecords,
    source: usize,
    work: &RoadWork,
) -> Result<Filled, EditError> {
    let mut filled = Filled::default();
    if squeezes.is_empty() {
        return Ok(filled);
    }
    let unit = f64::from(UNIT);
    let grid = |v: f64| (v * unit).round() as i64;
    // The rectangles of the plan looked at: each squeeze's reach round it, those that meet as one.
    let mut boxes: Vec<(Pt, Pt)> = squeezes
        .iter()
        .map(|q| {
            let r = q.reach + HOLE_MARGIN;
            (
                Pt::new(grid(q.at[0] - r), grid(q.at[1] - r)),
                Pt::new(grid(q.at[0] + r), grid(q.at[1] + r)),
            )
        })
        .collect();
    loop {
        let mut merged = false;
        let mut out: Vec<(Pt, Pt)> = Vec::with_capacity(boxes.len());
        for b in boxes {
            match out
                .iter_mut()
                .find(|o| o.0.x <= b.1.x && b.0.x <= o.1.x && o.0.y <= b.1.y && b.0.y <= o.1.y)
            {
                Some(o) => {
                    *o = (
                        Pt::new(o.0.x.min(b.0.x), o.0.y.min(b.0.y)),
                        Pt::new(o.1.x.max(b.1.x), o.1.y.max(b.1.y)),
                    );
                    merged = true;
                }
                None => out.push(b),
            }
        }
        boxes = out;
        if !merged {
            break;
        }
    }
    let faces: Vec<RoadFace> = resolved
        .faces
        .iter()
        .filter(|f| f.band != Band::Water)
        .filter_map(|f| RoadFace::of(resolved, f))
        .collect();
    let edges = Edges::new(&faces, grid(CELL / 4.0));
    let mut ids: BTreeMap<Pt, u32> = BTreeMap::new();
    let count = boxes.len();
    for (done, &(low, high)) in boxes.iter().enumerate() {
        work.along(done, count)?;
        // Every face that reaches into the rectangle: a hole inside it is then a hole of all the
        // roads' faces (a face left out lies wholly outside it, so covers none of it).
        let inside: Vec<&RoadFace> = faces
            .iter()
            .filter(|f| {
                let (a, b) = f.frame();
                a.x <= high.x && low.x <= b.x && a.y <= high.y && low.y <= b.y
            })
            .collect();
        let mut segments: Vec<Segment> = Vec::new();
        for f in &inside {
            for k in 0..f.ring.len() {
                segments.push(Segment {
                    from: f.ring[k],
                    to: f.ring[(k + 1) % f.ring.len()],
                    region: Some(ROADS),
                });
            }
        }
        let map = plan_map::build(&segments).map_err(|e| hole_refusal(low, e))?;
        let within = |p: Pt| p.x > low.x && p.x < high.x && p.y > low.y && p.y < high.y;
        for (k, face) in map.faces.iter().enumerate() {
            if face.covered_by(ROADS)
                || !face.outer.iter().all(|&v| within(map.vertices[v as usize]))
                || hole_width(&map, face) > HOLE_MOST_WIDTH
            {
                continue;
            }
            for cell in map.cells(k).map_err(|e| hole_refusal(low, e))? {
                let at: Vec<Pt> = match &cell {
                    Cell::Triangle(v) => v.iter().map(|&i| map.vertices[i as usize]).collect(),
                    Cell::Quad(v) => v.iter().map(|&i| map.vertices[i as usize]).collect(),
                };
                let mut ring = clockwise_from(&at, at[0]);
                if ring.len() == 4 && !inner_diagonal(&ring) {
                    ring.rotate_left(1);
                }
                let middle = {
                    let m = |axis: usize| {
                        ring.iter().map(|p| metres_of(*p)[axis]).sum::<f64>() / ring.len() as f64
                    };
                    [m(0), m(1)]
                };
                let corner_ids: Vec<u32> = ring
                    .iter()
                    .map(|&p| point_id(resolved, &mut ids, &edges, land, p))
                    .collect();
                let order: [usize; 4] = if ring.len() == 3 {
                    [0, 1, 2, 2]
                } else {
                    [0, 1, 3, 2]
                };
                let corners = order.map(|k| corner_ids[k]);
                let look = nearest_ground(&inside, middle).unwrap_or(fallback);
                // (The square of land the piece's least corner lies in, so that the piece's part of
                // the picture runs from there on: a hole may be long and thin.)
                let least = |axis: usize| {
                    ring.iter()
                        .map(|p| metres_of(*p)[axis])
                        .fold(f64::MAX, f64::min)
                };
                let square = ((least(0) / CELL).floor(), (least(1) / CELL).floor());
                let picture = match pictures.corners(&look) {
                    Some(whole) => {
                        let place = |p: Pt| {
                            let m = metres_of(p);
                            (m[0] / CELL - square.0, m[1] / CELL - square.1)
                        };
                        let places = order.map(|k| place(ring[k]));
                        Some(window(whole, false, places).map_err(|e| {
                            EditError::new(format!(
                                "{} (the ground at x {:.0} m, z {:.0} m)",
                                e.0, middle[0], middle[1]
                            ))
                        })?)
                    }
                    None => {
                        filled.whole_picture += 1;
                        None
                    }
                };
                push_face(resolved, corners, look, picture, source);
                filled.faces += 1;
            }
        }
    }
    Ok(filled)
}

/// How wide a hole is, in metres: twice its area over its outline's length (a strip's width, a
/// round hole's radius).
fn hole_width(map: &plan_map::PlanMap, face: &plan_map::Face) -> f64 {
    let at = |v: u32| metres_of(map.vertices[v as usize]);
    let n = face.outer.len();
    let outline: f64 = (0..n)
        .map(|k| {
            let (a, b) = (at(face.outer[k]), at(face.outer[(k + 1) % n]));
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
        })
        .sum();
    let area = face.area2 as f64 / 2.0 / f64::from(UNIT).powi(2);
    if outline > 0.0 {
        2.0 * area / outline
    } else {
        0.0
    }
}

/// The look of the ground face whose middle is nearest `at` (its picture over its own left out).
fn nearest_ground(faces: &[&RoadFace], at: V2) -> Option<Look> {
    faces
        .iter()
        .filter(|f| f.band == Band::Ground)
        .map(|f| {
            let n = f.ring.len() as f64;
            let m = |axis: usize| f.ring.iter().map(|p| metres_of(*p)[axis]).sum::<f64>() / n;
            ((m(0) - at[0]).powi(2) + (m(1) - at[1]).powi(2), f.look)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, look)| Look {
            second_kind: 0,
            second_texture: 0,
            ..look
        })
}

/// The refusal of the holes of the plan round `low` the planar map could not make.
fn hole_refusal(low: Pt, e: plan_map::PlanError) -> EditError {
    let at = metres_of(low);
    EditError::new(format!(
        "the ground between the roads near x {:.0} m, z {:.0} m could not be closed: {}",
        at[0], at[1], e.0
    ))
}

/// The refusal of a tile of land (of `tile` squares on a side) the planar map could not make.
fn refusal(tx: i64, tz: i64, tile: i64, e: plan_map::PlanError) -> EditError {
    let side = tile as f64 * CELL;
    EditError::new(format!(
        "the land between x {:.0} m and {:.0} m, z {:.0} m and {:.0} m could not be laid: {}",
        tx as f64 * side,
        (tx + 1) as f64 * side,
        tz as f64 * side,
        (tz + 1) as f64 * side,
        e.0
    ))
}

fn push_face(
    resolved: &mut Resolved,
    corners: [u32; 4],
    look: Look,
    picture: Option<PictureCorners>,
    source: usize,
) {
    let n = resolved.faces.len();
    resolved.faces.push(LaidFace {
        corners,
        look,
        band: Band::Ground,
        opacity: [0; 4],
    });
    resolved.sources.push((source, n));
    if let Some(p) = picture {
        resolved.pictures.push((n, p));
    }
}

/// The number of the point at `p` among the faces' points, added with its height the first time:
/// on the edge of a road's face, the face's height there (of two, the one nearest the land's),
/// elsewhere the land's.
fn point_id(
    resolved: &mut Resolved,
    ids: &mut BTreeMap<Pt, u32>,
    edges: &Edges,
    land: &Land,
    p: Pt,
) -> u32 {
    if let Some(&id) = ids.get(&p) {
        return id;
    }
    let id = resolved.points.len() as u32;
    resolved
        .points
        .push([p.x as i32, height_at(edges, land, p), p.y as i32]);
    ids.insert(p, id);
    id
}

/// The height of the land's point at `p`, in the course's units: on the edge of a road's face, the
/// face's height there (of two, the one nearest the land's), elsewhere the land's.
fn height_at(edges: &Edges, land: &Land, p: Pt) -> i32 {
    let unit = f64::from(UNIT);
    let own = (f64::from(HEIGHT) + land.height(metres_of(p))) * unit;
    edges
        .heights_at(p)
        .into_iter()
        .min_by(|a, b| (a - own).abs().total_cmp(&(b - own).abs()))
        .unwrap_or(own)
        .round() as i32
}

/// The look of each square of land: that of the ground face of the roads whose middle is nearest
/// the square's middle (the look's picture over its own left out), within `LOOK_REACH` squares.
fn ground_looks(
    faces: &[RoadFace],
    squares: &BTreeMap<(i64, i64), Vec<Square>>,
    fallback: Look,
) -> BTreeMap<(i64, i64), Look> {
    let plain = |look: Look| Look {
        second_kind: 0,
        second_texture: 0,
        ..look
    };
    let mut grounds: BTreeMap<(i64, i64), Vec<(V2, Look)>> = BTreeMap::new();
    for face in faces.iter().filter(|f| f.band == Band::Ground) {
        let middle = {
            let m = |axis: usize| {
                face.ring.iter().map(|p| metres_of(*p)[axis]).sum::<f64>() / face.ring.len() as f64
            };
            [m(0), m(1)]
        };
        let key = (
            (middle[0] / CELL).floor() as i64,
            (middle[1] / CELL).floor() as i64,
        );
        grounds.entry(key).or_default().push((middle, face.look));
    }
    let mut out = BTreeMap::new();
    for &(cx, cz) in squares.keys() {
        let middle = [(cx as f64 + 0.5) * CELL, (cz as f64 + 0.5) * CELL];
        let mut best: Option<(f64, Look)> = None;
        // Rings of squares ever further out, until one has ground (and one more, as a nearer face
        // may lie in the next ring's corner).
        let mut found_at: Option<i64> = None;
        for r in 0..=LOOK_REACH {
            if found_at.is_some_and(|f| r > f + 1) {
                break;
            }
            let ring: BTreeSet<(i64, i64)> = (-r..=r)
                .flat_map(|a| [(a, -r), (a, r), (-r, a), (r, a)])
                .collect();
            for (a, b) in ring {
                for (place, look) in grounds.get(&(cx + a, cz + b)).into_iter().flatten() {
                    let d = (place[0] - middle[0]).powi(2) + (place[1] - middle[1]).powi(2);
                    if best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, *look));
                        found_at.get_or_insert(r);
                    }
                }
            }
        }
        out.insert((cx, cz), plain(best.map_or(fallback, |b| b.1)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A road's ground face on the plan: a strip 4 m long and 1 m wide with its far edge slanted,
    /// the corners at `heights` (metres over the flat ground's height).
    fn strip(heights: [f64; 4]) -> RoadFace {
        let at =
            |x: f64, z: f64| Pt::new((x * f64::from(UNIT)) as i64, (z * f64::from(UNIT)) as i64);
        let high = |h: f64| ((f64::from(HEIGHT) + h) * f64::from(UNIT)) as i32;
        RoadFace {
            ring: vec![at(0.0, 0.0), at(4.0, 1.0), at(4.0, 2.0), at(0.0, 1.0)],
            ys: heights.map(high).to_vec(),
            band: Band::Ground,
            look: Look::default(),
        }
    }

    /// The height `height_at` gives a point of the plan, in metres over the flat ground's height.
    fn height_over(edges: &Edges, x: f64, z: f64) -> f64 {
        let land = Land::new(Vec::new());
        let p = Pt::new(
            (x * f64::from(UNIT)).round() as i64,
            (z * f64::from(UNIT)).round() as i64,
        );
        f64::from(height_at(edges, &land, p)) / f64::from(UNIT) - f64::from(HEIGHT)
    }

    /// A corner of a square of land a millimetre off the edge of a road's face takes the edge's
    /// height there, as one on the edge does (it lay a step off the edge before, the land's own
    /// height standing against the edge's in a millimetre of plan). One further off than the
    /// reach, or past the edge's end, keeps the land's.
    #[test]
    fn a_corner_a_hair_off_a_road_edge_takes_the_edges_height() {
        let face = strip([1.0, 1.5, 1.7, 1.2]);
        let edges = Edges::new(&[face], cell_units());
        // The edge from (0, 0) to (4, 1) rises from 1.0 to 1.5 m: at x = 2 it is at 1.25 m, on the
        // line z = x / 4.
        let on = height_over(&edges, 2.0, 0.5);
        assert!((on - 1.25).abs() < 1e-4, "on the edge: {on}");
        // A millimetre to the side of the edge (the land's own height there is the flat ground's).
        for off in [0.001, -0.001, 0.005] {
            let h = height_over(&edges, 2.0 + off * 0.25, 0.5 - off);
            assert!((h - 1.25).abs() < 1e-3, "{off} m off the edge: {h}");
        }
        // Twice the reach off the edge, the land's own.
        let far = height_over(&edges, 2.0 + 0.02 * 0.25, 0.5 - 0.02);
        assert!(far.abs() < 1e-6, "2 cm off the edge: {far}");
        // Past the edge's end by more than the reach.
        let past = height_over(&edges, -0.05, 0.0);
        assert!(past.abs() < 1e-6, "past the end: {past}");
    }

    /// Of two edges within the reach, one the point lies on and one bending away from it by a
    /// few millimetres, the point takes the height of the one it lies on, not of the one nearer
    /// the land's own height.
    #[test]
    fn a_corner_on_one_edge_and_near_another_takes_the_edge_it_is_on() {
        let on = strip([1.0, 1.5, 1.7, 1.2]);
        let mut bending = strip([1.0, 1.3, 1.5, 1.2]);
        // Its first edge runs from the same corner to a point 1.6 cm further along z.
        bending.ring[1] = Pt::new(4 * i64::from(UNIT), i64::from(UNIT) + i64::from(UNIT) / 64);
        let edges = Edges::new(&[on, bending], cell_units());
        let h = height_over(&edges, 2.0, 0.5);
        assert!((h - 1.25).abs() < 1e-4, "on the first edge: {h}");
    }
}
