//! The ground a line cuts: the wall a solid fence makes, and the channel of a stream (`cut_out`).
//!
//! The wall a solid fence makes: the game finds a wall where a probe of the car passes between two
//! ground faces that carry the two wall bits between them. Where the fence line runs along edges the
//! ground faces already have (`lines_snap`), the faces beside those edges are made again as they were
//! with the bits: nothing of the ground is cut. The rest of the line cuts the ground faces it crosses:
//! each face is taken apart into its two triangles, the triangles the line crosses are cut into pieces
//! along the line (the pieces on its left carry one wall bit and those on its right the other, and the
//! others none), and the pieces take the place of the face.
//!
//! A run of the line to cut is a polyline. Each of its segments owns a slab of the ground: the strip
//! between the planes through its two ends that bisect the turns there. A triangle is cut by the slabs
//! one after the other, and the part of a slab on each side of the segment is a piece. Where a bend is
//! so sharp that slabs overlap (the inner side of a corner) the part in both belongs to the first,
//! so a wall may have a gap there: gentle curves are what it is for. A straight stretch is one
//! segment (the line is simplified first), so a face is cut once by it, not once for every few metres.
//!
//! A thick wall (a block) is a wall for the car at its own sides, not along its line: the ground
//! under its foot is cut along the ring of the foot (`cut_footprint`), and the pieces against the
//! ring carry one wall bit outside the block and the other under it, so that a car meets the block
//! where its faces stand, from either side or an end.
//!
//! A piece's picture is its face's, drawn over the piece's three corners, so the picture of a cut
//! triangle is squeezed to fit its pieces.

use super::image::{CourseImage, Point, UNIT, dword};
use super::lines::Made;
use super::lines_snap::{EdgeSeg, snap, split};
use super::look::{AddedFace, Look, WALL_A, WALL_B};
use super::over::WAY_BITS;
use std::collections::HashMap;

/// The picture corner (0 .. 3) that face corner `k` takes its place in the picture from, for each of
/// the eight orders (the type byte's low three bits): the game's table of the corner offsets in a
/// texture's record, divided by four.
pub(super) use rc2k_program::knife::PICTURE_CORNER;

/// Where picture corner `c` is in the picture: (0, 0), (1, 0), (0, 1), (1, 1).
pub(super) fn picture_place(c: u8) -> [f64; 2] {
    [f64::from(c & 1), f64::from(c >> 1)]
}

/// The area, in square metres, below which a piece is dropped.
const LEAST_AREA: f64 = 1.0e-6;

/// A corner of a piece: its place in the triangle it is cut from, as weights of the triangle's
/// three corners, and the place in the ground's plane.
#[derive(Clone, Copy, Debug)]
struct Vertex {
    b: [f64; 3],
    x: f64,
    z: f64,
}

type Triangle = [[f64; 2]; 3];

/// The pieces a triangle is cut into, each with its wall bit.
type Pieces = Vec<(Vec<Vertex>, Bit)>;

fn vertex(tri: &Triangle, b: [f64; 3]) -> Vertex {
    Vertex {
        b,
        x: b[0] * tri[0][0] + b[1] * tri[1][0] + b[2] * tri[2][0],
        z: b[0] * tri[0][1] + b[1] * tri[1][1] + b[2] * tri[2][1],
    }
}

/// How far the vertex is on the side the normal `n` points to of the line `n . p = c`.
fn side(v: &Vertex, n: [f64; 2], c: f64) -> f64 {
    n[0] * v.x + n[1] * v.z - c
}

fn area(poly: &[Vertex]) -> f64 {
    let mut sum = 0.0;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        sum += a.x * b.z - b.x * a.z;
    }
    sum.abs() / 2.0
}

/// The part of the convex polygon on the side of the line `n . p = c` that `n` points to (or the
/// other side). The place an edge meets the line is worked out from the edge's lesser end, so that
/// two polygons that share the edge find the same place.
fn clip(poly: &[Vertex], tri: &Triangle, n: [f64; 2], c: f64, positive: bool) -> Vec<Vertex> {
    let sign = if positive { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(poly.len() + 2);
    for k in 0..poly.len() {
        let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
        let (sp, sq) = (side(&p, n, c), side(&q, n, c));
        if sp * sign >= 0.0 {
            out.push(p);
        }
        if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
            let (from, to, sf, st) = if p.b.partial_cmp(&q.b) == Some(std::cmp::Ordering::Greater) {
                (q, p, sq, sp)
            } else {
                (p, q, sp, sq)
            };
            let t = sf / (sf - st);
            out.push(vertex(
                tri,
                std::array::from_fn(|j| from.b[j] + t * (to.b[j] - from.b[j])),
            ));
        }
    }
    out
}

/// Which wall bit a piece carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bit {
    None,
    Left,
    Right,
}

/// The slabs of a polyline.
struct Slabs {
    /// The line's places, metres.
    at: Vec<[f64; 2]>,
    /// For each place the normal of the plane through it that bisects the turn, and its constant.
    plane: Vec<([f64; 2], f64)>,
    /// For each segment its left normal and the constant of its line.
    left: Vec<([f64; 2], f64)>,
}

impl Slabs {
    /// The slabs of the path; `None` for a path of less than two different places, or one that
    /// turns back on itself.
    fn of(path: &[[f64; 2]]) -> Option<Self> {
        let mut at: Vec<[f64; 2]> = Vec::new();
        for p in path {
            if at
                .last()
                .is_none_or(|l| ((l[0] - p[0]).powi(2) + (l[1] - p[1]).powi(2)).sqrt() > 1.0e-9)
            {
                at.push(*p);
            }
        }
        if at.len() < 2 {
            return None;
        }
        let unit = |v: [f64; 2]| -> Option<[f64; 2]> {
            let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
            (n > 1.0e-9).then(|| [v[0] / n, v[1] / n])
        };
        let directions: Vec<[f64; 2]> = at
            .windows(2)
            .map(|w| unit([w[1][0] - w[0][0], w[1][1] - w[0][1]]))
            .collect::<Option<_>>()?;
        let mut plane = Vec::with_capacity(at.len());
        for k in 0..at.len() {
            let m = if k == 0 {
                directions[0]
            } else if k == at.len() - 1 {
                directions[k - 1]
            } else {
                unit([
                    directions[k - 1][0] + directions[k][0],
                    directions[k - 1][1] + directions[k][1],
                ])?
            };
            plane.push((m, m[0] * at[k][0] + m[1] * at[k][1]));
        }
        let left = directions
            .iter()
            .zip(&at)
            .map(|(d, p)| {
                let n = [-d[1], d[0]];
                (n, n[0] * p[0] + n[1] * p[1])
            })
            .collect();
        Some(Self { at, plane, left })
    }

    fn segments(&self) -> usize {
        self.at.len() - 1
    }

    /// The pieces of the triangle's `pieces` (convex parts of it with the bits they carry) cut
    /// along the line: a piece the line crosses is replaced by its two sides, the others stay.
    /// `None` when the line crosses none.
    fn cut_pieces(&self, tri: &Triangle, pieces: Pieces) -> Option<Pieces> {
        let mut out: Pieces = Vec::new();
        let mut crossed = false;
        for (poly, carried) in pieces {
            let (parts, was) = self.cut_polygon(tri, poly);
            crossed |= was;
            out.extend(
                parts
                    .into_iter()
                    .map(|(p, bit)| (p, if bit == Bit::None { carried } else { bit })),
            );
        }
        crossed.then_some(out)
    }

    /// The parts of one convex polygon of the triangle cut by the slabs, and whether the line
    /// crosses it.
    fn cut_polygon(&self, tri: &Triangle, start: Vec<Vertex>) -> (Pieces, bool) {
        let mut remaining = vec![start];
        let mut pieces: Pieces = Vec::new();
        let mut crossed = false;
        for i in 0..self.segments() {
            let (m_start, c_start) = self.plane[i];
            let (m_end, c_end) = self.plane[i + 1];
            let mut next = Vec::new();
            for q in remaining {
                let before = clip(&q, tri, m_start, c_start, false);
                if i == 0 && area(&before) > LEAST_AREA {
                    pieces.push((before, Bit::None));
                }
                let rest = clip(&q, tri, m_start, c_start, true);
                let within = clip(&rest, tri, m_end, c_end, false);
                let after = clip(&rest, tri, m_end, c_end, true);
                if area(&after) > LEAST_AREA {
                    next.push(after);
                }
                if area(&within) <= LEAST_AREA {
                    continue;
                }
                let (n, c) = self.left[i];
                let (l, r) = (
                    clip(&within, tri, n, c, true),
                    clip(&within, tri, n, c, false),
                );
                if area(&l) > LEAST_AREA && area(&r) > LEAST_AREA {
                    crossed = true;
                    pieces.push((l, Bit::Left));
                    pieces.push((r, Bit::Right));
                } else {
                    pieces.push((within, Bit::None));
                }
            }
            remaining = next;
        }
        pieces.extend(remaining.into_iter().map(|q| (q, Bit::None)));
        (pieces, crossed)
    }
}

/// The corners of a face as places in metres.
fn metres(p: Point) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn fixed(v: f64) -> i32 {
    (v * f64::from(UNIT)).round() as i32
}

/// A row of four per-corner bytes at the vertex of a piece: the corners' bytes mixed by the weights.
fn mixed(row: [u8; 4], corners: [usize; 3], b: [f64; 3]) -> u8 {
    let v: f64 = (0..3).map(|j| b[j] * f64::from(row[corners[j]])).sum();
    v.round().clamp(0.0, 255.0) as u8
}

/// What cutting did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cut {
    /// The faces of the course that were cut (and replaced by pieces).
    pub faces: usize,
    /// How many of them a marker names as the ground it stands on (the marker names face 0
    /// after, as for any face taken away).
    pub named: usize,
}

/// The whole of a triangle as the one piece of it, with no wall bit.
fn whole(tri: &Triangle) -> Pieces {
    let corners = (0..3)
        .map(|k| vertex(tri, std::array::from_fn(|j| f64::from(u8::from(j == k)))))
        .collect();
    vec![(corners, Bit::None)]
}

/// The triangle cut along every run of the line, one after the other; `None` when none crosses it.
fn cut_by_runs(runs: &[Slabs], tri: &Triangle) -> Option<Pieces> {
    let mut pieces: Option<Pieces> = None;
    for slabs in runs {
        let start = pieces.clone().unwrap_or_else(|| whole(tri));
        if let Some(cut) = slabs.cut_pieces(tri, start) {
            pieces = Some(cut);
        }
    }
    pieces
}

/// The wall bits a piece of `face` takes from the stretches of the line that are edges of the
/// ground: a piece with two corners on such an edge is beside the line, on the side its face is.
fn edge_bits(edges: &[EdgeSeg], face: u32, corners: [&Vertex; 3]) -> u16 {
    let on = |e: &EdgeSeg, v: &Vertex| -> bool {
        let d = [e.to[0] - e.from[0], e.to[1] - e.from[1]];
        let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if length < 1.0e-12 {
            return false;
        }
        let off = ((v.x - e.from[0]) * d[1] - (v.z - e.from[1]) * d[0]).abs() / length;
        let t = ((v.x - e.from[0]) * d[0] + (v.z - e.from[1]) * d[1]) / (length * length);
        off < EDGE_REACH && (-EDGE_REACH..=1.0 + EDGE_REACH).contains(&t)
    };
    let mut bits = 0;
    for e in edges.iter().filter(|e| e.left == face || e.right == face) {
        if corners.iter().filter(|v| on(e, v)).count() >= 2 {
            bits |= if e.left == face { WALL_A } else { WALL_B };
        }
    }
    bits
}

/// How near, in metres, a piece's corner is to an edge for the corner to be on it.
const EDGE_REACH: f64 = 1.0e-4;

/// A line made to follow the ground's edges (`lines_follow`), as the cut takes it: its places (a
/// corner's point number where it is on one, and the place in metres), and the paths of its
/// stretches to and from a free point.
#[derive(Clone, Copy, Debug)]
pub struct Route<'a> {
    pub places: &'a [(Option<u32>, [f64; 2])],
    pub free: &'a [Vec<[f64; 2]>],
}

/// Makes the line `path` a wall over the ground faces `candidates` (numbers of faces of `image`
/// that may be changed): along the edges the faces already have, where the line runs along them
/// (`lines_snap`), the faces beside the edge are made again with the wall bits; the rest of the line
/// cuts the faces it crosses. `route`, when the line has been made to follow the ground's edges
/// (`lines_follow`), is its places, used in place of finding the edges along `path`, and then no
/// face is cut: only the faces beside an edge the line runs along are made again, the same but for
/// the wall bit; with the places come the paths of its stretches to and from a free point, which
/// are laid as a line that does not follow (on the edges they run along, cut elsewhere). `made` gets the new faces and the faces replaced in `replaces`. The
/// pieces' new points are numbered from `first_point`. `named` holds the faces the markers of the
/// course name.
pub fn cut_ground(
    path: &[[f64; 2]],
    route: Option<Route<'_>>,
    candidates: &[u32],
    image: &CourseImage,
    named: &std::collections::HashSet<u32>,
    first_point: u32,
    made: &mut Made,
) -> Cut {
    let users = image.point_users();
    let usable: std::collections::HashSet<u32> = candidates.iter().copied().collect();
    let on = |f: u32| usable.contains(&f);
    // A line that follows the ground (`route`) never cuts it: the stretches that are not on an edge
    // stand on the ground as it is and are not solid; but its stretches to and from a free point
    // (the paths `route` gives with it) are laid as a line that does not follow: on the edges they
    // run along, and cut elsewhere.
    let (snapped, runs) = match route {
        Some(Route { places, free }) => {
            let mut snapped = split(places, image, &users, &on);
            let mut runs = Vec::new();
            for path in free {
                let own = snap(path, image, &users, &on);
                snapped.edges.extend(own.edges);
                runs.extend(own.runs.iter().filter_map(|r| Slabs::of(r)));
            }
            (snapped, runs)
        }
        None => {
            let snapped = snap(path, image, &users, &on);
            let runs = snapped.runs.iter().filter_map(|r| Slabs::of(r)).collect();
            (snapped, runs)
        }
    };
    if runs.is_empty() && snapped.edges.is_empty() {
        return Cut::default();
    }
    let along_edges = snapped.bits();
    let mut places = places_of(made, first_point);
    replace_faces(
        candidates,
        image,
        named,
        first_point,
        made,
        &mut places,
        &snapped.edges,
        &along_edges,
        &|tri| cut_by_runs(&runs, tri),
    )
}

/// How near, in metres, a piece's edge is to a side of a block's foot for the piece to lie against it.
const FOOT_REACH: f64 = 1.0e-6;

/// A side of a block's foot: its ends, its way (a unit vector) and the left normal with the
/// constant of its line.
struct FootSide {
    from: [f64; 2],
    to: [f64; 2],
    way: [f64; 2],
    normal: [f64; 2],
    constant: f64,
}

impl FootSide {
    fn along(&self, v: &Vertex) -> f64 {
        self.way[0] * v.x + self.way[1] * v.z
    }

    /// Whether the edge from `p` to `q` lies on this side (on its line, between its ends).
    fn holds(&self, p: &Vertex, q: &Vertex) -> bool {
        let (low, high) = (
            self.way[0] * self.from[0] + self.way[1] * self.from[1] - FOOT_REACH,
            self.way[0] * self.to[0] + self.way[1] * self.to[1] + FOOT_REACH,
        );
        let length = ((q.x - p.x).powi(2) + (q.z - p.z).powi(2)).sqrt();
        length > FOOT_REACH
            && [p, q].iter().all(|v| {
                side(v, self.normal, self.constant).abs() < FOOT_REACH
                    && (low..=high).contains(&self.along(v))
            })
    }
}

/// The ring of a block's foot (places in metres), as the cut takes it.
struct Foot {
    ring: Vec<[f64; 2]>,
    sides: Vec<FootSide>,
}

impl Foot {
    /// The foot whose corners are `ring` (in either turn); `None` for a ring of less than three
    /// different places.
    fn of(ring: &[[f64; 2]]) -> Option<Self> {
        let mut at: Vec<[f64; 2]> = Vec::with_capacity(ring.len());
        for p in ring {
            if at
                .last()
                .is_none_or(|l| ((l[0] - p[0]).powi(2) + (l[1] - p[1]).powi(2)).sqrt() > 1.0e-9)
            {
                at.push(*p);
            }
        }
        while at.len() > 1
            && ((at[0][0] - at[at.len() - 1][0]).powi(2) + (at[0][1] - at[at.len() - 1][1]).powi(2))
                .sqrt()
                <= 1.0e-9
        {
            at.pop();
        }
        if at.len() < 3 {
            return None;
        }
        let turn: f64 = (0..at.len())
            .map(|k| {
                let (a, b) = (at[k], at[(k + 1) % at.len()]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        // Walked so that the outside is on the left of every side.
        if turn > 0.0 {
            at.reverse();
        }
        let sides = (0..at.len())
            .map(|k| {
                let (from, to) = (at[k], at[(k + 1) % at.len()]);
                let d = [to[0] - from[0], to[1] - from[1]];
                let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
                let way = [d[0] / length, d[1] / length];
                let normal = [-way[1], way[0]];
                FootSide {
                    from,
                    to,
                    way,
                    normal,
                    constant: normal[0] * from[0] + normal[1] * from[1],
                }
            })
            .collect();
        Some(Self { ring: at, sides })
    }

    /// Whether the place is inside the ring (crossings of a ray along +x).
    fn inside(&self, p: [f64; 2]) -> bool {
        let mut inside = false;
        for k in 0..self.ring.len() {
            let (a, b) = (self.ring[k], self.ring[(k + 1) % self.ring.len()]);
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if p[0] < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// The triangle cut along the sides of the foot (each side cuts within the strip between its
    /// ends, and a piece it runs along the edge of is cut at its ends), and the pieces that lie
    /// against a side given the wall bits: the one outside, the other under the block; the rest
    /// none. `None` when the foot neither cuts the triangle nor runs along its edges.
    fn cut(&self, tri: &Triangle) -> Option<Pieces> {
        let mut pieces: Vec<Vec<Vertex>> = whole(tri).into_iter().map(|p| p.0).collect();
        let mut changed = false;
        for s in &self.sides {
            let (start, end) = (
                s.way[0] * s.from[0] + s.way[1] * s.from[1],
                s.way[0] * s.to[0] + s.way[1] * s.to[1],
            );
            let mut next = Vec::with_capacity(pieces.len() + 4);
            for poly in pieces {
                let rest = clip(&poly, tri, s.way, start, true);
                let within = clip(&rest, tri, s.way, end, false);
                if area(&within) <= LEAST_AREA {
                    next.push(poly);
                    continue;
                }
                let (l, r) = (
                    clip(&within, tri, s.normal, s.constant, true),
                    clip(&within, tri, s.normal, s.constant, false),
                );
                let crossed = area(&l) > LEAST_AREA && area(&r) > LEAST_AREA;
                let along =
                    (0..within.len()).any(|k| s.holds(&within[k], &within[(k + 1) % within.len()]));
                if !crossed && !along {
                    next.push(poly);
                    continue;
                }
                changed = true;
                let before = clip(&poly, tri, s.way, start, false);
                let after = clip(&rest, tri, s.way, end, true);
                let parts = if crossed {
                    vec![before, after, l, r]
                } else {
                    vec![before, after, within]
                };
                next.extend(parts.into_iter().filter(|p| area(p) > LEAST_AREA));
            }
            pieces = next;
        }
        let pieces: Pieces = pieces
            .into_iter()
            .map(|poly| {
                let against = (0..poly.len()).any(|k| {
                    let (p, q) = (&poly[k], &poly[(k + 1) % poly.len()]);
                    self.sides.iter().any(|s| s.holds(p, q))
                });
                let bit = if !against {
                    Bit::None
                } else {
                    let n = poly.len() as f64;
                    let middle = [
                        poly.iter().map(|v| v.x).sum::<f64>() / n,
                        poly.iter().map(|v| v.z).sum::<f64>() / n,
                    ];
                    if self.inside(middle) {
                        Bit::Right
                    } else {
                        Bit::Left
                    }
                };
                (poly, bit)
            })
            .collect();
        (changed || pieces.iter().any(|p| p.1 != Bit::None)).then_some(pieces)
    }
}

/// Makes the foot of a thick wall a wall for the car at the block's own sides: the ground faces
/// `candidates` (numbers of faces of `image` that may be changed) that the foot's ring `ring`
/// (places in metres, the block's lower corners in order round it) crosses are cut along it, and
/// the pieces against the ring carry the wall bits, one outside the block and the other under it,
/// so that a car meets the wall where its faces stand, whichever side (or end) it comes from.
/// `made` gets the new faces and the faces replaced in `replaces`; the pieces' new points are
/// numbered from `first_point`. `named` holds the faces the markers of the course name.
pub fn cut_footprint(
    ring: &[[f64; 2]],
    candidates: &[u32],
    image: &CourseImage,
    named: &std::collections::HashSet<u32>,
    first_point: u32,
    made: &mut Made,
) -> Cut {
    let Some(foot) = Foot::of(ring) else {
        return Cut::default();
    };
    let mut places = places_of(made, first_point);
    replace_faces(
        candidates,
        image,
        named,
        first_point,
        made,
        &mut places,
        &[],
        &HashMap::new(),
        &|tri| foot.cut(tri),
    )
}

/// The new points of `made` by place, numbered from `first_point`: pieces that meet share a point.
pub(super) fn places_of(made: &Made, first_point: u32) -> HashMap<Point, u32> {
    made.points
        .iter()
        .enumerate()
        .map(|(k, p)| (*p, first_point + k as u32))
        .collect()
}

/// The faces `candidates` of `image` taken apart into their triangles, each cut as `cut_of` says
/// (the pieces it leaves, or none when it leaves the triangle whole) and made again from the pieces:
/// a face that is cut, or that is beside an edge of `along_edges`, goes into `made.replaces` and
/// its pieces into `made.faces` (each named in `made.cut_from`). A piece keeps its face's picture and light; `edges` are the
/// ground's edges a wall runs along, for the wall bits of the pieces beside them.
#[allow(clippy::too_many_arguments)] // the inputs of one operation; a record of them would only be passed on
fn replace_faces(
    candidates: &[u32],
    image: &CourseImage,
    named: &std::collections::HashSet<u32>,
    first_point: u32,
    made: &mut Made,
    places: &mut HashMap<Point, u32>,
    edges: &[EdgeSeg],
    along_edges: &HashMap<u32, u16>,
    cut_of: &dyn Fn(&Triangle) -> Option<Pieces>,
) -> Cut {
    let mut done = Cut::default();
    for &number in candidates {
        let Some(bytes) = image.faces.get(number as usize) else {
            continue;
        };
        let numbers: Vec<u32> = (0..4).map(|k| dword(bytes, 4 + 4 * k)).collect();
        let corners = image.corners(bytes);
        if corners.len() < 3 {
            continue;
        }
        let look = Look::of(bytes);
        let row = |at: usize| -> [u8; 4] { std::array::from_fn(|k| bytes[at + k]) };
        let (lights, fog, back_lights, back_fog) = (row(0x14), row(0x22), row(0x28), row(0x2C));
        let halves: Vec<[usize; 3]> = if corners.len() == 4 {
            vec![[0, 1, 2], [3, 2, 1]]
        } else {
            vec![[0, 1, 2]]
        };
        let cuts: Vec<Option<Pieces>> = halves
            .iter()
            .map(|h| {
                let tri: Triangle = std::array::from_fn(|j| {
                    let m = metres(corners[h[j]]);
                    [m[0], m[2]]
                });
                cut_of(&tri)
            })
            .collect();
        if cuts.iter().all(Option::is_none) {
            // Not crossed: a face beside an edge of the line is made again as it was with its bit.
            if let Some(&bits) = along_edges.get(&number) {
                let mut face = AddedFace::of(bytes);
                face.look.switches |= bits;
                made.cut_from.push((made.faces.len() as u32, number));
                made.faces.push(face);
                made.replaces.push(number);
                done.faces += 1;
                if named.contains(&number) {
                    done.named += 1;
                }
            }
            continue;
        }
        done.faces += 1;
        if named.contains(&number) {
            done.named += 1;
        }
        made.replaces.push(number);
        for (h, cut) in halves.iter().zip(cuts) {
            let half_look = look;
            let tri_points: Triangle = std::array::from_fn(|j| {
                let m = metres(corners[h[j]]);
                [m[0], m[2]]
            });
            let heights: [f64; 3] = std::array::from_fn(|j| metres(corners[h[j]])[1]);
            let mut push = |made: &mut Made, vs: [&Vertex; 3], bit: Bit| {
                let ids: Vec<Option<u32>> = vs
                    .iter()
                    .map(|v| {
                        // A corner of the triangle itself keeps its point.
                        (0..3).find(|&j| v.b[j] == 1.0).map(|j| numbers[h[j]])
                    })
                    .collect();
                let mut point = |made: &mut Made, v: &Vertex, id: Option<u32>| -> u32 {
                    id.unwrap_or_else(|| {
                        let y: f64 = (0..3).map(|j| v.b[j] * heights[j]).sum();
                        let p = [fixed(v.x), fixed(y), fixed(v.z)];
                        *places.entry(p).or_insert_with(|| {
                            made.points.push(p);
                            first_point + made.points.len() as u32 - 1
                        })
                    })
                };
                let n: [u32; 3] = std::array::from_fn(|j| point(made, vs[j], ids[j]));
                if n[0] == n[1] || n[1] == n[2] || n[0] == n[2] {
                    return;
                }
                let place = |j: usize| -> [i128; 2] {
                    let v = vs[j];
                    [i128::from(fixed(v.x)), i128::from(fixed(v.z))]
                };
                let (a, b, c) = (place(0), place(1), place(2));
                if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) == 0 {
                    return;
                }
                // A picture that is laid by the face's corners (most are; a ground picture mapped
                // from the world's x and z needs nothing) is laid with the order that runs it the
                // way it ran on the face: the order whose corners take the picture places the
                // face's picture has at the piece's corners, as nearly as the eight allow.
                let order = {
                    let own = usize::from(half_look.kind & 7);
                    let wanted: Vec<[f64; 2]> = vs
                        .iter()
                        .map(|v| {
                            let mut at = [0.0; 2];
                            for j in 0..3 {
                                let c = picture_place(PICTURE_CORNER[own * 4 + h[j]]);
                                at[0] += v.b[j] * c[0];
                                at[1] += v.b[j] * c[1];
                            }
                            at
                        })
                        .collect();
                    let error = |o: usize| -> f64 {
                        (0..3)
                            .map(|k| {
                                let c = picture_place(PICTURE_CORNER[o * 4 + k]);
                                (c[0] - wanted[k][0]).powi(2) + (c[1] - wanted[k][1]).powi(2)
                            })
                            .sum()
                    };
                    (0..8).fold(own, |best, o| {
                        if error(o) + 1.0e-9 < error(best) {
                            o
                        } else {
                            best
                        }
                    })
                };
                let switches = ((half_look.switches & !(WALL_A | WALL_B))
                    | match bit {
                        Bit::None => half_look.switches & (WALL_A | WALL_B),
                        Bit::Left => WALL_A,
                        Bit::Right => WALL_B,
                    })
                    | edge_bits(edges, number, vs);
                let mut face = AddedFace::new(
                    Look {
                        kind: (half_look.kind & !7) | order as u8,
                        switches,
                        ..half_look
                    },
                    [n[0], n[1], n[2], n[2]],
                    None,
                );
                let at = |row: [u8; 4], v: &Vertex| mixed(row, *h, v.b);
                let rows = |row: [u8; 4]| -> [u8; 4] {
                    let c = [at(row, vs[0]), at(row, vs[1]), at(row, vs[2])];
                    [c[0], c[1], c[2], c[2]]
                };
                face.lights = rows(lights);
                face.back_lights = rows(back_lights);
                face.back_fog = rows(back_fog);
                let mut f = rows(fog);
                f[3] = (f[3] & !WAY_BITS) | (fog[3] & WAY_BITS);
                face.fog = f;
                made.cut_from.push((made.faces.len() as u32, number));
                made.faces.push(face);
            };
            match cut {
                None => {
                    let vs: Vec<Vertex> = (0..3)
                        .map(|k| {
                            vertex(
                                &tri_points,
                                std::array::from_fn(|j| f64::from(u8::from(j == k))),
                            )
                        })
                        .collect();
                    push(made, [&vs[0], &vs[1], &vs[2]], Bit::None);
                }
                Some(pieces) => {
                    for (poly, bit) in pieces {
                        for k in 1..poly.len().saturating_sub(1) {
                            push(made, [&poly[0], &poly[k], &poly[k + 1]], bit);
                        }
                    }
                }
            }
        }
    }
    made.replaces.sort_unstable();
    done
}

/// A cell of a stream's channel: a convex quadrilateral on the plan, in metres. The ground inside
/// it is taken away.
pub type Cell = [[f64; 2]; 4];

/// The sides of `cell` as `(normal, constant)` of the lines `n . p = c`, each normal pointing into
/// the cell. A side with no length has none.
fn inward_sides(cell: &Cell) -> Vec<([f64; 2], f64)> {
    let turn: f64 = (0..4)
        .map(|k| {
            let (a, b) = (cell[k], cell[(k + 1) % 4]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if turn < 0.0 { -1.0 } else { 1.0 };
    (0..4)
        .filter_map(|k| {
            let (a, b) = (cell[k], cell[(k + 1) % 4]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
            (length > 1.0e-9).then(|| {
                let n = [-d[1] * sign / length, d[0] * sign / length];
                (n, n[0] * a[0] + n[1] * a[1])
            })
        })
        .collect()
}

/// The pieces of the triangle `tri` that lie outside every cell, from the cells' sides (`None`
/// when no cell takes any of it).
fn outside_cells(
    cells: &[Vec<([f64; 2], f64)>],
    boxes: &[[f64; 4]],
    tri: &Triangle,
) -> Option<Pieces> {
    let xs = [tri[0][0], tri[1][0], tri[2][0]];
    let zs = [tri[0][1], tri[1][1], tri[2][1]];
    let low = [
        xs.iter().copied().fold(f64::MAX, f64::min),
        zs.iter().copied().fold(f64::MAX, f64::min),
    ];
    let high = [
        xs.iter().copied().fold(f64::MIN, f64::max),
        zs.iter().copied().fold(f64::MIN, f64::max),
    ];
    let mut pieces = whole(tri);
    let mut crossed = false;
    for (sides, b) in cells.iter().zip(boxes) {
        if b[0] > high[0] || b[2] < low[0] || b[1] > high[1] || b[3] < low[1] {
            continue;
        }
        let mut next: Pieces = Vec::with_capacity(pieces.len() + 2);
        for (poly, carried) in pieces {
            let mut inside = poly.clone();
            for &(n, c) in sides {
                inside = clip(&inside, tri, n, c, true);
            }
            if area(&inside) <= LEAST_AREA {
                next.push((poly, carried));
                continue;
            }
            crossed = true;
            let mut rest = poly;
            for &(n, c) in sides {
                let outside = clip(&rest, tri, n, c, false);
                if area(&outside) > LEAST_AREA {
                    next.push((outside, carried));
                }
                rest = clip(&rest, tri, n, c, true);
            }
        }
        pieces = next;
    }
    crossed.then_some(pieces)
}

/// Takes away the ground `cells` cover: each face of `candidates` that a cell reaches is taken apart
/// into its triangles, and what lies outside every cell is made again as pieces that keep the face's
/// picture and light (`made.replaces`, `made.faces`); what lies inside is left to what the caller
/// lays there. The pieces' new points are numbered from `first_point` and shared with `places`.
pub fn cut_out(
    cells: &[Cell],
    candidates: &[u32],
    image: &CourseImage,
    named: &std::collections::HashSet<u32>,
    first_point: u32,
    made: &mut Made,
    places: &mut HashMap<Point, u32>,
) -> Cut {
    let sides: Vec<Vec<([f64; 2], f64)>> = cells.iter().map(inward_sides).collect();
    let boxes: Vec<[f64; 4]> = cells
        .iter()
        .map(|c| {
            let low = |i: usize| c.iter().map(|p| p[i]).fold(f64::MAX, f64::min);
            let high = |i: usize| c.iter().map(|p| p[i]).fold(f64::MIN, f64::max);
            [low(0), low(1), high(0), high(1)]
        })
        .collect();
    replace_faces(
        candidates,
        image,
        named,
        first_point,
        made,
        places,
        &[],
        &HashMap::new(),
        &|tri| outside_cells(&sides, &boxes, tri),
    )
}

#[cfg(test)]
mod tests {
    use super::super::image::{FACE, HEADER, UNIT, set_dword};
    use super::*;

    /// A flat course of `nx` by `nz` quads of 10 metres from the origin, with the corners shared.
    fn grid(nx: u32, nz: u32) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        for j in 0..=nz {
            for i in 0..=nx {
                image
                    .points
                    .push([i as i32 * 10 * UNIT, 50 * UNIT, j as i32 * 10 * UNIT]);
            }
        }
        let at = |i: u32, j: u32| j * (nx + 1) + i;
        for j in 0..nz {
            for i in 0..nx {
                let mut quad = [0u8; FACE];
                quad[1] = 3;
                for (k, p) in [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)]
                    .into_iter()
                    .enumerate()
                {
                    set_dword(&mut quad, 4 + 4 * k, p);
                }
                image.faces.push(quad);
            }
        }
        image
    }

    fn run(image: &CourseImage, path: &[[f64; 2]]) -> (Made, Cut) {
        let candidates: Vec<u32> = (0..image.faces.len() as u32).collect();
        let mut made = Made::default();
        let cut = cut_ground(
            path,
            None,
            &candidates,
            image,
            &std::collections::HashSet::new(),
            image.points.len() as u32,
            &mut made,
        );
        (made, cut)
    }

    #[test]
    fn a_line_made_to_follow_the_edges_cuts_nothing_from_clicks_off_the_corners() {
        use super::super::lines_follow::CornerGraph;
        let image = grid(3, 3);
        let graph = CornerGraph::new(&image, &|_| true);
        // Two clicks 1.5 m and 2 m off the corners, too far for the plain snap's 0.3 m.
        let followed = graph.follow(&[[11.5, 0.8], [8.0, 29.0]], 3.0);
        let candidates: Vec<u32> = (0..image.faces.len() as u32).collect();
        let mut made = Made::default();
        let path: Vec<[f64; 2]> = followed.places.iter().map(|p| p.1).collect();
        let cut = cut_ground(
            &path,
            Some(Route {
                places: &followed.places,
                free: &[],
            }),
            &candidates,
            &image,
            &std::collections::HashSet::new(),
            image.points.len() as u32,
            &mut made,
        );
        assert_eq!(cut.faces, 6);
        assert!(made.points.is_empty(), "{:?}", made.points);
        assert!(made.faces.iter().all(|f| f.corners() == 4));
    }

    #[test]
    fn a_line_along_edges_changes_only_the_bits_of_the_faces_beside_it() {
        let image = grid(3, 3);
        let (made, cut) = run(&image, &[[10.0, 0.0], [10.0, 30.0]]);
        assert_eq!(cut.faces, 6);
        assert_eq!(made.replaces, vec![0, 1, 3, 4, 6, 7]);
        assert!(made.points.is_empty(), "no point is made");
        for (face, n) in made.faces.iter().zip(&made.replaces) {
            let old = AddedFace::of(&image.faces[*n as usize]);
            assert_eq!(face.points, old.points);
            let bit = if n % 3 == 0 { WALL_A } else { WALL_B };
            assert_eq!(face.look.switches, bit);
            assert_eq!(face.look.texture, old.look.texture);
            assert_eq!(face.lights, old.lights);
        }
    }

    #[test]
    fn a_straight_line_across_a_face_cuts_it_in_few_pieces() {
        let image = grid(3, 3);
        // Along z 5, from x 1 to x 29: sampled every 2 metres, as the editor does.
        let path: Vec<[f64; 2]> = (0..=14).map(|k| [1.0 + 2.0 * f64::from(k), 5.0]).collect();
        let (made, cut) = run(&image, &path);
        assert_eq!(cut.faces, 3);
        // A quad is two triangles; the line splits each into two or three parts, and its two ends cut the
        // faces they are in once more (the old way cut a slab for every two metres of the line).
        assert!(made.faces.len() <= 26, "{} pieces", made.faces.len());
        let bits = |b: u16| {
            made.faces
                .iter()
                .filter(|f| f.look.switches & (WALL_A | WALL_B) == b)
                .count()
        };
        assert!(bits(WALL_A) > 0 && bits(WALL_B) > 0);
    }

    /// The pairs of `made`'s faces that share an edge and carry the two wall bits between them (a
    /// wall for the car): the edge's ends, in metres on the plan.
    fn walls_met(image: &CourseImage, made: &Made) -> Vec<[[f64; 2]; 2]> {
        let at = |n: u32| -> [f64; 2] {
            let p = image
                .points
                .get(n as usize)
                .copied()
                .unwrap_or_else(|| made.points[n as usize - image.points.len()]);
            [
                f64::from(p[0]) / f64::from(UNIT),
                f64::from(p[2]) / f64::from(UNIT),
            ]
        };
        let edges = |f: &AddedFace| -> Vec<(u32, u32)> {
            let mut c: Vec<u32> = f.points.to_vec();
            c.dedup();
            if c.len() == 4 {
                // A quad's corners run (0, 1, 3, 2) round it.
                c = vec![c[0], c[1], c[3], c[2]];
            }
            (0..c.len())
                .map(|k| {
                    let (a, b) = (c[k], c[(k + 1) % c.len()]);
                    (a.min(b), a.max(b))
                })
                .collect()
        };
        let mut met = Vec::new();
        for (i, f) in made.faces.iter().enumerate() {
            for g in &made.faces[i + 1..] {
                if (f.look.switches | g.look.switches) & (WALL_A | WALL_B) != WALL_A | WALL_B {
                    continue;
                }
                for e in edges(f) {
                    if edges(g).contains(&e) {
                        met.push([at(e.0), at(e.1)]);
                    }
                }
            }
        }
        met
    }

    #[test]
    fn a_block_is_met_at_its_sides_and_ends_not_along_its_middle() {
        let image = grid(3, 3);
        // A block 2 m thick along z 15, from x 5 to x 25: its foot's ring.
        let ring = [[5.0, 16.0], [25.0, 16.0], [25.0, 14.0], [5.0, 14.0]];
        let candidates: Vec<u32> = (0..image.faces.len() as u32).collect();
        let mut made = Made::default();
        let cut = cut_footprint(
            &ring,
            &candidates,
            &image,
            &std::collections::HashSet::new(),
            image.points.len() as u32,
            &mut made,
        );
        assert_eq!(cut.faces, 3, "the three quads the block stands on");
        let met = walls_met(&image, &made);
        assert!(!met.is_empty());
        let on_ring = |p: [f64; 2]| {
            let near = |a: f64, b: f64| (a - b).abs() < 1.0e-3;
            ((near(p[1], 14.0) || near(p[1], 16.0))
                && (5.0 - 1.0e-3..=25.0 + 1.0e-3).contains(&p[0]))
                || ((near(p[0], 5.0) || near(p[0], 25.0))
                    && (14.0 - 1.0e-3..=16.0 + 1.0e-3).contains(&p[1]))
        };
        for [a, b] in &met {
            assert!(on_ring(*a) && on_ring(*b), "a wall met at {a:?} .. {b:?}");
        }
        // Both long sides and both ends are walls, all along.
        let length = |pick: &dyn Fn([f64; 2], [f64; 2]) -> bool| -> f64 {
            met.iter()
                .filter(|[a, b]| pick(*a, *b))
                .map(|[a, b]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt())
                .sum()
        };
        let near = |a: f64, b: f64| (a - b).abs() < 1.0e-3;
        assert!((length(&|a, b| near(a[1], 16.0) && near(b[1], 16.0)) - 20.0).abs() < 1.0e-3);
        assert!((length(&|a, b| near(a[1], 14.0) && near(b[1], 14.0)) - 20.0).abs() < 1.0e-3);
        assert!((length(&|a, b| near(a[0], 5.0) && near(b[0], 5.0)) - 2.0).abs() < 1.0e-3);
        assert!((length(&|a, b| near(a[0], 25.0) && near(b[0], 25.0)) - 2.0).abs() < 1.0e-3);
        // A ring given the other way round is the same foot.
        let mut again = Made::default();
        let mut turned = ring;
        turned.reverse();
        cut_footprint(
            &turned,
            &candidates,
            &image,
            &std::collections::HashSet::new(),
            image.points.len() as u32,
            &mut again,
        );
        assert_eq!(walls_met(&image, &again).len(), met.len());
    }
}
