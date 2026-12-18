//! Seams at the joined lines closed. A stage cut at a joined line keeps its land up to the line,
//! with the shape it has there: a bank that rises from the road's edge, a ditch. The builder's
//! land begins at the line with a shape of its own, the stage's heights taken at its stations
//! only, so between two stations the two lands stand at different heights on the line and the
//! sky shows through the upright slit between them, from the road as the car drives up to the
//! line. `close` lays an upright face, drawn from both sides, between each open edge the stage's
//! land has at a line and the builder's land there (a skirt, pictured as the stage's face it
//! hangs from), and `sink_behind` brings the builder's land that runs on behind the line over
//! the stage's own down into it, so that it ends in the stage's land and not as a ledge over it.

use super::course::{CourseImage, FaceBytes, UNIT, dword, is_geometry, set_dword, switches};
use super::inspect::{self, Class, Metres, UPRIGHT_BELOW};
use super::land::Land;
use super::maths;
use super::profile::RoutePoint;
use crate::cheap::Map as HashMap;

/// How far a stage's open edge may lie from the line (metres into the stage; the cut takes whole
/// faces away where it does not clip them) and still be an edge of the seam.
const BEHIND_LINE: f64 = 8.0;
/// How far beyond the line (metres into the road) an edge of the seam may lie.
const BEYOND_LINE: f64 = 1.0;
/// How far to each side of the route's end the seam is closed, in metres.
const WIDTH: f64 = 150.0;
/// The least share of an edge's outward direction that looks out of the stage for the edge to be
/// one the road's land meets (an edge along the route is the side of the cut, not its end).
const FACING: f64 = 0.3;
/// The step between the places along an edge where the two lands are compared, in metres.
const STEP: f64 = 0.5;
/// Lands nearer than this (metres) are met: no skirt.
const MET: f64 = 0.05;
/// Lands further apart than this (metres) are two levels of land, not one seam.
const MOST: f64 = 4.0;
/// How far the builder's land's height may leave the straight line between a skirt's ends before
/// the skirt is cut in two, in metres.
const STRAIGHT: f64 = 0.06;
/// How far under the builder's land a skirt that hangs down to it ends, in metres.
const SINK: f64 = 0.15;
/// How far out of the stage, in metres, the builder's land is read against an edge, the first
/// place that has any: before the line, where the slit is seen from (on the line itself lie the
/// slivers other passes lay along the stage's edge, at its own height).
const BEFORE: [f64; 3] = [0.5, 0.25, 0.0];
/// How far into the stage, in metres, its land is read for another layer of it that the
/// builder's land meets (a marking laid over the road ends on the line a little over the road:
/// the road under it is what the builder's road meets).
const WITHIN: f64 = 0.2;
/// The kind bit of a face drawn from both sides.
const TWO_SIDED_KIND: u8 = 0x08;
/// How close, in metres, two places are to be one place.
const SAME_PLACE: f64 = 0.02;
/// How far under a stage's land (metres) the builder's land behind the line is laid.
const UNDER: f64 = 0.1;
/// The builder's land further over the stage's than this (metres) is another level of land.
const MOST_OVER: f64 = 3.0;
/// How far behind the line (metres) a point of the builder's lies to be behind it.
const BEHIND: f64 = 0.5;
/// How many times the faces sunk behind a line are looked at again for parts still over the
/// stage's land between their corners (`sink_behind`).
const HOLLOW_PASSES: usize = 4;

fn metres(p: [i32; 3]) -> Metres {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn units(p: Metres) -> [i32; 3] {
    p.map(|v| (v * f64::from(UNIT)).round() as i32)
}

type Key = [i64; 3];

fn key(p: Metres) -> Key {
    p.map(|v| (v / SAME_PLACE).round() as i64)
}

/// A face's point ids round its outline (a quad's run 0, 1, 3, 2), whether it lies level and its
/// class.
fn outline(image: &CourseImage, n: usize) -> Option<(Vec<usize>, bool, Class)> {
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
    let level = info.flatness.is_some_and(|f| f >= UPRIGHT_BELOW);
    if ids.len() == 4 {
        ids.swap(2, 3);
    }
    Some((ids, level, info.class))
}

/// The line's frame: a place's metres into the stage from the line and to its side.
struct Frame {
    origin: (f64, f64),
    inward: (f64, f64),
}

impl Frame {
    fn new(from: &RoutePoint, inward: &RoutePoint) -> Self {
        let (dx, dz) = (inward.place.0 - from.place.0, inward.place.1 - from.place.1);
        let length = maths::hypot(dx, dz).max(1e-9);
        Frame {
            origin: from.place,
            inward: (dx / length, dz / length),
        }
    }

    fn of(&self, p: Metres) -> (f64, f64) {
        let (rx, rz) = (p[0] - self.origin.0, p[2] - self.origin.1);
        (
            rx * self.inward.0 + rz * self.inward.1,
            rz * self.inward.0 - rx * self.inward.1,
        )
    }

    fn near(&self, p: Metres, behind: f64) -> bool {
        let (inside, side) = self.of(p);
        (-BEYOND_LINE..=behind).contains(&inside) && side.abs() <= WIDTH
    }
}

/// The two lands about a line: the stage's and the builder's level faces near it.
struct Lands {
    stage: Land,
    made: Land,
}

fn lands(image: &CourseImage, frame: &Frame, mine: &impl Fn(usize) -> bool) -> Lands {
    let mut both = Lands {
        stage: Land::default(),
        made: Land::default(),
    };
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if !corners
            .iter()
            .any(|&c| frame.near(metres(c), 2.0 * BEHIND_LINE))
        {
            continue;
        }
        if mine(n) {
            both.made.add_face(&corners);
        } else {
            both.stage.add_face(&corners);
        }
    }
    both
}

/// The builder's land's height against a place on a stage's edge: read a little before the
/// line, the layer nearest the edge's height. None where it has no land there, or where the
/// stage has land of its own within the line that the builder's meets.
fn made_at(both: &Lands, frame: &Frame, p: Metres) -> Option<f64> {
    let y = BEFORE.iter().find_map(|&out| {
        both.made.nearest(
            p[0] - frame.inward.0 * out,
            p[2] - frame.inward.1 * out,
            p[1],
        )
    })?;
    let own = both.stage.nearest(
        p[0] + frame.inward.0 * WITHIN,
        p[2] + frame.inward.1 * WITHIN,
        y,
    );
    own.is_none_or(|own| (own - y).abs() > MET).then_some(y)
}

/// Lays the skirts of the joined end `from` (looking away from `inward`): an upright face, drawn
/// from both sides, between each open edge of the stage's land at the line and the builder's
/// land there, wherever the two stand more than `MET` apart (and no more than `MOST`). A skirt
/// that hangs down ends `SINK` under the builder's land; one that stands up ends on it. The
/// faces are the builder's (not driven on), pictured and lit as the stage's face each hangs
/// from. Returns how many were laid.
pub fn close(
    image: &mut CourseImage,
    from: &RoutePoint,
    inward: &RoutePoint,
    mine: impl Fn(usize) -> bool,
) -> usize {
    let frame = Frame::new(from, inward);
    let both = lands(image, &frame, &mine);
    // The stage's level faces' edges near the line, and how many of its level faces share each.
    let mut count: HashMap<(Key, Key), usize> = HashMap::default();
    let mut edges: Vec<(usize, [Metres; 2], Metres)> = Vec::new();
    for n in 0..image.faces.len() {
        if mine(n) {
            continue;
        }
        let face = &image.faces[n];
        if !is_geometry(face)
            || !(0..4).any(|k| frame.near(metres(image.corner(face, k)), 2.0 * BEHIND_LINE))
        {
            continue;
        }
        let Some((ids, flat, _)) = outline(image, n) else {
            continue;
        };
        if !flat {
            continue;
        }
        let at: Vec<Metres> = ids.iter().map(|&id| metres(image.points[id])).collect();
        let centre: Metres =
            std::array::from_fn(|k| at.iter().map(|p| p[k]).sum::<f64>() / at.len() as f64);
        for k in 0..at.len() {
            let (a, b) = (at[k], at[(k + 1) % at.len()]);
            let (ka, kb) = (key(a), key(b));
            *count.entry((ka.min(kb), ka.max(kb))).or_default() += 1;
            edges.push((n, [a, b], centre));
        }
    }
    let mut laid = 0;
    for (template, [a, b], centre) in edges {
        let (ka, kb) = (key(a), key(b));
        if count.get(&(ka.min(kb), ka.max(kb))).copied() != Some(1) {
            continue;
        }
        if !frame.near(a, BEHIND_LINE) || !frame.near(b, BEHIND_LINE) {
            continue;
        }
        // The edge looks out of the stage: its face lies behind it.
        let long = maths::hypot(b[0] - a[0], b[2] - a[2]);
        if long < 2.0 * SAME_PLACE {
            continue;
        }
        let mut out = ((b[2] - a[2]) / long, -(b[0] - a[0]) / long);
        let mid = [(a[0] + b[0]) / 2.0, 0.0, (a[2] + b[2]) / 2.0];
        if out.0 * (centre[0] - mid[0]) + out.1 * (centre[2] - mid[2]) > 0.0 {
            out = (-out.0, -out.1);
        }
        if -(out.0 * frame.inward.0 + out.1 * frame.inward.1) < FACING {
            continue;
        }
        // The builder's land against the edge, place by place: how far over the edge it stands.
        let steps = ((long / STEP).ceil() as usize).max(1);
        let place = |i: usize| -> Metres {
            let t = i as f64 / steps as f64;
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
        };
        let over: Vec<Option<f64>> = (0..=steps)
            .map(|i| {
                let p = place(i);
                made_at(&both, &frame, p)
                    .map(|y| y - p[1])
                    .filter(|d| d.abs() <= MOST)
            })
            .collect();
        let mut i = 0;
        while i < steps {
            let Some(first) = over[i] else {
                i += 1;
                continue;
            };
            // The longest piece from here over which the builder's land runs straight and stays
            // on one side of the edge.
            let mut j = i;
            while j < steps {
                let Some(next) = over[j + 1] else {
                    break;
                };
                if j + 1 > i + 1 {
                    let span = (j + 1 - i) as f64;
                    let straight = (i + 1..=j).all(|m| {
                        let line = first + (next - first) * (m - i) as f64 / span;
                        over[m].is_some_and(|d| (d - line).abs() <= STRAIGHT)
                    });
                    if !straight {
                        break;
                    }
                }
                if first * next < -MET * MET {
                    // The lands cross within this step: the piece ends on the edge.
                    j += 1;
                    break;
                }
                j += 1;
            }
            if j == i {
                i += 1;
                continue;
            }
            let last = over[j].unwrap_or(0.0);
            // (Across a crossing the piece is a triangle on the side its start is on.)
            let last = if first * last < 0.0 { 0.0 } else { last };
            if first.abs().max(last.abs()) > MET {
                let end = |p: Metres, d: f64| -> Metres {
                    let sink = if d < -MET { SINK } else { 0.0 };
                    [p[0], p[1] + d - sink, p[2]]
                };
                let (p, q) = (place(i), place(j));
                let mut ring = vec![p, q];
                if last.abs() > MET {
                    ring.push(end(q, last));
                }
                if first.abs() > MET {
                    ring.push(end(p, first));
                }
                if ring.len() >= 3 {
                    lay(image, template, &ring);
                    laid += 1;
                }
            }
            i = j;
        }
    }
    laid
}

/// Lays an upright face with the corners `ring` (three or four, in turn round it), made like
/// face `template`: drawn from both sides, its back lit as its front, not driven on.
fn lay(image: &mut CourseImage, template: usize, ring: &[Metres]) {
    let mut face: FaceBytes = image.faces[template];
    let ids: Vec<usize> = ring
        .iter()
        .map(|&p| {
            image.points.push(units(p));
            image.points.len() - 1
        })
        .collect();
    let order = if ids.len() == 4 {
        [ids[0], ids[1], ids[3], ids[2]]
    } else {
        [ids[0], ids[1], ids[2], ids[2]]
    };
    for (k, id) in order.into_iter().enumerate() {
        set_dword(&mut face, 4 + 4 * k, id as u32);
    }
    face[0x18..0x20].fill(0);
    face[0x30..0x40].fill(0);
    face[0] |= TWO_SIDED_KIND;
    face.copy_within(0x14..0x18, 0x28);
    let bits = switches(&face) | inspect::NOT_DRIVEN_ON;
    face[2..4].copy_from_slice(&bits.to_le_bytes());
    image.faces.push(face);
}

/// Brings the builder's land that runs on behind the joined end `from` (looking away from
/// `inward`) over the stage's own land down into it: each point of the builder's that lies more
/// than `BEHIND` behind the line and over the stage's land there, by no more than `MOST_OVER`,
/// is laid `UNDER` under the stage's surface. The builder's land then ends in the stage's land,
/// not as a ledge over it with the sky under its edge. Only points that no face of a stage
/// uses, and no face of the builder's that reaches before the line, move. Returns how many did.
pub fn sink_behind(
    image: &mut CourseImage,
    from: &RoutePoint,
    inward: &RoutePoint,
    mine: impl Fn(usize) -> bool,
) -> usize {
    let frame = Frame::new(from, inward);
    let both = lands(image, &frame, &mine);
    let mut movable = vec![false; image.points.len()];
    let mut fixed = vec![false; image.points.len()];
    for n in 0..image.faces.len() {
        let face = &image.faces[n];
        if !is_geometry(face) {
            continue;
        }
        let ids: Vec<usize> = (0..4)
            .map(|k| dword(face, 4 + 4 * k) as usize)
            .filter(|&id| id < image.points.len())
            .collect();
        let behind = |id: usize| {
            let (inside, side) = frame.of(metres(image.points[id]));
            (BEHIND..=2.0 * BEHIND_LINE).contains(&inside) && side.abs() <= WIDTH
        };
        if !mine(n) {
            for id in ids {
                fixed[id] = true;
            }
            continue;
        }
        // (A face of the builder's with a corner before the line is the road's own last row:
        // its corners behind the line are the seam's, left where they are.)
        let whole = ids
            .iter()
            .all(|&id| frame.of(metres(image.points[id])).0 >= -SAME_PLACE);
        for id in ids {
            if whole && behind(id) {
                movable[id] = true;
            } else {
                fixed[id] = true;
            }
        }
    }
    let mut moved = 0;
    for id in 0..image.points.len() {
        if !movable[id] || fixed[id] {
            continue;
        }
        let p = metres(image.points[id]);
        let Some(top) = both.stage.nearest(p[0], p[2], p[1]) else {
            continue;
        };
        if p[1] > top - UNDER && p[1] - top <= MOST_OVER {
            image.points[id][1] = ((top - UNDER) * f64::from(UNIT)).round() as i32;
            moved += 1;
        }
    }
    // A face may still lie over the stage's land between its corners, where that land is
    // hollow under it (the foot of a bank, a ditch): its corners that may move go further down
    // until the middles of its triangles and of their sides are under the stage's land too.
    let free = |id: usize| movable[id] && !fixed[id];
    let mut lowered = vec![0.0f64; image.points.len()];
    for _ in 0..HOLLOW_PASSES {
        let mut lower = vec![0.0f64; image.points.len()];
        for face in &image.faces {
            let ids: Vec<usize> = (0..4)
                .map(|k| dword(face, 4 + 4 * k) as usize)
                .filter(|&id| id < image.points.len())
                .collect();
            if !is_geometry(face) || ids.len() < 3 || !ids.iter().any(|&id| free(id)) {
                continue;
            }
            let id_of = |k: usize| ids[k.min(ids.len() - 1)];
            let at = |k: usize| metres(image.points[id_of(k)]);
            let mut over = 0.0f64;
            for tri in [[0, 1, 2], [3, 2, 1]] {
                let p = tri.map(at);
                let centre = [0, 1, 2].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.0);
                // (The middle of a side between two corners that stay is where it is.)
                let sides = [(0, 1), (1, 2), (2, 0)]
                    .into_iter()
                    .filter(|&(a, b)| free(id_of(tri[a])) || free(id_of(tri[b])))
                    .map(|(a, b)| [0, 1, 2].map(|i| (p[a][i] + p[b][i]) / 2.0));
                for place in std::iter::once(centre).chain(sides) {
                    if let Some(top) = both.stage.nearest(place[0], place[2], place[1])
                        && place[1] - top <= MOST_OVER
                    {
                        over = over.max(place[1] - (top - UNDER));
                    }
                }
            }
            if over > MET {
                for &id in &ids {
                    if free(id) {
                        // (A middle moves by half of what one of its corners does, or a third.)
                        lower[id] = lower[id].max(2.0 * over);
                    }
                }
            }
        }
        if lower.iter().all(|&by| by <= 0.0) {
            break;
        }
        for (id, by) in lower.into_iter().enumerate() {
            let by = by.min(MOST_OVER - lowered[id]);
            if by > 0.0 {
                lowered[id] += by;
                image.points[id][1] -= (by * f64::from(UNIT)).round() as i32;
            }
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER};

    fn quad(image: &mut CourseImage, corners: [[f64; 3]; 4]) {
        let mut face = [0u8; FACE];
        // Land the car does not drive on.
        face[2] = 0x80;
        for (k, &c) in corners.iter().enumerate() {
            image.points.push(units(c));
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(face);
    }

    /// The stage's land east of the line x = 0 (the stage lies towards +x), over z from 0 to 8:
    /// a bank that rises from height 1 at z = 0 to `1 + bank` at z = 4 and stays there. The
    /// builder's land west of the line rises evenly from 1 at z = 0 to `1 + made` at z = 8, and
    /// runs on `under` metres behind the line.
    fn scene(bank: f64, made: f64, under: f64) -> (CourseImage, usize) {
        let mut image = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        quad(
            &mut image,
            [
                [0.0, 1.0, 0.0],
                [8.0, 1.0, 0.0],
                [0.0, 1.0 + bank, 4.0],
                [8.0, 1.0 + bank, 4.0],
            ],
        );
        quad(
            &mut image,
            [
                [0.0, 1.0 + bank, 4.0],
                [8.0, 1.0 + bank, 4.0],
                [0.0, 1.0 + bank, 8.0],
                [8.0, 1.0 + bank, 8.0],
            ],
        );
        let stage = image.faces.len();
        quad(
            &mut image,
            [
                [-8.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [-8.0, 1.0 + made, 8.0],
                [0.0, 1.0 + made, 8.0],
            ],
        );
        if under > 0.0 {
            quad(
                &mut image,
                [
                    [0.0, 1.0, 0.0],
                    [under, 1.0, 0.0],
                    [0.0, 1.0 + made, 8.0],
                    [under, 1.0 + made, 8.0],
                ],
            );
        }
        (image, stage)
    }

    fn line() -> (RoutePoint, RoutePoint) {
        let point = |x: f64| RoutePoint {
            place: (x, 0.0),
            height: 1.0,
            tangent: (1.0, 0.0),
        };
        (point(0.0), point(8.0))
    }

    fn heights(image: &CourseImage, n: usize) -> Vec<Metres> {
        (0..4)
            .map(|k| metres(image.corner(&image.faces[n], k)))
            .collect()
    }

    #[test]
    fn a_bank_over_the_roads_land_gets_skirts_down_to_it() {
        // The bank stands 2 m up at z = 4 where the builder's land is 1 m up: a slit 1 m tall.
        let (mut image, stage) = scene(2.0, 2.0, 0.0);
        let before = image.faces.len();
        let (from, inward) = line();
        let laid = close(&mut image, &from, &inward, |n| n >= stage);
        assert!(laid >= 2, "{laid}");
        assert_eq!(image.faces.len(), before + laid);
        for n in before..image.faces.len() {
            let face = &image.faces[n];
            assert_ne!(face[0] & TWO_SIDED_KIND, 0);
            assert_ne!(switches(face) & inspect::NOT_DRIVEN_ON, 0);
            // Every corner on the line, and the skirt between the stage's edge and under the
            // builder's land.
            for c in heights(&image, n) {
                assert!(c[0].abs() < 1e-3, "{c:?}");
                let (bank, made) = (1.0 + (c[2] / 4.0).min(1.0) * 2.0, 1.0 + c[2] / 8.0 * 2.0);
                assert!(c[1] <= bank + 1e-3 && c[1] >= made - SINK - 1e-3, "{c:?}");
            }
        }
        // The slit at the bank's top (z = 4) is closed from the bank down under the land.
        let tall = (before..image.faces.len())
            .flat_map(|n| heights(&image, n))
            .filter(|c| (c[2] - 4.0).abs() < 1e-3)
            .map(|c| c[1])
            .fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        assert!(
            (tall.1 - 3.0).abs() < 1e-3 && (tall.0 - (2.0 - SINK)).abs() < 1e-3,
            "{tall:?}"
        );
    }

    #[test]
    fn lands_that_meet_get_no_skirt() {
        // A level stage and level land of the builder's at one height.
        let (mut image, stage) = scene(0.0, 0.0, 0.0);
        let (from, inward) = line();
        assert_eq!(close(&mut image, &from, &inward, |n| n >= stage), 0);
    }

    #[test]
    fn land_of_the_builders_over_the_stages_stands_on_a_skirt() {
        // The stage level at 1, the builder's land rising to 2 at z = 8: the skirt stands from
        // the stage's edge up to the builder's land.
        let (mut image, stage) = scene(0.0, 1.0, 0.0);
        let before = image.faces.len();
        let (from, inward) = line();
        let laid = close(&mut image, &from, &inward, |n| n >= stage);
        assert!(laid >= 1);
        let top = (before..image.faces.len())
            .flat_map(|n| heights(&image, n))
            .map(|c| c[1])
            .fold(f64::MIN, f64::max);
        assert!((top - 2.0).abs() < 1e-3, "{top}");
    }

    #[test]
    fn a_marking_laid_over_the_stages_land_gets_no_skirt() {
        // Level lands that meet, and a marking of the stage's 0.2 m over its land at the line.
        let (mut image, stage) = scene(0.0, 0.0, 0.0);
        let mut marked = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        quad(
            &mut marked,
            [
                [0.0, 1.2, 2.0],
                [0.5, 1.2, 2.0],
                [0.0, 1.2, 6.0],
                [0.5, 1.2, 6.0],
            ],
        );
        let shift = marked.points.len() as u32;
        for face in &mut image.faces {
            for k in 0..4 {
                let id = dword(face, 4 + 4 * k);
                set_dword(face, 4 + 4 * k, id + shift);
            }
        }
        marked.points.append(&mut image.points);
        marked.faces.append(&mut image.faces);
        let (from, inward) = line();
        assert_eq!(close(&mut marked, &from, &inward, |n| n > stage), 0);
    }

    #[test]
    fn a_stages_inner_edges_get_no_skirt() {
        // The edge between the bank's two faces is shared: only the edges on the line count,
        // and the edges at the sides of the land look along the route.
        let (mut image, stage) = scene(2.0, 2.0, 0.0);
        let (from, inward) = line();
        close(&mut image, &from, &inward, |n| n >= stage);
        for n in stage + 1..image.faces.len() {
            assert!(heights(&image, n).iter().all(|c| c[0].abs() < 1e-3));
        }
    }

    #[test]
    fn land_behind_the_line_over_the_stages_sinks_into_it() {
        // The builder's land runs 6 m on behind the line, 1 m over the level stage at z = 8.
        let (mut image, stage) = scene(0.0, 1.0, 6.0);
        let (from, inward) = line();
        let moved = sink_behind(&mut image, &from, &inward, |n| n >= stage);
        assert_eq!(moved, 2);
        let far = heights(&image, stage + 1);
        // Its corners on the line stay; those behind lie under the stage's land, far enough
        // for the middle of the face (held up by the corner on the line that stands a metre
        // over the stage's land) to lie under it too, and no further than `MOST_OVER`.
        assert!((far[2][1] - 2.0).abs() < 1e-3);
        for corner in [far[1], far[3]] {
            assert!(corner[1] <= 1.0 - UNDER + 1e-3, "{far:?}");
            assert!(corner[1] >= 1.0 - UNDER - MOST_OVER - 1e-3, "{far:?}");
        }
        let middle = (far[1][1] + far[2][1] + far[3][1]) / 3.0;
        assert!(middle <= 1.0 - UNDER + MET, "{far:?}");
        // The road's own last row is not moved.
        assert!((heights(&image, stage)[3][1] - 2.0).abs() < 1e-3);
    }

    #[test]
    fn land_behind_the_line_sinks_into_a_hollow_of_the_stages_between_its_corners() {
        // The stage's land falls from 1 at z = 0 to 0 at z = 4 and is level from there (the
        // foot of a bank); the builder's falls evenly from 1 at z = 0 to 0 at z = 8 and runs
        // 6 m on behind the line: its corners there lie on the stage's land, its middle half
        // a metre over the hollow.
        let (mut image, stage) = scene(-1.0, -1.0, 6.0);
        let (from, inward) = line();
        assert!(sink_behind(&mut image, &from, &inward, |n| n >= stage) > 0);
        let far = heights(&image, stage + 1);
        let stage_up = |z: f64| (1.0 - z / 4.0).max(0.0);
        // The corners on the line stay; the middles of the face's two triangles lie under
        // the stage's land, as its corners behind the line do.
        assert!(
            (far[0][1] - 1.0).abs() < 1e-3 && far[2][1].abs() < 1e-3,
            "{far:?}"
        );
        for corner in [far[1], far[3]] {
            assert!(corner[1] <= stage_up(corner[2]) - UNDER + 1e-3, "{far:?}");
        }
        for tri in [[0, 1, 2], [3, 2, 1]] {
            let up = tri.iter().map(|&k| far[k][1]).sum::<f64>() / 3.0;
            let z = tri.iter().map(|&k| far[k][2]).sum::<f64>() / 3.0;
            assert!(
                up <= stage_up(z) - UNDER + MET,
                "{tri:?}: {up} at {z} {far:?}"
            );
        }
    }
}
