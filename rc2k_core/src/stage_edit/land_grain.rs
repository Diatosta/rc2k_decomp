//! How finely a stage's land is laid (`Grain`): the size of its faces, the road line's *Land face
//! size*. The land as it has always been laid (`Grain::COARSE`) has faces of about 16 m; a finer
//! grain lays every face of land at most its size across, so that the Sculpt tool, which only moves
//! the land's points, can shape it more finely.
//!
//! The sizes are halvings of the 16 m square one picture of the land is laid over (`land_fill`), so
//! the finer squares of land fall inside it and the picture runs on over them as it did over the
//! whole square: the land looks as before, its picture repeats every 16 m.
//!
//! A finer grain lays the land in two parts. The ground each road lays beside it is as wide as
//! before, in faces no wider across than the grain (`road_line::faces_across`); here each face of
//! that ground is cut into pieces no larger than the grain (`divide`). Past it, the land's squares
//! are halved down to the grain (`land_fill`).
//!
//! The pieces of a face of ground are laid on the face's own picture: each piece shows its part of
//! the face's picture (the face's own picture corners where it has them, else its texture's), so the
//! ground looks exactly as before. An edge of the ground is cut into equal parts only where every face
//! along it is cut (an edge the ground shares with the road, a verge or a sidewalk keeps its two
//! ends, and so does a stretch of an edge that lies along one of theirs without having its points:
//! the ground beside a junction's middle), so the pieces either side of an edge share its points and no point lies on an edge it is
//! not a corner of. The points the pieces add take the stage's land's height (as every other point of
//! the ground does).

/// The face sizes the land may be laid at, in millimetres, coarsest first: the first is the land as
/// it has always been laid.
pub const LAND_STEPS: [i32; 5] = [16_000, 8_000, 4_000, 2_000, 1_000];
/// The land's face size unless a road line sets another.
pub const DEFAULT_LAND_STEP: i32 = LAND_STEPS[0];
/// How far past the roads' edges the land is laid at a finer face size, in millimetres: from none
/// (only the ground the roads lay) to as far as any land reaches (`land_ease::LAND_WIDTHS`).
pub const LAND_REACHES: std::ops::RangeInclusive<i32> = 0..=200_000;
/// The reach of the finer face sizes down to 4 m unless a road line sets another, in millimetres.
const WIDE_LAND_REACH: i32 = 50_000;
/// The reach at 2 m faces unless a road line sets another, in millimetres.
const REACH_AT_2_M: i32 = 20_000;
/// The reach at 1 m faces unless a road line sets another, in millimetres.
const REACH_AT_1_M: i32 = 10_000;

/// The reach a road line has at the face size `step_mm` when it sets none: the finer the faces,
/// the nearer the roads they stop, so that a finer size keeps the stage within the game's room.
pub fn default_land_reach(step_mm: i32) -> i32 {
    match step_mm {
        i32::MIN..=1_000 => REACH_AT_1_M,
        1_001..=2_000 => REACH_AT_2_M,
        _ => WIDE_LAND_REACH,
    }
}

/// The reach in force at the face size `step_mm`: the one a road line sets, else the default.
pub fn land_reach_in_force(step_mm: i32, set: Option<i32>) -> i32 {
    set.unwrap_or_else(|| default_land_reach(step_mm))
}

/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// The size of the faces a stage's land is laid in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    /// The most a face of land spans, in metres.
    step: f64,
    /// How far past the roads' edges the land is laid so, in metres (the ground the roads lay
    /// always is).
    reach: f64,
}

impl Default for Grain {
    fn default() -> Self {
        Self::COARSE
    }
}

impl Grain {
    /// The land as it has always been laid.
    pub const COARSE: Grain = Grain {
        step: DEFAULT_LAND_STEP as f64 / MM,
        reach: 0.0,
    };

    /// Why `mm` is no land face size, or `reach_mm` no reach, if one is not.
    pub fn problem(mm: i32, reach_mm: i32) -> Option<String> {
        if !LAND_REACHES.contains(&reach_mm) {
            return Some(format!(
                "the land's finer faces reach {} m past the roads' edges; they may reach {} to {} m",
                f64::from(reach_mm) / MM,
                LAND_REACHES.start() / 1000,
                LAND_REACHES.end() / 1000
            ));
        }
        if LAND_STEPS.contains(&mm) {
            return None;
        }
        let sizes: Vec<String> = LAND_STEPS.iter().map(|s| format!("{}", s / 1000)).collect();
        Some(format!(
            "the land's face size is {} m; it may be {} m",
            f64::from(mm) / MM,
            sizes.join(", ")
        ))
    }
}

#[cfg(test)]
pub(super) mod tests {

    use super::*;

    #[test]
    fn the_reach_not_set_shrinks_with_the_face_size_and_one_set_stays() {
        let defaults: Vec<i32> = LAND_STEPS.iter().map(|&s| default_land_reach(s)).collect();
        assert_eq!(defaults, [50_000, 50_000, 50_000, 20_000, 10_000]);
        assert_eq!(land_reach_in_force(1_000, None), 10_000);
        assert_eq!(land_reach_in_force(1_000, Some(50_000)), 50_000);
        assert_eq!(land_reach_in_force(2_000, Some(0)), 0);
        for default in defaults {
            assert!(LAND_REACHES.contains(&default));
        }
    }
}
