//! A road line: the line of points the whole road of a stage made by `new_stage` follows. Building
//! it makes the stage again: the road, its verges and the ground beside them laid along the line
//! on flat ground, the route (checkpoints, timed places, a run-up and a run-out), the replay cameras
//! and the route's map picture.
//!
//! The road's centre is the line's own curve (`lines::curve`); the main road's route lies along it as
//! `road_route` says (its run-up and run-out inside the line, or, for a road from before that choice,
//! straight on before its first point and after its last). Along it the road is cut across at places a face apart
//! (closer in bends, so that a bend is not a corner); at each place the cross-section is eight points
//! (the ground out to a skirt, the verge, the road, the same on the other side) and the faces are
//! the quadrilaterals between two places (a sidewalk on a side adds two points and two bands there: the
//! kerb's face and the sidewalk's top; `road_sections`). A face never spans more than `MOST_FACE_SPAN` metres, so
//! that the game finds the ground of a face from the cell the car is in.
//!
//! The ground each side is as wide as a bend and the rest of the road leave room for: on the inside of
//! a bend it cannot be wider than the bend's radius, and it is not laid where another part of the
//! road passes near. A line that bends so sharply, or comes so near itself, that not even the verge
//! has room is refused, with the place named.
//!
//! The road's height follows the line's points that fix one (`LinePoint::height`, metres above
//! nothing: the same measure as the stage's flat ground, `HEIGHT`). Between them the height is a
//! monotone cubic through the points (level at the ends and at every crest and dip, so no overshoot
//! and no kink), the road is level across, and the verge keeps the road's height. The land each
//! side goes from the verge's edge to the stage's flat height, or to the height its section sets,
//! as one surface with the land of the other roads (`land_ease`). A road may climb at any grade: only two points that fix
//! different heights at one place (a step with no way along it) are refused. A line with no height fixed is flat, as it always was. Everything is worked out with the four basic
//! operations and square roots, which every machine does alike, so the same line makes the same
//! course bytes everywhere.

use super::land_grain::{DEFAULT_LAND_STEP, Grain, land_reach_in_force};
use super::look::Look;
use super::road_route::RoadEnds;
use super::road_sections::RoadSection;
use serde::{Deserialize, Serialize};

/// The fewest and the most a road's half width, a verge and a split spacing are, in millimetres.
pub const HALF_WIDTHS: std::ops::RangeInclusive<i32> = 500..=10_000;
pub const VERGES: std::ops::RangeInclusive<i32> = 500..=10_000;
pub const LEAST_SPLIT: i32 = 100_000;
pub const DEFAULT_KERB_RADIUS: i32 = 3000;
pub const DEFAULT_BLEND_LENGTH: i32 = 8000;
/// What a road line makes: its first section (the looks and widths the road has from its first
/// point until another section says otherwise), the ground's picture, and the settings that hold for
/// the whole line (a section's picture blend, and a kerb radius and junction blend of each end, are
/// the sections' and the end points'). The lines file writes the first section as the first point's `section`
/// (`road_file`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Road {
    /// The section that starts at the line's first point: the road's and the verge's looks, the
    /// widths, the sidewalks, the ground's widths, the pictures' turns and fades.
    pub first: RoadSection,
    /// The ground's picture beyond the verge, the whole line's: a section sets the ground's widths,
    /// fade and turn but not its picture (Apply lays the stage's land round the main road with it).
    pub ground: Look,
    /// The spacing of the splits, in millimetres.
    pub split_every: i32,
    /// Whether this is the stage's main road (one per stage: the route, the timed places, the
    /// cameras, the map and the computer drivers' line are its); a road that is not is a secondary
    /// road, laid with no route, which joins the roads it meets (`road_junction`).
    pub main: bool,
    /// Whether the stage's timed places are given the game's own posts (`road_gates`): this road's
    /// start line, splits and finish line, when it is the main road.
    pub gates: bool,
    /// For the main road: whether the road ends at its line's first and last points with its
    /// run-up and run-out inside the line, or goes on straight past them (`road_route`). A file
    /// that does not say is a road past its points, as it was built.
    pub ends: RoadEnds,
    /// The size of the faces the land beside the roads is laid in, in millimetres (one of
    /// `land_grain::LAND_STEPS`; the main road's setting is the stage's). A file that does not say
    /// has the land laid as it always was (`DEFAULT_LAND_STEP`).
    pub land_step: i32,
    /// How far past the roads' edges the land is laid at a finer face size, in millimetres
    /// (`land_grain::LAND_REACHES`; the main road's setting is the stage's): the ground the roads lay
    /// is laid so wherever it reaches. `None`: the reach the face size has by default
    /// (`land_grain::default_land_reach`).
    pub land_reach: Option<i32>,
}

impl Default for Road {
    fn default() -> Self {
        Self {
            first: RoadSection::default(),
            ground: Look::default(),
            split_every: 240_000,
            main: true,
            gates: true,
            ends: RoadEnds::default(),
            land_step: DEFAULT_LAND_STEP,
            land_reach: None,
        }
    }
}

impl Road {
    /// Why a number of the line's own settings (and its first section's widths) is past its limits,
    /// if it is (what a file is held to when it is read: a road not yet given its pictures is still
    /// read).
    pub fn limit_problem(&self, label: &str) -> Option<String> {
        if !HALF_WIDTHS.contains(&self.first.half_width) {
            return Some(format!(
                "{label}: the road's half width is {} mm, it must be {} to {}",
                self.first.half_width,
                HALF_WIDTHS.start(),
                HALF_WIDTHS.end()
            ));
        }
        if !VERGES.contains(&self.first.verge_width) {
            return Some(format!(
                "{label}: the verge is {} mm wide, it must be {} to {}",
                self.first.verge_width,
                VERGES.start(),
                VERGES.end()
            ));
        }
        if let Some(problem) = Grain::problem(
            self.land_step,
            land_reach_in_force(self.land_step, self.land_reach),
        ) {
            return Some(format!("{label}: {problem}"));
        }
        if self.split_every < LEAST_SPLIT {
            return Some(format!(
                "{label}: the splits are {} mm apart, at least {LEAST_SPLIT}",
                self.split_every
            ));
        }
        None
    }
}

/// A side of a road as a driver going along it from its first point has it: the right or the left
/// of the way it is laid in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoadSide {
    Right,
    Left,
}

#[cfg(test)]
pub(super) mod tests {

    use super::*;

    #[test]
    fn a_road_file_from_before_the_choice_is_a_road_past_its_points() {
        use super::super::road_file::RoadText;
        let old: RoadText = toml::from_str(
            "road = { kind = 4, texture = 1, switches = 0, second_kind = 0, second_texture = 0 }\n\
             verge = { kind = 4, texture = 1, switches = 0, second_kind = 0, second_texture = 0 }\n\
             ground = { kind = 4, texture = 1, switches = 0, second_kind = 0, second_texture = 0 }\n\
             half_width = 4000\nverge_width = 4000\nsplit_every = 240000\n",
        )
        .unwrap();
        assert_eq!(old.ends, RoadEnds::PastPoints);
        let road = Road {
            ground: old.ground,
            ..Road::default()
        };
        let text = toml::to_string(&RoadText::of(&road)).unwrap();
        assert!(!text.contains("ends"), "{text}");
        let new = Road {
            ends: RoadEnds::AtPoints,
            ..road
        };
        let text = toml::to_string(&RoadText::of(&new)).unwrap();
        assert!(text.contains("ends = \"at_points\""), "{text}");
        assert_eq!(
            toml::from_str::<RoadText>(&text).unwrap(),
            RoadText::of(&new)
        );
    }

    // ---- sections ----

    // ---- fords ----
}
