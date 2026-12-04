//! The drives the time trial of a course made of several stages compares with at each timed place
//! of the course.
//!
//! A stage's time trial compares a car's time at a split with the ten best drives' times at that
//! split, and the game ships ten made-up drives for every stage. Such a course has no table
//! of its own until a drive has been saved, so the first drives are given made ones: the drive of
//! rank `r` is the one that drove each of the course's stages in the time the stage's own rank `r`
//! time (and its split times) gives, with the road between two stages driven at that stage's
//! average speed. A drive saved later (its time at every place) takes its rank
//! among them by its final time, as a time in a stage's table does.

use crate::saves::entries::{CHECKPOINTS, PER_LIST};
use rc2k_program::built::{TIMED_FINISH, TimedPlace};

/// What a stage's table keeps of one of its best drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageRecord {
    pub time: u32,
    pub checkpoints: [u32; CHECKPOINTS],
    pub nation: u32,
}

/// A stage's best drives, the best first (the vacant ones left out).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRecords {
    pub stage: u32,
    pub records: Vec<StageRecord>,
}

/// A drive of the route: the time it had at each timed place it crossed (the car starts on the
/// route's first start line and does not cross it, so the first time is the first split's), and
/// the nationality it is shown with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub nation: u32,
    pub times: Vec<u32>,
}

impl Run {
    /// The time of the drive's end: its time at the last place.
    pub fn final_time(&self) -> Option<u32> {
        self.times.last().copied()
    }
}

/// One drive's time and nationality at a place, as the split's comparison takes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    pub time: u32,
    pub nation: u32,
}

/// The stage's times at its `places` after the start line, the last being its finish: the table's
/// own split times (what a stage's time trial compares with at its split `k` is the table's `k`th)
/// for as long as they rise and stay short of the stage's time, then the rest of the places spread
/// evenly up to the stage's time, which is the finish's. A table with no split times (or one whose
/// first is not below the time) is spread evenly over the whole stage.
fn split_times(record: &StageRecord, places: usize) -> Vec<u32> {
    let mut times = Vec::with_capacity(places);
    let mut last = 0u32;
    // The splits (all places but the finish) the table's times fit.
    for k in 0..places.saturating_sub(1).min(CHECKPOINTS) {
        let own = record.checkpoints[k];
        if own <= last || own >= record.time {
            break;
        }
        times.push(own);
        last = own;
    }
    // The places left, the finish among them, share what is left of the stage's time evenly.
    let first = times.len();
    let left = (places - first) as u64;
    for n in 1..=left {
        let share = u64::from(record.time - last) * n / left;
        times.push(last + share as u32);
    }
    times
}

/// The ten made drives of the route (fewer when a stage has fewer drives; none when a stage has
/// none): `places` are the route's timed places in order without its start mark, `at` the metres
/// along the route of each, `stages` the stages' own best drives. The clock starts as the first
/// stage's does, on its start line.
pub fn made_runs(places: &[TimedPlace], at: &[f64], stages: &[StageRecords]) -> Vec<Run> {
    if places.len() != at.len() || places.is_empty() {
        return Vec::new();
    }
    // The places of each stage in order: its start line, its splits and its finish line.
    let mut groups: Vec<std::ops::Range<usize>> = Vec::new();
    for (k, place) in places.iter().enumerate() {
        match groups.last_mut() {
            Some(g) if places[g.start].stage == place.stage => g.end = k + 1,
            _ => groups.push(k..k + 1),
        }
    }
    let mut records = Vec::new();
    for g in &groups {
        let stage = places[g.start].stage;
        match stages.iter().find(|s| s.stage == stage) {
            Some(s) if !s.records.is_empty() => records.push(s),
            _ => return Vec::new(),
        }
    }
    let ranks = records.iter().map(|s| s.records.len()).max().unwrap_or(0);
    (0..ranks.min(PER_LIST))
        .map(|rank| {
            let mut times = vec![0u32; places.len()];
            let mut offset = 0;
            let mut nation = 0;
            for (n, (g, s)) in groups.iter().zip(&records).enumerate() {
                // A stage with fewer drives than the rank gives its slowest.
                let record = s.records[rank.min(s.records.len() - 1)];
                if n == 0 {
                    nation = record.nation;
                }
                let first = g.start;
                times[first] = offset;
                let splits = split_times(&record, g.len() - 1);
                for (k, t) in splits.into_iter().enumerate() {
                    times[first + 1 + k] = offset + t;
                }
                // The road to the next stage at this stage's average speed.
                let length = at[g.end - 1] - at[first];
                let road = groups
                    .get(n + 1)
                    .map_or(0.0, |next| at[next.start] - at[g.end - 1]);
                let road_time = if length > 0.0 && places[g.end - 1].role == TIMED_FINISH {
                    (f64::from(record.time) * road / length).round() as u32
                } else {
                    0
                };
                offset += record.time + road_time;
            }
            // The car starts on the first start line: its first crossing is the next place.
            times.remove(0);
            Run { nation, times }
        })
        .collect()
}

/// The ten best of `runs` at place `place` (counted from the first timed place), the best first
/// by their final times (a drive that does not reach the place keeps its rank and has no time
/// there: `None`); fewer than ten runs leave the rest `None`.
pub fn kept_at<'a>(
    runs: impl IntoIterator<Item = &'a Run>,
    place: usize,
) -> [Option<Kept>; PER_LIST] {
    let mut ranked: Vec<(u32, &Run)> = runs
        .into_iter()
        .filter_map(|run| Some((run.final_time()?, run)))
        .collect();
    ranked.sort_by_key(|(time, _)| *time);
    let mut kept = [None; PER_LIST];
    for (slot, (_, run)) in kept.iter_mut().zip(ranked) {
        *slot = run.times.get(place).map(|&time| Kept {
            time,
            nation: run.nation,
        });
    }
    kept
}

/// The metres along a course of each checkpoint `0..=last`, from checkpoint `first` (below it:
/// negative): the engine's own distances are 32 bits and wrap on a course as long as a rally's,
/// but they only rise, so each fall is a wrap. `distance(n)` is checkpoint `n`'s and `unit` the
/// distance unit's size in a metre.
pub fn metres_along(last: u32, first: u32, distance: impl Fn(u32) -> u32, unit: f64) -> Vec<f64> {
    let (mut wraps, mut before) = (0u64, distance(0));
    let mut along: Vec<f64> = (0..=last)
        .map(|n| {
            let here = distance(n);
            if here < before {
                wraps += 1;
            }
            before = here;
            ((wraps << 32) + u64::from(here)) as f64 / unit
        })
        .collect();
    let start = along.get(first as usize).copied().unwrap_or(0.0);
    for metres in &mut along {
        *metres -= start;
    }
    along
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::built::{TIMED_SPLIT, TIMED_START};

    #[test]
    fn metres_go_on_past_the_wrap_of_the_distances() {
        // 3000 units a checkpoint, the 32-bit distance wrapping at 2^32.
        let step = 3_000_000_000u64;
        let distance = |n: u32| ((u64::from(n) * step) & 0xFFFF_FFFF) as u32;
        let along = metres_along(4, 1, distance, 1.0);
        assert_eq!(along.len(), 5);
        assert_eq!(along[1], 0.0);
        assert_eq!(along[0], -(step as f64));
        assert_eq!(along[4], 3.0 * step as f64);
        assert!(along.windows(2).all(|w| w[0] < w[1]));
    }

    fn place(stage: u32, role: u8) -> TimedPlace {
        TimedPlace {
            stage,
            role,
            checkpoint: 0,
        }
    }

    fn record(time: u32, cps: &[u32], nation: u32) -> StageRecord {
        let mut checkpoints = [0; CHECKPOINTS];
        checkpoints[..cps.len()].copy_from_slice(cps);
        StageRecord {
            time,
            checkpoints,
            nation,
        }
    }

    fn two_stages() -> (Vec<TimedPlace>, Vec<f64>, Vec<StageRecords>) {
        let places = vec![
            place(41, TIMED_START),
            place(41, TIMED_SPLIT),
            place(41, TIMED_FINISH),
            place(42, TIMED_START),
            place(42, TIMED_FINISH),
        ];
        // Stage 41 is 1000 m long, a 500 m road follows, stage 42 is 2000 m.
        let at = vec![0.0, 400.0, 1000.0, 1500.0, 3500.0];
        let stages = vec![
            StageRecords {
                stage: 41,
                records: vec![
                    record(100_000, &[30_000, 100_000], 3),
                    record(110_000, &[40_000, 110_000], 4),
                ],
            },
            StageRecords {
                stage: 42,
                records: vec![record(200_000, &[], 5)],
            },
        ];
        (places, at, stages)
    }

    #[test]
    fn a_made_drive_takes_the_stages_times_and_the_road_at_their_average_speed() {
        let (places, at, stages) = two_stages();
        let runs = made_runs(&places, &at, &stages);
        assert_eq!(runs.len(), 2);
        // Rank 0: the stage's own split and finish, 500 m at 100 s a km = 50 s, the second
        // stage's start, its time shared over its one place after the start (the first start
        // line is not crossed).
        assert_eq!(runs[0].nation, 3);
        assert_eq!(runs[0].times, vec![30_000, 100_000, 150_000, 350_000]);
        // Rank 1: the slower first stage, the second stage's only (its slowest) drive.
        assert_eq!(runs[1].nation, 4);
        assert_eq!(runs[1].times[1], 110_000);
        assert_eq!(runs[1].times[2], 110_000 + 55_000);
    }

    #[test]
    fn the_tables_own_split_times_are_used_while_they_fit_and_the_rest_is_spread_evenly() {
        // None: spread evenly over the whole stage.
        let none = record(90, &[], 0);
        assert_eq!(split_times(&none, 3), vec![30, 60, 90]);
        // All fit: the table's, the finish the stage's time.
        let own = record(90, &[10, 40], 0);
        assert_eq!(split_times(&own, 3), vec![10, 40, 90]);
        // The table's run reaches the time before the last splits: the rest is spread evenly
        // from the last that fits.
        let long = record(90, &[20, 40, 90, 120], 0);
        assert_eq!(split_times(&long, 5), vec![20, 40, 56, 73, 90]);
        // Times that fall (a split later than the next) stop the table's there.
        let bad = record(90, &[50, 40, 90], 0);
        assert_eq!(split_times(&bad, 3), vec![50, 70, 90]);
        // A single place is the finish.
        assert_eq!(split_times(&own, 1), vec![90]);
    }

    #[test]
    fn a_stage_without_drives_gives_no_made_drive() {
        let (places, at, mut stages) = two_stages();
        stages[1].records.clear();
        assert!(made_runs(&places, &at, &stages).is_empty());
        stages.pop();
        assert!(made_runs(&places, &at, &stages).is_empty());
    }

    #[test]
    fn the_kept_times_are_the_best_ten_by_their_final_times() {
        let fast = Run {
            nation: 1,
            times: vec![5, 50],
        };
        let slow = Run {
            nation: 2,
            times: vec![4, 90],
        };
        let short = Run {
            nation: 3,
            times: vec![6],
        };
        // The one that does not reach place 1 has its rank (its final time is the best) but no
        // time there.
        let kept = kept_at([&slow, &fast, &short], 1);
        assert_eq!(kept[0], None);
        assert_eq!(
            kept[1],
            Some(Kept {
                time: 50,
                nation: 1
            })
        );
        assert_eq!(
            kept[2],
            Some(Kept {
                time: 90,
                nation: 2
            })
        );
        assert!(kept[3..].iter().all(Option::is_none));
    }

    #[test]
    fn eleven_runs_keep_the_ten_best() {
        let runs: Vec<Run> = (0..11)
            .map(|n| Run {
                nation: n,
                times: vec![100 - n],
            })
            .collect();
        let kept = kept_at(&runs, 0);
        assert!(kept.iter().all(Option::is_some));
        // The slowest run (nation 0, final time 100) is the one left out.
        assert!(kept.iter().all(|k| k.unwrap().nation != 0));
    }
}
