//! The arcade's clock for a course made of several stages: one clock for the whole drive.
//!
//! The arcade gives a stage a start time and, at each of its timed places, more time: the stage's
//! own line of numbers is the time of its legs (the start time grown by its difficulty's
//! percentage, then one for the way on from each split). A course of several stages has one clock,
//! so the legs of its stages and of the roads between them are laid in order and each is given
//! where it begins; a road's leg is its length at the rate (seconds a metre) the stage before it
//! asked for its splits. The engine times every one of the course's places, and each gives the
//! way on from it as a stage's own place does.

use rc2k_program::built::{TIMED_FINISH, TIMED_MARK, TIMED_SPLIT, TIMED_START, TimedPlace};

/// A stage's own clock: its line of numbers (the start time, then the extension each split
/// gives), the percentage its difficulty adds to the start time, and its length in metres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageClock {
    pub number: u32,
    pub numbers: Vec<u32>,
    pub extra_percentage: u32,
    pub length_metres: u64,
}

impl StageClock {
    /// The time a stage starts with, in seconds: the first number and the percentage of the sum.
    pub fn allowance(&self) -> u32 {
        let total: u32 = self.numbers.iter().sum();
        self.numbers.first().copied().unwrap_or(0) + self.extra_percentage * total / 100
    }

    /// What the stage's splits give in all, in seconds.
    pub fn extensions(&self) -> u32 {
        self.numbers.iter().skip(1).sum()
    }
}

/// The seconds a road gives: its length at the rate its stage gave its extensions.
fn road_time(stage: &StageClock, metres: f64) -> u32 {
    if stage.length_metres == 0 {
        return 0;
    }
    (u64::from(stage.extensions()) * metres.round() as u64 / stage.length_metres) as u32
}

/// The numbers the engine is given for the course's `places` (each at `at` metres along the
/// course), from the stages' own clocks: number `i` is the time for the way on from the `i`-th
/// place the engine times (the course's marks are no places). The way on from a stage's start
/// line is its allowance, from a split the stage's next number, from a finish line the road
/// to the next stage's start line; the last place gives nothing, the race ends there. `None`
/// when a place's stage has no clock.
pub fn arcade_numbers(
    places: &[TimedPlace],
    at: &[f64],
    stages: &[StageClock],
) -> Option<Vec<u32>> {
    let timed: Vec<(usize, &TimedPlace)> = places
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role != TIMED_MARK)
        .collect();
    let mut splits = vec![0usize; stages.len()];
    let mut numbers = Vec::with_capacity(timed.len());
    for (k, &(i, place)) in timed.iter().enumerate() {
        let n = stages.iter().position(|s| s.number == place.stage)?;
        let stage = &stages[n];
        numbers.push(match place.role {
            TIMED_START => stage.allowance(),
            TIMED_SPLIT => {
                splits[n] += 1;
                stage.numbers.get(splits[n]).copied().unwrap_or(0)
            }
            TIMED_FINISH => match timed.get(k + 1) {
                Some(&(next, _)) => road_time(stage, at.get(next)? - at.get(i)?),
                None => 0,
            },
            _ => 0,
        });
    }
    Some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(stage: u32, role: u8) -> TimedPlace {
        TimedPlace {
            stage,
            role,
            checkpoint: 0,
        }
    }

    fn clock(number: u32, numbers: &[u32], percentage: u32, metres: u64) -> StageClock {
        StageClock {
            number,
            numbers: numbers.to_vec(),
            extra_percentage: percentage,
            length_metres: metres,
        }
    }

    #[test]
    fn a_stage_starts_with_its_first_number_and_its_percentage_of_the_sum() {
        let c = clock(
            41,
            &[53, 47, 51, 48, 51, 53, 39, 50, 47, 59, 49],
            10,
            19_000,
        );
        assert_eq!(c.allowance(), 53 + 54);
        assert_eq!(c.extensions(), 494);
    }

    #[test]
    fn the_course_is_given_each_stages_start_time_extensions_and_the_roads() {
        let stages = [
            clock(41, &[10, 5, 6], 0, 10_000),
            clock(42, &[20, 7, 8], 50, 5_000),
        ];
        let places = [
            place(41, TIMED_MARK),
            place(41, TIMED_START),
            place(41, TIMED_SPLIT),
            place(41, TIMED_SPLIT),
            place(41, TIMED_FINISH),
            place(42, TIMED_START),
            place(42, TIMED_SPLIT),
            place(42, TIMED_FINISH),
        ];
        // Metres along each place; the road from stage 41's finish (10 000 m) to stage 42's
        // start is 2 000 m.
        let at = [
            0.0, 0.0, 4000.0, 7000.0, 10_000.0, 12_000.0, 14_000.0, 17_000.0,
        ];
        let n = arcade_numbers(&places, &at, &stages).unwrap();
        // The race starts with stage 41's 10 s; its splits give the way on from each (5 s, 6 s);
        // its finish the road (2 km at 11 s in 10 km: 2 s); stage 42's start line its start time
        // (20 + 50% of 35 = 37), its split 7 s, the last finish none.
        assert_eq!(n, vec![10, 5, 6, 2, 37, 7, 0]);
    }

    #[test]
    fn a_stage_without_a_clock_gives_none() {
        let places = [place(41, TIMED_START), place(43, TIMED_FINISH)];
        let stages = [clock(41, &[10], 0, 1000)];
        assert_eq!(arcade_numbers(&places, &[0.0, 1.0], &stages), None);
    }
}
