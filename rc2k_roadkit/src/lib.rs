//! The road kit: what reads the look of a stage's road and lays road, walls and land over a course,
//! shared by the connected rally's builder (`rc2k_joined`) and any other road builder. It reads a
//! stage's course file (`course`, `inspect`), measures its ground (`land`, `cut`), reads the stage's
//! road looks into a `profile` (cross-sections, barriers, `sides`, `roadside`), and finishes what a
//! builder made (`stitch`, `seam`, `foot`, `shade`, `wall_ends`, `bow_tie`), with the cameras (`camera`) and
//! the stage's map picture (`stage_map`, `map_raster`, `resample`); the co-driver's calls of a mod
//! stage's pace notes file (`pace_file`) and suggested from a route's shape (`pace_finder`). It reads and writes no file and
//! calls nothing of the game.

pub mod barrier_line;
pub mod bow_tie;
pub mod camera;
pub mod cheap;
pub mod course;
pub mod cut;
pub mod foot;
pub mod inspect;
pub mod land;
pub mod land_repeat;
pub mod map_raster;
pub mod mod_text;
pub mod outland;
pub mod pace_file;
pub mod pace_finder;
pub mod portable;
pub mod profile;
pub mod resample;
pub mod roadside;
pub mod seam;
pub mod shade;
pub mod sides;
pub mod stage_map;
pub mod stitch;
pub mod strip;
pub mod toml_error;
pub mod twins;
pub mod wall_ends;

/// The maths, the same on every machine (`portable`): the road's and the layout's numbers do not
/// depend on the platform's maths library.
pub mod maths {
    pub use crate::portable::{atan2, cos, sin};

    /// The length of the vector (a, b).
    pub fn hypot(a: f64, b: f64) -> f64 {
        (a * a + b * b).sqrt()
    }
}

/// A road that could not be built, with the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError(pub String);

impl BuildError {
    pub fn new(reason: impl Into<String>) -> Self {
        BuildError(reason.into())
    }
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A point of a road's centre line in the plan with the metres of ground it has each side there.
pub type RoadPoint = (f64, f64, f64);
