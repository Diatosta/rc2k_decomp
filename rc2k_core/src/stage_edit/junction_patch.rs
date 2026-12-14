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
use super::road_line::{Band, Laid, LaidFace, Prep, V2, side_of};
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
/// How far outside a tile (as a share of it) a place on its edge may come out, from the corners
/// being on the grid.
const EDGE_HAIR: f64 = 1.0e-3;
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
        .map(|(prep, line)| NetRoad::of(prep, line))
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

/// The ways along road `weak` where the edges of the stronger road `strong` (its road's, its
/// sidewalk's, its verge's and its ground's) cross the weak road's middle: the cuts across the weak
/// road that lie near them are moved onto them.
pub(super) fn nudges(weak: &Prep, strong: &Footprint) -> Vec<f64> {
    /// The metres between the samples of the weak road's middle.
    const STEP: f64 = 0.5;
    let n = strong.along.len();
    if n < 2 {
        return Vec::new();
    }
    // The edge lines of the strong road, each as a line of places at its cuts.
    let level = |i: usize, side: usize, which: usize| -> f64 {
        let c = &strong.cross[i];
        match which {
            0 => c.half,
            1 => strong.edge[i][side],
            2 => strong.inner[i][side],
            _ => strong.inner[i][side] + c.ground[side],
        }
    };
    let point = |i: usize, side: usize, which: usize| -> V2 {
        let a = side_of(strong.ways[i]);
        let o = if side == 0 {
            level(i, side, which)
        } else {
            -level(i, side, which)
        };
        [
            strong.places[i][0] + a[0] * o,
            strong.places[i][1] + a[1] * o,
        ]
    };
    let reach = strong.reach() + 2.0 * STEP;
    let steps = (weak.length / STEP).ceil().max(1.0) as usize;
    let mut found: Vec<f64> = Vec::new();
    let mut before: Option<(f64, V2)> = None;
    for k in 0..=steps {
        let way = (k as f64 * STEP).min(weak.length);
        let at = weak.centre.at(way);
        let near = strong.stretches_near(at, reach + 8.0);
        if let Some((w0, p0)) = before
            && !near.is_empty()
        {
            for &i in near.iter().filter(|&&i| i + 1 < n) {
                for side in 0..2 {
                    for which in 0..4 {
                        let (q0, q1) = (point(i, side, which), point(i + 1, side, which));
                        if let Some(t) = crossing(p0, at, q0, q1) {
                            found.push(w0 + (way - w0) * t);
                        }
                    }
                }
            }
        }
        before = Some((way, at));
    }
    found.sort_by(f64::total_cmp);
    found.dedup_by(|a, b| (*a - *b).abs() < 0.01);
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

/// What the patches are laid from.
pub(super) struct Input<'a> {
    /// The roads laid, each as if alone, in the order of the stage's roads.
    pub laid: &'a [Laid],
    /// The place of each road in the claim order (0 the strongest).
    pub rank: &'a [usize],
    /// Whether two roads meet.
    pub joined: &'a [Vec<bool>],
    /// How far beyond the tiles that lie on another each road's patch reaches, in metres.
    pub margin: &'a [f64],
    /// The ways along each road, in metres, where a ford's dip begins and ends.
    pub fords: &'a [Vec<(f64, f64)>],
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
    /// The places of the fords that lie in a patch: the road, the way along it.
    pub fords: Vec<(usize, f64)>,
    /// Where each patch is: the strongest road in it and the way along that road of the middle of
    /// its stretch, with the middle's place in metres.
    pub spots: Vec<(usize, f64, V2)>,
}

/// A tile of a patch: a face of a road laid, with where it came from.
#[derive(Clone, Debug)]
struct Tile {
    road: usize,
    face: usize,
    corners: [u32; 4],
    band: Band,
    look: Look,
    opacity: [u8; 4],
}

impl Tile {
    fn is_triangle(&self) -> bool {
        self.corners[2] == self.corners[3]
    }

    /// The corners in the order of the outline: 0, 1, 3, 2 (a triangle's three).
    fn ring(&self) -> Vec<u32> {
        let c = self.corners;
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

fn overlaps(input: &Input, work: &RoadWork) -> Result<(Vec<BTreeSet<usize>>, Links), EditError> {
    let n = input.laid.len();
    let meets: Vec<bool> = (0..n)
        .map(|a| (0..n).any(|b| b != a && input.joined[a][b]))
        .collect();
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
                if a != b && input.joined[a][b] {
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
    let (hit, links) = overlaps(input, work)?;
    let nodes = stretches(input, &hit);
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
    let mut report = Report::default();
    let mut pictures: Vec<(usize, PictureCorners)> = Vec::new();
    let mut made: Vec<(LaidFace, (usize, usize), Option<PictureCorners>)> = Vec::new();
    for members in patches.values() {
        work.look()?;
        let mut tiles: Vec<Tile> = Vec::new();
        for &k in members {
            let nd = &nodes[k];
            for f in faces_of(nd) {
                let face = &input.laid[nd.road].faces[f];
                tiles.push(Tile {
                    road: nd.road,
                    face: f,
                    corners: face.corners,
                    band: face.band,
                    look: face.look,
                    opacity: face.opacity,
                });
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
                    let c = t
                        .corners
                        .map(|c| metres(input.laid[t.road].points[c as usize]));
                    [(c[0][0] + c[3][0]) / 2.0, (c[0][1] + c[3][1]) / 2.0]
                });
            report.spots.push((nd.road, way, at));
        }
        let fixed_at: BTreeMap<Pt, (usize, u32)> = {
            let mut m = BTreeMap::new();
            for t in &tiles {
                for c in t.corners {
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
    // Points no face uses are not kept.
    let mut used = vec![false; points.len()];
    for f in &out_faces {
        for &c in &f.corners {
            used[c as usize] = true;
        }
    }
    if std::env::var("P1_DUP").is_ok() {
        let mut cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (k, p) in points.iter().enumerate().filter(|(k, _)| used[*k]) {
            cells.entry((p[0] >> 9, p[2] >> 9)).or_default().push(k);
        }
        for ((cx, cz), list) in &cells {
            for dx in 0..=1 {
                for dz in -1..=1 {
                    let Some(other) = cells.get(&(cx + dx, cz + dz)) else {
                        continue;
                    };
                    for &a in list {
                        for &b in other {
                            if a < b || (dx, dz) != (0, 0) && a != b {
                                let (pa, pb) = (points[a], points[b]);
                                let flat = (i64::from(pa[0] - pb[0]).pow(2)
                                    + i64::from(pa[2] - pb[2]).pow(2))
                                    as f64;
                                if a != b && flat < (330.0f64).powi(2) {
                                    let who = |k: usize| {
                                        offsets
                                            .iter()
                                            .rposition(|&o| {
                                                o as usize <= k
                                                    && (k - o as usize)
                                                        < input.laid[offsets
                                                            .iter()
                                                            .rposition(|&o2| o2 as usize <= k)
                                                            .unwrap_or(0)]
                                                        .points
                                                        .len()
                                            })
                                            .map_or("new".to_owned(), |r| {
                                                format!(
                                                    "road {r} point {}",
                                                    k - offsets[r] as usize
                                                )
                                            })
                                    };
                                    eprintln!(
                                        "near duplicates: {a} ({}) {:?} and {b} ({}) {:?}",
                                        who(a),
                                        pa.map(|v| f64::from(v) / 65536.0),
                                        who(b),
                                        pb.map(|v| f64::from(v) / 65536.0)
                                    );
                                }
                            }
                        }
                    }
                }
            }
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
    let laid_points = |t: &Tile| &input.laid[t.road].points;
    // The tiles as regions of the plan: each outline counter-clockwise.
    let mut segments: Vec<Segment> = Vec::new();
    let mut live: Vec<bool> = vec![false; tiles.len()];
    for (r, t) in tiles.iter().enumerate() {
        let mut ring: Vec<Pt> = t
            .ring()
            .iter()
            .map(|&c| grid(laid_points(t)[c as usize]))
            .collect();
        let sign = shoelace(&ring);
        if sign == 0 {
            continue;
        }
        if sign < 0 {
            ring.reverse();
        }
        live[r] = true;
        for k in 0..ring.len() {
            segments.push(Segment {
                from: ring[k],
                to: ring[(k + 1) % ring.len()],
                region: Some(r as u32),
            });
        }
    }
    let where_ = |tiles: &[Tile]| -> String {
        let p = metres(laid_points(&tiles[0])[tiles[0].corners[0] as usize]);
        format!("x {:.0} m, z {:.0} m", p[0], p[1])
    };
    let plan = |why: plan_map::PlanError| {
        EditError::new(format!(
            "the junction at {} could not be laid: {}",
            where_(tiles),
            why.0
        ))
    };
    let first = plan_map::build(&segments).map_err(plan)?;
    // What each place of the plan is laid with: the strongest tile over it.
    let strength = |r: u32| {
        let t = &tiles[r as usize];
        (claim_of(t.band), Reverse(input.rank[t.road]), Reverse(r))
    };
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
    let second = plan_map::build(&outlines).map_err(plan)?;
    // Each face of the second map is the places of one tile, cut into cells.
    let mut cells: Vec<(u32, Vec<Cell>)> = Vec::new();
    for (k, f) in second.faces.iter().enumerate() {
        let [(r, _)] = f.cover.as_slice() else {
            return Err(EditError::new(format!(
                "the junction at {} could not be laid: a place is covered by {} tiles",
                where_(tiles),
                f.cover.len()
            )));
        };
        cells.push((*r, second.cells(k).map_err(plan)?));
    }
    // Corners that lie within a few millimetres of one another are one: where three edges nearly
    // meet at one place the map has corners a hair apart, and the faces between them are slivers.
    let vertices = weld(&second.vertices, &mut cells, fixed_at);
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
        let outline: Vec<Pt> = ring
            .iter()
            .map(|&c| grid(laid_points(tile)[c as usize]))
            .collect();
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
            let ring_cw = clockwise_from(&at, grid(laid_points(tile)[tile.corners[0] as usize]));
            let corner_ids: Vec<u32> = ring_cw.iter().map(|p| ids[p]).collect();
            let corners = match corner_ids.len() {
                3 => [corner_ids[0], corner_ids[1], corner_ids[2], corner_ids[2]],
                _ => [corner_ids[0], corner_ids[1], corner_ids[3], corner_ids[2]],
            };
            let span = |axis: usize| {
                let v: Vec<i32> = corners.iter().map(|&c| points[c as usize][axis]).collect();
                f64::from(v.iter().max().unwrap_or(&0) - v.iter().min().unwrap_or(&0))
                    / f64::from(UNIT)
            };
            if span(0) > MOST_FACE_SPAN || span(2) > MOST_FACE_SPAN {
                return Err(EditError::new(format!(
                    "the junction at {} would make a face more than {MOST_FACE_SPAN} m across",
                    where_(tiles)
                )));
            }
            let mut face = LaidFace {
                corners,
                look: tile.look,
                band: tile.band,
                opacity: tile.opacity,
            };
            let mut picture = None;
            if same {
                // Its own corners, in the tile's own order.
                face.corners = tile
                    .corners
                    .map(|c| ids[&grid(laid_points(tile)[c as usize])]);
            } else {
                let params: Vec<(f64, f64)> = ring_cw
                    .iter()
                    .map(|p| {
                        let m = [p.x as f64 / f64::from(UNIT), p.y as f64 / f64::from(UNIT)];
                        let (s, t) = parameters(tile, laid_points(tile), m);
                        (snapped(s), snapped(t))
                    })
                    .collect();
                let four = |k: usize| params[k.min(params.len() - 1)];
                // The four corners' places in the tile (a triangle repeats its last).
                let order: [usize; 4] = if params.len() == 3 {
                    [0, 1, 2, 2]
                } else {
                    [0, 1, 3, 2]
                };
                let at4: [(f64, f64); 4] = order.map(four);
                if tile.look.second_texture != 0 {
                    face.opacity = std::array::from_fn(|k| mixed_opacity(tile, at4[k]));
                }
                if tile.band != Band::Ground {
                    match whole {
                        Some(whole) => {
                            picture = Some(window(whole, tile.is_triangle(), at4).map_err(|e| {
                                EditError::new(format!("{} (at {}, a {:?} tile of road {} at {at4:?} of its corners)", e.0, where_(tiles), tile.band, tile.road))
                            })?);
                            report.windowed += 1;
                        }
                        None => report.whole_picture += 1,
                    }
                }
            }
            made.push((face, (tile.road, tile.face), picture));
        }
    }
    Ok(())
}

/// The longest an edge of a face may be to be taken as nothing and its two corners one, in metres.
const WELD: f64 = 0.003;

/// Welds the corners of `cells` that an edge shorter than `WELD` joins into one (a corner of
/// `fixed` stays where it is, and two of them are never joined); the cells that have fewer than three
/// corners left are dropped. Returns the corners' places (those of the map's, with the welded
/// ones at the place they were welded to).
fn weld(
    vertices: &[Pt],
    cells: &mut [(u32, Vec<Cell>)],
    fixed: &BTreeMap<Pt, (usize, u32)>,
) -> Vec<Pt> {
    let limit = (WELD * f64::from(UNIT)).round() as i128;
    let mut into: Vec<u32> = (0..vertices.len() as u32).collect();
    fn root(into: &mut [u32], mut v: u32) -> u32 {
        while into[v as usize] != v {
            into[v as usize] = into[into[v as usize] as usize];
            v = into[v as usize];
        }
        v
    }
    let mut short: Vec<(u32, u32)> = Vec::new();
    for (_, list) in cells.iter() {
        for cell in list {
            let ids = cell_ids(cell);
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                let (pa, pb) = (vertices[a as usize], vertices[b as usize]);
                let d = (i128::from(pa.x - pb.x), i128::from(pa.y - pb.y));
                if d.0 * d.0 + d.1 * d.1 <= limit * limit {
                    short.push((a.min(b), a.max(b)));
                }
            }
        }
    }
    short.sort_unstable();
    short.dedup();
    for (a, b) in short {
        let (ra, rb) = (root(&mut into, a), root(&mut into, b));
        if ra == rb {
            continue;
        }
        let (fa, fb) = (
            fixed.contains_key(&vertices[ra as usize]),
            fixed.contains_key(&vertices[rb as usize]),
        );
        match (fa, fb) {
            (true, true) => {}
            (true, false) => into[rb as usize] = ra,
            (false, true) => into[ra as usize] = rb,
            (false, false) => into[ra.max(rb) as usize] = ra.min(rb),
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
            if !straight || e1.left != e2.left || e1.right != e2.right || e1.from == e2.to {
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
fn parameters(tile: &Tile, points: &[Point], p: V2) -> (f64, f64) {
    let at = |k: usize| metres(points[tile.corners[k] as usize]);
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

/// A place's parameter in a tile, a place on the tile's edge being exactly on it: the rounding of
/// the corners to the grid leaves one a hair off.
fn snapped(v: f64) -> f64 {
    if (-EDGE_HAIR..0.0).contains(&v) {
        0.0
    } else if v > 1.0 && v <= 1.0 + EDGE_HAIR {
        1.0
    } else {
        v
    }
}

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
        build_stage_pictured(&refs, &RoadWork::new(), &records())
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
            6,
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
            10,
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
                let allow = usize::from(degrees == 29.0);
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
    fn a_stage_with_square_corners_is_refused_by_the_patch_builder_with_the_reason() {
        // The owner's track has square junction corners, which the patch builder does not lay yet.
        let made = build(&patched(j::owner_track_roads()));
        let why = made.expect_err("refused").0;
        assert!(why.contains("square corner"), "{why}");
        // The same roads are built with hubs as ever.
        assert!(j::stage(&j::owner_track_roads()).is_ok());
    }
}
