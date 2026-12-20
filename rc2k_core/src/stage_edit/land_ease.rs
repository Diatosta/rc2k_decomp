//! The land beside the roads: at a road's edge the land has the road's height (and an offset a
//! point may give it), and it eases from there to the stage's flat height over an ease distance,
//! along a curve of a chosen shape. Where the land of two roads (or of two parts of one road, the
//! legs of a hairpin) overlaps, the heights are blended into one surface: every road proposes its
//! own land, weighted all at its edge and nothing where its land ends, and the flat ground takes a
//! weight of its own, so the land between two raised roads never rises above the higher one, has no
//! step, and comes down to the flat height where no road reaches.
//!
//! Each side of a road section either follows the road so, or is set to a height (`SetLand`): the
//! land goes from the road's height at the verge's edge to a height over (or under) the road there,
//! or to a fixed level, over the side's own distance, and from that height back to the stage's flat
//! height beyond (`back_run`). Where the section changes along the road the two sections' heights
//! and distances ease into one another (`SideLandAt`), so the land has no step there.
//!
//! The curve, the ease distance of a side that follows the road and the offset at the edge are kept
//! on the points of a road line (`PointLand`): a point that has them is a knot, and between two
//! knots the settings ease straight along the road. A road whose points set nothing has the
//! defaults: the ease distance worked out from the height of the road over the flat ground
//! (`auto_ease`), the smooth curve and no offset.
//!
//! Heights are metres above the stage's flat ground; everything is worked out with the four basic
//! operations and square roots, so the same roads make the same land on every machine.

use super::road_line::{V2, dist, side_of, sub};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// The share of a side's land left, on its way back to the flat ground, under which the bound it
/// gives the land where sides set to heights meet (`Land::height`) is drawn in to the flat ground
/// in step with it, so that the bound has no step where the side's land ends. (Alone, a side's
/// land is its height times the share, well within the bound.)
const BOUND_FADE: f64 = 1.0 / 16.0;

/// How near the flat height land counts as flat, in metres: half the least step of a course's
/// heights (1/65536 m), so land that is laid at the flat height is flat (a road's height worked
/// out along its curve may come a hair off the flat ground where it meets it).
pub const FLAT_WITHIN: f64 = 0.5 / 65536.0;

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
/// The widest a face of a road's ground is across the road, in metres.
pub const GROUND_STEP: f64 = 16.0;
/// The heights a side's land may be set to over (or under) the road, in millimetres.
pub const SET_HEIGHTS: RangeInclusive<i32> = -100_000..=100_000;
/// The distance a side's land takes to its set height unless another is typed, in millimetres.
pub const DEFAULT_SET_EASE: i32 = 12_000;
/// The share of its say a side set to a height gives up on the way from the road's edge to the
/// height (the rest goes on the way back to the flat ground): small, so that within its distance
/// the side's own land counts far more than the flat ground or another road's, and the land between
/// two roads set alike stands no more than a few hundredths over their height.
const SET_SAY: f64 = 1.0 / 16.0;
/// The narrowest the first row of the ground of a side set to a height is, in metres.
const LEAST_FIRST_ROW: f64 = 1.0;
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

/// What a side's set height is measured from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandFrom {
    /// The road's own height at the place: the land follows the road up and down.
    #[default]
    Road,
    /// The stage: a fixed level, on the scale the heights of a road line's points are on.
    Stage,
}

impl LandFrom {
    pub const ALL: [LandFrom; 2] = [LandFrom::Road, LandFrom::Stage];

    /// The name the editor shows.
    pub fn name(self) -> &'static str {
        match self {
            LandFrom::Road => "over the road",
            LandFrom::Stage => "a fixed level",
        }
    }

    fn is_default(&self) -> bool {
        *self == LandFrom::Road
    }
}

/// The land of one side of a road section set to a height: the land goes from the road's height at
/// the verge's edge to `height` over `ease`, along the curve the road's points give the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetLand {
    /// The height, in millimetres: over the road's (under it when negative) from the road, the
    /// level itself from the stage.
    pub height: i32,
    #[serde(default, skip_serializing_if = "LandFrom::is_default")]
    pub from: LandFrom,
    /// How far from the verge's edge the land reaches the height, in millimetres.
    pub ease: i32,
}

impl Default for SetLand {
    /// What a side starts with when it is first set: a shelf at the road's own height, for a
    /// height to be typed.
    fn default() -> Self {
        Self {
            height: 0,
            from: LandFrom::Road,
            ease: DEFAULT_SET_EASE,
        }
    }
}

impl SetLand {
    /// The heights the side may be set to, in millimetres: so far over or under the road, or any
    /// level a point of a road line may fix.
    pub fn heights(from: LandFrom) -> RangeInclusive<i32> {
        match from {
            LandFrom::Road => SET_HEIGHTS,
            LandFrom::Stage => super::road_line::HEIGHTS,
        }
    }

    /// Why the settings are past their limits, if they are.
    pub fn problem(&self) -> Option<String> {
        let heights = Self::heights(self.from);
        if !heights.contains(&self.height) {
            return Some(format!(
                "the land's set height is {:.1} m, it goes from {:.0} to {:.0} m",
                f64::from(self.height) / MM,
                f64::from(*heights.start()) / MM,
                f64::from(*heights.end()) / MM
            ));
        }
        if !EASES.contains(&self.ease) {
            return Some(format!(
                "the distance to the land's set height is {:.1} m, it goes from {:.0} to {:.0} m",
                f64::from(self.ease) / MM,
                f64::from(*EASES.start()) / MM,
                f64::from(*EASES.end()) / MM
            ));
        }
        None
    }

    /// The same height measured from `from`, where the road is `road` millimetres high on the
    /// points' scale: what the editor puts in the box when the choice changes, so the land stays.
    pub fn measured_from(self, from: LandFrom, road: i32) -> SetLand {
        let height = match (self.from, from) {
            (LandFrom::Road, LandFrom::Stage) => self.height.saturating_add(road),
            (LandFrom::Stage, LandFrom::Road) => self.height.saturating_sub(road),
            _ => self.height,
        };
        let (least, most) = Self::heights(from).into_inner();
        SetLand {
            height: height.clamp(least, most),
            from,
            ..self
        }
    }

    /// The height in metres over the stage's flat ground, where the road is `road` metres over it
    /// and the flat ground is at `flat` metres on the points' scale.
    fn target(&self, road: f64, flat: f64) -> f64 {
        let height = f64::from(self.height) / MM;
        match self.from {
            LandFrom::Road => road + height,
            LandFrom::Stage => height - flat,
        }
    }
}

/// The land of one side of a road at a place along it: the side's land in the section before and
/// in the one in force (none: it follows the road), and how far the place is through the ease
/// between them (1 past it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideLandAt {
    pub before: Option<SetLand>,
    pub now: Option<SetLand>,
    pub t: f64,
}

impl SideLandAt {
    /// A side that follows the road.
    pub const FOLLOWS: SideLandAt = SideLandAt {
        before: None,
        now: None,
        t: 1.0,
    };
}

/// How far past the place it reaches a set height `target` metres over the flat ground the land
/// takes to come back to the flat ground, in metres, where the section lays `room` metres of ground
/// past that place: as land of that height at a road's edge does by default (`auto_ease`), so many
/// times the height and never short of the ground.
pub fn back_run(target: f64, room: f64) -> f64 {
    room.max(AUTO_RUN * target.abs()).min(MOST_EASE)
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
}

impl LandAlong {
    /// The settings of the points that set them, at their ways along the road (ascending).
    pub fn new(knots: Vec<(f64, PointLand)>) -> Self {
        Self { knots }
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
    /// Each side's ease distance: how far from the edge the land reaches the flat ground, or its
    /// set height on a side that has one.
    pub ease: [f64; 2],
    /// The height each side's land is set to, over the flat ground: 0 on a side that follows the
    /// road.
    pub target: [f64; 2],
    /// How much of each side is set (0 where it follows the road, 1 where it is set, between the
    /// two through the ease from a section of the one into a section of the other).
    pub set: [f64; 2],
    /// The width of the ground the road's section lays each side.
    pub ground: [f64; 2],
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
            target: [0.0; 2],
            set: [0.0; 2],
            ground,
            here,
        }
    }

    /// The cut with the land of `side` as its section has it at the place (`at`), where the road is
    /// `road` metres over the flat ground and the flat ground is at `flat` metres on the points'
    /// scale. Through the ease between two sections the height and the distance go from the one's
    /// to the other's; a side that follows the road counts as set to the flat ground over its own
    /// ease distance, which alone is the same land.
    pub fn with_side(mut self, side: usize, at: &SideLandAt, road: f64, flat: f64) -> Self {
        if at.before.is_none() && at.now.is_none() {
            return self;
        }
        let follows = self.ease[side];
        let of = |set: Option<SetLand>| match set {
            Some(set) => (set.target(road, flat), f64::from(set.ease) / MM, 1.0),
            None => (0.0, follows, 0.0),
        };
        let (before, now) = (of(at.before), of(at.now));
        let t = at.t.clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        self.target[side] = mix(before.0, now.0);
        self.ease[side] = mix(before.1, now.1);
        self.set[side] = mix(before.2, now.2);
        self
    }

    /// The cut a share `t` of the way from the cut `a` to the cut `b` of one road, its settings
    /// `here`: its place and its measures on the straight between theirs.
    pub fn between(a: &LandCut, b: &LandCut, t: f64, here: Here) -> Self {
        let mix = |x: [f64; 2], y: [f64; 2]| [x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t];
        Self {
            place: mix(a.place, b.place),
            inner: mix(a.inner, b.inner),
            edge: mix(a.edge, b.edge),
            ease: mix(a.ease, b.ease),
            target: mix(a.target, b.target),
            set: mix(a.set, b.set),
            ground: mix(a.ground, b.ground),
            here,
        }
    }

    /// The cut with the land at each side's edge `by` metres higher (the ease distances stay).
    pub fn raised(mut self, by: [f64; 2]) -> Self {
        self.edge = [self.edge[0] + by[0], self.edge[1] + by[1]];
        self
    }

    /// What the cut says of the land `beyond` metres out from the verge's edge on `side`: the
    /// height it proposes, how much of its say is gone there (0 at the edge, 1 where its land
    /// ends; alone, the land is the height times what is left of the say), and how much of its
    /// land is left there on the way back to the flat ground (1 to 0).
    ///
    /// A side that follows the road proposes its edge's height all the way, its say going with the
    /// curve. A side set to a height gives up a small share of its say on the way to the height
    /// (`SET_SAY`) and the rest on the way back to the flat ground, proposing what makes its own
    /// land the curve from the edge to the height and from the height to the flat ground; through
    /// the ease from a section that follows the road the share goes from the whole to the small one,
    /// so the say changes along the road as smoothly as the land does.
    fn says(&self, side: usize, beyond: f64) -> (f64, f64, f64) {
        let (edge, target, ease) = (self.edge[side], self.target[side], self.ease[side]);
        if self.set[side] <= 0.0 {
            let gone = self.here.fall(share(beyond, ease));
            return (edge, gone, 1.0 - gone);
        }
        let kept = self.set[side] * (1.0 - SET_SAY);
        let given = 1.0 - kept;
        if beyond <= ease {
            let s = self.here.fall(share(beyond, ease));
            (
                (edge + (target - edge) * s) / (1.0 - given * s),
                given * s,
                1.0,
            )
        } else {
            let s = self.here.fall(share(beyond - ease, self.back(side)));
            let gone = if s >= 1.0 { 1.0 } else { given + kept * s };
            (target / kept, gone, (1.0 - s).max(0.0))
        }
    }

    /// The land's height `beyond` metres out from the verge's edge on `side`, by this cut alone.
    pub fn height(&self, side: usize, beyond: f64) -> f64 {
        let (edge, target, ease) = (self.edge[side], self.target[side], self.ease[side]);
        if self.set[side] <= 0.0 {
            return self.here.height(edge, beyond, ease);
        }
        if beyond <= ease {
            edge + (target - edge) * self.here.fall(share(beyond, ease))
        } else {
            target * (1.0 - self.here.fall(share(beyond - ease, self.back(side))))
        }
    }

    /// How far past its set height the land of `side` takes to come back to the flat ground.
    fn back(&self, side: usize) -> f64 {
        back_run(self.target[side], self.ground[side] - self.ease[side])
    }

    /// How far from the verge's edge the land of `side` reaches.
    fn land_width(&self, side: usize) -> f64 {
        if self.set[side] > 0.0 {
            self.ease[side] + self.back(side)
        } else {
            self.ease[side]
        }
    }

    /// How far from the middle the land of the cut reaches, at the most.
    fn reach(&self) -> f64 {
        (self.inner[0] + self.land_width(0)).max(self.inner[1] + self.land_width(1))
    }

    /// How far out from the verge's edge row `k` (1 to `faces`) of the ground on `side` lies, the
    /// ground `ground` metres wide and its first `run` metres a ford's bank.
    ///
    /// The rows are of one width, but where the side is set to a height its first row lies where
    /// the land reaches the height (no nearer the edge than `LEAST_FIRST_ROW`, and leaving the rows
    /// beyond it half their width at the least), the others of one width beyond, so the top of the
    /// rise or the foot of the drop lies on a row; through the ease from a section that follows the
    /// road the rows move there.
    pub fn row(&self, side: usize, k: usize, faces: usize, run: f64, ground: f64) -> f64 {
        let span = (ground - run).max(0.0);
        let even = run + span * k as f64 / faces as f64;
        if self.set[side] <= 0.0 || faces < 2 {
            return even;
        }
        let one = span / faces as f64;
        let first = (self.ease[side] - run).clamp(LEAST_FIRST_ROW.min(one), span - one / 2.0);
        let at = run + first + (span - first) * (k - 1) as f64 / (faces - 1) as f64;
        even + (at - even) * self.set[side]
    }
}

/// How many faces of ground side `side` of a road with the cuts `cuts` has across it, the ground
/// that side as wide as `widest` at the most: two where the land is level everywhere, else enough
/// that none is wider than `GROUND_STEP`. The faces are laid so at every grain (each shows the
/// picture across it); a finer grain cuts them afterwards (`land_grain`).
pub fn ground_faces(cuts: &[LandCut], side: usize, widest: f64) -> usize {
    let level = cuts
        .iter()
        .all(|c| c.edge[side].abs() <= LEVEL && c.target[side].abs() <= LEVEL);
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
    /// The height the part proposes there: the land's height at the edge it is beside, where the
    /// land follows the road (`LandCut::says`).
    edge: f64,
    /// How much of the part's say is gone there (0 to 1): how far down from the edge's height the
    /// land has come, where it follows the road.
    fall: f64,
    /// Whether a side the place is beside is set to a height.
    set: bool,
    /// The least and the most height the land of the sides the place is beside goes through (their
    /// edges', the heights they are set to, the flat ground's), each side's drawn in to the flat
    /// ground over the last of its way back to it (`BOUND_FADE`).
    span: (f64, f64),
    /// Whether a side the place is beside proposes a height over the flat ground, and whether
    /// one proposes a height under it, that is not all gone there.
    over: bool,
    under: bool,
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
        let (mut edge, mut fall, mut over, mut under) = (0.0, 0.0, false, false);
        let (mut set, mut span) = (false, (0.0f64, 0.0f64));
        for side in 0..2 {
            if on[side] == 0.0 {
                continue;
            }
            let inner = lerp(a.inner[side], b.inner[side]);
            let beyond = away - inner;
            let (said_a, said_b) = (a.says(side, beyond), b.says(side, beyond));
            edge += on[side] * lerp(said_a.0, said_b.0);
            fall += on[side] * lerp(said_a.1, said_b.1);
            let left = (lerp(said_a.2, said_b.2) / BOUND_FADE).min(1.0);
            for cut in [a, b] {
                set |= cut.set[side] > 0.0;
                for height in [cut.edge[side], cut.target[side]] {
                    span = (span.0.min(height * left), span.1.max(height * left));
                }
            }
            if lerp(said_a.1, said_b.1) < 1.0 {
                over |= said_a.0.max(said_b.0) >= FLAT_WITHIN;
                under |= said_a.0.min(said_b.0) <= -FLAT_WITHIN;
            }
        }
        Some(Seen {
            t,
            way: lerp(self.ways[r][k], self.ways[r][k + 1]),
            away,
            edge,
            fall,
            set,
            span,
            over,
            under,
        })
    }

    /// Whether `p` lies between land over the flat ground and land under it: sides of roads
    /// propose both there, so the land is the roads' to shape though their say may add up to the
    /// flat ground's own height (as on the line behind the end of a road with one side set over
    /// it and the other under it).
    pub fn between(&self, p: V2) -> bool {
        let Some(parts) = self.squares.get(&(square_of(p[0]), square_of(p[1]))) else {
            return false;
        };
        let (mut over, mut under) = (false, false);
        for &(r, k) in parts {
            let (r, k) = (r as usize, k as usize);
            if let Some(seen) = self.seen(r, k, p)
                && (seen.over || seen.under)
                && self.nearest_here(r, k, seen.t, p)
            {
                over |= seen.over;
                under |= seen.under;
            }
        }
        over && under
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
        let (mut set, mut span) = (false, (0.0f64, 0.0f64));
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
                set |= s.set;
                span = (span.0.min(s.span.0), span.1.max(s.span.1));
            }
        }
        if edges > 0.0 {
            return at_edge / edges;
        }
        // A side set to a height proposes more than the height (it gives the flat ground its
        // due, `LandCut::says`), so where the lands of several meet their say adds up past it:
        // the land stays within the heights the sides there go through.
        if set {
            return (sum / weights).clamp(span.0, span.1);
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

    /// The stage's flat ground on the points' scale, in metres.
    const FLAT: f64 = 10.0;

    fn set(height: i32, from: LandFrom, ease: i32) -> SideLandAt {
        SideLandAt {
            before: None,
            now: Some(SetLand { height, from, ease }),
            t: 1.0,
        }
    }

    /// A straight road whose level climbs evenly from `from_level` to `to_level`, its sides (0 the
    /// right, 1 the left) with the land `sides`.
    fn road_with(
        from: V2,
        to: V2,
        (from_level, to_level): (f64, f64),
        sides: [SideLandAt; 2],
    ) -> Vec<LandCut> {
        let mut cuts = straight(from, to, 0.0, Here::DEFAULT);
        let n = cuts.len() - 1;
        for (k, c) in cuts.iter_mut().enumerate() {
            let level = from_level + (to_level - from_level) * k as f64 / n as f64;
            *c = LandCut::new(c.place, c.inner, [level; 2], [32.0; 2], Here::DEFAULT)
                .with_side(0, &sides[0], level, FLAT)
                .with_side(1, &sides[1], level, FLAT);
        }
        cuts
    }

    /// The most the land steps between places `step` metres apart along the line from `a` to `b`.
    fn greatest_step(land: &Land, a: V2, b: V2, step: f64) -> f64 {
        let n = (dist(a, b) / step).ceil() as usize;
        let at = |k: usize| {
            let t = k as f64 / n as f64;
            land.height([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        };
        (1..=n)
            .map(|k| (at(k) - at(k - 1)).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_road_cut_into_a_hillside_has_each_side_at_its_own_height() {
        // A level road at the flat ground: the left 6 m over it within 12 m, the right 6 m under it
        // within 20 m. (The road runs along +x: its right, side 0, is towards +z.)
        let land = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (0.0, 0.0),
            [
                set(-6000, LandFrom::Road, 20_000),
                set(6000, LandFrom::Road, 12_000),
            ],
        )]);
        let left = |out: f64| land.height([100.0, -6.0 - out]);
        let right = |out: f64| land.height([100.0, 6.0 + out]);
        // At the verges' edges the road's height; at the distances the set heights; half way, half
        // (the smooth curve); beyond, back to the flat ground over 3 times the height (18 m), or
        // what is left of the ground's 32 m where that is more (20 m on the left).
        assert_eq!(left(0.0), 0.0);
        assert_eq!(right(0.0), 0.0);
        assert!((left(12.0) - 6.0).abs() < 1.0e-9, "{}", left(12.0));
        assert!((right(20.0) + 6.0).abs() < 1.0e-9, "{}", right(20.0));
        assert!((left(6.0) - 3.0).abs() < 1.0e-9, "{}", left(6.0));
        assert!((right(10.0) + 3.0).abs() < 1.0e-9, "{}", right(10.0));
        assert!((left(12.0 + 10.0) - 3.0).abs() < 1.0e-9);
        assert!((right(20.0 + 9.0) + 3.0).abs() < 1.0e-9);
        assert_eq!(left(12.0 + 20.0), 0.0);
        assert_eq!(right(20.0 + 18.0), 0.0);
        assert_eq!(left(80.0), 0.0);
        // Never over the set height nor on the wrong side of the flat ground, and no step.
        for k in 0..=800 {
            let out = f64::from(k) * 0.05;
            assert!((0.0..=6.0 + 1.0e-9).contains(&left(out)), "{out}");
            assert!((-6.0 - 1.0e-9..=0.0).contains(&right(out)), "{out}");
        }
        assert!(greatest_step(&land, [100.0, -60.0], [100.0, 60.0], 0.05) < 0.05);
    }

    #[test]
    fn land_set_over_the_road_follows_it_and_a_fixed_level_does_not() {
        // A road climbing from the flat ground to 8 m over it: the right 3 m over the road, the
        // left at the level 16 m (6 m over the flat ground), both within 10 m.
        let land = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (0.0, 8.0),
            [
                set(3000, LandFrom::Road, 10_000),
                set(16_000, LandFrom::Stage, 10_000),
            ],
        )]);
        for x in [40.0, 100.0, 160.0] {
            let road = 8.0 * x / 200.0;
            assert!((land.height([x, 6.0]) - road).abs() < 1.0e-9);
            assert!((land.height([x, -6.0]) - road).abs() < 1.0e-9);
            let right = land.height([x, 16.0]);
            assert!((right - (road + 3.0)).abs() < 1.0e-9, "{x}: {right}");
            let left = land.height([x, -16.0]);
            assert!((left - 6.0).abs() < 1.0e-9, "{x}: {left}");
        }
    }

    #[test]
    fn a_side_set_to_the_flat_level_is_land_that_follows_the_road() {
        let here = LandAlong::new(vec![(
            0.0,
            PointLand {
                ease: Some(40_000),
                ..PointLand::default()
            },
        )])
        .at(50.0);
        let follows = Land::new(vec![straight([0.0, 0.0], [200.0, 0.0], 9.0, here)]);
        let level = set(10_000, LandFrom::Stage, 40_000);
        let made = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (9.0, 9.0),
            [level, level],
        )]);
        for k in 0..400 {
            let p = [
                f64::from(k % 20) * 11.0 - 5.0,
                f64::from(k / 20) * 6.0 - 60.0,
            ];
            let (a, b) = (follows.height(p), made.height(p));
            assert!((a - b).abs() < 1.0e-9, "{p:?}: {a} against {b}");
        }
    }

    #[test]
    fn the_land_eases_along_the_road_between_two_sections() {
        // From a section that follows the road into one 6 m over it, eased over 12 m of the road
        // from x = 100: the land beside the road has no step along it, is the road's own before
        // the section and the set height after its ease.
        let section = SetLand {
            height: 6000,
            from: LandFrom::Road,
            ease: 12_000,
        };
        let mut cuts = straight([0.0, 0.0], [200.0, 0.0], 0.0, Here::DEFAULT);
        for c in &mut cuts {
            let through = ((c.place[0] - 100.0) / 12.0).clamp(0.0, 1.0);
            let at = if c.place[0] < 100.0 {
                SideLandAt::FOLLOWS
            } else {
                SideLandAt {
                    before: None,
                    now: Some(section),
                    t: through * through * (3.0 - 2.0 * through),
                }
            };
            *c = LandCut::new(c.place, c.inner, [0.0; 2], [32.0; 2], Here::DEFAULT)
                .with_side(0, &at, 0.0, FLAT)
                .with_side(1, &at, 0.0, FLAT);
        }
        let land = Land::new(vec![cuts]);
        assert_eq!(land.height([80.0, 18.0]), 0.0);
        assert!((land.height([130.0, 18.0]) - 6.0).abs() < 1.0e-9);
        let half = land.height([106.0, 18.0]);
        assert!(half > 1.0 && half < 5.0, "{half}");
        for out in [2.0, 6.0, 12.0, 20.0, 28.0] {
            let step = greatest_step(&land, [60.0, 6.0 + out], [160.0, 6.0 + out], 0.05);
            assert!(step < 0.1, "{out} m out: a step of {step}");
        }
    }

    #[test]
    fn two_roads_with_different_land_meet_at_one_height_at_their_junction() {
        // A road in a cutting (both sides 6 m over it) and a side road on an embankment (both
        // sides 4 m under it, the road 2 m up) leaving it at a right angle: across the corner
        // between them the land goes from the one's to the other's with no step, and each road's
        // verge edge keeps the road's height.
        let cutting = set(6000, LandFrom::Road, 12_000);
        let bank = set(-4000, LandFrom::Road, 8_000);
        let land = Land::new(vec![
            road_with([0.0, 0.0], [200.0, 0.0], (0.0, 0.0), [cutting, cutting]),
            road_with([100.0, 6.0], [100.0, 150.0], (0.0, 2.0), [bank, bank]),
        ]);
        assert_eq!(land.height([40.0, 6.0]), 0.0);
        let beside = land.height([106.0, 100.0]);
        assert!((beside - 2.0 * 94.0 / 144.0).abs() < 1.0e-9, "{beside}");
        // Far from the other road each has its own land.
        assert!((land.height([20.0, 18.0]) - 6.0).abs() < 1.0e-6);
        assert!((land.height([114.0, 140.0]) - (2.0 * 134.0 / 144.0 - 4.0)).abs() < 1.0e-6);
        // Lines through the corner, every way: no step (5 cm of the plan never 10 cm of height:
        // no steeper than 2 in 1).
        for (a, b) in [
            ([20.0, 30.0], [180.0, 30.0]),
            ([20.0, 14.0], [94.0, 14.0]),
            ([110.0, 8.0], [110.0, 140.0]),
            ([60.0, 8.0], [130.0, 90.0]),
            ([150.0, 8.0], [70.0, 120.0]),
        ] {
            let step = greatest_step(&land, a, b, 0.05);
            assert!(step < 0.1, "{a:?} to {b:?}: a step of {step}");
        }
        // Between the two the land stays between the lowest and the highest either is set to (to
        // the few hundredths two set sides may stand over their height where they overlap).
        for k in 0..2000 {
            let p = [
                20.0 + f64::from(k % 50) * 3.2,
                8.0 + f64::from(k / 50) * 3.0,
            ];
            let h = land.height(p);
            assert!((-4.0 - 1.0e-9..=6.0 + 1.0e-9).contains(&h), "{p:?}: {h}");
        }
    }

    #[test]
    fn a_set_side_s_first_row_lies_where_the_land_reaches_its_height() {
        let cuts = road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (0.0, 0.0),
            [set(6000, LandFrom::Road, 12_000), SideLandAt::FOLLOWS],
        );
        // A level road: the set side's land is not level, so its ground has rows no wider than
        // 16 m; the side that follows the road keeps its two.
        assert_eq!(ground_faces(&cuts, 0, 48.0), 3);
        assert_eq!(ground_faces(&cuts, 1, 48.0), 2);
        let rows = |cut: &LandCut, side: usize| -> Vec<f64> {
            (1..=2).map(|k| cut.row(side, k, 2, 0.0, 32.0)).collect()
        };
        assert_eq!(rows(&cuts[3], 0), [12.0, 32.0]);
        assert_eq!(cuts[3].height(0, 12.0), 6.0);
        assert_eq!(rows(&cuts[3], 1), [16.0, 32.0]);
        // A height reached far out leaves the last row half its width; one reached at once has a
        // first row of a metre.
        let far = road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (0.0, 0.0),
            [
                set(6000, LandFrom::Road, 60_000),
                set(6000, LandFrom::Road, 1000),
            ],
        );
        assert_eq!(rows(&far[3], 0), [24.0, 32.0]);
        assert_eq!(rows(&far[3], 1), [1.0, 32.0]);
        // Half way through the ease from a section that follows the road the row is half way.
        let easing = LandCut::new([0.0, 0.0], [6.0; 2], [0.0; 2], [32.0; 2], Here::DEFAULT)
            .with_side(
                0,
                &SideLandAt {
                    before: None,
                    now: Some(SetLand {
                        height: 6000,
                        from: LandFrom::Road,
                        ease: 8000,
                    }),
                    t: 0.5,
                },
                0.0,
                FLAT,
            );
        assert_eq!(easing.set[0], 0.5);
        assert_eq!(easing.target[0], 3.0);
        // (The distance is half way from the 32 m the land that follows the road takes to 8 m,
        // and the row half way from 16 m to that.)
        assert_eq!(easing.ease[0], 20.0);
        assert_eq!(rows(&easing, 0), [18.0, 32.0]);
    }

    #[test]
    fn a_set_side_s_limits_are_held_and_its_height_is_kept_when_the_measure_changes() {
        let ok = SetLand {
            height: 6000,
            from: LandFrom::Road,
            ease: 12_000,
        };
        assert_eq!(ok.problem(), None);
        assert!(SetLand { ease: 500, ..ok }.problem().is_some());
        assert!(
            SetLand {
                height: 150_000,
                ..ok
            }
            .problem()
            .is_some()
        );
        // 6 m over a road at 14 m is the level 20 m, and back.
        let level = ok.measured_from(LandFrom::Stage, 14_000);
        assert_eq!((level.height, level.from), (20_000, LandFrom::Stage));
        assert_eq!(level.measured_from(LandFrom::Road, 14_000), ok);
        assert_eq!(ok.measured_from(LandFrom::Road, 14_000), ok);
    }
}
