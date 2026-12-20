//! The hub of a junction: where two or more roads leave one place (a square corner of the main
//! road, a side road starting on a road, a crossroads), the area the legs' strips leave between them
//! is laid as clean faces of its own.
//!
//! The legs are the roads as they leave the junction's centre `P`, in the order of their angle. Each
//! gap between two legs next to each other is one of three:
//! - a corner of less than a straight angle (the inside of a turn): the road's edge is rounded by
//!   the gap's kerb radius `r` (an arc about a centre `C`, where the legs' edges pushed out by `r`
//!   meet; none for a sharp corner) and every other line of the cross-section (the verge's edge, the
//!   ground's middle and outer line) goes round it by its own distance: an arc of radius `r - o`
//!   where that is left, else the sharp corner of the two legs' lines;
//! - a straight angle: the edges run straight across;
//! - a corner of more than a straight angle (the outside of a turn): the legs' lines meet at a sharp
//!   corner, as the outer edge of a square corner is.
//!
//! A leg's strip is laid by `road_line::lay` from its *near mouth* outwards: the cross-section where
//! the road's edge leaves the arc. On a side that is the inside of a gap the strip has no verge and
//! no ground between the near mouth and the *far mouth*, where the two legs' lines of the outermost
//! ground meet (they would overlap before it); the hub lays that, as bands between the lines of the
//! cross-section (the road's edge, the verge's edge, the ground's middle and outer lines) going round
//! the corner.
//!
//! Every line of a gap has its vertices at the same *levels* along a leg (the cuts of the leg's
//! strip, and the place abeam of each line's own corner), so a band is quadrilaterals from cut to
//! cut, and where a line turns its sharp corner the band turns with one more (a kite between the two
//! lines' corners and the places abeam of the outer one). A kerb's arc has an even number of
//! chords, no more than keep it within `ARC_SAG` of the circle; the band between an arc and a sharp
//! corner is a fan from the corner, its triangles joined in pairs.
//!
//! The road between the near mouths is laid in parts: each leg's, from its near mouth to its
//! *throat* (the line between the corners of its two sides: the middle of a kerb's arc, a sharp
//! corner, or the place abeam of the other side's corner where the side runs straight on), and the
//! core between the throats. The parts are quadrilaterals wherever two triangles make a good one.
//!
//! The road of the junction takes the look most of the road around it has: every leg counts with
//! its road's width, legs of one look together, and where two looks count the same the one of the
//! leg that comes first (the road that goes on through the junction). The verge and the ground of
//! a gap take the looks of the leg they lie along, and round the corner those of the leg whose
//! road gave the junction its look (else the first of the two).
//!
//! The faces face up, share every point along their edges with the faces they meet (the legs' strips
//! at the mouths included), and none is longer than a face may be.

use super::EditError;
use super::image::Point;
use super::lines_cut::{PICTURE_CORNER, picture_place};
use super::look::Look;
use super::placement;
use super::road_line::{Band, Laid, LaidFace, V2, fixed_point};
use super::road_looks::{self, PictureTurn};
use super::road_over::{Fade, Fades};
use crate::math::portable;
use std::collections::HashMap;

/// The least angle between two roads that leave a hub, in degrees: a narrower fork is laid by
/// claims.
pub(super) const LEAST_HUB_ANGLE: f64 = 30.0;
/// The longest a face of the hub may be across, in metres (a face of the game's stages is as small
/// as the cell the car's face is found from).
const MOST_FACE_SPAN: f64 = 30.0;
/// The most splits into fans a face goes through (each at least halves it).
const MOST_SPLITS: usize = 10;

/// The outline of a face with every edge longer than `MOST_FACE_SPAN` split into equal parts. The
/// parts depend on the edge alone (not on its direction or the face), so that the faces on both
/// sides of an edge split it at the same places.
fn refine_edges(ring: &[Vert]) -> Vec<Vert> {
    let mut out = Vec::with_capacity(ring.len());
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        out.push(a);
        let length = ((b.at[0] - a.at[0]).powi(2) + (b.at[1] - a.at[1]).powi(2)).sqrt();
        let parts = (length / MOST_FACE_SPAN).ceil() as usize;
        if parts < 2 {
            continue;
        }
        // Measured from the end that is first in the plan, in either direction.
        let forward = a.at[0]
            .total_cmp(&b.at[0])
            .then(a.at[1].total_cmp(&b.at[1]))
            .is_le();
        let (from, to) = if forward { (a, b) } else { (b, a) };
        let mut inner: Vec<Vert> = (1..parts)
            .map(|i| {
                let t = i as f64 / parts as f64;
                Vert {
                    key: if t < 0.5 { from.key } else { to.key },
                    at: [
                        from.at[0] + (to.at[0] - from.at[0]) * t,
                        from.at[1] + (to.at[1] - from.at[1]) * t,
                    ],
                    up: from.up + (to.up - from.up) * t,
                }
            })
            .collect();
        if !forward {
            inner.reverse();
        }
        out.extend(inner);
    }
    out
}

/// The middle of an outline's vertices.
fn middle_of(ring: &[Vert]) -> Vert {
    let n = ring.len() as f64;
    let sum = |f: &dyn Fn(&Vert) -> f64| ring.iter().map(f).sum::<f64>() / n;
    Vert {
        key: ring[0].key,
        at: [sum(&|v| v.at[0]), sum(&|v| v.at[1])],
        up: sum(&|v| v.up),
    }
}
/// The most a cut across a leg's zone is from the next, in metres.
pub(super) const STATION_STEP: f64 = 8.0;
/// The least a leg's near mouth is from the centre, in metres.
const NEAR_MIN: f64 = 1.0;
/// The most a leg's far mouth may be from the centre, in metres.
const FAR_MOST: f64 = 90.0;
/// How far a leg's far mouth may be from the centre because of a sharp corner's ground, in metres,
/// and the least width of the ground the hub lays there.
pub(super) const FAR_CAP: f64 = 90.0;
/// The same for a junction whose roads are drawn bending: its ground is narrowed more, so that
/// only the road, the verge and a few metres of ground need a straight leg.
pub(super) const BENT_FAR_CAP: f64 = 8.0;
pub(super) const LEAST_GROUND: f64 = 5.0;
/// The least width of ground laid beside a junction that is squeezed for room, in metres: the
/// lines of the ground's corners must stay a level (`LEVEL_SNAP`) apart, or the bands between them
/// would not meet the strip.
pub(super) const SQUEEZED_GROUND: f64 = 2.5;
/// The least width of the ground in a narrow corner beside a leg another junction is near, in
/// metres.
pub(super) const TIGHT_GROUND: f64 = 1.0;
/// The least a leg reaches beyond its near mouth where it has a corner, in metres.
const LEAST_STRETCH: f64 = 0.5;
/// The angle from a straight one within which two legs are taken to be in line, in radians.
const STRAIGHT: f64 = 0.05;
/// How near two places on a line are to be the same, in metres.
const SAME: f64 = 1.0e-6;
/// How far a chord of a kerb's arc may be from the circle, in metres: an arc has the fewest chords
/// (an even number, so that its middle is a vertex) that keep within it.
const ARC_SAG: f64 = 0.45;
/// The most chords an arc has.
const MOST_ARC_STEPS: usize = 16;
/// The least radius a line's arc round a corner has, in metres: a line the kerb radius leaves less
/// for turns at a sharp corner.
const LEAST_ARC_RADIUS: f64 = 0.5;
/// The least an arc turns, in radians, and the least it cuts off the sharp corner, in metres: a
/// corner whose arc would be less is left sharp (the arc would be a sliver of a face).
const LEAST_ARC_SWEEP: f64 = 0.5;
const LEAST_ARC_CUT: f64 = 0.12;
/// The most a band may be across a sharp corner before it is cut in parts, in metres.
const BAND_SPAN: f64 = 20.0;
/// How near a line's corner is to a level of its leg to take that level as its own, in metres
/// (and the least two cuts across a leg are apart for the lines' corners).
pub(super) const LEVEL_SNAP: f64 = 2.0;
/// The most metres between two levels of a leg nearer the centre than its near mouth.
const LEVEL_SPAN: f64 = 16.0;
/// The least and the most a corner of a quadrilateral made of two triangles opens, in degrees.
/// How much farther than its two mouths a leg's strip begins where the two are not abeam of each
/// other and less than this apart, in metres: the road between them is then a face of a good shape
/// and not a sliver.
const NECK: f64 = 2.0;
/// The least two cuts of a leg's strip are apart for a line beyond the road's edge to have a vertex
/// at both, in metres (cuts made for the leg's other side would make thin fans of the ground).
const SPARSE: f64 = 4.0;
/// The least the place abeam of a vertex of a kerb's arc is from the next along a road's straight
/// edge, in metres.
const LEAST_FOOT: f64 = 0.5;
/// How near the two mouths of a leg are to be abeam of each other, in metres.
const SAME_MOUTH: f64 = 0.002;
const LEAST_QUAD_CORNER: f64 = 20.0;
const MOST_QUAD_CORNER: f64 = 166.0;
/// A face with less area than this, in square metres, is dropped.
const LEAST_AREA: f64 = 1.0e-6;
/// The lines of the cross-section the hub is laid between, as the distances beyond the road's edge
/// of the verge's edge, the ground's middle and its outer edge.
pub(super) const LINES: usize = 3;

/// A road leaving the junction's centre.
#[derive(Clone, Debug)]
pub(super) struct LegSpec {
    pub road: usize,
    /// The way along the road of the junction's centre.
    pub way: f64,
    /// Whether the leg runs towards larger ways along its road.
    pub forward: bool,
    /// The direction of larger ways along the road at the leg.
    pub tangent: V2,
    /// The road's half width.
    pub half: f64,
    /// How far beyond the road's edge each of the verge's edge, the ground's middle and the ground's
    /// outer line are, on each side of the road (the positive offsets' side first).
    pub reach: [[f64; LINES]; 2],
    /// The kerb radius this leg asks for at its corners, in metres (0 for sharp).
    pub kerb: f64,
    /// Whether the leg is a side road's (else it is a leg of the road that goes on).
    pub arm: bool,
    /// How far the leg runs from the centre to the end of its road, or to where the room of the
    /// next junction along the road begins, in metres.
    pub room: f64,
    /// Whether another junction along the leg limits its room: the ground of the leg's corners
    /// is then narrowed as far as a squeezed junction's where the room is too short for more.
    pub tight: bool,
}

impl LegSpec {
    /// The direction away from the centre.
    pub fn dir(&self) -> V2 {
        if self.forward {
            self.tangent
        } else {
            [-self.tangent[0], -self.tangent[1]]
        }
    }

    /// The side of the road the positive offsets are on.
    fn side(&self) -> V2 {
        [-self.tangent[1], self.tangent[0]]
    }

    /// Which side of the road (0 the positive offsets) is the way round to the next leg anticlockwise.
    fn ccw_side(&self) -> usize {
        let d = self.dir();
        let ccw = [-d[1], d[0]];
        let s = self.side();
        usize::from(s[0] * ccw[0] + s[1] * ccw[1] <= 0.0)
    }
}

/// What a gap between two legs is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Corner {
    Straight,
    Inside,
    Outer,
}

/// The gap from a leg to the next anticlockwise.
#[derive(Clone, Debug)]
struct Gap {
    from: usize,
    to: usize,
    angle: f64,
    corner: Corner,
    radius: f64,
}

/// How a leg's strip and the hub meet: the mouths' distances from the centre and which sides of the
/// road (the positive offsets first) have a gap that is the inside of a corner.
#[derive(Clone, Debug)]
pub(super) struct Zone {
    pub near: f64,
    pub far: f64,
    pub inside: [bool; 2],
    /// The width of the ground the hub lays on a side where the corner is sharp (the strip's ground
    /// narrows to it at the far mouth and widens again beyond), if less than the road's own.
    pub ground: [Option<f64>; 2],
    /// For an inside side, how much of the distance along the leg the ground may reach across (the
    /// tangent of half the corner's angle): beyond the far mouth the ground is no wider.
    pub slope: [f64; 2],
    /// For an inside side, how far along the leg each line beyond the road's edge turns its sharp
    /// corner: the strip is cut across there.
    pub levels: [Vec<f64>; 2],
}

/// How far behind the centre (straight on) and in front of it (along the road) a leg's curve is
/// sampled, and the metres between two samples.
const CURVE_BACK: f64 = 100.0;
const CURVE_FRONT: f64 = 150.0;
const CURVE_STEP: f64 = 1.0;

/// The centre line of a leg as it is drawn, sampled a metre apart from `CURVE_BACK` behind the
/// centre (straight on) to `CURVE_FRONT` along the road: the place and the direction of the
/// positive offsets at each. Used where the legs bend, so that the lines of two legs meet where
/// the bent roads' lines really cross.
#[derive(Clone, Debug)]
pub(super) struct LegCurve {
    samples: Vec<(V2, V2)>,
}

impl LegCurve {
    pub fn new(sample: impl Fn(f64) -> (V2, V2)) -> Self {
        let count = ((CURVE_BACK + CURVE_FRONT) / CURVE_STEP) as usize;
        Self {
            samples: (0..=count)
                .map(|k| sample(k as f64 * CURVE_STEP - CURVE_BACK))
                .collect(),
        }
    }

    /// The place and the side direction `s` metres along the leg from the centre.
    fn at(&self, s: f64) -> (V2, V2) {
        let f = ((s + CURVE_BACK) / CURVE_STEP).clamp(0.0, (self.samples.len() - 1) as f64);
        let k = (f.floor() as usize).min(self.samples.len() - 2);
        let t = f - k as f64;
        let ((p, n), (q, m)) = (self.samples[k], self.samples[k + 1]);
        (
            [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t],
            unit_of([n[0] + (m[0] - n[0]) * t, n[1] + (m[1] - n[1]) * t]),
        )
    }

    /// The line `lateral` metres out on `side` (0 the positive offsets) of the curve.
    fn offset(&self, side: usize, lateral: f64) -> Vec<V2> {
        let sign = if side == 0 { 1.0 } else { -1.0 };
        self.samples
            .iter()
            .map(|&(p, n)| [p[0] + n[0] * sign * lateral, p[1] + n[1] * sign * lateral])
            .collect()
    }
}

/// A hub worked out before its legs are laid.
#[derive(Clone, Debug)]
pub(super) struct Hub {
    pub centre: V2,
    pub legs: Vec<LegSpec>,
    pub zones: Vec<Zone>,
    gaps: Vec<Gap>,
    /// The legs' drawn curves, where the legs bend (else the legs are straight).
    curves: Option<Vec<LegCurve>>,
    /// Whether a junction near along a leg cut the ground of a corner back: the two legs of
    /// such a corner may have ground of different widths.
    pub uneven: bool,
}

/// Where two lines (polylines sampled `CURVE_STEP` apart from `-CURVE_BACK`) cross, nearest the
/// start of both: the distances along each from the centre and the place.
fn cross_lines(a: &[V2], b: &[V2]) -> Option<(f64, f64, V2)> {
    let mut best: Option<(f64, (f64, f64, V2))> = None;
    for k in 0..a.len() - 1 {
        let (p, r) = (a[k], [a[k + 1][0] - a[k][0], a[k + 1][1] - a[k][1]]);
        for m in 0..b.len() - 1 {
            let (q, t) = (b[m], [b[m + 1][0] - b[m][0], b[m + 1][1] - b[m][1]]);
            let denom = r[0] * t[1] - r[1] * t[0];
            if denom.abs() < 1.0e-12 {
                continue;
            }
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let u = (dx * t[1] - dy * t[0]) / denom;
            let v = (dx * r[1] - dy * r[0]) / denom;
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let (si, sj) = (
                (k as f64 + u) * CURVE_STEP - CURVE_BACK,
                (m as f64 + v) * CURVE_STEP - CURVE_BACK,
            );
            let cost = si.abs() + sj.abs();
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, (si, sj, [p[0] + r[0] * u, p[1] + r[1] * u])));
            }
        }
    }
    best.map(|(_, hit)| hit)
}

/// Where the lines `b_i` out from leg `i` and `b_j` out from the next leg anticlockwise meet, along
/// each of the two legs from the centre (a gap of `angle`).
fn along(b_i: f64, b_j: f64, angle: f64) -> (f64, f64) {
    let (s, c) = (portable::sin(angle), portable::cos(angle));
    ((b_j + b_i * c) / s, (b_i + b_j * c) / s)
}

/// How many times the two legs' reaches are cut back against each other's room.
const FIT_PASSES: usize = 8;

/// How far out from the middles of its two legs the ground of a corner of `angle` reaches: what
/// each leg would have (`wants`), cut back so that the corner's outermost lines meet no farther
/// along a leg than its `rooms` (infinite for a leg with no junction near along it), but not
/// under `floors`. What lies along a leg is the other leg's ground, so a leg short of room cuts
/// the other's reach back, and keeps its own; in a narrow corner, where its own reach lies along
/// it too, that gives way once the other is at its least.
pub(super) fn fitted_reach(
    angle: f64,
    wants: [f64; 2],
    rooms: [f64; 2],
    floors: [f64; 2],
) -> [f64; 2] {
    let (s, c) = (portable::sin(angle), portable::cos(angle));
    let mut reach = wants;
    for _ in 0..FIT_PASSES {
        for x in 0..2 {
            let y = 1 - x;
            if !rooms[x].is_finite() {
                continue;
            }
            // The lines meet `(reach[y] + reach[x] * c) / s` along leg `x`.
            let most = rooms[x] * s - reach[x] * c;
            if reach[y] > most {
                reach[y] = most.max(floors[y]);
                if c > 0.0 && reach[y] + reach[x] * c > rooms[x] * s {
                    reach[x] = ((rooms[x] * s - reach[y]) / c).max(floors[x]).min(reach[x]);
                }
            }
        }
    }
    reach
}

/// Whether a line `o` metres beyond the road's edge goes round a corner of kerb radius `radius`
/// along an arc (else it turns at a sharp corner).
fn rounded(radius: f64, o: f64) -> bool {
    radius - o >= LEAST_ARC_RADIUS
}

/// Whether the corner of a gap of `angle` is rounded by its kerb `radius`.
fn worth_an_arc(radius: f64, angle: f64) -> bool {
    let sweep = std::f64::consts::PI - angle;
    sweep >= LEAST_ARC_SWEEP && radius * (1.0 / portable::cos(sweep / 2.0) - 1.0) >= LEAST_ARC_CUT
}

/// How many chords the arc of `radius` turning `sweep` radians has.
fn arc_steps(radius: f64, sweep: f64) -> usize {
    let mut steps = 2;
    while steps < MOST_ARC_STEPS
        && radius * (1.0 - portable::cos(sweep / (2 * steps) as f64)) > ARC_SAG
    {
        steps += 2;
    }
    steps
}

fn unit_of(v: V2) -> V2 {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l > 0.0 { [v[0] / l, v[1] / l] } else { v }
}

fn angle_of(d: V2) -> f64 {
    portable::atan2(d[1], d[0])
}

fn ccw(d: V2) -> V2 {
    [-d[1], d[0]]
}

fn at(p: V2, a: V2, k: f64, b: V2, m: f64) -> V2 {
    [p[0] + a[0] * k + b[0] * m, p[1] + a[1] * k + b[1] * m]
}

impl Hub {
    /// Every corner that is the inside of a turn: how far the road's edge turns there, in
    /// degrees, and its kerb radius in metres (0 where the corner is sharp).
    #[cfg(test)]
    pub fn corners(&self) -> Vec<(f64, f64)> {
        self.gaps
            .iter()
            .filter(|g| g.corner == Corner::Inside)
            .map(|g| ((std::f64::consts::PI - g.angle).to_degrees(), g.radius))
            .collect()
    }

    /// The leg across the corner on `side` of leg `leg` (0 the positive offsets), and the side of
    /// it that faces the corner, where that corner is the inside of a turn.
    pub fn across(&self, leg: usize, side: usize) -> Option<(usize, usize)> {
        self.gaps
            .iter()
            .filter(|g| g.corner == Corner::Inside)
            .find_map(|g| {
                let (si, sj) = (self.legs[g.from].ccw_side(), 1 - self.legs[g.to].ccw_side());
                if (g.from, si) == (leg, side) {
                    Some((g.to, sj))
                } else if (g.to, sj) == (leg, side) {
                    Some((g.from, si))
                } else {
                    None
                }
            })
    }

    /// The hub of `legs` leaving `centre`. Refused, with the reason, where two legs are nearer in
    /// angle than a junction may have them.
    pub fn solve(
        centre: V2,
        legs: Vec<LegSpec>,
        what: &str,
        far_cap: f64,
        least_ground: f64,
        curves: Option<Vec<LegCurve>>,
    ) -> Result<Self, EditError> {
        let n = legs.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| angle_of(legs[a].dir()).total_cmp(&angle_of(legs[b].dir())));
        let least = LEAST_HUB_ANGLE.to_radians();
        let mut gaps = Vec::with_capacity(n);
        for k in 0..n {
            let (i, j) = (order[k], order[(k + 1) % n]);
            let mut angle = angle_of(legs[j].dir()) - angle_of(legs[i].dir());
            if angle <= 1.0e-9 {
                angle += std::f64::consts::TAU;
            }
            if angle < least || angle > std::f64::consts::TAU - least {
                return Err(EditError::new(format!(
                    "{what}: two roads leave a junction at {:.0} degrees to each other: a junction needs at least {LEAST_HUB_ANGLE:.0}",
                    angle.min(std::f64::consts::TAU - angle).to_degrees()
                )));
            }
            let corner = if angle < std::f64::consts::PI - STRAIGHT {
                Corner::Inside
            } else if angle > std::f64::consts::PI + STRAIGHT {
                Corner::Outer
            } else {
                Corner::Straight
            };
            let (a, b) = (&legs[i], &legs[j]);
            let radius = if a.road == b.road {
                a.kerb
            } else {
                match (a.arm, b.arm) {
                    (true, true) => a.kerb.min(b.kerb),
                    (true, false) => a.kerb,
                    (false, true) => b.kerb,
                    (false, false) => 0.0,
                }
            };
            gaps.push(Gap {
                from: i,
                to: j,
                angle,
                corner,
                radius: if corner == Corner::Inside && worth_an_arc(radius, angle) {
                    radius
                } else {
                    0.0
                },
            });
        }
        let mut zones = vec![
            Zone {
                near: NEAR_MIN,
                far: NEAR_MIN,
                inside: [false; 2],
                ground: [None; 2],
                slope: [0.0; 2],
                levels: [Vec::new(), Vec::new()],
            };
            n
        ];
        // Where the lines `bi` and `bj` out from the middles of the two legs of a gap meet, along
        // each leg: where the drawn roads' lines cross, if the legs bend.
        let meet = |g: &Gap, bi: f64, bj: f64| -> Result<(f64, f64), EditError> {
            let (i, j) = (g.from, g.to);
            let (si, sj) = (legs[i].ccw_side(), 1 - legs[j].ccw_side());
            match &curves {
                Some(c) => {
                    let (a, b) = (c[i].offset(si, bi), c[j].offset(sj, bj));
                    let (ai, aj, _) = cross_lines(&a, &b).ok_or_else(|| {
                        EditError::new(format!(
                            "{what}: two roads bend so that the ground of the junction's corner does not meet: leave the junction's legs straighter or narrow the ground"
                        ))
                    })?;
                    Ok((ai, aj))
                }
                None => Ok(along(bi, bj, g.angle)),
            }
        };
        // The mouths: where the road's edge leaves each corner, by leg and side.
        let mut mouths = vec![[None::<(f64, bool)>; 2]; n];
        for g in gaps.iter().filter(|g| g.corner == Corner::Inside) {
            let (i, j) = (g.from, g.to);
            let (si, sj) = (legs[i].ccw_side(), 1 - legs[j].ccw_side());
            let (ti, tj) = meet(g, legs[i].half + g.radius, legs[j].half + g.radius)?;
            mouths[i][si] = Some((ti, g.radius > 0.0));
            mouths[j][sj] = Some((tj, g.radius > 0.0));
            zones[i].inside[si] = true;
            zones[j].inside[sj] = true;
        }
        for (z, mouth) in zones.iter_mut().zip(&mouths) {
            for (t, _) in mouth.iter().flatten() {
                z.near = z.near.max(*t);
            }
            // Two mouths nearly abeam of each other: the strip begins a neck beyond both. (An arc
            // that ends a little short of the mouth is begun at the mouth instead.)
            if let [Some(a), Some(b)] = *mouth {
                let (lo, hi) = if a.0 < b.0 { (a, b) } else { (b, a) };
                let same = if lo.1 { LEAST_FOOT } else { SAME_MOUTH };
                if hi.0 - lo.0 > same && hi.0 - lo.0 < NECK {
                    z.near = z.near.max(hi.0 + NECK);
                }
            }
        }
        let mut uneven = false;
        for g in gaps.iter().filter(|g| g.corner == Corner::Inside) {
            let (i, j) = (g.from, g.to);
            let (si, sj) = (legs[i].ccw_side(), 1 - legs[j].ccw_side());
            let slope = portable::tan(g.angle / 2.0);
            // A sharp corner's ground is narrowed so that the legs need no more than `far_cap`.
            let mut offsets = [[0.0; LINES + 1]; 2];
            // (The end of a side road limits both legs alike; a junction near along a leg limits
            // what lies along that leg: `fitted_reach`.)
            let end = [i, j]
                .into_iter()
                .filter(|&leg| !legs[leg].tight)
                .map(|leg| legs[leg].room)
                .fold(far_cap, f64::min);
            let near = legs[i].tight || legs[j].tight;
            let mut caps = [0.0; 2];
            let mut floors = [0.0; 2];
            for (k, (leg, side)) in [(i, si), (j, sj)].into_iter().enumerate() {
                let l = &legs[leg];
                let verge = l.half + l.reach[side][0];
                let nominal = l.half + l.reach[side][LINES - 1];
                caps[k] = nominal.min((end * slope).max(verge + least_ground));
                // Where another junction is near, the ground may be as narrow as a squeezed
                // junction's (and less in a narrow corner, whose lines meet farther apart).
                let tight = least_ground
                    .min((SQUEEZED_GROUND * slope).clamp(TIGHT_GROUND, SQUEEZED_GROUND));
                floors[k] = caps[k].min(verge + tight);
            }
            if near {
                let rooms = [i, j].map(|leg| {
                    if legs[leg].tight {
                        legs[leg].room
                    } else {
                        f64::INFINITY
                    }
                });
                let fitted = fitted_reach(g.angle, caps, rooms, floors);
                uneven |= fitted != caps;
                caps = fitted;
            }
            for (k, (leg, side)) in [(i, si), (j, sj)].into_iter().enumerate() {
                let l = &legs[leg];
                let verge = l.half + l.reach[side][0];
                let nominal = l.half + l.reach[side][LINES - 1];
                let cap = caps[k];
                let mut reach = l.reach[side];
                if nominal > cap {
                    let g = cap - verge;
                    zones[leg].ground[side] = Some(g);
                    reach = [reach[0], reach[0] + g / 2.0, reach[0] + g];
                }
                zones[leg].slope[side] = slope;
                for (m, o) in reach.iter().enumerate() {
                    offsets[k][m + 1] = *o;
                }
            }
            // Where each line turns its sharp corner (the lines a wide band is cut by too, as the
            // hub will be laid), along both legs.
            let sharp = portable::sin(g.angle / 2.0);
            for l in 1..=LINES {
                let width = (offsets[0][l] - offsets[0][l - 1]).abs();
                let parts = (width / sharp.max(0.1) / BAND_SPAN).ceil().max(1.0) as usize;
                for k in 1..=parts {
                    let t = k as f64 / parts as f64;
                    let o = |leg: usize| {
                        offsets[leg][l - 1] + t * (offsets[leg][l] - offsets[leg][l - 1])
                    };
                    let (oi, oj) = (o(0), o(1));
                    if rounded(g.radius, oi.max(oj)) {
                        continue;
                    }
                    let (ai, aj) = meet(g, legs[i].half + oi, legs[j].half + oj)?;
                    if k == parts {
                        zones[i].far = zones[i].far.max(ai);
                        zones[j].far = zones[j].far.max(aj);
                    }
                    zones[i].levels[si].push(ai);
                    zones[j].levels[sj].push(aj);
                }
            }
        }
        for z in &mut zones {
            z.far = z.far.max(z.near);
            if z.far > FAR_MOST {
                return Err(EditError::new(format!(
                    "{what}: the junction would reach {:.0} m along a road (the most is {FAR_MOST:.0} m): lower the kerb radius or leave at a wider angle",
                    z.far
                )));
            }
            if !z.inside[0] && !z.inside[1] {
                z.far = z.near;
            } else {
                // (A leg with a corner has a stretch of its own, however little ground the corner
                // has: the strip beyond begins with a cut of its whole width.)
                z.far = z.far.max(z.near + LEAST_STRETCH);
            }
        }
        Ok(Self {
            centre,
            legs,
            zones,
            gaps,
            curves,
            uneven,
        })
    }
}

/// The looks of the faces of a cut across a leg.
#[derive(Clone, Copy, Debug)]
pub(super) struct Looks {
    pub road: Look,
    pub verge: Look,
    pub ground: Look,
    /// The kerb's face and the sidewalk's top on each side (the positive offsets' first), for a
    /// side that has a sidewalk.
    pub kerb: [Look; 2],
    pub sidewalk: [Look; 2],
    /// How the pictures of the verge, the sidewalk and the ground are turned against the road.
    pub verge_turn: PictureTurn,
    pub sidewalk_turn: [PictureTurn; 2],
    pub kerb_turn: [PictureTurn; 2],
    pub ground_turn: PictureTurn,
    /// How the pictures over the strips fade (a junction's faces take the opacity in the middle of
    /// the fade).
    pub fades: Fades,
    /// The fade of the picture over the sidewalk's top on each side (the positive offsets' first).
    pub sidewalk_fade: [Fade; 2],
}

/// One line of a cross-section: its distance from the road's middle, its height, and the band that
/// lies beyond it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pub lateral: f64,
    pub up: f64,
    pub band: Band,
}

/// The cross-section of a leg at a cut in its zone, as the strip laid it (or would have, where the
/// strip leaves a side out), the lines of each side from the road's edge outwards.
#[derive(Clone, Debug)]
pub(super) struct Station {
    /// The distance from the junction's centre along the leg.
    pub s: f64,
    pub place: V2,
    /// The direction of the positive offsets.
    pub side: V2,
    pub lines: [Vec<Line>; 2],
    pub looks: Looks,
}

/// The parts of a line round a gap, in the order its vertices come: along the first leg towards
/// the corner, round the corner, and out along the second leg.
const FROM: u8 = 0;
const TURN: u8 = 1;
const TO: u8 = 2;

/// A vertex of a line round a gap, and where along it it is (to be matched with those of the line
/// next to it): the part, and in it the distance from the centre along the leg (negative on the
/// first leg, so that the keys ascend along the line) or the share of the arc.
#[derive(Clone, Copy, Debug)]
struct Vert {
    key: (u8, f64),
    at: V2,
    up: f64,
}

/// The most a kerb triangle may turn the wrong way round in the plan, in square metres (twice its area).
const TURNED_KERB: f64 = 1.0e-9;

fn same_key(a: (u8, f64), b: (u8, f64)) -> bool {
    a.0 == b.0 && (a.1 - b.1).abs() < SAME
}

fn before(a: (u8, f64), b: (u8, f64)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

fn same_place(a: &Vert, b: &Vert) -> bool {
    (a.at[0] - b.at[0]).abs() < SAME && (a.at[1] - b.at[1]).abs() < SAME
}

/// The most a sharp corner's vertex is moved onto a leg's own vertex at its far mouth, in metres.
const MOST_CORNER_SHIFT: f64 = 1.0;

/// How a line of the cross-section goes round a gap.
#[derive(Clone, Copy, Debug)]
enum Turn {
    /// Straight on from the one leg's near mouth to the other's.
    Across,
    /// An arc about `centre`, of `radius[0]` where it leaves the first leg (in the direction
    /// `spokes[0]` from the centre) and `radius[1]` where it meets the second (`spokes[1]`), `ends`
    /// metres along each.
    Arc {
        centre: V2,
        spokes: [V2; 2],
        radius: [f64; 2],
        ends: [f64; 2],
    },
    /// A sharp corner at `at`, which is `ends` metres along each leg.
    Sharp { at: V2, ends: [f64; 2] },
}

/// Where a corner's kerb and sidewalk come down to the road: a corner between a leg with a kerb
/// and sidewalk on its side and a leg with none keeps them whole round the arc and brings them down
/// over the last `chords` chords of the arc, at the bare leg's end.
#[derive(Clone, Copy, Debug)]
struct Ramp {
    /// How many chords of the arc the ramp takes.
    chords: usize,
    /// The end of the arc (0 the first leg's) that has the bare leg.
    bare: usize,
}

/// How long a ramp is to be, in metres of the arc, and how many chords it has.
const RAMP_LENGTH: f64 = 3.0;
const RAMP_CHORDS: usize = 3;
/// The most of an arc a ramp takes.
const MOST_RAMP_SHARE: f64 = 0.5;
/// The most chords a corner with a ramp has.
const MOST_RAMP_STEPS: usize = 24;

/// The place `w` of the way round an arc about `centre` from the spoke `spokes[0]` to `spokes[1]`
/// (0 at the first), its radius `blend` of the way from `radius[0]` to `radius[1]`.
fn arc_place(centre: V2, spokes: [V2; 2], radius: [f64; 2], w: f64, blend: f64) -> V2 {
    let [a, b] = spokes;
    let turned = w * portable::atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
    let (cs, sn) = (portable::cos(turned), portable::sin(turned));
    let r = radius[0] + blend * (radius[1] - radius[0]);
    [
        centre[0] + (a[0] * cs - a[1] * sn) * r,
        centre[1] + (a[0] * sn + a[1] * cs) * r,
    ]
}

/// The levels of a leg's side in a gap: the distances from the centre where the lines round the gap
/// have their vertices, the farthest first, and which of them are cuts of the leg's strip.
struct Levels {
    at: Vec<f64>,
    cuts: Vec<f64>,
    /// The levels the lines beyond the road's edge have vertices at: not the cuts too near others.
    wide: Vec<f64>,
    near: f64,
}

impl Levels {
    /// Whether a line has a vertex at the level `u`: beyond its own corner's level `turn`, and for
    /// the road's edge only where the strip is cut or the hub lays the road.
    fn holds(&self, u: f64, turn: Option<f64>, edge: bool) -> bool {
        let among = |levels: &[f64]| levels.iter().any(|c| (c - u).abs() < SAME);
        turn.is_none_or(|t| u > t + SAME)
            && if edge {
                u <= self.near + SAME || among(&self.cuts)
            } else {
                among(&self.wide)
            }
    }
}

struct Builder {
    points: Vec<Point>,
    index: HashMap<Point, u32>,
    faces: Vec<LaidFace>,
    /// The opacity of the picture over the faces laid next (those whose look has one).
    over: u8,
    /// How many times the face being laid has been split into a fan already.
    depth: usize,
}

impl Builder {
    fn point(&mut self, v: &Vert) -> u32 {
        let p = fixed_point(v.at, v.up);
        *self.index.entry(p).or_insert_with(|| {
            self.points.push(p);
            (self.points.len() - 1) as u32
        })
    }

    /// A face of the vertices of `ring` (a loop of three or four), facing up.
    fn face(
        &mut self,
        ring: &[Vert],
        look: Look,
        band: Band,
        want: Option<(V2, V2)>,
        opacity: Option<&dyn Fn(&Vert) -> u8>,
    ) -> Result<(), EditError> {
        let mut ids: Vec<u32> = Vec::with_capacity(4);
        let mut kept: Vec<Vert> = Vec::with_capacity(4);
        for v in ring {
            let id = self.point(v);
            if ids.last() != Some(&id) {
                ids.push(id);
                kept.push(*v);
            }
        }
        while ids.len() > 1 && ids.first() == ids.last() {
            ids.pop();
            kept.pop();
        }
        if ids.len() < 3 {
            return Ok(());
        }
        let area = |r: &[Vert]| -> f64 {
            (0..r.len())
                .map(|k| {
                    let (a, b) = (r[k].at, r[(k + 1) % r.len()].at);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>()
                / 2.0
        };
        if area(&kept).abs() < LEAST_AREA {
            return Ok(());
        }
        if kept.len() == 4 {
            let convex = {
                let mut sign = 0.0f64;
                let mut ok = true;
                for k in 0..4 {
                    let (a, b, c) = (kept[k].at, kept[(k + 1) % 4].at, kept[(k + 2) % 4].at);
                    let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
                    if cross.abs() < 1.0e-12 {
                        continue;
                    }
                    if sign == 0.0 {
                        sign = cross.signum();
                    } else if cross.signum() != sign {
                        ok = false;
                    }
                }
                ok
            };
            if !convex {
                // Two triangles along the diagonal from the corner that points inwards.
                let total = area(&kept).signum();
                let reflex = (0..4)
                    .find(|&k| {
                        let (a, b, c) = (kept[k].at, kept[(k + 1) % 4].at, kept[(k + 2) % 4].at);
                        ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])) * total
                            < 0.0
                    })
                    .map_or(0, |k| (k + 1) % 4);
                let v = |m: usize| kept[(reflex + m) % 4];
                self.face(&[v(0), v(1), v(2)], look, band, want, opacity)?;
                return self.face(&[v(0), v(2), v(3)], look, band, want, opacity);
            }
        }
        // The outline runs clockwise seen from above (x to the right, z up) for a face that faces up.
        if area(&kept) > 0.0 {
            kept.reverse();
            ids.reverse();
        }
        let refined = refine_edges(&kept);
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for v in &kept {
            for a in 0..2 {
                lo[a] = lo[a].min(v.at[a]);
                hi[a] = hi[a].max(v.at[a]);
            }
        }
        if refined.len() > kept.len()
            || hi[0] - lo[0] > MOST_FACE_SPAN
            || hi[1] - lo[1] > MOST_FACE_SPAN
        {
            // A face too large (or with an edge too long) is laid as a fan of smaller faces round
            // its middle, over its outline split at the same places in every face that has the
            // edge, so that the neighbours' edges meet.
            if self.depth >= MOST_SPLITS {
                return Err(EditError::new(format!(
                    "a face of a junction at {:.0}, {:.0} cannot be made small enough: make the junction's ground narrower or its kerb radius smaller",
                    kept[0].at[0], kept[0].at[1]
                )));
            }
            let middle = middle_of(&refined);
            self.depth += 1;
            for k in 0..refined.len() {
                let next = refined[(k + 1) % refined.len()];
                self.face(&[middle, refined[k], next], look, band, want, opacity)
                    .inspect_err(|_| self.depth -= 1)?;
            }
            self.depth -= 1;
            return Ok(());
        }
        let corners = if ids.len() == 3 {
            [ids[0], ids[1], ids[2], ids[2]]
        } else {
            // The outline of a quad runs through its corners 0, 1, 3, 2.
            [ids[0], ids[1], ids[3], ids[2]]
        };
        // A strip's picture is laid by the face's corners: its order lays the picture's right and
        // down along the directions `want` says, as nearly as the eight orders allow.
        let look = match want.and_then(|(u, v)| {
            placement::order_for_directions(corners.map(|c| self.points[c as usize]), u, v)
        }) {
            Some(order) => Look {
                kind: placement::kind_with_order(look.kind, order),
                ..look
            },
            None => look,
        };
        self.faces.push(LaidFace {
            corners,
            look,
            band,
            opacity: if look.second_texture == 0 {
                [0; 4]
            } else if let Some(of) = opacity {
                // (The corners' order: the quad's 0, 1, 3, 2.)
                if kept.len() == 3 {
                    [of(&kept[0]), of(&kept[1]), of(&kept[2]), of(&kept[2])]
                } else {
                    [of(&kept[0]), of(&kept[1]), of(&kept[3]), of(&kept[2])]
                }
            } else {
                [self.over; 4]
            },
        });
        Ok(())
    }

    /// An upright kerb face with the corners as listed (a triangle when two are one place): its
    /// picture is laid by `look`, the order of the corners being the face's own.
    fn kerb_face(&mut self, listing: &[Vert], look: Look) {
        let mut ids: Vec<u32> = Vec::with_capacity(4);
        let mut at: Vec<V2> = Vec::with_capacity(4);
        for v in listing {
            let id = self.point(v);
            if !ids.contains(&id) {
                ids.push(id);
                at.push(v.at);
            }
        }
        let mut look = look;
        let corners = match ids.len() {
            4 => [ids[0], ids[1], ids[2], ids[3]],
            3 => {
                // A kerb leans back from the road, so its triangle seen from above runs the way
                // round a face that faces up does (the game draws that side): a triangle listed
                // the other way (at the point where a kerb comes down to nothing) is turned about,
                // its picture kept as nearly as the eight orders allow.
                let turn = (at[1][0] - at[0][0]) * (at[2][1] - at[0][1])
                    - (at[1][1] - at[0][1]) * (at[2][0] - at[0][0]);
                if turn > TURNED_KERB {
                    let own = usize::from(look.kind & 7);
                    let wanted = [
                        picture_place(PICTURE_CORNER[own * 4 + 1]),
                        picture_place(PICTURE_CORNER[own * 4]),
                        picture_place(PICTURE_CORNER[own * 4 + 2]),
                    ];
                    let error = |o: usize| -> f64 {
                        (0..3)
                            .map(|k| {
                                let c = picture_place(PICTURE_CORNER[o * 4 + k]);
                                (c[0] - wanted[k][0]).powi(2) + (c[1] - wanted[k][1]).powi(2)
                            })
                            .sum()
                    };
                    let order = (0..8).fold(own, |best, o| {
                        if error(o) + 1.0e-9 < error(best) {
                            o
                        } else {
                            best
                        }
                    });
                    look.kind = placement::kind_with_order(look.kind, order as u8);
                    [ids[1], ids[0], ids[2], ids[2]]
                } else {
                    [ids[0], ids[1], ids[2], ids[2]]
                }
            }
            _ => return,
        };
        self.faces.push(LaidFace {
            corners,
            look,
            band: Band::Kerb,
            opacity: [0; 4],
        });
    }
}

/// The stations of the legs' zones: the cross-sections the strips were laid with, by leg.
pub(super) struct LegStations {
    pub stations: Vec<Station>,
}

impl Hub {
    /// The leg a face of the hub's core lies along: the road that goes on through a hub of three
    /// legs or more, else (a square corner) the leg the face is nearer in angle.
    fn core_leg(&self, face: &[Vert]) -> usize {
        if self.legs.len() != 2 {
            return 0;
        }
        let n = face.len() as f64;
        let at = [
            face.iter().map(|v| v.at[0]).sum::<f64>() / n - self.centre[0],
            face.iter().map(|v| v.at[1]).sum::<f64>() / n - self.centre[1],
        ];
        let along = |leg: usize| {
            let d = self.legs[leg].dir();
            at[0] * d[0] + at[1] * d[1]
        };
        usize::from(along(1) > along(0))
    }

    fn near(&self, leg: usize) -> f64 {
        self.zones[leg].near
    }

    /// The first (outermost) station of a leg: the far mouth.
    fn far_station<'a>(
        &self,
        cuts: &'a [LegStations],
        leg: usize,
    ) -> Result<&'a Station, EditError> {
        cuts[leg]
            .stations
            .iter()
            .max_by(|a, b| a.s.total_cmp(&b.s))
            .ok_or_else(|| EditError::new("a junction's leg was laid with no cut in its zone"))
    }

    /// Whether line `l` of a side is on the road's edge: the road's edge itself, and a kerb's top (it
    /// stands over the edge, a little in from it when the kerb leans).
    fn is_on_edge(st: &Station, side: usize, l: f64) -> bool {
        if l == 0.0 {
            return true;
        }
        let lines = &st.lines[side];
        l.fract() == 0.0
            && lines
                .get(l as usize - 1)
                .is_some_and(|k| k.band == Band::Kerb)
    }

    /// Line `l` of a side of a leg at the station `st`: its distance from the road's middle and
    /// its height, the last line of the side's own repeated for a line it has no more of.
    fn line_at(st: &Station, side: usize, l: f64) -> Line {
        let lines = &st.lines[side];
        let last = (lines.len() - 1) as f64;
        let l = l.min(last);
        let (k, t) = (l.floor() as usize, l - l.floor());
        let (a, b) = (lines[k], lines[(k + 1).min(lines.len() - 1)]);
        if t == 0.0 {
            return a;
        }
        Line {
            lateral: a.lateral + (b.lateral - a.lateral) * t,
            up: a.up + (b.up - a.up) * t,
            band: a.band,
        }
    }

    /// A vertex of line `l` on the leg's side, `s` metres from the centre: the station's own point
    /// where there is one at `s`, else a point on the line.
    fn leg_vertex(
        &self,
        cuts: &[LegStations],
        leg: usize,
        side: usize,
        l: f64,
        s: f64,
        key: (u8, f64),
    ) -> Result<Vert, EditError> {
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let stations = &cuts[leg].stations;
        if let Some(st) = stations.iter().find(|st| (st.s - s).abs() < SAME) {
            let line = Self::line_at(st, side, l);
            return Ok(Vert {
                key,
                at: at(st.place, st.side, sign * line.lateral, [0.0; 2], 0.0),
                up: line.up,
            });
        }
        let far = self.far_station(cuts, leg)?;
        let line = Self::line_at(far, side, l);
        let nearest = stations
            .iter()
            .min_by(|a, b| (a.s - s).abs().total_cmp(&(b.s - s).abs()))
            .unwrap_or(far);
        let up = Self::line_at(nearest, side, l).up;
        let d = self.legs[leg].dir();
        let place = match &self.curves {
            Some(c) => {
                let (p, n) = c[leg].at(s);
                at(p, n, sign * line.lateral, [0.0; 2], 0.0)
            }
            None => at(self.centre, d, s, far.side, sign * line.lateral),
        };
        Ok(Vert { key, at: place, up })
    }

    /// The road's half width at a leg's far station and how far beyond its edge line `l` of a side is.
    fn measures(
        &self,
        cuts: &[LegStations],
        leg: usize,
        side: usize,
        l: f64,
    ) -> Result<(f64, f64), EditError> {
        let st = self.far_station(cuts, leg)?;
        let half = Self::line_at(st, side, 0.0).lateral;
        Ok((half, Self::line_at(st, side, l).lateral - half))
    }

    /// How line `l` goes round a gap.
    fn turn(&self, cuts: &[LegStations], gap: &Gap, l: f64) -> Result<Turn, EditError> {
        let (i, j) = (gap.from, gap.to);
        let (si, sj) = (self.legs[i].ccw_side(), 1 - self.legs[j].ccw_side());
        let ((hi, oi), (hj, oj)) = (
            self.measures(cuts, i, si, l)?,
            self.measures(cuts, j, sj, l)?,
        );
        let di = self.legs[i].dir();
        Ok(match gap.corner {
            Corner::Straight => Turn::Across,
            Corner::Inside if rounded(gap.radius, oi.max(oj)) => {
                let r = gap.radius;
                let (ti, tj, centre, spokes) = match &self.curves {
                    Some(c) => {
                        let (a, b) = (c[i].offset(si, hi + r), c[j].offset(sj, hj + r));
                        let (ti, tj, centre) = cross_lines(&a, &b).ok_or_else(|| {
                            EditError::new("the kerbs of a junction's corner do not meet")
                        })?;
                        let spoke = |p: V2| unit_of([p[0] - centre[0], p[1] - centre[1]]);
                        (ti, tj, centre, [spoke(c[i].at(ti).0), spoke(c[j].at(tj).0)])
                    }
                    None => {
                        let (ti, tj) = along(hi + r, hj + r, gap.angle);
                        let dj = self.legs[j].dir();
                        (
                            ti,
                            tj,
                            at(self.centre, ccw(di), hi + r, di, ti),
                            [[di[1], -di[0]], ccw(dj)],
                        )
                    }
                };
                Turn::Arc {
                    centre,
                    spokes,
                    radius: [r - oi, r - oj],
                    ends: [ti, tj],
                }
            }
            Corner::Inside | Corner::Outer => {
                let (ai, aj, m) = match (&self.curves, gap.corner) {
                    (Some(c), Corner::Inside) => {
                        let (a, b) = (c[i].offset(si, hi + oi), c[j].offset(sj, hj + oj));
                        cross_lines(&a, &b).ok_or_else(|| {
                            EditError::new("the lines of a junction's corner do not meet")
                        })?
                    }
                    _ => {
                        let (ai, aj) = along(hi + oi, hj + oj, gap.angle);
                        (ai, aj, at(self.centre, ccw(di), hi + oi, di, ai))
                    }
                };
                Turn::Sharp {
                    at: m,
                    ends: [ai, aj],
                }
            }
        })
    }

    /// The levels of a leg's side in a gap, from `top` down, and for each line the level of its
    /// own corner among them. `turns` are the distances along the leg where each line (the road's
    /// edge first) leaves the leg, if it does: a line's corner near a level takes that level (the
    /// road's edge only its very own, since the strip's corners lie on it). `feet` are levels of
    /// the road's edge alone.
    fn levels(
        &self,
        cuts: &[LegStations],
        leg: usize,
        top: f64,
        turns: &[Option<(f64, f64)>],
        feet: &[f64],
    ) -> (Levels, Vec<Option<f64>>) {
        let near = self.near(leg);
        let mut stations: Vec<f64> = cuts[leg]
            .stations
            .iter()
            .map(|st| st.s)
            .filter(|&s| s >= near - SAME && s <= top + SAME)
            .collect();
        if !stations.iter().any(|s| (s - near).abs() < SAME) {
            stations.push(near);
        }
        let mut levels = stations.clone();
        let mut keys = Vec::with_capacity(turns.len());
        for turn in turns {
            keys.push(turn.map(|(c, reach)| {
                let nearest = levels
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - c).abs().total_cmp(&(b - c).abs()));
                match nearest {
                    Some(u) if (u - c).abs() < reach => u,
                    _ => {
                        levels.push(c);
                        c
                    }
                }
            }));
        }
        levels.sort_by(|a, b| b.total_cmp(a));
        // The lines beyond the road's edge keep their own corners' levels and the far end, and of
        // the other levels those not too near these.
        let fixed =
            |u: f64| (u - top).abs() < SAME || keys.iter().flatten().any(|k| (k - u).abs() < SAME);
        let mut wide: Vec<f64> = Vec::with_capacity(levels.len());
        for (k, &u) in levels.iter().enumerate() {
            let below = levels[k + 1..].iter().copied().find(|&v| fixed(v));
            if fixed(u)
                || (wide.last().is_none_or(|&last| last - u >= SPARSE)
                    && below.is_none_or(|v| u - v >= SPARSE))
            {
                wide.push(u);
            }
        }
        levels.extend(feet);
        levels.sort_by(|a, b| b.total_cmp(a));
        // A long way between two levels below the near mouth is cut in equal parts.
        let mut at = Vec::with_capacity(levels.len());
        for (k, &u) in levels.iter().enumerate() {
            at.push(u);
            if let Some(&next) = levels.get(k + 1)
                && u <= near + SAME
                && u - next > LEVEL_SPAN
            {
                let parts = ((u - next) / LEVEL_SPAN).ceil() as usize;
                for m in 1..parts {
                    at.push(u - (u - next) * m as f64 / parts as f64);
                    wide.push(u - (u - next) * m as f64 / parts as f64);
                }
            }
        }
        (
            Levels {
                at,
                cuts: stations,
                wide,
                near,
            },
            keys,
        )
    }

    /// The line `l` round a gap: its vertices from the first leg's far end to the second's, at the
    /// legs' `levels` down to the line's own corner (`keys`: its level on each leg) and round its
    /// `turn`, an arc in `steps` chords.
    #[allow(clippy::too_many_arguments)] // one line of a gap is all of these
    fn line_round(
        &self,
        cuts: &[LegStations],
        gap: &Gap,
        l: f64,
        turn: &Turn,
        levels: [&Levels; 2],
        keys: [Option<f64>; 2],
        steps: usize,
        ramp: Option<Ramp>,
    ) -> Result<Vec<Vert>, EditError> {
        let (i, j) = (gap.from, gap.to);
        let (si, sj) = (self.legs[i].ccw_side(), 1 - self.legs[j].ccw_side());
        let edge = Self::is_on_edge(self.far_station(cuts, i)?, si, l);
        let up_at = |leg: usize, side: usize| -> Result<f64, EditError> {
            Ok(Self::line_at(self.far_station(cuts, leg)?, side, l).up)
        };
        let mut out: Vec<Vert> = Vec::new();
        for &u in &levels[0].at {
            if levels[0].holds(u, keys[0], edge) {
                out.push(self.leg_vertex(cuts, i, si, l, u, (FROM, -u))?);
            }
        }
        match (*turn, keys) {
            (Turn::Across, _) => {}
            (
                Turn::Arc {
                    centre,
                    spokes,
                    radius,
                    ..
                },
                [Some(ki), Some(kj)],
            ) => {
                // (The arc's ends are at the levels it took for its own.)
                out.push(self.leg_vertex(cuts, i, si, l, ki, (FROM, -ki))?);
                let (up_i, up_j) = (up_at(i, si)?, up_at(j, sj)?);
                for k in 1..steps {
                    let w = k as f64 / steps as f64;
                    // How far the line has come from the first leg's cross-section to the second's:
                    // all along the arc, or only over the ramp's chords.
                    let blend = match ramp {
                        None => w,
                        Some(r) => {
                            let share = r.chords as f64 / steps as f64;
                            let along = if r.bare == 1 { w - (1.0 - share) } else { w };
                            (along / share).clamp(0.0, 1.0)
                        }
                    };
                    out.push(Vert {
                        key: (TURN, w),
                        at: arc_place(centre, spokes, radius, w, blend),
                        up: up_i + blend * (up_j - up_i),
                    });
                }
                out.push(self.leg_vertex(cuts, j, sj, l, kj, (TO, kj))?);
            }
            (Turn::Sharp { at, ends }, [Some(ki), Some(kj)]) => {
                // The corner is the last vertex of the first leg's part and the first of the second's.
                let up = (up_at(i, si)? + up_at(j, sj)?) / 2.0;
                // A corner that took the level of a cut of the strip further out than itself
                // (`LEVEL_SNAP`) is moved onto the line's vertex at the cut, so that the band
                // reaches the strip's cut and no hole is left between the corner and the cut.
                // (A line that is a part of a wide band keeps its corner: its faces beside the
                // others' would be thin.)
                let is_cut = |l: &Levels, k: f64| l.cuts.iter().any(|c| (c - k).abs() < SAME);
                let mut at = at;
                if l.fract() == 0.0 {
                    if is_cut(levels[1], kj) && kj - ends[1] > SAME {
                        at = self.leg_vertex(cuts, j, sj, l, kj, (TO, kj))?.at;
                    } else if is_cut(levels[0], ki) && ki - ends[0] > SAME {
                        at = self.leg_vertex(cuts, i, si, l, ki, (FROM, -ki))?.at;
                    }
                }
                // Where the corner took the level of a leg's far mouth (the cut the leg's strip begins
                // at), its line goes from the strip's own vertex there, a short edge from the corner
                // when that has been moved onto the other leg's cut: the band's faces then meet the
                // strip along its first cut, with no slit between the corner and the cut.
                let at_far =
                    |l: &Levels, k: f64| is_cut(l, k) && l.cuts.iter().all(|&c| c <= k + SAME);
                let mut places = [at, at];
                if l.fract() == 0.0 {
                    let own = [
                        at_far(levels[0], ki)
                            .then(|| self.leg_vertex(cuts, i, si, l, ki, (FROM, -ki))),
                        at_far(levels[1], kj)
                            .then(|| self.leg_vertex(cuts, j, sj, l, kj, (TO, kj))),
                    ];
                    for (place, own) in places.iter_mut().zip(own) {
                        if let Some(own) = own {
                            let own = own?.at;
                            let off = ((own[0] - at[0]).powi(2) + (own[1] - at[1]).powi(2)).sqrt();
                            if off > SAME && off < MOST_CORNER_SHIFT {
                                *place = own;
                            }
                        }
                    }
                }
                for (key, at) in [(FROM, -ki), (TO, kj)].into_iter().zip(places) {
                    out.push(Vert { key, at, up });
                }
            }
            _ => return Err(EditError::new("a junction's line turns at no level")),
        }
        for &u in levels[1].at.iter().rev() {
            if levels[1].holds(u, keys[1], edge) {
                out.push(self.leg_vertex(cuts, j, sj, l, u, (TO, u))?);
            }
        }
        Ok(out)
    }

    /// The look of the junction's road: the one the most metres of road width round it have, the
    /// first leg's of those that have the same.
    fn road_look(&self, looks: &[Looks]) -> Look {
        let mut best = (looks[0].road, 0.0);
        for own in looks {
            let width: f64 = self
                .legs
                .iter()
                .zip(looks)
                .filter(|(_, other)| other.road == own.road)
                .map(|(leg, _)| 2.0 * leg.half)
                .sum();
            if width > best.1 + SAME {
                best = (own.road, width);
            }
        }
        best.0
    }

    /// The hub laid, from the cuts the legs' strips were laid with.
    pub fn build(&self, cuts: &[LegStations]) -> Result<Laid, EditError> {
        let bare = bare_sides(cuts);
        let padded = pad_walks(cuts);
        let cuts = padded.as_slice();
        let mut b = Builder {
            points: Vec::new(),
            index: HashMap::new(),
            faces: Vec::new(),
            over: 0,
            depth: 0,
        };
        let looks: Vec<Looks> = (0..self.legs.len())
            .map(|leg| self.far_station(cuts, leg).map(|st| st.looks))
            .collect::<Result<_, _>>()?;
        let road_look = self.road_look(&looks);
        // The gaps where the road's edge runs straight on are laid last: their road's edge has
        // vertices abeam of those of the legs' other sides.
        let edges: Vec<Turn> = self
            .gaps
            .iter()
            .map(|gap| self.turn(cuts, gap, 0.0))
            .collect::<Result<_, _>>()?;
        let mut order: Vec<usize> = (0..self.gaps.len()).collect();
        order.sort_by_key(|&g| matches!(edges[g], Turn::Across));
        // The road's edge round each gap, as the first leg's part down to the throat (where the
        // edge turns) and the second leg's part from it.
        let mut sides: Vec<[Vec<Vert>; 2]> = vec![[Vec::new(), Vec::new()]; self.gaps.len()];
        let mut cores: Vec<Vec<Vert>> = vec![Vec::new(); self.gaps.len()];
        for g in order {
            let gap = &self.gaps[g];
            let (i, j) = (gap.from, gap.to);
            let (si, sj) = (self.legs[i].ccw_side(), 1 - self.legs[j].ccw_side());
            let station = self.far_station(cuts, i)?;
            let count = station.lines[si]
                .len()
                .max(self.far_station(cuts, j)?.lines[sj].len());
            // A band that is long across a sharp corner is cut in parts, so that no face is too wide.
            let sharp = portable::sin(gap.angle.min(std::f64::consts::TAU - gap.angle) / 2.0);
            let mut positions: Vec<f64> = Vec::new();
            for l in 0..count {
                positions.push(l as f64);
                if l + 1 < count {
                    let width = (Self::line_at(station, si, (l + 1) as f64).lateral
                        - Self::line_at(station, si, l as f64).lateral)
                        .abs();
                    let parts = (width / sharp.max(0.1) / BAND_SPAN).ceil().max(1.0) as usize;
                    for k in 1..parts {
                        positions.push(l as f64 + k as f64 / parts as f64);
                    }
                }
            }
            let turns: Vec<Turn> = positions
                .iter()
                .map(|&l| self.turn(cuts, gap, l))
                .collect::<Result<_, _>>()?;
            // Where the edge runs straight on: the places abeam of the vertices of each leg's
            // other side, its throat (for every line) and those between it and the mouth (for the
            // road's edge).
            let abeam = |leg: usize, other: &[Vert], throat: Option<&Vert>| {
                let d = self.legs[leg].dir();
                let level = |v: &Vert| {
                    (v.at[0] - self.centre[0]) * d[0] + (v.at[1] - self.centre[1]) * d[1]
                };
                let near = self.near(leg);
                let throat = throat
                    .map(level)
                    .filter(|&q| q > LEVEL_SNAP && q < near - LEVEL_SNAP);
                let mut feet: Vec<f64> = Vec::new();
                if let Some(q) = throat {
                    for u in other.iter().map(level) {
                        if u > q + LEAST_FOOT
                            && u < near - LEAST_FOOT
                            && feet.iter().all(|f| (f - u).abs() >= LEAST_FOOT)
                        {
                            feet.push(u);
                        }
                    }
                }
                (throat, feet)
            };
            let across = matches!(edges[g], Turn::Across);
            let (foot_i, feet_i) = match self.gaps.iter().position(|o| o.to == i) {
                Some(o) if across => abeam(i, &sides[o][1], sides[o][1].first()),
                _ => (None, Vec::new()),
            };
            let (foot_j, feet_j) = match self.gaps.iter().position(|o| o.from == j) {
                Some(o) if across => abeam(j, &sides[o][0], sides[o][0].last()),
                _ => (None, Vec::new()),
            };
            let feet = [foot_i, foot_j];
            let on_edge = |l: f64| Self::is_on_edge(station, si, l);
            // Where each line leaves a leg, and how near a level that is to be that level: the
            // road's edge only its very own (the strip's corners lie on it), but for an arc, which
            // may as well begin at a mouth it ends a little short of.
            let leaves = |end: usize| -> Vec<Option<(f64, f64)>> {
                turns
                    .iter()
                    .enumerate()
                    .map(|(p, turn)| {
                        // (The kerb's top has the road's edge's places: it stands over it.)
                        let reach = match (on_edge(positions[p]), turn) {
                            (true, Turn::Arc { .. }) => LEAST_FOOT,
                            (true, _) => SAME,
                            _ => LEVEL_SNAP,
                        };
                        match turn {
                            Turn::Across => feet[end].map(|q| (q, reach)),
                            Turn::Arc { ends, .. } | Turn::Sharp { ends, .. } => {
                                Some((ends[end], reach))
                            }
                        }
                    })
                    .collect()
            };
            let top = |z: &Zone, side: usize| if z.inside[side] { z.far } else { z.near };
            let (levels_i, keys_i) =
                self.levels(cuts, i, top(&self.zones[i], si), &leaves(0), &feet_i);
            let (levels_j, keys_j) =
                self.levels(cuts, j, top(&self.zones[j], sj), &leaves(1), &feet_j);
            let sweep = std::f64::consts::PI - gap.angle;
            let mut steps = arc_steps(gap.radius, sweep);
            // A corner between a leg with a kerb and sidewalk and one with none: they stay whole
            // round the arc and come down in a ramp at the bare leg's end.
            let ramp = match (bare[i][si], bare[j][sj]) {
                (a, b) if a != b && gap.radius > 0.0 => {
                    let share = (RAMP_LENGTH / (gap.radius * sweep)).clamp(0.0, MOST_RAMP_SHARE);
                    let wanted = (RAMP_CHORDS as f64 / share.max(f64::EPSILON)).ceil() as usize;
                    steps = steps
                        .max((wanted + wanted % 2).min(MOST_RAMP_STEPS))
                        .max(2 * RAMP_CHORDS);
                    Some(Ramp {
                        chords: RAMP_CHORDS,
                        bare: usize::from(b),
                    })
                }
                _ => None,
            };
            let mut chains: Vec<Vec<Vert>> = Vec::with_capacity(positions.len());
            for (p, &l) in positions.iter().enumerate() {
                // (A line that runs straight on has vertices at every level.)
                let keys = match turns[p] {
                    Turn::Across => [None, None],
                    _ => [keys_i[p], keys_j[p]],
                };
                chains.push(self.line_round(
                    cuts,
                    gap,
                    l,
                    &turns[p],
                    [&levels_i, &levels_j],
                    keys,
                    steps,
                    ramp,
                )?);
            }
            // Round the corner the bands take the looks of the leg whose road is the junction's.
            let corner = if looks[i].road != road_look && looks[j].road == road_look {
                j
            } else {
                i
            };
            for (m, w) in positions.windows(2).enumerate() {
                let band = Self::line_at(station, si, w[0]).band;
                // Where this band lies in its cross-section band (a wide one is cut in parts), for
                // the fade of the picture over it: nothing to the road's side, whole beyond.
                let first = w[0].floor();
                let shares = (w[0] - first, w[1] - first);
                let sharp = band == Band::Sidewalk
                    && (matches!(turns[m], Turn::Sharp { .. })
                        || matches!(turns[m + 1], Turn::Sharp { .. }));
                let rings = if band == Band::Kerb {
                    strip_raw(&chains[m], &chains[m + 1])
                } else if sharp {
                    strip(&chains[m], &chains[m + 1])
                } else {
                    into_quads(strip(&chains[m], &chains[m + 1]))
                };
                for ring in rings {
                    let leg = if band == Band::Sidewalk {
                        leg_of(&ring, i, j, corner)
                    } else if ring.iter().all(|v| v.key.0 == FROM) {
                        i
                    } else if ring.iter().all(|v| v.key.0 == TO) {
                        j
                    } else {
                        corner
                    };
                    let side = if leg == i { si } else { sj };
                    // The flat padding of a leg with no kerb and sidewalk has no width. Along a
                    // leg that bends, its two lines' vertices are at different places along one
                    // curve: what lies between them is no face (slivers on one another).
                    let along_one = if ring.iter().all(|v| v.key.0 == FROM) {
                        Some((i, si))
                    } else if ring.iter().all(|v| v.key.0 == TO) {
                        Some((j, sj))
                    } else {
                        None
                    };
                    if matches!(band, Band::Kerb | Band::Sidewalk)
                        && along_one.is_some_and(|(l, n)| bare[l][n])
                        && is_flat_sliver(&ring)
                    {
                        continue;
                    }
                    // A leg with no kerb and sidewalk has no looks for them: the faces of its flat
                    // padding take those of the leg that has them.
                    let (leg, side) =
                        if matches!(band, Band::Kerb | Band::Sidewalk) && bare[leg][side] {
                            let other = if leg == i { (j, sj) } else { (i, si) };
                            let any = (0..self.legs.len())
                                .flat_map(|l| [(l, 0), (l, 1)])
                                .find(|&(l, n)| !bare[l][n]);
                            if bare[other.0][other.1] {
                                any.unwrap_or(other)
                            } else {
                                other
                            }
                        } else {
                            (leg, side)
                        };
                    let along_leg = |part: u8| match part {
                        FROM => !self.legs[i].forward,
                        TO => self.legs[j].forward,
                        _ => {
                            if corner == i {
                                !self.legs[i].forward
                            } else {
                                self.legs[j].forward
                            }
                        }
                    };
                    if band == Band::Kerb {
                        let base = if side == 0 {
                            road_looks::ROAD_SIDE_ORDER
                        } else {
                            road_looks::FAR_SIDE_ORDER
                        };
                        let order = looks[leg].kerb_turn[side].order_in_face(base);
                        let look = Look {
                            kind: placement::kind_with_order(looks[leg].kerb[side].kind, order),
                            ..looks[leg].kerb[side]
                        };
                        if let [f0, f1, t1, t0] = ring[..] {
                            // As the strip lists a kerb: the top's corners then the foot's, along
                            // the road's way (the foot's then the top's on the other side).
                            let with_way = along_leg(f0.key.0);
                            let (a0, a1, b0, b1) = if with_way {
                                (t0, t1, f0, f1)
                            } else {
                                (t1, t0, f1, f0)
                            };
                            if side == 0 {
                                b.kerb_face(&[a0, a1, b0, b1], look);
                            } else {
                                b.kerb_face(&[b0, b1, a0, a1], look);
                            }
                        } else {
                            b.kerb_face(&ring, look);
                        }
                        continue;
                    }
                    let (look, turn, fade) = match band {
                        Band::Sidewalk => (
                            looks[leg].sidewalk[side],
                            looks[leg].sidewalk_turn[side],
                            looks[leg].sidewalk_fade[side],
                        ),
                        Band::Road | Band::Verge => (
                            looks[leg].verge,
                            looks[leg].verge_turn,
                            looks[leg].fades.verge,
                        ),
                        _ => (
                            looks[leg].ground,
                            looks[leg].ground_turn,
                            looks[leg].fades.ground,
                        ),
                    };
                    let band = if band == Band::Road {
                        Band::Verge
                    } else {
                        band
                    };
                    // A picture follows its own leg's edge round a sharp corner.
                    let own: Vec<Vert>;
                    let edge: &[Vert] = match ring.iter().map(|v| v.key.0).min() {
                        Some(part) if sharp && ring.iter().all(|v| v.key.0 == part) => {
                            own = chains[0]
                                .iter()
                                .filter(|v| v.key.0 == part)
                                .copied()
                                .collect();
                            &own
                        }
                        _ => &chains[0],
                    };
                    let want = turned_directions(edge, &ring, side == 0, band, turn);
                    let near = fade.at(false);
                    let span = fade.at(true);
                    let sidewalk = band == Band::Sidewalk;
                    let of = |v: &Vert| -> u8 {
                        if !sidewalk {
                            return fade.middle();
                        }
                        let on = |chain: &[Vert]| {
                            chain
                                .iter()
                                .any(|c| same_key(c.key, v.key) && same_place(c, v))
                        };
                        let share = if on(&chains[m + 1]) && !on(&chains[m]) {
                            shares.1
                        } else {
                            shares.0
                        };
                        (f64::from(near) + (f64::from(span) - f64::from(near)) * share).round()
                            as u8
                    };
                    b.face(&ring, look, band, want, Some(&of))?;
                }
            }
            // The road's edge between the two near mouths, and where in it each leg's part ends: at
            // the arc's middle where the leg's mouth is at the arc's end, else at its own end of
            // the turn (the rest of the turn is the core's).
            let (near_i, near_j) = (self.near(i), self.near(j));
            let edge: Vec<Vert> = chains[0]
                .iter()
                .filter(|v| match v.key.0 {
                    FROM => -v.key.1 <= near_i + SAME,
                    TO => v.key.1 <= near_j + SAME,
                    _ => true,
                })
                .copied()
                .collect();
            let middle = edge
                .iter()
                .position(|v| v.key.0 == TURN && (v.key.1 - 0.5).abs() < SAME);
            let last_from = edge.iter().rposition(|v| v.key.0 == FROM);
            let first_to = edge.iter().position(|v| v.key.0 == TO);
            let (Some(last_from), Some(first_to)) = (last_from, first_to) else {
                return Err(EditError::new(
                    "a junction's road has no edge round a corner",
                ));
            };
            let at_mouth = |v: &Vert, near: f64| v.key.1.abs() >= near - LEAST_FOOT;
            let from_end = match middle {
                Some(m) if at_mouth(&edge[last_from], near_i) => m,
                _ => last_from,
            };
            let to_start = match middle {
                Some(m) if at_mouth(&edge[first_to], near_j) => m,
                _ => first_to,
            };
            sides[g] = [edge[..=from_end].to_vec(), edge[to_start..].to_vec()];
            cores[g] = edge[from_end..=to_start].to_vec();
        }
        // The road: each leg's part between its near mouth and its throat, and the core between the
        // throats.
        // Each part's faces lie along the road they continue: a leg's part along its leg, the core of
        // a hub along the road that goes on through it, and the two halves of a square corner's
        // core, split at its diagonal, each along its own leg.
        let mut road: Vec<(usize, Vec<Vec<Vert>>)> = Vec::new();
        for leg in 0..self.legs.len() {
            let mut ring: Vec<Vert> = Vec::new();
            for (gap, side) in self.gaps.iter().zip(&sides) {
                if gap.from == leg {
                    ring.splice(0..0, side[0].iter().copied());
                }
                if gap.to == leg {
                    ring.extend(side[1].iter().copied());
                }
            }
            road.push((leg, cut_up(&outline(ring), None)));
        }
        let core = outline(cores.concat());
        if !core.is_empty() {
            let hub = Vert {
                key: (TURN, 0.5),
                at: self.centre,
                up: core.iter().map(|v| v.up).sum::<f64>() / core.len() as f64,
            };
            let mut halves: Vec<(usize, Vec<Vec<Vert>>)> = Vec::new();
            for face in cut_up(&core, Some(hub)) {
                let leg = self.core_leg(&face);
                match halves.iter_mut().find(|h| h.0 == leg) {
                    Some(h) => h.1.push(face),
                    None => halves.push((leg, vec![face])),
                }
            }
            road.extend(halves);
        }
        b.over = looks.first().map_or(0, |l| l.fades.road.middle());
        let tagged: Vec<(usize, Vec<Vert>)> = road
            .into_iter()
            .flat_map(|(leg, faces)| faces.into_iter().map(move |f| (leg, f)))
            .collect();
        for (leg, ring) in into_quads_tagged(tagged, self.legs.len() == 2) {
            let want = road_picture(self.legs[leg].tangent, road_look);
            b.face(&ring, road_look, Band::Road, want, None)?;
        }
        Ok(Laid {
            points: b.points,
            faces: b.faces,
            road_face: Vec::new(),
            along: Vec::new(),
            water_points: Vec::new(),
            water_faces: Vec::new(),
            warnings: Vec::new(),
            stations: Vec::new(),
            face_cut: Vec::new(),
            shape: Vec::new(),
            land: Vec::new(),
            kept: Vec::new(),
            squeezes: Vec::new(),
        })
    }
}

/// Where the picture of a road face lies when it lies along a road that runs along `tangent` (the
/// way of larger ways): its right and down, as the road's own strip lays its faces with the picture's
/// order `look` has.
pub(super) fn road_picture(tangent: V2, look: Look) -> Option<(V2, V2)> {
    let side = [-tangent[1], tangent[0]];
    let at = |along: f64, across: f64| -> Point {
        fixed_point(
            [
                100.0 + tangent[0] * along + side[0] * across,
                100.0 + tangent[1] * along + side[1] * across,
            ],
            0.0,
        )
    };
    // The strip lists a road face's corners as its right edge's two (along the way), then its left's.
    let corners = [at(0.0, 4.0), at(8.0, 4.0), at(0.0, -4.0), at(8.0, -4.0)];
    placement::directions_of(look.kind & 7, corners)
}

/// Where the picture of a strip's face lies: its right and down on the ground `ring` beside the road's edge
/// `edge` (the polyline of the road's border on this side): the picture's right runs along the edge
/// and its down towards the road, as a road's own strip lays its verge (the ground's down runs away
/// from the road on the strip's negative side, as the strip lays that), then turned by `turn`. The
/// face's side of the road (`positive`: the strip's positive offsets) gives the picture the
/// handedness the strip has. `None` for a face on its edge or an edge with no length.
fn turned_directions(
    edge: &[Vert],
    ring: &[Vert],
    positive: bool,
    band: Band,
    turn: PictureTurn,
) -> Option<(V2, V2)> {
    let c = {
        let n = ring.len() as f64;
        [
            ring.iter().map(|v| v.at[0]).sum::<f64>() / n,
            ring.iter().map(|v| v.at[1]).sum::<f64>() / n,
        ]
    };
    let mut nearest: Option<(f64, V2, V2)> = None;
    for w in edge.windows(2) {
        let (a, b) = (w[0].at, w[1].at);
        let d = [b[0] - a[0], b[1] - a[1]];
        let long2 = d[0] * d[0] + d[1] * d[1];
        if long2 < 1.0e-12 {
            continue;
        }
        let share = (((c[0] - a[0]) * d[0] + (c[1] - a[1]) * d[1]) / long2).clamp(0.0, 1.0);
        let q = [a[0] + d[0] * share, a[1] + d[1] * share];
        let apart = (c[0] - q[0]).powi(2) + (c[1] - q[1]).powi(2);
        if nearest.is_none_or(|(best, _, _)| apart < best) {
            nearest = Some((apart, d, q));
        }
    }
    let (apart, d, q) = nearest?;
    if apart < 1.0e-12 {
        return None;
    }
    let (d, towards) = (unit_of(d), unit_of([q[0] - c[0], q[1] - c[1]]));
    // The picture's right is the way the strip runs: its handedness against the road (the right
    // and the down turn one way on the positive side, the other on the negative) picks which of
    // the edge's two directions.
    let handed = |t: V2| t[0] * towards[1] - t[1] * towards[0];
    let along = if (handed(d) < 0.0) == positive {
        d
    } else {
        [-d[0], -d[1]]
    };
    let down = if band == Band::Ground && !positive {
        [-towards[0], -towards[1]]
    } else {
        towards
    };
    let (u, v) = turn.directions(along, down);
    Some((u, v))
}

/// A loop of vertices with no place twice in a row (nor at its two ends).
fn outline(mut ring: Vec<Vert>) -> Vec<Vert> {
    ring.dedup_by(|a, b| same_place(a, b));
    while ring.len() > 1 && same_place(&ring[0], &ring[ring.len() - 1]) {
        ring.pop();
    }
    ring
}

/// Twice the area of a loop, positive anticlockwise.
fn twice_area(ring: &[Vert]) -> f64 {
    (0..ring.len())
        .map(|k| {
            let (a, b) = (ring[k].at, ring[(k + 1) % ring.len()].at);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// How thin a level loop is to be a sliver, in metres (its area over its longest edge).
const SLIVER: f64 = 0.06;

/// Whether the loop is level and no wider than a sliver.
fn is_flat_sliver(ring: &[Vert]) -> bool {
    let level = ring.iter().all(|v| (v.up - ring[0].up).abs() < 1.0e-9);
    let longest = (0..ring.len())
        .map(|k| {
            let (a, b) = (ring[k].at, ring[(k + 1) % ring.len()].at);
            ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
        })
        .fold(0.0, f64::max);
    level && twice_area(ring).abs() <= 2.0 * SLIVER * longest
}

/// A face's loop as it is worth laying: no place twice, and nothing for a loop with no area.
fn tidy(ring: Vec<Vert>) -> Option<Vec<Vert>> {
    let ring = outline(ring);
    (ring.len() >= 3 && twice_area(&ring).abs() / 2.0 >= LEAST_AREA).then_some(ring)
}

/// The least angle at a corner of a face, in degrees.
fn least_corner(ring: &[Vert]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|k| {
            let (a, b, c) = (ring[(k + n - 1) % n].at, ring[k].at, ring[(k + 1) % n].at);
            let (u, w) = ([a[0] - b[0], a[1] - b[1]], [c[0] - b[0], c[1] - b[1]]);
            portable::atan2((u[0] * w[1] - u[1] * w[0]).abs(), u[0] * w[0] + u[1] * w[1])
                .to_degrees()
        })
        .fold(180.0, f64::min)
}

/// The faces of a part of the road with the outline `ring`: its best triangles joined into
/// quadrilaterals, or, for a part with more than four corners about the place `middle`, a fan from
/// there joined the same way, whichever has the wider least angle.
fn cut_up(ring: &[Vert], middle: Option<Vert>) -> Vec<Vec<Vert>> {
    let from_outline: Vec<Vec<Vert>> = triangulate(ring)
        .into_iter()
        .filter_map(|[a, c, d]| tidy(vec![ring[a], ring[c], ring[d]]))
        .collect();
    let plain = into_quads(from_outline);
    let Some(middle) = middle.filter(|_| ring.len() > 4) else {
        return plain;
    };
    // (A fan is whole only where the middle sees every side of the outline from within.)
    let way = twice_area(ring).signum();
    let n = ring.len();
    let seen = (0..n).all(|k| twice_area(&[middle, ring[k], ring[(k + 1) % n]]) * way > LEAST_AREA);
    if !seen {
        return plain;
    }
    let fan = into_quads(
        (0..n)
            .map(|k| vec![middle, ring[k], ring[(k + 1) % n]])
            .collect(),
    );
    let worst = |faces: &[Vec<Vert>]| faces.iter().map(|f| least_corner(f)).fold(180.0, f64::min);
    if worst(&fan) > worst(&plain) {
        fan
    } else {
        plain
    }
}

/// How far the corners of the quadrilateral `ring` are from square at the most, in degrees, if it
/// is one worth making of two triangles: convex, with no corner too sharp or too open.
fn quad_score(ring: &[Vert; 4]) -> Option<f64> {
    let way = twice_area(ring).signum();
    let mut worst = 0.0f64;
    for k in 0..4 {
        let (a, b, c) = (ring[(k + 3) % 4].at, ring[k].at, ring[(k + 1) % 4].at);
        let (u, w) = ([a[0] - b[0], a[1] - b[1]], [c[0] - b[0], c[1] - b[1]]);
        let cross = w[0] * u[1] - w[1] * u[0];
        if cross * way <= 0.0 {
            return None;
        }
        let angle = portable::atan2(cross.abs(), u[0] * w[0] + u[1] * w[1]).to_degrees();
        if !(LEAST_QUAD_CORNER..=MOST_QUAD_CORNER).contains(&angle) {
            return None;
        }
        worst = worst.max((angle - 90.0).abs());
    }
    Some(worst)
}

/// The faces with their triangles joined in pairs into quadrilaterals where two that share an edge
/// make a good one, the squarest pairs first.
fn into_quads(faces: Vec<Vec<Vert>>) -> Vec<Vec<Vert>> {
    into_quads_tagged(faces.into_iter().map(|f| ((), f)).collect(), false)
        .into_iter()
        .map(|(_, f)| f)
        .collect()
}

/// `into_quads` for faces that each carry a tag: a pair of triangles takes the first's, and with
/// `same` only triangles with one tag are paired.
fn into_quads_tagged<T: Copy + PartialEq>(
    tagged: Vec<(T, Vec<Vert>)>,
    same: bool,
) -> Vec<(T, Vec<Vert>)> {
    let (tags, faces): (Vec<T>, Vec<Vec<Vert>>) = tagged.into_iter().unzip();
    let mut pairs: Vec<(f64, usize, usize, [Vert; 4])> = Vec::new();
    for (m, first) in faces.iter().enumerate() {
        if first.len() != 3 {
            continue;
        }
        for (n, second) in faces.iter().enumerate().skip(m + 1) {
            if second.len() != 3 {
                continue;
            }
            // The corner of each that the other has not, if the other two are shared.
            let alone = |one: &[Vert], other: &[Vert]| -> Option<usize> {
                let mut found = None;
                for (k, v) in one.iter().enumerate() {
                    if !other.iter().any(|o| same_place(v, o)) {
                        if found.is_some() {
                            return None;
                        }
                        found = Some(k);
                    }
                }
                found
            };
            if same && tags[m] != tags[n] {
                continue;
            }
            let (Some(a), Some(c)) = (alone(first, second), alone(second, first)) else {
                continue;
            };
            let ring = [first[a], first[(a + 1) % 3], second[c], first[(a + 2) % 3]];
            if let Some(score) = quad_score(&ring) {
                pairs.push((score, m, n, ring));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut joined: Vec<Option<[Vert; 4]>> = vec![None; faces.len()];
    let mut taken = vec![false; faces.len()];
    for (_, m, n, ring) in pairs {
        if !taken[m] && !taken[n] {
            taken[m] = true;
            taken[n] = true;
            joined[m] = Some(ring);
        }
    }
    let mut out = Vec::with_capacity(faces.len());
    for (k, face) in faces.into_iter().enumerate() {
        match joined[k] {
            Some(ring) => out.push((tags[k], ring.to_vec())),
            None if taken[k] => {}
            None => out.push((tags[k], face)),
        }
    }
    out
}

/// Triangles for the polygon `ring` (a simple polygon, either way round) with the least total of
/// the longest side squared over the area (the thin triangles cost the most): the vertices' indices.
fn triangulate(ring: &[Vert]) -> Vec<[usize; 3]> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    let pt = |k: usize| ring[k].at;
    let twice = |a: usize, b: usize, c: usize| -> f64 {
        let (p, q, r) = (pt(a), pt(b), pt(c));
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let whole: f64 = (0..n).map(|k| twice(0, k, (k + 1) % n)).sum();
    let sign = if whole < 0.0 { -1.0 } else { 1.0 };
    const BAD: f64 = 1.0e12;
    let triangle_cost = |a: usize, b: usize, c: usize| -> f64 {
        let area = twice(a, b, c) * sign;
        if area <= 1.0e-9 {
            return BAD;
        }
        let side2 = |p: usize, q: usize| {
            let (u, v) = (pt(p), pt(q));
            (u[0] - v[0]).powi(2) + (u[1] - v[1]).powi(2)
        };
        let longest = side2(a, b).max(side2(b, c)).max(side2(c, a));
        // No other vertex lies inside.
        let inside = (0..n).any(|k| {
            k != a
                && k != b
                && k != c
                && twice(a, b, k) * sign > 1.0e-9
                && twice(b, c, k) * sign > 1.0e-9
                && twice(c, a, k) * sign > 1.0e-9
        });
        if inside {
            return BAD;
        }
        longest / (area / 2.0)
    };
    let mut cost = vec![vec![0.0f64; n]; n];
    let mut split = vec![vec![0usize; n]; n];
    for len in 2..n {
        for i in 0..n - len {
            let j = i + len;
            let mut best = f64::INFINITY;
            for k in i + 1..j {
                let c = cost[i][k] + cost[k][j] + triangle_cost(i, k, j);
                if c < best {
                    best = c;
                    split[i][j] = k;
                }
            }
            cost[i][j] = best;
        }
    }
    let mut out = Vec::with_capacity(n - 2);
    let mut stack = vec![(0, n - 1)];
    while let Some((i, j)) = stack.pop() {
        if j - i < 2 {
            continue;
        }
        let k = split[i][j];
        out.push([i, k, j]);
        stack.push((i, k));
        stack.push((k, j));
    }
    out
}

/// The faces between two lines of vertices, matched by their keys: a quadrilateral where both
/// lines go on to vertices of one key, else a triangle to the line that is behind.
/// For each leg and side, whether it has no kerb and sidewalk where another side of the junction has
/// them (`pad_walks` gives it flat ones).
fn bare_sides(cuts: &[LegStations]) -> Vec<[bool; 2]> {
    let has = |lines: &[Line]| lines.first().is_some_and(|l| l.band == Band::Kerb);
    let any = cuts
        .iter()
        .flat_map(|c| &c.stations)
        .any(|st| st.lines.iter().any(|l| has(l)));
    cuts.iter()
        .map(|c| {
            let side = |n: usize| {
                any && c
                    .stations
                    .iter()
                    .max_by(|a, b| a.s.total_cmp(&b.s))
                    .is_some_and(|st| !has(&st.lines[n]))
            };
            [side(0), side(1)]
        })
        .collect()
}

/// The legs' stations with a kerb and a sidewalk of no height and no width on every side that has
/// none, where any other side of the junction has one: all the lines of a gap's two sides then
/// pair, and a kerb that one leg has is brought down to the road's edge round the corner by the
/// other's.
fn pad_walks(cuts: &[LegStations]) -> Vec<LegStations> {
    let has = |lines: &[Line]| lines.first().is_some_and(|l| l.band == Band::Kerb);
    let any = cuts
        .iter()
        .flat_map(|c| &c.stations)
        .any(|st| st.lines.iter().any(|l| has(l)));
    cuts.iter()
        .map(|c| LegStations {
            stations: c
                .stations
                .iter()
                .map(|st| {
                    let mut st = st.clone();
                    if any {
                        for lines in &mut st.lines {
                            if let Some(&edge) = lines.first()
                                && !has(lines)
                            {
                                lines.splice(
                                    0..0,
                                    [
                                        Line {
                                            band: Band::Kerb,
                                            ..edge
                                        },
                                        Line {
                                            band: Band::Sidewalk,
                                            ..edge
                                        },
                                    ],
                                );
                            }
                        }
                    }
                    st
                })
                .collect(),
        })
        .collect()
}

fn strip(inner: &[Vert], outer: &[Vert]) -> Vec<Vec<Vert>> {
    strip_raw(inner, outer)
        .into_iter()
        .filter_map(tidy)
        .collect()
}

/// The leg a face laid round a gap follows: the one all its corners (the places it has more than
/// once aside) are on, else the gap's `corner` leg.
fn leg_of(ring: &[Vert], i: usize, j: usize, corner: usize) -> usize {
    let mut parts = ring
        .iter()
        .enumerate()
        .filter(|(n, v)| {
            ring.iter()
                .enumerate()
                .all(|(m, o)| m == *n || !same_place(v, o) || o.key.0 == v.key.0)
        })
        .map(|(_, v)| v.key.0);
    let first = parts.next();
    match first {
        Some(FROM) if parts.all(|p| p == FROM) => i,
        Some(TO) if parts.all(|p| p == TO) => j,
        _ => corner,
    }
}

/// The faces between two lines of vertices as `strip` makes them, each as it comes (a kerb's
/// faces stand upright or lean, and have no worth-while area seen from above).
fn strip_raw(inner: &[Vert], outer: &[Vert]) -> Vec<Vec<Vert>> {
    let mut out: Vec<Vec<Vert>> = Vec::new();
    if inner.is_empty() || outer.is_empty() {
        return out;
    }
    let (mut i, mut j) = (0, 0);
    while i + 1 < inner.len() || j + 1 < outer.len() {
        let next_i = inner.get(i + 1).map(|v| v.key);
        let next_o = outer.get(j + 1).map(|v| v.key);
        let ring = match (next_i, next_o) {
            (Some(x), Some(y)) if same_key(x, y) => {
                i += 1;
                j += 1;
                vec![inner[i - 1], inner[i], outer[j], outer[j - 1]]
            }
            (Some(x), Some(y)) if before(x, y) => {
                i += 1;
                vec![inner[i - 1], inner[i], outer[j]]
            }
            (Some(_), None) => {
                i += 1;
                vec![inner[i - 1], inner[i], outer[j]]
            }
            _ => {
                j += 1;
                vec![inner[i], outer[j], outer[j - 1]]
            }
        };
        out.push(ring);
    }
    out
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn a_road_picture_runs_along_the_way_it_is_laid_for() {
        let look = Look::default();
        for tangent in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.6, 0.8]] {
            let (u, v) = road_picture(tangent, look).expect("a road face has axes");
            // The picture's right or its down runs along the road, the other across it.
            let along = |d: V2| (d[0] * tangent[0] + d[1] * tangent[1]).abs();
            assert!(
                (along(u) > 0.99 && along(v) < 0.01) || (along(v) > 0.99 && along(u) < 0.01),
                "{tangent:?}: {u:?} {v:?}"
            );
        }
        // Turned a quarter, the same road's picture runs the other way.
        assert_ne!(
            road_picture([1.0, 0.0], look),
            road_picture([0.0, 1.0], look)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far along each leg the outermost lines of a corner meet.
    fn meets(angle: f64, reach: [f64; 2]) -> (f64, f64) {
        along(reach[0], reach[1], angle)
    }

    #[test]
    fn a_corner_with_room_on_both_legs_keeps_the_ground_it_wants() {
        let right = std::f64::consts::FRAC_PI_2;
        assert_eq!(
            fitted_reach(right, [40.0, 40.0], [50.0, f64::INFINITY], [5.0, 5.0]),
            [40.0, 40.0]
        );
    }

    #[test]
    fn a_leg_short_of_room_cuts_the_other_legs_ground_and_keeps_its_own() {
        // At a right angle the ground of the second leg lies along the first: 12 m of room on the
        // first leaves the second 12 m, and the first keeps its 40.
        let right = std::f64::consts::FRAC_PI_2;
        let fitted = fitted_reach(right, [40.0, 40.0], [12.0, f64::INFINITY], [5.0, 5.0]);
        assert!((fitted[0] - 40.0).abs() < 1.0e-9 && (fitted[1] - 12.0).abs() < 1.0e-9);
        assert!(meets(right, fitted).0 <= 12.0 + 1.0e-9);
        // Never under the floor, though the lines then meet beyond the room.
        let fitted = fitted_reach(right, [40.0, 40.0], [3.0, f64::INFINITY], [5.0, 5.0]);
        assert!((fitted[1] - 5.0).abs() < 1.0e-9);
    }

    #[test]
    fn in_a_narrow_corner_the_short_legs_own_ground_gives_way_too() {
        // At 36 degrees a leg's own ground lies along it as well: with the other at its least,
        // its own is cut until the lines meet within its room (or it is at its least).
        let angle = 36.0f64.to_radians();
        let fitted = fitted_reach(angle, [40.0, 40.0], [30.0, f64::INFINITY], [5.0, 5.0]);
        assert!((fitted[1] - 5.0).abs() < 1.0e-9, "{fitted:?}");
        assert!(fitted[0] < 40.0 && fitted[0] >= 5.0, "{fitted:?}");
        assert!(meets(angle, fitted).0 <= 30.0 + 1.0e-6, "{fitted:?}");
    }
}
