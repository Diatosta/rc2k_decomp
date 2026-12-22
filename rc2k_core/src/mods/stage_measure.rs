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
//! cars = [0, 1, 0, 0]                 the car of each class's run (its place in `CLASS_CARS`)
//! arcade = [1480, 3050, 5300]         the arcade's run (in an A8 car)
//! ```
//!
//! A run is only taken when the driver drove every stretch of the stage (`run_check`): a run in
//! which it got stuck for good somewhere (and was put on further along), or took one stretch far
//! longer for its length and bends than the rest of the stage (it left the road, stalled), says
//! nothing of the stage there. Such a run is made again in the class's next car (`CLASS_CARS`:
//! the same cars every time, so the same stage always gives the same result); a class none of
//! whose cars drives the whole stage is refused with the stretch, and nothing is filled.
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

/// The cars a class's runs are made in, in turn (A8, A7, A6, A5): the class's first car in the
/// game's list, then others, as the launch switch `--car` names them. A run that did not drive the
/// whole stage is made again in the next.
pub const CLASS_CARS: [&[&str]; CLASSES] = [
    &[
        "Seat Cordoba WRC",
        "Subaru Impreza WRC",
        "Mitsubishi Lancer Evo V",
    ],
    &["Renault Megane", "Skoda Octavia", "Vauxhall Astra"],
    &["Peugeot 106 Maxi", "Skoda Felicia", "Citroen Saxo"],
    &["Nissan Micra Maxi", "Ford Puma"],
];

/// The classes' names, A8 first.
pub const CLASS_NAMES: [&str; CLASSES] = ["A8", "A7", "A6", "A5"];

/// How many times longer than the driver's own pace on the rest of the stage one stretch may take
/// it (each stretch's time over the route's pace time there, against the middle one of those), at
/// most: a stretch slower than that is one where it left the road or stalled.
pub const SLOWEST_STRETCH: f64 = 2.5;

/// The name of stretch `stretch` (0: the start to the first split) of a stage of `places` timed
/// places (the splits and the finish).
pub fn stretch_name(stretch: usize, places: usize) -> String {
    let place = |k: usize| {
        if k == 0 {
            "the start".to_owned()
        } else if k >= places {
            "the finish".to_owned()
        } else {
            format!("split {k}")
        }
    };
    format!("between {} and {}", place(stretch), place(stretch + 1))
}

/// What is wrong with a run whose times at the places are `times`, which got stuck for good in the
/// stretches `stuck` (`measure`'s stretches: how many places it had crossed), on a route whose
/// pace times at the places are `pace` (`stage_pace::shares`, any unit; none: not known): the
/// first stretch it did not drive, and why. None: a run whose times can be taken.
pub fn run_check(times: &[u32], stuck: &[u32], pace: Option<&[f64]>) -> Option<(usize, String)> {
    if let Some(&stretch) = stuck.iter().min() {
        return Some((
            stretch as usize,
            format!(
                "the computer driver got stuck {} and was put on further along",
                stretch_name(stretch as usize, times.len())
            ),
        ));
    }
    let pace = pace.filter(|p| p.len() == times.len())?;
    // Each stretch's time against its pace time; the middle of them is the driver's own pace.
    let mut ratios = Vec::new();
    let (mut before, mut pace_before) = (0u32, 0.0f64);
    for (&t, &p) in times.iter().zip(pace) {
        let (leg, pace_leg) = (f64::from(t.saturating_sub(before)), p - pace_before);
        ratios.push(if pace_leg > 0.0 { leg / pace_leg } else { 0.0 });
        (before, pace_before) = (t, p);
    }
    let mut sorted = ratios.clone();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted[sorted.len() / 2];
    let slow = ratios.iter().position(|&r| r > middle * SLOWEST_STRETCH)?;
    Some((
        slow,
        format!(
            "the computer driver took {:.1} times its pace on the rest of the stage {} (it left the road or stalled there)",
            ratios[slow] / middle,
            stretch_name(slow, times.len())
        ),
    ))
}

/// Why class `class` is refused when none of its cars drove the whole stage, the last run's
/// problem being `why`.
pub fn class_refusal(class: usize, why: &str) -> String {
    format!(
        "{}: none of its cars ({}) drove the whole stage; in the last, {why}; move or ease that stretch, or set [times] by hand",
        CLASS_NAMES[class],
        CLASS_CARS[class].join(", ")
    )
}

/// A class whose run took longer than the next, slower class's: the driver lost time somewhere in
/// its car that it did not lose in the slower one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slower {
    /// The class (0: A8), slower than class `class + 1`.
    pub class: usize,
    /// How much longer its run took, in hundredths of a second.
    pub by: u32,
    /// The stretch it lost the most in against the slower class (0: the start to the first
    /// split), and how much it lost there.
    pub stretch: usize,
    pub lost: u32,
}

impl Slower {
    /// What the player is told, on a stage of `places` timed places.
    pub fn text(&self, places: usize) -> String {
        let seconds = |hundredths: u32| f64::from(hundredths) / 100.0;
        format!(
            "the {} run is {:.1} s slower than the {} run: the computer driver lost {:.1} s {} (it left the road or slowed there)",
            CLASS_NAMES[self.class],
            seconds(self.by),
            CLASS_NAMES[self.class + 1],
            seconds(self.lost),
            stretch_name(self.stretch, places)
        )
    }
}

/// The classes of `class` (each class's times at the places, the fastest class first) whose run
/// took longer than the next class's, each with the stretch it lost the most in.
pub fn slower_than_next(class: &[Vec<u32>]) -> Vec<Slower> {
    let legs = |times: &[u32]| -> Vec<u32> {
        let mut before = 0;
        times
            .iter()
            .map(|&t| {
                let leg = t.saturating_sub(before);
                before = t;
                leg
            })
            .collect()
    };
    let mut slower = Vec::new();
    for (k, pair) in class.windows(2).enumerate() {
        let (Some(&this), Some(&next)) = (pair[0].last(), pair[1].last()) else {
            continue;
        };
        if this <= next {
            continue;
        }
        let lost = legs(&pair[0])
            .into_iter()
            .zip(legs(&pair[1]))
            .map(|(a, b)| a.saturating_sub(b))
            .enumerate()
            // The first of the stretches it lost the most in.
            .max_by_key(|&(stretch, lost)| (lost, std::cmp::Reverse(stretch)));
        if let Some((stretch, lost)) = lost {
            slower.push(Slower {
                class: k,
                by: this - next,
                stretch,
                lost,
            });
        }
    }
    slower
}

/// The most cars a class's runs are made in (`CLASS_CARS`).
pub const MOST_CARS: usize = 3;

/// The computer driver's time on each of the game's 36 stages (in the order of `rally::COURSES`) in
/// each car of each class (`CLASS_CARS`; 0 past a class's cars), in hundredths of a second, as
/// `--measure-stage` measures it: the single rally's run of the stage, the first gearbox, the
/// program as it was when this was made (a driver that changes changes these; they are made again
/// then, with `tools/measure_bases.sh`). Where the driver got stuck for good on a stage of the
/// game it was put on further along, and the time is kept so: what a car is set against is its
/// proportion over the whole of the base stage.
pub const BASE_DRIVER: [[[u32; MOST_CARS]; CLASSES]; 36] = [
    [
        [92_284, 90_728, 90_328],
        [104_739, 107_259, 105_588],
        [109_773, 115_072, 109_344],
        [114_578, 108_371, 0],
    ],
    [
        [76_390, 73_715, 73_728],
        [83_422, 89_439, 87_838],
        [86_393, 90_615, 86_042],
        [91_883, 87_113, 0],
    ],
    [
        [106_415, 103_443, 101_791],
        [115_862, 119_757, 114_336],
        [118_681, 123_022, 118_311],
        [123_323, 116_021, 0],
    ],
    [
        [112_280, 108_662, 107_310],
        [125_009, 128_265, 125_852],
        [129_764, 133_502, 128_547],
        [133_750, 125_656, 0],
    ],
    [
        [112_486, 111_336, 108_608],
        [128_453, 131_960, 128_889],
        [132_551, 137_214, 132_826],
        [136_492, 131_070, 0],
    ],
    [
        [95_878, 96_641, 92_739],
        [110_133, 111_120, 109_830],
        [115_709, 116_728, 111_448],
        [116_719, 109_480, 0],
    ],
    [
        [173_597, 168_067, 167_723],
        [189_620, 193_743, 188_959],
        [195_572, 201_059, 193_776],
        [201_945, 192_297, 0],
    ],
    [
        [142_525, 139_444, 137_034],
        [156_832, 159_244, 156_961],
        [160_675, 166_550, 160_878],
        [167_224, 157_583, 0],
    ],
    [
        [127_333, 123_814, 125_419],
        [143_808, 147_089, 145_159],
        [148_044, 152_798, 147_892],
        [153_838, 148_082, 0],
    ],
    [
        [156_644, 152_183, 151_623],
        [171_888, 172_651, 170_634],
        [177_733, 182_841, 175_368],
        [183_386, 173_780, 0],
    ],
    [
        [67_759, 66_275, 64_035],
        [76_267, 75_611, 75_932],
        [77_481, 80_221, 77_303],
        [80_160, 72_354, 0],
    ],
    [
        [127_880, 123_478, 122_550],
        [139_985, 144_753, 142_018],
        [145_461, 149_683, 143_923],
        [150_038, 141_983, 0],
    ],
    [
        [72_891, 70_422, 69_664],
        [80_826, 83_079, 82_607],
        [84_036, 86_851, 83_495],
        [87_549, 82_813, 0],
    ],
    [
        [41_390, 40_260, 40_700],
        [46_063, 48_381, 47_276],
        [49_248, 51_448, 48_969],
        [51_598, 46_559, 0],
    ],
    [
        [47_814, 46_736, 46_265],
        [53_130, 55_498, 54_248],
        [56_283, 58_232, 55_967],
        [58_371, 53_726, 0],
    ],
    [
        [59_781, 58_495, 57_965],
        [64_981, 67_398, 66_090],
        [68_283, 70_148, 67_968],
        [70_245, 65_593, 0],
    ],
    [
        [133_774, 131_014, 129_626],
        [146_098, 149_778, 146_632],
        [151_983, 155_557, 150_290],
        [155_959, 148_997, 0],
    ],
    [
        [142_161, 139_638, 141_125],
        [152_313, 160_751, 153_196],
        [157_814, 160_314, 156_635],
        [160_959, 154_247, 0],
    ],
    [
        [35_205, 34_290, 33_824],
        [39_614, 41_500, 40_581],
        [42_329, 44_169, 42_086],
        [44_273, 39_968, 0],
    ],
    [
        [49_415, 47_042, 47_137],
        [54_674, 57_032, 55_900],
        [58_026, 60_204, 57_697],
        [60_222, 55_230, 0],
    ],
    [
        [48_378, 47_485, 46_789],
        [52_426, 56_884, 54_168],
        [57_556, 59_227, 56_945],
        [59_240, 55_352, 0],
    ],
    [
        [48_320, 46_977, 46_365],
        [54_662, 56_572, 56_146],
        [58_036, 59_881, 57_730],
        [60_034, 55_277, 0],
    ],
    [
        [14_639, 14_334, 14_054],
        [16_692, 17_435, 16_998],
        [17_689, 18_443, 17_588],
        [18_526, 16_765, 0],
    ],
    [
        [53_346, 52_034, 51_213],
        [58_154, 61_875, 58_690],
        [61_877, 64_178, 61_161],
        [64_407, 61_784, 0],
    ],
    [
        [76_538, 74_884, 73_950],
        [84_646, 86_735, 85_216],
        [90_426, 91_175, 88_757],
        [92_207, 87_692, 0],
    ],
    [
        [84_217, 81_950, 83_271],
        [98_071, 99_909, 96_735],
        [98_473, 101_598, 97_769],
        [104_632, 98_964, 0],
    ],
    [
        [83_416, 79_760, 81_330],
        [89_754, 93_209, 90_516],
        [98_360, 97_057, 93_410],
        [100_034, 91_772, 0],
    ],
    [
        [82_218, 80_911, 80_065],
        [94_009, 97_172, 94_210],
        [98_575, 100_554, 95_418],
        [102_701, 93_633, 0],
    ],
    [
        [67_812, 66_233, 65_146],
        [74_002, 76_375, 75_346],
        [78_009, 80_245, 77_453],
        [80_482, 75_280, 0],
    ],
    [
        [73_491, 71_337, 69_857],
        [82_883, 86_453, 84_377],
        [88_394, 91_540, 88_717],
        [91_143, 85_215, 0],
    ],
    [
        [43_814, 43_049, 42_459],
        [47_262, 51_575, 48_712],
        [52_430, 54_460, 51_708],
        [54_715, 49_822, 0],
    ],
    [
        [69_373, 68_142, 67_407],
        [74_806, 79_467, 75_443],
        [78_727, 81_831, 77_501],
        [81_015, 76_858, 0],
    ],
    [
        [82_844, 81_284, 80_492],
        [88_966, 92_117, 89_761],
        [94_065, 96_311, 92_887],
        [96_478, 91_196, 0],
    ],
    [
        [40_662, 39_904, 39_366],
        [44_015, 46_105, 45_369],
        [48_102, 50_597, 47_900],
        [51_954, 45_625, 0],
    ],
    [
        [83_813, 82_345, 81_234],
        [88_677, 91_711, 90_826],
        [97_289, 95_915, 92_860],
        [96_556, 91_892, 0],
    ],
    [
        [97_758, 93_325, 93_944],
        [106_383, 112_114, 105_736],
        [108_571, 116_178, 109_042],
        [113_722, 109_334, 0],
    ],
];

/// What a stage's manifest keeps of its timing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    /// Each class's run (A8 first), the stage time at each split and the finish; none in an older
    /// editor's measure.
    pub class: Vec<Vec<u32>>,
    /// The car of each class's run: its place in the class's `CLASS_CARS`.
    pub cars: Vec<u32>,
    /// The arcade's run, the stage time at each split and the finish.
    pub arcade: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {
    #[serde(default)]
    class: Vec<Vec<u32>>,
    #[serde(default)]
    cars: Vec<u32>,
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
            cars: raw.cars,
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
        if self.cars.len() != self.class.len() {
            return Err(format!(
                "`cars` has {} cars and `class` {} runs: one for each run",
                self.cars.len(),
                self.class.len()
            ));
        }
        if let Some(k) =
            (0..self.cars.len()).find(|&k| self.cars[k] as usize >= CLASS_CARS[k].len())
        {
            return Err(format!(
                "`cars`, the {} class's car {} is not one of its {} (0 to {})",
                CLASS_NAMES[k],
                self.cars[k],
                CLASS_CARS[k].len(),
                CLASS_CARS[k].len() - 1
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
            text.push_str(&format!("cars = [{}]\n", list(&self.cars)));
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

/// The driver's time on the game's stage `course` in car `car` (its place in `CLASS_CARS`) of class
/// `class`, when it is measured.
pub fn base_driver(course: u32, class: usize, car: usize) -> Option<u32> {
    let track = super::rally::track_of_course(course)? as usize;
    BASE_DRIVER
        .get(track)?
        .get(class)?
        .get(car)
        .copied()
        .filter(|&t| t > 0)
}

/// The driver's times on the game's stage `course` in each car of each class, when every one is
/// measured.
pub fn base_drivers(course: u32) -> Option<[[u32; MOST_CARS]; CLASSES]> {
    let track = super::rally::track_of_course(course)? as usize;
    let all = *BASE_DRIVER.get(track)?;
    (0..CLASSES)
        .all(|k| (0..CLASS_CARS[k].len()).all(|c| all[k][c] > 0))
        .then_some(all)
}

/// Class `class`'s time from the driver's `driver` hundredths in a car whose time on the base stage
/// is `base_driver`, the class's time there being `base_class`: the same proportion,
/// `CLASS_MARGIN_PERCENT` slower, kept to a stage's times.
pub fn class_time(driver: u32, base_class: u32, base_driver: u32) -> u32 {
    let proportional = scaled(base_class, driver, base_driver.max(1));
    let with_margin = proportional * u64::from(100 + CLASS_MARGIN_PERCENT) / 100;
    with_margin.clamp(u64::from(*TIME.start()), u64::from(*TIME.end())) as u32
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
        let mut t = class_time(driver[k], class, base_driver[k]);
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
/// the driver's times `base_drivers` (in each car of each class). Refused: a timing with no run in
/// each class's car.
pub fn fill(
    measured: &Measured,
    base_class: [u32; 4],
    base_drivers: [[u32; MOST_CARS]; CLASSES],
) -> Result<Filled, String> {
    if !measured.by_class() {
        return Err("the stage was measured by an older editor, in one car: time it again".into());
    }
    let finishes: [u32; CLASSES] =
        std::array::from_fn(|k| measured.class[k].last().copied().unwrap_or(0));
    let base_driver: [u32; CLASSES] =
        std::array::from_fn(|k| base_drivers[k][measured.cars[k] as usize]);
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

    #[test]
    fn a_class_slower_than_the_next_is_told_with_the_stretch_it_lost_the_time_in() {
        // Classes in order: none is told.
        assert!(slower_than_next(&measured().class).is_empty());
        // The A8 run loses 16 s between split 2 and split 3 and ends behind the A7 run.
        let class = vec![
            vec![3515, 7587, 13936, 17532, 21360, 22107],
            vec![3818, 8114, 12399, 16248, 20240, 21035],
            vec![4267, 8850, 13508, 17762, 22065, 22944],
            vec![4445, 9193, 13932, 18357, 22789, 23704],
        ];
        let slower = slower_than_next(&class);
        assert_eq!(
            slower,
            vec![Slower {
                class: 0,
                by: 1072,
                stretch: 2,
                lost: 2064
            }]
        );
        assert_eq!(
            slower[0].text(6),
            "the A8 run is 10.7 s slower than the A7 run: the computer driver lost 20.6 s between split 2 and split 3 (it left the road or slowed there)"
        );
        // Equal times are in order; a stage of one place names the start and the finish.
        assert!(slower_than_next(&[vec![500], vec![500]]).is_empty());
        let one = slower_than_next(&[vec![600], vec![500]]);
        assert_eq!(
            one[0].text(1),
            "the A8 run is 1.0 s slower than the A7 run: the computer driver lost 1.0 s between the start and the finish (it left the road or slowed there)"
        );
    }

    fn measured() -> Measured {
        Measured {
            class: vec![
                vec![1500, 3100, 5400],
                vec![1600, 3300, 5700],
                vec![1700, 3500, 6000],
                vec![1800, 3700, 6300],
            ],
            cars: vec![0, 1, 0, 0],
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
        let other =
            "class = [[500], [500], [500], [500]]\ncars = [0, 0, 0, 0]\narcade = [500, 600]";
        assert!(bad(other).contains("same splits"));
        // An older editor's measure is read and fills nothing.
        let old =
            Measured::of(toml::from_str("forward = [1500, 3100]\narcade = [1480, 3050]").unwrap())
                .unwrap();
        assert!(!old.by_class());
        assert_eq!(old.finish(), 0);
        assert!(fill(&old, [5000, 5200, 5400, 5600], [[6000; MOST_CARS]; CLASSES]).is_err());
        assert!(
            bad("class = [[500], [500], [500], [500]]\ncars = [0, 0, 0]\narcade = [500]")
                .contains("`cars` has 3")
        );
        assert!(
            bad("class = [[500], [500], [500], [500]]\ncars = [0, 0, 0, 2]\narcade = [500]")
                .contains("the A5 class's car 2")
        );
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
        // The A7 run was made in its second car, whose base time is 6300.
        let drivers = [[6000, 1, 1], [1, 6300, 1], [6600, 1, 1], [6900, 1, 1]];
        let a = fill(&measured(), base, drivers).unwrap();
        assert_eq!(a, fill(&measured(), base, drivers).unwrap());
        // The A8 car's driver took 5400; on the base 6000: the class is 0.9 of the base's.
        assert_eq!(a.class[0], 4500 * (100 + CLASS_MARGIN_PERCENT) / 100);
        assert_eq!(a.fastest.len(), 3);
        assert_eq!(*a.fastest.last().unwrap(), a.class[0]);
        assert!(a.fastest.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(a.gap, default_gap(a.class[0]));
        assert_eq!(a.arcade, vec![20, 21, 30]);
        assert_eq!(a.class[1], class_time(5700, 5200, 6300));
        assert!(fill(&measured(), base, [[0; MOST_CARS]; CLASSES]).is_err());
    }

    #[test]
    fn a_run_that_did_not_drive_every_stretch_is_not_taken() {
        let times = [1000, 2000, 3000, 4000];
        let pace = [10.0, 20.0, 30.0, 40.0];
        assert_eq!(run_check(&times, &[], Some(&pace)), None);
        assert_eq!(run_check(&times, &[], None), None);
        // Stuck between split 2 and split 3 (it had crossed two places).
        let (stretch, why) = run_check(&times, &[2], Some(&pace)).unwrap();
        assert_eq!(stretch, 2);
        assert!(why.contains("stuck between split 2 and split 3"), "{why}");
        // A stretch four times its pace elsewhere: left the road there.
        let slow = [1000, 2000, 6000, 7000];
        let (stretch, why) = run_check(&slow, &[], Some(&pace)).unwrap();
        assert_eq!(stretch, 2);
        assert!(why.contains("4.0 times"), "{why}");
        // Twice its pace on one stretch is a slow corner, not a stall.
        assert_eq!(run_check(&[1000, 2000, 4000, 5000], &[], Some(&pace)), None);
        assert_eq!(stretch_name(0, 4), "between the start and split 1");
        assert_eq!(stretch_name(3, 4), "between split 3 and the finish");
        let refused = class_refusal(1, "it got stuck");
        assert!(
            refused.starts_with("A7: none of its cars (Renault Megane, "),
            "{refused}"
        );
        assert!(refused.contains("set [times] by hand"), "{refused}");
    }

    #[test]
    fn the_games_stages_have_their_drivers_times() {
        assert_eq!(BASE_DRIVER.len(), super::super::rally::COURSES.len());
        for stage in BASE_DRIVER {
            for (k, cars) in stage.iter().enumerate() {
                for (c, &t) in cars.iter().enumerate() {
                    assert_eq!(
                        c < CLASS_CARS[k].len(),
                        TIME.contains(&t),
                        "class {k} car {c}"
                    );
                }
            }
        }
        assert_eq!(base_driver(21, 1, 0), Some(BASE_DRIVER[30][1][0]));
        assert_eq!(base_drivers(21), Some(BASE_DRIVER[30]));
        assert_eq!(base_driver(5, 0, 0), None);
        assert_eq!(base_driver(21, 3, 2), None);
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
