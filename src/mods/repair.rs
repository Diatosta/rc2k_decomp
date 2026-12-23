//! The refused mods as the stage editor reads them, to be put right: what is wrong with each
//! (`rc2k_core::mods::repair`) and the stages it can open. Nothing else in the game asks this: a
//! refused mod's stages are in no list of stages, no race and no records.
//!
//! A refused mod's folder is read again for its faults when they are first asked for (the mods' scan
//! keeps the first alone), and they are kept until the mods are read again.

use super::stage_redirect::Selected;
use rc2k_core::mods::id::{ContentId, ModId};
use rc2k_core::mods::overlay::mod_path;
use rc2k_core::mods::repair::{Fault, Place, Told};
use rc2k_core::mods::stage;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What was found of each refused mod asked for, by its id, with the refusal it was found for.
static FOUND: Mutex<BTreeMap<String, (String, Arc<Told>)>> = Mutex::new(BTreeMap::new());

fn found() -> std::sync::MutexGuard<'static, BTreeMap<String, (String, Arc<Told>)>> {
    FOUND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The mods were read again: what was found of them before is of files that may have changed.
pub(super) fn forget() {
    found().clear();
}

/// What is wrong with the mod `id` of the player's `mods` folder: none for one that is not there or
/// not refused. A mod that is right by itself but cannot be in force with the others has its one
/// reason, which is nothing of its files.
pub fn of(id: &str) -> Option<Arc<Told>> {
    let why = match super::refusal_of(id)? {
        super::Refusal::OwnFiles(why) => why,
        super::Refusal::AmongOthers(why) => {
            return Some(Arc::new(Told::default().refused_for(&why)));
        }
    };
    if let Some((_, told)) = found().get(id).filter(|(of, _)| *of == why) {
        return Some(told.clone());
    }
    let told = Arc::new(match read(id) {
        Ok(None) => Told::default().refused_for(&why),
        Ok(Some(told)) => told,
        Err(unread) => Told::default().refused_for(&unread),
    });
    found().insert(id.to_owned(), (why, told.clone()));
    Some(told)
}

/// The mod `id` read from its folder now: what is wrong with it, or none when the game takes it. It
/// reads every file that decides play, so it may be asked from a thread of its own. The reason
/// when the mods' folder cannot be read.
pub fn read(id: &str) -> Result<Option<Told>, String> {
    let (root, base_len) = super::mods_root()?;
    Ok(super::scan::faults(&root, id, base_len))
}

/// A stage of a refused mod the player is offered to open in the stage editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToRepair {
    pub mod_id: String,
    /// The stage's folder name.
    pub stage: String,
    /// The name to list it by: its own, or its folder's when its own is what is wrong.
    pub shown: String,
}

/// The stages of the refused mod `id` that are offered.
pub fn offered(id: &str) -> Vec<ToRepair> {
    let Some(told) = of(id) else {
        return Vec::new();
    };
    told.offered()
        .into_iter()
        .filter_map(|stage| {
            let written = stage.read.as_ref().ok()?;
            let name_is_wrong = told
                .faults
                .iter()
                .any(|f| f.place == Place::Name && f.stage.as_deref() == Some(&stage.id));
            Some(ToRepair {
                mod_id: id.to_owned(),
                stage: stage.id.clone(),
                shown: if name_is_wrong {
                    stage.id.clone()
                } else {
                    written.def.name.clone()
                },
            })
        })
        .collect()
}

/// The stages offered of every refused mod, in the order of the mods' page.
pub fn all_offered() -> Vec<ToRepair> {
    super::rows()
        .into_iter()
        .filter(|row| matches!(row.status, super::Status::Refused(_)))
        .flat_map(|row| offered(&row.id))
        .collect()
}

/// A stage of a refused mod as the editor opens it.
pub struct Opened {
    /// The stage for the load: its course, settings and pictures are the mod's files. Sections and
    /// pace notes with a fault are not among them (the editor reads those itself).
    pub selected: Selected,
    pub written: stage::Written,
    pub told: Arc<Told>,
}

/// The stage `name` of the refused mod `id`, to be opened: the reason when it cannot be.
pub fn open(id: &str, name: &str) -> Result<Opened, String> {
    let told = of(id).ok_or_else(|| format!("the mod {id} is not refused (any more)"))?;
    let written = told
        .stages
        .iter()
        .find(|stage| stage.id == name)
        .ok_or_else(|| format!("the mod {id} has no stage {name}"))?
        .read
        .clone()?;
    let mod_id = ModId::new(id).map_err(|e| e.to_string())?;
    let content_id = ContentId::new(mod_id, name).map_err(|e| e.to_string())?;
    let (root, _) = super::mods_root()?;
    let folder = root.join(id).join("stages").join(name);
    let faulty = |wanted: fn(&Place) -> bool| {
        told.faults
            .iter()
            .any(|f| f.stage.as_deref() == Some(name) && wanted(&f.place))
    };
    let sections = faulty(|p| matches!(p, Place::Sections { .. }));
    let notes = faulty(|p| *p == Place::PaceNotes);
    let holds = |file: &str| {
        folder.join(file).is_file()
            && !(sections && file == rc2k_core::mods::sections::FILE)
            && !(notes && file == rc2k_core::race::pace_file::FILE)
    };
    Ok(Opened {
        selected: Selected::made(
            content_id,
            written.def.clone(),
            &mod_path("", id, false),
            &holds,
            &[],
        ),
        written,
        told,
    })
}

/// The first of `faults` in a line, with how many more there are.
pub fn in_a_line(faults: &[Fault]) -> String {
    match faults {
        [] => String::new(),
        [only] => only.why.clone(),
        [first, more @ ..] => format!("{} (and {} more)", first.why, more.len()),
    }
}
