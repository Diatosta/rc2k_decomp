//! How finely a stage's land is laid (`Grain`): the size of its faces, the road line's *Land face
//! size*. The land as it has always been laid (`Grain::COARSE`) has faces of about 16 m; a finer
//! grain lays every face of land at most its size across, so that the Sculpt tool, which only moves
//! the land's points, can shape it more finely.
//!
//! The sizes are halvings of the 16 m square one picture of the land is laid over (`land_fill`), so
//! the finer squares of land fall inside it and the picture runs on over them as it did over the
//! whole square: the land looks as before, its picture repeats every 16 m.
//!
//! A finer grain lays the land in two parts. The ground each road lays beside it is as wide as
//! before, in faces no wider across than the grain (`road_line::faces_across`); here each face of
//! that ground is cut into pieces no larger than the grain (`divide`). Past it, the land's squares
//! are halved down to the grain (`land_fill`).
//!
//! The pieces of a face of ground are laid on the face's own picture: each piece shows its part of
//! the face's picture (the face's own picture corners where it has them, else its texture's), so the
//! ground looks exactly as before. An edge of the ground is cut into equal parts only where every face
//! along it is cut (an edge the ground shares with the road, a verge or a sidewalk keeps its two
//! ends), so the pieces either side of an edge share its points and no point lies on an edge it is
//! not a corner of. The points the pieces add take the stage's land's height (as every other point of
//! the ground does).

use super::EditError;
use super::image::{Point, UNIT};
use super::junction_patch::PictureRecords;
use super::land_ease::Land;
use super::look::switch;
use super::new_stage::HEIGHT;
use super::road_junction::Resolved;
use super::road_line::{Band, LaidFace};
use crate::race::extended_course::{OVER_PICTURE, PictureCorners};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The face sizes the land may be laid at, in millimetres, coarsest first: the first is the land as
/// it has always been laid.
pub const LAND_STEPS: [i32; 5] = [16_000, 8_000, 4_000, 2_000, 1_000];
/// The land's face size unless a road line sets another.
pub const DEFAULT_LAND_STEP: i32 = LAND_STEPS[0];
/// How far past the roads' edges the land is laid at a finer face size, in millimetres: from none
/// (only the ground the roads lay) to as far as any land reaches (`land_ease::MOST_EASE`).
pub const LAND_REACHES: std::ops::RangeInclusive<i32> = 0..=200_000;
/// The reach unless a road line sets another.
pub const DEFAULT_LAND_REACH: i32 = 50_000;

/// A piece may be this share larger than the grain across before it is cut again (the ground's
/// faces across are as wide as the grain, give or take the plan's rounding).
const SLACK: f64 = 0.05;
/// A point this near an edge on the plan, in metres, lies on it.
const ON_EDGE: f64 = 0.01;
/// A point lying on an edge on the plan but further above or below it than this, in metres, is of
/// another surface (a road over the ground): the edge is left whole.
const OTHER_LEVEL: f64 = 4.0;
/// The side of a square of the index of the points, in metres.
const INDEX: f64 = 8.0;
/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// The size of the faces a stage's land is laid in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    /// The most a face of land spans, in metres.
    step: f64,
    /// How far past the roads' edges the land is laid so, in metres (the ground the roads lay
    /// always is).
    reach: f64,
}

impl Default for Grain {
    fn default() -> Self {
        Self::COARSE
    }
}

impl Grain {
    /// The land as it has always been laid.
    pub const COARSE: Grain = Grain {
        step: DEFAULT_LAND_STEP as f64 / MM,
        reach: 0.0,
    };

    /// The grain of a road line's land face size `mm` (one of `LAND_STEPS`) out to `reach_mm` past
    /// the roads' edges (`problem` says why others are refused).
    pub fn of(mm: i32, reach_mm: i32) -> Grain {
        if mm == DEFAULT_LAND_STEP {
            return Self::COARSE;
        }
        Grain {
            step: f64::from(mm) / MM,
            reach: f64::from(reach_mm) / MM,
        }
    }

    /// Why `mm` is no land face size, or `reach_mm` no reach, if one is not.
    pub fn problem(mm: i32, reach_mm: i32) -> Option<String> {
        if !LAND_REACHES.contains(&reach_mm) {
            return Some(format!(
                "the land's finer faces reach {} m past the roads' edges; they may reach {} to {} m",
                f64::from(reach_mm) / MM,
                LAND_REACHES.start() / 1000,
                LAND_REACHES.end() / 1000
            ));
        }
        if LAND_STEPS.contains(&mm) {
            return None;
        }
        let sizes: Vec<String> = LAND_STEPS.iter().map(|s| format!("{}", s / 1000)).collect();
        Some(format!(
            "the land's face size is {} m; it may be {} m",
            f64::from(mm) / MM,
            sizes.join(", ")
        ))
    }

    /// Whether the land is laid as it has always been.
    pub fn is_coarse(&self) -> bool {
        *self == Self::COARSE
    }

    /// The most a face of land spans, in metres.
    pub fn step(&self) -> f64 {
        self.step
    }

    /// How far past the roads' edges the land is laid at the grain, in metres.
    pub fn reach(&self) -> f64 {
        self.reach
    }

    /// Into how many equal parts an edge `length` metres long is cut.
    fn parts(&self, length: f64) -> usize {
        ((length / self.step - SLACK).ceil() as usize).max(1)
    }
}

/// What cutting the roads' ground came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Divided {
    /// The faces of ground cut, and the pieces they were cut into.
    pub cut: usize,
    pub pieces: usize,
    /// Of the pieces, those that show their look's whole picture (the picture of the face's
    /// texture was not at hand).
    pub whole_picture: usize,
}

/// A place on a face, as its share along the face's first edge (`s`) and its second (`t`): a
/// four-cornered face's corners 0, 1, 2 and 3 are at (0, 0), (1, 0), (0, 1) and (1, 1), a
/// triangle's 0, 1 and 2 at (0, 0), (1, 0) and (0, 1).
type At = [f64; 2];

/// The edges of a face's outline as pairs of its corners' numbers (0 .. 4), in the outline's order.
const QUAD_EDGES: [(usize, usize); 4] = [(0, 1), (1, 3), (3, 2), (2, 0)];
const TRIANGLE_EDGES: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 0)];

/// The corners a face's outline runs through, if it is a four-cornered face or a triangle whose
/// corners are all different points: four for a four-cornered face (as its corners are numbered),
/// three for a triangle (its fourth repeating its third).
fn outline(face: &LaidFace) -> Option<Vec<u32>> {
    let c = face.corners;
    let triangle = c[2] == c[3];
    let n = if triangle { 3 } else { 4 };
    let distinct = (0..n).all(|a| (a + 1..n).all(|b| c[a] != c[b]));
    distinct.then(|| c[..n].to_vec())
}

fn metres(p: Point) -> [f64; 2] {
    let unit = f64::from(UNIT);
    [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
}

/// The place of the face of corners `corner` (four or three) at `at`: on a four-cornered face, the
/// two triangles the game draws it as (corners 0, 1, 2 and 1, 3, 2) each take their part
/// straight; on a triangle, the triangle. The same rule lays the face's picture, so a piece's
/// corners show the picture the face showed there.
fn mapped<const N: usize>(corner: &[[f64; N]], at: At) -> [f64; N] {
    let [s, t] = at;
    std::array::from_fn(|axis| {
        let c = |k: usize| corner[k][axis];
        if corner.len() == 3 || s + t <= 1.0 {
            c(0) + s * (c(1) - c(0)) + t * (c(2) - c(0))
        } else {
            c(3) + (1.0 - s) * (c(2) - c(3)) + (1.0 - t) * (c(1) - c(3))
        }
    })
}

/// Twice the area of the outline `ring` on the plan, positive counter-clockwise.
fn twice_area(ring: &[[f64; 2]]) -> f64 {
    (0..ring.len())
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// Whether the outline `ring` turns the same way at every corner (a strictly convex face).
fn convex(ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    let turns: Vec<f64> = (0..n)
        .map(|k| {
            let (a, b, c) = (ring[k], ring[(k + 1) % n], ring[(k + 2) % n]);
            (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
        })
        .collect();
    turns.iter().all(|&t| t > 0.0) || turns.iter().all(|&t| t < 0.0)
}

/// The points of the faces, indexed by their place on the plan, to find those lying on an edge.
struct PointIndex {
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl PointIndex {
    fn new(points: &[Point], used: &HashSet<u32>) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for &p in used {
            let m = metres(points[p as usize]);
            cells
                .entry(((m[0] / INDEX).floor() as i64, (m[1] / INDEX).floor() as i64))
                .or_default()
                .push(p);
        }
        Self { cells }
    }

    /// The points other than its ends lying on the edge between points `a` and `b`, each with where
    /// it lies along it (0 at `a`, 1 at `b`), in order. None where one lies so far above or below
    /// the edge (`OTHER_LEVEL`) that it is of a surface over or under it, or two lie at one place:
    /// the edge is then left whole.
    fn lying_on(&self, points: &[Point], a: u32, b: u32) -> Option<Vec<(f64, u32)>> {
        let (pa, pb) = (metres(points[a as usize]), metres(points[b as usize]));
        let unit = f64::from(UNIT);
        let (ya, yb) = (
            f64::from(points[a as usize][1]) / unit,
            f64::from(points[b as usize][1]) / unit,
        );
        let cell = |v: f64| ((v - ON_EDGE) / INDEX).floor() as i64;
        let high = |v: f64| ((v + ON_EDGE) / INDEX).floor() as i64;
        let d = [pb[0] - pa[0], pb[1] - pa[1]];
        let long = d[0] * d[0] + d[1] * d[1];
        if long <= 0.0 {
            return None;
        }
        let length = long.sqrt();
        let mut out: Vec<(f64, u32)> = Vec::new();
        for x in cell(pa[0].min(pb[0]))..=high(pa[0].max(pb[0])) {
            for z in cell(pa[1].min(pb[1]))..=high(pa[1].max(pb[1])) {
                for &p in self.cells.get(&(x, z)).into_iter().flatten() {
                    if p == a || p == b {
                        continue;
                    }
                    let m = metres(points[p as usize]);
                    let r = [m[0] - pa[0], m[1] - pa[1]];
                    let t = (r[0] * d[0] + r[1] * d[1]) / long;
                    if t * length <= ON_EDGE || (1.0 - t) * length <= ON_EDGE {
                        continue;
                    }
                    let off = [r[0] - t * d[0], r[1] - t * d[1]];
                    if off[0] * off[0] + off[1] * off[1] > ON_EDGE * ON_EDGE {
                        continue;
                    }
                    let y = f64::from(points[p as usize][1]) / unit;
                    if (y - (ya + (yb - ya) * t)).abs() > OTHER_LEVEL {
                        return None;
                    }
                    out.push((t, p));
                }
            }
        }
        out.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        if out
            .windows(2)
            .any(|w| (w[1].0 - w[0].0) * length <= ON_EDGE)
        {
            return None;
        }
        Some(out)
    }
}

/// The key of the edge between two points, the same from either end.
fn edge_key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// Cuts every face of the roads' ground of `resolved` into pieces no larger than `grain` across,
/// as the module says, the points added at the land `land`'s heights. A face of ground is cut where
/// it is a triangle or a convex four-cornered face of the ground, not under a ford's water and none
/// of whose corners `kept` holds (the places of the points a ford's banks set). `pictures` are the
/// pictures of the stage's textures, for the pieces of a face with no picture corners of its own.
pub(super) fn divide(
    resolved: &mut Resolved,
    land: &Land,
    grain: Grain,
    pictures: &PictureRecords,
    kept: &HashSet<(i32, i32)>,
) -> Result<Divided, EditError> {
    let mut divided = Divided::default();
    if grain.is_coarse() {
        return Ok(divided);
    }
    let points = &resolved.points;
    // The faces that may be cut.
    let cuttable: Vec<Option<Vec<u32>>> = resolved
        .faces
        .iter()
        .map(|face| {
            if face.band != Band::Ground || face.look.switches & switch::WET != 0 {
                return None;
            }
            let corners = outline(face)?;
            if corners.iter().any(|&c| {
                let p = points[c as usize];
                kept.contains(&(p[0], p[2]))
            }) {
                return None;
            }
            let ring: Vec<[f64; 2]> = ring_order(&corners)
                .iter()
                .map(|&k| metres(points[corners[k] as usize]))
                .collect();
            (twice_area(&ring).abs() > 0.0 && convex(&ring)).then_some(corners)
        })
        .collect();
    // The edges every face along which may be cut.
    let mut free: HashMap<(u32, u32), bool> = HashMap::new();
    let mut used: HashSet<u32> = HashSet::new();
    for (face, cut) in resolved.faces.iter().zip(&cuttable) {
        let mut corners: Vec<u32> = face.corners.to_vec();
        corners.dedup();
        if corners.len() > 1 && corners.first() == corners.last() {
            corners.pop();
        }
        used.extend(corners.iter().copied());
        let n = corners.len();
        if n < 2 {
            continue;
        }
        // (An odd face's edges are taken in its corners' order: none of them is cut.)
        let ring: Vec<u32> = match cut {
            Some(c) => ring_order(c).iter().map(|&k| c[k]).collect(),
            None => face.corners.to_vec(),
        };
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if a == b {
                continue;
            }
            let yes = cut.is_some();
            free.entry(edge_key(a, b))
                .and_modify(|f| *f &= yes)
                .or_insert(yes);
        }
    }
    let index = PointIndex::new(points, &used);
    // The points each edge cut is cut at, from its lower point to its higher, with where each lies
    // along it.
    let mut edge_points: BTreeMap<(u32, u32), Vec<(u32, f64)>> = BTreeMap::new();
    let mut added: Vec<Point> = Vec::new();
    let first_new = resolved.points.len() as u32;
    let height_at = |m: [f64; 2]| -> i32 {
        ((f64::from(HEIGHT) + land.height(m)) * f64::from(UNIT)).round() as i32
    };
    let add_point = |added: &mut Vec<Point>, m: [f64; 2]| -> u32 {
        let unit = f64::from(UNIT);
        added.push([
            (m[0] * unit).round() as i32,
            height_at(m),
            (m[1] * unit).round() as i32,
        ]);
        first_new + added.len() as u32 - 1
    };
    let mut keys: Vec<(u32, u32)> = free
        .iter()
        .filter(|&(_, &yes)| yes)
        .map(|(&k, _)| k)
        .collect();
    keys.sort_unstable();
    for (a, b) in keys {
        let (pa, pb) = (metres(points[a as usize]), metres(points[b as usize]));
        let length = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
        // The points lying on the edge already (where the ground of one road meets another's
        // without sharing its points) are kept on it: each stretch between them is cut alike.
        let Some(lying) = index.lying_on(points, a, b) else {
            continue;
        };
        let stops: Vec<(f64, Option<u32>)> = std::iter::once((0.0, None))
            .chain(lying.iter().map(|&(t, p)| (t, Some(p))))
            .chain(std::iter::once((1.0, None)))
            .collect();
        let mut list: Vec<(u32, f64)> = Vec::new();
        for pair in stops.windows(2) {
            let ((t0, _), (t1, end)) = (pair[0], pair[1]);
            let parts = grain.parts(length * (t1 - t0));
            for k in 1..parts {
                let t = t0 + (t1 - t0) * k as f64 / parts as f64;
                let id = add_point(
                    &mut added,
                    [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t],
                );
                list.push((id, t));
            }
            if let Some(p) = end {
                list.push((p, t1));
            }
        }
        if !list.is_empty() {
            edge_points.insert((a, b), list);
        }
    }

    // Each face cut as its edges are, in the order the faces are.
    let old_faces = std::mem::take(&mut resolved.faces);
    let old_sources = std::mem::take(&mut resolved.sources);
    let mut own: HashMap<usize, PictureCorners> = HashMap::new();
    let mut over: HashMap<usize, PictureCorners> = HashMap::new();
    for &(key, corners) in &resolved.pictures {
        if key & OVER_PICTURE as usize != 0 {
            over.insert(key & !(OVER_PICTURE as usize), corners);
        } else {
            own.insert(key, corners);
        }
    }
    let mut pictures_out: Vec<(usize, PictureCorners)> = Vec::new();
    for (n, (face, cut)) in old_faces.iter().zip(&cuttable).enumerate() {
        let source = old_sources[n];
        let keep = |faces: &mut Vec<LaidFace>, out: &mut Vec<(usize, PictureCorners)>| {
            let at = faces.len();
            faces.push(*face);
            if let Some(&c) = own.get(&n) {
                out.push((at, c));
            }
            if let Some(&c) = over.get(&n) {
                out.push((at | OVER_PICTURE as usize, c));
            }
        };
        let Some(corners) = cut else {
            keep(&mut resolved.faces, &mut pictures_out);
            resolved.sources.push(source);
            continue;
        };
        let edges: &[(usize, usize)] = if corners.len() == 3 {
            &TRIANGLE_EDGES
        } else {
            &QUAD_EDGES
        };
        // Each edge's points from its first corner to its second (its ends among them).
        let sides: Vec<Vec<(u32, f64)>> = edges
            .iter()
            .map(|&(i, j)| {
                let (a, b) = (corners[i], corners[j]);
                let mut list = vec![(a, 0.0)];
                if let Some(inner) = edge_points.get(&edge_key(a, b)) {
                    if a < b {
                        list.extend(inner.iter().copied());
                    } else {
                        list.extend(inner.iter().rev().map(|&(p, t)| (p, 1.0 - t)));
                    }
                }
                list.push((b, 1.0));
                list
            })
            .collect();
        let plan: Vec<[f64; 2]> = corners
            .iter()
            .map(|&c| metres(resolved.points.get(c as usize).copied().unwrap_or([0; 3])))
            .collect();
        let Some(pieces) = pieces_of(&sides, &plan) else {
            keep(&mut resolved.faces, &mut pictures_out);
            resolved.sources.push(source);
            continue;
        };
        // The points the pieces add inside the face, at their places.
        let mut inside: BTreeMap<(i64, i64), u32> = BTreeMap::new();
        let mut number = |p: &Corner, added: &mut Vec<Point>| -> u32 {
            match *p {
                Corner::Point(id, _) => id,
                Corner::Inside(at) => {
                    let key = (
                        (at[0] * 1.0e9).round() as i64,
                        (at[1] * 1.0e9).round() as i64,
                    );
                    *inside
                        .entry(key)
                        .or_insert_with(|| add_point(added, mapped(&plan, at)))
                }
            }
        };
        // The pictures the face shows: its own and the one over it.
        let whole_own = own.get(&n).copied().or_else(|| {
            if pictures.laid_from_world(&face.look) {
                None
            } else {
                pictures.corners(&face.look)
            }
        });
        let laid_from_world = pictures.laid_from_world(&face.look);
        let whole_over = match over.get(&n) {
            Some(&c) => Some(c),
            // Without picture corners of its own the face's picture over it is laid by its own
            // corners where it has them: so are the pieces'.
            None if own.contains_key(&n) || face.look.second_texture == 0 => None,
            None => pictures.over_corners_of(&face.look),
        };
        divided.cut += 1;
        for piece in &pieces {
            let ids: Vec<u32> = piece.iter().map(|p| number(p, &mut added)).collect();
            let ats: Vec<At> = piece.iter().map(Corner::at).collect();
            let corner_ids: [u32; 4] = if ids.len() == 3 {
                [ids[0], ids[1], ids[2], ids[2]]
            } else {
                [ids[0], ids[1], ids[3], ids[2]]
            };
            let corner_ats: [At; 4] = if ats.len() == 3 {
                [ats[0], ats[1], ats[2], ats[2]]
            } else {
                [ats[0], ats[1], ats[3], ats[2]]
            };
            let opacity = corner_ats.map(|at| {
                let o: Vec<[f64; 1]> = (0..corners.len())
                    .map(|k| [f64::from(face.opacity[k])])
                    .collect();
                mapped(&o, at)[0].round().clamp(0.0, 255.0) as u8
            });
            let at = resolved.faces.len();
            resolved.faces.push(LaidFace {
                corners: corner_ids,
                opacity,
                ..*face
            });
            resolved.sources.push(source);
            divided.pieces += 1;
            match whole_own {
                Some(whole) => pictures_out.push((at, window(whole, corners.len(), corner_ats)?)),
                None if laid_from_world => {}
                None => divided.whole_picture += 1,
            }
            if let Some(whole) = whole_over {
                pictures_out.push((
                    at | OVER_PICTURE as usize,
                    window(whole, corners.len(), corner_ats)?,
                ));
            }
        }
    }
    resolved.pictures = pictures_out;
    resolved.points.extend(added);
    Ok(divided)
}

/// The corners of a face in its outline's order (0, 1, 3, 2 for four; 0, 1, 2 for three), as
/// numbers among its corners.
fn ring_order(corners: &[u32]) -> Vec<usize> {
    if corners.len() == 3 {
        vec![0, 1, 2]
    } else {
        vec![0, 1, 3, 2]
    }
}

/// The picture corners of a piece of a face whose picture is `whole` (in the face's corner order),
/// its corners at `at` on the face (of `n` corners).
fn window(whole: PictureCorners, n: usize, at: [At; 4]) -> Result<PictureCorners, EditError> {
    let w: Vec<[f64; 2]> = (0..n)
        .map(|k| [f64::from(whole[k][0]), f64::from(whole[k][1])])
        .collect();
    let mut out = [[0u32; 2]; 4];
    for (k, &place) in at.iter().enumerate() {
        let v = mapped(&w, place);
        for axis in 0..2 {
            let value = v[axis].round();
            if !(0.0..=f64::from(u32::MAX)).contains(&value) {
                return Err(EditError::new(
                    "a piece of the land shows a picture that runs outside the 255 pages the coordinates hold",
                ));
            }
            out[k][axis] = value as u32;
        }
    }
    Ok(out)
}

/// A corner of a piece: a point of the stage (one of the face's own or one an edge was cut at), or
/// a place inside the face where a point is added.
#[derive(Clone, Copy, Debug)]
enum Corner {
    Point(u32, At),
    Inside(At),
}

impl Corner {
    fn at(&self) -> At {
        match *self {
            Corner::Point(_, at) | Corner::Inside(at) => at,
        }
    }
}

/// The pieces of a face (its corners' places on the plan `plan`, four or three), each as its corners
/// counter-clockwise on the face, where its edges are cut as `sides` says (each edge's points from
/// its first corner to its second, as `QUAD_EDGES` or `TRIANGLE_EDGES` take them). None where no
/// edge is cut: the face is left whole.
fn pieces_of(sides: &[Vec<(u32, f64)>], plan: &[[f64; 2]]) -> Option<Vec<Vec<Corner>>> {
    let line = |side: usize, from: At, to: At| -> Vec<Corner> {
        sides[side]
            .iter()
            .map(|&(id, f)| {
                Corner::Point(
                    id,
                    [
                        from[0] + (to[0] - from[0]) * f,
                        from[1] + (to[1] - from[1]) * f,
                    ],
                )
            })
            .collect()
    };
    let reversed = |mut v: Vec<Corner>| {
        v.reverse();
        v
    };
    let parts: Vec<usize> = sides.iter().map(|s| s.len() - 1).collect();
    if parts.iter().all(|&p| p == 1) {
        return None;
    }
    let mut rows: Vec<Vec<Corner>> = Vec::new();
    if plan.len() == 4 {
        // Edges: 0 bottom (0 -> 1), 1 right (1 -> 3), 2 top (3 -> 2), 3 left (2 -> 0).
        let bottom = line(0, [0.0, 0.0], [1.0, 0.0]);
        let right = line(1, [1.0, 0.0], [1.0, 1.0]);
        let top = reversed(line(2, [1.0, 1.0], [0.0, 1.0]));
        let left = reversed(line(3, [0.0, 1.0], [0.0, 0.0]));
        let (b, r, t, l) = (parts[0], parts[1], parts[2], parts[3]);
        let flip = |v: &[Corner]| -> Vec<Corner> {
            v.iter()
                .map(|c| match *c {
                    Corner::Point(id, at) => Corner::Point(id, [at[1], at[0]]),
                    Corner::Inside(at) => Corner::Inside([at[1], at[0]]),
                })
                .collect()
        };
        // Rows from the bottom to the top where the left and right edges are cut alike, else
        // (swapping s and t) from the left to the right where the bottom and top are.
        let (lo, hi, side_a, side_b, swapped) = if l == r {
            (bottom, top, left, right, false)
        } else if b == t {
            (flip(&left), flip(&right), flip(&bottom), flip(&top), true)
        } else {
            return Some(fan(
                &[bottom, right, reversed(top), reversed(left)],
                [0.5, 0.5],
            ));
        };
        let m = side_a.len() - 1;
        let across = (lo.len() - 1).max(hi.len() - 1);
        rows.push(lo);
        for j in 1..m {
            let (a, b) = (side_a[j], side_b[j]);
            let (pa, pb) = (a.at(), b.at());
            let mut row = vec![a];
            for i in 1..across {
                let f = i as f64 / across as f64;
                row.push(Corner::Inside([
                    pa[0] + (pb[0] - pa[0]) * f,
                    pa[1] + (pb[1] - pa[1]) * f,
                ]));
            }
            row.push(b);
            rows.push(row);
        }
        rows.push(hi);
        let mut pieces = zip_rows(&rows);
        if swapped {
            pieces = pieces.iter().map(|p| reversed(flip(p))).collect();
        }
        Some(split_bent(pieces, plan))
    } else {
        // Edges: 0 (0 -> 1), 1 (1 -> 2), 2 (2 -> 0). Rows from the edge facing a corner whose two
        // edges are cut alike, towards that corner.
        let e0 = line(0, [0.0, 0.0], [1.0, 0.0]);
        let e1 = line(1, [1.0, 0.0], [0.0, 1.0]);
        let e2 = line(2, [0.0, 1.0], [0.0, 0.0]);
        let (n0, n1, n2) = (parts[0], parts[1], parts[2]);
        // (The base, the side from the base's first end to the corner, the one from its last.)
        let (base, side_a, side_b) = if n2 == n1 {
            (e0, reversed(e2), e1)
        } else if n0 == n2 {
            (e1, reversed(e0), e2)
        } else if n0 == n1 {
            (e2, reversed(e1), e0)
        } else {
            return Some(fan(&[e0, e1, e2], [1.0 / 3.0, 1.0 / 3.0]));
        };
        let k = side_a.len() - 1;
        let base_parts = base.len() - 1;
        rows.push(base);
        for j in 1..k {
            let (a, b) = (side_a[j], side_b[j]);
            let (pa, pb) = (a.at(), b.at());
            let across = ((base_parts * (k - j)) as f64 / k as f64).round().max(1.0) as usize;
            let mut row = vec![a];
            for i in 1..across {
                let f = i as f64 / across as f64;
                row.push(Corner::Inside([
                    pa[0] + (pb[0] - pa[0]) * f,
                    pa[1] + (pb[1] - pa[1]) * f,
                ]));
            }
            row.push(b);
            rows.push(row);
        }
        rows.push(vec![side_a[k]]);
        let pieces = zip_rows(&rows);
        Some(split_bent(pieces, plan))
    }
}

/// The pieces between each two rows of `rows` (each row's corners in order along it, the rows in
/// order across): four-cornered where the two rows' points are across from one another, triangles
/// where one row has more. Each piece counter-clockwise on the face.
fn zip_rows(rows: &[Vec<Corner>]) -> Vec<Vec<Corner>> {
    let mut pieces = Vec::new();
    // How far along its row each corner lies, from 0 at its first to 1 at its last.
    let along = |row: &[Corner]| -> Vec<f64> {
        let mut out = vec![0.0];
        for w in row.windows(2) {
            let (a, b) = (w[0].at(), w[1].at());
            let last = out[out.len() - 1];
            out.push(last + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt());
        }
        let total = out[out.len() - 1];
        out.iter()
            .enumerate()
            .map(|(k, &d)| {
                if total > 0.0 {
                    d / total
                } else {
                    k as f64 / (row.len() - 1).max(1) as f64
                }
            })
            .collect()
    };
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (p, q) = (a.len() - 1, b.len() - 1);
        let (sa, sb) = (along(a), along(b));
        let (mut i, mut j) = (0, 0);
        while i < p || j < q {
            let next_a = if i < p { sa[i + 1] } else { f64::INFINITY };
            let next_b = if j < q { sb[j + 1] } else { f64::INFINITY };
            if (next_a - next_b).abs() < 1.0e-9 {
                pieces.push(vec![a[i], a[i + 1], b[j + 1], b[j]]);
                i += 1;
                j += 1;
            } else if next_a < next_b {
                pieces.push(vec![a[i], a[i + 1], b[j]]);
                i += 1;
            } else {
                pieces.push(vec![a[i], b[j + 1], b[j]]);
                j += 1;
            }
        }
    }
    pieces
        .into_iter()
        .map(|piece| {
            let ats: Vec<[f64; 2]> = piece.iter().map(Corner::at).collect();
            if twice_area(&ats) < 0.0 {
                piece.into_iter().rev().collect()
            } else {
                piece
            }
        })
        .collect()
}

/// The triangles from a place inside the face (`middle`) to each part of its outline (`sides`, each
/// from its first corner to its last, the outline counter-clockwise), for a face whose edges are cut
/// in no way rows can follow.
fn fan(sides: &[Vec<Corner>], middle: At) -> Vec<Vec<Corner>> {
    let mut ring: Vec<Corner> = Vec::new();
    for side in sides {
        ring.extend(side[..side.len() - 1].iter().copied());
    }
    let centre = Corner::Inside(middle);
    (0..ring.len())
        .map(|k| vec![centre, ring[k], ring[(k + 1) % ring.len()]])
        .collect()
}

/// The pieces as laid on the plan: a four-cornered piece that is not convex there (one across the
/// fold between the face's two triangles may bend) is laid as two triangles.
fn split_bent(pieces: Vec<Vec<Corner>>, plan: &[[f64; 2]]) -> Vec<Vec<Corner>> {
    let mut out = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if piece.len() == 4 {
            let ring: Vec<[f64; 2]> = piece.iter().map(|c| mapped(plan, c.at())).collect();
            if !convex(&ring) {
                out.push(vec![piece[0], piece[1], piece[2]]);
                out.push(vec![piece[0], piece[2], piece[3]]);
                continue;
            }
        }
        out.push(piece);
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::edits::EditList;
    use super::super::image::{CourseImage, is_drawn};
    use super::super::lines::{Line, Spec};
    use super::super::look::Look;
    use super::super::overlaps;
    use super::super::road_line::{Built, JunctionBuild, LandBuild, Road, build_stage_pictured};
    use super::super::road_work::RoadWork;
    use super::*;

    /// Picture records for every texture a test's roads may have (each a whole tile of one page).
    pub(in crate::stage_edit) fn records() -> PictureRecords {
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

    /// A hash of a course's bytes (FNV-1a), to compare builds by.
    fn fnv(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h: u64, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    /// The road lines of a lines file, with their land, junctions and the land's face size set.
    fn roads_of(
        list: &EditList,
        land: LandBuild,
        junctions: JunctionBuild,
        step: Option<(i32, i32)>,
    ) -> Vec<(Line, Road)> {
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => {
                    let road = Road {
                        land,
                        junctions,
                        land_step: step.map_or(r.land_step, |s| s.0),
                        land_reach: step.map_or(r.land_reach, |s| s.1),
                        ..*r
                    };
                    Some((
                        Line {
                            spec: Spec::Road(road),
                            ..l.clone()
                        },
                        road,
                    ))
                }
                _ => None,
            })
            .collect()
    }

    fn build(roads: &[(Line, Road)]) -> Result<Built, EditError> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage_pictured(&refs, &[], &RoadWork::new(), &records())
    }

    /// The points of a built stage's ground lying on an edge of a lying face (not upright, not
    /// water) they are not a corner of, more than 2 cm above or below the edge there: where the
    /// surface may crack. Each as the point and the face.
    pub(in crate::stage_edit) fn cracks(b: &Built) -> Vec<(u32, u32)> {
        const NEAR: f64 = 0.01;
        const OFF: f64 = 0.02;
        const CELL: f64 = 2.0;
        let image = &b.image;
        let at = |p: u32| image.points[p as usize].map(|v| f64::from(v) / f64::from(UNIT));
        let key = |v: f64| (v / CELL).floor() as i64;
        let mut index: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut seen = HashSet::new();
        for (n, face) in image.faces.iter().enumerate() {
            if !is_drawn(face) || b.bands.get(n) != Some(&Band::Ground) {
                continue;
            }
            for p in image.corner_numbers(face) {
                if seen.insert(p) {
                    let m = at(p);
                    index.entry((key(m[0]), key(m[2]))).or_default().push(p);
                }
            }
        }
        let mut out = Vec::new();
        for (n, face) in image.faces.iter().enumerate() {
            if !is_drawn(face) || matches!(b.bands.get(n), Some(Band::Water) | None) {
                continue;
            }
            let ids = image.corner_numbers(face);
            let ring: Vec<u32> = if ids.len() == 4 {
                vec![ids[0], ids[1], ids[3], ids[2]]
            } else {
                ids.clone()
            };
            let c: Vec<[f64; 3]> = ring.iter().map(|&p| at(p)).collect();
            // A face standing upright (a kerb's) is left out.
            let (u, v) = (
                [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]],
                [c[2][0] - c[0][0], c[2][1] - c[0][1], c[2][2] - c[0][2]],
            );
            let normal = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let size = normal.iter().map(|x| x * x).sum::<f64>().sqrt();
            if size == 0.0 || normal[1].abs() / size < 0.5 {
                continue;
            }
            for k in 0..ring.len() {
                let (a, bb) = (c[k], c[(k + 1) % ring.len()]);
                let d = [bb[0] - a[0], bb[2] - a[2]];
                let long = d[0] * d[0] + d[1] * d[1];
                if long == 0.0 {
                    continue;
                }
                for x in key(a[0].min(bb[0]) - NEAR)..=key(a[0].max(bb[0]) + NEAR) {
                    for z in key(a[2].min(bb[2]) - NEAR)..=key(a[2].max(bb[2]) + NEAR) {
                        for &p in index.get(&(x, z)).into_iter().flatten() {
                            if ring.contains(&p) {
                                continue;
                            }
                            let m = at(p);
                            let r = [m[0] - a[0], m[2] - a[2]];
                            let t = (r[0] * d[0] + r[1] * d[1]) / long;
                            if t <= 1.0e-3 || t >= 1.0 - 1.0e-3 {
                                continue;
                            }
                            let off = [r[0] - t * d[0], r[1] - t * d[1]];
                            if off[0] * off[0] + off[1] * off[1] > NEAR * NEAR {
                                continue;
                            }
                            if (m[1] - (a[1] + t * (bb[1] - a[1]))).abs() > OFF {
                                out.push((p, n as u32));
                            }
                        }
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The pairs of a built stage's faces lying on each other.
    fn overlapping(b: &Built) -> usize {
        let all: Vec<u32> = (0..b.bands.len() as u32)
            .filter(|&n| b.bands[n as usize] != Band::Water)
            .collect();
        overlaps::overlaps(&b.image, (0.0, 0.0), 1.0e6, &all).len()
    }

    /// The edges of a built stage's ground left in the air.
    fn in_the_air(b: &Built) -> usize {
        super::super::road_line::tests::ground_in_the_air(b).len()
    }

    #[test]
    fn the_coarse_grain_lays_the_owners_tracks_byte_for_byte_as_before() {
        // The hashes of the courses the builder made before the land had a face size.
        let golden = [
            (
                "1219",
                LandBuild::Banked,
                JunctionBuild::Patch,
                0xfcf8_fdaa_1c2b_68fe_u64,
            ),
            (
                "1219",
                LandBuild::Banked,
                JunctionBuild::Hubs,
                0x7d1d_6b07_729c_6157,
            ),
            (
                "1219",
                LandBuild::Eased,
                JunctionBuild::Patch,
                0x98c8_9f8e_2813_4f9f,
            ),
            (
                "1219",
                LandBuild::Eased,
                JunctionBuild::Hubs,
                0x25b8_b86d_2806_5879,
            ),
            (
                "1214",
                LandBuild::Banked,
                JunctionBuild::Patch,
                0x40a4_ce2f_0ba2_2551,
            ),
            (
                "1214",
                LandBuild::Eased,
                JunctionBuild::Patch,
                0xe6b2_be1b_4554_6816,
            ),
            (
                "1214",
                LandBuild::Eased,
                JunctionBuild::Hubs,
                0x3e81_cd12_511a_e962,
            ),
        ];
        for (name, land, junctions, hash) in golden {
            let text = match name {
                "1219" => include_str!("testdata/owner_track_1219_lines.toml"),
                _ => include_str!("testdata/owner_track_1214_lines.toml"),
            };
            let list = EditList::parse(text).unwrap();
            let b = build(&roads_of(&list, land, junctions, None)).unwrap();
            assert_eq!(fnv(&b.image.pack()), hash, "{name} {land:?} {junctions:?}");
        }
    }

    /// The owner's track of 14 December raised 12 m between its ends, its land following it at a
    /// face size of `step` millimetres.
    fn raised_track(step: i32) -> Built {
        let list = EditList::parse(include_str!("testdata/owner_track_1214_lines.toml")).unwrap();
        let mut roads = roads_of(
            &list,
            LandBuild::Eased,
            JunctionBuild::Patch,
            Some((step, 200_000)),
        );
        for (line, road) in &mut roads {
            if road.main {
                let n = line.points.len();
                for p in &mut line.points[1..n - 1] {
                    p.height = Some(HEIGHT * 1000 + 12_000);
                }
            }
        }
        build(&roads).unwrap()
    }

    #[test]
    fn sculpted_land_is_carried_onto_a_finer_grain_and_back() {
        use super::super::ground_bumps::Seams;
        use super::super::image::is_drawn;
        use super::super::lines::Ground;
        use super::super::sculpt::carry_heights;
        let coarse = raised_track(DEFAULT_LAND_STEP);
        let ground_look = |b: &Built| {
            let n = b
                .bands
                .iter()
                .position(|&band| band == Band::Ground)
                .unwrap();
            super::super::look::Look::of(&b.image.faces[n])
        };
        let look = ground_look(&coarse);
        // A plateau sculpted 3 m over the coarse land: every ground point within 30 m of a place
        // beside the road (its side's land) raised.
        let centre = {
            let n = coarse
                .bands
                .iter()
                .position(|&b| b == Band::Ground)
                .unwrap();
            let c = coarse.image.corner(&coarse.image.faces[n], 0).unwrap();
            metres(c)
        };
        let users = coarse.image.point_users();
        let mut sculpted = coarse.image.clone();
        let mut raised = 0;
        for (k, p) in sculpted.points.iter_mut().enumerate() {
            let only_ground = {
                let faces = users.of(k as u32);
                !faces.is_empty()
                    && faces
                        .iter()
                        .all(|&f| coarse.bands.get(f as usize) == Some(&Band::Ground))
            };
            let m = metres(*p);
            if only_ground && (m[0] - centre[0]).powi(2) + (m[1] - centre[1]).powi(2) < 30.0 * 30.0
            {
                p[1] += 3 * UNIT;
                raised += 1;
            }
        }
        assert!(raised > 3, "{raised}");
        // The ground is what an Apply takes it to be: the drawn faces of the ground's look.
        let height_at = |image: &CourseImage, at: [f64; 2]| {
            Ground::new(image, |f| of_look(image, f, look))
                .at(at[0], at[1])
                .map(|h| h.0)
        };
        // Carried onto the land laid in 2 m faces: the ground over what the road line lays there is
        // what the sculpted coarse ground had over its own, at every point carried.
        let fine = raise_onto(&sculpted, &coarse, look, raised_track(2_000));
        let fine_plain = raised_track(2_000);
        // A point lying on another piece's edge takes that edge's height instead (within the
        // 2 cm a crack is counted from, as the edge's own ends may be such points), so the carried
        // ground has no crack.
        let seams = Seams::new(&fine.image, |f| of_look(&fine.image, f, look));
        let (mut checked, mut on_seams) = (0, 0);
        for (k, p) in fine.image.points.iter().enumerate() {
            let was = fine_plain.image.points[k];
            if p[1] == was[1] {
                continue;
            }
            let m = metres(*p);
            if let Some((edge, t)) = seams.host(&fine.image.points, k as u32) {
                let [a, b] = edge.map(|e| f64::from(fine.image.points[e as usize][1]));
                let off = (f64::from(p[1]) - (a + (b - a) * t)).abs() / f64::from(UNIT);
                assert!(off < 0.02, "at {m:?}: {off} m off the edge it lies on");
                on_seams += 1;
                continue;
            }
            let over = |image: &CourseImage| height_at(image, m).unwrap();
            let want = over(&sculpted) - over(&coarse.image);
            let got = f64::from(p[1] - was[1]) / f64::from(UNIT);
            assert!(
                (got - want).abs() < 0.01,
                "at {m:?}: {got} over, {want} wanted"
            );
            checked += 1;
        }
        assert!(
            checked > 4 * raised,
            "{checked} points carried, {raised} raised"
        );
        assert!(
            on_seams * 10 < checked,
            "{on_seams} on seams, {checked} sampled"
        );
        // And back from the 2 m land to the coarse land: the plateau's top is still 3 m up.
        let back = raise_onto(
            &fine.image,
            &fine_plain,
            look,
            raised_track(DEFAULT_LAND_STEP),
        );
        let top = |b: &Built, plain: &Built| {
            height_at(&b.image, centre).unwrap() - height_at(&plain.image, centre).unwrap()
        };
        assert!(
            (top(&back, &coarse) - 3.0).abs() < 0.05,
            "{}",
            top(&back, &coarse)
        );
        assert!((top(&fine, &fine_plain) - 3.0).abs() < 0.05);

        /// `new` with the ground sculpted on `old` (whose road line made `made`) carried onto it.
        fn raise_onto(old: &CourseImage, made: &Built, look: Look, mut new: Built) -> Built {
            carry_heights(
                old,
                &|f| of_look(old, f, look),
                Some(&made.image),
                &look,
                &mut new.image,
                &look,
                HEIGHT * UNIT,
            );
            new
        }

        fn of_look(image: &CourseImage, face: u32, look: Look) -> bool {
            image
                .faces
                .get(face as usize)
                .is_some_and(|f| is_drawn(f) && Look::of(f) == look)
        }
    }

    /// Builds the lines file `RC2K_LAND_GRAIN_LINES` names with its land following the roads at
    /// every face size and tells what each makes: its faces and points, its course's bytes, against
    /// the game's room, and its gaps, cracks and overlaps.
    #[test]
    #[ignore = "builds the lines file RC2K_LAND_GRAIN_LINES names at every face size of the land"]
    fn every_land_face_size_of_a_lines_file() {
        use super::super::check::MOST_FACES;
        use crate::race::loading::FIRST_PART;
        let path = std::env::var("RC2K_LAND_GRAIN_LINES").expect("RC2K_LAND_GRAIN_LINES");
        let list = EditList::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let checks = std::env::var("RC2K_LAND_GRAIN_CHECKS").is_ok();
        let junctions = list
            .lines
            .iter()
            .find_map(|l| match &l.spec {
                Spec::Road(r) if r.main => Some(r.junctions),
                _ => None,
            })
            .unwrap_or_default();
        let reaches: Vec<i32> = std::env::var("RC2K_LAND_GRAIN_REACHES").map_or_else(
            |_| vec![DEFAULT_LAND_REACH],
            |v| {
                v.split(',')
                    .map(|r| r.trim().parse::<i32>().unwrap() * 1000)
                    .collect()
            },
        );
        for (step, reach) in LAND_STEPS
            .iter()
            .flat_map(|&s| reaches.iter().map(move |&r| (s, r)))
        {
            if step == DEFAULT_LAND_STEP && reach != reaches[0] {
                continue;
            }
            let started = std::time::Instant::now();
            let made = build(&roads_of(
                &list,
                LandBuild::Eased,
                junctions,
                Some((step, reach)),
            ));
            let took = started.elapsed().as_secs_f64();
            match made {
                Err(e) => println!(
                    "GRAIN {} m reach {} m: refused: {}",
                    step / 1000,
                    reach / 1000,
                    e.0
                ),
                Ok(b) => {
                    let bytes = b.image.pack().len();
                    print!(
                        "GRAIN {} m reach {} m: {} faces ({:.1} % of {MOST_FACES}), {} points, {} bytes ({:.1} % of {FIRST_PART}), built in {took:.1} s",
                        step / 1000,
                        reach / 1000,
                        b.image.faces.len(),
                        100.0 * b.image.faces.len() as f64 / MOST_FACES as f64,
                        b.image.points.len(),
                        bytes,
                        100.0 * bytes as f64 / FIRST_PART as f64,
                    );
                    if std::env::var("RC2K_LAND_GRAIN_CRACKS").is_ok() {
                        let at = |p: u32| {
                            b.image.points[p as usize].map(|v| f64::from(v) / f64::from(UNIT))
                        };
                        let users = b.image.point_users();
                        for &(p, f) in cracks(&b).iter().take(8) {
                            println!(
                                "  users of {p}: {:?}",
                                users
                                    .of(p)
                                    .iter()
                                    .map(|&u| (u, b.bands[u as usize]))
                                    .collect::<Vec<_>>()
                            );
                            let ids = b.image.corner_numbers(&b.image.faces[f as usize]);
                            println!(
                                "  crack: point {p} {:?} on face {f} ({:?}) {:?}",
                                at(p),
                                b.bands[f as usize],
                                ids.iter().map(|&c| (c, at(c))).collect::<Vec<_>>()
                            );
                        }
                    }
                    if checks {
                        print!(
                            "; in the air {}, cracks {}, overlaps {}",
                            in_the_air(&b),
                            cracks(&b).len(),
                            overlapping(&b)
                        );
                    }
                    println!();
                }
            }
        }
    }

    #[test]
    fn the_land_steps_are_halvings_of_the_coarse_square() {
        for pair in LAND_STEPS.windows(2) {
            assert_eq!(pair[0], 2 * pair[1]);
        }
        assert!(Grain::of(DEFAULT_LAND_STEP, DEFAULT_LAND_REACH).is_coarse());
        assert!(Grain::of(DEFAULT_LAND_STEP, 0).is_coarse());
        assert_eq!(Grain::problem(4_000, DEFAULT_LAND_REACH), None);
        assert!(
            Grain::problem(3_000, DEFAULT_LAND_REACH)
                .unwrap()
                .contains("16, 8, 4, 2, 1")
        );
        assert!(Grain::problem(4_000, 250_000).is_some());
    }

    #[test]
    fn a_four_cornered_face_maps_through_the_two_triangles_it_is_drawn_as() {
        let c = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [12.0, 14.0]];
        assert_eq!(mapped(&c, [1.0, 1.0]), [12.0, 14.0]);
        assert_eq!(mapped(&c, [0.5, 0.5]), [5.0, 5.0]);
        // Past the fold the far corner leads.
        assert_eq!(mapped(&c, [1.0, 0.5]), [11.0, 7.0]);
    }

    #[test]
    fn rows_cut_alike_make_four_cornered_pieces_and_unlike_triangles() {
        let row = |n: usize, t: f64| -> Vec<Corner> {
            (0..=n)
                .map(|k| Corner::Inside([k as f64 / n as f64, t]))
                .collect()
        };
        let same = zip_rows(&[row(3, 0.0), row(3, 1.0)]);
        assert_eq!(same.len(), 3);
        assert!(same.iter().all(|p| p.len() == 4));
        let unlike = zip_rows(&[row(1, 0.0), row(4, 1.0)]);
        // Three triangles and the last piece four-cornered (both rows end together).
        assert_eq!(
            unlike.iter().map(Vec::len).collect::<Vec<_>>(),
            [3, 3, 3, 4]
        );
        for p in same.iter().chain(&unlike) {
            let ats: Vec<[f64; 2]> = p.iter().map(Corner::at).collect();
            assert!(twice_area(&ats) > 0.0);
        }
    }
}
