//! A stage of a mod saved without holding the editor: the stage as it is when the save is asked
//! for is copied (`stage_save::Shot`, with the sections, pace notes and details as they are then),
//! and a thread packs the course, makes the lines' files and the route map and writes them. The
//! editor goes on meanwhile: what is edited while the files are written is not in them and stays
//! unsaved. One save is written at a time; a save asked for meanwhile runs once after it. What
//! leaves the stage (closing it, a test drive, making a new stage of it) waits for the save, and
//! a save that fails says so and leaves the files as they were.
//!
//! The editor keeps the stage it holds after a save (its steps to undo stay): the scene shows
//! what was saved already, so nothing is loaded again.

use super::pace_notes;
use super::save::{self, LinesSave, SectionsPlace, StageFiles};
use super::sections_ui;
use super::state::{Editor, Target};
use super::step_time::StepTime;
use rc2k_core::mods::stage;
use rc2k_core::stage_edit::check::texture_problem;
use rc2k_core::stage_edit::pace_doc::PaceDoc;
use rc2k_core::stage_edit::sections::SectionsDoc;
use rc2k_core::stage_edit::stage_save::{
    Asked, MapKey, MapOut, MapPlan, Outcome, Shot, Turns, map_key,
};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;

/// What the thread writes: the stage and what goes with it, as they were when the save was asked
/// for.
struct Order {
    mod_id: String,
    name: String,
    display: String,
    /// The game's stage the stage is made from.
    base: u32,
    /// The manifest of a stage being put right (`save::StageFiles::mending`).
    mending: Option<String>,
    shot: Shot,
    /// The stage's lines on the disk could not be opened: they are left as they are.
    lines_unread: bool,
    /// The details typed, fitted to the course when it is packed.
    details: super::details_ui::Typed,
    /// The per-place times left out when the mod was read are not in the details: the save
    /// says so.
    times_left_out: bool,
    sections: sections_ui::Plan,
    /// The look files the stage's folder holds.
    sections_held: Vec<String>,
    /// The pace notes, when the save writes them.
    pace: Option<PaceDoc>,
    /// They take the place of a file that could not be read (`pace_notes::State::start_again`).
    discard_pace: bool,
}

/// How the thread's save ended.
struct Ended {
    /// What was written, or why nothing was (the stage's files are as they were).
    stage: Result<Written, String>,
    /// What the save was to write of the sections.
    sections: sections_ui::Plan,
}

/// A save that wrote the stage's files (course, lines, map, manifest with the details).
struct Written {
    /// What to tell the player: the stage, and each part beside it, written or not.
    said: Outcome,
    /// The map the roads were built for now.
    map_made: Option<Arc<[u8]>>,
    /// Whether the sections were written.
    sections: bool,
    /// What was written of the pace notes (none: they could not be).
    pace: Option<pace_notes::Plan>,
}

/// What the editor remembers of the save being written, for when it ends.
struct Marks {
    mod_id: String,
    name: String,
    /// The folder the stage is written into, as `MapsKept` names it.
    place: String,
    map_key: Option<MapKey>,
    /// The road work was unsaved before the save.
    road_work: bool,
    /// The sections, the pace notes and the details typed as the save took them.
    sections: SectionsDoc,
    pace: PaceDoc,
    details: rc2k_core::mods::stage::StageDetails,
    /// The stage's name.
    display: String,
    /// The split the Repair window took off the course.
    split_off: Option<u32>,
}

/// The save being written.
struct Running {
    marks: Marks,
    work: Work<Ended>,
    /// From when the save was asked for.
    asked: StepTime,
}

/// A piece of work done on a thread of its own, which answers once.
pub(super) struct Work<T> {
    answer: Receiver<T>,
    _thread: Joined,
}

/// A thread that is waited for when this is let go.
struct Joined(Option<JoinHandle<()>>);

impl Drop for Joined {
    /// The files of a save are never left half written by an editor that goes away while its
    /// thread runs.
    fn drop(&mut self) {
        if let Some(thread) = self.0.take() {
            // A thread that panicked gave no answer, which whoever asked for it is told.
            let _ = thread.join();
        }
    }
}

impl<T: Send + 'static> Work<T> {
    /// `work` started on a thread named `name`.
    pub(super) fn start(
        name: &str,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        let (give, answer) = channel();
        let thread = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                // Nobody takes the answer only when the work was let go, which waits for the
                // thread and not for what it says.
                let _ = give.send(work());
            })?;
        Ok(Self {
            answer,
            _thread: Joined(Some(thread)),
        })
    }

    /// The answer, when the work has ended: `Some(None)` when it ended without one (its thread
    /// panicked). `None` while it runs.
    pub(super) fn poll(&self) -> Option<Option<T>> {
        match self.answer.try_recv() {
            Ok(answer) => Some(Some(answer)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }
    }

    /// The answer, waited for (`None`: the work ended without one).
    fn wait(self) -> Option<T> {
        self.answer.recv().ok()
    }
}

/// The editor's saves of the stage it holds.
#[derive(Default)]
pub struct State {
    turns: Turns,
    running: Option<Running>,
}

impl State {
    /// Whether a save is being written.
    pub fn writing(&self) -> bool {
        self.turns.writing()
    }
}

/// The folder of the stage `name` of the mod `mod_id`, as the kept maps name it.
pub(super) fn place_of(mod_id: &str, name: &str) -> String {
    format!("{}/{name}", mod_id.trim())
}

/// Why lines made now are not saved over the lines of `name` on the disk that could not be opened.
pub(super) fn unread_lines_refusal(mod_id: &str, name: &str) -> String {
    format!(
        "the lines of {name} on the disk could not be opened, so lines made now would write over them: \
         move the files of mods/{mod_id}/stage_lines/{name} away (or put back what the stage was made from), then open the stage again"
    )
}

/// Whether Save is a save of a stage of a mod that this module writes: the stage is one of a
/// mod's, made already, and its course is not a program's.
pub(super) fn takes(editor: &Editor) -> bool {
    editor.program.is_none()
        && !editor.blank
        && matches!(editor.target, Target::Stage(_))
        && !(editor.modes.document_dirty() && !editor.session.changed())
}

/// A save of the stage is asked for (`takes`): it is begun, or follows the one being written.
/// False when it could not be begun (the message says why).
pub(super) fn ask(editor: &mut Editor) -> bool {
    match editor.save_job.turns.asked() {
        Asked::After => {
            editor.message =
                "the stage is being saved: it is saved once more when that is done".to_owned();
            editor.keep_message = true;
            true
        }
        Asked::Now => match begin(editor) {
            Ok(()) => true,
            Err(why) => {
                // Nothing was begun, so nothing follows it either.
                editor.save_job.turns.ended();
                editor.refuse(format!("not saved: {why}"));
                crate::program_log::log(&format!("editor: {}", editor.message));
                false
            }
        },
    }
}

/// The stage copied as it is and its thread started. Refused, with the reason, what can be told
/// before any work: nothing is marked saved then.
fn begin(editor: &mut Editor) -> Result<(), String> {
    let asked = StepTime::start();
    let Target::Stage(target) = &editor.target else {
        return Err("only a stage of a mod is saved as a whole stage".to_owned());
    };
    let (name, display) = (target.name.clone(), target.display.clone());
    if let Some(why) = texture_problem(&editor.image, &editor.texture_table()) {
        return Err(why);
    }
    let mod_id = editor.mod_id.clone();
    let lines_unread = editor.lines_unread.as_deref() == Some(name.as_str());
    if lines_unread && !editor.session.lines().is_empty() {
        return Err(unread_lines_refusal(&mod_id, &name));
    }
    let extras = editor.extras_to_save()?;
    // The sections and the details are checked before anything is written.
    let sections = sections_ui::plan(editor)?;
    let details = super::details_ui::typed(editor)?;
    let place = place_of(&mod_id, &name);
    let map_key = map_key(editor.session.lines(), editor.session.junctions());
    let map_there = save::stage_file_exists(&mod_id, &name, stage::MAP).unwrap_or(false);
    let pace = pace_notes::saved_notes(editor).cloned();
    let order = Order {
        mod_id: mod_id.clone(),
        name: name.clone(),
        display: display.clone(),
        base: editor.stage,
        mending: editor
            .repair
            .as_ref()
            .and_then(|r| r.manifest().map(str::to_owned)),
        shot: Shot {
            image: editor.image.clone(),
            list: editor.session.list().clone(),
            extras,
            laid: editor.laid_reference.clone(),
            map: editor.maps.plan(&place, map_key.as_ref(), map_there),
        },
        lines_unread,
        details,
        times_left_out: editor.details.times_left_out.is_some(),
        sections,
        sections_held: editor.sections.doc.files_held().to_vec(),
        pace,
        discard_pace: editor.pace.discards(),
    };
    let marks = Marks {
        mod_id,
        name,
        place,
        map_key,
        road_work: editor.road_work_unsaved,
        sections: editor.sections.doc.clone(),
        pace: editor.pace.doc.clone(),
        details: order.details.details.clone(),
        display,
        split_off: editor
            .repair
            .as_ref()
            .and_then(super::repair_ui::State::split_off),
    };
    let work = Work::start("stage save", move || write(order))
        .map_err(|e| format!("the thread that writes the stage could not be started: {e}"))?;
    // What is being written counts as saved from here: the edits made meanwhile are unsaved.
    editor.session.save_begun();
    editor.road_work_unsaved = false;
    asked.log("save: the stage copied for the save");
    editor.save_job.running = Some(Running { marks, work, asked });
    Ok(())
}

/// The thread's work: the files made of the copy and written.
fn write(order: Order) -> Ended {
    let stage = write_steps(&order);
    Ended {
        stage,
        sections: order.sections,
    }
}

/// The steps of the thread's save, each told in the log with its time. What refuses before the
/// stage's files are written ends the save with nothing written; once they are, the sections and
/// the pace notes are each written or told as not saved, the stage staying saved.
fn write_steps(order: &Order) -> Result<Written, String> {
    let step = StepTime::start();
    let course = order.shot.course().map_err(|e| e.0)?;
    step.log("save: the course packed");
    // What the course decides is checked before the longer work (the lines' files, and the roads
    // built when no map of them is at hand): the pace notes against it, the details fitted to
    // it, the stage as the game takes it.
    let step = StepTime::start();
    let pace = match &order.pace {
        Some(doc) => pace_notes::plan_of(
            doc,
            order.discard_pace,
            order.mod_id.trim(),
            &order.name,
            &course,
        )?,
        None => pace_notes::Plan::Nothing,
    };
    let (details, left_out) = order.details.for_course(&course);
    save::stage_problem(
        &order.mod_id,
        &order.name,
        &order.display,
        order.base,
        &details,
        &course,
    )?;
    step.log("save: the pace notes and the details checked against the course");
    let step = StepTime::start();
    let lines = order.shot.lines(&course).map_err(|e| e.0)?;
    step.log("save: the lines' files made");
    let step = StepTime::start();
    let map = order.shot.map().map_err(|e| e.0)?;
    step.log(match (&order.shot.map, &map) {
        (MapPlan::None, _) => "save: no route map goes with the stage",
        (MapPlan::OnDisk, _) => "save: the route map is the stage's already",
        (MapPlan::Held(_), _) => "save: the route map kept from the roads' build",
        (MapPlan::Make, MapOut::Write { .. }) => "save: the route map made (the roads built)",
        (MapPlan::Make, MapOut::Stays) => "save: no route map made",
    });
    let lines_save = match (&lines, order.lines_unread) {
        (Some(_), true) => return Err(unread_lines_refusal(&order.mod_id, &order.name)),
        (None, true) => LinesSave::Keep,
        (Some(side), false) => LinesSave::Write(side),
        (None, false) => LinesSave::Remove,
    };
    let step = StepTime::start();
    let done = save::save_stage(
        &order.mod_id,
        &order.name,
        &order.display,
        order.base,
        StageFiles {
            course: &course,
            lines: lines_save,
            map: map.bytes(),
            details: &details,
            mending: order.mending.as_deref(),
        },
        false,
    )?;
    let mut said = Outcome::of(super::details_ui::said_with_left_out(
        done,
        left_out.as_ref(),
        order.times_left_out,
    ));
    let map_made = match map {
        MapOut::Write { map, made: true } => Some(map),
        MapOut::Write { made: false, .. } | MapOut::Stays => None,
    };
    step.log("save: the files written");
    let step = StepTime::start();
    let sections = said.part(
        SECTIONS,
        sections_ui::write(
            &order.mod_id,
            SectionsPlace::Stage(&order.name),
            &order.sections,
            &order.sections_held,
        ),
    );
    let pace_written = said.part(
        PACE_NOTES,
        pace_notes::write(order.mod_id.trim(), &order.name, &pace)
            .map(|()| pace_notes::said(&pace)),
    );
    step.log("save: the sections and pace notes written");
    Ok(Written {
        said,
        map_made,
        sections,
        pace: pace_written.then_some(pace),
    })
}

/// The parts written beside a stage's files, as a save names the one it could not write.
pub(super) const SECTIONS: &str = "the sections";
pub(super) const PACE_NOTES: &str = "the pace notes";

/// The editor's frame: a save that has ended is taken (and the one that waited for it begun).
pub(super) fn poll(editor: &mut Editor) {
    let Some(running) = &editor.save_job.running else {
        return;
    };
    let Some(ended) = running.work.poll() else {
        return;
    };
    if let Some(running) = editor.save_job.running.take() {
        let Running { marks, asked, .. } = running;
        finish(editor, marks, asked, ended.unwrap_or_else(lost));
    }
}

/// The save being written is waited for, with the one that follows it if one does. True when the
/// stage is saved: nothing was being written, or what was went through.
pub(super) fn wait(editor: &mut Editor) -> bool {
    let mut worked = true;
    while let Some(running) = editor.save_job.running.take() {
        let Running { marks, work, asked } = running;
        let ended = work.wait().unwrap_or_else(lost);
        worked = finish(editor, marks, asked, ended);
    }
    worked
}

/// What a thread that ended without an answer is taken to say.
fn lost() -> Ended {
    Ended {
        stage: Err(
            "the thread that writes the stage ended without an answer: see rc2k.log".to_owned(),
        ),
        sections: sections_ui::Plan::Nothing,
    }
}

/// The save asked for at `asked` ended as `ended` says: the editor's marks of what is saved follow
/// it (`marks`: what it was made of), the player is told, and a save asked for meanwhile is begun.
/// True when the stage is saved.
fn finish(editor: &mut Editor, marks: Marks, asked: StepTime, ended: Ended) -> bool {
    let Ended { stage, sections } = ended;
    let document = editor.modes.document_dirty();
    let worked = match stage {
        Ok(written) => {
            editor.session.save_done();
            // The manifest was written with the details as the save took them.
            editor.details.mark_saved(marks.details);
            if let Some(repair) = &mut editor.repair {
                repair.name_saved(&marks.display);
                repair.split_saved(marks.split_off);
            }
            // The save told of the per-place times left out when the mod was read: once is enough.
            editor.details.times_left_out = None;
            super::run::remember_mod_stage(marks.mod_id.trim(), &marks.name);
            if let (Some(key), Some(map)) = (&marks.map_key, written.map_made) {
                editor.maps.keep(key.clone(), map);
            }
            editor.maps.written(&marks.place, marks.map_key, false);
            if written.sections {
                sections_ui::mark_written(editor, &sections, marks.sections);
            }
            if let Some(plan) = &written.pace {
                pace_notes::mark_written(&mut editor.pace, plan, marks.pace);
            }
            let mut said = written.said;
            if document {
                said.add(
                    "the mode's document is not written to a file yet, its entries stay in this session",
                );
            } else {
                said.add(&super::foreign_mod::line(&marks.mod_id));
            }
            if said.whole() {
                editor.message = said.line();
            } else {
                // The part not written stays unsaved; in red, as a save that failed is.
                editor.refuse(said.line());
            }
            said.whole() && !document
        }
        Err(why) => {
            editor.session.save_failed();
            editor.road_work_unsaved |= marks.road_work;
            // Shown in red and kept in the Messages window: the player may be elsewhere by now.
            editor.refuse(format!("not saved: {why}"));
            false
        }
    };
    crate::program_log::log(&format!("editor: {}", editor.message));
    if worked && let Some(line) = super::lines::old_shape_saved(editor) {
        crate::program_log::log(&format!("editor: {line}"));
        editor.message = format!("{}; {line}", editor.message);
    }
    // The reference pictures and the kinds' props go beside the stage.
    for line in [
        super::reference_images::save(editor),
        super::kind_props::save(editor),
    ]
    .into_iter()
    .flatten()
    {
        editor.message = format!("{}; {line}", editor.message);
    }
    editor.keep_message = true;
    crate::program_log::log(&format!(
        "editor: save: {} ms by the clock from the press to the end",
        asked.clock().as_millis()
    ));
    if editor.save_job.turns.ended() {
        return super::panel::save_now(editor);
    }
    worked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::write_file::{GroupStep, write_group_atomic};
    use std::sync::mpsc::sync_channel;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_save_job_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn work_answers_once_when_it_has_ended() {
        let (go, wait) = sync_channel::<()>(0);
        let work = Work::start("test work", move || {
            wait.recv().unwrap();
            7
        })
        .unwrap();
        // Still at work: no answer, however often it is asked.
        assert_eq!(work.poll(), None);
        assert_eq!(work.poll(), None);
        go.send(()).unwrap();
        assert_eq!(work.wait(), Some(7));
    }

    #[test]
    fn work_that_panics_is_told_as_ended_without_an_answer() {
        let work = Work::start("test work", || -> u32 { panic!("the work fails") }).unwrap();
        assert_eq!(work.wait(), None);
    }

    #[test]
    fn an_editor_that_goes_away_while_a_save_is_written_waits_for_its_files() {
        let dir = folder("quit");
        let (course, lines) = (dir.join("cdat00c"), dir.join("lines.base"));
        std::fs::write(&course, b"old course").unwrap();
        std::fs::write(&lines, b"old lines").unwrap();
        let (go, wait) = sync_channel::<()>(0);
        let files = (course.clone(), lines.clone());
        let work = Work::start("test save", move || {
            // The save is in the middle of its work when the editor goes away.
            wait.recv().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            write_group_atomic(&[
                (files.0.as_path(), GroupStep::Write(b"new course")),
                (files.1.as_path(), GroupStep::Write(b"new lines")),
            ])
            .map_err(|e| e.to_string())
        })
        .unwrap();
        go.send(()).unwrap();
        // Let go with no answer taken, as an editor closed while it saves lets its save go.
        drop(work);
        assert_eq!(std::fs::read(&course).unwrap(), b"new course");
        assert_eq!(std::fs::read(&lines).unwrap(), b"new lines");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_save_that_cannot_write_a_file_says_why_and_leaves_the_old_files_whole() {
        let dir = folder("failed");
        let course = dir.join("cdat00c");
        std::fs::write(&course, b"old course").unwrap();
        // The lines' folder is not there: their file cannot be made.
        let lines = dir.join("stage_lines").join("lines.base");
        let files = (course.clone(), lines);
        let work = Work::start("test save", move || {
            write_group_atomic(&[
                (files.0.as_path(), GroupStep::Write(b"new course")),
                (files.1.as_path(), GroupStep::Write(b"new lines")),
            ])
            .map_err(|e| e.to_string())
        })
        .unwrap();
        let answer = work.wait().unwrap();
        assert!(answer.is_err(), "{answer:?}");
        assert_eq!(std::fs::read(&course).unwrap(), b"old course");
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file is left");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
