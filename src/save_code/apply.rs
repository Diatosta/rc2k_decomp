//! A state read from a code, written into the game the way the game itself saves: the best
//! times into the tables and `var\hst.dat` (the rally times and stage records, which the game
//! keeps with its options, ranked in and saved with the options as they are), the set-ups and
//! saved games into their files, which the game reads again. The settings are never changed.
//!
//! `plan` makes everything and writes nothing; the question is asked on what it holds, and
//! only a yes goes on to `commit`.

use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::write_file::{Written, write_file_from};
use crate::owners::Owners;
use crate::save_code::gather;
use crate::saves::owner::SAVEGAME_TEMPLATE;
use crate::service::read_setup_slot::SETUP_TEMPLATE;
use rc2k_core::options::Options;
use rc2k_core::saves::code::best;
use rc2k_core::saves::code::{CodeError, PlayerState, Summary};
use rc2k_core::saves::kept;

/// What can stop an import before anything is written.
#[derive(Debug)]
pub enum Problem {
    Code(CodeError),
    Game(&'static str),
}

impl From<CodeError> for Problem {
    fn from(e: CodeError) -> Self {
        Self::Code(e)
    }
}

impl From<Refused> for Problem {
    fn from(_: Refused) -> Self {
        Self::Game("the game's own state could not be read")
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Code(e) => e.fmt(f),
            Self::Game(why) => f.write_str(why),
        }
    }
}

/// An import ready to be written.
pub struct Plan {
    options: Option<Options>,
    tables: Option<[Vec<u8>; 6]>,
    state: PlayerState,
    /// What the code holds and what is here now, for the question.
    pub code: Summary,
    pub now: Summary,
}

/// Everything the state would change, worked out and checked; nothing is written.
pub fn plan(o: Owners<'static>, state: PlayerState) -> Result<Plan, Problem> {
    // A code's records are merged with the game's own, whatever mods are in force.
    crate::saves::game_records::as_the_game(o, || Ok(plan_stores(o, state)))?
}

fn plan_stores(o: Owners<'static>, state: PlayerState) -> Result<Plan, Problem> {
    let mut now = gather::gather(o)?.summary();
    // What a code's games would replace: the games saved with mods too, which no code carries.
    let own_games = gather::own_games()?;
    now.games = now
        .games
        .map(|games| rc2k_core::saves::code::with_own_games(games, own_games));
    let mut options = None;
    let mut tables = None;
    if let Some(times) = &state.best {
        let names = gather::driver_names(o)?;
        let Some(mut mine) = gather::current_tables(o)? else {
            return Err(Problem::Game("the best times are not loaded"));
        };
        best::merge(&mut mine, &times.real, &names)?;
        tables = Some(mine);
        let mut theirs = crate::saves::options_state::capture(o)?;
        {
            let records = &mut theirs.records;
            let mut rallies: Vec<&mut [u8]> = records
                .rallies
                .iter_mut()
                .map(|b| b.0.as_mut_slice())
                .collect();
            best::merge_rallies(&mut rallies, &times.rallies, &names)?;
            let mut events: Vec<&mut [u8]> = records
                .events
                .iter_mut()
                .map(|b| b.0.as_mut_slice())
                .collect();
            best::merge_records(&mut records.championship.0, &mut events, &times.records);
            if let Some((name, time)) = times.tyre_change {
                records.tyre_change_holder.0 = name.to_vec();
                records.tyre_change_time = time;
            }
        }
        options = Some(theirs);
    }
    // The options pass through only to keep the rally times and stage records; the settings in
    // them are the ones the game has.
    let code = state.summary();
    Ok(Plan {
        options,
        tables,
        state,
        code,
        now,
    })
}

fn now_packed() -> u32 {
    crate::clock::packed_local_time::packed_local_time()
}

/// Writes the plan: the options as the options pages save them, the best times' file, the
/// set-up and saved game files, then the lists of their names read again.
pub fn commit(o: Owners<'static>, plan: Plan) -> Result<(), Refused> {
    // A code's records are the game's own, whatever mods are in force.
    crate::saves::game_records::as_the_game(o, || commit_stores(o, plan))
}

fn commit_stores(o: Owners<'static>, plan: Plan) -> Result<(), Refused> {
    if let Some(options) = &plan.options {
        crate::saves::options_files::apply_and_save(o, options)?;
    }
    if let Some(tables) = &plan.tables {
        for (bytes, n) in tables.iter().zip(gather::FILE_TABLES) {
            o.saves.best_tables.typed(n).set_bytes(bytes)?;
        }
        if !crate::saves::save_best_times::in_game(o)?.is_written() {
            return Err(BadInput("the best times file could not be written").into());
        }
    }
    let time = now_packed();
    if let Some(setups) = &plan.state.setups {
        for s in setups {
            let path = numbered_path_bytes(SETUP_TEMPLATE, u32::from(s.slot))?;
            let file = kept::setup_file(time, &s.name, s.values);
            if write_file_from(&path[..], &file)? == Written::Failed {
                return Err(BadInput("a set-up file could not be written").into());
            }
            crate::service::read_setup_slot::read_setup_slot(&o.data.service, u32::from(s.slot))?;
        }
    }
    if let Some(games) = &plan.state.games {
        for g in games {
            let path = numbered_path_bytes(SAVEGAME_TEMPLATE, u32::from(g.slot))?;
            let mut file = vec![0u8; 0x8000];
            file[..0x30].copy_from_slice(&kept::slot_head(
                kept::SAVEGAME,
                kept::SAVEGAME_VERSION,
                time,
                &g.name,
            ));
            file[0x30..0x30 + g.state.len()].copy_from_slice(&g.state);
            if write_file_from(&path[..], &file)? == Written::Failed {
                return Err(BadInput("a saved game file could not be written").into());
            }
            // The slot's own-format file would be read in its place.
            crate::files::directories::delete_file(&crate::files::host_path(
                &crate::saves::read_savegame_slot::own_path(&path),
            ));
            crate::saves::read_savegame_slot::read_savegame_slot_in(o.saves, u32::from(g.slot))?;
        }
    }
    Ok(())
}
