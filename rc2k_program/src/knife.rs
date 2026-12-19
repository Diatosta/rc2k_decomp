//! The geometry of the stage editor's knife: faces cut in two along a plane (the line the player
//! draws over the view, seen from the camera), so that the editor's own cut and a mode's entry that
//! makes it ([`HostEditIn::Cut`](crate::editor::calls::HostEditIn::Cut)) cut the same faces the
//! same way.
//!
//! A face the plane crosses is cut along it, edge to edge, into the simplest pieces: a quad cut
//! from one edge to another is two quads, a corner cut off a triangle and the rest. That is done
//! where it keeps the face's look ([`Face::simplest`], [`evenly_laid`]: the face is flat and its
//! pictures lie on it as on one triangle, within [`FLAT`] and [`EVEN_PICTURE`]). Otherwise, or when
//! the exact look is asked for, each of the two triangles the game draws the face as is cut on its
//! own (every piece lies within one of them, or is two of them drawn as they were, so what the game
//! mixes across each triangle looks as it did). The pieces are faces of three or four corners. A
//! corner within [`ON_PLANE`] of the plane is taken as on it, so that no sliver is left beside a
//! corner. The new corners lie on the face's edges; each piece's corner is either a corner of the
//! face or a place on one of its edges, so that what a face keeps per corner (its light, the
//! opacity of the picture over it, where its picture lies) is mixed along the edge for the new ones
//! ([`mixed`], [`mixed_picture`]).
//!
//! A face beside a cut face, sharing the edge the cut crosses (its corners at the same places,
//! welded or not), gets the new corner on that edge too and is laid again as pieces: no crack
//! opens along the edge. Places are in course units (x, y up, z; 65 536 to a metre).
//!
//! ```
//! use rc2k_program::knife::{Face, Plane, plan};
//!
//! let m = 65_536;
//! // A square 4 m across, cut across x at 1 m.
//! let square = Face {
//!     number: 0,
//!     corners: vec![[0, 0, 0], [4 * m, 0, 0], [0, 0, 4 * m], [4 * m, 0, 4 * m]],
//!     simplest: true,
//! };
//! let plane = Plane { at: [f64::from(m), 0.0, 0.0], across: [1.0, 0.0, 0.0] };
//! let cut = plan(&[square.clone()], &[], plane).expect("cut");
//! // New corners on the two edges crossed; two quads.
//! assert_eq!(cut.points.len(), 2);
//! assert_eq!(cut.faces[0].pieces.len(), 2);
//! // With its exact look kept: a new corner on the diagonal too, each triangle in two.
//! let exact = Face { simplest: false, ..square };
//! let cut = plan(&[exact], &[], plane).expect("cut");
//! assert_eq!(cut.points.len(), 3);
//! assert_eq!(cut.faces[0].pieces.len(), 4);
//! ```

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// A place on the course: x, y (up) and z in course units.
pub type Point = [i32; 3];

/// Where each of a face's four corners lies on a picture, (u, v) in 2^-24 of a page.
pub type PictureCorners = [[u32; 2]; 4];

/// How near the plane, in course units, a corner is taken as on it: two centimetres.
pub const ON_PLANE: f64 = 65536.0 / 50.0;

/// How near, in course units, two corners must stand to be one place (a face beside a cut face
/// shares its edge when both ends stand at the edge's ends): a millimetre.
pub const SAME_PLACE: i64 = 65536 / 1000;

/// The most faces one cut may make pieces of (the faces cut and those beside them).
pub const MOST_FACES: usize = 4096;

/// How far, in course units, a quad's fourth corner may stand off the plane of its other three for
/// it to be taken as flat (cut into the simplest pieces, its surface stays where it was within
/// this): three centimetres.
pub const FLAT: f64 = 65536.0 * 0.03;

/// How far, in the unit of the faces' picture corners (2^-24 of a page), the picture at a quad's
/// fourth corner may stand from where its first triangle's laying puts it for the picture to be
/// taken as lying evenly on it (cut into the simplest pieces, the picture moves within about
/// this): a sixteenth of a page, sixteen pixels of a 256-pixel picture.
pub const EVEN_PICTURE: f64 = (1u32 << 24) as f64 / 16.0;

/// The knife's plane: the places `p` with `across · (p - at) = 0`, in course units (`across` is
/// square to the plane, of any length but none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    /// A place on the plane.
    pub at: [f64; 3],
    /// A direction square to the plane.
    pub across: [f64; 3],
}

impl Plane {
    /// How far `p` is from the plane, times the length of `across` (its sign says the side).
    fn side_of(&self, p: Point) -> f64 {
        dot(sub(as_f64(p), self.at), self.across)
    }
}

/// A face to cut, or one beside the faces cut: its number (the caller's) and its corners' places
/// in its own order (corner 0 and 1 along one side, 2 and 3 along the other; a triangle has three).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    /// The face's number.
    pub number: u32,
    /// Its corners' places.
    pub corners: Vec<Point>,
    /// Whether, cut, it is laid again as the simplest pieces (its outline cut edge to edge: a quad
    /// cut across is two quads), else as its two triangles each cut on its own (its exact look
    /// kept). The caller asks for the simplest only where [`evenly_laid`] says the look stays; a
    /// face whose outline the plane crosses more than twice is cut as its triangles all the same.
    /// Unused for a face beside the faces cut, which only gets the new corner on its edge.
    pub simplest: bool,
}

/// A corner of a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PieceCorner {
    /// The face's own corner (0 to 3, in the face's order).
    Own(usize),
    /// A new corner on the edge from the face's corner `from` to its corner `to`, the share `at`
    /// of the way (0 to 1, exclusive); `point` is its place in [`Plan::points`].
    Edge {
        /// The edge's first corner.
        from: usize,
        /// The edge's other corner.
        to: usize,
        /// How far along, from `from`.
        at: f64,
        /// The new place's number in [`Plan::points`].
        point: usize,
    },
}

/// A piece of a face: three or four corners, in the order of a face's corners (a four-cornered
/// piece is laid as the face's corners are: 0 and 1 along one side, 2 and 3 along the other), and
/// facing the way the face does.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its corners.
    pub corners: Vec<PieceCorner>,
}

/// A face laid again as pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceCut {
    /// The face's number.
    pub face: u32,
    /// Whether the plane cut it (else it lies beside a face cut and only got a new corner on the
    /// edge they share).
    pub cut: bool,
    /// Its pieces.
    pub pieces: Vec<Piece>,
}

/// What a cut makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The new corners' places.
    pub points: Vec<Point>,
    /// The faces laid again, the faces cut first in the order given, then those beside them.
    pub faces: Vec<FaceCut>,
}

fn as_f64(p: Point) -> [f64; 3] {
    [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn round(v: f64) -> f64 {
    // `f64::round` is not in `core`: half away from zero.
    let t = v as i64 as f64;
    let rest = v - t;
    if rest >= 0.5 {
        t + 1.0
    } else if rest <= -0.5 {
        t - 1.0
    } else {
        t
    }
}

fn same_place(a: Point, b: Point) -> bool {
    (0..3).all(|k| (i64::from(a[k]) - i64::from(b[k])).abs() <= SAME_PLACE)
}

/// An edge crossed by the plane, and the new corner on it.
struct Crossing {
    ends: [Point; 2],
    place: Point,
    point: usize,
}

impl Crossing {
    /// The share along the edge from `from` to `to` the crossing lies at.
    fn share(&self, from: Point, to: Point) -> f64 {
        let d = sub(as_f64(to), as_f64(from));
        let length = dot(d, d);
        if length <= 0.0 {
            return 0.5;
        }
        let at = dot(sub(as_f64(self.place), as_f64(from)), d) / length;
        at.clamp(1e-9, 1.0 - 1e-9)
    }

    fn is_edge(&self, a: Point, b: Point) -> bool {
        (same_place(self.ends[0], a) && same_place(self.ends[1], b))
            || (same_place(self.ends[0], b) && same_place(self.ends[1], a))
    }
}

/// A corner of a polygon being cut into pieces: the piece corner, its place, and the face's edges
/// (by their first corner's place round the outline) it lies on.
#[derive(Clone, Copy, Debug)]
struct Vertex {
    corner: PieceCorner,
    place: [f64; 3],
    /// The outline edges it lies on: a corner of the face on two, a new corner on one.
    edges: [Option<usize>; 2],
}

impl Vertex {
    fn shares_edge(&self, other: &Vertex) -> bool {
        self.edges
            .iter()
            .flatten()
            .any(|e| other.edges.iter().flatten().any(|f| f == e))
    }
}

/// Whether the plane takes `p` as on it.
fn on_plane(plane: &Plane, p: Point) -> bool {
    let d = plane.side_of(p);
    d * d <= ON_PLANE * ON_PLANE * dot(plane.across, plane.across)
}

/// Which side of the plane each corner is on: -1, 0 (on it) or 1.
fn sides(plane: &Plane, corners: &[Point]) -> Vec<i8> {
    corners
        .iter()
        .map(|&p| {
            if on_plane(plane, p) {
                0
            } else if plane.side_of(p) > 0.0 {
                1
            } else {
                -1
            }
        })
        .collect()
}

/// The triangles a face is drawn as, by its corners: 0, 1, 2 and 3, 2, 1 (one for a triangle).
fn triangles(count: usize) -> &'static [[usize; 3]] {
    if count == 4 {
        &[[0, 1, 2], [3, 2, 1]]
    } else {
        &[[0, 1, 2]]
    }
}

/// A face's outline, by its corners, turning the way its triangles do: 0, 1, 3, 2 (0, 1, 2 for a
/// triangle).
fn outline(count: usize) -> &'static [usize] {
    if count == 4 {
        &[0, 1, 3, 2]
    } else {
        &[0, 1, 2]
    }
}

/// A polygon of a piece and the side of the cut it is on (0 for a face beside, which is not cut),
/// with the triangle of the face it came from (its outline cut whole: none).
struct Part {
    ring: Vec<Vertex>,
    side: i8,
    triangle: Option<usize>,
}

/// Whether two corners of pieces are the same corner.
fn same(a: &PieceCorner, b: &PieceCorner) -> bool {
    match (a, b) {
        (PieceCorner::Own(x), PieceCorner::Own(y)) => x == y,
        (PieceCorner::Edge { point: x, .. }, PieceCorner::Edge { point: y, .. }) => x == y,
        _ => false,
    }
}

/// The cut's own state, as each polygon of a face is given it.
struct Cutting<'a> {
    plane: &'a Plane,
    crossings: &'a mut Vec<Crossing>,
    points: &'a mut Vec<Point>,
}

/// A polygon of a face (`around`: its corners, in the order round it; one of the face's triangles
/// or its whole outline) with a new corner on each of its edges that a crossing lies on: made where
/// the plane passes from one side to the other (`make`, a face cut, with its corners' sides), else
/// one already made on an edge at the same places (a face beside). Each corner with its side (a new
/// corner is on the plane).
fn ring_of(
    face: &Face,
    around: &[usize],
    side: &[i8],
    make: bool,
    cutting: &mut Cutting,
) -> Vec<(Vertex, i8)> {
    let n = around.len();
    let mut ring = Vec::with_capacity(n + 2);
    for e in 0..n {
        let (k, next) = (around[e], around[(e + 1) % n]);
        ring.push((
            Vertex {
                corner: PieceCorner::Own(k),
                place: as_f64(face.corners[k]),
                edges: [Some((e + n - 1) % n), Some(e)],
            },
            side[k],
        ));
        let (a, b) = (face.corners[k], face.corners[next]);
        let found = if make && side[k] * side[next] < 0 {
            Some(crossing_point(cutting, a, b))
        } else if make {
            None
        } else {
            cutting.crossings.iter().position(|c| c.is_edge(a, b))
        };
        if let Some(c) = found {
            let c = &cutting.crossings[c];
            ring.push((
                Vertex {
                    corner: PieceCorner::Edge {
                        from: k,
                        to: next,
                        at: c.share(a, b),
                        point: c.point,
                    },
                    place: as_f64(c.place),
                    edges: [Some(e), None],
                },
                0,
            ));
        }
    }
    ring
}

/// A polygon of a face cut (`ring`, from [`ring_of`]) as the pieces on each side of the plane:
/// itself whole when the plane does not cross it. `None`: the plane crosses it more than once.
fn halves(ring: &[(Vertex, i8)], triangle: Option<usize>) -> Option<Vec<Part>> {
    let sides_here: Vec<i8> = ring.iter().map(|v| v.1).collect();
    let ring_only: Vec<Vertex> = ring.iter().map(|v| v.0).collect();
    if !(sides_here.contains(&1) && sides_here.contains(&-1)) {
        // Not crossed: whole, on its side.
        let whole = sides_here.iter().copied().find(|&s| s != 0).unwrap_or(0);
        return Some(vec![Part {
            ring: ring_only,
            side: whole,
            triangle,
        }]);
    }
    let on: Vec<usize> = (0..ring.len()).filter(|&i| ring[i].1 == 0).collect();
    let [i, j] = on[..] else {
        return None;
    };
    let first: Vec<Vertex> = ring_only[i..=j].to_vec();
    let second: Vec<Vertex> = ring_only[j..]
        .iter()
        .chain(&ring_only[..=i])
        .copied()
        .collect();
    let mut parts = Vec::new();
    for half in [first, second] {
        let half_side = half
            .iter()
            .filter_map(|v| ring.iter().find(|r| same(&r.0.corner, &v.corner)))
            .map(|r| r.1)
            .find(|&s| s != 0)
            .unwrap_or(0);
        for piece in split(half) {
            parts.push(Part {
                ring: piece,
                side: half_side,
                triangle,
            });
        }
    }
    Some(parts)
}

/// The parts made one: two triangles of the same side, of the face's two triangles, that share an
/// edge (not one on the cut) are one four-cornered piece drawn as exactly those two triangles.
fn joined(parts: Vec<Part>) -> Vec<Vec<Vertex>> {
    let mut parts: Vec<Option<Part>> = parts.into_iter().map(Some).collect();
    let mut out = Vec::new();
    for i in 0..parts.len() {
        let Some(first) = parts[i].take() else {
            continue;
        };
        if first.ring.len() != 3 || first.triangle.is_none() {
            out.push(first.ring);
            continue;
        }
        let mut merged = None;
        for slot in parts.iter_mut().skip(i + 1) {
            let Some(second) = slot.as_ref() else {
                continue;
            };
            if second.ring.len() != 3
                || second.triangle.is_none()
                || second.triangle == first.triangle
                || second.side != first.side
            {
                continue;
            }
            // `first` turned so that its last two corners are the edge they share, which `second`
            // runs the other way (a quad drawn as corners 0, 1, 2 and 3, 2, 1).
            let quad = (0..3).find_map(|r| {
                let t = |k: usize| first.ring[(r + k) % 3];
                let (x0, x1, x2) = (t(0), t(1), t(2));
                let at = |v: &Vertex| second.ring.iter().position(|w| same(&w.corner, &v.corner));
                let (i2, i1) = (at(&x2)?, at(&x1)?);
                ((i2 + 1) % 3 == i1).then(|| {
                    let x3 = second.ring[(i1 + 1) % 3];
                    vec![x0, x1, x3, x2]
                })
            });
            if let Some(quad) = quad {
                *slot = None;
                merged = Some(quad);
                break;
            }
        }
        out.push(merged.unwrap_or(first.ring));
    }
    out
}

/// Whether a face of these corners shows its pictures (`layings`, its own and the one over it) as
/// it does when cut into the simplest pieces: a triangle always; a quad when it is flat (its fourth
/// corner within [`FLAT`] of the plane of its first three) and each picture laid by corners lies on
/// it as on one triangle (the fourth corner's picture place within [`EVEN_PICTURE`] of where the
/// first triangle's laying puts it). A picture laid from the world lies evenly on any flat face.
pub fn evenly_laid(corners: &[Point], layings: &[Laying]) -> bool {
    match corners.len() {
        3 => return true,
        4 => {}
        _ => return false,
    }
    let p: Vec<[f64; 3]> = corners.iter().map(|&c| as_f64(c)).collect();
    let (e1, e2, d) = (sub(p[1], p[0]), sub(p[2], p[0]), sub(p[3], p[0]));
    let normal = cross(e1, e2);
    let size = dot(normal, normal);
    if size <= 0.0 {
        return false;
    }
    let off = dot(d, normal);
    if off * off > FLAT * FLAT * size {
        return false;
    }
    // The outline 0, 1, 3, 2 must turn the same way at every corner (convex): in a concave quad
    // the simplest cut can lay pieces over each other or turn one over.
    let outline = [p[0], p[1], p[3], p[2]];
    let turns_one_way = (0..4).all(|k| {
        let (a, b, c) = (outline[k], outline[(k + 1) % 4], outline[(k + 2) % 4]);
        dot(cross(sub(b, a), sub(c, b)), normal) > 0.0
    });
    if !turns_one_way {
        return false;
    }
    // The fourth corner as the first plus a share `a` of edge 0-1 and `b` of edge 0-2.
    let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
    let (r1, r2) = (dot(d, e1), dot(d, e2));
    let det = g11 * g22 - g12 * g12;
    if det <= 0.0 {
        return false;
    }
    let a = (r1 * g22 - r2 * g12) / det;
    let b = (r2 * g11 - r1 * g12) / det;
    layings.iter().all(|laying| match laying {
        Laying::Corners(c) => (0..2).all(|axis| {
            let v = |k: usize| f64::from(c[k][axis]);
            let there = v(0) + (v(1) - v(0)) * a + (v(2) - v(0)) * b;
            (there - v(3)).abs() <= EVEN_PICTURE
        }),
        Laying::None | Laying::World { .. } => true,
    })
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The faces `cut` the plane crosses cut along it, and the faces of `beside` that share an edge the
/// cut crosses laid again with the new corner on it. A face of `cut` the plane does not cross
/// (it lies on one side, or touches the plane at a corner or along an edge) is left. A face is cut
/// into the simplest pieces where it asks for them ([`Face::simplest`]): its outline cut whole.
/// Otherwise each of its two triangles is cut on its own (the new corners on its edges, its
/// diagonal too), so that every piece lies within one of the face's triangles, or is two such
/// triangles drawn as they were: the light, the opacity and the picture, mixed linearly across each
/// triangle as the game draws them, look as they did. Refused: a face of other than three or four
/// corners, a triangle the plane crosses more than once, a plane with no direction, more than
/// [`MOST_FACES`] faces laid again.
pub fn plan(cut: &[Face], beside: &[Face], plane: Plane) -> Result<Plan, String> {
    if dot(plane.across, plane.across) <= 0.0 {
        return Err("the knife's line has no direction".into());
    }
    let mut out = Plan::default();
    let mut crossings: Vec<Crossing> = Vec::new();
    let mut cutting = Cutting {
        plane: &plane,
        crossings: &mut crossings,
        points: &mut out.points,
    };
    let mut faces = Vec::new();
    let mut is_cut: Vec<u32> = Vec::new();
    for face in cut {
        let n = face.corners.len();
        if !(3..=4).contains(&n) {
            return Err(format!(
                "face {} has {n} corners: only faces of three or four are cut",
                face.number
            ));
        }
        let side = sides(&plane, &face.corners);
        if !(side.contains(&1) && side.contains(&-1)) {
            continue;
        }
        // The outline cut whole where the face asks for it and the plane crosses it twice at most
        // (the crossings it makes are on the face's outline, which the triangles' cut makes too).
        let whole = face
            .simplest
            .then(|| halves(&ring_of(face, outline(n), &side, true, &mut cutting), None))
            .flatten();
        let parts = match whole {
            Some(parts) => parts,
            None => {
                let mut parts = Vec::new();
                for (t, &tri) in triangles(n).iter().enumerate() {
                    let ring = ring_of(face, &tri, &side, true, &mut cutting);
                    parts.extend(halves(&ring, Some(t)).ok_or_else(|| {
                        format!("face {} is crossed by the line more than once", face.number)
                    })?);
                }
                parts
            }
        };
        is_cut.push(face.number);
        faces.push(FaceCut {
            face: face.number,
            cut: true,
            pieces: joined(parts).iter().map(|p| laid(p)).collect(),
        });
    }
    // The faces beside: a new corner on each edge they share with a crossing.
    for face in beside {
        if is_cut.contains(&face.number) {
            continue;
        }
        let n = face.corners.len();
        if !(3..=4).contains(&n) {
            continue;
        }
        let none = vec![0i8; n];
        let mut parts = Vec::new();
        let mut added = false;
        for (t, &tri) in triangles(n).iter().enumerate() {
            let ring: Vec<Vertex> = ring_of(face, &tri, &none, false, &mut cutting)
                .into_iter()
                .map(|v| v.0)
                .collect();
            added |= ring.len() > 3;
            for piece in split(ring) {
                parts.push(Part {
                    ring: piece,
                    side: 0,
                    triangle: Some(t),
                });
            }
        }
        if added {
            faces.push(FaceCut {
                face: face.number,
                cut: false,
                pieces: joined(parts).iter().map(|p| laid(p)).collect(),
            });
        }
    }
    out.faces = faces;
    if out.faces.len() > MOST_FACES {
        return Err(format!(
            "the cut lays {} faces again, {MOST_FACES} at most",
            out.faces.len()
        ));
    }
    Ok(out)
}

/// The crossing of the edge `a`-`b` (made the first time an edge at those places is crossed: the
/// faces sharing it share the new corner, worked out from the edge's ends in one order whichever
/// face asks). Returns its place in `crossings`.
fn crossing_point(cutting: &mut Cutting, a: Point, b: Point) -> usize {
    let Cutting {
        plane,
        crossings,
        points,
    } = cutting;
    if let Some(at) = crossings.iter().position(|c| c.is_edge(a, b)) {
        return at;
    }
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let (dl, dh) = (plane.side_of(lo), plane.side_of(hi));
    let t = dl / (dl - dh);
    let place: Point = core::array::from_fn(|k| {
        round(f64::from(lo[k]) + (f64::from(hi[k]) - f64::from(lo[k])) * t) as i32
    });
    points.push(place);
    crossings.push(Crossing {
        ends: [a, b],
        place,
        point: points.len() - 1,
    });
    crossings.len() - 1
}

/// Whether the vertex at `i` lies straight between its neighbours on one edge of the face.
fn straight(ring: &[Vertex], i: usize) -> bool {
    let n = ring.len();
    let (before, next) = (&ring[(i + n - 1) % n], &ring[(i + 1) % n]);
    let v = &ring[i];
    v.edges[1].is_none()
        && v.edges[0]
            .is_some_and(|e| before.edges.contains(&Some(e)) && next.edges.contains(&Some(e)))
}

/// A polygon (corners round its outline) cut into pieces of three or four corners with none lying
/// straight between its neighbours, by the shortest diagonals.
fn split(ring: Vec<Vertex>) -> Vec<Vec<Vertex>> {
    let n = ring.len();
    if n <= 3 || (n == 4 && !(0..n).any(|i| straight(&ring, i))) {
        return vec![ring];
    }
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if ring[i].shares_edge(&ring[j]) {
                continue;
            }
            let d = sub(ring[i].place, ring[j].place);
            let length = dot(d, d);
            if best.is_none_or(|(b, _, _)| length < b) {
                best = Some((length, i, j));
            }
        }
    }
    let Some((_, i, j)) = best else {
        return vec![ring];
    };
    let first: Vec<Vertex> = ring[i..=j].to_vec();
    let second: Vec<Vertex> = ring[j..].iter().chain(&ring[..=i]).copied().collect();
    let mut out = split(first);
    out.extend(split(second));
    out
}

/// A piece in a face's corner order from its corners round its outline.
fn laid(ring: &[Vertex]) -> Piece {
    let corners = if ring.len() == 4 {
        vec![
            ring[0].corner,
            ring[1].corner,
            ring[3].corner,
            ring[2].corner,
        ]
    } else {
        ring.iter().map(|v| v.corner).collect()
    };
    Piece { corners }
}

/// The picture corner (0 to 3) that a face's corner `k` takes its place in the picture from, for
/// each of the eight orders (the low three bits of the face's type byte): the game's table of the
/// corner offsets in a texture's record, divided by four (`ORDER * 4 + k`).
pub const PICTURE_CORNER: [u8; 32] = [
    0, 1, 2, 3, 1, 0, 3, 2, 2, 3, 0, 1, 3, 2, 1, 0, 2, 0, 3, 1, 3, 1, 2, 0, 0, 2, 1, 3, 1, 3, 0, 2,
];

/// The pictures (a texture kind's upper bits are its picture's number) whose coordinates run twice
/// as far.
const DOUBLED: core::ops::Range<u32> = 0x190..0x320;

/// How far a picture corner is from a record's u16 (8.8 pixels of a 256-pixel page), in the unit
/// of the faces' own picture corners (2^-24 of a page).
const RECORD_SHIFT: u32 = 8;

/// Where a texture's info record keeps its mapping byte: above 0 the picture is laid from the
/// world's x and z, not by the face's corners.
pub const MAPPING_AT: usize = 0x25;

/// Whether a texture of this info record lays its picture from the world's x and z (a piece of a
/// face then shows its part of the picture without picture corners of its own).
pub fn laid_from_world(record: &[u8]) -> bool {
    record.get(MAPPING_AT).is_some_and(|&b| (b as i8) > 0)
}

/// Where each corner of a face lies on its picture, in the unit of the faces' own picture corners
/// (2^-24 of a page; corner by corner in the face's order), for a face of the order `order` (the
/// low three bits of its type byte) showing a texture of kind `kind` laid by the info record
/// `record` (the picture's four corners as u16 pairs first). `None` for a record cut short.
pub fn tile_corners(record: &[u8], order: u8, kind: u32) -> Option<[[u32; 2]; 4]> {
    if record.len() < 16 {
        return None;
    }
    let double = u32::from(DOUBLED.contains(&(kind >> 4)));
    let word = |at: usize| u32::from(u16::from_le_bytes([record[at], record[at + 1]]));
    Some(core::array::from_fn(|k| {
        let corner = usize::from(PICTURE_CORNER[usize::from(order & 7) * 4 + k]);
        [
            (word(4 * corner) << RECORD_SHIFT) << double,
            (word(4 * corner + 2) << RECORD_SHIFT) << double,
        ]
    }))
}

/// What a piece's corner keeps of a face's per-corner bytes (`values`, corner by corner in the
/// face's order): the corner's own, or the two ends' mixed along the edge.
pub fn mixed(values: [u8; 4], corner: &PieceCorner) -> u8 {
    match *corner {
        PieceCorner::Own(k) => values[k],
        PieceCorner::Edge { from, to, at, .. } => {
            let v =
                f64::from(values[from]) + (f64::from(values[to]) - f64::from(values[from])) * at;
            round(v).clamp(0.0, 255.0) as u8
        }
    }
}

/// Where a piece's corner lies on the face's picture (`corners`: the face's picture corners, (u,
/// v) of each corner in the face's order): the corner's own, or the two ends' mixed along the edge.
pub fn mixed_picture(corners: [[u32; 2]; 4], corner: &PieceCorner) -> [u32; 2] {
    match *corner {
        PieceCorner::Own(k) => corners[k],
        PieceCorner::Edge { from, to, at, .. } => core::array::from_fn(|axis| {
            let (a, b) = (f64::from(corners[from][axis]), f64::from(corners[to][axis]));
            round(a + (b - a) * at).clamp(0.0, f64::from(u32::MAX)) as u32
        }),
    }
}

/// How one of a face's two pictures (its own, or the one over it) is laid on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Laying {
    /// The face has no such picture.
    None,
    /// Laid from the world's x and z: the coordinates are the corners' x and z shifted left by
    /// `shift` bits, less the whole pages of corner 0's (a texture record's mapping `m` above 0
    /// gives `(m & 3) + 2`).
    World {
        /// How far the places are shifted.
        shift: u32,
    },
    /// Laid by these picture corners (the face's own, or its texture's tile): (u, v) of each
    /// corner in the face's order, in 2^-24 of a page.
    Corners([[u32; 2]; 4]),
}

impl Laying {
    /// The laying a texture's info record `record` gives a face of the order `order` (the low three
    /// bits of its type byte) showing a texture of kind `kind`. `None`: a record cut short.
    pub fn of_record(record: &[u8], order: u8, kind: u32) -> Option<Laying> {
        let mapping = *record.get(MAPPING_AT)? as i8;
        if mapping > 0 {
            return Some(Laying::World {
                shift: (mapping as u32 & 3) + 2,
            });
        }
        tile_corners(record, order, kind).map(Laying::Corners)
    }
}

/// The picture corners a piece carries (`places`: where its corners are, in its order): its own
/// picture's, and those of the picture over it, each `None` where the piece shows the picture as
/// it is without them. A face's own picture corners lay its picture over its own too unless it has
/// corners for that one: so a piece whose own picture is laid by corners and whose picture over it
/// is laid otherwise carries both; one whose own picture is laid from the world and whose picture
/// over it is laid by corners carries the over ones only.
pub fn piece_pictures(
    first: &Laying,
    over: &Laying,
    corners: &[PieceCorner],
    places: &[Point],
) -> (Option<PictureCorners>, Option<PictureCorners>) {
    let count = corners.len().max(1);
    let at = |k: usize| k.min(count - 1);
    let mixed_all = |whole: &[[u32; 2]; 4]| -> [[u32; 2]; 4] {
        core::array::from_fn(|k| mixed_picture(*whole, &corners[at(k)]))
    };
    let world = |shift: u32| -> [[u32; 2]; 4] {
        let shifted = |k: usize| {
            let p = places[at(k).min(places.len().saturating_sub(1))];
            [
                (p[0] as u32).wrapping_shl(shift),
                (p[2] as u32).wrapping_shl(shift),
            ]
        };
        let base = shifted(0).map(|v| v & 0xFF00_0000);
        core::array::from_fn(|k| {
            let uv = shifted(k);
            [uv[0].wrapping_sub(base[0]), uv[1].wrapping_sub(base[1])]
        })
    };
    let own = match first {
        Laying::Corners(whole) => Some(mixed_all(whole)),
        _ => None,
    };
    let over_own = match (over, first) {
        (Laying::None, _) => None,
        (Laying::Corners(a), Laying::Corners(b)) if a == b => None,
        (Laying::Corners(whole), _) => Some(mixed_all(whole)),
        // Laid from the world: only where the piece's own corners would lay it otherwise.
        (Laying::World { shift }, Laying::Corners(_)) => Some(world(*shift)),
        (Laying::World { .. }, _) => None,
    };
    (own, over_own)
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i32 = 65536;

    fn square(number: u32, x: i32, z: i32) -> Face {
        Face {
            number,
            corners: vec![
                [x * M, 0, z * M],
                [(x + 4) * M, 0, z * M],
                [x * M, 0, (z + 4) * M],
                [(x + 4) * M, 0, (z + 4) * M],
            ],
            simplest: false,
        }
    }

    fn across_x(x: f64) -> Plane {
        Plane {
            at: [x * f64::from(M), 0.0, 0.0],
            across: [1.0, 0.0, 0.0],
        }
    }

    /// The places of a piece's corners.
    fn places(plan: &Plan, face: &Face, piece: &Piece) -> Vec<Point> {
        piece
            .corners
            .iter()
            .map(|c| match *c {
                PieceCorner::Own(k) => face.corners[k],
                PieceCorner::Edge { point, .. } => plan.points[point],
            })
            .collect()
    }

    /// The area of a piece (seen from above), signed by the way it faces.
    fn area(p: &[Point]) -> f64 {
        let ring: Vec<Point> = if p.len() == 4 {
            vec![p[0], p[1], p[3], p[2]]
        } else {
            p.to_vec()
        };
        let mut sum = 0.0;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            sum += f64::from(a[0]) / f64::from(M) * f64::from(b[2]) / f64::from(M)
                - f64::from(b[0]) / f64::from(M) * f64::from(a[2]) / f64::from(M);
        }
        sum / 2.0
    }

    #[test]
    fn a_square_cut_across_is_cut_along_each_of_its_triangles_facing_its_way() {
        let face = square(7, 0, 0);
        let plan = plan(core::slice::from_ref(&face), &[], across_x(1.0)).unwrap();
        // The new corners on the two edges crossed and on the diagonal from corner 1 to 2.
        assert_eq!(plan.points, vec![[M, 0, 0], [M, 0, 3 * M], [M, 0, 4 * M]]);
        let cut = &plan.faces[0];
        assert!(cut.cut && cut.face == 7);
        // Each triangle in a triangle and a four-cornered piece.
        let mut counts: Vec<usize> = cut.pieces.iter().map(|p| p.corners.len()).collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![3, 3, 4, 4]);
        let whole = area(&face.corners);
        let mut sum = 0.0;
        for piece in &cut.pieces {
            let a = area(&places(&plan, &face, piece));
            assert!(a * whole > 0.0, "a piece faces the other way");
            sum += a;
        }
        assert!((sum - whole).abs() < 1e-9);
    }

    /// The square `square` gives, to be cut into the simplest pieces.
    fn simple(face: Face) -> Face {
        Face {
            simplest: true,
            ..face
        }
    }

    #[test]
    fn a_square_cut_across_in_the_simplest_pieces_is_two_quads() {
        let face = simple(square(7, 0, 0));
        let plan = plan(core::slice::from_ref(&face), &[], across_x(1.0)).unwrap();
        // The new corners on the two edges crossed, none on the diagonal.
        assert_eq!(plan.points, vec![[M, 0, 0], [M, 0, 4 * M]]);
        let cut = &plan.faces[0];
        assert_eq!(cut.pieces.len(), 2);
        assert!(cut.pieces.iter().all(|p| p.corners.len() == 4));
        let whole = area(&face.corners);
        let mut sum = 0.0;
        for piece in &cut.pieces {
            let a = area(&places(&plan, &face, piece));
            assert!(a * whole > 0.0, "a piece faces the other way");
            sum += a;
        }
        assert!((sum - whole).abs() < 1e-9);
        // A corner cut off: a triangle, and the five-cornered rest laid as a triangle and a quad.
        let corner = Plane {
            at: [f64::from(M), 0.0, 0.0],
            across: [1.0, 0.0, 1.0],
        };
        let plan = plan_of(&face, corner);
        let mut counts: Vec<usize> = plan.faces[0]
            .pieces
            .iter()
            .map(|p| p.corners.len())
            .collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![3, 3, 4]);
    }

    fn plan_of(face: &Face, plane: Plane) -> Plan {
        plan(core::slice::from_ref(face), &[], plane).unwrap()
    }

    #[test]
    fn a_row_cut_in_the_simplest_pieces_stays_watertight_with_its_neighbour() {
        // Two squares in a row along x, cut across z at 1 m: the edge they share is crossed once.
        // A third further along, not cut, shares an edge crossed and gets its new corner.
        let a = simple(square(0, 0, 0));
        let b = simple(square(1, 4, 0));
        let c = square(2, 8, 0);
        let plane = Plane {
            at: [0.0, 0.0, f64::from(M)],
            across: [0.0, 0.0, 1.0],
        };
        let plan = plan(&[a.clone(), b.clone()], &[a, b, c.clone()], plane).unwrap();
        // One new corner on each of the three edges across the row.
        let mut points = plan.points.clone();
        points.sort_unstable();
        assert_eq!(points, vec![[0, 0, M], [4 * M, 0, M], [8 * M, 0, M]]);
        for cut in plan.faces.iter().filter(|f| f.cut) {
            assert_eq!(cut.pieces.len(), 2);
            assert!(cut.pieces.iter().all(|p| p.corners.len() == 4));
        }
        let beside = plan.faces.iter().find(|f| f.face == 2).unwrap();
        let shared = plan
            .points
            .iter()
            .position(|p| *p == [8 * M, 0, M])
            .unwrap();
        let has = |p: &Piece| {
            p.corners
                .iter()
                .any(|c| matches!(c, PieceCorner::Edge { point, .. } if *point == shared))
        };
        // The face beside: a triangle and a quad, both with the new corner, covering it.
        assert_eq!(beside.pieces.len(), 2);
        assert!(beside.pieces.iter().all(has));
        let sum: f64 = beside
            .pieces
            .iter()
            .map(|p| area(&places(&plan, &c, p)))
            .sum();
        assert!((sum - area(&c.corners)).abs() < 1e-9);
    }

    #[test]
    fn a_concave_quad_is_not_cut_into_the_simplest_pieces() {
        let tile = Laying::Corners([[0, 0], [1 << 24, 0], [0, 1 << 24], [1 << 24, 1 << 24]]);
        // Corner 1 pushed in towards the middle: both game triangles keep their area, the outline
        // 0, 1, 3, 2 has a notch.
        let concave = [
            [0, 0, 0],
            [2 * M, 0, M / 100],
            [2 * M, 0, 100 * M],
            [4 * M, 0, 0],
        ];
        for layings in [&[Laying::None][..], &[Laying::World { shift: 2 }], &[tile]] {
            assert!(!evenly_laid(&concave, layings));
        }
        // The same quad with its outline swapped the other way round is as concave.
        let turned = [concave[0], concave[2], concave[1], concave[3]];
        assert!(!evenly_laid(&turned, &[Laying::None]));
    }

    #[test]
    fn only_a_flat_face_with_its_pictures_laid_evenly_is_cut_into_the_simplest_pieces() {
        let page = 1u32 << 24;
        let tile = Laying::Corners([[0, 0], [page, 0], [0, page], [page, page]]);
        let flat = square(0, 0, 0).corners;
        assert!(evenly_laid(&flat, &[tile, Laying::None]));
        assert!(evenly_laid(&flat, &[Laying::World { shift: 2 }]));
        assert!(evenly_laid(&flat[..3], &[tile]));
        // Corner 3 raised 10 cm: not flat.
        let mut folded = flat.clone();
        folded[3][1] = M / 10;
        assert!(!evenly_laid(&folded, &[Laying::None]));
        // A trapeze, its far side half as long, under a whole tile: the picture is not even.
        let trapeze = vec![[0, 0, 0], [4 * M, 0, 0], [M, 0, 4 * M], [3 * M, 0, 4 * M]];
        assert!(!evenly_laid(&trapeze, &[tile]));
        // Its far side a little shorter: within the tolerance.
        let near = vec![
            [0, 0, 0],
            [4 * M, 0, 0],
            [M / 10, 0, 4 * M],
            [4 * M - M / 10, 0, 4 * M],
        ];
        assert!(evenly_laid(&near, &[tile]));
        // A face not flat or not even, though asked for the simplest pieces, is cut as its
        // triangles only where the caller says so: the caller's word is what `plan` follows.
        let asked = Face {
            number: 0,
            corners: trapeze,
            simplest: true,
        };
        assert_eq!(plan_of(&asked, across_x(2.0)).faces[0].pieces.len(), 2);
    }

    #[test]
    fn a_corner_cut_off_leaves_a_triangle_and_a_five_cornered_rest_laid_as_two() {
        let face = square(0, 0, 0);
        // The line from (1, 0) to (0, 1): it cuts off corner 0.
        let plane = Plane {
            at: [f64::from(M), 0.0, 0.0],
            across: [1.0, 0.0, 1.0],
        };
        let plan = plan(core::slice::from_ref(&face), &[], plane).unwrap();
        let pieces = &plan.faces[0].pieces;
        let mut counts: Vec<usize> = pieces.iter().map(|p| p.corners.len()).collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![3, 3, 4]);
        let sum: f64 = pieces.iter().map(|p| area(&places(&plan, &face, p))).sum();
        assert!((sum - area(&face.corners)).abs() < 1e-9);
    }

    #[test]
    fn a_line_through_a_corner_or_along_an_edge() {
        let face = square(0, 0, 0);
        // Through corners 1 and 2: the diagonal, two triangles and no new corner.
        let diagonal = Plane {
            at: [4.0 * f64::from(M), 0.0, 0.0],
            across: [1.0, 0.0, 1.0],
        };
        let plan_d = plan(core::slice::from_ref(&face), &[], diagonal).unwrap();
        assert!(plan_d.points.is_empty());
        assert_eq!(plan_d.faces[0].pieces.len(), 2);
        assert!(plan_d.faces[0].pieces.iter().all(|p| p.corners.len() == 3));
        // A centimetre from a corner is through it.
        let near = across_x(0.01);
        assert!(
            plan(core::slice::from_ref(&face), &[], near)
                .unwrap()
                .faces
                .is_empty()
        );
        // Along an edge, or outside: nothing is cut.
        assert!(
            plan(core::slice::from_ref(&face), &[], across_x(4.0))
                .unwrap()
                .faces
                .is_empty()
        );
        assert!(
            plan(core::slice::from_ref(&face), &[], across_x(9.0))
                .unwrap()
                .faces
                .is_empty()
        );
        // A plane with no direction is refused.
        let none = Plane {
            at: [0.0; 3],
            across: [0.0; 3],
        };
        assert!(plan(&[face], &[], none).is_err());
    }

    #[test]
    fn a_triangle_is_cut_into_a_triangle_and_a_four_cornered_piece() {
        let face = Face {
            number: 1,
            corners: vec![[0, 0, 0], [4 * M, 0, 0], [0, 0, 4 * M]],
            simplest: false,
        };
        let plan = plan(core::slice::from_ref(&face), &[], across_x(1.0)).unwrap();
        let mut counts: Vec<usize> = plan.faces[0]
            .pieces
            .iter()
            .map(|p| p.corners.len())
            .collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![3, 4]);
    }

    #[test]
    fn faces_cut_together_share_the_new_corners_and_a_face_beside_gets_them_too() {
        // Two squares side by side along z, both cut across x: the edge between them is crossed
        // once. A third, beside the second along z and not cut, gets the new corner on the edge it
        // shares and is laid again as a triangle and a four-cornered piece.
        let (a, b, c) = (square(0, 0, 0), square(1, 0, 4), square(2, 0, 8));
        let plan = plan(&[a.clone(), b.clone()], &[a, b, c.clone()], across_x(1.0)).unwrap();
        // Three corners on the edges (the one the two share made once) and one on each diagonal.
        assert_eq!(plan.points.len(), 5);
        assert_eq!(
            plan.points.iter().filter(|p| **p == [M, 0, 4 * M]).count(),
            1,
            "the shared edge's corner is made once"
        );
        assert_eq!(plan.faces.len(), 3);
        let beside = plan.faces.iter().find(|f| f.face == 2).unwrap();
        assert!(!beside.cut);
        let mut counts: Vec<usize> = beside.pieces.iter().map(|p| p.corners.len()).collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![3, 4]);
        let sum: f64 = beside
            .pieces
            .iter()
            .map(|p| area(&places(&plan, &c, p)))
            .sum();
        assert!((sum - area(&c.corners)).abs() < 1e-9);
        // Every piece of the face beside has the shared new corner or lies wholly on one side.
        let shared = plan
            .points
            .iter()
            .position(|p| *p == [M, 0, 8 * M])
            .unwrap();
        assert!(beside.pieces.iter().all(|p| {
            p.corners
                .iter()
                .any(|c| matches!(c, PieceCorner::Edge { point, .. } if *point == shared))
        }));
    }

    #[test]
    fn a_face_crossed_twice_is_refused() {
        // A bent-in face: corner 3 pulled back past the middle.
        let face = Face {
            number: 3,
            corners: vec![[0, 0, 0], [4 * M, 0, 0], [0, 0, 4 * M], [M, 0, M]],
            simplest: false,
        };
        let plane = Plane {
            at: [0.0, 0.0, 2.0 * f64::from(M)],
            across: [0.0, 0.0, 1.0],
        };
        // Whatever the shape, the cut is either refused or covers the face.
        if let Ok(plan) = plan(core::slice::from_ref(&face), &[], plane) {
            for cut in &plan.faces {
                assert!(
                    cut.pieces
                        .iter()
                        .all(|p| (3..=4).contains(&p.corners.len()))
                );
            }
        }
        let odd = Face {
            number: 4,
            corners: vec![[0, 0, 0], [M, 0, 0]],
            simplest: false,
        };
        assert!(plan(&[odd], &[], across_x(0.5)).is_err());
    }

    #[test]
    fn a_piece_carries_the_corners_its_pictures_need() {
        let tile = [[0, 0], [1 << 24, 0], [0, 1 << 24], [1 << 24, 1 << 24]];
        let other = [[7, 7], [8, 7], [7, 8], [8, 8]];
        let edge = PieceCorner::Edge {
            from: 0,
            to: 1,
            at: 0.5,
            point: 0,
        };
        let corners = [
            PieceCorner::Own(0),
            edge,
            PieceCorner::Own(2),
            PieceCorner::Own(3),
        ];
        let places = [[0, 0, 0], [M, 0, 0], [0, 0, M], [M, 0, M]];
        let world = Laying::World { shift: 2 };
        // Both laid by the same corners: the own ones serve both.
        let (own, over) = piece_pictures(
            &Laying::Corners(tile),
            &Laying::Corners(tile),
            &corners,
            &places,
        );
        assert_eq!(own.unwrap()[1], [1 << 23, 0]);
        assert_eq!(over, None);
        // Laid otherwise: the over one carries its own.
        let (_, over) = piece_pictures(
            &Laying::Corners(tile),
            &Laying::Corners(other),
            &corners,
            &places,
        );
        assert!(over.is_some());
        // The over one from the world under own corners: its world corners, less corner 0's pages.
        let (_, over) = piece_pictures(&Laying::Corners(tile), &world, &corners, &places);
        let over = over.unwrap();
        assert_eq!(over[0], [0, 0]);
        assert_eq!(over[1], [(M as u32) << 2, 0]);
        // From the world with no own corners: nothing to carry; none and none: nothing.
        assert_eq!(
            piece_pictures(&world, &world, &corners, &places),
            (None, None)
        );
        assert_eq!(
            piece_pictures(&Laying::None, &Laying::None, &corners, &places),
            (None, None)
        );
        // Own picture from the world, over by corners: the over corners only.
        let (own, over) = piece_pictures(&world, &Laying::Corners(other), &corners, &places);
        assert!(own.is_none() && over.is_some());
        // A record's mapping byte above 0 lays from the world.
        let mut record = [0u8; 0x80];
        record[MAPPING_AT] = 1;
        assert_eq!(
            Laying::of_record(&record, 0, 5),
            Some(Laying::World { shift: 3 })
        );
        record[MAPPING_AT] = 0;
        assert!(matches!(
            Laying::of_record(&record, 0, 5),
            Some(Laying::Corners(_))
        ));
    }

    #[test]
    fn the_per_corner_values_and_the_picture_are_mixed_along_the_edge() {
        let edge = PieceCorner::Edge {
            from: 0,
            to: 1,
            at: 0.25,
            point: 0,
        };
        assert_eq!(mixed([0, 200, 9, 9], &edge), 50);
        assert_eq!(mixed([0, 200, 9, 9], &PieceCorner::Own(2)), 9);
        let pictures = [[0, 0], [1 << 24, 0], [0, 1 << 24], [1 << 24, 1 << 24]];
        assert_eq!(mixed_picture(pictures, &edge), [1 << 22, 0]);
    }
}
