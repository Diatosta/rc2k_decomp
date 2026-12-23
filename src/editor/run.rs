//! The editor's run: asked for from the advanced page, opened in the menu loop's next frame as
//! the developers' test race is (the stage loads as for a race), then its own loop in the
//! place of the race's: the keys and the gamepad, the free camera, the scene made to show the
//! edits (faces taken away, points moved), and the frame drawn without the race's HUD. No physics
//! step runs, so nothing moves, no clock runs, no computer driver starts and no result is made.

use super::list;
use super::load;
use super::state::{
    self, Built, Camera, Editor, FIRST_SPEED, Facts, Mode, NewKind, NewStageForm, SPEEDS,
    Signature, StageTarget, Target, TextureEntry, Tool,
};
use crate::errors::Refused;
use crate::owners::Owners;
use crate::programs::mode_documents::PhaseEntries;
use crate::race::owner::Race;
use rc2k_core::math::portable;
use rc2k_core::race::faces::{
    BYTE_TEXTURES, HIGH_TEXTURES_AT, MOST_TEXTURES, high_textures_byte, second_texture_of,
    texture_of,
};
use rc2k_core::race::loading::MOD_COURSE_ROOM;
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::describe::{classify, flatness, surface_name};
use rc2k_core::stage_edit::edits::{Base, EditList};
use rc2k_core::stage_edit::image::{CourseImage, MARKER, UNIT, face_cell, is_drawn, switches};
use rc2k_core::stage_edit::look::{Look, switch};
use rc2k_core::stage_edit::new_stage::{self, FlatSpec};
use rc2k_core::stage_edit::pad::{PadActions, PadTracker};
use rc2k_core::stage_edit::session::Session;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

/// The editor opened the debug window for its panel (it is closed with the editor).
static OPENED_UI: AtomicBool = AtomicBool::new(false);

/// The editor is asked for.
static WANTED: AtomicBool = AtomicBool::new(false);

/// The stage is to be loaded again with the edits in its course (the editor's loop has ended for that).
static RELOAD: AtomicBool = AtomicBool::new(false);

/// From where the editor's loop ended for the stage to be loaded again: the load is timed from it.
static RELOAD_ASKED: std::sync::Mutex<Option<super::step_time::StepTime>> =
    std::sync::Mutex::new(None);

/// How long after the last edit the scene is made again, when the edits need it, in seconds.
const RELOAD_AFTER: f64 = 1.2;

/// The stage the list was left on last: where it opens next time.
static LAST: std::sync::Mutex<list::Choice> =
    std::sync::Mutex::new(list::Choice::Game(FIRST_STAGE));

/// The editor is to be opened again on the stage the list was left on, with no list shown (it
/// was closed for a test drive).
static COME_BACK: AtomicBool = AtomicBool::new(false);

/// Asks for the editor again on the stage of the mod `mod_id` named `name`, at the menu's next
/// frame: the list is not shown.
pub(super) fn come_back_to_mod_stage(mod_id: &str, name: &str) {
    remember_mod_stage(mod_id, name);
    COME_BACK.store(true, Ordering::Relaxed);
    ask();
}

/// The same for the game's stage `course`, edited into a mod's edit list.
pub(super) fn come_back_to_game_stage(course: u32) {
    *LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = list::Choice::Game(course);
    *LAST_MOD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    COME_BACK.store(true, Ordering::Relaxed);
    ask();
}

/// The stage of a mod the list was left on, or a new stage was saved as, by its mod and its folder
/// name (the list's numbers change when the mods are read again): where the list opens next time
/// when it is set.
static LAST_MOD: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// A stage of a mod was opened or saved: the list opens on it next time.
pub(super) fn remember_mod_stage(mod_id: &str, stage: &str) {
    *LAST_MOD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((mod_id.to_owned(), stage.to_owned()));
}

/// Whether the list was left on a stage of a mod (the place of it is `last_mod_choice`).
fn last_mod_is_set() -> bool {
    LAST_MOD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

/// The place in the list of the stage of a mod last opened or saved, when it is still there.
fn last_mod_choice() -> Option<list::Choice> {
    let (mod_id, name) = LAST_MOD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()?;
    crate::mods::stages()
        .iter()
        .position(|s| s.content_id.mod_id.to_string() == mod_id && s.def.id == name)
        .map(list::Choice::Mod)
}

/// The last course of the game opened: the stage a new stage takes its road and ground from.
static LOOK: AtomicU32 = AtomicU32::new(FIRST_STAGE);

/// The course the list and a new stage start from: the courses below it are the game's short test
/// courses, which have no route notes (the developers' test race refuses them too).
const FIRST_STAGE: u32 = 0x15;

/// The face type byte nothing draws or uses: how a face taken away is hidden in the scene.
const HIDDEN: u8 = 0x80;
/// Where a drawn face's four corner points are in its bytes.
const CORNERS_AT: usize = 4;

/// Where a face record's four corner lights begin.
const LIGHTS_AT: u32 = 0x14;
/// Where a face keeps the opacity of its second picture at its four corners.
const OPACITY_AT: u32 = 0x22;
/// The light the Light section starts at, and the step of its darken and lighten buttons.
const DEFAULT_LIGHT: i32 = 128;
const DEFAULT_LIGHT_STEP: i32 = 16;
/// The lamp light the Light section's lamp field starts at (a stage's lamp-lit road has about it).
const DEFAULT_LAMP: i32 = 160;

/// The scan codes of the keys (the game's key tables).
pub(super) mod key {
    pub const ESCAPE: usize = 0x01;
    pub const BACKSPACE: usize = 0x0E;
    pub const SPACE: usize = 0x39;
    pub const CONTROL: usize = 0x1D;
    pub const SHIFT: usize = 0x2A;
    pub const W: usize = 0x11;
    pub const A: usize = 0x1E;
    pub const S: usize = 0x1F;
    pub const D: usize = 0x20;
    pub const Q: usize = 0x10;
    pub const E: usize = 0x12;
    pub const C: usize = 0x2E;
    pub const P: usize = 0x19;
    pub const M: usize = 0x32;
    pub const R: usize = 0x13;
    pub const Z: usize = 0x2C;
    pub const V: usize = 0x2F;
    pub const B: usize = 0x30;
    pub const COMMA: usize = 0x33;
    pub const PERIOD: usize = 0x34;
    pub const O: usize = 0x18;
    pub const Y: usize = 0x15;
    pub const DELETE: usize = 0x6E;
    pub const TAB: usize = 0x0F;
    pub const N: usize = 0x31;
    pub const T: usize = 0x14;
    pub const F1: usize = 0x3B;
    pub const F2: usize = 0x3C;
    pub const F3: usize = 0x3D;
    pub const F4: usize = 0x3E;
    pub const F9: usize = 0x43;
    pub const ZERO: usize = 0x0B;
    pub const MINUS: usize = 0x0C;
    pub const EQUALS: usize = 0x0D;
    pub const ONE: usize = 0x02;
    pub const TWO: usize = 0x03;
    pub const THREE: usize = 0x04;
    pub const FOUR: usize = 0x05;
    pub const FIVE: usize = 0x06;
    pub const G: usize = 0x22;
    pub const F: usize = 0x21;
    pub const L: usize = 0x26;
    pub const K: usize = 0x25;
    pub const LEFT_BRACKET: usize = 0x1A;
    pub const RIGHT_BRACKET: usize = 0x1B;
    pub const H: usize = 0x23;
    pub const J: usize = 0x24;
    pub const X: usize = 0x2D;
    pub const I: usize = 0x17;
    pub const ENTER: usize = 0x1C;
    pub const ALT: usize = 0x38;
    pub const KEYPAD_PLUS: usize = 0x4E;
    pub const PAD_1: usize = 0x4F;
    pub const PAD_3: usize = 0x51;
    pub const PAD_5: usize = 0x4C;
    pub const PAD_7: usize = 0x47;
    pub const PAD_9: usize = 0x49;
    pub const KEYPAD_MINUS: usize = 0x4A;
    pub const RIGHT_SHIFT: usize = 0x36;
    pub const RIGHT_CONTROL: usize = 0x61;
    pub const UP: usize = 0x66;
    pub const LEFT: usize = 0x68;
    pub const RIGHT: usize = 0x69;
    pub const DOWN: usize = 0x6B;
    pub const PAGE_UP: usize = 0x67;
    pub const PAGE_DOWN: usize = 0x6C;
}

/// The race's steps in a second (the step clock counts hundredths).
const STEPS_PER_SECOND: f64 = 100.0;

/// How fast the gamepad's right stick turns the camera at full travel, in radians a second.
const PAD_TURN: f64 = 2.0;

/// The step of a nudge the editor starts with, in units.
const FIRST_STEP: f32 = 0.5;

/// How much faster the shift key makes the camera fly.
const SHIFT_FACTOR: f64 = 4.0;

/// How far behind the car and how high above it "behind the car" puts the camera, in units.
const BEHIND: f64 = 14.0;
const ABOVE: f64 = 5.0;

/// How far from a face "show me" puts the camera, in units.
const LOOK_AT_DISTANCE: f64 = 14.0;
/// How far from an object "show me" puts the camera: this many times the object's longest side,
/// but not nearer or farther than the two bounds (units); how far up the object it looks (its
/// middle, above the ground it stands on) and how far down it looks (radians).
const LOOK_AT_OBJECT_SIDES: f64 = 1.3;
const LOOK_AT_OBJECT_NEAREST: f64 = 6.0;
const LOOK_AT_OBJECT_FARTHEST: f64 = 24.0;
const LOOK_AT_OBJECT_HEIGHT: f64 = 1.2;
const LOOK_AT_OBJECT_PITCH: f64 = -0.25;

/// The most a frame's time counts for in the camera's flying, so that a stall does not throw
/// the camera.
const LONGEST_FRAME: f64 = 0.1;

/// The pitch the camera may not pass, in radians: the top and bottom views look straight along it.
const MOST_PITCH: f64 = rc2k_core::stage_edit::ortho::STRAIGHT_PITCH;

/// The engine's pitch turns the other way from the editor's (a positive engine pitch looks down).
pub(super) const PITCH_SIGN: f64 = -1.0;

/// Asks for the editor at the menu's next frame.
pub fn ask() {
    WANTED.store(true, Ordering::Relaxed);
}

/// A mod's mode on a course its program builds, asked for by the mod's menu entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramRequest {
    pub mod_id: String,
    /// The mode's id (`modid:name`).
    pub mode: String,
    /// The target's key.
    pub target: String,
}

static PROGRAM: std::sync::Mutex<Option<ProgramRequest>> = std::sync::Mutex::new(None);

/// Asks for the editor on a mod's mode and target at the menu's next frame.
pub fn ask_program(request: ProgramRequest) {
    *PROGRAM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(request);
    ask();
}

/// The stage of a refused mod the editor is asked for on, by its mod and its folder's name.
static REPAIR: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// Asks for the editor at the menu's next frame on the stage `stage` of the refused mod `mod_id`, to
/// be put right.
pub fn ask_repair(mod_id: &str, stage: &str) {
    *REPAIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((mod_id.to_owned(), stage.to_owned()));
    ask();
}

/// The stage `stage` of the refused mod `mod_id` made the one the scene loads, and what the editor
/// opens it with. `None`: told to the player, nothing opens.
fn repair_opening(mod_id: &str, stage: &str) -> Option<Opening> {
    let opened = match crate::mods::repair::open(mod_id, stage) {
        Ok(opened) => opened,
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: the stage {stage} of the refused mod {mod_id} does not open: {why}"
            ));
            crate::notices::notice(&format!("The editor does not open: {why}"));
            return None;
        }
    };
    crate::program_log::log(&format!(
        "editor: the stage {stage} of the refused mod {mod_id} is opened to be put right: {}",
        crate::mods::repair::in_a_line(&opened.told.faults)
    ));
    crate::race::program_course::finish();
    crate::mods::stage_redirect::select_to_repair(opened.selected);
    let def = &opened.written.def;
    Some(Opening {
        stage: def.base_course,
        target: Target::Stage(StageTarget {
            name: def.id.clone(),
            display: def.name.clone(),
        }),
        mod_id: Some(mod_id.to_owned()),
        new_stage: false,
        details: def.details.clone(),
        times_left_out: def.times_left_out.clone(),
        looks: Vec::new(),
        program: None,
        repair: Some(Repair {
            told: opened.told,
            start: opened.written.start,
            duration: opened.written.duration,
        }),
    })
}

/// The entries of the mode's document files, those of the first phase and those of the second.
fn document_entries(
    request: &ProgramRequest,
    spec: &rc2k_program::editor::mode::ModeSpec,
) -> Result<PhaseEntries, String> {
    crate::programs::mode_documents::phase_entries(&request.target, spec, &mut |path| {
        super::document_file::read(&request.mod_id, path)
    })
}

/// What the editor is opened on.
struct Opening {
    /// The game's stage the scene is of.
    stage: u32,
    target: Target,
    /// The mod the edits are saved into.
    mod_id: Option<String>,
    /// A new stage of a mod is being made.
    new_stage: bool,
    /// What the stage of a mod sets itself over its base stage's.
    details: rc2k_core::mods::stage::StageDetails,
    /// Why the stage's times made for each timed place were left out when the mod was read.
    times_left_out: Option<String>,
    /// The stages a new stage may take its look from (`NewStageForm::looks`).
    looks: Vec<(u32, String)>,
    /// The mode of a mod and its target, when the course is one the mod's program builds.
    program: Option<ProgramRequest>,
    /// What is wrong with the stage's mod, when it is one the game refuses.
    repair: Option<Repair>,
}

/// What a stage of a refused mod is opened with beside its own files.
struct Repair {
    told: std::sync::Arc<rc2k_core::mods::repair::Told>,
    /// The start and the total time as the manifest has them.
    start: Option<String>,
    duration: Option<String>,
}

impl Repair {
    /// Whether the stage `name` has a fault at a place `wanted`.
    fn has(&self, name: &str, wanted: impl Fn(&rc2k_core::mods::repair::Place) -> bool) -> bool {
        self.told
            .faults
            .iter()
            .any(|f| f.stage.as_deref() == Some(name) && wanted(&f.place))
    }
}

/// The stage choice of a mod's mode: the first stage of the game the player has (the course is the
/// program's, the stage only carries the scene), after the course the program builds for the
/// target is chosen. `None`: told to the player, nothing opens.
fn program_opening(o: Owners<'static>, request: &ProgramRequest) -> Option<Opening> {
    let refuse = |why: &str| {
        crate::program_log::log(&format!(
            "editor: {} on {}: {why}",
            request.mode, request.target
        ));
        crate::notices::notice(&format!("The editor does not open: {why}"));
        None
    };
    let Some(spec) = crate::programs::session::editor_modes(o)
        .into_iter()
        .find(|(mod_id, spec)| *mod_id == request.mod_id && spec.id == request.mode)
        .map(|(_, spec)| spec)
    else {
        return refuse("the mod's mode is not there (is the mod on?)");
    };
    if !spec.course.is_built() {
        return refuse("the mode has no course of its own to open");
    }
    // The drive the target is a document of: the rally files in force decide, and the course is
    // its stages as a race on it would ask for them.
    let Some(found) = crate::mods::drive_documents(&request.mod_id)
        .into_iter()
        .find(|d| d.document.target == request.target)
    else {
        return refuse("no drive of a rally in force has that document (is its mod on?)");
    };
    let drive_stages = found
        .rally
        .stage_inputs(found.document.drive, found.document.backward);
    let present = present_courses(o);
    let Some(stage) = rc2k_core::mods::rally::COURSES
        .iter()
        .copied()
        .find(|&n| present(n))
    else {
        return refuse("no stage of the game was found for the scene");
    };
    // The entries of the document's files that take part before the build are the first phase's.
    let entries = match document_entries(request, &spec) {
        Ok(entries) => entries,
        Err(why) => return refuse(&format!("the document's files are not read: {why}")),
    };
    crate::mods::stage_redirect::clear();
    crate::race::program_course::choose(Some(crate::race::program_course::Chosen {
        rally: format!("the editor's {}", request.mode),
        drive: 0,
        mod_id: request.mod_id.clone(),
        args: Vec::new(),
        stages: drive_stages,
        document: None,
        expect: None,
        may_differ: false,
        rules: rc2k_core::mods::rally::ResolvedRules {
            damage: rc2k_core::mods::rally::Damage::AsStage,
            tyres: false,
        },
        editor: Some(crate::race::program_course::EditorBuild {
            target: request.target.clone(),
            two_phases: spec.course == rc2k_program::editor::mode::ModeCourse::BuiltInTwoPhases,
            entries: entries.before,
            after_entries: entries.after,
        }),
    }));
    Some(Opening {
        stage,
        target: Target::Program,
        mod_id: Some(request.mod_id.clone()),
        new_stage: false,
        details: Default::default(),
        times_left_out: None,
        looks: Vec::new(),
        program: Some(request.clone()),
        repair: None,
    })
}

/// Whether any of the game's courses the editor opens is known to be there (the menus do not look
/// for them: a race's start does).
fn courses_known(o: Owners<'static>) -> bool {
    let switches = o.race.shared.switches.borrow();
    rc2k_core::mods::rally::COURSES
        .iter()
        .any(|&n| switches.course_present[n as usize] != 0)
}

/// Whether the game has course `n`. The courses are looked for first when no race has yet, so
/// the list reaches the game's stages.
fn present_courses(o: Owners<'static>) -> impl Fn(u32) -> bool {
    if !courses_known(o)
        && let Err(why) = crate::race::find_present_courses::find_present_courses(o.race, o.scene)
    {
        crate::program_log::log(&format!(
            "editor: the courses cannot be looked for: {why:?}"
        ));
    }
    move |n| o.race.shared.switches.borrow().course_present[n as usize] != 0
}

/// The game's stages a new stage may take its look from, with the names the stage list shows.
fn look_choices(o: Owners<'static>, present: impl Fn(u32) -> bool) -> Vec<(u32, String)> {
    rc2k_core::mods::rally::COURSES
        .iter()
        .copied()
        .filter(|&course| present(course))
        .filter_map(|course| {
            let label = list::game_name(o, course).ok()?;
            Some((course, String::from_utf8_lossy(&label).into_owned()))
        })
        .collect()
}

/// What a new stage's editor takes over when it is opened again on another stage's look.
struct Carried {
    stage: u32,
    form: NewStageForm,
    details: super::details_ui::State,
}

/// The stage the editor is to be opened on again, for the new stage's look (`Editor::form`).
static REOPEN: std::sync::Mutex<Option<Carried>> = std::sync::Mutex::new(None);
/// What the editor opened again starts with.
static CARRIED: std::sync::Mutex<Option<Carried>> = std::sync::Mutex::new(None);

/// A menu's frame: opens the editor if it was asked for; true if it ran. The stage is loaded again,
/// with the edits in its course, whenever the editor asks for it (`prepare_reload`).
pub fn serve(o: Owners<'static>) -> Result<bool, Refused> {
    if !WANTED.swap(false, Ordering::Relaxed) {
        return Ok(false);
    }
    // The editor makes and tests mods, and a mod's course is read through them: not in safe mode.
    if crate::mods::safe_mode() {
        PROGRAM
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        REPAIR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        crate::mods::refuse_in_safe_mode();
        return Ok(true);
    }
    let asked = PROGRAM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    let to_repair = REPAIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    let mut opening = if let Some(request) = asked {
        let Some(opening) = program_opening(o, &request) else {
            return Ok(true);
        };
        opening
    } else if let Some((mod_id, stage)) = to_repair {
        let Some(opening) = repair_opening(&mod_id, &stage) else {
            return Ok(true);
        };
        opening
    } else {
        let last = last_mod_choice().unwrap_or_else(|| {
            *LAST
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        });
        let choice = if COME_BACK.swap(false, Ordering::Relaxed) {
            // Back from a test drive: no list, the stage it was on. A stage of a mod that the
            // mods do not have any more is not replaced by another.
            if last_mod_is_set() && last_mod_choice().is_none() {
                crate::program_log::log("editor: the stage the editor came back to is not found");
                return Ok(true);
            }
            last
        } else {
            let Some(choice) = list::pick(o, present_courses(o), last)? else {
                return Ok(true);
            };
            choice
        };
        *LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = choice;
        match choice {
            list::Choice::Mod(k) => {
                if let Some(made) = crate::mods::stages().get(k) {
                    remember_mod_stage(&made.content_id.mod_id.to_string(), &made.def.id);
                }
            }
            // Another kind of choice is where the list opens next time.
            _ => {
                *LAST_MOD
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            }
        }
        if let list::Choice::Mode(k) = choice {
            let Some(target) = list::mode_targets(o).into_iter().nth(k) else {
                crate::program_log::log("editor: the mode's target chosen is not there any more");
                return Ok(true);
            };
            let request = ProgramRequest {
                mod_id: target.mod_id,
                mode: target.mode,
                target: target.target,
            };
            let Some(opening) = program_opening(o, &request) else {
                return Ok(true);
            };
            opening
        } else if let list::Choice::Repair(k) = choice {
            let Some(to) = crate::mods::repair::all_offered().into_iter().nth(k) else {
                crate::program_log::log("editor: the stage to put right is not there any more");
                return Ok(true);
            };
            let Some(opening) = repair_opening(&to.mod_id, &to.stage) else {
                return Ok(true);
            };
            opening
        } else {
            let new_stage = choice == list::Choice::New;
            let (stage, target, mod_id, details, times_left_out) = match choice {
                list::Choice::Game(course) => {
                    LOOK.store(course, Ordering::Relaxed);
                    (course, Target::Edits, None, Default::default(), None)
                }
                // A new stage's page starts with no description, not the base stage's text.
                list::Choice::New => (
                    LOOK.load(Ordering::Relaxed),
                    Target::Edits,
                    None,
                    rc2k_core::mods::stage::StageDetails {
                        description: Some(String::new()),
                        ..Default::default()
                    },
                    None,
                ),
                list::Choice::Mode(_) | list::Choice::Repair(_) => {
                    return Err(crate::errors::BadInput(
                        "a mode's target or a refused stage was taken as a stage of the list",
                    )
                    .into());
                }
                list::Choice::Mod(k) => {
                    let Some(made) = crate::mods::stages().into_iter().nth(k) else {
                        crate::program_log::log(
                            "editor: the stage chosen is not among the mods' any more",
                        );
                        return Ok(true);
                    };
                    // The mod's course is read where the game's base stage's would be.
                    crate::race::program_course::finish();
                    crate::mods::stage_redirect::select(Some(&made));
                    let target = Target::Stage(StageTarget {
                        name: made.def.id.clone(),
                        display: made.def.name.clone(),
                    });
                    (
                        made.def.base_course,
                        target,
                        Some(made.content_id.mod_id.to_string()),
                        // A length that is the route's is no setting of the stage's own.
                        rc2k_core::mods::stage::StageDetails {
                            length_m: made
                                .def
                                .details
                                .length_m
                                .filter(|_| !made.length_from_route),
                            ..made.def.details.clone()
                        },
                        made.def.times_left_out.clone(),
                    )
                }
            };
            let looks = if new_stage {
                look_choices(o, present_courses(o))
            } else {
                Vec::new()
            };
            Opening {
                stage,
                target,
                mod_id,
                new_stage,
                details,
                times_left_out,
                looks,
                program: None,
                repair: None,
            }
        }
    };
    crate::program_log::log(&format!("editor: stage {} opened", opening.stage));
    load::hold_raw(true);
    // The first load of a course with faces the game cannot draw is of a copy without their textures;
    // the editor still takes the file as it is (`load::take_raw`).
    if let Some(repair) = &opening.repair
        && let Target::Stage(stage) = &opening.target
        && repair.has(&stage.name, |p| {
            matches!(p, rc2k_core::mods::repair::Place::Faces(_))
        })
    {
        give_drawable_course();
    }
    crate::race::frame_draw::FREE_VIEW.store(true, Ordering::Relaxed);
    let mut resume = false;
    let result = loop {
        let stage = opening.stage;
        RELOAD.store(false, Ordering::Relaxed);
        // The stage loaded again with the edits does not show the loading screen over the scene.
        crate::race::loading_bar_frame::QUIET.store(resume, Ordering::Relaxed);
        let done = crate::debug::dev_front_end::run_stage(o, stage, &|race, o| {
            open(race, o, &opening, resume)
        });
        if done.is_err() {
            break done;
        }
        let reopen = REOPEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(carried) = reopen {
            // The new stage takes the look of another stage: the editor is opened on that one, blank
            // again, with the form as it was.
            crate::program_log::log(&format!(
                "editor: the new stage takes the look of stage {}",
                carried.stage
            ));
            opening.stage = carried.stage;
            LOOK.store(carried.stage, Ordering::Relaxed);
            *CARRIED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(carried);
            state::close();
            resume = false;
            continue;
        }
        if !RELOAD.load(Ordering::Relaxed) {
            break done;
        }
        crate::program_log::log(&format!(
            "editor: stage {stage} loaded again with the edits"
        ));
        *RELOAD_ASKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(super::step_time::StepTime::start());
        resume = true;
    };
    crate::race::loading_bar_frame::QUIET.store(false, Ordering::Relaxed);
    load::hold_raw(false);
    crate::race::frame_draw::FREE_VIEW.store(false, Ordering::Relaxed);
    super::work_light::finish();
    crate::mods::stage_redirect::clear();
    crate::race::program_course::finish();
    super::sections_ui::finish();
    let mut closed = state::take();
    // A save still being written is ended before the mods are read again.
    if let Some(editor) = closed.as_mut() {
        super::save_job::wait(editor);
    }
    let quit_after = closed.as_ref().is_some_and(|e| e.quit_after);
    // An editor closed for a test drive is kept to open again as it was (not after a refusal).
    super::test_drive::keep(closed.filter(|_| result.is_ok()));
    if OPENED_UI.swap(false, Ordering::Relaxed) && crate::debug::imgui_sdl::is_open() {
        crate::debug::overlay::toggle_ui();
    }
    match &result {
        Ok(()) => crate::program_log::log("editor: closed"),
        // A refusal inside the editor's own view is not a close: it says so.
        Err(refused) => crate::program_log::log(&format!(
            "editor: ended by a refusal, not closed: {refused:?}"
        )),
    }
    if quit_after {
        crate::program_log::log("editor: the window was closed: the program leaves");
        crate::shell::events::quit(o.system);
    }
    // What the editor saved is in the mods now: they are read again, so a stage saved can be raced
    // at once (a refusal of the editor's own comes first).
    let switch_on = super::save::take_switch_on();
    let rescanned = if super::save::take_wrote() || !switch_on.is_empty() {
        crate::mods::rescan_switching_on(o, &switch_on)
    } else {
        Ok(())
    };
    let mut outcome = result.and(rescanned);
    if outcome.is_ok() && super::test_drive::asked() {
        outcome = super::test_drive::run(o);
    }
    outcome.map(|()| true)
}

/// The textures the stage's faces use (the first texture of a face, the second's when the first is none), with
/// the surfaces each has, and the textures the stage's table has past the first 256 (the extended
/// course format's) even where no face uses them yet.
fn stage_textures(race: &Race, image: &CourseImage, table: &[u32]) -> Vec<TextureEntry> {
    let mut found: std::collections::BTreeMap<u16, TextureEntry> =
        std::collections::BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_drawn(face) {
            continue;
        }
        let (first, second) = (texture_of(face), second_texture_of(face));
        let texture = if first != 0 { first } else { second };
        if texture == 0 {
            continue;
        }
        found
            .entry(texture)
            .and_modify(|e| e.faces += 1)
            .or_insert_with(|| TextureEntry {
                texture,
                faces: 1,
                example: n as u32,
                surfaces: surfaces(race, face[0], texture),
            });
    }
    for texture in BYTE_TEXTURES..table.len() {
        let texture = texture as u16;
        found.entry(texture).or_insert_with(|| TextureEntry {
            texture,
            faces: 0,
            example: 0,
            surfaces: surfaces(race, 0, texture),
        });
    }
    found.into_values().collect()
}

/// The stage's own 256 textures' kinds as the stage has loaded them (its settings'); what the
/// extended course format adds is `race.course.extras()`.
fn base_table(race: &Race) -> [u32; BYTE_TEXTURES] {
    race.course.stage_prefs.borrow().texture_kinds
}

/// The stage's settings as it loaded them.
fn prefs_bytes(race: &Race) -> Vec<u8> {
    race.course.stage_prefs.borrow().to_le_bytes()
}

/// The sections window's state: the stage's own look as the race set it up and, for a stage of a
/// mod that has a `sections.toml` (or a stage of the game a mod in force gives sections), the
/// sections it holds.
fn sections_of(
    race: &Race,
    stage: u32,
    target: &Target,
    mod_id: &str,
    repair: Option<&Repair>,
) -> super::sections_ui::State {
    let own = crate::race::sections::own_prefs().unwrap_or_else(|| prefs_bytes(race));
    let read = match target {
        Target::Stage(opened)
            if repair.is_some_and(|r| {
                r.has(&opened.name, |p| {
                    matches!(p, rc2k_core::mods::repair::Place::Sections { .. })
                })
            }) =>
        {
            crate::mods::stage_redirect::current()
                .map(|stage| sections_to_mend(&opened.name, &own, |file| stage.read_file(file)))
        }
        Target::Stage(_) => crate::mods::stage_redirect::current()
            .filter(crate::mods::stage_redirect::Selected::has_sections)
            .map(|stage| {
                let id = stage.def.id.clone();
                read_sections(&id, &own, |file| stage.read_file(file))
            }),
        Target::Edits => match crate::mods::edit_sections_holder(stage) {
            Some(_) => Some(read_sections(&format!("stage {stage}"), &own, |file| {
                crate::race::sections::read_edit_file(stage, file)
            })),
            // The mod the editor saves into keeps the sections but is not switched on (a mod the
            // editor just made is off): they are still the stage's, so the editor shows them.
            None => super::save::read_kept_sections_file(
                mod_id,
                stage,
                rc2k_core::mods::sections::FILE,
            )
            .map(|_| {
                crate::program_log::log(&format!(
                    "editor: the sections of stage {stage} are read from mods/{mod_id}, which is not switched on"
                ));
                read_sections(&format!("stage {stage}"), &own, |file| {
                    super::save::read_kept_sections_file(mod_id, stage, file)
                        .unwrap_or_else(|| Err(format!("{file} is not in mods/{mod_id}")))
                })
            }),
        },
        Target::Program => None,
    };
    let mut state = super::sections_ui::State::new(own, read);
    if matches!(target, Target::Edits) {
        state.choices = super::sections_ui::choices_for(stage);
    }
    state
}

/// The sections `id`'s file gives (`read` gives it and its looks), laid over the stage's own `own`.
pub(super) fn read_sections(
    id: &str,
    own: &[u8],
    mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<rc2k_core::stage_edit::sections::SectionsDoc, String> {
    let text = read(rc2k_core::mods::sections::FILE).and_then(|bytes| {
        String::from_utf8(bytes).map_err(|_| "sections.toml is not text".to_owned())
    })?;
    rc2k_core::stage_edit::sections::SectionsDoc::read(id, &text, own, read)
}

/// `read_sections` of a stage the game refuses for them: held as they are written.
fn sections_to_mend(
    id: &str,
    own: &[u8],
    mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<rc2k_core::stage_edit::sections::SectionsDoc, String> {
    let text = read(rc2k_core::mods::sections::FILE).and_then(|bytes| {
        String::from_utf8(bytes).map_err(|_| "sections.toml is not text".to_owned())
    })?;
    rc2k_core::stage_edit::sections::SectionsDoc::read_to_mend(id, &text, own, read)
}

/// The course of the selected stage given to the next load without the textures it does not have,
/// which the scene cannot be made with.
fn give_drawable_course() {
    let course = crate::mods::stage_redirect::current()
        .ok_or_else(|| "no stage is selected".to_owned())
        .and_then(|stage| stage.read_file(rc2k_core::mods::stage::COURSE))
        .and_then(|file| rc2k_core::stage_edit::check::without_unknown_textures(&file));
    match course {
        Ok(course) => load::give_engine_file(course),
        // The load reads the file itself, and says what is wrong with it.
        Err(why) => crate::program_log::log(&format!(
            "editor: the course cannot be made ready to be drawn: {why}"
        )),
    }
}

/// The editor's own state from the stage as it loaded, with the stage's mod edit list applied to its
/// image (a whole stage of a mod has none: its course file has everything).
fn begin(race: &Race, opening: &Opening) -> Result<Editor, Refused> {
    let Opening {
        stage,
        target,
        mod_id,
        ..
    } = opening;
    let (stage, mod_id) = (*stage, mod_id.as_deref());
    let raw = load::take_raw().ok_or(crate::errors::BadInput(
        "the stage's course file was not kept for the editor",
    ))?;
    let (mut image, file_extras) = CourseImage::parse_file(&raw).map_err(|e| {
        crate::program_log::log(&format!("editor: the course file: {e}"));
        crate::errors::Recover("The course of the stage cannot be edited (see rc2k.log).")
    })?;
    // A course a mod's program built is loaded with room for the points its second phase adds:
    // they are not the course's own.
    let spare = crate::race::program_course::spare_points().min(image.points.len());
    let own = image.points.len() - spare;
    image.points.truncate(own);
    // The stage's per-place times are those of the course as it is saved.
    let opened_places = rc2k_core::stage_edit::check::timing(&image);
    // A stage of a mod saved with lines opens as it was: the course without what its lines made,
    // and the list that adds it (and takes away what they cut) over it.
    let mut kept_lines = None;
    let mut lines_note = None;
    let mut lines_unread = None;
    let mut kept_laid = None;
    let mut lines_file = String::new();
    if let (Target::Stage(of), Some(mod_id)) = (target, mod_id) {
        lines_file = super::save::lines_file_name(mod_id, &of.name);
        let found = super::save::read_lines(mod_id, &of.name);
        match found {
            Ok(Some(side)) => match rc2k_core::stage_edit::line_sidecar::open(&side, &raw) {
                Ok((kept, _, list)) => {
                    image = kept;
                    kept_lines = Some(list);
                    kept_laid = side.laid.clone();
                }
                Err(why) => {
                    lines_note = Some(format!(
                        "the stage's lines were not opened (a save leaves them on the disk as they are): {}",
                        why.0
                    ));
                    lines_unread = Some(of.name.clone());
                }
            },
            Ok(None) => {}
            Err(why) => {
                lines_note = Some(format!(
                    "the stage's lines were not opened (a save leaves them on the disk as they are): {why}"
                ));
                lines_unread = Some(of.name.clone());
            }
        }
    }
    let base = Base::of(&image);
    let mut built = Built::of_file(&image);
    built.spare = own as u32..(own + spare) as u32;
    if kept_lines.is_some() {
        // The scene is the saved course, numbered as it is, not as the course the editor holds.
        built.faces = vec![None; image.faces.len()];
    }
    let list = match target {
        Target::Stage(_) if kept_lines.is_some() => {
            let list = kept_lines.take().unwrap_or_else(|| EditList::new(stage));
            list.apply_keeping_removed(&mut image).map_err(|e| {
                crate::program_log::log(&format!("editor: the stage's lines: {e}"));
                crate::errors::Recover("The stage's lines do not fit its course (see rc2k.log).")
            })?;
            list
        }
        Target::Stage(_) | Target::Program => EditList::new(stage),
        Target::Edits => {
            let list_path = load::list_path(&race.course.level_paths().cdat_src_text());
            let list = load::read_list(&list_path)?.unwrap_or_else(|| EditList::new(stage));
            // The list's moves, additions and looks are where it puts them; the faces it takes away
            // stay, shown as away.
            list.apply_keeping_removed(&mut image).map_err(|e| {
                crate::program_log::log(&format!("editor: the mod's edit list: {e}"));
                crate::errors::Recover("The mod's edit list does not fit the stage (see rc2k.log).")
            })?;
            list
        }
    };
    let users = image.point_users();
    let base_table = base_table(race);
    let extras = editor_extras(race);
    let table: Vec<u32> = base_table
        .iter()
        .copied()
        .chain(extras.textures.iter().map(|t| t.kind))
        .chain(list.textures.iter().map(|t| t.kind))
        .collect();
    let textures = stage_textures(race, &image, &table);
    let mod_id = mod_id.map_or_else(
        || {
            super::save::holder(stage)
                .or_else(|| crate::mods::edit_sections_holder(stage))
                .unwrap_or_else(|| "stage_edits".to_owned())
        },
        str::to_owned,
    );
    // A list with textures of its own needs the scene made again with them: the stage as it loaded
    // has none of their records, so no look of it may be shown before.
    let own_textures = !list.textures.is_empty();
    let looks_dirty = if own_textures {
        std::collections::BTreeSet::new()
    } else {
        list.changed
            .keys()
            .chain(list.lit.keys())
            .copied()
            .collect()
    };
    // The scene is the stage's own file: the points the list moves are to be shown where it puts them.
    let touched = list.moved.keys().copied().collect();
    let sections = sections_of(race, stage, target, &mod_id, opening.repair.as_ref());
    // A stage of a mod opened: its folder's route map is the one of its roads as they were read.
    let maps = match target {
        Target::Stage(opened) => rc2k_core::stage_edit::stage_save::MapsKept::of_opened(
            &super::save_job::place_of(&mod_id, &opened.name),
            rc2k_core::stage_edit::stage_save::map_key(&list.lines, &list.junctions),
        ),
        Target::Edits | Target::Program => Default::default(),
    };
    let mut editor = Editor {
        stage,
        target: target.clone(),
        form: NewStageForm::default(),
        details: opening
            .repair
            .as_ref()
            .map_or_else(
                || super::details_ui::State::of(&opening.details),
                |r| {
                    super::details_ui::State::to_mend(
                        &opening.details,
                        r.start.as_deref(),
                        r.duration.as_deref(),
                    )
                },
            )
            .made_for(opened_places.as_deref())
            .left_out_at_read(opening.times_left_out.clone()),
        details_save: false,
        pictures: Default::default(),
        measure: Default::default(),
        blank: false,
        fresh_blank: false,
        rebase: None,
        save_job: Default::default(),
        maps,
        rebase_kept: None,
        new_stage: None,
        rebase_unpacked: false,
        rebase_picks: None,
        knife: None,
        knife_cut: None,
        copying: None,
        follow_picks: None,
        rebase_lines: None,
        lines_unread,
        apply_history: Default::default(),
        road_work_unsaved: false,
        carry_notes: Vec::new(),
        carry_count: 0,
        carry_stuck: Vec::new(),
        laid_reference: kept_laid,
        build_notes: Vec::new(),
        build_warnings: Vec::new(),
        laying: None,
        moving: Vec::new(),
        line_entries: std::collections::BTreeMap::new(),
        keep_message: false,
        base_table,
        extras,
        picture_path: String::new(),
        add_picture: None,
        add_says: Default::default(),
        picture_op: None,
        picture_mirror: [super::item_panel::Stand::Off; 2],
        picture_why: Vec::new(),
        choose_after_build: None,
        image,
        session: Session::new(list, base),
        camera: Camera {
            place: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
        },
        speed: FIRST_SPEED,
        hits: Vec::new(),
        picked: 0,
        facts: None,
        scene_stale: true,
        hidden: std::collections::BTreeSet::new(),
        mod_id,
        message: String::new(),
        behind_car: true,
        placing: false,
        place_request: None,
        close: false,
        confirm_close: false,
        confirm_revert: false,
        foreign_ask: None,
        new_mod: None,
        foreign_allowed: Vec::new(),
        escape_eaten: false,
        show_ghosts: true,
        users,
        selected: std::collections::BTreeSet::new(),
        mode: Mode::Faces,
        corners: Vec::new(),
        boxing: None,
        boxed: None,
        drag: None,
        step: FIRST_STEP,
        snap: false,
        written: std::collections::BTreeSet::new(),
        touched,
        points_stale: true,
        pad_seen: false,
        pad_driving: false,
        pad: PadTracker::new(),
        tool: Tool::Move,
        built,
        pending: None,
        stale: false,
        check_structure: true,
        reload: own_textures,
        last_edit: Instant::now(),
        route_at: None,
        looks_dirty,
        corners_dirty: Default::default(),
        objects_dirty: Default::default(),
        new_corners: Vec::new(),
        free_hover: None,
        objects: super::objects::ObjectTool::default(),
        objects_window: super::objects_ui::ObjectsWindow::default(),
        lines: super::lines::LineTool::default(),
        hover: super::hover::Hover::default(),
        object_shapes: super::object_shapes::ObjectShapes::default(),
        sculpt: super::sculpt::SculptTool::default(),
        paint: super::paint::PaintTool::default(),
        prefs_bytes: prefs_bytes(race),
        new_look: Look::default(),
        light_value: DEFAULT_LIGHT,
        light_seen: None,
        light_step: DEFAULT_LIGHT_STEP,
        lamp_value: DEFAULT_LAMP,
        goto_view: String::new(),
        texture_target: Default::default(),
        over_opacity: super::over_ui::FIRST_OPACITY,
        over_seen: None,
        textures,
        chosen_texture: None,
        texture_pick: Default::default(),
        add_from: (41, 1),
        add_texture: None,
        put_after_add: false,
        shaft_after_add: false,
        shaft_after_build: false,
        browser: super::browser::Browser::made(),
        look_at: None,
        map: None,
        map_cache: None,
        overview_map: super::overview_map::State::new(),
        refusal: None,
        status: super::status::Status::default(),
        wheel_sum: 0.0,
        views: super::views::Views::new(),
        refs: super::reference_images::State::new(),
        grab: None,
        turn_scale: None,
        settling: None,
        follow_objects: Vec::new(),
        merge_picks: Vec::new(),
        palette: Default::default(),
        context: Default::default(),
        merge_ask: None,
        merge_open: false,
        merge_kind: rc2k_core::stage_edit::weld::MergeKind::Corners,
        merge_chosen: None,
        merge_back: false,
        preview: Vec::new(),
        asks: super::state::Asks::default(),
        view_hidden: std::collections::BTreeSet::new(),
        wireframe: false,
        show_gaps: false,
        show_overlaps: false,
        work_light: Default::default(),
        network_view: Default::default(),
        overlap_all: None,
        overlap_at: None,
        nearby: None,
        nearby_stale: true,
        panels: super::state::Panels::default(),
        last_click: [f32::NEG_INFINITY; 2],
        quit_after: false,
        course_revision: 0,
        mod_overlays: super::mod_overlays::ModOverlays::default(),
        modes: super::mode::ModState::default(),
        program: None,
        sections,
        pace: super::pace_notes::of_stage(
            target,
            opening
                .repair
                .as_ref()
                .zip(target.stage_name())
                .is_some_and(|(r, name)| {
                    r.has(name, |p| *p == rc2k_core::mods::repair::Place::PaceNotes)
                }),
        ),
        kind_props: super::kind_props::State::default(),
        outliner: super::outliner::State::default(),
        rallies: super::rallies_ui::State::default(),
        repair: match (&opening.repair, target) {
            (Some(repair), Target::Stage(of)) => Some(super::repair_ui::State::new(
                opening.mod_id.clone().unwrap_or_default(),
                of.name.clone(),
                repair.told.clone(),
                of.display.clone(),
            )),
            _ => None,
        },
        steps: super::steps::State::default(),
        test_drive: false,
        inset: super::inset::State::from_settings(super::interface::settings()),
        tour: super::tour::State::opened(super::interface::settings().tour_seen),
        help_search: Default::default(),
    };
    super::interface::restore(&mut editor);
    if let Some(request) = &opening.program {
        let origins = crate::race::program_course::built()
            .and_then(|built| built.result.parts.origins.clone());
        // The course the race loaded has the document's second phase applied when the build did
        // it: the changes that follow are of the first phase's course, the scene is numbered as
        // the second phase's.
        let tables = crate::race::program_course::built()
            .map(|built| super::program::Tables::of(&built.result.parts))
            .unwrap_or_default();
        // Whether the opened course has the first phase's textures past the first 256 (a second
        // phase that changed them is not an edit list over the first).
        let mut same_textures = false;
        let program = match crate::race::program_course::first_phase() {
            Some((first, applied)) => {
                let (base, base_extras) = CourseImage::parse_file(&first.file).map_err(|e| {
                    crate::program_log::log(&format!("editor: the first phase's course: {}", e.0));
                    crate::errors::Recover(
                        "The course of the stage cannot be edited (see rc2k.log).",
                    )
                })?;
                same_textures = base_extras == file_extras;
                super::program::ProgramCourse::new(
                    request.mod_id.clone(),
                    request.mode.clone(),
                    request.target.clone(),
                    base,
                    base_extras,
                    origins,
                )
                .applied_at_opening(applied)
            }
            None => super::program::ProgramCourse::new(
                request.mod_id.clone(),
                request.mode.clone(),
                request.target.clone(),
                editor.image.clone(),
                file_extras,
                origins,
            ),
        };
        // The opened course has the document's second phase applied, and the faces it adds (objects,
        // faces laid by a tool) are past the first phase's cell lists: the scene is made again from
        // the course the editor holds, which lists them.
        let added = program.is_grown_in(&editor.image);
        editor.program = Some(program.with_tables(tables));
        // The opened course is held as every later second phase's is, the first phase's course and
        // the list of what the document's entries did to it, and the scene is made from that: the
        // first edit made is then shown in the scene as it is, like the ones after it.
        let adopted = same_textures && super::program::adopt_opened(&mut editor);
        if added || adopted {
            editor.reload = true;
        }
        editor.message = format!(
            "the course of {} was built by the mod's program ({} faces){}",
            request.target,
            editor.image.faces.len(),
            crate::race::program_course::chosen_edits_note()
                .map_or_else(String::new, |note| format!("; {}", lower_first(&note)))
        );
    }
    if !editor.session.list().is_empty() && editor.program.is_none() {
        let list = editor.session.list();
        editor.message = format!(
            "a mod's edits are in: {} face(s) deleted, {} point(s) moved, {} face(s) and {} point(s) added, {} face(s) changed",
            list.removed.len(),
            list.moved.len(),
            list.added_faces.len(),
            list.added_points.len(),
            list.changed.len()
        );
    }
    if matches!(editor.target, Target::Stage(_)) && !editor.session.list().lines.is_empty() {
        // The scene is made again from the course the editor holds, at once.
        editor.last_edit = Instant::now()
            .checked_sub(std::time::Duration::from_secs(10))
            .unwrap_or_else(Instant::now);
        editor.message = format!(
            "the stage's {} line(s) were opened: they can be edited and applied again",
            editor.session.list().lines.len()
        );
        let notes = editor.session.take_read_notes();
        if let Some(said) = super::lines::note_old_shape(&mut editor, &lines_file, notes) {
            editor.message = format!("{}; {said}", editor.message);
            editor.keep_message = true;
        }
        if let Some(missing) = super::lines::missing_textures(&editor) {
            crate::program_log::log(&format!("editor: {missing}"));
            editor.refuse(missing);
            editor.keep_message = true;
        }
    } else if let Some(note) = lines_note {
        crate::program_log::log(&format!("editor: {note}"));
        editor.message = note;
        editor.keep_message = true;
    }
    super::reference_images::load(&mut editor);
    super::pace_notes::anchor_on_open(&mut editor);
    Ok(editor)
}

fn open(race: &Race, o: Owners<'static>, opening: &Opening, resume: bool) -> Result<(), Refused> {
    if resume {
        let asked = RELOAD_ASKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(asked) = asked {
            asked.log("the game loaded the stage again");
        }
        let taking = super::step_time::StepTime::start();
        // The stage has been loaded again from the editor's course: the scene is numbered as that file is.
        let mut guard = state::lock();
        let editor = guard.as_mut().ok_or(crate::errors::BadInput(
            "the editor was closed while the stage loaded again",
        ))?;
        editor.built = editor.pending.take().ok_or(crate::errors::BadInput(
            "the editor loaded the stage again without its course",
        ))?;
        editor.route_at = None;
        editor.hidden.clear();
        editor.written.clear();
        editor.touched.clear();
        editor.looks_dirty.clear();
        editor.corners_dirty.clear();
        editor.objects_dirty.clear();
        editor.reload = false;
        editor.stale = false;
        editor.check_structure = true;
        editor.nearby_stale = true;
        editor.scene_stale = true;
        editor.course_changed();
        editor.points_stale = false;
        editor.behind_car = rc2k_core::stage_edit::camera_view::behind_car_after_load(
            editor.behind_car,
            std::mem::take(&mut editor.fresh_blank),
        );
        editor.base_table = base_table(race);
        editor.extras = editor_extras(race);
        // The tables the session sets are in the scene's file as well; they are the session's.
        editor.drop_session_tables();
        editor.textures = stage_textures(race, &editor.image, &editor.texture_table());
        super::paint::find_taken_again(editor);
        if !std::mem::take(&mut editor.keep_message) {
            let skipped = editor
                .modes
                .open
                .as_ref()
                .map_or(0, |open| open.skipped.len());
            let rebuilt = match super::program::skipped_note(skipped) {
                Some(note) => format!("the scene was made again with the edits; {note}"),
                None => "the scene was made again with the edits".to_owned(),
            };
            // What the player's step said stays on the line; this goes to the history only.
            if editor.message.is_empty() || skipped > 0 {
                editor.message = rebuilt;
            } else {
                editor.status.noted(&rebuilt);
            }
        }
        taking.log("the editor took the new scene");
    } else {
        let kept =
            super::test_drive::take_kept(&opening.target, opening.stage, opening.mod_id.as_deref())
                .filter(|_| !opening.new_stage);
        let mut editor = begin(race, opening)?;
        if opening.new_stage {
            start_blank(&mut editor, opening);
        }
        match kept.map(back_from_test_drive) {
            Some(Ok(kept)) => {
                // The scene is made again from the kept editor's course before anything is drawn.
                state::open(*kept);
                show_ui();
                return Ok(());
            }
            Some(Err(kept)) => {
                // Its scene could not be made: the editor opens on the saved stage, at the same
                // camera and tool, and says why the history did not come back.
                editor.camera = kept.camera;
                editor.tool = kept.tool;
                editor.work_light = kept.work_light;
                editor.behind_car = false;
                editor.message = format!(
                    "the undo history did not come back from the test drive: {}",
                    kept.message
                );
            }
            None => {}
        }
        state::open(editor);
    }
    show_ui();
    editor_loop(race, o)
}

/// The panel is drawn by the debug UI's window: opened for the editor, and closed again with it
/// unless it was open before (the debug window keeps its own state).
fn show_ui() {
    if !crate::debug::imgui_sdl::is_open() {
        crate::debug::overlay::toggle_ui();
        OPENED_UI.store(true, Ordering::Relaxed);
    }
}

/// The editor kept through a test drive, with its scene asked to be made again from the course it
/// holds (the stage the race left loaded is the saved one, which its steps may not number as the
/// editor does). `Err`: the scene cannot be made of it (its message says why).
fn back_from_test_drive(mut editor: Box<Editor>) -> Result<Box<Editor>, Box<Editor>> {
    editor.behind_car = false;
    editor.close = false;
    editor.confirm_close = false;
    editor.drag = None;
    editor.boxing = None;
    editor.keep_message = true;
    editor.message = "back from the test drive: the undo history is as it was".to_owned();
    prepare_reload(&mut editor);
    if RELOAD.load(Ordering::Relaxed) {
        crate::program_log::log("editor: back from the test drive with the session kept");
        Ok(editor)
    } else {
        crate::program_log::log(&format!(
            "editor: the session kept through the test drive is let go: {}",
            editor.message
        ));
        Err(editor)
    }
}

/// The editor of a new stage: a blank flat stage in the look of the stage the scene is of, the form
/// open (what it says before it is made is the player's: the form carried over from the look
/// the player left).
fn start_blank(editor: &mut Editor, opening: &Opening) {
    editor.form.show = true;
    editor.form.looks.clone_from(&opening.looks);
    let carried = CARRIED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(carried) = carried {
        editor.form = NewStageForm {
            looks: opening.looks.clone(),
            create: false,
            look_change: None,
            ..carried.form
        };
        editor.details = carried.details;
    }
    editor.message = match blank_course(editor) {
        Ok(file) => {
            // A new course: nothing of the one before is picked in it.
            editor.let_go_selection();
            editor.rebase = Some(file);
            editor.blank = true;
            super::reference_images::start_blank(editor);
            editor.fresh_blank = true;
            editor.keep_message = true;
            format!(
                "a new stage: blank flat ground in the look of stage {}; choose the look, name it and create it in the New stage window",
                super::words::stage(opening.stage)
            )
        }
        Err(why) => format!("the blank stage is not made: {why}"),
    };
}

/// The course file of a blank flat stage in the look of the stage the editor holds.
fn blank_course(editor: &Editor) -> Result<Vec<u8>, String> {
    flat_course(&editor.image, &editor.extras_to_save()?, editor.form.span)
}

/// The course file of a flat stage of `span` checkpoints in the look of `image`'s road and ground.
fn flat_course(
    image: &CourseImage,
    extras: &rc2k_core::race::extended_course::Extras,
    span: i32,
) -> Result<Vec<u8>, String> {
    let (road, ground) = new_stage::looks_of(image).ok_or(
        "this stage has no road with ground beside it for the new stage to take its look from",
    )?;
    let span = usize::try_from(span).map_err(|_| "the road's length is negative")?;
    new_stage::flat(FlatSpec { road, ground, span })
        .map_err(|e| e.0)?
        .to_file(extras)
        .map_err(|e| e.0)
}

/// An engine turn (a whole number of 2^32 to the circle) from radians.
pub(super) fn engine_turn(radians: f64) -> u32 {
    let turns = radians / std::f64::consts::TAU;
    (turns.rem_euclid(1.0) * 4_294_967_296.0) as u64 as u32
}

/// Radians from an engine turn.
fn radians_of(turn: u32) -> f64 {
    f64::from(turn) / 4_294_967_296.0 * std::f64::consts::TAU
}

/// The way the camera looks, from its yaw and pitch: x, y (up), z.
pub(super) fn forward(camera: &Camera) -> [f64; 3] {
    let (sy, cy) = portable::sin_cos(camera.yaw);
    let (sp, cp) = portable::sin_cos(camera.pitch);
    [sy * cp, sp, cy * cp]
}

/// The car's camera set to the editor's: what the frame draws the view from.
fn show_camera(race: &Race, camera: &Camera) {
    let mut blocks = race.car_blocks_mut();
    let car = &mut blocks.cars[0];
    for (k, v) in camera.place.iter().enumerate() {
        car.camera_position[k] = f32::from_bits((v * f64::from(UNIT)).round() as i32 as u32);
    }
    car.camera_heading = engine_turn(camera.yaw);
    car.camera_pitch = engine_turn(PITCH_SIGN * camera.pitch);
    car.camera_roll_turn = 0;
    car.camera_offset_turns = [0.0; 3];
}

/// The camera put behind the first car, looking along it.
fn behind_car(race: &Race) -> Camera {
    let car = &race.car_blocks().cars[0];
    let at: [f64; 3] =
        std::array::from_fn(|k| f64::from(car.position[k].to_bits() as i32) / f64::from(UNIT));
    let yaw = radians_of(car.car_heading);
    let mut camera = Camera {
        place: at,
        yaw,
        pitch: -0.2,
    };
    let (sy, cy) = portable::sin_cos(yaw);
    camera.place[0] -= sy * BEHIND;
    camera.place[2] -= cy * BEHIND;
    camera.place[1] += ABOVE;
    camera
}

/// The surfaces a texture has (its record's four cells' surface kinds, once each), for a face of
/// this type byte and texture.
fn surfaces(race: &Race, kind: u8, texture: u16) -> Vec<u8> {
    let tables = race.shared.buffers.polygon_tables();
    let mut kinds = Vec::new();
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (_, _, cell) = rc2k_core::physics::ground::flip_cell_index(u32::from(kind), x, y);
        if let Ok(found) =
            crate::scene::polygon::texture_info_byte(tables, u32::from(texture), 0x10 + cell)
            && !kinds.contains(&found)
        {
            kinds.push(found);
        }
    }
    kinds
}

/// The first surface kind of a drawn face's texture, or none (a marker, a texture the tables lack).
pub(super) fn first_surface(
    race: &Race,
    face: &rc2k_core::stage_edit::image::FaceBytes,
) -> Option<u8> {
    (face[0] < 0x10)
        .then(|| surfaces(race, face[0], texture_of(face)))
        .and_then(|kinds| kinds.first().copied())
}

/// What the panel says about a face, in words.
fn facts_of(race: &Race, editor: &Editor, face_number: u32) -> Option<Facts> {
    let face = editor.image.faces.get(face_number as usize)?;
    let surface_kinds = if face[0] < 0x10 {
        surfaces(race, face[0], texture_of(face))
    } else {
        Vec::new()
    };
    let class = classify(&editor.image, face, surface_kinds.first().copied());
    let mut details = Vec::new();
    let mut lines = vec![format!(
        "{}, face {face_number}: {}{}",
        editor.course_title(),
        class.word(),
        if editor.session.is_removed(face_number) {
            " (deleted)"
        } else {
            ""
        }
    )];
    if face[0] < 0x10 {
        let bits = switches(face);
        let mut how = Vec::new();
        if bits & switch::SOLID_WALL != 0 {
            how.push("solid wall");
        }
        if bits & switch::NO_DRIVE != 0 {
            how.push("the car does not drive on it");
        }
        if bits & switch::WET != 0 {
            how.push("wet surface (grip)");
        }
        let names: Vec<&str> = surface_kinds.iter().map(|&k| surface_name(k)).collect();
        lines.push(format!(
            "Surface: {}; {}",
            if names.is_empty() {
                "unknown".to_owned()
            } else {
                names.join(", ")
            },
            flatness(&editor.image, face).map_or_else(
                || "no area".to_owned(),
                |f| format!(
                    "{:.0} degrees from flat",
                    portable::atan2((1.0 - f * f).max(0.0).sqrt(), f).to_degrees()
                )
            )
        ));
        if !how.is_empty() {
            let mut words = how.join(", ");
            words[..1].make_ascii_uppercase();
            lines.push(words);
        }
        details.push(format!(
            "Type byte {}, texture {}{}, switches {bits:#06x}",
            face[0],
            texture_of(face),
            if second_texture_of(face) != 0 {
                format!(" and {} over it", second_texture_of(face))
            } else {
                String::new()
            },
        ));
    } else {
        details.push(format!("Type byte {}, kind {}", face[0], face[1]));
        lines.push(
            if rc2k_core::stage_edit::edits::can_remove(face) {
                "An object: it can be moved (its point) and deleted."
            } else {
                "A marker: it can be moved (its point) but not deleted (only drawn faces and objects are)."
            }
            .to_owned(),
        );
    }
    if let Some(line) = editor
        .program
        .as_ref()
        .and_then(|p| p.origin_line(face_number))
    {
        lines.push(line);
    }
    Some(Facts {
        face: face_number,
        lines,
        details,
    })
}

/// The scene made to show the edits: a face taken away is given the type byte nothing draws,
/// a face put back its own.
fn show_edits(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    // The faces that are in the scene and taken away (an object's marker is not in the scene at all
    // once the scene has been made again; before, it is shown).
    let away: std::collections::BTreeSet<u32> = editor
        .session
        .list()
        .removed
        .keys()
        .copied()
        .chain(editor.view_hidden.iter().copied())
        .filter(|&f| {
            editor.scene_face(f).is_some()
                && editor
                    .image
                    .faces
                    .get(f as usize)
                    .is_some_and(|b| b[0] < 0x10)
        })
        .collect();
    let course = race.course.reads();
    let write = |face: u32, byte: u8| {
        crate::race::course_places::write_face_field::<u8>(course, face, 0, byte)
    };
    for &face in away.difference(&editor.hidden) {
        if let Some(at) = editor.scene_face(face) {
            write(at, HIDDEN)?;
        }
    }
    for &face in editor.hidden.difference(&away) {
        let original = editor.image.faces.get(face as usize).map_or(0, |f| f[0]);
        if let Some(at) = editor.scene_face(face) {
            write(at, original)?;
        }
    }
    editor.hidden = away;
    editor.scene_stale = false;
    Ok(())
}

/// The scene's faces made to look as the editor's do (the texture, the type byte, the switches), for
/// the faces whose look a step changed.
fn show_looks(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    let course = race.course.reads();
    let dirty = std::mem::take(&mut editor.looks_dirty);
    for face in dirty {
        let (Some(at), Some(bytes)) = (
            editor.scene_face(face),
            editor.image.faces.get(face as usize),
        ) else {
            continue;
        };
        let look = Look::of(bytes);
        use crate::race::course_places::write_face_field;
        // A face that is away keeps the type byte nothing draws.
        if !editor.hidden.contains(&face) {
            write_face_field::<u8>(course, at, 0, look.kind)?;
        }
        write_face_field::<u8>(course, at, 1, look.texture as u8)?;
        write_face_field::<u16>(course, at, 2, look.switches)?;
        write_face_field::<u8>(course, at, 0x20, look.second_kind)?;
        write_face_field::<u8>(course, at, 0x21, look.second_texture as u8)?;
        for (k, light) in rc2k_core::stage_edit::look::lights_of(bytes)
            .into_iter()
            .enumerate()
        {
            write_face_field::<u8>(course, at, LIGHTS_AT + k as u32, light)?;
        }
        // The opacity of the picture over the face's own at its four corners (the last byte also
        // holds the face's direction flags, which the image keeps).
        for k in 0..4 {
            write_face_field::<u8>(
                course,
                at,
                OPACITY_AT + k,
                bytes[OPACITY_AT as usize + k as usize],
            )?;
        }
        if look.kind < 0x10 {
            write_face_field::<u8>(
                course,
                at,
                HIGH_TEXTURES_AT as u32,
                high_textures_byte(look.texture, look.second_texture),
            )?;
        }
    }
    Ok(())
}

/// The scene's faces made to use the points the editor's faces do (a corner moved apart from the
/// faces that shared it has a point of its own), for the faces whose corners a step changed.
fn show_corners(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    let course = race.course.reads();
    let dirty = std::mem::take(&mut editor.corners_dirty);
    for face in dirty {
        let (Some(at), Some(bytes)) = (
            editor.scene_face(face),
            editor.image.faces.get(face as usize),
        ) else {
            continue;
        };
        for k in 0..4 {
            let point = rc2k_core::stage_edit::image::dword(bytes, CORNERS_AT + 4 * k);
            // A number the course has no point for is a triangle's repeated corner: kept as it is.
            if let Some(scene) = editor.scene_point(point)
                && (point as usize) < editor.image.points.len()
            {
                crate::race::course_places::write_face_field::<u32>(
                    course,
                    at,
                    (CORNERS_AT + 4 * k) as u32,
                    scene,
                )?;
            }
        }
    }
    Ok(())
}

/// The scene's objects made to stand where the editor's do and face the way they face: the point
/// of the marker (a point of the scene's), its turn and the ground it stands on.
fn show_objects(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    let course = race.course.reads();
    let dirty = std::mem::take(&mut editor.objects_dirty);
    for face in dirty {
        let (Some(at), Some(bytes)) = (
            editor.scene_face(face),
            editor.image.faces.get(face as usize),
        ) else {
            continue;
        };
        let write = crate::race::course_places::write_face_field::<u32>;
        if let Some(scene) = editor.scene_point(rc2k_core::stage_edit::image::dword(bytes, 4)) {
            write(course, at, 4, scene)?;
        }
        crate::race::course_places::write_face_field::<u8>(
            course,
            at,
            rc2k_core::stage_edit::look::OBJECT_YAW as u32,
            bytes[rc2k_core::stage_edit::look::OBJECT_YAW],
        )?;
        let ground =
            rc2k_core::stage_edit::image::dword(bytes, rc2k_core::stage_edit::look::OBJECT_GROUND);
        if let Some(scene) = editor.scene_face(ground) {
            write(
                course,
                at,
                rc2k_core::stage_edit::look::OBJECT_GROUND as u32,
                scene,
            )?;
        }
    }
    Ok(())
}

/// The scene's points made to show the points as they are now: the ones a step moved and the ones a
/// drag in progress is moving (and the ones it moved in the last frame, if it has ended).
fn show_points(race: &Race, editor: &mut Editor) -> Result<(), Refused> {
    let mut now = std::mem::take(&mut editor.touched);
    let mut dragging = std::collections::BTreeSet::new();
    if let Some(drag) = &editor.drag {
        dragging.extend(drag.points.iter().map(|(p, _)| *p));
    }
    if let Some(grab) = &editor.grab {
        dragging.extend(grab.points.iter().map(|(p, _)| *p));
    }
    if let Some(turning) = &editor.turn_scale {
        dragging.extend(turning.moving());
    }
    if let Some(settling) = &editor.settling {
        dragging.extend(settling.points.iter().map(|(p, _)| *p));
    }
    dragging.extend(editor.sculpt.moving());
    now.extend(dragging.iter().copied());
    let course = race.course.reads();
    for &point in now.union(&editor.written) {
        let (Some(at), Some(in_scene)) = (editor.shown(point), editor.scene_point(point)) else {
            continue;
        };
        for (k, v) in at.iter().enumerate() {
            crate::race::scene_points::put_point_word(
                course,
                &crate::race::scene_points::no_own(),
                in_scene,
                k as u32,
                *v as u32,
            )?;
        }
    }
    editor.written = dragging;
    editor.points_stale = false;
    Ok(())
}

/// Whether the scene needs a new load to show the editor's structure: faces added or deleted, objects
/// taken away or put back, a face that now stands in another cell than the scene has it in.
pub(super) fn needs_reload(editor: &Editor) -> bool {
    reload_reason(editor).is_some()
}

/// Why the scene needs a new load (`None`: it shows the editor's structure as it is).
pub(super) fn reload_reason(editor: &Editor) -> Option<String> {
    let signature = Signature::of(
        &editor.image,
        editor.session.base(),
        editor.session.list().removed.keys().copied(),
    );
    if !editor.built.shows(&signature) {
        let shown = &editor.built.signature;
        return Some(if signature.markers_away != shown.markers_away {
            "an object was deleted or put back".to_owned()
        } else if signature.added_faces != shown.added_faces {
            format!(
                "the added faces are not the scene's ({} against {})",
                signature.added_faces.len(),
                shown.added_faces.len()
            )
        } else {
            format!(
                "points added past the room the scene has ({} points against {} and {} spare)",
                signature.points,
                editor.built.points.len(),
                editor.built.spare.len()
            )
        });
    }
    editor
        .image
        .faces
        .iter()
        .enumerate()
        .find(|&(n, face)| {
            editor.scene_face(n as u32).is_some()
                && editor.built.cells.get(n) != Some(&face_cell(&editor.image, face))
        })
        .map(|(n, _)| format!("face {n} stands in another cell"))
}

/// The course file the next load reads, and how it numbers the editor's faces and points: made from the
/// editor's image, with the objects taken away left out.
fn prepare_reload(editor: &mut Editor) {
    let step = super::step_time::StepTime::start();
    pack_for_reload(editor);
    step.log("the course packed for the scene");
}

/// `prepare_reload`, untimed.
fn pack_for_reload(editor: &mut Editor) {
    let removed = editor.session.list().removed.clone();
    let away: Vec<u32> = removed
        .keys()
        .copied()
        .filter(|&n| {
            editor
                .image
                .faces
                .get(n as usize)
                .is_some_and(|f| f[0] == MARKER)
        })
        .collect();
    editor.reload = false;
    // A course a mod's program built is given room for the points its second phase adds.
    let spare = if editor.program.is_some() {
        rc2k_core::stage_edit::image::SPARE_POINTS
    } else {
        0
    };
    // The textures past the first 256 go with the course, used or not: the scene shown has their
    // records.
    let extras = match editor.extras_to_save() {
        Ok(extras) => extras,
        Err(why) => {
            editor.message = format!("the scene cannot be made: {why}");
            return;
        }
    };
    // A course that is to be put right is drawn without the textures it does not have.
    let mut drawable = std::borrow::Cow::Borrowed(&editor.image);
    if editor.repair.is_some() {
        rc2k_core::stage_edit::check::drop_unknown_textures(
            &mut drawable.to_mut().faces,
            &editor.texture_table(),
        );
    }
    let packed = match drawable.pack_keeping_file_spared(
        |n, face| !(face[0] == MARKER && removed.contains_key(&(n as u32))),
        &extras,
        true,
        spare,
    ) {
        Ok(packed) => packed,
        Err(why) => {
            // Not asked again every frame: the next change of the structure asks again.
            editor.stale = false;
            editor.message = format!("the edited course is not shown: {why}");
            return;
        }
    };
    if packed.file.len() > MOD_COURSE_ROOM {
        editor.stale = false;
        editor.message =
            "the edited course is larger than the game's room for a course: not shown".to_owned();
        return;
    }
    editor.pending = Some(Built::of_packed(
        &editor.image,
        editor.session.base(),
        &packed,
        &away,
    ));
    load::give_engine_file(Some(packed.file));
    RELOAD.store(true, Ordering::Relaxed);
}

/// A stage of the mod made of the stage open, as the panel's form says; the line to tell the player.
fn make_stage(editor: &mut Editor) -> Result<rc2k_core::stage_edit::stage_save::Outcome, String> {
    let form = editor.form.clone();
    match form.kind {
        NewKind::Copy => super::panel::save_stage(editor, &form.name, &form.display, true),
        // A stage a road line was applied to is made as it is now (its lines and map with it).
        NewKind::Flat
            if editor.session.lines().iter().any(|l| {
                matches!(l.spec, rc2k_core::stage_edit::lines::Spec::Road(_)) && l.is_built()
            }) =>
        {
            super::panel::save_stage(editor, &form.name, &form.display, true)
        }
        NewKind::Flat => {
            let course = flat_course(&editor.image, &editor.extras_to_save()?, form.span)?;
            super::panel::put_stage(editor, &form.name, &form.display, course, true, None, None)
        }
    }
}

/// The stage's details written into its manifest, fitted to the course it has on the disk.
fn save_details(editor: &mut Editor) -> Result<String, String> {
    let Target::Stage(stage) = editor.target.clone() else {
        return Err("only a stage of a mod has details to save".to_owned());
    };
    let course = super::save::saved_course(&editor.mod_id, &stage.name)?;
    let typed = super::details_ui::typed(editor)?;
    let (details, left_out) = typed.for_course(&course);
    let done = super::save::save_details(
        &editor.mod_id,
        &stage.name,
        &stage.display,
        editor.stage,
        &details,
        &course,
    )?;
    if let Some(repair) = &mut editor.repair {
        repair.name_saved(&stage.display);
    }
    editor.details.mark_saved(typed.details);
    Ok(match left_out {
        Some(left) => format!("{done}; {}", left.text()),
        None => done,
    })
}

/// The editor made to work on `file`, the course of the stage of a mod it has just saved: the
/// image, the session (nothing to undo) and everything that numbers the faces and points are of
/// the file, and the stage is loaded again from it. False (and a message) when the file does not
/// fit the game's room for a course.
/// What the race's course carries beyond the game's tables, as the editor keeps it: without the
/// faces' own picture corners, which are the editor's image's (`CourseImage::pictures`, numbered by
/// its faces) and are written from it.
fn editor_extras(race: &Race) -> rc2k_core::race::extended_course::Extras {
    let mut extras = race.course.extras().clone();
    extras.face_pictures.clear();
    extras
}

fn rebase(editor: &mut Editor, file: Vec<u8>) -> bool {
    let step = super::step_time::StepTime::start();
    let went_on = rebase_on(editor, file);
    step.log("the editor went on from the new course");
    went_on
}

/// `rebase`, untimed.
fn rebase_on(editor: &mut Editor, file: Vec<u8>) -> bool {
    // What is picked is found again in the course made again, by its places: the file numbers the
    // faces its own way.
    let names = editor
        .rebase_picks
        .take()
        .unwrap_or_else(|| editor.pick_names());
    let unpacked = std::mem::take(&mut editor.rebase_unpacked);
    let lines = editor.rebase_lines.take();
    let opened = match &lines {
        Some(side) => {
            // The stage's lines are kept beside it: the course without what they made, with the
            // list that makes it again, which is the state the editor was in.
            rc2k_core::stage_edit::line_sidecar::open(side, &file)
                .and_then(|(mut image, extras, list)| {
                    let base = Base::of(&image);
                    list.apply_keeping_removed(&mut image)?;
                    Ok((image, base, list, extras))
                })
                .map_err(|e| e.0)
        }
        None => match CourseImage::parse_file(&file) {
            Ok((image, extras)) => {
                let base = Base::of(&image);
                let mut list = EditList::new(editor.stage);
                if unpacked {
                    // A program's course made again whole: the lines and the roads told through
                    // junctions are the editor's own (the mode's document holds what the lines
                    // made, under their numbers), so the editor goes on with them.
                    list.carry_lines(editor.session.list());
                }
                Ok((image, base, list, extras))
            }
            Err(e) => Err(e.0),
        },
    };
    let (image, base, list, extras) = match opened {
        Ok(opened) if file.len() <= MOD_COURSE_ROOM => opened,
        Ok(_) => {
            editor.message = "the saved course cannot be loaded again".to_owned();
            return false;
        }
        Err(why) => {
            editor.message = format!("the saved course cannot be loaded again: {why}");
            return false;
        }
    };
    // A program's course whose textures are the first phase's can be held as that course and a
    // list of changes (below).
    let listable = unpacked
        && editor
            .program
            .as_ref()
            .is_some_and(|program| program.has_extras(&extras));
    editor.users = image.point_users();
    // A program's second phase keeps the first phase's numbers, so the faces it added are in no cell's
    // run: the engine gets the course packed (its scene numbers follow `Packed`), and the editor
    // keeps the numbers it has.
    let mut engine_file = file;
    editor.pending = if unpacked {
        match image.pack_keeping_file_spared(|_, _| true, &extras, true, 0) {
            Ok(packed) => {
                let built = Built::of_packed(&image, Base::of(&image), &packed, &[]);
                engine_file = packed.file;
                Some(built)
            }
            Err(e) => {
                editor.message = format!("the course cannot be packed for the scene: {}", e.0);
                return false;
            }
        }
    } else {
        Some(Built::of_file(&image))
    };
    // What the course carries beyond the game's tables (the kinds of the object slots the player's
    // objects stand as, the textures past a byte) is the editor's from here, not the session's.
    let mut extras = extras;
    if let Err(why) = extras.resolved(&crate::mods::assets()) {
        editor.message = format!("the saved course cannot be loaded again: {why}");
        return false;
    }
    let laid = lines.as_ref().and_then(|side| side.laid.clone());
    go_on(
        editor,
        GoOn {
            image,
            session: Session::new(list, base),
            extras,
            laid,
            names,
            from_lines: lines.is_some(),
            unpacked,
            listable,
            engine_file,
        },
    )
}

/// The editor goes on from `new`, the stage a road line's Apply made, in one step: the image, the
/// session and what the course carries are its, and the scene is made from it once.
fn take_new_stage(editor: &mut Editor, new: state::NewStage) -> bool {
    let step = super::step_time::StepTime::start();
    // What is picked is found again in the new stage, by its places.
    let names = editor
        .rebase_picks
        .take()
        .unwrap_or_else(|| editor.pick_names());
    editor.users = new.image.point_users();
    if !new.from_lines {
        editor.pending = Some(Built::of_file(&new.image));
    }
    // The map the build made is the new stage's: a save writes it without building the roads.
    if let Some(key) =
        rc2k_core::stage_edit::stage_save::map_key(new.session.lines(), new.session.junctions())
    {
        editor.maps.keep(key, new.map.into());
    }
    let refused = new.refused;
    let went_on = go_on(
        editor,
        GoOn {
            image: new.image,
            session: new.session,
            extras: new.extras,
            laid: new.laid,
            names,
            from_lines: new.from_lines,
            unpacked: false,
            listable: false,
            engine_file: new.file,
        },
    );
    // The stage's steps before the Apply stay on the timeline, below it: they belong to the
    // session the Apply's undo gives back. The new session starts with none.
    editor
        .modes
        .timeline
        .settle(rc2k_core::stage_edit::timeline::Owner::Stage, 0);
    if let Some((id, why)) = refused {
        super::lines::note_refused(editor, id, why);
    }
    step.log("the editor took the new stage");
    went_on
}

/// The editor goes on from `kept`, a stage as it was before or after a road line's Apply (the Apply
/// taken back or done again), with the session's own steps to undo and redo.
fn restore(editor: &mut Editor, kept: state::KeptStage) -> bool {
    let names = editor
        .rebase_picks
        .take()
        .unwrap_or_else(|| editor.pick_names());
    editor.users = kept.image.point_users();
    editor.pending = Some(Built::of_file(&kept.image));
    let steps = kept.session.steps();
    let went_on = go_on(
        editor,
        GoOn {
            image: kept.image,
            session: kept.session,
            extras: kept.extras,
            laid: kept.laid_reference,
            names,
            from_lines: true,
            unpacked: false,
            listable: false,
            engine_file: Vec::new(),
        },
    );
    editor
        .modes
        .timeline
        .settle(rc2k_core::stage_edit::timeline::Owner::Stage, steps);
    went_on
}

/// A course the editor goes on from (`go_on`).
struct GoOn {
    image: CourseImage,
    session: Session,
    extras: rc2k_core::race::extended_course::Extras,
    /// What the road lines laid at the stage's last Apply.
    laid: Option<Vec<u8>>,
    /// What was picked, to be found again by its places.
    names: super::kept_picks::PickNames,
    /// The stage's lines are the editor's (the scene is made from the image, which holds what they
    /// made); else the engine is given `engine_file`.
    from_lines: bool,
    /// A program's course made again whole (`Editor::rebase_unpacked`).
    unpacked: bool,
    /// A program's course that can be held as the first phase's course and a list of changes (its
    /// textures past the first 256 are the first phase's).
    listable: bool,
    engine_file: Vec<u8>,
}

/// The editor made to work on the course `on`: the image, the session and everything that numbers
/// the faces and points are its, and the scene is made from it. Whether the scene is to be loaded
/// again.
fn go_on(editor: &mut Editor, on: GoOn) -> bool {
    let GoOn {
        image,
        session,
        extras,
        laid,
        names,
        from_lines,
        unpacked,
        listable,
        engine_file,
    } = on;
    // The taken look is named by its kinds while the table is still the old course's.
    super::paint::renumbered(editor);
    editor.extras = extras;
    editor.session = session;
    editor.image = image;
    editor.laid_reference = laid;
    editor.hits.clear();
    editor.picked = 0;
    editor.facts = None;
    editor.selected.clear();
    editor.drop_picks();
    editor.drag = None;
    editor.sculpt.reset();
    editor.new_corners.clear();
    if let Some(note) = editor.refind_picks(&names, &|_| None) {
        editor.message = format!("{}; {note}", editor.message);
    }
    editor.reload = false;
    editor.stale = false;
    editor.chosen_texture = None;
    let tool = (editor.lines.current, editor.lines.next);
    // A wall preset waiting for the textures this course was built with is still to be laid.
    let waiting = super::wall_presets::take_waiting(editor);
    // The lines read in an older shape are still to be written in the new one by a save.
    let old_shape = std::mem::take(&mut editor.lines.old_shape);
    editor.lines = super::lines::LineTool::default();
    editor.lines.old_shape = old_shape;
    super::wall_presets::give_waiting(editor, waiting);
    if from_lines || unpacked {
        // The line being edited stays the one (the road line's Apply rebuilds the stage under it, a
        // line laid in a mode has the mode's program build the course again).
        (editor.lines.current, editor.lines.next) = tool;
        editor.lines.current = editor
            .lines
            .current
            .filter(|&id| editor.session.line(id).is_some());
    }
    if from_lines {
        // The scene is made from the course the editor holds, whose faces the lines' are among.
        prepare_reload(editor);
        return RELOAD.load(Ordering::Relaxed);
    }
    if listable && super::program::hold_as_list(editor) {
        // The scene is made from the first phase's course with the second phase's changes, as the
        // editor now holds it (with room for the points a later edit adds): the next edit is shown
        // in this scene.
        prepare_reload(editor);
        if RELOAD.load(Ordering::Relaxed) {
            return true;
        }
        // The course so held could not be made a scene of: the scene is made from the second
        // phase's own file, and the next edit makes it again.
        super::program::scene_is_of_the_file(editor);
    }
    load::give_engine_file(Some(engine_file));
    RELOAD.store(true, Ordering::Relaxed);
    true
}

/// The camera put in front of a face, looking the way it looks now. An object's marker is put in
/// view from a few metres, looking a little down at the place it stands on.
pub(super) fn look_at_face(editor: &mut Editor, face: u32) {
    let Some(bytes) = editor.image.faces.get(face as usize) else {
        return;
    };
    let object = rc2k_core::stage_edit::look::is_object(bytes);
    // How far an object is seen from: by its size, when the list knows its kind.
    let object_distance = object.then(|| {
        let size = super::objects::stage_prefs(editor)
            .and_then(|prefs| prefs.slot_kind(bytes[1]))
            .and_then(|kind| editor.objects.catalogue.entry(kind))
            .map_or(0.0, |entry| f64::from(entry.size.0.max(entry.size.1)));
        (size * LOOK_AT_OBJECT_SIDES).clamp(LOOK_AT_OBJECT_NEAREST, LOOK_AT_OBJECT_FARTHEST)
    });
    // A marker has one point, its place; its record's corners are not where it stands.
    let places = if object {
        Vec::new()
    } else {
        editor.shown_corners(bytes)
    };
    let places = if places.is_empty() {
        editor.shown_place(bytes).into_iter().collect()
    } else {
        places
    };
    if places.is_empty() {
        return;
    }
    let n = places.len() as f64;
    let mut middle: [f64; 3] = std::array::from_fn(|k| {
        places.iter().map(|p| f64::from(p[k])).sum::<f64>() / n / f64::from(UNIT)
    });
    if object {
        middle[1] += LOOK_AT_OBJECT_HEIGHT;
    }
    if let Some(ortho) = editor.views.ortho.as_mut() {
        // An orthographic view keeps its direction and scale and looks at the face.
        ortho.target = middle;
        return;
    }
    if object {
        editor.camera.pitch = LOOK_AT_OBJECT_PITCH;
    }
    let distance = object_distance.unwrap_or(LOOK_AT_DISTANCE);
    let ahead = forward(&editor.camera);
    for k in 0..3 {
        editor.camera.place[k] = middle[k] - ahead[k] * distance;
    }
}

/// The gamepad's turn in a frame: the camera flown and turned by the sticks, the buttons doing what
/// the keys do.
fn take_pad(o: Owners<'static>, editor: &mut Editor, seconds: f64) {
    let state = crate::platform::input::editor_pad();
    editor.pad_seen = state.is_some();
    let PadActions {
        fly,
        look,
        pick,
        remove,
        next_face,
        mode,
        undo,
        redo,
        nudge,
        next_speed,
        save,
        close,
    } = editor.pad.update(&state.unwrap_or_default());
    if fly != [0.0; 3]
        || look != [0.0; 2]
        || nudge != [0; 3]
        || [
            pick, remove, next_face, mode, undo, redo, next_speed, save, close,
        ]
        .contains(&true)
    {
        editor.pad_driving = true;
    }
    let speed = SPEEDS[editor.speed] * seconds;
    let ahead = forward(&editor.camera);
    let (sy, cy) = portable::sin_cos(editor.camera.yaw);
    let right = [cy, 0.0, -sy];
    if editor.views.is_ortho() {
        // The stick pans the picture (its forward is up the picture), the other axis slides the
        // slice of the stage that is drawn.
        let by = [f64::from(fly[0]), f64::from(fly[2]), f64::from(fly[1])];
        editor
            .views
            .fly(&editor.camera, by, seconds, false, SPEEDS[editor.speed]);
    } else {
        for k in 0..3 {
            editor.camera.place[k] += speed
                * (f64::from(fly[0]) * right[k]
                    + f64::from(fly[2]) * ahead[k]
                    + if k == 1 { f64::from(fly[1]) } else { 0.0 });
        }
    }
    editor.camera.yaw += f64::from(look[0]) * PAD_TURN * seconds;
    editor.camera.pitch += f64::from(look[1]) * PAD_TURN * seconds;
    if pick && editor.drag.is_none() {
        let (width, height) = crate::shell::frame::screen_size(o.system);
        if let Some(projection) = crate::debug::ui::projection() {
            let centre = [f64::from(width) / 2.0, f64::from(height) / 2.0];
            let corner = editor.tool == Tool::Move
                && editor.mode == Mode::Corner
                && super::panel::corner_at_centre(editor, &projection, centre);
            if editor.placing {
                super::place_car::click(editor, &projection, centre);
            } else if editor.tool == Tool::Mod {
                // The pad's pick is a click at the middle of the screen (in the window's pixels).
                let [w, h] = [width as f32, height as f32];
                editor.modes.requests.push(super::mode::Request::GameClick {
                    at: [w / 2.0, h / 2.0],
                });
            } else if editor.tool == Tool::Sculpt {
                editor.message = "the Sculpt tool is used with the mouse".to_owned();
            } else if editor.tool != Tool::Move {
                super::panel::add_corner(
                    editor,
                    &projection,
                    centre,
                    f64::from(super::free_corner_ui::SNAP_PIXELS),
                );
            } else if corner {
                editor.message = format!("{} corner point(s) chosen", editor.corners.len());
            } else {
                super::panel::pick_at(editor, &projection, centre, false);
            }
        }
    }
    if remove {
        super::panel::toggle_removed(editor);
    }
    if next_face {
        super::panel::next_hit(editor, false);
    }
    if mode {
        // The move tool's mode; with the new face or wall tool the same button makes what the
        // corners or points picked make (those tools have no use for a mode).
        if editor.tool == Tool::Move {
            super::panel::switch_mode(editor);
        } else if editor.tool == Tool::Mod {
            editor.modes.requests.push(super::mode::Request::Confirm);
        } else {
            super::panel::make_new(editor);
        }
    }
    if undo {
        super::panel::undo(editor);
    }
    if redo {
        super::panel::redo(editor);
    }
    // The D-pad nudges (a pad has no keys to type a grab's distance), not while a menu is open.
    let menu_open = editor.context.open
        || editor.context.quiet > 0
        || editor.merge_open
        || editor.modes.popup.is_some();
    if nudge != [0; 3] && !menu_open {
        super::panel::nudge(editor, nudge, false);
    }
    if next_speed {
        editor.speed = (editor.speed + 1) % SPEEDS.len();
    }
    if save {
        super::panel::save_now(editor);
    }
    if close {
        editor.request_close();
    }
}

/// The view keys of the numpad: 1 front, 3 right, 7 top (Ctrl: the opposite side), 5 perspective or
/// orthographic, 9 the opposite side of the view.
fn take_view_keys(editor: &mut Editor, pressed: &dyn Fn(usize) -> bool, control: bool) {
    use rc2k_core::stage_edit::ortho::Side;
    for (code, side) in [
        (key::PAD_1, Side::Front),
        (key::PAD_3, Side::Right),
        (key::PAD_7, Side::Top),
    ] {
        if pressed(code) {
            let side = if control { side.opposite() } else { side };
            editor.views.go_to(&mut editor.camera, side);
        }
    }
    if pressed(key::PAD_5) {
        editor.views.toggle(&mut editor.camera);
    }
    if pressed(key::PAD_9) {
        editor.views.flip(&mut editor.camera);
    }
    if [key::PAD_1, key::PAD_3, key::PAD_5, key::PAD_7, key::PAD_9]
        .into_iter()
        .any(pressed)
    {
        editor.message = format!("{} view", editor.views.name(&editor.camera));
    }
}

/// (scan code, character) of the keys that type a number: the number row, then the keypad.
const TYPED: [(usize, char); 25] = [
    (0x02, '1'),
    (0x03, '2'),
    (0x04, '3'),
    (0x05, '4'),
    (0x06, '5'),
    (0x07, '6'),
    (0x08, '7'),
    (0x09, '8'),
    (0x0A, '9'),
    (0x0B, '0'),
    (0x0C, '-'),
    (0x34, '.'),
    (0x33, '.'),
    (0x4A, '-'),
    (0x53, '.'),
    (0x47, '7'),
    (0x48, '8'),
    (0x49, '9'),
    (0x4B, '4'),
    (0x4C, '5'),
    (0x4D, '6'),
    (0x4F, '1'),
    (0x50, '2'),
    (0x51, '3'),
    (0x52, '0'),
];

/// The characters of a number the keys pressed this frame type, in the order of the table.
pub(super) fn typed_characters(pressed: &dyn Fn(usize) -> bool) -> Vec<char> {
    TYPED
        .iter()
        .filter(|&&(code, _)| pressed(code))
        .map(|&(_, character)| character)
        .collect()
}

/// The keys while an object is being turned: X and Z tip it about that level axis of the course, Y
/// turns it about the upright one again, S sizes it (as Blender's R and S with an axis); the digits,
/// the minus and the point type the degrees or the size (the number row or the keypad), Backspace
/// takes the last back, Enter keeps the change.
fn take_turning_keys(editor: &mut Editor, pressed: &dyn Fn(usize) -> bool) {
    use super::objects::Axis;
    use rc2k_core::stage_edit::object_pose::LevelAxis;
    let sizing = editor
        .objects
        .turning
        .as_ref()
        .is_some_and(|t| t.axis == Axis::Size);
    for (code, axis) in [
        (key::X, Axis::Level(LevelAxis::X)),
        (key::Y, Axis::Upright),
        (key::Z, Axis::Level(LevelAxis::Z)),
    ] {
        if pressed(code) {
            if sizing {
                // As with faces, an axis key while sizing would size along that axis: an object
                // has one size, so it is said, and R goes back to turning.
                editor.message =
                    "an object's size is the same along every axis: R turns it again, then X or Z tips it"
                        .to_owned();
            } else {
                super::panel::choose_axis(editor, axis);
            }
        }
    }
    if pressed(key::S) {
        super::panel::choose_axis(editor, Axis::Size);
    }
    if pressed(key::R) {
        super::panel::choose_axis(editor, Axis::Upright);
    }
    for character in typed_characters(pressed) {
        editor.objects.type_char(character);
    }
    if pressed(key::BACKSPACE) {
        editor.objects.backspace();
    }
    if pressed(key::ENTER) {
        super::panel::keep_turn(editor);
    }
}

/// Whether the open mod mode has a command on the letter `letter`: the mode keeps it.
fn mode_keeps_letter(editor: &Editor, letter: u8) -> bool {
    use rc2k_program::editor::keys::KeyCode;
    editor.modes.open.as_ref().is_some_and(|open| {
        open.spec
            .commands
            .iter()
            .any(|c| c.key.is_some_and(|k| k.code == KeyCode::Char(letter)))
    })
}

/// The keys for what is done over and over when a stage is dressed (the Move tool, faces selected):
/// `[` and `]` darken and lighten the picked corners by the step, L lays the picture from above
/// (Shift+L along the longest edge), comma and period turn it (they jump between overlaps while
/// those are shown), Ctrl+comma and Ctrl+period repeat it half as often and twice as often,
/// Ctrl+arrows shift its window, F puts the camera in front of the picked face and Alt+A lets the
/// selection go.
fn take_dressing_keys(
    editor: &mut Editor,
    pressed: &dyn Fn(usize) -> bool,
    shift: bool,
    alt: bool,
    control: bool,
) {
    use super::picture_ui::{Op, SHIFT_SHARE};
    use rc2k_core::stage_edit::light::LightEdit;
    use rc2k_core::stage_edit::placement::Turn;
    if editor.tool != Tool::Move || editor.grab.is_some() || editor.drag.is_some() {
        return;
    }
    let mut op = None;
    if control {
        for (code, by) in [
            (key::LEFT, [-SHIFT_SHARE, 0.0]),
            (key::RIGHT, [SHIFT_SHARE, 0.0]),
            (key::UP, [0.0, -SHIFT_SHARE]),
            (key::DOWN, [0.0, SHIFT_SHARE]),
        ] {
            if pressed(code) {
                op = Some(Op::Shift(by));
            }
        }
        if pressed(key::PERIOD) {
            op = Some(Op::Repeat(2.0));
        }
        if pressed(key::COMMA) {
            op = Some(Op::Repeat(0.5));
        }
    } else {
        // Alt+L is the work light's.
        if pressed(key::L) && !alt && !mode_keeps_letter(editor, b'L') {
            op = Some(if shift { Op::LayAlong } else { Op::FromAbove });
        }
        if !editor.show_overlaps {
            if pressed(key::COMMA) {
                op = Some(Op::Turn(Turn::Left));
            }
            if pressed(key::PERIOD) {
                op = Some(Op::Turn(Turn::Right));
            }
        }
        let step = editor.light_step.clamp(1, 128) as i16;
        if pressed(key::LEFT_BRACKET) {
            super::panel::light_corners(editor, LightEdit::Step(-step));
        }
        if pressed(key::RIGHT_BRACKET) {
            super::panel::light_corners(editor, LightEdit::Step(step));
        }
        if pressed(key::F)
            && !mode_keeps_letter(editor, b'F')
            && let Some(face) = editor.picked_face()
        {
            look_at_face(editor, face);
        }
        if alt && pressed(key::A) && !mode_keeps_letter(editor, b'A') {
            run_command(editor, Cmd::SelectNone);
        }
    }
    if op.is_some() {
        editor.picture_op = op;
    }
}

/// A command of the table done as a key asks (the same doing as the shelf's, the palette's and the
/// menu's).
fn run_command(editor: &mut Editor, cmd: Cmd) {
    super::commands::run(editor, cmd);
}

/// The keys of the editor, once a frame.
fn take_keys(o: Owners<'static>, editor: &mut Editor, seconds: f64) {
    let devices = &o.input.devices;
    // What is held comes from the window's own record, not the game's key table, which is cleared
    // every frame (`silence_controls`): a held key would otherwise act only when the keyboard
    // repeats it (in jerks, after a delay) and a modifier not at all.
    let down = |k: usize| {
        let held = crate::input::held_keys::is_down;
        match k {
            key::SHIFT => held(key::SHIFT) || held(key::RIGHT_SHIFT),
            key::CONTROL => held(key::CONTROL) || held(key::RIGHT_CONTROL),
            k => held(k),
        }
    };
    let pressed = |k: usize| devices.keys_pressed.byte(k) & 1 != 0;
    let control = down(key::CONTROL);
    if control && editor.objects.turning.is_none() && !super::turn_scale_ui::active(editor) {
        super::interface::take_keys(&pressed);
    }
    if control && pressed(key::SPACE) {
        editor.palette.toggle();
    }
    let eaten = std::mem::take(&mut editor.escape_eaten);
    let menu_keys = super::context_menu::keys_wait(editor);
    if pressed(key::ESCAPE) && !eaten {
        if editor.palette.open {
            // The palette closes itself.
        } else if menu_keys {
            // So do the menus of the view.
        } else if editor.boxing.take().is_some() {
            editor.message = "box cancelled".to_owned();
        } else if editor.texture_pick.disarm() {
            editor.message = "no texture picked".to_owned();
        } else if super::turn_scale_ui::active(editor) {
            super::turn_scale_ui::cancel(editor);
        } else if editor.objects.turning.is_some() {
            editor.objects.cancel_turning();
            editor.message = "turn given back".to_owned();
        } else if editor.tool == Tool::Line
            && !editor.placing
            && editor.grab.is_none()
            && !editor.confirm_close
        {
            super::lines::escape(editor);
        } else if editor.placing {
            super::place_car::toggle(editor);
        } else if super::paint::escape(editor) {
            // A paint stroke given up, or the eyedropper put down.
        } else if editor.sculpt.is_stroking() {
            super::sculpt::cancel(editor);
        } else if super::sculpt_bumps::escape(editor) {
            // The bumps shown (or the outline being drawn) dropped.
        } else if editor.drag.is_some() {
            super::panel::cancel_drag(editor);
        } else if editor.grab.is_some() {
            editor.cancel_grab();
        } else if super::knife_ui::active(editor) {
            super::knife_ui::cancel(editor);
        } else if super::face_copy_ui::active(editor) {
            super::face_copy_ui::lay(editor, true);
        } else if editor.confirm_close {
            // Escape answers the question: Cancel.
            editor.confirm_close = false;
            editor.quit_after = false;
        } else if editor.tool == Tool::Mod {
            // The mod tool is told and let go; the next Escape closes the editor.
            editor.modes.requests.push(super::mode::Request::Cancel);
        } else if editor.panels.help {
            editor.panels.help = false;
        } else if editor.has_selection() {
            // The selection goes first; the next Escape closes the editor.
            editor.let_go_selection();
            editor.message = "selection let go (Escape again closes the editor)".to_owned();
        } else {
            editor.request_close();
        }
    }
    // While a menu of the view is open its keys are the menu's (the arrows move its highlight,
    // Enter runs a line): none of them reaches the editor's own.
    if menu_keys {
        return;
    }
    if !control && pressed(key::M) {
        run_command(
            editor,
            if down(key::SHIFT) {
                Cmd::MapWindow
            } else {
                Cmd::WholeStage
            },
        );
    }
    if !control {
        if pressed(key::N) {
            run_command(editor, Cmd::ItemPanel);
        }
        if pressed(key::PAGE_DOWN) {
            run_command(editor, Cmd::NextPlace);
        }
        if pressed(key::PAGE_UP) {
            run_command(editor, Cmd::PreviousPlace);
        }
        if pressed(key::T) {
            run_command(editor, Cmd::Shelf);
        }
        if pressed(key::K) && down(key::SHIFT) {
            run_command(editor, Cmd::Knife);
        } else if pressed(key::K) && !mode_keeps_letter(editor, b'K') {
            run_command(editor, Cmd::Browser);
        }
        // F3 shows or hides the second view, Shift+F3 swaps it with the main view.
        if pressed(key::F3) {
            if down(key::SHIFT) {
                super::inset::swap(editor);
            } else {
                super::inset::toggle(editor);
            }
        }
        // F4 opens the outliner (Alt+F4 is the window's).
        if pressed(key::F4) && !down(key::ALT) {
            super::outliner::toggle(editor);
        }
        if pressed(key::F1) {
            run_command(editor, Cmd::Help);
        }
        if pressed(key::F9) {
            run_command(editor, Cmd::TestDrive);
        }
    }
    if editor.map.is_some() {
        // The whole-stage view has its own keys; the editing ones wait for the camera.
        let (width, height) = crate::shell::frame::screen_size(o.system);
        let size = [f64::from(width), f64::from(height)];
        super::overview::keys(editor, seconds, &down, &pressed, size);
        return;
    }
    // While an object, or the selection, is turned or scaled, the keys are the change's only (the
    // letters choose what it does, the digits and the keypad type a number; the camera stays): the
    // keys that end it are not also the editor's own that frame.
    if editor.objects.turning.is_some() {
        take_turning_keys(editor, &pressed);
        return;
    }
    if super::turn_scale_ui::active(editor) {
        super::turn_scale_ui::take_keys(editor, &pressed);
        return;
    }
    let line_grabbing = super::line_grab::active(editor);
    if !line_grabbing {
        take_view_keys(editor, &pressed, control);
    }
    if !control {
        super::workspace_ui::take_keys(editor, &pressed);
    }
    if line_grabbing {
        super::line_grab::take_keys(editor, &pressed, down(key::SHIFT));
    }
    if !control {
        let speed = SPEEDS[editor.speed] * if down(key::SHIFT) { SHIFT_FACTOR } else { 1.0 };
        let ahead = forward(&editor.camera);
        let (sy, cy) = portable::sin_cos(editor.camera.yaw);
        // Right of the way the camera looks, level.
        let right = [cy, 0.0, -sy];
        let mut step = [0.0f64; 3];
        let mut add = |on: bool, by: [f64; 3], sign: f64| {
            if on {
                for k in 0..3 {
                    step[k] += by[k] * sign;
                }
            }
        };
        add(down(key::W), ahead, 1.0);
        add(down(key::S), ahead, -1.0);
        add(down(key::D), right, 1.0);
        add(down(key::A), right, -1.0);
        add(down(key::E), [0.0, 1.0, 0.0], 1.0);
        add(down(key::Q), [0.0, 1.0, 0.0], -1.0);
        if editor.views.is_ortho() {
            // The keys pan the picture (W up, S down, A left, D right) and slide the slice of the
            // stage that is drawn along the view (E into the picture, Q out of it).
            let axis =
                |plus: usize, minus: usize| f64::from(i8::from(down(plus)) - i8::from(down(minus)));
            let by = [
                axis(key::D, key::A),
                axis(key::W, key::S),
                axis(key::E, key::Q),
            ];
            editor.views.fly(
                &editor.camera,
                by,
                seconds,
                down(key::SHIFT),
                SPEEDS[editor.speed],
            );
        } else {
            for k in 0..3 {
                editor.camera.place[k] += step[k] * speed * seconds;
            }
        }
        if pressed(key::C) {
            run_command(editor, Cmd::BehindCar);
        }
        // A mode that has a command on P keeps it: the place mode is then the shelf's button.
        let mode_has_p = editor.modes.open.as_ref().is_some_and(|open| {
            open.spec
                .commands
                .iter()
                .any(|c| c.key == Some(rc2k_program::editor::keys::Key::plain(b'P')))
        });
        if pressed(key::P) && !mode_has_p {
            run_command(editor, Cmd::PlaceCar);
        }
        if pressed(key::R) {
            if super::turn_scale_ui::takes_r(editor) {
                // R turns the selected faces or corners (and the objects among them, by their
                // places) about their middle, as Blender's rotate does.
                super::turn_scale_ui::begin(editor);
            } else if editor.tool == Tool::Object
                || !super::panel::selected_objects(editor).is_empty()
            {
                // R turns the New object tool's object, or the objects selected, by the mouse, as
                // Blender's rotate does; the panel's button makes the scene again.
                super::panel::begin_turn(editor);
            } else {
                editor.reload = editor.stale;
            }
        }
        if pressed(key::KEYPAD_PLUS) {
            run_command(editor, Cmd::FasterFlying);
        }
        if pressed(key::KEYPAD_MINUS) {
            run_command(editor, Cmd::SlowerFlying);
        }
        // F2 puts the cursor in the first field of the box beside the chosen road point.
        if pressed(key::F2) && editor.tool == Tool::Line {
            editor.lines.point_box.focus = Some(super::point_box::BoxField::First);
        }
        if pressed(key::DELETE) {
            if editor.tool == Tool::Line {
                super::lines::delete_selected(editor);
            } else {
                super::panel::toggle_removed(editor);
            }
        }
        if pressed(key::TAB) {
            super::panel::switch_mode(editor);
        }
        if editor.grab.is_none() && editor.drag.is_none() && !line_grabbing {
            for (code, tool) in [
                (key::ONE, Tool::Move),
                (key::TWO, Tool::Face),
                (key::THREE, Tool::Object),
                (key::FOUR, Tool::Line),
                (key::FIVE, Tool::Sculpt),
            ] {
                if pressed(code) {
                    editor.tool = tool;
                }
            }
            // Enter makes the new face (Enter keeps a grab: that is below).
            if pressed(key::ENTER) && editor.tool == Tool::Mod {
                editor.modes.requests.push(super::mode::Request::Confirm);
            } else if pressed(key::ENTER) && editor.tool == Tool::Line {
                if let Some(id) = editor.lines.current {
                    super::lines::apply(editor, id);
                }
            } else if pressed(key::ENTER) && editor.tool != Tool::Move {
                super::panel::make_new(editor);
            }
        }
        if pressed(key::G) && editor.grab.is_none() && !line_grabbing {
            editor.asks.grab = true;
        }
        if let Some(open) = &editor.modes.open
            && editor.grab.is_none()
            && editor.drag.is_none()
        {
            let held = super::mod_ui::modifier_bits(down(key::SHIFT), false, down(key::ALT));
            let asks = super::mod_ui::keys_to_requests(open, held, pressed);
            editor.modes.requests.extend(asks);
        }
        if pressed(key::Z) && editor.grab.is_none() && !line_grabbing {
            run_command(editor, Cmd::Wireframe);
        }
        if pressed(key::V) {
            run_command(editor, Cmd::Gaps);
        }
        if pressed(key::B) {
            run_command(editor, Cmd::Overlaps);
        }
        if editor.show_overlaps && pressed(key::COMMA) {
            super::overlaps::jump(editor, false);
        }
        if editor.show_overlaps && pressed(key::PERIOD) {
            super::overlaps::jump(editor, true);
        }
        if pressed(key::L) && down(key::ALT) {
            run_command(editor, Cmd::WorkLight);
        }
        if pressed(key::H) {
            run_command(
                editor,
                if down(key::ALT) {
                    Cmd::ShowHidden
                } else {
                    Cmd::Hide
                },
            );
        }
        if pressed(key::O)
            && editor
                .mod_overlays
                .any(editor.modes.open.as_ref().map(|o| o.spec.id.as_str()))
        {
            editor.message = editor.mod_overlays.toggle().to_owned();
        }
        take_dressing_keys(editor, &pressed, down(key::SHIFT), down(key::ALT), false);
        if editor.grab.is_some() {
            use rc2k_core::stage_edit::handle::Axis;
            for (code, axis) in [(key::X, Axis::X), (key::Y, Axis::Y), (key::Z, Axis::Z)] {
                if pressed(code) {
                    editor.asks.lock = Some(axis);
                }
            }
            // Along a locked axis a typed number is the distance, in metres.
            if let Some(grab) = editor.grab.as_mut()
                && grab.lock.is_some()
                && editor.asks.lock.is_none()
            {
                for character in typed_characters(&pressed) {
                    editor.asks.typed |= grab.typed.push(character);
                }
                if pressed(key::BACKSPACE) {
                    grab.typed.backspace();
                    editor.asks.typed = true;
                }
            }
            if pressed(key::ENTER) {
                editor.asks.keep = true;
            }
        } else if super::face_copy_ui::active(editor) {
            if pressed(key::ENTER) {
                super::face_copy_ui::lay(editor, false);
            }
        } else if pressed(key::Y) && !line_grabbing && editor.tool != Tool::Line {
            run_command(editor, Cmd::Split);
        }
    } else {
        if pressed(key::Z) {
            if down(key::SHIFT) {
                super::panel::redo(editor);
            } else {
                super::panel::undo(editor);
            }
        }
        if pressed(key::Y) {
            super::panel::redo(editor);
        }
        if pressed(key::E) && editor.grab.is_none() && !line_grabbing {
            run_command(editor, Cmd::Extrude);
        }
        if pressed(key::D) && editor.grab.is_none() && !line_grabbing {
            run_command(editor, Cmd::Duplicate);
        }
        take_dressing_keys(editor, &pressed, down(key::SHIFT), down(key::ALT), true);
        // A mode that has a command on Ctrl+J has it: the editor's own merge is for a stage.
        let mode_has_it = editor.modes.open.as_ref().is_some_and(|open| {
            open.spec.commands.iter().any(|c| {
                c.key
                    == Some(rc2k_program::editor::keys::Key::with(
                        rc2k_program::editor::keys::KeyCode::Char(b'J'),
                        rc2k_program::editor::keys::CTRL,
                    ))
            })
        });
        if pressed(key::T) {
            run_command(editor, Cmd::CopyPicture);
        }
        if pressed(key::J) && !mode_has_it {
            editor.asks.merge = Some(if down(key::SHIFT) {
                rc2k_core::stage_edit::weld::MergeKind::Pairs
            } else {
                rc2k_core::stage_edit::weld::MergeKind::Corners
            });
        }
        if let Some(open) = &editor.modes.open
            && editor.grab.is_none()
            && editor.drag.is_none()
        {
            let held = super::mod_ui::modifier_bits(down(key::SHIFT), true, down(key::ALT));
            let asks = super::mod_ui::keys_to_requests(open, held, pressed);
            editor.modes.requests.extend(asks);
        }
        if pressed(key::S) {
            run_command(editor, Cmd::Save);
        }
    }
    editor.camera.pitch = editor.camera.pitch.clamp(-MOST_PITCH, MOST_PITCH);
}

/// The editor's loop with the race's HUD off (the countdown, the clock, the gauges, the map): the
/// race's own "no place" state, which its panel and mirror are not drawn in, is set for the loop.
fn editor_loop(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    race.replay.finish_mut().no_place = true;
    // The race is frozen while the editor is open, so the car's revs are held, as a replay's are.
    // Nothing of the race is heard meanwhile: the race's sound step is not run for an open editor.
    race.shared.replay_file_mut().hold_car_revs = true;
    let result = frames(race, o);
    race.shared.replay_file_mut().hold_car_revs = false;
    race.replay.finish_mut().no_place = false;
    result
}

/// Texture `texture` of the game's stage `from` added to this stage's table, past the textures it
/// has: the kind it names there is listed here, and the scene is made again to have its record.
/// What the picture is, the stage's own pictures decide: a kind whose picture this stage does not
/// load shows nothing.
pub(super) fn add_texture(editor: &mut Editor, from: u32, texture: u32) -> bool {
    match bring_texture(editor, from, texture) {
        Some(number) => {
            // A texture the player asked for is chosen as a clicked one is: new faces are made
            // with it too.
            editor.chosen_texture = Some(number as u16);
            editor.new_look.texture = number as u16;
            true
        }
        None => false,
    }
}

/// `add_texture` for a texture the editor itself needs (a new sidewalk's pictures): the table
/// gets it, but the texture the player chose, and the look new faces are made with, stay as they
/// were. The number it has is given.
pub(super) fn bring_texture(editor: &mut Editor, from: u32, texture: u32) -> Option<usize> {
    let (message, number) = match try_add_texture(editor, from, texture) {
        Ok((done, number)) => (done, Some(number)),
        Err(why) => (format!("not added: {why}"), None),
    };
    editor.message = message;
    crate::program_log::log(&format!("editor: {}", editor.message));
    number
}

fn try_add_texture(
    editor: &mut Editor,
    from: u32,
    texture: u32,
) -> Result<(String, usize), String> {
    use rc2k_core::race::extended_course::{ExtraTexture, Traits};
    if !(1..BYTE_TEXTURES as u32).contains(&texture) {
        return Err(format!(
            "a texture of a stage's table is numbered 1 to {}",
            BYTE_TEXTURES - 1
        ));
    }
    let prefs = load::stage_prefs_file(from).map_err(|_| {
        format!(
            "the settings of stage {} cannot be read",
            super::words::stage(from)
        )
    })?;
    let source = prefs.texture_kinds();
    let kind = source[texture as usize];
    if kind == 0 {
        return Err(format!(
            "stage {}'s table has no texture {texture}",
            super::words::stage(from)
        ));
    }
    let mut table = editor.texture_table();
    if let Some(have) = table.iter().skip(1).position(|&k| k == kind) {
        return Err(format!(
            "this stage has that texture already: texture {}",
            have + 1
        ));
    }
    let (tint, speed, source_frames) = prefs.texture_traits(texture as usize);
    // An animated texture brings the textures it shows in turn (a kind this stage has already is used
    // as it is).
    let mut wanted = vec![texture as usize];
    if speed != 0 {
        for frame in source_frames {
            let frame = usize::from(frame);
            if frame != 0 && !wanted.contains(&frame) {
                wanted.push(frame);
            }
        }
    }
    let number_of = |source_texture: usize, table: &mut Vec<u32>, added: &mut Vec<usize>| {
        let kind = source[source_texture];
        match table.iter().skip(1).position(|&k| k == kind) {
            Some(have) => have + 1,
            None => {
                table.push(kind);
                added.push(source_texture);
                table.len() - 1
            }
        }
    };
    let mut added = Vec::new();
    let numbers: Vec<(usize, usize)> = wanted
        .iter()
        .map(|&t| (t, number_of(t, &mut table, &mut added)))
        .collect();
    if table.len() > MOST_TEXTURES {
        return Err(format!("a stage has room for {MOST_TEXTURES} textures"));
    }
    let number = numbers[0].1;
    let frames: [u16; 8] = std::array::from_fn(|k| {
        let frame = usize::from(source_frames[k]);
        numbers
            .iter()
            .find(|&&(t, _)| t == frame)
            .map_or(0, |&(_, n)| n as u16)
    });
    for source_texture in added {
        let kind = source[source_texture];
        let traits = if source_texture == texture as usize {
            Traits {
                tint,
                speed: u16::from(speed),
                frames: if speed != 0 { frames } else { [0; 8] },
            }
        } else {
            Traits::default()
        };
        editor.extras.textures.push(ExtraTexture {
            kind,
            record: None,
            traits,
        });
    }
    // The scene is made again with the table: the texture's record is made when the stage loads,
    // and its picture is listed with the stage's.
    editor.reload = true;
    Ok((
        format!(
            "texture {number} added: the kind of stage {}'s texture {texture}{} (the scene is made again; its picture is loaded \
             with the stage)",
            super::words::stage(from),
            if speed != 0 {
                " with its animation and its frames"
            } else {
                ""
            }
        ),
        number,
    ))
}

/// The picture file `path` (a PCX or a PNG) added to a stage of a mod as a texture of its own: the
/// picture is made a PCX in the stage's folder, the texture takes the look (surface) of the one
/// chosen in the list, and the scene is made again to show it.
fn add_picture(
    race: &Race,
    editor: &mut Editor,
    path: &str,
    says: rc2k_core::mods::picture_surface::Says,
) -> bool {
    let (message, added) = match try_add_picture(race, editor, path, says) {
        Ok(done) => (done, true),
        Err(why) => (format!("not added: {why}"), false),
    };
    editor.message = message;
    crate::program_log::log(&format!("editor: {}", editor.message));
    added
}

fn try_add_picture(
    race: &Race,
    editor: &mut Editor,
    path: &str,
    says: rc2k_core::mods::picture_surface::Says,
) -> Result<String, String> {
    use rc2k_core::mods::stage as mod_stage;
    use rc2k_core::race::extended_course::{ExtraTexture, RECORD_BYTES, Traits};
    let Target::Stage(stage) = &editor.target else {
        return Err(
            "only a stage of a mod can have pictures of its own: make a new stage first".to_owned(),
        );
    };
    let stage_name = stage.name.clone();
    let chosen = editor.chosen_texture.ok_or(
        "choose the texture in the list that the new one is to be like (its surface and look)",
    )?;
    let template = template_record(race, editor, chosen)?;
    if path.trim().is_empty() {
        return Err("name the picture file (a PCX or PNG)".to_owned());
    }
    let bytes = super::save::read_picture_file(&editor.mod_id, path.trim())?;
    let pcx = rc2k_core::stage_edit::picture::to_pcx(&bytes).map_err(|e| e.0)?;
    let table = editor.texture_table();
    if table.len() >= MOST_TEXTURES {
        return Err(format!("a stage has room for {MOST_TEXTURES} textures"));
    }
    let used = editor.extras.pictures_of_kinds();
    let number = mod_stage::PICTURES
        .step_by(2)
        .find(|n| !used.contains(n))
        .ok_or("the stage has all the pictures of its own it can have")?;
    super::save::save_stage_picture(&editor.mod_id, &stage_name, number, &pcx)?;
    // The picture's one texture: the whole picture, laid on a face as the chosen texture is.
    let (width, height) = rc2k_core::stage_edit::picture::size_of(&pcx);
    let mut record = Box::new(template);
    says.lay_over(&mut record[..]);
    let (u, v) = (width * 256 - 1, height * 256 - 1);
    for (k, value) in [0, 0, u, 0, 0, v, u, v].into_iter().enumerate() {
        record[2 * k..2 * k + 2].copy_from_slice(&(value as u16).to_le_bytes());
    }
    debug_assert_eq!(record.len(), RECORD_BYTES);
    editor.extras.textures.push(ExtraTexture {
        kind: number * 16,
        record: Some(record),
        traits: Traits::default(),
    });
    let new_number = editor.extras.textures.len() + BYTE_TEXTURES - 1;
    editor.reload = true;
    // An added picture is chosen as a clicked texture is: new faces are made with it too.
    editor.chosen_texture = Some(new_number as u16);
    editor.new_look.texture = new_number as u16;
    Ok(format!(
        "texture {new_number} added: your picture (a {width} x {height} PCX in the stage's folder, picture {number}), \
         like texture {chosen}{} (the scene is made again)",
        match says.describe() {
            d if d.is_empty() => String::new(),
            d => format!(" ({d}, as the mod says)"),
        }
    ))
}

/// The info record of texture `texture` of the stage as it is edited: its own when it has one, else
/// the course info's record of its kind.
pub(super) fn template_record(
    race: &Race,
    editor: &Editor,
    texture: u16,
) -> Result<[u8; 0x80], String> {
    let texture = usize::from(texture);
    let table = editor.texture_table();
    let kind = *table
        .get(texture)
        .filter(|&&k| k != 0)
        .ok_or("that texture is not in the table")?;
    if let Some(own) = texture
        .checked_sub(BYTE_TEXTURES)
        .and_then(|n| editor.extras.textures.get(n))
        .and_then(|t| t.record.as_deref())
    {
        return Ok(*own);
    }
    let bytes = crate::race::course_places::info_bytes(
        &race.course.stage.course,
        kind.wrapping_mul(0x80),
        0x80,
    )
    .map_err(|_| "the course info of that texture cannot be read")?;
    bytes
        .try_into()
        .map_err(|_| "the course info's record is cut short".to_owned())
}

/// Whether the editor's frames are running on a stage that is loaded: false while the stage loads
/// (the first time or again with the edits), when the scene on the screen is not the editor's.
static SCENE_LIVE: AtomicBool = AtomicBool::new(false);

/// The editor's marks over the scene are due: the stage is loaded and the frames are running.
pub(super) fn scene_live() -> bool {
    SCENE_LIVE.load(Ordering::Relaxed)
}

fn frames(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    SCENE_LIVE.store(true, Ordering::Relaxed);
    let done = frame_loop(race, o);
    super::views::finish(&o);
    super::inset::finish();
    SCENE_LIVE.store(false, Ordering::Relaxed);
    done
}

fn frame_loop(race: &Race, o: Owners<'static>) -> Result<(), Refused> {
    let system = o.system;
    for c in 0..8 {
        race.car_blocks_mut().cars[c as usize].reset_marker = 10;
    }
    system.window_loop().paused.set(0);
    race.shared.vars_mut().scene_switch = false;
    crate::drive::race_parts::restart_clock(race, &system.session.picture_clock);
    let mut last = Instant::now();
    // The race's step clock (what the animated textures follow) runs on in the editor, at the
    // race's rate.
    let mut steps = 0.0_f64;
    loop {
        crate::drive::race_parts::restart_clock(race, &system.session.picture_clock);
        if !system.session.flags.window_active.is_set() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            last = Instant::now();
            continue;
        }
        crate::drive::race_parts::input_update(o);
        let frame = super::step_time::StepTime::start();
        let seconds = last.elapsed().as_secs_f64().min(LONGEST_FRAME);
        last = Instant::now();
        steps += seconds * STEPS_PER_SECOND;
        race.car_blocks_mut().cars[0].step_clock = steps as u32;
        {
            let mut guard = state::lock();
            let Some(editor) = guard.as_mut() else {
                return Ok(());
            };
            take_keys(o, editor, seconds);
            if editor.map.is_none() {
                take_pad(o, editor, seconds);
            }
            editor.camera.pitch = editor.camera.pitch.clamp(-MOST_PITCH, MOST_PITCH);
            if editor.close {
                return Ok(());
            }
            if std::mem::take(&mut editor.test_drive) && super::test_drive::begin(race, editor)? {
                return Ok(());
            }
            if let Some(course) = editor.form.look_change.take() {
                *REOPEN
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Carried {
                    stage: course,
                    form: editor.form.clone(),
                    details: editor.details.clone(),
                });
                return Ok(());
            }
            super::menu_picture::make(race, editor);
            super::measure_ui::tick(editor);
            super::repair_ui::tick(editor);
            super::save_job::poll(editor);
            if std::mem::take(&mut editor.details_save) {
                // The details go into the manifest a save being written writes too: after it.
                super::save_job::wait(editor);
                editor.message = match save_details(editor) {
                    Ok(done) => done,
                    Err(why) => format!("not saved: {why}"),
                };
                crate::program_log::log(&format!("editor: {}", editor.message));
            }
            if std::mem::take(&mut editor.form.create)
                && !super::foreign_mod::held_back(editor, super::foreign_mod::Resume::Create)
            {
                match make_stage(editor) {
                    Ok(mut said) => {
                        // The new stage is shown from behind its car, with the Lines tool up to
                        // draw its road.
                        editor.form.show = false;
                        super::interface::set_last_stage_mod(&editor.mod_id);
                        editor.fresh_blank = true;
                        editor.tool = Tool::Line;
                        said.add(&super::foreign_mod::line(&editor.mod_id));
                        said.add("draw its road with the Lines tool");
                        if said.whole() {
                            editor.message = said.line();
                        } else {
                            // The stage is made; the part named is not saved with it.
                            editor.refuse(said.line());
                        }
                    }
                    Err(why) => editor.message = format!("not made: {why}"),
                }
                crate::program_log::log(&format!("editor: {}", editor.message));
            }
            let put = std::mem::take(&mut editor.put_after_add);
            let shaft = std::mem::take(&mut editor.shaft_after_add);
            let mut added = false;
            if let Some((from, texture)) = editor.add_texture.take() {
                added = add_texture(editor, from, texture);
            }
            let says = std::mem::take(&mut editor.add_says);
            if let Some(path) = editor.add_picture.take() {
                added = add_picture(race, editor, &path, says);
            }
            if let Some(op) = editor.picture_op.take() {
                super::picture_ui::apply(race, editor, op);
            }
            // A texture the browser had to add first is then put on the faces it was clicked for.
            if put
                && added
                && let Some(texture) = editor.chosen_texture
                && !editor.texture_pick.give(texture)
                && !super::lines::put_texture_on_fence(editor, texture)
            {
                super::panel::retexture_selected(editor, texture);
            }
            if shaft && added {
                super::light_shaft_ui::make(editor);
            }
            if let Some(kept) = editor.rebase_kept.take()
                && restore(editor, *kept)
            {
                return Ok(());
            }
            if let Some(file) = editor.rebase.take()
                && rebase(editor, file)
            {
                return Ok(());
            }
            if let Some(new) = editor.new_stage.take()
                && take_new_stage(editor, *new)
            {
                return Ok(());
            }
            super::lines::note_records(race, editor);
            super::picture_ui::note_mirror(race, editor);
            super::picture_ui::note_refusals(race, editor);
            super::knife_ui::apply(race, editor);
            super::host_edits::resume_line(editor);
            super::program::poll(editor);
            super::browser::choose_added(editor);
            super::light_shaft_ui::make_after_build(editor);
            super::wall_presets::lay_waiting(editor);
            editor.refresh_nearby();
            if editor.check_structure {
                editor.check_structure = false;
                editor.stale = needs_reload(editor);
            }
            if editor.stale
                && editor.drag.is_none()
                && editor.last_edit.elapsed().as_secs_f64() > RELOAD_AFTER
            {
                editor.reload = true;
            }
            if editor.reload {
                prepare_reload(editor);
                if RELOAD.load(Ordering::Relaxed) {
                    return Ok(());
                }
            }
            if let Some(at) = editor.place_request.take() {
                match super::place_car::put(race, at)? {
                    super::place_car::Placed::Done => {
                        editor.placing = false;
                        editor.refusal = None;
                        editor.message =
                            "the car is placed there (C puts the camera behind it)".to_owned();
                    }
                    super::place_car::Placed::Refused(why) => {
                        editor.refuse(format!("not placed: {why}"));
                    }
                }
            }
            if editor.behind_car {
                editor.views.leave();
                editor.camera = behind_car(race);
                editor.behind_car = false;
            }
            if let Some(face) = editor.look_at.take() {
                look_at_face(editor, face);
            }
            if editor.scene_stale {
                show_edits(race, editor)?;
            }
            if editor.points_stale {
                show_points(race, editor)?;
            }
            if !editor.corners_dirty.is_empty() {
                show_corners(race, editor)?;
            }
            if !editor.objects_dirty.is_empty() {
                show_objects(race, editor)?;
            }
            if !editor.looks_dirty.is_empty() {
                show_looks(race, editor)?;
            }
            editor.facts = editor.picked_face().and_then(|f| facts_of(race, editor, f));
            editor.views.prepare(&o, &mut editor.camera);
            super::inset::publish(editor);
            show_camera(race, &editor.camera);
            super::sections_ui::sync(race, o.scene, editor)?;
            super::kind_props::sync(race, o.scene, editor);
            super::place_car::follow_camera(race, o.scene, editor)?;
            super::place_car::feel_weather(race)?;
            super::work_light::show(race, o.scene, editor)?;
        }
        silence_controls(o);
        let turn = frame.millis();
        crate::drive::race_parts::race_frame(race, o)?;
        if frame.clock() > super::step_time::SLOW_FRAME {
            let (processor, clock) = frame.millis();
            crate::program_log::log(&format!(
                "editor: a slow frame: {processor} ms of processor time ({clock} ms by the clock), of which the editor's turn before the game's frame {} ms ({} ms)",
                turn.0, turn.1
            ));
        }
    }
}

/// The keys the editor has read are let go for the race's frame: the keys that fly the camera
/// (W, S ...) are the car's throttle and brake too, and the car would take them for as long as the
/// editor is open. The car stands still.
fn silence_controls(o: Owners<'static>) {
    let devices = &o.input.devices;
    for key in 0..crate::input::store::KEYS {
        devices.keys_down.set_byte(key, 0);
        devices.keys_now.set_byte(key, 0);
        devices.keys_pressed.set_byte(key, 0);
    }
}

/// `text` with its first letter in lower case, for a note that follows a semicolon.
pub(super) fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}
