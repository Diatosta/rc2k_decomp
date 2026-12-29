//! What the programs are told when a race ends (`race.finished`, `stage.finished`,
//! `rally.finished`): the results record (`rc2k_program::results`) made from what the race left
//! for each car. Pure rules; the game reads the race and gives the figures here (`CarEnd`).

use crate::menu::event::is_no_time;
use crate::programs::race_setup::place_in_field;
use crate::race::outcome::RaceOutcome;
use crate::race::snapshot::TYRE_GAUGES;
use rc2k_program::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_SPLITS, WHEELS};
use rc2k_program::results::{
    CarResult, Outcome, RETIRED_BROKEN, RETIRED_STOPPED, RaceResults, RallyResults,
};

/// A stage time and a split are kept in hundredths of a second; a program is told milliseconds.
const MS_PER_TICK: u32 = 10;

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
    /// Whether the car's race counts: the computer never drove it for its player, and no debug
    /// tool moved, froze or held it.
    pub counts: bool,
}

/// How a car's race ended, and the cause of a retirement (`RETIRED_*`, 0 for none).
///
/// A car that crossed the line finished; one whose player left the race quit; a car with no
/// result is broken (a drive train gauge at its top) or stood still too long; any other word is a
/// car that was still racing when the race was over, which is a retirement as well.
pub fn outcome_of(outcome: RaceOutcome, broken: bool) -> (Outcome, u8) {
    match outcome {
        RaceOutcome::Left => (Outcome::Quit, 0),
        RaceOutcome::CROSSED_THE_LINE => (Outcome::Finished, 0),
        _ if broken => (Outcome::CrashedOut, RETIRED_BROKEN),
        _ => (Outcome::Retired, RETIRED_STOPPED),
    }
}

/// Where a race's results stand in a whole rally (`RaceResults::stage`, `stages`): all 0 for a race
/// that is no part of one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InRally {
    pub stage: u8,
    pub stages: u8,
}

/// The results of a race from its cars (the first car is the player the event is for), ranked
/// together with the field's `rivals` times (hundredths of a second, one for each rival that
/// finished). Refused: no car, or more than a program is told of.
pub fn results_of(
    token: u64,
    cars: &[CarEnd],
    rivals: &[u32],
    in_rally: InRally,
) -> Result<RaceResults, String> {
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
                    .count()
                    + rivals.iter().filter(|&&time| time < car.time).count();
                u8::try_from(faster + 1).unwrap_or(u8::MAX)
            } else {
                0
            };
            let ms = |ticks: u32| ticks.saturating_mul(MS_PER_TICK);
            CarResult {
                position,
                total_ms: if finished(n) { ms(car.time) } else { 0 },
                splits: car.splits.iter().take(MAX_SPLITS).map(|&t| ms(t)).collect(),
                retirement: ended[n].1,
                damage: car.gauges.to_vec(),
                tyre_wear: tyre_wear(&car.gauges),
                counts: car.counts,
            }
        })
        .collect();
    Ok(RaceResults {
        outcome: ended[0].0,
        token,
        stage: in_rally.stage,
        stages: in_rally.stages,
        cars: results,
    })
}

/// How a whole rally ended for the player, from what its last stage left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RallyEnd {
    /// The stages the player finished, out of `stages`.
    pub finished: u8,
    pub stages: u8,
    /// How the last stage run ended for the player and why it retired (`RETIRED_*`, 0 for none).
    pub last: (Outcome, u8),
    /// The player's total over the finished stages, in hundredths of a second.
    pub total: u32,
    /// The gauges the car ended with.
    pub gauges: [u32; DAMAGE_GAUGES],
    /// Whether every stage the player was seen to drive counts.
    pub counts: bool,
}

/// The results `rally.finished` tells: finished when every stage was, the player's place by its
/// total among the field's `rival_totals`; else how the stage that ended it ended (a rally left
/// before its end, a car that retired), with no total and no place.
///
/// A rally counts when every stage of it did. One gone on with from a kept state has stages driven
/// on another day, of which only the total is left: a stage that did not count gave it no time, and
/// a player still in the rally (the last stage finished) has no other way to be without a total.
pub fn rally_results_of(token: u64, end: RallyEnd, rival_totals: &[u32]) -> RallyResults {
    let whole = end.finished == end.stages && end.stages > 0;
    let (outcome, retirement) = if whole {
        (Outcome::Finished, 0)
    } else {
        match end.last {
            // The player left between stages, or a stage ended with a finished car that no
            // later stage followed: the rally was left.
            (Outcome::Finished, _) => (Outcome::Quit, 0),
            other => other,
        }
    };
    RallyResults {
        token,
        outcome,
        stages_finished: end.finished,
        stages: end.stages,
        position: if whole {
            u8::try_from(place_in_field(end.total, rival_totals)).unwrap_or(u8::MAX)
        } else {
            0
        },
        total_ms: if whole {
            end.total.saturating_mul(MS_PER_TICK)
        } else {
            0
        },
        retirement,
        damage: end.gauges.to_vec(),
        tyre_wear: tyre_wear(&end.gauges),
        counts: end.counts && !(end.last.0 == Outcome::Finished && is_no_time(end.total)),
    }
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
            counts: true,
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
        let results = results_of(77, &cars, &[], InRally::default()).unwrap();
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
    fn the_field_s_times_rank_with_the_cars_and_the_rally_s_place_is_told_back() {
        let ours = [car(RaceOutcome::CROSSED_THE_LINE, 6150)];
        let in_rally = InRally {
            stage: 2,
            stages: 6,
        };
        // Two rivals faster, one slower, one level (a level time is not ahead).
        let results = results_of(5, &ours, &[6000, 6100, 6150, 7000], in_rally).unwrap();
        assert_eq!(results.cars[0].position, 3);
        assert_eq!((results.stage, results.stages), (2, 6));
        // A car that did not finish has no place, whatever the field did.
        let out = [car(RaceOutcome::NoResult, 0)];
        assert_eq!(
            results_of(5, &out, &[6000], in_rally).unwrap().cars[0].position,
            0
        );
    }

    #[test]
    fn a_rally_is_told_by_its_total_when_whole_and_by_what_ended_it_when_not() {
        let end = |finished, last| RallyEnd {
            finished,
            stages: 6,
            last,
            total: 30_000,
            gauges: [3; DAMAGE_GAUGES],
            counts: true,
        };
        let whole = rally_results_of(9, end(6, (Outcome::Finished, 0)), &[29_000, 31_000, 30_000]);
        assert_eq!(whole.outcome, Outcome::Finished);
        assert_eq!((whole.position, whole.total_ms), (2, 300_000));
        assert_eq!(
            (whole.stages_finished, whole.stages, whole.token),
            (6, 6, 9)
        );
        assert_eq!(whole.damage, [3; DAMAGE_GAUGES]);
        let retired = rally_results_of(9, end(2, (Outcome::CrashedOut, RETIRED_BROKEN)), &[1]);
        assert_eq!(retired.outcome, Outcome::CrashedOut);
        assert_eq!((retired.position, retired.total_ms), (0, 0));
        assert_eq!(
            (retired.retirement, retired.stages_finished),
            (RETIRED_BROKEN, 2)
        );
        // The player left at a screen between two stages.
        let left = rally_results_of(9, end(3, (Outcome::Finished, 0)), &[]);
        assert_eq!(left.outcome, Outcome::Quit);
    }

    #[test]
    fn each_car_is_told_whether_its_race_counts_with_the_time_it_drove() {
        let mut cars = [
            car(RaceOutcome::CROSSED_THE_LINE, 6150),
            car(RaceOutcome::CROSSED_THE_LINE, 6000),
        ];
        cars[1].counts = false;
        let results = results_of(1, &cars, &[], InRally::default()).unwrap();
        let told: Vec<_> = results
            .cars
            .iter()
            .map(|c| (c.counts, c.position, c.total_ms))
            .collect();
        assert_eq!(told, [(true, 2, 61_500), (false, 1, 60_000)]);
    }

    #[test]
    fn a_rally_counts_when_every_stage_did_those_of_another_day_too() {
        use crate::menu::event::NO_TIME;
        let counts = |finished, last, total, counts| {
            let end = RallyEnd {
                finished,
                stages: 6,
                last,
                total,
                gauges: [0; DAMAGE_GAUGES],
                counts,
            };
            rally_results_of(9, end, &[]).counts
        };
        let finished = (Outcome::Finished, 0);
        assert!(counts(6, finished, 30_000, true));
        assert!(!counts(6, finished, NO_TIME + 30_000, false));
        // Left, or retired from, after a stage that did not count.
        assert!(!counts(2, finished, 30_000, false));
        assert!(!counts(
            2,
            (Outcome::Retired, RETIRED_STOPPED),
            NO_TIME,
            false
        ));
        // Gone on with from a kept state: the total alone tells.
        assert!(!counts(3, finished, NO_TIME + 9000, true));
        // A retirement empties the total; the stages driven counted.
        assert!(counts(
            2,
            (Outcome::Retired, RETIRED_STOPPED),
            NO_TIME,
            true
        ));
    }

    #[test]
    fn tyre_wear_is_held_to_a_hundred() {
        let mut one = car(RaceOutcome::CROSSED_THE_LINE, 1);
        one.gauges[TYRE_GAUGES.start] = 4000;
        assert_eq!(
            results_of(0, &[one], &[], InRally::default()).unwrap().cars[0].tyre_wear[0],
            100
        );
    }

    #[test]
    fn no_car_or_too_many_is_refused() {
        assert!(results_of(0, &[], &[], InRally::default()).is_err());
        let many = vec![car(RaceOutcome::Left, 0); MAX_HUD_CARS + 1];
        assert!(results_of(0, &many, &[], InRally::default()).is_err());
        assert_eq!(
            results_of(0, &[car(RaceOutcome::Left, 0)], &[], InRally::default())
                .unwrap()
                .outcome,
            Outcome::Quit
        );
    }
}
