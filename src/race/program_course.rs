//! A race on a course a mod's program builds: the rally the player chose names a course builder
//! (`rc2k_core::mods::rally::CourseProgram`), and the race asks it for the course, built from the
//! rally's stages, in place of one stage's files.
//!
//! The rally is chosen where the stage choice is confirmed (`choose`), the course is built where
//! the race loads (`build`: on a thread of the program's own, the loading bar showing how far the
//! program says it is) and kept for the loader's steps (`built`: the course, the preferences, the
//! extra pictures, the fade sheets, the object slots, the map), and everything is let go when the
//! race ends (`finish`). Nothing here knows which mod's program it is.

use crate::errors::{Recover, Refused};
use crate::programs::cache::{self, Recording};
use crate::programs::course_build::{self, Built};
use crate::programs::mode_documents::{PhaseEntries, phase_entries};
use crate::programs::runtime::Limits;
use rc2k_core::input::scan_codes;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::key::{self, Digest, HOST_REVISION, ReadFile};
use rc2k_core::programs::output::{
    EditorInput, EntryInput, SettingInput, StageInput, course_builder_input_documented,
    course_builder_input_for, course_builder_plan_input,
};
use rc2k_core::programs::prepared::{Prepared, is_extra_kind};
use rc2k_core::programs::record::ProgramRecord;
use rc2k_core::programs::sheets::Image;
use rc2k_program::built::{ExtraPicture, Sheet};
use rc2k_program::editor::build_in::RacePlan;
use rc2k_program::editor::mode::{ModeCourse, ModeSpec};
use rc2k_program::kind::Kind;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// The most the player waits between two looks at the program: how often the bar is moved.
const POLL: std::time::Duration = std::time::Duration::from_millis(20);

/// The course the chosen rally asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    /// The rally's content id.
    pub rally: String,
    /// Which stage of the rally (from 0) the course is (0 for a rally of one drive).
    pub drive: usize,
    /// The mod whose course builder builds it.
    pub mod_id: String,
    /// The numbers the rally gives the program.
    pub args: Vec<(String, i64)>,
    /// The stages, in the order driven.
    pub stages: Vec<StageInput>,
    /// The document of the drive's hand work the program reads for a race (its key, the way
    /// included), when the drive has one.
    pub document: Option<String>,
    /// The program and course a replay (or a host) names: a kept build of that course is played
    /// when one is here; otherwise the build is refused unless it is the same program and gives
    /// the same course (or `may_differ`).
    pub expect: Option<ProgramRecord>,
    /// The player chose to watch the replay though what built its course is not here as it was:
    /// another program, or a course that is not the recorded one, is told in the log and played.
    pub may_differ: bool,
    /// The rules of play on the course, with the settings they read as the player chose them.
    pub rules: rc2k_core::mods::rally::ResolvedRules,
    /// The build is the editor's: a mode of the mod opened on a target.
    pub editor: Option<EditorBuild>,
}

/// What the editor adds to the course builder's job: the mode's target, whether the builder has a
/// second phase and the document's entries the first phase takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorBuild {
    pub target: String,
    /// Whether the mode's course is built in two phases.
    pub two_phases: bool,
    /// The entries that take part before the build.
    pub entries: Vec<EntryInput>,
    /// The entries of the second phase as the document has them when the editor opens: the course
    /// the race loads has them applied, so that the first frame shows the course as the document
    /// makes it and nothing is loaded again.
    pub after_entries: Vec<EntryInput>,
}

/// The pictures the fade sheets are made from, ready to mix, by (picture, whether the texture keeps
/// its alpha, the texture's pixel format): each is read once for all the sheets.
type Sources = HashMap<(u32, bool, u32), Arc<Image>>;

struct State {
    chosen: Option<Chosen>,
    built: Option<Arc<Prepared>>,
    /// The program's output block as it was given, for the editor's second phase.
    output: Option<Arc<Vec<u8>>>,
    /// The first phase's course, when the course built applies the document's second phase
    /// (the editor's later second phases are of the first phase's course).
    first_phase: Option<(Arc<Prepared>, Vec<EntryInput>)>,
    /// How many points the built course's file has beyond the course's own (the editor's scene has
    /// room for the points its second phase adds).
    spare_points: usize,
    /// What the built course is known by: for a replay's or a network game's record.
    record: Option<ProgramRecord>,
    /// Made when the first picture is kept.
    sources: Option<Sources>,
}

static STATE: Mutex<State> = Mutex::new(State {
    chosen: None,
    built: None,
    output: None,
    first_phase: None,
    spare_points: 0,
    record: None,
    sources: None,
});

/// Whether a course is chosen: read where the loaders choose between the stage's files and the
/// built course.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// How many courses the program has built in this run (not read from a kept build): what the menus
/// made of the kept builds may be out of date after one.
static BUILDS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How many courses the program has built so far in this run.
pub fn builds() -> u32 {
    BUILDS.load(Ordering::Relaxed)
}

fn state() -> MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the race is on a course a program builds.
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Chooses the course of the next race (none: the stage's own), whatever was chosen before.
pub fn choose(chosen: Option<Chosen>) {
    let mut kept = state();
    ACTIVE.store(chosen.is_some(), Ordering::Release);
    kept.chosen = chosen;
    kept.built = None;
    kept.output = None;
    kept.first_phase = None;
    kept.spare_points = 0;
    kept.record = None;
    kept.sources = None;
}

/// The race is over: nothing is kept of the course, its pictures or its sections.
pub fn finish() {
    choose(None);
    crate::race::sections::withdraw();
}

/// The first phase's course and the second phase's entries applied to it, when the course that is
/// built has the document's second phase applied (the editor's base for the changes that follow).
#[cfg(debug_ui)]
pub fn first_phase() -> Option<(Arc<Prepared>, Vec<EntryInput>)> {
    if !is_active() {
        return None;
    }
    state().first_phase.clone()
}

/// How many points the built course's file has beyond the course's own: room, in the editor's scene,
/// for the points the second phase adds.
#[cfg(debug_ui)]
pub fn spare_points() -> usize {
    if !is_active() {
        return 0;
    }
    state().spare_points
}

/// The course the editor shows replaced by what its second phase made, when that changed the tables
/// the scene is made from (objects put took slots and pictures): the scene made again reads them.
#[cfg(debug_ui)]
pub fn replace_built(prepared: Prepared) {
    let mut kept = state();
    if kept.chosen.is_some() {
        kept.built = Some(Arc::new(prepared));
    }
}

/// The built course, when it is built.
pub fn built() -> Option<Arc<Prepared>> {
    if !is_active() {
        return None;
    }
    state().built.clone()
}

impl Chosen {
    /// What names the course this asks for, whatever the rules of play on it: the rally, the
    /// program, its arguments and the stages.
    pub fn course_key(&self) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{}",
            self.rally,
            self.mod_id,
            self.args,
            self.stages,
            rc2k_core::programs::edits::key(&edits_of(&self.stages))
        )
    }
}

/// The key (`Chosen::course_key`) of the course chosen for the race, when one is.
pub fn chosen_key() -> Option<String> {
    state().chosen.as_ref().map(Chosen::course_key)
}

/// The mod whose course builder builds the course chosen for the race, when one is.
pub fn chosen_mod() -> Option<String> {
    state().chosen.as_ref().map(|chosen| chosen.mod_id.clone())
}

/// The program, inputs and course hash of the built course, for a replay to keep.
pub fn record() -> Option<ProgramRecord> {
    if !is_active() {
        return None;
    }
    state().record.clone()
}

/// The pictures the course loads beyond the first stage's lists, each as the kind
/// `EXTRA_FIRST_KIND` plus its place in the list.
pub fn extra_pictures() -> Vec<ExtraPicture> {
    built().map_or_else(Vec::new, |b| b.result.parts.pictures.clone())
}

/// The kinds of the object slots beyond the stage table's: (slot, kind).
pub fn extra_slots() -> Vec<(u32, u32)> {
    built().map_or_else(Vec::new, |b| b.result.parts.slots.clone())
}

/// The sheet of the fade that is picture `picture`, if it is one and is loaded for `kind`, the
/// kind of the texture being loaded: the sheets' numbers are the front end's pictures' numbers too,
/// so the number alone does not say, only an extra picture's kind does.
pub fn sheet(picture: u32, kind: u32) -> Option<Sheet> {
    let built = built()?;
    let parts = &built.result.parts;
    is_extra_kind(kind, parts.pictures.len()).then_some(())?;
    parts.sheets.iter().find(|s| s.picture == picture).cloned()
}

/// A picture of a fade, ready, if it has been read for this race.
pub fn cached_source(key: (u32, bool, u32)) -> Option<Arc<Image>> {
    state().sources.as_ref()?.get(&key).cloned()
}

/// A picture of a fade, read and made ready, kept for the other sheets.
pub fn keep_source(key: (u32, bool, u32), image: Arc<Image>) {
    state()
        .sources
        .get_or_insert_with(Sources::new)
        .insert(key, image);
}

/// A mod's document as the program is given it: a model or a picture another mod adds, which the
/// file names by its id (`pack/crate`, `@pack/checker`), as the number it has while the mods in force
/// are. Any other file, and any text that is not a document, is as it is.
fn numbered_document(bytes: Vec<u8>) -> Vec<u8> {
    let numbered = std::str::from_utf8(&bytes).ok().and_then(|text| {
        rc2k_core::stage_edit::document::text::numbered(text, &crate::mods::assets())
    });
    numbered.map_or(bytes, String::into_bytes)
}

/// Where the reads of a race's build name a document of the mod's stage editor modes, which the game
/// reads for the race's plan (`mode_document_entries`): the kept build is checked against it as
/// against the files the program read. No program may read a key of this form.
const MODE_DOCUMENT: &str = "mode-document:";

/// The files a course builder reads: the game's, and the mod's own under `programs/` (and, for the
/// game alone, the documents of the mod's modes, by `MODE_DOCUMENT`).
pub(crate) struct BuilderFiles {
    pub(crate) own: crate::mods::OwnReader,
}

impl Files for BuilderFiles {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if let Some(document) = key.strip_prefix(MODE_DOCUMENT) {
            let bytes = (self.own)(document).map_err(crate::programs::game_files::own_error)?;
            return if bytes.len() as u64 > most {
                Err(FileError::TooBig)
            } else {
                Ok(bytes)
            };
        }
        if key.starts_with("programs/") {
            let bytes = (self.own)(key).map_err(crate::programs::game_files::own_error)?;
            let bytes = if key.ends_with(".toml") {
                numbered_document(bytes)
            } else {
                bytes
            };
            return if bytes.len() as u64 > most {
                Err(FileError::TooBig)
            } else {
                Ok(bytes)
            };
        }
        let loaded = crate::programs::game_files::GameFiles.load(key, most)?;
        // A stage's course is read as it will be raced: with the edit lists of the mods in force.
        let Some(stage) = rc2k_core::programs::edits::course_stage(key) else {
            return Ok(loaded);
        };
        let edited = crate::race::edit_lists::raced_course(stage, loaded).map_err(|why| {
            crate::program_log::log(&format!(
                "race::program_course: the edit lists of stage {stage} do not fit its course: {why}"
            ));
            FileError::Failed(format!(
                "the edit lists of stage {stage} do not fit its course: {why}"
            ))
        })?;
        if edited.len() as u64 > most {
            return Err(FileError::TooBig);
        }
        Ok(edited)
    }
}

/// What the mods in force change in the stages `stages`: the edits a build of them includes (only
/// the game's own stages have edit lists, a stage of a mod is read as it is).
pub fn edits_of(stages: &[StageInput]) -> Vec<rc2k_core::programs::edits::StageEdits> {
    rc2k_core::programs::edits::included(
        &crate::mods::stage_edits(),
        stages
            .iter()
            .filter(|s| s.mod_stage.is_none())
            .map(|s| s.place),
    )
}

/// The line that names the mods whose edits a build of `stages` includes (the stage page's, the
/// editor's) in the player's language: none when it includes none.
pub fn edits_note(
    stages: &[StageInput],
    strings: &crate::strings::owner::Strings,
) -> Option<String> {
    edits_note_in(stages, |id| {
        // The own texts are in the game's single-byte characters.
        crate::strings::append_string_by_id::own_text(strings, id)
            .into_iter()
            .map(char::from)
            .collect()
    })
}

/// `edits_note` in English: the editor's panels are in English.
#[cfg(debug_ui)]
pub fn edits_note_english(stages: &[StageInput]) -> Option<String> {
    edits_note_in(stages, |id| {
        rc2k_core::strings::own::text(id, None)
            .map(|t| String::from_utf8_lossy(t).into_owned())
            .unwrap_or_default()
    })
}

fn edits_note_in(stages: &[StageInput], text: impl Fn(u32) -> String) -> Option<String> {
    use rc2k_core::strings::own::id;
    let (lead, one, many) = (
        text(id::BUILT_EDITS),
        text(id::BUILT_EDITS_STAGE),
        text(id::BUILT_EDITS_STAGES),
    );
    rc2k_core::programs::edits::note(
        &edits_of(stages),
        &rc2k_core::programs::edits::Words {
            lead: &lead,
            one: &one,
            many: &many,
        },
    )
}

/// The line that names the mods whose edits the chosen course includes (in English), when a course
/// is chosen and it includes some (for the editor's panels).
#[cfg(debug_ui)]
pub fn chosen_edits_note() -> Option<String> {
    let stages = state().chosen.as_ref()?.stages.clone();
    edits_note_english(&stages)
}

/// The player stopped the build with Escape: a single race goes back to the menu, a network race
/// leaves the session (`net::lets_rally`).
pub const STOPPED: Recover = Recover("The course was not built: it was stopped.");

/// Waits for `building` while the window's events are taken, so that the system never sees the game
/// hang; `mark` is given how far the program is (0 ..= 100) each time round. Escape stops the build
/// and the player is taken back to the menu. `refuse` makes the refusal of a program that fails.
fn wait_for(
    o: crate::owners::Owners<'static>,
    rally: &str,
    building: course_build::Building,
    refuse: &dyn Fn(String) -> Refused,
    mark: &mut dyn FnMut(u32) -> Result<(), Refused>,
) -> Result<Built, Refused> {
    wait_out(o, rally, building, mark)?
        .finish()
        .map_err(|e| refuse(format!("the program {e}")))
}

/// `wait_for` up to the program's end: the call, finished, to be read. Escape: `STOPPED`, the
/// program joined.
fn wait_out(
    o: crate::owners::Owners<'static>,
    rally: &str,
    building: course_build::Building,
    mark: &mut dyn FnMut(u32) -> Result<(), Refused>,
) -> Result<course_build::Building, Refused> {
    let session = &o.system.session;
    crate::input::take_key::take_key(o.input);
    let mut stopped = false;
    while !building.is_finished() {
        crate::shell::frame::pump_messages_now(o);
        let escape = crate::input::take_key::take_key(o.input) == scan_codes::ESCAPE;
        if session.flags.quitting.is_set() || escape {
            stopped = escape;
            building.cancel();
        }
        mark((building.progress().clamp(0.0, 1.0) * 100.0) as u32)?;
        std::thread::sleep(POLL);
    }
    if stopped {
        // The program ends at its next call to the game; what it gives is not wanted.
        let _ = building.finish();
        crate::program_log::log(&format!(
            "race::program_course: {rally} was stopped by the player"
        ));
        return Err(Refused::from(STOPPED));
    }
    Ok(building)
}

/// How a program's call is waited for before it is read: `wait_out` (the frames go on, Escape
/// stops it) or at once (the reading waits).
type Waiter<'a> =
    &'a mut dyn FnMut(course_build::Building) -> Result<course_build::Building, Refused>;

/// Whether the player watches a replay whose course, built by the program of the mod `mod_id`, is
/// not the recorded one: asked in the player's language (the reason is the log's), No to begin
/// with.
fn ask_watch_anyway(mod_id: &str) -> bool {
    use rc2k_core::strings::own::id;
    let differs =
        crate::notices::text_with(id::REPLAY_COURSE_DIFFERS, &crate::mods::shown_name(mod_id));
    crate::error_dialog::ask_yes_text(
        id::DIALOG_NOTICE,
        &crate::notices::text_with(id::REPLAY_MODS_UNCHECKED, &differs),
        0,
    )
}

/// Builds the chosen course, if one is chosen and not built, while the loading bar shows how far
/// the program is. Refused: the program could not be run or what it built is not a course the game
/// takes (the player is told the reason, and it is in the log).
pub fn build(
    o: crate::owners::Owners<'static>,
    progress: &mut dyn crate::race::loading_bar_frame::Progress,
) -> Result<(), Refused> {
    let chosen = {
        let kept = state();
        match (&kept.chosen, &kept.built) {
            (Some(chosen), None) => chosen.clone(),
            _ => return Ok(()),
        }
    };
    let refuse = |why: String| {
        crate::program_log::log(&format!("race::program_course: {}: {why}", chosen.rally));
        // The player is told the reason (a refusal's text is kept for the rest of the run: a
        // refused build ends the race, so there are few).
        let text = format!("The course of {} could not be built: {why}", chosen.rally);
        Refused::from(Recover(Box::leak(text.into_boxed_str())))
    };
    // What differs from a replay's recorded build is told and played where the player chose to
    // watch anyway, before (`may_differ`) or when asked now (a course built otherwise from the
    // same files, the hand work of a document changed since); a No refuses.
    let watch_anyway = std::cell::Cell::new(chosen.may_differ);
    let differs = |why: String| -> Result<(), Refused> {
        let why = format!("the race {why}");
        if !watch_anyway.get() && chosen.expect.is_some() && ask_watch_anyway(&chosen.mod_id) {
            watch_anyway.set(true);
        }
        if watch_anyway.get() {
            crate::program_log::log(&format!(
                "race::program_course: {}: {why}; played as the player chose",
                chosen.rally
            ));
            Ok(())
        } else {
            Err(refuse(why))
        }
    };
    let program = crate::mods::course_builder(&chosen.mod_id).map_err(&refuse)?;
    let module = Digest::of(&program.module);
    // A replay's course, kept from any build of it: what made it no longer matters.
    let recorded = chosen
        .expect
        .as_ref()
        .and_then(|e| crate::programs::cache::kept_course(&e.course))
        .and_then(|output| course_build::from_output(&chosen.mod_id, output).ok());
    // Another program, or another revision of the host, may still build the very course: the
    // hash of what is built decides (below), not this.
    if let Some(Err(why)) = chosen
        .expect
        .as_ref()
        .filter(|_| recorded.is_none())
        .map(|expect| expect.check_program(&module))
    {
        crate::program_log::log(&format!(
            "race::program_course: {}: the race {why}; the course built decides",
            chosen.rally
        ));
    }
    let settings = settings_of(&chosen);
    // The editor's course is the first phase alone: asked as the race's first phase is, so that
    // the one kept build serves both.
    let input = match &chosen.editor {
        Some(e) => first_phase_input(&chosen.stages, &e.target, &e.entries),
        None => course_builder_input_documented(
            HOST_REVISION,
            &chosen.stages,
            &settings,
            chosen.document.as_deref(),
            None,
        ),
    }
    .map_err(|e| refuse(format!("the input {}", e.0)))?;
    let inputs_key = key::inputs_key(Kind::CourseBuilder, program.api, &module, &input);
    let route = match &chosen.editor {
        Some(e) => first_phase_route(&chosen.mod_id, &chosen.stages, &e.target)
            .map_err(|e| refuse(format!("the input {}", e.0)))?,
        None => cache::route(&chosen.mod_id, &input),
    };
    let api = program.api;
    let mut files = BuilderFiles { own: program.own };
    let kept = match recorded {
        Some(built) => Some((built, "read from the kept build of the recorded course")),
        None => cache::lookup(&inputs_key, &mut files)
            .and_then(|output| course_build::from_output(&chosen.mod_id, output).ok())
            .map(|built| (built, "read from the kept build")),
    };
    let (result, output, how) = match kept {
        Some((Built { result, output, .. }, how)) => {
            progress.mark(100)?;
            (result, output, how.to_owned())
        }
        None => match plan_of(&chosen, &modes_started(o), &mut |plan| {
            wait_out(o, &chosen.rally, plan, &mut |share| progress.mark(share))
        })?
        .map_err(&refuse)?
        {
            Plan::Phases(split) => {
                let (Built { result, output, .. }, reads) = build_in_phases(
                    o,
                    &chosen,
                    &split,
                    &refuse,
                    &mut |share| progress.mark(share),
                    &mut || {},
                )?;
                // The whole course is kept by the whole input, with every file the three calls
                // read: the next start with nothing changed takes it at once.
                cache::store(&route, &inputs_key, &reads, &output);
                (result, output, "built in two phases".to_owned())
            }
            Plan::OneCall { reads: plan_reads } => {
                let (recording, reads) = Recording::new(Box::new(files));
                let building = course_build::start(
                    &chosen.mod_id,
                    program.module,
                    api,
                    input,
                    Box::new(recording),
                    Limits::standard(),
                )
                .map_err(|e| refuse(e.to_string()))?;
                let Built {
                    result,
                    stats,
                    output,
                } = wait_for(o, &chosen.rally, building, &refuse, &mut |share| {
                    progress.mark(share)
                })?;
                cache::store(
                    &route,
                    &inputs_key,
                    &with_plan_reads(reads.reads(), plan_reads),
                    &output,
                );
                BUILDS.fetch_add(1, Ordering::Relaxed);
                (result, output, format!("built in {} ms", stats.millis))
            }
        },
    };
    // The editor's document may have entries of the second phase: they are applied now, so that the
    // course the race loads is the one the document makes. A second phase that fails leaves the
    // first phase's course as it is: the editor asks for it again once open and tells the reason.
    let (result, first_phase) = match &chosen.editor {
        Some(e) if !e.after_entries.is_empty() && e.two_phases => {
            match run_second_phase(&chosen, &output, &e.after_entries) {
                Ok(second) => {
                    let first =
                        Prepared::new(result).map_err(|e| refuse(format!("the result {e}")))?;
                    crate::program_log::log(&format!(
                        "race::program_course: the document's second phase applied at the opening ({} ms)",
                        second.stats.millis
                    ));
                    (
                        second.result,
                        Some((Arc::new(first), e.after_entries.clone())),
                    )
                }
                Err(why) => {
                    crate::program_log::log(&format!(
                        "race::program_course: the document's second phase is not applied at the opening: {why}"
                    ));
                    (result, None)
                }
            }
        }
        _ => (result, None),
    };
    let course = Digest::of(&output);
    if let Some(Err(why)) = chosen.expect.as_ref().map(|e| e.check_course(&course)) {
        differs(why)?;
    }
    crate::program_log::log(&format!(
        "race::program_course: {}{} {how} (course {}, {}): {} faces, {} checkpoints, {} sheets, {} textures, reaching {:.0} m from the centre",
        chosen.rally,
        // A replay's course is not of a stage of the rally the player chose.
        if chosen.expect.is_some() {
            String::new()
        } else {
            format!(" stage {}", chosen.drive + 1)
        },
        course.prefix(8),
        if chosen.stages.first().is_some_and(|s| s.backwards) {
            "backwards"
        } else {
            "forwards"
        },
        result.summary.faces,
        result.summary.checks_forward,
        result.parts.sheets.len(),
        result.parts.textures.as_ref().map_or(0, Vec::len),
        f64::from(result.summary.farthest) / 65536.0,
    ));
    if let Some(note) = edits_note(&chosen.stages, o.strings) {
        crate::program_log::log(&format!("race::program_course: {}: {note}", chosen.rally));
    }
    // An entry of the rally's document that did not apply is left out of the build, not a failure.
    for left_out in &result.parts.skipped {
        crate::program_log::log(&format!(
            "race::program_course: {}: entry {} of the rally's document did not apply and was left out: {}",
            chosen.rally, left_out.entry, left_out.reason
        ));
    }
    let mut prepared = Prepared::new(result).map_err(|e| refuse(format!("the result {e}")))?;
    // A second phase adds its faces and points after the last ones, where no cell holds them (the
    // editor keeps the numbers so): a race's course has them filed into their cells, or the race
    // would neither draw them nor let a car stand on them.
    if chosen.editor.is_none() {
        let outside = rc2k_core::stage_edit::image::outside_cells(&prepared.file)
            .map_err(|e| refuse(format!("the course's cells cannot be read: {}", e.0)))?;
        if outside != (0, 0) {
            prepared.file = rc2k_core::stage_edit::image::filed_into_cells(&prepared.file)
                .map_err(|e| {
                    refuse(format!(
                        "the course cannot be filed into its cells: {}",
                        e.0
                    ))
                })?;
            crate::program_log::log(&format!(
                "race::program_course: {}: {} faces and {} points outside the cells filed into them",
                chosen.rally, outside.0, outside.1
            ));
        }
    }
    // The editor's scene of the first phase's course is given room for the points the second phase
    // adds, so that they are shown without a new load.
    let spare_points = if chosen.editor.is_some() && first_phase.is_none() {
        prepared.file = rc2k_core::stage_edit::image::with_spare_points(
            &prepared.file,
            rc2k_core::stage_edit::image::SPARE_POINTS,
        )
        .map_err(|e| {
            refuse(format!(
                "the course cannot be given room for more points: {}",
                e.0
            ))
        })?;
        rc2k_core::stage_edit::image::SPARE_POINTS
    } else {
        0
    };
    let sections = prepared.sections();
    crate::program_log::log(&format!(
        "race::program_course: sections start at checkpoints {:?}",
        sections.iter().map(|s| s.start).collect::<Vec<_>>()
    ));
    crate::race::sections::offer(sections);
    let record = ProgramRecord {
        mod_id: chosen.mod_id.clone(),
        rally: chosen.rally.clone(),
        module,
        api,
        host_revision: HOST_REVISION,
        args: chosen.args.clone(),
        stages: chosen.stages.clone(),
        document: chosen.document.clone(),
        course,
        rules: chosen.rules,
    };
    let mut kept = state();
    kept.built = Some(Arc::new(prepared));
    kept.output = Some(Arc::new(output));
    kept.first_phase = first_phase;
    kept.spare_points = spare_points;
    kept.record = Some(record);
    Ok(())
}

/// What the builds of the first phase of the stages' course for the document `target` are kept
/// as builds of: the first phase's input with no entry, so that the build for each state of the
/// document's entries is a version of one course, of which the one used last is the one kept.
fn first_phase_route(
    mod_id: &str,
    stages: &[StageInput],
    target: &str,
) -> Result<cache::Route, rc2k_core::programs::Refusal> {
    Ok(cache::route(
        mod_id,
        &first_phase_input(stages, target, &[])?,
    ))
}

/// What a build of the course `chosen` asks for is read and written by: the program, its module's
/// digest and the key of its input.
struct Ask {
    program: crate::mods::BuilderProgram,
    input: Vec<u8>,
    inputs_key: key::InputsKey,
    /// What its builds are kept as builds of.
    route: cache::Route,
}

impl Ask {
    /// None: the course cannot be asked for (the mod is not in force, or its input is refused).
    fn of(chosen: &Chosen) -> Option<Ask> {
        let program = crate::mods::course_builder(&chosen.mod_id).ok()?;
        let module = Digest::of(&program.module);
        let input = course_builder_input_documented(
            HOST_REVISION,
            &chosen.stages,
            &settings_of(chosen),
            chosen.document.as_deref(),
            None,
        )
        .ok()?;
        let inputs_key = key::inputs_key(Kind::CourseBuilder, program.api, &module, &input);
        Some(Ask {
            route: cache::route(&chosen.mod_id, &input),
            program,
            input,
            inputs_key,
        })
    }
}

/// The map of the course `chosen` asks for, when the build of that course is kept on disk (the
/// kept build's map is read; the program is not run, so nothing is built): what the stage page
/// shows of a course not yet raced in this run.
pub fn kept_map(chosen: &Chosen) -> Option<rc2k_program::built::Map> {
    let ask = Ask::of(chosen)?;
    let mut files = BuilderFiles {
        own: ask.program.own,
    };
    let kept = match cache::lookup(&ask.inputs_key, &mut files) {
        Some(output) => output,
        // The first phase of a course built in two phases has the same map.
        None => {
            // A refused plan is told by the build that follows.
            let Plan::Phases(split) = plan_of(chosen, &modes_running, &mut Ok).ok()?.ok()? else {
                return None;
            };
            let program = crate::mods::course_builder(&chosen.mod_id).ok()?;
            cache::lookup(&split.first_key, &mut BuilderFiles { own: program.own })?
        }
    };
    let parts = course_build::from_output(&chosen.mod_id, kept)
        .ok()?
        .result
        .parts;
    tell_map(chosen, &parts);
    parts.map
}

/// The map of the course chosen for the race, told as `tell_map` tells it (the race goes on with
/// the first stage's map when the course has none).
pub fn tell_race_map() {
    let chosen = state().chosen.clone();
    if let (Some(chosen), Some(built)) = (chosen, built()) {
        tell_map(&chosen, &built.result.parts);
    }
}

/// Tells of the map of the course `chosen` that a build gave `parts` for: a course whose program
/// says why it has no map of its own is a mod's notice (once for the course and reason in a run),
/// and a course with none and no reason is a line of the log (it lies on its first stage's ground).
fn tell_map(chosen: &Chosen, parts: &rc2k_program::built::Parts) {
    let course = format!("{} stage {}", chosen.rally, chosen.drive + 1);
    tell_map_of(&chosen.mod_id, &course, &chosen.course_key(), parts);
}

/// `tell_map` of the course named `course`, of the mod `mod_id`, told once for each `key` and reason.
fn tell_map_of(mod_id: &str, course: &str, key: &str, parts: &rc2k_program::built::Parts) {
    use rc2k_core::programs::course_map::{self, CourseMap};
    match course_map::of(parts) {
        CourseMap::Own => {}
        CourseMap::FirstStage => crate::program_log::log(&format!(
            "race::program_course: {course} has no map of its own: its first stage's is used"
        )),
        CourseMap::Missing { reason } => crate::notices::notice_with_once(
            &format!("course with no map {key} {reason}"),
            rc2k_core::strings::own::id::COURSE_NO_MAP,
            &course_map::missing_detail(mod_id, course, reason),
        ),
    }
}

/// Builds the course `chosen` asks for when no build of it is kept, for the stage page's map: the
/// build is kept like a race's (the race then reads it), and `working` is run just before the
/// program starts, to tell the player. Escape stops it. Refused: the program could not be run or
/// what it built is not a course the game takes (the reason is in the log), or it was stopped.
pub fn build_for_page(
    o: crate::owners::Owners<'static>,
    chosen: &Chosen,
    working: impl FnOnce(),
) -> Result<(), Refused> {
    let refuse = |why: String| {
        crate::program_log::log(&format!("race::program_course: {}: {why}", chosen.rally));
        let text = format!("The course of {} could not be built: {why}", chosen.rally);
        Refused::from(Recover(Box::leak(text.into_boxed_str())))
    };
    let ask = Ask::of(chosen).ok_or_else(|| refuse("it cannot be asked for".to_owned()))?;
    let mut files = BuilderFiles {
        own: ask.program.own,
    };
    if cache::lookup(&ask.inputs_key, &mut files).is_some() {
        return Ok(());
    }
    let mut working = Some(working);
    let mut announce = || {
        if let Some(working) = working.take() {
            working();
        }
    };
    // A course built in two phases keeps its first phase, which is the map's.
    let plan_reads = match plan_of(chosen, &modes_started(o), &mut |plan| {
        wait_out(o, &chosen.rally, plan, &mut |_| Ok(()))
    })?
    .map_err(&refuse)?
    {
        Plan::Phases(split) => {
            build_first_phase(o, chosen, &split, &refuse, &mut |_| Ok(()), &mut announce)?;
            return Ok(());
        }
        Plan::OneCall { reads } => reads,
    };
    announce();
    let (recording, reads) = Recording::new(Box::new(files));
    let building = course_build::start(
        &chosen.mod_id,
        ask.program.module,
        ask.program.api,
        ask.input,
        Box::new(recording),
        Limits::standard(),
    )
    .map_err(|e| refuse(e.to_string()))?;
    let built = wait_for(o, &chosen.rally, building, &refuse, &mut |_| Ok(()))?;
    cache::store(
        &ask.route,
        &ask.inputs_key,
        &with_plan_reads(reads.reads(), plan_reads),
        &built.output,
    );
    BUILDS.fetch_add(1, Ordering::Relaxed);
    crate::program_log::log(&format!(
        "race::program_course: {} stage {} built in {} ms for the stage page",
        chosen.rally,
        chosen.drive + 1,
        built.stats.millis
    ));
    Ok(())
}

/// The most instructions the program may take to answer a plan: reading a document is a few
/// million, so a program that does not know the plan and builds the whole course is stopped.
const PLAN_FUEL: u64 = 2_000_000_000;

/// The input of a course's first phase, whoever asks for it (a race of the rally, or the editor
/// opened on the rally's target): the stages, the target and the entries that shape the build, with
/// nothing that does not (the rally's numbers and the entries' ids are not read by the first
/// phase), so that both ask for the same kept build.
fn first_phase_input(
    stages: &[StageInput],
    target: &str,
    before: &[EntryInput],
) -> Result<Vec<u8>, rc2k_core::programs::Refusal> {
    let entries: Vec<EntryInput> = before
        .iter()
        .map(|e| EntryInput {
            phase: e.phase,
            kind: e.kind,
            id: 0,
            payload: e.payload.clone(),
        })
        .collect();
    course_builder_input_for(
        HOST_REVISION,
        stages,
        &[],
        Some(&EditorInput {
            target,
            base: None,
            pack: false,
            entries: &entries,
        }),
    )
}

/// A race's course built in the editor's two phases: the first phase (the heavy build, kept on the
/// disk by the entries that shape it and the files it reads) and the second (the entries that
/// change the finished course, applied to the first phase's course in a moment). The course is the
/// same as the program's one build of it makes.
struct Split {
    target: String,
    /// The first phase's input, the key it is kept by and what its builds are builds of.
    first_input: Vec<u8>,
    first_key: key::InputsKey,
    first_route: cache::Route,
    /// The entries of the second phase.
    after: Vec<EntryInput>,
    /// The files the plan read (the document among them).
    reads: Vec<ReadFile>,
}

/// How the course of a race is built, as the program's plan says.
enum Plan {
    /// In one call. `reads`: the documents the game read for the plan, which the kept build is
    /// checked against beside the files the program reads.
    OneCall { reads: Vec<ReadFile> },
    /// In the editor's two phases.
    Phases(Split),
}

/// Where the modes of a mod are found for a plan that leaves the entries to its modes' documents:
/// the modes of the mod `mod_id`, or why they are not known.
type ModesOf<'a> = &'a dyn Fn(&str) -> Result<Vec<ModeSpec>, String>;

/// The modes of the mod, its interface program started first if it was waiting.
fn modes_started(
    o: crate::owners::Owners<'static>,
) -> impl Fn(&str) -> Result<Vec<ModeSpec>, String> {
    move |mod_id| Ok(crate::programs::session::mod_editor_modes(o, mod_id))
}

/// The modes of the mod when its interface program runs (nothing is started).
fn modes_running(mod_id: &str) -> Result<Vec<ModeSpec>, String> {
    crate::programs::session::running_mod_editor_modes(mod_id)
        .ok_or_else(|| format!("the program of {mod_id} has not started"))
}

/// How the race's course `chosen` is built: the program is asked which document its build reads
/// (its plan), and the course is built in the editor's two phases when the document has entries,
/// else in one call, the program's call waited for by `wait`. Inner Err: the program failed to give
/// its plan, gave one the game refuses, or its documents cannot be read, in words: the course is
/// not built. Outer Err: `wait`'s (the player stopped it).
fn plan_of(
    chosen: &Chosen,
    modes: ModesOf<'_>,
    wait: Waiter<'_>,
) -> Result<Result<Plan, String>, Refused> {
    if chosen.editor.is_some() {
        return Ok(Ok(Plan::OneCall { reads: Vec::new() }));
    }
    let started = std::time::Instant::now();
    let program = match crate::mods::course_builder(&chosen.mod_id) {
        Ok(program) => program,
        Err(why) => return Ok(Err(why)),
    };
    let settings = settings_of(chosen);
    let ask = match course_builder_plan_input(
        HOST_REVISION,
        &chosen.stages,
        &settings,
        chosen.document.as_deref(),
    ) {
        Ok(ask) => ask,
        Err(e) => return Ok(Err(format!("the plan cannot be asked for: {}", e.0))),
    };
    let limits = Limits {
        fuel: PLAN_FUEL,
        ..Limits::standard()
    };
    let module = Digest::of(&program.module);
    let api = program.api;
    let (recording, plan_reads) = Recording::new(Box::new(BuilderFiles { own: program.own }));
    let building = match course_build::start(
        &chosen.mod_id,
        program.module,
        api,
        ask,
        Box::new(recording),
        limits,
    ) {
        Ok(building) => building,
        Err(why) => return Ok(Err(format!("the program gave no plan: {why}"))),
    };
    let answer = wait(building)?.finish_raw();
    Ok(answer
        .map_err(|why| format!("the program gave no plan: {why}"))
        .and_then(|(bytes, _)| {
            plan_from(
                chosen,
                modes,
                &bytes,
                plan_reads.reads(),
                &module,
                api,
                started,
            )
        }))
}

/// The plan the program answered (`bytes`), its documents read; `reads`: the files the plan's
/// call read.
fn plan_from(
    chosen: &Chosen,
    modes: ModesOf<'_>,
    bytes: &[u8],
    reads: Vec<ReadFile>,
    module: &Digest,
    api: u32,
    started: std::time::Instant,
) -> Result<Plan, String> {
    let Some(plan) = read_plan(bytes)? else {
        return Ok(Plan::OneCall { reads: Vec::new() });
    };
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut reads = reads;
    if plan.mode_documents {
        let (entries, document_reads) =
            mode_document_entries(&chosen.mod_id, plan.target, &modes(&chosen.mod_id)?)?;
        reads.extend(document_reads);
        if entries.is_empty() {
            return Ok(Plan::OneCall { reads });
        }
        before = entries.before;
        after = entries.after;
    }
    for e in &plan.entries {
        let entry = EntryInput {
            phase: e.phase.code(),
            kind: e.kind,
            id: e.id,
            payload: e.payload.to_vec(),
        };
        if e.phase == rc2k_program::editor::entry::Phase::BeforeBuild {
            before.push(entry);
        } else {
            after.push(entry);
        }
    }
    let first_input = first_phase_input(&chosen.stages, plan.target, &before)
        .map_err(|e| format!("the plan's first phase is refused: {}", e.0))?;
    let first_key = key::inputs_key(Kind::CourseBuilder, api, module, &first_input);
    let first_route = first_phase_route(&chosen.mod_id, &chosen.stages, plan.target)
        .map_err(|e| format!("the plan's first phase is refused: {}", e.0))?;
    crate::program_log::log(&format!(
        "race::program_course: {}: plan of {} ({} entries before the build, {} after it) in {} ms",
        chosen.rally,
        plan.target,
        before.len(),
        after.len(),
        started.elapsed().as_millis()
    ));
    Ok(Plan::Phases(Split {
        target: plan.target.to_owned(),
        first_input,
        first_key,
        first_route,
        after,
        reads,
    }))
}

/// The entries of the documents of `target` of the mod's modes on a built course (as the editor
/// opened on the target reads them, numbered on across the modes), with the reads that tell when
/// they change. Refused: a document the mode does not read.
fn mode_document_entries(
    mod_id: &str,
    target: &str,
    modes: &[ModeSpec],
) -> Result<(PhaseEntries, Vec<ReadFile>), String> {
    let program = crate::mods::course_builder(mod_id)?;
    let (mut recording, reads) = Recording::new(Box::new(BuilderFiles { own: program.own }));
    let mut entries = PhaseEntries::default();
    let mut numbered = 0u32;
    for spec in modes
        .iter()
        .filter(|spec| spec.course != ModeCourse::OwnStage)
    {
        let mut read = |path: &str| match recording.load(
            &format!("{MODE_DOCUMENT}{path}"),
            rc2k_core::programs::limits::MAX_FILE_BYTES,
        ) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| format!("{path} is not UTF-8 text")),
            Err(FileError::NotFound) => Ok(None),
            Err(FileError::TooBig) => Err(format!("{path} is larger than a document may be")),
            Err(FileError::Failed(why)) => Err(format!("{path}: {why}")),
        };
        let found = phase_entries(target, spec, &mut read)
            .map_err(|why| format!("the document of mode {}: {why}", spec.id))?;
        let mut last = numbered;
        for mut entry in found.before.into_iter().chain(found.after) {
            entry.id += numbered;
            last = last.max(entry.id);
            if entry.phase == rc2k_program::editor::entry::Phase::BeforeBuild.code() {
                entries.before.push(entry);
            } else {
                entries.after.push(entry);
            }
        }
        numbered = last;
    }
    Ok((entries, reads.reads()))
}

/// The files a build read with those its plan read, each path once.
fn with_plan_reads(mut reads: Vec<ReadFile>, plan_reads: Vec<ReadFile>) -> Vec<ReadFile> {
    reads.extend(plan_reads);
    reads.sort_by(|a, b| a.path.cmp(&b.path));
    reads.dedup_by(|a, b| a.path == b.path);
    reads
}

/// The plan in the program's answer. `Ok(None)`: the program chose not to plan (no plan, or one
/// with no target). Err: the answer is not a plan the game takes.
fn read_plan(bytes: &[u8]) -> Result<Option<RacePlan<'_>>, String> {
    match RacePlan::read(bytes) {
        Ok(Some(plan)) if !plan.target.is_empty() => Ok(Some(plan)),
        Ok(_) => Ok(None),
        Err(why) => Err(format!("the program's plan is refused: {why}")),
    }
}

/// The first phase of `split`: read from the kept build, or built (`working` is run just before the
/// program starts) and kept. Refused: the program could not be run or what it built is not a course
/// the game takes, or it was stopped.
fn build_first_phase(
    o: crate::owners::Owners<'static>,
    chosen: &Chosen,
    split: &Split,
    refuse: &dyn Fn(String) -> Refused,
    mark: &mut dyn FnMut(u32) -> Result<(), Refused>,
    working: &mut dyn FnMut(),
) -> Result<(Built, Vec<ReadFile>), Refused> {
    let started = std::time::Instant::now();
    let program = crate::mods::course_builder(&chosen.mod_id).map_err(refuse)?;
    let (api, module) = (program.api, program.module);
    let mut files = BuilderFiles { own: program.own };
    if let Some((built, reads)) =
        cache::lookup_with_reads(&split.first_key, &mut files).and_then(|(output, reads)| {
            course_build::from_output(&chosen.mod_id, output)
                .ok()
                .map(|built| (built, reads))
        })
    {
        mark(100)?;
        crate::program_log::log(&format!(
            "race::program_course: {}: first phase read from the kept build ({} ms)",
            chosen.rally,
            started.elapsed().as_millis()
        ));
        return Ok((built, reads));
    }
    working();
    let (recording, reads) = Recording::new(Box::new(files));
    let building = course_build::start(
        &chosen.mod_id,
        module,
        api,
        split.first_input.clone(),
        Box::new(recording),
        Limits::standard(),
    )
    .map_err(|e| refuse(e.to_string()))?;
    let built = wait_for(o, &chosen.rally, building, refuse, mark)?;
    let reads = reads.reads();
    cache::store(&split.first_route, &split.first_key, &reads, &built.output);
    BUILDS.fetch_add(1, Ordering::Relaxed);
    crate::program_log::log(&format!(
        "race::program_course: {}: first phase built in {} ms",
        chosen.rally, built.stats.millis
    ));
    Ok((built, reads))
}

/// The course of `split` built: the first phase, then the second phase's entries applied to it,
/// with every file the plan and the two phases read.
fn build_in_phases(
    o: crate::owners::Owners<'static>,
    chosen: &Chosen,
    split: &Split,
    refuse: &dyn Fn(String) -> Refused,
    mark: &mut dyn FnMut(u32) -> Result<(), Refused>,
    working: &mut dyn FnMut(),
) -> Result<(Built, Vec<ReadFile>), Refused> {
    let (first, mut reads) = build_first_phase(o, chosen, split, refuse, mark, working)?;
    reads.extend(split.reads.iter().cloned());
    if split.after.is_empty() {
        return Ok((first, reads));
    }
    let input = course_builder_input_for(
        HOST_REVISION,
        &chosen.stages,
        &settings_of(chosen),
        Some(&EditorInput {
            target: &split.target,
            base: Some(&first.output),
            pack: true,
            entries: &split.after,
        }),
    )
    .map_err(|e| refuse(format!("the second phase's input {}", e.0)))?;
    let program = crate::mods::course_builder(&chosen.mod_id).map_err(refuse)?;
    let (recording, second_reads) = Recording::new(Box::new(BuilderFiles { own: program.own }));
    let second = course_build::start(
        &chosen.mod_id,
        program.module,
        program.api,
        input,
        Box::new(recording),
        Limits::standard(),
    )
    .and_then(course_build::Building::finish)
    .map_err(|e| refuse(format!("the second phase {e}")))?;
    reads.extend(second_reads.reads());
    // One entry per path (the first phase and the plan may read the same file).
    reads.sort_by(|a, b| a.path.cmp(&b.path));
    reads.dedup_by(|a, b| a.path == b.path);
    crate::program_log::log(&format!(
        "race::program_course: {}: second phase of {} entries in {} ms",
        chosen.rally,
        split.after.len(),
        second.stats.millis
    ));
    Ok((second, reads))
}

/// The program's job for the editor's second phase on `base` (the first phase's output) with
/// `entries`: the program, and its input.
fn second_phase_job(
    chosen: &Chosen,
    base: &[u8],
    entries: &[EntryInput],
) -> Result<(crate::mods::BuilderProgram, Vec<u8>), String> {
    let editor = chosen
        .editor
        .as_ref()
        .ok_or("the course is not the editor's")?;
    if !editor.two_phases {
        return Err("the mode has no second phase".to_owned());
    }
    let settings = settings_of(chosen);
    let input = course_builder_input_for(
        HOST_REVISION,
        &chosen.stages,
        &settings,
        Some(&EditorInput {
            target: &editor.target,
            base: Some(base),
            pack: false,
            entries,
        }),
    )
    .map_err(|e| format!("the input {}", e.0))?;
    let program = crate::mods::course_builder(&chosen.mod_id)?;
    Ok((program, input))
}

/// The editor's second phase run to its end on the first phase's `output`.
fn run_second_phase(
    chosen: &Chosen,
    output: &[u8],
    entries: &[EntryInput],
) -> Result<Built, String> {
    let (program, input) = second_phase_job(chosen, output, entries)?;
    course_build::run(
        &chosen.mod_id,
        program.module,
        program.api,
        input,
        Box::new(BuilderFiles { own: program.own }),
        Limits::standard(),
    )
    .map_err(|e| e.to_string())
}

/// Starts the editor's second phase on the course that is built: the program is given the first
/// phase's output and the entries it applies. Refused, in words: no editor build is chosen or built,
/// or its mode has no second phase.
#[cfg(debug_ui)]
pub fn start_second_phase(entries: &[EntryInput]) -> Result<course_build::Building, String> {
    let (chosen, base) = {
        let kept = state();
        (kept.chosen.clone(), kept.output.clone())
    };
    let chosen = chosen.ok_or("no course is chosen")?;
    let base = base.ok_or("the course is not built")?;
    let (program, input) = second_phase_job(&chosen, &base, entries)?;
    course_build::start(
        &chosen.mod_id,
        program.module,
        program.api,
        input,
        Box::new(BuilderFiles { own: program.own }),
        Limits::standard(),
    )
    .map_err(|e| e.to_string())
}

/// The editor's first phase being built again for other before-build entries: on the programs'
/// worker, or read from the kept builds at once.
#[cfg(debug_ui)]
pub struct FirstPhaseAgain {
    mod_id: String,
    /// The entries it is built for, as the document has them.
    entries: Vec<EntryInput>,
    key: key::InputsKey,
    /// What the build is kept as a build of: the course of the stages and the document,
    /// whatever its entries.
    route: cache::Route,
    how: FirstPhaseHow,
}

#[cfg(debug_ui)]
enum FirstPhaseHow {
    /// The kept build of that input.
    Kept(Box<Built>),
    Running {
        building: course_build::Building,
        reads: cache::ReadLog,
    },
}

#[cfg(debug_ui)]
impl FirstPhaseAgain {
    /// How far the program says it is, from 0 to 1.
    pub fn progress(&self) -> f32 {
        match &self.how {
            FirstPhaseHow::Kept(_) => 1.0,
            FirstPhaseHow::Running { building, .. } => building.progress(),
        }
    }

    pub fn is_finished(&self) -> bool {
        match &self.how {
            FirstPhaseHow::Kept(_) => true,
            FirstPhaseHow::Running { building, .. } => building.is_finished(),
        }
    }

    /// The build is not wanted any more: the program ends at its next call to the game.
    pub fn cancel(&self) {
        if let FirstPhaseHow::Running { building, .. } = &self.how {
            building.cancel();
        }
    }

    /// Waits for the end and makes the built course the editor's: the course that is built, with
    /// no second phase applied yet, for the next load of the scene and the second phases that
    /// follow. The build is kept on disk as the opening's is. Refused, in words: the program
    /// failed or gave no course the game takes (the course built before stays the editor's).
    ///
    /// `check` looks at the course before it is made the editor's: what it refuses is not taken,
    /// what it gives is handed back.
    pub fn finish<T>(
        self,
        check: impl FnOnce(&Prepared) -> Result<T, String>,
    ) -> Result<(Arc<Prepared>, T), String> {
        let built = match self.how {
            FirstPhaseHow::Kept(built) => *built,
            FirstPhaseHow::Running { building, reads } => {
                let built = building.finish().map_err(|e| format!("the program {e}"))?;
                cache::store(&self.route, &self.key, &reads.reads(), &built.output);
                BUILDS.fetch_add(1, Ordering::Relaxed);
                crate::program_log::log(&format!(
                    "race::program_course: the editor's first phase of {} built again in {} ms",
                    self.mod_id, built.stats.millis
                ));
                built
            }
        };
        let Built { result, output, .. } = built;
        let prepared = Arc::new(Prepared::new(result).map_err(|e| format!("the result {e}"))?);
        let checked = check(&prepared)?;
        let mut kept = state();
        let Some(editor) = kept.chosen.as_mut().and_then(|c| c.editor.as_mut()) else {
            return Err("the course is not the editor's any more".to_owned());
        };
        editor.entries = self.entries;
        editor.after_entries.clear();
        crate::race::sections::offer(prepared.sections());
        if let Some(record) = kept.record.as_mut() {
            record.course = Digest::of(&output);
        }
        kept.built = Some(prepared.clone());
        kept.output = Some(Arc::new(output));
        kept.first_phase = None;
        kept.spare_points = 0;
        Ok((prepared, checked))
    }
}

/// Starts the editor's first phase again for the before-build entries `entries` (the document's,
/// as it is now). Refused, in words: no editor build is chosen, or the program cannot be run.
#[cfg(debug_ui)]
pub fn start_first_phase(entries: &[EntryInput]) -> Result<FirstPhaseAgain, String> {
    let chosen = state().chosen.clone().ok_or("no course is chosen")?;
    let editor = chosen
        .editor
        .as_ref()
        .ok_or("the course is not the editor's")?;
    let program = crate::mods::course_builder(&chosen.mod_id)?;
    let input = first_phase_input(&chosen.stages, &editor.target, entries)
        .map_err(|e| format!("the input {}", e.0))?;
    let module = Digest::of(&program.module);
    let key = key::inputs_key(Kind::CourseBuilder, program.api, &module, &input);
    let route = first_phase_route(&chosen.mod_id, &chosen.stages, &editor.target)
        .map_err(|e| format!("the input {}", e.0))?;
    let mut files = BuilderFiles { own: program.own };
    let how = match cache::lookup(&key, &mut files)
        .and_then(|output| course_build::from_output(&chosen.mod_id, output).ok())
    {
        Some(built) => FirstPhaseHow::Kept(Box::new(built)),
        None => {
            let (recording, reads) = Recording::new(Box::new(files));
            let building = course_build::start(
                &chosen.mod_id,
                program.module,
                program.api,
                input,
                Box::new(recording),
                Limits::standard(),
            )
            .map_err(|e| e.to_string())?;
            FirstPhaseHow::Running { building, reads }
        }
    };
    Ok(FirstPhaseAgain {
        mod_id: chosen.mod_id.clone(),
        entries: entries.to_vec(),
        key,
        route,
        how,
    })
}

/// The settings a rally's numbers are given to the program as.
fn settings_of(chosen: &Chosen) -> Vec<SettingInput> {
    chosen
        .args
        .iter()
        .map(|(name, value)| SettingInput {
            name: name.clone(),
            kind: rc2k_program::tags::course_builder::SETTING_INT,
            value: *value,
        })
        .collect()
}

/// Whether the chosen course is driven the way the game's other group of stages is (its stages
/// reversed): the time trial's other table of best times holds the drives of such a course.
pub fn reversed() -> bool {
    state()
        .chosen
        .as_ref()
        .is_some_and(|c| c.stages.first().is_some_and(|s| s.backwards))
}

/// The content id of the rally the chosen course is of, and the place of its stage (from 0).
pub fn rally_id() -> Option<(String, usize)> {
    state().chosen.as_ref().map(|c| (c.rally.clone(), c.drive))
}

/// The rules of play on the chosen course.
pub fn rules() -> Option<rc2k_core::mods::rally::ResolvedRules> {
    state().chosen.as_ref().map(|c| c.rules)
}

#[cfg(test)]
mod plan_tests {
    use super::read_plan;
    use rc2k_program::editor::build_in::RacePlan;

    #[test]
    fn a_plan_with_a_target_is_taken() {
        let bytes = RacePlan::new("wales", Vec::new()).write().unwrap();
        assert_eq!(read_plan(&bytes).unwrap().unwrap().target, "wales");
        // A typed builder's plan: the game reads the entries from the modes' documents.
        let bytes = RacePlan::of_mode_documents("sample_fwd").write().unwrap();
        let plan = read_plan(&bytes).unwrap().unwrap();
        assert_eq!(plan.target, "sample_fwd");
        assert!(plan.mode_documents);
    }

    #[test]
    fn a_program_that_does_not_plan_is_not_refused() {
        let empty = RacePlan::new("", Vec::new()).write().unwrap();
        assert!(read_plan(&empty).unwrap().is_none());
    }

    #[test]
    fn an_answer_that_is_no_plan_is_refused_with_its_reason() {
        let why = read_plan(&[1, 2, 3]).unwrap_err();
        assert!(why.starts_with("the program's plan is refused: "), "{why}");
    }
}

#[cfg(test)]
mod map_tests {
    use super::tell_map_of;
    use rc2k_program::built::{Map, Parts};

    #[test]
    fn a_course_whose_program_says_why_it_has_no_map_raises_a_notice_once() {
        let reason = "map test: the stages' maps cannot be joined";
        let parts = Parts {
            no_map: Some(reason.to_owned()),
            ..Parts::default()
        };
        tell_map_of("connected", "connected:connected stage 2", "key", &parts);
        tell_map_of("connected", "connected:connected stage 2", "key", &parts);
        let raised = crate::notices::raised_with(reason);
        assert_eq!(raised.len(), 1, "{raised:?}");
        assert!(raised[0].contains("mod connected, connected:connected stage 2"));
        // A course with its map, or on its first stage's ground, raises none.
        let quiet = "map test: quiet";
        for parts in [
            Parts::default(),
            Parts {
                map: Some(Map::default()),
                ..Parts::default()
            },
        ] {
            tell_map_of("connected", quiet, "other key", &parts);
        }
        assert!(crate::notices::raised_with(quiet).is_empty());
    }
}
