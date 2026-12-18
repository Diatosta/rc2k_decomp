//! The patch junction builder: the places where roads meet are cut out of the roads' own faces and
//! laid again as one piece of the plan.
//!
//! Every road is laid first as if it were alone, tile by tile (`road_line::lay`). Where the tiles of
//! two roads that meet lie on one another, and for a blend length beyond, the stretch of each road
//! is a *patch*: its faces are taken out and laid again together. Every tile of the patch is a
//! region of the plan; a place of the plan belongs to the strongest tile over it (road over
//! sidewalk and kerb over verge over ground, and of two of one kind the road that comes first in the
//! claim order), the places of one tile that no stronger tile covers are cut into faces that share
//! their corners with every face beside them (the exact planar map, `plan_map`), every corner has
//! one height (`surface`), and a face that is only a part of a tile shows its part of the tile's
//! picture (`face_pictures`), so a road's picture runs on through a junction as if nothing were cut.
//! The road that comes first keeps its faces whole.
//!
//! Outside patches the roads are as they were laid, and the patch's faces meet them along the
//! cross-sections the patch begins and ends with, whose corners they share.
//!
//! The corners of the roads' sides are sharp: the kerb radius of a road is kept in its settings for
//! the rounded corners of a later step. A sidewalk is cut as any other band is.

use super::EditError;
use super::face_pictures::tile_corners;
use super::image::{Point, UNIT};
use super::lines::Line;
use super::look::Look;
use super::new_stage::HEIGHT;
use super::plan_map::{self, Cell, Pt, Segment};
use super::road_junction::Resolved;
use super::road_line::{Band, Laid, LaidFace, Mitre, Prep, Road, V2, dist, side_of};
use super::road_network::{NetRoad, Network, PlaceOverride};
use super::road_rivals::Footprint;
use super::road_work::RoadWork;
use super::surface::{Section, Surface, SurfaceRoad};
use crate::race::extended_course::PictureCorners;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The side of a square of the index that finds tiles lying on one another, in metres.
const SQUARE: f64 = 16.0;
/// How far two tiles must lie into one another to count as lying on one another, in metres: the
/// tiles of roads that only touch do not.
const LEAST_OVERLAP: f64 = 1.0e-3;
/// A tile whose area is under this has no inside, in square metres.
const NO_AREA: f64 = 1.0e-9;
/// The widest a face may be across, in metres (the road builder's limit).
const MOST_FACE_SPAN: f64 = 30.0;
/// How much more of a road than the tiles that lie on another is taken into a patch, as a share of the
/// road's blend length (the heights of the corners at the patch's edge are the road's own only where
/// no other road's surface reaches them).
const MARGIN_SHARE: f64 = 1.0;

/// The pictures of the stage's textures: what a tile of a look shows at its corners, which a part of
/// the tile needs to show its part. A texture the list does not hold is shown whole on a part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PictureRecords {
    /// The texture number, its kind, and the first sixteen bytes of its record.
    entries: Vec<(u16, u32, [u8; 16])>,
}

impl PictureRecords {
    /// Adds texture `texture`, of kind `kind`, with the info record `record` (at least sixteen
    /// bytes; the picture's four corners are in the first sixteen).
    pub fn add(&mut self, texture: u16, kind: u32, record: &[u8]) {
        if record.len() < 16 || self.entries.iter().any(|e| e.0 == texture) {
            return;
        }
        let mut first = [0u8; 16];
        first.copy_from_slice(&record[..16]);
        self.entries.push((texture, kind, first));
    }

    /// The corners of the picture a face of `look` shows, in the face's corner order.
    fn corners(&self, look: &Look) -> Option<PictureCorners> {
        let (_, kind, record) = self.entries.iter().find(|e| e.0 == look.texture)?;
        tile_corners(record, look.kind & 7, *kind).ok()
    }

    /// Whether no texture is known.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The order the roads claim places in, and which roads meet: from the places of the roads'
/// network. The order is each road's place from the strongest (0), found from the order at every
/// place (the main road first, a road that goes on through before one that ends there, the older
/// line first; or the road a place is told runs through); where places disagree the lower line
/// number goes first.
pub(super) fn claim_order(
    lines: &[&Line],
    preps: &[Prep],
    overrides: &[PlaceOverride],
) -> (Vec<usize>, Vec<Vec<bool>>) {
    let n = preps.len();
    let nets: Vec<NetRoad> = preps
        .iter()
        .zip(lines)
        .map(|(prep, line)| NetRoad::of(prep, line, preps))
        .collect();
    let net = Network::new(&nets, overrides);
    let index = |id: u32| preps.iter().position(|p| p.id == id);
    let mut joined = vec![vec![false; n]; n];
    // before[a][b]: a is stronger than b at some place.
    let mut before = vec![vec![false; n]; n];
    for place in net.places.iter().filter(|p| p.is_meeting()) {
        let order: Vec<usize> = place.order.iter().filter_map(|&id| index(id)).collect();
        for (x, &a) in order.iter().enumerate() {
            for &b in &order[x + 1..] {
                joined[a][b] = true;
                joined[b][a] = true;
                if !before[b][a] {
                    before[a][b] = true;
                }
            }
        }
    }
    let key = |a: usize| (!preps[a].road.main, preps[a].id);
    let mut rank = vec![0usize; n];
    let mut left: Vec<usize> = (0..n).collect();
    let mut next = 0;
    while !left.is_empty() {
        let free = |a: &&usize| left.iter().all(|&b| !before[b][**a]);
        let pick = left
            .iter()
            .filter(free)
            .copied()
            .min_by_key(|&a| key(a))
            .or_else(|| left.iter().copied().min_by_key(|&a| key(a)))
            .unwrap_or(left[0]);
        rank[pick] = next;
        next += 1;
        left.retain(|&a| a != pick);
    }
    (rank, joined)
}

/// The ways along the road of footprint `a` where the edges of the road of footprint `b` (its road's,
/// its sidewalk's, its verge's and its ground's) cross its own: the cuts across `a` that lie near
/// them are moved onto them, so that an edge of the one road and a cut across the other meet in a
/// corner and no thin face lies between them.
pub(super) fn nudges(a: &Footprint, b: &Footprint) -> Vec<f64> {
    let line = |f: &Footprint, i: usize, side: usize, which: usize| -> V2 {
        let c = &f.cross[i];
        let level = match which {
            0 => c.half,
            1 => f.edge[i][side],
            2 => f.inner[i][side],
            _ => f.inner[i][side] + c.ground[side],
        };
        let n = side_of(f.ways[i]);
        let o = if side == 0 { level } else { -level };
        [f.places[i][0] + n[0] * o, f.places[i][1] + n[1] * o]
    };
    let reach = a.reach() + b.reach() + 8.0;
    let mut found: Vec<f64> = Vec::new();
    for i in 0..a.along.len().saturating_sub(1) {
        if a.along[i + 1] <= a.along[i] {
            continue;
        }
        for k in b.stretches_near(a.places[i], reach) {
            if k + 1 >= b.along.len() || b.along[k + 1] <= b.along[k] {
                continue;
            }
            for (sa, la) in (0..2).flat_map(|s| (0..4).map(move |l| (s, l))) {
                let (p0, p1) = (line(a, i, sa, la), line(a, i + 1, sa, la));
                for (sb, lb) in (0..2).flat_map(|s| (0..4).map(move |l| (s, l))) {
                    let (q0, q1) = (line(b, k, sb, lb), line(b, k + 1, sb, lb));
                    if let Some(t) = crossing(p0, p1, q0, q1) {
                        found.push(a.along[i] + (a.along[i + 1] - a.along[i]) * t);
                    }
                }
            }
        }
    }
    found.sort_by(f64::total_cmp);
    found.dedup_by(|x, y| (*x - *y).abs() < 0.01);
    found
}

/// Where along the segment `p0` to `p1` (0 to 1) it crosses the segment `q0` to `q1`, if it does.
fn crossing(p0: V2, p1: V2, q0: V2, q1: V2) -> Option<f64> {
    let d = [p1[0] - p0[0], p1[1] - p0[1]];
    let e = [q1[0] - q0[0], q1[1] - q0[1]];
    let denom = d[0] * e[1] - d[1] * e[0];
    if denom.abs() < 1.0e-12 {
        return None;
    }
    let g = [q0[0] - p0[0], q0[1] - p0[1]];
    let t = (g[0] * e[1] - g[1] * e[0]) / denom;
    let u = (g[0] * d[1] - g[1] * d[0]) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// How far from the middle of a patch the gaps are looked for, in metres.
const GAP_REACH: f64 = 30.0;

/// A warning for each patch the built course has a gap in (where the sky may show), found by the
/// gap finder of the Gaps view: a face beside the road too steep for the gap finder's flat faces to
/// close it (a road far above or below its side road's ground).
pub(super) fn gap_warnings(
    image: &super::image::CourseImage,
    report: &Report,
    preps: &[Prep],
) -> Vec<super::trouble::Warning> {
    let drawn: Vec<u32> = (0..image.faces.len() as u32)
        .filter(|&n| super::image::is_drawn(&image.faces[n as usize]))
        .collect();
    report
        .spots
        .iter()
        .filter_map(|&(road, way, at)| {
            let prep = &preps[road];
            let found = super::gaps::gaps(image, (at[0], at[1]), GAP_REACH, &drawn);
            let first = found.first()?;
            let spot = prep.centre.spot(way.clamp(0.0, prep.length)).on(prep.id);
            Some(super::trouble::Warning::new(
                spot,
                format!(
                    "{}: the junction {} has {} gap{} where the sky may show, the first at x {:.0} m, z {:.0} m (the Gaps view shows them): the roads are at heights too far apart for the junction's faces to follow without a steep bank; move a road's heights nearer, or mend it by hand",
                    prep.label,
                    spot.say(),
                    found.len(),
                    if found.len() == 1 { "" } else { "s" },
                    first.from[0],
                    first.from[2],
                ),
            ))
        })
        .collect()
}

/// The surface of all the roads, strongest first, as laid: each road's middle at its cuts, its
/// profile and its cross-section with the verge and ground it was laid with.
pub(super) fn surface_of(
    rank: &[usize],
    preps: &[Prep],
    feet: &[Footprint],
    laid: &[Laid],
) -> Result<Surface, EditError> {
    /// Two cuts of a road this close along it are one place of its middle, in metres.
    const SAME_CUT: f64 = 0.01;
    let mut order: Vec<usize> = (0..preps.len()).collect();
    order.sort_by_key(|&k| rank[k]);
    let roads = order
        .into_iter()
        .map(|k| {
            let foot = &feet[k];
            let mut centre = Vec::new();
            let mut sections: Vec<(f64, Section)> = Vec::new();
            let mut last = f64::NEG_INFINITY;
            // The surface counts the ways from the first place of the middle: it begins at the
            // road's start (the main road's cuts begin before it, with its run-up).
            let start = foot.along.partition_point(|&w| w < -SAME_CUT);
            if foot.along.get(start).is_some_and(|&w| w > SAME_CUT) {
                let (inner, ground) = laid[k].shape[start];
                centre.push(preps[k].centre.at(0.0));
                sections.push((0.0, Section::of(&foot.cross[start], inner, ground)));
                last = 0.0;
            }
            for i in start..foot.along.len() {
                if foot.along[i] - last < SAME_CUT {
                    continue;
                }
                last = foot.along[i];
                let (inner, ground) = laid[k].shape[i];
                centre.push(foot.places[i]);
                sections.push((foot.along[i], Section::of(&foot.cross[i], inner, ground)));
            }
            SurfaceRoad {
                centre,
                profile: preps[k].profile.clone(),
                flat: f64::from(HEIGHT),
                sections,
                blend: f64::from(preps[k].road.blend_length) / 1000.0,
            }
        })
        .collect();
    Surface::new(roads)
}

/// The lines with the heights of the ends that lie on a stronger road filled in: a secondary road
/// whose end has no height of its own takes the height of the road it meets there, so it meets the
/// road's surface and climbs or falls along its own length, and not in a steep ramp over the
/// blend. `None` when no end needed it.
pub(super) fn end_heights(
    roads: &[(&Line, Road)],
    preps: &[Prep],
    rank: &[usize],
    meet: &[Vec<bool>],
) -> Option<Vec<Line>> {
    /// How near an end's place must be to the road's middle to be on it, in metres.
    const ON_ROAD: f64 = 2.0;
    let mut lines: Vec<Line> = roads.iter().map(|r| r.0.clone()).collect();
    let mut changed = false;
    for k in 0..lines.len() {
        if preps[k].road.main {
            continue;
        }
        let last = lines[k].points.len().saturating_sub(1);
        for end in [0, last] {
            let Some(point) = lines[k].points.get(end) else {
                continue;
            };
            if point.height.is_some() {
                continue;
            }
            let at = point.metres();
            let mut best: Option<(f64, f64)> = None;
            for s in (0..lines.len()).filter(|&s| s != k && meet[k][s] && rank[s] < rank[k]) {
                let host = &preps[s];
                let steps = (host.length / 0.5).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    let way = (i as f64 * 0.5).min(host.length);
                    let d = dist(host.centre.at(way), at);
                    if d <= ON_ROAD && best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, host.profile.at(way)));
                    }
                }
            }
            if let Some((_, up)) = best {
                lines[k].points[end].height = Some((up * 1000.0).round() as i32);
                changed = true;
            }
        }
    }
    changed.then_some(lines)
}

/// What the patches are laid from.
pub(super) struct Input<'a> {
    /// The roads laid, each as if alone, in the order of the stage's roads.
    pub laid: &'a [Laid],
    /// The place of each road in the claim order (0 the strongest).
    pub rank: &'a [usize],
    /// How far beyond the tiles that lie on another each road's patch reaches, in metres.
    pub margin: &'a [f64],
    /// The ways along each road, in metres, where a ford's dip begins and ends.
    pub fords: &'a [Vec<(f64, f64)>],
    /// The square corners of each road, with the place of each.
    pub mitres: &'a [Vec<(Mitre, V2)>],
    /// The heights of the whole surface the roads make.
    pub surface: &'a Surface,
    pub pictures: &'a PictureRecords,
}

/// What the patches were.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub patches: usize,
    /// The faces taken out of the roads, and the faces laid in their place.
    pub tiles: usize,
    pub pieces: usize,
    /// The faces that are a part of a tile of a road, a verge, a sidewalk or a kerb: those that show
    /// their part of the picture, and those that could not (their texture's record is not known) and
    /// show the whole picture.
    pub windowed: usize,
    pub whole_picture: usize,
    /// The parts of a tile with a picture over it (a sidewalk's fade sheet, say): a face's own
    /// picture corners hold one picture, so they show both pictures whole.
    pub over_whole: usize,
    /// The places of the fords that lie in a patch: the road, the way along it.
    pub fords: Vec<(usize, f64)>,
    /// Where each patch is: the strongest road in it and the way along that road of the middle of
    /// its stretch, with the middle's place in metres.
    pub spots: Vec<(usize, f64, V2)>,
    /// Points of the roads' own faces that were joined into another's (the first goes into the
    /// second), as numbers among the points of all the roads.
    pub joins: Vec<(u32, u32)>,
}

/// A tile of a patch: a face of a road laid, with where it came from.
#[derive(Clone, Debug)]
struct Tile {
    road: usize,
    face: usize,
    /// The numbers of its corners among the road's points (none for a tile made for a square
    /// corner, which has no face of the road's).
    corners: Option<[u32; 4]>,
    /// Where its corners are.
    pts: [Point; 4],
    /// For a tile made for a square corner, the corners of the tile of the road it carries on:
    /// the picture runs on from it.
    proto: Option<[Point; 4]>,
    /// Where along its picture the tile's rows lie (its corners 0 and 1, or its proto's), in tiles:
    /// a tile a junction cut short shows a part of the picture (`row_parts`); none for a tile that
    /// shows its picture whole.
    rows: Option<(f64, f64)>,
    /// For a tile that fills a notch between two edges, its whole outline (it has more corners
    /// than four); empty for the others.
    fill: Vec<Point>,
    /// Lines that cut the plan where the tile's far edge runs (the corner's mitre line), in pieces,
    /// so that no edge of a face is long.
    cuts: Vec<[Point; 2]>,
    band: Band,
    look: Look,
    opacity: [u8; 4],
}

impl Tile {
    fn is_triangle(&self) -> bool {
        self.pts[2] == self.pts[3]
    }

    /// The corners in the order of the outline: 0, 1, 3, 2 (a triangle's three).
    fn ring(&self) -> Vec<Point> {
        if !self.fill.is_empty() {
            return self.fill.clone();
        }
        let c = self.pts;
        let mut ring = vec![c[0], c[1], c[3], c[2]];
        ring.dedup();
        if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
            ring.pop();
        }
        ring
    }
}

/// How much a band claims the place it is over.
fn claim_of(band: Band) -> u8 {
    match band {
        Band::Road => 3,
        Band::Sidewalk | Band::Kerb => 2,
        Band::Verge => 1,
        Band::Ground | Band::Water => 0,
    }
}

fn metres(p: Point) -> V2 {
    [
        f64::from(p[0]) / f64::from(UNIT),
        f64::from(p[2]) / f64::from(UNIT),
    ]
}

fn grid(p: Point) -> Pt {
    Pt::new(i64::from(p[0]), i64::from(p[2]))
}

/// The triangles a face is two of (or one, when it is one), in metres.
fn triangles(points: &[Point], corners: [u32; 4]) -> Vec<[V2; 3]> {
    let at = |k: usize| metres(points[corners[k] as usize]);
    if corners[2] == corners[3] {
        vec![[at(0), at(1), at(2)]]
    } else {
        vec![[at(0), at(1), at(2)], [at(1), at(3), at(2)]]
    }
}

/// Whether two triangles lie into one another by more than `LEAST_OVERLAP`.
fn triangles_overlap(a: &[V2; 3], b: &[V2; 3]) -> bool {
    for t in [a, b] {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let n = [q[1] - p[1], p[0] - q[0]];
            let length = (n[0] * n[0] + n[1] * n[1]).sqrt();
            if length < 1.0e-12 {
                continue;
            }
            let project = |t: &[V2; 3]| {
                t.iter()
                    .map(|v| (v[0] * n[0] + v[1] * n[1]) / length)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| {
                        (lo.min(d), hi.max(d))
                    })
            };
            let (a_lo, a_hi) = project(a);
            let (b_lo, b_hi) = project(b);
            if a_hi.min(b_hi) - a_lo.max(b_lo) <= LEAST_OVERLAP {
                return false;
            }
        }
    }
    true
}

fn area_of(t: &[V2; 3]) -> f64 {
    ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs()
        / 2.0
}

/// Twice the area of the ring, signed (counter-clockwise positive), in grid units squared.
fn shoelace(ring: &[Pt]) -> i128 {
    let n = ring.len();
    (0..n)
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)
        })
        .sum()
}

/// A stretch of a road that is part of a patch: the faces whose cut is from `lo` to `hi`.
#[derive(Clone, Copy, Debug)]
struct Node {
    road: usize,
    lo: usize,
    hi: usize,
}

struct Roots(Vec<usize>);

impl Roots {
    fn find(&mut self, mut a: usize) -> usize {
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        self.0[ra.max(rb)] = ra.min(rb);
    }
}

/// The faces of each road that lie on a face of a road that meets it: for each road the cuts that
/// have such a face, and the pairs of cuts (road, cut) that lie on one another.
type Links = Vec<((usize, usize), (usize, usize))>;

fn overlaps(
    input: &Input,
    wedges: &[(usize, usize, Vec<Tile>)],
    work: &RoadWork,
) -> Result<(Vec<BTreeSet<usize>>, Links), EditError> {
    let n = input.laid.len();
    // (Any two roads whose faces lie on one another are cut against each other, whether they meet or
    // pass near.)
    let meets: Vec<bool> = vec![n > 1; n];
    // Each road's faces by cut, with their bounds.
    struct Cut {
        low: V2,
        high: V2,
        tris: Vec<[V2; 3]>,
    }
    let mut cuts: Vec<BTreeMap<usize, Cut>> = Vec::with_capacity(n);
    for (a, laid) in input.laid.iter().enumerate() {
        let mut here: BTreeMap<usize, Cut> = BTreeMap::new();
        if meets[a] {
            for (f, face) in laid.faces.iter().enumerate() {
                let Some(&cut) = laid.face_cut.get(f) else {
                    continue;
                };
                let entry = here.entry(cut).or_insert(Cut {
                    low: [f64::INFINITY; 2],
                    high: [f64::NEG_INFINITY; 2],
                    tris: Vec::new(),
                });
                for t in triangles(&laid.points, face.corners) {
                    if area_of(&t) < NO_AREA {
                        continue;
                    }
                    for v in t {
                        for k in 0..2 {
                            entry.low[k] = entry.low[k].min(v[k]);
                            entry.high[k] = entry.high[k].max(v[k]);
                        }
                    }
                    entry.tris.push(t);
                }
            }
            here.retain(|_, c| !c.tris.is_empty());
        }
        cuts.push(here);
    }
    // A square corner's wedge lies on whatever the corner's legs have beside them too.
    for (road, _, tiles) in wedges {
        for tile in tiles {
            let cut = input.laid[*road].face_cut[tile.face];
            let entry = cuts[*road].entry(cut).or_insert(Cut {
                low: [f64::INFINITY; 2],
                high: [f64::NEG_INFINITY; 2],
                tris: Vec::new(),
            });
            let at = tile.pts.map(metres);
            let tris: Vec<[V2; 3]> = if tile.is_triangle() {
                vec![[at[0], at[1], at[2]]]
            } else {
                vec![[at[0], at[1], at[2]], [at[1], at[3], at[2]]]
            };
            for t in tris {
                if area_of(&t) < NO_AREA {
                    continue;
                }
                for v in t {
                    for k in 0..2 {
                        entry.low[k] = entry.low[k].min(v[k]);
                        entry.high[k] = entry.high[k].max(v[k]);
                    }
                }
                entry.tris.push(t);
            }
        }
    }
    let square = |v: f64| (v / SQUARE).floor() as i32;
    let mut index: BTreeMap<(i32, i32), Vec<(usize, usize)>> = BTreeMap::new();
    for (a, here) in cuts.iter().enumerate() {
        for (&i, c) in here {
            for x in square(c.low[0])..=square(c.high[0]) {
                for z in square(c.low[1])..=square(c.high[1]) {
                    index.entry((x, z)).or_default().push((a, i));
                }
            }
        }
    }
    let mut candidates: BTreeSet<((usize, usize), (usize, usize))> = BTreeSet::new();
    for list in index.values() {
        for (k, &(a, i)) in list.iter().enumerate() {
            for &(b, j) in &list[k + 1..] {
                if a != b {
                    candidates.insert(if a < b {
                        ((a, i), (b, j))
                    } else {
                        ((b, j), (a, i))
                    });
                }
            }
        }
    }
    let mut hit: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    let mut links: Links = Vec::new();
    for (count, &((a, i), (b, j))) in candidates.iter().enumerate() {
        work.along(count, candidates.len())?;
        let (ca, cb) = (&cuts[a][&i], &cuts[b][&j]);
        if ca.low[0] > cb.high[0]
            || cb.low[0] > ca.high[0]
            || ca.low[1] > cb.high[1]
            || cb.low[1] > ca.high[1]
        {
            continue;
        }
        let lie = ca
            .tris
            .iter()
            .any(|s| cb.tris.iter().any(|t| triangles_overlap(s, t)));
        if lie {
            hit[a].insert(i);
            hit[b].insert(j);
            links.push(((a, i), (b, j)));
        }
    }
    Ok((hit, links))
}

/// The stretches of the roads that are in patches: for each road the cuts whose faces lie on a
/// meeting road's, widened by the blend, as ranges of cuts (inclusive) that do not touch.
fn stretches(input: &Input, hit: &[BTreeSet<usize>]) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (road, cuts) in hit.iter().enumerate() {
        if cuts.is_empty() {
            continue;
        }
        let laid = &input.laid[road];
        let along = &laid.along;
        let last_cut = along.len().saturating_sub(2);
        let margin = input.margin[road] * MARGIN_SHARE;
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for &i in cuts {
            let from = along[i] - margin;
            let to = along[(i + 1).min(along.len() - 1)] + margin;
            let lo = along.partition_point(|&w| w < from);
            let hi = along
                .partition_point(|&w| w <= to)
                .saturating_sub(1)
                .min(last_cut);
            let lo = lo.min(i);
            let hi = hi.max(i);
            match ranges.last_mut() {
                Some(r) if lo <= r.1 + 1 => r.1 = r.1.max(hi),
                _ => ranges.push((lo, hi)),
            }
        }
        nodes.extend(ranges.into_iter().map(|(lo, hi)| Node { road, lo, hi }));
    }
    nodes
}

fn laid_shape(laid: &Laid, cut: usize) -> ([f64; 2], [f64; 2]) {
    laid.shape[cut]
}

/// A road's usual tile length: the middle of its cuts' lengths (a cut of none, a square corner's,
/// not counted).
fn tile_length(along: &[f64]) -> f64 {
    let mut lengths: Vec<f64> = along
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|&d| d > NO_LENGTH)
        .collect();
    lengths.sort_by(f64::total_cmp);
    lengths.get(lengths.len() / 2).copied().unwrap_or(1.0)
}

/// A length taken as none, in metres.
const NO_LENGTH: f64 = 1.0e-6;

/// The part of the picture each tile of a road's stretch `lo ..= hi` (of the cuts `along`) shows
/// along it, as the first and last of its rows in tiles (`None`: the whole picture, a tile of the
/// road's usual length, `nominal`). A tile a junction cut short shows the part of the picture its
/// length has, not the whole picture squeezed into it; short tiles one after another show the
/// picture on from where the one before ended, while it lasts, and a part never runs past the
/// picture's end (a face's picture does not repeat).
fn row_parts(along: &[f64], lo: usize, hi: usize, nominal: f64) -> Vec<Option<(f64, f64)>> {
    let nominal = nominal.max(NO_LENGTH);
    let mut at = 0.0;
    (lo..=hi)
        .map(|cut| {
            let length = along[(cut + 1).min(along.len() - 1)] - along[cut];
            let share = length / nominal;
            if share >= WHOLE_SHARE {
                at = 0.0;
                return None;
            }
            if at + share > 1.0 + PART_SLACK {
                at = 0.0;
            }
            let part = (at, (at + share).min(1.0));
            at = if part.1 >= WHOLE_SHARE { 0.0 } else { part.1 };
            Some(part)
        })
        .collect()
}

/// A tile at least this share of the road's usual length shows the whole picture.
const WHOLE_SHARE: f64 = 0.95;
/// How far past the picture's end a short tile's part may reach and be shown squeezed to its end.
const PART_SLACK: f64 = 0.05;

/// The first of the two cuts a square corner is cut by.
fn cap_cut(laid: &Laid, m: &Mitre) -> Option<usize> {
    laid.along
        .windows(2)
        .position(|w| w[0] == w[1] && (w[0] - m.way).abs() < 1.0e-9)
}

/// How many cuts each side of a square corner are looked at for the length of the road's tiles.
const PICTURE_ROWS: usize = 3;

/// The most a corner's wedge reaches out along a leg, in metres.
const MOST_WEDGE: f64 = 80.0;

/// The tiles of a square corner's outer wedge: each leg's last (first) faces carried on to the line
/// that halves the corner, so the two legs meet along it and the outer edge is square.
fn wedge_tiles(
    input: &Input,
    road: usize,
    (m, at): &(Mitre, V2),
    cap: usize,
) -> Result<Vec<Tile>, EditError> {
    let laid = &input.laid[road];
    let tan = crate::math::portable::tan(m.turn / 2.0);
    let sign = if m.left { -1.0 } else { 1.0 };
    // How long a tile of the road is about the corner: the picture runs on over the wedge at that
    // rate, however short the leg's last tile was cut (a sliver's picture run on would repeat many
    // times over the wedge).
    let step = {
        let near = &laid.along
            [cap.saturating_sub(PICTURE_ROWS)..(cap + PICTURE_ROWS + 2).min(laid.along.len())];
        near.windows(2).map(|w| w[1] - w[0]).fold(0.0f64, f64::max)
    };
    let mut out = Vec::new();
    for (ahead, cut) in [(true, cap.wrapping_sub(1)), (false, cap + 1)] {
        let (t, n) = if ahead {
            (m.tin, side_of(m.tin))
        } else {
            (m.tout, side_of(m.tout))
        };
        let from = laid.face_cut.partition_point(|&c| c < cut);
        let to = laid.face_cut.partition_point(|&c| c <= cut);
        for f in from..to {
            let face = &laid.faces[f];
            let p = face.corners.map(|c| laid.points[c as usize]);
            if p[2] == p[3] || p[0] == p[1] {
                continue;
            }
            // The row of the corner's cut: the faces before it have it as their corners 1 and 3, the
            // faces after it as their corners 0 and 2.
            let (a, b) = if ahead { (p[1], p[3]) } else { (p[0], p[2]) };
            // The tile whose picture runs on: the leg's last (first) tile at the road's length.
            let own = dist(metres(p[0]), metres(p[1])).max(dist(metres(p[2]), metres(p[3])));
            let length = own.max(step);
            let along = |c: Point, d: f64| -> Point {
                let q = metres(c);
                [
                    ((q[0] + t[0] * d) * f64::from(UNIT)).round() as i32,
                    c[1],
                    ((q[1] + t[1] * d) * f64::from(UNIT)).round() as i32,
                ]
            };
            let proto = if ahead {
                [along(a, -length), a, along(b, -length), b]
            } else {
                [a, along(a, length), b, along(b, length)]
            };
            let reach = |c: Point| {
                let q = metres(c);
                let o = (q[0] - at[0]) * n[0] + (q[1] - at[1]) * n[1];
                sign * o * tan
            };
            let (ta, tb) = (reach(a), reach(b));
            if ta.abs().max(tb.abs()) > MOST_WEDGE {
                return Err(EditError::new(format!(
                    "a square corner at x {:.0} m, z {:.0} m turns too sharply: its wedge would reach {:.0} m along the road",
                    at[0],
                    at[1],
                    ta.abs().max(tb.abs())
                )));
            }
            let moved = |c: Point, d: f64| -> Point {
                let q = metres(c);
                let k = if ahead { d } else { -d };
                [
                    ((q[0] + t[0] * k) * f64::from(UNIT)).round() as i32,
                    c[1],
                    ((q[1] + t[1] * k) * f64::from(UNIT)).round() as i32,
                ]
            };
            let (na, nb) = (moved(a, ta), moved(b, tb));
            let centre: Point = [
                (at[0] * f64::from(UNIT)).round() as i32,
                a[1],
                (at[1] * f64::from(UNIT)).round() as i32,
            ];
            // The tile's corners as the road's faces have them: (before, band + 1), (after,
            // band + 1), (before, band), (after, band).
            let (full, pts) = if ahead {
                ([a, na, b, nb], (ta, tb))
            } else {
                ([na, a, nb, b], (ta, tb))
            };
            let pts_out = if pts.0 >= 0.0 && pts.1 >= 0.0 {
                full
            } else if pts.0 < 0.0 && pts.1 < 0.0 {
                continue;
            } else if pts.0 > 0.0 {
                // Only the part on the side of `a` is outside the road's own strip.
                if ahead {
                    [a, na, centre, centre]
                } else {
                    [na, a, centre, centre]
                }
            } else if ahead {
                [centre, nb, b, b]
            } else {
                [b, nb, centre, centre]
            };
            out.push(Tile {
                road,
                face: f,
                corners: None,
                pts: pts_out,
                proto: Some(proto),
                rows: None,
                fill: Vec::new(),
                cuts: {
                    // The far edge (the mitre line) and the side edges that run out to it.
                    let mut lines: Vec<[Point; 2]> = Vec::new();
                    if pts.0 >= 0.0 && pts.1 >= 0.0 {
                        lines.extend([[na, nb], [a, na], [b, nb]]);
                    } else if pts.0 > 0.0 {
                        lines.extend([[na, centre], [a, na]]);
                    } else {
                        lines.extend([[nb, centre], [b, nb]]);
                    }
                    lines
                        .into_iter()
                        .flat_map(|[u, v]| {
                            let length =
                                (dist(metres(u), metres(v)) / WEDGE_PIECE).ceil().max(1.0) as usize;
                            (0..length).map(move |k| {
                                let at = |f: f64| -> Point {
                                    std::array::from_fn(|i| {
                                        u[i] + (f64::from(v[i] - u[i]) * f).round() as i32
                                    })
                                };
                                [
                                    at(k as f64 / length as f64),
                                    at((k + 1) as f64 / length as f64),
                                ]
                            })
                        })
                        .collect()
                },
                band: face.band,
                look: face.look,
                opacity: face.opacity,
            });
        }
    }
    Ok(out)
}

/// The patches' faces laid again, and the roads' other faces as they were, as one set of points
/// and faces.
pub(super) fn assemble(input: &Input, work: &RoadWork) -> Result<(Resolved, Report), EditError> {
    let n = input.laid.len();
    let mut offsets = Vec::with_capacity(n);
    let mut points: Vec<Point> = Vec::new();
    for l in input.laid {
        offsets.push(points.len() as u32);
        points.extend(l.points.iter().copied());
    }
    let mut wedges: Vec<(usize, usize, Vec<Tile>)> = Vec::new();
    for (road, list) in input.mitres.iter().enumerate() {
        for corner in list {
            if let Some(cap) = cap_cut(&input.laid[road], &corner.0) {
                wedges.push((road, cap, wedge_tiles(input, road, corner, cap)?));
            }
        }
    }
    let (mut hit, mut links) = overlaps(input, &wedges, work)?;
    // A square corner is laid with its wedge: the faces each side of its cuts are a patch.
    for (road, list) in input.mitres.iter().enumerate() {
        for (m, _) in list {
            let Some(cap) = cap_cut(&input.laid[road], m) else {
                continue;
            };
            // The wedge reaches along each leg as far as the corner's widest band is wide times
            // the tangent of half the turn.
            let (inner, ground) = laid_shape(&input.laid[road], cap);
            let widest = (0..2).map(|k| inner[k] + ground[k]).fold(0.0, f64::max);
            let reach = widest * crate::math::portable::tan(m.turn / 2.0) + 1.0;
            let along = &input.laid[road].along;
            let cuts: Vec<usize> = input.laid[road]
                .face_cut
                .iter()
                .copied()
                .filter(|&c| {
                    (along[c] - m.way).abs() <= reach || (along[c + 1] - m.way).abs() <= reach
                })
                .collect::<BTreeSet<usize>>()
                .into_iter()
                .collect();
            for pair in cuts.windows(2) {
                links.push(((road, pair[0]), (road, pair[1])));
            }
            if cuts.len() > 1 {
                hit[road].extend(cuts);
            }
        }
    }
    let nodes = stretches(input, &hit);
    if std::env::var("P1_PATCHES").is_ok() {
        for (road, list) in input.mitres.iter().enumerate() {
            for (m, at) in list {
                eprintln!(
                    "  corner road {road} way {:.1} at {at:?} turn {:.2} cap {:?}",
                    m.way,
                    m.turn,
                    cap_cut(&input.laid[road], m)
                );
            }
        }
        for nd in &nodes {
            let along = &input.laid[nd.road].along;
            let p = |c: usize| {
                let f = input.laid[nd.road].face_cut.partition_point(|&x| x < c);
                input.laid[nd.road]
                    .faces
                    .get(f)
                    .map(|face| metres(input.laid[nd.road].points[face.corners[0] as usize]))
            };
            eprintln!(
                "  node road {} cuts {}..{} ways {:.1}..{:.1} from {:?} to {:?}",
                nd.road,
                nd.lo,
                nd.hi,
                along[nd.lo],
                along[nd.hi + 1],
                p(nd.lo),
                p(nd.hi)
            );
        }
    }
    let node_of = |road: usize, cut: usize| -> Option<usize> {
        nodes
            .iter()
            .position(|nd| nd.road == road && nd.lo <= cut && cut <= nd.hi)
    };
    let mut roots = Roots((0..nodes.len()).collect());
    for &((a, i), (b, j)) in &links {
        if let (Some(x), Some(y)) = (node_of(a, i), node_of(b, j)) {
            roots.join(x, y);
        }
    }
    let mut patches: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for k in 0..nodes.len() {
        let r = roots.find(k);
        patches.entry(r).or_default().push(k);
    }
    // The faces that stay as they were, and the points they hold.
    let mut taken: Vec<Vec<bool>> = input
        .laid
        .iter()
        .map(|l| vec![false; l.faces.len()])
        .collect();
    let faces_of = |nd: &Node| -> std::ops::Range<usize> {
        let cuts = &input.laid[nd.road].face_cut;
        cuts.partition_point(|&c| c < nd.lo)..cuts.partition_point(|&c| c <= nd.hi)
    };
    for nd in &nodes {
        for f in faces_of(nd) {
            taken[nd.road][f] = true;
        }
    }
    let mut kept: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); n];
    for (road, laid) in input.laid.iter().enumerate() {
        for (f, face) in laid.faces.iter().enumerate() {
            if !taken[road][f] {
                kept[road].extend(face.corners);
            }
        }
    }
    let mut out_faces: Vec<LaidFace> = Vec::new();
    let mut sources: Vec<(usize, usize)> = Vec::new();
    for (road, laid) in input.laid.iter().enumerate() {
        for (f, face) in laid.faces.iter().enumerate() {
            if !taken[road][f] {
                out_faces.push(LaidFace {
                    corners: face.corners.map(|c| c + offsets[road]),
                    ..*face
                });
                sources.push((road, f));
            }
        }
    }
    let nominal: Vec<f64> = input.laid.iter().map(|l| tile_length(&l.along)).collect();
    let mut report = Report::default();
    let mut pictures: Vec<(usize, PictureCorners)> = Vec::new();
    let mut made: Vec<(LaidFace, (usize, usize), Option<PictureCorners>)> = Vec::new();
    for members in patches.values() {
        work.look()?;
        let mut tiles: Vec<Tile> = Vec::new();
        for &k in members {
            let nd = &nodes[k];
            let laid = &input.laid[nd.road];
            let parts = row_parts(&laid.along, nd.lo, nd.hi, nominal[nd.road]);
            for f in faces_of(nd) {
                let face = &laid.faces[f];
                let cut = laid.face_cut[f];
                tiles.push(Tile {
                    road: nd.road,
                    face: f,
                    corners: Some(face.corners),
                    pts: face.corners.map(|c| laid.points[c as usize]),
                    proto: None,
                    rows: (face.band != Band::Ground)
                        .then(|| parts[cut - nd.lo])
                        .flatten(),
                    fill: Vec::new(),
                    cuts: Vec::new(),
                    band: face.band,
                    look: face.look,
                    opacity: face.opacity,
                });
            }
            for (road, cap, extra) in &wedges {
                if *road == nd.road && nd.lo < *cap && *cap < nd.hi {
                    // The wedge's picture begins at the corner's row, as a new tile's would,
                    // ahead of it; behind it, it ends there, where the next leg's first tile
                    // begins: so it reaches no further than a tile's picture.
                    tiles.extend(extra.iter().map(|t| {
                        let proto = t.proto.unwrap_or(t.pts);
                        let length = dist(metres(proto[0]), metres(proto[1]));
                        let span = length / nominal[nd.road].max(NO_LENGTH);
                        let ahead = laid.face_cut[t.face] < *cap;
                        Tile {
                            rows: (t.band != Band::Ground).then_some(if ahead {
                                (-span, 0.0)
                            } else {
                                (1.0, 1.0 + span)
                            }),
                            ..t.clone()
                        }
                    }));
                }
            }
            let along = &input.laid[nd.road].along;
            let (from, to) = (along[nd.lo], along[(nd.hi + 1).min(along.len() - 1)]);
            for &(first, last) in &input.fords[nd.road] {
                if first <= to && from <= last {
                    report.fords.push((nd.road, 0.5 * (first + last)));
                }
            }
        }
        report.patches += 1;
        report.tiles += tiles.len();
        if let Some(&k) = members.iter().min_by_key(|&&k| input.rank[nodes[k].road]) {
            let nd = &nodes[k];
            let along = &input.laid[nd.road].along;
            let way = 0.5 * (along[nd.lo] + along[(nd.hi + 1).min(along.len() - 1)]);
            let at = tiles
                .iter()
                .find(|t| t.road == nd.road)
                .map_or([0.0, 0.0], |t| {
                    let c = t.pts.map(metres);
                    [(c[0][0] + c[3][0]) / 2.0, (c[0][1] + c[3][1]) / 2.0]
                });
            report.spots.push((nd.road, way, at));
        }
        let fixed_at: BTreeMap<Pt, (usize, u32)> = {
            let mut m = BTreeMap::new();
            for t in &tiles {
                for c in t.corners.into_iter().flatten() {
                    if kept[t.road].contains(&c) {
                        m.entry(grid(input.laid[t.road].points[c as usize]))
                            .or_insert((t.road, c));
                    }
                }
            }
            m
        };
        lay_patch(
            input,
            &tiles,
            &fixed_at,
            &offsets,
            &mut points,
            &mut made,
            &mut report,
        )?;
    }
    for (face, source, picture) in made {
        if let Some(corners) = picture {
            pictures.push((out_faces.len(), corners));
        }
        out_faces.push(face);
        sources.push(source);
    }
    report.pieces = sources.len() - taken.iter().flatten().filter(|&&t| !t).count();
    // Corners of the roads' own faces joined into another's.
    if !report.joins.is_empty() {
        let into: BTreeMap<u32, u32> = report.joins.iter().copied().collect();
        for f in &mut out_faces {
            f.corners = f.corners.map(|c| *into.get(&c).unwrap_or(&c));
        }
    }
    // Points no face uses are not kept.
    let mut used = vec![false; points.len()];
    for f in &out_faces {
        for &c in &f.corners {
            used[c as usize] = true;
        }
    }
    let mut renumber = vec![0u32; points.len()];
    let mut kept_points: Vec<Point> = Vec::with_capacity(points.len());
    for (k, &p) in points.iter().enumerate() {
        if used[k] {
            renumber[k] = kept_points.len() as u32;
            kept_points.push(p);
        }
    }
    for f in &mut out_faces {
        f.corners = f.corners.map(|c| renumber[c as usize]);
    }
    Ok((
        Resolved {
            points: kept_points,
            faces: out_faces,
            sources,
            pictures,
        },
        report,
    ))
}

/// Most times a patch's tiles are given tiles for notches before they are taken as they are (the
/// tiles of one round are not looked at for notches again).
const MOST_NOTCH_ROUNDS: usize = 1;
/// The most two runs of edges may differ from running side by side, in radians.
const NOTCH_PARALLEL: f64 = 0.17;
/// The longest a face of a notch's fill is cut to, in metres.
const NOTCH_PIECE: f64 = 8.0;
/// The widest a notch may be, in metres.
const NOTCH_WIDTH: f64 = 4.0;
/// The most a run of edges may bend at a corner, in radians, and still be one edge of a notch.
const NOTCH_BEND: f64 = 0.07;
/// The shortest a notch's edges may be to be filled, in metres (a shorter one is no gap the sky
/// shows through).
const NOTCH_LENGTH: f64 = 2.0;

/// The ground tiles that fill the thin notches the tiles leave open: where an edge of ground and
/// another run side by side, a little apart, with nothing between them (the edges of two legs of a
/// corner cut along lines a few degrees apart), the strip between them is ground too.
fn notch_tiles(
    map: &plan_map::PlanMap,
    tiles: &[Tile],
    fixed: &BTreeMap<Pt, (usize, u32)>,
    strength: impl Fn(u32) -> (u8, Reverse<usize>, Reverse<u32>),
) -> Vec<Tile> {
    let covered = |f: Option<u32>| f.is_some_and(|f| !map.faces[f as usize].cover.is_empty());
    // The edges with ground on one side only, each as (from, to, ground's face) with the ground on
    // its left.
    let mut edges: Vec<(u32, u32, Option<u32>)> = Vec::new();
    for e in &map.edges {
        let (l, r) = (covered(e.left), covered(e.right));
        // (An edge between two corners of the roads' own faces is where the patch ends against
        // them, not an edge of a notch.)
        let held = |v: u32| fixed.contains_key(&map.vertices[v as usize]);
        if l != r && !(held(e.from) && held(e.to)) {
            edges.push(if l {
                (e.from, e.to, e.left)
            } else {
                (e.to, e.from, e.right)
            });
        }
    }
    let at = |v: u32| {
        let p = map.vertices[v as usize];
        [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)]
    };
    let angle = |a: u32, b: u32| {
        let (p, q) = (at(a), at(b));
        crate::math::portable::atan2(q[1] - p[1], q[0] - p[0])
    };
    let bend = |x: f64, y: f64| {
        (x - y + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
    };
    let mut from: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut to: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        from.entry(e.0).or_default().push(k);
        to.entry(e.1).or_default().push(k);
    }
    // Runs of nearly straight edges: vertices in order, and the face of the ground beside each.
    let mut used = vec![false; edges.len()];
    let mut chains: Vec<(Vec<u32>, Option<u32>)> = Vec::new();
    for k in 0..edges.len() {
        if used[k] {
            continue;
        }
        used[k] = true;
        let mut run: std::collections::VecDeque<u32> = [edges[k].0, edges[k].1].into();
        let face = edges[k].2;
        loop {
            let last = run[run.len() - 1];
            let dir = angle(run[run.len() - 2], last);
            let next = from.get(&last).and_then(|l| {
                l.iter()
                    .copied()
                    .filter(|&n| !used[n] && bend(angle(last, edges[n].1), dir).abs() <= NOTCH_BEND)
                    .min_by(|&x, &y| {
                        bend(angle(last, edges[x].1), dir)
                            .abs()
                            .total_cmp(&bend(angle(last, edges[y].1), dir).abs())
                    })
            });
            let Some(n) = next else { break };
            used[n] = true;
            run.push_back(edges[n].1);
        }
        loop {
            let first = run[0];
            let dir = angle(first, run[1]);
            let before = to.get(&first).and_then(|l| {
                l.iter()
                    .copied()
                    .filter(|&n| {
                        !used[n] && bend(angle(edges[n].0, first), dir).abs() <= NOTCH_BEND
                    })
                    .min_by(|&x, &y| {
                        bend(angle(edges[x].0, first), dir)
                            .abs()
                            .total_cmp(&bend(angle(edges[y].0, first), dir).abs())
                    })
            });
            let Some(n) = before else { break };
            used[n] = true;
            run.push_front(edges[n].0);
        }
        chains.push((run.into_iter().collect(), face));
    }
    let tile_of = |face: Option<u32>| {
        face.and_then(|f| {
            map.faces[f as usize]
                .cover
                .iter()
                .map(|c| c.0)
                .max_by_key(|&r| strength(r))
        })
    };
    let mut out: Vec<Tile> = Vec::new();
    for (i, (c1, f1)) in chains.iter().enumerate() {
        let (s1, e1) = (at(c1[0]), at(c1[c1.len() - 1]));
        let len1 = ((e1[0] - s1[0]).powi(2) + (e1[1] - s1[1]).powi(2)).sqrt();
        if len1 < NOTCH_LENGTH {
            continue;
        }
        let d1 = [(e1[0] - s1[0]) / len1, (e1[1] - s1[1]) / len1];
        // The open side of the ground is on the right of the run.
        let n1 = [d1[1], -d1[0]];
        let Some(t1) = tile_of(*f1) else { continue };
        if tiles[t1 as usize].band != Band::Ground {
            continue;
        }
        for (j, (c2, f2)) in chains.iter().enumerate() {
            if i >= j {
                continue;
            }
            let (s2, e2) = (at(c2[0]), at(c2[c2.len() - 1]));
            let len2 = ((e2[0] - s2[0]).powi(2) + (e2[1] - s2[1]).powi(2)).sqrt();
            if len2 < NOTCH_LENGTH {
                continue;
            }
            let d2 = [(e2[0] - s2[0]) / len2, (e2[1] - s2[1]) / len2];
            // Side by side and running the other way.
            if d1[0] * d2[0] + d1[1] * d2[1] > -crate::math::portable::cos(NOTCH_PARALLEL) {
                continue;
            }
            let Some(t2) = tile_of(*f2) else { continue };
            if tiles[t2 as usize].band != Band::Ground {
                continue;
            }
            let frame = |p: [f64; 2]| {
                let r = [p[0] - s1[0], p[1] - s1[1]];
                (r[0] * d1[0] + r[1] * d1[1], r[0] * n1[0] + r[1] * n1[1])
            };
            // How far along the first run the second one reaches, and how far off it is there.
            let (a2, a2b) = (frame(s2), frame(e2));
            let overlap = a2.0.max(a2b.0).min(len1) - a2.0.min(a2b.0).max(0.0);
            let near = c2.iter().all(|&v| {
                let (along, off) = frame(at(v));
                !(0.0..=len1).contains(&along) || (0.02..NOTCH_WIDTH).contains(&off)
            });
            // The same from the second run's side.
            let n2 = [d2[1], -d2[0]];
            let frame2 = |p: [f64; 2]| {
                let r = [p[0] - s2[0], p[1] - s2[1]];
                (r[0] * d2[0] + r[1] * d2[1], r[0] * n2[0] + r[1] * n2[1])
            };
            let near2 = c1.iter().all(|&v| {
                let (along, off) = frame2(at(v));
                !(0.0..=len2).contains(&along) || (0.02..NOTCH_WIDTH).contains(&off)
            });
            if overlap < NOTCH_LENGTH || overlap < 0.6 * len1.min(len2) || !near || !near2 {
                continue;
            }
            let height = tiles[t1 as usize].pts[0][1];
            let pt = |v: u32| {
                let p = map.vertices[v as usize];
                [p.x as i32, height, p.y as i32]
            };
            let fill: Vec<Point> = c1.iter().chain(c2.iter()).map(|&v| pt(v)).collect();
            let (p0, p1, p2) = (pt(c1[0]), pt(c1[c1.len() - 1]), pt(c2[c2.len() - 1]));
            let t = &tiles[t1 as usize];
            // Lines across the strip every few metres, so that no face of it is long.
            let along = |chain: &[u32], share: f64| -> Point {
                let lengths: Vec<f64> = chain
                    .windows(2)
                    .map(|w| {
                        let (p, q) = (at(w[0]), at(w[1]));
                        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
                    })
                    .collect();
                let mut left = share * lengths.iter().sum::<f64>();
                for (k, l) in lengths.iter().enumerate() {
                    if left <= *l || k + 1 == lengths.len() {
                        let f = if *l > 0.0 {
                            (left / l).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let (a, b) = (at(chain[k]), at(chain[k + 1]));
                        return [
                            ((a[0] + (b[0] - a[0]) * f) * f64::from(UNIT)).round() as i32,
                            height,
                            ((a[1] + (b[1] - a[1]) * f) * f64::from(UNIT)).round() as i32,
                        ];
                    }
                    left -= l;
                }
                pt(chain[chain.len() - 1])
            };
            let pieces = (len1.max(len2) / NOTCH_PIECE).ceil().max(1.0) as usize;
            let reversed: Vec<u32> = c2.iter().rev().copied().collect();
            let cuts: Vec<[Point; 2]> = (1..pieces)
                .map(|k| {
                    let share = k as f64 / pieces as f64;
                    [along(c1, share), along(&reversed, share)]
                })
                .collect();
            out.push(Tile {
                road: t.road,
                face: t.face,
                corners: None,
                pts: [p0, p1, p2, p2],
                proto: None,
                rows: None,
                fill,
                cuts,
                band: Band::Ground,
                look: t.look,
                opacity: t.opacity,
            });
        }
    }
    out
}

/// One patch laid: the faces that replace its tiles, with the face and the picture corners each
/// has, and the points they need added to `points`.
fn lay_patch(
    input: &Input,
    tiles: &[Tile],
    fixed_at: &BTreeMap<Pt, (usize, u32)>,
    offsets: &[u32],
    points: &mut Vec<Point>,
    made: &mut Vec<(LaidFace, (usize, usize), Option<PictureCorners>)>,
    report: &mut Report,
) -> Result<(), EditError> {
    let strength_of = |tiles: &[Tile], r: u32| {
        let t = &tiles[r as usize];
        (claim_of(t.band), Reverse(input.rank[t.road]), Reverse(r))
    };
    let where_ = |tiles: &[Tile]| -> String {
        let p = metres(tiles[0].pts[0]);
        format!("x {:.0} m, z {:.0} m", p[0], p[1])
    };
    let plan = |why: plan_map::PlanError, tiles: &[Tile]| {
        EditError::new(format!(
            "the junction at {} could not be laid: {}",
            where_(tiles),
            why.0
        ))
    };
    // The tiles as regions of the plan: each outline counter-clockwise. Where the tiles leave a
    // narrow notch open between two ground edges that run out from one corner (the two legs of
    // a corner cut along lines a little apart), a tile of ground fills it.
    let mut owned: Vec<Tile> = tiles.to_vec();
    let mut round = 0;
    let first = loop {
        let mut segments: Vec<Segment> = Vec::new();
        for (r, t) in owned.iter().enumerate() {
            let mut ring: Vec<Pt> = t.ring().iter().map(|&p| grid(p)).collect();
            let sign = shoelace(&ring);
            if sign == 0 {
                continue;
            }
            if sign < 0 {
                ring.reverse();
            }
            for [a, b] in &t.cuts {
                segments.push(Segment {
                    from: grid(*a),
                    to: grid(*b),
                    region: None,
                });
            }
            for k in 0..ring.len() {
                segments.push(Segment {
                    from: ring[k],
                    to: ring[(k + 1) % ring.len()],
                    region: Some(r as u32),
                });
            }
        }
        let map = plan_map::build(&segments).map_err(|e| plan(e, &owned))?;
        let notches = notch_tiles(&map, &owned, fixed_at, |r| strength_of(&owned, r));
        round += 1;
        if notches.is_empty() || round > MOST_NOTCH_ROUNDS {
            break map;
        }
        owned.extend(notches);
    };
    let tiles: &[Tile] = &owned;
    let plan = |why: plan_map::PlanError| plan(why, tiles);
    let where_ = |tiles: &[Tile]| where_(tiles);
    // What each place of the plan is laid with: the strongest tile over it.
    let strength = |r: u32| strength_of(tiles, r);
    let winner: Vec<Option<u32>> = first
        .faces
        .iter()
        .map(|f| f.cover.iter().map(|c| c.0).max_by_key(|&r| strength(r)))
        .collect();
    // The edges between places of different tiles are the new faces' outlines.
    let mut edges: Vec<Option<OutlineEdge>> = Vec::new();
    for e in &first.edges {
        let side = |f: Option<u32>| f.and_then(|f| winner[f as usize]);
        let (left, right) = (side(e.left), side(e.right));
        if left != right {
            edges.push(Some(OutlineEdge {
                from: first.vertices[e.from as usize],
                to: first.vertices[e.to as usize],
                left,
                right,
            }));
        }
    }
    straighten(&mut edges, fixed_at);
    let mut outlines: Vec<Segment> = Vec::new();
    for e in edges.iter().flatten() {
        if let Some(r) = e.left {
            outlines.push(Segment {
                from: e.from,
                to: e.to,
                region: Some(r),
            });
        }
        if let Some(r) = e.right {
            outlines.push(Segment {
                from: e.to,
                to: e.from,
                region: Some(r),
            });
        }
    }
    if outlines.is_empty() {
        return Ok(());
    }
    // Each face of the second map is the places of one tile, cut into cells; a face with a cell
    // wider than a face may be is cut in two by a line between two of its corners, and again.
    let mut second = plan_map::build(&outlines).map_err(plan)?;
    let mut cells: Vec<(u32, Vec<Cell>)>;
    let mut rounds = 0;
    loop {
        cells = Vec::new();
        let mut chords: Vec<Segment> = Vec::new();
        for (k, f) in second.faces.iter().enumerate() {
            if f.cover.is_empty() {
                // (A pocket the tiles leave between them, closed by the outlines round it.)
                continue;
            }
            let [(r, _)] = f.cover.as_slice() else {
                return Err(EditError::new(format!(
                    "the junction at {} could not be laid: a place is covered by {} tiles",
                    where_(tiles),
                    f.cover.len()
                )));
            };
            let list = second.cells(k).map_err(plan)?;
            let too_wide = list.iter().any(|c| {
                let v: Vec<Pt> = cell_ids(c)
                    .iter()
                    .map(|&i| second.vertices[i as usize])
                    .collect();
                let span = |axis: fn(&Pt) -> i64| {
                    v.iter().map(axis).max().unwrap_or(0) - v.iter().map(axis).min().unwrap_or(0)
                };
                let limit = (WIDE * f64::from(UNIT)) as i64;
                span(|p| p.x) > limit || span(|p| p.y) > limit
            });
            if too_wide {
                match chord(&second, k) {
                    Some(c) => chords.push(c),
                    None => {
                        let outline: Vec<String> = f
                            .outer
                            .iter()
                            .map(|&v| {
                                let p = second.vertices[v as usize];
                                format!(
                                    "({:.1}, {:.1})",
                                    p.x as f64 / f64::from(UNIT),
                                    p.y as f64 / f64::from(UNIT)
                                )
                            })
                            .collect();
                        return Err(EditError::new(format!(
                            "the junction at {} would make a face more than {MOST_FACE_SPAN} m across and it cannot be cut (its corners {}, {} holes)",
                            where_(tiles),
                            outline.join(" "),
                            f.holes.len()
                        )));
                    }
                }
            }
            cells.push((*r, list));
        }
        if chords.is_empty() {
            break;
        }
        rounds += 1;
        if rounds > MOST_ROUNDS {
            return Err(EditError::new(format!(
                "the junction at {} would make a face more than {MOST_FACE_SPAN} m across",
                where_(tiles)
            )));
        }
        outlines.extend(chords);
        second = plan_map::build(&outlines).map_err(plan)?;
    }
    // Corners that lie within a few millimetres of one another are one: where three edges nearly
    // meet at one place the map has corners a hair apart, and the faces between them are slivers.
    let mut open: BTreeSet<Pt> = BTreeSet::new();
    for e in &second.edges {
        if e.left.is_none() || e.right.is_none() {
            open.insert(second.vertices[e.from as usize]);
            open.insert(second.vertices[e.to as usize]);
        }
    }
    for (r, list) in &cells {
        if matches!(tiles[*r as usize].band, Band::Sidewalk | Band::Kerb) {
            for cell in list {
                open.extend(cell_ids(cell).iter().map(|&v| second.vertices[v as usize]));
            }
        }
    }
    let backup = cells.clone();
    let mut joins: Vec<(Pt, Pt)> = Vec::new();
    let mut vertices = weld(
        &second.vertices,
        &mut cells,
        fixed_at,
        &open,
        THIN,
        &mut joins,
    );
    if overlapping(&vertices, &cells) {
        // (A weld that left a corner inside a face is undone, and only the hairs are welded.)
        cells = backup;
        joins.clear();
        vertices = weld(
            &second.vertices,
            &mut cells,
            fixed_at,
            &open,
            WELD,
            &mut joins,
        );
    }
    for (gone, stays) in joins {
        if let (Some(&(a, i)), Some(&(b, j))) = (fixed_at.get(&gone), fixed_at.get(&stays)) {
            report.joins.push((offsets[a] + i, offsets[b] + j));
        }
    }
    // Which corners are on a hard surface (a road, a verge, a sidewalk or a kerb): they have the
    // height of the roads' surface; the rest hang in the ground's.
    let mut hard: BTreeMap<Pt, bool> = BTreeMap::new();
    for (r, list) in &cells {
        let is_hard = tiles[*r as usize].band != Band::Ground;
        for cell in list {
            for &v in cell_ids(cell) {
                *hard.entry(vertices[v as usize]).or_insert(false) |= is_hard;
            }
        }
    }
    let mut ids: BTreeMap<Pt, u32> = BTreeMap::new();
    for (&p, &is_hard) in &hard {
        if let Some(&(road, id)) = fixed_at.get(&p) {
            ids.insert(p, offsets[road] + id);
            continue;
        }
        let at = [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)];
        let up = if is_hard {
            input.surface.hard_height(at)
        } else {
            input
                .surface
                .ground_at(at)
                .unwrap_or_else(|| input.surface.hard_height(at))
        };
        ids.insert(p, points.len() as u32);
        points.push([
            p.x as i32,
            ((f64::from(HEIGHT) + up) * f64::from(UNIT)).round() as i32,
            p.y as i32,
        ]);
    }
    for (r, list) in &cells {
        let tile = &tiles[*r as usize];
        let ring = tile.ring();
        let outline: Vec<Pt> = ring.iter().map(|&p| grid(p)).collect();
        // The picture of the tile's look (a part of it is shown on each piece), none for the
        // ground's and for a look with a picture over it (a face's own corners hold one picture).
        let whole = if tile.band != Band::Ground && tile.look.second_texture == 0 {
            input.pictures.corners(&tile.look)
        } else {
            None
        };
        for cell in list {
            let vs = cell_ids(cell);
            let at: Vec<Pt> = vs.iter().map(|&v| vertices[v as usize]).collect();
            // A cell that is the whole tile is the tile.
            let same = at.len() == outline.len() && at.iter().all(|p| outline.contains(p));
            let ring_cw = clockwise_from(&at, grid(tile.pts[0]));
            let corner_ids: Vec<u32> = ring_cw.iter().map(|p| ids[p]).collect();
            let corners = match corner_ids.len() {
                3 => [corner_ids[0], corner_ids[1], corner_ids[2], corner_ids[2]],
                _ => [corner_ids[0], corner_ids[1], corner_ids[3], corner_ids[2]],
            };
            let mut face = LaidFace {
                corners,
                look: tile.look,
                band: tile.band,
                opacity: tile.opacity,
            };
            let mut picture = None;
            if same {
                // Its own corners, in the tile's own order. A tile made for a corner is no face of
                // the road's: it shows the picture run on from the tile it carries on, not the whole
                // picture squeezed onto it.
                face.corners = tile.pts.map(|p| ids[&grid(p)]);
                if tile.band != Band::Ground && (tile.proto.is_some() || tile.rows.is_some()) {
                    match whole {
                        Some(whole) => {
                            let at = tile.pts.map(metres);
                            let own = picture_of(tile, whole, &at).map_err(|e| {
                                EditError::new(format!("{} (at {})", e.0, where_(tiles)))
                            })?;
                            // A tile showing its own picture as it is needs no corners of its own.
                            if own != whole || tile.proto.is_some() {
                                picture = Some(own);
                                report.windowed += 1;
                            }
                        }
                        None if tile.look.second_texture != 0 => report.over_whole += 1,
                        None => report.whole_picture += 1,
                    }
                }
            } else {
                let places: Vec<V2> = ring_cw
                    .iter()
                    .map(|p| [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)])
                    .collect();
                // The four corners' places in the face's order (a triangle repeats its last).
                let order: [usize; 4] = if places.len() == 3 {
                    [0, 1, 2, 2]
                } else {
                    [0, 1, 3, 2]
                };
                let at4: [V2; 4] = order.map(|k| places[k.min(places.len() - 1)]);
                if tile.look.second_texture != 0 {
                    face.opacity = std::array::from_fn(|k| {
                        let (s, t) = parameters(tile, at4[k]);
                        mixed_opacity(tile, (clamped(s), clamped(t)))
                    });
                }
                if tile.band != Band::Ground {
                    match whole {
                        Some(whole) => {
                            picture = Some(picture_of(tile, whole, &at4).map_err(|e| {
                                EditError::new(format!(
                                    "{} (at {}, a {:?} tile of road {} at {at4:?})",
                                    e.0,
                                    where_(tiles),
                                    tile.band,
                                    tile.road
                                ))
                            })?);
                            report.windowed += 1;
                        }
                        None if tile.look.second_texture != 0 => report.over_whole += 1,
                        None => report.whole_picture += 1,
                    }
                }
            }
            made.push((face, (tile.road, tile.face), picture));
        }
    }
    Ok(())
}

/// The tile (of the road's own faces, or the tile a square corner's wedge carries on) that a tile's
/// picture is laid by, and whether its places are run on past it (a wedge's are).
fn picture_tile(tile: &Tile) -> (Tile, bool) {
    match tile.proto {
        Some(proto) => (
            Tile {
                pts: proto,
                ..tile.clone()
            },
            true,
        ),
        None => (tile.clone(), false),
    }
}

/// Where the place `p` is along a tile's even picture (in tiles, `rows`) and across it (0 .. 1).
fn picture_place(like: &Tile, run_on: bool, p: V2) -> (f64, f64) {
    let (s, t) = parameters(like, p);
    let (s, t) = if run_on {
        (s, clamped(t))
    } else {
        (clamped(s), clamped(t))
    };
    match like.rows {
        Some((first, last)) => (first + (last - first) * s, t),
        None => (s, t),
    }
}

/// The picture corners of a face of `tile` with its corners at `at` (in the face's order), the
/// picture's whole tile being `whole`: each corner where it lies in the tile's part of the picture.
/// A face's picture does not repeat: a place past the picture's end (a wedge reaching further than
/// a tile's length) shows its end.
fn picture_of(
    tile: &Tile,
    whole: PictureCorners,
    at: &[V2; 4],
) -> Result<PictureCorners, EditError> {
    let (like, run_on) = picture_tile(tile);
    let places = at.map(|p| {
        let (s, t) = picture_place(&like, run_on, p);
        (s.clamp(0.0, 1.0), t)
    });
    window(whole, like.is_triangle(), places)
}

/// How wide a cell may be across before its face is cut, in metres (a little under the limit).
const WIDE: f64 = 29.5;
/// The longest a straightened edge of a face may be, in metres, and the pieces the far edge of a
/// corner's wedge is cut in.
const LONGEST_EDGE: f64 = 24.0;
const WEDGE_PIECE: f64 = 10.0;
/// How many times the faces that are too wide are cut again.
const MOST_ROUNDS: usize = 12;

/// A line between two corners of face `face` of `map` that lies inside it and cuts it in two, the
/// corners of its outline being shared out evenly, nearest corners last; none for a face with
/// holes or a corner pair that sees none.
fn chord(map: &plan_map::PlanMap, face: usize) -> Option<Segment> {
    let f = &map.faces[face];
    if !f.holes.is_empty() {
        return None;
    }
    let ring: Vec<Pt> = f.outer.iter().map(|&v| map.vertices[v as usize]).collect();
    let n = ring.len();
    let cross = |a: Pt, b: Pt, c: Pt| -> i128 {
        i128::from(b.x - a.x) * i128::from(c.y - a.y)
            - i128::from(b.y - a.y) * i128::from(c.x - a.x)
    };
    let sign = |v: i128| v.signum();
    let mut best: Option<((usize, i128), usize, usize)> = None;
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (ring[i], ring[j]);
            if a == b {
                continue;
            }
            // Leaving the corner into the face.
            let (p, nx) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
            let d = Pt::new(a.x + (b.x - a.x), a.y + (b.y - a.y));
            let (c1, c2) = (cross(p, a, d), cross(a, nx, d));
            let convex = cross(p, a, nx) > 0;
            let inside = if convex {
                c1 > 0 && c2 > 0
            } else {
                c1 > 0 || c2 > 0
            };
            if !inside {
                continue;
            }
            let clear = (0..n).all(|k| {
                let (u, w) = (ring[k], ring[(k + 1) % n]);
                if k == i || k == j || (k + 1) % n == i || (k + 1) % n == j {
                    return true;
                }
                // The edge and the chord do not touch.
                let (s1, s2) = (sign(cross(a, b, u)), sign(cross(a, b, w)));
                let (s3, s4) = (sign(cross(u, w, a)), sign(cross(u, w, b)));
                !(s1 * s2 <= 0 && s3 * s4 <= 0)
            });
            if !clear {
                continue;
            }
            let share = (j - i).abs_diff(n - (j - i));
            let length = i128::from(b.x - a.x).pow(2) + i128::from(b.y - a.y).pow(2);
            if best.is_none_or(|(key, _, _)| (share, length) < key) {
                best = Some(((share, length), i, j));
            }
        }
    }
    best.map(|(_, i, j)| Segment {
        from: ring[i],
        to: ring[j],
        region: None,
    })
}

/// The longest an edge of a face may be to be taken as nothing and its two corners one, in metres.
const WELD: f64 = 0.15;
/// The longest an edge between two corners that no outline and no kerb touches may be to be taken as
/// nothing too, in metres: a gap between two roads' edges that is narrower is closed.
const THIN: f64 = 0.5;

/// Welds the corners of `cells` that an edge shorter than `WELD` joins into one (a corner of
/// `fixed` stays where it is, and two of them are never joined); the cells that have fewer than three
/// corners left are dropped. Returns the corners' places (those of the map's, with the welded
/// ones at the place they were welded to).
fn weld(
    vertices: &[Pt],
    cells: &mut [(u32, Vec<Cell>)],
    fixed: &BTreeMap<Pt, (usize, u32)>,
    open: &BTreeSet<Pt>,
    thin: f64,
    joined: &mut Vec<(Pt, Pt)>,
) -> Vec<Pt> {
    let limit = (WELD * f64::from(UNIT)).round() as i128;
    let thin = (thin * f64::from(UNIT)).round() as i128;
    let mut into: Vec<u32> = (0..vertices.len() as u32).collect();
    fn root(into: &mut [u32], mut v: u32) -> u32 {
        while into[v as usize] != v {
            into[v as usize] = into[into[v as usize] as usize];
            v = into[v as usize];
        }
        v
    }
    let mut short: Vec<(u32, u32)> = Vec::new();
    let mut fixed_pair: Vec<(u32, u32)> = Vec::new();
    for (_, list) in cells.iter() {
        for cell in list {
            let ids = cell_ids(cell);
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                let (pa, pb) = (vertices[a as usize], vertices[b as usize]);
                let d = (i128::from(pa.x - pb.x), i128::from(pa.y - pb.y));
                let d2 = d.0 * d.0 + d.1 * d.1;
                if d2 <= limit * limit
                    || (d2 <= thin * thin && !open.contains(&pa) && !open.contains(&pb))
                {
                    short.push((a.min(b), a.max(b)));
                }
            }
        }
    }
    // Corners that no edge of a cell joins but that lie within `WELD` of each other are candidates
    // too: they leave a sliver between faces that meet only at one of them.
    let mut by_x: Vec<u32> = (0..vertices.len() as u32).collect();
    by_x.sort_by_key(|&v| (vertices[v as usize].x, v));
    for (k, &a) in by_x.iter().enumerate() {
        let pa = vertices[a as usize];
        for &b in &by_x[k + 1..] {
            let pb = vertices[b as usize];
            let (dx, dy) = (i128::from(pb.x - pa.x), i128::from(pb.y - pa.y));
            if dx > limit {
                break;
            }
            if dx * dx + dy * dy <= limit * limit {
                short.push((a.min(b), a.max(b)));
            }
        }
    }
    short.sort_by_key(|&(a, b)| {
        let (pa, pb) = (vertices[a as usize], vertices[b as usize]);
        (
            i128::from(pa.x - pb.x).pow(2) + i128::from(pa.y - pb.y).pow(2),
            a,
            b,
        )
    });
    short.dedup();
    let corners: Vec<Vec<u32>> = cells
        .iter()
        .flat_map(|(_, list)| list.iter().map(|c| cell_ids(c).to_vec()))
        .collect();
    for (a, b) in short {
        let (ra, rb) = (root(&mut into, a), root(&mut into, b));
        if ra == rb {
            continue;
        }
        let (fa, fb) = (
            fixed.contains_key(&vertices[ra as usize]),
            fixed.contains_key(&vertices[rb as usize]),
        );
        // The corner that goes into the other, and the one that stays.
        let (gone, stays) = match (fa, fb) {
            // Two corners of the roads' own faces are one when they are this near.
            (true, true) => {
                fixed_pair.push((ra.max(rb), ra.min(rb)));
                (ra.max(rb), ra.min(rb))
            }
            (true, false) => (rb, ra),
            (false, true) => (ra, rb),
            (false, false) => (ra.max(rb), ra.min(rb)),
        };
        // No face may turn over or fold by the move.
        into[gone as usize] = stays;
        let spoils = corners.iter().any(|ids| {
            if !ids.iter().any(|&v| root(&mut into, v) == stays) {
                return false;
            }
            let mut ring: Vec<u32> = ids.iter().map(|&v| root(&mut into, v)).collect();
            ring.dedup();
            while ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
                ring.pop();
            }
            if ring.len() < 3 {
                return false;
            }
            let at = |v: u32| vertices[v as usize];
            let n = ring.len();
            (0..n).any(|k| {
                let (p, q, r) = (at(ring[k]), at(ring[(k + 1) % n]), at(ring[(k + 2) % n]));
                i128::from(q.x - p.x) * i128::from(r.y - p.y)
                    - i128::from(q.y - p.y) * i128::from(r.x - p.x)
                    <= 0
            })
        });
        // ... nor an edge that the move makes cross another.
        let crosses = !spoils && {
            let at = |v: u32| vertices[v as usize];
            let orient = |p: Pt, q: Pt, r: Pt| {
                (i128::from(q.x - p.x) * i128::from(r.y - p.y)
                    - i128::from(q.y - p.y) * i128::from(r.x - p.x))
                .signum()
            };
            let mut moved: Vec<(u32, u32)> = Vec::new();
            let mut others: Vec<(u32, u32)> = Vec::new();
            for ids in &corners {
                let ring: Vec<u32> = ids.iter().map(|&v| root(&mut into, v)).collect();
                let touches = ids.iter().any(|&v| root(&mut into, v) == stays);
                for k in 0..ring.len() {
                    let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                    if p == q {
                        continue;
                    }
                    if touches && (p == stays || q == stays) {
                        moved.push((p, q));
                    } else {
                        others.push((p, q));
                    }
                }
            }
            moved.iter().any(|&(p, q)| {
                others.iter().any(|&(u, w)| {
                    if u == p || u == q || w == p || w == q {
                        return false;
                    }
                    orient(at(p), at(q), at(u)) * orient(at(p), at(q), at(w)) < 0
                        && orient(at(u), at(w), at(p)) * orient(at(u), at(w), at(q)) < 0
                })
            })
        };
        if spoils || crosses {
            into[gone as usize] = gone;
        }
    }
    for &(gone, stays) in &fixed_pair {
        if root(&mut into, gone) != gone {
            joined.push((vertices[gone as usize], vertices[stays as usize]));
        }
    }
    let at: Vec<Pt> = (0..vertices.len() as u32)
        .map(|v| vertices[root(&mut into, v) as usize])
        .collect();
    // The cells with their corners welded: a cell that keeps three or four distinct corners in the
    // same turn stays, the others are gone.
    for (_, list) in cells.iter_mut() {
        let mut kept: Vec<Cell> = Vec::with_capacity(list.len());
        for cell in list.iter() {
            let mut ids: Vec<u32> = cell_ids(cell).iter().map(|&v| root(&mut into, v)).collect();
            ids.dedup();
            while ids.len() > 1 && ids[0] == ids[ids.len() - 1] {
                ids.pop();
            }
            let ring: Vec<Pt> = ids.iter().map(|&v| vertices[v as usize]).collect();
            if ids.len() < 3 || shoelace(&ring) <= 0 {
                continue;
            }
            kept.push(match ids.len() {
                3 => Cell::Triangle([ids[0], ids[1], ids[2]]),
                _ => Cell::Quad([ids[0], ids[1], ids[2], ids[3]]),
            });
        }
        *list = kept;
    }
    // (Vertices are looked up by their roots from here on.)
    let mut out = vertices.to_vec();
    for (v, p) in at.iter().enumerate() {
        out[v] = *p;
    }
    out
}

/// Whether a corner of some cell lies inside another cell, or two cells lie over one another by
/// their corners (a face that came out folded over).
fn overlapping(vertices: &[Pt], cells: &[(u32, Vec<Cell>)]) -> bool {
    let polys: Vec<Vec<Pt>> = cells
        .iter()
        .flat_map(|(_, list)| {
            list.iter()
                .map(|c| cell_ids(c).iter().map(|&v| vertices[v as usize]).collect())
        })
        .collect();
    let used: BTreeSet<Pt> = polys.iter().flatten().copied().collect();
    let orient = |p: Pt, q: Pt, r: Pt| {
        (i128::from(q.x - p.x) * i128::from(r.y - p.y)
            - i128::from(q.y - p.y) * i128::from(r.x - p.x))
        .signum()
    };
    polys.iter().any(|poly| {
        let (x0, x1) = (
            poly.iter().map(|p| p.x).min().unwrap_or(0),
            poly.iter().map(|p| p.x).max().unwrap_or(0),
        );
        let (y0, y1) = (
            poly.iter().map(|p| p.y).min().unwrap_or(0),
            poly.iter().map(|p| p.y).max().unwrap_or(0),
        );
        used.range(Pt::new(x0, i64::MIN)..=Pt::new(x1, i64::MAX))
            .any(|&q| {
                q.y >= y0
                    && q.y <= y1
                    && !poly.contains(&q)
                    && (0..poly.len()).all(|k| orient(poly[k], poly[(k + 1) % poly.len()], q) > 0)
            })
    })
}

/// An edge between the places of two tiles: the tile on its left and the one on its right.
#[derive(Clone, Copy, Debug)]
struct OutlineEdge {
    from: Pt,
    to: Pt,
    left: Option<u32>,
    right: Option<u32>,
}

/// Joins the edges that meet in a corner nothing else meets at and that run straight on, between
/// the same two tiles, into one: a corner the faces would otherwise all have (a flat one where
/// another tile's edge was crossed and is gone) is not one. The corners of `keep` stay.
fn straighten(edges: &mut [Option<OutlineEdge>], keep: &BTreeMap<Pt, (usize, u32)>) {
    loop {
        let mut at: BTreeMap<Pt, Vec<usize>> = BTreeMap::new();
        for (k, e) in edges.iter().enumerate() {
            if let Some(e) = e {
                at.entry(e.from).or_default().push(k);
                at.entry(e.to).or_default().push(k);
            }
        }
        let mut joined = false;
        for (&v, list) in &at {
            let [k1, k2] = list.as_slice() else { continue };
            if keep.contains_key(&v) {
                continue;
            }
            let (Some(mut e1), Some(mut e2)) = (edges[*k1], edges[*k2]) else {
                continue;
            };
            // Both run the way of the first: e1 into the corner, e2 out of it.
            if e1.to != v {
                e1 = OutlineEdge {
                    from: e1.to,
                    to: e1.from,
                    left: e1.right,
                    right: e1.left,
                };
            }
            if e2.from != v {
                e2 = OutlineEdge {
                    from: e2.to,
                    to: e2.from,
                    left: e2.right,
                    right: e2.left,
                };
            }
            let (d1, d2) = (
                (v.x - e1.from.x, v.y - e1.from.y),
                (e2.to.x - v.x, e2.to.y - v.y),
            );
            let straight = i128::from(d1.0) * i128::from(d2.1)
                == i128::from(d1.1) * i128::from(d2.0)
                && i128::from(d1.0) * i128::from(d2.0) + i128::from(d1.1) * i128::from(d2.1) > 0;
            let long = (i128::from(e2.to.x - e1.from.x).pow(2)
                + i128::from(e2.to.y - e1.from.y).pow(2)) as f64
                > (LONGEST_EDGE * f64::from(UNIT)).powi(2);
            if !straight || long || e1.left != e2.left || e1.right != e2.right || e1.from == e2.to {
                continue;
            }
            edges[*k1] = Some(OutlineEdge {
                from: e1.from,
                to: e2.to,
                left: e1.left,
                right: e1.right,
            });
            edges[*k2] = None;
            joined = true;
            // (The corner lists are out of date: work them out again.)
            break;
        }
        if !joined {
            return;
        }
    }
}

fn cell_ids(cell: &Cell) -> &[u32] {
    match cell {
        Cell::Triangle(v) => v,
        Cell::Quad(v) => v,
    }
}

/// The corners of a cell (counter-clockwise) as the face's outline runs: clockwise, from the corner
/// nearest `first`.
fn clockwise_from(ccw: &[Pt], first: Pt) -> Vec<Pt> {
    let mut ring: Vec<Pt> = ccw.iter().rev().copied().collect();
    let near = (0..ring.len())
        .min_by_key(|&k| {
            let d = (ring[k].x - first.x, ring[k].y - first.y);
            i128::from(d.0) * i128::from(d.0) + i128::from(d.1) * i128::from(d.1)
        })
        .unwrap_or(0);
    ring.rotate_left(near);
    ring
}

/// Where the place `p` is in a tile, as (s, t) with the tile's corner 0 at (0, 0), 1 at (1, 0), 2 at
/// (0, 1) and 3 at (1, 1) (a triangle: the shares of its corners 1 and 2).
fn parameters(tile: &Tile, p: V2) -> (f64, f64) {
    let at = |k: usize| metres(tile.pts[k]);
    let (c0, c1, c2, c3) = (at(0), at(1), at(2), at(3));
    let cross = |a: V2, b: V2| a[0] * b[1] - a[1] * b[0];
    let sub = |a: V2, b: V2| [a[0] - b[0], a[1] - b[1]];
    let h = sub(p, c0);
    let e = sub(c1, c0);
    let f = sub(c2, c0);
    if tile.is_triangle() {
        let d = cross(e, f);
        if d.abs() < 1.0e-18 {
            return (0.0, 0.0);
        }
        return (cross(h, f) / d, cross(e, h) / d);
    }
    let g = [c0[0] - c1[0] - c2[0] + c3[0], c0[1] - c1[1] - c2[1] + c3[1]];
    let k2 = cross(g, f);
    let k1 = cross(e, f) + cross(h, g);
    let k0 = cross(h, e);
    // p = c0 + s e + t f + s t g, solved for t: k2 t^2 + k1 t + k0 = 0 (the corners' ring is
    // 0, 1, 3, 2, so t runs from corner 0 towards corner 2).
    let t_roots: Vec<f64> = if k2.abs() < 1.0e-12 {
        if k1.abs() < 1.0e-18 {
            vec![0.0]
        } else {
            vec![-k0 / k1]
        }
    } else {
        let w = k1 * k1 - 4.0 * k0 * k2;
        if w < 0.0 {
            vec![-k1 / (2.0 * k2)]
        } else {
            let r = w.sqrt();
            vec![(-k1 - r) / (2.0 * k2), (-k1 + r) / (2.0 * k2)]
        }
    };
    let out_of = |t: f64| (-t).max(t - 1.0).max(0.0);
    let t = t_roots
        .into_iter()
        .min_by(|a, b| out_of(*a).total_cmp(&out_of(*b)))
        .unwrap_or(0.0);
    let (px, py) = (e[0] + g[0] * t, e[1] + g[1] * t);
    let s = if px.abs() >= py.abs() {
        (h[0] - f[0] * t) / px
    } else {
        (h[1] - f[1] * t) / py
    };
    (s, t)
}

/// A place's parameter in a tile, a place a little off the tile (a corner moved by a weld) put on
/// its edge.
fn clamped(v: f64) -> f64 {
    if (-OFF_EDGE..=1.0 + OFF_EDGE).contains(&v) {
        v.clamp(0.0, 1.0)
    } else {
        v
    }
}

/// How far off a tile (as a share of it) a corner may come and still show the picture at the tile's
/// edge.
const OFF_EDGE: f64 = 1.0e9;

/// The opacity of the picture over a face at the place (s, t) of a tile, from the tile's own.
fn mixed_opacity(tile: &Tile, (s, t): (f64, f64)) -> u8 {
    let o = |k: usize| f64::from(tile.opacity[k]);
    let v = if tile.is_triangle() {
        o(0) + (o(1) - o(0)) * s + (o(2) - o(0)) * t
    } else {
        (1.0 - s) * (1.0 - t) * o(0) + s * (1.0 - t) * o(1) + (1.0 - s) * t * o(2) + s * t * o(3)
    };
    v.round().clamp(0.0, 255.0) as u8
}

/// The picture corners of a part of a tile whose picture's corners are `whole`: the four places of
/// the part's corners in the tile.
fn window(
    whole: PictureCorners,
    triangle: bool,
    at: [(f64, f64); 4],
) -> Result<PictureCorners, EditError> {
    let mut out = [[0u32; 2]; 4];
    for (k, &(s, t)) in at.iter().enumerate() {
        for axis in 0..2 {
            let w = |c: usize| f64::from(whole[c][axis]);
            let value = if triangle {
                w(0) + (w(1) - w(0)) * s + (w(2) - w(0)) * t
            } else {
                (1.0 - s) * (1.0 - t) * w(0)
                    + s * (1.0 - t) * w(1)
                    + (1.0 - s) * t * w(2)
                    + s * t * w(3)
            }
            .round();
            if !(0.0..=f64::from(u32::MAX)).contains(&value) {
                return Err(EditError::new(
                    "a face of a junction shows a picture that runs outside the 255 pages the coordinates hold",
                ));
            }
            out[k][axis] = value as u32;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::check::course_problem;
    use super::super::image::is_drawn;
    use super::super::lines::LinePoint;
    use super::super::lines::Spec;
    use super::super::road_junction::tests as j;
    use super::super::road_line::{Built, JunctionBuild, Road, build_stage_pictured};
    use super::*;

    fn patched(mut roads: Vec<(Line, Road)>) -> Vec<(Line, Road)> {
        for (_, r) in &mut roads {
            r.junctions = JunctionBuild::Patch;
        }
        roads
    }

    fn records() -> PictureRecords {
        let mut r = PictureRecords::default();
        let mut record = [0u8; 16];
        for c in 0..4usize {
            let (u, v) = (0x3F00 * (c as u16 & 1), 0x3F00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        for t in [0x44u16, 0x45, 0x50, 0x51, 0x57, 0x60] {
            r.add(t, 0x10, &record);
        }
        r
    }

    fn build(roads: &[(Line, Road)]) -> Result<Built, EditError> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage_pictured(&refs, &[], &RoadWork::new(), &records())
    }

    /// A road's line drawn through `metres`.
    fn road(id: u32, metres: &[(f64, f64)], main: bool) -> (Line, Road) {
        let mut l = j::line(id, &[(0, 0), (1, 1)], main);
        l.0.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new((x * 1000.0).round() as i32, (z * 1000.0).round() as i32))
            .collect();
        j::plain(l)
    }

    /// The thin faces of the road, the verge, the sidewalks and the kerbs near `near`: the smallest
    /// angle of any face, the faces with a corner under 3 degrees and a width over 5 cm (a needle),
    /// and the faces under 5 cm wide and over half a metre long (a sliver). The ground's are not
    /// told: it is cut freely.
    fn needles(b: &Built, near: [f64; 2], reach: f64) -> (f64, usize, usize) {
        let (mut least, mut needles, mut slivers) = (180.0f64, 0, 0);
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) || matches!(b.bands.get(n), Some(Band::Ground) | None) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&n| b.image.points[n as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            // (A quad's outline runs through its corners 0, 1, 3, 2.)
            let c: Vec<[f64; 3]> = if c.len() == 4 && c[2] != c[3] {
                vec![c[0], c[1], c[3], c[2]]
            } else {
                c.into_iter().take(3).collect()
            };
            if c.len() < 3
                || c.iter()
                    .all(|p| (p[0] - near[0]).abs() > reach || (p[2] - near[1]).abs() > reach)
            {
                continue;
            }
            let mut worst = 180.0f64;
            let mut twice_area = 0.0;
            let mut longest = 0.0f64;
            for k in 0..c.len() {
                let (a, p, q) = (c[k], c[(k + 1) % c.len()], c[(k + c.len() - 1) % c.len()]);
                let (u, v) = ([p[0] - a[0], p[2] - a[2]], [q[0] - a[0], q[2] - a[2]]);
                let angle = crate::math::portable::atan2(
                    (u[0] * v[1] - u[1] * v[0]).abs(),
                    u[0] * v[0] + u[1] * v[1],
                )
                .to_degrees();
                worst = worst.min(angle);
                twice_area += a[0] * p[2] - p[0] * a[2];
                for o in &c {
                    longest = longest.max(((o[0] - a[0]).powi(2) + (o[2] - a[2]).powi(2)).sqrt());
                }
            }
            let width = twice_area.abs() / longest.max(1.0e-9);
            least = least.min(worst);
            let tell = |what: &str| {
                if std::env::var("P1_NEEDLES").is_ok() {
                    eprintln!(
                        "  {what} {:?} angle {worst:.2} width {width:.3} long {longest:.2}: {:?}",
                        b.bands.get(n),
                        c.iter().map(|p| (p[0], p[2], p[1])).collect::<Vec<_>>()
                    );
                }
            };
            if worst < 3.0 && width > 0.05 {
                needles += 1;
                tell("needle");
            } else if width < 0.05 && longest > 0.5 {
                slivers += 1;
                tell("sliver");
            }
        }
        (least, needles, slivers)
    }

    /// The corners that lie on the middle of another face's edge in the plan and are not corners of
    /// that face, where the height there is more than a centimetre off the edge's (a crack the sky
    /// or the wheels would find), over all the faces.
    fn t_cracks(b: &Built) -> Vec<String> {
        let drawn: Vec<(usize, Vec<u32>)> = b
            .image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| is_drawn(f))
            .map(|(n, f)| {
                let c = b.image.corner_numbers(f);
                // (A quad's outline runs through its corners 0, 1, 3, 2.)
                let ids = if c.len() == 4 && c[2] != c[3] {
                    vec![c[0], c[1], c[3], c[2]]
                } else {
                    c.into_iter().take(3).collect()
                };
                (n, ids)
            })
            .collect();
        let at = |id: u32| b.image.points[id as usize].map(|v| f64::from(v) / f64::from(UNIT));
        let mut index: BTreeMap<(i32, i32), BTreeSet<u32>> = BTreeMap::new();
        for (_, ids) in &drawn {
            for &id in ids {
                let p = at(id);
                index
                    .entry(((p[0] / 4.0).floor() as i32, (p[2] / 4.0).floor() as i32))
                    .or_default()
                    .insert(id);
            }
        }
        let mut out = Vec::new();
        for (n, ids) in &drawn {
            for k in 0..ids.len() {
                let (a, c) = (ids[k], ids[(k + 1) % ids.len()]);
                let (pa, pc) = (at(a), at(c));
                let len2 = (pc[0] - pa[0]).powi(2) + (pc[2] - pa[2]).powi(2);
                if len2 < 1.0e-6 {
                    continue;
                }
                let (x0, x1) = (pa[0].min(pc[0]), pa[0].max(pc[0]));
                let (z0, z1) = (pa[2].min(pc[2]), pa[2].max(pc[2]));
                for cx in ((x0 / 4.0).floor() as i32)..=((x1 / 4.0).floor() as i32) {
                    for cz in ((z0 / 4.0).floor() as i32)..=((z1 / 4.0).floor() as i32) {
                        for &q in index.get(&(cx, cz)).into_iter().flatten() {
                            if q == a || q == c {
                                continue;
                            }
                            let pq = at(q);
                            if pq == pa || pq == pc {
                                continue;
                            }
                            let t = ((pq[0] - pa[0]) * (pc[0] - pa[0])
                                + (pq[2] - pa[2]) * (pc[2] - pa[2]))
                                / len2;
                            let off = ((pq[0] - pa[0]) * (pc[2] - pa[2])
                                - (pq[2] - pa[2]) * (pc[0] - pa[0]))
                                .abs()
                                / len2.sqrt();
                            let up = pa[1] + (pc[1] - pa[1]) * t;
                            if t > 0.0005 && t < 0.9995 && off < 0.003 && (pq[1] - up).abs() > 0.01
                            {
                                if std::env::var("P1_GAPS").is_ok() {
                                    for (m, other) in &drawn {
                                        if other.contains(&q) || other.contains(&a) {
                                            eprintln!(
                                                "    face {m} {:?} ids {other:?}, q = {q}, a = {a}, c = {c}: {:?}",
                                                b.bands.get(*m),
                                                other
                                                    .iter()
                                                    .map(|&i| {
                                                        let p = at(i);
                                                        (p[0], p[2], p[1])
                                                    })
                                                    .collect::<Vec<_>>()
                                            );
                                        }
                                    }
                                }
                                out.push(format!(
                                    "face {n} ({:?}, corners {:?}): corner at x {:.2}, z {:.2} is {:.3} m off the edge's height",
                                    b.bands.get(*n),
                                    ids.iter().map(|&i| { let p = at(i); (p[0], p[2], p[1]) }).collect::<Vec<_>>(),
                                    pq[0],
                                    pq[2],
                                    pq[1] - up
                                ));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// What is wrong with a stage, if anything: refused, a course the game would refuse, faces on
    /// one another, cracks, gaps near `at`.
    fn flaws(built: &Result<Built, EditError>, what: &str, at: [f64; 2]) -> Vec<String> {
        let b = match built {
            Ok(b) => b,
            Err(e) => return vec![format!("{what}: refused: {}", e.0)],
        };
        let mut out = Vec::new();
        if let Some(p) = course_problem(&b.image.pack()) {
            out.push(format!("{what}: {p}"));
        }
        let found = j::all_overlaps(b);
        if !found.is_empty() {
            out.push(format!(
                "{what}: {} overlaps, the first {:?}",
                found.len(),
                found[0]
            ));
        }
        for band in [Band::Road, Band::Verge, Band::Sidewalk, Band::Kerb] {
            let n = j::cracks(b, band);
            if n > 0 {
                out.push(format!("{what}: {n} cracks in {band:?}"));
            }
        }
        let cracks = t_cracks(b);
        if !cracks.is_empty() {
            out.push(format!(
                "{what}: {} T cracks, the first: {}",
                cracks.len(),
                cracks[0]
            ));
        }
        let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        let gaps = crate::stage_edit::gaps::gaps(&b.image, (at[0], at[1]), 30.0, &drawn);
        let told = b
            .warnings
            .iter()
            .filter(|w| w.message.contains("where the sky may show"))
            .count();
        if !gaps.is_empty() && told > 0 {
            eprintln!("{what}: {} gaps, told {told} times", gaps.len());
        } else if !gaps.is_empty() {
            out.push(format!(
                "{what}: {} gaps, the first {:?}",
                gaps.len(),
                gaps[0]
            ));
        }
        if !gaps.is_empty() && std::env::var("P1_GAPS").is_ok() {
            {
                let g = gaps[0].from;
                for (n, f) in b.image.faces.iter().enumerate() {
                    if !is_drawn(f) {
                        continue;
                    }
                    let c: Vec<[f64; 3]> = b
                        .image
                        .corner_numbers(f)
                        .iter()
                        .map(|&q| {
                            b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT))
                        })
                        .collect();
                    if c.iter()
                        .any(|p| (p[0] - g[0]).abs() < 3.0 && (p[2] - g[2]).abs() < 3.0)
                    {
                        eprintln!(
                            "    face {n} {:?}: {:?}",
                            b.bands.get(n),
                            c.iter().map(|p| (p[0], p[2], p[1])).collect::<Vec<_>>()
                        );
                    }
                }
            }
        }
        out
    }

    fn report(what: &str, roads: Vec<(Line, Road)>, at: [f64; 2], allow: usize) -> Vec<String> {
        let today = j::stage(&roads);
        let made = build(&patched(roads));
        let mut bad = flaws(&made, what, at);
        if let (Ok(dir), Ok(b)) = (std::env::var("P1_DRAW"), &made) {
            let name = what.replace([' ', '%', ','], "_");
            draw(b, &format!("{dir}/{name}.svg"), at, 40.0);
        }
        if let (Ok(t), Ok(b)) = (&today, &made) {
            let (least, count, slivers) = needles(b, at, 40.0);
            let count = count + slivers;
            // (Slivers are the faces under 5 cm wide: none, but where a road's edge and another's
            // run within a hair of one another at a sharp angle, a few are left.)
            let left = if what.starts_with("5-star") {
                1
            } else if what.contains("turning 60, side road at 60") {
                2
            } else {
                0
            };
            if slivers > left {
                bad.push(format!("{what}: {slivers} slivers (at most {left})"));
            }
            eprintln!(
                "{what}: faces {} (today {}), pictures {}, least angle {least:.1}, needles and slivers {count}, notes {}",
                b.image.faces.len(),
                t.image.faces.len(),
                b.image.pictures.len(),
                b.notes.len()
            );
            if count > allow {
                bad.push(format!(
                    "{what}: {count} needles and slivers (at most {allow}), least angle {least:.2}"
                ));
            }
        }
        bad
    }

    /// The faces round `at` as an SVG drawing in `path` (a look at what was made).
    fn draw(b: &Built, path: &str, at: [f64; 2], half: f64) {
        let scale = 1000.0 / (2.0 * half);
        let mut svg = String::from(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1000' height='1000' viewBox='0 0 1000 1000'><rect width='1000' height='1000' fill='white'/>",
        );
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let ring: Vec<[f64; 3]> = if c.len() == 4 && c[2] != c[3] {
                vec![c[0], c[1], c[3], c[2]]
            } else {
                c.iter().take(3).copied().collect()
            };
            if ring
                .iter()
                .all(|p| (p[0] - at[0]).abs() > half || (p[2] - at[1]).abs() > half)
            {
                continue;
            }
            let fill = match b.bands.get(n) {
                Some(Band::Road) => "#9a9a9a",
                Some(Band::Verge) => "#d8c9a0",
                Some(Band::Ground) => "#b9dcae",
                Some(Band::Sidewalk) => "#c9c9ff",
                Some(Band::Kerb) => "#ffb0b0",
                _ => "#ffffff",
            };
            let points: Vec<String> = ring
                .iter()
                .map(|p| {
                    format!(
                        "{:.2},{:.2}",
                        (p[0] - at[0] + half) * scale,
                        1000.0 - (p[2] - at[1] + half) * scale
                    )
                })
                .collect();
            svg += &format!(
                "<polygon points='{}' fill='{fill}' stroke='black' stroke-width='0.6'/>",
                points.join(" ")
            );
        }
        svg += "</svg>";
        std::fs::write(path, svg).unwrap();
    }

    // (The tests look at what they build with environment variables: P1_DRAW=dir writes an SVG
    // of each layout, P1_NEEDLES lists the thin faces, P1_GAPS the faces round the first gap.)
    #[test]
    fn the_plain_junctions_are_laid() {
        let mut bad = Vec::new();
        let main = || j::main_road();
        bad.extend(report(
            "T",
            vec![main(), road(2, &[(300.0, 0.0), (300.0, 120.0)], false)],
            [300.0, 0.0],
            0,
        ));
        bad.extend(report(
            "crossing",
            vec![main(), road(2, &[(300.0, -120.0), (300.0, 120.0)], false)],
            [300.0, 0.0],
            0,
        ));
        bad.extend(report(
            "Y",
            vec![
                road(1, &[(0.0, 0.0), (300.0, 0.0)], true),
                road(2, &[(300.0, 0.0), (500.0, 100.0)], false),
                road(3, &[(300.0, 0.0), (500.0, -100.0)], false),
            ],
            [300.0, 0.0],
            2,
        ));
        let star = |k: usize| {
            let a = (72.0 * k as f64 + 20.0).to_radians();
            (
                300.0 + 150.0 * crate::math::portable::cos(a),
                150.0 * crate::math::portable::sin(a),
            )
        };
        bad.extend(report(
            "5-star",
            vec![
                road(1, &[(0.0, 0.0), (300.0, 0.0)], true),
                road(2, &[(300.0, 0.0), star(1)], false),
                road(3, &[(300.0, 0.0), star(2)], false),
                road(4, &[(300.0, 0.0), star(3)], false),
                road(5, &[(300.0, 0.0), star(4)], false),
            ],
            [300.0, 0.0],
            15,
        ));
        bad.extend(report(
            "two junctions 5 m apart",
            vec![
                main(),
                road(2, &[(300.0, 0.0), (300.0, 120.0)], false),
                road(3, &[(305.0, 0.0), (305.0, -120.0)], false),
            ],
            [300.0, 0.0],
            0,
        ));
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    #[test]
    fn forks_at_every_angle_and_height_are_laid() {
        let mut bad = Vec::new();
        for degrees in [5.0, 10.0, 20.0, 29.0] {
            for lift in [0.0, 8.0, 20.0, -8.0, -40.0] {
                let mut fork = j::fork_roads(degrees, 0);
                fork[0] = j::plain(j::lifted_main(lift));
                // (The 29 degree fork has one needle: a face 8 m long and 12 cm wide between a
                // cut across the side road and the edge of the road it leaves.)
                let allow = 0;
                bad.extend(report(
                    &format!("fork {degrees} at {lift}"),
                    fork,
                    [300.0, 0.0],
                    allow,
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn a_crossroads_on_a_slope_is_laid() {
        let mut main = j::sloping_main(60.0);
        main.0.points.truncate(3);
        let cross = road(2, &[(300.0, -120.0), (300.0, 120.0)], false);
        let bad = report("crossroads on 20 %", vec![main, cross], [300.0, 0.0], 0);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn junctions_on_a_bent_road_are_laid() {
        let mut bad = Vec::new();
        for (radius, turn, angles) in [
            (1000.0, 4.0, [15.0, -15.0]),
            (100.0, 40.0, [-15.0, -25.0]),
            (100.0, 60.0, [-60.0, 60.0]),
        ] {
            for angle in angles {
                let roads = j::bent_host_with_side(radius, turn, angle, 0);
                let (at, middle) = j::bent_centre(radius, turn);
                let p = at(middle);
                // (The needles left are thin faces between a cut across one road and the edge of
                // the other where they are within a few decimetres of one another.)
                let allow = if turn >= 60.0 {
                    6
                } else if turn >= 40.0 {
                    3
                } else {
                    0
                };
                bad.extend(report(
                    &format!("bend {radius} m turning {turn}, side road at {angle}"),
                    roads,
                    p,
                    allow,
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn the_same_roads_make_the_same_bytes() {
        let roads = patched(vec![
            j::main_road(),
            road(2, &[(300.0, 0.0), (330.0, 120.0)], false),
        ]);
        let (a, b) = (build(&roads).unwrap(), build(&roads).unwrap());
        assert_eq!(a.image.pack(), b.image.pack());
        assert_eq!(a.image.pictures, b.image.pictures);
    }

    #[test]
    fn an_l_with_a_square_corner() {
        let mut l = road(1, &[(0.0, 0.0), (150.0, 0.0), (150.0, 150.0)], true);
        l.0.points[1].corner = Some(0);
        let b = build(&patched(vec![l])).unwrap();
        if let Ok(dir) = std::env::var("P1_DRAW") {
            draw(&b, &format!("{dir}/l.svg"), [150.0, 0.0], 40.0);
        }
        eprintln!("faces {}", b.image.faces.len());
    }

    #[test]
    fn the_owners_track_with_its_square_corners_is_laid() {
        // (The owner's track as it is now: seven road lines, three more junctions than the
        // older copy the hub tests use.)
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1214_lines.toml"
        ))
        .unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        let made = build(&patched(roads.clone()));
        let b = made.as_ref().unwrap_or_else(|e| panic!("{}", e.0));
        let today = j::stage(&roads).unwrap();
        eprintln!(
            "the owner's track: {} faces (today {}), {} windows, {} warnings (today {})",
            b.image.faces.len(),
            today.image.faces.len(),
            b.image.pictures.len(),
            b.warnings.len(),
            today.warnings.len()
        );
        if let Ok(dir) = std::env::var("P1_DRAW") {
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
            let drawn = |b: &Built| -> Vec<u32> {
                (0..b.image.faces.len() as u32)
                    .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                    .collect()
            };
            if let Ok(z) = std::env::var("P1_ZOOM") {
                let v: Vec<f64> = z.split(',').map(|t| t.parse().unwrap()).collect();
                draw(b, &format!("{dir}/zoom.svg"), [v[0], v[1]], v[2]);
            }
            for (k, place) in net.places.iter().filter(|p| p.is_meeting()).enumerate() {
                draw(&today, &format!("{dir}/owner_{k}_hubs.svg"), place.at, 45.0);
                draw(b, &format!("{dir}/owner_{k}_patch.svg"), place.at, 45.0);
                let gaps = |b: &Built| {
                    crate::stage_edit::gaps::gaps(
                        &b.image,
                        (place.at[0], place.at[1]),
                        40.0,
                        &drawn(b),
                    )
                    .len()
                };
                let near = |b: &Built| {
                    j::all_overlaps(b)
                        .iter()
                        .filter(|o| {
                            (o.at[0] - place.at[0]).abs() < 45.0
                                && (o.at[2] - place.at[1]).abs() < 45.0
                        })
                        .count()
                };
                if std::env::var("P1_GAPS").is_ok() {
                    for g in crate::stage_edit::gaps::gaps(
                        &b.image,
                        (place.at[0], place.at[1]),
                        40.0,
                        &drawn(b),
                    ) {
                        eprintln!("  gap {:?} -> {:?} (faces {:?})", g.from, g.to, g.face);
                        for (n, f) in b.image.faces.iter().enumerate() {
                            if !is_drawn(f) {
                                continue;
                            }
                            let c: Vec<[f64; 3]> = b
                                .image
                                .corner_numbers(f)
                                .iter()
                                .map(|&q| {
                                    b.image.points[q as usize]
                                        .map(|v| f64::from(v) / f64::from(UNIT))
                                })
                                .collect();
                            if c.iter().any(|p| {
                                (p[0] - g.from[0]).abs() < 0.6 && (p[2] - g.from[2]).abs() < 0.6
                            }) {
                                eprintln!(
                                    "      face {n} {:?} {:?}",
                                    b.bands.get(n),
                                    c.iter().map(|p| (p[0], p[2])).collect::<Vec<_>>()
                                );
                            }
                        }
                    }
                }
                eprintln!(
                    "junction {k} at {:?}: gaps hubs {} patch {}, overlaps hubs {} patch {}",
                    place.at,
                    gaps(&today),
                    gaps(b),
                    near(&today),
                    near(b)
                );
            }
        }
        // No gap within 30 m of any junction (the ground's far rim lies over the stage's own
        // ground and is not looked at).
        {
            let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
            let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
            let drawn: Vec<u32> = (0..b.image.faces.len() as u32)
                .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                .collect();
            let mut bad = Vec::new();
            for place in net.places.iter().filter(|p| p.is_meeting()) {
                let found = crate::stage_edit::gaps::gaps(
                    &b.image,
                    (place.at[0], place.at[1]),
                    30.0,
                    &drawn,
                );
                if !found.is_empty() && std::env::var("P1_GAPS").is_ok() {
                    for g in &found {
                        eprintln!("  gap {:?} -> {:?}", g.from, g.to);
                        for (n, f) in b.image.faces.iter().enumerate() {
                            if !is_drawn(f) {
                                continue;
                            }
                            let c: Vec<[f64; 3]> = b
                                .image
                                .corner_numbers(f)
                                .iter()
                                .map(|&q| {
                                    b.image.points[q as usize]
                                        .map(|v| f64::from(v) / f64::from(UNIT))
                                })
                                .collect();
                            if c.iter().any(|p| {
                                (p[0] - g.from[0]).abs() < 1.5 && (p[2] - g.from[2]).abs() < 1.5
                            }) {
                                eprintln!(
                                    "      face {n} {:?} {:?}",
                                    b.bands.get(n),
                                    c.iter().map(|p| (p[0], p[2])).collect::<Vec<_>>()
                                );
                            }
                        }
                    }
                }
                if !found.is_empty() {
                    bad.push(format!(
                        "{} gaps at {:?}, the first {:?}",
                        found.len(),
                        place.at,
                        found[0]
                    ));
                }
            }
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
        let found = j::all_overlaps(b);
        for o in found.iter().take(8) {
            for n in [o.lower, o.upper] {
                let f = &b.image.faces[n as usize];
                let c: Vec<[f64; 3]> = b
                    .image
                    .corner_numbers(f)
                    .iter()
                    .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                    .collect();
                eprintln!(
                    "  overlap face {n} {:?}: {:?}",
                    b.bands.get(n as usize),
                    c.iter().map(|p| (p[0], p[2], p[1])).collect::<Vec<_>>()
                );
            }
        }
        assert!(
            found.is_empty(),
            "{} overlaps, the first {:?}",
            found.len(),
            found[0]
        );
        assert_eq!(course_problem(&b.image.pack()), None);
        let cracks = t_cracks(b);
        assert!(cracks.is_empty(), "{cracks:?}");
    }

    /// Picture records for every texture a test's roads may have (each a whole tile of one page).
    fn all_records() -> PictureRecords {
        let mut r = PictureRecords::default();
        let mut record = [0u8; 16];
        for c in 0..4usize {
            let (u, v) = (0x3F00 * (c as u16 & 1), 0x3F00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        for t in 0u16..400 {
            r.add(t, 0x10, &record);
        }
        r
    }

    /// `build` with the pictures of every texture known.
    fn build_all(roads: &[(Line, Road)]) -> Built {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage_pictured(&refs, &[], &RoadWork::new(), &all_records())
            .unwrap_or_else(|e| panic!("{}", e.0))
    }

    /// The road faces within `reach` of `near` whose picture is squeezed or stretched: how much of
    /// the picture a square metre of the face shows, against the middle of all the road faces near
    /// (a part of a tile shows as much as the tile does; a whole tile squeezed into a small piece
    /// shows several times more). Each as its middle and how many times the middle it shows.
    fn squeezed(b: &Built, near: [f64; 2], reach: f64) -> Vec<([f64; 2], f64)> {
        let rec = all_records();
        let mut found: Vec<([f64; 2], f64)> = Vec::new();
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) || b.bands.get(n) != Some(&Band::Road) {
                continue;
            }
            let c: Vec<[f64; 3]> = b
                .image
                .corner_numbers(f)
                .iter()
                .map(|&q| b.image.points[q as usize].map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let middle = [
                c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64,
                c.iter().map(|p| p[2]).sum::<f64>() / c.len() as f64,
            ];
            if (middle[0] - near[0]).abs() > reach || (middle[1] - near[1]).abs() > reach {
                continue;
            }
            let Some(uv) = b
                .image
                .pictures
                .get(&(n as u32))
                .copied()
                .or_else(|| rec.corners(&Look::of(f)))
            else {
                continue;
            };
            let twice = |a: [f64; 2], p: [f64; 2], q: [f64; 2]| {
                ((p[0] - a[0]) * (q[1] - a[1]) - (q[0] - a[0]) * (p[1] - a[1])).abs()
            };
            let at = |k: usize| [c[k][0], c[k][2]];
            let pic = |k: usize| [f64::from(uv[k][0]), f64::from(uv[k][1])];
            let ground = twice(at(0), at(1), at(2));
            if ground < 1.0e-3 {
                continue;
            }
            found.push((middle, twice(pic(0), pic(1), pic(2)) / ground));
        }
        let mut shares: Vec<f64> = found.iter().map(|f| f.1).collect();
        shares.sort_by(f64::total_cmp);
        let Some(&mid) = shares.get(shares.len() / 2) else {
            return Vec::new();
        };
        found
            .into_iter()
            .map(|(m, d)| (m, d / mid))
            .filter(|&(_, r)| !(1.0 / 1.6..=1.6).contains(&r))
            .collect()
    }

    /// The owner's track of 18 December, laid with patch junctions: every place where its roads
    /// meet is one piece. (Seventeen lines: a crossroads of two side roads started from the main
    /// road's middle, forks and T's, side roads leaving the main road's square corners, a
    /// stream; the main road's sections change their pictures, some with sidewalks.)
    #[test]
    fn the_owners_december_track_lays_each_junction_whole_with_its_pictures_run_on() {
        let list = crate::stage_edit::edits::EditList::parse(include_str!(
            "testdata/owner_track_1218_lines.toml"
        ))
        .unwrap();
        let roads: Vec<(Line, Road)> = list
            .lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect();
        // The line file has the builder on (the main road's setting is the stage's).
        assert!(
            roads
                .iter()
                .any(|(_, r)| r.main && r.junctions == JunctionBuild::Patch)
        );
        let b = build_all(&roads);
        // Every cut face shows its part of its tile's picture: no picture is missing.
        assert!(
            !b.notes.iter().any(|n| n.contains("whole picture")),
            "{:?}",
            b.notes
        );
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        let net = super::super::road_network::of_lines(&refs, &[]).unwrap();
        let mut bad = Vec::new();
        let places: Vec<[f64; 2]> = net
            .places
            .iter()
            .filter(|p| p.is_meeting())
            .map(|p| p.at)
            .collect();
        assert_eq!(places.len(), 15);
        // (Still left: at the fork the side road's first tile, cut short at the main road's edge,
        // shows twice as much road along it as its neighbours; at the T near the main road's
        // tight bend four slivers between the cuts; at the square corner the side road leaves
        // with a kerb at its mouth, the mouth's own faces in the corner.)
        let allowed = |at: [f64; 2]| -> usize {
            let near = |x: f64, z: f64| (at[0] - x).abs() < 1.0 && (at[1] - z).abs() < 1.0;
            if near(-306.0, 518.3) {
                1
            } else if near(-608.7, 360.9) {
                4
            } else if near(-452.4, -175.0) {
                7
            } else {
                0
            }
        };
        for at in &places {
            let wrong = squeezed(&b, *at, 20.0);
            if wrong.len() > allowed(*at) {
                bad.push(format!(
                    "{} squeezed pictures at {at:?}: {wrong:?}",
                    wrong.len()
                ));
            }
        }
        // No road lies on another (a crossroads is no crossing of two whole roads); one sliver of
        // 0.14 m2 where the T's side road meets the main road's kerb is still left.
        let found = j::all_overlaps(&b);
        bad.extend(
            found
                .iter()
                .filter(|o| o.area > 0.2)
                .map(|o| format!("faces on one another at {:?} ({} m2)", o.at, o.area)),
        );
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert_eq!(course_problem(&b.image.pack()), None);
    }

    #[test]
    fn a_tile_cut_short_shows_its_part_of_the_picture() {
        // Tiles of 8 m: whole; one cut in two at 6 m and 2 m: three quarters, then the last
        // quarter on from there; a short tile after a whole one starts the picture again; a short
        // tile that would run past the picture's end starts it again too.
        let along = [0.0, 8.0, 14.0, 16.0, 24.0, 27.0, 33.0, 40.0];
        let parts = row_parts(&along, 0, 6, 8.0);
        assert_eq!(parts[0], None);
        assert_eq!(parts[1], Some((0.0, 0.75)));
        assert_eq!(parts[2], Some((0.75, 1.0)));
        assert_eq!(parts[3], None);
        assert_eq!(parts[4], Some((0.0, 0.375)));
        assert_eq!(parts[5], Some((0.0, 0.75)));
        assert_eq!(parts[6], Some((0.0, 0.875)));
    }

    #[test]
    fn a_square_corner_runs_its_legs_pictures_on_over_its_wedge() {
        // An L, and the same corner with a side road leaving it: the wedge on the outside of the
        // corner shows each leg's picture run on, not a whole picture squeezed into it (the
        // outer leg's picture there lies below the first page, and is repeated on).
        let mut l = road(1, &[(0.0, 0.0), (150.0, 0.0), (150.0, 150.0)], true);
        l.0.points[1].corner = Some(0);
        let lb = build_all(&patched(vec![l.clone()]));
        assert_eq!(squeezed(&lb, [150.0, 0.0], 20.0), Vec::new());
        let mut t = l;
        t.0.points[1].corner = Some(3000);
        let side = road(2, &[(150.0, 0.0), (150.0, -150.0)], false);
        let tb = build_all(&patched(vec![t, side]));
        assert_eq!(squeezed(&tb, [150.0, 0.0], 20.0), Vec::new());
        assert!(!tb.notes.iter().any(|n| n.contains("whole picture")));
    }
}
