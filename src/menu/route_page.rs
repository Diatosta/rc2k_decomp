//! The map the stage page shows of a stage whose course a program builds: the course's own map
//! (`rc2k_core::programs::route_picture`), made from the build of the course, which the page asks
//! for when the stage is chosen (`build_for`: read from the kept build, or built there with a
//! notice) and kept until the program builds another course (which may be this one, edited).

use crate::records::stages_store::{RecordRef, StageTables};
use rc2k_core::programs::route_picture::{RoutePicture, render};
use std::sync::{Arc, Mutex};

/// The room the page gives its map: the size of the stages' map overlays.
pub const ROOM: (usize, usize) = (401, 502);
/// The most pictures kept (a rally of drives has six stages, each way, and a few rallies).
const KEPT: usize = 24;

/// What was found for a course (none: no kept build), and how many courses the program had built
/// then.
type Made = (String, Option<Arc<RoutePicture>>, u32);

static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());

/// Builds the course of the stage `record`, driven in stage group `group`, when it is one a program
/// builds and no build of it is kept, telling the player while it builds. Refused: the build was
/// stopped or failed.
pub fn build_for(
    o: crate::owners::Owners<'static>,
    record: RecordRef,
    group: u32,
) -> Result<(), crate::errors::Refused> {
    let stages = &*o.system.records().stage_tables();
    let Some(chosen) = stages.mod_course_of(record, group)? else {
        return Ok(());
    };
    // The page was shown before: its map is kept.
    if picture_of(stages, record, group)?.is_some() {
        return Ok(());
    }
    crate::race::program_course::build_for_page(o, &chosen, || {
        let edits = crate::race::program_course::edits_note(&chosen.stages, o.strings);
        crate::error_dialog::working_with(
            rc2k_core::strings::own::id::STAGE_PAGE_BUILDING,
            edits.as_deref().unwrap_or(""),
        );
    })
}

/// The menus' pictures read from the stages' menu pictures: a stage's key, and what was read (none:
/// no picture, or one that does not read).
type Read = (String, Option<Arc<RoutePicture>>);

static READ: Mutex<Vec<Read>> = Mutex::new(Vec::new());

/// The pictures read are forgotten (a stage's menu picture was written).
#[cfg(debug_ui)]
pub fn forget_menu_pictures() {
    READ.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

/// The menu picture of the stage of a mod `stage`, read from its folder in the mod and kept while
/// the mod is as it was.
fn menu_picture_of(stage: &crate::mods::ModStage) -> Option<Arc<RoutePicture>> {
    if !stage.has_menu_picture {
        return None;
    }
    let key = format!("{}#{:?}", stage.content_id, stage.fingerprint);
    let mut read = READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, picture)) = read.iter().find(|(kept, _)| *kept == key) {
        return picture.clone();
    }
    let picture = crate::mods::stage_redirect::Selected::of(stage)
        .menu_picture()
        .map(Arc::new);
    if read.len() == KEPT {
        read.remove(0);
    }
    read.push((key, picture.clone()));
    picture
}

/// The picture the stage page lays over its map of the country for the stage `record`, driven in
/// stage group `group`: the map of a course a program built, else the menu picture of a stage of a
/// mod that has one. None: the stage's own overlay is shown.
pub fn page_picture(
    stages: &StageTables,
    record: RecordRef,
    group: u32,
) -> Result<Option<Arc<RoutePicture>>, crate::errors::Recover> {
    if let Some(route) = picture_of(stages, record, group)? {
        return Ok(Some(route));
    }
    Ok(stages
        .mod_stage_of(record)
        .and_then(|stage| menu_picture_of(&stage)))
}

/// The map picture of the stage `record`, driven in stage group `group`, when its course is one a
/// program built and the build is kept. Refused when the course cannot be worked out (its rules
/// read settings the mod no longer has): the page is never shown without its map and no reason.
pub fn picture_of(
    stages: &StageTables,
    record: RecordRef,
    group: u32,
) -> Result<Option<Arc<RoutePicture>>, crate::errors::Recover> {
    let Some(chosen) = stages.mod_course_of(record, group)? else {
        return Ok(None);
    };
    let key = chosen.course_key();
    let builds = crate::race::program_course::builds();
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = made.iter().position(|(kept, _, _)| *kept == key);
    if let Some(at) = known {
        let (_, picture, then) = &made[at];
        if *then == builds {
            return Ok(picture.clone());
        }
    }
    let picture = crate::race::program_course::kept_map(&chosen)
        .and_then(|map| render(&map, ROOM))
        .map(Arc::new);
    if picture.is_some() {
        crate::program_log::log(&format!(
            "menu::route_page: the map of {} stage {} made from the kept build",
            chosen.rally,
            chosen.drive + 1
        ));
    }
    match known {
        Some(at) => made[at] = (key, picture.clone(), builds),
        None => {
            if made.len() == KEPT {
                made.remove(0);
            }
            made.push((key, picture.clone(), builds));
        }
    }
    Ok(picture)
}
