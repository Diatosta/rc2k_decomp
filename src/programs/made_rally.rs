//! The rally made for a race from a program's own list of stages (`CourseRef::Stages`, a stage by
//! its number that no rally of the stage choice lists, and the stages a mod's course builder makes
//! a course of, `CourseRef::Source`): a table of the mods' rallies' kind, after theirs, that is
//! there from the pick to the end of the run. No menu lists it, it is in no file, and its times
//! enter no records: its best-times slots are made-up ones each run, as those of a rally nobody
//! has driven, and nothing saves them. A course's rally is one drive, as a rally file with a
//! `[course]` is: its one stage is the course, which the race finds through the table as it
//! finds any mod rally's course.

use crate::mods::{ModRally, ModStage, RallyStage};
use crate::owners::Owners;
use crate::records::stages_store::{RecordRef, RecordTable};
use rc2k_core::mods::fingerprint::Fingerprint;
use rc2k_core::mods::id::{ContentId, ModId};
use rc2k_core::mods::rally::{Place, STAGES};
use rc2k_core::programs::race_setup::{MadeRally, made_rally};
use std::sync::Mutex;

/// The made rally's name, as the game's texts are (Windows-1252), while there is one.
static NAME: Mutex<Option<Vec<u8>>> = Mutex::new(None);

fn name() -> std::sync::MutexGuard<'static, Option<Vec<u8>>> {
    NAME.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The text of the made rally's name (`strings::own::MOD_MADE_RALLY_NAME`); nothing when there
/// is no made rally.
pub(crate) fn name_text() -> Vec<u8> {
    name().clone().unwrap_or_default()
}

/// The names of the made rally's stages that are a mod's own (none for a stage of the game's),
/// by their place in it, while there is one.
static STAGE_NAMES: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());

/// The name of the made rally's stage `n` (from 0), if it is a stage of a mod's.
pub(crate) fn stage_name(n: usize) -> Option<String> {
    STAGE_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(n)
        .cloned()
        .flatten()
}

/// `text` in the game's letters; a letter its fonts have not is a question mark.
fn game_letters(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            rc2k_core::strings::letters::installed()
                .typed(c)
                .unwrap_or(b'?')
        })
        .collect()
}

/// The stage `stage` of a rally as it is driven: a stage of the game on its own track, a stage
/// of a mod (one of `mod_stages`) on the track it is made from.
fn driven(
    stage: &rc2k_core::mods::rally::Stage,
    mod_stages: &[ModStage],
) -> Result<RallyStage, String> {
    let (track, mod_stage) = match &stage.place {
        Place::Game { track, .. } => (*track, None),
        Place::Mod(id) => {
            let found = mod_stages
                .iter()
                .find(|s| s.content_id == *id)
                .ok_or_else(|| format!("the stage {id} is no longer in force"))?;
            (found.def.base_track, Some(found.clone()))
        }
    };
    Ok(RallyStage {
        track,
        direction: stage.direction,
        mod_stage,
    })
}

/// The rally `made` describes gets its table and its made-up records, for the race the program
/// of mod `mod_id` (named `mod_name`, which is the rally's name) asked for. Refused, in words: a
/// stage that is not there, a course program that is not the course builder of a mod in force, a
/// table that is not at the place the description was checked for (the mods in force changed in
/// between), and records the game could not make up.
pub(crate) fn install(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    made: &MadeRally,
) -> Result<(), String> {
    let mod_stages = crate::mods::menu_stages();
    let ids: Vec<ContentId> = mod_stages.iter().map(|s| s.content_id.clone()).collect();
    let owner = ModId::new(mod_id).map_err(|e| format!("the mod's id {mod_id:?}: {}", e.0))?;
    let rally = made_rally(mod_name, &owner, made, &ids)?;
    // The builder must be there now; the race takes it again when it loads the course.
    if let Some(course) = &rally.course {
        crate::mods::course_builder(course.mod_id.as_str())
            .map_err(|why| format!("the course builder of the mod {}: {why}", course.mod_id))?;
    }
    let listed = rally
        .stages
        .iter()
        .map(|stage| driven(stage, &mod_stages))
        .collect::<Result<Vec<_>, _>>()?;
    // The table has six stages, as the game's: a shorter rally repeats its last (never shown,
    // and a course's rally shows its first alone).
    let last = listed.len() - 1;
    let rally = ModRally {
        id: rally.content_id(&owner),
        // No records are kept of it, so it has no race to tell apart.
        fingerprint: Fingerprint(0),
        stages: std::array::from_fn::<_, STAGES, _>(|n| listed[n.min(last)].clone()),
        // A course is built from every stage of the list, as from a rally file's.
        course_stages: if rally.course.is_some() {
            vec![listed]
        } else {
            Vec::new()
        },
        rally,
    };
    *STAGE_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = rally
        .stages
        .iter()
        .map(|stage| Some(stage.mod_stage.as_ref()?.def.name.clone()))
        .collect();
    let stages = o.system.records().stage_tables();
    let place = stages.install_made_rally(rally);
    drop(stages);
    *name() = Some(game_letters(mod_name));
    if place != made.table as usize {
        remove(o);
        return Err(format!(
            "the rallies of the mods in force changed while the race was asked for ({place} now, {} then)",
            made.table
        ));
    }
    if let Err(e) = crate::saves::mod_records::set_up_made(o, place) {
        remove(o);
        return Err(format!(
            "the made rally's records could not be made up ({e:?})"
        ));
    }
    crate::program_log::log(&format!(
        "mods: {mod_id}: a rally made of the stages {:?}{} (table {place} of the mods' rallies)",
        made.stages
            .iter()
            .map(|s| (s.place, s.backwards))
            .collect::<Vec<_>>(),
        made.course.as_ref().map_or(String::new(), |c| format!(
            ", one course built by {} with {:?}",
            c.program, c.args
        ))
    ));
    Ok(())
}

/// The course of the made rally, when it is one a course builder makes, is built now (or read
/// from the kept build) while the player is told, as the stage page builds a course it has no
/// build of: a builder that fails, or that the player stops, refuses the race before it starts.
/// The race then reads the kept build. `Ok(Err(why))`: the build was refused,
/// in words; `Err`: the game cannot go on.
pub(crate) fn build_course(
    o: Owners<'static>,
) -> Result<Result<(), String>, crate::errors::Refused> {
    let Some(k) = o.system.records().stage_tables().made_rally() else {
        return Ok(Ok(()));
    };
    // The made rally's one stage, in the stage choice's first set.
    let record = RecordRef {
        table: RecordTable::Mod(k),
        index: 1,
    };
    match crate::menu::route_page::build_for(o, record, 0) {
        Ok(()) => Ok(Ok(())),
        Err(crate::errors::Refused::Recoverable(crate::errors::Recover(why))) => {
            Ok(Err(why.to_owned()))
        }
        Err(other) => Err(other),
    }
}

/// The made rally is taken away, if there is one: its race is over or was not started.
pub(crate) fn remove(o: Owners<'static>) {
    o.system.records().stage_tables().remove_made_rally();
    *name() = None;
    STAGE_NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_spelt_in_the_games_letters() {
        assert_eq!(game_letters("Race probe"), b"Race probe");
        assert_eq!(game_letters("M\u{e9}gane \u{4e2d}"), b"M\xe9gane ?");
    }
}
