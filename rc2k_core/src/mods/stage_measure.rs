//! A stage's times measured with the game's computer driver, and the times filled from them.
//!
//! The stage editor's "Time the stage" drives a stage with the game's own computer driver (off
//! screen, on a clock of its own, so the same stage always gives the same times), once in a car of
//! each of the four classes as a single rally drives it and once as the arcade drives it, and keeps
//! what each run took: the stage time at each split and at the finish, in hundredths of a second.
//! The stage's manifest keeps them so that the runs are not made again:
//!
//! ```text
//! [measured]
//! class = [[1500, 3100, 5400], ...]   each class's run (A8 first): the time at each place
//! arcade = [1480, 3050, 5300]         the arcade's run (in the A8 car)
//! ```
//!
//! An older editor's measure (one run, `forward`, in one car) is read and kept, and fills nothing:
//! the window asks for the stage to be timed again.
//!
//! What a timing fills (`fill`):
//!
//! - **The class times**: each class's driver time over the stage scaled so that the driver in
//!   that class's car stands to the class as it does on the stage's base stage, which the game's
//!   data gives (`BASE_DRIVER`: the driver's time on each of the 36 stages in each class's car,
//!   measured the same way), so a stage as hard as its base is as fast for the classes as its
//!   base. Every class time is then `CLASS_MARGIN_PERCENT` slower (a new road is not one the
//!   player has practised), and they are kept rising.
//! - **The fastest rival's times** at each timed place and the gap: the first class's time shared
//!   out over the places as the driver's run in that class's car is (so the rivals are as fast on
//!   a slow corner as the driver is), and a twelfth of the finish for the gap (the game's own).
//! - **The arcade clock**: for each leg between two timed places the seconds the driver took on
//!   the arcade's run, `ARCADE_MARGIN_PERCENT` over, rounded up to a whole second.

use super::stage_arcade::SECONDS;
use super::stage_times::{MOST_GATES, TIME, default_fastest, default_gap};
use serde::Deserialize;

/// How many hundredths of a second more than the computer driver the arcade's clock gives each
/// leg, in per cent.
pub const ARCADE_MARGIN_PERCENT: u32 = 30;

/// How many per cent slower than the base stage's proportion the class times are made: a new road
/// is not one the player has practised, as the game's stages are.
pub const CLASS_MARGIN_PERCENT: u32 = 5;

/// The classes a stage is timed in (A8, A7, A6, A5).
pub const CLASSES: usize = 4;

/// The most places the driver may have got stuck at for good (and been put on further along) in
/// a run for its times to be taken: more than that is a road it cannot drive, and times with so
/// much of it skipped say nothing of the stage.
pub const MOST_STUCK: usize = 3;

/// Why the times of runs that got stuck at the checkpoints listed (each run's name and its list)
/// are not to be taken, if they are not.
pub fn stuck_problem(runs: &[(String, Vec<u32>)]) -> Option<String> {
    let at = |list: &[u32]| {
        list.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    for (run, list) in runs {
        if list.len() > MOST_STUCK {
            return Some(format!(
                "the computer driver got stuck {} times in {run} (at checkpoints {}): it cannot drive this road, so its times say nothing of the stage. Look at those places (a wall across the road, a gap, a road the car cannot follow) and time it again",
                list.len(),
                at(list)
            ));
        }
    }
    None
}

/// The computer driver's time on each of the game's 36 stages (in the order of `rally::COURSES`) in
/// the car of each class (A8, A7, A6, A5), in hundredths of a second, as `--measure-stage`
/// measures it: the single rally's run of the stage, the first gearbox, the program as it was when
/// this was made (a driver that changes changes these; they are made again then, with
/// `tools/measure_bases.sh`). Where the driver got stuck for good it was put on further along, as
/// it is on a stage of a mod.
pub const BASE_DRIVER: [[u32; CLASSES]; 36] = [
    [92_284, 104_739, 109_773, 114_578],
    [76_390, 83_422, 86_393, 91_883],
    [106_415, 115_862, 118_681, 123_323],
    [112_280, 125_009, 129_764, 133_750],
    [112_486, 128_453, 132_551, 136_492],
    [95_878, 110_133, 115_709, 116_719],
    [173_597, 189_620, 195_572, 201_945],
    [142_525, 156_832, 160_675, 167_224],
    [127_333, 143_808, 148_044, 153_838],
    [156_644, 171_888, 177_733, 183_386],
    [67_759, 76_267, 77_481, 80_160],
    [127_880, 139_985, 145_461, 150_038],
    [72_891, 80_826, 84_036, 87_549],
    [41_390, 46_063, 49_248, 51_598],
    [47_814, 53_130, 56_283, 58_371],
    [59_781, 64_981, 68_283, 70_245],
    [133_774, 146_098, 151_983, 155_959],
    [142_161, 152_313, 157_814, 160_959],
    [35_205, 39_614, 42_329, 44_273],
    [49_415, 54_674, 58_026, 60_222],
    [48_378, 52_426, 57_556, 59_240],
    [48_320, 54_662, 58_036, 60_034],
    [14_639, 16_692, 17_689, 18_526],
    [53_346, 58_154, 61_877, 64_407],
    [76_538, 84_646, 90_426, 92_207],
    [84_217, 98_071, 98_473, 104_632],
    [83_416, 89_754, 98_360, 100_034],
    [82_218, 94_009, 98_575, 102_701],
    [67_812, 74_002, 78_009, 80_482],
    [73_491, 82_883, 88_394, 91_143],
    [43_814, 47_262, 52_430, 54_715],
    [69_373, 74_806, 78_727, 81_015],
    [82_844, 88_966, 94_065, 96_478],
    [40_662, 44_015, 48_102, 51_954],
    [83_813, 88_677, 97_289, 96_556],
    [97_758, 106_383, 108_571, 113_722],
];

/// What a stage's manifest keeps of its timing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    /// Each class's run (A8 first), the stage time at each split and the finish; none in an older
    /// editor's measure.
    pub class: Vec<Vec<u32>>,
    /// The arcade's run, the stage time at each split and the finish.
    pub arcade: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {
    #[serde(default)]
    class: Vec<Vec<u32>>,
    arcade: Vec<u32>,
    /// An older editor's one run, in one car: read, and nothing filled from it.
    #[serde(default)]
    forward: Option<Vec<u32>>,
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
    /// The timing a manifest's `[measured]` table holds, checked; the reason when it is not one.
    pub fn of(raw: Raw) -> Result<Measured, String> {
        if let Some(forward) = &raw.forward {
            if !raw.class.is_empty() {
                return Err(
                    "`forward` is an older editor's measure and goes with no `class`".into(),
                );
            }
            if let Some(why) = run_problem("`forward`", forward) {
                return Err(why);
            }
        }
        Measured {
            class: raw.class,
            arcade: raw.arcade,
        }
        .checked()
    }

    /// The timing with its runs in order and of one stage (the same number of places).
    pub fn checked(self) -> Result<Measured, String> {
        if let Some(why) = run_problem("`arcade`", &self.arcade) {
            return Err(why);
        }
        if !self.class.is_empty() && self.class.len() != CLASSES {
            return Err(format!(
                "`class` has {} runs: one for each of the {CLASSES} classes",
                self.class.len()
            ));
        }
        for (k, times) in self.class.iter().enumerate() {
            let what = format!("`class`, run {}", k + 1);
            if let Some(why) = run_problem(&what, times) {
                return Err(why);
            }
            if times.len() != self.arcade.len() {
                return Err(format!(
                    "{what} has {} times and `arcade` {}: both are for the same splits and finish",
                    times.len(),
                    self.arcade.len()
                ));
            }
        }
        Ok(self)
    }

    /// Whether the timing has a run in each class's car (an older editor's measure has none).
    pub fn by_class(&self) -> bool {
        self.class.len() == CLASSES
    }

    /// The `[measured]` table as text, for a manifest.
    pub fn manifest_text(&self) -> String {
        let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let rows = |r: &[Vec<u32>]| {
            r.iter()
                .map(|v| format!("[{}]", list(v)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut text = String::from("\n[measured]\n");
        if self.by_class() {
            text.push_str(&format!("class = [{}]\n", rows(&self.class)));
        }
        text.push_str(&format!("arcade = [{}]\n", list(&self.arcade)));
        text
    }

    /// The number of timed places the timing is of (the splits and the finish).
    pub fn places(&self) -> usize {
        self.arcade.len()
    }

    /// The driver's finish time in the A8 car, in hundredths of a second (0 for an older measure).
    pub fn finish(&self) -> u32 {
        self.class
            .first()
            .and_then(|r| r.last())
            .copied()
            .unwrap_or(0)
    }
}

/// The times a timing fills: what the details window's fields are given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    pub class: [u32; 4],
    /// The fastest rival's time at each timed place, the finish last.
    pub fastest: Vec<u32>,
    pub gap: u32,
    /// The arcade clock: the start time, then each split's extension, in seconds.
    pub arcade: Vec<u32>,
}

/// The driver's times on the game's stage `course` in each class's car, when they are measured.
pub fn base_driver(course: u32) -> Option<[u32; CLASSES]> {
    let track = super::rally::track_of_course(course)? as usize;
    BASE_DRIVER
        .get(track)
        .copied()
        .filter(|runs| !runs.contains(&0))
}

/// `time` scaled by `to` over `from`, rounded to the nearest hundredth (in whole numbers).
fn scaled(time: u32, to: u32, from: u32) -> u64 {
    (u64::from(time) * u64::from(to) + u64::from(from) / 2) / u64::from(from)
}

/// The four class times of a stage the driver finishes in `driver[k]` hundredths of a second in
/// class k's car, whose base stage has the class times `base_class` and the driver's times
/// `base_driver`: the same proportions, `CLASS_MARGIN_PERCENT` slower, each kept to a stage's
/// times and after the one before it.
pub fn class_times(
    driver: [u32; CLASSES],
    base_class: [u32; 4],
    base_driver: [u32; CLASSES],
) -> [u32; 4] {
    let mut out = [0u32; 4];
    for (k, &class) in base_class.iter().enumerate() {
        let proportional = scaled(class, driver[k], base_driver[k].max(1));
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

/// Every time a timing fills, for a stage whose base stage has the class times `base_class` and
/// the driver's times `base_driver` (in each class's car). Refused: a timing with no run in each
/// class's car.
pub fn fill(
    measured: &Measured,
    base_class: [u32; 4],
    base_driver: [u32; CLASSES],
) -> Result<Filled, String> {
    if !measured.by_class() {
        return Err("the stage was measured by an older editor, in one car: time it again".into());
    }
    let finishes: [u32; CLASSES] =
        std::array::from_fn(|k| measured.class[k].last().copied().unwrap_or(0));
    if finishes.contains(&0) || base_driver.contains(&0) {
        return Err("there is no driver time to fill the times from".into());
    }
    let class = class_times(finishes, base_class, base_driver);
    // The driver's own share of the stage at each place in the A8 car: the fastest rival is as
    // fast as the driver where the driver is, scaled to the first class's finish.
    let shares: Vec<f64> = measured.class[0].iter().map(|&t| f64::from(t)).collect();
    let fastest = default_fastest(class[0], &shares);
    Ok(Filled {
        class,
        gap: default_gap(class[0]),
        fastest,
        arcade: arcade_numbers(&measured.arcade),
    })
}

/// Whether the timing is of a stage with `places` timed places (the splits and the finish) and
/// the reason it is not.
pub fn fits(measured: &Measured, places: usize) -> Result<(), String> {
    if measured.places() == places {
        return Ok(());
    }
    Err(format!(
        "the timing is of {} timed places and the stage has {places} now: the road was changed since",
        measured.places()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured() -> Measured {
        Measured {
            class: vec![
                vec![1500, 3100, 5400],
                vec![1600, 3300, 5700],
                vec![1700, 3500, 6000],
                vec![1800, 3700, 6300],
            ],
            arcade: vec![1480, 3050, 5300],
        }
    }

    #[test]
    fn a_timing_is_read_checked_and_written_back() {
        let m = measured();
        let text = m.manifest_text().replace("\n[measured]\n", "");
        let back: Raw = toml::from_str(&text).unwrap();
        assert_eq!(Measured::of(back).unwrap(), m);
        let bad = |text: &str| Measured::of(toml::from_str::<Raw>(text).unwrap()).unwrap_err();
        assert!(bad("arcade = []").contains("0 times"));
        assert!(bad("arcade = [500, 400]").contains("not after"));
        assert!(bad("arcade = [50]").contains("a time is 100"));
        assert!(bad("class = [[500]]\narcade = [500]").contains("1 runs"));
        let other = "class = [[500], [500], [500], [500]]\narcade = [500, 600]";
        assert!(bad(other).contains("same splits"));
        // An older editor's measure is read and fills nothing.
        let old =
            Measured::of(toml::from_str("forward = [1500, 3100]\narcade = [1480, 3050]").unwrap())
                .unwrap();
        assert!(!old.by_class());
        assert_eq!(old.finish(), 0);
        assert!(fill(&old, [5000, 5200, 5400, 5600], [6000; CLASSES]).is_err());
        assert!(bad("forward = [1500]\nclass = [[1]]\narcade = [1500]").contains("older"));
    }

    #[test]
    fn the_class_times_keep_each_class_drivers_proportion_to_the_base() {
        let base = [5000, 5200, 5400, 5600];
        // The same driver times give the base's times (with the margin).
        assert_eq!(
            class_times([6000; CLASSES], base, [6000; CLASSES]),
            base.map(|t| (t * (100 + CLASS_MARGIN_PERCENT)) / 100)
        );
        // A stage twice as long for the A7 car's driver is twice as long for the A7 class.
        let double = class_times([6000, 12000, 6000, 6000], base, [6000; CLASSES]);
        assert_eq!(double[1], 10400 * (100 + CLASS_MARGIN_PERCENT) / 100);
        // Rising even when the base's classes are a hair apart.
        let flat = class_times([100; CLASSES], [5000; 4], [6000; CLASSES]);
        assert!(flat.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn the_arcade_clock_gives_each_leg_its_time_and_a_margin_rounded_up() {
        // Legs of 15 s, 16 s, 23 s: with 30% over, 19.5, 20.8, 29.9 -> 20, 21, 30.
        assert_eq!(arcade_numbers(&[1500, 3100, 5400]), vec![20, 21, 30]);
        // The least a number can be is a second.
        assert_eq!(arcade_numbers(&[1, 2]), vec![1, 1]);
    }

    #[test]
    fn the_filled_times_follow_the_timing_and_are_the_same_every_time() {
        let base = [5000, 5200, 5400, 5600];
        let drivers = [6000, 6300, 6600, 6900];
        let a = fill(&measured(), base, drivers).unwrap();
        assert_eq!(a, fill(&measured(), base, drivers).unwrap());
        // The A8 car's driver took 5400; on the base 6000: the class is 0.9 of the base's.
        assert_eq!(a.class[0], 4500 * (100 + CLASS_MARGIN_PERCENT) / 100);
        assert_eq!(a.fastest.len(), 3);
        assert_eq!(*a.fastest.last().unwrap(), a.class[0]);
        assert!(a.fastest.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(a.gap, default_gap(a.class[0]));
        assert_eq!(a.arcade, vec![20, 21, 30]);
        assert!(fill(&measured(), base, [0; CLASSES]).is_err());
    }

    #[test]
    fn a_road_the_driver_cannot_drive_is_not_timed() {
        let run = |n: &str, l: &[u32]| (n.to_owned(), l.to_vec());
        assert_eq!(stuck_problem(&[]), None);
        assert_eq!(
            stuck_problem(&[run("a", &[7, 27, 47]), run("b", &[9])]),
            None
        );
        let why =
            stuck_problem(&[run("a", &[7]), run("the arcade's run", &[7, 27, 47, 67])]).unwrap();
        assert!(why.contains("4 times in the arcade's run"), "{why}");
        assert!(why.contains("7, 27, 47, 67"), "{why}");
    }

    #[test]
    fn the_games_stages_have_their_drivers_times() {
        assert_eq!(BASE_DRIVER.len(), super::super::rally::COURSES.len());
        assert!(BASE_DRIVER.iter().flatten().all(|&t| TIME.contains(&t)));
        assert_eq!(base_driver(21), Some(BASE_DRIVER[30]));
        assert_eq!(base_driver(5), None);
    }

    #[test]
    fn a_timing_of_another_road_is_told() {
        assert!(fits(&measured(), 3).is_ok());
        assert!(
            fits(&measured(), 4)
                .unwrap_err()
                .contains("3 timed places and the stage has 4")
        );
    }
}
