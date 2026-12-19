//! The test drive: the stage saved, raced as a time trial from the checkpoint nearest the camera
//! (the start line when the camera is not over the road), and the editor opened again on it, at
//! the same camera and tool, when Escape leaves the race.
//!
//! The editor closes for the race (the race loads the stage the way the menus' races do) and is
//! opened again from the files it saved, so what the test drive drives is exactly what is saved;
//! the undo history does not survive it.

use super::state::{Camera, Editor, Tool};
use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::owner::Race;
use rc2k_core::stage_edit::image::UNIT;
use std::sync::Mutex;

/// The stage a test drive is of, and the editor opens on again.
#[derive(Clone)]
enum Stage {
    /// A stage of a mod, by the mod's id and the stage's folder name.
    Mod(String, String),
    /// A stage of the game (its edits are the mod's), by its course number.
    Game(u32),
}

/// A test drive asked for, kept while the editor closes, the race runs and the editor opens again.
#[derive(Clone)]
pub(super) struct Drive {
    /// The stage the editor is opened on again, and the race is on.
    again: Stage,
    /// The checkpoint the car starts from (none: the start line).
    checkpoint: Option<u32>,
    camera: Camera,
    tool: Tool,
    work_light: super::work_light::Switch,
}

/// What the editor opened again takes back: where the camera was, which tool was up, the work
/// light as it was.
#[derive(Clone, Copy)]
pub(super) struct Returned {
    pub camera: Camera,
    pub tool: Tool,
    pub work_light: super::work_light::Switch,
}

static ASKED: Mutex<Option<Drive>> = Mutex::new(None);
static RETURNED: Mutex<Option<Returned>> = Mutex::new(None);

/// The test drive the editor's frame found asked for: the stage is saved (the reason, when it
/// cannot be: the editor stays open) and the editor leaves its loop. `Ok(true)`: it leaves.
pub(super) fn begin(race: &Race, editor: &mut Editor) -> Result<bool, Refused> {
    if let Some(why) = super::steps::test_drive_why(editor) {
        editor.refuse(format!("no test drive: {why}"));
        return Ok(false);
    }
    // What is shown is what is saved: the mod's files are the stage the race loads.
    if !super::panel::save_now(editor) {
        // A question about a mod the editor did not make is up: the save waits for its answer.
        if editor.foreign_ask.is_none() {
            let why = editor.message.clone();
            editor.refuse(format!("no test drive: {why}"));
        }
        return Ok(false);
    }
    super::save::switch_on_when_read(&editor.mod_id);
    let again = match &editor.target {
        super::state::Target::Stage(stage) => {
            Stage::Mod(editor.mod_id.trim().to_owned(), stage.name.clone())
        }
        super::state::Target::Edits => Stage::Game(editor.stage),
        super::state::Target::Program => {
            return Err(crate::errors::BadInput("a program's course has no test drive").into());
        }
    };
    let focus = editor.views.focus(&editor.camera);
    let shared = &race.shared;
    let checkpoint = if shared.vars().checkpoint_count == 0 {
        None
    } else {
        let places = crate::race::start_place::checkpoint_places(shared, &race.course)?;
        rc2k_core::stage_edit::test_drive::start_checkpoint(
            &places,
            [focus[0], focus[2]],
            f64::from(UNIT),
        )
    };
    crate::program_log::log(&format!(
        "editor: test drive from {}",
        checkpoint.map_or_else(
            || "the start line".to_owned(),
            |n| format!("checkpoint {n}")
        )
    ));
    *ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Drive {
        again,
        checkpoint,
        camera: editor.camera,
        tool: editor.tool,
        work_light: editor.work_light,
    });
    Ok(true)
}

/// Whether a test drive was asked for (the editor has closed for it).
pub(super) fn asked() -> bool {
    ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

/// What the editor opened again takes back, once.
pub(super) fn take_returned() -> Option<Returned> {
    RETURNED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// The race of the test drive asked for, after the editor has closed and the mods were read again;
/// then the editor is asked for again (it opens on the same stage at the next menu frame).
pub(super) fn run(o: Owners<'static>) -> Result<(), Refused> {
    let Some(drive) = ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    else {
        return Ok(());
    };
    // Whatever comes, the editor is opened again on the stage.
    *RETURNED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Returned {
        camera: drive.camera,
        tool: drive.tool,
        work_light: drive.work_light,
    });
    match &drive.again {
        Stage::Mod(mod_id, name) => super::run::come_back_to_mod_stage(mod_id, name),
        Stage::Game(course) => super::run::come_back_to_game_stage(*course),
    }
    let Some(course) = course_of(&drive.again) else {
        crate::notices::notice(
            "The test drive cannot start: the game does not find the stage (is its mod on?).",
        );
        return Ok(());
    };
    crate::drive::race_loop::leave_on_escape(true);
    let checkpoint = drive.checkpoint;
    let result = crate::debug::dev_front_end::run_time_trial(o, course, &|race, o| {
        if let Some(checkpoint) = checkpoint {
            start_from(race, checkpoint)?;
        }
        crate::drive::play_race::play_race(race, o)
    });
    crate::drive::race_loop::leave_on_escape(false);
    crate::mods::stage_redirect::clear();
    crate::race::program_course::finish();
    result
}

/// The game's course the race is on: for a stage of a mod, its base stage's, with the stage
/// selected so the race loads the mod's course in its place.
fn course_of(stage: &Stage) -> Option<u32> {
    crate::race::program_course::finish();
    match stage {
        Stage::Mod(mod_id, name) => {
            let wanted = rc2k_core::mods::id::ContentId::new(
                rc2k_core::mods::id::ModId::new(mod_id).ok()?,
                name,
            )
            .ok()?;
            let made = crate::mods::stages()
                .into_iter()
                .find(|s| s.content_id == wanted)?;
            crate::mods::stage_redirect::select(Some(&made));
            Some(made.def.base_course)
        }
        Stage::Game(course) => {
            crate::mods::stage_redirect::clear();
            Some(*course)
        }
    }
}

/// The first car put on checkpoint `checkpoint` of the course, facing along it, as a race puts it
/// on the line: its wheels settled, its checkpoint and splits those of the place.
fn start_from(race: &Race, checkpoint: u32) -> Result<(), Refused> {
    let shared = &race.shared;
    shared.work_mut().current_car = 0;
    crate::drive::load_car::load_car(shared)?;
    {
        let mut line = shared.line_and_shake_mut();
        line.line_place = checkpoint;
        line.line_fraction = 0;
    }
    crate::race::start_place::place_car_on_line(shared, &race.course)?;
    {
        let mut car = shared.car_mut();
        car.checkpoint = checkpoint;
        car.reset_checkpoint = checkpoint;
        car.last_pace_call = checkpoint;
        let checks = rc2k_core::race::start::start_checks(
            crate::race::checkpoints_store::check_count(shared.checkpoints(), checkpoint as usize),
        );
        car.splits_passed = checks;
        car.splits_recorded = checks;
    }
    let inputs = crate::physics::step_inputs::StepInputs::of(race).reset();
    crate::race::car_starts::reset_car_motion(&inputs)?;
    crate::drive::store_car::store_car(shared)
}
