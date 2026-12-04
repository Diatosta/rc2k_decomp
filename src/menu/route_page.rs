//! The map the stage page shows of a stage whose course a program built: the course's own map
//! (`rc2k_core::programs::route_picture`), made from the kept build of the course when there is
//! one (nothing is built for the page: a course not yet built shows its first stage's own map
//! and markers), and kept until the program builds another course (which may be this one, edited).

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

/// The map picture of the stage `record`, driven in stage group `group`, when its course is one a
/// program built and the build is kept.
pub fn picture_of(
    stages: &StageTables,
    record: RecordRef,
    group: u32,
) -> Option<Arc<RoutePicture>> {
    let chosen = stages.mod_course_of(record, group).ok().flatten()?;
    let key = chosen.course_key();
    let builds = crate::race::program_course::builds();
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = made.iter().position(|(kept, _, _)| *kept == key);
    if let Some(at) = known {
        let (_, picture, then) = &made[at];
        if *then == builds {
            return picture.clone();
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
    picture
}
