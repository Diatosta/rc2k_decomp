//! The rally made for a race from a program's own list of stages (`CourseRef::Stages`, and a
//! stage by its number that no rally of the stage choice lists): a table of the mods' rallies'
//! kind, after theirs, that is there from the pick to the end of the run. No menu lists it, it is
//! in no file, and its times enter no records: its best-times slots are made-up ones each run,
//! as those of a rally nobody has driven, and nothing saves them.

use crate::mods::{ModRally, ModStage, RallyStage};
use crate::owners::Owners;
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

/// `text` in the game's letters; a letter its fonts have not is a question mark.
fn game_letters(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| rc2k_core::files::ansi::typed_byte(c).unwrap_or(b'?'))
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
/// stage that is not there, a table that is not at the place the description was checked for
/// (the mods in force changed in between), and records the game could not make up.
pub(crate) fn install(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    made: &MadeRally,
) -> Result<(), String> {
    let mod_stages = crate::mods::menu_stages();
    let ids: Vec<ContentId> = mod_stages.iter().map(|s| s.content_id.clone()).collect();
    let rally = made_rally(mod_name, made, &ids)?;
    let listed = rally
        .stages
        .iter()
        .map(|stage| driven(stage, &mod_stages))
        .collect::<Result<Vec<_>, _>>()?;
    let owner = ModId::new(mod_id).map_err(|e| format!("the mod's id {mod_id:?}: {}", e.0))?;
    // The table has six stages, as the game's: a shorter rally repeats its last (never shown).
    let last = listed.len() - 1;
    let rally = ModRally {
        id: rally.content_id(&owner),
        // No records are kept of it, so it has no race to tell apart.
        fingerprint: Fingerprint(0),
        stages: std::array::from_fn::<_, STAGES, _>(|n| listed[n.min(last)].clone()),
        course_stages: Vec::new(),
        rally,
    };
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
        "mods: {mod_id}: a rally made of the stages {:?} (table {place} of the mods' rallies)",
        made.stages
            .iter()
            .map(|s| (s.place, s.backwards))
            .collect::<Vec<_>>()
    ));
    Ok(())
}

/// The made rally is taken away, if there is one: its race is over or was not started.
pub(crate) fn remove(o: Owners<'static>) {
    o.system.records().stage_tables().remove_made_rally();
    *name() = None;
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
