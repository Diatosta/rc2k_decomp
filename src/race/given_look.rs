//! The look a program gives its race in place of the stage's own (`rc2k_program::action::Look`),
//! read into a stage's preferences: once when the race is asked for, and again from a replay's
//! record when the replay is opened, so that the race and its replay run in the same look. The
//! race's sections (`race::sections`) lay it over the course's own look.
//!
//! A stage's look is its preferences as a race of it reads them: the game's two files of the stage
//! (the mods' files in force before the game's own), and for a stage of a mod its own file laid
//! over its base stage's. A look file is a file of the asking mod's `programs/` folder in the same
//! form; the replay keeps its fingerprint and refuses to play once the file has changed.
//!
//! A stage of a mod's rally may be given a look and a rain or snow by the rally's file: they are
//! read here the same way, the rally's mod in the place of the program's (`read_rally_stage`), and
//! said in words on the stage page (`page_words`), as a program's are.

use crate::mods::stage_redirect::RallyConditions;
use rc2k_core::content::registry::MOD_STAGE_FIRST;
use rc2k_core::mods::fingerprint;
use rc2k_core::mods::sections::LOOK_ENDING;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::interface::draw::is_own_file;
use rc2k_core::programs::race_setup::{FallRecord, LookRecord};
use rc2k_core::race::look_words::LookWords;
use rc2k_core::race::stage_files::{PREFS_SIZE, StagePrefsFile};
use rc2k_program::action::Look;
use std::sync::{Arc, Mutex};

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
    stage_prefs(place, course, own)
}

/// The preferences of the game's stage `course` as a race of it reads them, with a mod stage's own
/// `own` laid over them; `place` names the stage in a refusal.
fn stage_prefs(place: u32, course: u32, own: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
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

/// The look and the rain or snow a stage of a mod's rally is given, read for its race.
pub(crate) struct GivenStage {
    /// The look read; none: the stage's own.
    pub look: Option<GivenLook>,
    pub fall: Option<FallRecord>,
}

/// The look and the rain or snow `given` names, read as a program's race's are (`read_asked`):
/// a look file is one of the rally's mod. Refused, in words, as `read_asked`.
pub(crate) fn read_rally_stage(given: &RallyConditions) -> Result<GivenStage, String> {
    Ok(GivenStage {
        look: given
            .conditions
            .look
            .as_ref()
            .map(|look| read_asked(look, &given.mod_id))
            .transpose()?,
        fall: given.conditions.fall,
    })
}

/// A stage the stage page shows, as far as its look goes: a stage of a mod's rally (the rally, the
/// stage's place in it and what the rally gives it, if anything) or one of the game's own.
pub(crate) enum PageStage<'a> {
    Rally {
        rally: &'a crate::mods::ModRally,
        n: usize,
        given: Option<RallyConditions>,
    },
    Game {
        course: u32,
    },
}

/// What the stage page says of a stage run in a look or a rain or snow given in place of its own:
/// by the program whose race waits or runs (`program`, its look read and its fall), else by the
/// stage's rally. The look is the program's, else the rally's, else the stage's own; the fall the
/// program's, else the rally's, else the look's. None when nothing is given, or when a look cannot
/// be read (the race then refuses with the reason).
pub(crate) fn page_words(
    stage: &PageStage<'_>,
    program: Option<crate::programs::race_setup::Conditions>,
) -> Option<LookWords> {
    let rally_given = match stage {
        PageStage::Rally { given, .. } => given.as_ref(),
        PageStage::Game { .. } => None,
    };
    if program.is_none() && rally_given.is_none() {
        return None;
    }
    let (program_look, program_fall) = program.map_or((None, None), |p| (p.look, p.fall));
    let rally_fall = rally_given
        .and_then(|given| given.conditions.fall)
        .map(FallRecord::engine_fall);
    let prefs = match program_look {
        Some(prefs) => prefs,
        None => look_of(stage)?,
    };
    Some(LookWords::of(&prefs, program_fall.or(rally_fall)))
}

/// The look `stage` is run in when no program gives one: what its rally gives it, else its own.
/// Read once for each stage (a rally's by its id, its mod's fingerprint, which covers the mod's
/// look files and the mods that change the game's play, and the place; a game stage's by its
/// number and those mods), as the page is drawn many times.
fn look_of(stage: &PageStage<'_>) -> Option<Arc<Vec<u8>>> {
    /// A stage's key and its look, or none when it could not be read.
    type Read = (String, Option<Arc<Vec<u8>>>);
    static READ: Mutex<Vec<Read>> = Mutex::new(Vec::new());
    let key = match stage {
        PageStage::Rally { rally, n, .. } => {
            format!("{} {:016x} {n}", rally.id, rally.fingerprint.0)
        }
        // The mods that change the game's own stages are in the key: their files are its look.
        PageStage::Game { course } => format!(
            "game {course} {}",
            crate::mods::play_set().to_names().join(" ")
        ),
    };
    let mut read = READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, prefs)) = read.iter().find(|(k, _)| *k == key) {
        return prefs.clone();
    }
    let prefs = match stage {
        PageStage::Rally { rally, n, given } => {
            match given
                .as_ref()
                .and_then(|g| Some((g.conditions.look.as_ref()?, g)))
            {
                Some((look, given)) => read_asked(look, &given.mod_id).map(|look| look.prefs),
                None => rally
                    .stages
                    .get(*n)
                    .ok_or_else(|| "a rally's stage past its six".to_owned())
                    .and_then(own_look)
                    .map(Arc::new),
            }
        }
        PageStage::Game { course } => stage_look(*course, &[]).map(Arc::new),
    };
    let prefs = prefs
        .map_err(|why| {
            crate::program_log::log(&format!(
                "race::given_look: the look of the stage page's stage ({key}) cannot be read: {why}"
            ));
        })
        .ok();
    read.push((key, prefs.clone()));
    prefs
}

/// The look a stage of a mod's rally has of its own: the game's stage's, with a mod stage's own
/// settings laid over its base stage's.
fn own_look(stage: &crate::mods::RallyStage) -> Result<Vec<u8>, String> {
    let course = rc2k_core::mods::rally::COURSES
        .get(stage.track as usize)
        .copied()
        .ok_or("a rally's stage past the game's 36")?;
    let own = stage
        .mod_stage
        .as_ref()
        .filter(|made| made.has_prefs)
        .map(|made| {
            crate::mods::stage_redirect::Selected::of(made).read_file(rc2k_core::mods::stage::PREFS)
        })
        .transpose()?;
    stage_prefs(course, course, own)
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
