//! A stage's times measured with the game's computer driver, and the times filled from them.
//!
//! The stage editor can drive a stage once with the game's own computer driver (off screen, on a
//! clock of its own, so the same stage always gives the same times) and keep what it took: the
//! stage time at each split and at the finish, in hundredths of a second, forwards (the way a
//! single rally drives it) and the way the arcade drives it. The stage's manifest keeps them so
//! that the run is not made again:
//!
//! ```text
//! [measured]
//! forward = [1500, 3100, 5400]    the driver's time at each split and the finish, simulation
//! arcade = [1480, 3050, 5300]     the same on the arcade's run of the stage
//! ```
//!
//! What a measure fills (`fill`):
//!
//! - **The class times**: the driver's finish time over the stage scaled so that the driver stands to
//!   the four classes as it does on the stage's base stage, which the game's data gives
//!   (`BASE_DRIVER`: the driver's time on each of the 36 stages, measured the same way), so a stage
//!   as hard as its base is as fast for the classes as its base. Every class time is then
//!   `CLASS_MARGIN_PERCENT` slower (a new road is not one the player has practised), and they are
//!   kept rising.
//! - **The fastest rival's times** at each timed place and the gap: the driver's share of the
//!   stage at each place of its run, laid over the first class time (so the rivals are as fast on
//!   a slow corner as the driver is), and a twelfth of the finish for the gap (the game's own).
//! - **The arcade clock**: for each leg between two timed places the seconds the driver took on the
//!   arcade's run, `ARCADE_MARGIN_PERCENT` over, rounded up to a whole second.

use super::stage_arcade::SECONDS;
use super::stage_times::{MOST_GATES, TIME, default_fastest, default_gap};
use serde::Deserialize;

/// How many hundredths of a second more than the computer driver the arcade's clock gives each
/// leg, in per cent.
pub const ARCADE_MARGIN_PERCENT: u32 = 30;

/// How many per cent slower than the base stage's proportion the class times are made: a new road
/// is not one the player has practised, as the game's stages are.
pub const CLASS_MARGIN_PERCENT: u32 = 5;

/// The most places the driver may have got stuck at for good (and been put on further along) in
/// a run for its times to be taken: more than that is a road it cannot drive, and times with so
/// much of it skipped say nothing of the stage.
pub const MOST_STUCK: usize = 3;

/// Why the times of two runs (the single rally's and the arcade's) that got stuck at the
/// checkpoints `simulation` and `arcade` are not to be taken, if they are not.
pub fn stuck_problem(simulation: &[u32], arcade: &[u32]) -> Option<String> {
    let at = |list: &[u32]| {
        list.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    for (run, list) in [("single rally's", simulation), ("arcade's", arcade)] {
        if list.len() > MOST_STUCK {
            return Some(format!(
                "the computer driver got stuck {} times in the {run} run (at checkpoints {}): it cannot drive this road, so its times say nothing of the stage. Look at those places (a wall across the road, a gap, a road the car cannot follow) and measure again",
                list.len(),
                at(list)
            ));
        }
    }
    None
}

/// The time the computer driver takes on each of the game's 36 stages (in the order of
/// `rally::COURSES`), in hundredths of a second, as `--measure-stage` measures it: the first car
/// of the list with the first gearbox, the single rally's run of the stage, the program as it
/// was when the editor's measure was made (a driver that changes changes these; they are made
/// again then, with `tools/measure_bases.sh`). The driver got stuck for good on some of them
/// (the courses 41, 42, 46, 52, 54, 22, 24, 25 and 26) and was put on further along, as it
/// is on a stage of a mod.
pub const BASE_DRIVER: [u32; 36] = [
    109_773, 86_393, 118_681, 129_764, 132_551, 115_709, 195_572, 160_675, 148_044, 177_733,
    77_481, 145_461, 84_036, 49_248, 56_283, 68_283, 151_983, 157_814, 42_329, 58_026, 57_556,
    58_036, 17_689, 61_877, 90_426, 98_473, 98_360, 98_575, 78_009, 88_394, 52_430, 78_727, 94_065,
    48_102, 97_289, 108_571,
];

/// What a stage's manifest keeps of its measure.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    /// The driver's stage time at each split and the finish, as a single rally drives the stage.
    pub forward: Vec<u32>,
    /// The same as the arcade drives the stage.
    pub arcade: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {
    forward: Vec<u32>,
    arcade: Vec<u32>,
}

/// A row of times that is not one the driver's run makes: it rises, from a hundredth of a second to
/// a day, at 1 to `MOST_GATES` places.
fn run_problem(what: &str, row: &[u32]) -> Option<String> {
    if row.is_empty() || row.len() > MOST_GATES {
        return Some(format!(
            "{what} has {} times: one for each split and the finish, 1 to {MOST_GATES}",
            row.len()
        ));
    }
    for (k, &t) in row.iter().enumerate() {
        if !TIME.contains(&t) {
            return Some(format!(
                "{what}, time {} is {t}: a time is {} to {} (hundredths of a second)",
                k + 1,
                TIME.start(),
                TIME.end()
            ));
        }
        if k > 0 && t <= row[k - 1] {
            return Some(format!(
                "{what}: time {} ({t}) is not after time {} ({})",
                k + 1,
                k,
                row[k - 1]
            ));
        }
    }
    None
}

impl Measured {
    /// The measure a manifest's `[measured]` table holds, checked; the reason when it is not one.
    pub fn of(raw: Raw) -> Result<Measured, String> {
        Measured {
            forward: raw.forward,
            arcade: raw.arcade,
        }
        .checked()
    }

    /// The measure with its two runs in order and of one stage (the same number of places).
    pub fn checked(self) -> Result<Measured, String> {
        if let Some(why) = run_problem("`forward`", &self.forward) {
            return Err(why);
        }
        if let Some(why) = run_problem("`arcade`", &self.arcade) {
            return Err(why);
        }
        if self.forward.len() != self.arcade.len() {
            return Err(format!(
                "`forward` has {} times and `arcade` {}: both are for the same splits and finish",
                self.forward.len(),
                self.arcade.len()
            ));
        }
        Ok(self)
    }

    /// The `[measured]` table as text, for a manifest.
    pub fn manifest_text(&self) -> String {
        let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        format!(
            "\n[measured]\nforward = [{}]\narcade = [{}]\n",
            list(&self.forward),
            list(&self.arcade)
        )
    }

    /// The number of timed places the measure is of (the splits and the finish).
    pub fn places(&self) -> usize {
        self.forward.len()
    }

    /// The driver's finish time in the simulation, in hundredths of a second.
    pub fn finish(&self) -> u32 {
        self.forward.last().copied().unwrap_or(0)
    }
}

/// The times a measure fills: what the details window's fields are given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    pub class: [u32; 4],
    /// The fastest rival's time at each timed place, the finish last.
    pub fastest: Vec<u32>,
    pub gap: u32,
    /// The arcade clock: the start time, then each split's extension, in seconds.
    pub arcade: Vec<u32>,
}

/// The driver's time on the game's stage `course`, in hundredths of a second, when it has one
/// measured.
pub fn base_driver(course: u32) -> Option<u32> {
    let track = super::rally::track_of_course(course)? as usize;
    BASE_DRIVER.get(track).copied().filter(|&t| t > 0)
}

/// `time` scaled by `to` over `from`, rounded to the nearest hundredth (in whole numbers).
fn scaled(time: u32, to: u32, from: u32) -> u64 {
    (u64::from(time) * u64::from(to) + u64::from(from) / 2) / u64::from(from)
}

/// The four class times of a stage the driver finishes in `driver` hundredths of a second, whose
/// base stage has the class times `base_class` and the driver's time `base_driver`: the same
/// proportions, `CLASS_MARGIN_PERCENT` slower, each kept to a stage's times and after the one
/// before it.
pub fn class_times(driver: u32, base_class: [u32; 4], base_driver: u32) -> [u32; 4] {
    let mut out = [0u32; 4];
    for (k, &class) in base_class.iter().enumerate() {
        let proportional = scaled(class, driver, base_driver.max(1));
        let with_margin = proportional * u64::from(100 + CLASS_MARGIN_PERCENT) / 100;
        let mut t = with_margin.clamp(u64::from(*TIME.start()), u64::from(*TIME.end())) as u32;
        if k > 0 && t <= out[k - 1] {
            t = out[k - 1] + 1;
        }
        out[k] = t;
    }
    out
}

/// The arcade clock for a run whose places are crossed at the stage times `run` (hundredths of a
/// second): for each leg the seconds it took, `ARCADE_MARGIN_PERCENT` more, rounded up, kept to
/// what a number of the clock can be.
pub fn arcade_numbers(run: &[u32]) -> Vec<u32> {
    let mut before = 0u32;
    run.iter()
        .map(|&at| {
            let leg = at.saturating_sub(before);
            before = at;
            // Hundredths of a second to whole seconds, rounded up.
            let hundredths = u64::from(leg) * u64::from(100 + ARCADE_MARGIN_PERCENT) / 100;
            hundredths
                .div_ceil(100)
                .clamp(u64::from(*SECONDS.start()), u64::from(*SECONDS.end())) as u32
        })
        .collect()
}

/// Every time the measure fills, for a stage whose base stage has the class times `base_class`
/// and the driver's time `base_driver`. Refused: a measure with no time.
pub fn fill(measured: &Measured, base_class: [u32; 4], base_driver: u32) -> Result<Filled, String> {
    let finish = measured.finish();
    if finish == 0 || base_driver == 0 {
        return Err("there is no measured time to fill the times from".into());
    }
    let class = class_times(finish, base_class, base_driver);
    // The driver's own share of the stage at each place: the fastest rival is as fast as the
    // driver where the driver is, scaled to the first class's finish.
    let shares: Vec<f64> = measured.forward.iter().map(|&t| f64::from(t)).collect();
    let fastest = default_fastest(class[0], &shares);
    Ok(Filled {
        class,
        gap: default_gap(class[0]),
        fastest,
        arcade: arcade_numbers(&measured.arcade),
    })
}

/// Whether the measure is of a stage with `places` timed places (the splits and the finish) and
/// the reason it is not.
pub fn fits(measured: &Measured, places: usize) -> Result<(), String> {
    if measured.places() == places {
        return Ok(());
    }
    Err(format!(
        "the measure is of {} timed places and the stage has {places} now: the road was changed since",
        measured.places()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured() -> Measured {
        Measured {
            forward: vec![1500, 3100, 5400],
            arcade: vec![1480, 3050, 5300],
        }
    }

    #[test]
    fn a_measure_is_read_checked_and_written_back() {
        let raw: Raw =
            toml::from_str("forward = [1500, 3100, 5400]\narcade = [1480, 3050, 5300]\n").unwrap();
        let m = Measured::of(raw).unwrap();
        assert_eq!(m, measured());
        let back: Raw = toml::from_str(&m.manifest_text().replace("[measured]\n", "")).unwrap();
        assert_eq!(Measured::of(back).unwrap(), m);
        let bad = |text: &str| Measured::of(toml::from_str::<Raw>(text).unwrap()).unwrap_err();
        assert!(bad("forward = []\narcade = []").contains("0 times"));
        assert!(bad("forward = [500, 400]\narcade = [500, 600]").contains("not after"));
        assert!(bad("forward = [500]\narcade = [500, 600]").contains("same splits"));
        assert!(bad("forward = [50]\narcade = [50]").contains("a time is 100"));
    }

    #[test]
    fn the_class_times_keep_the_drivers_proportion_to_the_base() {
        // A driver on the base stage takes 6000; the classes are 5000 .. 5600 there.
        let base = [5000, 5200, 5400, 5600];
        // The same driver time gives the base's times (less the margin, none now).
        assert_eq!(
            class_times(6000, base, 6000),
            base.map(|t| (t * (100 + CLASS_MARGIN_PERCENT)) / 100)
        );
        // A stage twice as long for the driver is twice as long for the classes.
        let double = class_times(12000, base, 6000);
        assert_eq!(double[0], 10000 * (100 + CLASS_MARGIN_PERCENT) / 100);
        assert_eq!(base_driver(21), Some(52_430));
        assert_eq!(base_driver(22), Some(78_727));
        assert_eq!(base_driver(5), None);
        assert!(double.windows(2).all(|w| w[0] < w[1]));
        // Rising even when the base's classes are a hair apart.
        let flat = class_times(100, [5000, 5000, 5000, 5000], 6000);
        assert!(flat.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn the_arcade_clock_gives_each_leg_its_time_and_a_margin_rounded_up() {
        // Legs of 15 s, 16 s, 23 s: with 30% over, 19.5, 20.8, 29.9 -> 20, 21, 30.
        assert_eq!(arcade_numbers(&[1500, 3100, 5400]), vec![20, 21, 30]);
        // The least a number can be is a second.
        assert_eq!(arcade_numbers(&[1, 2]), vec![1, 1]);
        // And a leg of the arcade's own run decides, not the simulation's.
        assert_eq!(arcade_numbers(&measured().arcade), vec![20, 21, 30]);
    }

    #[test]
    fn the_filled_times_follow_the_measure_and_are_the_same_every_time() {
        let base = [5000, 5200, 5400, 5600];
        let a = fill(&measured(), base, 6000).unwrap();
        let b = fill(&measured(), base, 6000).unwrap();
        assert_eq!(a, b);
        // The driver took 5400; on the base 6000: the classes are 0.9 of the base's, with the margin.
        assert_eq!(a.class[0], 4500 * (100 + CLASS_MARGIN_PERCENT) / 100);
        assert_eq!(a.fastest.len(), 3);
        assert_eq!(*a.fastest.last().unwrap(), a.class[0]);
        assert!(a.fastest.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(a.gap, default_gap(a.class[0]));
        assert_eq!(a.arcade.len(), 3);
        assert!(fill(&Measured::default(), base, 6000).is_err());
        assert!(fill(&measured(), base, 0).is_err());
    }

    #[test]
    fn a_road_the_driver_cannot_drive_is_not_measured() {
        assert_eq!(stuck_problem(&[], &[]), None);
        assert_eq!(stuck_problem(&[7, 27, 47], &[9]), None);
        let why = stuck_problem(&[7], &[7, 27, 47, 67]).unwrap();
        assert!(why.contains("4 times in the arcade's run"), "{why}");
        assert!(why.contains("7, 27, 47, 67"), "{why}");
    }

    #[test]
    fn a_measure_of_another_road_is_told() {
        assert!(fits(&measured(), 3).is_ok());
        assert!(
            fits(&measured(), 4)
                .unwrap_err()
                .contains("3 timed places and the stage has 4")
        );
    }

    #[test]
    fn the_games_stages_have_their_drivers_times() {
        assert_eq!(BASE_DRIVER.len(), super::super::rally::COURSES.len());
        assert!(BASE_DRIVER.iter().all(|&t| TIME.contains(&t)));
    }
}
