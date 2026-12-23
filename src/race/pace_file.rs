//! A mod stage's own pace notes (`stages/<id>/pacenotes.toml`, `rc2k_core::race::pace_file`),
//! placed on the route being driven where the stage loads, just before the game makes its pace
//! notes' tables from the route's slots (`race::init_pace_notes`).
//!
//! When the stage being loaded is a mod's stage with the file, and the file lists the direction
//! driven, every slot of that route's checkpoints is written: the file's notes, nothing else. A
//! direction the file does not list, a stage without the file, a stage of the game and a course a
//! program built keep the course's own codes. Refused (back to the menus, the reason in the log): a
//! file the route cannot take, which the mod's check (`mods::assess`) refuses before a race can
//! begin, so only a course changed since (the stage editor's) meets it.

use crate::errors::{Recover, Refused};
use crate::race::owner::Race;
use rc2k_core::race::pace::SLOTS;
use rc2k_core::race::pace_file::{Direction, PaceFile, Route, place};

/// What the player is told when the stage's pace notes cannot be used (the reason is in the log).
const NOT_USABLE: Recover =
    Recover("The stage's pace notes cannot be used (see rc2k.log for the reason).");

/// Where a route marker keeps its kind: 2 for a timed place.
const CHECK: u32 = rc2k_core::stage_edit::check::CHECK as u32;

/// The mod stage's pace notes written into the slots of the route being driven, when it has them
/// for that direction.
pub(super) fn apply(race: &Race) -> Result<(), Refused> {
    if crate::race::program_course::is_active() {
        return Ok(());
    }
    let Some(stage) = crate::mods::stage_redirect::current()
        .filter(crate::mods::stage_redirect::Selected::has_pace_notes)
    else {
        return Ok(());
    };
    let id = &stage.def.id;
    let kind = race.shared.vars().line_face_kind;
    let Some(direction) = u8::try_from(kind).ok().and_then(Direction::of_marker_kind) else {
        return Ok(());
    };
    let refused = |why: String| {
        crate::program_log::log(&format!("race::pace_file: {why}"));
        NOT_USABLE
    };
    let text = stage
        .read_file(rc2k_core::race::pace_file::FILE)
        .map_err(|e| refused(format!("{id}: {e}")))?;
    let text = String::from_utf8(text).map_err(|_| {
        refused(format!(
            "{id}: {} is not text",
            rc2k_core::race::pace_file::FILE
        ))
    })?;
    let file = PaceFile::parse(id, &text).map_err(refused)?;
    let Some(notes) = file.notes(direction) else {
        return Ok(());
    };
    let (faces, route) = route_of(race)?;
    let codes = match place(notes, &route) {
        Ok(codes) => codes,
        // The stage editor loads the stage again after each Apply, with the notes as last saved: a
        // road made again (its start or finish moved) may leave a note past the route's new end.
        // The editor moves its notes with their road and checks them when the stage is saved (and
        // so before a test drive), so its load keeps the course's own codes meanwhile.
        // Notes the mods' check found do not fit the route are left out, as the mod's page says.
        Err(why)
            if stage
                .def
                .pace_notes_left_out
                .iter()
                .any(|k| k == direction.key()) =>
        {
            crate::program_log::log(&format!(
                "race::pace_file: {id} {}: left out (they do not fit the route): {why}",
                direction.key()
            ));
            return Ok(());
        }
        Err(why) if crate::editor::active() => {
            crate::program_log::log(&format!(
                "race::pace_file: {id} {}: the saved notes do not fit the course being edited, left out of this load: {why}",
                direction.key()
            ));
            return Ok(());
        }
        Err(why) => return Err(refused(format!("{id} {}: {why}", direction.key())).into()),
    };
    let offsets = crate::physics::figures::PACE_SLOT_OFFSETS;
    for (face, slots) in faces.iter().zip(&codes) {
        for (offset, code) in offsets.iter().zip(slots) {
            crate::race::course_places::write_face_field::<u8>(
                race.course.reads(),
                *face,
                *offset,
                *code,
            )?;
        }
    }
    crate::program_log::log(&format!(
        "race::pace_file: {id} {}: {} notes placed on {} checkpoints",
        direction.key(),
        notes.len(),
        faces.len()
    ));
    Ok(())
}

const _: () = assert!(crate::physics::figures::PACE_SLOT_OFFSETS.len() == SLOTS as usize);

/// The route being driven as the game holds it: each checkpoint's face, the distances along it and
/// its first timed checkpoint.
fn route_of(race: &Race) -> Result<(Vec<u32>, Route), Refused> {
    use crate::race::checkpoints_store::{distance_run_on, face_run_on};
    let count = race.shared.vars().checkpoint_count as usize;
    let table = race.checkpoints();
    let faces: Vec<u32> = (0..count).map(|k| face_run_on(table, k)).collect();
    let distances = (0..count).map(|k| distance_run_on(table, k)).collect();
    let mut start = None;
    for (k, &face) in faces.iter().enumerate() {
        let kind: u8 = crate::race::course_places::face_field(race.course.reads(), face, CHECK)?;
        if u32::from(kind) == u32::from(rc2k_core::stage_edit::check::TIMED) {
            start = Some(k);
            break;
        }
    }
    Ok((faces, Route { distances, start }))
}
