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
//! or to a fixed level, over the side's own distance (its slope width), and holds that height from
//! there out to the side's land width, where the land ends: an open edge, in the air or below the
//! flat ground, with no rim down to the flat ground (`land_fill` lays nothing past it). It blends
//! only with the land of another road where the two meet (the
//! land is the one whose road is nearer, blended where the two are about as near: `HELD_MEET`) and
//! along the road where the section changes: there the two sections' heights and distances ease
//! into one another (`SideLandAt`), so the land has no step. Past a road's end the land is the
//! road's own as if it followed the road, the held land easing into it over the same run
//! (`road_sections::EASE`), so that a road ending at a junction does not hold its land across the
//! road it meets.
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
use super::road_sections;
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
/// height: small, so that where it reaches the height the side's own land counts far more than the
/// land of a road beside it that follows its road.
const SET_SAY: f64 = 1.0 / 16.0;
/// The land widths a side set to a height may have (how far from the verge's edge its land ends),
/// in millimetres: as the slope widths.
pub const SET_WIDTHS: RangeInclusive<i32> = EASES;
/// The land width of a side when it is first set, or read from a lines file that gives none, in
/// millimetres: the widest ground a section lays (`road_sections::GROUNDS`), so the held land
/// reaches past the road's own ground (never short of the side's slope width: `SetLand::new`).
pub const DEFAULT_SET_WIDTH: i32 = *road_sections::GROUNDS.end();
/// How far past the end of a set side's land, in metres, it still stands in for the flat ground
/// (alone, its height is the held height): the corners of the squares laid across the land's end
/// take that height (no corner of a square is farther than its diagonal, `land_fill`'s 16 m square
/// times the square root of two, from one on the land), so the land ends at the held height.
pub const PAST_END: f64 = 24.0;
/// The run past `PAST_END`, in metres, over which a set side's land stops standing in for the flat
/// ground; its say against the land of other roads goes over both runs. Where another road's land
/// is laid past the end, it so eases from the held height to its own with no step.
pub const END_FADE: f64 = 16.0;
/// Where the lands of two sides set to heights overlap, the land is the one whose road's edge is
/// nearer; they blend where the two distances differ by less than this many metres.
const HELD_MEET: f64 = 16.0;
/// The run, in metres past where a side reaches its set height, over which its say falls to a
/// sixteenth (it goes as the fourth power of this run over the run plus the distance past the
/// height): by the road the side's own land counts far more than the land of a road that follows
/// its road, and farther out such land eases from its road to the held height over its own ease
/// distance, as it eases to the flat ground.
const HELD_SAY_RUN: f64 = 8.0;
/// The say of a side on its verge's edge, at the most: a place a hair from the edge counts so much
/// against every other road's land (exactly on it the land is the edge's height, `Land::height`).
const MOST_SAY: f64 = 1.0e12;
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
/// the verge's edge to `height` over `ease`, along the curve the road's points give the land, and
/// holds `height` from there out to `width`, where it ends (an open edge).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SetLandFile")]
pub struct SetLand {
    /// The height, in millimetres: over the road's (under it when negative) from the road, the
    /// level itself from the stage.
    pub height: i32,
    #[serde(default, skip_serializing_if = "LandFrom::is_default")]
    pub from: LandFrom,
    /// How far from the verge's edge the land reaches the height, in millimetres.
    pub ease: i32,
    /// How far from the verge's edge the land ends, in millimetres (the section's own ground is
    /// laid whole however short it is).
    pub width: i32,
}

/// A side set to a height as a lines file has it: the land width may be left out (files written
/// before it was kept), and is then the default one (`SetLand::new`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetLandFile {
    height: i32,
    #[serde(default)]
    from: LandFrom,
    ease: i32,
    width: Option<i32>,
}

impl From<SetLandFile> for SetLand {
    fn from(file: SetLandFile) -> Self {
        let set = SetLand::new(file.height, file.from, file.ease);
        match file.width {
            Some(width) => SetLand { width, ..set },
            None => set,
        }
    }
}

impl Default for SetLand {
    /// What a side starts with when it is first set: a shelf at the road's own height, for a
    /// height to be typed.
    fn default() -> Self {
        Self::new(0, LandFrom::Road, DEFAULT_SET_EASE)
    }
}

impl SetLand {
    /// A side set to `height` from `from`, reached over `ease`, its land as wide as the default
    /// (`DEFAULT_SET_WIDTH`) or as the slope where that is wider.
    pub fn new(height: i32, from: LandFrom, ease: i32) -> Self {
        Self {
            height,
            from,
            ease,
            width: DEFAULT_SET_WIDTH.max(ease),
        }
    }

    /// The settings with the slope width `ease`, the land width pushed out to it where it was
    /// shorter (the land ends no nearer the road than it reaches its height).
    pub fn with_ease(self, ease: i32) -> Self {
        Self {
            ease,
            width: self.width.max(ease),
            ..self
        }
    }

    /// The settings with the land width `width`, the slope width drawn in to it where it was
    /// longer.
    pub fn with_width(self, width: i32) -> Self {
        Self {
            ease: self.ease.min(width),
            width,
            ..self
        }
    }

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
        if !SET_WIDTHS.contains(&self.width) {
            return Some(format!(
                "the land's width is {:.1} m, it goes from {:.0} to {:.0} m",
                f64::from(self.width) / MM,
                f64::from(*SET_WIDTHS.start()) / MM,
                f64::from(*SET_WIDTHS.end()) / MM
            ));
        }
        if self.width < self.ease {
            return Some(format!(
                "the land ends {:.1} m from the verge, before it reaches its set height ({:.1} m)",
                f64::from(self.width) / MM,
                f64::from(self.ease) / MM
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
    /// How far from the verge's edge each side's land ends where it is set to a height (its ease
    /// distance where it follows the road).
    pub width: [f64; 2],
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
        let ease = [here.ease(ground[0], edge[0]), here.ease(ground[1], edge[1])];
        Self {
            place,
            inner,
            edge,
            ease,
            target: [0.0; 2],
            set: [0.0; 2],
            width: ease,
            ground,
            here,
        }
    }

    /// The cut with the land of `side` as its section has it at the place (`at`), where the road is
    /// `road` metres over the flat ground and the flat ground is at `flat` metres on the points'
    /// scale. Through the ease between two sections the height, the distance and the land's width
    /// go from the one's to the other's; a side that follows the road counts as set to the flat
    /// ground over its own ease distance (its land as wide), which alone is the same land.
    pub fn with_side(mut self, side: usize, at: &SideLandAt, road: f64, flat: f64) -> Self {
        if at.before.is_none() && at.now.is_none() {
            return self;
        }
        let follows = self.ease[side];
        let of = |set: Option<SetLand>| match set {
            Some(set) => (
                set.target(road, flat),
                f64::from(set.ease) / MM,
                1.0,
                f64::from(set.width) / MM,
            ),
            None => (0.0, follows, 0.0, follows),
        };
        let (before, now) = (of(at.before), of(at.now));
        let t = at.t.clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        self.target[side] = mix(before.0, now.0);
        self.ease[side] = mix(before.1, now.1);
        self.set[side] = mix(before.2, now.2);
        self.width[side] = mix(before.3, now.3);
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
            width: mix(a.width, b.width),
            ground: mix(a.ground, b.ground),
            here,
        }
    }

    /// The cut with the land at each side's edge `by` metres higher (the ease distances stay).
    pub fn raised(mut self, by: [f64; 2]) -> Self {
        self.edge = [self.edge[0] + by[0], self.edge[1] + by[1]];
        self
    }

    /// What the cut says of the land `beyond` metres out from the verge's edge on `side`, where
    /// that side follows the road: the height it proposes (its edge's, all the way), how much of
    /// its say is gone there (0 at the edge, 1 where its land ends, going with the curve; alone,
    /// the land is the height times what is left of the say), and how much of its land is left
    /// there on the way to the flat ground (1 to 0).
    fn says(&self, side: usize, beyond: f64) -> (f64, f64, f64) {
        let gone = self.here.fall(share(beyond, self.ease[side]));
        (self.edge[side], gone, 1.0 - gone)
    }

    /// What the cut says of the land `beyond` metres out from the verge's edge on `side`, where
    /// that side is set to a height (or eases into or out of a section that sets it)
    /// (`Land::height`). `lets_go` is how far the side has eased into land that follows the road,
    /// past the road's end (0 to 1), and `width` how far from the verge's edge the side's land ends
    /// at the place (`land_width`, between the cuts either side of it).
    ///
    /// The land goes from the edge's height to the set height along the curve, the say giving up a
    /// small share of itself on the way (`SET_SAY`); from there it holds the height out to the
    /// land's end, and past it it still stands in for the flat ground as far as `PAST_END` (the
    /// land laid across the end keeps its height there), then less and less over `END_FADE`, its
    /// say against the land of other roads going to nothing over both runs. Through the ease from a section that follows the road the share given up goes from
    /// the whole (the land that follows the road) to the small one, so the say changes along the
    /// road as smoothly as the land does.
    fn held(&self, side: usize, beyond: f64, lets_go: f64, width: f64) -> HeldSays {
        let keep = 1.0 - lets_go;
        let (edge, target, ease) = (self.edge[side], self.target[side] * keep, self.ease[side]);
        let set = self.set[side] * keep;
        let kept = set * (1.0 - SET_SAY);
        let given = 1.0 - kept;
        if beyond <= ease {
            let s = self.here.fall(share(beyond, ease));
            let gone = given * s;
            let say = if gone > 0.0 {
                ((1.0 - gone) / gone).min(MOST_SAY)
            } else {
                MOST_SAY
            };
            return HeldSays {
                height: edge + (target - edge) * s,
                say,
                firm: say,
                set,
                left: set + (1.0 - set) * (1.0 - s),
                on: 1.0,
                inside: true,
            };
        }
        let past = beyond - width;
        if set <= 0.0 || past >= PAST_END + END_FADE {
            return HeldSays::NOTHING;
        }
        let fade = |run: f64| 1.0 - EaseShape::Smooth.fall(run);
        let say = fade(past.max(0.0) / (PAST_END + END_FADE));
        let on = fade((past - PAST_END).max(0.0) / END_FADE);
        let near = HELD_SAY_RUN / (HELD_SAY_RUN + beyond - ease);
        let near = near * near;
        HeldSays {
            height: target,
            say: kept / given * near * near * say,
            firm: kept / given * say,
            set,
            left: set * on,
            on,
            inside: past <= 0.0,
        }
    }

    /// The land's height `beyond` metres out from the verge's edge on `side`, by this cut alone.
    pub fn height(&self, side: usize, beyond: f64) -> f64 {
        if self.set[side] <= 0.0 {
            return self.here.height(self.edge[side], beyond, self.ease[side]);
        }
        self.held(side, beyond, 0.0, self.land_width(side)).height
    }

    /// How far from the verge's edge the land of `side` reaches: its ease distance where it
    /// follows the road; where it is set to a height its land's width, but never short of where it
    /// reaches the height nor of the ground the section lays (laid whole at the land's heights).
    fn land_width(&self, side: usize) -> f64 {
        if self.set[side] > 0.0 {
            self.width[side].max(self.ease[side]).max(self.ground[side])
        } else {
            self.ease[side]
        }
    }

    /// How far from the middle the land of the cut gives a height, at the most (past the end of a
    /// set side's land by `PAST_END` and `END_FADE`).
    fn reach(&self) -> f64 {
        let side = |s: usize| {
            let past = if self.set[s] > 0.0 {
                PAST_END + END_FADE
            } else {
                0.0
            };
            self.inner[s] + self.land_width(s) + past
        };
        side(0).max(side(1))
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

/// What a cut says of the land of a side set to a height at a place (`LandCut::held`).
#[derive(Clone, Copy, Debug)]
struct HeldSays {
    /// The land's height there by the cut alone.
    height: f64,
    /// Its say against the flat ground and the land that follows roads: all on the verge's edge,
    /// falling on the way to the set height (`SET_SAY`) and with the distance past it
    /// (`HELD_SAY_RUN`), so that farther out such land eases from its road to the held height
    /// over its own ease distance, as it eases to the flat ground.
    say: f64,
    /// Its say against other sides set to heights: as `say` on the way to the height, and no less
    /// past it, so the land where two such sides meet blends by how near each road is
    /// (`HELD_MEET`) alone.
    firm: f64,
    /// How much of the side is set there.
    set: f64,
    /// How much of the side's land is left there (1 to 0).
    left: f64,
    /// How much of the place the side's land is (how far it stands in for the flat ground): 1 out
    /// to `PAST_END` past its end, going to nothing over `END_FADE`.
    on: f64,
    /// Whether the place is on the side's land (not past its end).
    inside: bool,
}

impl HeldSays {
    const NOTHING: HeldSays = HeldSays {
        height: 0.0,
        say: 0.0,
        firm: 0.0,
        set: 0.0,
        left: 0.0,
        on: 0.0,
        inside: false,
    };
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
    /// The height of the land at the edges the place is beside, where it is on them all (the land
    /// there is theirs).
    on_edge: Option<f64>,
    /// What the sides the place is beside that follow the road say (`LandCut::says`): the height
    /// they propose, how much of their say is gone there (0 to 1), and how much of the place they
    /// are (1 beside the part; past the road's end, where the sides go over into one another, the
    /// share of those that follow the road).
    follows: Option<(f64, f64, f64)>,
    /// What the sides set to heights the place is beside say (`LandCut::held`), as one.
    held: Option<Held>,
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
    /// Whether the land of a side the place is beside reaches it: the place is on the edge, within
    /// the ease of a side that follows the road, or on the land of a side set to a height (not past
    /// its end).
    reaches: bool,
}

/// What the sides of a part set to heights say of a place (`LandCut::held`), as one: past the
/// road's end, where the sides go over into one another, each by its share of the place and its
/// say.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// Their land there, alone.
    height: f64,
    /// Their say against the flat ground and the land that follows roads (`HeldSays::say`).
    say: f64,
    /// Their say against other sides set to heights (`HeldSays::firm`).
    firm: f64,
    /// How much of them is set (`LandCut::set`).
    set: f64,
    /// How much of the place they are (1 beside the part; past the road's end, their share).
    on: f64,
    /// How far the place is from the nearest of their verges' edges.
    beyond: f64,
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
        let along = ((p[0] - a.place[0]) * d[0] + (p[1] - a.place[1]) * d[1]) / l2;
        let t = along.clamp(0.0, 1.0);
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
        // How far past the road's end the place lies, along the road, in metres (0 beside it).
        let past_end = if k == 0 && along < 0.0 {
            -along
        } else if k + 2 == self.roads[r].len() && along > 1.0 {
            along - 1.0
        } else {
            0.0
        } * l2.sqrt();
        // Past the end a side set to a height eases into land that follows the road.
        let lets_go = EaseShape::Smooth.fall(past_end / road_sections::EASE);
        let mut follows = (0.0, 0.0, 0.0);
        // The sides set to heights, as one: their says, their firm says, their firm says times
        // their land and times how much of each is set, how much of the place they are, and the
        // least distance from their edges.
        let mut held = (0.0, 0.0, 0.0, 0.0, 0.0, f64::INFINITY);
        let (mut on_edge, mut edge) = (true, 0.0);
        let (mut over, mut under) = (false, false);
        let (mut set, mut span) = (false, (0.0f64, 0.0f64));
        let mut reaches = false;
        for side in 0..2 {
            if on[side] == 0.0 {
                continue;
            }
            let inner = lerp(a.inner[side], b.inner[side]);
            let beyond = away - inner;
            on_edge &= beyond <= 0.0;
            edge += on[side] * lerp(a.edge[side], b.edge[side]);
            let left = if a.set[side] <= 0.0 && b.set[side] <= 0.0 {
                let (said_a, said_b) = (a.says(side, beyond), b.says(side, beyond));
                follows.0 += on[side] * lerp(said_a.0, said_b.0);
                follows.1 += on[side] * lerp(said_a.1, said_b.1);
                follows.2 += on[side];
                if lerp(said_a.1, said_b.1) < 1.0 {
                    over |= said_a.0.max(said_b.0) >= FLAT_WITHIN;
                    under |= said_a.0.min(said_b.0) <= -FLAT_WITHIN;
                    reaches = true;
                }
                lerp(said_a.2, said_b.2)
            } else {
                set = true;
                let width = lerp(a.land_width(side), b.land_width(side));
                let (held_a, held_b) = (
                    a.held(side, beyond, lets_go, width),
                    b.held(side, beyond, lets_go, width),
                );
                reaches |= held_a.inside || held_b.inside;
                let height = lerp(held_a.height, held_b.height);
                let say = on[side] * lerp(held_a.say, held_b.say);
                let firm = on[side] * lerp(held_a.firm, held_b.firm);
                if say > 0.0 {
                    let set = lerp(held_a.set, held_b.set);
                    held = (
                        held.0 + say,
                        held.1 + firm,
                        held.2 + firm * height,
                        held.3 + firm * set,
                        held.4 + on[side] * lerp(held_a.on, held_b.on),
                        held.5.min(beyond),
                    );
                    over |= height >= FLAT_WITHIN;
                    under |= height <= -FLAT_WITHIN;
                }
                lerp(held_a.left, held_b.left)
            };
            let left = (left / BOUND_FADE).min(1.0);
            for cut in [a, b] {
                for height in [cut.edge[side], cut.target[side]] {
                    span = (span.0.min(height * left), span.1.max(height * left));
                }
            }
        }
        Some(Seen {
            t,
            way: lerp(self.ways[r][k], self.ways[r][k + 1]),
            away,
            on_edge: on_edge.then_some(edge),
            // Where no side is set the sides' shares add up to the whole place, and their sums are
            // taken as they are.
            follows: match (follows.2 > 0.0, set) {
                (false, _) => None,
                (true, false) => Some((follows.0, follows.1, 1.0)),
                (true, true) => Some((follows.0 / follows.2, follows.1 / follows.2, follows.2)),
            },
            held: (held.0 > 0.0).then(|| Held {
                height: held.2 / held.1,
                say: held.0,
                firm: held.1,
                set: held.3 / held.1,
                on: held.4,
                beyond: held.5,
            }),
            set,
            span,
            over,
            under,
            reaches: reaches || on_edge,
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
    ///
    /// A side set to a height gives its own land with its say (`LandCut::held`), and takes the flat
    /// ground's weight for its own as far as it is set: alone it is its land, and against land that
    /// follows a road it is the ground that land comes down to. Where several sides set to heights
    /// overlap, the land is the one whose road's edge is nearer, blended where the two are about as
    /// near (`HELD_MEET`). Past the end of a set side's land it still stands in for the flat
    /// ground for a while (`LandCut::held`), so the land laid across the end keeps its height.
    pub fn height(&self, p: V2) -> f64 {
        self.sample(p).0
    }

    /// The land's height at `p` (`height`), and whether the land of a road reaches it: `p` is on a
    /// road's edge, within the ease of a side that follows its road, or on the land of a side set
    /// to a height. The land is laid only where it is (`land_fill`), so a set side's land ends at
    /// its width with an open edge.
    pub fn sample(&self, p: V2) -> (f64, bool) {
        let Some(parts) = self.squares.get(&(square_of(p[0]), square_of(p[1]))) else {
            return (0.0, false);
        };
        let mut reaches = false;
        let (mut sum, mut weights) = (0.0, 1.0);
        let (mut at_edge, mut edges) = (0.0, 0.0);
        let (mut set, mut span) = (false, (0.0f64, 0.0f64));
        // The sides set to heights seen.
        let mut held: Vec<Held> = Vec::new();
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
            reaches |= seen.iter().any(|s| s.reaches);
            for (i, s) in seen.iter().enumerate() {
                let says = s.on_edge.is_some()
                    || s.follows.is_some_and(|(_, fall, _)| fall < 1.0)
                    || s.held.is_some();
                if !says {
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
                if let Some(edge) = s.on_edge {
                    at_edge += share * edge;
                    edges += share;
                    continue;
                }
                if let Some((edge, fall, of)) = s.follows
                    && fall < 1.0
                {
                    let weight = if fall > 0.0 {
                        share * of * (1.0 - fall) / fall
                    } else {
                        share * of * MOST_SAY
                    };
                    sum += weight * edge;
                    weights += weight;
                }
                if let Some(sides) = s.held {
                    held.push(Held {
                        say: share * sides.say,
                        firm: share * sides.firm,
                        on: share * sides.on,
                        ..sides
                    });
                }
                set |= s.set;
                span = (span.0.min(s.span.0), span.1.max(s.span.1));
            }
        }
        if edges > 0.0 {
            return (at_edge / edges, reaches);
        }
        // A side set to a height counts in two parts. As far as it is not set (through the ease
        // from a section that follows the road, or past the road's end) it is land that follows
        // the road: it counts by its say against the flat ground. As far as it is set, the sides
        // set to heights are one land: each gives way to every one whose road's edge is nearer
        // (wholly where that is `HELD_MEET` nearer, and as far as that one is set), and they blend
        // by their firm says; that land counts by their says against the flat ground and the land
        // that follows roads, and takes the flat ground's weight for its own as far as the place
        // is theirs.
        let (mut firm, mut firm_height, mut says, mut theirs) = (0.0, 0.0, 0.0, 0.0);
        for h in &held {
            let follows = (1.0 - h.set) * h.say;
            sum += h.height * (follows + h.on * (1.0 - h.set));
            weights += follows;
            let way: f64 = held
                .iter()
                .filter(|o| o.beyond < h.beyond)
                .map(|o| 1.0 - o.set * EaseShape::Smooth.fall((h.beyond - o.beyond) / HELD_MEET))
                .product();
            firm += h.set * h.firm * way;
            firm_height += h.set * h.firm * way * h.height;
            says += h.set * h.say * way;
            theirs += h.set * h.on;
        }
        if firm > 0.0 {
            let height = firm_height / firm;
            sum += height * (says + theirs.min(1.0));
            weights += says;
        }
        // Where the land of sides set to heights meets land that follows a road, the proposals of
        // the latter may add up past them: the land stays within the heights the sides there go
        // through.
        if set {
            return ((sum / weights).clamp(span.0, span.1), reaches);
        }
        (sum / weights, reaches)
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
            now: Some(SetLand::new(height, from, ease)),
            t: 1.0,
        }
    }

    /// The widest a set side's land may be, in millimetres.
    const WIDEST: i32 = *SET_WIDTHS.end();

    /// A side set so, its land as wide as it may be.
    fn set_wide(height: i32, from: LandFrom, ease: i32) -> SideLandAt {
        SideLandAt {
            before: None,
            now: Some(SetLand::new(height, from, ease).with_width(WIDEST)),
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
        // (the smooth curve); beyond, the set heights held out to the lands' ends (the default
        // width), with no rim: past them the land is not laid.
        assert_eq!(left(0.0), 0.0);
        assert_eq!(right(0.0), 0.0);
        assert!((left(12.0) - 6.0).abs() < 1.0e-9, "{}", left(12.0));
        assert!((right(20.0) + 6.0).abs() < 1.0e-9, "{}", right(20.0));
        assert!((left(6.0) - 3.0).abs() < 1.0e-9, "{}", left(6.0));
        assert!((right(10.0) + 3.0).abs() < 1.0e-9, "{}", right(10.0));
        let end = f64::from(DEFAULT_SET_WIDTH) / MM;
        let laid = |out: f64| {
            let (l, r) = (
                land.sample([100.0, -6.0 - out]),
                land.sample([100.0, 6.0 + out]),
            );
            assert_eq!(l.1, r.1, "{out}");
            l.1
        };
        for out in [22.0, 40.0, end - 0.01] {
            assert!((left(out) - 6.0).abs() < 1.0e-9, "{out}: {}", left(out));
            assert!((right(out) + 6.0).abs() < 1.0e-9, "{out}: {}", right(out));
            assert!(laid(out), "{out}");
        }
        // Past the end the height is still given (for the edge of the land laid across it) but
        // the land is not laid; farther, the flat ground.
        for out in [end + 0.01, end + 10.0, end + PAST_END - 0.01] {
            assert!((left(out) - 6.0).abs() < 1.0e-9, "{out}: {}", left(out));
            assert!((right(out) + 6.0).abs() < 1.0e-9, "{out}: {}", right(out));
            assert!(!laid(out), "{out}");
        }
        let gone = end + PAST_END + END_FADE + 0.01;
        assert_eq!(left(gone), 0.0);
        assert_eq!(right(gone), 0.0);
        assert!(!laid(gone));
        // Never over the set height nor on the wrong side of the flat ground, and no step.
        for k in 0..=800 {
            let out = f64::from(k) * 0.05;
            assert!((0.0..=6.0 + 1.0e-9).contains(&left(out)), "{out}");
            assert!((-6.0 - 1.0e-9..=0.0).contains(&right(out)), "{out}");
        }
        assert!(greatest_step(&land, [100.0, -60.0], [100.0, 60.0], 0.05) < 0.05);
    }

    #[test]
    fn a_set_side_s_land_ends_at_its_width_and_reaches_its_height_at_its_slope_width() {
        // The right 8 m over the road within 20 m, its land 70 m wide; the left 5 m under it
        // within 10 m, its land 40 m wide (wider than the road's 32 m of ground).
        let side = |height: i32, ease: i32, width: i32| SideLandAt {
            before: None,
            now: Some(SetLand::new(height, LandFrom::Road, ease).with_width(width)),
            t: 1.0,
        };
        let land = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (0.0, 0.0),
            [side(8000, 20_000, 70_000), side(-5000, 10_000, 40_000)],
        )]);
        let right = |out: f64| land.sample([100.0, 6.0 + out]);
        let left = |out: f64| land.sample([100.0, -6.0 - out]);
        assert!((right(20.0).0 - 8.0).abs() < 1.0e-9);
        assert!((left(10.0).0 + 5.0).abs() < 1.0e-9);
        // Held with no rim right up to the end, open past it.
        for out in [20.0, 45.0, 69.99] {
            assert_eq!(right(out), (8.0, true), "{out}");
        }
        for out in [10.0, 25.0, 39.99] {
            assert_eq!(left(out), (-5.0, true), "{out}");
        }
        assert_eq!(right(70.01), (8.0, false));
        assert_eq!(left(40.01), (-5.0, false));
        assert_eq!(right(70.0 + PAST_END + END_FADE + 0.01), (0.0, false));
        // A land width short of the road's own ground ends with the ground (laid whole).
        let short = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (0.0, 0.0),
            [side(8000, 10_000, 20_000), SideLandAt::FOLLOWS],
        )]);
        assert_eq!(short.sample([100.0, 6.0 + 31.9]), (8.0, true));
        assert_eq!(short.sample([100.0, 6.0 + 32.1]), (8.0, false));
        // The slope width pushes the land width out, the land width draws the slope width in.
        let s = SetLand::new(0, LandFrom::Road, 12_000).with_width(30_000);
        assert_eq!(
            (s.with_ease(50_000).ease, s.with_ease(50_000).width),
            (50_000, 50_000)
        );
        assert_eq!(
            (s.with_width(8_000).ease, s.with_width(8_000).width),
            (8_000, 8_000)
        );
        assert_eq!(SetLand::new(0, LandFrom::Road, 60_000).width, 60_000);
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
        // the section and the set height after its ease. (Its land is as wide as it may be.)
        let section = SetLand::new(6000, LandFrom::Road, 12_000).with_width(WIDEST);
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
        // Held out to the land's end, the change along the road is the same farther out, as far
        // as the land's width (easing along the road from the ease distance of the land that
        // follows the road to the section's) reaches.
        assert_eq!(land.height([80.0, 60.0]), 0.0);
        assert!((land.height([130.0, 150.0]) - 6.0).abs() < 1.0e-9);
        assert!(land.sample([130.0, 150.0]).1);
        // (Out there it is half the set height: by the road, the section's distance to its height
        // is still easing from the land's that follows the road.)
        let far_half = land.height([106.0, 60.0]);
        assert!((far_half - 3.0).abs() < 1.0e-9, "{far_half}");
        for out in [2.0, 6.0, 12.0, 20.0, 28.0, 60.0] {
            let step = greatest_step(&land, [60.0, 6.0 + out], [160.0, 6.0 + out], 0.05);
            assert!(step < 0.1, "{out} m out: a step of {step}");
        }
    }

    #[test]
    fn a_set_height_blends_into_the_next_section_s_along_the_road_however_far_out() {
        // A section 6 m over the road, then from x = 100 one 4 m under it, eased over 12 m of the
        // road: each holds its height out to the land's end (as wide as it may be), and between
        // them the land goes from the one to the other along the road with no step, as far out as
        // the land reaches.
        let over = SetLand::new(6000, LandFrom::Road, 12_000).with_width(WIDEST);
        let under = SetLand {
            height: -4000,
            ..over
        };
        let mut cuts = straight([0.0, 0.0], [300.0, 0.0], 0.0, Here::DEFAULT);
        for c in &mut cuts {
            let through = ((c.place[0] - 100.0) / 12.0).clamp(0.0, 1.0);
            let at = if c.place[0] < 100.0 {
                SideLandAt {
                    before: None,
                    now: Some(over),
                    t: 1.0,
                }
            } else {
                SideLandAt {
                    before: Some(over),
                    now: Some(under),
                    t: through * through * (3.0 - 2.0 * through),
                }
            };
            *c = LandCut::new(c.place, c.inner, [0.0; 2], [32.0; 2], Here::DEFAULT)
                .with_side(0, &at, 0.0, FLAT)
                .with_side(1, &at, 0.0, FLAT);
        }
        let land = Land::new(vec![cuts]);
        for out in [18.0, 60.0, 150.0] {
            assert!((land.height([60.0, out]) - 6.0).abs() < 1.0e-9, "{out}");
            assert!((land.height([140.0, -out]) + 4.0).abs() < 1.0e-9, "{out}");
            let half = land.height([106.0, out]);
            assert!((half - 1.0).abs() < 1.0e-9, "{out}: {half}");
            let step = greatest_step(&land, [40.0, out], [180.0, out], 0.05);
            assert!(step < 0.1, "{out} m out: a step of {step}");
        }
    }

    #[test]
    fn a_set_side_holds_its_height_out_to_the_land_s_end() {
        // A road climbing from the flat ground to 20 m over it: the right 5 m over the road, the
        // left at the level 16 m (6 m over the flat ground), both reached within 10 m. Each side
        // keeps its height all the way out to the land's end; far past it, the flat ground, not
        // laid.
        let land = Land::new(vec![road_with(
            [0.0, 0.0],
            [400.0, 0.0],
            (0.0, 20.0),
            [
                set(5000, LandFrom::Road, 10_000),
                set(16_000, LandFrom::Stage, 10_000),
            ],
        )]);
        for x in [60.0, 200.0, 340.0] {
            let road = 20.0 * x / 400.0;
            for out in [10.0, 30.0, 47.9] {
                let right = land.height([x, 6.0 + out]);
                assert!((right - (road + 5.0)).abs() < 1.0e-9, "{x}, {out}: {right}");
                let left = land.height([x, -6.0 - out]);
                assert!((left - 6.0).abs() < 1.0e-9, "{x}, {out}: {left}");
            }
            let end = f64::from(DEFAULT_SET_WIDTH) / MM + PAST_END + END_FADE;
            assert_eq!(land.sample([x, 6.0 + end + 0.5]), (0.0, false));
            assert_eq!(land.sample([x, -6.0 - end - 0.5]), (0.0, false));
        }
    }

    #[test]
    fn a_side_that_follows_the_road_is_the_same_beside_a_side_set_to_a_height() {
        // A raised road whose left is set 6 m over it: its right, which follows the road, is the
        // land of the same road with both sides following it, everywhere beside the road.
        let follows = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (5.0, 5.0),
            [SideLandAt::FOLLOWS; 2],
        )]);
        let one_set = Land::new(vec![road_with(
            [0.0, 0.0],
            [200.0, 0.0],
            (5.0, 5.0),
            [SideLandAt::FOLLOWS, set(6000, LandFrom::Road, 12_000)],
        )]);
        for k in 0..=400 {
            let p = [100.0, 6.0 + f64::from(k) * 0.1];
            assert_eq!(follows.height(p), one_set.height(p), "{p:?}");
        }
        // The land that follows the road: the edge's height, eased to the flat ground over its
        // ease distance (32 m, the section's ground).
        assert_eq!(follows.height([100.0, 6.0]), 5.0);
        assert!((follows.height([100.0, 22.0]) - 2.5).abs() < 1.0e-9);
        assert_eq!(follows.height([100.0, 38.0]), 0.0);
    }

    #[test]
    fn a_road_that_follows_its_road_meets_a_set_side_s_land_with_no_step() {
        // A level road in a cutting 6 m deep, its land as wide as it may be, and a side road on
        // the flat ground leaving it at a right angle, its land following it: by the side road
        // the land is the side road's height, and it rises to the cutting's height over the side
        // road's ease distance, with no step anywhere.
        let cutting = set_wide(6000, LandFrom::Road, 12_000);
        let land = Land::new(vec![
            road_with([0.0, 0.0], [300.0, 0.0], (0.0, 0.0), [cutting, cutting]),
            road_with(
                [150.0, 6.0],
                [150.0, 200.0],
                (0.0, 0.0),
                [SideLandAt::FOLLOWS; 2],
            ),
        ]);
        // On the side road's verge's edge, its height; past its ease (32 m), the cutting's.
        assert_eq!(land.height([156.0, 100.0]), 0.0);
        assert!((land.height([144.0 - 40.0, 100.0]) - 6.0).abs() < 1.0e-9);
        let between = land.height([156.0 + 16.0, 100.0]);
        assert!(between > 0.5 && between < 5.5, "{between}");
        // Far from the side road the cutting is its own.
        assert!((land.height([40.0, 100.0]) - 6.0).abs() < 1.0e-9);
        for (a, b) in [
            ([60.0, 100.0], [240.0, 100.0]),
            ([60.0, 30.0], [240.0, 30.0]),
            ([120.0, 8.0], [120.0, 190.0]),
            ([100.0, 8.0], [200.0, 120.0]),
        ] {
            let step = greatest_step(&land, a, b, 0.05);
            assert!(step < 0.1, "{a:?} to {b:?}: a step of {step}");
        }
        // Never past the heights there.
        for k in 0..2000 {
            let p = [
                60.0 + f64::from(k % 50) * 3.6,
                8.0 + f64::from(k / 50) * 4.5,
            ];
            let h = land.height(p);
            assert!((-1.0e-9..=6.0 + 1.0e-9).contains(&h), "{p:?}: {h}");
        }
    }

    #[test]
    fn a_road_that_follows_its_road_leaves_a_set_side_s_land_past_its_end_with_no_step() {
        // A level road in a cutting 6 m deep, its land ending at the default width (48 m), and a
        // side road on the flat ground leaving it at a right angle: the side road's land is laid
        // past the cutting's end, and eases from the cutting's height to its own with no step;
        // farther, it is its own.
        let cutting = set(6000, LandFrom::Road, 12_000);
        let land = Land::new(vec![
            road_with([0.0, 0.0], [300.0, 0.0], (0.0, 0.0), [cutting, cutting]),
            road_with(
                [150.0, 6.0],
                [150.0, 200.0],
                (0.0, 0.0),
                [SideLandAt::FOLLOWS; 2],
            ),
        ]);
        let end = 6.0 + f64::from(DEFAULT_SET_WIDTH) / MM;
        // Beside the side road, within its ease: laid all along it, past the cutting's end too.
        for z in [20.0, end - 1.0, end + 1.0, end + 12.0, end + 30.0, 150.0] {
            assert!(land.sample([166.0, z]).1, "{z}");
        }
        // Away from the side road, past the cutting's end: not laid (an open edge).
        assert!(!land.sample([60.0, end + 1.0]).1);
        // Far along the side road its land is its own, as without the cutting.
        let alone = Land::new(vec![road_with(
            [150.0, 6.0],
            [150.0, 200.0],
            (0.0, 0.0),
            [SideLandAt::FOLLOWS; 2],
        )]);
        for x in [156.0, 166.0, 180.0] {
            let z = end + PAST_END + END_FADE + 10.0;
            assert_eq!(land.height([x, z]), alone.height([x, z]), "{x}");
        }
        for x in [157.0, 166.0, 180.0, 186.0] {
            let step = greatest_step(&land, [x, 8.0], [x, 190.0], 0.05);
            assert!(step < 0.1, "{x}: a step of {step}");
        }
        for k in 0..2000 {
            let p = [
                156.0 + f64::from(k % 50) * 0.6,
                8.0 + f64::from(k / 50) * 4.5,
            ];
            let h = land.height(p);
            assert!((-1.0e-9..=6.0 + 1.0e-9).contains(&h), "{p:?}: {h}");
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
        // Far from the other road each has its own land: both are held out to their lands' ends,
        // and the nearer counts so much more that the farther moves it by under a centimetre.
        assert!((land.height([20.0, 18.0]) - 6.0).abs() < 0.01);
        assert!((land.height([114.0, 140.0]) - (2.0 * 134.0 / 144.0 - 4.0)).abs() < 0.01);
        // Half way between the two roads' heights (the cutting's 6 m and the embankment's 4 m
        // under its road, 25 m from each road's edge) the land is between the two.
        let middle = land.height([131.0, 31.0]);
        assert!(middle > -3.0 && middle < 5.0, "{middle}");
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
                    now: Some(SetLand::new(6000, LandFrom::Road, 8000)),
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
        let ok = SetLand::new(6000, LandFrom::Road, 12_000);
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
