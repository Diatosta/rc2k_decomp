//! The look a program gives its race in place of the stage's own (`rc2k_program::action::Look`),
//! read into a stage's preferences: once when the race is asked for, and again from a replay's
//! record when the replay is opened, so that the race and its replay run in the same look. The
//! race's sections (`race::sections`) lay it over the course's own look.
//!
//! A stage's look is its preferences as a race of it reads them: the game's two files of the stage
//! (the mods' files in force before the game's own), and for a stage of a mod its own file laid
//! over its base stage's. A look file is a file of the asking mod's `programs/` folder in the same
//! form; the replay keeps its fingerprint and refuses to play once the file has changed.

use rc2k_core::content::registry::MOD_STAGE_FIRST;
use rc2k_core::mods::fingerprint;
use rc2k_core::mods::sections::LOOK_ENDING;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::interface::draw::is_own_file;
use rc2k_core::programs::race_setup::LookRecord;
use rc2k_core::race::stage_files::{PREFS_SIZE, StagePrefsFile};
use rc2k_program::action::Look;
use std::sync::Arc;

/// A look read: what a replay names it by, and the stage preferences it is (`PREFS_SIZE` bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GivenLook {
    pub record: LookRecord,
    pub prefs: Arc<Vec<u8>>,
}

/// The look `look` that a program of the mod `owner` asks for, read with the mods of the menus.
/// Refused, in words: a stage that is not there or whose files do not read, a file the mod does
/// not have or that is not a stage's preferences.
pub(crate) fn read_asked(look: &Look, owner: &str) -> Result<GivenLook, String> {
    match look {
        Look::OfStage(place) => Ok(GivenLook {
            record: LookRecord::OfStage(*place),
            prefs: Arc::new(stage_look(*place, &crate::mods::menu_stages())?),
        }),
        Look::File(path) => {
            let bytes = look_file(owner, path)?;
            Ok(GivenLook {
                record: LookRecord::File {
                    mod_id: owner.to_owned(),
                    path: path.clone(),
                    hash: fingerprint::of_file(&bytes).0,
                },
                prefs: Arc::new(bytes),
            })
        }
    }
}

/// The look a replay's record names, read with the replay's mods in force. Refused, in words, as
/// `read_asked`, and for a file that is not the one the race read (its fingerprint differs).
pub(crate) fn read_recorded(record: &LookRecord) -> Result<GivenLook, String> {
    let prefs = match record {
        LookRecord::OfStage(place) => stage_look(*place, &crate::mods::stages())?,
        LookRecord::File { mod_id, path, hash } => {
            let bytes = look_file(mod_id, path)?;
            if fingerprint::of_file(&bytes).0 != *hash {
                return Err(format!(
                    "its race's look, the file {path} of the mod {mod_id}, has changed since the race was run"
                ));
            }
            bytes
        }
    };
    Ok(GivenLook {
        record: record.clone(),
        prefs: Arc::new(prefs),
    })
}

/// The preferences of the stage numbered `place` (a course of the game, or `MOD_STAGE_FIRST` and
/// on for the stages `mod_stages` of the mods), as a race of it reads them.
fn stage_look(place: u32, mod_stages: &[crate::mods::ModStage]) -> Result<Vec<u8>, String> {
    let not_there = || format!("the stage {place}, whose look the race asks for, is not there");
    let (course, own) = if place >= MOD_STAGE_FIRST {
        let stage = mod_stages
            .get((place - MOD_STAGE_FIRST) as usize)
            .ok_or_else(not_there)?;
        let own = stage
            .has_prefs
            .then(|| {
                crate::mods::stage_redirect::Selected::of(stage)
                    .read_file(rc2k_core::mods::stage::PREFS)
            })
            .transpose()
            .map_err(|why| format!("the look of the stage {}: {why}", stage.content_id))?;
        (stage.def.base_course, own)
    } else if rc2k_core::mods::rally::COURSES.contains(&place) {
        (place, None)
    } else {
        return Err(not_there());
    };
    let mut prefs = StagePrefsFile::from_held(&[0; PREFS_SIZE])
        .map_err(|_| "a stage's preferences cannot be made".to_owned())?;
    for folder in ["files/levels", "srclvls"] {
        let key = format!("{folder}/level{course:02}/localdat");
        match crate::programs::game_files::GameFiles.load(&key, PREFS_SIZE as u64) {
            Ok(file) => prefs.overlay(&file),
            // A stage need not have both files.
            Err(FileError::NotFound) => {}
            Err(FileError::TooBig) => {
                return Err(format!(
                    "the look of the stage {place}: {key} is larger than a stage's settings"
                ));
            }
            Err(FileError::Failed(why)) => {
                return Err(format!("the look of the stage {place}: {key}: {why}"));
            }
        }
    }
    if let Some(own) = own {
        prefs.overlay(&own);
    }
    prefs.tweak_stage(course);
    Ok(prefs.bytes().to_vec())
}

/// The look file `path` of the mod `mod_id` (in force): a `.look` file of its `programs/` folder of
/// a stage's preferences' size.
fn look_file(mod_id: &str, path: &str) -> Result<Vec<u8>, String> {
    // A replay's record is read from a file: its path is checked as a program's answer is.
    if !is_own_file(path, &[LOOK_ENDING]) {
        return Err(format!(
            "its look {path:?} is not a {LOOK_ENDING} file of a mod's programs/ folder"
        ));
    }
    let bytes = crate::mods::own_file(mod_id, path, PREFS_SIZE as u64)
        .map_err(|why| format!("the look {path} of the mod {mod_id}: {why}"))?
        .ok_or_else(|| format!("the mod {mod_id} has no look file {path}"))?;
    if bytes.len() != PREFS_SIZE {
        return Err(format!(
            "the look {path} of the mod {mod_id} is {} bytes, not the {PREFS_SIZE} of a stage's settings",
            bytes.len()
        ));
    }
    Ok(bytes)
}
