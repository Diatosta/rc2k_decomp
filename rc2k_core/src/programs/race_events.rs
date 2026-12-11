//! What the programs are told when a race ends (`race.finished`, `stage.finished`,
//! `rally.finished`): the results record (`rc2k_program::results`) made from what the race left
//! for each car. Pure rules; the game reads the race and gives the figures here (`CarEnd`).

use crate::race::outcome::RaceOutcome;
use crate::race::snapshot::TYRE_GAUGES;
use rc2k_program::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_SPLITS, WHEELS};
use rc2k_program::results::{CarResult, Outcome, RETIRED_BROKEN, RETIRED_STOPPED, RaceResults};

/// A stage time and a split are kept in hundredths of a second; a program is told milliseconds.
const MS_PER_TICK: u32 = 10;
/// The race's word for a car that crossed the line.
const CROSSED_THE_LINE: u32 = 2;

/// What one car's end of a race left, as the game holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarEnd {
    /// The car's outcome word (`RaceOutcome`).
    pub outcome: RaceOutcome,
    /// Whether a drive train gauge reached its top, so the car is broken.
    pub broken: bool,
    /// The car's time, in hundredths of a second (what it has when it finished).
    pub time: u32,
    /// The times at the splits it passed, in hundredths.
    pub splits: Vec<u32>,
    /// The 51 gauges as whole numbers (`rc2k_core::race::snapshot::GAUGES`).
    pub gauges: [u32; DAMAGE_GAUGES],
}

/// How a car's race ended, and the cause of a retirement (`RETIRED_*`, 0 for none).
///
/// A car that crossed the line finished; one whose player left the race quit; a car with no
/// result is broken (a drive train gauge at its top) or stood still too long; any other word is a
/// car that was still racing when the race was over, which is a retirement as well.
pub fn outcome_of(outcome: RaceOutcome, broken: bool) -> (Outcome, u8) {
    match outcome {
        RaceOutcome::Left => (Outcome::Quit, 0),
        RaceOutcome::Finished(CROSSED_THE_LINE) => (Outcome::Finished, 0),
        _ if broken => (Outcome::CrashedOut, RETIRED_BROKEN),
        _ => (Outcome::Retired, RETIRED_STOPPED),
    }
}

/// The results of a race from its cars (the first car is the player the event is for). Refused:
/// no car, or more than a program is told of.
pub fn results_of(token: u64, cars: &[CarEnd]) -> Result<RaceResults, String> {
    if cars.is_empty() || cars.len() > MAX_HUD_CARS {
        return Err(format!("{} cars, not 1 to {MAX_HUD_CARS}", cars.len()));
    }
    let ended: Vec<(Outcome, u8)> = cars
        .iter()
        .map(|c| outcome_of(c.outcome, c.broken))
        .collect();
    let finished = |n: usize| ended[n].0 == Outcome::Finished;
    let results = cars
        .iter()
        .enumerate()
        .map(|(n, car)| {
            // The place among the cars that finished, by time; equal times share one.
            let position = if finished(n) {
                let faster = (0..cars.len())
                    .filter(|&m| finished(m) && cars[m].time < car.time)
                    .count();
                u8::try_from(faster + 1).unwrap_or(u8::MAX)
            } else {
                0
            };
            let ms = |ticks: u32| ticks.saturating_mul(MS_PER_TICK);
            CarResult {
                position,
                total_ms: if finished(n) { ms(car.time) } else { 0 },
                splits: car.splits.iter().take(MAX_SPLITS).map(|&t| ms(t)).collect(),
                penalty_ms: 0,
                retirement: ended[n].1,
                damage: car.gauges.to_vec(),
                tyre_wear: tyre_wear(&car.gauges),
                points: 0,
            }
        })
        .collect();
    Ok(RaceResults {
        outcome: ended[0].0,
        token,
        cars: results,
    })
}

/// The wear of the four tyres, 0 to 100.
fn tyre_wear(gauges: &[u32; DAMAGE_GAUGES]) -> [u8; WHEELS] {
    std::array::from_fn(|k| gauges[TYRE_GAUGES.start + k].min(100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(outcome: RaceOutcome, time: u32) -> CarEnd {
        CarEnd {
            outcome,
            broken: false,
            time,
            splits: vec![1000, 2500],
            gauges: std::array::from_fn(|k| k as u32),
        }
    }

    #[test]
    fn the_outcome_words_are_told_as_a_program_knows_them() {
        let none = RaceOutcome::NoResult;
        assert_eq!(
            outcome_of(RaceOutcome::CROSSED_THE_LINE, false),
            (Outcome::Finished, 0)
        );
        assert_eq!(outcome_of(RaceOutcome::Left, false), (Outcome::Quit, 0));
        // Leaving wins over a broken car: the player decided.
        assert_eq!(outcome_of(RaceOutcome::Left, true), (Outcome::Quit, 0));
        assert_eq!(outcome_of(none, false), (Outcome::Retired, RETIRED_STOPPED));
        assert_eq!(
            outcome_of(none, true),
            (Outcome::CrashedOut, RETIRED_BROKEN)
        );
        assert_eq!(
            outcome_of(RaceOutcome::RACING, false),
            (Outcome::Retired, RETIRED_STOPPED)
        );
    }

    #[test]
    fn times_are_milliseconds_and_places_are_among_the_cars_that_finished() {
        let cars = [
            car(RaceOutcome::CROSSED_THE_LINE, 6150),
            car(RaceOutcome::NoResult, 0),
            car(RaceOutcome::CROSSED_THE_LINE, 6000),
            car(RaceOutcome::CROSSED_THE_LINE, 6150),
        ];
        let results = results_of(77, &cars).unwrap();
        assert_eq!(results.token, 77);
        assert_eq!(results.outcome, Outcome::Finished);
        let places: Vec<u8> = results.cars.iter().map(|c| c.position).collect();
        assert_eq!(places, [2, 0, 1, 2]);
        assert_eq!(results.cars[0].total_ms, 61_500);
        assert_eq!(results.cars[0].splits, [10_000, 25_000]);
        assert_eq!(results.cars[1].total_ms, 0);
        assert_eq!(results.cars[1].retirement, RETIRED_STOPPED);
        assert_eq!(results.cars[0].damage.len(), DAMAGE_GAUGES);
        assert_eq!(results.cars[0].tyre_wear, [46, 47, 48, 49]);
    }

    #[test]
    fn tyre_wear_is_held_to_a_hundred() {
        let mut one = car(RaceOutcome::CROSSED_THE_LINE, 1);
        one.gauges[TYRE_GAUGES.start] = 4000;
        assert_eq!(results_of(0, &[one]).unwrap().cars[0].tyre_wear[0], 100);
    }

    #[test]
    fn no_car_or_too_many_is_refused() {
        assert!(results_of(0, &[]).is_err());
        let many = vec![car(RaceOutcome::Left, 0); MAX_HUD_CARS + 1];
        assert!(results_of(0, &many).is_err());
        assert_eq!(
            results_of(0, &[car(RaceOutcome::Left, 0)]).unwrap().outcome,
            Outcome::Quit
        );
    }
}
