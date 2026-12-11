//! The arcade's clock for a stage a mod adds, in its manifest's `[arcade]` table, and the rule that
//! fits it to the stage when it sets none.
//!
//! The arcade gives a stage a start time and, at each of its splits, more time: the stage's line of
//! numbers (seconds) in the game's cars data text is the time of each leg of the stage, the first for
//! the way from the start line to the first split, each next for the way on from the split before,
//! the last for the way from the last split to the finish line. A stage of a mod is driven as its
//! base stage, whose line fits the base's length and splits, not the stage's, so unless the stage
//! says otherwise its numbers are the base stage's pace (seconds a metre over its whole line) over
//! the length of each of the stage's own legs.
//!
//! ```text
//! [arcade]
//! start = 70              seconds from the start line to the first split (the difficulty adds its share)
//! extensions = [45, 60]   seconds each split gives for the way on: one for each split
//! ```

use serde::Deserialize;
use std::ops::RangeInclusive;

/// The times a number of the line may have, in seconds: the game reads three digits.
pub const SECONDS: RangeInclusive<u32> = 1..=999;
/// The most splits a stage has (its timed places less the start line and the finish line).
pub const MOST_SPLITS: usize = super::stage_times::MOST_GATES - 1;

/// What a stage sets of its arcade clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageArcade {
    /// The time the stage starts with, before the difficulty's share.
    pub start: u32,
    /// The time each split gives, in the order driven.
    pub extensions: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {
    start: u32,
    #[serde(default)]
    extensions: Vec<u32>,
}

impl StageArcade {
    /// The clock a manifest's `[arcade]` table sets, checked; the reason when it is not one.
    pub fn of(raw: Raw) -> Result<StageArcade, String> {
        StageArcade {
            start: raw.start,
            extensions: raw.extensions,
        }
        .checked()
    }

    /// The clock with every number in range; the reason when one is not.
    pub fn checked(self) -> Result<StageArcade, String> {
        let range = |what: &str, seconds: u32| {
            if SECONDS.contains(&seconds) {
                Ok(())
            } else {
                Err(format!(
                    "{what} is {seconds}: a time is {} to {} seconds",
                    SECONDS.start(),
                    SECONDS.end()
                ))
            }
        };
        range("`start`", self.start)?;
        if self.extensions.len() > MOST_SPLITS {
            return Err(format!(
                "`extensions` has {} numbers: a stage has at most {MOST_SPLITS} splits",
                self.extensions.len()
            ));
        }
        for (k, &seconds) in self.extensions.iter().enumerate() {
            range(&format!("`extensions`, number {}", k + 1), seconds)?;
        }
        Ok(self)
    }

    /// The stage's line of numbers: the start time, then each split's extension.
    pub fn numbers(&self) -> Vec<u32> {
        std::iter::once(self.start)
            .chain(self.extensions.iter().copied())
            .collect()
    }

    /// The clock of a stage whose line of numbers is `numbers` (at least the start time).
    pub fn of_numbers(numbers: &[u32]) -> Option<StageArcade> {
        let (&start, extensions) = numbers.split_first()?;
        Some(StageArcade {
            start,
            extensions: extensions.to_vec(),
        })
    }

    /// The `[arcade]` table as text, for a manifest.
    pub fn manifest_text(&self) -> String {
        let list = self
            .extensions
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "\n[arcade]\nstart = {}\nextensions = [{list}]\n",
            self.start
        )
    }
}

/// The reason a line of `numbers` does not fit a stage of `splits` splits, if it does not: the
/// engine times the start line, each split and the finish line, and gives a number to every place
/// but the last.
pub fn fits(numbers: usize, splits: usize) -> Result<(), String> {
    if numbers == splits + 1 {
        return Ok(());
    }
    Err(format!(
        "the arcade clock gives {} extension(s) but the stage has {splits} split(s): give the start time and one extension for each split",
        numbers.saturating_sub(1)
    ))
}

/// The numbers of a stage whose legs are `legs` metres long (the way between its timed places, in
/// order), from its base stage's line `base` over `base_metres`: the base's seconds a metre over
/// the whole line, kept to what a number can be. Refused: a base with no line or no length, and a
/// stage with no leg.
pub fn derived(base: &[u32], base_metres: f64, legs: &[f64]) -> Result<Vec<u32>, String> {
    if base.is_empty() || base_metres <= 0.0 {
        return Err(
            "the base stage has no arcade line or no length to fit the clock from".to_owned(),
        );
    }
    if legs.is_empty() {
        return Err("the stage has no leg between its timed places".to_owned());
    }
    let rate = f64::from(base.iter().sum::<u32>()) / base_metres;
    Ok(legs
        .iter()
        .map(|&metres| {
            (rate * metres)
                .round()
                .clamp(f64::from(*SECONDS.start()), f64::from(*SECONDS.end())) as u32
        })
        .collect())
}

/// The numbers a stage's arcade is given: its own clock (`own`, refused when it does not fit the
/// splits of the stage `legs` tell), else the base's fitted to the legs (`derived`).
pub fn numbers_for(
    own: Option<&StageArcade>,
    base: &[u32],
    base_metres: f64,
    legs: &[f64],
) -> Result<Vec<u32>, String> {
    match own {
        Some(own) => {
            let numbers = own.numbers();
            fits(numbers.len(), legs.len().saturating_sub(1))?;
            Ok(numbers)
        }
        None => derived(base, base_metres, legs),
    }
}

/// The legs of a stage in metres from the way along it of each of its timed places after the
/// start line (`check::timing`: the splits, then the finish).
pub fn legs_of(ways: &[f64]) -> Vec<f64> {
    let mut before = 0.0;
    ways.iter()
        .map(|&way| {
            let leg = way - before;
            before = way;
            leg
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_read_checked_and_written_back() {
        let raw: Raw = toml::from_str("start = 70\nextensions = [45, 60]\n").unwrap();
        let clock = StageArcade::of(raw).unwrap();
        assert_eq!(clock.numbers(), vec![70, 45, 60]);
        let text = clock.manifest_text();
        let back: Raw = toml::from_str(&text.replace("[arcade]\n", "")).unwrap();
        assert_eq!(StageArcade::of(back).unwrap(), clock);
        // A stage with no split has only its start time.
        let alone: Raw = toml::from_str("start = 30\n").unwrap();
        assert_eq!(StageArcade::of(alone).unwrap().numbers(), vec![30]);
    }

    #[test]
    fn a_number_out_of_range_is_refused_with_its_place() {
        let bad = |text: &str| StageArcade::of(toml::from_str::<Raw>(text).unwrap()).unwrap_err();
        assert!(bad("start = 0\n").contains("`start` is 0"));
        assert!(bad("start = 1000\n").contains("`start` is 1000"));
        assert!(bad("start = 5\nextensions = [3, 0]\n").contains("`extensions`, number 2 is 0"));
        let many = format!("start = 5\nextensions = [{}]\n", ["9"; 15].join(", "));
        assert!(bad(&many).contains("at most 14 splits"));
    }

    #[test]
    fn the_numbers_must_match_the_splits_of_the_stage() {
        assert!(fits(7, 6).is_ok());
        let why = fits(4, 6).unwrap_err();
        assert!(
            why.contains("3 extension(s)") && why.contains("6 split(s)"),
            "{why}"
        );
    }

    #[test]
    fn the_base_pace_is_laid_over_each_leg() {
        // 600 s over 12 000 m: 0.05 s a metre.
        let base = [200, 100, 300];
        let legs = [800.0, 400.0, 20.0];
        assert_eq!(derived(&base, 12_000.0, &legs).unwrap(), vec![40, 20, 1]);
        // A long leg is held to what three digits can say.
        assert_eq!(derived(&base, 12_000.0, &[40_000.0]).unwrap(), vec![999]);
        assert!(derived(&[], 12_000.0, &legs).is_err());
        assert!(derived(&base, 0.0, &legs).is_err());
        assert!(derived(&base, 12_000.0, &[]).is_err());
    }

    #[test]
    fn a_stage_uses_its_own_clock_or_the_base_fitted() {
        let own = StageArcade {
            start: 70,
            extensions: vec![45],
        };
        let legs = [500.0, 300.0];
        assert_eq!(
            numbers_for(Some(&own), &[100], 1000.0, &legs).unwrap(),
            vec![70, 45]
        );
        // One split on the stage, three numbers given.
        let wrong = StageArcade {
            start: 70,
            extensions: vec![45, 50],
        };
        assert!(numbers_for(Some(&wrong), &[100], 1000.0, &legs).is_err());
        assert_eq!(
            numbers_for(None, &[100], 1000.0, &legs).unwrap(),
            vec![50, 30]
        );
    }

    #[test]
    fn legs_are_the_ways_between_the_timed_places() {
        assert_eq!(legs_of(&[300.0, 800.0, 1000.0]), vec![300.0, 500.0, 200.0]);
        assert!(legs_of(&[]).is_empty());
    }
}
