//! The best times and record holders of the rallies the mods in force add, and the game's own
//! records while mods that change its play are in force (`saves::game_records`), kept in
//! `var\mods\records.toml` (`rc2k_core::mods::rally_records`) by the rally's content id and each
//! stage's key (`rc2k_core::mods::record_keys`). The game's own files hold the game's 36 stages only,
//! so these are made when the front end is set up: a stage's from the file when it has them for the
//! stage as it is now, else made up as the game makes up its own (a random driver at the class's
//! time).

use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use crate::records::mod_rallies::ModRallyTable;
use crate::records::stages_store::RecordTable;
use rc2k_core::mods::rally::{Direction, STAGES};
use rc2k_core::mods::rally_records::{
    HOLDER_WORDS, Kept, RallyRecords, RecordsFile, SCORES_LEN, SETS, Scores, SectionDrive,
    StageRecords,
};
use rc2k_core::saves::entries::{BestTime, ENTRY_LEN, Entry, PER_LIST, TIME_LEN, Times};
use std::sync::atomic::{AtomicBool, Ordering};

/// The file, in the game's own path form.
const PATH: &str = rc2k_core::mods::var_files::RECORDS;
/// The file as messages name it.
const NAME: &str = rc2k_core::mods::var_files::RECORDS_NAME;

/// Whether the rallies' records are made (once for each set of mods in force).
static MADE: AtomicBool = AtomicBool::new(false);

/// What the best drives of the rallies of one drive in force crossed (see `enter_run`), by the
/// rally's place among the rallies of the mods: read with the records, written with them.
static DRIVES: std::sync::Mutex<Vec<(usize, SectionDrive)>> = std::sync::Mutex::new(Vec::new());

fn drives() -> std::sync::MutexGuard<'static, Vec<(usize, SectionDrive)>> {
    DRIVES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The four tables of times a stage keeps, in the file's order: what the stage page shows for
/// the first group (the championship's stages), for the second (the arcade's courses), then the
/// times a race of the first group and of the second group set.
fn tables<'a>(
    o: &'a Owners<'static>,
) -> [&'a crate::memory::owned::Owned<rc2k_core::saves::entries::StageTimes>; SETS] {
    sets_of(&o.saves.best_tables)
}

fn sets_of(
    best: &crate::saves::best_times::BestTables,
) -> [&crate::memory::owned::Owned<rc2k_core::saves::entries::StageTimes>; SETS] {
    [
        &best.stage_times,
        &best.course_times,
        &best.time_trial_times,
        &best.stage_times_alt,
    ]
}

/// The file as it is: empty when there is none; refused when it cannot be read.
pub(super) fn read_file() -> Result<RecordsFile, Refused> {
    let path = crate::files::host_path(PATH.as_bytes());
    let text = match crate::files::capped_read::read_text_capped(
        &path,
        crate::files::capped_read::MOST_RECORDS_BYTES,
    ) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(RecordsFile::default()),
        Err(e) => {
            crate::program_log::log(&format!("mods: {NAME} cannot be read: {e}"));
            return Err(BadInput(if e.kind() == std::io::ErrorKind::InvalidData {
                "var/mods/records.toml is too long or not text, so it is not read"
            } else {
                "var/mods/records.toml cannot be read"
            })
            .into());
        }
    };
    RecordsFile::parse(&text).map_err(|why| {
        crate::program_log::log(&format!("mods: {NAME} is not a records file: {why}"));
        BadInput("var/mods/records.toml is not a records file this program reads").into()
    })
}

/// The ten times at `slot` of a table of times: refused when the table has no such slot, which a
/// written file must never hide as ten empty times.
fn ten_at(t: &rc2k_core::saves::entries::StageTimes, slot: usize) -> Result<Times, BadInput> {
    t.at(slot).copied().ok_or(BadInput(
        "a mod rally's best times have no room in the tables",
    ))
}

/// The key of the records of rally `table`'s stage `n`.
fn stage_key(
    table: &ModRallyTable,
    n: usize,
) -> Result<rc2k_core::mods::fingerprint::Fingerprint, BadInput> {
    let keys = &table.rally.keys.stages;
    keys.get(n)
        .copied()
        .ok_or(BadInput("a mod rally's stage without a key for its records"))
}

/// Rally `table`'s stage `n` as the file keeps it.
fn gather(
    o: &Owners<'static>,
    k: usize,
    table: &ModRallyTable,
    n: usize,
) -> Result<StageRecords, BadInput> {
    let stages = &o.system.records().stage_tables();
    let slot = table.first_slot as usize + n;
    let mut times = Vec::with_capacity(SETS);
    for t in tables(o) {
        let ten = t.with(|t| ten_at(t, slot))??;
        let mut bytes = vec![0; PER_LIST * TIME_LEN];
        for (e, at) in ten.iter().zip(bytes.as_chunks_mut::<TIME_LEN>().0) {
            e.write(at);
        }
        times.push(bytes);
    }
    let times: [Vec<u8>; SETS] = times
        .try_into()
        .map_err(|_| BadInput("a rally's best times of the wrong number of tables"))?;
    let words = |record: &crate::records::stages_store::Record| {
        let all = record.to_words();
        HOLDER_WORDS.map(|w| all[w])
    };
    let record = &RecordTable::Mod(k).rows(stages)[1 + n];
    let rally = stages.mod_rally(k);
    Ok(StageRecords {
        key: stage_key(table, n)?,
        times,
        holders: words(record),
        rally_holders: rally.run_row_of(n).map(|row| words(&rally.run[row])),
    })
}

/// A drive of the rally whose best times slots start at the one holding `slot` made the ten best
/// times of table `set` at `slot` with `time`: the time it had at each place is kept with it, and
/// the drives of that slot that left the list are dropped. Only a stage whose course a program
/// builds has any; the others' are never asked for. A slot of the game's own stages is no rally's.
/// Refused, with every kept drive left as it is, when the table of times cannot be read or has no
/// such slot: an unread list must never pass for an empty one, which would drop the slot's drives.
pub fn enter_run_of_slot(
    best: &crate::saves::best_times::BestTables,
    set: usize,
    slot: u32,
    time: u32,
    times: Vec<u32>,
) -> Result<(), Refused> {
    let Some((k, stage)) = slot
        .checked_sub(crate::records::mod_rallies::FIRST_SLOT)
        .map(|past| (past as usize / STAGES, past as usize % STAGES))
    else {
        return Ok(());
    };
    let table = sets_of(best)
        .get(set)
        .copied()
        .ok_or(BadInput("a drive's times are of none of the four tables"))?;
    let list: Times = table.with(|t| ten_at(t, slot as usize))??;
    let listed = |key: u32| list.iter().any(|e| e.head.key == key);
    let mut kept = drives();
    kept.retain(|(of, d)| *of != k || d.stage != stage || d.set != set || listed(d.time));
    if listed(time)
        && !times.is_empty()
        && times.len() <= rc2k_core::mods::rally_records::MOST_PLACES
        && !kept
            .iter()
            .any(|(of, d)| *of == k && d.stage == stage && d.set == set && d.time == time)
    {
        kept.push((
            k,
            SectionDrive {
                stage,
                set,
                time,
                times,
            },
        ));
    }
    kept.sort_by_key(|(of, d)| (*of, d.stage, d.set, d.time));
    Ok(())
}

/// What the best drives of rally `k` crossed.
pub fn drives_of(k: usize) -> Vec<SectionDrive> {
    drives()
        .iter()
        .filter(|(of, _)| *of == k)
        .map(|(_, d)| d.clone())
        .collect()
}

/// Rally `k`'s ten best arcade scores as the file keeps them: those of its first level (a rally of
/// drives has a level for each drive, and the file keeps the first's only). `None` when the rally
/// has no level; refused when it has one and the table does not.
fn gather_scores(o: &Owners<'static>, k: usize) -> Result<Option<Vec<u8>>, BadInput> {
    let Some(level) = o.system.records().stage_tables().first_level_of_rally(k) else {
        return Ok(None);
    };
    let list = o
        .saves
        .best_tables
        .level_scores
        .with(|t| t.made.get(level).copied())?
        .ok_or(BadInput(
            "a mod rally's arcade scores have no room in the table",
        ))?;
    let mut bytes = vec![0; SCORES_LEN];
    for (e, at) in list.iter().zip(bytes.as_chunks_mut::<ENTRY_LEN>().0) {
        e.write(at);
    }
    Ok(Some(bytes))
}

/// Rally `k`'s arcade scores put into the table, as those of its first level.
fn apply_scores(o: &Owners<'static>, k: usize, bytes: &[u8]) -> Result<(), BadInput> {
    let Some(level) = o.system.records().stage_tables().first_level_of_rally(k) else {
        return Ok(());
    };
    o.saves.best_tables.level_scores.with(|t| {
        let list = t.made.get_mut(level).ok_or(BadInput(
            "a mod rally's arcade scores have no room in the table",
        ))?;
        for (e, from) in list.iter_mut().zip(bytes.as_chunks::<ENTRY_LEN>().0) {
            *e = Entry::read(from);
        }
        Ok(())
    })?
}

/// What the file has of rally `k`'s stages put into the tables and the rally's records; a stage it
/// has nothing of is left as it is.
fn apply(
    o: &Owners<'static>,
    k: usize,
    table: &ModRallyTable,
    records: &Kept,
) -> Result<(), BadInput> {
    let stages = &o.system.records().stage_tables();
    let mut kept = drives();
    kept.retain(|(of, _)| *of != k);
    kept.extend(records.drives.iter().map(|d| (k, d.clone())));
    drop(kept);
    for (n, stage) in records.stages.iter().enumerate() {
        let Some(stage) = stage else {
            continue;
        };
        let slot = table.first_slot as usize + n;
        for (t, bytes) in tables(o).into_iter().zip(&stage.times) {
            t.with(|t| {
                let ten = t.at_mut(slot).ok_or(BadInput(
                    "a mod rally's best times have no room in the tables",
                ))?;
                for (e, from) in ten.iter_mut().zip(bytes.as_chunks::<TIME_LEN>().0) {
                    *e = BestTime::read(from);
                }
                Ok::<(), BadInput>(())
            })??;
        }
        stages.change_mod_rally(k, |rally| {
            if let Some(record) = rally.events.records.get_mut(1 + n) {
                for (&w, &v) in HOLDER_WORDS.iter().zip(&stage.holders) {
                    record.set_word(w, v);
                }
            }
            rally.set_run_holders(n, &stage.run_holders());
        });
    }
    Ok(())
}

/// Made-up records for rally `k`, as the game makes its own: holders from random drivers and ten
/// times at the stage's class time.
fn made_up(o: &Owners<'static>, k: usize, table: &ModRallyTable) -> Result<(), Refused> {
    use crate::saves::default_times::{GameSource, apply as put, read_record, to_nowhere};
    let so = o.string_owners();
    let rally = RecordTable::Mod(k);
    // The holders are made in a scratch table of the game's shape (a mod's rally is made from the
    // mods in force and kept in no file), then put in the rally's.
    let mut scratch = crate::records::stages_store::StageTables::new();
    scratch.events[0] = table.events;
    crate::records::default_stage_records::default_stage_records(
        so,
        &o.race.shared.random,
        &mut scratch,
        RecordTable::Event(0),
        o.data,
    )?;
    let made = scratch.events[0];
    // The rally run whole starts with the stages' own made-up holders.
    o.system
        .records()
        .stage_tables()
        .change_mod_rally(k, |rally| {
            rally.events = made;
            for n in 0..rally.stage_count {
                let all = made.records[1 + n].to_words();
                rally.set_run_holders(n, &HOLDER_WORDS.map(|w| all[w]));
            }
        });
    let stages = &*o.system.records().stage_tables();
    // The times are made as for the original stage (the maker knows the game's 36 only), then
    // put in the rally's own slots.
    let six = (0..STAGES)
        .map(|n| {
            // A rally of fewer than six stages has fewer rows; its unused slots (never shown) are
            // filled as the last's.
            let row = (n as u32).min(table.stage_count.saturating_sub(1) as u32) + 1;
            let mut record = read_record(stages, rally.row(stages, row)?)?;
            record.picked = table.original_slots[n];
            Ok(record)
        })
        .collect::<Result<Vec<_>, BadInput>>()?;
    let mut six: [_; STAGES] = six
        .try_into()
        .map_err(|_| BadInput("a mod rally without its six stages"))?;
    // A stage whose course a program builds covers all six of its stages: its made-up times are
    // those of their sum, not of a first stage that no whole drive could ever beat.
    for (n, record) in six.iter_mut().enumerate().take(table.stage_count) {
        if table.rally.rally.drive(n).is_none() {
            continue;
        }
        let mut length = 0u32;
        for stage in table.rally.course_stages.get(n).into_iter().flatten() {
            let track = stage.track;
            let set =
                track as usize / STAGES + usize::from(stage.direction == Direction::Forward) * 6;
            let row = RecordTable::Event(set).row(stages, 1 + track % STAGES as u32)?;
            length = length.saturating_add(read_record(stages, row)?.length);
        }
        record.length = length;
    }
    let mut filled = rc2k_core::saves::defaults::stage_times(
        &mut GameSource {
            log: &mut to_nowhere,
            so,
            data: o.data,
            race: o.race,
        },
        &[six],
        Some(0),
        false,
    )?;
    // A stage of a mod that sets the rivals' times (`[times]`) has its ten best times made from the
    // first ten rivals' rows: each time the row's finish, each checkpoint the row's time there.
    // The rows are times at the timed places counted from the start, so only the tables in which
    // the stage is driven the way its road was built have them; the others have the class times'
    // fitted ones.
    let slack = rc2k_core::saves::defaults::SLACK;
    let mut by_table: Vec<_> = (0..SETS).map(|_| filled.clone()).collect();
    for (n, block) in filled.blocks.iter_mut().enumerate().take(table.stage_count) {
        let Some(made) = table.mod_stages[n].as_ref() else {
            continue;
        };
        // The slack the made-up times are slower than the class time by is for a game stage's
        // length: a stage of another length has the slack of the same pace over it.
        let base = stages.track_length(made.def.base_track);
        for entry in &mut block.entries {
            entry.time = rc2k_core::mods::stage_times::fit_made_up(
                entry.time,
                slack,
                base,
                made.def.details.length_m,
            );
        }
        for copy in &mut by_table {
            copy.blocks[n].entries = block.entries.clone();
        }
        let times = &made.def.details.times;
        let Some(places) = times.places() else {
            continue;
        };
        let rows = rc2k_core::mods::stage_times::rival_table(times, places)
            .map_err(|why| {
                crate::program_log::log(&format!("saves::mod_records: the stage's [times]: {why}"));
                BadInput("a stage's [times] that the stage's times table cannot be made from")
            })?
            .unwrap_or_default();
        let listed = if table.rally.rally.follows_set() {
            Direction::Forward
        } else {
            table.directions[n]
        };
        // Each made-up drive is paced for its car's class and driven by a driver of that class, so
        // that a time trial, which compares a car with the drives of its own class, has rivals of
        // the car's class at that class's pace.
        let class = rally
            .row(stages, n as u32 + 1)?
            .record(stages)?
            .class_times();
        let slot = table.first_slot as usize + n;
        let mut source = GameSource {
            log: &mut to_nowhere,
            so,
            data: o.data,
            race: o.race,
        };
        let drives = rc2k_core::mods::stage_times::class_paced_drives(&rows, class)
            .into_iter()
            .map(|d| {
                let number = rc2k_core::mods::stage_times::made_up_driver(d.class, d.rank, slot);
                let driver = rc2k_core::saves::defaults::Source::driver(&mut source, number)
                    .map_err(|e| BadInput(e.0))?;
                Ok((d.at, driver))
            })
            .collect::<Result<Vec<_>, BadInput>>()?;
        for (set, copy) in by_table.iter_mut().enumerate() {
            if !rc2k_core::mods::stage_times::per_place_in_set(listed, set) {
                continue;
            }
            for (entry, (at, driver)) in copy.blocks[n].entries.iter_mut().zip(&drives) {
                entry.time = *at.last().expect("a table row has a time");
                let mut checkpoints = [0; rc2k_core::saves::defaults::CHECKPOINTS];
                for (put, &time) in checkpoints.iter_mut().zip(at) {
                    *put = time;
                }
                entry.checkpoints = Some(checkpoints);
                entry.driver = driver.clone();
            }
        }
    }
    for copy in &mut by_table {
        for (n, block) in copy.blocks.iter_mut().enumerate() {
            block.first = (table.first_slot as usize + n) * PER_LIST;
        }
    }
    for (t, copy) in tables(o).into_iter().zip(&by_table) {
        put(
            &o.menus.screens,
            o.race,
            copy,
            &[crate::saves::default_times::Target::Stages(t)],
        )?;
    }
    Ok(())
}

/// Made-up arcade scores for rally `k`'s first level.
fn made_up_scores(o: &Owners<'static>, k: usize) -> Result<(), Refused> {
    match o.system.records().stage_tables().first_level_of_rally(k) {
        Some(level) => made_up_level_scores(o, level),
        None => Ok(()),
    }
}

/// Made-up arcade scores for the mods' level `level`, as the game makes its levels' (from 100,000
/// down, a random driver each). The arcade has room for the first 96 levels of the mods.
fn made_up_level_scores(o: &Owners<'static>, level: usize) -> Result<(), Refused> {
    use crate::saves::default_times::{GameSource, to_nowhere};
    if level >= rc2k_core::menu::arcade::MOST_MOD_LEVELS {
        return Ok(());
    }
    let so = o.string_owners();
    let entries = rc2k_core::saves::defaults::class_times(&mut GameSource {
        log: &mut to_nowhere,
        so,
        data: o.data,
        race: o.race,
    })?;
    o.saves.best_tables.level_scores.with(|t| {
        if let Some(list) = t.made.get_mut(level) {
            rc2k_core::saves::entries::fill_made_up_level(list, &entries);
        }
    })?;
    Ok(())
}

/// Makes the tables' room and the records of every rally of the mods in force, once for each set of
/// mods in force, after the game's own best times are there.
pub fn set_up(o: Owners<'static>) -> Result<(), Refused> {
    if MADE.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    crate::saves::game_records::enter(o, &crate::mods::play_set())?;
    let stages = &o.system.records().stage_tables();
    let rallies = stages.mod_rallies();
    if rallies.is_empty() {
        return Ok(());
    }
    for t in tables(&o) {
        t.with(|t| t.make_room(rallies.len() * STAGES))?;
    }
    let file = read_file()?;
    for (k, table) in rallies.iter().enumerate() {
        let id = table.rally.id.to_string();
        let kept = file.kept(&id, &table.rally.keys);
        // The drives of another rally that had this place before are no drives of this one.
        drives().retain(|(of, _)| *of != k);
        let without: Vec<String> = (0..table.stage_count)
            .filter(|&n| !kept.as_ref().is_some_and(|kept| kept.stages[n].is_some()))
            .map(|n| (n + 1).to_string())
            .collect();
        // Made for the whole rally first: what is kept of its stages then goes over them.
        if !without.is_empty() {
            let why = if kept.is_some() {
                "what decides their times changed since any were kept"
            } else {
                "none kept"
            };
            crate::program_log::log(&format!(
                "mods: no records of the rally {id} for its stages {} ({why}): made up",
                without.join(", ")
            ));
            made_up(&o, k, table)?;
        }
        if let Some(kept) = &kept {
            apply(&o, k, table, kept)?;
        }
        match kept.and_then(|kept| kept.scores) {
            Some(ten) => apply_scores(&o, k, &ten)?,
            None => made_up_scores(&o, k)?,
        }
    }
    // The records keep the scores of a rally's first level only: the levels of the rest of a rally of
    // drives start with made-up scores each run.
    let levels = stages.mod_levels();
    for (level, of) in levels.iter().enumerate() {
        if stages.first_level_of_rally(of.rally()) != Some(level) {
            made_up_level_scores(&o, level)?;
        }
    }
    Ok(())
}

/// Room and records for the rally made for a program's race, whose table is `k` of the mods'
/// rallies' (the one after the rallies in force): its stages' best-times slots are there in every
/// table, emptied of what a made rally before it left, and filled with made-up records as a
/// rally of a mod has before anyone drove it. Nothing saves them (`save` writes the rallies in
/// force), so each made rally starts from made-up ones.
pub fn set_up_made(o: Owners<'static>, k: usize) -> Result<(), Refused> {
    let stages = o.system.records().stage_tables();
    let table = stages
        .mod_table(k)
        .ok_or(BadInput("a made rally without its table"))?;
    let first = table.first_slot as usize;
    // No drive is kept for its place either (one would pass for a later rally's at that place).
    drives().retain(|(of, _)| *of != k);
    for t in tables(&o) {
        t.with(|t| {
            t.make_room((k + 1) * STAGES);
            for slot in first..first + STAGES {
                if let Some(ten) = t.at_mut(slot) {
                    *ten = Times::default();
                }
            }
        })?;
    }
    made_up(&o, k, table)
}

/// The tables and the records of the rallies of the mods in force now, after the mods in force
/// changed: `save` wrote the records of the rallies in force before, so the file has them.
pub fn set_up_again(o: Owners<'static>) -> Result<(), Refused> {
    o.system.records().stage_tables().remake_mod_rallies();
    MADE.store(false, Ordering::Relaxed);
    set_up(o)
}

/// Writes the records of the rallies in force into the file (the other rallies' kept). A file
/// that cannot be written is a refusal: the callers go on to change what the records are of.
pub fn save(o: Owners<'static>) -> Result<(), Refused> {
    write(o)?.map_err(|why| {
        crate::program_log::log(&format!("mods: {NAME} was not written: {why}"));
        BadInput("var/mods/records.toml could not be written").into()
    })
}

/// `save` where the game is saving all it keeps (a level's end, the way out): a file that cannot
/// be written is told (`saves::not_saved`) and the game goes on.
pub fn save_going_on(o: Owners<'static>) -> Result<(), Refused> {
    if let Err(why) = write(o)? {
        crate::saves::not_saved::tell(NAME, &why.to_string());
    }
    Ok(())
}

/// The records put into the file, or why it could not be written. Refuses records that cannot
/// be gathered and a file that is there and cannot be read.
fn write(o: Owners<'static>) -> Result<std::io::Result<()>, Refused> {
    let stages = &o.system.records().stage_tables();
    let rallies = stages.mod_rallies();
    let game = crate::saves::game_records::to_keep(o)?;
    if (rallies.is_empty() && game.is_none()) || !MADE.load(Ordering::Relaxed) {
        return Ok(Ok(()));
    }
    let mut file = read_file()?;
    for (k, table) in rallies.iter().enumerate() {
        file.put(RallyRecords {
            id: table.rally.id.to_string(),
            fingerprint: table.rally.keys.rally,
            stages: (0..table.stage_count)
                .map(|n| gather(&o, k, table, n))
                .collect::<Result<_, _>>()?,
            drives: drives_of(k),
            scores: gather_scores(&o, k)?.map(|ten| Scores {
                key: table.rally.keys.scores,
                ten,
            }),
            // The file puts what it has under other keys aside itself.
            old: Vec::new(),
            old_scores: Vec::new(),
        });
    }
    if let Some(game) = game {
        file.put_game(game);
    }
    let path = crate::files::host_path(PATH.as_bytes());
    Ok(crate::mods::var_files::write_whole(
        &path,
        file.to_text().as_bytes(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::mod_rallies::FIRST_SLOT;
    use crate::saves::best_times::BestTables;
    use rc2k_core::saves::entries::StageTimes;

    /// A slot the tables have no room for is refused, not written as ten empty times over the
    /// player's records.
    #[test]
    fn a_slot_without_room_is_refused_not_made_empty() {
        let times = StageTimes {
            stages: vec![Times::default(); 2],
            made: vec![Times::default(); 3],
        };
        assert!(ten_at(&times, 4).is_ok());
        assert!(ten_at(&times, 5).is_err());
    }

    /// A table of times with `keys` as the ten times of the slot of the rally's drive.
    fn listing(best: &BestTables, keys: [u32; 10]) {
        let mut list = Times::default();
        for (entry, key) in list.iter_mut().zip(keys) {
            entry.head.key = key;
        }
        let mut made = vec![Times::default(); 12];
        made[0] = list;
        best.time_trial_times.set(StageTimes {
            stages: vec![Times::default(); FIRST_SLOT as usize],
            made,
        });
    }

    /// The drives of a rally of six built stages are kept with the stage they were driven on: the
    /// place of its slot in the rally.
    #[test]
    fn a_best_drive_is_kept_with_its_stage_of_the_rally() {
        let best = BestTables::new();
        // The second rally's third stage: its slot is the eighth the mods have.
        let slot = FIRST_SLOT + (STAGES + 2) as u32;
        let mut list = Times::default();
        for (n, entry) in list.iter_mut().enumerate() {
            entry.head.key = 7_000 + 100 * n as u32;
        }
        let mut made = vec![Times::default(); 12];
        made[STAGES + 2] = list;
        best.time_trial_times.set(StageTimes {
            stages: vec![Times::default(); FIRST_SLOT as usize],
            made,
        });
        enter_run_of_slot(&best, 2, slot, 7_300, vec![3_000, 7_300]).unwrap();
        // The slot before it (the rally's second stage) has no such time: not kept.
        enter_run_of_slot(&best, 2, slot - 1, 7_300, vec![3_000, 7_300]).unwrap();
        let kept = drives_of(1);
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].stage, kept[0].set), (2, 2));
    }

    /// A drive that makes the ten best keeps its times at the course's places, and a file written
    /// from them reads back the same; a drive that leaves the list is dropped.
    #[test]
    fn a_best_drive_keeps_its_times_at_the_places_and_leaves_with_its_entry() {
        let best = BestTables::new();
        let slot = FIRST_SLOT;
        let ten: [u32; 10] = std::array::from_fn(|n| 9_000 + 1000 * n as u32);
        listing(&best, ten);
        // Rally 0's drives; a time not among the ten is not kept.
        enter_run_of_slot(&best, 2, slot, 12_000, vec![4_000, 8_000, 12_000]).unwrap();
        enter_run_of_slot(&best, 2, slot, 5_555, vec![1, 2, 5_555]).unwrap();
        let kept = drives_of(0);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].times, [4_000, 8_000, 12_000]);
        // The same drive entered again is kept once.
        enter_run_of_slot(&best, 2, slot, 12_000, vec![4_000, 8_000, 12_000]).unwrap();
        assert_eq!(drives_of(0).len(), 1);
        // What the records file says of it reads back, and a rally of one drive keeps its route.
        let mut file = RecordsFile::default();
        let key = rc2k_core::mods::fingerprint::Fingerprint(7);
        let stage = StageRecords {
            key,
            times: std::array::from_fn(|_| vec![0; rc2k_core::saves::entries::PER_LIST * TIME_LEN]),
            holders: [0; HOLDER_WORDS.len()],
            rally_holders: None,
        };
        file.put(RallyRecords {
            id: "m:r".into(),
            fingerprint: key,
            stages: vec![stage],
            drives: drives_of(0),
            scores: None,
            old: Vec::new(),
            old_scores: Vec::new(),
        });
        let back = RecordsFile::parse(&file.to_text()).unwrap();
        let keys = rc2k_core::mods::record_keys::RecordKeys {
            rally: key,
            stages: vec![key],
            scores: key,
        };
        let rally = back.kept("m:r", &keys).unwrap();
        assert_eq!(rally.drives, kept);
        // The entry leaves the list (a faster time pushed it out): its drive goes.
        let mut pushed = ten;
        pushed[3] = 1;
        listing(&best, pushed);
        enter_run_of_slot(&best, 2, slot, 1, vec![1]).unwrap();
        let kept = drives_of(0);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].time, 1);
        // A slot of the game's own stages is no rally's.
        enter_run_of_slot(&best, 2, 3, 1, vec![1]).unwrap();
        assert_eq!(drives_of(0).len(), 1);
    }

    /// A table of times that has no such slot (or cannot be read) is no empty list: the drive is
    /// refused and the drives kept for that slot stay.
    #[test]
    fn a_table_that_cannot_be_read_drops_no_kept_drive() {
        let best = BestTables::new();
        // The fifth rally's first stage, which no other test uses.
        let rally = 4;
        let slot = FIRST_SLOT + (rally * STAGES) as u32;
        let mut list = Times::default();
        list[0].head.key = 6_000;
        let mut made = vec![Times::default(); rally * STAGES + 1];
        made[rally * STAGES] = list;
        best.time_trial_times.set(StageTimes {
            stages: vec![Times::default(); FIRST_SLOT as usize],
            made,
        });
        enter_run_of_slot(&best, 2, slot, 6_000, vec![2_000, 6_000]).unwrap();
        assert_eq!(drives_of(rally).len(), 1);
        // The table loses the slot: the next drive is refused and the kept one stays.
        best.time_trial_times.set(StageTimes {
            stages: vec![Times::default(); FIRST_SLOT as usize],
            made: Vec::new(),
        });
        assert!(enter_run_of_slot(&best, 2, slot, 5_000, vec![5_000]).is_err());
        assert!(enter_run_of_slot(&best, 9, slot, 5_000, vec![5_000]).is_err());
        assert_eq!(drives_of(rally).len(), 1);
    }
}
