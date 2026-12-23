//! The drives made for the time trial of a course made of several stages
//! (`rc2k_core::race::route_reference`), from the time trial table's own ten best drives of each
//! of its stages.

use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use rc2k_core::race::route_reference::{Run, StageRecord, StageRecords, made_runs as made};

/// The made drives of the course being raced: empty when a stage of it has no drives or the race
/// has no places.
pub fn made_runs(o: Owners<'static>) -> Result<Vec<Run>, Refused> {
    let Some(places) = crate::race::course_splits::places() else {
        return Ok(Vec::new());
    };
    let tables = &o.saves.best_tables;
    let table = if crate::race::program_course::reversed() {
        &tables.stage_times_alt
    } else {
        &tables.time_trial_times
    };
    let stage_tables = o.system.records().stage_tables();
    let mut stages: Vec<StageRecords> = Vec::new();
    for place in places.places.iter() {
        if stages.iter().any(|s| s.stage == place.stage) {
            continue;
        }
        // The stage's table is its level's, its record the stage's place in the rally.
        let (first, level) = rc2k_core::race::stage::rally_of(place.stage)
            .ok_or(BadInput("a course's stage that is in no rally"))?;
        let slot = stage_tables
            .level_table(level)?
            .row(&stage_tables, place.stage - first + 1)?
            .record(&stage_tables)?
            .event_slot() as usize;
        let times = table
            .with(|t| t.at(slot).copied())?
            .ok_or(BadInput("a course's stage past its best times table"))?;
        let records = times
            .iter()
            .map(|time| StageRecord {
                time: time.head.key,
                checkpoints: time.checkpoints,
                nation: time.head.nation,
            })
            .collect();
        stages.push(StageRecords {
            stage: place.stage,
            records,
        });
    }
    let mut runs = made(&places.places, &places.at, &stages);
    // The drives kept with the rally's records take their ranks among the made ones by their
    // final times: where records exist the comparison is with them.
    runs.extend(saved_runs(o, table));
    Ok(runs)
}

/// The drives the chosen rally's records keep, from the table of times `table` (the nationality
/// is the entry's).
fn saved_runs(
    o: Owners<'static>,
    table: &crate::memory::owned::Owned<rc2k_core::saves::entries::StageTimes>,
) -> Vec<Run> {
    let Some((id, stage)) = crate::race::program_course::rally_id() else {
        return Vec::new();
    };
    let stage_tables = o.system.records().stage_tables();
    let Some((k, rally)) = stage_tables
        .mod_rallies()
        .iter()
        .enumerate()
        .find(|(_, t)| t.rally.id.to_string() == id)
    else {
        return Vec::new();
    };
    let set = usize::from(crate::race::program_course::reversed()) + 2;
    let list = table
        .with(|t| t.at(rally.first_slot as usize + stage).copied())
        .ok()
        .flatten()
        .unwrap_or_default();
    crate::saves::mod_records::drives_of(k)
        .into_iter()
        .filter(|d| d.set == set && d.stage == stage)
        .map(|d| Run {
            nation: list
                .iter()
                .find(|e| e.head.key == d.time)
                .map_or(u32::MAX, |e| e.head.nation),
            times: d.times,
        })
        .collect()
}
