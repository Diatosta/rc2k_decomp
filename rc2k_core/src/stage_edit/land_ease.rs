//! The land beside the roads. Each side of a road section either follows the road or is set to a
//! height (`SideLand`). A side that follows the road holds the height of the road's edge (where
//! its verge ends, with the offset a point may give it) straight out to the side's land width,
//! whatever the road's climb. A side set to a height goes from the edge's height to a height over
//! (or under) the road there, or to a fixed level, over its own distance (its slope width), along
//! the curve the road's points give the land, and holds that height out to its land width. Either
//! way the land ends there: an open edge, in the air or below the flat ground, with no rim down to
//! the flat ground (`land_fill` lays nothing past it), best out of the player's sight.
//!
//! Where the land of two roads (or of two parts of one road, the legs of a hairpin) overlaps, the
//! land is the one whose road's edge is nearer, blended where the two are about as near
//! (`HELD_MEET`): a road high above another does not lay its land over the lower one, and the land
//! between them goes from the one's height to the other's with no step. Along a road, where the
//! section changes, the two sections' heights, distances and widths ease into one another
//! (`SideLandAt`). Past a road's end its land goes on round the end as it is beside the road, the
//! two sides going over into one another, so it does not drop to the flat ground there; at a
//! junction the road it meets is the nearer one over its own land.
//!
//! The curve and the offset at the edge are kept on the points of a road line (`PointLand`): a
//! point that has them is a knot, and between two knots the settings ease straight along the road.
//! A road whose points set nothing has the smooth curve and no offset.
//!
//! The stage's flat ground lies under it all: land is laid only where a road's land reaches and
//! stands off the flat ground (`land_fill`), so a stage with no road lines is its flat ground.
//!
//! Heights are metres above the stage's flat ground; everything is worked out with the four basic
//! operations and square roots, so the same roads make the same land on every machine.

use super::road_sections;
use serde::{Deserialize, Serialize};

/// The distance a side's land takes to its set height unless another is typed, in millimetres.
pub const DEFAULT_SET_EASE: i32 = 12_000;
/// The land width of a side unless another is typed (a road whose lines file gives none), in
/// millimetres: the widest ground a section lays (`road_sections::GROUNDS`), so the land reaches
/// past the road's own ground (never short of a set side's slope width: `SetLand::new`).
pub const DEFAULT_LAND_WIDTH: i32 = *road_sections::GROUNDS.end();
/// The curve the land of a side set to a height follows from the road's edge to that height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EaseShape {
    /// Level at the road's edge and at the height, steepest half way.
    #[default]
    Smooth,
    /// One even slope.
    Linear,
    /// Steep by the road, then levelling out into the height: a bank with a long foot.
    SteepFirst,
    /// Level by the road (a shelf), then ever steeper to the height.
    GentleFirst,
}

impl EaseShape {
    fn is_default(&self) -> bool {
        *self == EaseShape::Smooth
    }
}

/// A point's land settings as a lines file has them: with the retired `ease` (the distance a
/// following side eased to the flat ground over), read and passed over (the editor tells of it:
/// `road_file::Upgrade::PointEase`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PointLandFile {
    #[serde(default)]
    shape: EaseShape,
    #[serde(default)]
    offset: i32,
    #[serde(default, rename = "ease")]
    _ease: Option<i64>,
}

impl From<PointLandFile> for PointLand {
    fn from(file: PointLandFile) -> Self {
        PointLand {
            shape: file.shape,
            offset: file.offset,
        }
    }
}

fn is_zero(mm: &i32) -> bool {
    *mm == 0
}

/// How the land beside the road looks from a point of a road line on, until the next point that
/// sets it (the settings ease straight between the two).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PointLandFile")]
pub struct PointLand {
    /// The curve of the slope of a side set to a height.
    #[serde(default, skip_serializing_if = "EaseShape::is_default")]
    pub shape: EaseShape,
    /// The land's height at the road's edge over the road's own, in millimetres (below it when
    /// negative: a ditch).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: i32,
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

/// The land of one side of a road section set to a height: the land goes from the road's height at
/// the verge's edge to `height` over `ease`, along the curve the road's points give the land, and
/// holds `height` from there out to `width`, where it ends (an open edge).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetLand {
    /// The height, in millimetres: over the road's (under it when negative) from the road, the
    /// level itself from the stage.
    pub height: i32,
    pub from: LandFrom,
    /// How far from the verge's edge the land reaches the height, in millimetres.
    pub ease: i32,
    /// How far from the verge's edge the land ends, in millimetres (the section's own ground is
    /// laid whole however short it is).
    pub width: i32,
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
    /// (`DEFAULT_LAND_WIDTH`) or as the slope where that is wider.
    pub fn new(height: i32, from: LandFrom, ease: i32) -> Self {
        Self {
            height,
            from,
            ease,
            width: DEFAULT_LAND_WIDTH.max(ease),
        }
    }
}

/// The land of one side of a road section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SideLandFile", into = "SideLandFile")]
pub enum SideLand {
    /// The land holds the height of the road's edge out to `width` millimetres from the verge's
    /// edge, where it ends.
    Follows { width: i32 },
    /// The land is set to a height.
    Set(SetLand),
}

impl Default for SideLand {
    /// A side that follows the road, its land as wide as the default.
    fn default() -> Self {
        SideLand::Follows {
            width: DEFAULT_LAND_WIDTH,
        }
    }
}

/// A side's land as a lines file has it: `width` alone for a side that follows the road;
/// `height`, `ease` (and `from` unless it is the road, `width` unless it is the default:
/// `SetLand::new`) for a side set to a height.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SideLandFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from: Option<LandFrom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ease: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<i32>,
}

impl TryFrom<SideLandFile> for SideLand {
    type Error = String;

    fn try_from(file: SideLandFile) -> Result<Self, String> {
        match (file.height, file.ease) {
            (None, None) => match file.from {
                Some(_) => Err(
                    "the land follows the road (it has no `height`), so it has no \
                     `from`: give `height` and `ease` to set it to a height"
                        .to_owned(),
                ),
                None => Ok(SideLand::Follows {
                    width: file.width.unwrap_or(DEFAULT_LAND_WIDTH),
                }),
            },
            (Some(height), Some(ease)) => {
                let set = SetLand::new(height, file.from.unwrap_or_default(), ease);
                Ok(SideLand::Set(match file.width {
                    Some(width) => SetLand { width, ..set },
                    None => set,
                }))
            }
            (Some(_), None) => Err("the land set to a `height` needs its `ease` too".to_owned()),
            (None, Some(_)) => Err("the land has an `ease` but no `height`: a side that \
                 follows the road has only its `width`"
                .to_owned()),
        }
    }
}

impl From<SideLand> for SideLandFile {
    fn from(land: SideLand) -> Self {
        match land {
            SideLand::Follows { width } => SideLandFile {
                height: None,
                from: None,
                ease: None,
                width: Some(width),
            },
            SideLand::Set(set) => SideLandFile {
                height: Some(set.height),
                from: (set.from != LandFrom::Road).then_some(set.from),
                ease: Some(set.ease),
                width: Some(set.width),
            },
        }
    }
}
