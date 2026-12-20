//! The land goes on beyond a stage's own near a joined end. A stage's land ends where its makers
//! knew the eye would not reach: behind its walls, a little way beyond its fences. A road that
//! joins the stage comes at it from outside, and from the road and from above it the eye sees
//! past those ends: the land stops against the sky, a wall stands on the edge of nothing.
//! `extend` lays land on from each open edge of the stage's land near the line, outward across
//! the route, at the edge's height, in the picture of the face it goes on from, in faces as
//! long as the stages', as far as `OUT` metres from the route or to the next land in its way.

use super::course::{
    CourseImage, FaceBytes, LAMP_LIT_BIT, UNIT, dword, is_geometry, set_dword, switches,
};
use super::inspect::{self, Metres, UPRIGHT_BELOW};
use super::land::Land;
use super::maths;
use super::profile::RoutePoint;
use crate::cheap::Map as HashMap;

/// How many metres into the stage from a joined line its land's open edges are looked for: as
/// far as a camera over the road sees the land's ends clearly.
pub const REACH: f64 = 200.0;
/// How far from the route, in metres, the land is laid on (the builder's own land beside a
/// road reaches about as far).
const OUT: f64 = 140.0;
/// How long the faces laid are, outwards, at the most: a stage's land faces are about as long,
/// and the picture lies over each once.
const FACE: f64 = 8.0;
/// An edge looks away from the route where this much of its outward normal or more points
/// across the route, away from it.
const FACING: f64 = 0.3;
/// Land this many metres beyond an edge: the edge is not the land's end (two faces that meet
/// along a part of an edge, a step).
const PROBE: f64 = 1.5;
/// How far apart, in metres, the places are at which other land is looked for on the way out.
const STEP: f64 = 2.0;
/// How many metres before other land in its way the laid land ends.
const BEFORE: f64 = 1.0;
/// Land that would reach less far than this, in metres, is not laid.
const LEAST: f64 = 4.0;
/// Land whose faces would be narrower than this, in metres, across the way it runs out, is not
/// laid: an edge that only just looks away from the route (it runs almost along the way out)
/// would make a face a hair wide and over a hundred metres long, which the eye sees from afar as
/// a needle. The neighbouring edges' land is laid as usual; what is left between is as wide as
/// this at most.
const NARROWEST: f64 = 0.5;
/// A face to make the land like is looked for within this many metres of the line, along the
/// route and across it.
const MODEL_REACH: f64 = 400.0;
/// An edge that begins this little before the line, in metres, is still the stage's (the cut
/// leaves the stage's faces ending a hair past it).
const ON_LINE: f64 = 1.0;
/// A face of the builder's whose corners all lie this many metres or more behind the line is
/// land laid within the stage, not a road's.
const WITHIN_STAGE: f64 = 1.0;
/// A standing face's corner this many metres or more over its lowest is one of its top's.
const TOP_OVER: f64 = 0.5;
/// A level face whose middle lies this many metres or more over other land is no land.
const OVER_LAND: f64 = 1.0;
/// How far within an edge's ends, in metres, other land in the way is looked for.
const NUDGE: f64 = 0.5;
/// Two points within this many metres are one place.
const SAME_PLACE: f64 = 0.02;

type Key = [i64; 3];

fn metres(p: [i32; 3]) -> Metres {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn key(p: Metres) -> Key {
    p.map(|v| (v / SAME_PLACE).round() as i64)
}

/// A level face's corners round its outline (a quad's run 0, 1, 3, 2). None for a face that is
/// no geometry, stands, or has fewer than three corners.
fn level_outline(image: &CourseImage, n: usize) -> Option<Vec<Metres>> {
    let face = image.faces.get(n).filter(|f| is_geometry(f))?;
    let mut ids: Vec<usize> = Vec::with_capacity(4);
    for k in 0..4 {
        let id = dword(face, 4 + 4 * k) as usize;
        if id < image.points.len() && !(k == 3 && ids.contains(&id)) {
            ids.push(id);
        }
    }
    if ids.len() < 3 {
        return None;
    }
    let info = inspect::describe(image, &[], n)?;
    if !info.flatness.is_some_and(|f| f >= UPRIGHT_BELOW) {
        return None;
    }
    if ids.len() == 4 {
        ids.swap(2, 3);
    }
    Some(ids.iter().map(|&id| metres(image.points[id])).collect())
}

/// Lays the land on beyond the open edges of the stage's land near the joined end `from`
/// (looking away from `inward`); `mine` tells the builder's faces from the stages'. An edge is
/// open where one level face alone has it (the stage's, or one the builder laid wholly behind
/// the line), it looks away from the route and no land of any kind lies just beyond it. A
/// level face along a wall's top (its cap) or over other land is no land and gives no edge. From each the land runs straight out across the route
/// to `OUT` metres from it, each end of the edge at its own height, and stops `BEFORE` metres
/// short of any land that lies in its way (the stage's own further out, a road, another
/// stage). It is made like the nearest of the faces `like` on its side of the route (the
/// builder's land beyond a road's walls, whose pictures are laid from the world at the
/// stages' size whatever the face: one face from each edge, and the land beside the road goes
/// on round the stage's corner); where none is given, like the face it goes on from, in faces
/// `FACE` metres long at the most. The faces are the builder's, not driven on, lit as their
/// model is on the whole. Returns how many were laid.
pub fn extend(
    image: &mut CourseImage,
    from: &RoutePoint,
    inward: &RoutePoint,
    mine: impl Fn(usize) -> bool,
    like: &[usize],
) -> usize {
    let (dx, dz) = (inward.place.0 - from.place.0, inward.place.1 - from.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ix, iz) = (dx / length, dz / length);
    // A place's metres into the stage from the line, and across the route (one side positive).
    let frame = |p: Metres| -> (f64, f64) {
        let (rx, rz) = (p[0] - from.place.0, p[2] - from.place.1);
        (rx * ix + rz * iz, rz * ix - rx * iz)
    };
    // The way across the route, towards the positive side.
    let across = (-iz, ix);
    // Every level face about the stretch, whoever made it: what may lie in the way, and
    // which edges two faces share.
    let mut land = Land::default();
    let mut count: HashMap<(Key, Key), usize> = HashMap::default();
    let mut edges: Vec<(usize, [Metres; 2], Metres)> = Vec::new();
    // The places of the standing faces' upper corners: a level face that lies along a wall's
    // top is the wall's cap (a hedge's top, a wood's crown), no land.
    let mut tops: std::collections::HashSet<Key> = std::collections::HashSet::new();
    for n in 0..image.faces.len() {
        let face = &image.faces[n];
        if !is_geometry(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        let about = corners.iter().any(|&c| {
            let (inside, side) = frame(metres(c));
            (-FACE..=REACH + FACE).contains(&inside) && side.abs() <= OUT + FACE
        });
        if !about {
            continue;
        }
        let Some(at) = level_outline(image, n) else {
            // A standing face: its upper corners are a wall's top.
            let at: Vec<Metres> = corners.iter().map(|&c| metres(c)).collect();
            let lowest = at.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
            tops.extend(
                at.iter()
                    .filter(|p| p[1] > lowest + TOP_OVER)
                    .map(|&p| key(p)),
            );
            continue;
        };
        land.add_face(&corners);
        // The stage's land is its own faces and what the builder laid within it (ground
        // behind a wall at a gate, a filled hole): the builder's faces that lie wholly behind
        // the line. Its faces that reach the line are a road's.
        let of_stage = !mine(n) || at.iter().all(|&p| frame(p).0 >= WITHIN_STAGE);
        let centre: Metres =
            std::array::from_fn(|k| at.iter().map(|p| p[k]).sum::<f64>() / at.len() as f64);
        for k in 0..at.len() {
            let (a, b) = (at[k], at[(k + 1) % at.len()]);
            let (ka, kb) = (key(a), key(b));
            *count.entry((ka.min(kb), ka.max(kb))).or_default() += 1;
            if of_stage {
                edges.push((n, [a, b], centre));
            }
        }
    }
    // The faces to make the land like, each with its middle's place in the frame.
    let models: Vec<(usize, (f64, f64))> = (like.iter())
        .filter(|&&n| image.faces.get(n).is_some_and(is_geometry))
        .map(|&n| {
            let face = &image.faces[n];
            let middle: Metres = std::array::from_fn(|k| {
                (0..4)
                    .map(|c| metres(image.corner(face, c))[k])
                    .sum::<f64>()
                    / 4.0
            });
            (n, frame(middle))
        })
        .filter(|(_, (inside, side))| inside.abs() <= MODEL_REACH && side.abs() <= MODEL_REACH)
        .collect();
    let mut laid = 0;
    for (own, [a, b], centre) in edges {
        let (ka, kb) = (key(a), key(b));
        if count.get(&(ka.min(kb), ka.max(kb))).copied() != Some(1) {
            continue;
        }
        // (Not a wall's cap, nor a face that lies over other land: a roof, a bridge.)
        if (tops.contains(&ka) && tops.contains(&kb))
            || land
                .nearest(centre[0], centre[2], f64::MIN)
                .is_some_and(|lowest| centre[1] - lowest > OVER_LAND)
        {
            continue;
        }
        let places = [frame(a), frame(b)];
        if places
            .iter()
            .any(|(inside, side)| !(-ON_LINE..=REACH).contains(inside) || side.abs() >= OUT - LEAST)
        {
            continue;
        }
        let long = maths::hypot(b[0] - a[0], b[2] - a[2]);
        if long < 2.0 * SAME_PLACE {
            continue;
        }
        // The edge's normal out of its face, and the side of the route the edge lies on.
        let mut out = ((b[2] - a[2]) / long, -(b[0] - a[0]) / long);
        let mid = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        if out.0 * (centre[0] - mid[0]) + out.1 * (centre[2] - mid[2]) > 0.0 {
            out = (-out.0, -out.1);
        }
        let sign = if places[0].1 + places[1].1 > 0.0 {
            1.0
        } else {
            -1.0
        };
        if places[0].1 * places[1].1 < 0.0 || (out.0 * across.0 + out.1 * across.1) * sign < FACING
        {
            continue;
        }
        let middle = frame(mid);
        let model = (models.iter())
            .filter(|(_, (_, side))| side * sign > 0.0)
            .min_by(|x, y| {
                let far =
                    |m: &(usize, (f64, f64))| maths::hypot(m.1.0 - middle.0, m.1.1 - middle.1);
                far(x).total_cmp(&far(y))
            })
            .map(|m| m.0);
        let way = (across.0 * sign, across.1 * sign);
        let free = |p: Metres, t: f64| land.top(p[0] + way.0 * t, p[2] + way.1 * t).is_none();
        if land
            .top(mid[0] + out.0 * PROBE, mid[2] + out.1 * PROBE)
            .is_some()
            || !free(mid, PROBE)
        {
            continue;
        }
        // How far out the land may run from the edge's two ends: to `OUT` metres from the
        // route, and no further than the nearest land in the way of either end or the middle.
        let widest = places.map(|(_, side)| OUT - side.abs());
        // (Looked for from a little within the edge's ends: an end on the line would find
        // the road's own land, which ends there.)
        let within = |end: Metres| -> Metres {
            let t = (NUDGE / long).min(0.25);
            std::array::from_fn(|k| end[k] + (mid[k] - end[k]) * 2.0 * t)
        };
        let clear = [within(a), mid, within(b)]
            .into_iter()
            .map(|p| {
                let mut t = PROBE;
                while t < OUT && free(p, t) {
                    t += STEP;
                }
                if t < OUT { t - STEP - BEFORE } else { OUT }
            })
            .fold(f64::MAX, f64::min);
        let reach = widest.map(|w| w.min(clear));
        let furthest = reach[0].max(reach[1]);
        if furthest < LEAST {
            continue;
        }
        // How wide the land is across its way: the edge's part at a right angle to it.
        if ((b[0] - a[0]) * way.1 - (b[2] - a[2]) * way.0).abs() < NARROWEST {
            continue;
        }
        let pieces = if model.is_some() {
            1
        } else {
            (furthest / FACE).ceil() as usize
        };
        let template = model.unwrap_or(own);
        let at = |end: usize, piece: usize| -> Metres {
            let p = [a, b][end];
            let t = reach[end].max(0.0) * piece as f64 / pieces as f64;
            [p[0] + way.0 * t, p[1], p[2] + way.1 * t]
        };
        for piece in 0..pieces {
            lay(
                image,
                template,
                [
                    at(0, piece),
                    at(1, piece),
                    at(0, piece + 1),
                    at(1, piece + 1),
                ],
            );
            laid += 1;
        }
    }
    laid
}

/// Lays a level face made like face `template` over `corners` (two along an edge, then the two
/// beyond them), turned to lie the way up the template does: not driven on, lit at every
/// corner as the template is on the whole, with no light of the stage's lamps.
fn lay(image: &mut CourseImage, template: usize, mut corners: [Metres; 4]) {
    let template: FaceBytes = image.faces[template];
    let up = |c: &[Metres; 4]| {
        let (u, v) = (
            [c[1][0] - c[0][0], c[1][2] - c[0][2]],
            [c[2][0] - c[0][0], c[2][2] - c[0][2]],
        );
        u[1] * v[0] - u[0] * v[1]
    };
    let template_corners: [Metres; 4] = std::array::from_fn(|k| metres(image.corner(&template, k)));
    if up(&corners) * up(&template_corners) < 0.0 {
        corners = [corners[1], corners[0], corners[3], corners[2]];
    }
    let mut made = template;
    for (k, c) in corners.iter().enumerate() {
        image
            .points
            .push(c.map(|v| (v * f64::from(UNIT)).round() as i32));
        set_dword(&mut made, 4 + 4 * k, (image.points.len() - 1) as u32);
    }
    // What the file holds only for the game to work out: the normals.
    made[0x18..0x20].fill(0);
    made[0x30..0x40].fill(0);
    let mean = ((0..4).map(|k| u32::from(template[0x14 + k])).sum::<u32>() / 4) as u8;
    made[0x14..0x18].fill(mean);
    made[0x28..0x2C].fill(0);
    let bits = (switches(&made) | inspect::NOT_DRIVEN_ON) & !LAMP_LIT_BIT;
    made[2..4].copy_from_slice(&bits.to_le_bytes());
    image.faces.push(made);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE as FACE_BYTES, HEADER};

    /// A level quad of the stage's between two places across (x) and two along (z), at a
    /// height, in a picture.
    fn quad(image: &mut CourseImage, x: (f64, f64), z: (f64, f64), y: f64, picture: u8) {
        let mut face = [0u8; FACE_BYTES];
        face[1] = picture;
        face[0x14..0x18].copy_from_slice(&[200, 100, 200, 100]);
        for (k, (px, pz)) in [(x.0, z.0), (x.1, z.0), (x.0, z.1), (x.1, z.1)]
            .into_iter()
            .enumerate()
        {
            image
                .points
                .push([px, y, pz].map(|v| (v * f64::from(UNIT)).round() as i32));
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(face);
    }

    fn point(x: f64, z: f64) -> RoutePoint {
        RoutePoint {
            place: (x, z),
            height: 0.0,
            tangent: (0.0, 1.0),
        }
    }

    #[test]
    fn the_land_goes_on_from_its_open_edges_out_to_the_next_land_in_its_way() {
        // The route runs along z into the stage from the line at z = 0. The stage's land: a
        // road 8 m wide and a verge to 20 m on either side, for 16 m; beyond the right verge
        // (x < 0) another land lies 60 m out.
        let mut image = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        for z in [(0.0, 8.0), (8.0, 16.0)] {
            quad(&mut image, (-4.0, 4.0), z, 10.0, 1);
            quad(&mut image, (4.0, 20.0), z, 10.0, 2);
            quad(&mut image, (-20.0, -4.0), z, 12.0, 3);
        }
        quad(&mut image, (-80.0, -60.0), (0.0, 16.0), 30.0, 4);
        // A hedge at the left verge's far edge, 20 m out: two upright faces 2 m tall and a cap between
        // their tops, in a picture of its own.
        for x in [20.0, 21.0] {
            let mut face = [0u8; FACE_BYTES];
            face[1] = 9;
            for (k, (y, z)) in [(10.0, 0.0), (10.0, 16.0), (12.0, 0.0), (12.0, 16.0)]
                .into_iter()
                .enumerate()
            {
                image
                    .points
                    .push([x, y, z].map(|v: f64| (v * f64::from(UNIT)).round() as i32));
                set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
            }
            image.faces.push(face);
        }
        quad(&mut image, (20.0, 21.0), (0.0, 16.0), 12.0, 9);
        let stage = image.faces.len();
        let laid = extend(
            &mut image,
            &point(0.0, 0.0),
            &point(0.0, 8.0),
            |n| n >= stage,
            &[],
        );
        let corners =
            |f: &FaceBytes| -> Vec<Metres> { (0..4).map(|k| metres(image.corner(f, k))).collect() };
        let pictured = |picture: u8| -> Vec<&FaceBytes> {
            (image.faces[stage..].iter())
                .filter(|f| f[1] == picture)
                .collect()
        };
        let (left, right, far) = (pictured(2), pictured(3), pictured(4));
        // (Nothing goes on from the hedge's cap.)
        assert_eq!(laid, left.len() + right.len() + far.len());
        // On the left the land goes on in the verge's picture, at its height, from 20 m to
        // 140 m out: 15 faces of 8 m beside each of the two rows.
        assert_eq!(left.len(), 30);
        let xs = |faces: &[&FaceBytes]| {
            let all: Vec<f64> = (faces.iter().flat_map(|f| corners(f)).map(|p| p[0])).collect();
            (
                all.iter().copied().fold(f64::MAX, f64::min),
                all.iter().copied().fold(f64::MIN, f64::max),
            )
        };
        assert_eq!(xs(&left), (20.0, 140.0));
        for f in &left {
            assert!(corners(f).iter().all(|p| p[1] == 10.0));
            assert_eq!(f[0x14..0x18], [150; 4]);
            assert_ne!(switches(f) & inspect::NOT_DRIVEN_ON, 0);
        }
        // On the right it stops a metre short of the land that lies in its way, as near as
        // the places it is looked for at tell (2 m apart).
        let (furthest, nearest) = xs(&right);
        assert_eq!(nearest, -20.0);
        assert!((-59.0..=-56.0).contains(&furthest), "{furthest}");
        // That land goes on from its own far edge, at its own height.
        assert_eq!(xs(&far), (-140.0, -80.0));
        assert!(far.iter().flat_map(|f| corners(f)).all(|p| p[1] == 30.0));
        // No land is laid from the edges at the line or at the stretch's far end, nor from
        // the edges two of the stage's faces share.
        let zs: Vec<f64> = (image.faces[stage..].iter())
            .flat_map(corners)
            .map(|p| p[2])
            .collect();
        assert!(zs.iter().all(|z| (0.0..=16.0).contains(z)));
    }

    #[test]
    fn an_edge_that_runs_almost_along_the_way_out_gives_no_needle_of_land() {
        // The route runs along z; the stage's land is a quad from the route out to 20 m on its
        // right (x > 0), its outer edge slanting: `slant` metres along z over 0.4 m across. A
        // short slant looks away from the route only just, and land laid out from it would be a
        // face a hair wide and over a hundred metres long.
        let laid_with = |slant: f64| {
            let mut image = CourseImage {
                header: [0; HEADER],
                points: Vec::new(),
                faces: Vec::new(),
                origin: Vec::new(),
                pictures: Default::default(),
            };
            let mut face = [0u8; FACE_BYTES];
            face[1] = 5;
            face[0x14..0x18].copy_from_slice(&[200, 100, 200, 100]);
            // The corners in the order a quad names them: its outline runs 0, 1, 3, 2.
            for (k, (x, z)) in [
                (0.0, 2.0),
                (20.0, 2.0),
                (0.0, 2.0 + slant),
                (20.4, 2.0 + slant),
            ]
            .into_iter()
            .enumerate()
            {
                image
                    .points
                    .push([x, 10.0, z].map(|v: f64| (v * f64::from(UNIT)).round() as i32));
                set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
            }
            image.faces.push(face);
            extend(
                &mut image,
                &point(0.0, 0.0),
                &point(0.0, 8.0),
                |_| false,
                &[],
            )
        };
        assert_eq!(laid_with(0.15), 0);
        assert!(laid_with(1.5) > 0);
    }

    #[test]
    fn the_land_laid_on_is_made_like_the_builders_land_beside_the_road_one_face_from_each_edge() {
        // The stage's verge to 20 m on the left for two rows; before the line (z < 0) the
        // builder's land beside its road, 20 m to 100 m out, in a picture of its own.
        let mut image = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        for z in [(0.0, 8.0), (8.0, 16.0)] {
            quad(&mut image, (-4.0, 20.0), z, 10.0, 2);
        }
        let stage = image.faces.len();
        quad(&mut image, (20.0, 100.0), (-8.0, 0.0), 9.0, 7);
        let laid = extend(
            &mut image,
            &point(0.0, 0.0),
            &point(0.0, 8.0),
            |n| n >= stage,
            &[stage],
        );
        // One face from each row's edge on the left, out to 140 m, in the builder's picture
        // and at the edge's height; the right, where the builder has no land, as the stage's.
        let left: Vec<&FaceBytes> = (image.faces[stage + 1..].iter())
            .filter(|f| f[1] == 7)
            .collect();
        assert_eq!(left.len(), 2);
        assert_eq!(laid, 2 + 2 * 17);
        for f in left {
            let xs: Vec<f64> = (0..4).map(|k| metres(image.corner(f, k))[0]).collect();
            assert!(xs.iter().all(|x| *x == 20.0 || *x == 140.0), "{xs:?}");
            assert!((0..4).all(|k| metres(image.corner(f, k))[1] == 10.0));
        }
    }
}
