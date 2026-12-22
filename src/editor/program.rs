//! A course a mod's program builds, in the editor: the first phase (the heavy build, kept on the disk
//! by the programs' cache) made the course the editor opened; every change of the document's
//! after-build entries asks the program's second phase for the course again, on the programs' worker
//! thread, and the answer is shown by the editor's own ways: as an edit list over the first phase's
//! course (`rc2k_core::stage_edit::rebuild`), so looks, moved points and hidden faces change the scene
//! in place and added faces make the scene again at the same camera.
//!
//! A newer change cancels a build that is running; a second phase the game refuses undoes the
//! document's step that asked for it, with the reason. The scene is never empty meanwhile: it keeps
//! showing the last course that was good.

use super::state::Editor;
use crate::programs::course_build::{Building, Built};
use crate::race::program_course::FirstPhaseAgain;
use rc2k_core::programs::editor::waiting::Waiting;
use rc2k_core::programs::output::EntryInput;
use rc2k_core::programs::prepared::Prepared;
use rc2k_core::race::extended_course::Extras;
use rc2k_core::stage_edit::edits::Base;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::look::is_object;
use rc2k_core::stage_edit::rebuild::{Rebuilt, rebuild_between};
use rc2k_core::stage_edit::session::Session;
use rc2k_core::stage_edit::timeline::Owner;
use rc2k_program::built::{Origins, Skipped};
use rc2k_program::editor::entry::Phase;
use std::time::{Duration, Instant};

/// How long a change waits for a following one before the program is asked (a number typed in a
/// field changes the document at every key).
const DEBOUNCE: Duration = Duration::from_millis(150);

/// What the editor holds of the course a program built.
pub struct ProgramCourse {
    pub mod_id: String,
    /// The mode's id (`modid:name`) and the target's key.
    pub mode: String,
    pub target: String,
    /// The first phase's course, whose numbers the second phase keeps.
    base: CourseImage,
    /// Its textures past the first 256: the second phase may not change them.
    extras: Extras,
    /// Where each face of the first phase's course came from, when the program said.
    pub origins: Option<Origins>,
    /// The mode is to be opened (the program's modes are known once the frame has asked for them).
    pub open_pending: bool,
    running: Option<Running>,
    /// The after-build revision of the document the shown course is made for.
    shown: u64,
    /// The scene and the image are of the first phase's numbers and the course the list says (false
    /// after the editor began again from a course the second phase numbered otherwise).
    exact: bool,
    /// When the document last changed and for which revision, until the program is asked.
    due: Option<(u64, Instant)>,
    /// The revision whose build was refused (not asked again until the document changes).
    refused: Option<u64>,
    /// How the last build went.
    pub last: Option<Timing>,
    /// The before-build entries the first phase's course was built for.
    first_entries: Vec<EntryInput>,
    /// How the document's before-build entries differ from those, and the before-build revision
    /// of the document that was worked out for (`None`: not yet).
    first_waiting: Waiting,
    first_seen: Option<u64>,
    /// The player asked for the first phase to be built again.
    first_wanted: bool,
    first_running: Option<FirstRunning>,
    /// Why the last build of the first phase was refused: told until the entries change or another
    /// build starts.
    first_refused: Option<String>,
    /// The first phase was built again since the scene was made: the next second phase's course
    /// is shown by a new scene whatever it did.
    new_base: bool,
    /// The after-build entries the course opened already has applied (the build did it): the
    /// document the mode opens is the one shown if its entries are these.
    applied_at_opening: Option<Vec<EntryInput>>,
    /// The tables of the course the scene is made from (its preferences, the slots beyond the
    /// stage's table and the pictures loaded beyond the lists): a second phase that puts objects
    /// changes them, and the scene is then made from the course it made.
    tables: Tables,
}

/// What of a course's parts the scene is made from besides its faces: the preferences (the object
/// slots of the stage's table and the pictures of the first stage's lists), the object slots beyond
/// that table and the pictures loaded beyond the lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    pub prefs: Option<Vec<u8>>,
    pub slots: Vec<(u32, u32)>,
    pub pictures: Vec<rc2k_program::built::ExtraPicture>,
}

impl Tables {
    pub fn of(parts: &rc2k_program::built::Parts) -> Self {
        Self {
            prefs: parts.prefs.clone(),
            slots: parts.slots.clone(),
            pictures: parts.pictures.clone(),
        }
    }
}

struct Running {
    building: Building,
    started: Instant,
    revision: u64,
}

/// The first phase being built again.
struct FirstRunning {
    building: FirstPhaseAgain,
    started: Instant,
    /// The before-build entries it is built for.
    entries: Vec<EntryInput>,
}

/// How the first phase's course stands against the document's before-build entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstPhase {
    /// Built for the entries as they are.
    Current,
    /// Entries changed since (how many changes): the course shown is not what the document makes.
    Changed(usize),
    /// Being built again: how far, in hundredths.
    Building(u32),
}

/// The first phase's state, for the panel (`None`: the course is no program's, no mode is open, or
/// the mode has no kind of entry the course is built from).
pub(super) fn first_phase(editor: &Editor) -> Option<FirstPhase> {
    let open = editor.modes.open.as_ref()?;
    open.document
        .schema()
        .kinds()
        .iter()
        .any(|kind| kind.phase == Phase::BeforeBuild)
        .then_some(())?;
    let program = editor.program.as_ref()?;
    Some(match &program.first_running {
        Some(run) => FirstPhase::Building((run.building.progress().clamp(0.0, 1.0) * 100.0) as u32),
        None if !program.first_waiting.is_empty() || program.first_wanted => {
            FirstPhase::Changed(program.first_waiting.changes())
        }
        None => FirstPhase::Current,
    })
}

/// Why the last build of the first phase was refused, while that stands.
pub(super) fn first_refusal(editor: &Editor) -> Option<&str> {
    editor.program.as_ref()?.first_refused.as_deref()
}

/// The notice of the changes the course shown is not built with: "3 changes are not built yet: the
/// view may be out of date". `None` when nothing waits for the build (or it is being built).
pub(super) fn waiting_notice(editor: &Editor) -> Option<String> {
    let n = waiting_changes(editor)?;
    Some(format!(
        "{} {} not built yet: the view may be out of date",
        changes(n),
        if n == 1 { "is" } else { "are" }
    ))
}

/// The status line's short mark of the same: "3 changes not built".
pub(super) fn waiting_note(editor: &Editor) -> Option<String> {
    waiting_changes(editor).map(|n| format!("{} not built", changes(n)))
}

/// How many changes wait for the course's build (`None`: none, or it is being built).
fn waiting_changes(editor: &Editor) -> Option<usize> {
    match first_phase(editor)? {
        FirstPhase::Changed(n) if n > 0 => Some(n),
        _ => None,
    }
}

/// "1 change", "3 changes".
fn changes(n: usize) -> String {
    if n == 1 {
        "1 change".to_owned()
    } else {
        format!("{n} changes")
    }
}

/// The player asks for the course to be built again from the document's before-build entries.
pub(super) fn ask_first_phase(editor: &mut Editor) {
    if let Some(program) = editor.program.as_mut() {
        program.first_wanted = true;
    }
}

/// The player stops the first phase that is being built: the course shown stays.
pub(super) fn stop_first_phase(editor: &mut Editor) {
    if let Some(run) = editor
        .program
        .as_mut()
        .and_then(|program| program.first_running.take())
    {
        run.building.cancel();
        editor.message = "the build was stopped: the course is as it was".to_owned();
    }
}

/// The first phase's course is the one the document's before-build entries make, as they are now
/// (the mode's document was just read from the files the build read).
pub(super) fn first_phase_is_current(editor: &mut Editor) {
    let entries = entries_of(editor, Phase::BeforeBuild);
    if let Some(program) = editor.program.as_mut() {
        program.first_built_for(entries);
    }
}

/// What the last second phase cost and did.
#[derive(Clone, Debug)]
pub struct Timing {
    /// From the asking to the course shown, and the program's own run, in milliseconds.
    pub total_ms: u128,
    pub program_ms: u128,
    /// "in place" or "scene made again".
    pub tier: &'static str,
}

impl ProgramCourse {
    /// Whether `image` (the course the editor holds) has faces or points the first phase's course
    /// has not: what the second phase added.
    pub fn is_grown_in(&self, image: &CourseImage) -> bool {
        self.base.faces.len() < image.faces.len() || self.base.points.len() < image.points.len()
    }

    pub fn new(
        mod_id: String,
        mode: String,
        target: String,
        base: CourseImage,
        extras: Extras,
        origins: Option<Origins>,
    ) -> Self {
        Self {
            mod_id,
            mode,
            target,
            base,
            extras,
            origins,
            open_pending: true,
            running: None,
            shown: 0,
            exact: true,
            due: None,
            refused: None,
            last: None,
            first_entries: Vec::new(),
            first_waiting: Waiting::default(),
            first_seen: None,
            first_wanted: false,
            first_running: None,
            first_refused: None,
            new_base: false,
            applied_at_opening: None,
            tables: Tables::default(),
        }
    }

    /// The course the scene was made from has these tables.
    pub fn with_tables(mut self, tables: Tables) -> Self {
        self.tables = tables;
        self
    }

    /// The course the editor opened has the document's after-build entries applied: until
    /// `adopt_opened` has made the first phase's course and a list of it, the editor holds it whole
    /// (a second phase then marks every face and point of the scene to be shown again).
    pub fn applied_at_opening(mut self, entries: Vec<EntryInput>) -> Self {
        self.applied_at_opening = Some(entries);
        self.exact = false;
        self
    }

    /// Whether `extras` are the first phase's textures past the first 256.
    pub fn has_extras(&self, extras: &Extras) -> bool {
        self.extras == *extras
    }

    /// The first phase was built for these before-build entries.
    fn first_built_for(&mut self, entries: Vec<EntryInput>) {
        self.first_entries = entries;
        self.first_refused = None;
        self.first_waiting = Waiting::default();
        self.first_seen = None;
    }

    /// Where face `face` came from: its source's label (a stage of the game, a road) and its number
    /// there.
    pub fn origin_of(&self, face: u32) -> Option<(&str, u32)> {
        let origins = self.origins.as_ref()?;
        let &(source, number) = origins.faces.get(face as usize)?;
        Some((origins.sources.get(usize::from(source))?, number))
    }

    /// Where face `face` came from, as a line for the panel.
    pub fn origin_line(&self, face: u32) -> Option<String> {
        let origins = self.origins.as_ref()?;
        let &(source, number) = origins.faces.get(face as usize)?;
        let label = origins.sources.get(usize::from(source))?;
        let mut label = label.clone();
        if let Some(first) = label.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        Some(format!("{label} (its face {number})"))
    }
}

/// The document's entries as a build is given them, those of `phase`.
fn entries_of(editor: &Editor, phase: Phase) -> Vec<EntryInput> {
    let Some(open) = &editor.modes.open else {
        return Vec::new();
    };
    open.document
        .entries()
        .iter()
        .filter(|e| open.document.schema().phase_of(e.kind) == Some(phase))
        .map(|e| EntryInput {
            phase: phase.code(),
            kind: e.kind,
            id: e.id,
            payload: e.payload.clone(),
        })
        .collect()
}

/// Whether two lists of entries are the same entries in the same order (their ids are the
/// document's own and do not count).
fn same_entries(a: &[EntryInput], b: &[EntryInput]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.kind == y.kind && x.payload == y.payload)
}

/// Whether the course shown is the one made from the document as it is now: no build runs or waits
/// for it.
pub(super) fn course_is_current(editor: &Editor) -> bool {
    let (Some(open), Some(program)) = (&editor.modes.open, &editor.program) else {
        return false;
    };
    let revision = open.document.phase_revision(Phase::AfterBuild);
    revision == program.shown && program.running.is_none() && program.due.is_none()
}

/// One frame of the builds: a finished second phase is shown, a changed document is asked for, a
/// newer change cancels the running build.
pub(super) fn poll(editor: &mut Editor) {
    let Some(open) = &editor.modes.open else {
        return;
    };
    let revision = open.document.phase_revision(Phase::AfterBuild);
    let before = open.document.phase_revision(Phase::BeforeBuild);
    // The document the mode opened is what the course opened with, when its entries are the ones
    // the build applied: nothing is built for it.
    if editor
        .program
        .as_ref()
        .is_some_and(|p| p.applied_at_opening.is_some())
    {
        let now = entries_of(editor, Phase::AfterBuild);
        if let Some(program) = editor.program.as_mut()
            && let Some(applied) = program.applied_at_opening.take()
            && same_entries(&applied, &now)
        {
            program.shown = revision;
            // The entries the build left out are told as a second phase's are: the build's
            // numbers are of the document it read, the same entries in the same order.
            let left_out = crate::race::program_course::built()
                .map(|built| opened_left_out(&built.result.parts.skipped, &applied, &now))
                .unwrap_or_default();
            let count = note_skipped(editor, left_out);
            if let Some(note) = skipped_note(count) {
                editor.message = format!("{}; {note}", editor.message);
            }
        }
    }
    // An entry that is an input of the first phase is shown once the course is built again, which
    // the player asks for (the build takes its time): told when the entries first differ.
    if editor
        .program
        .as_ref()
        .is_some_and(|p| p.first_seen != Some(before))
    {
        let now = entries_of(editor, Phase::BeforeBuild);
        if let Some(program) = editor.program.as_mut() {
            let waiting = Waiting::of(&program.first_entries, &now);
            let news = !waiting.is_empty() && program.first_waiting.is_empty();
            program.first_waiting = waiting;
            program.first_seen = Some(before);
            program.first_refused = None;
            // What the mode's program said of the change it made stays on the status line (the
            // Entries section says the course is to be built again).
            let said = editor
                .modes
                .open
                .as_ref()
                .is_some_and(|open| open.said_at == Some(before));
            if news && !said && program.first_running.is_none() {
                editor.message = CHANGED_BEFORE_BUILD.to_owned();
            }
        }
    }
    if first_phase_step(editor) {
        return;
    }
    let Some(program) = editor.program.as_mut() else {
        return;
    };
    if let Some(run) = &program.running
        && run.building.is_finished()
    {
        let Some(run) = program.running.take() else {
            return;
        };
        finished(editor, run);
        return;
    }
    if revision == program.shown || program.refused == Some(revision) {
        // The document is as the shown course is made for: a build for another revision is stale.
        if let Some(run) = program.running.take() {
            run.building.cancel();
        }
        program.due = None;
        // A move shown while its build ran (`settle_move`) was undone before the course showed it
        // (or has no build to wait for): the points are where the course has them.
        if editor.settling.take().is_some() {
            editor.points_stale = true;
            editor.course_changed();
        }
        return;
    }
    if program
        .running
        .as_ref()
        .is_some_and(|r| r.revision == revision)
    {
        return;
    }
    match program.due {
        Some((due_for, _)) if due_for == revision => {}
        _ => program.due = Some((revision, Instant::now())),
    }
    if program
        .due
        .is_some_and(|(_, since)| since.elapsed() < DEBOUNCE)
    {
        return;
    }
    // A running build is of an older revision: the newest change wins.
    if let Some(run) = program.running.take() {
        run.building.cancel();
    }
    program.due = None;
    let entries = entries_of(editor, Phase::AfterBuild);
    match crate::race::program_course::start_second_phase(&entries) {
        Ok(building) => {
            if let Some(program) = editor.program.as_mut() {
                program.running = Some(Running {
                    building,
                    started: Instant::now(),
                    revision,
                });
            }
            editor.message = "rebuilding the course...".to_owned();
        }
        Err(why) => refuse(editor, revision, &why),
    }
}

/// What the status line says when a before-build entry has changed.
const CHANGED_BEFORE_BUILD: &str = "an entry the course is built from changed: \"Build the course again\" in the Entries section shows it";

/// One frame of the first phase's build: a build asked for is started, a finished one is taken.
/// True while the first phase is being built (no second phase is asked for meanwhile).
fn first_phase_step(editor: &mut Editor) -> bool {
    let Some(program) = editor.program.as_mut() else {
        return false;
    };
    if let Some(run) = &program.first_running {
        if run.building.is_finished() {
            if let Some(run) = program.first_running.take() {
                first_finished(editor, run);
            }
            return false;
        }
        editor.message = format!(
            "building the course again: {}% (\"Stop the build\" in the Entries section stops it)",
            (run.building.progress().clamp(0.0, 1.0) * 100.0) as u32
        );
        return true;
    }
    if !std::mem::take(&mut program.first_wanted) {
        return false;
    }
    program.first_refused = None;
    // The second phase that runs is of the course being replaced.
    if let Some(run) = program.running.take() {
        run.building.cancel();
    }
    program.due = None;
    let entries = entries_of(editor, Phase::BeforeBuild);
    match crate::race::program_course::start_first_phase(&entries) {
        Ok(building) => {
            if let Some(program) = editor.program.as_mut() {
                program.first_running = Some(FirstRunning {
                    building,
                    started: Instant::now(),
                    entries,
                });
            }
            editor.message = "building the course again...".to_owned();
            true
        }
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: the first phase is not built again: {why}"
            ));
            if let Some(program) = editor.program.as_mut() {
                program.first_refused = Some(why.to_string());
            }
            editor.refuse(format!("the course is not built again: {why}"));
            false
        }
    }
}

/// The first phase was built again: its course is the one the second phases are of from now on,
/// and the scene is made from it (at once when the document has no after-build entries, else
/// once they are applied to it). A build that failed leaves the course as it was and says why.
fn first_finished(editor: &mut Editor, run: FirstRunning) {
    let FirstRunning {
        building,
        started,
        entries,
    } = run;
    let finished = building.finish(|prepared| {
        CourseImage::parse_file(&prepared.file)
            .map_err(|e| format!("returned a course the editor cannot read: {}", e.0))
    });
    let (prepared, (base, extras)) = match finished {
        Ok(finished) => finished,
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: the first phase is not built again: {why}"
            ));
            if let Some(program) = editor.program.as_mut() {
                program.first_refused = Some(why.to_string());
            }
            editor.refuse(format!(
                "the course is not built again, and is as it was: {why}"
            ));
            return;
        }
    };
    let tables = Tables::of(&prepared.result.parts);
    if let Some(prefs) = &tables.prefs {
        editor.prefs_bytes.clone_from(prefs);
    }
    let after = entries_of(editor, Phase::AfterBuild);
    let revision = editor
        .modes
        .open
        .as_ref()
        .map_or(0, |open| open.document.phase_revision(Phase::AfterBuild));
    let Some(program) = editor.program.as_mut() else {
        return;
    };
    program.base = base;
    program.extras = extras;
    program.origins = prepared.result.parts.origins.clone();
    program.tables = tables;
    program.first_built_for(entries);
    program.exact = false;
    program.refused = None;
    program.applied_at_opening = None;
    program.due = None;
    let seconds = started.elapsed().as_secs_f64();
    crate::program_log::log(&format!(
        "editor: first phase of {} built again in {seconds:.1} s",
        program.mode
    ));
    if after.is_empty() {
        program.shown = revision;
        program.new_base = false;
        editor.message = format!("the course was built again in {seconds:.1} s");
        editor.keep_message = true;
        begin_again(editor, prepared.file.clone());
    } else {
        // The document's after-build entries are applied to the new course, and the scene is made
        // of what they give.
        program.shown = NOT_SHOWN;
        program.new_base = true;
        editor.message = format!(
            "the course was built again in {seconds:.1} s: its entries are being applied..."
        );
    }
}

/// The revision of no document: the shown course is of none (the next frame asks for a second
/// phase).
const NOT_SHOWN: u64 = u64::MAX;

/// A second phase ended: its course is shown, or the step that asked for it is undone.
fn finished(editor: &mut Editor, run: Running) {
    let Running {
        building,
        started,
        revision,
    } = run;
    let built = match building.finish() {
        Ok(built) => built,
        Err(why) => {
            refuse(editor, revision, &why.to_string());
            return;
        }
    };
    let program_ms = u128::from(built.stats.millis);
    let skipped = built.result.parts.skipped.clone();
    // What is picked, named as it is shown (the edit's move in): the faces the entries added are
    // numbered anew by every build.
    let names = editor
        .follow_picks
        .take()
        .unwrap_or_else(|| editor.pick_names())
        .made_from(editor.image.faces.len());
    let first_phase = editor
        .program
        .as_ref()
        .map_or(0, |program| program.base.faces.len() as u32);
    match show(editor, built) {
        Ok(tier) => {
            // The faces below the first phase's keep their numbers through a rebuild (the shown
            // course is the first phase's with a list of changes); the rest are found where they
            // stand. A course shown by a new scene is numbered by the second phase: the picks are
            // found by their places when the scene is made.
            let lost = if editor.rebase.is_some() {
                editor.rebase_picks = Some(names);
                None
            } else {
                editor.refind_picks(&names, &|n| (n < first_phase).then_some(n))
            };
            let skipped = note_skipped(editor, skipped);
            let timing = Timing {
                total_ms: started.elapsed().as_millis(),
                program_ms,
                tier,
            };
            crate::program_log::log(&format!(
                "editor: second phase of {}: {} ms ({} ms of the program), {}",
                editor.program.as_ref().map_or("", |p| p.mode.as_str()),
                timing.total_ms,
                timing.program_ms,
                timing.tier
            ));
            editor.message = format!(
                "{}the course was rebuilt in {} ms ({}){}",
                skipped_note(skipped).map_or_else(String::new, |note| format!("{note}; ")),
                timing.total_ms,
                timing.tier,
                crate::race::program_course::chosen_edits_note().map_or_else(
                    String::new,
                    |note| format!("; {}", super::run::lower_first(&note))
                )
            );
            if let Some(note) = lost {
                editor.message = format!("{}; {note}", editor.message);
            }
            if let Some(program) = editor.program.as_mut() {
                program.shown = revision;
                program.refused = None;
                program.last = Some(timing);
            }
        }
        Err(why) => refuse(editor, revision, &why),
    }
}

/// The entries a build left out are kept by the open mode, for the Entries list to show with the
/// reason: only the after-build entries the document still holds (it may have changed since the
/// program was asked). Returns how many there are.
fn note_skipped(editor: &mut Editor, list: Vec<Skipped>) -> usize {
    let Some(open) = editor.modes.open.as_mut() else {
        return 0;
    };
    open.skipped = list
        .into_iter()
        .filter(|s| {
            open.document
                .entry(s.entry)
                .is_some_and(|e| open.document.schema().phase_of(e.kind) == Some(Phase::AfterBuild))
        })
        .map(|s| (s.entry, s.reason))
        .collect();
    open.skipped.len()
}

/// The entries the build of the opened course left out, named by the ids of the document the mode
/// opened: `applied` are the entries the build was given (under the ids it read them with) and
/// `now` the same entries as the open document holds them.
fn opened_left_out(
    left_out: &[Skipped],
    applied: &[EntryInput],
    now: &[EntryInput],
) -> Vec<Skipped> {
    left_out
        .iter()
        .filter_map(|s| {
            let at = applied.iter().position(|e| e.id == s.entry)?;
            Some(Skipped {
                entry: now.get(at)?.id,
                reason: s.reason.clone(),
            })
        })
        .collect()
}

/// The ids of the document's entries the course shown is not built with yet (none when no mode
/// with such entries is open): the programs' drawings preview them. Worked out from the document
/// as it is (a drawing may be asked for in the frame of the change, before `poll` sees it).
pub(super) fn waiting_ids(editor: &Editor) -> Vec<u32> {
    match &editor.program {
        Some(program) if editor.modes.open.is_some() => {
            Waiting::of(
                &program.first_entries,
                &entries_of(editor, Phase::BeforeBuild),
            )
            .ids
        }
        _ => Vec::new(),
    }
}

/// What the status line says of the entries a build left out (`None` when there are none).
pub(super) fn skipped_note(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 entry did not apply (it is red in the Entries list)".to_owned()),
        n => Some(format!(
            "{n} entries did not apply (they are red in the Entries list)"
        )),
    }
}

/// A second phase the game does not take: the document's newest step is undone (it is what asked
/// for it), and the reason is told in red. A document with nothing to undo only tells it.
fn refuse(editor: &mut Editor, revision: u64, why: &str) {
    crate::program_log::log(&format!("editor: the second phase is refused: {why}"));
    if let Some(program) = editor.program.as_mut() {
        program.refused = Some(revision);
    }
    editor.settling = None;
    editor.points_stale = true;
    // The course was built again and it is its entries that fail on it, not the last edit: the
    // new course is shown without them, and the document stays as it is.
    if editor.program.as_ref().is_some_and(|p| p.new_base) {
        if let Some(program) = editor.program.as_mut() {
            program.new_base = false;
        }
        if let Some(built) = crate::race::program_course::built() {
            begin_again(editor, built.file.clone());
        }
        editor.refuse(format!(
            "the course was built again, but the document's entries could not be applied to it: {why}"
        ));
        editor.keep_message = true;
        return;
    }
    if super::mod_ui::undo_newest_document(editor) {
        editor.refuse(format!(
            "the last edit makes the build fail, so it was undone: {why}"
        ));
    } else {
        editor.refuse(format!("the build failed: {why}"));
    }
}

/// Whether the second phase is shown by a new scene whatever it did (set by the remote driver's
/// `editornewscene`, to test that path).
#[cfg(feature = "remote")]
static FORCE_NEW_SCENE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The remote driver's switch of `FORCE_NEW_SCENE`.
#[cfg(feature = "remote")]
pub(super) fn force_new_scene(on: bool) {
    FORCE_NEW_SCENE.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The second phase's result shown. `Err`: the course cannot be shown (the text is the reason).
fn show(editor: &mut Editor, built: Built) -> Result<&'static str, String> {
    let Built { result, .. } = built;
    let origins = result.parts.origins.clone();
    let tables = Tables::of(&result.parts);
    let prepared = Prepared::new(result)
        .map_err(|e| format!("returned a course the game cannot hold: {e}"))?;
    let (image, extras) = CourseImage::parse_file(&prepared.file)
        .map_err(|e| format!("returned a course the editor cannot read: {}", e.0))?;
    let Some(program) = editor.program.as_mut() else {
        return Err("the editor holds no program's course".to_owned());
    };
    if let Some(origins) = origins {
        program.origins = Some(origins);
    }
    #[cfg(feature = "remote")]
    let forced = FORCE_NEW_SCENE.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "remote"))]
    let forced = false;
    // A scene made before the first phase was built again shows another course.
    let new_base = std::mem::take(&mut program.new_base);
    let listed = if new_base {
        Err("the first phase was built again".to_owned())
    } else if extras == program.extras && !forced {
        rebuild_between(&program.base, &image).map_err(|e| e.0)
    } else {
        Err("the second phase changed the course's textures past the first 256".to_owned())
    };
    // Objects put took slots and pictures: the scene is made from the course the second phase made,
    // whose tables these are (the same again when the objects are taken back).
    let tables_changed = editor
        .program
        .as_ref()
        .is_some_and(|program| program.tables != tables);
    if tables_changed {
        if let Some(prefs) = &tables.prefs {
            editor.prefs_bytes.clone_from(prefs);
        }
        if let Some(program) = editor.program.as_mut() {
            program.tables = tables;
        }
        crate::race::program_course::replace_built(prepared.clone());
    }
    match listed {
        Ok(rebuilt) => {
            show_list(editor, rebuilt)?;
            if tables_changed {
                editor.stale = true;
            }
            Ok(
                match super::run::reload_reason(editor).or_else(|| {
                    tables_changed.then(|| "objects changed the course's tables".to_owned())
                }) {
                    Some(why) => {
                        crate::program_log::log(&format!("editor: the scene is made again: {why}"));
                        "scene made again"
                    }
                    None => "in place",
                },
            )
        }
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: the second phase's course is shown by a new scene: {why}"
            ));
            begin_again(editor, prepared.file);
            Ok("scene made again")
        }
    }
}

/// The course the editor opened has the document's second phase applied (`applied_at_opening`): it
/// is held as the first phase's course and the list of what the second phase did (`hold_as_list`).
pub(super) fn adopt_opened(editor: &mut Editor) -> bool {
    editor
        .program
        .as_ref()
        .is_some_and(|program| program.applied_at_opening.is_some())
        && hold_as_list(editor)
}

/// The course the editor holds whole (`editor.image`: a second phase's, as the editor opened it or
/// began again from it) is held as the first phase's course and the list of what the second phase
/// did, as `show_list` holds every later second phase: an edit made from then on is shown in the
/// scene as it is, once the scene is made from the course so held. False: the course is not such a
/// list over the first phase's (the editor goes on holding it whole, and the next edit makes the
/// scene again).
pub(super) fn hold_as_list(editor: &mut Editor) -> bool {
    let Some(program) = editor.program.as_ref() else {
        return false;
    };
    let message = editor.message.clone();
    let held = rebuild_between(&program.base, &editor.image)
        .map_err(|e| e.0)
        .and_then(|rebuilt| show_list(editor, rebuilt));
    // What the editor was saying stays on the status line.
    editor.message = message;
    match held {
        Ok(()) => true,
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: the course is not an edit list over the first phase's: {why}"
            ));
            false
        }
    }
}

/// What the second phase did, shown: the scene's looks, points, corners and hidden faces are made to
/// show it, and a face it adds, or points past the room the scene has, make the scene again (the
/// editor's own structure check finds it).
fn show_list(editor: &mut Editor, rebuilt: Rebuilt) -> Result<(), String> {
    let Some(program) = editor.program.as_ref() else {
        return Err("the editor holds no program's course".to_owned());
    };
    let (base, exact) = (program.base.clone(), program.exact);
    let old = editor.session.list().clone();
    let list = rebuilt.list.clone();
    let mut image = base.clone();
    list.apply_keeping_removed(&mut image).map_err(|e| e.0)?;
    rebuilt.put_corners(&mut image);
    if exact {
        // The points past the first phase's, and the faces' corners, as the scene has them.
        let shown = &editor.image;
        editor.touched.extend(
            (base.points.len()..image.points.len())
                .filter(|&p| shown.points.get(p) != image.points.get(p))
                .map(|p| p as u32),
        );
        let corners_of = |image: &CourseImage, n: usize| {
            image.faces.get(n).map(|f| {
                std::array::from_fn::<u32, 4, _>(|k| {
                    rc2k_core::stage_edit::image::dword(f, 4 + 4 * k)
                })
            })
        };
        let room = base.faces.len().min(image.faces.len());
        let marker = |image: &CourseImage, n: usize| image.faces.get(n).is_some_and(is_object);
        editor.corners_dirty.extend(
            (0..room)
                .filter(|&n| !marker(&image, n) && corners_of(shown, n) != corners_of(&image, n))
                .map(|n| n as u32),
        );
        // An object that stands elsewhere or turns otherwise (a marker's point and turn are not
        // corners): written into the scene's record of it.
        editor.objects_dirty.extend(
            (0..room)
                .filter(|&n| marker(&image, n) && shown.faces.get(n) != image.faces.get(n))
                .map(|n| n as u32),
        );
        editor
            .touched
            .extend(old.moved.keys().chain(list.moved.keys()).copied());
        editor.looks_dirty.extend(
            old.changed
                .keys()
                .chain(list.changed.keys())
                .chain(old.lit.keys())
                .chain(list.lit.keys())
                .chain(old.opacity.keys())
                .chain(list.opacity.keys())
                .copied(),
        );
    } else {
        editor.touched.extend(0..base.points.len() as u32);
        editor.looks_dirty.extend(0..base.faces.len() as u32);
    }
    // The lines and the roads told through junctions are the editor's own (the document holds what
    // the lines made): they stay, and the steps of the session that held their edits are gone with
    // its history.
    let mut list = list;
    list.carry_lines(&old);
    editor.session = Session::new(list, Base::of(&base));
    editor.modes.timeline.forget(Owner::Stage);
    editor.users = image.point_users();
    editor.image = image;
    super::host_edits::pick_followed(editor);
    // What was shown moved meanwhile is what the course shows now.
    editor.settling = None;
    changed_course(editor);
    if let Some(program) = editor.program.as_mut() {
        program.exact = true;
    }
    Ok(())
}

/// The scene is made from the second phase's own file after all, numbered its way: not from the
/// course held as a list.
pub(super) fn scene_is_of_the_file(editor: &mut Editor) {
    if let Some(program) = editor.program.as_mut() {
        program.exact = false;
    }
}

/// The scene is to show what the image now is, at once.
fn changed_course(editor: &mut Editor) {
    editor.scene_stale = true;
    editor.points_stale = true;
    editor.check_structure = true;
    editor.nearby_stale = true;
    let picked = editor.picked_face();
    editor
        .hits
        .retain(|h| (h.face as usize) < editor.image.faces.len());
    editor.picked = picked
        .and_then(|face| editor.hits.iter().position(|h| h.face == face))
        .unwrap_or(0);
    editor.course_changed();
    // A new scene is not waited for: the player's last change is the change.
    editor.last_edit = Instant::now()
        .checked_sub(Duration::from_secs(10))
        .unwrap_or_else(Instant::now);
}

/// The editor begins again from `file`, the second phase's course numbered otherwise than the first
/// phase's: the scene is made from it at the same camera.
fn begin_again(editor: &mut Editor, file: Vec<u8>) {
    editor.settling = None;
    editor.rebase = Some(file);
    editor.rebase_unpacked = true;
    if let Some(program) = editor.program.as_mut() {
        program.exact = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: u16, id: u32, payload: &[u8]) -> EntryInput {
        EntryInput {
            phase: Phase::AfterBuild.code(),
            kind,
            id,
            payload: payload.to_vec(),
        }
    }

    #[test]
    fn the_status_line_counts_the_entries_that_did_not_apply() {
        assert_eq!(skipped_note(0), None);
        assert!(
            skipped_note(1)
                .unwrap()
                .starts_with("1 entry did not apply")
        );
        assert!(
            skipped_note(3)
                .unwrap()
                .starts_with("3 entries did not apply")
        );
    }

    #[test]
    fn the_entries_the_opening_build_left_out_are_named_by_the_open_documents_ids() {
        let applied = [entry(5, 1, b"a"), entry(5, 2, b"b"), entry(5, 3, b"c")];
        let now = [entry(5, 11, b"a"), entry(5, 12, b"b"), entry(5, 13, b"c")];
        let left_out = [
            Skipped {
                entry: 3,
                reason: "no such face".to_owned(),
            },
            // A number the build was not given names nothing.
            Skipped {
                entry: 9,
                reason: "?".to_owned(),
            },
        ];
        assert_eq!(
            opened_left_out(&left_out, &applied, &now),
            [Skipped {
                entry: 13,
                reason: "no such face".to_owned(),
            }]
        );
    }

    #[test]
    fn entries_applied_at_opening_are_compared_without_their_ids() {
        let applied = [entry(5, 1, b"a"), entry(5, 2, b"b")];
        assert!(same_entries(
            &applied,
            &[entry(5, 7, b"a"), entry(5, 9, b"b")]
        ));
        assert!(!same_entries(
            &applied,
            &[entry(5, 1, b"b"), entry(5, 2, b"a")]
        ));
        assert!(!same_entries(&applied, &[entry(5, 1, b"a")]));
        assert!(!same_entries(
            &applied,
            &[entry(6, 1, b"a"), entry(5, 2, b"b")]
        ));
    }
}
