//! The land beside the roads when it follows them (`road_line::LandBuild::Eased`): at a road's edge
//! the land has the road's height (and an offset a point may give it), and it eases from there to
//! the stage's flat height over an ease distance, along a curve of a chosen shape. Where the eased
//! land of two roads (or of two parts of one road, the legs of a hairpin) overlaps, the heights are
//! blended into one surface: every road proposes its own land, weighted all at its edge and nothing
//! where its ease ends, and the flat ground takes a weight of its own, so the land between two raised
//! roads never rises above the higher one, has no step, and comes down to the flat height where no
//! road reaches.
//!
//! The settings are kept on the points of a road line (`PointLand`): a point that has them is a
//! knot, and between two knots the land's settings ease straight along the road. A road whose
//! points set nothing has the defaults: the ease distance worked out from the height of the road
//! over the flat ground (`auto_ease`), the smooth curve and no offset.
//!
//! Heights are metres above the stage's flat ground; everything is worked out with the four basic
//! operations and square roots, so the same roads make the same land on every machine.

use super::land_grain::Grain;
use super::road_line::{V2, dist, side_of, sub};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// The ease distances a point may set, in millimetres.
pub const EASES: RangeInclusive<i32> = 1_000..=200_000;
/// The offsets of the land at the road's edge a point may set, in millimetres.
pub const OFFSETS: RangeInclusive<i32> = -20_000..=20_000;
/// The longest ease distance, in metres (what the default never goes past either).
pub const MOST_EASE: f64 = 200.0;
/// The default ease distance is this many times the height of the land at the road's edge over
/// the flat ground (so the smooth curve is no steeper than about 1 in 2 at its steepest), and never
/// less than the ground the section lays.
pub const AUTO_RUN: f64 = 3.0;
/// The widest a face of eased ground is across the road, in metres.
pub const GROUND_STEP: f64 = 16.0;
/// A road whose land is everywhere within this of the flat height, in metres, keeps the ground's
/// two faces across each side (more would only lie flat).
const LEVEL: f64 = 1.0e-3;
/// The least distance along a road, in metres, over which two parts of it near a place are taken as
/// one stretch of it (see `Land::height`); farther from the place, the distance is the place's own
/// from the road.
const BRANCH: f64 = 4.0;
/// The side of a square of the index of the roads' parts, in metres.
const SQUARE: f64 = 64.0;
/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// The curve the land follows from the road's edge to the flat ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EaseShape {
    /// Level at the road's edge and at the flat ground, steepest half way.
    #[default]
    Smooth,
    /// One even slope.
    Linear,
    /// Steep by the road, then levelling out into the flat ground: a bank with a long foot.
    SteepFirst,
    /// Level by the road (a shelf), then falling ever steeper to the flat ground.
    GentleFirst,
}

impl EaseShape {
    pub const ALL: [EaseShape; 4] = [
        EaseShape::Smooth,
        EaseShape::Linear,
        EaseShape::SteepFirst,
        EaseShape::GentleFirst,
    ];

    /// The name the editor shows.
    pub fn name(self) -> &'static str {
        match self {
            EaseShape::Smooth => "smooth",
            EaseShape::Linear => "even slope",
            EaseShape::SteepFirst => "steep, then flat",
            EaseShape::GentleFirst => "flat, then steep",
        }
    }

    /// How much of the way from the road's edge height to the flat height the land has come a
    /// share `u` (0 to 1) of the ease distance out: 0 at the edge, 1 at the end, never back.
    pub fn fall(self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        match self {
            EaseShape::Smooth => u * u * (3.0 - 2.0 * u),
            EaseShape::Linear => u,
            EaseShape::SteepFirst => 1.0 - (1.0 - u) * (1.0 - u),
            EaseShape::GentleFirst => u * u,
        }
    }

    fn is_default(&self) -> bool {
        *self == EaseShape::Smooth
    }
}

fn is_zero(mm: &i32) -> bool {
    *mm == 0
}

/// How the land beside the road looks from a point of a road line on, until the next point that
/// sets it (the settings ease straight between the two).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointLand {
    /// How far from the road's edge the land reaches the flat ground, in millimetres; none is the
    /// default (`auto_ease`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ease: Option<i32>,
    #[serde(default, skip_serializing_if = "EaseShape::is_default")]
    pub shape: EaseShape,
    /// The land's height at the road's edge over the road's own, in millimetres (below it when
    /// negative: a ditch).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: i32,
}

impl PointLand {
    /// Why the settings are past their limits, if they are.
    pub fn problem(&self) -> Option<String> {
        if let Some(mm) = self.ease
            && !EASES.contains(&mm)
        {
            return Some(format!(
                "the land's ease distance is {:.1} m, it goes from {:.0} to {:.0} m",
                f64::from(mm) / MM,
                f64::from(*EASES.start()) / MM,
                f64::from(*EASES.end()) / MM
            ));
        }
        if !OFFSETS.contains(&self.offset) {
            return Some(format!(
                "the land's offset at the road's edge is {:.1} m, it goes from {:.0} to {:.0} m",
                f64::from(self.offset) / MM,
                f64::from(*OFFSETS.start()) / MM,
                f64::from(*OFFSETS.end()) / MM
            ));
        }
        None
    }

    /// The ease distance in metres where the land at the road's edge is `edge` metres over the flat
    /// ground and the section lays `ground` metres of ground.
    fn ease_at(&self, ground: f64, edge: f64) -> f64 {
        self.ease
            .map_or_else(|| auto_ease(ground, edge), |mm| f64::from(mm) / MM)
    }
}

/// The default ease distance, in metres, where the land at the road's edge is `edge` metres over
/// (or under) the flat ground and the section lays `ground` metres of ground.
pub fn auto_ease(ground: f64, edge: f64) -> f64 {
    ground.max(AUTO_RUN * edge.abs()).min(MOST_EASE)
}

/// The land's settings at a place along a road: the two knots either side and how far it is
/// between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Here {
    before: PointLand,
    after: PointLand,
    t: f64,
}

impl Here {
    /// The settings a road whose points set none has everywhere.
    pub const DEFAULT: Here = Here {
        before: PointLand {
            ease: None,
            shape: EaseShape::Smooth,
            offset: 0,
        },
        after: PointLand {
            ease: None,
            shape: EaseShape::Smooth,
            offset: 0,
        },
        t: 0.0,
    };

    fn lerp(&self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.t
    }

    /// The land's offset at the road's edge, in metres.
    pub fn offset(&self) -> f64 {
        self.lerp(
            f64::from(self.before.offset) / MM,
            f64::from(self.after.offset) / MM,
        )
    }

    /// The ease distance, in metres, where the land at the road's edge is `edge` metres over the
    /// flat ground and the section lays `ground` metres of ground.
    pub fn ease(&self, ground: f64, edge: f64) -> f64 {
        self.lerp(
            self.before.ease_at(ground, edge),
            self.after.ease_at(ground, edge),
        )
    }

    /// How far down from the edge's height the land has come a share `u` of the ease distance out.
    pub fn fall(&self, u: f64) -> f64 {
        self.lerp(self.before.shape.fall(u), self.after.shape.fall(u))
    }

    /// The land's height `beyond` metres out from the road's edge, where the edge's land is `edge`
    /// metres over the flat ground and eases over `ease` metres.
    pub fn height(&self, edge: f64, beyond: f64, ease: f64) -> f64 {
        edge * (1.0 - self.fall(share(beyond, ease)))
    }
}

/// The share of the ease distance `ease` a place `beyond` metres out from the road's edge is at.
fn share(beyond: f64, ease: f64) -> f64 {
    if beyond <= 0.0 {
        0.0
    } else if ease <= 0.0 {
        1.0
    } else {
        (beyond / ease).min(1.0)
    }
}

/// The land's settings along a road: the way along it of each point that sets them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandAlong {
    knots: Vec<(f64, PointLand)>,
    /// How finely the stage's land is laid.
    grain: Grain,
}

impl LandAlong {
    /// The settings of the points that set them, at their ways along the road (ascending), the
    /// land laid as it always was.
    pub fn new(knots: Vec<(f64, PointLand)>) -> Self {
        Self {
            knots,
            grain: Grain::COARSE,
        }
    }

    /// The same settings, the stage's land laid at `grain`.
    pub fn with_grain(self, grain: Grain) -> Self {
        Self { grain, ..self }
    }

    /// How finely the stage's land is laid.
    pub fn grain(&self) -> Grain {
        self.grain
    }

    /// The settings at `way` metres along the road: the knot's own at one, eased straight between
    /// two, the first's before the first and the last's after the last.
    pub fn at(&self, way: f64) -> Here {
        let k = &self.knots;
        match k.partition_point(|(w, _)| *w <= way) {
            _ if k.is_empty() => Here::DEFAULT,
            0 => Here {
                before: k[0].1,
                after: k[0].1,
                t: 0.0,
            },
            n if n == k.len() => Here {
                before: k[n - 1].1,
                after: k[n - 1].1,
                t: 0.0,
            },
            n => {
                let ((a, before), (b, after)) = (k[n - 1], k[n]);
                let t = if b > a { (way - a) / (b - a) } else { 0.0 };
                Here { before, after, t }
            }
        }
    }
}

/// The land of a road at one of its cuts across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandCut {
    /// The middle of the road.
    pub place: V2,
    /// Where each side's verge ends (side 0 is the positive offsets, `road_line::side_of`'s way).
    pub inner: [f64; 2],
    /// The land's height at each side's edge over the flat ground (the offset in).
    pub edge: [f64; 2],
    /// Each side's ease distance.
    pub ease: [f64; 2],
    pub here: Here,
}

impl LandCut {
    /// The land of a cut at `place`, whose verge ends at `inner` each side and whose
    /// road (its sidewalk's top on a side that has one) is `level` metres over the flat ground there,
    /// the section laying `ground` metres of ground each side, with the settings `here`.
    pub fn new(place: V2, inner: [f64; 2], level: [f64; 2], ground: [f64; 2], here: Here) -> Self {
        let edge = level.map(|l| l + here.offset());
        Self {
            place,
            inner,
            edge,
            ease: [here.ease(ground[0], edge[0]), here.ease(ground[1], edge[1])],
            here,
        }
    }

    /// The land's height `beyond` metres out from the verge's edge on `side`, by this cut alone.
    pub fn height(&self, side: usize, beyond: f64) -> f64 {
        self.here.height(self.edge[side], beyond, self.ease[side])
    }

    /// How far from the middle the land of the cut reaches, at the most.
    fn reach(&self) -> f64 {
        (self.inner[0] + self.ease[0]).max(self.inner[1] + self.ease[1])
    }
}

/// How many faces of ground side `side` of a road with the cuts `cuts` has across it, the ground
/// that side as wide as `widest` at the most, the land laid at `grain`: in the coarse grain, two
/// where the land is level everywhere (as the banked ground has), else enough that none is wider
/// than `GROUND_STEP`; in a finer grain, enough that none is wider than the grain (level land is
/// shaped as finely as any).
pub fn ground_faces(cuts: &[LandCut], side: usize, widest: f64, grain: Grain) -> usize {
    if !grain.is_coarse() {
        return ((widest / grain.step()).ceil() as usize).max(2);
    }
    let level = cuts.iter().all(|c| c.edge[side].abs() <= LEVEL);
    if level {
        2
    } else {
        ((widest / GROUND_STEP).ceil() as usize).max(2)
    }
}

/// What a part of a road (between two cuts) says of a place.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// Where the place's foot is along the part: 0 at its first cut, 1 at its second.
    t: f64,
    /// The way of the place's foot along the road, in metres.
    way: f64,
    /// The distance from the road's middle.
    away: f64,
    /// The land's height at the edge it is beside.
    edge: f64,
    /// How far down from it the land has come there (0 to 1).
    fall: f64,
}

/// The land of a stage's roads, as one surface.
#[derive(Clone, Debug)]
pub struct Land {
    roads: Vec<Vec<LandCut>>,
    /// The way along each road of each of its cuts, in metres.
    ways: Vec<Vec<f64>>,
    /// The squares of the index: for each, the parts (road, first cut) whose land may reach it.
    squares: std::collections::HashMap<(i64, i64), Vec<(u32, u32)>>,
}

fn square_of(v: f64) -> i64 {
    (v / SQUARE).floor() as i64
}

impl Land {
    /// The land of the roads whose cuts are `roads` (each road's in order along it).
    pub fn new(roads: Vec<Vec<LandCut>>) -> Self {
        let mut squares: std::collections::HashMap<(i64, i64), Vec<(u32, u32)>> =
            std::collections::HashMap::new();
        for (r, cuts) in roads.iter().enumerate() {
            // The whole road's reach, so that every part that may count where any part does is in
            // the squares (see `BRANCH`).
            let reach = cuts.iter().map(LandCut::reach).fold(0.0, f64::max) + BRANCH;
            for (k, pair) in cuts.windows(2).enumerate() {
                let (a, b) = (pair[0].place, pair[1].place);
                let (x0, x1) = (a[0].min(b[0]) - reach, a[0].max(b[0]) + reach);
                let (z0, z1) = (a[1].min(b[1]) - reach, a[1].max(b[1]) + reach);
                for x in square_of(x0)..=square_of(x1) {
                    for z in square_of(z0)..=square_of(z1) {
                        squares
                            .entry((x, z))
                            .or_default()
                            .push((r as u32, k as u32));
                    }
                }
            }
        }
        let ways = roads
            .iter()
            .map(|cuts| {
                let mut way = 0.0;
                let mut out = Vec::with_capacity(cuts.len());
                for (k, c) in cuts.iter().enumerate() {
                    if k > 0 {
                        way += dist(cuts[k - 1].place, c.place);
                    }
                    out.push(way);
                }
                out
            })
            .collect();
        Self {
            roads,
            ways,
            squares,
        }
    }

    /// The corners (least x and z, most x and z) of a rectangle of the plan outside which the land
    /// is at the flat height; none where there are no roads.
    pub fn bounds(&self) -> Option<(V2, V2)> {
        let mut out: Option<(V2, V2)> = None;
        for cuts in &self.roads {
            let reach = cuts.iter().map(LandCut::reach).fold(0.0, f64::max) + BRANCH;
            for c in cuts {
                let (low, high) = out.get_or_insert((c.place, c.place));
                for axis in 0..2 {
                    low[axis] = low[axis].min(c.place[axis] - reach);
                    high[axis] = high[axis].max(c.place[axis] + reach);
                }
            }
        }
        out
    }

    /// What part `k` of road `r` (between its cuts `k` and `k + 1`) says of `p`; none where the two
    /// cuts are at one place.
    fn seen(&self, r: usize, k: usize, p: V2) -> Option<Seen> {
        let (a, b) = (&self.roads[r][k], &self.roads[r][k + 1]);
        let d = sub(b.place, a.place);
        let l2 = d[0] * d[0] + d[1] * d[1];
        if l2 == 0.0 {
            return None;
        }
        let t = (((p[0] - a.place[0]) * d[0] + (p[1] - a.place[1]) * d[1]) / l2).clamp(0.0, 1.0);
        let foot = [a.place[0] + d[0] * t, a.place[1] + d[1] * t];
        let away = dist(p, foot);
        let off = sub(p, foot);
        let s = side_of(d);
        let lerp = |x: f64, y: f64| x + (y - x) * t;
        // How much of each side the place is on: wholly one beside the part; past the road's end,
        // where the foot is its last cut, going over from one side to the other round it, so the
        // land there has no step where the sides differ.
        let across = if away > 0.0 {
            ((off[0] * s[0] + off[1] * s[1]) / away).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let on = [(1.0 + across) / 2.0, (1.0 - across) / 2.0];
        let (mut edge, mut fall) = (0.0, 0.0);
        for side in 0..2 {
            if on[side] == 0.0 {
                continue;
            }
            let inner = lerp(a.inner[side], b.inner[side]);
            let beyond = away - inner;
            let fall_of = |c: &LandCut| c.here.fall(share(beyond, c.ease[side]));
            edge += on[side] * lerp(a.edge[side], b.edge[side]);
            fall += on[side] * lerp(fall_of(a), fall_of(b));
        }
        Some(Seen {
            t,
            way: lerp(self.ways[r][k], self.ways[r][k + 1]),
            away,
            edge,
            fall,
        })
    }

    /// Whether part `k` of road `r`, whose foot of `p` is `t` along it, is a place of the road
    /// nearer to `p` than the road either side of it: its foot is inside the part, or on a cut
    /// where the part after it (the next with a length) has its foot too, or on the road's end.
    /// A place beside a straight road so sees the road once, at its foot.
    fn nearest_here(&self, r: usize, k: usize, t: f64, p: V2) -> bool {
        let cuts = self.roads[r].len();
        if t > 0.0 && t < 1.0 {
            return true;
        }
        if t <= 0.0 {
            // The cut is seen from the part before it, unless the road starts there.
            return (0..k).rev().all(|j| self.seen(r, j, p).is_none());
        }
        match (k + 1..cuts - 1).find_map(|j| self.seen(r, j, p)) {
            Some(next) => next.t <= 0.0,
            None => true,
        }
    }

    /// How far `p` lies past the nearest road's edge (where its verge ends), in metres: 0 on a
    /// road, infinite where no road's land reaches.
    pub fn past_edge(&self, p: V2) -> f64 {
        let Some(parts) = self.squares.get(&(square_of(p[0]), square_of(p[1]))) else {
            return f64::INFINITY;
        };
        let mut least = f64::INFINITY;
        for &(r, k) in parts {
            let (a, b) = (
                &self.roads[r as usize][k as usize],
                &self.roads[r as usize][k as usize + 1],
            );
            let d = sub(b.place, a.place);
            let l2 = d[0] * d[0] + d[1] * d[1];
            let t = if l2 > 0.0 {
                (((p[0] - a.place[0]) * d[0] + (p[1] - a.place[1]) * d[1]) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let foot = [a.place[0] + d[0] * t, a.place[1] + d[1] * t];
            let off = sub(p, foot);
            let s = side_of(d);
            let side = usize::from(off[0] * s[0] + off[1] * s[1] < 0.0);
            let inner = a.inner[side] + (b.inner[side] - a.inner[side]) * t;
            least = least.min((dist(p, foot) - inner).max(0.0));
        }
        least
    }

    /// The land's height at `p`, in metres over the flat ground: the flat ground's (0) where no
    /// road's land reaches.
    ///
    /// Each part of a road nearer to `p` than the road either side of it proposes its land there
    /// (its edge's height, and how far down from it the land has come), weighted the more the
    /// nearer it is to its edge (all at the edge, nothing where its ease ends), against the flat
    /// ground's weight of one. Parts of one road whose feet lie near one another along it (within the
    /// place's distance from them) are one stretch of it, counted once between them: inside a bend
    /// the two parts either side of a cut are one, while the two legs of a hairpin are two, and their
    /// lands blend as two roads' do, with no step where one leg becomes the nearer.
    pub fn height(&self, p: V2) -> f64 {
        let Some(parts) = self.squares.get(&(square_of(p[0]), square_of(p[1]))) else {
            return 0.0;
        };
        let (mut sum, mut weights) = (0.0, 1.0);
        let (mut at_edge, mut edges) = (0.0, 0.0);
        let mut from = 0;
        while from < parts.len() {
            let r = parts[from].0;
            let to = from + parts[from..].iter().take_while(|q| q.0 == r).count();
            let seen: Vec<Seen> = parts[from..to]
                .iter()
                .filter_map(|&(r, k)| {
                    let seen = self.seen(r as usize, k as usize, p)?;
                    self.nearest_here(r as usize, k as usize, seen.t, p)
                        .then_some(seen)
                })
                .collect();
            from = to;
            for (i, s) in seen.iter().enumerate() {
                if s.fall >= 1.0 {
                    continue;
                }
                // How many of the parts seen are this one's stretch of the road.
                let alike: f64 = seen
                    .iter()
                    .map(|o| {
                        let reach = BRANCH.max(0.5 * (s.away + o.away));
                        let x = (s.way - o.way).abs() / reach;
                        if x >= 1.0 {
                            0.0
                        } else {
                            (1.0 - x) * (1.0 - x) * (1.0 - x)
                        }
                    })
                    .sum();
                debug_assert!(alike >= 1.0, "part {i} is alike itself");
                let share = 1.0 / alike;
                if s.fall <= 0.0 {
                    at_edge += share * s.edge;
                    edges += share;
                    continue;
                }
                let weight = share * (1.0 - s.fall) / s.fall;
                sum += weight * s.edge;
                weights += weight;
            }
        }
        if edges > 0.0 {
            return at_edge / edges;
        }
        sum / weights
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(from: V2, to: V2, level: f64, here: Here) -> Vec<LandCut> {
        let length = dist(from, to);
        let steps = (length / 4.0).ceil() as usize;
        (0..=steps)
            .map(|i| {
                let t = i as f64 / steps as f64;
                LandCut::new(
                    [
                        from[0] + (to[0] - from[0]) * t,
                        from[1] + (to[1] - from[1]) * t,
                    ],
                    [6.0, 6.0],
                    [level, level],
                    [32.0, 32.0],
                    here,
                )
            })
            .collect()
    }

    #[test]
    fn the_shapes_go_from_the_edge_to_the_flat_ground_and_never_back() {
        for shape in EaseShape::ALL {
            assert_eq!(shape.fall(0.0), 0.0, "{shape:?}");
            assert_eq!(shape.fall(1.0), 1.0, "{shape:?}");
            let mut last = 0.0;
            for k in 0..=100 {
                let f = shape.fall(f64::from(k) / 100.0);
                assert!(f >= last, "{shape:?} at {k}");
                last = f;
            }
        }
        assert!(EaseShape::SteepFirst.fall(0.25) > EaseShape::Linear.fall(0.25));
        assert!(EaseShape::GentleFirst.fall(0.25) < EaseShape::Linear.fall(0.25));
    }

    #[test]
    fn the_default_ease_grows_with_the_height_and_keeps_the_ground() {
        assert_eq!(auto_ease(32.0, 0.0), 32.0);
        assert_eq!(auto_ease(32.0, 25.0), 75.0);
        assert_eq!(auto_ease(32.0, -25.0), 75.0);
        assert_eq!(auto_ease(32.0, 1000.0), MOST_EASE);
    }

    #[test]
    fn knots_ease_straight_between_them() {
        let along = LandAlong::new(vec![
            (
                10.0,
                PointLand {
                    ease: Some(20_000),
                    shape: EaseShape::Linear,
                    offset: 0,
                },
            ),
            (
                30.0,
                PointLand {
                    ease: Some(60_000),
                    shape: EaseShape::Linear,
                    offset: -2000,
                },
            ),
        ]);
        assert_eq!(along.at(0.0).ease(32.0, 5.0), 20.0);
        assert_eq!(along.at(20.0).ease(32.0, 5.0), 40.0);
        assert_eq!(along.at(20.0).offset(), -1.0);
        assert_eq!(along.at(99.0).ease(32.0, 5.0), 60.0);
        assert_eq!(LandAlong::default().at(5.0), Here::DEFAULT);
    }

    #[test]
    fn one_road_s_land_is_its_own_curve() {
        let land = Land::new(vec![straight(
            [0.0, 0.0],
            [200.0, 0.0],
            20.0,
            Here::DEFAULT,
        )]);
        // Beside the middle of the road: the edge's height at the verge, the flat ground 60 m out.
        let ease = auto_ease(32.0, 20.0);
        for out in [0.0, 5.0, 15.0, 30.0, 45.0, 59.0, 60.0, 80.0] {
            let p = [100.0, 6.0 + out];
            let want = 20.0 * (1.0 - EaseShape::Smooth.fall(out / ease));
            let got = land.height(p);
            assert!((got - want).abs() < 1.0e-9, "{out}: {got} {want}");
            let q = [100.0, -6.0 - out];
            assert!((land.height(q) - want).abs() < 1.0e-9, "{out} other side");
        }
    }

    #[test]
    fn a_raised_road_on_a_flat_stage_has_slopes_not_a_wall() {
        let land = Land::new(vec![straight(
            [0.0, 0.0],
            [200.0, 0.0],
            25.0,
            Here::DEFAULT,
        )]);
        let mut last = land.height([100.0, 6.0]);
        assert_eq!(last, 25.0);
        let mut steepest: f64 = 0.0;
        for k in 1..=400 {
            let out = f64::from(k) * 0.25;
            let h = land.height([100.0, 6.0 + out]);
            steepest = steepest.max((last - h) / 0.25);
            last = h;
        }
        assert_eq!(last, 0.0);
        // The smooth curve over three times the height: 1 in 2 at its steepest (27 degrees).
        assert!(steepest <= 0.5 + 1.0e-9, "{steepest}");
    }

    #[test]
    fn two_roads_at_different_heights_meet_with_no_step_or_ridge() {
        let land = Land::new(vec![
            straight([0.0, 0.0], [200.0, 0.0], 20.0, Here::DEFAULT),
            straight([0.0, 50.0], [200.0, 50.0], 5.0, Here::DEFAULT),
        ]);
        // Across from the one verge to the other in steps of 5 cm: never a jump, never over the
        // higher edge nor under the flat ground, and each edge's own height at it.
        let mut last = land.height([100.0, 6.0]);
        assert_eq!(last, 20.0);
        for k in 1..=760 {
            let z = 6.0 + f64::from(k) * 0.05;
            let h = land.height([100.0, z]);
            assert!((h - last).abs() < 0.25, "a step at {z}: {last} to {h}");
            assert!((0.0..=20.0).contains(&h), "{z}: {h}");
            last = h;
        }
        assert!((land.height([100.0, 44.0]) - 5.0).abs() < 1.0e-9);
    }

    #[test]
    fn the_legs_of_a_hairpin_share_their_land_with_no_step() {
        // Two legs of one road 30 m apart, one climbing: the place halfway between them is as near
        // to both, so neither may own it alone.
        let mut cuts = straight([0.0, 0.0], [100.0, 0.0], 10.0, Here::DEFAULT);
        let back = straight([100.0, 30.0], [0.0, 30.0], 0.0, Here::DEFAULT);
        for (k, mut c) in back.into_iter().enumerate() {
            c.edge = [2.0 * k as f64 / 25.0; 2];
            cuts.push(c);
        }
        let land = Land::new(vec![cuts]);
        let mut last = land.height([50.0, 6.0]);
        for k in 1..=360 {
            let z = 6.0 + f64::from(k) * 0.05;
            let h = land.height([50.0, z]);
            assert!((h - last).abs() < 0.25, "a step at {z}: {last} to {h}");
            last = h;
        }
    }

    #[test]
    fn the_legs_of_a_hairpin_at_different_heights_blend_with_no_cliff() {
        // A road climbing to 30 m that turns back on itself at the flat height 60 m away: the land
        // between the legs comes down from the high leg's to the low leg's as two roads' lands do,
        // never in a cliff where the other leg becomes the nearer.
        let mut cuts = straight([0.0, 0.0], [200.0, 0.0], 30.0, Here::DEFAULT);
        let mut turn = straight([200.0, 0.0], [200.0, 60.0], 0.0, Here::DEFAULT);
        for (k, c) in turn.iter_mut().enumerate() {
            c.edge = [30.0 * (1.0 - k as f64 / 15.0); 2];
        }
        cuts.extend(turn.into_iter().skip(1));
        cuts.extend(
            straight([200.0, 60.0], [0.0, 60.0], 0.0, Here::DEFAULT)
                .into_iter()
                .skip(1),
        );
        let land = Land::new(vec![cuts.clone()]);
        let apart = Land::new(vec![
            cuts[..51].to_vec(),
            straight([200.0, 60.0], [0.0, 60.0], 0.0, Here::DEFAULT),
        ]);
        let mut last = land.height([80.0, 6.0]);
        assert_eq!(last, 30.0);
        for k in 1..=960 {
            let z = 6.0 + f64::from(k) * 0.05;
            let h = land.height([80.0, z]);
            // (Never steeper than 2 in 1: the land of the nearer leg alone fell 20 m in 4 m here.)
            assert!((h - last).abs() < 0.1, "a cliff at {z}: {last} to {h}");
            assert!((0.0..=30.0).contains(&h), "{z}: {h}");
            // Far from the turn, the legs are as two roads.
            let two = apart.height([80.0, z]);
            assert!((h - two).abs() < 1.0e-9, "{z}: {h} against {two}");
            last = h;
        }
    }

    #[test]
    fn past_a_road_s_end_the_land_goes_round_with_no_step_between_its_sides() {
        let mut cuts = straight([0.0, 0.0], [100.0, 0.0], 12.0, Here::DEFAULT);
        for c in &mut cuts {
            c.edge = [12.0, 4.0];
            c.ease = [40.0, 20.0];
        }
        let land = Land::new(vec![cuts]);
        let mut last = land.height([110.0, 20.0]);
        for k in 1..=800 {
            let z = 20.0 - f64::from(k) * 0.05;
            let h = land.height([110.0, z]);
            // (The sides' edges are 8 m apart in height: it goes over in a slope no steeper than
            // 2 in 1, where it stepped 8 m.)
            assert!((h - last).abs() < 0.1, "a step at {z}: {last} to {h}");
            last = h;
        }
    }

    #[test]
    fn the_land_is_the_same_bytes_every_time() {
        let make = || {
            Land::new(vec![
                straight([0.0, 0.0], [120.0, 40.0], 12.0, Here::DEFAULT),
                straight([10.0, 60.0], [130.0, -20.0], -6.0, Here::DEFAULT),
            ])
        };
        let (a, b) = (make(), make());
        for k in 0..500 {
            let p = [
                f64::from(k % 25) * 6.1 - 10.0,
                f64::from(k / 25) * 5.3 - 30.0,
            ];
            assert_eq!(a.height(p).to_bits(), b.height(p).to_bits());
        }
    }

    #[test]
    fn a_point_s_limits_are_held() {
        let ok = PointLand {
            ease: Some(40_000),
            shape: EaseShape::SteepFirst,
            offset: -1500,
        };
        assert_eq!(ok.problem(), None);
        assert!(
            PointLand {
                ease: Some(500),
                ..ok
            }
            .problem()
            .is_some()
        );
        assert!(
            PointLand {
                offset: 30_000,
                ..ok
            }
            .problem()
            .is_some()
        );
    }
}
