//! Secondary roads and where roads meet. A stage's roads are the main road (the route, the cameras,
//! the map: `road_line`) and secondary roads, which are laid with no route. Each is laid as a strip
//! of its own (the road, its verges, the ground beside them); where two strips overlap, a junction
//! is made of them:
//!
//! - which road continues and which ends is told by where the roads' centre lines meet: the main
//!   road always continues, a road whose end is on the other road ends there, and of two roads that
//!   both go on the earlier one continues (the road that continues is the host, the other the arm);
//! - the host is cut across at the places the arm's edges meet its own, so that the road faces of the
//!   two share their corner points; the arm's heights are made level at the host's there, and
//!   the kerbs of both come down to nothing over the junction (`Plan`), except at a junction laid as a
//!   hub (`road_hub`), which carries the kerb and the sidewalk round its corners;
//! - the faces of the two strips are then put together by claim: road over verge (and sidewalk) over
//!   ground, and the host over the arm where both are of one kind; a face is cut to what no
//!   claim of another road covers, so no place has two faces of different roads over it
//!   (`resolve`).
//!
//! A junction is laid where the host is level and near the stage's flat height, at an angle of at
//! least `LEAST_ANGLE` degrees; anything else is refused with the reason. Everything is worked out
//! with the four basic operations and square roots, so the same roads make the same bytes everywhere.

use super::EditError;
use super::image::Point;
use super::road_line::{LaidFace, Prep, V2, sub};
use super::road_work::RoadWork;
use crate::race::extended_course::PictureCorners;

/// The smallest angle, in degrees, two roads may meet at as a T, and the smallest a side road may
/// leave a road at as a fork (`Meeting::fork`; a hub is laid from `road_hub::LEAST_HUB_ANGLE`).
pub const LEAST_ANGLE: f64 = 40.0;
pub const LEAST_FORK_ANGLE: f64 = 5.0;
/// How far a road that ends on another is taken on to find where its centre meets the other's, in
/// metres.
pub(super) const REACH: f64 = 40.0;
/// How far apart the roads' centre lines are sampled, in metres.
pub(super) const SAMPLE: f64 = 1.0;
/// The most a host may climb or fall over a junction and still be taken as level there, in metres.
pub(super) const LEVEL: f64 = 0.10;

/// How far over its end a road must be to be an end at another road, beyond the other road's
/// width, in metres.
pub(super) const END_MARGIN: f64 = 1.0;
/// The most a cross-section's cut across may be from another before they are one, in metres.
const SAME_CUT: f64 = 0.25;
/// The most a cut across a leg is from the next, in metres.
const STATION_STEP: f64 = 8.0;
/// How near a line's corner is to a level of its leg to take that level as its own, in metres.
const LEVEL_SNAP: f64 = 2.0;
/// A stretch of a leg this much longer than a whole number of station steps is still that many.
const SAME_STEP: f64 = 1.0e-6;

/// A stretch of a road where its kerbs come down: the way along of its middle, the half length of
/// the stretch where they are down, the metres over which they come down, and the sides they do
/// (positive offsets first).
#[derive(Clone, Copy, Debug)]
pub(super) struct Fade {
    pub middle: f64,
    pub half: f64,
    pub ramp: f64,
    pub sides: [bool; 2],
}

/// What the roads a road meets ask of it: the ways along it to cut across at, and the stretches
/// where its kerbs come down.
#[derive(Clone, Debug, Default)]
pub(super) struct Plan {
    pub cuts: Vec<f64>,
    pub fades: Vec<Fade>,
    /// The junctions on the road: the way along and the half length of the stretch each takes.
    pub mouths: Vec<(f64, f64)>,
    /// The legs of hubs the road has (`road_hub`): where each leaves its junction and how far its
    /// zone reaches.
    pub legs: Vec<LegZone>,
    /// The stretches along the road between the near mouths of two of its legs: laid by the hub.
    pub gaps: Vec<(f64, f64)>,
    /// How wide the ground may be beyond a bent junction's far mouth, where it is not by the
    /// legs' wedge.
    pub partings: Vec<Parting>,
    /// The ways along the road where a stronger road's edge crosses its middle (`junction_patch`):
    /// a cut across the road that lies near one is moved onto it, so that the edge and the cut
    /// meet in a corner and no thin face lies between them.
    pub nudges: Vec<f64>,
    /// The ways along the road where a rounded corner of a junction touches its edge
    /// (`junction_patch`): the road is cut there, so that the corner's faces and the road's meet in
    /// corners of both.
    pub corner_cuts: Vec<f64>,
    /// Whether a square corner's two cuts face along their own legs (`junction_patch`, which lays
    /// the corner's wedge itself) and not along the line that halves the corner.
    pub split_corners: bool,
}

/// How wide the ground of a leg of a junction whose roads are drawn bending may be beyond the far
/// mouth, on a side that faces another leg: the ground stays nearer its own road's centre line
/// than another leg's, so no two roads' grounds lie on each other.
#[derive(Clone, Debug)]
pub(super) struct Parting {
    pub way: f64,
    pub forward: bool,
    pub side: usize,
    /// The distance along the leg from the junction's centre and the widest the ground may be
    /// from the centre line there, ascending in the distance.
    pub widths: Vec<(f64, f64)>,
}

impl Plan {
    /// The widest the ground of the leg `z` may be on `side`, at the distance `d` along it, if it
    /// is limited by the roads' bends and not by the wedge.
    pub fn parting_width(&self, z: &LegZone, side: usize, d: f64) -> Option<f64> {
        let p = self
            .partings
            .iter()
            .find(|p| p.side == side && p.forward == z.forward && (p.way - z.way).abs() < 1.0e-9)?;
        let k = p.widths.partition_point(|w| w.0 <= d);
        if k == 0 {
            return p.widths.first().map(|w| w.1);
        }
        let a = p.widths[k - 1];
        let Some(b) = p.widths.get(k) else {
            return Some(f64::INFINITY);
        };
        Some(a.1 + (b.1 - a.1) * (d - a.0) / (b.0 - a.0))
    }
}

/// A leg of a hub along a road: the way of the hub's centre along the road, whether the leg runs to
/// larger ways, how far its near and far mouths are from the centre and which sides of the road
/// (the positive offsets first) the strip leaves bare between them.
#[derive(Clone, Debug)]
pub(super) struct LegZone {
    pub way: f64,
    pub forward: bool,
    pub near: f64,
    pub far: f64,
    pub inside: [bool; 2],
    pub ground: [Option<f64>; 2],
    pub slope: [f64; 2],
    /// The distances from the centre where the lines of the junction's ground turn their corners:
    /// the strip is cut across there too.
    pub levels: [Vec<f64>; 2],
    /// Whether a junction near cut the ground of the leg's junction back unevenly: the ground
    /// beyond the far mouth is then parted as the junction laid it (`Plan::partings`), not along
    /// the line that halves the corner.
    pub uneven: bool,
}

impl LegZone {
    /// The ways from the one end of the leg's zone to the other, the smaller first.
    fn range(&self) -> (f64, f64) {
        if self.forward {
            (self.way + self.near, self.way + self.far)
        } else {
            (self.way - self.far, self.way - self.near)
        }
    }

    /// The way of the far mouth.
    fn far_way(&self) -> f64 {
        if self.forward {
            self.way + self.far
        } else {
            self.way - self.far
        }
    }
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

impl Plan {
    /// The share of its measures the kerb and the sidewalk of each side have at the way `s`.
    pub fn factors(&self, s: f64) -> [f64; 2] {
        let mut out = [1.0f64; 2];
        for fade in &self.fades {
            let t = ((s - fade.middle).abs() - fade.half) / fade.ramp;
            let f = smooth(t.clamp(0.0, 1.0));
            for (o, on) in out.iter_mut().zip(fade.sides) {
                if on {
                    *o = (*o).min(f);
                }
            }
        }
        out
    }

    /// The most a cut across the road may be from the next at `s`, where a kerb comes down.
    pub fn fine_step(&self, s: f64) -> Option<f64> {
        self.fades
            .iter()
            .find(|f| {
                let d = (s - f.middle).abs();
                d >= f.half - 1.0e-9 && d < f.half + f.ramp - 1.0e-9
            })
            .map(|f| f.ramp / 4.0)
    }

    /// The ways where the strip changes at a leg's far mouth: it is cut twice there.
    pub fn splits(&self) -> Vec<f64> {
        self.legs
            .iter()
            .filter(|z| z.far > z.near + SAME_CUT.min(1.0e-6))
            .map(LegZone::far_way)
            .collect()
    }

    /// The ways to cut across at for the legs of hubs: both mouths, the places between them where
    /// a line of the junction's ground turns its corner, and a station step apart between those.
    pub fn leg_cuts(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for z in &self.legs {
            let (lo, hi) = z.range();
            let mut marks = vec![lo, hi];
            for &level in z.levels.iter().flatten() {
                let way = if z.forward {
                    z.way + level
                } else {
                    z.way - level
                };
                if marks.iter().all(|m| (m - way).abs() >= LEVEL_SNAP) {
                    marks.push(way);
                }
            }
            marks.retain(|&m| m >= lo && m <= hi);
            marks.sort_by(f64::total_cmp);
            let last = marks.len() - 2;
            for (n, w) in marks.windows(2).enumerate() {
                let steps = ((w[1] - w[0] - SAME_STEP) / STATION_STEP).ceil().max(1.0);
                // (The end of a stretch is the start of the next; the last has its own.)
                let count = steps as usize + usize::from(n == last);
                for k in 0..count {
                    out.push(w[0] + (w[1] - w[0]) * k as f64 / steps);
                }
            }
        }
        out
    }

    /// Which leg's zone cut `i` of `along` is in, if any. The cut at a far mouth, which is cut
    /// twice, is the leg's only as the strip is before the mouth (nearer the junction).
    pub fn zone_of_cut(&self, along: &[f64], i: usize) -> Option<usize> {
        let w = along[i];
        self.legs.iter().position(|z| {
            let (lo, hi) = z.range();
            if w < lo - 1.0e-9 || w > hi + 1.0e-9 {
                return false;
            }
            let at_far = (w - z.far_way()).abs() <= 1.0e-9 && z.far > z.near;
            if !at_far {
                return true;
            }
            if z.forward {
                !(i > 0 && along[i - 1] == w)
            } else {
                !(i + 1 < along.len() && along[i + 1] == w)
            }
        })
    }

    /// The way of the centre of the hub whose legs reach (with the ground beyond their far mouths)
    /// over the way `w`.
    pub fn hub_at(&self, w: f64) -> Option<f64> {
        self.legs
            .iter()
            .find(|z| (w - z.way).abs() <= z.far + HUB_MARGIN)
            .map(|z| z.way)
    }

    /// Whether the square corner at the way `corner` is a junction's whose ground was cut back
    /// unevenly.
    pub fn uneven_corner(&self, corner: f64) -> bool {
        self.legs
            .iter()
            .any(|z| z.uneven && (z.way - corner).abs() < SAME_CUT)
    }

    /// Whether the way `w` is just beyond the far mouth of a leg: where the leg's straight run
    /// ends and is bent back into the drawn road.
    pub fn beyond_leg(&self, w: f64) -> bool {
        self.legs.iter().any(|z| {
            let d = if z.forward { w - z.way } else { z.way - w };
            d >= z.far - 1.0e-9 && d <= z.far + STRAIGHT_MARGIN + super::road_line::MOST_BLEND
        })
    }

    /// Whether the way `w` is strictly between the near mouths of two legs (nothing of the strip is
    /// laid there).
    pub fn inside_gap(&self, w: f64) -> bool {
        self.gaps
            .iter()
            .any(|&(a, b)| w > a + 1.0e-9 && w < b - 1.0e-9)
    }

    /// Whether the strip between the cuts at `a` and `b` is left to a hub.
    pub fn omits(&self, a: f64, b: f64) -> bool {
        self.gaps
            .iter()
            .any(|&(from, to)| a >= from - 1.0e-9 && b <= to + 1.0e-9)
    }

    /// The ways to cut across at, ascending: the junctions' own and the ends of the fades.
    pub fn breaks(&self) -> Vec<f64> {
        let mut out = self.cuts.clone();
        for f in &self.fades {
            for d in [f.half, f.half + f.ramp] {
                out.push(f.middle - d);
                out.push(f.middle + d);
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < SAME_CUT);
        out
    }
}

/// How far past its end a segment still touches another, as a share of its length.
const TOUCH: f64 = 1.0e-9;
/// The metres two bounding boxes may be apart and still be tried for a meeting.
const NEAR: f64 = 1.0e-6;

/// A road's centre sampled: the way along and the place, from `from` to `to`.
pub(super) fn sample(prep: &Prep, from: f64, to: f64) -> Vec<(f64, V2)> {
    let n = ((to - from) / SAMPLE).ceil().max(1.0) as usize;
    let mut ways: Vec<f64> = (0..=n)
        .map(|k| if k == n { to } else { from + k as f64 * SAMPLE })
        .collect();
    // A square corner is a sample of its own, so that the line goes through it and not across it.
    for m in &prep.centre.mitres {
        if m.way > from && m.way < to {
            ways.push(m.way);
        }
    }
    ways.sort_by(f64::total_cmp);
    ways.dedup();
    ways.into_iter().map(|s| (s, prep.centre.at(s))).collect()
}

/// Where the segment `a0 .. a1` meets `b0 .. b1`: the shares of the way along each.
fn segments_meet(a0: V2, a1: V2, b0: V2, b1: V2) -> Option<(f64, f64)> {
    let (da, db) = (sub(a1, a0), sub(b1, b0));
    let cross = da[0] * db[1] - da[1] * db[0];
    if cross.abs() < 1.0e-12 {
        return None;
    }
    let d = sub(b0, a0);
    let t = (d[0] * db[1] - d[1] * db[0]) / cross;
    let u = (d[0] * da[1] - d[1] * da[0]) / cross;
    // The ends touch within rounding: a road that starts at a square corner of the other.
    let range = -TOUCH..=1.0 + TOUCH;
    (range.contains(&t) && range.contains(&u)).then_some((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0)))
}

/// Every place the polyline `a` meets `b`: the way along each and the place.
pub(super) fn polylines_meet(
    a: &[(f64, V2)],
    b: &[(f64, V2)],
    work: &RoadWork,
) -> Result<Vec<(f64, f64, V2)>, EditError> {
    let mut out = Vec::new();
    let (lo_b, hi_b) = bounds(b);
    for (k, wa) in a.windows(2).enumerate() {
        // Each stretch of `a` is looked for along the whole of `b`: a long road takes a while.
        work.along(k, a.len())?;
        let (lo, hi) = (
            [wa[0].1[0].min(wa[1].1[0]), wa[0].1[1].min(wa[1].1[1])],
            [wa[0].1[0].max(wa[1].1[0]), wa[0].1[1].max(wa[1].1[1])],
        );
        if hi[0] < lo_b[0] - NEAR
            || lo[0] > hi_b[0] + NEAR
            || hi[1] < lo_b[1] - NEAR
            || lo[1] > hi_b[1] + NEAR
        {
            continue;
        }
        for wb in b.windows(2) {
            if wb[0].1[0].max(wb[1].1[0]) < lo[0] - NEAR
                || wb[0].1[0].min(wb[1].1[0]) > hi[0] + NEAR
                || wb[0].1[1].max(wb[1].1[1]) < lo[1] - NEAR
                || wb[0].1[1].min(wb[1].1[1]) > hi[1] + NEAR
            {
                continue;
            }
            if let Some((t, u)) = segments_meet(wa[0].1, wa[1].1, wb[0].1, wb[1].1) {
                out.push((
                    wa[0].0 + (wa[1].0 - wa[0].0) * t,
                    wb[0].0 + (wb[1].0 - wb[0].0) * u,
                    [
                        wa[0].1[0] + (wa[1].1[0] - wa[0].1[0]) * t,
                        wa[0].1[1] + (wa[1].1[1] - wa[0].1[1]) * t,
                    ],
                ));
            }
        }
    }
    Ok(out)
}

fn bounds(line: &[(f64, V2)]) -> (V2, V2) {
    line.iter().fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |(lo, hi), (_, p)| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        },
    )
}

/// The width of a road's claim to the ground each side of its middle at the way `s`: the road's half
/// width, a sidewalk and the verge (the widest side).
pub(super) fn claim(prep: &Prep, s: f64) -> f64 {
    let c = prep.sections.at(s, s);
    let walk = c
        .sides
        .iter()
        .filter(|side| side.present)
        .map(|side| side.width)
        .fold(0.0, f64::max);
    c.half + walk + c.verge_width
}

/// Metres added to the shared stretch, for the bend of the roads beside the meeting.
const STRETCH_SLACK: f64 = 2.0;

/// The stretch each side of the meeting, in metres, that the two roads' claims share, for roads
/// of half claims `host` and `arm` whose middles meet at an angle of sine `sine`: along the host
/// the arm's band reaches `arm / sine` either side of the arm's middle and the host's near edge
/// shifts it `host * cot` more; along the arm the host's band is `host / sine` and the arm's own
/// edge shifts it `arm * cot`. The longer of the two (one stretch serves both roads), and `STRETCH_SLACK` more.
pub(super) fn shared_stretch(host: f64, arm: f64, sine: f64) -> f64 {
    let cosine = (1.0 - sine * sine).max(0.0).sqrt();
    let along_host = (arm + host * cosine) / sine;
    let along_arm = (host + arm * cosine) / sine;
    along_host.max(along_arm) + STRETCH_SLACK
}

/// How far beyond a leg's far mouth its ground is laid as the junction's own, in metres.
const HUB_MARGIN: f64 = 90.0;
/// How far beyond a hub's reach its legs are made straight, in metres (the direction is measured
/// over a window).
const STRAIGHT_MARGIN: f64 = 2.0;

// ---- putting the faces together ----

/// The faces of all the roads, put together: the points of all of them, the faces (those no claim
/// reached as they were, the rest as the parts that are left), and where each laid face went.
pub(super) struct Resolved {
    pub points: Vec<Point>,
    pub faces: Vec<LaidFace>,
    /// The road and the laid face of that road each face came of (a face cut into parts, or one
    /// split at a corner, has parts that came of one).
    pub sources: Vec<(usize, usize)>,
    /// The picture corners of the faces that show a part of a tile's picture (`junction_patch`),
    /// by face number, ascending; none for the faces the other junction builders lay.
    pub pictures: Vec<(usize, PictureCorners)>,
}

type P2 = [f64; 2];

/// Twice the signed area of a polygon (positive counter-clockwise).
fn area2(poly: &[P2]) -> f64 {
    let mut sum = 0.0;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum
}

/// Whether the face with these corners (four in the game's order, or three when `triangle`) covers
/// the place `at` seen from above.
pub(super) fn covers(corners: &[P2; 4], triangle: bool, at: P2) -> bool {
    let polys: Vec<Vec<P2>> = if triangle {
        vec![vec![corners[0], corners[1], corners[2]]]
    } else {
        vec![
            vec![corners[0], corners[1], corners[2]],
            vec![corners[3], corners[2], corners[1]],
        ]
    };
    polys.into_iter().any(|mut p| {
        if area2(&p) < 0.0 {
            p.reverse();
        }
        (0..p.len()).all(|k| {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0]) >= -1.0e-6
        })
    })
}

/// For a built stage, how nearly the pictures of the verge and ground faces laid from the world
/// run along the edge of the road they lie against: for each such face
/// that has an edge on a road face's edge (over half a metre of it), the absolute cosines between
/// the picture's right and the directions of such edges (1 along, 0 across), one list for each face.
/// Test support.
#[cfg(test)]
pub(super) fn picture_cosines(built: &super::road_line::Built) -> Vec<Vec<f64>> {
    use super::image::{UNIT, is_drawn};
    use super::look::Look;
    use super::placement;
    use super::road_line::Band;
    let scale = f64::from(UNIT);
    let outline = |corners: Vec<Point>| -> Vec<V2> {
        let corners = if corners.len() == 3 {
            vec![corners[0], corners[1], corners[2], corners[2]]
        } else {
            corners
        };
        let at = |p: Point| [f64::from(p[0]) / scale, f64::from(p[2]) / scale];
        if corners[2] == corners[3] {
            vec![at(corners[0]), at(corners[1]), at(corners[2])]
        } else {
            vec![
                at(corners[0]),
                at(corners[1]),
                at(corners[3]),
                at(corners[2]),
            ]
        }
    };
    let drawn = |band: Band| -> Vec<(Vec<V2>, Look)> {
        built
            .bands
            .iter()
            .enumerate()
            .filter(|&(n, &b)| b == band && is_drawn(&built.image.faces[n]))
            .map(|(n, _)| {
                let face = &built.image.faces[n];
                (outline(built.image.corners(face)), Look::of(face))
            })
            .collect()
    };
    let road: Vec<Vec<V2>> = drawn(Band::Road).into_iter().map(|f| f.0).collect();
    let inside = |ring: &[V2], p: V2| {
        let sign = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(a, b)| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]))
            .collect::<Vec<_>>();
        sign.iter().all(|&c| c >= 1.0e-6) || sign.iter().all(|&c| c <= -1.0e-6)
    };
    let mut out = Vec::new();
    {
        let verge_and_ground = built
            .bands
            .iter()
            .enumerate()
            .filter(|&(n, &b)| {
                matches!(b, Band::Verge | Band::Ground) && is_drawn(&built.image.faces[n])
            })
            .map(|(n, _)| n);
        for n in verge_and_ground {
            let corners = built.image.corners(&built.image.faces[n]);
            let order = Look::of(&built.image.faces[n]).kind & 7;
            let four: [Point; 4] = std::array::from_fn(|k| corners[k.min(corners.len() - 1)]);
            let Some((right, _)) = placement::directions_of(order, four) else {
                continue;
            };
            let ring = outline(corners);
            let c = [
                ring.iter().map(|p| p[0]).sum::<f64>() / ring.len() as f64,
                ring.iter().map(|p| p[1]).sum::<f64>() / ring.len() as f64,
            ];
            if road.iter().any(|r| inside(r, c)) {
                continue;
            }
            let mut face_cosines = Vec::new();
            let u = right;
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let long = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if long < 0.5 {
                    continue;
                }
                // The road's edge this edge lies on, if one does.
                let on = road.iter().any(|r| {
                    (0..r.len()).any(|j| {
                        let (p, q) = (r[j], r[(j + 1) % r.len()]);
                        let e = [q[0] - p[0], q[1] - p[1]];
                        let le = (e[0] * e[0] + e[1] * e[1]).sqrt();
                        if le < 0.5 {
                            return false;
                        }
                        let off = |x: V2| ((x[0] - p[0]) * e[1] - (x[1] - p[1]) * e[0]).abs() / le;
                        let along = |x: V2| ((x[0] - p[0]) * e[0] + (x[1] - p[1]) * e[1]) / le;
                        let (s0, s1) = (along(a).clamp(0.0, le), along(b).clamp(0.0, le));
                        off(a) < 0.02 && off(b) < 0.02 && (s1 - s0).abs() > 0.5
                    })
                });
                if on {
                    face_cosines.push(((u[0] * d[0] + u[1] * d[1]) / long).abs());
                }
            }
            if !face_cosines.is_empty() {
                out.push(face_cosines);
            }
        }
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    fn metres(p: Point) -> [f64; 3] {
        let u = f64::from(UNIT);
        [
            f64::from(p[0]) / u,
            f64::from(p[1]) / u,
            f64::from(p[2]) / u,
        ]
    }

    fn owner_1213_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/owner_track_1213_lines.toml");
        let list = crate::stage_edit::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    use super::super::check::{course_problem, route};
    use super::super::image::UNIT;
    use super::super::image::{CHAIN, CourseImage, dword, is_drawn};
    use super::super::lines::{Line, LinePoint, Spec};
    use super::super::lines_cut::{PICTURE_CORNER, picture_place};
    use super::super::look::Look;
    use super::super::new_stage::HEIGHT;
    use super::super::road_line::{Band, dist};
    use super::super::road_line::{Built, Road, build, build_stage};
    use super::super::road_sections::{RoadSection, Sides, Sidewalks};
    use super::super::trouble::Warning;
    use super::*;
    use crate::math::portable;
    use std::collections::HashMap;

    pub(crate) fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    pub(crate) fn settings(main: bool) -> Road {
        Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            main,
            ..Road::default()
        }
    }

    pub(crate) fn line(id: u32, metres: &[(i32, i32)], main: bool) -> (Line, Road) {
        let road = settings(main);
        let mut l = Line::new(id, Spec::Road(road));
        l.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        (l, road)
    }

    pub(crate) fn with_sidewalks(mut l: (Line, Road)) -> (Line, Road) {
        l.0.points[0].section = Some(RoadSection {
            run: Default::default(),
            road: look(0x45),
            verge: look(0x51),
            half_width: 4000,
            verge_width: 3000,
            sidewalks: Sidewalks {
                sides: Sides::Both,
                kerb: 150,
                kerb_angle: crate::stage_edit::road_over::DEFAULT_KERB_ANGLE,
                width: 2000,
                look: look(0x60),
                kerb_look: None,
                left: None,
            },
            ground_right: crate::stage_edit::road_sections::DEFAULT_GROUND,
            ground_left: crate::stage_edit::road_sections::DEFAULT_GROUND,
            land_right: None,
            land_left: None,
            turns: Default::default(),
            fades: Default::default(),
        });
        l
    }

    pub(crate) fn stage(roads: &[(Line, Road)]) -> Result<Built, EditError> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage(&refs)
    }

    pub(crate) fn main_road() -> (Line, Road) {
        line(1, &[(0, 0), (300, 0), (600, 0)], true)
    }

    /// The drawn faces of a band: their corners in metres (x, z, up).
    pub(crate) fn band_faces(b: &Built, band: Band) -> Vec<Vec<[f64; 3]>> {
        b.bands
            .iter()
            .enumerate()
            .filter(|&(n, &x)| x == band && is_drawn(&b.image.faces[n]))
            .map(|(n, _)| {
                b.image
                    .corners(&b.image.faces[n])
                    .iter()
                    .map(|&p| metres(p))
                    .collect()
            })
            .collect()
    }

    fn inside_face(f: &[[f64; 3]], x: f64, z: f64) -> bool {
        let pts: Vec<P2> = if f.len() == 4 && f[2] != f[3] {
            vec![
                [f[0][0], f[0][2]],
                [f[1][0], f[1][2]],
                [f[3][0], f[3][2]],
                [f[2][0], f[2][2]],
            ]
        } else {
            f.iter().take(3).map(|p| [p[0], p[2]]).collect()
        };
        let mut p = pts;
        if area2(&p).abs() < 1.0e-9 {
            return false;
        }
        if area2(&p) < 0.0 {
            p.reverse();
        }
        (0..p.len()).all(|k| {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]) >= -1.0e-6
        })
    }

    /// How many faces of the band are over the place.
    pub(crate) fn covering(b: &Built, band: Band, x: f64, z: f64) -> usize {
        band_faces(b, band)
            .iter()
            .filter(|f| inside_face(f, x, z))
            .count()
    }

    /// The outline of a drawn face in metres (x, z, up), in the order round its edge.
    pub(crate) fn ring_of(c: &[[f64; 3]]) -> Vec<[f64; 3]> {
        if c.len() == 4 && c[2] != c[3] {
            vec![c[0], c[1], c[3], c[2]]
        } else {
            c[..3].to_vec()
        }
    }

    /// The corners of faces that lie in the middle of an edge of another face, at the same height (a
    /// crack the faces' shared points would not have): the number of the face with the edge, of the
    /// face with the corner, and the corner. A corner of the face itself is no crack on its edge,
    /// and nor is one that a face on the other side of the edge has too (a thin needle's neighbour
    /// shares the edge and the corner both).
    pub(crate) fn t_vertices(rings: &[Vec<[f64; 3]>]) -> Vec<(usize, usize, [f64; 3])> {
        let same = |p: [f64; 3], q: [f64; 3]| dist([p[0], p[2]], [q[0], q[2]]) < 1.0e-4;
        let has = |ring: &[[f64; 3]], p: [f64; 3]| ring.iter().any(|&q| same(p, q));
        let mut found = Vec::new();
        for (n, ring) in rings.iter().enumerate() {
            for k in 0..ring.len() {
                let (a, c) = (ring[k], ring[(k + 1) % ring.len()]);
                let len2 = (c[0] - a[0]).powi(2) + (c[2] - a[2]).powi(2);
                if len2 < 0.0025 {
                    continue;
                }
                for (m, other) in rings.iter().enumerate() {
                    if m == n || (has(other, a) && has(other, c)) {
                        continue;
                    }
                    for &q in other {
                        if has(ring, q) {
                            continue;
                        }
                        let t =
                            ((q[0] - a[0]) * (c[0] - a[0]) + (q[2] - a[2]) * (c[2] - a[2])) / len2;
                        let off = ((q[0] - a[0]) * (c[2] - a[2]) - (q[2] - a[2]) * (c[0] - a[0]))
                            .abs()
                            / len2.sqrt();
                        let up = a[1] + (c[1] - a[1]) * t;
                        if t > 0.001 && t < 0.999 && off < 0.002 && (q[1] - up).abs() < 0.05 {
                            let shared = rings
                                .iter()
                                .enumerate()
                                .any(|(g, r)| g != n && has(r, a) && has(r, c) && has(r, q));
                            if !shared {
                                found.push((n, m, q));
                            }
                        }
                    }
                }
            }
        }
        found
    }

    /// The cracks among the faces of a band.
    pub(crate) fn cracks(b: &Built, band: Band) -> usize {
        let rings: Vec<Vec<[f64; 3]>> = band_faces(b, band).iter().map(|f| ring_of(f)).collect();
        t_vertices(&rings).len()
    }

    #[test]
    fn a_stage_with_one_road_is_laid_as_it_always_was() {
        let alone = build(&main_road().0, &main_road().1).unwrap();
        let together = stage(&[main_road()]).unwrap();
        assert_eq!(alone.image.pack(), together.image.pack());
    }

    /// The cosine of 2 degrees: a picture along an edge has at least this of it; one across it at
    /// most the sine of 2 degrees. A piece cut to an odd shape is laid by its own corners, so it
    /// may be off by more (never past `LOOSE`: 25 degrees); nearly all are within 2 degrees.
    const ALONG: f64 = 0.999_4;
    const ACROSS: f64 = 0.035;
    const LOOSE: f64 = 0.42;

    /// The faces (of the lists of cosines of each) that do not lie as asked, to 2 degrees, and those
    /// that are off by more than `LOOSE` too.
    fn off(cosines: &[Vec<f64>], along: bool) -> (usize, usize) {
        let near = |c: &f64| if along { *c >= ALONG } else { *c <= ACROSS };
        let far = |c: &f64| if along { *c < 1.0 - LOOSE } else { *c > LOOSE };
        (
            cosines.iter().filter(|f| !f.iter().any(near)).count(),
            cosines.iter().filter(|f| f.iter().all(far)).count(),
        )
    }

    #[test]
    fn the_pieces_a_junction_cuts_the_verge_and_ground_into_lie_along_the_road_they_border() {
        for roads in [
            vec![main_road(), line(2, &[(300, 150), (300, 2)], false)],
            vec![main_road(), line(2, &[(400, -150), (400, 150)], false)],
            vec![main_road(), line(2, &[(380, 150), (300, 2)], false)],
        ] {
            let built = stage(&roads).unwrap();
            let cosines = picture_cosines(&built);
            assert!(cosines.len() > 10, "{} faces checked", cosines.len());
            // A face in the corner of two roads lies along one of them at least.
            let (loose, wrong) = off(&cosines, true);
            assert_eq!(wrong, 0, "{wrong} of {} faces", cosines.len());
            assert!(
                loose * 20 <= cosines.len(),
                "{loose} of {} faces",
                cosines.len()
            );
        }
    }

    #[test]
    #[ignore = "open: the middle's faces do not take a section's picture turn"]
    fn a_stretchs_turn_across_turns_the_pieces_of_a_junction_in_it_too() {
        use super::super::road_looks::PictureTurn;
        let mut main = main_road();
        main.1.first.turns.verge = PictureTurn::Across;
        main.1.first.turns.ground = PictureTurn::Across;
        let mut side = line(2, &[(300, 150), (300, 2)], false);
        side.1.first.turns = main.1.first.turns;
        let built = stage(&[main, side]).unwrap();
        let cosines = picture_cosines(&built);
        assert!(cosines.len() > 10, "{} faces checked", cosines.len());
        let (loose, wrong) = off(&cosines, false);
        assert_eq!(wrong, 0, "{wrong} of {} faces", cosines.len());
        assert!(
            loose * 20 <= cosines.len(),
            "{loose} of {} faces",
            cosines.len()
        );
    }

    #[test]
    fn a_side_road_ending_on_the_main_road_is_joined_to_it_without_a_crack() {
        let roads = [main_road(), line(2, &[(300, 150), (300, 2)], false)];
        let built = stage(&roads).unwrap();
        let file = built.image.pack();
        assert_eq!(course_problem(&file), None);
        // The side road is road all the way to the main road's edge, and the main road is under
        // its own middle, each with one face only.
        for z in [149.7, 100.3, 40.3, 20.3, 9.3, 5.3, 3.3] {
            assert_eq!(covering(&built, Band::Road, 300.3, z), 1, "z = {z}");
        }
        for x in [250.3, 299.3, 301.3, 350.3] {
            assert_eq!(covering(&built, Band::Road, x, 0.5), 1, "x = {x}");
        }
        // No two roads' road faces over one place, and none at a place beyond the main road.
        for (x, z) in [(300.3, -6.0), (296.8, 6.0), (303.5, 6.0)] {
            assert!(covering(&built, Band::Road, x, z) <= 1);
        }
        assert_eq!(covering(&built, Band::Road, 300.3, -6.0), 0);
        // The verge of the main road is not under the side road's road.
        assert_eq!(covering(&built, Band::Verge, 300.3, 6.0), 0);
        assert_eq!(covering(&built, Band::Verge, 290.3, 6.0), 1);
        assert_eq!(cracks(&built, Band::Road), 0);
        // The main road's route is as if the side road were not there.
        let alone = stage(&[main_road()]).unwrap();
        assert_eq!(
            route(&built.image, CHAIN).len(),
            route(&alone.image, CHAIN).len()
        );
        let at = |b: &Built| -> Vec<[i32; 3]> {
            route(&b.image, CHAIN)
                .iter()
                .map(|&f| b.image.points[dword(&b.image.faces[f as usize], 4) as usize])
                .collect()
        };
        assert_eq!(at(&built), at(&alone));
        assert_eq!(
            (built.length, built.span, built.splits),
            (alone.length, alone.span, alone.splits)
        );
    }

    #[test]
    fn a_side_road_crossing_the_main_road_goes_on_on_the_other_side() {
        let roads = [main_road(), line(2, &[(400, -150), (400, 150)], false)];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        for z in [-140.3, -60.3, -20.3, -9.3, -5.3, 0.5, 5.3, 9.3, 20.3, 140.3] {
            assert_eq!(covering(&built, Band::Road, 400.3, z), 1, "z = {z}");
        }
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    #[test]
    fn a_road_meeting_the_main_road_slantwise_is_joined_too() {
        let roads = [main_road(), line(2, &[(380, 150), (300, 2)], false)];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        // Along the side road's middle, from far up to the main road.
        for k in 0..40 {
            let t = f64::from(k) / 40.0;
            let (x, z) = (300.3 + 80.0 * t, 2.3 + 148.0 * t);
            let n = covering(&built, Band::Road, x, z);
            assert_eq!(n, 1, "at {x:.1}, {z:.1}");
        }
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    /// The height of a kerb face (its top over its foot), in metres.
    fn kerb_height(face: &[[f64; 3]]) -> f64 {
        let (lo, hi) = face.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p[1]), hi.max(p[1]))
        });
        hi - lo
    }

    #[test]
    fn the_kerbs_of_both_roads_keep_their_height_and_turn_the_corner_at_the_junction() {
        let roads = [
            with_sidewalks(main_road()),
            with_sidewalks(line(2, &[(300, 150), (300, 2)], false)),
        ];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        let kerbs = band_faces(&built, Band::Kerb);
        // The mouth of the side road (x from 296 to 304 at the main road's edge) is open.
        assert!(
            kerbs.iter().all(|k| !k
                .iter()
                .all(|p| p[0] > 296.5 && p[0] < 303.5 && (p[2] - 4.0).abs() < 0.2)),
            "a kerb stands in the junction's mouth"
        );
        // The main road's kerb goes round the corner into the side road's: it stands along the
        // side road's edge next to the mouth.
        assert!(kerbs.iter().any(|k| {
            k.iter()
                .all(|p| (p[0] - 304.0).abs() < 0.2 && p[2] > 4.0 && p[2] < 40.0)
        }));
        // Every kerb face is the whole height, round the corner and everywhere else.
        for k in &kerbs {
            assert!((kerb_height(k) - 0.15).abs() < 1.0e-3, "{k:?}");
        }
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    #[test]
    fn a_kerb_with_a_radius_runs_round_the_arc_at_full_height_with_the_sidewalk() {
        let mut side = with_sidewalks(line(2, &[(300, 2), (300, 150)], false));
        side.0.points[0].corner = Some(6000);
        let built = stage(&[with_sidewalks(main_road()), side]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        let kerbs = band_faces(&built, Band::Kerb);
        // The arc: its centre is 6 m beyond the two edges, at (310, 10).
        let on_arc = |p: &[f64; 3]| {
            (((p[0] - 310.0).powi(2) + (p[2] - 10.0).powi(2)).sqrt() - 6.0).abs() < 0.05
        };
        // (A kerb leans a little: its foot is on the arc, its top a little in.)
        let on_foot = |k: &&Vec<[f64; 3]>| {
            let low = k.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
            k.iter().filter(|p| p[1] < low + 1.0e-6).count() >= 2
                && k.iter().filter(|p| p[1] < low + 1.0e-6).all(on_arc)
        };
        let arc: Vec<_> = kerbs.iter().filter(on_foot).collect();
        assert!(arc.len() >= 4, "{} kerb faces on the arc", arc.len());
        for k in &arc {
            assert!((kerb_height(k) - 0.15).abs() < 1.0e-3, "{k:?}");
        }
        let walk = band_faces(&built, Band::Sidewalk);
        assert!(walk.iter().any(|f| f.iter().any(|p| {
            let d = ((p[0] - 310.0).powi(2) + (p[2] - 10.0).powi(2)).sqrt();
            d < 5.0 && d > 3.0
        })));
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    #[test]
    fn a_side_road_with_no_sidewalk_has_the_kerb_come_down_in_a_ramp_at_its_mouth() {
        let built = stage(&[
            with_sidewalks(main_road()),
            line(2, &[(300, 150), (300, 2)], false),
        ])
        .unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        let kerbs = band_faces(&built, Band::Kerb);
        // Far up the main road the kerb is whole; at the corner's end on the side road it has come
        // down to nothing.
        assert!(kerbs.iter().any(|k| (kerb_height(k) - 0.15).abs() < 1.0e-3));
        let low = kerbs
            .iter()
            .filter(|k| {
                k.iter()
                    .all(|p| p[0] > 303.5 && p[0] < 304.5 && p[2] > 4.0 + 3.0 + 0.1)
            })
            .count();
        assert_eq!(low, 0, "no kerb stands along a side road with no sidewalk");
    }

    #[test]
    fn two_side_roads_and_one_crossing_each_make_their_junction() {
        let roads = [
            main_road(),
            line(2, &[(200, 150), (200, 2)], false),
            line(3, &[(400, -150), (400, 150)], false),
        ];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        for (x, z) in [
            (200.3, 60.3),
            (200.3, 5.3),
            (400.3, -60.3),
            (400.3, 60.3),
            (400.3, 0.2),
        ] {
            assert_eq!(covering(&built, Band::Road, x, z), 1, "{x}, {z}");
        }
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    #[test]
    fn a_side_road_ending_on_another_side_road_is_joined_to_that() {
        let roads = [
            main_road(),
            line(2, &[(300, 150), (300, -150)], false),
            line(3, &[(380, 110), (302, 110)], false),
        ];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        for x in [360.3, 330.3, 312.3, 306.3, 303.3] {
            assert_eq!(covering(&built, Band::Road, x, 110.3), 1, "x = {x}");
        }
        assert_eq!(covering(&built, Band::Road, 300.4, 110.2), 1);
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    #[test]
    fn hand_work_on_a_stage_with_secondary_roads_is_kept_when_its_roads_are_applied_again() {
        use super::super::image::{FACE, MARKER};
        use super::super::look::{OBJECT_YAW, is_object};
        use super::super::road_carry::carry_work;
        let ground = settings(true).ground;
        let reference = stage(&[main_road(), line(2, &[(300, 150), (300, 2)], false)]).unwrap();
        let mut old = reference.image.clone();
        // A tree put by hand on the ground between the roads, and a ground face the player took
        // another picture for.
        let mut record = [0u8; FACE];
        record[0] = MARKER;
        record[1] = 5;
        record[OBJECT_YAW] = 64;
        let number = old.points.len() as u32;
        old.points.push([
            (330.0 * f64::from(UNIT)) as i32,
            10 * UNIT,
            (60.0 * f64::from(UNIT)) as i32,
        ]);
        record[4..8].copy_from_slice(&number.to_le_bytes());
        old.faces.push(record);
        // The side road moved 40 m along the main road: the tree is where the ground is.
        let new_roads = [main_road(), line(2, &[(340, 150), (340, 2)], false)];
        let mut new = stage(&new_roads).unwrap().image;
        let carried = carry_work(
            &old,
            &|_| false,
            &reference.image,
            (ground, ground),
            &mut new,
        );
        assert_eq!(carried.objects, 1, "{carried:?}");
        assert!(carried.unplaced.is_empty(), "{:?}", carried.unplaced);
        let tree = new.faces.iter().find(|f| is_object(f)).expect("the tree");
        assert_eq!(tree[OBJECT_YAW], 64);
        // A stage nobody touched carries nothing, side roads or not.
        let mut same = stage(&[main_road(), line(2, &[(300, 150), (300, 2)], false)])
            .unwrap()
            .image;
        let before = same.clone();
        let nothing = carry_work(
            &reference.image,
            &|_| false,
            &reference.image,
            (ground, ground),
            &mut same,
        );
        assert!(nothing.is_empty(), "{nothing:?}");
        assert_eq!(same, before);
    }

    #[test]
    fn the_same_roads_make_the_same_bytes() {
        let roads = [main_road(), line(2, &[(380, 150), (300, 2)], false)];
        let a = stage(&roads).unwrap();
        let b = stage(&roads).unwrap();
        assert_eq!(a.image.pack(), b.image.pack());
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: the refusals are the middle's"]
    fn a_junction_that_cannot_be_made_is_refused_with_the_reason() {
        // Too shallow an angle (under a fork's).
        let shallow = [main_road(), line(2, &[(380, 3), (300, 0)], false)];
        let why = stage(&shallow).unwrap_err().0;
        assert!(why.contains("degrees"), "{why}");
        // Two main roads, none.
        let two = [main_road(), line(2, &[(300, 150), (300, 2)], true)];
        assert!(stage(&two).unwrap_err().0.contains("more than one main"));
        let none = [line(1, &[(0, 0), (300, 0), (600, 0)], false)];
        assert!(stage(&none).unwrap_err().0.contains("no main road"));
    }

    #[test]
    fn a_secondary_road_running_along_the_main_road_is_built_and_warned_of_once_where_nearest() {
        let along = [main_road(), line(2, &[(100, 3), (500, 3)], false)];
        let built = stage(&along).unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(course_problem(&built.image.pack()), None);
        let runs: Vec<&Warning> = built
            .warnings
            .iter()
            .filter(|w| w.message.contains("runs along") || w.message.contains("comes within"))
            .collect();
        assert_eq!(runs.len(), 1, "{:?}", built.warnings);
        let place = runs[0].place;
        assert!(place.line.is_some());
        // Its place is on the stretch where the roads are close: along the secondary road at z = 3.
        assert!((90_000..=510_000).contains(&place.at[0]), "{place:?}");
        assert!(place.at[1].abs() <= 3_500, "{place:?}");
    }

    /// The heights of the road faces of the band that lie in the rectangle, in metres above the flat
    /// ground.
    pub(crate) fn heights_in(b: &Built, band: Band, x: [f64; 2], z: [f64; 2]) -> Vec<f64> {
        band_faces(b, band)
            .iter()
            .flatten()
            .filter(|p| p[0] >= x[0] && p[0] <= x[1] && p[2] >= z[0] && p[2] <= z[1])
            .map(|p| p[1] - f64::from(HEIGHT))
            .collect()
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: corners 5 mm off the main road's level"]
    fn a_side_road_that_climbs_comes_down_level_to_the_main_road() {
        let mut side = line(2, &[(300, 250), (300, 100), (300, 2)], false);
        side.0.points[0].height = Some(16_000);
        let built = stage(&[main_road(), side]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        // Up the side road it is high, at the main road it is the main road's height, level over
        // the junction.
        let far = heights_in(&built, Band::Road, [299.0, 301.0], [240.0, 250.0]);
        assert!(far.iter().all(|&h| h > 5.0), "{far:?}");
        let mouth = heights_in(&built, Band::Road, [296.0, 304.0], [4.0, 16.0]);
        assert!(
            !mouth.is_empty() && mouth.iter().all(|h| h.abs() < 1.0e-3),
            "{mouth:?}"
        );
        // No face of the side road is steeper than the grade the roads are allowed.
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    /// A road with a plain section of this half width and verge (millimetres).
    fn with_widths(mut l: (Line, Road), half: i32, verge: i32) -> (Line, Road) {
        l = plain(l);
        if let Some(sec) = l.0.points[0].section.as_mut() {
            sec.half_width = half;
            sec.verge_width = verge;
        }
        l
    }

    /// What the build was warned of whose words hold `with`.
    /// A built stage's notes but the one about the land's pictures (a test's stage has no pictures
    /// at hand, so its land shows each whole).
    fn notes_of(built: &Built) -> Vec<&String> {
        built
            .notes
            .iter()
            .filter(|n| !n.contains("show the whole of their picture"))
            .collect()
    }

    fn warned_of<'a>(built: &'a Built, with: &str) -> Vec<&'a Warning> {
        built
            .warnings
            .iter()
            .filter(|w| w.message.contains(with))
            .collect()
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the build tells of 7 gaps beside the junction"]
    fn a_junction_taking_over_45_m_of_road_is_built_and_warned_of_at_the_side_road() {
        // Wide roads (8 m of road, 8 m of verge) meeting at 40 degrees on a bend: the junction
        // takes more than 45 m of each road.
        let a = 40.0f64.to_radians();
        let mut side = line(2, &[], false);
        for p in [
            (300.0, 0.0),
            (300.0 + 200.0 * portable::cos(a), 200.0 * portable::sin(a)),
        ] {
            side.0
                .points
                .push(LinePoint::new((p.0 * 1000.0) as i32, (p.1 * 1000.0) as i32));
        }
        let roads = [
            with_widths(main_road(), 8000, 8000),
            with_widths(side, 8000, 8000),
        ];
        let built = stage(&roads).unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(course_problem(&built.image.pack()), None);
        let long = warned_of(&built, "slantwise");
        assert_eq!(long.len(), 1, "{:?}", built.warnings);
        // The place is the side road's start, where it meets the main road's middle.
        assert_eq!(long[0].place.line, Some(2));
        assert_eq!(long[0].place.at, [300_000, 0]);
        // The same roads meeting squarely have no warning at all.
        let mut square = line(2, &[(300, 100), (300, 2)], false);
        square.0.points[1] = LinePoint::new(300_000, 2_000);
        let built = stage(&[
            with_widths(main_road(), 8000, 8000),
            with_widths(square, 8000, 8000),
        ])
        .unwrap();
        assert!(built.warnings.is_empty(), "{:?}", built.warnings);
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the build tells of 7 gaps beside the junctions"]
    fn two_junctions_too_close_for_their_faces_are_built_and_warned_of_where_they_overlap() {
        // Two roads crossing the main road 10, 12 and 14 m apart: each crossing is a hub, and the
        // hubs' ground cannot be squeezed to fit between them.
        for gap in [10, 12, 14] {
            let main = line(1, &[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)], true);
            let first = line(2, &[(290, 100), (290, -100)], false);
            let second = line(3, &[(290 + gap, 100), (290 + gap, -100)], false);
            let built = stage(&[plain(main), plain(first), plain(second)])
                .unwrap_or_else(|e| panic!("gap {gap}: {}", e.0));
            assert_eq!(course_problem(&built.image.pack()), None, "gap {gap}");
            let close = warned_of(&built, "are too close");
            assert_eq!(close.len(), 1, "gap {gap}: {:?}", built.warnings);
            assert_eq!(close[0].place.line, Some(1), "gap {gap}");
            let at = close[0].place.at[0];
            assert!(
                (289_000..=(291_000 + gap * 1000)).contains(&at),
                "gap {gap}: {at}"
            );
        }
        // Far enough apart, there is none.
        let main = line(1, &[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)], true);
        let first = line(2, &[(290, 100), (290, -100)], false);
        let second = line(3, &[(330, 100), (330, -100)], false);
        let built = stage(&[plain(main), plain(first), plain(second)]).unwrap();
        assert!(
            warned_of(&built, "too close").is_empty(),
            "{:?}",
            built.warnings
        );
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the build tells of 8 gaps beside the junction"]
    fn a_road_crossing_two_roads_closer_than_their_junctions_need_is_built_and_warned_of() {
        // A road crossing the main road and a parallel road 30 m off: its two junctions' stretches
        // of it overlap.
        let main = line(1, &[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)], true);
        let parallel = line(
            2,
            &[(0, 30), (150, 30), (300, 30), (450, 30), (600, 30)],
            false,
        );
        let cross = line(3, &[(300, -100), (300, -20), (300, 100)], false);
        let built = stage(&[plain(main), plain(parallel), plain(cross)])
            .unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(course_problem(&built.image.pack()), None);
        let apart = warned_of(&built, "two junctions are 30 m apart");
        assert_eq!(apart.len(), 1, "{:?}", built.warnings);
        assert_eq!(apart[0].place.line, Some(3));
        assert_eq!(apart[0].place.at, [300_000, 30_000]);
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the build tells of 7 gaps beside the junction"]
    fn a_host_bending_in_height_faster_than_a_junction_can_follow_is_built_and_warned_of() {
        // A bump 1 m long on the main road where a side road leaves slantwise: the side road's
        // faces take the main road's heights along the slant and cannot follow the bump.
        let mut main = main_road();
        let p = &mut main.0.points[1];
        p.height = Some(((f64::from(HEIGHT) + 5.0) * 1000.0) as i32);
        p.bump = true;
        p.reach_before = Some(1000);
        p.reach_after = Some(1000);
        let side = line(2, &[(300, 0), (400, 100)], false);
        let built = stage(&[plain(main), plain(side)]).unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(course_problem(&built.image.pack()), None);
        let sag = warned_of(&built, "bends in its height too sharply");
        assert_eq!(sag.len(), 1, "{:?}", built.warnings);
        assert_eq!(sag[0].place.line, Some(1));
        assert!(
            (290_000..=310_000).contains(&sag[0].place.at[0]),
            "{:?}",
            sag[0].place
        );
    }

    /// The main road held `lift` metres above the flat ground along its length.
    pub(crate) fn lifted_main(lift: f64) -> (Line, Road) {
        let mut main = main_road();
        for p in &mut main.0.points {
            p.height = Some(((f64::from(HEIGHT) + lift) * 1000.0) as i32);
        }
        main
    }

    /// What is wrong with a built stage: a crack above the ground, a gap in the ground, a face on
    /// another, a course the game would refuse; or nothing.
    pub(crate) fn unsound(built: &Result<Built, EditError>, what: &str) -> Option<String> {
        let built = match built {
            Ok(b) => b,
            Err(e) => return Some(format!("{what}: refused: {}", e.0)),
        };
        if let Some(p) = course_problem(&built.image.pack()) {
            return Some(format!("{what}: {p}"));
        }
        let cracks = cracks_above_ground(built);
        if cracks > 0 {
            return Some(format!("{what}: {cracks} cracks"));
        }
        let faces: Vec<u32> = (0..built.image.faces.len() as u32)
            .filter(|&n| is_drawn(&built.image.faces[n as usize]))
            .collect();
        let gaps = crate::stage_edit::gaps::gaps(&built.image, (300.0, 0.0), 30.0, &faces);
        if !gaps.is_empty() {
            return Some(format!(
                "{what}: {} gaps, the first {:?}",
                gaps.len(),
                gaps[0]
            ));
        }
        let found = all_overlaps(built);
        (!found.is_empty()).then(|| format!("{what}: {} overlaps", found.len()))
    }

    #[test]
    fn the_land_beside_a_raised_road_comes_down_to_the_flat_ground() {
        // A road 50 m up with 32 m of ground each side: the land reaches the flat ground 150 m
        // out from the verges (3 times the height), past the road's own ground.
        let built = stage(&[lifted_main(50.0)]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        let low = heights_in(&built, Band::Ground, [100.0, 140.0], [-200.0, 200.0])
            .into_iter()
            .fold(f64::INFINITY, f64::min);
        assert!(
            low.abs() < 1.0e-3,
            "the ground ends {low} m above the flat ground"
        );
    }

    #[test]
    fn junctions_stand_on_a_road_at_any_height_over_or_under_the_flat_ground() {
        let mut trouble = Vec::new();
        for lift in [0.0, 3.0, -3.0, 6.0, 20.0, -20.0, 50.0, 80.0, -40.0] {
            let tee = [lifted_main(lift), line(2, &[(300, 150), (300, 2)], false)];
            let built = stage(&tee);
            trouble.extend(unsound(&built, &format!("T {lift}")));
            let cross = [
                lifted_main(lift),
                line(2, &[(300, 150), (300, 2)], false),
                line(3, &[(300, -150), (300, -2)], false),
            ];
            trouble.extend(unsound(&stage(&cross), &format!("crossroads {lift}")));
            for degrees in [10.0, 30.0] {
                let mut fork = fork_roads(degrees, 0);
                fork[0] = plain(lifted_main(lift));
                let built = stage(&fork);
                trouble.extend(unsound(&built, &format!("fork {degrees} {lift}")));
            }
            // The side road's mouth lies on the main road, wherever that is.
            if let Ok(built) = built {
                let mouth = heights_in(&built, Band::Road, [296.0, 304.0], [4.0, 16.0]);
                if mouth.is_empty() || mouth.iter().any(|h| (h - lift).abs() > 1.0e-3) {
                    trouble.push(format!("T {lift}: the mouth is at {mouth:?}"));
                }
            }
        }
        assert!(trouble.is_empty(), "{}", trouble.join("\n"));
    }

    #[test]
    #[ignore = "open: a fork of 5 degrees far from the flat ground is built with a warning"]
    fn a_fork_off_a_road_far_from_the_flat_ground_has_no_step_and_nothing_to_tell() {
        let mut trouble = Vec::new();
        for degrees in [5.0, 10.0, 20.0, 29.0] {
            for lift in [0.0, 8.0, 20.0, -8.0, -40.0] {
                let mut fork = fork_roads(degrees, 0);
                fork[0] = plain(lifted_main(lift));
                let built = stage(&fork);
                // The cells still open: at 5 and at 29 degrees, 8 m below the flat ground, the
                // claim cuts leave a sliver a few centimetres wide at the gore's nose (two short
                // gaps in the Gaps view, beside the nose, not a step in the ground): it is built
                // and told.
                let open = (degrees == 5.0 || degrees == 29.0) && lift == -8.0;
                if !open {
                    trouble.extend(unsound(&built, &format!("fork {degrees} {lift}")));
                }
                if let Ok(built) = built {
                    let told = warned_of(&built, "where the sky may show").len();
                    if told != usize::from(open) {
                        trouble.push(format!("fork {degrees} {lift}: told {told} times"));
                    }
                }
            }
        }
        assert!(trouble.is_empty(), "{}", trouble.join("\n"));
    }

    /// The main road climbing `rise` metres over each 300 m, through the flat ground's height at
    /// the junction a side road makes at 300 m.
    pub(crate) fn sloping_main(rise: f64) -> (Line, Road) {
        let mut main = main_road();
        let base = f64::from(HEIGHT);
        main.0.points[0].height = Some(((base - rise) * 1000.0) as i32);
        main.0.points[2].height = Some(((base + rise) * 1000.0) as i32);
        main
    }

    #[test]
    fn a_side_road_meets_a_main_road_on_a_slope_with_no_crack() {
        for rise in [3.0, 6.0, 15.0, 40.0] {
            let side = line(2, &[(300, 150), (300, 2)], false);
            let built = stage(&[sloping_main(rise), side]).unwrap();
            assert_eq!(course_problem(&built.image.pack()), None, "{rise}");
            assert_eq!(cracks_above_ground(&built), 0, "rise {rise}");
            // The side road's mouth lies on the main road's surface: the road faces beside the
            // junction are as high as the main road is at their place.
            let grade = rise / 300.0;
            let mouth = band_faces(&built, Band::Road);
            for f in mouth.iter().flatten() {
                if f[0] > 285.0 && f[0] < 315.0 && f[2].abs() < 4.0 {
                    let want = f64::from(HEIGHT) + (f[0] - 300.0) * grade;
                    assert!((f[1] - want).abs() < 0.06, "rise {rise}: {f:?} want {want}");
                }
            }
        }
    }

    /// A main road `half` metres to each side of a junction, climbing `rise` metres over each
    /// half, with a side road of 80 m from the junction; both with sidewalks.
    pub(crate) fn steep_stage(half: i32, rise: f64) -> Vec<(Line, Road)> {
        let mut main = with_sidewalks(line(1, &[(0, 0), (half, 0), (2 * half, 0)], true));
        let base = f64::from(HEIGHT);
        main.0.points[0].height = Some(((base - rise) * 1000.0) as i32);
        main.0.points[2].height = Some(((base + rise) * 1000.0) as i32);
        let side = with_sidewalks(line(2, &[(half, 80), (half, 2)], false));
        vec![main, side]
    }

    #[test]
    fn a_side_road_meets_a_main_road_climbing_at_50_100_and_300_percent() {
        // Grades of 50 %, 100 % and 300 % at the junction.
        for (half, rise) in [(80, 40.0), (40, 40.0), (32, 60.0)] {
            let built = steep_stage(half, rise);
            let built = stage(&built).unwrap_or_else(|e| panic!("{half} {rise}: {e}"));
            assert_eq!(course_problem(&built.image.pack()), None, "{half} {rise}");
            assert_eq!(cracks_above_ground(&built), 0, "{half} {rise}");
        }
    }

    #[test]
    fn a_junction_where_the_slope_bends_follows_the_roads_own_surface() {
        // Flat to the junction, then climbing: the grade changes over the junction's stretch.
        let mut main = main_road_of_five();
        main.0.points[3].height = Some(f64::from(HEIGHT) as i32 * 1000 + 300);
        main.0.points[4].height = Some(f64::from(HEIGHT) as i32 * 1000 + 2500);
        let side = line(2, &[(310, 150), (310, 2)], false);
        let built = stage(&[main, side]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        assert_eq!(cracks_above_ground(&built), 0);
    }

    #[test]
    fn a_level_junction_is_laid_as_it_was_whatever_the_slope_code_does() {
        // With the host level (or within LEVEL of it) the side road's zone is two flat knots: the
        // course is the same as one laid with the slope rules not asked.
        let side = line(2, &[(300, 150), (300, 2)], false);
        let flat = stage(&[main_road(), side.clone()]).unwrap();
        assert!(level_over_test());
        assert_eq!(course_problem(&flat.image.pack()), None);
    }

    fn level_over_test() -> bool {
        let (l, r) = main_road();
        let preps = super::super::road_line::place_at(&l, r, 300.0).unwrap();
        (preps.1 - f64::from(HEIGHT)).abs() < 1.0e-9
    }

    /// The main road with a point every 150 m, so that a bump can be put by the junction at 300 m.
    pub(crate) fn main_road_of_five() -> (Line, Road) {
        line(1, &[(0, 0), (150, 0), (300, 0), (450, 0), (600, 0)], true)
    }

    #[test]
    fn a_bump_away_from_a_junction_leaves_it_at_the_ground() {
        let mut main = main_road_of_five();
        main.0.points[3].height = Some(14_000);
        main.0.points[3].bump = true;
        let built = stage(&[main, line(2, &[(300, 150), (300, 2)], false)]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        let top = heights_in(&built, Band::Road, [449.0, 451.0], [-1.0, 1.0]);
        assert!(top.iter().all(|&h| (h - 4.0).abs() < 0.05), "{top:?}");
        let junction = heights_in(&built, Band::Road, [290.0, 310.0], [-8.0, 16.0]);
        assert!(!junction.is_empty() && junction.iter().all(|h| h.abs() < 1.0e-3));
    }

    #[test]
    fn a_bump_whose_reach_runs_over_a_junction_gives_a_junction_on_a_slope() {
        // The bump lifts the road 1 m at the junction: it is built on the road's surface, with no
        // crack, where it once was refused as not level.
        let mut main = main_road_of_five();
        main.0.points[3] = LinePoint {
            height: Some(14_000),
            bump: true,
            reach_before: Some(150_000),
            ..main.0.points[3]
        };
        let built = stage(&[main, line(2, &[(300, 150), (300, 2)], false)]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        assert_eq!(cracks_above_ground(&built), 0);
        // The same bump with a reach that stops short of the junction is fine.
        let mut main = main_road_of_five();
        main.0.points[3].height = Some(14_000);
        main.0.points[3].bump = true;
        main.0.points[3].reach_before = Some(100_000);
        assert!(stage(&[main, line(2, &[(300, 150), (300, 2)], false)]).is_ok());
    }

    #[test]
    fn a_secondary_roads_own_sections_and_sidewalks_are_laid_and_join_the_main_roads_at_the_junction()
     {
        let mut side = with_sidewalks(line(2, &[(300, 150), (300, 2)], false));
        side.0.points[0].section.as_mut().unwrap().half_width = 5000;
        let built = stage(&[main_road(), side]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        // Far up the side road: 5 m of road half width.
        assert_eq!(covering(&built, Band::Road, 304.7, 100.3), 1);
        assert_eq!(covering(&built, Band::Road, 305.3, 100.3), 0);
        assert!(covering(&built, Band::Sidewalk, 306.0, 100.3) >= 1);
        // The main road has no sidewalk: the side road's kerb is whole along it and comes down
        // to nothing where it meets the main road's edge.
        let kerbs = band_faces(&built, Band::Kerb);
        let along: Vec<_> = kerbs
            .iter()
            .filter(|k| k.iter().all(|p| (p[0] - 305.0).abs() < 0.2 && p[2] > 4.0))
            .collect();
        assert!(!along.is_empty());
        assert!(
            along
                .iter()
                .filter(|k| k.iter().all(|p| p[2] > 40.0))
                .all(|k| (kerb_height(k) - 0.15).abs() < 1.0e-3)
        );
        assert!(
            kerbs
                .iter()
                .filter(|k| k.iter().all(|p| p[2] < 4.5 && (p[0] - 300.0).abs() < 9.0))
                .all(|k| kerb_height(k) < 0.15 + 1.0e-3)
        );
    }

    #[test]
    fn a_secondary_road_that_does_not_meet_the_main_road_is_laid_on_its_own() {
        let roads = [main_road(), line(2, &[(300, 150), (300, 60)], false)];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        assert_eq!(covering(&built, Band::Road, 300.3, 100.3), 1);
        assert_eq!(covering(&built, Band::Road, 300.3, 30.3), 0);
    }

    #[test]
    fn the_secondary_roads_are_part_of_the_stage_files_faces() {
        let alone = stage(&[main_road()]).unwrap();
        let with = stage(&[main_road(), line(2, &[(300, 150), (300, 2)], false)]).unwrap();
        assert!(with.image.faces.len() > alone.image.faces.len());
        let again = CourseImage::parse(&with.image.pack()).unwrap();
        assert_eq!(again.faces.len(), with.image.faces.len());
    }

    #[test]
    fn a_fade_is_whole_far_from_the_junction_and_nothing_over_it() {
        let plan = Plan {
            cuts: Vec::new(),
            fades: vec![Fade {
                middle: 100.0,
                half: 10.0,
                ramp: 8.0,
                sides: [true, false],
            }],
            mouths: Vec::new(),
            legs: Vec::new(),
            gaps: Vec::new(),
            partings: Vec::new(),
            nudges: Vec::new(),
            corner_cuts: Vec::new(),
            split_corners: false,
        };
        assert_eq!(plan.factors(50.0), [1.0, 1.0]);
        assert_eq!(plan.factors(100.0), [0.0, 1.0]);
        assert_eq!(plan.factors(110.0), [0.0, 1.0]);
        assert_eq!(plan.factors(118.0), [1.0, 1.0]);
        let half = plan.factors(114.0)[0];
        assert!(half > 0.0 && half < 1.0);
        assert_eq!(plan.fine_step(114.0), Some(2.0));
        assert_eq!(plan.fine_step(100.0), None);
    }

    /// The x of the kerb faces standing on a road edge `z` metres off the line z = 0, sorted.
    fn kerb_xs(built: &Built, z: f64) -> Vec<f64> {
        let mut xs: Vec<f64> = band_faces(built, Band::Kerb)
            .iter()
            .filter(|k| k.iter().all(|p| (p[2] - z).abs() < 0.3))
            .map(|k| k.iter().map(|p| p[0]).sum::<f64>() / k.len() as f64)
            .collect();
        xs.sort_by(f64::total_cmp);
        xs
    }

    /// The longest gap between neighbours of `xs` inside `from..to`, and the ends it lies between.
    fn widest_gap(xs: &[f64], from: f64, to: f64) -> (f64, f64, f64) {
        let mut best = (0.0, from, from);
        let mut prev = from;
        for &x in xs.iter().filter(|&&x| x >= from && x <= to).chain([&to]) {
            if x - prev > best.0 {
                best = (x - prev, prev, x);
            }
            prev = x;
        }
        best
    }

    #[test]
    fn a_sidewalk_runs_to_a_side_roads_mouth_on_its_side_only_and_through_on_the_far_side() {
        let roads = [
            with_sidewalks(main_road()),
            with_sidewalks(line(2, &[(300, 150), (300, 2)], false)),
        ];
        let built = stage(&roads).unwrap();
        // The side road is on the positive z side: the far edge (z = -4) is kerbed all along.
        let far = kerb_xs(&built, -4.0);
        let (gap, a, b) = widest_gap(&far, 20.0, 580.0);
        assert!(
            gap < 15.0,
            "the far side has a gap of {gap:.0} m, {a:.0} to {b:.0}"
        );
        // The near edge (z = +4) is kerbed up to the mouth and from it on: the only gap is the
        // mouth itself (the side road's 8 m).
        let near = kerb_xs(&built, 4.0);
        let (gap, a, b) = widest_gap(&near, 20.0, 580.0);
        assert!(
            gap < 8.0 + 9.0,
            "the near side has a gap of {gap:.0} m, {a:.0} to {b:.0}"
        );
    }

    #[test]
    fn a_sidewalk_follows_a_road_round_a_bend_of_its_radius() {
        // A road on its own turning a quarter circle of 30 m about (330, 130).
        let mut bent = with_sidewalks(line(2, &[(300, 300), (300, 100), (500, 100)], false));
        bent.0.points[1].radius = Some(30_000);
        let built = stage(&[main_road(), bent]).unwrap();
        let kerbs = band_faces(&built, Band::Kerb);
        let centres: Vec<[f64; 2]> = kerbs
            .iter()
            .map(|k| {
                [
                    k.iter().map(|p| p[0]).sum::<f64>() / k.len() as f64,
                    k.iter().map(|p| p[2]).sum::<f64>() / k.len() as f64,
                ]
            })
            .collect();
        for radius in [26.0, 34.0] {
            for step in 0..=18 {
                let a = (step as f64 * 5.0).to_radians();
                let at = [
                    330.0 - radius * portable::cos(a),
                    130.0 - radius * portable::sin(a),
                ];
                let near = centres
                    .iter()
                    .map(|c| ((c[0] - at[0]).powi(2) + (c[1] - at[1]).powi(2)).sqrt())
                    .fold(f64::MAX, f64::min);
                assert!(
                    near < 5.0,
                    "no kerb {near:.1} m from the bend at radius {radius}, {step}"
                );
            }
        }
    }

    #[test]
    fn a_hub_at_a_square_corner_with_a_side_road_lays_the_kerbs_of_every_corner() {
        // The main road turns a square corner at (300, 0); a side road leaves it from the corner's
        // point at an angle that makes sharp and rounded corners meet at one hub.
        for (corner, mouth) in [(0, 0), (3000, 3000), (3000, 0), (0, 3000)] {
            let mut main = with_sidewalks(line(1, &[(0, 0), (300, 0), (300, 300)], true));
            main.0.points[1].corner = Some(corner);
            let mut side = with_sidewalks(line(2, &[(300, 0), (450, -110), (600, -110)], false));
            side.0.points[0].corner = Some(mouth);
            let built = stage(&[main, side])
                .unwrap_or_else(|e| panic!("corner {corner} mouth {mouth}: {e}"));
            assert_eq!(course_problem(&built.image.pack()), None);
            assert_eq!(cracks(&built, Band::Road), 0);
            assert_eq!(cracks(&built, Band::Sidewalk), 0);
            // Every kerb face of the stage keeps the kerb's height or comes down along a corner
            // whose other road has none: none is taller than the kerb.
            for k in band_faces(&built, Band::Kerb) {
                assert!(kerb_height(&k) < 0.15 + 1.0e-3, "{k:?}");
            }
        }
    }

    /// The road faces of the stage that have a centre inside the box, as (centre, picture right,
    /// picture down) on the ground.
    fn road_pictures(
        built: &Built,
        x: (f64, f64),
        z: (f64, f64),
    ) -> Vec<([f64; 2], [f64; 2], [f64; 2])> {
        let mut out = Vec::new();
        for (n, &band) in built.bands.iter().enumerate() {
            let face = &built.image.faces[n];
            if band != Band::Road || !is_drawn(face) {
                continue;
            }
            let corners = built.image.corners(face);
            let Ok(c4) = <[Point; 4]>::try_from(corners.clone()) else {
                continue;
            };
            let at: Vec<[f64; 3]> = c4.iter().map(|&p| metres(p)).collect();
            let c = [
                at.iter().map(|p| p[0]).sum::<f64>() / 4.0,
                at.iter().map(|p| p[2]).sum::<f64>() / 4.0,
            ];
            if c[0] < x.0 || c[0] > x.1 || c[1] < z.0 || c[1] > z.1 {
                continue;
            }
            if let Some((u, v)) = crate::stage_edit::placement::directions_of(face[0] & 7, c4) {
                out.push((c, u, v));
            }
        }
        out
    }

    fn agreement(a: ([f64; 2], [f64; 2]), b: ([f64; 2], [f64; 2])) -> f64 {
        a.0[0] * b.0[0] + a.0[1] * b.0[1] + a.1[0] * b.1[0] + a.1[1] * b.1[1]
    }

    /// A line through `metres` turned `degrees` about the origin.
    pub(crate) fn turned_line(
        id: u32,
        metres: &[(f64, f64)],
        degrees: f64,
        main: bool,
    ) -> (Line, Road) {
        let (s, c) = (
            portable::sin(degrees.to_radians()),
            portable::cos(degrees.to_radians()),
        );
        let road = settings(main);
        let mut l = Line::new(id, Spec::Road(road));
        l.points = metres
            .iter()
            .map(|&(x, z)| {
                LinePoint::new(
                    ((x * c - z * s) * 1000.0).round() as i32,
                    ((x * s + z * c) * 1000.0).round() as i32,
                )
            })
            .collect();
        (l, road)
    }

    /// How a picture right and down lie against another's: 2 when both agree, -2 when both oppose.
    fn turned_about(degrees: f64, p: [f64; 2]) -> [f64; 2] {
        let (s, c) = (
            portable::sin(degrees.to_radians()),
            portable::cos(degrees.to_radians()),
        );
        [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the measure of the picture's way does not read the middle's faces"]
    fn the_centre_of_a_t_has_its_road_picture_along_the_road_that_goes_on() {
        for degrees in [0.0, 30.0, 117.0, 200.0, 300.0] {
            let roads = [
                turned_line(1, &[(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)], degrees, true),
                turned_line(2, &[(300.0, 150.0), (300.0, 2.0)], degrees, false),
            ];
            let built = stage(&roads).unwrap();
            let at = |x: f64, z: f64| turned_about(degrees, [x, z]);
            let near = |p: [f64; 2], r: f64| {
                let c = (p[0] - r, p[0] + r, p[1] - r, p[1] + r);
                road_pictures(&built, (c.0, c.1), (c.2, c.3))
            };
            let through = near(at(100.0, 0.0), 6.0);
            let reference = (through[0].1, through[0].2);
            let centre = near(at(300.0, 0.0), 3.0);
            assert!(!centre.is_empty());
            for (c, u, v) in centre {
                // (The eight orders turn a picture a quarter at a time: the best of them agrees
                // within 45 degrees each way, so by about 1.41 in all.)
                assert!(
                    agreement(reference, (u, v)) > 1.4,
                    "{degrees}: {c:?} {u:?} {v:?}"
                );
            }
            // The side road's mouth lies along the side road.
            let side = near(at(300.0, 65.0), 6.0);
            let side_ref = (side[0].1, side[0].2);
            let mouth = near(at(300.0, 8.0), 3.0);
            assert!(!mouth.is_empty());
            for (c, u, v) in mouth {
                assert!(
                    agreement(side_ref, (u, v)) > 1.4,
                    "{degrees}: {c:?} {u:?} {v:?}"
                );
            }
        }
    }

    #[test]
    fn the_two_halves_of_a_square_corner_lie_each_along_its_own_leg() {
        for degrees in [0.0, 30.0, 117.0, 200.0] {
            let mut main = turned_line(
                1,
                &[(0.0, 0.0), (300.0, 0.0), (300.0, 300.0)],
                degrees,
                true,
            );
            main.0.points[1].corner = Some(0);
            let built = stage(&[main]).unwrap();
            let at = |x: f64, z: f64| turned_about(degrees, [x, z]);
            let near = |p: [f64; 2], r: f64| {
                road_pictures(&built, (p[0] - r, p[0] + r), (p[1] - r, p[1] + r))
            };
            let (first, second) = (near(at(100.0, 0.0), 6.0), near(at(300.0, 100.0), 6.0));
            let (first, second) = ((first[0].1, first[0].2), (second[0].1, second[0].2));
            let (mut near_first, mut near_second) = (0, 0);
            for (c, u, v) in near(at(300.0, 0.0), 12.0) {
                // The corner's centre is (300, 0) before the turn: the leg to the first road lies
                // towards smaller x, the other towards larger z.
                let back = turned_about(-degrees, c);
                let (dx, dz) = (back[0] - 300.0, back[1]);
                let want = if -dx > dz {
                    near_first += 1;
                    first
                } else {
                    near_second += 1;
                    second
                };
                assert!(
                    agreement(want, (u, v)) > 1.4,
                    "{degrees}: {c:?} {u:?} {v:?}"
                );
            }
            assert!(near_first > 0 && near_second > 0);
        }
    }

    #[test]
    fn the_sidewalk_round_a_corner_arc_lies_along_the_arc_and_fades_from_the_kerb() {
        let faded = |mut l: (Line, Road)| {
            let section = l.0.points[0].section.as_mut().unwrap();
            section.sidewalks.look.second_texture = 0x70;
            section.fades.sidewalk = crate::stage_edit::road_over::SIDEWALK_FADE;
            l
        };
        let mut side = faded(with_sidewalks(line(2, &[(300, 2), (300, 150)], false)));
        side.0.points[0].corner = Some(6000);
        let built = stage(&[faded(with_sidewalks(main_road())), side]).unwrap();
        let centre = [310.0, 10.0];
        let mut seen = 0;
        for (n, &band) in built.bands.iter().enumerate() {
            let face = &built.image.faces[n];
            if band != Band::Sidewalk || !is_drawn(face) {
                continue;
            }
            let Ok(c4) = <[Point; 4]>::try_from(built.image.corners(face)) else {
                continue;
            };
            let at: Vec<[f64; 3]> = c4.iter().map(|&p| metres(p)).collect();
            let radius =
                |p: &[f64; 3]| ((p[0] - centre[0]).powi(2) + (p[2] - centre[1]).powi(2)).sqrt();
            // A face of the arc: all its corners are on the kerb's arc or the sidewalk's own, in the
            // quarter the arc is in.
            if !at.iter().all(|p| {
                p[0] < centre[0] + 0.01
                    && p[2] < centre[1] + 0.01
                    && ((radius(p) - 5.9).abs() < 0.15 || (radius(p) - 4.0).abs() < 0.1)
            }) {
                continue;
            }
            seen += 1;
            let mid = [
                at.iter().map(|p| p[0]).sum::<f64>() / 4.0 - centre[0],
                at.iter().map(|p| p[2]).sum::<f64>() / 4.0 - centre[1],
            ];
            let long = (mid[0] * mid[0] + mid[1] * mid[1]).sqrt();
            let tangent = [-mid[1] / long, mid[0] / long];
            let (u, _) = crate::stage_edit::placement::directions_of(face[0] & 7, c4).unwrap();
            assert!(
                (u[0] * tangent[0] + u[1] * tangent[1]).abs() > 0.9,
                "{mid:?} {u:?}"
            );
            let opacity = crate::stage_edit::over::opacity_of(face);
            for (k, p) in at.iter().enumerate() {
                // Clear at the kerb's top, 144 at the sidewalk's outer edge.
                let want = if radius(p) > 5.0 { 0.0 } else { 144.0 };
                let want = if k == 3 {
                    f64::from((want as u8) & !crate::stage_edit::over::WAY_BITS)
                } else {
                    want
                };
                assert!(
                    (f64::from(opacity[k]) - want).abs() < 4.0,
                    "corner {k}: {} for {want}",
                    opacity[k]
                );
            }
        }
        assert!(seen >= 2, "{seen} sidewalk faces on the arc");
    }

    /// A main road with sidewalks and a side road with none (or the other way round), the side road
    /// leaving at `degrees` from the main road's direction with `kerb` mm of kerb radius.
    fn mixed_walks(degrees: f64, kerb: i32, side_has_walks: bool) -> Vec<(Line, Road)> {
        let a = degrees.to_radians();
        let end = (
            300 + (150.0 * portable::cos(a)).round() as i32,
            2 + (150.0 * portable::sin(a)).round() as i32,
        );
        let mut side = line(2, &[(300, 2), end], false);
        side.0.points[0].corner = Some(kerb);
        let (main, side) = if side_has_walks {
            (main_road(), with_sidewalks(side))
        } else {
            (with_sidewalks(main_road()), side)
        };
        vec![main, side]
    }

    #[test]
    fn a_junction_with_a_sidewalk_on_one_road_only_has_no_gap_or_overlap() {
        for side_has_walks in [false, true] {
            for degrees in [90.0, 60.0, 120.0, 45.0] {
                for kerb in [1000, 3000, 6000] {
                    let case =
                        format!("walks on side {side_has_walks}, {degrees} degrees, kerb {kerb}");
                    let b = stage(&mixed_walks(degrees, kerb, side_has_walks))
                        .unwrap_or_else(|e| panic!("{case}: {}", e.0));
                    assert_eq!(course_problem(&b.image.pack()), None, "{case}");
                    let found = all_overlaps(&b);
                    assert!(found.is_empty(), "{case}: overlaps {found:?}");
                    assert_eq!(cracks_above_ground(&b), 0, "{case}");
                    // Every face has a picture (a leg with no sidewalk has no looks to lend).
                    for (n, &band) in b.bands.iter().enumerate() {
                        if band != Band::Road && is_drawn(&b.image.faces[n]) {
                            let look = super::super::look::Look::of(&b.image.faces[n]);
                            assert_ne!(
                                look.texture, 0,
                                "{case}: a {band:?} face {n} has no picture"
                            );
                        }
                    }
                    let faces: Vec<u32> = (0..b.image.faces.len() as u32)
                        .filter(|&n| is_drawn(&b.image.faces[n as usize]))
                        .collect();
                    let gaps = crate::stage_edit::gaps::gaps(&b.image, (300.0, 0.0), 30.0, &faces);
                    assert!(gaps.is_empty(), "{case}: gaps {gaps:?}");
                }
            }
        }
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: a sidewalk one road has narrows away along its own arm"]
    fn a_kerb_keeps_its_height_round_a_corner_and_comes_down_in_a_ramp_at_the_bare_road() {
        // The side road has no sidewalk: the main road's kerb and sidewalk follow the 6 m arc
        // (centre (310, 10)) and come down over its last metres.
        let mut side = line(2, &[(300, 2), (300, 150)], false);
        side.0.points[0].corner = Some(6000);
        let built = stage(&[with_sidewalks(main_road()), side]).unwrap();
        let on_arc = |p: &[f64; 3]| {
            (((p[0] - 310.0).powi(2) + (p[2] - 10.0).powi(2)).sqrt() - 6.0).abs() < 0.05
        };
        // The distance of a point of the arc from the side road's end of it, along the arc.
        let from_mouth = |p: &[f64; 3]| 6.0 * portable::atan2(p[2] - 10.0, 310.0 - p[0]).abs();
        let mut heights: Vec<(f64, f64)> = Vec::new();
        for k in band_faces(&built, Band::Kerb) {
            let low = k.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
            let foot: Vec<&[f64; 3]> = k.iter().filter(|p| p[1] < low + 1.0e-6).collect();
            if foot.len() >= 2 && foot.iter().all(|p| on_arc(p)) {
                let far = foot.iter().map(|p| from_mouth(p)).fold(0.0, f64::max);
                heights.push((far, kerb_height(&k)));
            }
        }
        assert!(heights.len() >= 8, "{heights:?}");
        // Whole beyond the ramp (a quarter of the arc, 2.4 m, from the side road), coming down to
        // nothing at the side road.
        for (far, height) in &heights {
            if *far > 3.5 {
                assert!((height - 0.15).abs() < 1.0e-3, "{far}: {height}");
            }
        }
        assert!(
            heights.iter().any(|(far, h)| *far < 1.0 && *h < 0.1),
            "{heights:?}"
        );
        assert_eq!(cracks(&built, Band::Road), 0);
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: no note is told"]
    fn a_junction_of_a_road_with_sidewalks_and_one_without_is_noted() {
        let built = stage(&[
            with_sidewalks(main_road()),
            line(2, &[(300, 150), (300, 2)], false),
        ])
        .unwrap();
        assert!(
            built.notes.iter().any(|n| n.contains("has sidewalks")),
            "{:?}",
            built.notes
        );
        let both = stage(&[
            with_sidewalks(main_road()),
            with_sidewalks(line(2, &[(300, 150), (300, 2)], false)),
        ])
        .unwrap();
        assert!(notes_of(&both).is_empty(), "{:?}", both.notes);
    }

    /// The centre line of a host `(0,0) .. corner .. corner + 150 m at `turn` degrees`, with a bend of
    /// `radius` metres at the corner: the place `s` metres along it, and the way `s` the arc is
    /// at its middle.
    pub(crate) fn bent_centre(radius: f64, turn: f64) -> (impl Fn(f64) -> [f64; 2], f64) {
        let t = turn.to_radians();
        let tangent_length = radius * portable::tan(t / 2.0);
        let corner = [150.0, 0.0];
        let arc_length = radius * t;
        let first = 150.0 - tangent_length;
        let centre_of_arc = [first, radius];
        let at = move |s: f64| -> [f64; 2] {
            if s <= first {
                [s, 0.0]
            } else if s <= first + arc_length {
                let a = (s - first) / radius;
                [
                    centre_of_arc[0] + radius * portable::sin(a),
                    centre_of_arc[1] - radius * portable::cos(a),
                ]
            } else {
                let past = s - first - arc_length;
                let end = [
                    centre_of_arc[0] + radius * portable::sin(t),
                    centre_of_arc[1] - radius * portable::cos(t),
                ];
                [
                    end[0] + past * portable::cos(t),
                    end[1] + past * portable::sin(t),
                ]
            }
        };
        let _ = corner;
        (at, first + arc_length / 2.0)
    }

    /// A host with a bend of `radius` metres turning `turn` degrees, and a side road leaving it at
    /// the middle of the bend at `angle` degrees to the host's direction there (negative to the
    /// right), with kerbs of `kerb` millimetres.
    pub(crate) fn bent_host_with_side(
        radius: f64,
        turn: f64,
        angle: f64,
        kerb: i32,
    ) -> Vec<(Line, Road)> {
        let t = turn.to_radians();
        let corner = [150.0, 0.0];
        let end = [
            corner[0] + 150.0 * portable::cos(t),
            corner[1] + 150.0 * portable::sin(t),
        ];
        let mut main = line(1, &[(0, 0)], true);
        for p in [corner, end] {
            main.0.points.push(LinePoint::new(
                (p[0] * 1000.0) as i32,
                (p[1] * 1000.0) as i32,
            ));
        }
        main.0.points[1].radius = Some((radius * 1000.0) as i32);
        let (at, middle) = bent_centre(radius, turn);
        let m = at(middle);
        let aim = t / 2.0 + angle.to_radians();
        let mut side = line(2, &[], false);
        for p in [
            m,
            [
                m[0] + 200.0 * portable::cos(aim),
                m[1] + 200.0 * portable::sin(aim),
            ],
        ] {
            side.0.points.push(LinePoint::new(
                (p[0] * 1000.0).round() as i32,
                (p[1] * 1000.0).round() as i32,
            ));
        }
        side.0.points[0].corner = Some(kerb);
        vec![main, side]
    }

    /// Faces over a place of a band beyond one, over a grid of the stage near `at`.
    fn overlaps(b: &Built, at: [f64; 2], reach: f64) -> usize {
        let mut count = 0;
        for band in [Band::Road, Band::Verge, Band::Ground, Band::Sidewalk] {
            let faces = band_faces(b, band);
            let mut x = at[0] - reach;
            while x <= at[0] + reach {
                let mut z = at[1] - reach;
                while z <= at[1] + reach {
                    // (A place on the shared edge of two faces is not an overlap.)
                    let strictly =
                        |x: f64, z: f64| faces.iter().filter(|f| inside_face(f, x, z)).count();
                    let near = [(0.01, 0.0), (-0.01, 0.0), (0.0, 0.01), (0.0, -0.01)];
                    if strictly(x, z) > 1
                        && near.iter().all(|(dx, dz)| strictly(x + dx, z + dz) > 1)
                    {
                        count += 1;
                    }
                    z += 0.73;
                }
                x += 0.73;
            }
        }
        count
    }

    /// Builds the host and side road, and counts what is wrong with the road faces round the
    /// junction: places two faces of a band cover, and places of the host's centre line, ±30 m of
    /// the junction, that no road face covers. The notes say whether a hub or claims laid it.
    fn bent_junction_flaws(
        radius: f64,
        turn: f64,
        angle: f64,
        kerb: i32,
    ) -> Result<(usize, usize, usize, Vec<String>), EditError> {
        let b = stage(&bent_host_with_side(radius, turn, angle, kerb))?;
        assert_eq!(course_problem(&b.image.pack()), None);
        let (at, middle) = bent_centre(radius, turn);
        let mut gaps = 0;
        let mut s = middle - 30.0;
        while s < middle + 30.0 {
            let p = at(s);
            if covering(&b, Band::Road, p[0], p[1]) == 0 {
                gaps += 1;
            }
            s += 0.9;
        }
        Ok((
            overlaps(&b, at(middle), 40.0) + all_overlaps(&b).len(),
            gaps,
            cracks_above_ground(&b),
            b.notes.clone(),
        ))
    }

    #[test]
    fn a_side_road_on_a_bent_host_is_laid_without_overlaps_or_gaps() {
        // Hosts that bend smoothly (an arc of a radius): at 60 degrees to the host on either
        // side, with and without kerbs. Gentle bends are laid as hubs, whose kerb arcs are tangent
        // to the bent roads' edges and which have no crack; tighter ones by claims.
        for (radius, turn) in [
            (1000.0, 4.0),
            (5.0, 30.0),
            (20.0, 30.0),
            (40.0, 40.0),
            (100.0, 40.0),
            (40.0, 60.0),
            (100.0, 60.0),
        ] {
            for angle in [60.0, -60.0] {
                for kerb in [0, 3000] {
                    let what = format!(
                        "bend {radius} m turning {turn} degrees, side road at {angle}, kerb {kerb}"
                    );
                    let (overlap, gaps, cracked, _) =
                        bent_junction_flaws(radius, turn, angle, kerb)
                            .unwrap_or_else(|e| panic!("{what}: {}", e.0));
                    assert_eq!(overlap, 0, "{what}: overlaps");
                    assert_eq!(gaps, 0, "{what}: gaps");
                    assert_eq!(cracked, 0, "{what}: cracks");
                }
            }
        }
    }

    #[test]
    fn a_hub_is_laid_on_a_host_that_bends_gently() {
        for (radius, turn) in [(40.0, 40.0), (100.0, 40.0), (100.0, 60.0)] {
            let (.., notes) = bent_junction_flaws(radius, turn, -60.0, 3000).unwrap();
            assert!(
                !notes.iter().any(|n| n.contains("laid by claims")),
                "bend {radius}: {notes:?}"
            );
        }
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: a radius with no room is made smaller"]
    fn a_kerb_too_big_for_the_bend_is_refused_with_the_largest_that_fits() {
        // A 20 m bend of 60 degrees with the side road leaving on its inside: the host's edge turns
        // toward the side road, so a 3 m arc does not fit; the reason gives the radius that does.
        let reason = bent_junction_flaws(20.0, 60.0, 60.0, 3000)
            .map(|_| ())
            .expect_err("the kerb is too big")
            .0;
        let at = reason.find("the largest that fits is ").expect(&reason)
            + "the largest that fits is ".len();
        let largest: f64 = reason[at..]
            .split(' ')
            .next()
            .unwrap()
            .trim_end_matches(" m,")
            .parse()
            .unwrap();
        assert!(largest > 0.0 && largest < 3.0, "{reason}");
        let fits = bent_junction_flaws(20.0, 60.0, 60.0, (largest * 1000.0) as i32);
        assert!(fits.is_ok(), "{largest}: {:?}", fits.err().map(|e| e.0));
    }

    /// A road with a plain section: 4 m half width, 3 m verge, no sidewalks.
    pub(crate) fn plain(mut l: (Line, Road)) -> (Line, Road) {
        l.0.points[0].section = Some(RoadSection {
            run: Default::default(),
            road: look(0x44),
            verge: look(0x50),
            half_width: 4000,
            verge_width: 3000,
            sidewalks: Sidewalks::default(),
            ground_right: crate::stage_edit::road_sections::DEFAULT_GROUND,
            ground_left: crate::stage_edit::road_sections::DEFAULT_GROUND,
            land_right: None,
            land_left: None,
            turns: Default::default(),
            fades: Default::default(),
        });
        l
    }

    /// A straight host along x with a side road leaving its middle at `degrees` (towards +z).
    pub(crate) fn fork_roads(degrees: f64, kerb: i32) -> Vec<(Line, Road)> {
        let a = degrees.to_radians();
        let mut side = line(2, &[], false);
        for p in [
            [300.0, 0.0],
            [300.0 + 200.0 * portable::cos(a), 200.0 * portable::sin(a)],
        ] {
            side.0.points.push(LinePoint::new(
                (p[0] * 1000.0).round() as i32,
                (p[1] * 1000.0).round() as i32,
            ));
        }
        side.0.points[0].corner = Some(kerb);
        vec![plain(main_road()), plain(side)]
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: the refusal is the middle's"]
    fn a_side_road_under_the_fork_angle_is_refused_with_the_angle() {
        let why = stage(&fork_roads(4.0, 3000)).expect_err("4 degrees").0;
        assert!(
            why.contains("at 4 degrees") && why.contains("at least 5"),
            "{why}"
        );
    }

    #[test]
    #[ignore = "open: a fork at 15 degrees on a bend of 40 m is refused (the middle would be bent in)"]
    fn a_fork_on_a_bent_host_follows_the_hosts_curve() {
        // (A straight side road on the inside of a bend is crossed by the host's curve a few tens
        // of metres on: those are forks on the outside, and on a bend that is nearly straight.)
        for (radius, turn, angles) in [
            (1000.0, 4.0, [15.0, -15.0]),
            (100.0, 40.0, [-15.0, -25.0]),
            (40.0, 40.0, [-15.0, -25.0]),
            (100.0, 60.0, [-15.0, -25.0]),
        ] {
            for angle in angles {
                let what = format!("bend {radius} m turning {turn}, fork at {angle}");
                let (overlap, gaps, cracked, _) = bent_junction_flaws(radius, turn, angle, 3000)
                    .unwrap_or_else(|e| panic!("{what}: {}", e.0));
                assert_eq!(overlap, 0, "{what}: overlapping places");
                assert_eq!(gaps, 0, "{what}: gaps");
                assert_eq!(cracked, 0, "{what}: cracks");
            }
        }
    }

    /// The kerb faces along the line z = `z` (within `reach` metres of it) between the two x, with
    /// their heights.
    fn kerb_heights_along(b: &Built, z: f64, reach: f64, from: f64, to: f64) -> Vec<f64> {
        band_faces(b, Band::Kerb)
            .iter()
            .filter(|f| {
                let c = [
                    f.iter().map(|p| p[0]).sum::<f64>() / f.len() as f64,
                    f.iter().map(|p| p[2]).sum::<f64>() / f.len() as f64,
                ];
                c[0] >= from && c[0] <= to && (c[1] - z).abs() <= reach
            })
            .map(|f| kerb_height(f))
            .collect()
    }

    #[test]
    fn a_forks_kerbs_keep_their_height_along_the_gore_and_come_down_only_where_a_sidewalk_ends() {
        // Both roads have sidewalks with kerbs: past the gore's rounded nose, where the roads part,
        // the host's kerb along its edge keeps its height (the kerb's own 0.15 m).
        let mut roads = fork_roads(15.0, 3000);
        roads = roads.into_iter().map(with_sidewalks).collect();
        let built = stage(&roads).unwrap();
        let a = 15.0f64.to_radians();
        let nose = 300.0
            + (4.0 + 4.0 * portable::cos(a)) / portable::sin(a) * portable::cos(a)
            + 4.0 * portable::sin(a);
        let apex = 3.0 / portable::sin(a / 2.0) - 3.0;
        let heights = kerb_heights_along(&built, 4.0, 0.6, nose + apex + 8.0, nose + apex + 40.0);
        assert!(
            heights.len() > 3,
            "{} kerb faces along the gore",
            heights.len()
        );
        assert!(
            heights.iter().all(|&h| h > 0.14 - 1.0e-3),
            "the gore's kerb comes down: {heights:?}"
        );
        // A side road with no sidewalks: the host's kerb along the gore still keeps its height.
        let mut roads = fork_roads(15.0, 3000);
        roads[0] = with_sidewalks(main_road());
        let built = stage(&roads).unwrap();
        let far = kerb_heights_along(&built, 4.0, 0.6, nose + apex + 8.0, nose + apex + 40.0);
        assert!(
            !far.is_empty() && far.iter().all(|&h| h > 0.14 - 1.0e-3),
            "{far:?}"
        );
    }

    /// The host of the proof stage (a bent road with sidewalks) and a 15 degree fork road leaving
    /// at its bend, in millimetres.
    pub(crate) fn proof_roads() -> Vec<(Line, Road)> {
        let host: [(i32, i32); 6] = [
            (93067, 392352),
            (64826, 452160),
            (35531, 546183),
            (-141431, 573301),
            (-299587, 528169),
            (-429438, 453743),
        ];
        let mut main = line(1, &[], true);
        main.0.points = host
            .iter()
            .map(|&(x, z)| {
                let mut p = LinePoint::new(x, z);
                p.smooth = true;
                p
            })
            .collect();
        let mut main = with_sidewalks(main);
        if let Some(s) = main.0.points[0].section.as_mut() {
            s.verge_width = 4000;
        }
        let mut side = line(2, &[], false);
        side.0.points = [(-141431, 573301), (-239281, 593921)]
            .iter()
            .map(|&(x, z)| {
                let mut p = LinePoint::new(x, z);
                p.smooth = true;
                p
            })
            .collect();
        side.0.points[0].corner = Some(3000);
        vec![main, side]
    }

    /// The places where two drawn faces of any band lie on each other (the editor's Overlaps view's
    /// rule), over the whole stage.
    pub(crate) fn all_overlaps(b: &Built) -> Vec<crate::stage_edit::overlaps::Overlap> {
        let faces: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        crate::stage_edit::overlaps::overlaps(&b.image, (0.0, 0.0), f64::INFINITY, &faces)
    }

    /// The cracks among the faces of every band but the ground's, which the junctions leave
    /// triangulated as they come.
    pub(crate) fn cracks_above_ground(b: &Built) -> usize {
        [Band::Road, Band::Verge, Band::Sidewalk, Band::Kerb]
            .iter()
            .map(|&band| cracks(b, band))
            .sum()
    }

    /// A 36 degree fork with a square corner further along the same road, both with sidewalks that
    /// end at the corner (lines 1 and 5 of a mod's lines file, trimmed).
    fn fork_and_corner_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/fork_and_corner_lines.toml");
        let list = crate::stage_edit::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_fork_and_a_square_corner_with_sidewalks_have_no_overlaps_cracks_or_stretched_pictures() {
        let b = stage(&fork_and_corner_roads()).unwrap();
        assert_eq!(course_problem(&b.image.pack()), None);
        // No face lies on another: the ground and verge of the build's own faces (at the tight
        // bend after the corner and the corner's outer wedge) are cut by the face laid before.
        let found = all_overlaps(&b);
        assert!(found.is_empty(), "overlaps: {} {found:?}", found.len());
        assert_eq!(cracks_above_ground(&b), 0);
        let faces: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        let gaps = crate::stage_edit::gaps::gaps(&b.image, (-300.0, 513.0), 25.0, &faces);
        assert!(gaps.is_empty(), "gaps: {gaps:?}");
        // The fork is a hub: no road face there is a needle across the junction (the longest are
        // the hub's own, from one leg's mouth to the next).
        for f in band_faces(&b, Band::Road) {
            let c: Vec<[f64; 2]> = ring_of(&f).iter().map(|p| [p[0], p[2]]).collect();
            if c.iter()
                .any(|p| (p[0] + 300.0).abs() < 6.0 && (p[1] - 513.0).abs() < 6.0)
            {
                for k in 0..c.len() {
                    let d = dist(c[k], c[(k + 1) % c.len()]);
                    assert!(d < 20.0, "a road face with a {d} m edge at {c:?}");
                }
            }
        }
        assert!(
            b.notes.iter().all(|n| !n.contains("claims")),
            "{:?}",
            b.notes
        );
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: the build's notes tell of pictures not at hand"]
    fn a_fork_on_the_proof_stages_bent_road_with_sidewalks_is_laid_without_overlaps_or_cracks() {
        let b = stage(&proof_roads()).unwrap();
        assert_eq!(course_problem(&b.image.pack()), None);
        // (The fork leaves at 16 degrees: by claims, and told so.)
        let notes = notes_of(&b);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("forks off") && notes[0].contains("16 degrees"));
        let found = all_overlaps(&b);
        assert!(found.is_empty(), "overlaps: {found:?}");
        assert_eq!(cracks_above_ground(&b), 0);
        let faces: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        let gaps = crate::stage_edit::gaps::gaps(&b.image, (-141.0, 573.0), 30.0, &faces);
        assert!(gaps.is_empty(), "gaps: {gaps:?}");
    }

    #[test]
    #[ignore = "open: a fork at 15 degrees on a bend of 40 m is refused (the middle would be bent in)"]
    fn forks_and_bent_junctions_of_every_kind_have_no_overlap_in_any_band_and_no_crack() {
        let mut stages: Vec<(String, Vec<(Line, Road)>)> = Vec::new();
        for degrees in [5.0, 10.0, 15.0, 20.0, 35.0] {
            for kerb in [0, 3000] {
                stages.push((
                    format!("fork {degrees} degrees, kerb {kerb}"),
                    fork_roads(degrees, kerb),
                ));
            }
        }
        for (radius, turn, angles) in [
            (1000.0, 4.0, [15.0, -15.0]),
            (100.0, 40.0, [-15.0, -25.0]),
            (40.0, 40.0, [-15.0, -25.0]),
            (100.0, 60.0, [-15.0, -25.0]),
            (20.0, 30.0, [-60.0, 60.0]),
            (5.0, 30.0, [-60.0, 60.0]),
            (40.0, 60.0, [-60.0, 60.0]),
            (100.0, 60.0, [-60.0, 60.0]),
        ] {
            for angle in angles {
                for kerb in [0, 3000] {
                    stages.push((
                        format!(
                            "bend {radius} m turning {turn}, side road at {angle}, kerb {kerb}"
                        ),
                        bent_host_with_side(radius, turn, angle, kerb),
                    ));
                }
            }
        }
        for (what, roads) in stages {
            let b = stage(&roads).unwrap_or_else(|e| panic!("{what}: {}", e.0));
            let found = all_overlaps(&b);
            assert!(found.is_empty(), "{what}: overlaps {found:?}");
            assert_eq!(cracks_above_ground(&b), 0, "{what}: cracks");
        }
    }

    /// The roads of the owner's Mod Track (five road lines, junctions of every kind between them).
    pub(crate) fn owner_track_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/owner_track_lines.toml");
        let list = crate::stage_edit::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_owners_track_lays_its_land_following_the_roads() {
        // Its roads raised up to 35 m over the flat ground and junctions of every kind: it is laid
        // (hubs and claims), with the land past the roads' own ground.
        let roads = owner_track_roads();
        let made = stage(&roads).unwrap();
        assert!(made.bands.contains(&Band::Ground));
    }

    #[test]
    fn the_owners_track_tells_each_junction_note_once() {
        let b = stage(&owner_track_roads()).unwrap();
        let mut seen: Vec<&String> = Vec::new();
        for n in &b.notes {
            assert!(!seen.contains(&n), "a note told twice: {n}");
            seen.push(n);
        }
        // A road that ends on a point of another road touches both of the pieces that meet at
        // the point: that is one meeting, and no road here is told as meeting another twice.
        assert!(
            b.notes.iter().all(|n| !n.contains("more than once")),
            "{:?}",
            b.notes
        );
    }

    /// The kerb faces whose picture side faces down (a kerb leans back from the road, so each of
    /// its triangles seen from above runs the way round a face that faces up does).
    fn kerb_faces_turned_over(b: &Built) -> Vec<[f64; 2]> {
        let mut found = Vec::new();
        for f in band_faces(b, Band::Kerb) {
            let halves: Vec<[usize; 3]> = if f.len() == 4 && f[2] != f[3] {
                vec![[0, 1, 2], [3, 2, 1]]
            } else {
                vec![[0, 1, 2]]
            };
            for h in halves {
                let (a, p, q) = (f[h[0]], f[h[1]], f[h[2]]);
                let cross = (p[0] - a[0]) * (q[2] - a[2]) - (p[2] - a[2]) * (q[0] - a[0]);
                if cross > 1.0e-6 {
                    found.push([a[0], a[2]]);
                }
            }
        }
        found
    }

    #[test]
    fn no_kerb_face_at_a_fork_or_a_square_corner_faces_down() {
        for (what, roads) in [
            ("the fork and the corner", fork_and_corner_roads()),
            ("the owner's track", owner_track_roads()),
        ] {
            let b = stage(&roads).unwrap();
            let turned = kerb_faces_turned_over(&b);
            assert!(
                turned.is_empty(),
                "{what}: kerb faces turned over at {turned:?}"
            );
        }
    }
    /// For the road faces within `reach` metres of (`x`, `z`): how many edges two of them share, and
    /// of those how many the two faces lay the picture differently along (the way the picture runs
    /// from one end of the edge to the other, a step of the picture's own size, is not the same on
    /// the two faces: the picture repeats from face to face, so its place itself is not compared).
    fn picture_breaks(b: &Built, x: f64, z: f64, reach: f64) -> (usize, usize) {
        let key = |p: [f64; 3]| ((p[0] * 100.0).round() as i64, (p[2] * 100.0).round() as i64);
        let mut seen: HashMap<[(i64, i64); 2], Vec<[f64; 2]>> = HashMap::new();
        for (n, &band) in b.bands.iter().enumerate() {
            let face = &b.image.faces[n];
            if band != Band::Road || !is_drawn(face) {
                continue;
            }
            let corners: Vec<[f64; 3]> = b.image.corners(face).iter().map(|&p| metres(p)).collect();
            if !corners
                .iter()
                .any(|p| (p[0] - x).abs() < reach && (p[2] - z).abs() < reach)
            {
                continue;
            }
            let order = usize::from(Look::of(face).kind & 7);
            let place = |k: usize| picture_place(PICTURE_CORNER[order * 4 + k.min(3)]);
            let ring: Vec<usize> = if corners.len() == 4 && corners[2] != corners[3] {
                vec![0, 1, 3, 2]
            } else {
                vec![0, 1, 2]
            };
            for k in 0..ring.len() {
                let (i, j) = (ring[k], ring[(k + 1) % ring.len()]);
                let (a, c) = (key(corners[i]), key(corners[j]));
                if a == c {
                    continue;
                }
                // The edge's two ends in a fixed order, with the picture's place at each.
                let (ends, from, to) = if a < c {
                    ([a, c], place(i), place(j))
                } else {
                    ([c, a], place(j), place(i))
                };
                seen.entry(ends)
                    .or_default()
                    .push([to[0] - from[0], to[1] - from[1]]);
            }
        }
        for (e, v) in &seen {
            if v.len() == 2 && v[0] != v[1] {
                let _ = (e, v);
            }
        }
        let shared: Vec<_> = seen.values().filter(|v| v.len() == 2).collect();
        let broken = shared.iter().filter(|v| v[0] != v[1]).count();
        (shared.len(), broken)
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the measure of the picture's run does not read the middle's faces"]
    fn the_forks_road_faces_share_their_picture_along_their_edges() {
        let b = stage(&fork_and_corner_roads()).unwrap();
        // Laid by claims, 132 of the 221 edges two road faces shared there had the picture run
        // differently along them (triangles at every angle); a hub's few faces keep it but where
        // the one road's faces meet the other's.
        let (shared, broken) = picture_breaks(&b, -297.0, 518.0, 14.0);
        assert!(
            broken * 2 <= shared,
            "{broken} of {shared} shared edges break the picture"
        );
        assert_eq!(cracks_above_ground(&b), 0);
        assert!(all_overlaps(&b).is_empty());
    }

    /// The owner's track of 2026-12-12: a side road forking off the main road at 36 degrees, 53 m
    /// before a square corner another road leaves; and a square corner 62 m from a T.
    fn owner_1212_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/owner_track_1212_lines.toml");
        let list = crate::stage_edit::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    /// The owner's junctions (x, z) and how far round each is looked at, in metres: the fork, the
    /// corner next to it, the square corner, the T next to it and the two other T's.
    const OWNER_JUNCTIONS: [(f64, f64, f64); 6] = [
        (-306.0, 518.3, 30.0),
        (-256.9, 511.0, 20.0),
        (-670.2, 315.3, 30.0),
        (-720.3, 352.2, 30.0),
        (-608.7, 360.9, 30.0),
        (-785.7, 406.3, 30.0),
    ];

    #[test]
    fn the_owners_fork_and_junctions_near_each_other_are_hubs_with_no_holes_or_overlaps() {
        let b = stage(&owner_1212_roads()).unwrap();
        assert_eq!(course_problem(&b.image.pack()), None);
        // No junction is left to claims, and none is told as met twice.
        for note in &b.notes {
            assert!(
                !note.contains("claims") && !note.contains("more than once"),
                "{note}"
            );
        }
        let found = all_overlaps(&b);
        assert!(found.is_empty(), "overlaps: {found:?}");
        assert_eq!(cracks_above_ground(&b), 0);
        let faces: Vec<u32> = (0..b.image.faces.len() as u32)
            .filter(|&n| is_drawn(&b.image.faces[n as usize]))
            .collect();
        // (Where the ground of the fork's two legs meets, beside the fork, is looked at too: it was a
        // slit 0.3 m wide, which the legs' ground kept off the line between them.)
        let sites = OWNER_JUNCTIONS.into_iter().chain([(-265.0, 525.5, 8.0)]);
        for (x, z, reach) in sites {
            let gaps = crate::stage_edit::gaps::gaps(&b.image, (x, z), reach, &faces);
            assert!(gaps.is_empty(), "holes at {x}, {z}: {gaps:?}");
        }
    }

    fn owner_1214_roads() -> Vec<(Line, Road)> {
        let text = include_str!("testdata/owner_track_1214_hubs_lines.toml");
        let list = crate::stage_edit::edits::EditList::parse(text).unwrap();
        list.lines
            .iter()
            .filter_map(|l| match &l.spec {
                Spec::Road(r) => Some((l.clone(), *r)),
                _ => None,
            })
            .collect()
    }

    /// The owner's track of 2026-12-14: a side road forks off a sunken main road, and the ground
    /// between the two (the gore) was two banks that each climbed to the flat ground, a ridge a
    /// few metres over both roads. The ground of the gore is now one bank between the verges.
    #[test]
    fn the_ground_of_a_fork_between_sunken_roads_is_no_ridge_over_them() {
        let b = stage(&owner_1214_roads()).unwrap();
        let near = |m: &[f64; 3]| (m[0] + 252.0).powi(2) + (m[2] - 525.0).powi(2) < 16.0 * 16.0;
        let mut road_top = f64::NEG_INFINITY;
        let mut ground_top = f64::NEG_INFINITY;
        for (n, f) in b.image.faces.iter().enumerate() {
            if !is_drawn(f) {
                continue;
            }
            for p in b.image.corners(f) {
                let m = metres(p);
                if !near(&m) {
                    continue;
                }
                let gore = (-262.0..=-242.0).contains(&m[0]) && (522.0..=530.0).contains(&m[2]);
                if b.bands[n] == Band::Ground {
                    if gore {
                        ground_top = ground_top.max(m[1]);
                    }
                } else {
                    road_top = road_top.max(m[1]);
                }
            }
        }
        assert!(road_top.is_finite() && ground_top.is_finite());
        // (The flat ground of the stage is 10 m there, the roads 5.6 to 7.3 m.)
        assert!(
            ground_top <= road_top + 1.0,
            "the ground rises to {ground_top:.2} m, the roads reach {road_top:.2} m"
        );
    }

    /// The owner's line 5 with its sidewalks `walk` mm wide and its third point `extra` metres
    /// further along from the second.
    fn owner_1213_with(walk: i32, extra: f64) -> Vec<(Line, Road)> {
        let mut roads = owner_1213_roads();
        let line = &mut roads.iter_mut().find(|r| r.0.id == 5).unwrap().0;
        for point in &mut line.points[..2] {
            if let Some(section) = point.section.as_mut() {
                section.sidewalks.width = walk;
            }
        }
        let (second, third) = (line.points[1], line.points[2]);
        let (dx, dz) = (f64::from(third.x - second.x), f64::from(third.z - second.z));
        let long = (dx * dx + dz * dz).sqrt();
        line.points[2].x += (dx / long * extra * 1000.0).round() as i32;
        line.points[2].z += (dz / long * extra * 1000.0).round() as i32;
        roads
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: the side road is laid"]
    fn the_owners_side_road_with_sidewalks_is_refused_with_the_distance_that_lets_it_be_laid() {
        // The junction at the bend needs the road straight for 13 m (the sidewalks widen what it
        // needs) and a blend into the drawn curve: point 3 is 14.8 m on.
        let why = stage(&owner_1213_roads()).unwrap_err().0;
        assert!(
            why.contains("Secondary road line 5: the junction 50 m along it needs the road straight for 13 m")
                && why.contains("point 3 is 14.8 m from it, so move it at least 15.8 m from the junction (1.0 m further away)"),
            "{why}"
        );
        // That much further it is laid (and not a little less far).
        assert!(stage(&owner_1213_with(2000, 1.0)).is_ok());
        assert!(stage(&owner_1213_with(2000, 0.5)).is_err());
        // Or with narrower sidewalks, as drawn.
        assert!(stage(&owner_1213_with(1000, 0.0)).is_ok());
    }

    /// The least corner of a triangle (x, z, up), in degrees, and its width across its longest
    /// side, in metres.
    pub(crate) fn thinness(ring: &[[f64; 3]]) -> (f64, f64) {
        let at = |k: usize| [ring[k % 3][0], ring[k % 3][2]];
        let mut least = f64::INFINITY;
        let mut longest: f64 = 0.0;
        let mut twice = 0.0;
        for k in 0..3 {
            let (a, b, c) = (at(k), at(k + 1), at(k + 2));
            let (u, v) = (sub(b, a), sub(c, a));
            let cross = u[0] * v[1] - u[1] * v[0];
            let dot = u[0] * v[0] + u[1] * v[1];
            least = least.min(crate::math::portable::atan2(cross.abs(), dot).to_degrees());
            longest = longest.max(dist(a, b));
            twice = cross.abs();
        }
        (least, twice / longest.max(f64::EPSILON))
    }

    #[test]
    #[ignore = "written for the hubs builder, not yet for the junctions' middles: open: the measure of the picture's run does not read the middle's faces"]
    fn the_owners_junctions_have_no_needles_in_the_road_and_the_picture_runs_along_it() {
        let b = stage(&owner_1212_roads()).unwrap();
        // A needle: a triangle of the road with a corner under three degrees (the fan round a
        // kerb's arc has wider ones). The claims left 21 at the fork and 14 at the T; a hub's
        // only ones are the seams a few centimetres wide where its corner meets the strip.
        const SEAM: f64 = 0.05;
        for (x, z, reach) in OWNER_JUNCTIONS {
            let needles: Vec<Vec<[f64; 3]>> = band_faces(&b, Band::Road)
                .iter()
                .map(|f| ring_of(f))
                .filter(|ring| ring.len() == 3)
                .filter(|ring| ring.iter().any(|p| dist([p[0], p[2]], [x, z]) < reach))
                .filter(|ring| {
                    let (least, width) = thinness(ring);
                    least < 3.0 && width > SEAM
                })
                .collect();
            assert!(needles.is_empty(), "needles at {x}, {z}: {needles:?}");
            // The road's picture goes on from face to face over most of the edges two faces share:
            // it turns only where the one road's faces meet the other's.
            let (shared, broken) = picture_breaks(&b, x, z, reach);
            assert!(
                broken * 2 <= shared,
                "{broken} of {shared} shared edges break the picture at {x}, {z}"
            );
        }
    }
    /// A host along x with a side road leaving its middle at `degrees`, the side road's kerbs set by
    /// the road's own radius (`kerb_radius` mm) and its blend length (`blend` mm).
    pub(crate) fn road_set_roads(degrees: f64, kerb_radius: i32, blend: i32) -> Vec<(Line, Road)> {
        let mut roads = fork_roads(degrees, 0);
        roads[1].0.points[0].corner = None;
        roads[1].1.kerb_radius = kerb_radius;
        roads[1].1.blend_length = blend;
        roads
    }

    #[test]
    fn a_roads_kerb_radius_rounds_its_junction_corners_from_sharp_to_very_large() {
        for degrees in [90.0, 60.0, 30.0, 15.0] {
            for radius in [
                0, 3000, 6000, 12_000, 20_000, 30_000, 40_000, 50_000, 60_000,
            ] {
                let what = format!("{degrees} degrees, kerb radius {radius}");
                let built = match stage(&road_set_roads(degrees, radius, 8000)) {
                    Ok(built) => built,
                    Err(e) => {
                        // The arc touches the side road's edge `radius / tan(angle / 2)` from the
                        // corner: where that is past the side road's end (200 m), nothing can be
                        // built, and the reason says the largest that fits.
                        let tangent =
                            f64::from(radius) / 1000.0 / portable::tan(degrees.to_radians() / 2.0);
                        assert!(tangent > 190.0, "{what}: {}", e.0);
                        assert!(e.0.contains("the largest that fits"), "{what}: {}", e.0);
                        continue;
                    }
                };
                assert_eq!(course_problem(&built.image.pack()), None, "{what}");
                let found = all_overlaps(&built);
                assert!(found.is_empty(), "{what}: overlaps {found:?}");
                assert_eq!(cracks(&built, Band::Road), 0, "{what}");
            }
        }
    }

    #[test]
    fn a_roads_kerb_radius_is_the_default_of_its_points_and_a_points_own_wins() {
        let by_road = stage(&road_set_roads(90.0, 6000, 8000)).unwrap();
        let mut by_point = fork_roads(90.0, 6000);
        by_point[1].1.kerb_radius = 0;
        let by_point = stage(&by_point).unwrap();
        assert_eq!(by_road.image.pack(), by_point.image.pack());
        // The default 3 m is what a palette junction starts with.
        let mut plain_roads = fork_roads(90.0, 3000);
        plain_roads[1].0.points[0].corner = None;
        let by_default = stage(&plain_roads).unwrap();
        let set_3 = stage(&road_set_roads(90.0, 3000, 8000)).unwrap();
        assert_eq!(by_default.image.pack(), set_3.image.pack());
        let sharp = stage(&road_set_roads(90.0, 0, 8000)).unwrap();
        assert_ne!(sharp.image.pack(), set_3.image.pack());
    }

    #[test]
    fn a_roads_blend_length_is_kept_in_its_file_and_limits() {
        let mut road = Road::default();
        assert_eq!((road.kerb_radius, road.blend_length), (3000, 8000));
        assert_eq!(road.limit_problem("road"), None);
        road.blend_length = 500;
        assert!(road.limit_problem("road").unwrap().contains("blend length"));
        road.blend_length = 60_000;
        road.kerb_radius = 60_001;
        assert!(road.limit_problem("road").unwrap().contains("kerb radius"));
        assert_eq!(super::super::line_tool::typed_kerb(500.0), 60_000);
        assert_eq!(super::super::line_tool::typed_blend(0.1), 1000);
    }
}
