//! The road network: the stage's road lines read into a graph before anything is laid.
//!
//! A *place* is where roads meet: centre lines cross, a road's end lies on another road, ends meet,
//! an end is attached to a road (`road_attach`), or a road simply ends (a dead end). A place has
//! *legs*, one for each way a road leaves it: a road passing through gives two, a road ending
//! there one. The legs say which road, which way along it, at which angle and whether it is the
//! road's end. The roads of a place are put in *claim order*: the main road first, then a road that
//! goes on through the place before one that ends there, and of two alike the older line (the lower
//! number); a place may name the road that runs through it, which goes first whatever the rule says
//! (`PlaceOverride`, kept by the lines file, keyed by a road and a way so that editing other lines
//! does not lose it). Only a road that goes on through the place can be named, and not where the
//! main road is: the main road always runs through.
//!
//! Places whose regions touch are one *patch*: the stretch of each road in which any band of it lies
//! on, or within the blend of, a band of another road, together with the outline of the stretches.
//! A road leaves a patch where nothing of another road reaches it any more.
//!
//! This only reads the lines: nothing here lays a face. Everything is worked out with the four
//! operations, square roots and the portable maths, so the same roads make the same network on
//! every machine.

use super::EditError;
use super::lines::Line;
use super::road_attach;
use super::road_junction::{END_MARGIN, REACH, SAMPLE, claim, polylines_meet, shared_stretch};
use super::road_line::{Prep, Road, V2, dist, sub};
use super::road_work::RoadWork;
use crate::math::portable;

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// Crossings of roads this near one another (metres) are one place.
const MERGE: f64 = 1.5;
/// Two road ends this near one another (metres) meet.
const END_JOIN: f64 = 1.0;
/// A way this near a road's end (metres) is the end.
const END_EPS: f64 = 0.05;
/// Sightings of one road in one place this near along the road (metres) are one passage.
const SAME_PASS: f64 = 3.0;
/// A road that crosses itself only does so where its two ways are this far apart (metres): nearer is
/// the road's own bend.
const LOOP_APART: f64 = 20.0;
/// The stretch the road's bands are blended over beyond where they meet, in metres.
pub const BLEND: f64 = 8.0;
/// The least sine of the angle two roads meet at that the stretch is worked out with: a shallower
/// meeting is taken as this (about 1.7 degrees).
const LEAST_SINE: f64 = 0.03;
/// A place is the one an override names when it is this near (metres) the way the override gives.
pub(super) const KEY_MATCH: f64 = 2.0;
/// The steps the outline of a stretch is made in, at the most, in metres.
const OUTLINE_STEP: f64 = 2.0;

/// One sampling of a road: the way along it and what is there.
#[derive(Clone, Copy, Debug)]
struct Sample {
    way: f64,
    at: V2,
    tangent: V2,
    /// The width the road's claim reaches each side of the middle (road, sidewalk and verge).
    claim: f64,
}

/// What a road's end is attached to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attached {
    /// The line number of the road.
    pub road: u32,
    /// The way along it, in metres.
    pub way: f64,
}

/// A road as the network reads it.
#[derive(Clone, Debug)]
pub struct NetRoad {
    pub id: u32,
    pub main: bool,
    pub length: f64,
    /// Samples from `REACH` before the start to `REACH` past the end, a metre apart.
    samples: Vec<Sample>,
    /// What the start and the end are attached to.
    pub attached: [Option<Attached>; 2],
}

impl NetRoad {
    /// A road from the preparation of its line.
    ///
    /// `hosts` are the preparations of the roads, to find the way along a road its attached
    /// ends are anchored at.
    pub(super) fn of(prep: &Prep, line: &Line, hosts: &[Prep]) -> Self {
        let mut attached = [None, None];
        let last = line.points.len().saturating_sub(1);
        for (k, a) in road_attach::ends(line) {
            // A road that is not there (or has not the point) leaves the end unattached: the
            // attachment is refused where it is resolved.
            let Some(at_point) = hosts
                .iter()
                .find(|h| h.id == a.road)
                .and_then(|h| h.centre.point_ways().get(a.point as usize).copied())
            else {
                continue;
            };
            attached[usize::from(k != 0 && k == last)] = Some(Attached {
                road: a.road,
                way: at_point + f64::from(a.from) / MM,
            });
        }
        let samples = super::road_junction::sample(prep, -REACH, prep.length + REACH)
            .into_iter()
            .map(|(way, at)| Sample {
                way,
                at,
                tangent: prep.centre.tangent(way.clamp(0.0, prep.length)),
                claim: claim(prep, way.clamp(0.0, prep.length)),
            })
            .collect();
        Self {
            id: prep.id,
            main: prep.road.main,
            length: prep.length,
            samples,
            attached,
        }
    }

    /// A road from its centre line given as a polyline of metres (a test's or a tool's road): the
    /// claim is the same everywhere. It is sampled a metre apart and taken on straight beyond its
    /// ends.
    pub fn from_polyline(id: u32, main: bool, points: &[V2], claim: f64) -> Self {
        let mut ways = vec![0.0];
        for pair in points.windows(2) {
            ways.push(ways[ways.len() - 1] + dist(pair[0], pair[1]));
        }
        let length = ways.last().copied().unwrap_or(0.0);
        let at = |s: f64| -> V2 {
            if s <= 0.0 || points.len() < 2 {
                let d = unit_of(sub(points[1], points[0]));
                return [points[0][0] + d[0] * s, points[0][1] + d[1] * s];
            }
            if s >= length {
                let n = points.len();
                let d = unit_of(sub(points[n - 1], points[n - 2]));
                let over = s - length;
                return [
                    points[n - 1][0] + d[0] * over,
                    points[n - 1][1] + d[1] * over,
                ];
            }
            let i = ways.partition_point(|&w| w <= s).max(1);
            let t = (s - ways[i - 1]) / (ways[i] - ways[i - 1]);
            let (p, q) = (points[i - 1], points[i]);
            [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
        };
        let count = ((length + 2.0 * REACH) / SAMPLE).ceil() as usize;
        let mut samples = Vec::with_capacity(count + 1);
        for k in 0..=count {
            let way = (-REACH + k as f64 * SAMPLE).min(length + REACH);
            let tangent = unit_of(sub(at(way + 0.5), at(way - 0.5)));
            samples.push(Sample {
                way,
                at: at(way),
                tangent,
                claim,
            });
        }
        Self {
            id,
            main,
            length,
            samples,
            attached: [None, None],
        }
    }

    /// The road attached at its start or its end (`end` 0 or 1) to `to`.
    pub fn attach(mut self, end: usize, to: Attached) -> Self {
        self.attached[end] = Some(to);
        self
    }

    fn polyline(&self) -> Vec<(f64, V2)> {
        self.samples.iter().map(|s| (s.way, s.at)).collect()
    }

    /// The sample nearest to `way`.
    fn near(&self, way: f64) -> &Sample {
        let i = self
            .samples
            .partition_point(|s| s.way < way)
            .min(self.samples.len() - 1);
        let before = i.saturating_sub(1);
        if (self.samples[i].way - way).abs() <= (self.samples[before].way - way).abs() {
            &self.samples[i]
        } else {
            &self.samples[before]
        }
    }

    /// The place `way` metres along the road.
    fn at(&self, way: f64) -> V2 {
        let i = self
            .samples
            .partition_point(|s| s.way <= way)
            .clamp(1, self.samples.len() - 1);
        let (a, b) = (&self.samples[i - 1], &self.samples[i]);
        let t = ((way - a.way) / (b.way - a.way)).clamp(0.0, 1.0);
        [
            a.at[0] + (b.at[0] - a.at[0]) * t,
            a.at[1] + (b.at[1] - a.at[1]) * t,
        ]
    }
}

fn unit_of(v: V2) -> V2 {
    let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if n == 0.0 {
        [1.0, 0.0]
    } else {
        [v[0] / n, v[1] / n]
    }
}

/// Where a road ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadEnd {
    Start,
    Finish,
}

/// One way a road leaves a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// The line number of the road.
    pub road: u32,
    /// Whether the leg runs the way the road's line runs (towards its end).
    pub forward: bool,
    /// The way along the road the place is at, in metres.
    pub way: f64,
    /// The direction the leg leaves in, in degrees from the x axis towards the z axis, from 0 up to
    /// 360.
    pub angle: f64,
    /// The end of the road this leg is, when the road ends at the place.
    pub end: Option<RoadEnd>,
    /// Whether the end is attached to the other road by the line (`road_attach`).
    pub attached: bool,
    /// The place of the leg's road in the claim order (0 the strongest).
    pub order: usize,
}

/// A stretch of a road, as ways along it in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub road: u32,
    pub from: f64,
    pub to: f64,
}

/// What names a place in a lines file: a road and a way along it, in millimetres. The road is the
/// lowest line number of those at the place and the way is where the place is along it, so that
/// editing the other lines does not move the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceKey {
    pub road: u32,
    pub way_mm: i32,
}

impl PlaceKey {
    /// Whether `other` names the same place: the same road and a way within `KEY_MATCH` of it.
    pub fn is_place_of(&self, other: PlaceKey) -> bool {
        self.road == other.road && (f64::from(self.way_mm - other.way_mm) / MM).abs() <= KEY_MATCH
    }
}

/// `told` with the place `at` told that `runs_through` runs through it (replacing what it was told
/// before), or, with none, left to the claim order again.
pub fn told_place(
    told: &[PlaceOverride],
    at: PlaceKey,
    runs_through: Option<u32>,
) -> Vec<PlaceOverride> {
    let mut out: Vec<PlaceOverride> = told
        .iter()
        .copied()
        .filter(|o| !o.at.is_place_of(at))
        .collect();
    if let Some(runs_through) = runs_through {
        out.push(PlaceOverride { at, runs_through });
    }
    out
}

/// What a place is told: the road that runs through it, whatever the order says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceOverride {
    pub at: PlaceKey,
    pub runs_through: u32,
}

/// A place where roads meet or end.
#[derive(Clone, Debug)]
pub struct Place {
    pub at: V2,
    pub key: PlaceKey,
    /// The legs, by angle.
    pub legs: Vec<Leg>,
    /// The roads in claim order, strongest first (each once).
    pub order: Vec<u32>,
    /// The road the place was told runs through it, when it was told and the road is at the place.
    pub runs_through: Option<u32>,
    /// The stretch of each road that is the place's own (with the blend), as the roads' bands reach.
    pub stretches: Vec<Stretch>,
}

impl Place {
    /// What the place is called, by its legs.
    pub fn name(&self) -> String {
        match self.legs.len() {
            0 | 1 => "dead end".to_owned(),
            2 => "join".to_owned(),
            3 => "three-way".to_owned(),
            4 => "four-way".to_owned(),
            n => format!("{n}-way"),
        }
    }

    /// The least angle between two neighbouring legs, in degrees (360 with fewer than two legs).
    pub fn narrowest(&self) -> f64 {
        let n = self.legs.len();
        if n < 2 {
            return 360.0;
        }
        (0..n)
            .map(|k| {
                let next = self.legs[(k + 1) % n].angle;
                let gap = next - self.legs[k].angle;
                if gap <= 0.0 { gap + 360.0 } else { gap }
            })
            .fold(360.0, f64::min)
    }

    /// Whether a road meets another here (else the place is a dead end).
    pub fn is_meeting(&self) -> bool {
        !self.stretches.is_empty()
    }
}

/// Places whose regions touch: the stretch of each road inside them and where it is.
#[derive(Clone, Debug)]
pub struct Patch {
    /// The places (numbers in `Network::places`).
    pub places: Vec<usize>,
    /// The stretches, a road's overlapping ones made one.
    pub stretches: Vec<Stretch>,
    /// The outline of each stretch (its claim's edges), in metres.
    pub outline: Vec<Vec<V2>>,
}

/// The network of a stage's roads.
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub places: Vec<Place>,
    pub patches: Vec<Patch>,
    /// The patch each place is in (none for a dead end).
    pub patch_of: Vec<Option<usize>>,
    /// The overrides (their numbers in the list given) no place took: the place is gone, or the
    /// road named is not at it, does not go on through it, or the main road is there.
    pub unmatched: Vec<usize>,
    /// Where each of `unmatched` was last seen (the way its key gives along its road), when the road
    /// is still there.
    pub unmatched_at: Vec<Option<V2>>,
}

/// The network of the roads of `roads` (the lines with their settings), with the places' overrides.
pub fn of_lines(
    roads: &[(&Line, Road)],
    overrides: &[PlaceOverride],
) -> Result<Network, EditError> {
    let mut preps = Vec::with_capacity(roads.len());
    for (line, road) in roads {
        preps.push(Prep::new(line, road).map_err(|e| e.on_line(line.id))?);
    }
    let nets: Vec<NetRoad> = preps
        .iter()
        .zip(roads)
        .map(|(prep, (line, _))| NetRoad::of(prep, line, &preps))
        .collect();
    Ok(Network::new(&nets, overrides))
}

/// A crossing, an end on a road, ends meeting or an attachment: two sightings at one place.
#[derive(Clone, Copy, Debug)]
struct Hit {
    a: (usize, f64),
    b: (usize, f64),
    at: V2,
}

/// A road at a place.
#[derive(Clone, Copy, Debug)]
struct Incidence {
    road: usize,
    way: f64,
    /// Whether the place is at the road's start (0), end (1), or along it (none).
    end: Option<usize>,
    attached: bool,
}

impl Network {
    pub fn new(roads: &[NetRoad], overrides: &[PlaceOverride]) -> Self {
        // (Work nobody watches is never cancelled.)
        Self::watched(roads, overrides, &RoadWork::new()).unwrap_or_default()
    }

    /// The network of `roads`, found while `work` is not cancelled (long roads take a while to
    /// search for the places they meet at).
    pub fn watched(
        roads: &[NetRoad],
        overrides: &[PlaceOverride],
        work: &RoadWork,
    ) -> Result<Self, EditError> {
        let hits = hits_of(roads, work)?;
        let mut places = places_of(roads, &hits);
        for place in &mut places {
            place.1.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        }
        let mut net = Network::default();
        let mut incidences = Vec::new();
        let mut placed: Vec<(Place, Vec<Incidence>)> = places
            .into_iter()
            .map(|(at, legs, inc)| {
                (
                    Place {
                        at,
                        key: PlaceKey { road: 0, way_mm: 0 },
                        legs,
                        order: Vec::new(),
                        runs_through: None,
                        stretches: Vec::new(),
                    },
                    inc,
                )
            })
            .collect();
        for (place, inc) in &mut placed {
            place.key = key_of(roads, inc);
        }
        placed.sort_by_key(|(p, _)| (p.key.road, p.key.way_mm));
        let mut taken = vec![false; overrides.len()];
        for (place, inc) in &mut placed {
            let told = overrides
                .iter()
                .enumerate()
                .find(|(_, o)| o.at.is_place_of(place.key));
            let runs = told
                .map(|(k, o)| (k, o.runs_through))
                .filter(|&(_, r)| can_run_through(roads, inc, r));
            if let Some((k, _)) = runs {
                taken[k] = true;
            }
            place.runs_through = runs.map(|(_, r)| r);
            order_place(roads, place, inc);
            place.stretches = stretches_of(roads, inc);
        }
        for (k, was) in taken.iter().enumerate() {
            if !was {
                net.unmatched.push(k);
                let key = overrides[k].at;
                net.unmatched_at.push(
                    roads
                        .iter()
                        .find(|r| r.id == key.road)
                        .map(|r| r.at((f64::from(key.way_mm) / MM).clamp(0.0, r.length))),
                );
            }
        }
        for (place, inc) in placed {
            net.places.push(place);
            incidences.push(inc);
        }
        net.patches_of(roads, &incidences);
        Ok(net)
    }

    fn patches_of(&mut self, roads: &[NetRoad], incidences: &[Vec<Incidence>]) {
        let n = self.places.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let meeting: Vec<usize> = (0..n).filter(|&k| self.places[k].is_meeting()).collect();
        let foot = |k: usize| {
            incidences[k]
                .iter()
                .map(|i| roads[i.road].near(i.way).claim)
                .fold(0.0, f64::max)
                + BLEND
        };
        for (x, &a) in meeting.iter().enumerate() {
            for &b in &meeting[x + 1..] {
                let touch_road = self.places[a].stretches.iter().any(|s| {
                    self.places[b]
                        .stretches
                        .iter()
                        .any(|t| s.road == t.road && s.from <= t.to && t.from <= s.to)
                });
                let near = dist(self.places[a].at, self.places[b].at) <= foot(a) + foot(b);
                if touch_road || near {
                    let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let mut patch_of = vec![None; n];
        for &k in &meeting {
            let r = root(&mut parent, k);
            let at = match self.patches.iter().position(|p| p.places[0] == r) {
                Some(at) => at,
                None => {
                    self.patches.push(Patch {
                        places: vec![r],
                        stretches: Vec::new(),
                        outline: Vec::new(),
                    });
                    self.patches.len() - 1
                }
            };
            if k != r {
                self.patches[at].places.push(k);
            }
            patch_of[k] = Some(at);
        }
        for patch in &mut self.patches {
            patch.places.sort_unstable();
            let mut all: Vec<Stretch> = patch
                .places
                .iter()
                .flat_map(|&k| self.places[k].stretches.iter().copied())
                .collect();
            all.sort_by(|a, b| a.road.cmp(&b.road).then(a.from.total_cmp(&b.from)));
            for s in all {
                match patch.stretches.last_mut() {
                    Some(last) if last.road == s.road && s.from <= last.to => {
                        last.to = last.to.max(s.to);
                    }
                    _ => patch.stretches.push(s),
                }
            }
            for s in &patch.stretches {
                if let Some(road) = roads.iter().find(|r| r.id == s.road) {
                    patch.outline.push(outline_of(road, s));
                }
            }
        }
        self.patches.sort_by_key(|p| p.places[0]);
        // The patch numbers changed with the sort: found again by the first place.
        for (k, slot) in patch_of.iter_mut().enumerate() {
            if self.places[k].is_meeting() {
                *slot = self.patches.iter().position(|p| p.places.contains(&k));
            }
        }
        self.patch_of = patch_of;
    }

    /// The place `key` names, when there is one.
    pub fn place_of(&self, key: PlaceKey) -> Option<usize> {
        self.places.iter().position(|p| p.key.is_place_of(key))
    }
}

fn root(parent: &mut [usize], mut k: usize) -> usize {
    while parent[k] != k {
        parent[k] = parent[parent[k]];
        k = parent[k];
    }
    k
}

/// The crossings, ends on roads, ends meeting and attachments of the roads.
fn hits_of(roads: &[NetRoad], work: &RoadWork) -> Result<Vec<Hit>, EditError> {
    let lines: Vec<Vec<(f64, V2)>> = roads.iter().map(NetRoad::polyline).collect();
    let mut hits = Vec::new();
    for i in 0..roads.len() {
        for j in i..roads.len() {
            // (Only a cancel stops the search; two lines it cannot work out meet nowhere.)
            let found = match polylines_meet(&lines[i], &lines[j], work) {
                Ok(found) => found,
                Err(why) if super::road_work::was_cancelled(&why) => return Err(why),
                Err(_) => Vec::new(),
            };
            for (wi, wj, at) in found {
                if i == j && wi + LOOP_APART > wj {
                    continue;
                }
                let outside = |k: usize, w: f64| w < 0.0 || w > roads[k].length;
                let (tangent_i, tangent_j) = (roads[i].near(wi).tangent, roads[j].near(wj).tangent);
                let sine = (tangent_i[0] * tangent_j[1] - tangent_i[1] * tangent_j[0])
                    .abs()
                    .max(1.0e-6);
                // A road taken on beyond its end meets the other only if its end is on the other.
                let end_on = |k: usize, w: f64, other: usize, other_way: f64| -> bool {
                    let end = if w < 0.0 { 0.0 } else { roads[k].length };
                    dist(roads[k].at(end), at) * sine
                        <= roads[other]
                            .near(other_way.clamp(0.0, roads[other].length))
                            .claim
                            + END_MARGIN
                };
                if (outside(i, wi) && !end_on(i, wi, j, wj))
                    || (outside(j, wj) && !end_on(j, wj, i, wi))
                {
                    continue;
                }
                hits.push(Hit {
                    a: (i, wi.clamp(0.0, roads[i].length)),
                    b: (j, wj.clamp(0.0, roads[j].length)),
                    at,
                });
            }
        }
    }
    // Ends meeting ends.
    for i in 0..roads.len() {
        for j in i..roads.len() {
            for (ei, wi) in [(0usize, 0.0), (1, roads[i].length)] {
                for (ej, wj) in [(0usize, 0.0), (1, roads[j].length)] {
                    if i == j && ei >= ej {
                        continue;
                    }
                    let (pi, pj) = (roads[i].at(wi), roads[j].at(wj));
                    if dist(pi, pj) <= END_JOIN {
                        hits.push(Hit {
                            a: (i, wi),
                            b: (j, wj),
                            at: [(pi[0] + pj[0]) / 2.0, (pi[1] + pj[1]) / 2.0],
                        });
                    }
                }
            }
        }
    }
    // Attachments: the end is the road's end on the other road at the way told.
    for (i, road) in roads.iter().enumerate() {
        for (end, attached) in road.attached.iter().enumerate() {
            let Some(a) = attached else { continue };
            let Some(j) = roads.iter().position(|r| r.id == a.road) else {
                continue;
            };
            let way = a.way.clamp(0.0, roads[j].length);
            hits.push(Hit {
                a: (i, if end == 0 { 0.0 } else { road.length }),
                b: (j, way),
                at: roads[j].at(way),
            });
        }
    }
    Ok(hits)
}

/// The places: the position, the legs (without their order) and the roads there.
fn places_of(roads: &[NetRoad], hits: &[Hit]) -> Vec<(V2, Vec<Leg>, Vec<Incidence>)> {
    // Hits near one another are one place (found through the hits sorted by x).
    let mut order: Vec<usize> = (0..hits.len()).collect();
    order.sort_by(|&a, &b| hits[a].at[0].total_cmp(&hits[b].at[0]));
    let mut parent: Vec<usize> = (0..hits.len()).collect();
    for (x, &a) in order.iter().enumerate() {
        for &b in &order[x + 1..] {
            if hits[b].at[0] - hits[a].at[0] > MERGE {
                break;
            }
            if dist(hits[a].at, hits[b].at) <= MERGE {
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    let mut clusters: Vec<(usize, Vec<usize>)> = Vec::new();
    for k in 0..hits.len() {
        let r = root(&mut parent, k);
        match clusters.iter_mut().find(|c| c.0 == r) {
            Some(c) => c.1.push(k),
            None => clusters.push((r, vec![k])),
        }
    }
    let attaches = |road: usize, end: usize| roads[road].attached[end].is_some();
    let mut out = Vec::new();
    for (_, members) in clusters {
        let mut at = [0.0, 0.0];
        let mut seen: Vec<Incidence> = Vec::new();
        for &m in &members {
            let h = hits[m];
            at = [at[0] + h.at[0], at[1] + h.at[1]];
            for (road, way) in [h.a, h.b] {
                let end = if way <= END_EPS {
                    Some(0)
                } else if way >= roads[road].length - END_EPS {
                    Some(1)
                } else {
                    None
                };
                let inc = Incidence {
                    road,
                    way,
                    end,
                    attached: end.is_some_and(|e| attaches(road, e)),
                };
                match seen
                    .iter_mut()
                    .find(|s| s.road == road && (s.way - way).abs() < SAME_PASS)
                {
                    Some(s) => {
                        if s.end.is_none() && inc.end.is_some() {
                            *s = inc;
                        } else if s.end.is_some() && inc.end == s.end {
                            s.attached |= inc.attached;
                        }
                    }
                    None => seen.push(inc),
                }
            }
        }
        let n = members.len() as f64;
        let at = [at[0] / n, at[1] / n];
        let mut legs = Vec::new();
        for inc in &seen {
            legs.extend(legs_of(roads, inc));
        }
        out.push((at, legs, seen));
    }
    // A road's end that is no place's gets a place of its own: a dead end.
    for (road, r) in roads.iter().enumerate() {
        for end in 0..2 {
            if out
                .iter()
                .any(|p| p.2.iter().any(|i| i.road == road && i.end == Some(end)))
            {
                continue;
            }
            let inc = Incidence {
                road,
                way: if end == 0 { 0.0 } else { r.length },
                end: Some(end),
                attached: false,
            };
            out.push((r.at(inc.way), legs_of(roads, &inc), vec![inc]));
        }
    }
    out
}

/// The legs a road makes at a place.
fn legs_of(roads: &[NetRoad], inc: &Incidence) -> Vec<Leg> {
    let road = &roads[inc.road];
    let tangent = road.near(inc.way).tangent;
    let angle = |t: V2| {
        let degrees = portable::atan2(t[1], t[0]).to_degrees();
        if degrees < 0.0 {
            degrees + 360.0
        } else {
            degrees
        }
    };
    let leg = |forward: bool, end: Option<RoadEnd>| Leg {
        road: road.id,
        forward,
        way: inc.way,
        angle: angle(if forward {
            tangent
        } else {
            [-tangent[0], -tangent[1]]
        }),
        end,
        attached: inc.attached,
        order: 0,
    };
    match inc.end {
        Some(0) => vec![leg(true, Some(RoadEnd::Start))],
        Some(_) => vec![leg(false, Some(RoadEnd::Finish))],
        None => vec![leg(false, None), leg(true, None)],
    }
}

/// The key of a place: the lowest road number there and the lowest way along it.
fn key_of(roads: &[NetRoad], inc: &[Incidence]) -> PlaceKey {
    let road = inc.iter().map(|i| roads[i.road].id).min().unwrap_or(0);
    let way = inc
        .iter()
        .filter(|i| roads[i.road].id == road)
        .map(|i| i.way)
        .fold(f64::INFINITY, f64::min);
    PlaceKey {
        road,
        way_mm: (way * MM).round() as i32,
    }
}

/// Whether road `id` can run through the place with these incidences: it is there, goes on past it
/// (is not at its end) and the main road is not there.
fn can_run_through(roads: &[NetRoad], inc: &[Incidence], id: u32) -> bool {
    inc.iter().all(|i| !roads[i.road].main)
        && inc
            .iter()
            .any(|i| roads[i.road].id == id && i.end.is_none())
}

/// Puts the roads of a place in claim order and numbers the legs by it.
fn order_place(roads: &[NetRoad], place: &mut Place, inc: &[Incidence]) {
    let mut keyed: Vec<(bool, bool, bool, u32)> = Vec::new();
    for i in inc {
        let road = &roads[i.road];
        let goes_on = inc.iter().any(|j| j.road == i.road && j.end.is_none());
        let key = (
            place.runs_through != Some(road.id),
            !road.main,
            !goes_on,
            road.id,
        );
        if !keyed.iter().any(|k| k.3 == road.id) {
            keyed.push(key);
        }
    }
    keyed.sort_unstable();
    place.order = keyed.iter().map(|k| k.3).collect();
    for leg in &mut place.legs {
        leg.order = place.order.iter().position(|&r| r == leg.road).unwrap_or(0);
    }
}

/// The stretch of each road at a place that the other roads' bands reach (with the blend), clamped to
/// the road. A road that is alone at the place has none.
fn stretches_of(roads: &[NetRoad], inc: &[Incidence]) -> Vec<Stretch> {
    let mut out = Vec::new();
    for (x, i) in inc.iter().enumerate() {
        let mine = &roads[i.road];
        let (claim_i, tangent_i) = {
            let s = mine.near(i.way);
            (s.claim, s.tangent)
        };
        let mut reach: Option<f64> = None;
        for (y, j) in inc.iter().enumerate() {
            if x == y {
                continue;
            }
            let other = roads[j.road].near(j.way);
            let sine = (tangent_i[0] * other.tangent[1] - tangent_i[1] * other.tangent[0])
                .abs()
                .max(LEAST_SINE);
            let r = shared_stretch(claim_i, other.claim, sine);
            reach = Some(reach.map_or(r, |m: f64| m.max(r)));
        }
        let Some(reach) = reach else { continue };
        let reach = reach + BLEND;
        out.push(Stretch {
            road: mine.id,
            from: (i.way - reach).max(0.0),
            to: (i.way + reach).min(mine.length),
        });
    }
    out
}

/// The outline of a stretch: the edge of the claim on one side along it, and back on the other.
fn outline_of(road: &NetRoad, stretch: &Stretch) -> Vec<V2> {
    let steps = ((stretch.to - stretch.from) / OUTLINE_STEP).ceil().max(1.0) as usize;
    let mut left = Vec::with_capacity(steps + 1);
    let mut right = Vec::with_capacity(steps + 1);
    for k in 0..=steps {
        let way = stretch.from + (stretch.to - stretch.from) * k as f64 / steps as f64;
        let s = road.near(way);
        let at = road.at(way);
        let normal = [-s.tangent[1], s.tangent[0]];
        left.push([at[0] + normal[0] * s.claim, at[1] + normal[1] * s.claim]);
        right.push([at[0] - normal[0] * s.claim, at[1] - normal[1] * s.claim]);
    }
    right.reverse();
    left.extend(right);
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A claim a road has: a 4 m half width and 4 m of verge (the builder's default).
    const CLAIM: f64 = 8.0;

    fn road(id: u32, main: bool, points: &[V2]) -> NetRoad {
        NetRoad::from_polyline(id, main, points, CLAIM)
    }

    fn net(roads: &[NetRoad]) -> Network {
        Network::new(roads, &[])
    }

    fn meeting(n: &Network) -> Vec<&Place> {
        n.places.iter().filter(|p| p.is_meeting()).collect()
    }

    /// The angle two legs make, in degrees (0 to 180).
    fn between(a: &Leg, b: &Leg) -> f64 {
        let d = (a.angle - b.angle).abs();
        d.min(360.0 - d)
    }

    #[test]
    fn a_t_has_three_legs_and_the_road_that_goes_on_first() {
        let n = net(&[
            road(1, false, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, 100.0], [100.0, 6.0]]),
        ]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        let p = m[0];
        assert_eq!(p.legs.len(), 3);
        assert_eq!(p.name(), "three-way");
        assert_eq!(p.order, vec![1, 2]);
        assert!((p.at[0] - 100.0).abs() < 0.01 && p.at[1].abs() < 0.01);
        let stem = p.legs.iter().find(|l| l.road == 2).unwrap();
        assert_eq!(stem.end, Some(RoadEnd::Finish));
        assert!(!stem.forward);
        // The stem leaves towards the road it came from (z up).
        assert!((stem.angle - 90.0).abs() < 0.5, "{}", stem.angle);
        // The other two end places are dead ends.
        assert_eq!(n.places.iter().filter(|p| !p.is_meeting()).count(), 3);
    }

    #[test]
    fn a_y_of_three_ends_orders_by_age() {
        let n = net(&[
            road(3, false, &[[0.0, 0.0], [-100.0, 40.0]]),
            road(2, false, &[[0.0, 0.0], [-100.0, -40.0]]),
            road(1, false, &[[0.0, 0.0], [100.0, 0.0]]),
        ]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 3);
        assert_eq!(m[0].order, vec![1, 2, 3]);
        assert!(m[0].legs.iter().all(|l| l.end.is_some()));
    }

    #[test]
    fn the_main_road_comes_first_even_when_it_ends_there() {
        let n = net(&[
            road(1, false, &[[0.0, 0.0], [200.0, 0.0]]),
            road(7, true, &[[100.0, 100.0], [100.0, 4.0]]),
        ]);
        let p = &meeting(&n)[0].order.clone();
        assert_eq!(p, &vec![7, 1]);
    }

    #[test]
    fn a_crossroads_has_four_legs_at_right_angles() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, -100.0], [100.0, 100.0]]),
        ]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 4);
        assert_eq!(m[0].order, vec![1, 2]);
        assert!((m[0].narrowest() - 90.0).abs() < 0.5);
        assert_eq!(n.patches.len(), 1);
    }

    #[test]
    fn a_five_star_is_one_place() {
        let star: Vec<NetRoad> = (0..5u32)
            .map(|k| {
                let a = (f64::from(k) * 72.0).to_radians();
                road(
                    k + 1,
                    false,
                    &[
                        [0.0, 0.0],
                        [100.0 * portable::cos(a), 100.0 * portable::sin(a)],
                    ],
                )
            })
            .collect();
        let n = net(&star);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 5);
        assert_eq!(m[0].name(), "5-way");
        assert_eq!(m[0].order, vec![1, 2, 3, 4, 5]);
        assert!((m[0].narrowest() - 72.0).abs() < 0.5);
    }

    #[test]
    fn a_narrow_fork_keeps_both_roads_and_a_long_patch() {
        let a = 3.0f64.to_radians();
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [300.0, 0.0]]),
            road(
                2,
                false,
                &[
                    [150.0, 0.0],
                    [150.0 + 150.0 * portable::cos(a), 150.0 * portable::sin(a)],
                ],
            ),
        ]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 3);
        assert!((m[0].narrowest() - 3.0).abs() < 0.2, "{}", m[0].narrowest());
        let fork = m[0].stretches.iter().find(|s| s.road == 2).unwrap();
        // The roads' bands share a long run at three degrees.
        assert!(fork.to - fork.from > 100.0 || fork.to > 149.0);
    }

    #[test]
    fn two_junctions_five_metres_apart_are_two_places_in_one_patch() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, 80.0], [100.0, 0.0]]),
            road(3, false, &[[105.0, -80.0], [105.0, 0.0]]),
        ]);
        let m = meeting(&n);
        assert_eq!(m.len(), 2);
        assert_eq!(n.patches.len(), 1);
        assert_eq!(n.patches[0].places.len(), 2);
        let host: Vec<&Stretch> = n.patches[0]
            .stretches
            .iter()
            .filter(|s| s.road == 1)
            .collect();
        assert_eq!(host.len(), 1);
        assert!(host[0].from < 100.0 && host[0].to > 105.0);
    }

    #[test]
    fn two_junctions_far_apart_are_two_patches() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [400.0, 0.0]]),
            road(2, false, &[[100.0, 80.0], [100.0, 0.0]]),
            road(3, false, &[[300.0, -80.0], [300.0, 0.0]]),
        ]);
        assert_eq!(meeting(&n).len(), 2);
        assert_eq!(n.patches.len(), 2);
        assert_ne!(n.patch_of[0], n.patch_of[1]);
    }

    #[test]
    fn a_ring_road_crossing_the_main_road_has_two_places() {
        // A square ring attached to nothing, crossed by a road through its middle.
        let ring = [
            [0.0, 0.0],
            [100.0, 0.0],
            [100.0, 100.0],
            [0.0, 100.0],
            [0.0, 0.0],
        ];
        let n = net(&[
            road(1, true, &[[-50.0, 50.0], [150.0, 50.0]]),
            road(2, false, &ring),
        ]);
        // The two crossings, and the ring's start and finish meeting each other.
        assert_eq!(meeting(&n).len(), 3);
        let join = meeting(&n)
            .into_iter()
            .find(|p| p.legs.iter().all(|l| l.road == 2))
            .unwrap();
        assert_eq!(join.legs.len(), 2);
        assert_eq!(join.name(), "join");
    }

    #[test]
    fn a_road_attached_to_another_makes_a_place() {
        let host = road(1, true, &[[0.0, 0.0], [200.0, 0.0]]);
        // The side road's end is 10 m short of the host: only the attachment joins them.
        let arm = road(2, false, &[[100.0, 100.0], [100.0, 10.0]]).attach(
            1,
            Attached {
                road: 1,
                way: 100.0,
            },
        );
        let n = net(&[host, arm]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 3);
        assert!(m[0].legs.iter().any(|l| l.attached));
    }

    #[test]
    fn a_dead_end_is_a_place_of_one_leg() {
        let n = net(&[road(1, true, &[[0.0, 0.0], [100.0, 0.0]])]);
        assert_eq!(n.places.len(), 2);
        assert!(
            n.places
                .iter()
                .all(|p| p.legs.len() == 1 && !p.is_meeting())
        );
        assert!(n.patches.is_empty());
        assert_eq!(n.places[0].name(), "dead end");
    }

    #[test]
    fn roads_meeting_end_to_end_make_a_join_of_two_legs() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [100.0, 0.0]]),
            road(2, false, &[[100.0, 0.0], [200.0, 50.0]]),
        ]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 2);
        assert_eq!(m[0].name(), "join");
        assert!((between(&m[0].legs[0], &m[0].legs[1]) - (180.0 - 26.565)).abs() < 0.5);
    }

    #[test]
    fn roads_alongside_three_metres_apart_make_no_place() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[0.0, 3.0], [200.0, 3.0]]),
        ]);
        assert!(meeting(&n).is_empty());
        assert!(n.patches.is_empty());
        assert_eq!(n.places.len(), 4);
    }

    #[test]
    fn a_road_ending_beside_another_without_touching_it_is_a_dead_end() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, 100.0], [100.0, 30.0]]),
        ]);
        assert!(meeting(&n).is_empty());
    }

    #[test]
    fn a_crossing_beyond_a_bend_is_a_plain_crossing() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [100.0, 0.0], [200.0, 10.0]]),
            road(2, false, &[[120.0, -50.0], [120.0, 50.0]]),
        ]);
        assert_eq!(meeting(&n).len(), 1);
        assert_eq!(meeting(&n)[0].legs.len(), 4);
    }

    #[test]
    fn a_road_that_turns_back_across_itself_makes_a_place_with_itself() {
        let n = net(&[road(
            1,
            true,
            &[
                [0.0, 0.0],
                [100.0, 0.0],
                [100.0, 100.0],
                [50.0, 100.0],
                [50.0, -50.0],
            ],
        )]);
        let m = meeting(&n);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].legs.len(), 4);
        assert_eq!(m[0].order, vec![1]);
    }

    /// Two side roads that cross, and a third that ends far from them.
    fn crossing() -> Vec<NetRoad> {
        vec![
            road(1, false, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, -100.0], [100.0, 100.0]]),
        ]
    }

    fn the_place(n: &Network) -> &Place {
        n.places.iter().find(|p| p.is_meeting()).unwrap()
    }

    #[test]
    fn the_place_told_a_road_runs_through_it_orders_that_road_first() {
        let roads = crossing();
        let plain = net(&roads);
        assert_eq!(the_place(&plain).order, [1, 2]);
        let told = [PlaceOverride {
            at: the_place(&plain).key,
            runs_through: 2,
        }];
        let n = Network::new(&roads, &told);
        let p = the_place(&n);
        assert_eq!(p.order, vec![2, 1]);
        assert_eq!(p.runs_through, Some(2));
        assert!(n.unmatched.is_empty());
        // The leg numbers follow.
        assert!(p.legs.iter().filter(|l| l.road == 2).all(|l| l.order == 0));
    }

    #[test]
    fn the_main_road_and_a_road_that_ends_cannot_be_told_to_run_through() {
        // The main road is at the place: it runs through.
        let with_main = [
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, -100.0], [100.0, 100.0]]),
        ];
        let key = the_place(&net(&with_main)).key;
        let n = Network::new(
            &with_main,
            &[PlaceOverride {
                at: key,
                runs_through: 2,
            }],
        );
        assert_eq!(the_place(&n).order, [1, 2]);
        assert_eq!(n.unmatched, vec![0]);
        // A road that ends at the place goes on through nothing.
        let tee = [
            road(1, false, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, 100.0], [100.0, 4.0]]),
        ];
        let key = the_place(&net(&tee)).key;
        let n = Network::new(
            &tee,
            &[PlaceOverride {
                at: key,
                runs_through: 2,
            }],
        );
        assert_eq!(the_place(&n).order, [1, 2]);
        assert_eq!(n.unmatched, vec![0]);
    }

    #[test]
    fn an_override_survives_an_unrelated_line_and_is_told_when_its_place_is_gone() {
        let roads = crossing();
        let key = the_place(&net(&roads)).key;
        let told = [
            PlaceOverride {
                at: key,
                runs_through: 2,
            },
            PlaceOverride {
                at: PlaceKey {
                    road: 1,
                    way_mm: 150_000,
                },
                runs_through: 1,
            },
            PlaceOverride {
                at: key,
                runs_through: 9,
            },
        ];
        let mut more = roads.to_vec();
        more.push(road(5, false, &[[300.0, 300.0], [400.0, 300.0]]));
        let n = Network::new(&more, &told);
        assert_eq!(the_place(&n).runs_through, Some(2));
        // The second names a way with no place; the third names a road that is not there.
        assert_eq!(n.unmatched, vec![1, 2]);
        // The second is seen again where its road is, at the way it names; the third has no road.
        assert_eq!(n.unmatched_at.len(), 2);
        let seen = n.unmatched_at[0].unwrap();
        assert!((seen[0] - 150.0).abs() < 1e-6 && seen[1].abs() < 1e-6);
        assert_eq!(n.unmatched_at[1], Some([100.0, 0.0]));
    }

    #[test]
    fn telling_a_place_again_replaces_what_it_was_told_and_none_gives_it_back() {
        let at = PlaceKey {
            road: 1,
            way_mm: 100_000,
        };
        let near = PlaceKey {
            road: 1,
            way_mm: 100_900,
        };
        let other = PlaceOverride {
            at: PlaceKey { road: 3, way_mm: 5 },
            runs_through: 3,
        };
        let first = told_place(&[other], at, Some(2));
        assert_eq!(first.len(), 2);
        // The place seen a little way off is the same place.
        let second = told_place(&first, near, Some(1));
        assert_eq!(second.len(), 2);
        assert!(second.contains(&PlaceOverride {
            at: near,
            runs_through: 1
        }));
        assert_eq!(told_place(&second, at, None), vec![other]);
    }

    #[test]
    fn a_place_keeps_its_key_when_other_lines_change() {
        let roads = crossing();
        let key = the_place(&net(&roads)).key;
        let mut more = roads.to_vec();
        more.push(road(7, false, &[[300.0, 300.0], [400.0, 300.0]]));
        more.push(road(9, false, &[[100.0, 100.0], [300.0, 100.0]]));
        assert_eq!(the_place(&net(&more)).key, key);
        assert_eq!(key.road, 1);
        assert_eq!(key.way_mm, 100_000);
    }

    #[test]
    fn the_same_roads_make_the_same_network() {
        let roads = [
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, -100.0], [100.0, 100.0]]),
            road(3, false, &[[60.0, 100.0], [60.0, 5.0]]),
        ];
        let (a, b) = (net(&roads), net(&roads));
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }

    #[test]
    fn a_patch_outline_closes_round_its_stretch() {
        let n = net(&[
            road(1, true, &[[0.0, 0.0], [200.0, 0.0]]),
            road(2, false, &[[100.0, 100.0], [100.0, 4.0]]),
        ]);
        let patch = &n.patches[0];
        assert_eq!(patch.outline.len(), patch.stretches.len());
        for ring in &patch.outline {
            assert!(ring.len() >= 4);
        }
        // The host's stretch is a strip as wide as its claim, both sides.
        let host = patch.stretches.iter().position(|s| s.road == 1).unwrap();
        let zs: Vec<f64> = patch.outline[host].iter().map(|p| p[1]).collect();
        assert!((zs.iter().cloned().fold(f64::MIN, f64::max) - CLAIM).abs() < 0.01);
        assert!((zs.iter().cloned().fold(f64::MAX, f64::min) + CLAIM).abs() < 0.01);
    }
}
