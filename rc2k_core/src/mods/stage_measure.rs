//! A stage's times measured with the game's computer driver, and the times filled from them.
//!
//! The times were written by the stage editor the game once had: it drove a stage with the
//! game's own computer driver (off screen, on a clock of its own, so the same stage always gives the same times), once in a car of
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

use super::stage_times::{MOST_GATES, TIME};
use serde::Deserialize;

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

/// The most cars a class's runs are made in (`CLASS_CARS`).
pub const MOST_CARS: usize = 3;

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
        Self::unchecked(raw).checked()
    }

    /// The runs a manifest's `[measured]` table writes, their numbers as they are.
    pub fn unchecked(raw: Raw) -> Measured {
        Measured {
            class: raw.class,
            cars: raw.cars,
            arcade: raw.arcade,
        }
    }

    /// The timing with its runs in order and of one stage (the same number of places).
    pub fn checked(self) -> Result<Measured, String> {
        if let Some(why) = run_problem("`arcade`", &self.arcade) {
            return Err(why);
        }
        if self.class.len() != CLASSES {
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

    /// The number of timed places the timing is of (the splits and the finish).
    pub fn places(&self) -> usize {
        self.arcade.len()
    }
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
            cars: vec![0, 1, 0, 0],
            arcade: vec![1480, 3050, 5300],
        }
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
