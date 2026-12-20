//! The replay cameras of a built rally. The game gives each checkpoint the nearest camera of each
//! of two sets (the faces of the course that are markers of `CAMERA_FIRST` and `CAMERA_SECOND`)
//! and the replay's fixed views stand there and look at the car. The stages have cameras all along
//! their own route; a road the builder lays has none, so the checkpoints on it took a camera of a
//! stage far away (the picture zoomed in, and hung in the air), and a stage's camera near the end
//! of its stage may now stand under the road's land or behind its wall.
//!
//! This lays both sets along each road as the stages lay theirs (measured on the six rallies'
//! stages: the first set every 78 m, 2 to 8 m to either side of the route and 1 to 3 m over the
//! land; the second every 118 m, on the route and just over the land), and takes away a stage's
//! camera whose view the road's faces have changed, wherever the road's checkpoints (and those of
//! the stages near its ends) would otherwise be given a camera that cannot see them. Every camera
//! it lays stands on ground, off every wall, and sees the checkpoints it is given.

use super::BuildError;
use super::course::{
    CAMERA_FIRST, CAMERA_SECOND, CourseImage, FaceBytes, UNIT, dword, is_geometry, is_marker,
    set_dword,
};
use super::inspect::point_triangle_distance;
use super::land::Land;
use crate::cheap::{Map as HashMap, Set as HashSet};
use std::ops::Range;

/// The metres of route beyond a road's ends whose checkpoints are looked after: the farthest a
/// camera that serves a checkpoint of the road is found in the stage beside it.
const REACH: f64 = 150.0;
/// The metres beyond the looked-after route in which faces and cameras are taken into account.
const MARGIN: f64 = 220.0;
/// The side of a square of the grid the faces are kept in, in metres.
const SQUARE: f64 = 16.0;
/// How far above the road a checkpoint's car is looked at, in metres (the car's roof, about).
const CAR_HEIGHT: f64 = 1.0;
/// The metres from a camera, and from the car, within which a face does not hide the car (the
/// face the camera stands on, the road under the car).
const NEAR_CLEAR: f64 = 1.2;
/// How near a wall a camera may stand, in metres.
const WALL_CLEAR: f64 = 0.8;
/// How far a camera on the roadside may stand above or below the road's height, in metres.
const MOST_RISE: f64 = 3.0;
/// How far a camera on the route may stand from the road's height, in metres.
const MOST_ON_ROUTE_RISE: f64 = 0.6;
/// How much of the land a face is level enough to be taken for (its normal's vertical share).
const LEVEL: f64 = crate::land::LAND_STEEPNESS;
/// The camera's rise at the most (the height bias of the views, in metres) and the distance in
/// metres at which it reaches it.
const BIAS: f64 = 8.0;
const BIAS_DISTANCE: f64 = 64.0;
/// How many rounds of mending a road gets.
const ROUNDS: usize = 24;
/// A camera of the stages is counted buried when the road's land is higher than it by this many
/// metres.
const BURIED: f64 = 0.15;

/// How one set of cameras is laid.
struct SetSpec {
    kind: u8,
    /// The metres between two cameras along the route.
    spacing: f64,
    /// The metres from a checkpoint (on the plan) to its nearest camera past which it is given
    /// another.
    far: f64,
    /// The metres to the side of the route, in the order they are tried (negative: the right).
    sides: &'static [f64],
    /// The metres over the land, in the order they are tried.
    heights: &'static [f64],
}

const SETS: [SetSpec; 2] = [
    SetSpec {
        kind: CAMERA_FIRST,
        spacing: 78.0,
        far: 52.0,
        sides: &[4.5, -4.5, 3.0, -3.0, 6.0, -6.0, 2.5, -2.5, 8.0, -8.0],
        heights: &[2.0, 1.0, 3.0],
    },
    SetSpec {
        kind: CAMERA_SECOND,
        spacing: 118.0,
        far: 78.0,
        sides: &[0.0],
        heights: &[0.06],
    },
];

/// What was done to one set along one road.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetReport {
    /// The cameras laid.
    pub added: usize,
    /// The stages' cameras taken away.
    pub removed: usize,
    /// The checkpoints that still have no camera that sees them.
    pub unseen: usize,
}

/// What was done to the whole rally.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// By road, for each of the two sets.
    pub roads: Vec<[SetReport; 2]>,
}

impl Report {
    /// The cameras laid and taken away over the whole rally, and the checkpoints left unseen.
    pub fn totals(&self) -> SetReport {
        let mut all = SetReport::default();
        for set in self.roads.iter().flatten() {
            all.added += set.added;
            all.removed += set.removed;
            all.unseen += set.unseen;
        }
        all
    }
}

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}

fn metres(p: [i32; 3]) -> V {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn flat_distance(a: V, b: V) -> f64 {
    crate::maths::hypot(a[0] - b[0], a[2] - b[2])
}

fn square_of(v: f64) -> i32 {
    (v / SQUARE).floor() as i32
}

/// A triangle of a face.
#[derive(Clone, Copy)]
struct Tri {
    p: [V; 3],
    /// Whether the builder made the face.
    made: bool,
    /// Whether it is level enough to be land.
    level: bool,
}

/// The triangles near a road, found by place in the plan.
struct Solids {
    tris: Vec<Tri>,
    squares: HashMap<(i32, i32), Vec<u32>>,
    /// The level triangles of all the faces, for the height of the land.
    land: Land,
    /// The level triangles of the builder's faces alone.
    made_land: Land,
}

impl Solids {
    /// The triangles of the faces that lie within `reach` metres of `route`'s points.
    fn near(faces: &[SceneFace], route: &[V], reach: f64) -> Solids {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in route {
            for (k, axis) in [0, 2].into_iter().enumerate() {
                low[k] = low[k].min(p[axis] - reach);
                high[k] = high[k].max(p[axis] + reach);
            }
        }
        let mut solids = Solids {
            tris: Vec::new(),
            squares: HashMap::default(),
            land: Land::default(),
            made_land: Land::default(),
        };
        // The faces' places in the plan, kept in squares to find the route's neighbours quickly.
        let mut near_route: HashSet<(i32, i32)> = HashSet::default();
        let steps = (reach / SQUARE).ceil() as i32;
        for p in route {
            let (cx, cz) = (square_of(p[0]), square_of(p[2]));
            for dx in -steps..=steps {
                for dz in -steps..=steps {
                    near_route.insert((cx + dx, cz + dz));
                }
            }
        }
        for &(units, made) in faces {
            let corners = units.map(metres);
            let c = corners[0];
            if c[0] < low[0] || c[0] > high[0] || c[2] < low[1] || c[2] > high[1] {
                continue;
            }
            if !near_route.contains(&(square_of(c[0]), square_of(c[2]))) {
                continue;
            }
            let quad = [corners[0], corners[1], corners[2], corners[3]];
            for t in [[0, 1, 2], [3, 2, 1]] {
                let p = [quad[t[0]], quad[t[1]], quad[t[2]]];
                let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                let size = length(n);
                if size < 1e-6 {
                    continue;
                }
                let level = n[1].abs() / size >= LEVEL;
                solids.add(Tri { p, made, level });
            }
            solids.land.add_face(&units);
            if made {
                solids.made_land.add_face(&units);
            }
        }
        solids
    }

    fn add(&mut self, tri: Tri) {
        let id = self.tris.len() as u32;
        let axis = |k: usize| tri.p.map(|c| c[k]);
        let range = |k: usize| {
            let v = axis(k);
            (
                square_of(v.iter().copied().fold(f64::MAX, f64::min)),
                square_of(v.iter().copied().fold(f64::MIN, f64::max)),
            )
        };
        let ((x0, x1), (z0, z1)) = (range(0), range(2));
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.squares.entry((x, z)).or_default().push(id);
            }
        }
        self.tris.push(tri);
    }

    /// The triangles in the squares the segment from `a` to `b` passes through.
    fn along(&self, a: V, b: V) -> Vec<u32> {
        let len = flat_distance(a, b);
        let steps = ((len / (SQUARE / 4.0)).ceil() as usize).max(1);
        let mut seen: HashSet<(i32, i32)> = HashSet::default();
        let mut ids: Vec<u32> = Vec::new();
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let at = (
                square_of(a[0] + (b[0] - a[0]) * t),
                square_of(a[2] + (b[2] - a[2]) * t),
            );
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let square = (at.0 + dx, at.1 + dz);
                    if seen.insert(square)
                        && let Some(list) = self.squares.get(&square)
                    {
                        ids.extend(list);
                    }
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Whether a face stands between `from` and `to` (nearer either end than `NEAR_CLEAR` does
    /// not count). With `only_made` the faces the builder made alone count.
    fn blocked(&self, from: V, to: V, only_made: bool) -> bool {
        let d = sub(to, from);
        let total = length(d);
        if total < 2.0 * NEAR_CLEAR {
            return false;
        }
        let (lo, hi) = (NEAR_CLEAR / total, 1.0 - NEAR_CLEAR / total);
        self.along(from, to).into_iter().any(|id| {
            let tri = &self.tris[id as usize];
            (!only_made || tri.made)
                && segment_hit(from, d, &tri.p).is_some_and(|t| t > lo && t < hi)
        })
    }

    /// Whether a wall stands within `WALL_CLEAR` of the place.
    fn near_wall(&self, at: V) -> bool {
        self.squares
            .get(&(square_of(at[0]), square_of(at[2])))
            .is_some_and(|list| {
                list.iter().any(|&id| {
                    let tri = &self.tris[id as usize];
                    !tri.level
                        && point_triangle_distance(at, tri.p[0], tri.p[1], tri.p[2]) < WALL_CLEAR
                })
            })
    }
}

/// The parameter along the segment `from` + t * `d` (t in 0 to 1) at which it crosses the
/// triangle, if it does (Moeller and Trumbore).
fn segment_hit(from: V, d: V, tri: &[V; 3]) -> Option<f64> {
    let (e1, e2) = (sub(tri[1], tri[0]), sub(tri[2], tri[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(from, tri[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, q) * inv;
    (0.0..=1.0).contains(&t).then_some(t)
}

/// A face's corners in the course's units (a triangle's fourth corner repeats its third).
fn face_units(image: &CourseImage, face: &FaceBytes) -> [[i32; 3]; 4] {
    let corner = |k: usize| {
        let n = dword(face, 4 + 4 * k) as usize;
        image.points.get(n).copied()
    };
    let first = corner(0).unwrap_or_default();
    let second = corner(1).unwrap_or(first);
    let third = corner(2).unwrap_or(second);
    [first, second, third, corner(3).unwrap_or(third)]
}

/// The route's places, and how far along it each lies.
struct Route {
    places: Vec<V>,
    along: Vec<f64>,
}

impl Route {
    /// The place `s` metres along the route and the unit vector across it (to its left) there.
    fn at(&self, s: f64) -> (V, V) {
        let last = self.places.len() - 1;
        let s = s.clamp(0.0, self.along[last]);
        let k = self.along.partition_point(|&a| a <= s).clamp(1, last);
        let (a, b) = (self.places[k - 1], self.places[k]);
        let span = (self.along[k] - self.along[k - 1]).max(1e-9);
        let t = ((s - self.along[k - 1]) / span).clamp(0.0, 1.0);
        let place = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let size = crate::maths::hypot(dx, dz).max(1e-9);
        (place, [-dz / size, 0.0, dx / size])
    }
}

/// A camera, a stage's or laid here.
#[derive(Clone, Copy)]
struct Camera {
    /// The face of a stage's camera.
    face: Option<usize>,
    at: V,
}

impl Camera {
    fn is_stage(&self) -> bool {
        self.face.is_some()
    }
}

/// Which place in a rally's cameras a number hashes to: the same on every machine.
fn hash(x: f64, z: f64) -> u32 {
    let a = (x * 16.0).round() as i64 as u64;
    let b = (z * 16.0).round() as i64 as u64;
    let h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    (h >> 33) as u32
}

/// One road's work on one set.
struct Mending<'a> {
    spec: &'a SetSpec,
    route: &'a Route,
    solids: &'a Solids,
    /// The route's checkpoints that are looked after.
    zone: Range<usize>,
    cameras: Vec<Camera>,
    alive: Vec<bool>,
}

impl Mending<'_> {
    fn nearest(&self, c: usize) -> Option<(usize, f64)> {
        let from = self.route.places[c];
        self.cameras
            .iter()
            .enumerate()
            .filter(|(k, _)| self.alive[*k])
            .map(|(k, cam)| (k, flat_distance(cam.at, from)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether the camera can stand where it is (not under the road's land: a stage's camera only
    /// if the builder's land is over it) and sees checkpoint `c`, as each of the views the game
    /// has places it (it raises the camera by nothing, by a share of the bias, or by what is left
    /// of the bias).
    fn sees(&self, cam: &Camera, c: usize) -> bool {
        let only_made = cam.is_stage();
        let top = if only_made {
            self.solids.made_land.top(cam.at[0], cam.at[2])
        } else {
            self.solids.land.top(cam.at[0], cam.at[2])
        };
        if top.is_some_and(|t| t > cam.at[1] + BURIED) {
            return false;
        }
        let car = {
            let p = self.route.places[c];
            [p[0], p[1] + CAR_HEIGHT, p[2]]
        };
        let share = (flat_distance(cam.at, car) / BIAS_DISTANCE).min(1.0);
        [0.0, BIAS * share, BIAS * (1.0 - share)]
            .into_iter()
            .all(|rise| {
                let from = [cam.at[0], cam.at[1] + rise, cam.at[2]];
                !self.solids.blocked(from, car, only_made)
            })
    }

    /// A camera for checkpoint `c`, nearer to it than `than` metres, that stands on ground off
    /// the walls and sees it, and if there is a place the route about it as well.
    fn find(&self, c: usize, than: f64) -> Option<Camera> {
        let s0 = self.route.along[c];
        let about: Vec<usize> = (c.saturating_sub(4)..=(c + 8).min(self.route.places.len() - 1))
            .step_by(2)
            .collect();
        let mut only_this = None;
        for share in [0.4, 0.3, 0.5, 0.2, 0.6, 0.1, 0.7, 0.0] {
            let (place, across) = self.route.at(s0 + share * self.spec.spacing);
            let flip = hash(place[0], place[2]) as usize;
            for side in 0..self.spec.sides.len() {
                let side = self.spec.sides[(side + flip) % self.spec.sides.len()];
                let x = place[0] + across[0] * side;
                let z = place[2] + across[2] * side;
                let Some(top) = self.solids.land.top(x, z) else {
                    continue;
                };
                let rise = if side == 0.0 {
                    MOST_ON_ROUTE_RISE
                } else {
                    MOST_RISE
                };
                if (top - place[1]).abs() > rise {
                    continue;
                }
                for height in self.spec.heights {
                    let at = [x, top + height, z];
                    let near = flat_distance(at, self.route.places[c]) < than.min(self.spec.far);
                    if !near || self.solids.near_wall(at) {
                        continue;
                    }
                    let camera = Camera { face: None, at };
                    if !self.sees(&camera, c) {
                        continue;
                    }
                    if about.iter().all(|&r| self.sees(&camera, r)) {
                        return Some(camera);
                    }
                    only_this.get_or_insert(camera);
                }
            }
        }
        only_this
    }

    /// Mends the zone: a checkpoint whose nearest camera is far or cannot see it is given a camera
    /// of its own; a camera that cannot see the checkpoint it is nearest to, and for which there
    /// is no place for another, is taken away. Gives the checkpoints left without a camera that
    /// sees them.
    fn mend(&mut self) -> usize {
        for _ in 0..ROUNDS {
            let mut changed = false;
            for c in self.zone.clone() {
                let nearest = self.nearest(c);
                let (far, hidden) = match nearest {
                    None => (true, None),
                    Some((k, d)) => (
                        d > self.spec.far,
                        (!self.sees(&self.cameras[k], c)).then_some(k),
                    ),
                };
                if !far && hidden.is_none() {
                    continue;
                }
                let than = nearest.map_or(f64::MAX, |(_, d)| d);
                if let Some(camera) = self.find(c, than) {
                    self.cameras.push(camera);
                    self.alive.push(true);
                    changed = true;
                } else if let Some(k) = hidden {
                    self.alive[k] = false;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.zone
            .clone()
            .filter(|&c| {
                self.nearest(c)
                    .is_none_or(|(k, d)| d > self.spec.far || !self.sees(&self.cameras[k], c))
            })
            .count()
    }
}

/// The most common bytes of the faces of a marker kind, with the place and the named face left
/// open: what a camera laid is copied from.
fn template(image: &CourseImage, kind: u8) -> Option<FaceBytes> {
    let mut counts: HashMap<FaceBytes, (usize, usize)> = HashMap::default();
    for (n, face) in image.faces.iter().enumerate() {
        if is_marker(face, kind) {
            let mut bytes = *face;
            set_dword(&mut bytes, 4, 0);
            set_dword(&mut bytes, 0x3C, 0);
            let entry = counts.entry(bytes).or_insert((0, n));
            entry.0 += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, (count, first))| (*count, usize::MAX - first))
        .map(|(bytes, _)| bytes)
}

/// A drawn face of a course as the camera rule sees it: its corners in the course's units (a
/// triangle's fourth corner repeats its third) and whether the builder made it.
pub type SceneFace = ([[i32; 3]; 4], bool);

/// A course as the camera rule sees it: its drawn faces, and the places (in the course's units) of
/// the cameras it has of each set, `None` for a set it has no camera of (none is laid for it).
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub faces: Vec<SceneFace>,
    pub cameras: [Option<Vec<[i32; 3]>>; 2],
}

/// What the rule does to a course's cameras.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    pub report: Report,
    /// Of each set, the cameras of `Scene::cameras` taken away, by their place in its list.
    pub removed: [Vec<usize>; 2],
    /// The cameras laid, in order: the set (0 for `CAMERA_FIRST`, 1 for `CAMERA_SECOND`), the
    /// place in the course's units and the checkpoint (its place in the route) whose ground it
    /// names.
    pub laid: Vec<(usize, [i32; 3], usize)>,
}

/// The cameras of each road of a route (`route`: the checkpoints' places in the course's units, in
/// order; `roads`: ranges of the route's checkpoints) laid along it as the stages lay theirs, and
/// the scene's cameras taken away whose view the roads have changed (a camera the builder's faces
/// bury or hide from the checkpoints it serves; the faces the builder did not make count only for
/// the cameras laid here). The one rule of the replay cameras for every road a builder lays: the
/// connected rally's (`lay`) and the stage editor's road lines.
pub fn place(scene: &Scene, route: &[[i32; 3]], roads: &[Range<usize>]) -> Placed {
    let places: Vec<V> = route.iter().map(|&p| metres(p)).collect();
    let mut along = vec![0.0; places.len()];
    for k in 1..places.len() {
        along[k] = along[k - 1] + length(sub(places[k], places[k - 1]));
    }
    let whole = Route { places, along };
    let mut placed = Placed::default();
    let mut gone: [HashSet<usize>; 2] = Default::default();
    for road in roads {
        if road.is_empty() {
            placed.report.roads.push(Default::default());
            continue;
        }
        let s_from = whole.along[road.start] - REACH;
        let s_to = whole.along[road.end - 1] + REACH;
        let zone_start = whole.along.partition_point(|&a| a < s_from);
        let zone_end = whole.along.partition_point(|&a| a <= s_to);
        let zone = zone_start..zone_end;
        let near: Vec<V> = whole.places[zone.clone()].to_vec();
        let solids = Solids::near(&scene.faces, &near, MARGIN);
        let mut done = [SetReport::default(); 2];
        for (set, spec) in SETS.iter().enumerate() {
            let Some(stage_cameras) = &scene.cameras[set] else {
                continue;
            };
            let cameras: Vec<Camera> = stage_cameras
                .iter()
                .enumerate()
                .map(|(n, &at)| Camera {
                    face: Some(n),
                    at: metres(at),
                })
                .filter(|cam| {
                    near.iter()
                        .any(|&p| flat_distance(p, cam.at) < MARGIN - REACH + 100.0)
                })
                .collect();
            let first_new = cameras.len();
            let alive = vec![true; cameras.len()];
            let mut mending = Mending {
                spec,
                route: &whole,
                solids: &solids,
                zone: zone.clone(),
                cameras,
                alive,
            };
            done[set].unseen = mending.mend();
            for (k, cam) in mending.cameras.iter().enumerate() {
                if k < first_new {
                    if !mending.alive[k] {
                        gone[set].insert(cam.face.unwrap_or_default());
                        done[set].removed += 1;
                    }
                } else if mending.alive[k] {
                    // The checkpoint the camera is the nearest of names its ground.
                    let at = (zone_start..zone_end)
                        .min_by(|&a, &b| {
                            flat_distance(whole.places[a], cam.at)
                                .total_cmp(&flat_distance(whole.places[b], cam.at))
                        })
                        .unwrap_or(zone_start);
                    let units = cam
                        .at
                        .map(|v| (v * f64::from(UNIT)).round().clamp(-2.0e9, 2.0e9) as i32);
                    placed.laid.push((set, units, at));
                    done[set].added += 1;
                }
            }
        }
        placed.report.roads.push(done);
    }
    placed.removed = gone.map(|set| {
        let mut list: Vec<usize> = set.into_iter().collect();
        list.sort_unstable();
        list
    });
    placed
}

/// Lays the cameras of each road of the route `route` (the checkpoints' faces in order) whose
/// checkpoints are `roads` (ranges of the route's numbers), and takes away the stages' cameras
/// the roads have changed (`place`). `made` says of each face number whether the builder made the
/// face. A camera laid is a copy of the course's most common camera of its set, naming the ground
/// its checkpoint names. The faces' numbers change (a camera taken away), so the route's are not
/// good after it.
pub fn lay(
    image: &mut CourseImage,
    route: &[usize],
    roads: &[Range<usize>],
    made: &[bool],
) -> Result<Report, BuildError> {
    let templates = SETS.map(|spec| template(image, spec.kind));
    let numbers: [Vec<usize>; 2] = SETS.map(|spec| {
        (0..image.faces.len())
            .filter(|&n| is_marker(&image.faces[n], spec.kind))
            .collect()
    });
    let scene = Scene {
        faces: image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, face)| is_geometry(face))
            .map(|(n, face)| {
                (
                    face_units(image, face),
                    made.get(n).copied().unwrap_or(true),
                )
            })
            .collect(),
        cameras: [0, 1].map(|set| {
            templates[set].map(|_| {
                numbers[set]
                    .iter()
                    .map(|&n| image.points[dword(&image.faces[n], 4) as usize])
                    .collect()
            })
        }),
    };
    let places: Vec<[i32; 3]> = route.iter().map(|&f| image.marker_place(f)).collect();
    let placed = place(&scene, &places, roads);
    for &(set, at, checkpoint) in &placed.laid {
        let Some(mut face) = templates[set] else {
            continue;
        };
        let named = dword(&image.faces[route[checkpoint]], 0x3C);
        let point = image.points.len() as u32;
        image.points.push(at);
        set_dword(&mut face, 4, point);
        set_dword(&mut face, 0x3C, named);
        image.faces.push(face);
    }
    let gone: HashSet<usize> = placed
        .removed
        .iter()
        .zip(&numbers)
        .flat_map(|(removed, numbers)| removed.iter().map(|&k| numbers[k]))
        .collect();
    if !gone.is_empty() {
        image.retain_faces(|n, _| !gone.contains(&n));
    }
    Ok(placed.report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_meets_a_triangle_across_it_only() {
        let tri = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 10.0]];
        let down = segment_hit([2.0, 5.0, 2.0], [0.0, -10.0, 0.0], &tri);
        assert_eq!(down, Some(0.5));
        assert_eq!(segment_hit([2.0, 5.0, 2.0], [0.0, -4.0, 0.0], &tri), None);
        assert_eq!(segment_hit([20.0, 5.0, 2.0], [0.0, -10.0, 0.0], &tri), None);
    }

    use crate::course::{FACE, MARKER, tests::straight};

    /// The road of the test courses: the checkpoints 100 to 159.
    const ROAD: std::ops::Range<usize> = 100..160;

    /// A camera marker of `kind` at the place (metres).
    fn camera(image: &mut CourseImage, kind: u8, at: V) -> usize {
        let mut marker = [0u8; FACE];
        marker[0] = MARKER;
        marker[1] = kind;
        let point = image.points.len() as u32;
        image.points.push(at.map(|v| (v * f64::from(UNIT)) as i32));
        set_dword(&mut marker, 4, point);
        image.faces.push(marker);
        image.faces.len() - 1
    }

    /// The route's places of a straight course of `n` checkpoints.
    fn places(image: &CourseImage, n: usize) -> Vec<V> {
        (0..n).map(|k| metres(image.marker_place(n + k))).collect()
    }

    /// A straight course of 300 checkpoints (the faces `300 ..= 599`) whose stages' cameras of both
    /// sets stand every 100 m beside the route, except along the road, the checkpoints 100 .. 160.
    fn course_with_a_road() -> (CourseImage, Vec<usize>) {
        let mut image = straight(300, 0, 0);
        for step in (0..2400).step_by(100) {
            let x = f64::from(step);
            if (800.0..1280.0).contains(&x) {
                continue;
            }
            camera(&mut image, CAMERA_FIRST, [x, 52.0, 3.0]);
            camera(&mut image, CAMERA_SECOND, [x + 40.0, 50.06, 0.0]);
        }
        let route: Vec<usize> = (300..600).collect();
        (image, route)
    }

    fn laid(image: &CourseImage, kind: u8) -> Vec<V> {
        image
            .faces
            .iter()
            .filter(|f| is_marker(f, kind))
            .map(|f| metres(image.points[dword(f, 4) as usize]))
            .collect()
    }

    #[test]
    fn every_checkpoint_of_a_road_has_a_camera_near_it_standing_on_the_ground() {
        let (mut image, route) = course_with_a_road();
        let made = vec![true; image.faces.len()];
        let before = [CAMERA_FIRST, CAMERA_SECOND].map(|k| laid(&image, k).len());
        let report = lay(&mut image, &route, std::slice::from_ref(&ROAD), &made).unwrap();
        let totals = report.totals();
        assert_eq!(totals.removed, 0);
        assert_eq!(totals.unseen, 0);
        let places = places(&image, 300);
        for (spec, before) in SETS.iter().zip(before) {
            let cameras = laid(&image, spec.kind);
            assert!(cameras.len() > before, "cameras laid along the road");
            for (c, place) in places.iter().enumerate().take(160).skip(100) {
                let near = cameras
                    .iter()
                    .map(|&at| flat_distance(at, *place))
                    .fold(f64::MAX, f64::min);
                assert!(near <= spec.far, "checkpoint {c}: {near} m from a camera");
            }
            for &at in cameras.iter().filter(|at| (800.0..1280.0).contains(&at[0])) {
                // On the ground of the course (50 m), the height of the set, off the route as far
                // as the set stands.
                let over = at[1] - 50.0;
                let most_side = spec.sides.iter().fold(0.0f64, |m, s| m.max(s.abs()));
                assert!(
                    spec.heights.iter().any(|h| (over - h).abs() < 1e-3),
                    "{over} m over the land"
                );
                assert!(at[2].abs() <= most_side + 1e-3, "{} m to the side", at[2]);
            }
        }
        // The second set stands on the route.
        assert!(
            laid(&image, CAMERA_SECOND)
                .iter()
                .filter(|at| (800.0..1280.0).contains(&at[0]))
                .all(|at| at[2].abs() < 1e-3)
        );
    }

    #[test]
    fn a_stage_camera_under_the_roads_land_is_taken_away() {
        let (mut image, route) = course_with_a_road();
        let buried = camera(&mut image, CAMERA_FIRST, [1000.0, 47.0, 0.0]);
        let made = vec![true; image.faces.len()];
        let report = lay(&mut image, &route, std::slice::from_ref(&ROAD), &made).unwrap();
        assert_eq!(report.roads[0][0].removed, 1);
        assert!(
            laid(&image, CAMERA_FIRST)
                .iter()
                .all(|at| at[1] > 49.0 || !(990.0..1010.0).contains(&at[0])),
            "the buried camera {buried} is gone"
        );
    }

    #[test]
    fn a_course_without_cameras_gets_none() {
        let mut image = straight(300, 0, 0);
        let route: Vec<usize> = (300..600).collect();
        let made = vec![true; image.faces.len()];
        let faces = image.faces.len();
        let report = lay(&mut image, &route, std::slice::from_ref(&ROAD), &made).unwrap();
        assert_eq!(image.faces.len(), faces);
        assert_eq!(report.totals(), SetReport::default());
    }

    #[test]
    fn a_set_over_the_games_old_list_keeps_every_camera() {
        let (mut image, route) = course_with_a_road();
        for k in 0..2100 {
            camera(
                &mut image,
                CAMERA_FIRST,
                [5000.0 + f64::from(k), 52.0, 900.0],
            );
        }
        let before = laid(&image, CAMERA_FIRST).len();
        let made = vec![true; image.faces.len()];
        let report = lay(&mut image, &route, std::slice::from_ref(&ROAD), &made).unwrap();
        // Nothing is given up for a list's length: the game's tables are sized from the course.
        assert!(laid(&image, CAMERA_FIRST).len() >= before - report.totals().removed);
        assert!(laid(&image, CAMERA_FIRST).len() > 0x800);
    }

    #[test]
    fn the_same_course_gets_the_same_cameras() {
        let (image, route) = course_with_a_road();
        let made = vec![true; image.faces.len()];
        let (mut a, mut b) = (image.clone(), image);
        lay(&mut a, &route, std::slice::from_ref(&ROAD), &made).unwrap();
        lay(&mut b, &route, std::slice::from_ref(&ROAD), &made).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn the_hash_is_the_same_each_time() {
        assert_eq!(hash(12.5, -40.25), hash(12.5, -40.25));
        assert_ne!(hash(12.5, -40.25), hash(12.5, -40.0));
    }
}
