//! The tables of the game a program may read (`Topic::Mods`, `Records` with the stages' best
//! times, `Standings`, `Ranking`): copies the game takes on its own thread before it calls a
//! program (and when a race ends), kept for the answers. A table the game does not hold now is
//! `None`, and a query for it is refused.

use rc2k_program::action::StageRef;
use rc2k_program::query::{
    ArcadeLevelRecord, BindingRecord, GameOptionRecord, ModRecord, RankingRow, RecordRow,
    SlotRecord, StandingRow,
};
use std::sync::{Mutex, MutexGuard};

/// How many rows of a table of records a query tells.
pub const RECORD_ROWS: usize = 10;
/// The best scores' groups, and the arcade levels (the game's seven).
pub const SCORE_GROUPS: usize = 5;
pub const LEVEL_GROUPS: usize = 7;

/// Which table of records.
pub const TABLE_SCORES: i64 = rc2k_program::query::RECORDS_BEST_SCORES;
pub const TABLE_LEVELS: i64 = rc2k_program::query::RECORDS_ARCADE_LEVELS;
/// A stage's two lists of best times: the times of the stage driven in a rally, the time trial's.
pub const STAGE_TIME_LISTS: usize = 2;

/// The best times of a stage the stage choice offers, driven the way `stage` names: each list's
/// rows (`None`: the game has not read that list), in `STAGE_TIMES_NORMAL`,
/// `STAGE_TIMES_TIME_TRIAL` order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageTimes {
    pub stage: StageRef,
    pub lists: [Option<Vec<RecordRow>>; STAGE_TIME_LISTS],
}

/// Why a stage's best times cannot be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageTimesMiss {
    /// No rally of stages in force lists the stage.
    NoStage,
    /// The game has not read the list.
    NotRead,
}

/// What the game holds now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    pub mods: Vec<ModRecord>,
    /// The best scores' groups, then the levels' (`None`: the table is not held).
    pub scores: Vec<Option<Vec<RecordRow>>>,
    pub levels: Vec<Option<Vec<RecordRow>>>,
    /// Every stage the stage choice offers, each way round.
    pub stage_times: Vec<StageTimes>,
    pub standings: Option<Vec<StandingRow>>,
    pub ranking: Option<Vec<RankingRow>>,
    /// The arcade's levels, in the level choice's order.
    pub arcade_levels: Vec<ArcadeLevelRecord>,
    /// The game's options and their values now.
    pub options: Vec<GameOptionRecord>,
    /// The first player's driving keys.
    pub bindings: Vec<BindingRecord>,
    /// The saved games' list and the replays' (`None`: the list is not held).
    pub savegames: Option<Vec<SlotRecord>>,
    pub replays: Option<Vec<SlotRecord>>,
}

static TABLES: Mutex<Tables> = Mutex::new(Tables {
    mods: Vec::new(),
    scores: Vec::new(),
    levels: Vec::new(),
    stage_times: Vec::new(),
    standings: None,
    ranking: None,
    arcade_levels: Vec::new(),
    options: Vec::new(),
    bindings: Vec::new(),
    savegames: None,
    replays: None,
});

fn tables() -> MutexGuard<'static, Tables> {
    TABLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Replaces what the answers are made from.
pub fn set(all: Tables) {
    *tables() = all;
}

/// The mods installed.
pub fn mods() -> Vec<ModRecord> {
    tables().mods.clone()
}

/// Rows of a table of records: `None` for a table or group the game does not hold.
pub fn records(table: i64, group: i64) -> Option<Vec<RecordRow>> {
    let group = usize::try_from(group).ok()?;
    let held = tables();
    let list = match table {
        TABLE_SCORES => held.scores.get(group),
        TABLE_LEVELS => held.levels.get(group),
        _ => None,
    };
    list?.clone()
}

/// The best times of `stage` in its `list` (0 a rally's, 1 the time trial's; past them: none).
pub fn stage_times(stage: StageRef, list: usize) -> Result<Vec<RecordRow>, StageTimesMiss> {
    tables().stage_times_of(stage, list)
}

impl Tables {
    /// The best times of `stage` in its `list`, of these tables (`stage_times`).
    fn stage_times_of(
        &self,
        stage: StageRef,
        list: usize,
    ) -> Result<Vec<RecordRow>, StageTimesMiss> {
        let times = self
            .stage_times
            .iter()
            .find(|t| t.stage == stage)
            .ok_or(StageTimesMiss::NoStage)?;
        times
            .lists
            .get(list)
            .cloned()
            .flatten()
            .ok_or(StageTimesMiss::NotRead)
    }
}

/// The standings' rows of `class` (every class: `None`).
pub fn standings(class: Option<u32>) -> Option<Vec<StandingRow>> {
    let rows = tables().standings.clone()?;
    Some(
        rows.into_iter()
            .filter(|r| class.is_none_or(|c| r.class == c))
            .collect(),
    )
}

/// The ranked times of `class` (every class: `None`).
pub fn ranking(class: Option<u32>) -> Option<Vec<RankingRow>> {
    let rows = tables().ranking.clone()?;
    Some(
        rows.into_iter()
            .filter(|r| class.is_none_or(|c| r.class == c))
            .collect(),
    )
}

/// The arcade's levels.
pub fn arcade_levels() -> Vec<ArcadeLevelRecord> {
    tables().arcade_levels.clone()
}

/// The game's options with their values.
pub fn options() -> Vec<GameOptionRecord> {
    tables().options.clone()
}

/// The first player's keys.
pub fn bindings() -> Vec<BindingRecord> {
    tables().bindings.clone()
}

/// Which list of slots.
pub const SLOTS_SAVEGAMES: i64 = 0;
pub const SLOTS_REPLAYS: i64 = 1;

/// The slots of a list (`None`: not a list, or one the game does not hold).
pub fn slots(kind: i64) -> Option<Vec<SlotRecord>> {
    let held = tables();
    match kind {
        SLOTS_SAVEGAMES => held.savegames.clone(),
        SLOTS_REPLAYS => held.replays.clone(),
        _ => None,
    }
}

/// The text of a name the game keeps in the Latin-1 of its fonts.
pub fn name_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ranking's rows carry the game's own "no time" for a driver with no result.
    #[test]
    fn the_programs_no_time_is_the_games() {
        assert_eq!(rc2k_program::query::NO_TIME, crate::menu::event::NO_TIME);
    }

    /// A stage's times are found by its number and way; a stage not held, or a list not read or
    /// past the two, is told apart.
    #[test]
    fn a_stages_times_are_found_by_its_number_and_way() {
        let row = RecordRow {
            name: "A".into(),
            figure: 12_345,
            nation: 3,
            car: "game:2".into(),
            own: false,
        };
        let held = Tables {
            stage_times: vec![StageTimes {
                stage: StageRef::new(41, true),
                lists: [Some(vec![row.clone()]), None],
            }],
            ..Tables::default()
        };
        let times =
            |place, backwards, list| held.stage_times_of(StageRef::new(place, backwards), list);
        assert_eq!(times(41, true, 0), Ok(vec![row]));
        assert_eq!(times(41, true, 1), Err(StageTimesMiss::NotRead));
        assert_eq!(times(41, true, 2), Err(StageTimesMiss::NotRead));
        assert_eq!(times(41, false, 0), Err(StageTimesMiss::NoStage));
    }

    #[test]
    fn a_name_is_its_latin_1_letters() {
        assert_eq!(name_text(&[0x4D, 0xE4, 0x6B]), "M\u{e4}k");
    }
}
