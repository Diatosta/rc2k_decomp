//! Looking at a built course's faces: what a face is (its corners in metres, its pictures, its
//! kind in words), the faces near a place, and where the surface has gaps (an edge of a face
//! that no other face covers). What the debug window's join editor shows of the face picked.

use std::collections::HashMap;

use super::course::{
    CourseImage, FaceBytes, MADE_STAGE, Origin, UNIT, dword, is_geometry, second_texture_of,
    switches, texture_of,
};

/// A face with a height share of its normal below this stands upright.
pub const UPRIGHT_BELOW: f64 = 0.5;

/// The switches bit of a face the car does not drive on.
pub const NOT_DRIVEN_ON: u16 = 0x80;

/// A gap's samples along an edge are this many metres apart.
const SAMPLE_STEP: f64 = 0.5;

/// A point is covered by a face lying within this many metres of it (in all three directions:
/// the tolerance is the vertical one for a face over or under the point).
pub const COVER_TOLERANCE: f64 = 0.25;

/// How far a wall must go down from a flat face's edge, in metres, to close the surface there (a
/// fence standing on the edge reaches no lower than it).
const WALL_DROP: f64 = 0.3;

/// How far outside a flat face's edge the surface is looked for, in metres: the edge is open
/// unless a flat face lies there.
const PROBE_OUT: f64 = 0.3;

/// The shortest open stretch of an edge worth showing, in metres.
const SHORTEST_GAP: f64 = 0.5;

/// The side of a cell of the grid the gap finder keeps faces in, in metres.
const GRID: f64 = 4.0;

/// A point in metres.
pub type Metres = [f64; 3];

/// What a face is, read from its bits and how it stands: the game has no classes, only the bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// A face the car drives on and that lies about flat (road or land).
    Ground,
    /// A solid wall (the switches' wall bits).
    Wall,
    /// An upright face the car does not drive on: a fence, a tree wall, a backdrop.
    Fence,
    /// A flat face the car does not drive on.
    Scenery,
    /// An upright face the car drives on (a bank, a ramp).
    Slope,
}

impl Class {
    /// The word for the window.
    pub fn word(self) -> &'static str {
        match self {
            Class::Ground => "ground or road",
            Class::Wall => "wall",
            Class::Fence => "fence, tree wall or backdrop",
            Class::Scenery => "scenery surface",
            Class::Slope => "steep driven surface",
        }
    }
}

/// A face in plain numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceInfo {
    /// The face's number in the course.
    pub index: usize,
    /// Where it came from in a stage's own file; `None` for a face the builder made.
    pub origin: Option<Origin>,
    /// For a face the builder made: its number in the course as the builder left it.
    pub made: Option<u32>,
    pub class: Class,
    /// The face's shape byte (its first).
    pub shape: u8,
    /// Its picture (texture) numbers and its switches.
    pub texture: u16,
    pub second_texture: u16,
    pub switches: u16,
    /// The corners, in metres.
    pub corners: Vec<Metres>,
    /// The mean of the corners.
    pub centre: Metres,
    /// The share of the normal that points up (1 flat, 0 upright), `None` for a line.
    pub flatness: Option<f64>,
    /// The area in square metres.
    pub area: f64,
}

fn metres(units: i32) -> f64 {
    f64::from(units) / f64::from(UNIT)
}

/// A face's corners in metres: the fourth only when the face names one of its own.
pub fn face_corners(image: &CourseImage, face: &FaceBytes) -> Vec<Metres> {
    let mut out: Vec<Metres> = Vec::with_capacity(4);
    let mut named: Vec<usize> = Vec::with_capacity(4);
    for k in 0..4 {
        let n = dword(face, 4 + 4 * k) as usize;
        if n < image.points.len() && !(k == 3 && named.contains(&n)) {
            named.push(n);
            let p = image.points[n];
            out.push([metres(p[0]), metres(p[1]), metres(p[2])]);
        }
    }
    out
}

/// The face's corners in the order round its outline: a quad's run 0, 1, 3, 2.
pub fn ring(corners: &[Metres]) -> Vec<Metres> {
    if corners.len() == 4 {
        vec![corners[0], corners[1], corners[3], corners[2]]
    } else {
        corners.to_vec()
    }
}

fn sub(a: Metres, b: Metres) -> Metres {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Metres, b: Metres) -> Metres {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Metres, b: Metres) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: Metres) -> f64 {
    dot(a, a).sqrt()
}

/// The share of the normal of the polygon `corners` (a face's first three) that points up, and the
/// area of the face (its two triangles).
fn shape_of(corners: &[Metres]) -> (Option<f64>, f64) {
    if corners.len() < 3 {
        return (None, 0.0);
    }
    let first = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
    let mut area = length(first) / 2.0;
    if corners.len() == 4 {
        area += length(cross(
            sub(corners[2], corners[3]),
            sub(corners[1], corners[3]),
        )) / 2.0;
    }
    let l = length(first);
    ((l > 0.0).then(|| first[1].abs() / l), area)
}

/// What a face is, from its bits and how it stands.
pub fn classify(face: &FaceBytes, flatness: Option<f64>) -> Class {
    let bits = switches(face);
    let upright = flatness.is_some_and(|f| f < UPRIGHT_BELOW);
    if bits & super::course::WALL_BITS != 0 {
        Class::Wall
    } else if bits & NOT_DRIVEN_ON != 0 {
        if upright {
            Class::Fence
        } else {
            Class::Scenery
        }
    } else if upright {
        Class::Slope
    } else {
        Class::Ground
    }
}

/// The face `index` in plain numbers; `None` for a number that is no geometry.
pub fn describe(image: &CourseImage, origins: &[Option<Origin>], index: usize) -> Option<FaceInfo> {
    let face = image.faces.get(index).filter(|f| is_geometry(f))?;
    let corners = face_corners(image, face);
    if corners.len() < 3 {
        return None;
    }
    let n = corners.len() as f64;
    let centre = std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f64>() / n);
    let (flatness, area) = shape_of(&corners);
    let tag = origins.get(index).copied().flatten();
    Some(FaceInfo {
        index,
        origin: tag.filter(|o| o.stage != MADE_STAGE),
        made: tag.filter(|o| o.stage == MADE_STAGE).map(|o| o.face),
        class: classify(face, flatness),
        shape: face[0],
        texture: texture_of(face),
        second_texture: second_texture_of(face),
        switches: switches(face),
        corners,
        centre,
        flatness,
        area,
    })
}

/// The geometry faces with a corner within `radius` metres of `centre` on the plan.
pub fn faces_near(image: &CourseImage, centre: (f64, f64), radius: f64) -> Vec<usize> {
    image
        .faces
        .iter()
        .enumerate()
        .filter(|(_, f)| is_geometry(f))
        .filter(|(_, f)| {
            face_corners(image, f).iter().any(|c| {
                let (dx, dz) = (c[0] - centre.0, c[2] - centre.1);
                dx * dx + dz * dz <= radius * radius
            })
        })
        .map(|(n, _)| n)
        .collect()
}

/// The corner of `corners` nearest to `p`, with its distance in metres.
pub fn nearest_corner(corners: &[Metres], p: Metres) -> Option<(usize, f64)> {
    corners
        .iter()
        .enumerate()
        .map(|(k, c)| (k, length(sub(*c, p))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The height of the ground under `p`: the highest face the car drives on (a flat or sloping
/// `Class::Ground` or `Class::Slope` face) that lies over the place on the plan and not above
/// `p` (by more than a hand's breadth), among the faces `among`. `skip` is a face to leave out.
pub fn ground_below(
    image: &CourseImage,
    among: &[usize],
    p: Metres,
    skip: Option<usize>,
) -> Option<f64> {
    ground_under(image, among, p, skip).map(|(y, _)| y)
}

/// `ground_below` with the face that gives the height.
pub fn ground_under(
    image: &CourseImage,
    among: &[usize],
    p: Metres,
    skip: Option<usize>,
) -> Option<(f64, usize)> {
    const ABOVE: f64 = 0.05;
    let mut best: Option<(f64, usize)> = None;
    for &n in among {
        if Some(n) == skip {
            continue;
        }
        let Some(face) = image.faces.get(n).filter(|f| is_geometry(f)) else {
            continue;
        };
        let corners = face_corners(image, face);
        let (flat, _) = shape_of(&corners);
        if !matches!(classify(face, flat), Class::Ground | Class::Slope)
            || flat.is_none_or(|f| f < 0.2)
        {
            continue;
        }
        for t in triangles(&corners) {
            if let Some(y) = height_at(&t, p[0], p[2])
                && y <= p[1] + ABOVE
                && best.is_none_or(|b| y > b.0)
            {
                best = Some((y, n));
            }
        }
    }
    best
}

/// The face of any kind that a drawn face's plane lies highest under `p` (not above it by more than
/// a hand's breadth), with the height: what a person who put an object on a face they clicked
/// stands it on, when no face the car drives on lies there (`ground_under`).
pub fn face_under(image: &CourseImage, among: &[usize], p: Metres) -> Option<(f64, usize)> {
    const ABOVE: f64 = 0.05;
    let mut best: Option<(f64, usize)> = None;
    for &n in among {
        let Some(face) = image.faces.get(n).filter(|f| is_geometry(f)) else {
            continue;
        };
        for t in triangles(&face_corners(image, face)) {
            if let Some(y) = height_at(&t, p[0], p[2])
                && y <= p[1] + ABOVE
                && best.is_none_or(|b| y > b.0)
            {
                best = Some((y, n));
            }
        }
    }
    best
}

/// The height of a triangle's plane over a place of the plan, when the place is inside it.
fn height_at(t: &[Metres; 3], x: f64, z: f64) -> Option<f64> {
    let (a, b, c) = (t[0], t[1], t[2]);
    let det = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if det.abs() < 1e-12 {
        return None;
    }
    let l1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / det;
    let l2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / det;
    let l3 = 1.0 - l1 - l2;
    let slack = -1e-9;
    (l1 >= slack && l2 >= slack && l3 >= slack).then(|| l1 * a[1] + l2 * b[1] + l3 * c[1])
}

/// A stretch of a face's edge that no other face covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// The face whose edge it is.
    pub face: usize,
    pub from: Metres,
    pub to: Metres,
}

/// The distance from `p` to the triangle `a b c`.
pub fn point_triangle_distance(p: Metres, a: Metres, b: Metres, c: Metres) -> f64 {
    // Ericson, Real-Time Collision Detection: the closest point of the triangle to p.
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let closest = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                let v = d1 / (d1 - d3);
                std::array::from_fn(|k| a[k] + v * ab[k])
            } else {
                let cp = sub(p, c);
                let (d5, d6) = (dot(ab, cp), dot(ac, cp));
                if d6 >= 0.0 && d5 <= d6 {
                    c
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        let w = d2 / (d2 - d6);
                        std::array::from_fn(|k| a[k] + w * ac[k])
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
                            std::array::from_fn(|k| b[k] + w * (c[k] - b[k]))
                        } else {
                            let denom = 1.0 / (va + vb + vc);
                            let (v, w) = (vb * denom, vc * denom);
                            std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w)
                        }
                    }
                }
            }
        }
    };
    length(sub(p, closest))
}

/// The triangles of a face (a quad's are 0, 1, 2 and 3, 2, 1).
fn triangles(corners: &[Metres]) -> Vec<[Metres; 3]> {
    let mut out = Vec::with_capacity(2);
    if corners.len() >= 3 {
        out.push([corners[0], corners[1], corners[2]]);
    }
    if corners.len() == 4 {
        out.push([corners[3], corners[2], corners[1]]);
    }
    out
}

fn cell_of(x: f64, z: f64) -> (i32, i32) {
    ((x / GRID).floor() as i32, (z / GRID).floor() as i32)
}

/// The faces' triangles kept by the cells of the plan they touch.
struct Cover {
    /// Each triangle with its face and whether the face lies about flat (not upright).
    triangles: Vec<(usize, bool, [Metres; 3])>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    /// The outline of each upright face.
    rings: HashMap<usize, Vec<Metres>>,
}

impl Cover {
    fn new(faces: &[(usize, Vec<Metres>)]) -> Self {
        let mut cover = Cover {
            triangles: Vec::new(),
            cells: HashMap::new(),
            rings: HashMap::new(),
        };
        for (face, corners) in faces {
            let flat = shape_of(corners).0.is_some_and(|f| f >= UPRIGHT_BELOW);
            if !flat {
                cover.rings.insert(*face, ring(corners));
            }
            for t in triangles(corners) {
                let n = cover.triangles.len();
                cover.triangles.push((*face, flat, t));
                let low = cell_of(
                    t.iter().map(|c| c[0]).fold(f64::MAX, f64::min) - COVER_TOLERANCE,
                    t.iter().map(|c| c[2]).fold(f64::MAX, f64::min) - COVER_TOLERANCE,
                );
                let high = cell_of(
                    t.iter().map(|c| c[0]).fold(f64::MIN, f64::max) + COVER_TOLERANCE,
                    t.iter().map(|c| c[2]).fold(f64::MIN, f64::max) + COVER_TOLERANCE,
                );
                for x in low.0..=high.0 {
                    for z in low.1..=high.1 {
                        cover.cells.entry((x, z)).or_default().push(n);
                    }
                }
            }
        }
        cover
    }

    /// Whether a face other than `owner` lies within the tolerance of `p`: any face when
    /// `any_face` (ground or a lower wall under an upright face's foot), else a flat face only
    /// (the surface under or over a point beyond an edge: a fence standing on the edge does not
    /// make the surface go on).
    fn covered(&self, p: Metres, owner: usize, any_face: bool) -> bool {
        self.cells.get(&cell_of(p[0], p[2])).is_some_and(|list| {
            list.iter().any(|&n| {
                let (face, flat, t) = &self.triangles[n];
                (*flat || any_face)
                    && *face != owner
                    && point_triangle_distance(p, t[0], t[1], t[2]) <= COVER_TOLERANCE
            })
        })
    }
}

impl Cover {
    /// Whether an upright face other than `owner` goes down from `p`: an edge of it runs along the
    /// line through `p` (within the tolerance) and it reaches `WALL_DROP` lower than `p`. A face
    /// that only lies near `p` does not close the edge: it must share its line.
    fn wall_down_from(&self, p: Metres, owner: usize) -> bool {
        self.cells.get(&cell_of(p[0], p[2])).is_some_and(|list| {
            list.iter().any(|&n| {
                let (face, flat, _) = &self.triangles[n];
                if *flat || *face == owner {
                    return false;
                }
                let Some(ring) = self.rings.get(face) else {
                    return false;
                };
                let lowest = ring.iter().map(|c| c[1]).fold(f64::MAX, f64::min);
                lowest <= p[1] - WALL_DROP
                    && (0..ring.len()).any(|k| {
                        point_segment_distance(p, ring[k], ring[(k + 1) % ring.len()])
                            <= COVER_TOLERANCE
                    })
            })
        })
    }
}

/// The distance from `p` to the segment `a b`.
pub fn point_segment_distance(p: Metres, a: Metres, b: Metres) -> f64 {
    let ab = sub(b, a);
    let long = dot(ab, ab);
    let t = if long < 1e-12 {
        0.0
    } else {
        (dot(sub(p, a), ab) / long).clamp(0.0, 1.0)
    };
    length(sub(p, std::array::from_fn(|k| a[k] + ab[k] * t)))
}

/// The point a little outside `edge` of the polygon with these corners, in the face's own plane
/// and away from the face: where the surface must go on for the edge not to be a gap.
fn probe_outside(corners: &[Metres], edge: &[Metres; 2], at: Metres) -> Metres {
    let n = corners.len() as f64;
    let centre: Metres = std::array::from_fn(|k| corners.iter().map(|c| c[k]).sum::<f64>() / n);
    let along = sub(edge[1], edge[0]);
    let long = length(along);
    if long < 1e-9 {
        return at;
    }
    let along = along.map(|v| v / long);
    // The way out: from the centre to the edge, without its part along the edge.
    let out = sub(at, centre);
    let out = sub(out, along.map(|v| v * dot(out, along)));
    let l = length(out);
    if l < 1e-9 {
        return at;
    }
    std::array::from_fn(|k| at[k] + out[k] / l * PROBE_OUT)
}

/// The edges of a face the gap finder looks at: all of a flat face's, and only the foot (the
/// lowest) of an upright one's: the top of a wall or a fence is open by its nature.
fn edges_to_check(corners: &[Metres], flatness: Option<f64>) -> Vec<[Metres; 2]> {
    let ring = ring(corners);
    let n = ring.len();
    let all: Vec<[Metres; 2]> = (0..n).map(|k| [ring[k], ring[(k + 1) % n]]).collect();
    if flatness.is_none_or(|f| f >= UPRIGHT_BELOW) {
        return all;
    }
    let level = |e: &[Metres; 2]| (e[0][1] + e[1][1]) / 2.0;
    let plan = |e: &[Metres; 2]| {
        let (dx, dz) = (e[1][0] - e[0][0], e[1][2] - e[0][2]);
        (dx * dx + dz * dz).sqrt()
    };
    all.into_iter()
        .filter(|e| plan(e) > 0.5)
        .min_by(|a, b| level(a).total_cmp(&level(b)))
        .into_iter()
        .collect()
}

/// The stretches of face edges within `radius` metres of `centre` (on the plan) that no other face
/// lies against: where the surface has a gap and the sky may show. `faces` are the faces to look
/// at (`faces_near`, with a little more than `radius` so that their neighbours are known).
pub fn gaps(image: &CourseImage, centre: (f64, f64), radius: f64, faces: &[usize]) -> Vec<Gap> {
    let corners: Vec<(usize, Vec<Metres>)> = faces
        .iter()
        .filter_map(|&n| {
            let face = image.faces.get(n).filter(|f| is_geometry(f))?;
            Some((n, face_corners(image, face)))
        })
        .collect();
    let cover = Cover::new(&corners);
    let mut out = Vec::new();
    for (face, c) in &corners {
        if c.len() < 3 {
            continue;
        }
        let (flatness, _) = shape_of(c);
        let upright = flatness.is_some_and(|f| f < UPRIGHT_BELOW);
        for edge in edges_to_check(c, flatness) {
            let long = length(sub(edge[1], edge[0]));
            let steps = (long / SAMPLE_STEP).ceil().max(1.0) as usize;
            let mut open_from: Option<Metres> = None;
            let mut last_open: Option<Metres> = None;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let p: Metres = std::array::from_fn(|k| edge[0][k] + t * (edge[1][k] - edge[0][k]));
                let near = {
                    let (dx, dz) = (p[0] - centre.0, p[2] - centre.1);
                    dx * dx + dz * dz <= radius * radius
                };
                // A flat face's edge is covered where the surface goes on past it; an upright
                // face's foot where ground lies under it.
                let probe = if upright {
                    p
                } else {
                    probe_outside(c, &edge, p)
                };
                if near
                    && !cover.covered(probe, *face, upright)
                    && (upright || !cover.wall_down_from(p, *face))
                {
                    open_from.get_or_insert(p);
                    last_open = Some(p);
                } else if let (Some(from), Some(to)) = (open_from.take(), last_open.take()) {
                    push_gap(&mut out, *face, from, to);
                }
            }
            if let (Some(from), Some(to)) = (open_from, last_open) {
                push_gap(&mut out, *face, from, to);
            }
        }
    }
    out
}

fn push_gap(out: &mut Vec<Gap>, face: usize, from: Metres, to: Metres) {
    if length(sub(to, from)) >= SHORTEST_GAP - 1e-9 {
        out.push(Gap { face, from, to });
    }
}

#[cfg(test)]
mod tests {
    use super::super::course::{FACE, set_dword, tests::straight};
    use super::*;

    #[test]
    fn a_flat_driven_quad_is_ground_and_the_bits_make_walls_and_fences() {
        let image = straight(2, 0, 0);
        let info = describe(&image, &[], 0).unwrap();
        assert_eq!(info.class, Class::Ground);
        assert_eq!(info.corners.len(), 4);
        assert!((info.area - 64.0).abs() < 1e-9);
        assert!((info.centre[0] - 4.0).abs() < 1e-9);
        let mut wall = image.faces[0];
        wall[2..4].copy_from_slice(&0x0C00u16.to_le_bytes());
        assert_eq!(classify(&wall, Some(0.0)), Class::Wall);
        let mut fence = image.faces[0];
        fence[2] = 0x80;
        assert_eq!(classify(&fence, Some(0.1)), Class::Fence);
        assert_eq!(classify(&fence, Some(0.9)), Class::Scenery);
        assert_eq!(classify(&image.faces[0], Some(0.1)), Class::Slope);
    }

    #[test]
    fn a_marker_is_not_described_and_a_triangle_has_three_corners() {
        let mut image = straight(2, 0, 0);
        let marker = image.faces.iter().position(|f| f[0] == 0xFF).unwrap();
        assert!(describe(&image, &[], marker).is_none());
        let mut tri = image.faces[0];
        set_dword(&mut tri, 16, 2);
        image.faces.push(tri);
        let info = describe(&image, &[], image.faces.len() - 1).unwrap();
        assert_eq!(info.corners.len(), 3);
        assert!((info.area - 32.0).abs() < 1e-9);
    }

    #[test]
    fn an_edge_touching_another_face_is_covered_and_a_free_one_is_a_gap() {
        // Two ground quads side by side along x: their shared edge is covered, the rim is not.
        let image = straight(2, 0, 0);
        let found = gaps(&image, (8.0, 0.0), 40.0, &[0, 1]);
        // The shared edge at x = 8 (z -4 .. 4) is covered by the neighbour.
        assert!(
            found
                .iter()
                .all(|g| !(g.from[0] == 8.0 && g.to[0] == 8.0 && g.face <= 1)),
            "{found:?}"
        );
        // The outer rim (z = +-4, x = 0 and x = 16) is open.
        assert!(
            found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
        );
        assert!(
            found
                .iter()
                .any(|g| g.face == 1 && g.from[0] == 16.0 && g.to[0] == 16.0)
        );
    }

    #[test]
    fn an_upright_face_on_an_edge_does_not_cover_it_and_ground_beyond_does() {
        let rim = |found: &[Gap]| {
            found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 0.0 && g.to[0] == 0.0)
        };
        // A fence standing on the rim of the first quad (x = 0, z -4 .. 4, 4 m high).
        let mut image = straight(2, 0, 0);
        let base = image.points.len() as u32;
        let wall = [[0, 50, -4], [0, 50, 4], [0, 54, -4], [0, 54, 4]];
        image
            .points
            .extend(wall.map(|[x, y, z]| [x * UNIT, y * UNIT, z * UNIT]));
        let mut fence = image.faces[0];
        fence[2] = 0x80;
        for k in 0..4 {
            set_dword(&mut fence, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(fence);
        let fence_at = image.faces.len() - 1;
        let found = gaps(&image, (8.0, 0.0), 40.0, &[0, 1, fence_at]);
        assert!(rim(&found), "the fence is no surface: {found:?}");
        // The fence's own foot lies on the ground: no gap there.
        assert!(found.iter().all(|g| g.face != fence_at), "{found:?}");
        // A neighbour a metre away leaves the edge open; one against it covers it.
        let mut apart = straight(2, 0, 0);
        for p in &mut apart.points[4..8] {
            p[0] += UNIT;
        }
        let found = gaps(&apart, (8.0, 0.0), 40.0, &[0, 1]);
        assert!(
            found
                .iter()
                .any(|g| g.face == 0 && g.from[0] == 8.0 && g.to[0] == 8.0),
            "{found:?}"
        );
    }

    /// The course of one ground quad (x 0 .. 8, z -4 .. 4) with an upright face of the given
    /// corners (metres) added; the faces of the course.
    fn with_upright(corners: [[i32; 3]; 4]) -> (CourseImage, Vec<usize>) {
        let mut image = straight(1, 0, 0);
        let base = image.points.len() as u32;
        image
            .points
            .extend(corners.map(|[x, y, z]| [x * UNIT, y * UNIT, z * UNIT]));
        let mut wall = image.faces[0];
        for k in 0..4 {
            set_dword(&mut wall, 4 + 4 * k, base + k as u32);
        }
        image.faces.push(wall);
        let faces = vec![0, image.faces.len() - 1];
        (image, faces)
    }

    #[test]
    fn a_wall_going_down_from_the_edge_closes_it_only_where_it_shares_the_edges_line() {
        let rim = |found: &[Gap]| found.iter().any(|g| g.face == 0 && g.from[0] == 0.0);
        // Its top edge is the rim and it goes 10 m down: the surface goes on (down).
        let (image, faces) = with_upright([[0, 50, -4], [0, 50, 4], [0, 40, -4], [0, 40, 4]]);
        assert!(!rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
        // A wall of the same size a metre out, not touching the rim: it does not close it.
        let (image, faces) = with_upright([[-1, 50, -4], [-1, 50, 4], [-1, 40, -4], [-1, 40, 4]]);
        assert!(rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
        // A wall that starts a metre under the rim is near it but not on its line.
        let (image, faces) = with_upright([[0, 49, -4], [0, 49, 4], [0, 40, -4], [0, 40, 4]]);
        assert!(rim(&gaps(&image, (4.0, 0.0), 40.0, &faces)));
        // Only half of the rim has a wall: the other half stays open.
        let (image, faces) = with_upright([[0, 50, -4], [0, 50, 0], [0, 40, -4], [0, 40, 0]]);
        let found = gaps(&image, (4.0, 0.0), 40.0, &faces);
        let open: Vec<&Gap> = found
            .iter()
            .filter(|g| g.face == 0 && g.from[0] == 0.0)
            .collect();
        assert_eq!(open.len(), 1, "{found:?}");
        assert!(open[0].from[2].min(open[0].to[2]) >= -0.5, "{open:?}");
    }

    #[test]
    fn a_point_is_that_far_from_a_segment() {
        let (a, b) = ([0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        assert!((point_segment_distance([2.0, 3.0, 0.0], a, b) - 3.0).abs() < 1e-9);
        assert!((point_segment_distance([-3.0, 4.0, 0.0], a, b) - 5.0).abs() < 1e-9);
        assert!((point_segment_distance([1.0, 1.0, 0.0], a, a) - 2f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn the_top_of_an_upright_face_is_not_a_gap_but_its_foot_is() {
        let mut image = straight(1, 0, 0);
        // Stand the quad up: raise its two far-z corners 40 m.
        for p in [2usize, 3] {
            image.points[p][1] += 40 * UNIT;
        }
        let corners = face_corners(&image, &image.faces[0]);
        let flat = shape_of(&corners).0;
        assert!(flat.unwrap() < UPRIGHT_BELOW);
        let edges = edges_to_check(&corners, flat);
        assert_eq!(edges.len(), 1);
        assert!((edges[0][0][1] - 50.0).abs() < 1e-9 && (edges[0][1][1] - 50.0).abs() < 1e-9);
        let _ = FACE;
    }

    #[test]
    fn the_nearest_corner_and_the_ground_under_a_point_are_found() {
        let image = straight(2, 0, 0);
        let corners = face_corners(&image, &image.faces[0]);
        let (k, d) = nearest_corner(&corners, [7.0, 51.0, 3.0]).unwrap();
        assert_eq!(k, 3);
        assert!((d - 3f64.sqrt()).abs() < 1e-9);
        // The ground is at 50 m: a point above it finds it, a point under it does not.
        let near = faces_near(&image, (4.0, 0.0), 8.0);
        assert_eq!(
            ground_below(&image, &near, [4.0, 58.0, 1.0], None),
            Some(50.0)
        );
        assert_eq!(ground_below(&image, &near, [4.0, 49.0, 1.0], None), None);
        assert_eq!(ground_below(&image, &near, [4.0, 58.0, 1.0], Some(0)), None);
        assert_eq!(ground_below(&image, &near, [400.0, 58.0, 1.0], None), None);
    }

    #[test]
    fn a_point_over_a_triangle_is_that_far_from_it() {
        let (a, b, c) = ([0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 0.0, 4.0]);
        assert!((point_triangle_distance([1.0, 2.0, 1.0], a, b, c) - 2.0).abs() < 1e-9);
        assert!((point_triangle_distance([-3.0, 0.0, 0.0], a, b, c) - 3.0).abs() < 1e-9);
        assert!((point_triangle_distance([4.0, 0.0, 4.0], a, b, c) - 8f64.sqrt()).abs() < 1e-9);
    }
}
