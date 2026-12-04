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
    Ok(made(&places.places, &places.at, &stages))
}
