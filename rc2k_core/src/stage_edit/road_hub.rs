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
//! the corner: each band is a strip of quadrilaterals (triangles where the two lines have no
//! matching point) between two lines, matched by where along the leg or the corner each point is.
//! The road between the near mouths is a fan from the centre to the road's outline.
//!
//! The faces face up, share every point along their edges with the faces they meet (the legs' strips
//! at the mouths included), and none is longer than a face may be.

use super::EditError;
use super::image::Point;
use super::look::Look;
use super::road_junction::LEAST_ANGLE;
use super::road_line::{Band, Laid, LaidFace, V2, fixed_point};
use crate::math::portable;
use std::collections::HashMap;

/// The longest a face of the hub may be across, in metres (a face of the game's stages is as small
/// as the cell the car's face is found from).
const MOST_FACE_SPAN: f64 = 30.0;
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
const LEAST_GROUND: f64 = 5.0;
/// The angle from a straight one within which two legs are taken to be in line, in radians.
const STRAIGHT: f64 = 0.05;
/// How near two places on a line are to be the same, in metres.
const SAME: f64 = 1.0e-6;
/// How far apart the vertices of a kerb's arc are, at the most, in metres.
const ARC_STEP: f64 = 1.0;
/// The most a band may be across a sharp corner before it is cut in parts, in metres.
const BAND_SPAN: f64 = 20.0;
/// The most metres between two vertices of a ground line along a leg's stretch round a corner (the
/// stations the strips were cut at are finer, and would leave long thin faces where the lines end).
const SPREAD_STEP: f64 = 12.0;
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
    /// How far the leg runs from the centre to the end of its road, in metres.
    pub room: f64,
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
#[derive(Clone, Copy, Debug)]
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
    /// The hub of `legs` leaving `centre`. Refused, with the reason, where two legs are nearer in
    /// angle than a junction may have them.
    pub fn solve(
        centre: V2,
        legs: Vec<LegSpec>,
        what: &str,
        far_cap: f64,
        curves: Option<Vec<LegCurve>>,
    ) -> Result<Self, EditError> {
        let n = legs.len();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| angle_of(legs[a].dir()).total_cmp(&angle_of(legs[b].dir())));
        let least = LEAST_ANGLE.to_radians();
        let mut gaps = Vec::with_capacity(n);
        for k in 0..n {
            let (i, j) = (order[k], order[(k + 1) % n]);
            let mut angle = angle_of(legs[j].dir()) - angle_of(legs[i].dir());
            if angle <= 1.0e-9 {
                angle += std::f64::consts::TAU;
            }
            if angle < least || angle > std::f64::consts::TAU - least {
                return Err(EditError::new(format!(
                    "{what}: two roads leave a junction at {:.0} degrees to each other: a junction needs at least {LEAST_ANGLE:.0}",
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
                radius: if corner == Corner::Inside {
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
            };
            n
        ];
        for g in gaps.iter().filter(|g| g.corner == Corner::Inside) {
            let (i, j) = (g.from, g.to);
            let (si, sj) = (legs[i].ccw_side(), 1 - legs[j].ccw_side());
            let (ti, tj) = along(legs[i].half + g.radius, legs[j].half + g.radius, g.angle);
            zones[i].near = zones[i].near.max(ti);
            zones[j].near = zones[j].near.max(tj);
            zones[i].inside[si] = true;
            zones[j].inside[sj] = true;
        }
        for g in gaps.iter().filter(|g| g.corner == Corner::Inside) {
            let (i, j) = (g.from, g.to);
            let (si, sj) = (legs[i].ccw_side(), 1 - legs[j].ccw_side());
            let slope = portable::tan(g.angle / 2.0);
            // A sharp corner's ground is narrowed so that the legs need no more than `far_cap`.
            let mut offsets = [[0.0; LINES + 1]; 2];
            for (k, (leg, side)) in [(i, si), (j, sj)].into_iter().enumerate() {
                let l = &legs[leg];
                let verge = l.half + l.reach[side][0];
                let nominal = l.half + l.reach[side][LINES - 1];
                let cap =
                    (far_cap.min(legs[i].room).min(legs[j].room) * slope).max(verge + LEAST_GROUND);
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
            for l in 1..=LINES {
                let (oi, oj) = (offsets[0][l], offsets[1][l]);
                if g.radius > oi.max(oj) + SAME {
                    continue;
                }
                let (bi, bj) = (legs[i].half + oi, legs[j].half + oj);
                let (ai, aj) = match &curves {
                    Some(c) => {
                        let (a, b) = (c[i].offset(si, bi), c[j].offset(sj, bj));
                        let (ai, aj, _) = cross_lines(&a, &b).ok_or_else(|| {
                            EditError::new(format!(
                                "{what}: two roads bend so that the ground of the junction's corner does not meet: leave the junction's legs straighter or narrow the ground"
                            ))
                        })?;
                        (ai, aj)
                    }
                    None => along(bi, bj, g.angle),
                };
                zones[i].far = zones[i].far.max(ai);
                zones[j].far = zones[j].far.max(aj);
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
            }
        }
        Ok(Self {
            centre,
            legs,
            zones,
            gaps,
            curves,
        })
    }
}

/// The looks of the faces of a cut across a leg.
#[derive(Clone, Copy, Debug)]
pub(super) struct Looks {
    pub road: Look,
    pub verge: Look,
    pub ground: Look,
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

/// A vertex of a line round a gap, and where along it it is (to be matched with those of the line
/// next to it).
#[derive(Clone, Copy, Debug)]
struct Vert {
    key: (u8, f64),
    at: V2,
    up: f64,
}

fn same_key(a: (u8, f64), b: (u8, f64)) -> bool {
    a.0 == b.0 && (a.1 - b.1).abs() < SAME
}

fn before(a: (u8, f64), b: (u8, f64)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

struct Builder {
    points: Vec<Point>,
    index: HashMap<Point, u32>,
    faces: Vec<LaidFace>,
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
    fn face(&mut self, ring: &[Vert], look: Look, band: Band) -> Result<(), EditError> {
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
                self.face(&[v(0), v(1), v(2)], look, band)?;
                return self.face(&[v(0), v(2), v(3)], look, band);
            }
        }
        // The outline runs clockwise seen from above (x to the right, z up) for a face that faces up.
        if area(&kept) > 0.0 {
            kept.reverse();
            ids.reverse();
        }
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for v in &kept {
            for a in 0..2 {
                lo[a] = lo[a].min(v.at[a]);
                hi[a] = hi[a].max(v.at[a]);
            }
        }
        if hi[0] - lo[0] > MOST_FACE_SPAN || hi[1] - lo[1] > MOST_FACE_SPAN {
            return Err(EditError::new(format!(
                "a face of a junction at {:.0}, {:.0} would span more than {MOST_FACE_SPAN} m: make the junction's ground narrower",
                kept[0].at[0], kept[0].at[1]
            )));
        }
        let corners = if ids.len() == 3 {
            [ids[0], ids[1], ids[2], ids[2]]
        } else {
            // The outline of a quad runs through its corners 0, 1, 3, 2.
            [ids[0], ids[1], ids[3], ids[2]]
        };
        self.faces.push(LaidFace {
            corners,
            look,
            band,
        });
        Ok(())
    }
}

/// The stations of the legs' zones: the cross-sections the strips were laid with, by leg.
pub(super) struct LegStations {
    pub stations: Vec<Station>,
}

impl Hub {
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

    /// The stations' distances of a leg's side on the way down from `top` to `bottom`: those of the
    /// cuts, then points a station step apart below the near mouth.
    fn leg_stations(&self, cuts: &[LegStations], leg: usize, top: f64, bottom: f64) -> Vec<f64> {
        let near = self.near(leg);
        let mut out: Vec<f64> = cuts[leg]
            .stations
            .iter()
            .map(|st| st.s)
            .filter(|&s| s <= top + SAME && s >= bottom - SAME && s >= near - SAME)
            .collect();
        out.sort_by(|a, b| b.total_cmp(a));
        let mut s = near;
        loop {
            s -= STATION_STEP;
            if s <= bottom + SAME {
                break;
            }
            out.push(s);
        }
        out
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

    /// The line `l` round a gap: its vertices from the first leg's far end to the second's.
    fn chain(&self, cuts: &[LegStations], gap: &Gap, l: f64) -> Result<Vec<Vert>, EditError> {
        let (i, j) = (gap.from, gap.to);
        let (si, sj) = (self.legs[i].ccw_side(), 1 - self.legs[j].ccw_side());
        let (zi, zj) = (self.zones[i], self.zones[j]);
        let top = |z: Zone, side: usize| if z.inside[side] { z.far } else { z.near };
        let (top_i, top_j) = (top(zi, si), top(zj, sj));
        let ((hi, oi), (hj, oj)) = (
            self.measures(cuts, i, si, l)?,
            self.measures(cuts, j, sj, l)?,
        );
        let (di, dj) = (self.legs[i].dir(), self.legs[j].dir());
        let up_at = |leg: usize, side: usize| -> Result<f64, EditError> {
            Ok(Self::line_at(self.far_station(cuts, leg)?, side, l).up)
        };
        let mut out: Vec<Vert> = Vec::new();
        // The first leg's side from the far end down to `bottom`, and the second's, nearest the
        // corner first (its stations are put in order after).
        let leg_part = |out: &mut Vec<Vert>,
                        leg: usize,
                        side: usize,
                        top: f64,
                        bottom: f64,
                        first: bool,
                        closed: bool|
         -> Result<(), EditError> {
            let mut part: Vec<Vert> = Vec::new();
            for s in self.leg_stations(cuts, leg, top, bottom) {
                if closed || s > bottom + SAME {
                    let key = if first { (0, -s) } else { (2, s) };
                    part.push(self.leg_vertex(cuts, leg, side, l, s, key)?);
                }
            }
            if closed
                && part
                    .last()
                    .is_none_or(|v| (v.key.1.abs() - bottom).abs() > SAME)
            {
                let key = if first { (0, -bottom) } else { (2, bottom) };
                part.push(self.leg_vertex(cuts, leg, side, l, bottom, key)?);
            }
            if !first {
                part.reverse();
            }
            out.extend(part);
            Ok(())
        };
        // The ground's lines go from the leg's top to where they meet the other leg's in as few
        // vertices as keep the faces small, not at every station.
        let spread = |out: &mut Vec<Vert>,
                      leg: usize,
                      side: usize,
                      top: f64,
                      bottom: f64,
                      first: bool|
         -> Result<(), EditError> {
            let n = (((top - bottom) / SPREAD_STEP).ceil() as usize).max(1);
            let mut part: Vec<Vert> = Vec::with_capacity(n);
            for k in 0..n {
                let s = top - (top - bottom) * k as f64 / n as f64;
                let key = if first { (0, -s) } else { (2, s) };
                part.push(self.leg_vertex(cuts, leg, side, l, s, key)?);
            }
            if !first {
                part.reverse();
            }
            out.extend(part);
            Ok(())
        };
        match gap.corner {
            Corner::Straight => {
                out.push(self.leg_vertex(cuts, i, si, l, zi.near, (0, -zi.near))?);
                out.push(self.leg_vertex(cuts, j, sj, l, zj.near, (2, zj.near))?);
            }
            Corner::Inside if gap.radius > oi.max(oj) + SAME => {
                let (r, angle) = (gap.radius, gap.angle);
                let (ti, tj) = along(hi + r, hj + r, angle);
                let c = at(self.centre, ccw(di), hi + r, di, ti);
                leg_part(&mut out, i, si, top_i, ti, true, true)?;
                // The arc: a clockwise turn about the centre from the foot of the first leg's edge.
                let sweep = std::f64::consts::PI - angle;
                let steps = ((sweep * r / ARC_STEP).ceil() as usize).clamp(2, 48);
                let steps = steps + steps % 2;
                let u0 = [di[1], -di[0]];
                let (up_i, up_j) = (up_at(i, si)?, up_at(j, sj)?);
                for k in 1..steps {
                    let w = k as f64 / steps as f64;
                    let (cs, sn) = (portable::cos(-w * sweep), portable::sin(-w * sweep));
                    let u = [u0[0] * cs - u0[1] * sn, u0[0] * sn + u0[1] * cs];
                    let o = oi + w * (oj - oi);
                    out.push(Vert {
                        key: (1, w),
                        at: [c[0] + u[0] * (r - o), c[1] + u[1] * (r - o)],
                        up: up_i + w * (up_j - up_i),
                    });
                }
                leg_part(&mut out, j, sj, top_j, tj, false, true)?;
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
                let ground = l
                    >= if gap.corner == Corner::Outer {
                        1.0
                    } else {
                        2.0
                    };
                if ground {
                    spread(&mut out, i, si, top_i, ai, true)?;
                } else {
                    leg_part(&mut out, i, si, top_i, ai, true, false)?;
                }
                out.push(Vert {
                    key: (1, 0.5),
                    at: m,
                    up: (up_at(i, si)? + up_at(j, sj)?) / 2.0,
                });
                if ground {
                    spread(&mut out, j, sj, top_j, aj, false)?;
                } else {
                    leg_part(&mut out, j, sj, top_j, aj, false, false)?;
                }
            }
        }
        let _ = dj;
        Ok(out)
    }

    /// The hub laid, from the cuts the legs' strips were laid with.
    pub fn build(&self, cuts: &[LegStations]) -> Result<Laid, EditError> {
        let mut b = Builder {
            points: Vec::new(),
            index: HashMap::new(),
            faces: Vec::new(),
        };
        let first = self.far_station(cuts, 0)?;
        let looks = first.looks;
        // The bands round the gaps, between each two lines.
        let mut road_ring: Vec<Vert> = Vec::new();
        for gap in &self.gaps {
            let (i, si) = (gap.from, self.legs[gap.from].ccw_side());
            let station = self.far_station(cuts, i)?;
            let count = station.lines[si].len().max({
                let j = gap.to;
                self.far_station(cuts, j)?.lines[1 - self.legs[j].ccw_side()].len()
            });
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
            let chains: Vec<Vec<Vert>> = positions
                .iter()
                .map(|&l| self.chain(cuts, gap, l))
                .collect::<Result<_, _>>()?;
            for (m, w) in positions.windows(2).enumerate() {
                let (band, look) = match Self::line_at(station, si, w[0]).band {
                    Band::Road | Band::Verge | Band::Sidewalk | Band::Kerb => {
                        (Band::Verge, looks.verge)
                    }
                    other => (other, looks.ground),
                };
                strip(&mut b, &chains[m], &chains[m + 1], look, band)?;
            }
            // The road's outline: the first line from the near mouth of the first leg to that of the
            // second.
            for v in &chains[0] {
                let near_of = |leg: usize| self.near(leg);
                let keep = match v.key.0 {
                    0 => -v.key.1 <= near_of(gap.from) + SAME,
                    2 => v.key.1 <= near_of(gap.to) + SAME,
                    _ => true,
                };
                if keep {
                    road_ring.push(*v);
                }
            }
        }
        // The road: the polygon of its outline, in triangles of the best shape (a fan from the
        // centre would be long thin triangles to the kerb arcs' close points).
        road_ring
            .dedup_by(|a, b| (a.at[0] - b.at[0]).abs() < SAME && (a.at[1] - b.at[1]).abs() < SAME);
        if road_ring.len() > 1 {
            let (first, last) = (road_ring[0], road_ring[road_ring.len() - 1]);
            if (first.at[0] - last.at[0]).abs() < SAME && (first.at[1] - last.at[1]).abs() < SAME {
                road_ring.pop();
            }
        }
        for [a, c, d] in triangulate(&road_ring) {
            b.face(
                &[road_ring[a], road_ring[c], road_ring[d]],
                looks.road,
                Band::Road,
            )?;
        }
        Ok(Laid {
            points: b.points,
            faces: b.faces,
            road_face: Vec::new(),
            along: Vec::new(),
            water_points: Vec::new(),
            water_faces: Vec::new(),
            stations: Vec::new(),
        })
    }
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

/// The faces between two lines of vertices, matched by their keys.
fn strip(
    b: &mut Builder,
    inner: &[Vert],
    outer: &[Vert],
    look: Look,
    band: Band,
) -> Result<(), EditError> {
    if inner.is_empty() || outer.is_empty() {
        return Ok(());
    }
    let (mut i, mut j) = (0, 0);
    while i + 1 < inner.len() || j + 1 < outer.len() {
        let next_i = inner.get(i + 1).map(|v| v.key);
        let next_o = outer.get(j + 1).map(|v| v.key);
        match (next_i, next_o) {
            (Some(x), Some(y)) if same_key(x, y) => {
                b.face(
                    &[inner[i], inner[i + 1], outer[j + 1], outer[j]],
                    look,
                    band,
                )?;
                i += 1;
                j += 1;
            }
            (Some(x), Some(y)) if before(x, y) => {
                b.face(&[inner[i], inner[i + 1], outer[j]], look, band)?;
                i += 1;
            }
            (Some(_), None) => {
                b.face(&[inner[i], inner[i + 1], outer[j]], look, band)?;
                i += 1;
            }
            _ => {
                b.face(&[inner[i], outer[j + 1], outer[j]], look, band)?;
                j += 1;
            }
        }
    }
    Ok(())
}
