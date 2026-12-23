//! The central piece of a junction, as geometry of the plan (in metres).
//!
//! Every road that leaves a junction (an *arm*) ends at a line across it a little before the
//! junction, where its edges, kerbs, sidewalks and verges are clear of its neighbours'. The space
//! between those end lines is one piece, laid here:
//!
//! - Between two arms that are neighbours round the junction (a *sector*) the road's edge runs from
//!   the one end line to the other: along the first arm's edge, round an arc of the corner's radius
//!   (or through the sharp corner where the edges meet), along the second arm's edge. The bands
//!   beside the road (kerb, sidewalk, verge) follow it as strips, each band as far from the edge
//!   as the arms have it, turning from the one arm's widths to the other's round the corner. A
//!   line of a band goes round the corner by an arc of its own where it has the room for one, and
//!   turns in one place where it has not; where that place is far from the line inside it (two
//!   roads that part slowly) the band is laid across from the one road's side to the other's. A
//!   band only one arm has goes round the corner and narrows to nothing at the other arm's edge.
//! - The road's surface is laid arm by arm, between the arm's two edges as two chains of places
//!   zipped together (`zip`): rows across the arm from its end line, no longer than `row`, down
//!   to the nearer tangent point; then the deeper side goes on level with the places of the line
//!   between the arm's two corner points. A fan of triangles runs from each corner point to its
//!   arc, and the *core*, the polygon of the corner points with the places of the lines between
//!   them, is in the middle: one face of up to four corners, else two chains zipped along its
//!   longest side.
//!
//! Two arms that run on from one another (a straight angle between them) have no corner on that
//! side: the edge runs straight between their end lines, through the places level with the
//! corners of the arms' other sides, so that every arm's faces end on lines across it.
//!
//! Faces are four-cornered where the two chains they lie between step alike and three-cornered
//! where one has more places than the other; a four-cornered face bent in at one corner is two
//! triangles. A piece with a face bent in otherwise is refused, and the caller tries end lines
//! further out.
//!
//! Every corner of the piece's rim is a corner of the arms' end lines or of a strip, so the faces
//! round the piece meet it corner to corner.

use super::junction_spine::Spine;
use super::road_line::{Band, V2};
use crate::math::portable;
use std::collections::BTreeMap;

/// The longest a row of an arm's faces is along the arm, in metres (a road's tile is as long at
/// the most).
pub(super) const ROW: f64 = 8.0;
/// How far beyond the place it needs an arm's end line is asked for, in metres.
pub(super) const END_MARGIN: f64 = 0.5;
/// The furthest from an aslant end line, in metres, that an arm's bands turn from lying along it
/// to lying square to the road.
const SLANT_RUN: f64 = 2.0 * ROW;
/// The length a sidewalk narrows to nothing over once it is round a corner whose other road has
/// none, in metres.
pub(super) const TAPER: f64 = 1.5;
/// The least and the most an arm's end line lies from the place the roads meet, in metres.
pub(super) const LEAST_REACH: f64 = 1.0;
pub(super) const MOST_REACH: f64 = 400.0;
/// Two arms whose directions are within this of opposite, in radians, run on from one another:
/// the side between them has no corner.
pub(super) const STRAIGHT: f64 = 0.12;
/// How far a chord of an arc may lie from the circle, in metres, and the most chords an arc has.
const SAG: f64 = 0.12;
const MOST_CHORDS: usize = 12;
/// The most steps a line between two corner points is measured in.
const MOST_STEPS: usize = 512;
/// A corner whose radius would be under this, in metres, is sharp.
const LEAST_RADIUS: f64 = 0.3;
/// A corner whose arc would reach less than this along the edges, in metres, is sharp (two roads
/// that all but run on from one another).
const LEAST_TANGENT: f64 = 0.5;
/// A band whose arc's radius would be less than this, in metres, has a sharp corner.
const LEAST_BAND_RADIUS: f64 = 0.4;
/// The furthest a corner's arc reaches along an edge from the corner point, in metres: a wider
/// radius is made smaller.
pub(super) const MOST_TANGENT: f64 = 16.0;
/// How much longer than a row a line may be, as a share of a row, before it is laid in two.
const SPARE: f64 = 0.25;
/// The furthest the place a band's outer line turns a corner in may lie from the band's inner
/// line, in metres, for the band's faces to be drawn to it.
const LONG: f64 = 8.0;
/// The shortest a row is made for a place it need not end at, in metres.
const LEAST_ROW: f64 = 1.0;
/// Two corners no further apart along the way their chains run than this, in metres, are level.
const LEVEL: f64 = 0.25;
/// A band narrower than this, in metres, where it narrows to nothing between an arm that has it and
/// one that has not, has ended.
const THIN: f64 = 0.005;
/// Two corners of the piece no further apart than this, in metres, are one.
const WELD: f64 = 0.01;
/// A band's line beside an arm's edge that comes nearer than this to the place where it turns the
/// corner in one place ends there, in metres (two corners nearer would lay a sliver between them).
const TURN_SNAP: f64 = 0.05;
/// Lengths and areas under these are nothing, in metres and square metres.
const HAIR: f64 = 1.0e-4;
const NO_AREA: f64 = 1.0e-5;
/// The bands of a strip, from the road's edge outwards.
const ORDER: [Band; 3] = [Band::Kerb, Band::Sidewalk, Band::Verge];

/// One side of an arm at its end line.
#[derive(Clone, Debug)]
pub(super) struct ArmSide {
    /// The end line's corners from the road's edge outwards: the edge, then where each band ends.
    pub points: Vec<V2>,
    /// The band between each corner and the next (kerb, sidewalk, verge: each once at most, in
    /// that order).
    pub bands: Vec<Band>,
}

/// A road leaving the junction, at its end line, and as it runs from there into the junction.
#[derive(Clone, Debug)]
pub(super) struct Arm {
    /// The direction it leaves in at its end line (unit).
    pub way: V2,
    /// Its sides: towards the arm before it round the junction (clockwise of its direction, x to
    /// z), then towards the arm after it.
    pub sides: [ArmSide; 2],
    /// The road from the end line inwards: how far in from the end line's middle along the road,
    /// and how far out across it towards the clockwise side. The arm's edges and bands run along
    /// it at the ways out they have at the end line.
    pub spine: Spine,
    /// How far in along `spine` the place the roads meet is.
    pub meets: f64,
    /// How long the road's picture is along the arm, in metres, where the rows are to end where it
    /// does, so that it runs on along the road from outside the junction; none where they are equal
    /// parts of their stretch.
    pub tile: Option<f64>,
}

/// The least part of a picture a row at the end of a stretch is made for: a shorter rest is laid
/// with the row before it, whose picture is drawn out by as much.
const LEAST_REST: f64 = 0.06;

/// The places from `from` to `to` where the rows of a stretch end, `to` the last: where the picture
/// (each `tile` long, counted from 0) ends, or in equal parts no longer than `row`.
fn row_ends(from: f64, to: f64, tile: Option<f64>, row: f64) -> Vec<f64> {
    let Some(tile) = tile.filter(|&tile| tile <= ROW) else {
        let parts = ((to - from) / row).ceil().max(1.0) as usize;
        return (1..=parts)
            .map(|i| from + (to - from) * i as f64 / parts as f64)
            .collect();
    };
    let rest = tile * LEAST_REST;
    let first = (from / tile).floor() as usize + 1;
    let mut out: Vec<f64> = (first..)
        .map(|i| i as f64 * tile)
        .skip_while(|&d| d < from + rest)
        .take_while(|&d| d < to - rest)
        .collect();
    out.push(to);
    out
}

impl Arm {
    /// An arm whose road runs straight, leaving in `way`, the place the roads meet `meets` in from
    /// its end line.
    #[cfg(test)]
    pub(super) fn straight(way: V2, sides: [ArmSide; 2], meets: f64) -> Option<Self> {
        let (a, b) = (sides[0].points[0], sides[1].points[0]);
        let middle = mix(a, b, 0.5);
        let spine = Spine::straight(middle, scale(way, -1.0), [way[1], -way[0]])?;
        Some(Self {
            way,
            sides,
            spine,
            meets,
            tile: None,
        })
    }

    /// The direction the arm leaves in `s` in along its road.
    fn outward(&self, s: f64) -> V2 {
        scale(self.spine.way(s), -1.0)
    }
}

/// What a corner of the piece's faces that lies on the road's edge or on a band beside it is
/// lifted by above the roads' level (a corner with none is a place of the road's surface, on the
/// roads' level).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lift {
    pub sector: usize,
    /// The strip's line: 0 the road's edge, then where each of the sector's bands ends.
    pub line: usize,
    /// The share of the way from the sector's first arm to its second.
    pub share: f64,
    /// For a line beyond the road's edge, the corner of the edge it lies beside: it stands as
    /// far above that corner as the arms' end lines have its line above their edges.
    pub beside: Option<usize>,
}

/// A corner of the road's edge in `sector`, `share` of the way from its first arm to its second.
fn on_edge(sector: usize, share: f64) -> Option<Lift> {
    Some(Lift {
        sector,
        line: 0,
        share,
        beside: None,
    })
}

/// A corner of a face, with what its picture needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct At {
    pub point: usize,
    /// Road: how far into the junction the corner is from its arm's end line, as a share of the
    /// way to the arm's nearer corner point (0 on the end line, 1 from the corner point on).
    /// Strip: how far round the corner its place is, as a share of the way from the sector's
    /// first arm to its second (its faces are in the second arm's half past a half).
    pub fade: f64,
    /// Strip: 0 on the band's line nearer the road, 1 on the other.
    pub across: f64,
    /// Strip: how far along the road's edge from the sector's first arm's end line, in metres.
    pub along: f64,
}

/// What a face of the piece is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum What {
    /// Road surface that carries on an arm's road (its rows, the face to its corner points, its
    /// half of a corner's fan): the arm, and whether it lies beside the arm's road (a fan's).
    Road { arm: usize, beside: bool },
    /// Road surface in the middle, between the arms' corner points.
    Core,
    /// A band beside the road: the sector, the band, whether it is in the half of the sector's
    /// second arm, and the length of the sector's edge.
    Strip {
        sector: usize,
        band: Band,
        second: bool,
        length: f64,
    },
}

/// A face: three or four corners, in the order of a face's corners (the outline runs 0, 1, 3, 2,
/// clockwise seen with x to the right and z up; a triangle repeats its last corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Face {
    pub at: [At; 4],
    pub what: What,
}

impl Face {
    pub(super) fn is_triangle(&self) -> bool {
        self.at[2].point == self.at[3].point
    }
}

/// The piece: its corners, what lifts each, and its faces.
#[derive(Clone, Debug, Default)]
pub(super) struct Piece {
    pub points: Vec<V2>,
    pub lifts: Vec<Option<Lift>>,
    pub faces: Vec<Face>,
    /// The bands of each sector's strips, from the road's edge outwards.
    pub bands: Vec<Vec<Band>>,
    /// How far into the junction from its end line each arm's edges run straight along it: to
    /// the tangent point of each side (the clockwise side, then the other).
    pub depths: Vec<[f64; 2]>,
    /// The corners of the road's surface that lie in a mouth, where one road's edge would run on
    /// across another: the corner points between two arms, each with how far it is from the kerb
    /// that rounds the corner (0 for a sharp one), and the places of the lines between an arm's
    /// corner points.
    pub mouth: BTreeMap<usize, f64>,
}

fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn scale(a: V2, k: f64) -> V2 {
    [a[0] * k, a[1] * k]
}

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn length(a: V2) -> f64 {
    dot(a, a).sqrt()
}

fn mix(a: V2, b: V2, t: f64) -> V2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// The angle from `a` round to `b`, x towards z, in radians (0 up to a whole turn).
fn turn(a: V2, b: V2) -> f64 {
    let angle = portable::atan2(cross(a, b), dot(a, b));
    if angle < 0.0 {
        angle + std::f64::consts::TAU
    } else {
        angle
    }
}

/// How a sector's edge runs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// The arms run on from one another.
    Straight,
    /// The edges meet in a corner point; with a radius, rounded by an arc about a centre.
    Corner {
        v: V2,
        /// Whether the arms lie less than half round from one another, the road between them.
        inner: bool,
        /// The radius, the centre, the chords and the angle the arc turns through (signed).
        arc: Option<(f64, V2, usize, f64)>,
        /// Where the arc touches the two arms' edges.
        touch: Option<[V2; 2]>,
    },
}

/// A sector worked out: its shape and the tangent and corner points on each of its two arms'
/// edges (for a straight sector, filled in once the arms' other sides are known).
#[derive(Clone, Copy, Debug)]
struct Sector {
    shape: Shape,
    tangent: [V2; 2],
    corner: [V2; 2],
}

/// How far the end line of each of a junction's arms is to lie from the place the roads meet, for
/// the arms' edges and bands to be clear of one another there: by each arm's road as it runs out
/// from the meeting place (`spines`: 0 at the place, along the road outwards, the positive offsets
/// on the clockwise side), the half width of each arm's road (`half`: clockwise side, then the
/// other), how far out its bands reach (`outer`, from the road's middle) and the radius of the
/// corner after each arm (`radii`), the arms in the order they leave in round the place. The edges and the bands' outer lines are followed along the roads to where they part:
/// an arm's end line is beyond the place its edge and its neighbour's cross by the corner's arc
/// (as long as the angle they cross at gives it), and beyond the place their bands' outer lines
/// cross. Where only one of two sides next to each other has a sidewalk (`walks`) both have
/// `TAPER` more, for the sidewalk to narrow over on either. Two arms whose edges never cross have
/// the most reach.
pub(super) fn reaches(
    spines: &[Spine],
    half: &[[f64; 2]],
    outer: &[[f64; 2]],
    walks: &[[bool; 2]],
    radii: &[f64],
) -> Vec<f64> {
    let n = spines.len();
    let mut out = vec![LEAST_REACH; n];
    if n < 2 {
        return out;
    }
    for k in 0..n {
        let next = (k + 1) % n;
        // (The turn between the ways the two legs leave in, a whole turn for two that leave alike.)
        let theta = match turn(spines[k].way(0.0), spines[next].way(0.0)) {
            t if t <= 0.0 => std::f64::consts::TAU,
            t => t,
        };
        if (theta - std::f64::consts::PI).abs() < STRAIGHT {
            continue;
        }
        let convex = theta < std::f64::consts::PI;
        // Where the line `a` out from this arm's middle and the line `b` out from the next's
        // cross, how far out along each: the crossing nearest the place the roads meet (roads
        // that come near one another again further on, at another junction or round a loop, cross
        // there too, and that is not this junction's). It may lie behind the place along one of
        // them: a narrow road that leaves a wide one at a wide angle has its edge cross the wide
        // road's there. Where they cross only behind the place (an arm's neighbour on its
        // outside), the furthest out; none where they never cross.
        let crossing = |a: f64, b: f64| -> Option<(f64, f64)> {
            let all = spines[k].crossings(-a, &spines[next], b);
            if all.iter().any(|c| c.0.min(c.1) >= -HAIR) {
                let far = |c: &(f64, f64)| c.0.abs().max(c.1.abs());
                all.into_iter().min_by(|x, y| far(x).total_cmp(&far(y)))
            } else {
                all.into_iter().max_by(|x, y| x.0.total_cmp(&y.0))
            }
        };
        let (Some(edge), bands) = (
            crossing(half[k][1], half[next][0]),
            crossing(outer[k][1], outer[next][0]),
        ) else {
            out[k] = MOST_REACH;
            out[next] = MOST_REACH;
            continue;
        };
        // The corner's arc reaches along the edges by its radius over the tangent of half the
        // angle the edges cross at.
        let at = turn(spines[k].way(edge.0), spines[next].way(edge.1));
        let tangent = if convex && at > 0.0 && at < std::f64::consts::PI {
            (radii[k] / portable::tan(at / 2.0)).min(MOST_TANGENT)
        } else if convex {
            MOST_TANGENT
        } else {
            0.0
        };
        let need = |edge: f64, band: Option<f64>| -> f64 {
            let band = if convex {
                band.unwrap_or(MOST_REACH)
            } else {
                edge
            };
            (edge + tangent).max(band) + END_MARGIN
        };
        let taper = |own: bool, other: bool| if other != own { TAPER } else { 0.0 };
        let (walk_a, walk_b) = (walks[k][1], walks[next][0]);
        out[k] = out[k].max(need(edge.0, bands.map(|b| b.0)) + taper(walk_a, walk_b));
        out[next] = out[next].max(need(edge.1, bands.map(|b| b.1)) + taper(walk_b, walk_a));
    }
    for reach in &mut out {
        *reach = reach.min(MOST_REACH);
    }
    out
}

/// The piece's corners and faces as they are put together.
#[derive(Default)]
struct Mesh {
    piece: Piece,
    /// The corners in each square of `WELD` a side.
    index: BTreeMap<(i64, i64), Vec<usize>>,
}

impl Mesh {
    /// The number of the corner at `p`: a corner within `WELD` of one there is already is that one.
    fn point(&mut self, p: V2, lift: Option<Lift>) -> usize {
        let cell = |v: f64| (v / WELD).floor() as i64;
        let (x, z) = (cell(p[0]), cell(p[1]));
        let near = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz)))
            .filter_map(|key| self.index.get(&key))
            .flatten()
            .copied()
            .find(|&k| length(sub(self.piece.points[k], p)) <= WELD);
        if let Some(k) = near {
            if self.piece.lifts[k].is_none() {
                self.piece.lifts[k] = lift;
            }
            return k;
        }
        let k = self.piece.points.len();
        self.piece.points.push(p);
        self.piece.lifts.push(lift);
        self.index.entry((x, z)).or_default().push(k);
        k
    }

    /// A face with its corners round its outline (either way round; corners told twice running
    /// are one). A face with no area is left out; a four-cornered face bent in at one corner is
    /// two triangles; one of more corners, or whose outline crosses itself, is refused.
    fn face(&mut self, ring: &[At], what: What) -> Result<(), String> {
        let mut ring: Vec<At> = ring.to_vec();
        ring.dedup_by_key(|c| c.point);
        if ring.len() > 1 && ring[0].point == ring[ring.len() - 1].point {
            ring.pop();
        }
        if ring.len() < 3 {
            return Ok(());
        }
        let at = |k: usize| self.piece.points[ring[k % ring.len()].point];
        let area: f64 = (0..ring.len())
            .map(|k| cross(at(k), at(k + 1)))
            .sum::<f64>()
            / 2.0;
        if area.abs() < NO_AREA {
            return Ok(());
        }
        if area > 0.0 {
            ring.reverse();
        }
        let at = |k: usize| self.piece.points[ring[k % ring.len()].point];
        // Every corner turns the same way, or the face is bent in: one bent in at one corner
        // is laid as the two triangles that meet along the line from that corner, both the right
        // way round (a face whose outline crosses itself has none such, and is refused).
        let reflex: Vec<usize> = (0..ring.len())
            .filter(|&k| cross(sub(at(k + 1), at(k)), sub(at(k + 2), at(k + 1))) > NO_AREA)
            .map(|k| (k + 1) % ring.len())
            .collect();
        let refused = || {
            let p = at(0);
            Err(format!(
                "a face of the junction's middle at x {:.1} m, z {:.1} m would be bent in",
                p[0], p[1]
            ))
        };
        match (ring.len(), reflex.as_slice()) {
            (3, _) => self.piece.faces.push(Face {
                at: [ring[0], ring[1], ring[2], ring[2]],
                what,
            }),
            (4, []) => self.piece.faces.push(Face {
                at: [ring[0], ring[1], ring[3], ring[2]],
                what,
            }),
            (4, &[r]) => {
                let halves = [[r, r + 1, r + 2], [r, r + 2, r + 3]];
                let twice =
                    |h: &[usize; 3]| cross(sub(at(h[1]), at(h[0])), sub(at(h[2]), at(h[0])));
                if halves.iter().any(|h| twice(h) > NO_AREA) {
                    return refused();
                }
                for h in halves.iter().filter(|h| twice(h) < -NO_AREA) {
                    let c = |k: usize| ring[h[k] % 4];
                    self.piece.faces.push(Face {
                        at: [c(0), c(1), c(2), c(2)],
                        what,
                    });
                }
            }
            _ => return refused(),
        }
        Ok(())
    }
}

/// The faces between two chains of corners that run the same way, each corner with how far along
/// that way it is: a four-cornered face where both chains go on about as far, a triangle where one
/// of them alone does.
fn zip(mesh: &mut Mesh, a: &[(At, f64)], b: &[(At, f64)], what: What) -> Result<(), String> {
    enum Step {
        First,
        Second,
        Both,
        /// The first chain's last corner with the second's last two, and the other way about.
        FirstEnds,
        SecondEnds,
    }
    // (Chains that end in one corner come to it together: a chain that came first would leave
    // the other's last corners on the side of its last face.)
    let together = match (a.last(), b.last()) {
        (Some(x), Some(y)) => x.0.point == y.0.point,
        _ => false,
    };
    let (mut i, mut j) = (0, 0);
    while i + 1 < a.len() || j + 1 < b.len() {
        let reached = a[i].1.max(b[j].1);
        let last = |chain: &[(At, f64)], at: usize| together && at + 2 == chain.len();
        // (Whether a chain's three corners from `at` on are a corner, not one straight line.)
        let turns = |chain: &[(At, f64)], at: usize| {
            let p = |n: usize| mesh.piece.points[chain[at + n].0.point];
            cross(sub(p(1), p(0)), sub(p(2), p(1))).abs() > NO_AREA
        };
        let step = match (a.get(i + 1), b.get(j + 1)) {
            (Some(_), None) => Step::First,
            (None, _) => Step::Second,
            (Some(_), Some(_)) if last(a, i) && last(b, j) => Step::Both,
            (Some(_), Some(_)) if last(a, i) && j + 3 == b.len() && turns(b, j) => Step::FirstEnds,
            (Some(_), Some(_)) if last(b, j) && i + 3 == a.len() && turns(a, i) => Step::SecondEnds,
            (Some(_), Some(_)) if last(a, i) => Step::Second,
            (Some(_), Some(_)) if last(b, j) => Step::First,
            (Some(&(_, x)), Some(&(_, y))) => {
                if x <= reached + LEVEL {
                    Step::First
                } else if y <= reached + LEVEL {
                    Step::Second
                } else if (x - y).abs() <= (x.max(y) - reached) / 2.0 {
                    Step::Both
                } else if x < y {
                    Step::First
                } else {
                    Step::Second
                }
            }
        };
        match step {
            Step::First => {
                mesh.face(&[a[i].0, a[i + 1].0, b[j].0], what)?;
                i += 1;
            }
            Step::Second => {
                mesh.face(&[a[i].0, b[j + 1].0, b[j].0], what)?;
                j += 1;
            }
            Step::Both => {
                mesh.face(&[a[i].0, a[i + 1].0, b[j + 1].0, b[j].0], what)?;
                i += 1;
                j += 1;
            }
            Step::FirstEnds => {
                mesh.face(&[a[i].0, a[i + 1].0, b[j + 1].0, b[j].0], what)?;
                i += 1;
                j += 2;
            }
            Step::SecondEnds => {
                mesh.face(&[a[i].0, a[i + 1].0, b[j + 1].0, b[j].0], what)?;
                i += 2;
                j += 1;
            }
        }
    }
    Ok(())
}

/// A corner of a face of the road's surface.
fn road_at(point: usize, fade: f64) -> At {
    At {
        point,
        fade: fade.clamp(0.0, 1.0),
        across: 0.0,
        along: 0.0,
    }
}

/// The central piece of the junction of `arms` (in order round the junction, x towards z), the
/// corner after each rounded by `radii` (the corner between arm `k` and the next; none where the
/// arms run on from one another; `short`: a band only one of the corner's two arms has ends on
/// its own arm before the corner, not round it), in rows no longer than `row` metres. Refused, with the reason,
/// where the arms' end lines lie too near the junction for it, or their edges do not meet.
#[allow(
    clippy::needless_range_loop,
    reason = "a sector's number names its two arms, its radius and its strips together"
)]
pub(super) fn build(
    arms: &[Arm],
    radii: &[f64],
    short: &[bool],
    row: f64,
) -> Result<Piece, String> {
    let row = row.clamp(LEAST_ROW, ROW);
    let n = arms.len();
    if n < 2 {
        return Err("a junction of fewer than two roads".into());
    }
    let edge = |k: usize, side: usize| arms[k].sides[side].points[0];
    // Where each side's edge starts along its arm's road (an end line may lie aslant) and how far
    // out it runs.
    let starts: Vec<[(f64, f64); 2]> = (0..n)
        .map(|k| [0, 1].map(|side| arms[k].spine.locate(edge(k, side))))
        .collect();
    // How far into the junction from its end line a place is, along an arm's road from the side's
    // edge.
    let depth = |k: usize, side: usize, p: V2| arms[k].spine.locate(p).0 - starts[k][side].0;
    // The place on a side's edge `d` into the junction from its end line.
    let on_side = |k: usize, side: usize, d: f64| {
        let (s, out) = starts[k][side];
        arms[k].spine.at(s + d, out)
    };
    let mut sectors: Vec<Sector> = Vec::with_capacity(n);
    for k in 0..n {
        let next = (k + 1) % n;
        let theta_at = |a: V2, b: V2| {
            if n == 2 && k == 1 {
                // (Two arms: the second sector is the rest of the turn.)
                std::f64::consts::TAU - turn(b, a)
            } else {
                turn(a, b)
            }
        };
        // (Whether the arms run on from one another is told where the roads meet.)
        let straight = (theta_at(
            arms[k].outward(arms[k].meets),
            arms[next].outward(arms[next].meets),
        ) - std::f64::consts::PI)
            .abs()
            < STRAIGHT;
        let (out_a, out_b) = (starts[k][1].1, starts[next][0].1);
        // Where the two edges cross, as how far in along each arm's road: the crossing nearest
        // the end lines of those inside both.
        let found = arms[k].spine.crossings(out_a, &arms[next].spine, out_b);
        let inside = |c: &(f64, f64)| (c.0 - starts[k][1].0, c.1 - starts[next][0].0);
        let crossed = found
            .iter()
            .copied()
            .filter(|c| {
                let (sa, sb) = inside(c);
                sa >= -HAIR && sb >= -HAIR
            })
            .min_by(|x, y| {
                let (a, b) = (inside(x), inside(y));
                (a.0 + a.1).total_cmp(&(b.0 + b.1))
            });
        let shape = match (straight, crossed) {
            (true, _) => Shape::Straight,
            (false, None) => {
                return Err(
                    match found
                        .iter()
                        .map(inside)
                        .map(|(sa, sb)| -(sa.min(sb)))
                        .min_by(f64::total_cmp)
                    {
                        Some(outside) => format!(
                            "the edges of two roads meet {outside:.1} m outside the junction's middle"
                        ),
                        None => "the edges of two roads that meet do not cross".into(),
                    },
                );
            }
            (false, Some((ca, cb))) => {
                let (sa, sb) = inside(&(ca, cb));
                let v = arms[k].spine.at(ca, out_a);
                let (da, db) = (arms[k].outward(ca), arms[next].outward(cb));
                let theta = theta_at(da, db);
                let room = sa.min(sb).clamp(0.0, MOST_TANGENT);
                let arc = (theta < std::f64::consts::PI)
                    .then(|| {
                        let tan = portable::tan(theta / 2.0);
                        let mut radius = radii[k].min(room * tan);
                        // The arc's centre is as far from each edge as its radius, and touches each
                        // where the line square to it there passes the centre; where the roads
                        // bend, a radius whose arc would touch an edge beyond its end line is
                        // made smaller.
                        loop {
                            if radius < LEAST_RADIUS || radius / tan < LEAST_TANGENT {
                                break None;
                            }
                            let around = arms[k]
                                .spine
                                .crossings(out_a - radius, &arms[next].spine, out_b + radius)
                                .into_iter()
                                .min_by(|x, y| {
                                    ((x.0 - ca).abs() + (x.1 - cb).abs())
                                        .total_cmp(&((y.0 - ca).abs() + (y.1 - cb).abs()))
                                });
                            if let Some((ta, tb)) = around
                                && ta - starts[k][1].0 >= -HAIR
                                && tb - starts[next][0].0 >= -HAIR
                            {
                                break Some((radius, ta, tb));
                            }
                            radius /= 2.0;
                        }
                    })
                    .flatten()
                    .map(|(radius, ta, tb)| {
                        let centre = arms[k].spine.at(ta, out_a - radius);
                        let touch = [arms[k].spine.at(ta, out_a), arms[next].spine.at(tb, out_b)];
                        let (from, to) = (sub(touch[0], centre), sub(touch[1], centre));
                        let sweep = portable::atan2(cross(from, to), dot(from, to));
                        // The fewest chords (an even count: the arc's middle is a corner
                        // of them) that lie no further than `SAG` from the circle.
                        let sag = |chords: usize| {
                            radius * (1.0 - portable::cos(sweep.abs() / (2.0 * chords as f64)))
                        };
                        let chords = (1..=MOST_CHORDS / 2)
                            .map(|half| 2 * half)
                            .find(|&chords| sag(chords) <= SAG)
                            .unwrap_or(MOST_CHORDS);
                        (radius, centre, chords, sweep, touch)
                    });
                Shape::Corner {
                    v,
                    inner: theta < std::f64::consts::PI,
                    arc: arc
                        .map(|(radius, centre, chords, sweep, _)| (radius, centre, chords, sweep)),
                    touch: arc.map(|(.., touch)| touch),
                }
            }
        };
        let (tangent, corner) = match shape {
            Shape::Corner { v, touch, .. } => (touch.unwrap_or([v, v]), [v, v]),
            Shape::Straight => ([edge(k, 1), edge(next, 0)], [edge(k, 1), edge(next, 0)]),
        };
        sectors.push(Sector {
            shape,
            tangent,
            corner,
        });
    }
    // An arm's side with no corner ends level with the corner of its other side; an arm with no
    // corner at all ends half way to the arm it runs on to.
    for k in 0..n {
        let before = (k + n - 1) % n;
        // (Side 0 of arm k is the second arm of the sector before it, side 1 the first of its own.)
        let of = |side: usize| if side == 0 { (before, 1) } else { (k, 0) };
        let cornered = [0, 1].map(|side| matches!(sectors[of(side).0].shape, Shape::Corner { .. }));
        for side in 0..2 {
            if cornered[side] {
                continue;
            }
            let (sector, slot) = of(side);
            let deep = if cornered[1 - side] {
                let (other, other_slot) = of(1 - side);
                depth(k, 1 - side, sectors[other].corner[other_slot])
            } else {
                let facing = if side == 0 { before } else { (k + 1) % n };
                depth(k, side, edge(facing, 1 - side)) / 2.0
            };
            if deep < -HAIR {
                return Err(format!(
                    "a road's end line lies {:.1} m inside the junction's middle",
                    -deep
                ));
            }
            let p = on_side(k, side, deep.max(0.0));
            sectors[sector].tangent[slot] = p;
            sectors[sector].corner[slot] = p;
        }
    }
    let mut mesh = Mesh::default();
    // (The end lines' corners first: a corner worked out a hair from one is that one.)
    for arm in arms {
        for side in &arm.sides {
            for &p in &side.points {
                mesh.point(p, None);
            }
        }
    }
    // The tangent and corner points of each arm's two sides.
    let side_points = |k: usize, side: usize| -> (V2, V2) {
        let before = (k + n - 1) % n;
        let (sector, slot) = if side == 0 { (before, 1) } else { (k, 0) };
        (sectors[sector].tangent[slot], sectors[sector].corner[slot])
    };
    for k in 0..n {
        for side in 0..2 {
            let (tangent, corner) = side_points(k, side);
            let (to_tangent, to_corner) = (depth(k, side, tangent), depth(k, side, corner));
            if to_tangent < -HAIR || to_corner < to_tangent - HAIR {
                return Err(format!(
                    "a road's end line lies {:.1} m too near the junction's middle for its corner",
                    -to_tangent.min(to_corner - to_tangent)
                ));
            }
        }
    }
    // The line between an arm's two corner points, and the edge between the corners of two arms
    // that run on from one another: from the first to the second along the arm's road (as far in
    // and as far out across it as each place is, both moving evenly), in parts no longer than a
    // row.
    let parted = |k: usize, from: V2, to: V2| -> Vec<V2> {
        let spine = &arms[k].spine;
        let (a, b) = (spine.locate(from), spine.locate(to));
        let at = |t: f64| spine.at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        // (Its length measured along it a metre or so at a time.)
        let steps = ((b.0 - a.0).abs().ceil() as usize).clamp(1, MOST_STEPS);
        let long: f64 = (0..steps)
            .map(|i| {
                let (t0, t1) = (i as f64 / steps as f64, (i + 1) as f64 / steps as f64);
                let (p, q) = if i == 0 {
                    (from, at(t1))
                } else {
                    (at(t0), at(t1))
                };
                length(sub(if i + 1 == steps { to } else { q }, p))
            })
            .sum();
        let parts = (long / row - SPARE).ceil().max(1.0) as usize;
        (0..=parts)
            .map(|i| match i {
                0 => from,
                i if i == parts => to,
                i => at(i as f64 / parts as f64),
            })
            .collect()
    };
    let corner_line = |k: usize| parted(k, side_points(k, 0).1, side_points(k, 1).1);
    let straight_line = |k: usize| parted(k, sectors[k].corner[0], sectors[k].corner[1]);
    // The places along each arm's edges from its end line to its tangent point. Both sides have
    // them as deep down to the nearer tangent point, so the rows there lie across the arm; the
    // side whose tangent point is deeper has them on to it, level with the places of the line
    // between the corner points where it can.
    let mut edges: Vec<[Vec<V2>; 2]> = Vec::with_capacity(n);
    for k in 0..n {
        let tangents = [0, 1].map(|side| depth(k, side, side_points(k, side).0).max(0.0));
        mesh.piece.depths.push(tangents);
        let shared = tangents[0].min(tangents[1]);
        let line = corner_line(k);
        // Where a band only this arm or the arm beside it has ends on this arm's edge (`TAPER`
        // out from the tangent point) there is a place too, so the band's end is no longer than
        // that.
        let ends: [Option<f64>; 2] = [0, 1].map(|side| {
            let beside = if side == 1 {
                &arms[(k + 1) % n].sides[0]
            } else {
                &arms[(k + n - 1) % n].sides[1]
            };
            let own = &arms[k].sides[side];
            let more = beside.bands.iter().any(|band| !own.bands.contains(band))
                || own.bands.iter().any(|band| !beside.bands.contains(band));
            Some(tangents[side] - TAPER).filter(|&d| more && d > LEAST_ROW)
        });
        let mut stops: Vec<f64> = ends
            .iter()
            .flatten()
            .copied()
            .filter(|&d| d < shared - LEAST_ROW)
            .collect();
        stops.push(shared);
        stops.sort_by(f64::total_cmp);
        let mut across: Vec<f64> = vec![0.0];
        if shared >= HAIR {
            let mut last = 0.0;
            for stop in stops {
                if stop - last < LEAST_ROW && stop < shared {
                    continue;
                }
                across.extend(row_ends(last, stop, arms[k].tile, row));
                last = stop;
            }
        }
        let rows = across.len() - 1;
        let sides = [0, 1].map(|side| {
            let mut depths: Vec<f64> = across.clone();
            let deepest = tangents[side];
            if deepest > shared + HAIR && deepest - shared < LEAST_ROW && rows > 0 {
                // (A tangent point a little deeper than the other side's ends the last row.)
                depths[rows] = deepest;
            } else if deepest > shared + HAIR {
                let inner = &line[1..line.len() - 1];
                let mut wanted: Vec<f64> = inner
                    .iter()
                    .map(|&p| depth(k, 1 - side, p))
                    .filter(|&d| d > shared + LEAST_ROW && d < deepest - LEAST_ROW)
                    .collect();
                wanted.extend(ends[side].filter(|&d| d > shared + LEAST_ROW));
                wanted.push(deepest);
                wanted.sort_by(f64::total_cmp);
                let mut last = shared;
                for d in wanted {
                    if d - last < LEAST_ROW && d < deepest {
                        continue;
                    }
                    depths.extend(row_ends(last, d, arms[k].tile, row));
                    last = d;
                }
            }
            let (from, tangent) = (edge(k, side), side_points(k, side).0);
            let count = depths.len();
            depths
                .iter()
                .enumerate()
                .map(|(i, &d)| match i {
                    0 => from,
                    i if i + 1 == count => tangent,
                    _ => on_side(k, side, d),
                })
                .collect::<Vec<V2>>()
        });
        edges.push(sides);
    }
    let along_edge = |k: usize, side: usize| -> Vec<V2> { edges[k][side].clone() };
    // The road's surface, arm by arm: between the arm's two edges from its end line to its corner
    // points, the deeper corner point reached from the other along the line between them.
    for k in 0..n {
        let corners = [side_points(k, 0).1, side_points(k, 1).1];
        let deep = [depth(k, 0, corners[0]), depth(k, 1, corners[1])];
        let whole = deep[0].min(deep[1]).max(0.05);
        let what = What::Road {
            arm: k,
            beside: false,
        };
        let before = (k + n - 1) % n;
        let lifts = [on_edge(before, 1.0), on_edge(k, 0.0)];
        // (The side whose corner point is the deeper is the one chain; the other, with the line
        // between the corner points, the second.)
        let low = usize::from(deep[1] > deep[0]);
        let mut line = corner_line(k);
        if low == 1 {
            line.reverse();
        }
        let mut chains: [Vec<(At, f64)>; 2] = [Vec::new(), Vec::new()];
        for (slot, side) in [(0, low), (1, 1 - low)] {
            for &p in &edges[k][side] {
                let d = depth(k, side, p);
                chains[slot].push((road_at(mesh.point(p, lifts[side]), d / whole), d));
            }
        }
        for (i, &p) in line.iter().enumerate() {
            // (The line runs from the deeper corner point to the other.)
            let d = depth(k, low, p);
            let at = (road_at(mesh.point(p, None), 1.0), d);
            if i == 0 {
                chains[0].push(at);
            }
            chains[1].insert(edges[k][1 - low].len(), at);
        }
        zip(&mut mesh, &chains[0], &chains[1], what)?;
    }
    // The fans between the corner points and their arcs: each half carries on the arm beside it.
    for (k, sector) in sectors.iter().enumerate() {
        let Shape::Corner {
            v,
            arc: Some((_, centre, chords, sweep)),
            ..
        } = sector.shape
        else {
            continue;
        };
        let next = (k + 1) % n;
        let spoke = sub(sector.tangent[0], centre);
        let on_arc = |i: usize| {
            let (sin, cos) = (
                portable::sin(sweep * i as f64 / chords as f64),
                portable::cos(sweep * i as f64 / chords as f64),
            );
            let turned = [
                spoke[0] * cos - spoke[1] * sin,
                spoke[0] * sin + spoke[1] * cos,
            ];
            match i {
                0 => sector.tangent[0],
                i if i == chords => sector.tangent[1],
                _ => add(centre, turned),
            }
        };
        let half = chords / 2;
        for i in 0..chords {
            let second = i >= half;
            let (arm, side) = if second { (next, 0) } else { (k, 1) };
            let whole = depth(arm, side, v).max(0.05);
            let at_tangent = depth(arm, side, sector.tangent[usize::from(second)]) / whole;
            // The share of the way from the arm's tangent point to the arc's middle.
            let fade = |i: usize| {
                let from_tangent = if second { chords - i } else { i };
                at_tangent + (1.0 - at_tangent) * from_tangent as f64 / half as f64
            };
            let share = |i: usize| i as f64 / chords as f64;
            let ring = [
                road_at(mesh.point(v, None), 1.0),
                road_at(mesh.point(on_arc(i), on_edge(k, share(i))), fade(i)),
                road_at(
                    mesh.point(on_arc(i + 1), on_edge(k, share(i + 1))),
                    fade(i + 1),
                ),
            ];
            mesh.face(&ring, What::Road { arm, beside: true })?;
        }
    }
    // The core: the corner points round the junction, with the places of the lines between them.
    let mut corners: Vec<V2> = Vec::new();
    let mut core: Vec<V2> = Vec::new();
    let far = |p: V2, q: V2| length(sub(p, q)) > HAIR * 10.0;
    for k in 0..n {
        for side in 0..2 {
            let p = side_points(k, side).1;
            if corners.last().is_none_or(|&q| far(p, q)) {
                corners.push(p);
            }
        }
        for p in corner_line(k).into_iter().chain(straight_line(k)) {
            if core.last().is_none_or(|&q| far(p, q)) {
                core.push(p);
            }
        }
    }
    for ring in [&mut corners, &mut core] {
        while ring.len() > 1 && !far(ring[0], ring[ring.len() - 1]) {
            ring.pop();
        }
    }
    if corners.len() >= 3 {
        let m = corners.len();
        let side = |i: usize| sub(corners[(i + 1) % m], corners[i % m]);
        let ids: Vec<usize> = core.iter().map(|&p| mesh.point(p, None)).collect();
        if core.len() <= 4 {
            let ring: Vec<At> = ids.iter().map(|&id| road_at(id, 1.0)).collect();
            mesh.face(&ring, What::Core)?;
        } else {
            // Rungs across the core's longest side, from the one end of it to the other.
            let longest = (0..m)
                .max_by(|&a, &b| length(side(a)).total_cmp(&length(side(b))))
                .unwrap_or(0);
            let axis = scale(side(longest), 1.0 / length(side(longest)).max(1.0e-12));
            let along: Vec<f64> = core.iter().map(|&p| dot(p, axis)).collect();
            let c = core.len();
            let pick = |most: bool| {
                (0..c)
                    .min_by(|&a, &b| {
                        let order = along[a].total_cmp(&along[b]);
                        if most { order.reverse() } else { order }
                    })
                    .unwrap_or(0)
            };
            let (start, end) = (pick(false), pick(true));
            // Each chain's corners with how far along the axis they are; a chain that does not
            // run steadily along the axis (the middle of roads that bend) has its corners as far
            // along as they are along the chain itself, in the axis's measure.
            let chain = |step: usize| -> Vec<(At, f64)> {
                let mut order = vec![start];
                while order[order.len() - 1] != end {
                    order.push((order[order.len() - 1] + step) % c);
                }
                let steady = order.windows(2).all(|w| along[w[1]] >= along[w[0]]);
                let measure: Vec<f64> = if steady {
                    order.iter().map(|&i| along[i]).collect()
                } else {
                    let mut gone = vec![0.0];
                    for w in order.windows(2) {
                        gone.push(gone[gone.len() - 1] + length(sub(core[w[1]], core[w[0]])));
                    }
                    let whole = gone[gone.len() - 1].max(HAIR);
                    gone.iter()
                        .map(|g| along[start] + (along[end] - along[start]) * g / whole)
                        .collect()
                };
                order
                    .iter()
                    .zip(measure)
                    .map(|(&i, a)| (road_at(ids[i], 1.0), a))
                    .collect()
            };
            zip(&mut mesh, &chain(1), &chain(c - 1), What::Core)?;
        }
    }
    // What of it lies in the mouths. (Two arms that turn away from one another by more than half
    // round meet in an outer corner, where the edge runs on from the one to the other.)
    for (k, sector) in sectors.iter().enumerate() {
        let line = corner_line(k);
        for &p in &line[1..line.len() - 1] {
            let at = mesh.point(p, None);
            mesh.piece.mouth.entry(at).or_insert(0.0);
        }
        let Shape::Corner { v, arc, inner, .. } = sector.shape else {
            continue;
        };
        if inner {
            let from_kerb = arc.map_or(0.0, |(radius, centre, ..)| {
                (length(sub(v, centre)) - radius).max(0.0)
            });
            let at = mesh.point(v, None);
            mesh.piece.mouth.insert(at, from_kerb);
        }
    }
    // The strips of the bands beside the road, sector by sector.
    for (k, sector) in sectors.iter().enumerate() {
        let next = (k + 1) % n;
        let (first, second) = (&arms[k].sides[1], &arms[next].sides[0]);
        let bands: Vec<Band> = ORDER
            .iter()
            .copied()
            .filter(|b| first.bands.contains(b) || second.bands.contains(b))
            .collect();
        // Each side's corner on each of the strip's lines: a band the side has not ends where
        // the one before it does.
        let lines = |side: &ArmSide| -> Vec<V2> {
            let mut out = vec![side.points[0]];
            for band in &bands {
                let last = out[out.len() - 1];
                out.push(
                    side.bands
                        .iter()
                        .position(|b| b == band)
                        .map_or(last, |i| side.points[i + 1]),
                );
            }
            out
        };
        let (from, to) = (lines(first), lines(second));
        let (da, db) = (arms[k].way, arms[next].way);
        // How far out from the road's edge each line is on each arm.
        let out_a = [-da[1], da[0]];
        let out_b = [db[1], -db[0]];
        // The way out along each arm's end line, as long as takes it a metre from the edge: an
        // end line that lies aslant has its bands' corners along it, not square to the edge.
        let aslant = |line: &[V2], out: V2| {
            let along = sub(line[line.len() - 1], line[0]);
            let square = dot(along, out);
            if square > HAIR {
                scale(along, 1.0 / square)
            } else {
                out
            }
        };
        let (slant_a, slant_b) = (aslant(&from, out_a), aslant(&to, out_b));
        // The places along the road's edge: where, the share of the way from the first arm to
        // the second, and what it is.
        #[derive(Clone, Copy, PartialEq)]
        enum Place {
            /// On an arm's edge (0 the first arm, 1 the second).
            Edge(usize),
            /// On the arc, the share of its angle.
            Arc(f64),
            /// The sharp corner point.
            Sharp,
        }
        let mut places: Vec<(V2, f64, Place)> = Vec::new();
        let push = |p: V2, share: f64, place: Place, places: &mut Vec<(V2, f64, Place)>| {
            if places
                .last()
                .is_none_or(|&(q, ..)| length(sub(p, q)) > HAIR * 10.0)
            {
                places.push((p, share, place));
            }
        };
        let edge_a = along_edge(k, 1);
        let edge_b = along_edge(next, 0);
        match sector.shape {
            Shape::Corner {
                arc: Some((_, centre, chords, sweep)),
                ..
            } => {
                for &p in &edge_a {
                    push(p, 0.0, Place::Edge(0), &mut places);
                }
                let spoke = sub(sector.tangent[0], centre);
                for i in 1..chords {
                    let angle = sweep * i as f64 / chords as f64;
                    let (sin, cos) = (portable::sin(angle), portable::cos(angle));
                    let p = add(
                        centre,
                        [
                            spoke[0] * cos - spoke[1] * sin,
                            spoke[0] * sin + spoke[1] * cos,
                        ],
                    );
                    let share = i as f64 / chords as f64;
                    push(p, share, Place::Arc(share), &mut places);
                }
                for &p in edge_b.iter().rev() {
                    push(p, 1.0, Place::Edge(1), &mut places);
                }
            }
            Shape::Corner { v, arc: None, .. } => {
                for &p in &edge_a[..edge_a.len() - 1] {
                    push(p, 0.0, Place::Edge(0), &mut places);
                }
                // (A sharp corner at an arm's end line is that arm's corner as it is.)
                let at_end = |p: V2| length(sub(p, v)) <= HAIR * 10.0;
                if at_end(edge_a[0]) {
                    push(v, 0.0, Place::Edge(0), &mut places);
                } else if at_end(edge_b[0]) {
                    push(v, 1.0, Place::Edge(1), &mut places);
                } else {
                    push(v, 0.5, Place::Sharp, &mut places);
                }
                for &p in edge_b[..edge_b.len() - 1].iter().rev() {
                    push(p, 1.0, Place::Edge(1), &mut places);
                }
            }
            Shape::Straight => {
                for &p in &edge_a {
                    push(p, 0.0, Place::Edge(0), &mut places);
                }
                // (The places of the core's side between the two arms.)
                let line = straight_line(k);
                for (i, &p) in line.iter().enumerate().skip(1) {
                    if i + 1 < line.len() {
                        let share = i as f64 / (line.len() - 1) as f64;
                        push(p, share, Place::Edge(0), &mut places);
                    }
                }
                for &p in edge_b.iter().rev() {
                    push(p, 1.0, Place::Edge(1), &mut places);
                }
            }
        }
        // How far along the edge each place is.
        let mut run = vec![0.0f64; places.len()];
        for i in 1..places.len() {
            run[i] = run[i - 1] + length(sub(places[i].0, places[i - 1].0));
        }
        let whole = run[run.len() - 1];
        let last = places.len() - 1;
        // The last place on the first arm's edge and the first on the second's.
        let first_ends = (0..=last)
            .rev()
            .find(|&i| places[i].2 == Place::Edge(0))
            .unwrap_or(0);
        let second_starts = (0..=last)
            .find(|&i| places[i].2 == Place::Edge(1))
            .unwrap_or(last);
        // How far each band has gone from what the first arm has it as (0) to what the second has
        // it as (1) at each place. A band both arms have turns from the one's to the other's round
        // the corner. A band only one arm has goes round the corner with that arm's width and
        // narrows to nothing over the last `TAPER` metres of the arc (the whole arc when it is
        // shorter); where the bands have no arcs of their own (a sharp corner, or one too tight
        // for them) it turns the corner and narrows along the other arm's edge. Where there is no
        // room for that (the other arm's end line at the corner), or the corner is `short`, it
        // narrows along its own arm's edge before the corner.
        // How wide each band is on each arm.
        let widths = |line: &[V2], out: V2| -> Vec<f64> {
            (0..bands.len())
                .map(|b| dot(sub(line[b + 1], line[b]), out))
                .collect()
        };
        let (wide_a, wide_b) = (widths(&from, out_a), widths(&to, out_b));
        let widest: f64 = (0..bands.len()).map(|b| wide_a[b].max(wide_b[b])).sum();
        let round = match sector.shape {
            Shape::Corner {
                arc: Some((radius, ..)),
                ..
            } if radius - widest >= LEAST_BAND_RADIUS => run[second_starts] - run[first_ends],
            _ => 0.0,
        };
        // Where a band only one arm has cannot go round the corner it keeps its width along that
        // arm's edge and ends over the last `TAPER` metres before the corner (the band of the arm
        // after the corner begins over its first `TAPER` metres after it), as a band that ends
        // round a corner does: not narrowed along the whole edge, which on a long arm would leave
        // a kerb as steep as a wall.
        let before_corner = |i: usize| -> f64 {
            let over = run[first_ends].min(TAPER);
            if i >= first_ends || over <= HAIR {
                1.0
            } else {
                ((run[i] - (run[first_ends] - over)) / over).clamp(0.0, 1.0)
            }
        };
        let after_corner = |i: usize| -> f64 {
            let over = (whole - run[second_starts]).min(TAPER);
            if i <= second_starts || over <= HAIR {
                0.0
            } else {
                ((run[i] - run[second_starts]) / over).clamp(0.0, 1.0)
            }
        };
        let gone = |band: usize, i: usize| -> f64 {
            let has = |side: &ArmSide| side.bands.contains(&bands[band]);
            // How far the band of the arm before the corner has narrowed.
            let ends = |i: usize| -> f64 {
                let beyond = (whole - run[second_starts]).min(TAPER);
                if short[k] || (round <= HAIR && beyond <= HAIR) {
                    before_corner(i)
                } else if round > HAIR {
                    let over = round.min(TAPER);
                    ((run[i] - (run[second_starts] - over)) / over).clamp(0.0, 1.0)
                } else {
                    ((run[i] - run[second_starts]) / beyond).clamp(0.0, 1.0)
                }
            };
            // How far the band of the arm after the corner has widened to its own.
            let begins = |i: usize| -> f64 {
                let before = run[first_ends].min(TAPER);
                if short[k] || (round <= HAIR && before <= HAIR) {
                    after_corner(i)
                } else if round > HAIR {
                    let over = round.min(TAPER);
                    ((run[i] - run[first_ends]) / over).clamp(0.0, 1.0)
                } else {
                    (1.0 - (run[first_ends] - run[i]) / before).clamp(0.0, 1.0)
                }
            };
            match (has(first), has(second)) {
                (true, false) => ends(i),
                (false, true) => begins(i),
                _ => places[i].1,
            }
        };
        // How far out line `j` is at place `i` (a band that has narrowed to a hair has ended).
        let off_at = |j: usize, i: usize| -> f64 {
            (0..j)
                .map(|b| wide_a[b] + (wide_b[b] - wide_a[b]) * gone(b, i))
                .filter(|&w| w >= THIN)
                .sum()
        };
        // The share of the second arm's lift line `j` has at place `i`.
        let share = |j: usize, i: usize| match j {
            0 => places[i].1,
            j => gone(j - 1, i),
        };
        // The way out from an arm's edge at place `i` of it: along the end line there, square to
        // the edge where the edge ends.
        // The way out from each arm's edge, square to its road where each place is.
        let square: Vec<V2> = places
            .iter()
            .map(|&(p, _, place)| {
                if place == Place::Edge(1) {
                    let spine = &arms[next].spine;
                    spine.square(spine.locate(p).0)
                } else {
                    let spine = &arms[k].spine;
                    scale(spine.square(spine.locate(p).0), -1.0)
                }
            })
            .collect();
        let out_at = |arm: usize, i: usize| -> V2 {
            let (out, slant, left, all) = if arm == 0 {
                (
                    square[i],
                    slant_a,
                    run[first_ends] - run[i],
                    run[first_ends],
                )
            } else {
                (
                    square[i],
                    slant_b,
                    run[i] - run[second_starts],
                    whole - run[second_starts],
                )
            };
            // (The way along an aslant end line turns to the square over the edge, but no further
            // than `SLANT_RUN` from the end line: along a longer edge the road turns under the
            // two ways, and a mix of two ways far apart is short, which narrows the bands.)
            let over = all.min(SLANT_RUN);
            if over <= HAIR {
                out
            } else {
                mix(out, slant, (1.0 - (all - left) / over).clamp(0.0, 1.0))
            }
        };
        // Where each line turns the corner in one place: as far from each arm's edge as the line
        // is where that arm's edge ends, followed along the two roads (where they do not cross
        // that far out, along the lines square to the edges at the corner).
        let turned: Vec<V2> = (0..=bands.len())
            .map(|j| {
                let Shape::Corner { v, .. } = sector.shape else {
                    return [0.0, 0.0];
                };
                let (off_a, off_b) = (off_at(j, first_ends), off_at(j, second_starts));
                let (ka, kb) = (arms[k].spine.locate(v).0, arms[next].spine.locate(v).0);
                let followed = arms[k]
                    .spine
                    .crossings(
                        starts[k][1].1 - off_a,
                        &arms[next].spine,
                        starts[next][0].1 + off_b,
                    )
                    .into_iter()
                    .min_by(|x, y| {
                        ((x.0 - ka).abs() + (x.1 - kb).abs())
                            .total_cmp(&((y.0 - ka).abs() + (y.1 - kb).abs()))
                    });
                if let Some((s, _)) = followed {
                    return arms[k].spine.at(s, starts[k][1].1 - off_a);
                }
                let (oa, ob) = (
                    scale(arms[k].spine.square(ka), -1.0),
                    arms[next].spine.square(kb),
                );
                let lean = dot(oa, ob);
                add(
                    v,
                    scale(
                        add(
                            scale(oa, off_a - off_b * lean),
                            scale(ob, off_b - off_a * lean),
                        ),
                        1.0 / (1.0 - lean * lean).max(1.0e-9),
                    ),
                )
            })
            .collect();
        // (A line that turns a hair from where it ends on an arm's end line, a sharp corner at the
        // end line found along the chords of the roads, turns there: the corner is one for both
        // arms, not two a centimetre apart with a sliver between.)
        let turned: Vec<V2> = turned
            .into_iter()
            .enumerate()
            .map(|(j, t)| {
                [from[j], to[j]]
                    .into_iter()
                    .find(|&e| length(sub(t, e)) <= TURN_SNAP)
                    .unwrap_or(t)
            })
            .collect();
        // Where line `j` of the strip is at place `i`.
        let on_line = |j: usize, i: usize| -> V2 {
            let (p, _, place) = places[i];
            if j == 0 {
                return p;
            }
            if i == 0 {
                return from[j];
            }
            if i == last {
                return to[j];
            }
            let off = off_at(j, i);
            if off == 0.0 {
                return p;
            }
            let Shape::Corner { arc, .. } = sector.shape else {
                return add(
                    p,
                    scale(out_at(usize::from(place == Place::Edge(1)), i), off),
                );
            };
            let turned = turned[j];
            // The line goes round the corner by an arc of its own where it has the room for one.
            let widest = (first_ends..=second_starts)
                .map(|i| off_at(j, i))
                .fold(0.0, f64::max);
            let own_arc = arc.filter(|&(radius, ..)| radius - widest >= LEAST_BAND_RADIUS);
            match (place, own_arc) {
                (Place::Arc(_), Some((radius, centre, ..))) => {
                    add(centre, scale(sub(p, centre), (radius - off) / radius))
                }
                (Place::Arc(_) | Place::Sharp, _) => turned,
                (Place::Edge(_), Some(_)) => add(
                    p,
                    scale(out_at(usize::from(place == Place::Edge(1)), i), off),
                ),
                (Place::Edge(arm), None) => {
                    // (Beside an arm's edge as far as the place it turns the corner in.)
                    let spine = if arm == 0 {
                        &arms[k].spine
                    } else {
                        &arms[next].spine
                    };
                    let beside = add(p, scale(out_at(arm, i), off));
                    if spine.locate(turned).0 - spine.locate(beside).0 > HAIR {
                        beside
                    } else {
                        turned
                    }
                }
            }
        };
        // What lifts line `line` at place `i`: the share of the second arm's lift, and for a line
        // beyond the road's edge the place of the edge it lies beside. The place where a line
        // turns the corner is as much the one arm's as the other's, whichever side it is come to
        // from, and lies beside the edge's middle.
        let middle = (first_ends + second_starts) / 2;
        let share_of = |i: usize| places[i].1;
        let lift_of = |line: usize, i: usize| -> (f64, Option<usize>) {
            if line == 0 {
                return (share(0, i), None);
            }
            let turning = i > 0
                && i < last
                && matches!(sector.shape, Shape::Corner { .. })
                && length(sub(on_line(line, i), on_line(line, middle))) <= HAIR;
            if turning {
                (0.5, Some(middle))
            } else {
                (share(line, i), Some(i))
            }
        };
        for j in 0..bands.len() {
            let corner = |mesh: &mut Mesh, line: usize, i: usize| At {
                point: {
                    let (share, beside) = lift_of(line, i);
                    let beside = beside.map(|n| mesh.point(on_line(0, n), on_edge(k, share_of(n))));
                    let lift = Lift {
                        sector: k,
                        line,
                        share,
                        beside,
                    };
                    mesh.point(on_line(line, i), Some(lift))
                },
                fade: share_of(i),
                across: (line - j) as f64,
                along: run[i],
            };
            // A band only one of the arms has is that arm's all the way.
            let both = first.bands.contains(&bands[j]) && second.bands.contains(&bands[j]);
            let what = |later: bool| What::Strip {
                sector: k,
                band: bands[j],
                second: if both {
                    later
                } else {
                    !first.bands.contains(&bands[j])
                },
                length: whole,
            };
            // Where the band's outer line turns the corner in one place far from the inner line
            // (between two roads that part slowly), the band is laid across from the one road's
            // side to the other's, not as faces drawn out to that place.
            let outer: Vec<V2> = (0..=last).map(|i| on_line(j + 1, i)).collect();
            let turns_in = |i: usize| {
                i > 0
                    && i < last
                    && matches!(sector.shape, Shape::Corner { .. })
                    && length(sub(outer[i], outer[middle])) <= HAIR
            };
            let run_of = (1..last).find(|&i| turns_in(i)).map(|from| {
                let to = (from..last)
                    .take_while(|&i| turns_in(i))
                    .last()
                    .unwrap_or(from);
                (from, to)
            });
            let across = run_of.filter(|&(from, to)| {
                (from..=to).any(|i| length(sub(on_line(j, i), outer[from])) > LONG)
            });
            for i in 0..last {
                if across.is_some_and(|(from, to)| i >= from && i < to) {
                    continue;
                }
                let ring = [
                    corner(&mut mesh, j, i),
                    corner(&mut mesh, j, i + 1),
                    corner(&mut mesh, j + 1, i + 1),
                    corner(&mut mesh, j + 1, i),
                ];
                mesh.face(&ring, what(places[i].1 + places[i + 1].1 > 1.0 - 1.0e-9))?;
            }
            if let Some((from, to)) = across {
                let turn = outer[from];
                // The inner line's corners from either end of the run to its middle, each with
                // how far from the turning place it is.
                let middle = (from..=to)
                    .rev()
                    .find(|&i| places[i].1 <= 0.5)
                    .unwrap_or(from);
                // The picture is laid as a strip of the band running from the turning place to
                // the middle of the inner line: along it in metres, across it as a share of the
                // band's width with the turning place half way, the first road's side nearer the
                // picture's start (so each face shows the part of the picture it covers, as a
                // face of the strip beside it does).
                let axis = {
                    let d = sub(on_line(j, middle), turn);
                    let l = length(d).max(HAIR);
                    scale(d, 1.0 / l)
                };
                let mut normal = [-axis[1], axis[0]];
                if dot(sub(on_line(j, from), turn), normal) > 0.0 {
                    normal = scale(normal, -1.0);
                }
                let width = wide_a[j].max(wide_b[j]).max(THIN);
                let laid = |at: At, p: V2| At {
                    along: dot(sub(p, turn), axis),
                    across: 0.5 + dot(sub(p, turn), normal) / width,
                    ..at
                };
                let mut chains: [Vec<(At, f64)>; 2] = [Vec::new(), Vec::new()];
                let start = laid(corner(&mut mesh, j + 1, from), turn);
                for (slot, order) in [
                    (0, (from..=middle).collect::<Vec<usize>>()),
                    (1, (middle..=to).rev().collect()),
                ] {
                    chains[slot].push((start, 0.0));
                    for i in order {
                        let p = on_line(j, i);
                        let at = laid(corner(&mut mesh, j, i), p);
                        // (Corners told in their order are no nearer than those before them.)
                        let before = chains[slot][chains[slot].len() - 1];
                        if before.0.point != at.point {
                            let gone = length(sub(p, turn)).max(before.1);
                            chains[slot].push((at, gone));
                        }
                    }
                }
                zip(&mut mesh, &chains[0], &chains[1], what(false))?;
            }
        }
        mesh.piece.bands.push(bands);
    }
    one_sheet(&mesh.piece)?;
    Ok(mesh.piece)
}

/// Refused, with the place, unless the piece's faces lie side by side as one sheet: no edge of
/// more than two faces, two faces either side of every edge they share (not folded over one
/// another), and a rim that does not cross itself (no part of the piece over another).
fn one_sheet(piece: &Piece) -> Result<(), String> {
    let refused = |what: &str, p: V2| {
        Err(format!(
            "the junction's middle {what} at x {:.1} m, z {:.1} m",
            p[0], p[1]
        ))
    };
    // Each edge as its faces run round it (every face runs clockwise): how many run it each way.
    let mut edges: std::collections::BTreeMap<(usize, usize), [usize; 2]> =
        std::collections::BTreeMap::new();
    for face in &piece.faces {
        let ring: &[usize] = if face.is_triangle() {
            &[0, 1, 2]
        } else {
            &[0, 1, 3, 2]
        };
        for k in 0..ring.len() {
            let (a, b) = (
                face.at[ring[k]].point,
                face.at[ring[(k + 1) % ring.len()]].point,
            );
            let entry = edges.entry((a.min(b), a.max(b))).or_default();
            entry[usize::from(a > b)] += 1;
        }
    }
    let mut rim: Vec<(V2, V2)> = Vec::new();
    for (&(a, b), &[up, down]) in &edges {
        let p = piece.points[a];
        if up + down > 2 {
            return refused("has an edge of more than two faces", p);
        }
        if up > 1 || down > 1 {
            return refused("is folded over itself", p);
        }
        if up + down == 1 {
            rim.push((p, piece.points[b]));
        }
    }
    // (Two rim edges cross where each has the other's ends on either side of it.)
    let side = |p: V2, (a, b): (V2, V2)| cross(sub(b, a), sub(p, a));
    for (i, &e) in rim.iter().enumerate() {
        for &f in &rim[i + 1..] {
            let shared = [e.0, e.1]
                .iter()
                .any(|&p| length(sub(p, f.0)) <= WELD || length(sub(p, f.1)) <= WELD);
            if shared {
                continue;
            }
            let (e0, e1) = (side(f.0, e), side(f.1, e));
            let (f0, f1) = (side(e.0, f), side(e.1, f));
            if e0 * e1 < -NO_AREA * NO_AREA && f0 * f1 < -NO_AREA * NO_AREA {
                return refused("lies over itself", e.0);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// An arm leaving the place (0, 0) at `degrees`, its road `half` wide each side, its end line
    /// `reach` out, with the bands `bands` (band, width) on both sides.
    fn arm(degrees: f64, half: f64, reach: f64, bands: &[(Band, f64)]) -> Arm {
        let a = degrees.to_radians();
        let way = [portable::cos(a), portable::sin(a)];
        let side = |sign: f64| {
            let out = [way[1] * sign, -way[0] * sign];
            let at = |off: f64| [way[0] * reach + out[0] * off, way[1] * reach + out[1] * off];
            let mut points = vec![at(half)];
            let mut off = half;
            for (_, width) in bands {
                off += width;
                points.push(at(off));
            }
            ArmSide {
                points,
                bands: bands.iter().map(|b| b.0).collect(),
            }
        };
        Arm::straight(way, [side(1.0), side(-1.0)], reach).unwrap()
    }

    /// The straight roads of arms leaving the place (0, 0) at `angles` (radians), as `reaches`
    /// takes them.
    fn straight_spines(angles: &[f64]) -> Vec<Spine> {
        angles
            .iter()
            .map(|&a| {
                let way = [portable::cos(a), portable::sin(a)];
                Spine::straight([0.0, 0.0], way, [way[1], -way[0]]).unwrap()
            })
            .collect()
    }

    #[test]
    fn a_narrow_road_that_meets_a_wide_one_again_further_on_ends_by_the_place_they_part() {
        // The wide road leaves to the left; the narrow one leaves to the right, 32 degrees off the
        // wide road's line, and turns back to cross it 300 m out. Their edges cross by the place,
        // a little behind it along the wide road.
        let wide = Spine::straight([0.0, 0.0], [-1.0, 0.0], [0.0, 1.0]).unwrap();
        let slant = 148.0f64.to_radians();
        let way = [-portable::cos(slant), -portable::sin(slant)];
        let clockwise = |t: V2| [t[1], -t[0]];
        let turned = [0.0, -1.0];
        let back = [-1.0, 0.0];
        let up = [-0.6, 0.8];
        let bends = [
            ([40.0 * way[0], 40.0 * way[1]], turned),
            ([40.0 * way[0], 40.0 * way[1] - 30.0], back),
            ([-250.0, 40.0 * way[1] - 30.0], up),
        ];
        let mut places = vec![(0.0, [0.0, 0.0], clockwise(way))];
        for (at, next) in bends {
            let (s, last, _) = *places.last().unwrap();
            let run = length(sub(at, last));
            places.push((s + run, at, clockwise(next)));
        }
        let narrow = Spine::new(places, way, up).unwrap();
        let reach = reaches(
            &[narrow, wide],
            &[[2.0; 2], [4.0; 2]],
            &[[4.0; 2], [6.0; 2]],
            &[[false; 2]; 2],
            &[3.0; 2],
        );
        assert!(reach.iter().all(|&r| r < 25.0), "{reach:?}");
    }

    const WALK: [(Band, f64); 3] = [
        (Band::Kerb, 0.02),
        (Band::Sidewalk, 2.0),
        (Band::Verge, 1.0),
    ];
    const VERGE: [(Band, f64); 1] = [(Band::Verge, 1.5)];

    /// An arm told by its direction in degrees, its half width and its bands with their widths.
    type ArmSpec<'a> = (f64, f64, &'a [(Band, f64)]);

    /// The arms of a junction with their end lines where `reaches` puts them.
    fn arms_of(spec: &[ArmSpec], radius: f64) -> (Vec<Arm>, Vec<f64>) {
        let half: Vec<[f64; 2]> = spec.iter().map(|s| [s.1; 2]).collect();
        let outer: Vec<[f64; 2]> = spec
            .iter()
            .map(|s| [s.1 + s.2.iter().map(|b| b.1).sum::<f64>(); 2])
            .collect();
        let angles: Vec<f64> = spec.iter().map(|s| s.0.to_radians()).collect();
        let radii = vec![radius; spec.len()];
        let walks: Vec<[bool; 2]> = spec
            .iter()
            .map(|s| [s.2.iter().any(|b| b.0 == Band::Sidewalk); 2])
            .collect();
        let reach = reaches(&straight_spines(&angles), &half, &outer, &walks, &radii);
        (
            spec.iter()
                .zip(&reach)
                .map(|(s, &r)| arm(s.0, s.1, r, s.2))
                .collect(),
            radii,
        )
    }

    fn area(piece: &Piece, face: &Face) -> f64 {
        let ring: Vec<V2> = if face.is_triangle() {
            vec![0, 1, 2]
        } else {
            vec![0, 1, 3, 2]
        }
        .into_iter()
        .map(|k| piece.points[face.at[k].point])
        .collect();
        (0..ring.len())
            .map(|k| cross(ring[k], ring[(k + 1) % ring.len()]))
            .sum::<f64>()
            / 2.0
    }

    /// The piece is one sheet: every face runs clockwise, every edge is shared by two faces or is
    /// on the rim, and no corner lies on the middle of a rim edge or of an edge between faces.
    fn check(piece: &Piece) {
        let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for face in &piece.faces {
            assert!(area(piece, face) < -NO_AREA, "a face turned over or flat");
            let ring: Vec<usize> = if face.is_triangle() {
                vec![0, 1, 2]
            } else {
                vec![0, 1, 3, 2]
            }
            .into_iter()
            .map(|k| face.at[k].point)
            .collect();
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                assert_ne!(a, b);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        for (&(a, b), &count) in &edges {
            assert!(count <= 2, "an edge of {count} faces");
            let (p, q) = (piece.points[a], piece.points[b]);
            let d = sub(q, p);
            for (k, &x) in piece.points.iter().enumerate() {
                if k == a || k == b {
                    continue;
                }
                let t = dot(sub(x, p), d) / dot(d, d);
                let off = cross(sub(x, p), d).abs() / length(d);
                assert!(
                    !(t > 1.0e-6 && t < 1.0 - 1.0e-6 && off < 1.0e-3),
                    "corner {x:?} lies on the edge {p:?} to {q:?}"
                );
            }
        }
        // The rim is one closed line: each of its corners is on two rim edges.
        let mut rim: BTreeMap<usize, usize> = BTreeMap::new();
        for (&(a, b), _) in edges.iter().filter(|e| *e.1 == 1) {
            *rim.entry(a).or_default() += 1;
            *rim.entry(b).or_default() += 1;
        }
        assert!(
            rim.values().all(|&c| c == 2),
            "the rim is not one closed line"
        );
    }

    fn count(piece: &Piece, what: impl Fn(&What) -> bool) -> usize {
        piece.faces.iter().filter(|f| what(&f.what)).count()
    }

    #[test]
    fn a_t_junction_is_rows_a_core_and_two_corners() {
        let (arms, radii) = arms_of(
            &[(0.0, 4.0, &WALK), (90.0, 3.0, &WALK), (180.0, 4.0, &WALK)],
            5.0,
        );
        let piece = build(&arms, &radii, &vec![false; arms.len()], ROW).unwrap();
        check(&piece);
        // The core is the through road's face between the side road's corners.
        assert_eq!(count(&piece, |w| *w == What::Core), 1);
        // Two rounded corners, each a fan in two halves.
        let fans = count(&piece, |w| matches!(w, What::Road { beside: true, .. }));
        assert!(fans >= 4 && fans % 2 == 0, "{fans}");
        // The far side's strips run straight: three bands on each of the three stretches.
        assert_eq!(piece.bands.len(), 3);
        assert!(piece.bands.iter().all(|b| b.len() == 3));
        // Every end line's corners are corners of the piece.
        for arm in &arms {
            for side in &arm.sides {
                for p in &side.points {
                    assert!(piece.points.iter().any(|q| length(sub(*p, *q)) < 1.0e-9));
                }
            }
        }
    }

    #[test]
    fn crossroads_ys_forks_and_unlike_arms_are_one_sheet() {
        let walk: &[(Band, f64)] = &WALK;
        let verge: &[(Band, f64)] = &VERGE;
        let cases: Vec<(Vec<ArmSpec>, f64)> = vec![
            (
                vec![
                    (0.0, 4.0, walk),
                    (90.0, 4.0, walk),
                    (180.0, 4.0, walk),
                    (270.0, 4.0, walk),
                ],
                6.0,
            ),
            (
                vec![
                    (10.0, 4.0, walk),
                    (70.0, 3.0, verge),
                    (190.0, 4.0, walk),
                    (250.0, 3.0, verge),
                ],
                4.0,
            ),
            (
                vec![(0.0, 4.0, walk), (120.0, 4.0, verge), (240.0, 3.0, walk)],
                6.0,
            ),
            (
                vec![(0.0, 4.0, walk), (28.0, 3.0, walk), (180.0, 4.0, walk)],
                3.0,
            ),
            (
                vec![(0.0, 4.0, verge), (150.0, 2.5, verge), (180.0, 4.0, verge)],
                0.0,
            ),
            (
                vec![(0.0, 4.0, walk), (60.0, 3.0, walk), (120.0, 3.0, verge)],
                2.0,
            ),
            (vec![(0.0, 4.0, walk), (90.0, 4.0, walk)], 5.0),
            (vec![(0.0, 4.0, walk), (180.0, 4.0, verge)], 5.0),
            (
                vec![
                    (0.0, 4.0, walk),
                    (72.0, 4.0, walk),
                    (144.0, 4.0, walk),
                    (216.0, 4.0, walk),
                    (288.0, 4.0, walk),
                ],
                3.0,
            ),
            (
                vec![(0.0, 4.0, walk), (90.0, 3.0, walk), (172.0, 4.0, walk)],
                1.0,
            ),
        ];
        for (spec, radius) in cases {
            let (arms, radii) = arms_of(&spec, radius);
            let piece = build(&arms, &radii, &vec![false; arms.len()], ROW)
                .unwrap_or_else(|e| panic!("{spec:?}: {e}"));
            check(&piece);
        }
    }

    /// A sidewalk only the through road has goes round the corner into the side road and ends
    /// there; at a corner told to be short it ends on its own road, before the corner.
    #[test]
    fn a_band_one_road_has_ends_past_the_corner_or_before_a_short_one() {
        let (arms, radii) = arms_of(
            &[(0.0, 4.0, &WALK), (90.0, 3.0, &VERGE), (180.0, 4.0, &WALK)],
            5.0,
        );
        // How far along the side road (which runs up z) the first corner's sidewalk reaches.
        let walk_reach = |piece: &Piece| {
            piece
                .faces
                .iter()
                .filter(|f| {
                    matches!(
                        f.what,
                        What::Strip {
                            sector: 0,
                            band: Band::Sidewalk,
                            ..
                        }
                    )
                })
                .flat_map(|f| f.at.iter().map(|at| piece.points[at.point][1]))
                .fold(f64::MIN, f64::max)
        };
        // The through road's sidewalk ends this far up z where it runs straight.
        let own = 4.0 + 0.02 + 2.0;
        let round = build(&arms, &radii, &[false; 3], ROW).unwrap();
        check(&round);
        assert!(walk_reach(&round) > own + 1.0, "{}", walk_reach(&round));
        let short = build(&arms, &radii, &[true, false, false], ROW).unwrap();
        check(&short);
        assert!(walk_reach(&short) < own + 1.0e-6, "{}", walk_reach(&short));
        // The other corner is as it was: only the corner told to be short is.
        let other = |piece: &Piece| count(piece, |w| matches!(w, What::Strip { sector: 1, .. }));
        assert_eq!(other(&round), other(&short));
    }

    /// In a fork at a small angle a band whose outer line turns in one place far from the road is
    /// laid across from the one road's side to the other's: every face of it shows a part of the
    /// picture as wide as it is long, none a line of the picture drawn over its width.
    #[test]
    fn a_band_laid_across_a_fork_shows_its_picture_on_every_face() {
        let wide: &[(Band, f64)] = &[
            (Band::Kerb, 0.02),
            (Band::Sidewalk, 2.0),
            (Band::Verge, 6.0),
        ];
        let (arms, radii) = arms_of(
            &[(0.0, 4.0, wide), (12.0, 3.0, wide), (180.0, 4.0, wide)],
            1.5,
        );
        let piece = build(&arms, &radii, &[false; 3], ROW).unwrap();
        check(&piece);
        // (The place the band's outer line turns in starts the faces laid across: half way across
        // the picture.)
        let laid_across = |f: &&Face| f.at.iter().any(|at| at.across == 0.5);
        let strips: Vec<&Face> = piece
            .faces
            .iter()
            .filter(|f| matches!(f.what, What::Strip { .. }))
            .collect();
        assert!(strips.iter().any(laid_across), "no band is laid across");
        for face in strips {
            let corners: Vec<At> = if face.is_triangle() {
                face.at[..3].to_vec()
            } else {
                face.at.to_vec()
            };
            // Each of the face's triangles: its area on the plan and in the picture (along in
            // metres, across as a share of the band).
            for t in [[0, 1, 2], [1, 3, 2]].iter().take(corners.len() - 2) {
                let [a, b, c] = t.map(|k| corners[k]);
                let at = |x: At| piece.points[x.point];
                let plan = cross(sub(at(b), at(a)), sub(at(c), at(a))).abs();
                let place = |x: At| [x.along, x.across];
                let shown = cross(sub(place(b), place(a)), sub(place(c), place(a))).abs();
                assert!(
                    plan < 0.02 || shown > 0.02 * plan,
                    "a {:?} face at {:?} shows {shown} of its picture over {plan} m2",
                    face.what,
                    t.map(|k| at(corners[k]))
                );
            }
        }
    }

    #[test]
    fn end_lines_too_near_are_refused() {
        let walk: &[(Band, f64)] = &WALK;
        let arms = vec![
            arm(0.0, 4.0, 2.0, walk),
            arm(90.0, 4.0, 2.0, walk),
            arm(180.0, 4.0, 2.0, walk),
        ];
        assert!(build(&arms, &[5.0; 3], &[false; 3], ROW).is_err());
    }
}
