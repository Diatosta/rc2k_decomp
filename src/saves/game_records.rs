//! The game's own records while mods that change how it plays are in force.
//!
//! A time, a score or a record holder set with a mod that changes play (`play_set::PlaySet`) is not
//! one of the game's: it is not written into the game's own files (`var\hst.dat` and the record
//! tables of the options file) but kept in `var\mods\records.toml`, under the set of such mods in force
//! and their fingerprints. While such a set is in force the stores hold the set's records (read
//! from that file, or made up as the game makes up its own when the set is new), and the game's
//! own are held aside here: whatever writes the game's own files does it through `as_the_game`,
//! which puts them back in the stores for the write.
//!
//! What a set holds: the six tables the best times file holds (the best scores, the championship
//! stages' times, the arcade levels' scores, the courses', the other group's and the time trial's
//! times), the championship rallies' best times, and the record holders of every stage record.

use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use rc2k_core::mods::play_set::PlaySet;
use rc2k_core::mods::rally_records::{GAME_TABLES, GameRecords, HOLDER_WORDS, RALLY_TIMES_LEN};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The tables of `var\hst.dat` the records carry, in the file's order (`BestTables::typed`).
pub const FILE_TABLES: [usize; GAME_TABLES] = [1, 2, 3, 4, 7, 8];

/// The records a store holds: what a set keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    tables: [Vec<u8>; GAME_TABLES],
    rally_times: Vec<u8>,
    holders: Vec<u32>,
}

/// Which records the stores hold now, and the game's own while they are not.
struct Held {
    /// The set the stores' records belong to; the game's own for none.
    active: PlaySet,
    /// The game's own records while `active` is a set of mods.
    game: Option<Snapshot>,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

/// A write of the game's own files is going on (`as_the_game` is not entered twice).
static AS_THE_GAME: AtomicBool = AtomicBool::new(false);

fn held() -> std::sync::MutexGuard<'static, Option<Held>> {
    HELD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The set whose records the stores hold now.
pub fn active() -> PlaySet {
    held()
        .as_ref()
        .map_or_else(PlaySet::default, |h| h.active.clone())
}

/// How many holder words the stage tables' records have in all.
fn holder_count(o: Owners<'static>) -> usize {
    let stages = &o.system.records().stage_tables();
    o.system
        .records()
        .stage_tables()
        .made_up_tables()
        .iter()
        .map(|t| t.rows(stages).len() * HOLDER_WORDS.len())
        .sum()
}

/// The records the stores hold.
fn capture(o: Owners<'static>) -> Result<Snapshot, BadInput> {
    let mut tables: [Vec<u8>; GAME_TABLES] = Default::default();
    for (table, n) in tables.iter_mut().zip(FILE_TABLES) {
        *table = o.saves.best_tables.typed(n).bytes()?;
    }
    let mut rally_times = Vec::with_capacity(RALLY_TIMES_LEN);
    for rally in 0..o.saves.rally_times.rallies.len() {
        rally_times.extend(o.saves.rally_times.table_bytes(rally));
    }
    let stages = &o.system.records().stage_tables();
    let mut holders = Vec::with_capacity(holder_count(o));
    for table in o.system.records().stage_tables().made_up_tables() {
        for record in table.rows(stages) {
            let words = record.to_words();
            holders.extend(HOLDER_WORDS.map(|w| words[w]));
        }
    }
    Ok(Snapshot {
        tables,
        rally_times,
        holders,
    })
}

/// `records` put in the stores. A record that does not fit the game's tables is refused, with
/// the stores as they were.
fn restore(o: Owners<'static>, records: &Snapshot) -> Result<(), BadInput> {
    const WRONG: BadInput =
        BadInput("records kept in var/mods/records.toml do not fit the game's tables");
    for (bytes, n) in records.tables.iter().zip(FILE_TABLES) {
        if o.saves.best_tables.typed(n).bytes()?.len() != bytes.len() {
            return Err(WRONG);
        }
    }
    if records.rally_times.len() != RALLY_TIMES_LEN || records.holders.len() != holder_count(o) {
        return Err(WRONG);
    }
    for (bytes, n) in records.tables.iter().zip(FILE_TABLES) {
        o.saves.best_tables.typed(n).set_bytes(bytes)?;
    }
    let each = RALLY_TIMES_LEN / o.saves.rally_times.rallies.len();
    for (rally, bytes) in records.rally_times.chunks(each).enumerate() {
        o.saves.rally_times.set_table_bytes(rally, bytes);
    }
    // The tables are read before the tables' store is borrowed to write: reading them borrows it.
    let record_tables = o.system.records().stage_tables().made_up_tables();
    let mut stages = o.system.records().stage_tables_mut();
    let mut words = records.holders.iter();
    for table in record_tables {
        for record in table.rows_mut(&mut stages)? {
            for w in HOLDER_WORDS {
                record.set_word(w, *words.next().ok_or(WRONG)?);
            }
        }
    }
    Ok(())
}

/// The stores made empty, then filled as the game fills its own at its first run: a set of mods
/// that was never played starts as the game does.
fn make_up(o: Owners<'static>) -> Result<(), Refused> {
    let mut blank = capture(o)?;
    for table in &mut blank.tables {
        table.fill(0);
    }
    blank.rally_times.fill(0);
    blank.holders.fill(0);
    restore(o, &blank)?;
    crate::saves::make_up_records::make_up_best_times(o)?;
    crate::saves::make_up_records::make_up_stage_records(o)
}

fn of_file(set: &PlaySet, records: &Snapshot) -> GameRecords {
    GameRecords {
        set: set.clone(),
        tables: records.tables.clone(),
        rally_times: records.rally_times.clone(),
        holders: records.holders.clone(),
    }
}

fn from_file(records: &GameRecords) -> Snapshot {
    Snapshot {
        tables: records.tables.clone(),
        rally_times: records.rally_times.clone(),
        holders: records.holders.clone(),
    }
}

/// The records of `wanted` in the stores, in the place of those of the set they hold now (which
/// `save` has written already when it is a set of mods): the game's own for no mods, the file's for
/// a set it has, made up for a new one. Nothing when the stores hold them already.
pub fn enter(o: Owners<'static>, wanted: &PlaySet) -> Result<(), Refused> {
    use rc2k_core::saves::records_aside::{Aside, on_switch};
    let (step, back) = {
        let mut guard = held();
        let h = guard.get_or_insert_with(|| Held {
            active: PlaySet::default(),
            game: None,
        });
        if h.active == *wanted {
            return Ok(());
        }
        let step = on_switch(h.active.is_vanilla(), wanted.is_vanilla());
        // Only the way back takes the game's records out; between two sets of mods they stay.
        let back = match step {
            Some(Aside::BringBack) => h.game.take(),
            _ => None,
        };
        (step, back)
    };
    if step == Some(Aside::KeepAside) {
        let game = capture(o)?;
        if let Some(h) = held().as_mut() {
            h.game = Some(game);
        }
    }
    if wanted.is_vanilla() {
        let Some(game) = back else {
            return Err(BadInput("the game's own records were not kept aside").into());
        };
        // Records that are refused leave the stores as they were: the game's stay aside.
        if let Err(e) = restore(o, &game) {
            if let Some(h) = held().as_mut() {
                h.game = Some(game);
            }
            return Err(e.into());
        }
    } else {
        let file = crate::saves::mod_records::read_file()?;
        match file.game_of(wanted) {
            Some(records) => restore(o, &from_file(records))?,
            None => {
                crate::program_log::log(&format!(
                    "mods: no records of the game's own stages for the mods {wanted} as they are now: made up"
                ));
                make_up(o)?;
            }
        }
    }
    if let Some(h) = held().as_mut() {
        h.active = wanted.clone();
    }
    Ok(())
}

/// The stores' records as the set in force keeps them, for the file; none while the game's own are
/// in the stores.
pub fn to_keep(o: Owners<'static>) -> Result<Option<GameRecords>, Refused> {
    let set = active();
    if set.is_vanilla() {
        return Ok(None);
    }
    Ok(Some(of_file(&set, &capture(o)?)))
}

/// `write` run with the game's own records in the stores, as everything that writes the game's own
/// files must do it: while a set of mods is in force the stores hold the set's, which are not for
/// those files. What `write` changes in the game's records stays with the game's own.
pub fn as_the_game<T>(
    o: Owners<'static>,
    write: impl FnOnce() -> Result<T, Refused>,
) -> Result<T, Refused> {
    let aside = held()
        .as_ref()
        .filter(|h| !h.active.is_vanilla())
        .and_then(|h| h.game.clone());
    let Some(game) = aside else {
        return write();
    };
    // A write inside a write finds the game's records in the stores already.
    if AS_THE_GAME.swap(true, Ordering::Relaxed) {
        return write();
    }
    let result = capture(o).map_err(Refused::from).and_then(|set| {
        restore(o, &game)?;
        let result = write();
        // The game's records as the write left them, then the set's again.
        let game = capture(o);
        let back = restore(o, &set);
        if let Ok(game) = game
            && let Some(h) = held().as_mut()
        {
            h.game = Some(game);
        }
        back?;
        result
    });
    AS_THE_GAME.store(false, Ordering::Relaxed);
    result
}
