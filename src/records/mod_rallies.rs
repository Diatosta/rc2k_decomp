//! The rallies the mods in force add, as stage tables: each is a table of the stage choice
//! (a header and six stages, as the game's twelve) whose records are copies of the original
//! stages' records, so a stage has its own name, description, map and pictures. What differs is
//! the record's best-times slot, which is the rally's own (past the game's 36), so the rally's
//! best times and record holders are its own and the game's are not touched, and the way each
//! stage is driven.
//!
//! They are in none of the game's files: the best times and holders are kept in
//! `var\mods\records.toml` (`crate::saves::mod_records`).

use crate::mods::{ModRally, ModStage};
use crate::records::stages_store::{EventRecords, Record, RecordRef, RecordTable, StageTables};
use rc2k_core::menu::arcade::{ModLevel, mod_levels};
use rc2k_core::mods::rally::{Direction, STAGES};

/// The best-times slot of the first stage of the first rally of the mods: the game's stages
/// have 0 .. 35.
pub const FIRST_SLOT: u32 = 36;

/// The tables of the rallies in force, one generation for each set of mods put in force. A table
/// is lent out by reference (`StageTables::mod_rallies`), so a generation that a change of the
/// mods replaces is kept to the end of the program: the menus change the set between screens, a
/// few small tables each time, and nothing that was lent out can dangle. Each table is kept by
/// itself, so a change to one rally's table makes that table anew and a list of the places, not
/// every rally's table again.
pub struct Generations {
    current: std::sync::Mutex<Option<&'static [&'static ModRallyTable]>>,
    /// The table of the rally made for a program's race from its list of stages, while that
    /// race lasts (`StageTables::install_made_rally`): its place is the one after the tables of
    /// `current`. Lent out by reference as they are, so a table that is replaced or taken away is
    /// kept to the end of the program too.
    made: std::sync::Mutex<Option<&'static ModRallyTable>>,
}

impl Generations {
    pub const fn new() -> Self {
        Self {
            current: std::sync::Mutex::new(None),
            made: std::sync::Mutex::new(None),
        }
    }

    /// The table of the made rally, while there is one.
    fn made(&self) -> Option<&'static ModRallyTable> {
        *self
            .made
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The made rally's table is `table` from now on (none: there is no made rally).
    fn set_made(&self, table: Option<ModRallyTable>) {
        *self
            .made
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            table.map(|table| &*Box::leak(Box::new(table)));
    }

    /// The tables of the generation in force: made by `make` when there is none.
    fn get(&self, make: impl FnOnce() -> Vec<ModRallyTable>) -> &[&'static ModRallyTable] {
        let mut current = self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        current.get_or_insert_with(|| {
            let tables: Vec<&'static ModRallyTable> = make()
                .into_iter()
                .map(|table| &*Box::leak(Box::new(table)))
                .collect();
            Box::leak(tables.into_boxed_slice())
        })
    }

    /// The generation in force with rally `k`'s table changed by `change`: a new generation (the
    /// old one stays, lent out as it was), or a new table of the made rally when `k` is its
    /// place. Nothing is made when there is no generation.
    fn changed(&self, k: usize, change: impl FnOnce(&mut ModRallyTable)) {
        let mut current = self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(tables) = *current {
            if k == tables.len() {
                drop(current);
                if let Some(made) = self.made() {
                    let mut next = made.clone();
                    change(&mut next);
                    next.reversed = next.reversed_rows();
                    next.drive_levels = next.drive_level_rows();
                    self.set_made(Some(next));
                }
                return;
            }
            let mut next = tables.to_vec();
            if let Some(place) = next.get_mut(k) {
                let mut table = (*place).clone();
                change(&mut table);
                table.reversed = table.reversed_rows();
                table.drive_levels = table.drive_level_rows();
                *place = Box::leak(Box::new(table));
                *current = Some(Box::leak(next.into_boxed_slice()));
            }
        }
    }

    /// The tables in force set to `tables`.
    #[cfg(test)]
    fn install_for_test(&self, tables: Vec<ModRallyTable>) {
        *self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Box::leak(
            tables
                .into_iter()
                .map(|table| &*Box::leak(Box::new(table)))
                .collect::<Vec<&'static ModRallyTable>>()
                .into_boxed_slice(),
        ));
    }

    /// The next `get` makes the tables again from the mods then in force.
    fn forget(&self) {
        *self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

/// A mod's rally as a table of the stage choice.
#[derive(Clone)]
pub struct ModRallyTable {
    pub rally: ModRally,
    /// The text id of the rally's name.
    pub name_id: u32,
    /// The text id of each stage's name, for the stages of a rally of drives that have one.
    pub drive_name_ids: [Option<u32>; STAGES],
    /// The text id of each stage's name, for the stages a mod adds: the name its `stage.toml`
    /// gives, in place of its base stage's.
    pub stage_name_ids: [Option<u32>; STAGES],
    /// How many stages the menus show of it (`Rally::menu_stages`): its six, or the one drive of
    /// a rally whose course a program builds. The stage choice, the arcade level and the records
    /// are of this many.
    pub stage_count: usize,
    /// The slot of the rally's first stage in the best times tables.
    pub first_slot: u32,
    /// The header record and the six stages, in the order of the rally's file (the order the
    /// simulation drives them): the records kept are of these, a stage's by its place here.
    pub events: EventRecords,
    /// The same rows in the other lists' order (`RecordTable::ModReversed`): a rally of drives'
    /// stages reversed and numbered by their new places, the rest as they are.
    pub reversed: EventRecords,
    /// The rows of a rally of the mod's own stages made with each stage the other way round: what
    /// `reversed` shows, with the record holders of `events`.
    turned: EventRecords,
    /// The table of the arcade level of each drive of a rally of drives (`RecordTable::ModDrive`): the
    /// header and the drive's own row, numbered 1; the rows of a rally without drives are the
    /// header's.
    pub drive_levels: [EventRecords; STAGES],
    /// The rows of the rally run whole (`RecordTable::ModRun`): a section of the championship's
    /// kind (a welcome, service areas between the stages, the end), `run_len` of them.
    pub run: [Record; RUN_ROWS],
    pub run_len: usize,
    /// Which stage of the rally (from 0) each row of the run is, for the rows that are stages.
    pub run_stages: [Option<usize>; RUN_ROWS],
    /// How each stage is driven.
    pub directions: [Direction; STAGES],
    /// The stage record's original best-times slot, by stage (the map and the pictures are by
    /// that slot).
    pub original_slots: [u32; STAGES],
    /// The stage of a mod each stage is driven on, where it is not the game's.
    pub mod_stages: [Option<ModStage>; STAGES],
}

/// The most rows of a rally run whole: the section ends before it that number a series' rally's
/// section (at most five), its welcome, its legs and its end. A rally with another after it has one
/// section end fewer before it, and that one's welcome after its end.
const RUN_ROWS: usize =
    (rc2k_program::limits::MAX_SERIES_RALLIES - 1) + 1 + rc2k_program::limits::MAX_SERIES_LEGS + 1;

const _: () = assert!(RUN_ROWS > rc2k_core::programs::race_setup::MOD_SECTION_SLOTS);

/// The rows of a rally of `stages` stages run whole: the section's slots with the stages' rows of
/// `rows` (the header first), the welcome and the service area of the championship's first
/// section, and its end.
fn run_rows(
    stages: &StageTables,
    rows: &[[u32; Record::WORDS]; 7],
    count: usize,
    name_id: u32,
) -> ([Record; RUN_ROWS], usize) {
    use rc2k_core::programs::race_setup::{SectionSlot, mod_section};
    let mut run = [Record::from_words(rows[0]); RUN_ROWS];
    let end = *stages
        .championship
        .last()
        .expect("the championship's records end with the end's record");
    let mut len = 0;
    for slot in mod_section(count) {
        let row = match slot {
            SectionSlot::Welcome => {
                let mut welcome = stages.championship[0];
                welcome.set_word(NAME_WORD, name_id);
                welcome
            }
            SectionSlot::Service => stages.championship[1],
            // The stage keeps its own best-times slot: a mod's play never writes the game's.
            SectionSlot::Stage(n) => Record::from_words(rows[1 + n]),
            SectionSlot::End => break,
        };
        run[len] = row;
        len += 1;
    }
    run[len] = end;
    (run, len + 1)
}

/// The record word that holds the record's name (a text id).
const NAME_WORD: usize = 14;

/// The record word that holds the stage's number in its rally (the heading's "1/6").
const NUMBER_WORD: usize = 16;

/// The record word that holds the time of day the stage starts at (hours * 100 + minutes).
const START_WORD: usize = 4;

/// The record word that holds a service area's time allowed, in seconds.
const SERVICE_TIME_WORD: usize = 5;

/// The record words that belong to a stage's two record holders (`HOLDER_WORDS`) are the
/// rally's own; the rest are the original stage's.
fn made_words(
    stages: &StageTables,
    rally: &ModRally,
    n: usize,
    slot: u32,
    direction: Direction,
) -> [u32; Record::WORDS] {
    let stage = &rally.stages[n];
    // The game's forward set is events 6 .. 11, its reverse set events 0 .. 5.
    let event = stage.track as usize / STAGES + usize::from(direction == Direction::Forward) * 6;
    let original = &stages.events[event].records[1 + stage.track as usize % STAGES];
    let mut words = original.to_words();
    words[15] = slot;
    // The time of day a stage that sets its own starts at.
    if let Some(start) = stage
        .mod_stage
        .as_ref()
        .and_then(|made| made.def.details.start)
    {
        words[START_WORD] = start;
    }
    // The class times a stage of a mod sets, or the base's fitted to the stage's length and road
    // (`rc2k_core::mods::stage_times`).
    if let Some(made) = &stage.mod_stage {
        let base_length = stages.track_length(stage.track);
        let times = rc2k_core::mods::stage_times::class_times(
            &made.def.details.times,
            original.class_times(),
            base_length,
            made.def.details.length_m,
            made.route_pace,
        );
        words[CLASS_TIMES_WORDS].copy_from_slice(&times);
    }
    for k in rc2k_core::mods::rally_records::HOLDER_WORDS {
        words[k] = 0;
    }
    words
}

/// The record's four class times, among its dwords.
const CLASS_TIMES_WORDS: std::ops::Range<usize> = 6..10;

impl ModRallyTable {
    /// Whether the other lists show the rally's stages in the reverse order (a rally of drives:
    /// each drive's place is its own, as a game's rally is the other lists' first or last).
    fn reverses(&self) -> bool {
        self.rally.rally.follows_set() && self.stage_count > 1
    }

    /// The arcade level tables of the rally's drives (`drive_levels`), from `events`.
    fn drive_level_rows(&self) -> [EventRecords; STAGES] {
        std::array::from_fn(|drive| {
            let mut rows = self.events;
            if self.rally.rally.follows_set() && drive < self.stage_count {
                rows.records[1] = self.events.records[1 + drive];
                rows.records[1].set_word(NUMBER_WORD, 1);
            }
            rows
        })
    }

    /// `events` as the other lists show them: a rally of drives' stages in the reverse order, any
    /// other rally's the other way round (`turned`, the rows made with each stage's way opposite).
    fn reversed_rows(&self) -> EventRecords {
        let mut rows = self.events;
        if !self.rally.rally.follows_set() {
            // The records' holders are the rally's whichever way it goes.
            rows = self.turned;
            for (n, row) in rows.records.iter_mut().enumerate() {
                for k in rc2k_core::mods::rally_records::HOLDER_WORDS {
                    row.set_word(k, self.events.records[n].to_words()[k]);
                }
            }
        } else if self.reverses() {
            for place in 0..self.stage_count {
                rows.records[1 + place] = self.events.records[self.stage_count - place];
                rows.records[1 + place].set_word(NUMBER_WORD, place as u32 + 1);
            }
        }
        rows
    }

    /// The place (from 0) in the rally's file of the drive `place` of a list's table is, `place`
    /// counted from 0 in the order of `table`'s list.
    pub fn drive_at(&self, table: RecordTable, place: usize) -> usize {
        match table {
            RecordTable::ModReversed(_) if self.reverses() => self.stage_count - 1 - place,
            // The run's rows are the section's: a stage's place is found by its row's.
            RecordTable::ModRun(_) => self
                .run_stages
                .get(place + 1)
                .copied()
                .flatten()
                .unwrap_or(usize::MAX),
            RecordTable::ModDrive(_, drive) => drive,
            _ => place,
        }
    }

    /// The first stage of the arcade's list: the arcade shows the rally's drives in the reverse
    /// order.
    pub fn first_in_arcade(&self) -> usize {
        self.drive_at(RecordTable::ModReversed(0), 0)
    }

    /// The stage of the rally (its place in the rally's file) row `index` of `table`, one of this
    /// rally's tables, is: none for the header, a row of the run that is no stage, or a row past
    /// the stages the menus show.
    pub fn stage_at(&self, table: RecordTable, index: usize) -> Option<usize> {
        let n = self.drive_at(table, index.checked_sub(1)?);
        (n < self.stage_count).then_some(n)
    }

    /// The rows of the run (`run`) that are stage `n`.
    fn run_rows_of(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.run_len).filter(move |&row| self.run_stages[row] == Some(n))
    }

    /// The first row of the run that is stage `n`: the one its holders in the rally run whole are
    /// read from.
    pub fn run_row_of(&self, n: usize) -> Option<usize> {
        self.run_rows_of(n).next()
    }

    /// Stage `n`'s holder words (`HOLDER_WORDS`) in the rally run whole set to `words`, in every row
    /// of the run that is the stage.
    pub fn set_run_holders(
        &mut self,
        n: usize,
        words: &[u32; rc2k_core::mods::rally_records::HOLDER_WORDS.len()],
    ) {
        for row in self.run_rows_of(n).collect::<Vec<_>>() {
            for (&w, &v) in rc2k_core::mods::rally_records::HOLDER_WORDS
                .iter()
                .zip(words)
            {
                self.run[row].set_word(w, v);
            }
        }
    }

    /// Holder `h` of stage `n` as `table` shows it is `row` and `name`: in the rows of the run
    /// for the rally run whole (which the game keeps apart, as its championship's), else in the
    /// stage's own record, which every other list of the rally shows.
    fn set_stage_holder(
        &mut self,
        table: RecordTable,
        n: usize,
        h: crate::records::stages_store::Holder,
        row: &crate::records::stages_store::HolderRow,
        name: &[u8],
    ) {
        if let RecordTable::ModRun(_) = table {
            for at in self.run_rows_of(n).collect::<Vec<_>>() {
                self.run[at].set_holder(h, row, name);
            }
        } else if let Some(record) = self.events.records.get_mut(1 + n) {
            record.set_holder(h, row, name);
        }
    }
}

impl StageTables {
    /// The rallies of the mods in force.
    pub fn mod_rallies(&self) -> &[&'static ModRallyTable] {
        self.mod_rallies.get(|| {
            crate::mods::rallies()
                .into_iter()
                .enumerate()
                .map(|(place, rally)| build(self, place, rally))
                .collect()
        })
    }

    /// The tables are made again, from the mods in force now, when next asked for: the mods in
    /// force changed (`mods::apply`).
    pub fn remake_mod_rallies(&self) {
        self.mod_rallies.forget();
    }

    /// Rally `k`'s table changed by `change` (its records' holders, when saved ones are put in).
    pub fn change_mod_rally(&self, k: usize, change: impl FnOnce(&mut ModRallyTable)) {
        self.mod_rallies();
        self.mod_rallies.changed(k, change);
    }

    /// Holder `h` of `record`, a stage of a mod's rally, is `row` and `name`, kept in the rally's
    /// table for the mods' records to keep (`saves::mod_records`): the rally run whole's in its run,
    /// any other list's in the stage's own record, so that every list of the rally shows it.
    /// Refused for a record of no mod's rally, or one that is no stage of it.
    pub fn keep_mod_holder(
        &self,
        record: RecordRef,
        h: crate::records::stages_store::Holder,
        row: &crate::records::stages_store::HolderRow,
        name: &[u8],
    ) -> Result<(), crate::errors::BadInput> {
        use crate::errors::BadInput;
        let k = record
            .table
            .mod_rally()
            .ok_or(BadInput("a game's record kept as a mod rally's"))?;
        let n = self
            .mod_table(k)
            .and_then(|table| table.stage_at(record.table, record.index))
            .ok_or(BadInput("a record holder of no stage of a mod's rally"))?;
        self.change_mod_rally(k, |table| {
            table.set_stage_holder(record.table, n, h, row, name);
        });
        Ok(())
    }

    /// The row of the rally run whole that is the stage `record` (a stage of a mod's rally) is:
    /// where the stage's holders of the rally run whole are.
    pub fn mod_run_row(&self, record: RecordRef) -> Option<RecordRef> {
        let k = record.table.mod_rally()?;
        let table = self.mod_table(k)?;
        let row = table.run_row_of(table.stage_at(record.table, record.index)?)?;
        Some(RecordRef {
            table: RecordTable::ModRun(k),
            index: row,
        })
    }

    pub fn mod_rally_count(&self) -> usize {
        self.mod_rallies().len()
    }

    /// The first arcade level (its place among `mod_levels`) of rally `k`: the one whose scores the
    /// rally's records keep.
    pub fn first_level_of_rally(&self, k: usize) -> Option<usize> {
        self.mod_levels()
            .iter()
            .position(|level| level.rally() == k)
    }

    /// The arcade levels the mods' rallies make (`rc2k_core::menu::arcade::mod_levels`): a level
    /// for a rally, or for each drive of a rally of drives.
    pub fn mod_levels(&self) -> Vec<ModLevel> {
        mod_levels(self.mod_rallies().iter().map(|table| {
            if table.rally.rally.follows_set() {
                table.stage_count
            } else {
                0
            }
        }))
    }

    /// How many stages the stage choice's rally `sub` of `group` has: the game's six, or what a
    /// mod's rally shows.
    pub fn stages_in(&self, group: u32, sub: u32) -> u32 {
        match self
            .group_event_table(group, sub)
            .map(RecordTable::mod_rally)
        {
            Ok(Some(k)) => self.mod_table(k).map_or(STAGES, |t| t.stage_count) as u32,
            _ => STAGES as u32,
        }
    }

    /// How many stages the rally `record` is a stage of has: six, or what a mod's rally shows.
    pub fn stages_of(&self, record: RecordRef) -> u32 {
        if matches!(record.table, RecordTable::ModDrive(..)) {
            return 1;
        }
        match record.table.mod_rally() {
            Some(k) => self.mod_table(k).map_or(STAGES, |t| t.stage_count) as u32,
            None => STAGES as u32,
        }
    }

    /// Whether `record` is a drive of a rally of drives: a whole race of its own (a course a
    /// program builds), not a numbered stage of a count. Its heading names it without a number.
    pub fn is_whole_drive(&self, record: RecordRef) -> bool {
        self.drive_of(record)
            .is_some_and(|(table, _)| table.rally.rally.follows_set())
    }

    /// The mod's rally and the place of its stage (from 0) when `record` is a stage whose course
    /// a program builds: the one stage of a rally of one drive (the whole course) or a stage of a
    /// rally of drives.
    pub fn drive_of(&self, record: RecordRef) -> Option<(&ModRallyTable, usize)> {
        let k = record.table.mod_rally()?;
        let table = self.mod_table(k)?;
        let n = table.drive_at(record.table, record.index.checked_sub(1)?);
        (n < table.stage_count && table.rally.rally.drive(n).is_some()).then_some((table, n))
    }

    /// The text id of the name `record` shows in place of its track's, when it has one: for a
    /// stage whose course a program builds, the rally's name for the one drive of a rally and the
    /// drive's own name for a stage of a rally of drives (none when it has none); for a stage a
    /// mod adds, the name its `stage.toml` gives.
    pub fn course_name_of(&self, record: RecordRef) -> Option<u32> {
        if let Some((table, n)) = self.drive_of(record) {
            return if table.rally.rally.follows_set() {
                table.drive_name_ids[n]
            } else {
                Some(table.name_id)
            };
        }
        // The rally made for a program's race is the table after the listed ones.
        let table = self.mod_table(record.table.mod_rally()?)?;
        let n = table.drive_at(record.table, record.index.checked_sub(1)?);
        *table.stage_name_ids.get(n)?
    }

    /// The text id of the name of the stage of `record`: `course_name_of`, else its track's.
    pub fn stage_name_of(&self, record: RecordRef) -> Result<u32, crate::errors::Refused> {
        match self.course_name_of(record) {
            Some(id) => Ok(id),
            None => Ok(crate::records::trakpak_entry::track_of(self, record)?.name(self)?),
        }
    }

    /// How many stages arcade level `level` has: six, one for a drive's level, or what the level's
    /// mod rally shows.
    pub fn stages_in_level(&self, level: u32) -> u32 {
        match self.level_table(level) {
            Ok(RecordTable::ModDrive(..)) => 1,
            Ok(table) => match table.mod_rally() {
                Some(k) => self.mod_table(k).map_or(STAGES, |t| t.stage_count) as u32,
                None => STAGES as u32,
            },
            Err(_) => STAGES as u32,
        }
    }

    /// Whether arcade level `level` is a mod's whose course a program builds (a drive of a rally of
    /// drives, or the one drive of a rally with a course program).
    pub fn is_course_level(&self, level: u32) -> bool {
        match self.level_table(level) {
            Ok(RecordTable::ModDrive(..)) => true,
            Ok(table) => table.mod_rally().is_some_and(|k| {
                self.mod_table(k)
                    .is_some_and(|t| t.rally.rally.course.is_some())
            }),
            Err(_) => false,
        }
    }

    /// The best-times slot of the game's own stage whose map and pictures best-times slot
    /// `slot` shows: a mod rally's stage shows its original stage's; a slot of the game's is
    /// its own.
    pub fn map_slot(&self, slot: u32) -> u32 {
        let past = slot.wrapping_sub(FIRST_SLOT) as usize;
        self.mod_table(past / STAGES)
            .map_or(slot, |t| t.original_slots[past % STAGES])
    }

    /// The way the race of `record` is driven (0 forward, 1 reverse): the stage group's for the
    /// game's rallies and the drives of a rally of drives; for a mod's other rallies the way the
    /// rally's file says in the first stage set and the opposite in the second (and so in the
    /// arcade), as the game drives its own stages the other way round there.
    pub fn direction_of(&self, record: RecordRef, group: u32) -> u32 {
        record
            .table
            .mod_rally()
            .and_then(|k| {
                let table = self.mod_table(k)?;
                (!table.rally.rally.follows_set())
                    .then(|| {
                        table
                            .directions
                            .get(table.drive_at(record.table, record.index.checked_sub(1)?))
                    })
                    .flatten()
            })
            .map_or(group, |d| {
                rc2k_core::mods::rally::direction_in_group(*d, group)
            })
    }

    /// The stage of a mod that the race of `record` is driven on, when it is a stage of a rally of
    /// a mod and that stage is one a mod adds.
    pub fn mod_stage_of(&self, record: RecordRef) -> Option<ModStage> {
        let table = self.mod_table(record.table.mod_rally()?)?;
        let n = table.drive_at(record.table, record.index.checked_sub(1)?);
        table.mod_stages.get(n)?.clone()
    }

    /// The look and the rain or snow the stage of `record` is given, when it is a stage of a mod's
    /// rally whose file gives it any.
    pub fn mod_conditions_of(
        &self,
        record: RecordRef,
    ) -> Option<crate::mods::stage_redirect::RallyConditions> {
        let table = self.mod_table(record.table.mod_rally()?)?;
        let n = table.drive_at(record.table, record.index.checked_sub(1)?);
        let stage = table
            .rally
            .rally
            .stages
            .get(n)
            .filter(|_| n < table.stage_count)?;
        stage
            .conditions
            .is_given()
            .then(|| crate::mods::stage_redirect::RallyConditions {
                conditions: stage.conditions.clone(),
                mod_id: table.rally.id.mod_id.to_string(),
            })
    }

    /// What the stage page says of the look and the rain or snow the stage of `record` is run in,
    /// when a program's race or the stage's mod's rally gives it any (`given_look::page_words`).
    pub fn conditions_words(
        &self,
        record: RecordRef,
    ) -> Result<Option<rc2k_core::race::look_words::LookWords>, crate::errors::Refused> {
        use crate::race::given_look::{PageStage, page_words};
        let program = crate::programs::race_setup::asked_conditions();
        let rally = record.table.mod_rally().and_then(|k| {
            let table = self.mod_table(k)?;
            let n = table.drive_at(record.table, record.index.checked_sub(1)?);
            Some((table, n))
        });
        let stage = match rally {
            Some((table, n)) => PageStage::Rally {
                rally: &table.rally,
                n,
                given: self.mod_conditions_of(record),
            },
            None => {
                let track = record.record(self)?.track();
                match rc2k_core::mods::rally::COURSES.get(track as usize) {
                    Some(&course) => PageStage::Game { course },
                    None => return Ok(None),
                }
            }
        };
        Ok(page_words(&stage, program))
    }

    /// The stage the race of `record` is driven on is selected (`mods::stage_redirect`): the stage
    /// of a mod it is, if it is one, and the look and the rain or snow its rally gives it.
    pub fn select_race_stage(&self, record: RecordRef) {
        crate::mods::stage_redirect::select_in_rally(
            self.mod_stage_of(record).as_ref(),
            self.mod_conditions_of(record),
        );
    }

    /// The course the race of `record` asks a program for, when it is a stage of a rally of a mod
    /// whose course a program builds (`group` is the stage group it is driven in, which decides
    /// the way of a rally of drives). The course of a rally made for a program's race is known by
    /// that rally's name (its program's mod's) and has no hand work: no file names a document
    /// for it.
    ///
    /// Refused: the rules of the course read settings the mod no longer has.
    pub fn mod_course_of(
        &self,
        record: RecordRef,
        group: u32,
    ) -> Result<Option<crate::race::program_course::Chosen>, crate::errors::Recover> {
        let Some((mod_rally, n)) = self.drive_of(record) else {
            return Ok(None);
        };
        let rally = &mod_rally.rally.rally;
        let Some(drive) = rally.drive(n) else {
            return Ok(None);
        };
        // The stage set turns every stage of the course from the way its file lists it.
        let backwards_all = group & 1 == 1;
        let stages = mod_rally.rally.stage_inputs(n, backwards_all);
        let made = record.table.mod_rally() == self.made_rally();
        let document = (!made)
            .then(|| rally.document_base(&mod_rally.rally.id.mod_id, n))
            .flatten()
            .map(|base| {
                rc2k_core::mods::drive_documents::target(
                    &base,
                    stages.first().is_some_and(|s| s.backwards),
                )
            });
        // The rules read the settings of the mod the rally is in.
        let values = crate::mods::resolved_settings(mod_rally.rally.id.mod_id.as_str())
            .ok_or_else(|| {
                crate::program_log::log(&format!(
                    "records::mod_course_of: {}: its mod's settings are not there",
                    rally.id
                ));
                crate::errors::Recover("The rally's mod is no longer in force (see rc2k.log).")
            })?;
        let rules = drive
            .course
            .rules
            .resolve(|id| rc2k_core::mods::setting_values::value_of(&values, id))
            .map_err(|why| {
                crate::program_log::log(&format!("records::mod_course_of: {}: {why}", rally.id));
                crate::errors::Recover(
                    "The rally's rules read a setting its mod no longer has (see rc2k.log).",
                )
            })?;
        // An argument bound to a setting is the setting's value now, as a bound rule is.
        let args = drive
            .course
            .resolve_args(|id| rc2k_core::mods::setting_values::value_of(&values, id))
            .map_err(|why| {
                crate::program_log::log(&format!("records::mod_course_of: {}: {why}", rally.id));
                crate::errors::Recover(
                    "The rally's arguments read a setting its mod no longer has (see rc2k.log).",
                )
            })?;
        Ok(Some(crate::race::program_course::Chosen {
            rally: if made {
                rally.name.clone()
            } else {
                mod_rally.rally.id.to_string()
            },
            drive: n,
            mod_id: drive.course.mod_id.as_str().to_owned(),
            args,
            stages,
            document,
            expect: None,
            may_differ: false,
            rules,
        }))
    }

    /// Table `k` of the mods' rallies; the tables only ask for those they have.
    pub fn mod_rally(&self, k: usize) -> &ModRallyTable {
        self.mod_table(k)
            .expect("a mod rally's table is asked for by a place the tables gave")
    }

    /// Table `k` of the mods' rallies, if there is one: a rally of the mods in force, or, at the
    /// place after theirs, the rally made for a program's race while that race lasts. The menus
    /// list the first kind only (`mod_rallies`, `mod_rally_count`); a record of either is found
    /// here.
    pub fn mod_table(&self, k: usize) -> Option<&ModRallyTable> {
        let listed = self.mod_rallies();
        match listed.get(k) {
            Some(table) => Some(table),
            None if k == listed.len() => self.mod_rallies.made(),
            None => None,
        }
    }

    /// The place of the made rally's table among the mods' rallies' tables, while there is one.
    pub fn made_rally(&self) -> Option<usize> {
        self.mod_rallies.made().map(|_| self.mod_rallies().len())
    }

    /// A rally made for a program's race gets its table, at the place after the tables of the
    /// mods in force (which is answered): the stage choice can be answered with it and the
    /// championship's flow can run it whole, but no menu lists it. Its name is the text
    /// `MADE_RALLY_NAME`, its best-times slots the ones after the mods' rallies' (the caller
    /// makes their room, `saves::mod_records::set_up_made`). It replaces the one before it.
    pub fn install_made_rally(&self, rally: ModRally) -> usize {
        let place = self.mod_rallies().len();
        let table = build_named(self, place, MADE_RALLY_NAME, rally);
        self.mod_rallies.set_made(Some(table));
        place
    }

    /// The made rally's run whole becomes section `section` of a series (`programs::series`): as
    /// many section ends before it as there are sections before (the flow finds a section by them),
    /// its welcome named `name_id`, its `slots` (services with their time allowed, stages), then the
    /// section's end and the welcome of the section after it, or the championship's end for the
    /// series' last rally. The welcome after the end is what the flow finds past a rally the player
    /// retired from, which stands at the section's end: the event goes on with the next section.
    /// Refused with no made rally, or with a slot naming a stage it has not.
    pub fn set_series_run(
        &self,
        section: usize,
        slots: &[rc2k_core::programs::race_setup::SeriesSlot],
        last: bool,
    ) -> Result<(), crate::errors::BadInput> {
        use crate::errors::BadInput;
        use rc2k_core::programs::race_setup::SeriesSlot;
        let made = self
            .mod_rallies
            .made()
            .ok_or(BadInput("a series' rally with no made rally"))?;
        let ends = if last { 1 } else { 2 };
        if section + slots.len() + ends > RUN_ROWS {
            return Err(BadInput("a series' rally longer than a run holds"));
        }
        let mut table = made.clone();
        let section_end = Record::from_words({
            let mut words = [0; Record::WORDS];
            words[0] = rc2k_core::menu::championship::SECTION_END;
            words
        });
        let the_end = *self
            .championship
            .last()
            .expect("the championship's records end with the end's record");
        let mut run = [section_end; RUN_ROWS];
        let mut run_stages = [None; RUN_ROWS];
        // The first stage keeps its own time of day; the others follow it.
        let first = slots
            .iter()
            .find_map(|s| match *s {
                SeriesSlot::Stage(n) => made.events.records.get(1 + n).map(Record::hhmm),
                _ => None,
            })
            .unwrap_or(0);
        let times = rc2k_core::programs::race_setup::series_times(slots, first);
        let mut len = section;
        for (slot, time) in slots.iter().zip(times) {
            let mut row = match *slot {
                SeriesSlot::Welcome => {
                    let mut welcome = self.championship[0];
                    welcome.set_word(NAME_WORD, made.name_id);
                    welcome
                }
                SeriesSlot::Service { seconds } => {
                    let mut service = self.championship[1];
                    service.set_word(SERVICE_TIME_WORD, seconds);
                    service
                }
                SeriesSlot::Stage(n) => {
                    run_stages[len] = Some(n);
                    *made
                        .events
                        .records
                        .get(1 + n)
                        .filter(|_| n < made.stage_count)
                        .ok_or(BadInput("a series' slot past its rally's stages"))?
                }
            };
            if let Some(time) = time {
                row.set_word(START_WORD, time);
            }
            run[len] = row;
            len += 1;
        }
        if last {
            run[len] = the_end;
        } else {
            run[len] = section_end;
            run[len + 1] = self.championship[0];
        }
        table.run = run;
        table.run_len = len + ends;
        table.run_stages = run_stages;
        self.mod_rallies.set_made(Some(table));
        Ok(())
    }

    /// The made rally's table is taken away: its race is over.
    pub fn remove_made_rally(&self) {
        self.mod_rallies.set_made(None);
    }
}

/// The text id of the name of the rally made for a program's race (`crate::mods::text`).
pub const MADE_RALLY_NAME: u32 = rc2k_core::strings::own::MOD_MADE_RALLY_NAME;

/// The rally of a mod the event being played is, when it is one: the stage choice's group and
/// rally of the event.
pub fn rally_of_event(
    menus: &crate::menu::owner::Menus,
    stages: &StageTables,
) -> Option<rc2k_core::mods::id::ContentId> {
    let (group, sub) = {
        let event = menus.screens.event.read();
        (event.stage.group, event.stage.sub)
    };
    let k = stages.group_event_table(group, sub).ok()?.mod_rally()?;
    // A rally made for a program's race is in no mod's files: it has no id to keep.
    Some(stages.mod_rallies().get(k)?.rally.id.clone())
}

fn build(stages: &StageTables, place: usize, rally: ModRally) -> ModRallyTable {
    build_named(stages, place, crate::mods::rally_name_id(place), rally)
}

/// The table of `rally` at `place` among the mods' rallies' tables, its name the text `name_id`.
fn build_named(stages: &StageTables, place: usize, name_id: u32, rally: ModRally) -> ModRallyTable {
    let first_slot = FIRST_SLOT + (place * STAGES) as u32;
    let mut rows = [[0; Record::WORDS]; 7];
    // The header is the forward set's of the first stage's rally, with this rally's name.
    let header = &stages.events[6 + rally.stages[0].track as usize / STAGES].records[0];
    rows[0] = header.to_words();
    rows[0][NAME_WORD] = name_id;
    let mut original_slots = [0; STAGES];
    let stage_name_ids: [Option<u32>; STAGES] = std::array::from_fn(|n| {
        rally.stages[n].mod_stage.as_ref()?;
        rc2k_core::strings::own::mod_stage_name_id(place, n)
    });
    let stage_count = rally.rally.menu_stages();
    // The same rows with each stage the other way round: what the second stage set and the arcade
    // show of a rally whose stages go the way the rally's file says in the first.
    let mut turned = rows;
    for n in 0..STAGES {
        original_slots[n] = rally.stages[n].track;
        // A rally of one drive is shown as its first stage's row, the rest are not rows.
        if n < stage_count {
            let way = rally.stages[n].direction;
            rows[1 + n] = made_words(stages, &rally, n, first_slot + n as u32, way);
            turned[1 + n] = made_words(stages, &rally, n, first_slot + n as u32, way.opposite());
            // A stage a mod adds is named by its own `stage.toml`, not by its base stage.
            if let Some(id) = stage_name_ids[n] {
                rows[1 + n][NAME_WORD] = id;
                turned[1 + n][NAME_WORD] = id;
            }
            // A stage is numbered by its place in the mod's rally (the heading's "2/3"), not by
            // its original stage's place in the game's rally.
            rows[1 + n][NUMBER_WORD] = n as u32 + 1;
            turned[1 + n][NUMBER_WORD] = n as u32 + 1;
        }
    }
    let (run, run_len) = run_rows(stages, &rows, stage_count, name_id);
    let mut table = ModRallyTable {
        run,
        run_len,
        run_stages: std::array::from_fn(|row| {
            rc2k_core::programs::race_setup::mod_stage_at(stage_count, row)
        }),
        stage_count,
        drive_name_ids: std::array::from_fn(|n| {
            rally.rally.drives.get(n)?.name.as_ref()?;
            crate::mods::drive_name_id(place, n)
        }),
        directions: std::array::from_fn(|n| rally.stages[n].direction),
        mod_stages: std::array::from_fn(|n| rally.stages[n].mod_stage.clone()),
        stage_name_ids,
        rally,
        name_id,
        first_slot,
        events: EventRecords::new(rows.map(Record::from_words)),
        reversed: EventRecords::new(rows.map(Record::from_words)),
        turned: EventRecords::new(turned.map(Record::from_words)),
        original_slots,
        drive_levels: [EventRecords::new(rows.map(Record::from_words)); STAGES],
    };
    table.reversed = table.reversed_rows();
    table.drive_levels = table.drive_level_rows();
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::mods::rally::COURSES;

    /// A rally of the first six courses forward.
    fn table(directions: [Direction; STAGES]) -> ModRallyTable {
        use rc2k_core::mods::id::ModId;
        use rc2k_core::mods::rally::{Rally, Stage};
        let rally = Rally {
            id: "t".into(),
            name: "T".into(),
            stages: (0..STAGES)
                .map(|n| {
                    Stage::new(
                        rc2k_core::mods::rally::Place::Game {
                            course: COURSES[n],
                            track: n as u32,
                        },
                        directions[n],
                    )
                })
                .collect(),
            course: None,
            description: None,
            drives: Vec::new(),
            arcade: Default::default(),
        };
        let mod_id = ModId::new("m").unwrap();
        build(
            &StageTables::new(),
            2,
            ModRally {
                id: rally.content_id(&mod_id),
                keys: rc2k_core::mods::record_keys::RecordKeys::none(),
                stages: std::array::from_fn(|n| crate::mods::RallyStage {
                    track: n as u32,
                    direction: directions[n],
                    mod_stage: None,
                }),
                course_stages: Vec::new(),
                rally,
            },
        )
    }

    /// A rally made of a list: the game's first stage there and back, then its eighth.
    fn made_rally() -> ModRally {
        use rc2k_core::mods::id::ModId;
        use rc2k_core::programs::race_setup::{MadeRally, made_rally};
        use rc2k_program::action::StageRef;
        let list = MadeRally {
            stages: vec![
                StageRef::new(COURSES[0], false),
                StageRef::new(COURSES[0], true),
                StageRef::new(COURSES[7], false),
            ],
            table: 1,
            course: None,
        };
        let rally = made_rally("Probe", &ModId::new("probe").unwrap(), &list, &[]).unwrap();
        let driven = [
            (0, Direction::Forward),
            (0, Direction::Reverse),
            (7, Direction::Forward),
        ];
        ModRally {
            id: rally.content_id(&ModId::new("m").unwrap()),
            keys: rc2k_core::mods::record_keys::RecordKeys::none(),
            stages: std::array::from_fn(|n| {
                let (track, direction) = driven[n.min(2)];
                crate::mods::RallyStage {
                    track,
                    direction,
                    mod_stage: None,
                }
            }),
            course_stages: Vec::new(),
            rally,
        }
    }

    #[test]
    fn a_made_rally_has_the_table_after_the_mods_own_which_no_list_counts() {
        let stages = StageTables::new();
        stages
            .mod_rallies
            .install_for_test(vec![table([Direction::Forward; STAGES])]);
        assert_eq!(stages.made_rally(), None);
        assert!(stages.mod_table(1).is_none());
        assert_eq!(stages.install_made_rally(made_rally()), 1);
        // The menus' lists are of the mods' rallies; the made one is found by its place alone.
        assert_eq!(
            (stages.mod_rally_count(), stages.mod_rallies().len()),
            (1, 1)
        );
        assert_eq!(stages.made_rally(), Some(1));
        let made = stages.mod_table(1).unwrap();
        assert_eq!(made.stage_count, 3);
        assert_eq!(made.name_id, MADE_RALLY_NAME);
        // The stage choice is answered with it past the mods' rally, in both sets.
        assert_eq!(stages.group_event_table(0, 7), Ok(RecordTable::Mod(1)));
        assert_eq!(stages.stages_in(0, 7), 3);
        assert_eq!(RecordTable::Mod(1).rows(&stages).len(), 4);
        // Run whole: the welcome, a service, two stages, a service, the third stage, the end;
        // each stage the way the list says, numbered by its place.
        let rows = RecordTable::ModRun(1).rows(&stages);
        let tags: Vec<u32> = rows.iter().map(Record::tag).collect();
        assert_eq!(tags, [5, 1, 0, 0, 1, 0, 3]);
        let run = |index| RecordRef {
            table: RecordTable::ModRun(1),
            index,
        };
        assert_eq!(
            [2, 3, 5].map(|at| stages.direction_of(run(at), 0)),
            [0, 1, 0]
        );
        assert_eq!([2, 3, 5].map(|at| rows[at].number()), [1, 2, 3]);
        // Its best-times slots are the ones after the mods' rally's, and its maps the stages' own.
        let slots = [2, 3, 5].map(|at| rows[at].event_slot());
        assert_eq!(slots, [0, 1, 2].map(|n| FIRST_SLOT + 6 + n));
        assert_eq!(slots.map(|slot| stages.map_slot(slot)), [0, 0, 7]);
        // A change of its records is its own (the mods' rally keeps its table).
        let before = stages.mod_rally(0).events.records[1].to_words();
        stages.change_mod_rally(1, |rally| rally.events.records[1].set_word(0, 77));
        assert_eq!(stages.mod_rally(1).events.records[1].to_words()[0], 77);
        assert_eq!(stages.mod_rally(0).events.records[1].to_words(), before);
        // Taken away, the place is nobody's again.
        stages.remove_made_rally();
        assert_eq!(stages.made_rally(), None);
        assert!(stages.mod_table(1).is_none());
        assert_ne!(
            stages.group_event_table(0, 7).ok(),
            Some(RecordTable::Mod(1))
        );
    }

    #[test]
    fn a_rally_run_whole_has_a_section_of_its_stages_and_none_of_the_games_best_times_slots() {
        let table = table([Direction::Forward; STAGES]);
        let rows = &table.run[..table.run_len];
        // Welcome, service, stages, the end.
        let tags: Vec<u32> = rows.iter().map(Record::tag).collect();
        assert_eq!(tags, [5, 1, 0, 0, 1, 0, 0, 1, 0, 0, 3]);
        // Each stage keeps its times in its own slot, past the game's 36.
        let slots: Vec<u32> = rows
            .iter()
            .filter(|r| r.tag() == 0)
            .map(Record::event_slot)
            .collect();
        assert_eq!(
            slots,
            (0..6).map(|n| table.first_slot + n).collect::<Vec<_>>()
        );
        assert!(slots.iter().all(|&slot| slot >= FIRST_SLOT));
        // And the game's own championship rows are not changed by making it.
        let stages = StageTables::new();
        assert_eq!(stages.championship[2].event_slot(), 0);
    }

    /// A rally of six drives, each of the six stages of one of the game's rallies.
    fn drives_table(place: usize) -> ModRallyTable {
        use rc2k_core::mods::id::ModId;
        let mut text = String::from("name = \"Drives\"\n");
        for (n, first) in [21, 31, 41, 51, 61, 71].into_iter().enumerate() {
            text.push_str(&format!(
                "[[drive]]\nname = \"Drive {n}\"\n[drive.course]\nprogram = \"m:course_builder\"\n"
            ));
            for k in 0..6 {
                text.push_str(&format!("[[drive.stage]]\ncourse = {}\n", first + k));
            }
        }
        let mod_id = ModId::new("m").unwrap();
        let rally = rc2k_core::mods::rally::Rally::parse(&mod_id, "all", &text).unwrap();
        build(
            &StageTables::new(),
            place,
            ModRally {
                id: rally.content_id(&mod_id),
                keys: rc2k_core::mods::record_keys::RecordKeys::none(),
                stages: std::array::from_fn(|n| crate::mods::RallyStage {
                    track: match rally.stages[n].place {
                        rc2k_core::mods::rally::Place::Game { track, .. } => track,
                        rc2k_core::mods::rally::Place::Mod(_) => unreachable!("the game's stages"),
                    },
                    direction: Direction::Forward,
                    mod_stage: None,
                }),
                course_stages: rally
                    .drives
                    .iter()
                    .map(|d| {
                        d.stages
                            .iter()
                            .map(|s| match s.place {
                                rc2k_core::mods::rally::Place::Game { track, .. } => {
                                    crate::mods::RallyStage {
                                        track,
                                        direction: Direction::Forward,
                                        mod_stage: None,
                                    }
                                }
                                rc2k_core::mods::rally::Place::Mod(_) => {
                                    unreachable!("the game's stages")
                                }
                            })
                            .collect()
                    })
                    .collect(),
                rally,
            },
        )
    }

    /// A rally of a series the player retired from stands at its section's end: what comes next is
    /// the next rally's welcome, as in the game's own championship, so a game saved there goes on.
    /// The longest series there can be still fits.
    #[test]
    fn a_series_rally_left_early_is_followed_by_the_next_ones_welcome() {
        use rc2k_core::menu::championship::{SECTION_END, THE_END, WELCOME};
        use rc2k_core::menu::record_kinds::next_record_kind;
        use rc2k_core::programs::race_setup::SeriesSlot;
        use rc2k_program::limits::{MAX_SERIES_LEGS, MAX_SERIES_RALLIES};
        let stages = StageTables::new();
        stages
            .mod_rallies
            .set_made(Some(table([Direction::Forward; STAGES])));
        let mut slots = vec![SeriesSlot::Service { seconds: 60 }; MAX_SERIES_LEGS + 1];
        slots[0] = SeriesSlot::Welcome;
        slots[MAX_SERIES_LEGS] = SeriesSlot::Stage(0);
        let last_stage = MAX_SERIES_LEGS as u32;
        for section in 0..MAX_SERIES_RALLIES {
            let last = section + 1 == MAX_SERIES_RALLIES;
            stages.set_series_run(section, &slots, last).unwrap();
            let run = RecordTable::ModRun(0).bytes(&stages);
            let next = |index| next_record_kind(&run[..], section as u32, index);
            let end = if last { THE_END } else { SECTION_END };
            assert_eq!(next(last_stage), Ok(end), "section {section}");
            if !last {
                assert_eq!(next(last_stage + 1), Ok(WELCOME), "section {section}");
            }
        }
    }

    /// A change to one rally's table makes that table anew; the others are the same tables (a
    /// change used to copy every rally's table, kept for good, once a stage with records).
    #[test]
    fn a_change_to_one_rally_keeps_the_other_tables() {
        let stages = StageTables::new();
        stages.mod_rallies.install_for_test(vec![
            drives_table(0),
            drives_table(1),
            drives_table(2),
        ]);
        let before: Vec<*const ModRallyTable> = stages
            .mod_rallies()
            .iter()
            .map(|t| std::ptr::from_ref(*t))
            .collect();
        stages.change_mod_rally(1, |rally| rally.events.records[1].set_word(0, 77));
        let after: Vec<*const ModRallyTable> = stages
            .mod_rallies()
            .iter()
            .map(|t| std::ptr::from_ref(*t))
            .collect();
        assert_eq!((after[0], after[2]), (before[0], before[2]));
        assert_ne!(after[1], before[1]);
        assert_eq!(stages.mod_rally(1).events.records[1].to_words()[0], 77);
    }

    /// A holder kept in the arcade level of one drive is that drive's stage's in every list,
    /// whichever order the list shows the drives in.
    #[test]
    fn a_holder_kept_in_a_drives_level_is_its_stages_in_every_list() {
        use crate::records::stages_store::{Holder, HolderRow};
        let stages = StageTables::new();
        stages.mod_rallies.install_for_test(vec![drives_table(0)]);
        let row = HolderRow {
            nation: 1,
            car: 2,
            speed: 150,
        };
        let at = |table, index| RecordRef { table, index };
        let speed = |r: RecordRef| r.record(&stages).unwrap().holder(Holder::Fastest).speed;
        stages
            .keep_mod_holder(
                at(RecordTable::ModDrive(0, 4), 1),
                Holder::Fastest,
                &row,
                b"D",
            )
            .unwrap();
        assert_eq!(speed(at(RecordTable::Mod(0), 5)), 150);
        assert_eq!(speed(at(RecordTable::ModReversed(0), 2)), 150);
        assert_eq!(speed(at(RecordTable::ModDrive(0, 4), 1)), 150);
        assert_eq!(speed(at(RecordTable::ModDrive(0, 3), 1)), 0);
        assert_eq!(speed(at(RecordTable::Mod(0), 4)), 0);
    }

    /// A rally of drives has a stage for each drive, numbered by its place in the rally and named
    /// by the drive, whose record and pictures are its first stage's; it follows the stage set.
    #[test]
    fn a_rally_of_drives_shows_six_stages_numbered_and_named_by_its_drives() {
        let t = drives_table(1);
        assert_eq!(t.stage_count, STAGES);
        assert!(t.rally.rally.follows_set());
        for n in 0..STAGES {
            let record = &t.events.records[1 + n];
            assert_eq!(record.number(), n as u32 + 1);
            assert_eq!(record.event_slot(), t.first_slot + n as u32);
            // Each is its first stage's track: courses 21, 31, 41, 51, 61 and 71.
            assert_eq!(t.original_slots[n], [30, 12, 0, 24, 6, 18][n]);
            assert_eq!(
                t.drive_name_ids[n],
                rc2k_core::strings::own::mod_drive_name_id(1, n)
            );
        }
    }

    /// The arcade and the second stage group list a rally of drives the other way round, each
    /// drive with its own slot, name and way, numbered by its place in the list; the first
    /// group's list is the file's order.
    #[test]
    fn the_other_lists_show_the_drives_reversed_with_their_own_records() {
        let stages = StageTables::new();
        stages.mod_rallies.install_for_test(vec![drives_table(0)]);
        let first = stages
            .group_event_table(0, crate::records::stages_store::RALLIES_IN_GROUP as u32)
            .unwrap();
        let second = stages
            .group_event_table(1, crate::records::stages_store::RALLIES_IN_GROUP as u32)
            .unwrap();
        assert_eq!(first, RecordTable::Mod(0));
        assert_eq!(second, RecordTable::ModReversed(0));
        // The arcade has a level for each drive instead, from the last of the file.
        for n in 0..STAGES {
            let level = rc2k_core::menu::arcade::FIRST_MOD_LEVEL + n as u32;
            let drive = STAGES - 1 - n;
            let table = stages.level_table(level).unwrap();
            assert_eq!(table, RecordTable::ModDrive(0, drive));
            assert_eq!(stages.stages_in_level(level), 1);
            let row = table.row(&stages, 1).unwrap();
            assert_eq!(stages.drive_of(row).unwrap().1, drive);
            let record = row.record(&stages).unwrap();
            assert_eq!(
                record.event_slot(),
                stages.mod_rally(0).first_slot + drive as u32
            );
            assert_eq!(record.number(), 1);
            assert_eq!(table.rows(&stages).len(), 2);
        }
        assert!(
            stages
                .level_table(rc2k_core::menu::arcade::FIRST_MOD_LEVEL + 6)
                .is_err()
        );
        for place in 0..STAGES {
            let simulation = first.row(&stages, place as u32 + 1).unwrap();
            let arcade = second.row(&stages, place as u32 + 1).unwrap();
            let drive = STAGES - 1 - place;
            assert_eq!(stages.drive_of(simulation).unwrap().1, place);
            assert_eq!(stages.drive_of(arcade).unwrap().1, drive);
            let record = arcade.record(&stages).unwrap();
            assert_eq!(
                record.event_slot(),
                stages.mod_rally(0).first_slot + drive as u32
            );
            assert_eq!(record.number(), place as u32 + 1);
            assert_eq!(
                stages.course_name_of(arcade),
                stages.mod_rally(0).drive_name_ids[drive]
            );
        }
        let table = stages.mod_rally(0);
        assert_eq!(table.first_in_arcade(), STAGES - 1);
        assert_eq!(
            first
                .row(&stages, 0)
                .unwrap()
                .record(&stages)
                .unwrap()
                .tag(),
            5
        );
        assert_eq!(
            second
                .row(&stages, 0)
                .unwrap()
                .record(&stages)
                .unwrap()
                .tag(),
            5
        );
    }

    /// A rally that is not of drives is listed in the same order in every list, each stage the other
    /// way round in the second set and the arcade, with the same slots and record holders.
    #[test]
    fn a_rally_of_stages_is_listed_the_same_way_round_in_the_other_lists() {
        let stages = StageTables::new();
        let t = table([
            Direction::Forward,
            Direction::Reverse,
            Direction::Forward,
            Direction::Forward,
            Direction::Forward,
            Direction::Reverse,
        ]);
        for n in 0..STAGES {
            let (here, there) = (&t.events.records[1 + n], &t.reversed.records[1 + n]);
            // The other event of the same track, the game's forward set (event 6) or reverse set (0).
            let event = if t.directions[n] == Direction::Forward {
                0
            } else {
                6
            };
            let original = &stages.events[event].records[1 + n];
            assert_eq!(there.markers(), original.markers());
            assert_eq!(there.track(), here.track());
            assert_eq!(there.number(), here.number());
            assert_eq!(there.event_slot(), here.event_slot());
            assert_eq!(there.class_times(), here.class_times());
        }
        assert_eq!(t.first_in_arcade(), 0);
        let (first, second) = (
            RecordRef {
                table: RecordTable::Mod(0),
                index: 2,
            },
            RecordRef {
                table: RecordTable::ModReversed(0),
                index: 2,
            },
        );
        stages.mod_rallies.install_for_test(vec![t]);
        // Stage 2 goes backwards in the first set and forwards in the second and the arcade.
        assert_eq!(stages.direction_of(first, 0), 1);
        assert_eq!(stages.direction_of(second, 1), 0);
        assert_eq!(stages.direction_of(first, 2), 1);
        assert_eq!(stages.direction_of(second, 3), 0);
        let forward = RecordRef { index: 1, ..first };
        assert_eq!(stages.direction_of(forward, 0), 0);
        assert_eq!(stages.direction_of(RecordRef { index: 1, ..second }, 1), 1);
    }

    /// A holder kept for a stage of a mod's rally is in the rally's own table: from any list but
    /// the rally run whole in the stage's own record, which every such list shows; from the rally
    /// run whole in its run only. The header is no stage and is refused.
    #[test]
    fn a_kept_holder_is_the_stages_in_every_list_and_the_runs_apart() {
        use crate::records::stages_store::{Holder, HolderRow};
        let stages = StageTables::new();
        stages
            .mod_rallies
            .install_for_test(vec![table([Direction::Forward; STAGES])]);
        let row = HolderRow {
            nation: 3,
            car: 4,
            speed: 180,
        };
        let at = |table, index| RecordRef { table, index };
        let speed = |r: RecordRef, h| r.record(&stages).unwrap().holder(h).speed;
        stages
            .keep_mod_holder(
                at(RecordTable::ModReversed(0), 3),
                Holder::Fastest,
                &row,
                b"Ann",
            )
            .unwrap();
        for table in [RecordTable::Mod(0), RecordTable::ModReversed(0)] {
            assert_eq!(speed(at(table, 3), Holder::Fastest), 180);
            assert_eq!(speed(at(table, 2), Holder::Fastest), 0);
        }
        let shown = at(RecordTable::Mod(0), 3);
        let name = shown.record(&stages).unwrap().holder_name(Holder::Fastest);
        assert_eq!(&name[..4], b"Ann\0");
        let run = stages.mod_run_row(shown).unwrap();
        assert_eq!(run.table, RecordTable::ModRun(0));
        assert_eq!(stages.mod_rally(0).run_stages[run.index], Some(2));
        assert_eq!(speed(run, Holder::Fastest), 0);
        let fast = HolderRow { speed: 200, ..row };
        stages
            .keep_mod_holder(run, Holder::Fastest, &fast, b"Bo")
            .unwrap();
        assert_eq!(speed(run, Holder::Fastest), 200);
        assert_eq!(speed(shown, Holder::Fastest), 180);
        stages
            .keep_mod_holder(shown, Holder::TimeTrial, &fast, b"Cy")
            .unwrap();
        assert_eq!(speed(shown, Holder::TimeTrial), 200);
        assert_eq!(speed(run, Holder::TimeTrial), 0);
        assert!(
            stages
                .keep_mod_holder(at(RecordTable::Mod(0), 0), Holder::Fastest, &row, b"X")
                .is_err()
        );
        assert!(
            stages
                .keep_mod_holder(at(RecordTable::Event(0), 1), Holder::Fastest, &row, b"X")
                .is_err()
        );
    }

    /// The rally's records are the game's stages' own in the direction asked, with slots of
    /// the rally's own and no record holders.
    #[test]
    fn a_made_stage_is_the_original_with_its_own_slot() {
        let stages = StageTables::new();
        let t = table([
            Direction::Forward,
            Direction::Reverse,
            Direction::Forward,
            Direction::Forward,
            Direction::Forward,
            Direction::Reverse,
        ]);
        assert_eq!(t.first_slot, FIRST_SLOT + 12);
        assert_eq!(t.name_id, rc2k_core::strings::own::MOD_FIRST + 2);
        assert_eq!(t.events.records[0].tag(), 5);
        assert_eq!(t.events.records[0].name(), t.name_id);
        for n in 0..STAGES {
            let made = &t.events.records[1 + n];
            // The original's forward row (event 6) or reverse row (event 0) of the same track.
            let event = if t.directions[n] == Direction::Forward {
                6
            } else {
                0
            };
            let original = &stages.events[event].records[1 + n];
            assert_eq!(made.tag(), 0);
            assert_eq!(made.track(), original.track());
            assert_eq!(made.name(), original.name());
            assert_eq!(made.number(), original.number());
            assert_eq!(made.class_times(), original.class_times());
            assert_eq!(made.markers(), original.markers());
            assert_eq!(made.event_slot(), t.first_slot + n as u32);
            assert_eq!(
                made.holder(crate::records::stages_store::Holder::Fastest)
                    .speed,
                0
            );
        }
        assert_eq!(t.events.end, u32::MAX);
    }

    /// A stage of a mod that sets its own start time has it in its record; the others keep the
    /// original stage's.
    #[test]
    fn a_stage_of_a_mod_starts_when_its_manifest_says() {
        use rc2k_core::mods::fingerprint::Fingerprint;
        use rc2k_core::mods::id::ModId;
        let mod_id = ModId::new("m").unwrap();
        let def = rc2k_core::mods::stage::StageDef::parse(
            &mod_id,
            "s",
            "name = \"s\"\nbase = 21\nstart = \"9:05\"\n",
        )
        .unwrap();
        let mut rally = table([Direction::Forward; STAGES]).rally;
        rally.stages[0].mod_stage = Some(ModStage {
            length_from_route: false,
            route_pace: None,
            content_id: def.content_id(&mod_id),
            def,
            fingerprint: Fingerprint(1),
            archive: false,
            under: String::new(),
            has_prefs: false,
            has_map: false,
            has_menu_picture: false,
            has_sections: false,
            has_pace_notes: false,
            pictures: Vec::new(),
        });
        let stages = StageTables::new();
        let t = build(&stages, 2, rally);
        assert_eq!(t.events.records[1].hhmm(), 905);
        let original = &stages.events[6].records[2];
        assert_eq!(t.events.records[2].hhmm(), original.hhmm());
    }

    /// A stage of a mod is named by its own manifest in every row that names it, the game's
    /// stages by their tracks'.
    #[test]
    fn a_stage_of_a_mod_has_its_own_name_and_the_others_their_tracks() {
        use rc2k_core::mods::fingerprint::Fingerprint;
        use rc2k_core::mods::id::ModId;
        use rc2k_core::strings::own::mod_stage_name_id;
        let mod_id = ModId::new("m").unwrap();
        let def = rc2k_core::mods::stage::StageDef::parse(
            &mod_id,
            "s",
            "name = \"Mod Track\"\nbase = 21\n",
        )
        .unwrap();
        let mut rally = table([Direction::Forward; STAGES]).rally;
        rally.stages[1].mod_stage = Some(ModStage {
            length_from_route: false,
            route_pace: None,
            content_id: def.content_id(&mod_id),
            def,
            fingerprint: Fingerprint(1),
            archive: false,
            under: String::new(),
            has_prefs: false,
            has_map: false,
            has_menu_picture: false,
            has_sections: false,
            has_pace_notes: false,
            pictures: Vec::new(),
        });
        let stages = StageTables::new();
        let t = build(&stages, 3, rally);
        let own = mod_stage_name_id(3, 1);
        assert!(own.is_some());
        assert_eq!(t.stage_name_ids[1], own);
        assert_eq!(
            t.stage_name_ids.map(|id| id.is_some()),
            [false, true, false, false, false, false]
        );
        for rows in [&t.events, &t.reversed] {
            assert_eq!(Some(rows.records[2].name()), own);
        }
        let original = &stages.events[6].records[1];
        assert_eq!(t.events.records[1].name(), original.name());
    }

    /// The core's course list is the game's stage table: every course is a track's stage number,
    /// and every stage is in both sets (the forward set's events 6 .. 11 and the reverse set's
    /// 0 .. 5), so a mod rally may drive any of them either way.
    #[test]
    fn every_course_is_a_track_the_game_runs_both_ways() {
        let stages = StageTables::new();
        for (track, course) in COURSES.iter().enumerate() {
            assert_eq!(stages.trak_pak.tracks[track].stage, *course);
            for event in [track / 6, 6 + track / 6] {
                let row = &stages.events[event].records[1 + track % 6];
                assert_eq!(row.track() as usize, track, "event {event}");
            }
        }
    }
}
