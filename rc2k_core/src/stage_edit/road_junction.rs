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
//!   the kerbs of both come down to nothing over the junction (`Plan`);
//! - the faces of the two strips are then put together by claim: road over verge (and sidewalk) over
//!   ground, and the host over the arm where both are of one kind; a face is cut to what no
//!   claim of another road covers, so no place has two faces of different roads over it
//!   (`resolve`).
//!
//! A junction is laid where the host is level and near the stage's flat height, at an angle of at
//! least `LEAST_ANGLE` degrees; anything else is refused with the reason. Everything is worked out
//! with the four basic operations and square roots, so the same roads make the same bytes everywhere.

use super::EditError;
use super::image::{Point, UNIT};
use super::lines_cut::{PICTURE_CORNER, picture_place};
use super::look::Look;
use super::new_stage::HEIGHT;
use super::road_line::{
    Band, Laid, LaidFace, Mitre, Prep, Profile, V2, dist, fixed_point, side_of, sub,
};
use crate::math::portable;
use std::collections::{HashMap, HashSet};

/// The smallest angle, in degrees, two roads may meet at.
pub const LEAST_ANGLE: f64 = 40.0;
/// How far a road that ends on another is taken on to find where its centre meets the other's, in
/// metres.
const REACH: f64 = 40.0;
/// How far apart the roads' centre lines are sampled, in metres.
const SAMPLE: f64 = 1.0;
/// The most a host may climb or fall over a junction, in metres, and the most it may be from the
/// stage's flat height there.
const LEVEL: f64 = 0.10;
const LEAST_FLAT: f64 = 0.5;
/// How far over its end a road must be to be an end at another road, beyond the other road's
/// width, in metres.
const END_MARGIN: f64 = 1.0;
/// The longest stretch a junction may take of a road, in metres.
const MOST_ZONE: f64 = 45.0;
/// The metres over which a kerb comes down before a junction.
const FADE: f64 = 8.0;
/// The most a cross-section's cut across may be from another before they are one, in metres.
const SAME_CUT: f64 = 0.25;
/// A part of a face smaller than this, in square metres, is dropped.
const LEAST_AREA: f64 = 1.0e-4;
/// A corner of a cut face within this of a point of the roads, in metres, is that point.
const SNAP: f64 = 0.06;
/// The heights within which a snapped corner takes the point, in metres.
const SNAP_HEIGHT: f64 = 0.25;
/// The metres of an edge within which a road's own faces are not told apart from a claim's.
const SQUARE: f64 = 16.0;
/// A point is on an edge when it is this near its line, in metres.
const ON_EDGE: f64 = 0.002;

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

/// A rounded corner at a junction's mouth: the road surface between a side road's edge, the host's
/// edge and the kerb's arc, as triangles, and the height and look it is laid with.
#[derive(Clone, Debug)]
pub(super) struct Patch {
    pub triangles: Vec<[V2; 3]>,
    /// The verge round the kerb's arc, as quads (the arc's points, then the same angles at the
    /// verge's width in from it).
    pub verge: Vec<[V2; 4]>,
    pub level: f64,
    pub look: Look,
    pub verge_look: Look,
    /// The roads the patch is at: the verges of both are cut by it.
    pub roads: [usize; 2],
}

impl Patch {
    /// The patch as a road of its own, to be put together with the others.
    pub fn laid(&self) -> Laid {
        let mut points: Vec<Point> = Vec::new();
        let mut faces: Vec<LaidFace> = Vec::new();
        // The faces face up as the road's own do: their outline runs clockwise seen from above
        // (x to the right, z up).
        let clockwise = |ring: &[V2]| {
            let n = ring.len();
            (0..n)
                .map(|k| ring[k][0] * ring[(k + 1) % n][1] - ring[(k + 1) % n][0] * ring[k][1])
                .sum::<f64>()
                <= 0.0
        };
        for t in &self.triangles {
            let t = if clockwise(t) { *t } else { [t[0], t[2], t[1]] };
            let first = points.len() as u32;
            for v in &t {
                points.push(fixed_point(*v, self.level - f64::from(HEIGHT)));
            }
            faces.push(LaidFace {
                corners: [first, first + 1, first + 2, first + 2],
                look: self.look,
                band: Band::Road,
            });
        }
        for q in &self.verge {
            // The outline of a quad runs through its corners 0, 1, 3, 2.
            let q = if clockwise(&[q[0], q[1], q[3], q[2]]) {
                *q
            } else {
                [q[1], q[0], q[3], q[2]]
            };
            let first = points.len() as u32;
            for v in &q {
                points.push(fixed_point(*v, self.level - f64::from(HEIGHT)));
            }
            faces.push(LaidFace {
                corners: [first, first + 1, first + 2, first + 3],
                look: self.verge_look,
                band: Band::Verge,
            });
        }
        Laid {
            points,
            faces,
            road_face: Vec::new(),
            along: Vec::new(),
            water_points: Vec::new(),
            water_faces: Vec::new(),
        }
    }
}

/// What the roads' junctions make: the plan of each road, and which road is the host of which
/// (`hosts[h][a]`: road `h` continues where road `a` ends or crosses it).
#[derive(Clone, Debug)]
pub(super) struct Junctions {
    pub plans: Vec<Plan>,
    pub hosts: Vec<Vec<bool>>,
    /// The rounded corners at the mouths of the side roads whose end has a kerb radius.
    pub patches: Vec<Patch>,
}

impl Junctions {
    pub fn none(roads: usize) -> Self {
        Self {
            plans: vec![Plan::default(); roads],
            hosts: vec![vec![false; roads]; roads],
            patches: Vec::new(),
        }
    }
}

/// The metres a ford keeps clear of a junction's zone.
const FORD_CLEAR: f64 = 2.0;

/// Two roads' centre lines meeting.
#[derive(Clone, Copy, Debug)]
struct Meeting {
    host: usize,
    arm: usize,
    way_host: f64,
    way_arm: f64,
    /// The stretch of each road the junction takes, in metres either side of its way.
    zone: f64,
}

/// How far past its end a segment still touches another, as a share of its length.
const TOUCH: f64 = 1.0e-9;
/// The metres two bounding boxes may be apart and still be tried for a meeting.
const NEAR: f64 = 1.0e-6;

/// A road's centre sampled: the way along and the place, from `from` to `to`.
fn sample(prep: &Prep, from: f64, to: f64) -> Vec<(f64, V2)> {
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
fn polylines_meet(a: &[(f64, V2)], b: &[(f64, V2)]) -> Vec<(f64, f64, V2)> {
    let mut out = Vec::new();
    let (lo_b, hi_b) = bounds(b);
    for wa in a.windows(2) {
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
    out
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
fn claim(prep: &Prep, s: f64) -> f64 {
    let c = prep.sections.at(s, s);
    let walk = c
        .sides
        .iter()
        .filter(|side| side.present)
        .map(|side| side.width)
        .fold(0.0, f64::max);
    c.half + walk + c.verge_width
}

/// The way along road `prep` nearest the place `p`, from a sampling of it, and how far it is.
fn nearest(line: &[(f64, V2)], p: V2) -> (f64, f64) {
    let mut best = (0.0, f64::INFINITY);
    for w in line.windows(2) {
        let (a, b) = (w[0].1, w[1].1);
        let d = sub(b, a);
        let len2 = d[0] * d[0] + d[1] * d[1];
        let t = if len2 == 0.0 {
            0.0
        } else {
            (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
        };
        let q = [a[0] + d[0] * t, a[1] + d[1] * t];
        let dd = dist(p, q);
        if dd < best.1 {
            best = (w[0].0 + (w[1].0 - w[0].0) * t, dd);
        }
    }
    best
}

/// A road meets a square corner of the host when its centre is this near the corner, in metres.
const CORNER_AT: f64 = 2.0;

/// A side road leaving a square corner of the host: the three legs (the host's two and the side
/// road's) must leave a wedge of at least `LEAST_ANGLE` degrees between each two next to each other.
/// Returns the sine of the angle that sets how far the junction reaches along the roads: the
/// smallest of the side road's line angles to the host's legs (a leg it is in line with makes no
/// mouth and is left out).
fn corner_sine(arm: &Prep, way_arm: f64, mitre: &Mitre, host: &Prep) -> Result<f64, EditError> {
    let t = arm.centre.tangent(way_arm.clamp(0.0, arm.length));
    let out = if way_arm < arm.length / 2.0 {
        t
    } else {
        [-t[0], -t[1]]
    };
    let legs = [[-mitre.tin[0], -mitre.tin[1]], mitre.tout, out];
    let mut angles: Vec<f64> = legs.iter().map(|d| portable::atan2(d[1], d[0])).collect();
    angles.sort_by(f64::total_cmp);
    let turn = std::f64::consts::TAU;
    let wedges = [
        angles[1] - angles[0],
        angles[2] - angles[1],
        turn - (angles[2] - angles[0]),
    ];
    let narrowest = wedges
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        .to_degrees();
    if narrowest < LEAST_ANGLE {
        return Err(EditError::new(format!(
            "{} leaves {} at a square corner {:.0} m along it leaving a wedge of {narrowest:.0} degrees between two roads: a junction needs at least {LEAST_ANGLE:.0}",
            arm.label, host.label, mitre.way
        )));
    }
    // The corner's inside is rounded by its kerb: a road leaving into it would run into the kerb.
    let angle = |a: V2, b: V2| {
        portable::atan2((a[0] * b[1] - a[1] * b[0]).abs(), a[0] * b[0] + a[1] * b[1])
    };
    if mitre.kerb > 0.0
        && (angle(legs[0], out) + angle(out, legs[1]) - angle(legs[0], legs[1])).abs() < 1.0e-9
    {
        return Err(EditError::new(format!(
            "{} leaves {} into the inside of its square corner {:.0} m along it, which has a kerb radius of {:.1} m: give that corner point a kerb radius of 0, or start the side road on the other side",
            arm.label, host.label, mitre.way, mitre.kerb
        )));
    }
    let sines = [legs[0], legs[1]].map(|d| (out[0] * d[1] - out[1] * d[0]).abs());
    Ok(sines
        .into_iter()
        .filter(|&v| v > COLLINEAR)
        .fold(1.0, f64::min))
}

/// The sine under which a leg is taken to be in line with a road.
const COLLINEAR: f64 = 0.17;

/// The meetings of the roads' centre lines, with which road is the host of which.
fn meetings(
    preps: &[Prep],
    main: usize,
    ranges: &[(f64, f64, f64)],
) -> Result<Vec<Meeting>, EditError> {
    let n = preps.len();
    // The roads sampled, a secondary road a little beyond its ends (so that a road that ends on
    // another has its centre line meet it).
    let samples: Vec<Vec<(f64, V2)>> = (0..n)
        .map(|k| {
            let (from, to, _) = ranges[k];
            if k == main {
                sample(&preps[k], from, to)
            } else {
                sample(&preps[k], from - REACH, to + REACH)
            }
        })
        .collect();
    let mut found: Vec<Meeting> = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            let mut hits = polylines_meet(&samples[i], &samples[j]);
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut last: Option<(f64, f64)> = None;
            for (wi, wj, at) in hits {
                let (ti, tj) = (preps[i].centre.tangent(wi), preps[j].centre.tangent(wj));
                let sine = (ti[0] * tj[1] - ti[1] * tj[0]).abs();
                let outside = |k: usize, w: f64| k != main && (w < 0.0 || w > preps[k].length);
                let (ci, cj) = (
                    claim(&preps[i], wi.clamp(0.0, preps[i].length)),
                    claim(&preps[j], wj.clamp(0.0, preps[j].length)),
                );
                // A road taken beyond its end meets the other only if its end is on the other.
                let end_on = |k: usize, w: f64, other_claim: f64| -> bool {
                    let end = if w < 0.0 { 0.0 } else { preps[k].length };
                    dist(preps[k].centre.at(end), at) * sine <= other_claim
                };
                if (outside(i, wi) && !end_on(i, wi, cj)) || (outside(j, wj) && !end_on(j, wj, ci))
                {
                    continue;
                }
                let ends_here = |k: usize, w: f64, other_claim: f64| -> bool {
                    outside(k, w)
                        || w.min(preps[k].length - w) <= other_claim / sine.max(0.1) + END_MARGIN
                };
                let (host, arm) = if i == main || j == main {
                    if i == main { (i, j) } else { (j, i) }
                } else {
                    match (ends_here(i, wi, cj), ends_here(j, wj, ci)) {
                        (true, true) => {
                            return Err(EditError::new(format!(
                                "{} and {} both end where they meet, {:.0} m from the first's start: one of them must go on past the other",
                                preps[i].label,
                                preps[j].label,
                                wi.clamp(0.0, preps[i].length)
                            )));
                        }
                        (true, false) => (j, i),
                        _ => (i, j),
                    }
                };
                let (way_host, way_arm) = if host == i { (wi, wj) } else { (wj, wi) };
                let corner = preps[host]
                    .centre
                    .mitres
                    .iter()
                    .find(|m| (way_host - m.way).abs() <= CORNER_AT);
                let sine = match corner {
                    Some(mitre) => corner_sine(&preps[arm], way_arm, mitre, &preps[host])?,
                    None => {
                        let cosine = (ti[0] * tj[0] + ti[1] * tj[1]).abs();
                        let degrees = portable::atan2(sine, cosine).to_degrees();
                        if degrees < LEAST_ANGLE {
                            return Err(EditError::new(format!(
                                "{} meets {} at {:.0} degrees, {:.0} m along it: a junction needs at least {LEAST_ANGLE:.0}",
                                preps[arm].label,
                                preps[host].label,
                                (if host == i { wj } else { wi }).clamp(0.0, preps[arm].length),
                                degrees
                            )));
                        }
                        sine
                    }
                };
                let zone = (claim(&preps[host], way_host.clamp(0.0, preps[host].length))
                    + claim(&preps[arm], way_arm.clamp(0.0, preps[arm].length)))
                    / sine;
                if zone > MOST_ZONE {
                    return Err(EditError::new(format!(
                        "{} meets {} {:.0} m along it so slantwise that the junction would take {zone:.0} m of road: the most is {MOST_ZONE:.0} m (meet at a wider angle or narrow the roads)",
                        preps[arm].label,
                        preps[host].label,
                        way_arm.clamp(0.0, preps[arm].length),
                    )));
                }
                // The same meeting found again along the way (a road that bends back).
                if last.is_some_and(|(a, b)| (wi - a).abs() < zone && (wj - b).abs() < zone) {
                    continue;
                }
                last = Some((wi, wj));
                found.push(Meeting {
                    host,
                    arm,
                    way_host,
                    way_arm,
                    zone,
                });
            }
        }
    }
    Ok(found)
}

/// The roads' junctions: the plan of each road (its extra cuts and fades), the heights the arms are
/// made level at (`preps` have them in their profiles afterwards) and which road hosts which. `ranges`
/// are the ways each road is laid between and the metres between two cuts across it.
pub(super) fn plan(
    preps: &mut [Prep],
    main: usize,
    ranges: &mut [(f64, f64, f64)],
) -> Result<Junctions, EditError> {
    let n = preps.len();
    let found = meetings(preps, main, ranges)?;
    // A ford is not laid where roads meet: its dip and its water would run into the junction.
    for m in &found {
        for (road, other, way) in [(m.host, m.arm, m.way_host), (m.arm, m.host, m.way_arm)] {
            for ford in &preps[road].fords {
                let (first, last) = ford.dip.span();
                if way + m.zone > first - FORD_CLEAR && way - m.zone < last + FORD_CLEAR {
                    return Err(EditError::new(format!(
                        "{} has a ford {:.0} m to {:.0} m along it where {} meets it {:.0} m along it: a ford is not laid on a junction, move the ford (it needs {FORD_CLEAR:.0} m clear of the junction's {:.0} m each side) or the road",
                        preps[road].label,
                        first.max(0.0),
                        last,
                        preps[other].label,
                        way.clamp(0.0, preps[road].length),
                        m.zone
                    )));
                }
            }
        }
    }
    // A road that ends on another is laid on to the other's middle.
    for m in &found {
        let length = preps[m.arm].length;
        let range = &mut ranges[m.arm];
        if m.way_arm > length - m.zone {
            range.1 = range.1.max(m.way_arm);
        }
        if m.way_arm < m.zone {
            range.0 = range.0.min(m.way_arm);
        }
    }
    let ranges: &[(f64, f64, f64)] = ranges;
    let mut out = Junctions::none(n);
    for m in &found {
        if out.hosts[m.arm][m.host] {
            return Err(EditError::new(format!(
                "{} and {} each go on past the other where they meet: one of them must end there",
                preps[m.host].label, preps[m.arm].label
            )));
        }
        out.hosts[m.host][m.arm] = true;
    }
    // The hosts first: a road's heights where it ends on a host are the host's.
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut placed = vec![false; n];
    while order.len() < n {
        let next =
            (0..n).find(|&k| !placed[k] && (0..n).all(|h| !out.hosts[h][k] || placed[h] || h == k));
        let Some(k) = next else {
            return Err(EditError::new(
                "the roads end on one another in a ring: one of them must end on the main road or on a road that does",
            ));
        };
        placed[k] = true;
        order.push(k);
    }
    // A road's runs along another road that are not junctions are refused.
    check_apart(preps, &found, ranges)?;
    let sampled: Vec<Vec<(f64, V2)>> = preps
        .iter()
        .enumerate()
        .map(|(k, prep)| sample(prep, ranges[k].0, ranges[k].1))
        .collect();
    let base = f64::from(HEIGHT);
    for &arm in &order {
        let mut zones: Vec<(f64, f64, f64)> = Vec::new();
        for m in found.iter().filter(|m| m.arm == arm) {
            let host = &preps[m.host];
            let height = host.profile.at(m.way_host);
            for d in [-m.zone, m.zone] {
                let h = host.profile.at(m.way_host + d);
                if (h - height).abs() > LEVEL {
                    return Err(EditError::new(format!(
                        "{} is not level where {} meets it {:.0} m along it ({:.2} m higher or lower within {:.0} m): fix its heights level there",
                        host.label,
                        preps[arm].label,
                        m.way_host.clamp(0.0, host.length),
                        (h - height).abs(),
                        m.zone
                    )));
                }
            }
            if (height - base).abs() > LEAST_FLAT {
                return Err(EditError::new(format!(
                    "{} is {:.1} m {} the stage's flat ground where {} meets it {:.0} m along it: a junction is laid where the road is within {LEAST_FLAT} m of it",
                    host.label,
                    (height - base).abs(),
                    if height > base { "above" } else { "below" },
                    preps[arm].label,
                    m.way_host.clamp(0.0, host.length)
                )));
            }
            zones.push((m.way_arm, m.zone, height));
        }
        if zones.is_empty() {
            continue;
        }
        zones.sort_by(|a, b| a.0.total_cmp(&b.0));
        for w in zones.windows(2) {
            if w[1].0 - w[1].1 < w[0].0 + w[0].1 {
                return Err(EditError::new(format!(
                    "{}: two junctions are {:.0} m apart along it, they need {:.0} m",
                    preps[arm].label,
                    w[1].0 - w[0].0,
                    w[0].1 + w[1].1
                )));
            }
        }
        preps[arm].profile =
            level_at(&preps[arm], &zones, base)?.with_dips(preps[arm].profile.dips.clone());
    }
    // The cuts and the fades.
    for m in &found {
        let (host, arm) = (&preps[m.host], &preps[m.arm]);
        let host_cuts = edge_meetings(host, arm, m, &sampled[m.arm], &sampled[m.host], true);
        let arm_cuts = edge_meetings(arm, host, m, &sampled[m.host], &sampled[m.arm], false);
        out.plans[m.host].cuts.extend(host_cuts);
        out.plans[m.arm].cuts.extend(arm_cuts);
        out.plans[m.host].mouths.push((m.way_host, m.zone));
        out.plans[m.arm].mouths.push((m.way_arm, m.zone));
        for (k, prep, middle, sides) in [
            (
                m.host,
                host,
                m.way_host,
                arm_sides(host, m, &sampled[m.arm]),
            ),
            (m.arm, arm, m.way_arm, [true, true]),
        ] {
            if prep.sections.has_sidewalks() {
                out.plans[k].fades.push(Fade {
                    middle,
                    half: m.zone,
                    ramp: FADE,
                    sides,
                });
            }
        }
    }
    // The lines across an arm at its cuts meet its hosts' edges: the hosts are cut there too (an
    // arm first, then the road it ends on, since a road's cuts follow the cuts it is asked for).
    for &arm in order.iter().rev() {
        if !found.iter().any(|m| m.arm == arm) {
            continue;
        }
        let (from, to, step) = ranges[arm];
        let arm_cuts = super::road_line::cuts(&preps[arm], &out.plans[arm], from, to, step)?;
        for m in found.iter().filter(|m| m.arm == arm) {
            let more = cut_meetings(&preps[arm], &preps[m.host], m, &arm_cuts, &sampled[m.host]);
            out.plans[m.host].cuts.extend(more);
        }
    }
    for m in &found {
        let arm = &preps[m.arm];
        let end = usize::from(m.way_arm >= arm.length / 2.0);
        let Some(radius) = arm.mouth[end] else {
            continue;
        };
        let host = &preps[m.host];
        let way = m.way_arm.clamp(0.0, arm.length);
        let (triangles, verge) = mouth_faces(host, arm, m, radius)?;
        out.patches.push(Patch {
            triangles,
            verge,
            level: host.profile.at(m.way_host.clamp(0.0, host.length)),
            look: arm.sections.at(way, way).road,
            verge_look: arm.sections.at(way, way).verge,
            roads: [m.host, m.arm],
        });
    }
    for p in &mut out.plans {
        p.cuts.sort_by(f64::total_cmp);
        p.cuts.dedup_by(|a, b| (*a - *b).abs() < SAME_CUT);
    }
    Ok(out)
}

/// The metres between two points of a mouth's kerb arc.
const ARC_STEP: f64 = 1.0;
/// How far from the arm's end its edge is looked for on the host's edges, in metres.
const MOUTH_REACH: f64 = 20.0;
/// A point is on a road's edge when it is within this, in metres.
const ON_ROAD_EDGE: f64 = 0.02;
/// How far along the host's edge from a corner it must run, in metres, to be one.
const EDGE_PROBE: f64 = 0.2;

/// The place of the host's edge at the way `s`, `lateral` (-1 or 1) its side: round a square corner
/// the edge meets at the mitre.
fn host_edge_at(host: &Prep, s: f64, lateral: f64) -> V2 {
    let at = s.clamp(0.0, host.length);
    let half = host.sections.at(at, at).half;
    let p = host.centre.at(s);
    let (a, reach) = match host
        .centre
        .mitres
        .iter()
        .find(|m| (s - m.way).abs() < 1.0e-9)
    {
        Some(m) => (side_of(m.bisector()), half / portable::cos(m.turn / 2.0)),
        None => (side_of(host.centre.tangent(s)), half),
    };
    [p[0] + a[0] * lateral * reach, p[1] + a[1] * lateral * reach]
}

/// The triangles of a mouth's road and the quads of its verge.
type MouthFaces = (Vec<[V2; 3]>, Vec<[V2; 4]>);

/// The rounded corners at the mouth of the arm where it leaves the host: for each side of the arm,
/// the road surface between the arm's edge, the host's edge and the arc of radius `radius` that is
/// tangent to both, as triangles fanning from where the two edges meet.
fn mouth_faces(host: &Prep, arm: &Prep, m: &Meeting, radius: f64) -> Result<MouthFaces, EditError> {
    let at_arm = m.way_arm.clamp(0.0, arm.length);
    let tangent = arm.centre.tangent(at_arm);
    let out = if m.way_arm < arm.length / 2.0 {
        tangent
    } else {
        [-tangent[0], -tangent[1]]
    };
    let across = side_of(out);
    let start = arm.centre.at(at_arm);
    let half_arm = claim_road(arm, at_arm);
    // The host's edges, both sides, as polylines along it.
    let from = (m.way_host - MOUTH_REACH - m.zone).max(0.0);
    let to = (m.way_host + MOUTH_REACH + m.zone).min(host.length);
    let ways: Vec<f64> = sample(host, from, to).into_iter().map(|(w, _)| w).collect();
    let edges: Vec<Vec<(f64, V2)>> = [1.0, -1.0]
        .iter()
        .map(|&lateral| {
            ways.iter()
                .map(|&w| (w, host_edge_at(host, w, lateral)))
                .collect()
        })
        .collect();
    let on_edge = |p: V2| {
        edges.iter().any(|edge| {
            edge.windows(2).any(|w| {
                let d = sub(w[1].1, w[0].1);
                let len2 = d[0] * d[0] + d[1] * d[1];
                let t = if len2 == 0.0 {
                    0.0
                } else {
                    (((p[0] - w[0].1[0]) * d[0] + (p[1] - w[0].1[1]) * d[1]) / len2).clamp(0.0, 1.0)
                };
                dist(p, [w[0].1[0] + d[0] * t, w[0].1[1] + d[1] * t]) < ON_ROAD_EDGE
            })
        })
    };
    let mut out_triangles: Vec<[V2; 3]> = Vec::new();
    let mut verge_quads: Vec<[V2; 4]> = Vec::new();
    let verge = host
        .sections
        .at(
            m.way_host.clamp(0.0, host.length),
            m.way_host.clamp(0.0, host.length),
        )
        .verge_width
        .min(arm.sections.at(at_arm, at_arm).verge_width);
    for side in [1.0f64, -1.0] {
        let base = [
            start[0] + across[0] * side * half_arm,
            start[1] + across[1] * side * half_arm,
        ];
        let ray = [
            (
                0.0,
                [
                    base[0] - out[0] * MOUTH_REACH,
                    base[1] - out[1] * MOUTH_REACH,
                ],
            ),
            (
                1.0,
                [
                    base[0] + out[0] * MOUTH_REACH,
                    base[1] + out[1] * MOUTH_REACH,
                ],
            ),
        ];
        // Where the arm's edge meets the host's edges: the one farthest out along the arm.
        let mut best: Option<(f64, V2, V2)> = None;
        for edge in &edges {
            for w in edge.windows(2) {
                if let Some((t, u)) = segments_meet(ray[0].1, ray[1].1, w[0].1, w[1].1) {
                    let along = t * 2.0 * MOUTH_REACH;
                    if best.is_none_or(|(b, _, _)| along > b) {
                        let d = sub(w[1].1, w[0].1);
                        let at = [w[0].1[0] + d[0] * u, w[0].1[1] + d[1] * u];
                        best = Some((along, at, unit_of(d)));
                    }
                }
            }
        }
        let Some((_, x, along_host)) = best else {
            continue;
        };
        // The host's edge runs from there toward the side of the arm this corner is on.
        let toward = if along_host[0] * across[0] * side + along_host[1] * across[1] * side >= 0.0 {
            along_host
        } else {
            [-along_host[0], -along_host[1]]
        };
        // No corner where the host's edge does not run on that side of the arm (its end or a bend).
        if !on_edge([x[0] + toward[0] * EDGE_PROBE, x[1] + toward[1] * EDGE_PROBE]) {
            continue;
        }
        let sine = (out[0] * toward[1] - out[1] * toward[0]).abs();
        let cosine = out[0] * toward[0] + out[1] * toward[1];
        let wedge = portable::atan2(sine, cosine);
        if !(0.05..=std::f64::consts::PI - 0.05).contains(&wedge) {
            continue;
        }
        let reach = radius / portable::tan(wedge / 2.0);
        let (on_arm, on_host) = (
            [x[0] + out[0] * reach, x[1] + out[1] * reach],
            [x[0] + toward[0] * reach, x[1] + toward[1] * reach],
        );
        if !on_edge(on_host) {
            return Err(EditError::new(format!(
                "{} leaves {} {:.0} m along it with a kerb radius of {radius:.1} m: the radius is too big for the edge of the road where the arc would touch it (the host's edge is not straight that far): make it smaller",
                arm.label,
                host.label,
                m.way_host.clamp(0.0, host.length)
            )));
        }
        let bisector = unit_of([out[0] + toward[0], out[1] + toward[1]]);
        let centre_at = radius / portable::sin(wedge / 2.0);
        let centre = [
            x[0] + bisector[0] * centre_at,
            x[1] + bisector[1] * centre_at,
        ];
        let first = portable::atan2(on_host[1] - centre[1], on_host[0] - centre[0]);
        let last = portable::atan2(on_arm[1] - centre[1], on_arm[0] - centre[0]);
        let mut sweep = last - first;
        while sweep > std::f64::consts::PI {
            sweep -= std::f64::consts::TAU;
        }
        while sweep < -std::f64::consts::PI {
            sweep += std::f64::consts::TAU;
        }
        let steps = ((radius * sweep.abs() / ARC_STEP).ceil() as usize).max(2);
        let arc: Vec<V2> = (0..=steps)
            .map(|k| {
                if k == 0 {
                    on_host
                } else if k == steps {
                    on_arm
                } else {
                    let angle = first + sweep * k as f64 / steps as f64;
                    [
                        centre[0] + radius * portable::cos(angle),
                        centre[1] + radius * portable::sin(angle),
                    ]
                }
            })
            .collect();
        for pair in arc.windows(2) {
            out_triangles.push([x, pair[0], pair[1]]);
            // The verge wraps the arc at its full width where the arc is wider than the verge.
            if radius > verge {
                let in_from = |p: V2| {
                    let k = (radius - verge) / radius;
                    [
                        centre[0] + (p[0] - centre[0]) * k,
                        centre[1] + (p[1] - centre[1]) * k,
                    ]
                };
                verge_quads.push([pair[0], pair[1], in_from(pair[0]), in_from(pair[1])]);
            }
        }
    }
    Ok((out_triangles, verge_quads))
}

fn unit_of(v: V2) -> V2 {
    let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if n == 0.0 {
        [1.0, 0.0]
    } else {
        [v[0] / n, v[1] / n]
    }
}

/// The sides of the host (positive offsets first) the arm lies on near the meeting.
fn arm_sides(host: &Prep, m: &Meeting, arm_line: &[(f64, V2)]) -> [bool; 2] {
    let mut sides = [false; 2];
    let from = m.way_arm - m.zone;
    let to = m.way_arm + m.zone;
    let claim_here = claim(host, m.way_host.clamp(0.0, host.length));
    let centre = host.centre.at(m.way_host);
    let a = side_of(host.centre.tangent(m.way_host));
    for &(w, p) in arm_line.iter().filter(|(w, _)| *w >= from && *w <= to) {
        let _ = w;
        let o = (p[0] - centre[0]) * a[0] + (p[1] - centre[1]) * a[1];
        if o > claim_here * 0.5 {
            sides[0] = true;
        } else if o < -claim_here * 0.5 {
            sides[1] = true;
        }
    }
    if !sides[0] && !sides[1] {
        sides = [true, true];
    }
    sides
}

/// The road `prep`'s heights with the stretches in `zones` (the way of the middle, the half length,
/// the height) level at the heights given: knots of its profile.
fn level_at(prep: &Prep, zones: &[(f64, f64, f64)], base: f64) -> Result<Profile, EditError> {
    let mut knots = prep.profile.knots.clone();
    let flat = knots.len() == 1;
    let inside = |w: f64| zones.iter().any(|z| (w - z.0).abs() < z.1);
    let last = prep.length;
    for k in &knots {
        let silent = k.0 <= 1.0e-6 || k.0 >= last - 1.0e-6;
        if inside(k.0)
            && !silent
            && zones
                .iter()
                .any(|z| (k.0 - z.0).abs() < z.1 && (k.1 - z.2).abs() > LEVEL)
        {
            return Err(EditError::new(format!(
                "{}: a point {:.0} m along it fixes a height of {:.2} m where it meets another road, which is at {:.2} m there: take the height off the point or move it",
                prep.label,
                k.0,
                k.1 - base,
                zones
                    .iter()
                    .find(|z| (k.0 - z.0).abs() < z.1)
                    .map_or(0.0, |z| z.2)
                    - base
            )));
        }
    }
    knots.retain(|k| !inside(k.0));
    if flat {
        // A road with no height fixed is level at the flat height except at its junctions.
        knots.clear();
        for w in [0.0, last] {
            if !inside(w) {
                knots.push((w, base));
            }
        }
    }
    for z in zones {
        knots.push((z.0 - z.1, z.2));
        knots.push((z.0 + z.1, z.2));
    }
    knots.sort_by(|a, b| a.0.total_cmp(&b.0));
    knots.dedup_by(|b, a| {
        if (b.0 - a.0).abs() < 1.0e-6 {
            a.1 = b.1;
            true
        } else {
            false
        }
    });
    Ok(Profile::new(knots))
}

/// A road's edge as a polyline over the sampled `line` of its middle: `lateral` is -1 or 1 for the
/// side, `kind` 0 for the road's edge and 1 for the verge's outer edge.
fn offset_line(prep: &Prep, line: &[(f64, V2)], lateral: f64, kind: usize) -> Vec<(f64, V2)> {
    line.iter()
        .map(|&(w, p)| {
            let at = w.clamp(0.0, prep.length);
            let reach = match kind {
                0 => prep.sections.at(at, at).half,
                _ => claim(prep, at),
            };
            let a = side_of(prep.centre.tangent(w));
            (
                w,
                [p[0] + a[0] * lateral * reach, p[1] + a[1] * lateral * reach],
            )
        })
        .collect()
}

/// The ways along the host where the lines across the arm at its cuts meet the host's edges: the
/// host is cut across there too, so that the arm's faces end at the host's corners.
fn cut_meetings(
    arm: &Prep,
    host: &Prep,
    m: &Meeting,
    arm_cuts: &[f64],
    host_line: &[(f64, V2)],
) -> Vec<f64> {
    let theirs: Vec<(f64, V2)> = host_line
        .iter()
        .filter(|(w, _)| (*w - m.way_host).abs() <= m.zone + 2.0)
        .copied()
        .collect();
    if theirs.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for &w in arm_cuts
        .iter()
        .filter(|&&w| (w - m.way_arm).abs() <= m.zone + 2.0)
    {
        let (middle, a) = (arm.centre.at(w), side_of(arm.centre.tangent(w)));
        let reach = claim(arm, w.clamp(0.0, arm.length));
        let across = [
            (0.0, [middle[0] - a[0] * reach, middle[1] - a[1] * reach]),
            (1.0, [middle[0] + a[0] * reach, middle[1] + a[1] * reach]),
        ];
        for kind in 0..2 {
            for sign in [-1.0, 1.0] {
                let edge = offset_line(host, &theirs, sign, kind);
                for (_, way, _) in polylines_meet(&across, &edge) {
                    out.push(way);
                }
            }
        }
    }
    out
}

/// The ways along `target` where the edges of its road and verge meet the edges of `other`'s (as
/// the junction `m` has them): the cuts `target` is laid with so that the two roads' faces share
/// corners. `target_is_host` says which of the meeting's two roads `target` is.
fn edge_meetings(
    target: &Prep,
    other: &Prep,
    m: &Meeting,
    other_line: &[(f64, V2)],
    target_line: &[(f64, V2)],
    target_is_host: bool,
) -> Vec<f64> {
    let (way_t, way_o) = if target_is_host {
        (m.way_host, m.way_arm)
    } else {
        (m.way_arm, m.way_host)
    };
    let window = |line: &[(f64, V2)], way: f64| -> Vec<(f64, V2)> {
        line.iter()
            .filter(|(w, _)| (*w - way).abs() <= m.zone + 2.0)
            .copied()
            .collect()
    };
    let (own, theirs) = (window(target_line, way_t), window(other_line, way_o));
    if own.len() < 2 || theirs.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for kind in 0..2 {
        for sign in [-1.0, 1.0] {
            // The other road's edge (kind 0 its road's, 1 its verge's), against the lines of the
            // target's: its road's edges, its verges' outer edges and its middle.
            let edge = offset_line(other, &theirs, sign, kind);
            for (own_kind, own_sign) in [(0, -1.0), (0, 1.0), (1, -1.0), (1, 1.0)] {
                let line = offset_line(target, &own, own_sign, own_kind);
                for (w, _, _) in polylines_meet(&line, &edge) {
                    out.push(w);
                }
            }
        }
    }
    // The meeting of the other road's middle with the target's edges.
    for (own_kind, own_sign) in [(0, -1.0), (0, 1.0), (1, -1.0), (1, 1.0)] {
        let line = offset_line(target, &own, own_sign, own_kind);
        for (w, _, _) in polylines_meet(&line, &theirs) {
            out.push(w);
        }
    }
    out
}

/// Whether the polyline of a road comes nearer another road than their roads' widths without it
/// being a junction.
fn check_apart(
    preps: &[Prep],
    found: &[Meeting],
    ranges: &[(f64, f64, f64)],
) -> Result<(), EditError> {
    let n = preps.len();
    let lines: Vec<Vec<(f64, V2)>> = (0..n)
        .map(|k| sample(&preps[k], ranges[k].0, ranges[k].1))
        .collect();
    for arm in 0..n {
        for host in 0..n {
            if host == arm {
                continue;
            }
            for &(w, p) in lines[arm].iter().step_by(2) {
                if found.iter().any(|m| {
                    ((m.arm == arm && m.host == host) || (m.arm == host && m.host == arm))
                        && ((m.arm == arm && (w - m.way_arm).abs() < m.zone + 6.0)
                            || (m.host == arm && (w - m.way_host).abs() < m.zone + 6.0))
                }) {
                    continue;
                }
                let (way, d) = nearest(&lines[host], p);
                let wh = claim_road(&preps[host], way);
                let wa = claim_road(&preps[arm], w.clamp(0.0, preps[arm].length));
                if d < wh + wa - 0.5 {
                    return Err(EditError::new(format!(
                        "{} runs along {}: at {:.0} m along it the roads are {d:.1} m apart (their roads need {:.1} m between their middles, or a junction where they meet)",
                        preps[arm].label,
                        preps[host].label,
                        w.clamp(0.0, preps[arm].length),
                        wh + wa
                    )));
                }
            }
        }
    }
    Ok(())
}

/// A road's half width at the way `s` (its road alone).
fn claim_road(prep: &Prep, s: f64) -> f64 {
    prep.sections
        .at(s.clamp(0.0, prep.length), s.clamp(0.0, prep.length))
        .half
}

// ---- putting the faces together ----

/// The faces of all the roads, put together: the points of all of them, the faces (those no claim
/// reached as they were, the rest as the parts that are left), and where each laid face went.
pub(super) struct Resolved {
    pub points: Vec<Point>,
    pub faces: Vec<LaidFace>,
    /// The road and the laid face of that road each face came of (a face cut into parts, or one
    /// split at a corner, has parts that came of one).
    pub sources: Vec<(usize, usize)>,
}

/// How much a band claims the place it is over: ground none, verge and sidewalk something, road
/// most; a kerb is upright and claims nothing.
fn rank(band: Band) -> Option<u8> {
    match band {
        Band::Ground => Some(0),
        Band::Verge | Band::Sidewalk => Some(1),
        Band::Road => Some(2),
        Band::Kerb | Band::Water => None,
    }
}

type P2 = [f64; 2];

/// A face's corners in metres.
fn metres(p: Point) -> [f64; 3] {
    let u = f64::from(UNIT);
    [
        f64::from(p[0]) / u,
        f64::from(p[1]) / u,
        f64::from(p[2]) / u,
    ]
}

fn fixed(metres: f64) -> i32 {
    (metres * f64::from(UNIT)).round() as i32
}

/// The convex polygons a face covers seen from above (a convex quad one, a quad that is not two
/// triangles, a triangle one), counter-clockwise; empty for a face with no area.
fn footprint(corners: [u32; 4], points: &[Point]) -> Vec<Vec<P2>> {
    let at = |c: u32| -> P2 {
        let m = metres(points[c as usize]);
        [m[0], m[2]]
    };
    let ccw = |mut poly: Vec<P2>| -> Vec<P2> {
        if area2(&poly) < 0.0 {
            poly.reverse();
        }
        poly
    };
    let tri = |a: u32, b: u32, c: u32| ccw(vec![at(a), at(b), at(c)]);
    let keep = |polys: Vec<Vec<P2>>| -> Vec<Vec<P2>> {
        polys
            .into_iter()
            .filter(|p| area2(p).abs() / 2.0 > LEAST_AREA)
            .collect()
    };
    if corners[2] == corners[3] {
        return keep(vec![tri(corners[0], corners[1], corners[2])]);
    }
    // The quad's outline is 0, 1, 3, 2.
    let ring = [
        at(corners[0]),
        at(corners[1]),
        at(corners[3]),
        at(corners[2]),
    ];
    // Two corners at one place (a band with no width at a square corner) make a triangle.
    let mut distinct: Vec<P2> = Vec::with_capacity(4);
    for p in ring {
        if distinct.last() != Some(&p) {
            distinct.push(p);
        }
    }
    if distinct.len() > 1 && distinct.first() == distinct.last() {
        distinct.pop();
    }
    if distinct.len() < 4 {
        return keep(if distinct.len() == 3 {
            vec![ccw(distinct)]
        } else {
            Vec::new()
        });
    }
    if is_convex(&ring) {
        keep(vec![ccw(ring.to_vec())])
    } else {
        keep(vec![
            tri(corners[0], corners[1], corners[2]),
            tri(corners[3], corners[2], corners[1]),
        ])
    }
}

/// Twice the signed area of a polygon (positive counter-clockwise).
fn area2(poly: &[P2]) -> f64 {
    let mut sum = 0.0;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum
}

fn is_convex(ring: &[P2; 4]) -> bool {
    let mut sign = 0.0f64;
    for k in 0..4 {
        let (a, b, c) = (ring[k], ring[(k + 1) % 4], ring[(k + 2) % 4]);
        let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cross.abs() < 1.0e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

/// A corner of a part of a face: its place in the face's triangle as weights of the triangle's
/// three corners, and its place.
#[derive(Clone, Copy, Debug)]
struct Vertex {
    b: [f64; 3],
    p: P2,
    /// The point it is, for a corner that is one already.
    id: Option<u32>,
}

fn vertex_at(tri: &[P2; 3], b: [f64; 3]) -> Vertex {
    Vertex {
        b,
        p: [
            b[0] * tri[0][0] + b[1] * tri[1][0] + b[2] * tri[2][0],
            b[0] * tri[0][1] + b[1] * tri[1][1] + b[2] * tri[2][1],
        ],
        id: None,
    }
}

fn poly_area(poly: &[Vertex]) -> f64 {
    let ps: Vec<P2> = poly.iter().map(|v| v.p).collect();
    area2(&ps).abs() / 2.0
}

/// The part of the polygon on the side of the line through `a` and `b` that is `keep_left` (the
/// left of the way from `a` to `b`, or the right). The place an edge meets the line is worked out
/// from the edge's lesser end, so two parts that share an edge find the same place.
fn clip_by_line(poly: &[Vertex], tri: &[P2; 3], a: P2, b: P2, keep_left: bool) -> Vec<Vertex> {
    let sign = if keep_left { 1.0 } else { -1.0 };
    let side = |v: &Vertex| (b[0] - a[0]) * (v.p[1] - a[1]) - (b[1] - a[1]) * (v.p[0] - a[0]);
    let mut out = Vec::with_capacity(poly.len() + 2);
    for k in 0..poly.len() {
        let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
        let (sp, sq) = (side(&p), side(&q));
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
            out.push(vertex_at(
                tri,
                std::array::from_fn(|j| from.b[j] + t * (to.b[j] - from.b[j])),
            ));
        }
    }
    out
}

/// What is left of `poly` (a convex part of a triangle) outside the convex polygon `claim`
/// (counter-clockwise), as convex parts, and whether any of it was inside.
fn subtract(poly: Vec<Vertex>, tri: &[P2; 3], claim: &[P2]) -> (Vec<Vec<Vertex>>, bool) {
    let mut rest = poly;
    let mut outside = Vec::new();
    for k in 0..claim.len() {
        let (a, b) = (claim[k], claim[(k + 1) % claim.len()]);
        let out = clip_by_line(&rest, tri, a, b, false);
        if out.len() >= 3 && poly_area(&out) > LEAST_AREA {
            outside.push(out);
        }
        rest = clip_by_line(&rest, tri, a, b, true);
        if rest.len() < 3 {
            return (outside, false);
        }
    }
    let covered = poly_area(&rest) > LEAST_AREA;
    (outside, covered)
}

/// The points of the roads by place, for a cut face's corners to find the ones that are there.
struct Places {
    points: Vec<Point>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    exact: HashMap<Point, u32>,
}

impl Places {
    fn new(points: Vec<Point>) -> Self {
        let mut places = Self {
            points: Vec::with_capacity(points.len()),
            cells: HashMap::new(),
            exact: HashMap::new(),
        };
        for p in points {
            places.add(p);
        }
        places
    }

    fn cell(p: Point) -> (i32, i32) {
        let m = metres(p);
        (m[0].floor() as i32, m[2].floor() as i32)
    }

    fn add(&mut self, p: Point) -> u32 {
        let id = self.points.len() as u32;
        self.points.push(p);
        self.exact.entry(p).or_insert(id);
        self.cells.entry(Self::cell(p)).or_default().push(id);
        id
    }

    /// The point at `p`, or one within a hair of it, or a new one.
    fn point(&mut self, p: Point) -> u32 {
        if let Some(&id) = self.exact.get(&p) {
            return id;
        }
        let (cx, cz) = Self::cell(p);
        let m = metres(p);
        let mut best: Option<(f64, u32)> = None;
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                for &id in self.cells.get(&(x, z)).into_iter().flatten() {
                    let q = metres(self.points[id as usize]);
                    let flat = ((q[0] - m[0]).powi(2) + (q[2] - m[2]).powi(2)).sqrt();
                    if flat <= SNAP
                        && (q[1] - m[1]).abs() <= SNAP_HEIGHT
                        && best.is_none_or(|(d, _)| flat < d)
                    {
                        best = Some((flat, id));
                    }
                }
            }
        }
        match best {
            Some((_, id)) => id,
            None => self.add(p),
        }
    }
}

/// The faces of the roads put together (see the module). One road is its own faces as they are.
/// `roads` of the laid ones are roads; the rest are the corners at the junctions' mouths.
pub(super) fn resolve(
    laid: &[Laid],
    hosts: &[Vec<bool>],
    roads: usize,
) -> Result<Resolved, EditError> {
    if laid.len() == 1 {
        return Ok(Resolved {
            points: laid[0].points.clone(),
            faces: laid[0].faces.clone(),
            sources: (0..laid[0].faces.len()).map(|f| (0, f)).collect(),
        });
    }
    // All the roads' points, a road's after the one before's.
    let mut offsets = Vec::with_capacity(laid.len());
    let mut all: Vec<Point> = Vec::new();
    for l in laid {
        offsets.push(all.len() as u32);
        all.extend(l.points.iter().copied());
    }
    let mut places = Places::new(all);
    struct Entry {
        road: usize,
        face: usize,
        corners: [u32; 4],
        look: Look,
        band: Band,
    }
    let entries: Vec<Entry> = laid
        .iter()
        .enumerate()
        .flat_map(|(road, l)| {
            let off = offsets[road];
            l.faces.iter().enumerate().map(move |(face, f)| Entry {
                road,
                face,
                corners: f.corners.map(|c| c + off),
                look: f.look,
                band: f.band,
            })
        })
        .collect();
    // The index of the faces that claim: by the squares their corners' extent covers.
    let mut claims: Vec<(usize, Vec<Vec<P2>>, [f64; 4])> = Vec::new();
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, e) in entries.iter().enumerate() {
        if rank(e.band).is_none() {
            continue;
        }
        let polys = footprint(e.corners, &places.points);
        if polys.is_empty() {
            continue;
        }
        let bb = extent(&polys);
        let id = claims.len();
        claims.push((k, polys, bb));
        for cell in squares(bb) {
            grid.entry(cell).or_default().push(id);
        }
    }
    let first_made = places.points.len();
    // The squares round the faces that were cut: only there can a corner lie in an edge.
    let mut hot: HashSet<(i32, i32)> = HashSet::new();
    let mut out: Vec<(LaidFace, (usize, usize))> = Vec::with_capacity(entries.len());
    for e in &entries {
        let whole = LaidFace {
            corners: e.corners,
            look: e.look,
            band: e.band,
        };
        let source = (e.road, e.face);
        let Some(my_rank) = rank(e.band) else {
            out.push((whole, source));
            continue;
        };
        let polys = footprint(e.corners, &places.points);
        let mut over: Vec<usize> = Vec::new();
        if !polys.is_empty() {
            let bb = extent(&polys);
            if e.road >= roads {
                // The edges of a mouth's corner meet the roads' faces along it: their points are looked for.
                hot.extend(squares([
                    bb[0] - 1.0,
                    bb[1] - 1.0,
                    bb[2] + 1.0,
                    bb[3] + 1.0,
                ]));
            }
            for cell in squares(bb) {
                for &c in grid.get(&cell).into_iter().flatten() {
                    let (k, _, cb) = &claims[c];
                    let other = &entries[*k];
                    let wins = rank(other.band).is_some_and(|r| {
                        r > my_rank || (r == my_rank && hosts[other.road][e.road])
                    });
                    if other.road != e.road
                        && wins
                        && cb[0] <= bb[2]
                        && cb[2] >= bb[0]
                        && cb[1] <= bb[3]
                        && cb[3] >= bb[1]
                        && !over.contains(&c)
                    {
                        over.push(c);
                    }
                }
            }
        }
        over.sort_unstable();
        let cut = if over.is_empty() {
            None
        } else {
            let claim_polys: Vec<&Vec<Vec<P2>>> = over.iter().map(|&c| &claims[c].1).collect();
            cut_face(e.corners, e.look, &mut places, &claim_polys)
        };
        match cut {
            None => out.push((whole, source)),
            Some(pieces) => {
                let bb = extent(&polys);
                hot.extend(squares([
                    bb[0] - 1.0,
                    bb[1] - 1.0,
                    bb[2] + 1.0,
                    bb[3] + 1.0,
                ]));
                for (corners, look) in pieces {
                    out.push((
                        LaidFace {
                            corners,
                            look,
                            band: e.band,
                        },
                        source,
                    ));
                }
            }
        }
    }
    let out = repair(out, &mut places, first_made, &hot);
    let (faces, sources) = out.into_iter().unzip();
    Ok(Resolved {
        points: places.points,
        faces,
        sources,
    })
}

/// Faces with a corner of another face in the middle of an edge are split at it, so that the faces
/// of two roads that meet share their points along the edge they meet at (no crack where the
/// picture's edges would not agree to the pixel). Only the points of faces that are over something
/// (not the ground's own, which lie any way) and the points a cut made are looked for.
fn repair(
    faces: Vec<(LaidFace, (usize, usize))>,
    places: &mut Places,
    first_made: usize,
    hot: &HashSet<(i32, i32)>,
) -> Vec<(LaidFace, (usize, usize))> {
    let mut wanted = vec![false; places.points.len()];
    wanted[first_made..].fill(true);
    for (f, _) in &faces {
        if rank(f.band).is_some_and(|r| r > 0) {
            for c in f.corners {
                wanted[c as usize] = true;
            }
        }
    }
    let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (id, &yes) in wanted.iter().enumerate() {
        if yes {
            grid.entry(Places::cell(places.points[id]))
                .or_default()
                .push(id as u32);
        }
    }
    let mut out = Vec::with_capacity(faces.len());
    for (face, source) in faces {
        let in_reach = || {
            let seen: Vec<P2> = face
                .corners
                .iter()
                .map(|&c| {
                    let m = metres(places.points[c as usize]);
                    [m[0], m[2]]
                })
                .collect();
            squares(extent(&[seen])).any(|cell| hot.contains(&cell))
        };
        if rank(face.band).is_none() || !in_reach() {
            out.push((face, source));
            continue;
        }
        let corners = face.corners;
        let halves: Vec<[usize; 3]> = if corners[2] == corners[3] {
            vec![[0, 1, 2]]
        } else {
            vec![[0, 1, 2], [3, 2, 1]]
        };
        let mut pieces: Vec<([u32; 4], Look)> = Vec::new();
        let mut changed = false;
        for h in &halves {
            let ids = [corners[h[0]], corners[h[1]], corners[h[2]]];
            let ms: [[f64; 3]; 3] = std::array::from_fn(|j| metres(places.points[ids[j] as usize]));
            let tri: [P2; 3] = std::array::from_fn(|j| [ms[j][0], ms[j][2]]);
            let half = Half { h: *h, ids, ms };
            let mut ring: Vec<Vertex> = Vec::new();
            for j in 0..3 {
                let k = (j + 1) % 3;
                let mut corner_b = [0.0; 3];
                corner_b[j] = 1.0;
                ring.push(vertex_at(&tri, corner_b));
                // A quad's diagonal is inside the face: nothing is looked for on it.
                if halves.len() == 2 && ((h[j] == 1 && h[k] == 2) || (h[j] == 2 && h[k] == 1)) {
                    continue;
                }
                let (a, b) = (ms[j], ms[k]);
                let len2 = (b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2);
                if len2 < 1.0e-6 {
                    continue;
                }
                let mut extras: Vec<(f64, u32)> = Vec::new();
                let (x0, x1) = (a[0].min(b[0]).floor() as i32, a[0].max(b[0]).floor() as i32);
                let (z0, z1) = (a[2].min(b[2]).floor() as i32, a[2].max(b[2]).floor() as i32);
                for x in x0 - 1..=x1 + 1 {
                    for z in z0 - 1..=z1 + 1 {
                        for &id in grid.get(&(x, z)).into_iter().flatten() {
                            if id == ids[j] || id == ids[k] {
                                continue;
                            }
                            let q = metres(places.points[id as usize]);
                            let t = ((q[0] - a[0]) * (b[0] - a[0]) + (q[2] - a[2]) * (b[2] - a[2]))
                                / len2;
                            let off = ((q[0] - a[0]) * (b[2] - a[2])
                                - (q[2] - a[2]) * (b[0] - a[0]))
                                .abs()
                                / len2.sqrt();
                            let up = a[1] + (b[1] - a[1]) * t;
                            if t > 1.0e-3
                                && t < 1.0 - 1.0e-3
                                && off < ON_EDGE
                                && (q[1] - up).abs() < SNAP_HEIGHT
                            {
                                extras.push((t, id));
                            }
                        }
                    }
                }
                extras.sort_by(|x, y| x.0.total_cmp(&y.0));
                extras.dedup_by(|x, y| x.1 == y.1);
                for (t, id) in extras {
                    let mut b3 = [0.0; 3];
                    b3[j] = 1.0 - t;
                    b3[k] = t;
                    let mut v = vertex_at(&tri, b3);
                    v.id = Some(id);
                    ring.push(v);
                    changed = true;
                }
            }
            if ring.len() == 3 {
                pieces.push(([ids[0], ids[1], ids[2], ids[2]], face.look));
            } else {
                triangles(&ring, &half, face.look, places, &mut pieces);
            }
        }
        if changed {
            for (corners, look) in pieces {
                out.push((
                    LaidFace {
                        corners,
                        look,
                        band: face.band,
                    },
                    source,
                ));
            }
        } else {
            out.push((face, source));
        }
    }
    out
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

fn extent(polys: &[Vec<P2>]) -> [f64; 4] {
    let mut bb = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in polys.iter().flatten() {
        bb = [
            bb[0].min(p[0]),
            bb[1].min(p[1]),
            bb[2].max(p[0]),
            bb[3].max(p[1]),
        ];
    }
    bb
}

fn squares(bb: [f64; 4]) -> impl Iterator<Item = (i32, i32)> {
    let (x0, x1) = (
        (bb[0] / SQUARE).floor() as i32,
        (bb[2] / SQUARE).floor() as i32,
    );
    let (z0, z1) = (
        (bb[1] / SQUARE).floor() as i32,
        (bb[3] / SQUARE).floor() as i32,
    );
    (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
}

/// The parts of a face that no claim covers, as triangles (their corners and look), or none if
/// the claims leave it whole.
fn cut_face(
    corners: [u32; 4],
    look: Look,
    places: &mut Places,
    claims: &[&Vec<Vec<P2>>],
) -> Option<Vec<([u32; 4], Look)>> {
    let halves: Vec<[usize; 3]> = if corners[2] == corners[3] {
        vec![[0, 1, 2]]
    } else {
        vec![[0, 1, 2], [3, 2, 1]]
    };
    let mut touched = false;
    let mut result: Vec<([u32; 4], Look)> = Vec::new();
    let mut untouched: Vec<[usize; 3]> = Vec::new();
    for h in &halves {
        let ids = [corners[h[0]], corners[h[1]], corners[h[2]]];
        let ms: [[f64; 3]; 3] = std::array::from_fn(|j| metres(places.points[ids[j] as usize]));
        let tri: [P2; 3] = std::array::from_fn(|j| [ms[j][0], ms[j][2]]);
        let half = Half { h: *h, ids, ms };
        let whole: Vec<Vertex> = (0..3)
            .map(|k| vertex_at(&tri, std::array::from_fn(|j| f64::from(u8::from(j == k)))))
            .collect();
        let mut parts: Vec<Vec<Vertex>> = vec![whole];
        let mut half_touched = false;
        for polys in claims {
            for claim in polys.iter() {
                let mut next = Vec::new();
                for part in parts {
                    let (outside, covered) = subtract(part.clone(), &tri, claim);
                    if covered {
                        half_touched = true;
                        next.extend(outside);
                    } else {
                        next.push(part);
                    }
                }
                parts = next;
            }
        }
        if !half_touched {
            untouched.push(*h);
            continue;
        }
        touched = true;
        for part in parts {
            triangles(&part, &half, look, places, &mut result);
        }
    }
    if !touched {
        return None;
    }
    for h in untouched {
        result.push((
            [corners[h[0]], corners[h[1]], corners[h[2]], corners[h[2]]],
            look,
        ));
    }
    Some(result)
}

/// A half of a face (a triangle of it): its corners of the face (which of the four), their points and
/// their places in metres.
struct Half {
    h: [usize; 3],
    ids: [u32; 3],
    ms: [[f64; 3]; 3],
}

/// The triangles of a convex part of a face's triangle: points are looked up or made, the picture
/// is laid with the order that runs it as it ran on the face as nearly as the eight allow.
fn triangles(
    part: &[Vertex],
    half: &Half,
    look: Look,
    places: &mut Places,
    out: &mut Vec<([u32; 4], Look)>,
) {
    let Half { ms, ids, h, .. } = half;
    // Corners: a corner of the triangle itself keeps its point, others are made.
    let mut corner: Vec<(u32, Vertex)> = Vec::with_capacity(part.len());
    for v in part {
        let id =
            v.id.or_else(|| (0..3).find(|&j| v.b[j] == 1.0).map(|j| ids[j]))
                .unwrap_or_else(|| {
                    let y: f64 = (0..3).map(|j| v.b[j] * ms[j][1]).sum();
                    places.point([fixed(v.p[0]), fixed(y), fixed(v.p[1])])
                });
        // Points of one place (two roads' corners meeting at a square corner) are one corner.
        let same =
            |a: u32, b: u32| a == b || places.points[a as usize] == places.points[b as usize];
        if corner.last().is_none_or(|c| !same(c.0, id)) {
            corner.push((id, *v));
        }
    }
    while corner.len() > 1 && {
        let (a, b) = (corner[0].0, corner[corner.len() - 1].0);
        a == b || places.points[a as usize] == places.points[b as usize]
    } {
        corner.pop();
    }
    if corner.len() < 3 {
        return;
    }
    // A fan from a corner that makes no triangle with no area.
    let at = |places: &Places, id: u32| {
        let m = metres(places.points[id as usize]);
        [m[0], m[2]]
    };
    let twice = |places: &Places, a: u32, b: u32, c: u32| -> f64 {
        let (a, b, c) = (at(places, a), at(places, b), at(places, c));
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
    };
    let n = corner.len();
    let own = usize::from(look.kind & 7);
    // The fan whose thinnest triangle is the fattest.
    let quality = |places: &Places, t: &[usize; 3]| -> f64 {
        let ids = [corner[t[0]].0, corner[t[1]].0, corner[t[2]].0];
        let area = twice(places, ids[0], ids[1], ids[2]) / 2.0;
        let side = |a: u32, b: u32| dist(at(places, a), at(places, b));
        let perimeter = side(ids[0], ids[1]) + side(ids[1], ids[2]) + side(ids[2], ids[0]);
        area / (perimeter * perimeter).max(1.0e-12)
    };
    let mut fans: Vec<(f64, Vec<[usize; 3]>)> = Vec::new();
    for start in 0..n {
        let fan: Vec<[usize; 3]> = (1..n - 1)
            .map(|k| [start, (start + k) % n, (start + k + 1) % n])
            .collect();
        if fan.iter().any(|t| {
            twice(places, corner[t[0]].0, corner[t[1]].0, corner[t[2]].0) / 2.0 < LEAST_AREA
        }) {
            continue;
        }
        let worst = fan
            .iter()
            .map(|t| quality(places, t))
            .fold(f64::INFINITY, f64::min);
        fans.push((worst, fan));
    }
    // The first of the fattest (so the same corners make the same fan everywhere).
    let best = fans
        .iter()
        .enumerate()
        .fold(None, |best: Option<(usize, f64)>, (k, f)| match best {
            Some((_, w)) if w >= f.0 => best,
            _ => Some((k, f.0)),
        })
        .map(|(k, _)| k);
    // A part with points along two of its edges has no fan of triangles that all have an area: its
    // corners are cut off one at a time instead.
    let tris: Vec<[usize; 3]> = match best {
        Some(best) => fans.swap_remove(best).1,
        None => {
            let ids: Vec<u32> = corner.iter().map(|c| c.0).collect();
            clip_corners(&ids, |a, b, c| twice(places, a, b, c) / 2.0)
        }
    };
    {
        // Every piece faces the way the face it comes from does (a thin piece of a part with nearly
        // straight edges must not come out the other way round).
        let turn =
            |a: V2, b: V2, c: V2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let source = turn(
            [ms[0][0], ms[0][2]],
            [ms[1][0], ms[1][2]],
            [ms[2][0], ms[2][2]],
        );
        for t in tris {
            let t = {
                let (a, b, c) = (
                    at(places, corner[t[0]].0),
                    at(places, corner[t[1]].0),
                    at(places, corner[t[2]].0),
                );
                if turn(a, b, c) * source < 0.0 {
                    [t[0], t[2], t[1]]
                } else {
                    t
                }
            };
            let vs = [corner[t[0]].1, corner[t[1]].1, corner[t[2]].1];
            let n3 = [corner[t[0]].0, corner[t[1]].0, corner[t[2]].0];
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
            let order = (0..8).fold(own, |best, o| {
                if error(o) + 1.0e-9 < error(best) {
                    o
                } else {
                    best
                }
            });
            out.push((
                [n3[0], n3[1], n3[2], n3[2]],
                Look {
                    kind: (look.kind & !7) | order as u8,
                    ..look
                },
            ));
        }
    }
}

/// The triangles of a convex polygon (its corners' point numbers in order, some of them on a
/// straight edge), each with an area: a corner of the polygon is cut off, and so on until three are
/// left. `area` is the area of the triangle of three points.
fn clip_corners(ids: &[u32], area: impl Fn(u32, u32, u32) -> f64) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..ids.len()).collect();
    let mut out = Vec::with_capacity(ids.len().saturating_sub(2));
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&k| {
            let (a, b, c) = (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
            area(ids[a], ids[b], ids[c]) >= LEAST_AREA
        });
        let Some(k) = ear else { return out };
        out.push([left[(k + n - 1) % n], left[k], left[(k + 1) % n]]);
        left.remove(k);
    }
    if left.len() == 3 && area(ids[left[0]], ids[left[1]], ids[left[2]]) >= LEAST_AREA {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::check::{course_problem, route};
    use super::super::image::{CHAIN, CourseImage, dword, is_drawn};
    use super::super::lines::{Line, LinePoint, Spec};
    use super::super::road_line::{Built, Road, build, build_stage};
    use super::super::road_sections::{RoadSection, Sides, Sidewalks};
    use super::*;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    fn settings(main: bool) -> Road {
        Road {
            road: look(0x44),
            verge: look(0x50),
            ground: look(0x57),
            main,
            ..Road::default()
        }
    }

    fn line(id: u32, metres: &[(i32, i32)], main: bool) -> (Line, Road) {
        let road = settings(main);
        let mut l = Line::new(id, Spec::Road(road));
        l.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        (l, road)
    }

    fn with_sidewalks(mut l: (Line, Road)) -> (Line, Road) {
        l.0.points[0].section = Some(RoadSection {
            road: look(0x45),
            verge: look(0x51),
            half_width: 4000,
            verge_width: 3000,
            sidewalks: Sidewalks {
                sides: Sides::Both,
                kerb: 150,
                width: 2000,
                look: look(0x60),
                kerb_look: None,
            },
            ground_right: crate::stage_edit::road_sections::DEFAULT_GROUND,
            ground_left: crate::stage_edit::road_sections::DEFAULT_GROUND,
        });
        l
    }

    fn stage(roads: &[(Line, Road)]) -> Result<Built, EditError> {
        let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
        build_stage(&refs)
    }

    fn main_road() -> (Line, Road) {
        line(1, &[(0, 0), (300, 0), (600, 0)], true)
    }

    /// The drawn faces of a band: their corners in metres (x, z, up).
    fn band_faces(b: &Built, band: Band) -> Vec<Vec<[f64; 3]>> {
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
        if area2(&p) < 0.0 {
            p.reverse();
        }
        (0..p.len()).all(|k| {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]) >= -1.0e-6
        })
    }

    /// How many faces of the band are over the place.
    fn covering(b: &Built, band: Band, x: f64, z: f64) -> usize {
        band_faces(b, band)
            .iter()
            .filter(|f| inside_face(f, x, z))
            .count()
    }

    /// The corners of road faces that lie in the middle of an edge of another face of the band (a
    /// crack the faces' shared points would not have).
    fn cracks(b: &Built, band: Band) -> usize {
        let faces = band_faces(b, band);
        let at = |p: &[f64; 3]| [p[0], p[2]];
        let mut count = 0;
        for f in &faces {
            let ring: Vec<P2> = if f.len() == 4 && f[2] != f[3] {
                vec![at(&f[0]), at(&f[1]), at(&f[3]), at(&f[2])]
            } else {
                f[..3].iter().map(at).collect()
            };
            for k in 0..ring.len() {
                let (a, c) = (ring[k], ring[(k + 1) % ring.len()]);
                let len = ((c[0] - a[0]).powi(2) + (c[1] - a[1]).powi(2)).sqrt();
                if len < 0.05 {
                    continue;
                }
                for g in &faces {
                    for q in g.iter().map(at) {
                        let t = ((q[0] - a[0]) * (c[0] - a[0]) + (q[1] - a[1]) * (c[1] - a[1]))
                            / (len * len);
                        let off = ((q[0] - a[0]) * (c[1] - a[1]) - (q[1] - a[1]) * (c[0] - a[0]))
                            .abs()
                            / len;
                        if t > 0.001 && t < 0.999 && off < 0.002 {
                            count += 1;
                        }
                    }
                }
            }
        }
        count
    }

    #[test]
    fn a_stage_with_one_road_is_laid_as_it_always_was() {
        let alone = build(&main_road().0, &main_road().1).unwrap();
        let together = stage(&[main_road()]).unwrap();
        assert_eq!(alone.image.pack(), together.image.pack());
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

    #[test]
    fn the_kerbs_of_both_roads_come_down_at_the_junction() {
        let roads = [
            with_sidewalks(main_road()),
            with_sidewalks(line(2, &[(300, 150), (300, 2)], false)),
        ];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        // A kerb standing on the main road's edge at the side road's mouth is not there.
        let kerbs = band_faces(&built, Band::Kerb);
        assert!(
            kerbs.iter().all(|k| !k
                .iter()
                .all(|p| (p[0] - 300.0).abs() < 6.0 && (p[2] - 4.0).abs() < 0.2)),
            "a kerb stands in the junction's mouth"
        );
        // Far away the kerb is there, the whole height.
        assert!(kerbs.iter().any(|k| {
            k.iter()
                .all(|p| (p[0] - 100.0).abs() < 10.0 && (p[2] - 4.0).abs() < 0.2)
                && k.iter().any(|p| p[1] - 10.0 > 0.14)
        }));
        assert_eq!(cracks(&built, Band::Road), 0);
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
            (400.3, 0.3),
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
            line(3, &[(380, 60), (302, 60)], false),
        ];
        let built = stage(&roads).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        for x in [360.3, 330.3, 312.3, 306.3, 303.3] {
            assert_eq!(covering(&built, Band::Road, x, 60.3), 1, "x = {x}");
        }
        assert_eq!(covering(&built, Band::Road, 300.3, 60.3), 1);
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
    fn a_junction_that_cannot_be_made_is_refused_with_the_reason() {
        // Too shallow an angle.
        let shallow = [main_road(), line(2, &[(380, 30), (300, 2)], false)];
        let why = stage(&shallow).unwrap_err().0;
        assert!(why.contains("degrees"), "{why}");
        // Two main roads, none.
        let two = [main_road(), line(2, &[(300, 150), (300, 2)], true)];
        assert!(stage(&two).unwrap_err().0.contains("more than one main"));
        let none = [line(1, &[(0, 0), (300, 0), (600, 0)], false)];
        assert!(stage(&none).unwrap_err().0.contains("no main road"));
        // A secondary road running along the main road.
        let along = [main_road(), line(2, &[(100, 3), (500, 3)], false)];
        let why = stage(&along).unwrap_err().0;
        assert!(why.contains("runs along"), "{why}");
    }

    /// The heights of the road faces of the band that lie in the rectangle, in metres above the flat
    /// ground.
    fn heights_in(b: &Built, band: Band, x: [f64; 2], z: [f64; 2]) -> Vec<f64> {
        band_faces(b, band)
            .iter()
            .flatten()
            .filter(|p| p[0] >= x[0] && p[0] <= x[1] && p[2] >= z[0] && p[2] <= z[1])
            .map(|p| p[1] - f64::from(HEIGHT))
            .collect()
    }

    #[test]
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

    #[test]
    fn a_junction_where_the_main_road_is_not_level_or_not_near_the_ground_is_refused() {
        let mut hill = main_road();
        hill.0.points[1].height = Some(8000);
        let why = stage(&[hill, line(2, &[(300, 150), (300, 2)], false)])
            .unwrap_err()
            .0;
        assert!(
            why.contains("flat ground") || why.contains("level"),
            "{why}"
        );
        // The same hill with the side road away from it is fine.
        let mut hill = main_road();
        hill.0.points[1].height = Some(8000);
        assert!(stage(&[hill, line(2, &[(500, 150), (500, 60)], false)]).is_ok());
    }

    #[test]
    fn a_secondary_roads_own_sections_and_sidewalks_are_laid_and_come_down_at_the_junction() {
        let mut side = with_sidewalks(line(2, &[(300, 150), (300, 2)], false));
        side.0.points[0].section.as_mut().unwrap().half_width = 5000;
        let built = stage(&[main_road(), side]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        // Far up the side road: 5 m of road half width.
        assert_eq!(covering(&built, Band::Road, 304.7, 100.3), 1);
        assert_eq!(covering(&built, Band::Road, 305.3, 100.3), 0);
        assert!(covering(&built, Band::Sidewalk, 306.0, 100.3) >= 1);
        // At the main road it has no kerb.
        let kerb_near_mouth = band_faces(&built, Band::Kerb)
            .iter()
            .filter(|k| {
                k.iter()
                    .all(|p| p[2] > 4.0 && p[2] < 8.0 && (p[0] - 300.0).abs() < 8.0)
            })
            .count();
        assert_eq!(kerb_near_mouth, 0);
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

    #[test]
    fn a_claim_cuts_a_face_to_what_it_leaves() {
        // A 4 by 4 face, a claim over its middle in x and over all of it in z.
        let mut places = Places::new(vec![
            [0, 0, 0],
            [4 * UNIT, 0, 0],
            [0, 0, 4 * UNIT],
            [4 * UNIT, 0, 4 * UNIT],
        ]);
        let claim = vec![vec![[1.0, -1.0], [3.0, -1.0], [3.0, 5.0], [1.0, 5.0]]];
        let look = Look::default();
        let pieces = cut_face([0, 1, 2, 3], look, &mut places, &[&claim]).expect("cut");
        let area: f64 = pieces
            .iter()
            .map(|(c, _)| {
                let p: Vec<P2> = (0..3)
                    .map(|k| {
                        let m = metres(places.points[c[k] as usize]);
                        [m[0], m[2]]
                    })
                    .collect();
                area2(&p).abs() / 2.0
            })
            .sum();
        assert!((area - 8.0).abs() < 1.0e-6, "{area}");
        // A claim away from the face leaves it whole.
        let far = vec![vec![[10.0, 10.0], [12.0, 10.0], [12.0, 12.0], [10.0, 12.0]]];
        assert!(cut_face([0, 1, 2, 3], look, &mut places, &[&far]).is_none());
    }

    #[test]
    fn two_sides_of_a_polyline_meet_where_they_cross() {
        let a = vec![(0.0, [0.0, 0.0]), (10.0, [10.0, 0.0])];
        let b = vec![(0.0, [5.0, -5.0]), (10.0, [5.0, 5.0])];
        let hits = polylines_meet(&a, &b);
        assert_eq!(hits.len(), 1);
        assert!((hits[0].0 - 5.0).abs() < 1.0e-9 && (hits[0].1 - 5.0).abs() < 1.0e-9);
    }
}
