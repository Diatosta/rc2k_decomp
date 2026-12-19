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
use super::image::{Point, UNIT};
use super::lines_cut::{PICTURE_CORNER, picture_place};
use super::look::Look;
use super::new_stage::HEIGHT;
use super::placement;
use super::road_hub::{
    self, BENT_FAR_CAP, FAR_CAP, Hub, LEVEL_SNAP, LegSpec, LegStations, STATION_STEP,
};
use super::road_ladder;
use super::road_line::{
    Band, Blocker, Centre, Laid, LaidFace, Prep, Profile, V2, dist, fixed_point, side_of, sub,
};
use super::road_looks::{self, PictureTurn};
use super::road_mouth::{self, MouthFace};
use super::road_network::{KEY_MATCH, PlaceOverride};
use super::road_over::{self, Fades};
use super::road_retri;
use super::road_work::RoadWork;
use super::trouble::{Cause, HeightTrouble, Warning};
use crate::math::portable;
use crate::race::extended_course::PictureCorners;
use std::collections::{HashMap, HashSet};

/// A refusal about road `prep`, `way` metres along it: its place goes with the reason, which is
/// told with the place in words.
pub(super) fn refused(prep: &Prep, way: f64, reason: impl std::fmt::Display) -> EditError {
    let spot = prep.centre.spot(way).on(prep.id);
    EditError::at(spot, format!("{reason} ({}, {})", prep.label, spot.say()))
}

/// A warning about road `prep`, `way` metres along it: the build goes on and the place goes with
/// the words, which tell it too.
pub(super) fn warned(prep: &Prep, way: f64, reason: impl std::fmt::Display) -> Warning {
    let spot = prep.centre.spot(way).on(prep.id);
    Warning::new(spot, format!("{reason} ({}, {})", prep.label, spot.say()))
}

/// The smallest angle, in degrees, two roads may meet at as a T, and the smallest a side road may
/// leave a road at as a fork (`Meeting::fork`; a hub is laid from `road_hub::LEAST_HUB_ANGLE`).
pub const LEAST_ANGLE: f64 = 40.0;
pub const LEAST_FORK_ANGLE: f64 = 5.0;
/// How far under the least a fork's angle may be to be taken as it (the roads' places are whole
/// millimetres), in degrees.
const FORK_ANGLE_SLACK: f64 = 0.01;
/// How far a road that ends on another is taken on to find where its centre meets the other's, in
/// metres.
pub(super) const REACH: f64 = 40.0;
/// How far apart the roads' centre lines are sampled, in metres.
pub(super) const SAMPLE: f64 = 1.0;
/// The most a host may climb or fall over a junction and still be taken as level there, in metres.
pub(super) const LEVEL: f64 = 0.10;
/// How far apart the knots of an arm's profile over a junction on a slope are, in metres.
const RAMP_STEP: f64 = 2.0;
/// The most the arm's profile may leave the host's surface between two of those knots, in metres
/// (a host whose grade changes faster over the junction cannot be followed without a gap).
const MOST_SAG_ON_HOST: f64 = 0.05;

/// The host's surface at a junction: its height at a place beside it is the road's own profile at
/// the way along it that the place is at (the road is level across), so the hub, the corners and the
/// arm's mouth lie on the road, whatever its grade.
#[derive(Clone, Debug)]
pub(super) struct Surface {
    centre: V2,
    tangent: V2,
    way: f64,
    length: f64,
    profile: Profile,
}

impl Surface {
    fn of(host: &Prep, way_host: f64) -> Self {
        let way = way_host.clamp(0.0, host.length);
        Self {
            centre: host.centre.at(way),
            tangent: host.centre.tangent(way),
            way,
            length: host.length,
            profile: host.profile.clone(),
        }
    }

    /// The height of the road's surface at the place `p`.
    pub(super) fn at(&self, p: V2) -> f64 {
        let along =
            (p[0] - self.centre[0]) * self.tangent[0] + (p[1] - self.centre[1]) * self.tangent[1];
        self.profile.at((self.way + along).clamp(0.0, self.length))
    }
}

/// Whether the host is level over the junction (within `LEVEL` of its height at the meeting along
/// the stretch the junction takes): the junction is then laid flat, as it always was.
fn level_over(host: &Prep, way_host: f64, zone: f64) -> bool {
    let height = host.profile.at(way_host);
    [-zone, zone]
        .iter()
        .all(|d| (host.profile.at(way_host + d) - height).abs() <= LEVEL)
}
/// How far over its end a road must be to be an end at another road, beyond the other road's
/// width, in metres.
pub(super) const END_MARGIN: f64 = 1.0;
/// The stretch of a road a junction laid by claims may take before the build warns of it, in metres.
const LONG_ZONE: f64 = 45.0;
/// The metres over which a kerb comes down before a junction.
const FADE: f64 = 8.0;
/// The most a cross-section's cut across may be from another before they are one, in metres.
const SAME_CUT: f64 = 0.25;
/// A stretch of a leg this much longer than a whole number of station steps is still that many.
const SAME_STEP: f64 = 1.0e-6;
/// A part of a face smaller than this, in square metres, is dropped.
const LEAST_AREA: f64 = 1.0e-4;
/// A part of a face that cannot be cut into triangles with a width is left out when it is smaller
/// than this, in square metres (a needle along an edge).
const NEEDLE_AREA: f64 = 0.25;
/// How near the line from the corner of a mouth's fan to the point before it a point of the fan is
/// to be on the line, in metres.
const SLIVER: f64 = 0.01;
/// A corner of a cut face within this of a point of the roads, in metres, is that point.
const SNAP: f64 = 0.03;
/// A corner of a thin part nearer than this to the point it would be put to, in metres, is put to
/// it all the same (a hole that narrow is not worth a point of its own).
const LEAST_OFF: f64 = 0.008;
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

/// A rounded corner at a junction's mouth: the road surface between a side road's edge, the host's
/// edge and the kerb's arc, as faces along the two roads (`road_mouth`), and the height and looks it
/// is laid with.
#[derive(Clone, Debug)]
pub(super) struct Patch {
    pub faces: Vec<MouthFace>,
    /// The verge round the kerb's arc, as quads (the arc's points, then the same angles at the
    /// verge's width in from it).
    pub verge: Vec<[V2; 4]>,
    pub level: f64,
    /// The host's surface when it is not level over the junction: the patch lies on it, each corner
    /// at the height the host has there (`level` otherwise).
    pub surface: Option<Surface>,
    /// The road's look along the side road and along the host, and where the picture of each lies
    /// on the ground there (its right and down), which the faces of that half follow.
    pub look: Look,
    pub host_look: Look,
    pub arm_picture: Option<(V2, V2)>,
    pub host_picture: Option<(V2, V2)>,
    pub verge_look: Look,
    /// How the verge's picture is turned against the road.
    pub verge_turn: PictureTurn,
    /// How the pictures over the road and the verge fade (the patch takes the middle opacity).
    pub fades: Fades,
    /// The roads the patch is at: the verges of both are cut by it.
    pub roads: [usize; 2],
}

impl Patch {
    /// The height of the patch at the place `v`.
    fn height_at(&self, v: V2) -> f64 {
        self.surface.as_ref().map_or(self.level, |s| s.at(v))
    }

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
        for f in &self.faces {
            let ring: Vec<V2> = if clockwise(&f.ring) {
                f.ring.clone()
            } else {
                f.ring.iter().rev().copied().collect()
            };
            let first = points.len() as u32;
            for v in &ring {
                points.push(fixed_point(*v, self.height_at(*v) - f64::from(HEIGHT)));
            }
            // The outline of a quad runs through its corners 0, 1, 3, 2.
            let corners = if ring.len() == 3 {
                [first, first + 1, first + 2, first + 2]
            } else {
                [first, first + 1, first + 3, first + 2]
            };
            let (base, want) = if f.along_arm {
                (self.look, self.arm_picture)
            } else {
                (self.host_look, self.host_picture)
            };
            // The picture lies along the road the half belongs to, as the road's own faces' do.
            let look = match want.and_then(|(u, v)| {
                placement::order_for_directions(corners.map(|c| points[c as usize]), u, v)
            }) {
                Some(order) => Look {
                    kind: placement::kind_with_order(base.kind, order),
                    ..base
                },
                None => base,
            };
            faces.push(LaidFace {
                corners,
                look,
                band: Band::Road,
                opacity: over_opacity(look, self.fades.road),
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
                points.push(fixed_point(*v, self.height_at(*v) - f64::from(HEIGHT)));
            }
            // The arc's points (the first two corners) are the road's side: the picture's edge is there.
            let corners = [first, first + 1, first + 2, first + 3];
            let order = self.verge_turn.order(
                road_looks::FAR_SIDE_ORDER,
                corners.map(|c| points[c as usize]),
            );
            faces.push(LaidFace {
                corners,
                look: Look {
                    kind: placement::kind_with_order(self.verge_look.kind, order),
                    ..self.verge_look
                },
                band: Band::Verge,
                opacity: over_opacity(self.verge_look, self.fades.verge),
            });
        }
        Laid {
            points,
            faces,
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
        }
    }
}

/// What the roads' junctions make: the plan of each road, and which road is the host of which
/// (`hosts[h][a]`: road `h` continues where road `a` ends).
#[derive(Clone, Debug)]
pub(super) struct Junctions {
    pub plans: Vec<Plan>,
    pub hosts: Vec<Vec<bool>>,
    /// The rounded corners at the mouths of the side roads whose end has a kerb radius.
    pub patches: Vec<Patch>,
    /// The hubs: junctions laid as faces of their own between the legs' strips.
    pub hubs: Vec<HubPlan>,
    /// The junctions that are laid by claims where a hub was tried: where, and why.
    pub notes: Vec<String>,
    /// What the junctions may leave wrong, each with its place: built all the same.
    pub warnings: Vec<Warning>,
    /// Whether some junction is laid by claims (its faces are put together with the more careful
    /// pass of `resolve`).
    pub claimed: bool,
    /// The forks laid by claims.
    pub forks: Vec<Fork>,
}

/// A fork laid by claims: the road, the side road that leaves it and where along the road it leaves.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fork {
    pub host: usize,
    pub arm: usize,
    pub way_host: f64,
}

/// A hub and where each of its legs is among the roads' plans: the road and the number of the leg
/// in its `Plan::legs`.
#[derive(Clone, Debug)]
pub(super) struct HubPlan {
    pub hub: Hub,
    pub refs: Vec<(usize, usize)>,
}

impl HubPlan {
    /// The hub laid, from the roads laid with it.
    pub fn laid(&self, laid: &[Laid]) -> Result<Laid, EditError> {
        let cuts: Vec<LegStations> = self
            .refs
            .iter()
            .map(|&(road, leg)| {
                let mut stations: Vec<road_hub::Station> = laid[road]
                    .stations
                    .iter()
                    .filter(|(l, _)| *l == leg)
                    .map(|(_, st)| st.clone())
                    .collect();
                stations.sort_by(|a, b| a.s.total_cmp(&b.s));
                LegStations { stations }
            })
            .collect();
        self.hub.build(&cuts)
    }
}

impl Junctions {
    pub fn none(roads: usize) -> Self {
        Self {
            plans: vec![Plan::default(); roads],
            hosts: vec![vec![false; roads]; roads],
            claimed: false,
            patches: Vec::new(),
            hubs: Vec::new(),
            notes: Vec::new(),
            warnings: Vec::new(),
            forks: Vec::new(),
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
    /// The square corner of the host (the number among its corners) the arm meets, if it does.
    corner: Option<usize>,
    /// Whether the arm ends at the meeting (else it goes on across the host).
    arm_ends: bool,
    /// Whether the junction is laid as a hub (`road_hub`) and not by claims.
    hub: bool,
    /// The sine of the angle the centre lines meet at.
    sine: f64,
    /// Whether the arm leaves the host at under `LEAST_ANGLE`: a fork. Under a hub's least angle
    /// it is laid by claims (the two roads share a widening carriageway, then part round the
    /// gore's nose); from there up it is a hub.
    fork: bool,
    /// Whether the meeting is another sighting of one already found (it is dropped).
    dup: bool,
}

impl Meeting {
    /// The angle the centre lines meet at, in degrees (a right angle at the most).
    fn degrees(&self) -> f64 {
        let sine = self.sine.clamp(0.0, 1.0);
        portable::atan2(sine, (1.0 - sine * sine).sqrt()).to_degrees()
    }
}

/// How far past its end a segment still touches another, as a share of its length.
const TOUCH: f64 = 1.0e-9;
/// Two sightings of two lines meeting are one meeting when their ways along both lines are within
/// this, in metres.
const SAME_SIGHTING: f64 = 0.01;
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

/// `polylines_meet` of two short lines, which no one waits for.
fn crossings(a: &[(f64, V2)], b: &[(f64, V2)]) -> Vec<(f64, f64, V2)> {
    polylines_meet(a, b, &RoadWork::new()).expect("a build nobody cancels is not cancelled")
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

/// A road's end is at a point of the host when it is this near it, in metres.
const TO_POINT: f64 = 1.0;
/// A road meets a square corner of the host when its centre is this near the corner, in metres.
const CORNER_AT: f64 = 2.0;

/// Which of the roads `pair` the place at `at` was told runs through it, if it was told one of them.
/// A place is told by a road and a way along it (`PlaceKey`): it is this one when the way's place is
/// within `KEY_MATCH` of `at`.
fn told_to_run_through(
    preps: &[Prep],
    told: &[PlaceOverride],
    pair: (usize, usize),
    at: V2,
) -> Option<usize> {
    told.iter().find_map(|o| {
        let road = [pair.0, pair.1]
            .into_iter()
            .find(|&k| preps[k].id == o.runs_through)?;
        let keyed = preps.iter().find(|p| p.id == o.at.road)?;
        let way = (f64::from(o.at.way_mm) / 1000.0).clamp(0.0, keyed.length);
        (dist(keyed.centre.at(way), at) <= KEY_MATCH).then_some(road)
    })
}

/// The meetings of the roads' centre lines, with which road is the host of which.
fn meetings(
    preps: &[Prep],
    main: usize,
    ranges: &[(f64, f64, f64)],
    told: &[PlaceOverride],
    work: &RoadWork,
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
            work.look()?;
            let mut hits = polylines_meet(&samples[i], &samples[j], work)?;
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let sightings = hits.clone();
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
                        // Two side roads that end at one place of the main road are both its
                        // legs of one junction.
                        (true, true)
                            if nearest(&samples[main], at).1
                                < claim(&preps[main], 0.0) + END_MARGIN =>
                        {
                            continue;
                        }
                        (true, true) => {
                            return Err(refused(
                                &preps[i],
                                wi,
                                format!(
                                    "{} and {} both end where they meet, {:.0} m from the first's start: one of them must go on past the other",
                                    preps[i].label,
                                    preps[j].label,
                                    wi.clamp(0.0, preps[i].length)
                                ),
                            ));
                        }
                        (true, false) => (j, i),
                        (false, true) => (i, j),
                        // Two roads that both go on: the one the place was told runs through it,
                        // else the older.
                        (false, false) => match told_to_run_through(preps, told, (i, j), at) {
                            Some(road) if road == j => (j, i),
                            _ => (i, j),
                        },
                    }
                };
                let (way_host, way_arm) = if host == i { (wi, wj) } else { (wj, wi) };
                let corner = preps[host]
                    .centre
                    .mitres
                    .iter()
                    .position(|m| (way_host - m.way).abs() <= CORNER_AT);
                let arm_ends = ends_here(
                    arm,
                    way_arm,
                    claim(&preps[host], way_host.clamp(0.0, preps[host].length)),
                );
                if corner.is_some() && !arm_ends {
                    return Err(refused(
                        &preps[host],
                        way_host,
                        format!(
                            "{} crosses {} at its square corner {:.0} m along it: a road may only start or end at a square corner",
                            preps[arm].label,
                            preps[host].label,
                            way_host.clamp(0.0, preps[host].length)
                        ),
                    ));
                }
                // A road that leaves a square corner is not also met along the host's leg beyond it
                // (its end taken on past the corner crosses the leg again where the leg curves).
                let end_side = way_arm >= preps[arm].length / 2.0;
                if corner.is_none()
                    && sightings.iter().any(|&(a, b, _)| {
                        let (on_host, on_arm) = if host == i { (a, b) } else { (b, a) };
                        (on_arm >= preps[arm].length / 2.0) == end_side
                            && preps[host]
                                .centre
                                .mitres
                                .iter()
                                .any(|m| (on_host - m.way).abs() <= CORNER_AT)
                    })
                {
                    continue;
                }
                let mut fork = false;
                let sine = if corner.is_some() {
                    1.0
                } else {
                    let cosine = (ti[0] * tj[0] + ti[1] * tj[1]).abs();
                    let degrees = portable::atan2(sine, cosine).to_degrees();
                    // A road that goes on across needs the T's angle; one that ends on the other may
                    // fork off it at less.
                    let least = if arm_ends {
                        LEAST_FORK_ANGLE - FORK_ANGLE_SLACK
                    } else {
                        LEAST_ANGLE
                    };
                    let least_shown = if arm_ends {
                        LEAST_FORK_ANGLE
                    } else {
                        LEAST_ANGLE
                    };
                    let degrees_shown = if (degrees - degrees.round()).abs() < 0.05 {
                        format!("{degrees:.0}")
                    } else {
                        format!("{degrees:.1}")
                    };
                    if degrees < least {
                        // A road that starts at a point of the host where it turns sharply, and
                        // runs along one of its legs, is a T the host's point can make.
                        let end = if host == i { wj } else { wi };
                        let end_at = preps[arm].centre.at(if end < preps[arm].length / 2.0 {
                            0.0
                        } else {
                            preps[arm].length
                        });
                        let offer = preps[host]
                            .drawn
                            .iter()
                            .position(|&p| dist(p, end_at) <= TO_POINT)
                            .map(|n| {
                                format!(
                                    ": it leaves point {} of {}, so make that point a square junction corner (Item panel) for a T with the road's two legs as stem and crossing",
                                    n + 1,
                                    preps[host].label
                                )
                            })
                            .unwrap_or_default();
                        return Err(refused(
                            &preps[arm],
                            if host == i { wj } else { wi },
                            format!(
                                "{} meets {} at {degrees_shown} degrees, {:.0} m along it: a junction needs at least {least_shown:.0} degrees (turn the road to leave at a wider angle){offer}",
                                preps[arm].label,
                                preps[host].label,
                                (if host == i { wj } else { wi }).clamp(0.0, preps[arm].length)
                            ),
                        ));
                    }
                    // Under the T's angle the junction is a fork.
                    fork = degrees < LEAST_ANGLE;
                    sine
                };
                let zone = if corner.is_some() {
                    0.0
                } else {
                    shared_stretch(
                        claim(&preps[host], way_host.clamp(0.0, preps[host].length)),
                        claim(&preps[arm], way_arm.clamp(0.0, preps[arm].length)),
                        sine,
                    )
                };
                // The same meeting found again along the way (a road that bends back).
                // (A touch at the joint of two stretches of a line is seen on both.)
                let same = zone.max(SAME_SIGHTING);
                if last.is_some_and(|(a, b)| (wi - a).abs() < same && (wj - b).abs() < same) {
                    continue;
                }
                last = Some((wi, wj));
                found.push(Meeting {
                    host,
                    arm,
                    way_host,
                    way_arm,
                    zone,
                    corner,
                    arm_ends,
                    hub: false,
                    sine,
                    fork,
                    dup: false,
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
    told: &[PlaceOverride],
    work: &RoadWork,
) -> Result<Junctions, EditError> {
    let n = preps.len();
    let mut found = meetings(preps, main, ranges, told, work)?;
    let mut out = Junctions::none(n);
    hubs_of(preps, &mut found, ranges, &mut out, work)?;
    out.claimed = found.iter().any(|m| !m.hub);
    // A junction laid by claims (not as a hub) takes a stretch of each road: a long one is told.
    for m in found.iter().filter(|m| !m.hub && !m.fork) {
        if m.zone > LONG_ZONE {
            out.warnings.push(warned(
                &preps[m.arm],
                m.way_arm,
                format!(
                    "{} meets {} {:.0} m along it so slantwise that the junction takes {:.0} m of road (over {LONG_ZONE:.0} m is long): the faces may look stretched, meet at a wider angle or narrow the roads",
                    preps[m.arm].label,
                    preps[m.host].label,
                    m.way_arm.clamp(0.0, preps[m.arm].length),
                    m.zone
                ),
            ));
        }
    }
    // A ford is not laid where roads meet: its dip and its water would run into the junction. It is
    // built as asked, and the clash is told.
    for m in &found {
        for (road, other, way) in [(m.host, m.arm, m.way_host), (m.arm, m.host, m.way_arm)] {
            for ford in &preps[road].fords {
                let (first, last) = ford.dip.span();
                if way + m.zone > first - FORD_CLEAR && way - m.zone < last + FORD_CLEAR {
                    out.warnings.push(warned(
                        &preps[road],
                        way,
                        format!(
                            "{} has a ford {:.0} m to {:.0} m along it where {} meets it {:.0} m along it: the ford's dip and water run into the junction; move the ford (it needs {FORD_CLEAR:.0} m clear of the junction's {:.0} m each side) or the road",
                            preps[road].label,
                            first.max(0.0),
                            last,
                            preps[other].label,
                            way.clamp(0.0, preps[road].length),
                            m.zone
                        ),
                    ));
                }
            }
        }
    }
    // A road that ends on another is laid on to the other's middle.
    for m in found.iter().filter(|m| !m.hub) {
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
    for m in found.iter().filter(|m| !m.hub) {
        if out.hosts[m.arm][m.host] {
            return Err(refused(
                &preps[m.arm],
                m.way_arm,
                format!(
                    "{} and {} each go on past the other where they meet: one of them must end there",
                    preps[m.host].label, preps[m.arm].label
                ),
            ));
        }
        out.hosts[m.host][m.arm] = true;
    }
    // The hosts first: a road's heights where it ends on a host are the host's.
    let mut ends_on = out.hosts.clone();
    for m in found.iter().filter(|m| m.hub) {
        ends_on[m.host][m.arm] = true;
    }
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut placed = vec![false; n];
    while order.len() < n {
        let next =
            (0..n).find(|&k| !placed[k] && (0..n).all(|h| !ends_on[h][k] || placed[h] || h == k));
        let Some(k) = next else {
            return Err(EditError::new(
                "the roads end on one another in a ring: one of them must end on the main road or on a road that does",
            ));
        };
        placed[k] = true;
        order.push(k);
    }
    // A road's runs along another road that are not junctions are told.
    check_apart(preps, &found, ranges, work, &mut out.warnings)?;
    let sampled: Vec<Vec<(f64, V2)>> = preps
        .iter()
        .enumerate()
        .map(|(k, prep)| sample(prep, ranges[k].0, ranges[k].1))
        .collect();
    let base = f64::from(HEIGHT);
    for &arm in &order {
        let mut zones: Vec<Zone> = Vec::new();
        for m in found.iter().filter(|m| m.arm == arm) {
            let host = &preps[m.host];
            let height = host.profile.at(m.way_host);
            if m.fork && !m.hub {
                out.forks.push(Fork {
                    host: m.host,
                    arm: m.arm,
                    way_host: m.way_host,
                });
            }
            let ramp = if level_over(host, m.way_host, m.zone) {
                Vec::new()
            } else {
                ramp_on_host(&preps[arm], host, m, &mut out.warnings)
            };
            zones.push(Zone {
                way: m.way_arm,
                half: m.zone,
                height,
                ramp,
            });
        }
        if zones.is_empty() {
            continue;
        }
        zones.sort_by(|a, b| a.way.total_cmp(&b.way));
        for w in zones.windows(2) {
            if w[1].way - w[1].half < w[0].way + w[0].half {
                out.warnings.push(warned(
                    &preps[arm],
                    w[1].way,
                    format!(
                        "{}: two junctions are {:.0} m apart along it, they need {:.0} m: their ground and faces overlap, move one of them",
                        preps[arm].label,
                        w[1].way - w[0].way,
                        w[0].half + w[1].half
                    ),
                ));
            }
        }
        preps[arm].profile =
            level_at(&preps[arm], &zones, base)?.with_dips(preps[arm].profile.dips.clone());
    }
    // The cuts and the fades.
    for m in found.iter().filter(|m| !m.hub) {
        let (host, arm) = (&preps[m.host], &preps[m.arm]);
        let host_cuts = edge_meetings(host, arm, m, &sampled[m.arm], &sampled[m.host], true);
        let arm_cuts = edge_meetings(arm, host, m, &sampled[m.host], &sampled[m.arm], false);
        out.plans[m.host].cuts.extend(host_cuts);
        out.plans[m.arm].cuts.extend(arm_cuts);
        out.plans[m.host].mouths.push((m.way_host, m.zone));
        out.plans[m.arm].mouths.push((m.way_arm, m.zone));
        let fork_stretch = m.fork.then(|| fork_stretch(host, arm, m));
        for (k, prep, middle, half, sides) in [
            (
                m.host,
                host,
                m.way_host,
                m.zone,
                arm_sides(host, m, &sampled[m.arm]),
            ),
            (m.arm, arm, m.way_arm, m.zone, [true, true]),
        ] {
            if !prep.sections.has_sidewalks() {
                continue;
            }
            // A fork's kerbs come down only along the stretch where the roads share their
            // carriageway and the gore's nose is filled: past it each keeps its kerb along the gore.
            let (middle, half, sides) = match &fork_stretch {
                Some(f) if k == m.host => (f.host_middle, f.host_half, sides),
                Some(f) => (f.arm_middle, f.arm_half, f.arm_sides),
                None => (middle, half, sides),
            };
            out.plans[k].fades.push(Fade {
                middle,
                half,
                ramp: FADE,
                sides,
            });
        }
    }
    for plan in &mut out.plans {
        merge_fades(&mut plan.fades);
    }
    // The lines across an arm at its cuts meet its hosts' edges: the hosts are cut there too (an
    // arm first, then the road it ends on, since a road's cuts follow the cuts it is asked for).
    for &arm in order.iter().rev() {
        if !found.iter().any(|m| m.arm == arm && !m.hub) {
            continue;
        }
        let (from, to, step) = ranges[arm];
        let arm_cuts = super::road_line::cuts(&preps[arm], &out.plans[arm], from, to, step, work)?;
        for m in found.iter().filter(|m| m.arm == arm && !m.hub) {
            let more = cut_meetings(&preps[arm], &preps[m.host], m, &arm_cuts, &sampled[m.host]);
            out.plans[m.host].cuts.extend(more);
        }
    }
    for m in found.iter().filter(|m| !m.hub) {
        let arm = &preps[m.arm];
        let end = usize::from(m.way_arm >= arm.length / 2.0);
        let radius = arm.mouth[end].unwrap_or_else(|| arm_kerb(arm));
        if radius <= 0.0 {
            continue;
        }
        // Two mouths close together along a road share the room between them: each kerb's arc
        // takes no more than half of it, so that the two arcs never lie over one another.
        let asked = radius;
        let radius = radius.min(room_between_mouths(preps, &found, m) / 2.0);
        if radius < asked - 0.05 {
            let spot = arm.centre.spot(m.way_arm.clamp(0.0, arm.length)).on(arm.id);
            out.warnings.push(Warning::new(
                spot,
                format!(
                    "{}: the kerb radius of {asked:.1} m at its junction with {} is made {radius:.1} m: another junction's mouth is too near for more ({})",
                    arm.label,
                    preps[m.host].label,
                    spot.say()
                ),
            ));
        }
        if radius < LEAST_MOUTH_RADIUS {
            continue;
        }
        let host = &preps[m.host];
        let way = m.way_arm.clamp(0.0, arm.length);
        let (faces, verge) = mouth_faces(host, arm, m, radius)?;
        let way_host = m.way_host.clamp(0.0, host.length);
        let (look, host_look) = (
            arm.sections.at(way, way).road,
            host.sections.at(way_host, way_host).road,
        );
        out.patches.push(Patch {
            faces,
            verge,
            level: host.profile.at(way_host),
            surface: (!level_over(host, way_host, m.zone)).then(|| Surface::of(host, way_host)),
            look,
            host_look,
            arm_picture: road_hub::road_picture(arm.centre.tangent(way), look),
            host_picture: road_hub::road_picture(host.centre.tangent(way_host), host_look),
            verge_look: arm.sections.at(way, way).verge,
            verge_turn: arm.sections.at(way, way).turns.verge,
            fades: arm.sections.at(way, way).fades,
            roads: [m.host, m.arm],
        });
    }
    for p in &mut out.plans {
        p.cuts.sort_by(f64::total_cmp);
        p.cuts.dedup_by(|a, b| (*a - *b).abs() < SAME_CUT);
    }
    Ok(out)
}

/// The corners of a face (`off` the number of its road's first point among `points`, all the
/// roads') with each point moved onto the one it is welded to (`weld`). A thin face whose corner
/// is moved by a weld may come out turned the other way (facing down, which no car or camera
/// sees): a triangle is laid with two corners swapped.
fn welded_corners(
    corners: [u32; 4],
    band: Band,
    off: u32,
    weld: &[u32],
    points: &[Point],
) -> [u32; 4] {
    let was = corners.map(|c| c + off);
    let now = was.map(|c| weld[c as usize]);
    if now == was {
        return now;
    }
    let turn = |ids: [u32; 4]| -> f64 {
        // The outline of a quad runs through its corners 0, 1, 3, 2 (a triangle repeats its third).
        let at = |k: usize| {
            let m = metres(points[ids[k] as usize]);
            [m[0], m[2]]
        };
        let ring = [at(0), at(1), at(3), at(2)];
        (0..4)
            .map(|k| ring[k][0] * ring[(k + 1) % 4][1] - ring[(k + 1) % 4][0] * ring[k][1])
            .sum()
    };
    // (A kerb stands upright: it has no way up in the plan.)
    if corners[2] == corners[3] && band != Band::Kerb && turn(now) > 0.0 {
        [now[1], now[0], now[3], now[2]]
    } else {
        now
    }
}

/// The least kerb radius a mouth is laid with, in metres: a smaller arc is not worth its faces.
const LEAST_MOUTH_RADIUS: f64 = 0.05;

/// The metres of the host's edge between the road surface of the arm of `m` and that of the nearest
/// other side road laid by claims on the same side of the same host (infinite if there is none).
fn room_between_mouths(preps: &[Prep], found: &[Meeting], m: &Meeting) -> f64 {
    let host = &preps[m.host];
    let side_of = |n: &Meeting| {
        let arm = &preps[n.arm];
        let at = n.way_arm.clamp(0.0, arm.length);
        let t = arm.centre.tangent(at);
        let out = if n.way_arm >= arm.length / 2.0 {
            [-t[0], -t[1]]
        } else {
            t
        };
        let h = host.centre.tangent(n.way_host.clamp(0.0, host.length));
        (h[0] * out[1] - h[1] * out[0]).signum()
    };
    let half = |n: &Meeting| {
        let arm = &preps[n.arm];
        claim_road(arm, n.way_arm.clamp(0.0, arm.length))
    };
    found
        .iter()
        .filter(|n| {
            !n.hub
                && !n.dup
                && !n.fork
                && n.host == m.host
                && !std::ptr::eq(*n, m)
                && n.arm != m.arm
                && side_of(n) == side_of(m)
        })
        .map(|n| (n.way_host - m.way_host).abs() - half(n) - half(m))
        .fold(f64::INFINITY, f64::min)
}

/// The least stretch of kerb and sidewalk left standing between two junctions' stretches where
/// they come down, in metres: with less the two are one stretch and the sidewalk comes down
/// along all of it (a hump of kerb a few metres long between two ramps is not worth its faces).
const LEAST_KEPT: f64 = 4.0;

/// Fades of the same sides that leave less than `LEAST_KEPT` of full kerb between their ramps
/// are made one fade, from the first one's start to the last one's end. Where more is left, each
/// keeps its own ramp and the kerb and sidewalk stand between them.
fn merge_fades(fades: &mut Vec<Fade>) {
    fades.sort_by(|a, b| a.middle.total_cmp(&b.middle));
    let mut merged: Vec<Fade> = Vec::with_capacity(fades.len());
    for fade in fades.drain(..) {
        let joined = merged.iter_mut().rev().find(|last| {
            last.sides == fade.sides
                && (fade.middle - fade.half - fade.ramp) - (last.middle + last.half + last.ramp)
                    < LEAST_KEPT
        });
        match joined {
            Some(last) => {
                let (from, to) = (
                    (last.middle - last.half).min(fade.middle - fade.half),
                    (last.middle + last.half).max(fade.middle + fade.half),
                );
                last.middle = (from + to) / 2.0;
                last.half = (to - from) / 2.0;
                last.ramp = last.ramp.max(fade.ramp);
            }
            None => merged.push(fade),
        }
    }
    *fades = merged;
}

/// Where a fork's kerbs come down: the stretch of each road from the fork's start to the end of the
/// gore's filled nose, as the middle and half length of the fade, and the arm's side that faces the
/// host.
struct ForkStretch {
    host_middle: f64,
    host_half: f64,
    arm_middle: f64,
    arm_half: f64,
    arm_sides: [bool; 2],
}

/// How far behind the fork's start the kerbs come down too, in metres.
const FORK_BEHIND: f64 = 2.0;

fn fork_stretch(host: &Prep, arm: &Prep, m: &Meeting) -> ForkStretch {
    let at_arm = m.way_arm.clamp(0.0, arm.length);
    let end = m.way_arm >= arm.length / 2.0;
    let tangent = arm.centre.tangent(at_arm);
    let out = if end {
        [-tangent[0], -tangent[1]]
    } else {
        tangent
    };
    let way_host = m.way_host.clamp(0.0, host.length);
    let host_tangent = host.centre.tangent(way_host);
    let forward = if out[0] * host_tangent[0] + out[1] * host_tangent[1] >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let direction = [host_tangent[0] * forward, host_tangent[1] * forward];
    let sine = m.sine.clamp(0.0, 1.0);
    let alpha = portable::atan2(sine, (1.0 - sine * sine).sqrt());
    let (half_host, half_arm) = (claim_road(host, way_host), claim_road(arm, at_arm));
    let radius = arm.mouth[usize::from(end)]
        .unwrap_or_else(|| arm_kerb(arm))
        .max(0.0);
    // Where the arm's edge on the host's side meets the host's edge, along the arm, and the nose's
    // fill beyond it along the bisector.
    let nose = (half_host + half_arm / portable::cos(alpha)) / portable::sin(alpha);
    let fill = if radius > 0.0 {
        radius / portable::sin(alpha / 2.0) - radius
    } else {
        0.0
    };
    let along_arm = nose + fill;
    let along_host = nose * portable::cos(alpha)
        + half_arm * portable::sin(alpha)
        + fill * portable::cos(alpha / 2.0);
    let (arm_dir, host_dir) = (if end { -1.0 } else { 1.0 }, forward);
    // The host is on the arm's right when the arm turns left from the host's direction.
    let host_on_right = direction[0] * out[1] - direction[1] * out[0] > 0.0;
    ForkStretch {
        host_middle: way_host + host_dir * (along_host - FORK_BEHIND) / 2.0,
        host_half: (along_host + FORK_BEHIND) / 2.0,
        arm_middle: at_arm + arm_dir * (along_arm - FORK_BEHIND) / 2.0,
        arm_half: (along_arm + FORK_BEHIND) / 2.0,
        arm_sides: [!host_on_right, host_on_right],
    }
}

/// The kerb radius, in metres, at the mouth of a road that starts or ends on another when its
/// point has none set: the road's own setting.
fn arm_kerb(arm: &Prep) -> f64 {
    f64::from(arm.road.kerb_radius) / 1000.0
}

/// The farthest a leg's far mouth may be from a hub's centre where its roads are laid as drawn,
/// bending, in metres.
const BENT_HUB_REACH: f64 = 25.0;

/// How near a corner of a mouth's fan is to a point of a road's faces to be that point, in metres
/// (and how far apart in height).
const WELD: f64 = 0.12;
const WELD_HEIGHT: f64 = 0.02;
/// How near two points of the roads' faces are to be one, in metres (a few millimetres: the same
/// place worked out twice).
const SAME_POINT: f64 = 0.006;

/// The metres within which a side road's centre line must pass the centre of the hub it ends at.
const AT_CENTRE: f64 = 0.3;

/// Roads that leave one place: a square corner of a road, with the roads that start or end at it,
/// or a road with others ending on it at one place.
struct Group {
    host: usize,
    way: f64,
    mitre: Option<usize>,
    centre: V2,
    /// The meetings of the roads that end here.
    arms: Vec<usize>,
}

/// A leg of a road at the way `way`, as a hub needs it.
fn leg_spec(
    prep: &Prep,
    road: usize,
    way: f64,
    forward: bool,
    tangent: V2,
    kerb: f64,
    arm: bool,
) -> LegSpec {
    let w = way.clamp(0.0, prep.length);
    let cross = prep.sections.at(w, w);
    let v = cross.verge_width;
    LegSpec {
        road,
        way,
        forward,
        tangent,
        half: cross.half,
        reach: [0, 1].map(|n| {
            // The kerb and the sidewalk are laid round a junction's corner with the rest of what
            // lies beyond the road's edge.
            let walk = if cross.sides[n].present {
                cross.sides[n].width
            } else {
                0.0
            };
            [
                walk + v,
                walk + v + cross.ground[n] / 2.0,
                walk + v + cross.ground[n],
            ]
        }),
        kerb,
        arm,
        room: if arm {
            if forward { prep.length - way } else { way }
        } else {
            f64::INFINITY
        },
        tight: false,
    }
}

/// Whether a road runs straight along the direction `tangent` for `reach` metres from the way `way`
/// (towards larger ways if `forward`).
fn straight_for(prep: &Prep, way: f64, forward: bool, reach: f64, tangent: V2) -> bool {
    let mut d = 1.0;
    while d <= reach {
        let t = prep.centre.tangent(if forward { way + d } else { way - d });
        if t[0] * tangent[0] + t[1] * tangent[1] < 1.0 - STRAIGHT_TOLERANCE {
            return false;
        }
        d += 2.0;
    }
    true
}

/// Whether some leg of the hub is drawn bending within the hub's reach.
fn hub_is_crooked(preps: &[Prep], hub: &Hub) -> bool {
    hub.legs
        .iter()
        .zip(&hub.zones)
        .any(|(leg, z)| !straight_for(&preps[leg.road], leg.way, leg.forward, z.far, leg.tangent))
}

/// The smallest radius, in metres, of a bend's arc a hub may be laid on (a tighter bend within the
/// hub's reach leaves the junction to claims).
const LEAST_HUB_BEND: f64 = 30.0;

/// Whether a bend with a radius under `LEAST_HUB_BEND` lies within `BENT_HUB_REACH` of the centre of
/// the hub along one of its legs.
fn arc_in_reach(preps: &[Prep], hub: &Hub) -> bool {
    hub.legs.iter().any(|leg| {
        let prep = &preps[leg.road];
        let (lo, hi) = if leg.forward {
            (leg.way, leg.way + BENT_HUB_REACH)
        } else {
            (leg.way - BENT_HUB_REACH, leg.way)
        };
        prep.centre
            .arcs
            .iter()
            .any(|a| a.radius > 0.0 && a.radius < LEAST_HUB_BEND && a.to > lo && a.from < hi)
    })
}

/// The distances of a refusal as text: how far the blocking point is (rounded down), how far it
/// must be (rounded up) and how much further (their difference, so that the three always agree
/// and the last is never nothing). Whole metres, or tenths where the two are within 2 m of each
/// other and whole metres would hide what separates them.
fn blocked_distances(gap: f64, need: f64) -> (String, String, String) {
    let tenths = need - gap < 2.0;
    let scale = if tenths { 10.0 } else { 1.0 };
    let gap_shown = (gap.max(0.0) * scale).floor();
    // (A small allowance keeps a need that is a whole number of tenths from being rounded up by
    // the representation of the sum.)
    let need_shown = (need * scale - 1.0e-9).ceil().max(gap_shown + 1.0);
    let show = |v: f64| {
        if tenths {
            format!("{:.1}", v / scale)
        } else {
            format!("{v:.0}")
        }
    };
    (
        show(gap_shown),
        show(need_shown),
        show(need_shown - gap_shown),
    )
}

/// Makes every leg of the hub straight for as far as it reaches (and a little beyond, where the
/// direction is measured). The reason, naming the road, the junction and the point in the way, when
/// a point is too near.
fn straighten_legs(preps: &mut [Prep], hub: &Hub, limits: &[f64]) -> Result<(), EditError> {
    // Worked on copies, so that a refusal leaves the roads as drawn.
    let mut centres: Vec<(usize, Centre)> = Vec::new();
    for ((leg, z), &limit) in hub.legs.iter().zip(&hub.zones).zip(limits) {
        let prep = &preps[leg.road];
        let at = centres.iter().position(|(r, _)| *r == leg.road);
        let centre = match at {
            Some(i) => &mut centres[i].1,
            None => {
                centres.push((leg.road, prep.centre.clone()));
                &mut centres.last_mut().expect("just pushed").1
            }
        };
        let way = leg.way.clamp(0.0, prep.length);
        let straight = (1..)
            .map(|k| f64::from(k) * 2.0 - 1.0)
            .take_while(|&d| d <= z.far)
            .all(|d| {
                let t = centre.tangent(if leg.forward { way + d } else { way - d });
                t[0] * leg.tangent[0] + t[1] * leg.tangent[1] >= 1.0 - STRAIGHT_TOLERANCE
            });
        if straight {
            // (Kept straight: no other junction's bend may reach into it.)
            centre.keep_straight(way, leg.forward, z.far);
            continue;
        }
        centre
            .straighten(
                way,
                leg.forward,
                z.far,
                z.far + STRAIGHT_MARGIN,
                leg.tangent,
                limit,
                super::road_line::verge_bend_radius(claim(prep, way)),
            )
            .map_err(|b| {
                let what = match b.what {
                    Blocker::Point(k) => format!("point {} is", k + 1),
                    Blocker::Arc => "a bend with a radius is".to_string(),
                    Blocker::Junction => "the next junction's own stretch begins".to_string(),
                };
                let (gap, need, further) = blocked_distances(b.gap, b.need);
                let reason = format!(
                    "{}: the junction {:.0} m along it needs the road straight for {:.0} m and then a bend into the drawn curve: {what} {gap} m from it, so move it at least {need} m from the junction ({further} m further away)",
                    prep.label, way, z.far
                );
                // The place is the point in the way, or the junction when it is a bend's arc or
                // another junction.
                let spot = match b.what {
                    Blocker::Point(k) => prep.centre.point_spot(k),
                    Blocker::Arc | Blocker::Junction => prep.centre.spot(way),
                };
                EditError::at(spot.on(prep.id), reason)
            })?;
    }
    for (road, centre) in centres {
        preps[road].centre = centre;
    }
    Ok(())
}

/// How far beyond a bent junction's far mouth the widths of the ground are worked out, in metres,
/// and the metres between two.
const PARTING_REACH: f64 = 150.0;
const PARTING_STEP: f64 = 4.0;
/// The metres the ground keeps off the line where it is as near another leg as its own: none, so
/// that the two legs' ground meets along that line and leaves no slit between (the width is found
/// to `PARTING_HALVINGS`, which leaves the edges well under a millimetre apart).
const PARTING_MARGIN: f64 = 0.0;
/// The most the ground's width beyond a bent junction grows by for each metre along the leg.
const PARTING_RATE: f64 = 2.0;
/// How many times the last metre of a width is halved to find it.
const PARTING_HALVINGS: usize = 14;

/// The distance from `p` to the line through `points`.
fn near_line(points: &[V2], p: V2) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let d = sub(w[1], w[0]);
            let l2 = d[0] * d[0] + d[1] * d[1];
            let t = if l2 > 0.0 {
                (((p[0] - w[0][0]) * d[0] + (p[1] - w[0][1]) * d[1]) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            dist(p, [w[0][0] + d[0] * t, w[0][1] + d[1] * t])
        })
        .fold(f64::INFINITY, f64::min)
}

/// How wide the ground of the leg `leg` may be on `side` at distances `d` beyond its far mouth: as
/// far as the places that are nearer the leg's own centre line than another leg's.
fn parting_widths(preps: &[Prep], hub: &Hub, index: usize, side: usize) -> Vec<(f64, f64)> {
    let (leg, z) = (&hub.legs[index], &hub.zones[index]);
    let line = |l: &LegSpec| -> Vec<V2> {
        let c = &preps[l.road].centre;
        let sign = if l.forward { 1.0 } else { -1.0 };
        (0..=PARTING_REACH as usize + 1)
            .map(|k| c.at(l.way + sign * k as f64))
            .collect()
    };
    let own = line(leg);
    // How wide the junction lays the ground of a leg on a side, from the leg's middle.
    let width_of = |l: &LegSpec, z: &road_hub::Zone, side: usize| {
        l.half
            + match z.ground[side] {
                Some(ground) => l.reach[side][0] + ground,
                None => l.reach[side][road_hub::LINES - 1],
            }
    };
    let hub_width = width_of(leg, z, side);
    // Where a junction near along a leg cut the corner's ground back unevenly, the line between
    // the two legs' ground beyond the corner is as much nearer the leg with the narrower ground:
    // it goes on from the junction's own corner.
    let across = hub.across(index, side).filter(|_| hub.uneven);
    let others: Vec<(Vec<V2>, f64)> = hub
        .legs
        .iter()
        .enumerate()
        .filter(|(_, l)| !(l.road == leg.road && l.forward == leg.forward))
        .map(|(k, l)| {
            let lead = match across {
                Some((partner, facing)) if partner == k => {
                    hub_width - width_of(l, &hub.zones[k], facing)
                }
                _ => 0.0,
            };
            (line(l), lead)
        })
        .collect();
    let centre = &preps[leg.road].centre;
    let sign = if leg.forward { 1.0 } else { -1.0 };
    let lateral = if side == 0 { 1.0 } else { -1.0 };
    let mut out = Vec::new();
    let mut d = z.far;
    while d <= PARTING_REACH {
        let s = leg.way + sign * d;
        let p = centre.at(s);
        let t = centre.tangent(s);
        let n = [-t[1] * lateral, t[0] * lateral];
        // Whether the place `w` metres out is the leg's own, with the margin.
        let own_at = |w: f64| {
            let q = [p[0] + n[0] * w, p[1] + n[1] * w];
            let theirs = others
                .iter()
                .map(|(o, lead)| near_line(o, q) + lead)
                .fold(f64::INFINITY, f64::min);
            near_line(&own, q) + PARTING_MARGIN <= theirs
        };
        let mut width = 0.0;
        while width < 200.0 && own_at(width + 1.0) {
            width += 1.0;
        }
        // (To a few centimetres, so that the ground's edge does not run in steps of a metre.)
        if width < 200.0 {
            let (mut lo, mut hi) = (width, width + 1.0);
            for _ in 0..PARTING_HALVINGS {
                let mid = (lo + hi) / 2.0;
                if own_at(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            width = lo;
        }
        // At the far mouth itself the ground is as wide as the junction laid it, so that its edge
        // goes on from the junction's corner without a step.
        if out.is_empty() {
            width = hub_width;
        }
        // The ground's edge goes out no faster than a face may be wide: where the legs part more
        // quickly it stays nearer the road (a bare place beside it), and widens over the next steps.
        if let Some(&(last_d, last_width)) = out.last() {
            width = width.min(last_width + PARTING_RATE * (d - last_d));
        }
        out.push((d, width));
        d += PARTING_STEP;
    }
    out
}

/// The legs' drawn centre lines (the places and the sides of the positive offsets) as the hub
/// needs them.
fn curves_of(preps: &[Prep], hub: &Hub) -> Vec<road_hub::LegCurve> {
    hub.legs
        .iter()
        .map(|leg| {
            let centre = &preps[leg.road].centre;
            let way = leg.way.clamp(0.0, preps[leg.road].length);
            let pivot = centre.at(way);
            let dir = leg.dir();
            let side = [-leg.tangent[1], leg.tangent[0]];
            road_hub::LegCurve::new(|s| {
                // (At the centre the corner's tangent halves the corner: the leg's own is used.)
                if s <= 0.0 {
                    return ([pivot[0] + dir[0] * s, pivot[1] + dir[1] * s], side);
                }
                let at = if leg.forward { way + s } else { way - s };
                let t = centre.tangent(at);
                (centre.at(at), [-t[1], t[0]])
            })
        })
        .collect()
}

/// The junctions laid as hubs (`road_hub`): every square corner of a road, with the roads that
/// start or end at it, every road that crosses another (a crossroads: both roads split at the
/// crossing, which must be straight for as far as the hub reaches, else refused), and every road
/// that ends on another at a straight stretch of it (the others are laid by claims). Fills in the roads' plans, the hubs and the ranges the side roads are laid
/// between, and marks the meetings they take.
fn hubs_of(
    preps: &mut [Prep],
    found: &mut Vec<Meeting>,
    ranges: &mut [(f64, f64, f64)],
    out: &mut Junctions,
    work: &RoadWork,
) -> Result<(), EditError> {
    // Hubs that come too near one another along a road are laid again, each with less ground
    // and then smaller kerbs, until their spans along the road are apart.
    let mut squeeze: Vec<usize> = Vec::new();
    loop {
        work.look()?;
        let mut tried_preps = preps.to_vec();
        let mut tried_found = found.clone();
        let mut tried_ranges = ranges.to_vec();
        let mut tried_out = out.clone();
        let clashes = hubs_once(
            &mut tried_preps,
            &mut tried_found,
            &mut tried_ranges,
            &mut tried_out,
            &mut squeeze,
            work,
        )?;
        let mut more = false;
        for c in &clashes {
            for (k, g) in [c.groups.0, c.groups.1].into_iter().enumerate() {
                // After the last squeeze a hub of a T of side roads is given up for the claims.
                let last = SQUEEZES.len() - 1;
                if squeeze[g] < last || (squeeze[g] == last && c.claimable[k]) {
                    squeeze[g] += 1;
                    more = true;
                }
            }
        }
        if !more {
            // Nothing is left to give up: the hubs are laid as they are, overlapping, and each pair
            // is told where it is.
            for c in &clashes {
                tried_out.warnings.push(warned(
                    &tried_preps[c.road],
                    c.ways.1,
                    format!(
                        "{}: the junctions {:.0} m and {:.0} m along it are too close, even with the least ground and the smallest kerbs, so their faces overlap: move one of them at least {:.0} m further from the other",
                        tried_preps[c.road].label,
                        c.ways.0,
                        c.ways.1,
                        c.overlap + 1.0
                    ),
                ));
            }
        }
        if clashes.is_empty() || !more {
            preps.clone_from_slice(&tried_preps);
            *found = tried_found;
            ranges.copy_from_slice(&tried_ranges);
            *out = tried_out;
            return Ok(());
        }
    }
}

/// The most hubs (junction places) one build lays: each is solved up to three times, and the whole
/// pass is laid again while hubs are too close.
const MOST_HUBS: usize = 512;

/// How a hub is squeezed to fit the room it has along its roads: the most the far mouths of a
/// leg may be from the centre, the least ground laid beside the junction and the largest kerb
/// radius, each in metres. Each step is tighter than the one before.
const SQUEEZES: [(f64, f64, f64); 8] = [
    (road_hub::FAR_CAP, road_hub::LEAST_GROUND, f64::INFINITY),
    (40.0, 4.0, f64::INFINITY),
    (20.0, 3.0, f64::INFINITY),
    (10.0, road_hub::SQUEEZED_GROUND, f64::INFINITY),
    (0.0, road_hub::SQUEEZED_GROUND, f64::INFINITY),
    (0.0, road_hub::SQUEEZED_GROUND, 2.0),
    (0.0, road_hub::SQUEEZED_GROUND, 1.0),
    (0.0, road_hub::SQUEEZED_GROUND, 0.0),
];

/// Two hubs whose spans along a road overlap.
struct Clash {
    groups: (usize, usize),
    road: usize,
    /// The ways of the two hubs' centres.
    ways: (f64, f64),
    /// By how many metres the spans overlap.
    overlap: f64,
    /// Whether each of the two hubs can be laid by claims instead (a T of side roads that end on
    /// the road).
    claimable: [bool; 2],
}

/// The meetings of one hub sorted into one per road.
#[derive(Debug, PartialEq, Eq)]
struct Repeats {
    /// The first meeting of each road.
    kept: Vec<usize>,
    /// The later meetings of a road already met.
    dropped: Vec<usize>,
    /// The roads that had later meetings, each once, in the order they were first repeated.
    roads: Vec<usize>,
}

/// `meetings` cut to the first of each road (`road_of` gives a meeting's road).
fn split_repeats(meetings: &[usize], road_of: impl Fn(usize) -> usize) -> Repeats {
    let mut repeats = Repeats {
        kept: Vec::new(),
        dropped: Vec::new(),
        roads: Vec::new(),
    };
    let mut seen: Vec<usize> = Vec::new();
    for &meeting in meetings {
        let road = road_of(meeting);
        if !seen.contains(&road) {
            seen.push(road);
            repeats.kept.push(meeting);
        } else {
            repeats.dropped.push(meeting);
            if !repeats.roads.contains(&road) {
                repeats.roads.push(road);
            }
        }
    }
    repeats
}

/// The legs of the hub of the group `g`: the host's two, then those of the roads that end at it or
/// cross it there. A road that ends off the host's middle is left to claims, and told.
fn group_legs(
    preps: &[Prep],
    found: &[Meeting],
    g: &Group,
    out: &mut Junctions,
) -> Result<Vec<LegSpec>, EditError> {
    let host = &preps[g.host];
    let mut legs: Vec<LegSpec> = Vec::new();
    match g.mitre {
        Some(c) => {
            let m = host.centre.mitres[c];
            legs.push(leg_spec(host, g.host, m.way, false, m.tin, m.kerb, false));
            legs.push(leg_spec(host, g.host, m.way, true, m.tout, m.kerb, false));
        }
        None => {
            let t = host.centre.tangent(g.way.clamp(0.0, host.length));
            legs.push(leg_spec(host, g.host, g.way, false, t, 0.0, false));
            legs.push(leg_spec(host, g.host, g.way, true, t, 0.0, false));
        }
    }
    for &fi in &g.arms {
        let m = &found[fi];
        let arm = &preps[m.arm];
        let way = m.way_arm;
        let t = arm.centre.tangent(way.clamp(0.0, arm.length));
        let a = arm.centre.at(way);
        let off = ((g.centre[0] - a[0]) * t[1] - (g.centre[1] - a[1]) * t[0]).abs();
        if off > AT_CENTRE {
            if g.mitre.is_some() {
                return Err(refused(
                    arm,
                    way,
                    format!(
                        "{} starts {off:.1} m from the square corner of {} it leaves: start it exactly at the corner's point",
                        arm.label, host.label
                    ),
                ));
            }
            if !m.arm_ends {
                return Err(refused(
                    arm,
                    way,
                    format!(
                        "{} crosses {} {:.0} m along it but not through its middle ({off:.1} m off): lay the road straight across",
                        arm.label,
                        host.label,
                        g.way.clamp(0.0, host.length)
                    ),
                ));
            }
            out.notes.push(format!(
                    "{} meets {} {:.0} m along it {off:.1} m off its middle: that junction is laid by claims, not as a curved hub (end the road at the middle of {})",
                    arm.label,
                    host.label,
                    g.way.clamp(0.0, host.length),
                    host.label
                ));
            continue;
        }
        if m.arm_ends {
            let end = usize::from(way >= arm.length / 2.0);
            let kerb = arm.mouth[end].unwrap_or_else(|| arm_kerb(arm));
            legs.push(leg_spec(arm, m.arm, way, end == 0, t, kerb, true));
        } else {
            // A road that goes on across is two legs of the hub, with the kerb radius of its
            // first point as a side road has at its start.
            let kerb = arm.mouth[0].unwrap_or(0.0);
            legs.push(leg_spec(arm, m.arm, way, false, t, kerb, true));
            legs.push(leg_spec(arm, m.arm, way, true, t, kerb, true));
        }
    }
    Ok(legs)
}

/// How two junctions next to each other on a road share the `distance` between their centres:
/// the room each has along the road, from its centre. Each has the least it needs (`needs`); of
/// what is left once their far mouths are `CLASH_APART` apart, the first `blend` metres stay
/// free (for the bends from their straight runs into the drawn road) and they halve the rest.
/// Where even the least does not fit, each has its least, and the two clash.
fn shared_room(distance: f64, needs: (f64, f64), blend: f64) -> (f64, f64) {
    let spare = (distance - CLASH_APART - ROOM_SLACK - needs.0 - needs.1 - blend).max(0.0);
    (needs.0 + spare / 2.0, needs.1 + spare / 2.0)
}

/// The metres two junctions' rooms along a road stay short of `CLASH_APART`: the far mouths of
/// junctions on roads drawn bending are where the bent roads' lines cross, a little off where
/// straight legs' would.
const ROOM_SLACK: f64 = 0.5;

/// Shares every road between the hubs that follow one another along it: the legs that face each
/// other are given their room (`shared_room` of the least each needs: its far mouth with the
/// least ground). `centres` and `specs` are the hubs' centres and legs (none for a hub that is
/// not laid). For every leg, how far from the centre its straight run and the bend after it may
/// reach: to where the next hub's room begins.
fn share_room(preps: &[Prep], centres: &[V2], specs: &mut [Vec<LegSpec>]) -> Vec<Vec<f64>> {
    let needs: Vec<Option<Vec<f64>>> = specs
        .iter()
        .zip(centres)
        .map(|(legs, &centre)| {
            if legs.is_empty() {
                return None;
            }
            // (With no room at all, each corner's ground is the least a near junction leaves.)
            let mut tight = legs.clone();
            for leg in &mut tight {
                leg.tight = true;
                leg.room = 0.0;
            }
            Hub::solve(centre, tight, "", 0.0, road_hub::SQUEEZED_GROUND, None)
                .ok()
                .map(|hub| hub.zones.iter().map(|z| z.far).collect())
        })
        .collect();
    let mut limits: Vec<Vec<f64>> = specs
        .iter()
        .map(|legs| vec![f64::INFINITY; legs.len()])
        .collect();
    // The hubs of each road in the order of their ways: (road, way, hub).
    let mut stops: Vec<(usize, f64, usize)> = Vec::new();
    for (hub, legs) in specs.iter().enumerate() {
        if needs[hub].is_none() {
            continue;
        }
        for leg in legs {
            if !stops.iter().any(|s| s.0 == leg.road && s.2 == hub) {
                stops.push((leg.road, leg.way, hub));
            }
        }
    }
    stops.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for pair in stops.windows(2) {
        let ((road, from, a), (other, to, b)) = (pair[0], pair[1]);
        if road != other {
            continue;
        }
        // The leg of the first hub towards the second, and the second's towards the first.
        let leg_of = |hub: usize, forward: bool| {
            specs[hub]
                .iter()
                .position(|l| l.road == road && l.forward == forward)
        };
        let (Some(la), Some(lb)) = (leg_of(a, true), leg_of(b, false)) else {
            continue;
        };
        let (Some(need_a), Some(need_b)) = (&needs[a], &needs[b]) else {
            continue;
        };
        let distance = to - from;
        // (A road drawn straight from the one junction to the other needs no bend between them.)
        let middle = (from + to) / 2.0;
        let along = preps[road].centre.tangent(middle);
        let half = (distance / 2.0 - STRAIGHT_MARGIN).max(0.0);
        let straight = straight_for(&preps[road], middle, true, half, along)
            && straight_for(&preps[road], middle, false, half, along);
        // (Where it is bent, the road's own blend length is what is left free between the rooms.)
        let blend = if straight {
            0.0
        } else {
            f64::from(preps[road].road.blend_length) / 1000.0
        };
        let (room_a, room_b) = shared_room(distance, (need_a[la], need_b[lb]), blend);
        for (hub, leg, room, theirs) in [(a, la, room_a, room_b), (b, lb, room_b, room_a)] {
            let spec = &mut specs[hub][leg];
            spec.room = spec.room.min(room);
            spec.tight = true;
            limits[hub][leg] = distance - theirs;
        }
    }
    limits
}

/// The hubs laid once, each at the squeeze its group is given (the steps of `SQUEEZES`; a group
/// not yet listed has the first), and the hubs that are too near one another along a road.
fn hubs_once(
    preps: &mut [Prep],
    found: &mut Vec<Meeting>,
    ranges: &mut [(f64, f64, f64)],
    out: &mut Junctions,
    squeeze: &mut Vec<usize>,
    work: &RoadWork,
) -> Result<Vec<Clash>, EditError> {
    let mut spans: Vec<(usize, usize, f64, f64, f64)> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    for (k, prep) in preps.iter().enumerate() {
        for (c, m) in prep.centre.mitres.iter().enumerate() {
            groups.push(Group {
                host: k,
                way: m.way,
                mitre: Some(c),
                centre: prep.centre.at(m.way),
                arms: Vec::new(),
            });
        }
    }
    for (fi, m) in found.iter().enumerate() {
        // A road that meets a square corner is not also met along the host's legs (by the same
        // end: a road that leaves the host at a corner and comes back to end on it elsewhere
        // meets it at its other end too).
        let end_of = |m: &Meeting| m.way_arm >= preps[m.arm].length / 2.0;
        // A fork too narrow for a hub is laid by claims (the two roads share a widening
        // carriageway, then part round the gore's nose).
        if m.fork && m.degrees() < road_hub::LEAST_HUB_ANGLE {
            let note = format!(
                "{} forks off {} at {:.0} degrees, {:.0} m along it: that junction is laid by claims, not as a curved hub (a hub needs at least {:.0} degrees)",
                preps[m.arm].label,
                preps[m.host].label,
                m.degrees(),
                m.way_host.clamp(0.0, preps[m.host].length),
                road_hub::LEAST_HUB_ANGLE
            );
            if !out.notes.contains(&note) {
                out.notes.push(note);
            }
            continue;
        }
        if m.corner.is_none()
            && found.iter().any(|o| {
                o.corner.is_some() && o.host == m.host && o.arm == m.arm && end_of(o) == end_of(m)
            })
        {
            continue;
        }
        let at = preps[m.host].centre.at(m.way_host);
        match m.corner {
            Some(c) => {
                if let Some(g) = groups
                    .iter_mut()
                    .find(|g| g.host == m.host && g.mitre == Some(c))
                {
                    g.arms.push(fi);
                }
            }
            None => {
                if let Some(g) = groups.iter_mut().find(|g| {
                    g.host == m.host && g.mitre.is_none() && dist(g.centre, at) <= AT_CENTRE
                }) {
                    g.arms.push(fi);
                } else {
                    groups.push(Group {
                        host: m.host,
                        way: m.way_host,
                        mitre: None,
                        centre: at,
                        arms: vec![fi],
                    });
                }
            }
        }
    }
    // A road found meeting the hub more than once (its line meets the host's twice, or along it) is one leg.
    for g in &mut groups {
        let repeats = split_repeats(&g.arms, |fi| found[fi].arm);
        g.arms = repeats.kept;
        for fi in repeats.dropped {
            found[fi].dup = true;
        }
        // One note for a road, however many extra meetings it had here (and not again when another
        // group of the same place already told it).
        for arm in repeats.roads {
            let note = format!(
                "{} meets {} more than once at the junction at {:.0} m, {:.0} m: it is joined there once, by its first meeting",
                preps[arm].label, preps[g.host].label, g.centre[0], g.centre[1]
            );
            if !out.notes.contains(&note) {
                out.notes.push(note);
            }
        }
    }
    if groups.len() > MOST_HUBS {
        let host = &preps[groups[0].host];
        return Err(refused(
            host,
            groups[0].way,
            format!(
                "the roads meet in {} places that need a hub, more than the {MOST_HUBS} one build lays: join fewer roads, or join them in fewer places",
                groups.len()
            ),
        ));
    }
    squeeze.resize(groups.len(), 0);
    let hubs = groups.len();
    let claimable: Vec<bool> = groups
        .iter()
        .map(|g| g.mitre.is_none() && g.arms.iter().all(|&fi| found[fi].arm_ends))
        .collect();
    // The legs of every hub, and the room each has along its road before the next hub's.
    let mut specs: Vec<Vec<LegSpec>> = Vec::with_capacity(hubs);
    for (gi, g) in groups.iter().enumerate() {
        specs.push(if squeeze[gi] >= SQUEEZES.len() {
            Vec::new()
        } else {
            group_legs(preps, found, g, out)?
        });
    }
    let centres: Vec<V2> = groups.iter().map(|g| g.centre).collect();
    let limits = share_room(preps, &centres, &mut specs);
    for (gi, g) in groups.into_iter().enumerate() {
        work.along(gi, hubs)?;
        if squeeze[gi] >= SQUEEZES.len() {
            out.notes.push(format!(
                "the junction on {} {:.0} m along it is laid by claims, not as a curved hub: another junction is too near for a hub's ground",
                preps[g.host].label,
                g.way.clamp(0.0, preps[g.host].length)
            ));
            continue;
        }
        let (far_cap, least_ground, most_kerb) = SQUEEZES[squeeze[gi]];
        let mut legs = std::mem::take(&mut specs[gi]);
        let crossing = g.arms.iter().any(|&fi| !found[fi].arm_ends);
        let host_label = preps[g.host].label.clone();
        for leg in &mut legs {
            if leg.kerb > most_kerb {
                let spot = preps[g.host].centre.spot(g.way).on(preps[g.host].id);
                out.warnings.push(Warning::new(
                    spot,
                    format!(
                        "the junction on {} {:.0} m along it has its kerb radius of {:.1} m made {most_kerb:.1} m: another junction is too near for more ({})",
                        preps[g.host].label,
                        g.way.clamp(0.0, preps[g.host].length),
                        leg.kerb,
                        spot.say()
                    ),
                ));
            }
            leg.kerb = leg.kerb.min(most_kerb);
        }
        // A junction no hub fits is laid by claims, and told.
        let where_ = format!(
            "the junction on {host_label} {:.0} m along it",
            g.way.clamp(0.0, preps[g.host].length)
        );
        let why_not = std::cell::RefCell::new(String::new());
        let hub_spot = preps[g.host].centre.spot(g.way).on(preps[g.host].id);
        let solve_with =
            |cap: f64, ground: f64, curves: Option<Vec<road_hub::LegCurve>>| match Hub::solve(
                g.centre,
                legs.clone(),
                &host_label,
                cap.min(far_cap),
                ground,
                curves,
            ) {
                Ok(hub) => Ok(Some(hub)),
                Err(e) if g.mitre.is_none() && !crossing => {
                    *why_not.borrow_mut() = e.0;
                    Ok(None)
                }
                Err(e) => Err(e.or_at(hub_spot)),
            };
        let solve = |cap: f64, curves: Option<Vec<road_hub::LegCurve>>| {
            solve_with(cap, least_ground, curves)
        };
        let Some(mut hub) = solve(FAR_CAP, None)? else {
            out.notes.push(format!(
                "{where_} is laid by claims, not as a curved hub: {}",
                why_not.borrow()
            ));
            continue;
        };
        // Where the drawn roads bend inside the hub's reach, the road, the verge and the kerb are
        // laid on straight legs (the centre lines are made straight for that far and blended into
        // the drawn curve), and the ground beyond follows the bending roads out to its full width:
        // the lines of two legs meet where the bent roads' lines cross.
        let narrowed = hub_is_crooked(preps, &hub);
        if narrowed {
            let Some(narrow) = solve(BENT_FAR_CAP, None)? else {
                out.notes.push(format!(
                    "{where_} is laid by claims, not as a curved hub: the bent roads leave no room for it ({})",
                    why_not.borrow()
                ));
                continue;
            };
            // Where the roads cannot be made straight (a point of the line or a bend's arc is in the
            // way) the hub is laid on the roads as drawn: its kerb arcs are tangent to their curved edges.
            let straight = match straighten_legs(preps, &narrow, &limits[gi]) {
                Ok(()) => true,
                // A square corner and a crossing need their roads straight.
                Err(why) if g.mitre.is_some() || crossing => return Err(why),
                Err(_) => false,
            };
            // A bend's arc inside the hub's reach is laid by claims: the hub needs the roads
            // smooth there.
            if !straight && arc_in_reach(preps, &narrow) {
                out.notes.push(format!(
                    "{where_} is laid by claims, not as a curved hub: a bend with a radius under {LEAST_HUB_BEND:.0} m is within {BENT_HUB_REACH:.0} m of it"
                ));
                continue;
            }
            let curves = curves_of(preps, &narrow);
            // The ground beyond the road follows the bending roads out as far as their lines meet:
            // where they do not, less ground is laid, down to the least the squeeze allows.
            let mut bent = None;
            let squeezed = (0.0, road_hub::SQUEEZED_GROUND.min(least_ground));
            let tries = if straight {
                vec![
                    (FAR_CAP, least_ground),
                    (BENT_FAR_CAP, least_ground),
                    squeezed,
                ]
            } else {
                vec![squeezed]
            };
            for (cap, ground) in tries {
                bent = solve_with(cap, ground, Some(curves.clone()))?;
                // On roads that stay bent, a corner whose lines meet far out has faces too long to
                // lay: that junction goes by claims.
                if !straight
                    && let Some(h) = &bent
                    && h.zones.iter().any(|z| z.far > BENT_HUB_REACH)
                {
                    *why_not.borrow_mut() = format!(
                        "the roads bend away from each other, so the corner's lines meet more than {BENT_HUB_REACH:.0} m out"
                    );
                    bent = None;
                }
                if bent.is_some() {
                    break;
                }
            }
            let Some(bent) = bent else {
                out.notes.push(format!(
                    "{where_} is laid by claims, not as a curved hub: the roads' bends leave no room for it ({})",
                    why_not.borrow()
                ));
                continue;
            };
            hub = bent;
        }
        let bent = narrowed;
        let far = hub.zones.iter().map(|z| z.far).fold(0.0, f64::max);
        let mut refs = Vec::with_capacity(hub.legs.len());
        for (leg, z) in hub.legs.iter().zip(&hub.zones) {
            let plan = &mut out.plans[leg.road];
            refs.push((leg.road, plan.legs.len()));
            plan.legs.push(LegZone {
                way: leg.way,
                forward: leg.forward,
                near: z.near,
                far: z.far,
                inside: z.inside,
                ground: z.ground,
                slope: z.slope,
                levels: z.levels.clone(),
                uneven: hub.uneven,
            });
        }
        // The host's two legs, and the two of a road that crosses: the stretch between their near
        // mouths is the hub's. A side road's leg starts at its near mouth.
        let mut roads: Vec<usize> = vec![g.host];
        for (leg, z) in hub.legs.iter().zip(&hub.zones).skip(2) {
            let through = hub.legs.iter().filter(|l| l.road == leg.road).count() == 2;
            let range = &mut ranges[leg.road];
            if through {
                let (from, to) = if leg.forward {
                    (leg.way + z.near, range.1)
                } else {
                    (range.0, leg.way - z.near)
                };
                if to - from < LEAST_LEG {
                    return Err(refused(
                        &preps[leg.road],
                        leg.way,
                        format!(
                            "{} is too short beyond the junction it crosses: its {:.0} m next to the junction belong to it",
                            preps[leg.road].label, z.near
                        ),
                    ));
                }
            } else if leg.forward {
                range.0 = range.0.max(leg.way + z.near);
            } else {
                range.1 = range.1.min(leg.way - z.near);
            }
            if !through && range.1 - range.0 < LEAST_LEG {
                return Err(refused(
                    &preps[leg.road],
                    leg.way,
                    format!(
                        "{} is too short for the junction it leaves: its first {:.0} m belong to the junction",
                        preps[leg.road].label, z.near
                    ),
                ));
            }
            if !roads.contains(&leg.road) {
                roads.push(leg.road);
            }
        }
        for &road in &roads {
            let (back, forward) = hub
                .legs
                .iter()
                .zip(&hub.zones)
                .filter(|(l, _)| l.road == road)
                .fold((None, None), |(b, f), (l, z)| {
                    if l.forward {
                        (b, Some(z.near))
                    } else {
                        (Some(z.near), f)
                    }
                });
            if let (Some(back), Some(forward)) = (back, forward) {
                let way = hub
                    .legs
                    .iter()
                    .find(|l| l.road == road)
                    .map_or(0.0, |l| l.way);
                out.plans[road].gaps.push((way - back, way + forward));
            }
        }
        for &road in &roads {
            // What the junction takes of a road, for what is tied to it (a wall stops short of it).
            let way = hub
                .legs
                .iter()
                .find(|l| l.road == road)
                .map_or(0.0, |l| l.way);
            let reach = hub
                .legs
                .iter()
                .zip(&hub.zones)
                .filter(|(l, _)| l.road == road)
                .map(|(_, z)| z.far)
                .fold(0.0, f64::max);
            out.plans[road].mouths.push((way, reach));
        }
        for &fi in &g.arms {
            if hub.legs.iter().any(|l| l.road == found[fi].arm && l.arm) {
                found[fi].hub = true;
                found[fi].zone = far;
            }
        }
        // (Where a junction near cut a corner's ground back unevenly, the ground beyond is parted
        // the same way, on straight legs too.)
        if bent || hub.uneven {
            for (index, (leg, z)) in hub.legs.iter().zip(&hub.zones).enumerate() {
                for side in 0..2 {
                    if z.inside[side] {
                        let widths = parting_widths(preps, &hub, index, side);
                        // The ground widens as the legs part: it is cut across every step of the
                        // widths until it is as wide as the junction laid it, so that no face of
                        // it is too long.
                        let full = leg.half + leg.reach[side][road_hub::LINES - 1];
                        // (No cut of it in the room of the next junction along the road, whose
                        // own cuts are there.)
                        let free = limits[gi][index];
                        for &(d, width) in widths.iter().take_while(|w| w.0 < free) {
                            out.plans[leg.road].cuts.push(if leg.forward {
                                leg.way + d
                            } else {
                                leg.way - d
                            });
                            if width >= full {
                                break;
                            }
                        }
                        out.plans[leg.road].partings.push(Parting {
                            way: leg.way,
                            forward: leg.forward,
                            side,
                            widths,
                        });
                    }
                }
            }
        }
        for road in roads_of(&hub) {
            let reach = |forward: bool| {
                hub.legs
                    .iter()
                    .zip(&hub.zones)
                    .filter(|(l, _)| l.road == road && l.forward == forward)
                    .map(|(_, z)| z.far)
                    .fold(0.0, f64::max)
            };
            let way = hub
                .legs
                .iter()
                .find(|l| l.road == road)
                .map_or(0.0, |l| l.way);
            // (A road made straight for the hub is blended back into its drawn curve beyond the
            // straight run: the blend keeps out of the next hub's room by itself.)
            spans.push((gi, road, way, way - reach(false), way + reach(true)));
        }
        // The roads that meet here differ in having sidewalks: the kerb comes down round the corner.
        let (mut with, mut without): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for road in roads_of(&hub) {
            let way = hub
                .legs
                .iter()
                .find(|l| l.road == road)
                .map_or(0.0, |l| l.way)
                .clamp(0.0, preps[road].length);
            let cross = preps[road].sections.at(way, way);
            let list = if cross.sides.iter().any(|s| s.present) {
                &mut with
            } else {
                &mut without
            };
            list.push(preps[road].label.clone());
        }
        if !with.is_empty() && !without.is_empty() {
            out.notes.push(format!(
                "{where_}: {} has sidewalks and {} has none, so the kerb and the sidewalk follow the corners and come down in a ramp at its mouth (start a section with sidewalks on {} to carry them along it)",
                with.join(", "),
                without.join(", "),
                without.join(", ")
            ));
        }
        out.hubs.push(HubPlan { hub, refs });
    }
    found.retain(|m| !m.dup);
    let mut clashes: Vec<Clash> = Vec::new();
    for (a, x) in spans.iter().enumerate() {
        for y in &spans[a + 1..] {
            if x.0 == y.0 || x.1 != y.1 {
                continue;
            }
            let overlap = x.4.min(y.4) - x.3.max(y.3) + CLASH_APART;
            if overlap > CLASH_LEAST {
                let (first, second) = if x.2 <= y.2 { (x, y) } else { (y, x) };
                clashes.push(Clash {
                    groups: (x.0, y.0),
                    road: x.1,
                    ways: (first.2, second.2),
                    overlap,
                    claimable: [claimable[x.0], claimable[y.0]],
                });
            }
        }
    }
    Ok(clashes)
}

/// How far apart two hubs' spans along a road are to be, in metres: the cuts across the road at
/// their far mouths must not be on one another.
const CLASH_APART: f64 = 4.0;

/// The least overlap of two hubs' spans along a road that is one, in metres.
const CLASH_LEAST: f64 = 1.0e-3;

/// The roads a hub's legs are along, each once.
fn roads_of(hub: &Hub) -> Vec<usize> {
    let mut roads: Vec<usize> = Vec::new();
    for l in &hub.legs {
        if !roads.contains(&l.road) {
            roads.push(l.road);
        }
    }
    roads
}

/// How far beyond a leg's far mouth its ground is laid as the junction's own, in metres.
const HUB_MARGIN: f64 = 90.0;
/// How far from straight a leg may run, as one minus the cosine of the angle (a leg a metre off over
/// 30 m is within it).
const STRAIGHT_TOLERANCE: f64 = 1.0e-5;
/// How far beyond a hub's reach its legs are made straight, in metres (the direction is measured
/// over a window).
const STRAIGHT_MARGIN: f64 = 2.0;
/// The least a side road has left to lay beside a junction, in metres.
const LEAST_LEG: f64 = 2.0;

/// The metres between two points of a mouth's kerb arc.
const ARC_STEP: f64 = 1.0;
/// The most times the faces are looked at again for the points a split made.
const REPAIR_PASSES: usize = 4;
/// How far from a straight line the host's edge may be, in metres, to be taken as straight.
const CHAIN_TOLERANCE: f64 = 0.002;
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

/// A side road's edge where it leaves the host's edge, with what the corner's arc is fitted to.
struct Corner<'a> {
    /// A point of the arm's edge, and the direction along it away from the host.
    arm_edge: V2,
    out: V2,
    /// The direction the host's edge runs from the corner towards this side of the arm.
    toward: V2,
    /// Where the arm's edge meets the host's edge.
    x: V2,
    /// The host's edge on the corner's side, as sampled along it, and the sample the corner is on.
    edge: &'a [(f64, V2)],
    /// How far along the arm's edge, each way, the fillet's centre is looked for.
    reach: f64,
    seg: usize,
    /// The side of the host that edge is on (1 for the positive offsets).
    lateral: f64,
    host: &'a Prep,
}

/// The arc that rounds a corner: its centre, where it touches the arm's edge, the host's edge from
/// the corner to where the arc touches it (the corner first), and the arc's distance from the centre
/// at the host's edge.
struct Fillet {
    centre: V2,
    on_arm: V2,
    chain: Vec<V2>,
    radius_host: f64,
}

impl Corner<'_> {
    /// The circle of `radius` tangent to the arm's edge and to the host's edge, which may be
    /// curved: its centre is where the arm's edge pushed out by the radius meets the host's edge
    /// pushed out by it, nearest the corner.
    fn fit(&self, radius: f64) -> Option<Fillet> {
        let inward = {
            let along = self.toward[0] * self.out[0] + self.toward[1] * self.out[1];
            unit_of([
                self.toward[0] - self.out[0] * along,
                self.toward[1] - self.out[1] * along,
            ])
        };
        let from = [
            self.arm_edge[0] + inward[0] * radius - self.out[0] * self.reach,
            self.arm_edge[1] + inward[1] * radius - self.out[1] * self.reach,
        ];
        let to = [
            self.arm_edge[0] + inward[0] * radius + self.out[0] * self.reach,
            self.arm_edge[1] + inward[1] * radius + self.out[1] * self.reach,
        ];
        // The host's edge pushed out (away from the host) by the radius, vertex by vertex.
        let pushed: Vec<V2> = self
            .edge
            .iter()
            .map(|&(w, p)| {
                let n = side_of(self.host.centre.tangent(w));
                [
                    p[0] + n[0] * self.lateral * radius,
                    p[1] + n[1] * self.lateral * radius,
                ]
            })
            .collect();
        // The run of the host's edge from the corner toward the arm's side, as indices.
        let forward = {
            let d = sub(self.edge[self.seg + 1].1, self.edge[self.seg].1);
            d[0] * self.toward[0] + d[1] * self.toward[1] >= 0.0
        };
        let mut best: Option<(f64, V2, usize, f64)> = None;
        for k in 0..pushed.len() - 1 {
            let Some((_, u)) = segments_meet(from, to, pushed[k], pushed[k + 1]) else {
                continue;
            };
            let c = [
                pushed[k][0] + (pushed[k + 1][0] - pushed[k][0]) * u,
                pushed[k][1] + (pushed[k + 1][1] - pushed[k][1]) * u,
            ];
            // The centre lies on the corner's side: out of the host along the arm's edge, and
            // from the corner toward the arm.
            let ahead = (c[0] - self.x[0]) * self.toward[0] + (c[1] - self.x[1]) * self.toward[1];
            let beyond = (c[0] - self.x[0]) * self.out[0] + (c[1] - self.x[1]) * self.out[1];
            if ahead < -1.0e-9 || beyond < -1.0e-9 {
                continue;
            }
            let d = dist(c, self.x);
            if best.is_none_or(|(b, ..)| d < b) {
                best = Some((d, c, k, u));
            }
        }
        let (_, centre, k, u) = best?;
        let a = self.edge[k].1;
        let b = self.edge[k + 1].1;
        let foot = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
        let radius_host = dist(centre, foot);
        // The host's edge from the corner's sample to the foot, in the order it is walked.
        let mut chain = vec![self.x];
        if forward && k > self.seg {
            chain.extend(self.edge[self.seg + 1..=k].iter().map(|&(_, p)| p));
        } else if !forward && k < self.seg {
            chain.extend(self.edge[k + 1..=self.seg].iter().rev().map(|&(_, p)| p));
        }
        chain.push(foot);
        Some(Fillet {
            centre,
            on_arm: [
                centre[0] - inward[0] * radius,
                centre[1] - inward[1] * radius,
            ],
            chain,
            radius_host,
        })
    }

    /// The largest radius, at most `radius`, a circle can have here, to a few centimetres.
    fn largest(&self, radius: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, radius);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if self.fit(mid).is_some() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo * 10.0).floor() / 10.0
    }
}

/// The faces of a mouth's road and the quads of its verge.
type MouthFaces = (Vec<MouthFace>, Vec<[V2; 4]>);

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
    // How far along the arm's edge the host's edge is looked for: the arm of a fork meets the edge
    // of the host far from where it starts.
    // A wide arc touches both edges farther from the corner (at the radius over the tangent of
    // half the angle), so the looking reaches that much farther.
    let sine = m.sine.clamp(1.0e-3, 1.0);
    let angle = portable::atan2(sine, (1.0 - sine * sine).sqrt());
    let arc_reach = radius / portable::tan(angle / 2.0);
    // (Where the corner is wide the arc's tangent points are that far beyond where the edges meet.)
    let reach = MOUTH_REACH.max(m.zone) + (arc_reach * 1.25 - 10.0).max(0.0);
    // The host's edges, both sides, as polylines along it.
    let from = (m.way_host - reach - m.zone).max(0.0);
    let to = (m.way_host + reach + m.zone).min(host.length);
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
    let mut out_faces: Vec<MouthFace> = Vec::new();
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
            (0.0, [base[0] - out[0] * reach, base[1] - out[1] * reach]),
            (1.0, [base[0] + out[0] * reach, base[1] + out[1] * reach]),
        ];
        // Where the arm's edge meets the host's edges: the one farthest out along the arm.
        let mut best: Option<(f64, V2, V2, usize, usize)> = None;
        for (e, edge) in edges.iter().enumerate() {
            for (k, w) in edge.windows(2).enumerate() {
                if let Some((t, u)) = segments_meet(ray[0].1, ray[1].1, w[0].1, w[1].1) {
                    let along = t * 2.0 * reach;
                    if best.is_none_or(|(b, ..)| along > b) {
                        let d = sub(w[1].1, w[0].1);
                        let at = [w[0].1[0] + d[0] * u, w[0].1[1] + d[1] * u];
                        best = Some((along, at, unit_of(d), e, k));
                    }
                }
            }
        }
        let Some((_, x, along_host, e, seg)) = best else {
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
        let corner = Corner {
            arm_edge: base,
            out,
            toward,
            x,
            edge: &edges[e],
            reach,
            seg,
            lateral: [1.0, -1.0][e],
            host,
        };
        let Some(fillet) = corner.fit(radius) else {
            let largest = corner.largest(radius);
            return Err(refused(
                arm,
                m.way_arm,
                format!(
                    "{} leaves {} {:.0} m along it with a kerb radius of {radius:.1} m: no arc of that radius is tangent to both the side road's edge and the host's edge here ({}): the largest that fits is {largest:.1} m, make it that or smaller",
                    arm.label,
                    host.label,
                    m.way_host.clamp(0.0, host.length),
                    if largest > 0.0 {
                        "the host's edge ends or bends away first"
                    } else {
                        "the roads do not meet at an angle a corner can be rounded at"
                    }
                ),
            ));
        };
        let Fillet {
            centre,
            on_arm,
            chain,
            radius_host,
        } = fillet;
        let on_host = chain[chain.len() - 1];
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
                    chain[chain.len() - 1]
                } else if k == steps {
                    on_arm
                } else {
                    let angle = first + sweep * k as f64 / steps as f64;
                    let r = radius_host + (radius - radius_host) * k as f64 / steps as f64;
                    [
                        centre[0] + r * portable::cos(angle),
                        centre[1] + r * portable::sin(angle),
                    ]
                }
            })
            .collect();
        // The road surface is laid as a strip of faces from the host's edge (the corner's side of
        // it, up to where the arc touches it) and from the arm's edge to the arc, a half along each.
        let edge = simplified(&chain, CHAIN_TOLERANCE);
        let faces = road_mouth::halves(&edge, &arc);
        // (Where the arc starts by turning back along the edge, a face is turned the other way
        // round and lies on the ones beside it: it is left out.)
        let net: f64 = faces.iter().map(|f| road_mouth::ring_area(&f.ring)).sum();
        out_faces.extend(
            faces
                .into_iter()
                .filter(|f| road_mouth::ring_area(&f.ring) * net > 0.0),
        );
        // The verge wraps the arc at its full width where the arc is wider than the verge.
        if radius > verge {
            let k = (radius - verge) / radius;
            let in_from = |p: V2| {
                [
                    centre[0] + (p[0] - centre[0]) * k,
                    centre[1] + (p[1] - centre[1]) * k,
                ]
            };
            for pair in arc.windows(2) {
                verge_quads.push([pair[0], pair[1], in_from(pair[0]), in_from(pair[1])]);
            }
        }
    }
    Ok((out_faces, verge_quads))
}

/// The points of the line `points` that matter to its shape within `tolerance` metres (the ends and
/// every point the line bends at).
fn simplified(points: &[V2], tolerance: f64) -> Vec<V2> {
    let (first, last) = (points[0], points[points.len() - 1]);
    if points.len() <= 2 {
        return points.to_vec();
    }
    let along = unit_of(sub(last, first));
    let far = points[1..points.len() - 1]
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let d = sub(*p, first);
            (k + 1, (d[0] * along[1] - d[1] * along[0]).abs())
        })
        .fold((0, 0.0), |best, c| if c.1 > best.1 { c } else { best });
    if far.1 <= tolerance {
        return vec![first, last];
    }
    let mut head = simplified(&points[..=far.0], tolerance);
    let tail = simplified(&points[far.0..], tolerance);
    head.extend_from_slice(&tail[1..]);
    head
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
    for &(_, p) in arm_line.iter().filter(|(w, _)| *w >= from && *w <= to) {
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
fn level_at(prep: &Prep, zones: &[Zone], base: f64) -> Result<Profile, EditError> {
    let eased = prep.profile.eased;
    // With bumps the profile's own slopes are kept at the knots that stay (the stretch's shape is
    // theirs), and the zones are level; without, they are worked out again from the knots.
    let mut knots: Vec<(f64, f64, f64)> = prep
        .profile
        .knots
        .iter()
        .zip(prep.profile.knot_slopes())
        .map(|(k, s)| (k.0, k.1, *s))
        .collect();
    let flat = knots.len() == 1;
    let inside = |w: f64| zones.iter().any(|z| (w - z.way).abs() < z.half);
    let last = prep.length;
    for k in &knots {
        let silent = k.0 <= 1.0e-6 || k.0 >= last - 1.0e-6;
        if inside(k.0)
            && !silent
            && zones
                .iter()
                .any(|z| (k.0 - z.way).abs() < z.half && (k.1 - z.height_at(k.0)).abs() > LEVEL)
        {
            return Err(refused(
                prep,
                k.0,
                format!(
                    "{}: a point {:.0} m along it fixes a height of {:.2} m where it meets another road, which is at {:.2} m there: take the height off the point or move it",
                    prep.label,
                    k.0,
                    k.1 - base,
                    zones
                        .iter()
                        .find(|z| (k.0 - z.way).abs() < z.half)
                        .map_or(0.0, |z| z.height_at(k.0))
                        - base
                ),
            ));
        }
    }
    knots.retain(|k| !inside(k.0));
    if flat {
        // A road with no height fixed is level at the flat height except at its junctions.
        knots.clear();
        for w in [0.0, last] {
            if !inside(w) {
                knots.push((w, base, 0.0));
            }
        }
    }
    for z in zones {
        if z.ramp.is_empty() {
            knots.push((z.way - z.half, z.height, 0.0));
            knots.push((z.way + z.half, z.height, 0.0));
        } else {
            knots.extend(z.ramp.iter().copied());
        }
    }
    knots.sort_by(|a, b| a.0.total_cmp(&b.0));
    knots.dedup_by(|b, a| {
        if (b.0 - a.0).abs() < 1.0e-6 {
            (a.1, a.2) = (b.1, b.2);
            true
        } else {
            false
        }
    });
    Ok(if eased {
        let slopes = knots.iter().map(|k| k.2).collect();
        Profile::with_slopes(knots.iter().map(|k| (k.0, k.1)).collect(), slopes)
    } else {
        Profile::new(knots.iter().map(|k| (k.0, k.1)).collect())
    })
}

/// The stretch of an arm a junction takes: its way, half the length, and the height the arm has
/// there. When the host is not level over the junction `ramp` has the arm's knots over the stretch
/// (way, height, slope): the arm lies on the host's surface.
struct Zone {
    way: f64,
    half: f64,
    height: f64,
    ramp: Vec<(f64, f64, f64)>,
}

impl Zone {
    /// The height the arm has over the stretch at `w` (linear between the ramp's knots).
    fn height_at(&self, w: f64) -> f64 {
        let at = self.ramp.partition_point(|k| k.0 <= w);
        match (at.checked_sub(1).map(|i| self.ramp[i]), self.ramp.get(at)) {
            (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * (w - a.0) / (b.0 - a.0),
            (Some(a), _) => a.1,
            (None, Some(b)) => b.1,
            (None, None) => self.height,
        }
    }
}

/// The knots of arm `arm` over the stretch a junction with `host` takes: its heights are the
/// host's surface at the arm's places, so that the arm's middle meets the host's faces and runs
/// with the host's grade across it. Where the host's surface bends faster than knots a `RAMP_STEP`
/// apart can follow, the knots are kept and a warning (with the most the faces are off, and the
/// mending of the host's heights its place offers) goes to `warnings`.
fn ramp_on_host(
    arm: &Prep,
    host: &Prep,
    m: &Meeting,
    warnings: &mut Vec<Warning>,
) -> Vec<(f64, f64, f64)> {
    const EPS: f64 = 0.25;
    let surface = Surface::of(host, m.way_host);
    let at = |w: f64| surface.at(arm.centre.at(w.clamp(0.0, arm.length)));
    let slope = |w: f64| (at(w + EPS) - at(w - EPS)) / (2.0 * EPS);
    let n = ((2.0 * m.zone) / RAMP_STEP).ceil().max(1.0) as usize;
    let step = 2.0 * m.zone / n as f64;
    let knots: Vec<(f64, f64, f64)> = (0..=n)
        .map(|k| {
            let w = m.way_arm - m.zone + step * k as f64;
            (w, at(w), slope(w))
        })
        .collect();
    let mut worst = 0.0_f64;
    for pair in knots.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dx = b.0 - a.0;
        let mid = a.0 + dx / 2.0;
        let cubic = (a.1 + b.1) / 2.0 + (a.2 - b.2) * dx / 8.0;
        worst = worst.max((cubic - at(mid)).abs());
    }
    if worst > MOST_SAG_ON_HOST {
        let way = m.way_host.clamp(0.0, host.length);
        // (The place carries the trouble it is, for the editor to offer its mending.)
        let spot = host
            .centre
            .spot(m.way_host)
            .on(host.id)
            .with_height(HeightTrouble::Uneven {
                zone_mm: (m.zone * 1000.0).round() as u32,
            });
        warnings.push(Warning::new(
            spot,
            format!(
                "{} bends in its height too sharply where {} meets it {way:.0} m along it: the junction's faces are up to {worst:.2} m off its surface (at most {MOST_SAG_ON_HOST} m is smooth): ease the heights near there (a longer Reach on the points that fix them) ({}, {})",
                host.label,
                arm.label,
                host.label,
                spot.say()
            ),
        ));
    }
    knots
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
                for (_, way, _) in crossings(&across, &edge) {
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
                for (w, _, _) in crossings(&line, &edge) {
                    out.push(w);
                }
            }
        }
    }
    // The meeting of the other road's middle with the target's edges.
    for (own_kind, own_sign) in [(0, -1.0), (0, 1.0), (1, -1.0), (1, 1.0)] {
        let line = offset_line(target, &own, own_sign, own_kind);
        for (w, _, _) in crossings(&line, &theirs) {
            out.push(w);
        }
    }
    out
}

/// Where the polyline of a road comes nearer another road than their roads' widths without it
/// being a junction: one warning for each stretch of it, at the place the stretch begins.
fn check_apart(
    preps: &[Prep],
    found: &[Meeting],
    ranges: &[(f64, f64, f64)],
    work: &RoadWork,
    warnings: &mut Vec<Warning>,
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
            // The stretch being walked: where it began, and the nearest the roads come in it (the
            // distance and the room the roads need).
            let mut stretch: Option<(f64, f64, f64)> = None;
            let mut told = |stretch: &mut Option<(f64, f64, f64)>| {
                if let Some((w, d, need)) = stretch.take() {
                    warnings.push(
                        warned(
                            &preps[arm],
                            w,
                            format!(
                                "{} runs along {}: from {:.0} m along it the roads are down to {d:.1} m apart (their roads need {need:.1} m between their middles): their faces overlap, move a road or make a junction where they meet",
                                preps[arm].label,
                                preps[host].label,
                                w.clamp(0.0, preps[arm].length),
                            ),
                        )
                        .because(Cause::RoadsTooNear),
                    );
                }
            };
            for (k, &(w, p)) in lines[arm].iter().step_by(2).enumerate() {
                // Each sample is looked for along the whole of the other road: a long one takes a while.
                work.along(k, lines[arm].len() / 2)?;
                if found.iter().any(|m| {
                    ((m.arm == arm && m.host == host) || (m.arm == host && m.host == arm))
                        && ((m.arm == arm && (w - m.way_arm).abs() < m.zone + 6.0)
                            || (m.host == arm && (w - m.way_host).abs() < m.zone + 6.0))
                }) {
                    told(&mut stretch);
                    continue;
                }
                let (way, d) = nearest(&lines[host], p);
                let wh = claim_road(&preps[host], way);
                let wa = claim_road(&preps[arm], w.clamp(0.0, preps[arm].length));
                if d < wh + wa - 0.5 {
                    stretch = Some(match stretch {
                        None => (w, d, wh + wa),
                        Some((first, nearest_d, need)) if nearest_d <= d => {
                            (first, nearest_d, need)
                        }
                        Some((first, _, _)) => (first, d, wh + wa),
                    });
                } else {
                    told(&mut stretch);
                }
            }
            told(&mut stretch);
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
    /// The picture corners of the faces that show a part of a tile's picture (`junction_patch`),
    /// by face number, ascending; none for the faces the other junction builders lay.
    pub pictures: Vec<(usize, PictureCorners)>,
}

/// How much a band claims the place it is over: ground none, verge something, sidewalk and kerb
/// more (another road's verge does not lie over a sidewalk or a kerb, which come round a junction's
/// corner and must not be cut short by it), road most; water claims nothing. A band meeting another
/// of its own rank is the host's (see `resolve`).
fn rank(band: Band) -> Option<u8> {
    match band {
        Band::Ground => Some(0),
        Band::Verge => Some(1),
        Band::Sidewalk | Band::Kerb => Some(2),
        Band::Road => Some(3),
        Band::Water => None,
    }
}

type P2 = [f64; 2];

/// A face's corners in metres.
/// The opacity of the picture over a face of `look` that a junction lays on its own, from the fade
/// of its strip (the middle of it): none where the look has no picture over.
fn over_opacity(look: Look, fade: road_over::Fade) -> [u8; 4] {
    if look.second_texture == 0 {
        [0; 4]
    } else {
        [fade.middle(); 4]
    }
}

/// The faces cut from a source face (or split at a point on their edge) have the opacity at their
/// corners that the source's would have been at the same places.
fn fade_pieces(
    faces: &mut [(LaidFace, (usize, usize))],
    laid: &[Laid],
    offsets: &[u32],
    points: &[Point],
) {
    let place = |c: u32| {
        let m = metres(points[c as usize]);
        [m[0], m[2]]
    };
    for (face, (road, source)) in faces.iter_mut() {
        let Some(from) = laid[*road].faces.get(*source) else {
            continue;
        };
        let corners = from.corners.map(|c| c + offsets[*road]);
        if face.look.second_texture == 0 || face.corners == corners {
            continue;
        }
        if from.opacity.iter().all(|&o| o == from.opacity[0]) {
            face.opacity = from.opacity;
            continue;
        }
        let shape = corners.map(place);
        let triangle = corners[2] == corners[3];
        face.opacity = face
            .corners
            .map(|c| road_over::interpolated(shape, from.opacity, triangle, place(c)));
    }
}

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
/// triangles, a triangle one), counter-clockwise; empty for a face with no area. With `drawn_only`,
/// only what is drawn: a triangle turned over (it faces down, so the game does not draw it) leaves
/// no polygon.
fn footprint(corners: [u32; 4], points: &[Point], drawn_only: bool) -> Vec<Vec<P2>> {
    let at = |c: u32| -> P2 {
        let m = metres(points[c as usize]);
        [m[0], m[2]]
    };
    // A polygon in the face's own way round is drawn when it goes clockwise on the ground's plane
    // (x right, z down the screen: the faces seen from above).
    let faces_up = |poly: &[P2]| !drawn_only || area2(poly) <= 0.0;
    let ccw = |mut poly: Vec<P2>| -> Vec<P2> {
        if area2(&poly) < 0.0 {
            poly.reverse();
        }
        poly
    };
    let tri = |a: u32, b: u32, c: u32| -> Vec<P2> {
        let poly = vec![at(a), at(b), at(c)];
        if faces_up(&poly) {
            ccw(poly)
        } else {
            Vec::new()
        }
    };
    let keep = |polys: Vec<Vec<P2>>| -> Vec<Vec<P2>> {
        polys
            .into_iter()
            .filter(|p| p.len() >= 3 && area2(p).abs() / 2.0 > LEAST_AREA)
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
        return keep(if distinct.len() == 3 && faces_up(&distinct) {
            vec![ccw(distinct)]
        } else {
            Vec::new()
        });
    }
    if is_convex(&ring) {
        keep(if faces_up(&ring) {
            vec![ccw(ring.to_vec())]
        } else {
            Vec::new()
        })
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
    /// How thin a triangle may be, as its greatest height (over its shortest side) in metres, before
    /// it is no face (its corners are on a line): none unless the stage has corners at junction
    /// mouths. (A long needle with a wide enough base has an area to cover.)
    thin: f64,
}

impl Places {
    fn new(points: Vec<Point>) -> Self {
        let mut places = Self {
            points: Vec::with_capacity(points.len()),
            cells: HashMap::new(),
            exact: HashMap::new(),
            thin: 0.0,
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

    /// The point `point` would give for `p`, if there is one at it or within a hair of it.
    fn peek(&self, p: Point) -> Option<u32> {
        if let Some(&id) = self.exact.get(&p) {
            return Some(id);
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
        best.map(|(_, id)| id)
    }

    /// The point at `p`, or one within a hair of it, or a new one.
    fn point(&mut self, p: Point) -> u32 {
        if let Some(id) = self.peek(p) {
            return id;
        }
        self.add(p)
    }
}

/// The faces of the roads put together (see the module). One road is its own faces as they are.
/// `roads` of the laid ones are roads; the rest are the corners at the junctions' mouths.
pub(super) fn resolve(
    laid: &[Laid],
    hosts: &[Vec<bool>],
    roads: usize,
    patches: usize,
    claimed: bool,
) -> Result<Resolved, EditError> {
    if laid.len() == 1 {
        return Ok(Resolved {
            points: laid[0].points.clone(),
            faces: laid[0].faces.clone(),
            sources: (0..laid[0].faces.len()).map(|f| (0, f)).collect(),
            pictures: Vec::new(),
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
    // Corners at junctions' mouths (claims) are put together with more care than the hubs' faces,
    // which come out as they always did.
    let mouths = patches > 0 || claimed;
    if mouths {
        places.thin = SLIVER;
    }
    // A corner of a mouth's fan within a hair of a point of a road's faces is that point: the edges
    // of the two meet at shared points, with no sliver between.
    let weld: Vec<u32> = {
        let first_patch = offsets.get(roads).copied().unwrap_or(u32::MAX);
        let end_patch = offsets.get(roads + patches).copied().unwrap_or(u32::MAX);
        let mut weld: Vec<u32> = Vec::with_capacity(places.points.len());
        for id in 0..places.points.len() as u32 {
            let m = metres(places.points[id as usize]);
            let (cx, cz) = Places::cell(places.points[id as usize]);
            let mut best: Option<(f64, u32)> = None;
            for x in cx - 1..=cx + 1 {
                for z in cz - 1..=cz + 1 {
                    for &o in places.cells.get(&(x, z)).into_iter().flatten() {
                        // Another point of the roads' faces a hair away, or a road's point near a
                        // corner of a mouth's fan, is the same point (the earliest one).
                        if o >= id {
                            continue;
                        }
                        let q = metres(places.points[o as usize]);
                        let flat = ((q[0] - m[0]).powi(2) + (q[2] - m[2]).powi(2)).sqrt();
                        let height = (q[1] - m[1]).abs();
                        let hair = mouths && flat <= SAME_POINT && height <= SAME_POINT;
                        let fan = mouths
                            && (first_patch..end_patch).contains(&id)
                            && o < first_patch
                            && flat <= WELD
                            && height <= WELD_HEIGHT;
                        if (hair || fan) && best.is_none_or(|(d, _)| flat < d) {
                            best = Some((flat, o));
                        }
                    }
                }
            }
            weld.push(best.map_or(id, |(_, o)| weld[o as usize]));
        }
        weld
    };
    struct Entry {
        road: usize,
        face: usize,
        corners: [u32; 4],
        look: Look,
        band: Band,
        opacity: [u8; 4],
    }
    let entries: Vec<Entry> = laid
        .iter()
        .enumerate()
        .flat_map(|(road, l)| {
            let off = offsets[road];
            let (weld, points) = (&weld, &places.points);
            l.faces.iter().enumerate().map(move |(face, f)| Entry {
                road,
                face,
                corners: welded_corners(f.corners, f.band, off, weld, points),
                look: f.look,
                band: f.band,
                opacity: f.opacity,
            })
        })
        .collect();
    // The index of the faces that claim: by the squares their corners' extent covers.
    // (A claim has the polygons the face covers, those of it that are drawn for ground and verge
    // of a road's own kind, and their extent.)
    let mut claims: Vec<Claim> = Vec::new();
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, e) in entries.iter().enumerate() {
        if rank(e.band).is_none() {
            continue;
        }
        let polys = footprint(e.corners, &places.points, false);
        if polys.is_empty() {
            continue;
        }
        let bb = extent(&polys);
        let id = claims.len();
        let drawn = if matches!(e.band, Band::Ground | Band::Verge) {
            footprint(e.corners, &places.points, true)
        } else {
            Vec::new()
        };
        claims.push((k, polys, drawn, bb));
        for cell in squares(bb) {
            grid.entry(cell).or_default().push(id);
        }
    }
    let first_made = places.points.len();
    // The squares round the faces that were cut: only there can a corner lie in an edge.
    let mut hot: HashSet<(i32, i32)> = HashSet::new();
    let mut out: Sourced = Vec::with_capacity(entries.len());
    for (ek, e) in entries.iter().enumerate() {
        let whole = LaidFace {
            corners: e.corners,
            look: e.look,
            band: e.band,
            opacity: e.opacity,
        };
        let source = (e.road, e.face);
        let Some(my_rank) = rank(e.band) else {
            out.push((whole, source));
            continue;
        };
        let polys = footprint(e.corners, &places.points, false);
        // The claims over the face, and whether the drawn part of the face laying them counts only.
        let mut over: Vec<(usize, bool)> = Vec::new();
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
                    let (k, _, drawn, cb) = &claims[c];
                    let other = &entries[*k];
                    let wins = rank(other.band).is_some_and(|r| {
                        r > my_rank || (r == my_rank && hosts[other.road][e.road])
                    });
                    let by_rank = other.road != e.road && wins;
                    // Ground (and verge) of roads where neither is the other's host (one road's, at a
                    // tight bend or a corner's outer wedge, or the hubs' and the roads') is cut by
                    // the drawn part of the face laid before it.
                    let own_cover = *k < ek
                        && !drawn.is_empty()
                        && other.band == e.band
                        && !hosts[e.road][other.road];
                    if (own_cover || by_rank)
                        && cb[0] <= bb[2]
                        && cb[2] >= bb[0]
                        && cb[1] <= bb[3]
                        && cb[3] >= bb[1]
                        && !over.iter().any(|&(o, _)| o == c)
                    {
                        over.push((c, !by_rank));
                    }
                }
            }
        }
        over.sort_unstable();
        let cut = if over.is_empty() {
            None
        } else {
            let claim_polys: Vec<&Vec<Vec<P2>>> = over
                .iter()
                .map(|&(c, own)| if own { &claims[c].2 } else { &claims[c].1 })
                .collect();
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
                            opacity: e.opacity,
                        },
                        source,
                    ));
                }
            }
        }
    }
    // The points a split makes may lie on edges of faces already looked at: looked at again for them.
    let mut made_from = first_made;
    for _ in 0..if mouths { REPAIR_PASSES } else { 1 } {
        let before = places.points.len();
        let (faces, split) = repair(out, &mut places, made_from, &hot);
        out = faces;
        // (A split makes new edges, too: looked at again while there are any.)
        if !split {
            break;
        }
        made_from = before;
    }
    let first: Vec<usize> = laid
        .iter()
        .scan(0, |sum, l| {
            let at = *sum;
            *sum += l.faces.len();
            Some(at)
        })
        .collect();
    let source_of = |(road, face): (usize, usize)| {
        let e = &entries[first[road] + face];
        (e.corners, e.look)
    };
    // A face folded over itself (two triangles that face opposite ways, at a tight bend) is drawn
    // by its upward triangle only; where a cut or a split has made its triangles faces of their own,
    // the one turned over is left out.
    out.retain(|(f, s)| {
        let [c0, c1, c2, c3] = f.corners.map(|c| {
            let m = metres(places.points[c as usize]);
            [m[0], m[2]]
        });
        let turned_over = c2 == c3 && area2(&[c0, c1, c2]) > TURNED_OVER;
        !(turned_over && f.corners != source_of(*s).0)
    });
    if mouths {
        remesh_road_pieces(&mut out, &source_of, roads, &mut places);
    }
    fade_pieces(&mut out, laid, &offsets, &places.points);
    let (faces, sources) = out.into_iter().unzip();
    Ok(Resolved {
        points: places.points,
        faces,
        sources,
        pictures: Vec::new(),
    })
}

/// A face that claims ground: its index, the polygons it covers, those of them that are drawn, and
/// their extent.
type Claim = (usize, Vec<Vec<P2>>, Vec<Vec<P2>>, [f64; 4]);

/// Twice the area, in square metres, a triangle has before it counts as turned over.
const TURNED_OVER: f64 = 1.0e-9;

/// Faces with the road and face they come from.
type Sourced = Vec<(LaidFace, (usize, usize))>;

/// The road surface that a junction cut (the pieces of faces a claim cut, the splits at points on
/// their edges) and the triangles of the mouths' own corners, laid again where they are thin:
/// each connected set of them is meshed with better angles (`road_retri`), its outline as it was.
/// The pictures of the new triangles run as the faces they lie on did. `source_of` gives the
/// corners and look of a source face as it was laid, `roads` how many of the laid ones are roads
/// (the rest are the corners of the mouths).
fn remesh_road_pieces(
    out: &mut Sourced,
    source_of: &dyn Fn((usize, usize)) -> ([u32; 4], Look),
    roads: usize,
    places: &mut Places,
) {
    // A place's first point stands for every point at it.
    let canon = |places: &Places, id: u32| -> u32 {
        places
            .exact
            .get(&places.points[id as usize])
            .copied()
            .unwrap_or(id)
    };
    let candidate: Vec<bool> = out
        .iter()
        .map(|(f, s)| {
            f.band == Band::Road
                && f.corners[2] == f.corners[3]
                && s.0 < roads
                && f.corners != source_of(*s).0
        })
        .collect();
    // The sets: faces joined across an edge.
    let mut parent: Vec<usize> = (0..out.len()).collect();
    fn root(parent: &mut [usize], mut n: usize) -> usize {
        while parent[n] != n {
            parent[n] = parent[parent[n]];
            n = parent[n];
        }
        n
    }
    // (Pieces of one road's faces are laid by that road's frame; the road is a part of the key.)
    let mut on_edge: HashMap<(usize, u32, u32), usize> = HashMap::new();
    for (n, (f, s)) in out.iter().enumerate() {
        if !candidate[n] {
            continue;
        }
        let ids: [u32; 3] = std::array::from_fn(|k| canon(places, f.corners[k]));
        for k in 0..3 {
            let edge = (
                s.0,
                ids[k].min(ids[(k + 1) % 3]),
                ids[k].max(ids[(k + 1) % 3]),
            );
            if let Some(&m) = on_edge.get(&edge) {
                let (a, b) = (root(&mut parent, n), root(&mut parent, m));
                parent[a] = b;
            } else {
                on_edge.insert(edge, n);
            }
        }
    }
    let mut sets: HashMap<usize, Vec<usize>> = HashMap::new();
    for (n, _) in candidate.iter().enumerate().filter(|(_, c)| **c) {
        let r = root(&mut parent, n);
        sets.entry(r).or_default().push(n);
    }
    let mut sets: Vec<Vec<usize>> = sets.into_values().filter(|s| s.len() > 1).collect();
    sets.sort();
    let mut gone = vec![false; out.len()];
    let mut made: Sourced = Vec::new();
    for set in sets {
        let mut ids: Vec<u32> = Vec::new();
        let mut local: HashMap<u32, usize> = HashMap::new();
        let mut tris: Vec<[usize; 3]> = Vec::with_capacity(set.len());
        for &n in &set {
            let t: [usize; 3] = std::array::from_fn(|k| {
                let id = canon(places, out[n].0.corners[k]);
                *local.entry(id).or_insert_with(|| {
                    ids.push(id);
                    ids.len() - 1
                })
            });
            tris.push(t);
        }
        let points: Vec<[f64; 3]> = ids
            .iter()
            .map(|&id| metres(places.points[id as usize]))
            .collect();
        let Some(frame) = road_frame(places, set.iter().map(|&n| source_of(out[n].1))) else {
            continue;
        };
        let ladder = if set.iter().all(|&n| out[n].0.look.second_texture == 0) {
            road_ladder::ladder(&points, &tris, frame)
        } else {
            None
        };
        if let Some(cells) = ladder {
            for ring in cells {
                let corner: Vec<u32> = ring.iter().map(|&p| ids[p]).collect();
                made.push(ladder_face(places, out, &set, source_of, &corner));
            }
            for &n in &set {
                gone[n] = true;
            }
            continue;
        }
        let Some((new_points, new_tris)) = road_retri::retriangulate(&points, &tris, frame) else {
            continue;
        };
        let mut global: Vec<u32> = ids.clone();
        for p in &new_points[points.len()..] {
            global.push(places.add([fixed(p[0]), fixed(p[1]), fixed(p[2])]));
        }
        for t in &new_tris {
            let corner: [u32; 3] = t.map(|p| global[p]);
            let place: [P2; 3] = corner.map(|id| {
                let m = metres(places.points[id as usize]);
                [m[0], m[2]]
            });
            let centre = [
                (place[0][0] + place[1][0] + place[2][0]) / 3.0,
                (place[0][1] + place[1][1] + place[2][1]) / 3.0,
            ];
            // The old piece the new one lies on: its source face is the one the picture follows.
            let on = set
                .iter()
                .copied()
                .max_by(|&a, &b| {
                    let depth = |n: usize| {
                        let ps: [P2; 3] = std::array::from_fn(|j| {
                            let m = metres(places.points[out[n].0.corners[j] as usize]);
                            [m[0], m[2]]
                        });
                        barycentric(&ps, centre)
                            .into_iter()
                            .fold(f64::INFINITY, f64::min)
                    };
                    depth(a).total_cmp(&depth(b))
                })
                .expect("a set has faces");
            let (face, source) = (&out[on].0, out[on].1);
            // It faces the way the old piece it lies on did.
            let was: [P2; 3] = std::array::from_fn(|j| {
                let m = metres(places.points[out[on].0.corners[j] as usize]);
                [m[0], m[2]]
            });
            let (corner, place) = if area2(&was) * area2(&place) < 0.0 {
                (
                    [corner[0], corner[2], corner[1]],
                    [place[0], place[2], place[1]],
                )
            } else {
                (corner, place)
            };
            let look = picture_along_source(places, source_of(source), centre, place)
                .unwrap_or(face.look.kind & 7);
            made.push((
                LaidFace {
                    corners: [corner[0], corner[1], corner[2], corner[2]],
                    look: Look {
                        kind: (face.look.kind & !7) | look,
                        ..face.look
                    },
                    band: face.band,
                    opacity: face.opacity,
                },
                source,
            ));
        }
        for &n in &set {
            gone[n] = true;
        }
    }
    if made.is_empty() {
        return;
    }
    let mut n = 0;
    out.retain(|_| {
        n += 1;
        !gone[n - 1]
    });
    out.extend(made);
}

/// The face for a cell of a ladder (three or four corners round it) laid on the faces of `set`: it
/// takes the look of the one it lies on, with its picture turned as that one's is.
fn ladder_face(
    places: &Places,
    out: &Sourced,
    set: &[usize],
    source_of: &dyn Fn((usize, usize)) -> ([u32; 4], Look),
    ring: &[u32],
) -> (LaidFace, (usize, usize)) {
    let at = |id: u32| {
        let m = metres(places.points[id as usize]);
        [m[0], m[2]]
    };
    let place: Vec<P2> = ring.iter().map(|&id| at(id)).collect();
    let centre = [
        place.iter().map(|p| p[0]).sum::<f64>() / place.len() as f64,
        place.iter().map(|p| p[1]).sum::<f64>() / place.len() as f64,
    ];
    // The old piece the cell lies on: its source face is the one the picture follows.
    let on = set
        .iter()
        .copied()
        .max_by(|&a, &b| {
            let depth = |n: usize| {
                let ps: [P2; 3] = std::array::from_fn(|j| at(out[n].0.corners[j]));
                barycentric(&ps, centre)
                    .into_iter()
                    .fold(f64::INFINITY, f64::min)
            };
            depth(a).total_cmp(&depth(b))
        })
        .expect("a set has faces");
    let (face, source) = (&out[on].0, out[on].1);
    let corners = if ring.len() == 3 {
        [ring[0], ring[1], ring[2], ring[2]]
    } else {
        [ring[0], ring[1], ring[3], ring[2]]
    };
    let first: [P2; 3] = [
        place[0],
        place[1],
        if ring.len() == 3 { place[2] } else { place[3] },
    ];
    let order = picture_along_source(places, source_of(source), centre, first)
        .unwrap_or(face.look.kind & 7);
    (
        LaidFace {
            corners,
            look: Look {
                kind: (face.look.kind & !7) | order,
                ..face.look
            },
            band: face.band,
            opacity: face.opacity,
        },
        source,
    )
}

/// The frame of the quadrilateral faces `sources` (corners of faces as they were laid): the
/// direction along the road they follow, and their size along and across it. None when they have no
/// quadrilateral.
fn road_frame(
    places: &Places,
    sources: impl Iterator<Item = ([u32; 4], Look)>,
) -> Option<road_retri::Frame> {
    let at = |id: u32| {
        let m = metres(places.points[id as usize]);
        [m[0], m[2]]
    };
    let mut seen: Vec<[u32; 4]> = Vec::new();
    let (mut along, mut size, mut origin) = ([0.0, 0.0], [0.0, 0.0], None);
    let mut count = 0.0;
    for (corners, _) in sources {
        if corners[2] == corners[3] || seen.contains(&corners) {
            continue;
        }
        seen.push(corners);
        // The corners go along the road: 0 and 1 are one rung, 2 and 3 the next.
        let [c0, c1, c2, c3] = corners.map(at);
        let (s0, s1) = (sub(c2, c0), sub(c3, c1));
        let (r0, r1) = (sub(c1, c0), sub(c3, c2));
        let dir = [s0[0] + s1[0], s0[1] + s1[1]];
        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if len < 1.0e-6 {
            continue;
        }
        along[0] += dir[0] / len;
        along[1] += dir[1] / len;
        size[0] += (norm(s0) + norm(s1)) / 2.0;
        size[1] += (norm(r0) + norm(r1)) / 2.0;
        origin.get_or_insert(c0);
        count += 1.0;
    }
    let len = (along[0] * along[0] + along[1] * along[1]).sqrt();
    if count == 0.0 || len < 1.0e-6 {
        return None;
    }
    let size = [size[0] / count, size[1] / count];
    let origin = origin?;
    (size[0] > 1.0e-3 && size[1] > 1.0e-3).then(|| road_retri::Frame {
        origin,
        along: [along[0] / len, along[1] / len],
        size,
    })
}

fn norm(v: V2) -> f64 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

/// The barycentric weights of a place in a triangle seen from above.
fn barycentric(tri: &[P2; 3], at: P2) -> [f64; 3] {
    let d = (tri[1][1] - tri[2][1]) * (tri[0][0] - tri[2][0])
        + (tri[2][0] - tri[1][0]) * (tri[0][1] - tri[2][1]);
    if d.abs() < 1.0e-12 {
        return [-1.0; 3];
    }
    let a = ((tri[1][1] - tri[2][1]) * (at[0] - tri[2][0])
        + (tri[2][0] - tri[1][0]) * (at[1] - tri[2][1]))
        / d;
    let b = ((tri[2][1] - tri[0][1]) * (at[0] - tri[2][0])
        + (tri[0][0] - tri[2][0]) * (at[1] - tri[2][1]))
        / d;
    [a, b, 1.0 - a - b]
}

/// How the picture is turned (the low bits of a look's type) on a triangle with these corners,
/// lying on a source face (its corners and look): as nearly as the eight turns allow, each corner
/// has the place in the picture it would have on the source face.
fn picture_along_source(
    places: &Places,
    (source, look): ([u32; 4], Look),
    centre: P2,
    triangle: [P2; 3],
) -> Option<u8> {
    let at = |id: u32| {
        let m = metres(places.points[id as usize]);
        [m[0], m[2]]
    };
    let halves: Vec<[usize; 3]> = if source[2] == source[3] {
        vec![[0, 1, 2]]
    } else {
        vec![[0, 1, 2], [3, 2, 1]]
    };
    let own = usize::from(look.kind & 7);
    let nearest = |h: &[usize; 3]| {
        let ps: [P2; 3] = std::array::from_fn(|j| at(source[h[j]]));
        barycentric(&ps, centre)
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    };
    let h = halves
        .iter()
        .max_by(|a, b| nearest(a).total_cmp(&nearest(b)))
        .expect("a face has a half");
    let ps: [P2; 3] = std::array::from_fn(|j| at(source[h[j]]));
    // How the source lays its picture on the ground: the picture's place for a step of one metre
    // along x and along z. The new triangle turns its picture so that its own such steps are as
    // nearly the same (up to one size for both axes) as the eight turns allow, whatever part of
    // the source it is.
    let jac = |from: &[P2; 3], to: &[[f64; 2]; 3]| -> Option<[[f64; 2]; 2]> {
        let (a, b) = (sub(from[1], from[0]), sub(from[2], from[0]));
        let det = a[0] * b[1] - a[1] * b[0];
        if det.abs() < 1.0e-12 {
            return None;
        }
        let (u, v) = (sub(to[1], to[0]), sub(to[2], to[0]));
        // The matrix M with M * [a b] = [u v].
        Some([
            [
                (u[0] * b[1] - v[0] * a[1]) / det,
                (-u[0] * b[0] + v[0] * a[0]) / det,
            ],
            [
                (u[1] * b[1] - v[1] * a[1]) / det,
                (-u[1] * b[0] + v[1] * a[0]) / det,
            ],
        ])
    };
    let source_picture: [[f64; 2]; 3] =
        std::array::from_fn(|j| picture_place(PICTURE_CORNER[own * 4 + h[j]]));
    let source_jac = jac(&ps, &source_picture)?;
    let source_det = source_jac[0][0] * source_jac[1][1] - source_jac[0][1] * source_jac[1][0];
    let inverse = [
        [
            source_jac[1][1] / source_det,
            -source_jac[0][1] / source_det,
        ],
        [
            -source_jac[1][0] / source_det,
            source_jac[0][0] / source_det,
        ],
    ];
    let error = |o: usize| -> f64 {
        let to: [[f64; 2]; 3] = std::array::from_fn(|k| picture_place(PICTURE_CORNER[o * 4 + k]));
        let Some(m) = jac(&triangle, &to) else {
            return f64::INFINITY;
        };
        // How far the new triangle's picture is from the source's: m times the source's inverse is
        // a turn and a size when they agree, so the unit matrix after the size is taken out.
        let r = [
            [
                m[0][0] * inverse[0][0] + m[0][1] * inverse[1][0],
                m[0][0] * inverse[0][1] + m[0][1] * inverse[1][1],
            ],
            [
                m[1][0] * inverse[0][0] + m[1][1] * inverse[1][0],
                m[1][0] * inverse[0][1] + m[1][1] * inverse[1][1],
            ],
        ];
        let det = r[0][0] * r[1][1] - r[0][1] * r[1][0];
        if det <= 0.0 {
            return f64::INFINITY;
        }
        let size = det.sqrt();
        (r[0][0] / size - 1.0).powi(2)
            + (r[1][1] / size - 1.0).powi(2)
            + (r[0][1] / size).powi(2)
            + (r[1][0] / size).powi(2)
    };
    let order = (0..8).fold(own, |best, o| {
        if error(o) + 1.0e-9 < error(best) {
            o
        } else {
            best
        }
    });
    Some(order as u8)
}

/// Faces with a corner of another face in the middle of an edge are split at it, so that the faces
/// of two roads that meet share their points along the edge they meet at (no crack where the
/// picture's edges would not agree to the pixel). Only the points of faces that are over something
/// (not the ground's own, which lie any way) and the points a cut made are looked for.
fn repair(
    faces: Sourced,
    places: &mut Places,
    first_made: usize,
    hot: &HashSet<(i32, i32)>,
) -> (Sourced, bool) {
    let mut split = false;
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
    // The faces by the edges they have: a corner that a face on the other side of an edge has as
    // well is not in the middle of that edge (a thin needle's neighbours share its long edges and
    // their corners).
    let edge_key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut sharing: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (n, (f, _)) in faces.iter().enumerate() {
        let k = if f.corners[2] == f.corners[3] { 3 } else { 4 };
        let ring: Vec<u32> = if k == 3 {
            f.corners[..3].to_vec()
        } else {
            vec![f.corners[0], f.corners[1], f.corners[3], f.corners[2]]
        };
        for j in 0..ring.len() {
            sharing
                .entry(edge_key(ring[j], ring[(j + 1) % ring.len()]))
                .or_default()
                .push(n);
        }
    }
    let corners_of: Vec<[u32; 4]> = faces.iter().map(|(f, _)| f.corners).collect();
    let mut out = Vec::with_capacity(faces.len());
    for (number, (face, source)) in faces.into_iter().enumerate() {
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
                            let neighbour_has =
                                sharing.get(&edge_key(ids[j], ids[k])).is_some_and(|users| {
                                    users
                                        .iter()
                                        .any(|&u| u != number && corners_of[u].contains(&id))
                                });
                            if neighbour_has {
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
            split = true;
            for (corners, look) in pieces {
                out.push((
                    LaidFace {
                        corners,
                        look,
                        band: face.band,
                        opacity: face.opacity,
                    },
                    source,
                ));
            }
        } else {
            out.push((face, source));
        }
    }
    (out, split)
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
        for part in &parts {
            keep_thin_part(part, &half, places);
        }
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

/// A thin part of a face (a strip a few centimetres wide between a road's straight edge and the
/// bending edge of the road it meets) has corners that lie nearer than `SNAP` to a point of the
/// roads: put to it they would be one corner and the part would be no face, leaving a hole. The
/// corners the part would lose are made points of their own (before any part of the face is
/// laid, so that the parts beside it find them).
fn keep_thin_part(part: &[Vertex], half: &Half, places: &mut Places) {
    let Half { ms, .. } = half;
    let place = |v: &Vertex| -> Option<Point> {
        if v.id.is_some() || (0..3).any(|j| v.b[j] == 1.0) {
            return None;
        }
        let y: f64 = (0..3).map(|j| v.b[j] * ms[j][1]).sum();
        Some([fixed(v.p[0]), fixed(y), fixed(v.p[1])])
    };
    let mut kept: Vec<Option<u32>> = Vec::with_capacity(part.len());
    for v in part {
        kept.push(match place(v) {
            None => {
                v.id.or_else(|| (0..3).find(|&j| v.b[j] == 1.0).map(|j| half.ids[j]))
            }
            Some(p) => places.peek(p),
        });
    }
    // The corners as laid: a new corner is one of its own, a corner near a point is that point.
    let mut distinct: Vec<Option<u32>> = Vec::new();
    for c in &kept {
        let same = |a: &Option<u32>, b: &Option<u32>| match (a, b) {
            (Some(a), Some(b)) => {
                a == b || places.points[*a as usize] == places.points[*b as usize]
            }
            _ => false,
        };
        if !distinct.iter().any(|d| same(d, c)) {
            distinct.push(*c);
        }
    }
    if distinct.len() >= 3 || poly_area(part) <= LEAST_AREA {
        return;
    }
    // (Only a corner that is put to a point another corner of the part is: the others are put
    // where they were, or the faces beside would find a point a hair off their own.)
    for (k, v) in part.iter().enumerate() {
        let Some(p) = place(v) else { continue };
        let Some(id) = kept[k] else { continue };
        let met = |a: u32, b: u32| a == b || places.points[a as usize] == places.points[b as usize];
        let (at, there) = (metres(p), metres(places.points[id as usize]));
        let off = ((at[0] - there[0]).powi(2) + (at[2] - there[2]).powi(2)).sqrt();
        let clash = kept
            .iter()
            .enumerate()
            .any(|(j, o)| j != k && o.is_some_and(|o| met(o, id)));
        if clash && off > LEAST_OFF && !places.exact.contains_key(&p) {
            places.add(p);
        }
    }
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
    // A triangle whose third corner is within a hair of the line through the other two (a corner
    // on a straight edge) has no area to make a face of.
    let area_of = |places: &Places, a: u32, b: u32, c: u32| -> f64 {
        let area = twice(places, a, b, c) / 2.0;
        let shortest = dist(at(places, a), at(places, b))
            .min(dist(at(places, b), at(places, c)))
            .min(dist(at(places, c), at(places, a)));
        if shortest > 0.0 && 2.0 * area / shortest < places.thin {
            0.0
        } else {
            area
        }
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
        if fan
            .iter()
            .any(|t| area_of(places, corner[t[0]].0, corner[t[1]].0, corner[t[2]].0) < LEAST_AREA)
        {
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
            let clipped = clip_corners(&ids, |a, b, c| area_of(places, a, b, c));
            // A part that cannot be cut into triangles that all have a width, and is small, is a
            // needle too thin to be a face with all the points along its edges: it is left out
            // (a hair of width). A big one keeps the triangles that were found.
            let ring: Vec<V2> = ids.iter().map(|&id| at(places, id)).collect();
            if clipped.len() + 2 < n && area2(&ring).abs() / 2.0 < NEEDLE_AREA {
                return;
            }
            clipped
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

/// For a built stage, how nearly the pictures of the verge and ground faces laid from the world
/// run along the edge of the road they lie against: for each such face
/// that has an edge on a road face's edge (over half a metre of it), the absolute cosines between
/// the picture's right and the directions of such edges (1 along, 0 across), one list for each face.
/// Test support.
#[cfg(test)]
pub(super) fn picture_cosines(built: &super::road_line::Built) -> Vec<Vec<f64>> {
    use super::image::is_drawn;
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

    #[test]
    fn a_refusal_never_asks_for_no_further_distance() {
        use super::blocked_distances as d;
        let t = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(d(14.6, 14.9), t("14.6", "14.9", "0.3"));
        assert_eq!(d(10.3, 20.0), t("10", "20", "10"));
        assert_eq!(d(0.0, 3.5), t("0", "4", "4"));
        assert_eq!(d(14.77, 15.05), t("14.7", "15.1", "0.4"));
        for k in 0..400 {
            let gap = f64::from(k) * 0.137;
            let need = gap + 0.001 + f64::from(k % 7) * 0.31;
            let (g, n, f) = d(gap, need);
            let (g, n, f): (f64, f64, f64) =
                (g.parse().unwrap(), n.parse().unwrap(), f.parse().unwrap());
            assert!(
                g <= gap + 1e-9 && n >= need - 1e-9 && f > 0.0,
                "{gap} {need}"
            );
            assert!((n - g - f).abs() < 1e-6);
        }
    }

    #[test]
    fn two_stretches_of_kerb_that_leave_too_little_standing_between_them_are_one() {
        let fade = |middle: f64, sides: [bool; 2]| Fade {
            middle,
            half: 6.0,
            ramp: FADE,
            sides,
        };
        // 12 m of kerb comes down at each, ramps of 8 m: at 33 m between the middles (33 - 12 - 16)
        // the kerb stands 5 m between the ramps.
        let mut kept = vec![fade(100.0, [true, false]), fade(133.0, [true, false])];
        merge_fades(&mut kept);
        assert_eq!(kept.len(), 2);
        // 22 m between the middles leaves nothing standing: one stretch from the first's start to
        // the last's end (94 to 128).
        let mut one = vec![fade(122.0, [true, false]), fade(100.0, [true, false])];
        merge_fades(&mut one);
        assert_eq!(one.len(), 1);
        assert!((one[0].middle - 111.0).abs() < 1.0e-9 && (one[0].half - 17.0).abs() < 1.0e-9);
        // Stretches of other sides are never one.
        let mut apart = vec![fade(100.0, [true, false]), fade(104.0, [false, true])];
        merge_fades(&mut apart);
        assert_eq!(apart.len(), 2);
    }

    use super::super::check::{course_problem, route};
    use super::super::image::{CHAIN, CourseImage, dword, is_drawn};
    use super::super::lines::{Line, LinePoint, Spec};
    use super::super::road_line::{Built, Road, build, build_stage};
    use super::super::road_sections::{RoadSection, Sides, Sidewalks};
    use super::*;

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
    fn warned_of<'a>(built: &'a Built, with: &str) -> Vec<&'a Warning> {
        built
            .warnings
            .iter()
            .filter(|w| w.message.contains(with))
            .collect()
    }

    #[test]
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
    fn the_ground_beside_a_raised_road_comes_down_to_the_flat_ground_by_a_bank_no_steeper_than_63_degrees()
     {
        // A road 50 m up with 32 m of ground each side: a bank of 50 over 32 m (58 degrees).
        let built = stage(&[lifted_main(50.0)]).unwrap();
        assert_eq!(course_problem(&built.image.pack()), None);
        let low = heights_in(&built, Band::Ground, [100.0, 140.0], [-60.0, 60.0])
            .into_iter()
            .fold(f64::INFINITY, f64::min);
        assert!(
            low.abs() < 1.0e-3,
            "the ground ends {low} m above the flat ground"
        );
        // Past what the bank can come down by, it ends in the air at the steepest bank.
        let built = stage(&[lifted_main(100.0)]).unwrap();
        let low = heights_in(&built, Band::Ground, [100.0, 140.0], [-60.0, 60.0])
            .into_iter()
            .fold(f64::INFINITY, f64::min);
        assert!((low - 36.0).abs() < 0.5, "{low}");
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
    fn a_fork_off_a_road_far_from_the_flat_ground_has_no_step_and_nothing_to_tell() {
        let mut trouble = Vec::new();
        for degrees in [5.0, 10.0, 20.0, 29.0] {
            for lift in [0.0, 8.0, 20.0, -8.0, -40.0] {
                let mut fork = fork_roads(degrees, 0);
                fork[0] = plain(lifted_main(lift));
                let built = stage(&fork);
                // The one cell still open: at 5 degrees, 8 m below the flat ground, the claim
                // cuts leave a sliver 6 cm wide at the gore's nose (two short gaps in the Gaps
                // view, beside the nose, not a step in the ground): it is built and told.
                let open = degrees == 5.0 && lift == -8.0;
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
        let hits = crossings(&a, &b);
        assert_eq!(hits.len(), 1);
        assert!((hits[0].0 - 5.0).abs() < 1.0e-9 && (hits[0].1 - 5.0).abs() < 1.0e-9);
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
    fn a_road_meeting_a_hub_several_times_is_one_leg_and_noted_once() {
        let road = [5, 5, 5, 6, 5, 6];
        let repeats = split_repeats(&[0, 1, 2, 3, 4, 5], |m| road[m]);
        assert_eq!(repeats.kept, [0, 3]);
        assert_eq!(repeats.dropped, [1, 2, 4, 5]);
        assert_eq!(repeats.roads, [5, 6]);
        let once = split_repeats(&[0, 3], |m| road[m]);
        assert!(once.dropped.is_empty() && once.roads.is_empty());
    }

    #[test]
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
        assert!(both.notes.is_empty(), "{:?}", both.notes);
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

    /// The road faces that cover a place: none where the road has a gap.
    fn road_gaps(b: &Built, places: impl Iterator<Item = [f64; 2]>) -> usize {
        places
            .filter(|p| covering(b, Band::Road, p[0], p[1]) == 0)
            .count()
    }

    #[test]
    fn a_side_road_leaving_at_a_shallow_angle_is_a_fork_with_its_gore_nose_rounded() {
        let kerb = 3.0;
        for degrees in [5.0, 10.0, 15.0, 20.0, 35.0] {
            let built =
                stage(&fork_roads(degrees, 3000)).unwrap_or_else(|e| panic!("{degrees}: {}", e.0));
            let what = format!("fork at {degrees} degrees");
            assert_eq!(course_problem(&built.image.pack()), None, "{what}");
            // (Under a hub's least angle the fork is laid by claims, and told so.)
            let told = built
                .notes
                .iter()
                .filter(|n| n.contains("forks off") && n.contains("laid by claims"))
                .count();
            assert_eq!(
                told,
                usize::from(degrees < road_hub::LEAST_HUB_ANGLE),
                "{what}"
            );
            assert_eq!(built.notes.len(), told, "{what}: {:?}", built.notes);
            if told == 0 {
                // (A hub: its own tests look at its corners.)
                assert!(all_overlaps(&built).is_empty(), "{what}: overlaps");
                assert_eq!(cracks_above_ground(&built), 0, "{what}: cracks");
                continue;
            }
            assert_eq!(overlaps(&built, [330.0, 10.0], 60.0), 0, "{what}: overlaps");
            assert!(
                all_overlaps(&built).is_empty(),
                "{what}: overlaps of any band"
            );
            assert_eq!(cracks_above_ground(&built), 0, "{what}: cracks");
            // The host's and the side road's centre lines are road all along.
            let a = f64::from(degrees as f32).to_radians();
            let host = (0..80).map(|k| [270.0 + f64::from(k) * 0.9, 0.0]);
            let arm = (0..70).map(|k| {
                let d = 1.0 + f64::from(k);
                [300.0 + d * portable::cos(a), d * portable::sin(a)]
            });
            assert_eq!(road_gaps(&built, host.chain(arm)), 0, "{what}: gaps");
            // The gore: the edges (host 4 m out, the side road's near edge) cross at the nose, and
            // the road fills the wedge from there up to the arc of the kerb radius.
            let (s, c) = (portable::sin(a), portable::cos(a));
            let t = (4.0 + 4.0 * c) / s;
            let nose = [300.0 + t * c + 4.0 * s, 4.0];
            let apex = kerb / portable::sin(a / 2.0) - kerb;
            let along = |d: f64| {
                [
                    nose[0] + d * portable::cos(a / 2.0),
                    nose[1] + d * portable::sin(a / 2.0),
                ]
            };
            let inside = along(apex * 0.5);
            let beyond = along(apex + 1.0);
            assert!(
                covering(&built, Band::Road, inside[0], inside[1]) >= 1,
                "{what}: the gore is filled up to the arc"
            );
            assert_eq!(
                covering(&built, Band::Road, beyond[0], beyond[1]),
                0,
                "{what}: the gore is open past the arc"
            );
        }
    }

    #[test]
    fn a_side_road_under_the_fork_angle_is_refused_with_the_angle() {
        let why = stage(&fork_roads(4.0, 3000)).expect_err("4 degrees").0;
        assert!(
            why.contains("at 4 degrees") && why.contains("at least 5"),
            "{why}"
        );
    }

    #[test]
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
    fn a_fork_on_the_proof_stages_bent_road_with_sidewalks_is_laid_without_overlaps_or_cracks() {
        let b = stage(&proof_roads()).unwrap();
        assert_eq!(course_problem(&b.image.pack()), None);
        // (The fork leaves at 16 degrees: by claims, and told so.)
        assert_eq!(b.notes.len(), 1, "{:?}", b.notes);
        assert!(b.notes[0].contains("forks off") && b.notes[0].contains("16 degrees"));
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
        // Its roads raised up to 35 m over the flat ground and junctions of every kind: with the
        // land following the roads it is laid (hubs and claims), with more ground than the banks.
        let eased = |land| -> Vec<(Line, Road)> {
            owner_track_roads()
                .into_iter()
                .map(|(l, r)| {
                    let road = Road {
                        land,
                        junctions: crate::stage_edit::road_line::JunctionBuild::Hubs,
                        ..r
                    };
                    (
                        Line {
                            spec: Spec::Road(road),
                            ..l
                        },
                        road,
                    )
                })
                .collect()
        };
        let banked = stage(&eased(crate::stage_edit::road_line::LandBuild::Banked)).unwrap();
        let made = stage(&eased(crate::stage_edit::road_line::LandBuild::Eased)).unwrap();
        assert!(made.image.faces.len() > banked.image.faces.len());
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

    #[test]
    fn two_junctions_share_the_road_between_them_by_their_needs() {
        // 62 m apart on a road that bends between them: 4 m and the slack stay between the far
        // mouths, 8 m for the bends, and they halve the rest.
        let (a, b) = shared_room(62.0, (10.0, 14.0), 8.0);
        assert!(
            (a - 22.75).abs() < 1.0e-9 && (b - 26.75).abs() < 1.0e-9,
            "{a} {b}"
        );
        assert!(a + b + 8.0 + CLASH_APART <= 62.0);
        // On a straight road nothing is kept for bends.
        let (a, b) = shared_room(62.0, (10.0, 14.0), 0.0);
        assert!(
            (a - 26.75).abs() < 1.0e-9 && (b - 30.75).abs() < 1.0e-9,
            "{a} {b}"
        );
        // Too near for even their least: each has its least (and the two clash).
        assert_eq!(shared_room(20.0, (10.0, 14.0), 8.0), (10.0, 14.0));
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

    #[test]
    fn a_roads_blend_length_is_the_room_kept_free_between_two_near_junctions() {
        let (a, b) = (
            shared_room(62.0, (10.0, 14.0), 8.0),
            shared_room(62.0, (10.0, 14.0), 30.0),
        );
        assert!(
            b.0 + b.1 < a.0 + a.1,
            "a longer blend leaves less to the rooms"
        );
        assert!(b.0 + b.1 + 30.0 + CLASH_APART <= 62.0 + 1.0e-9);
    }
}
