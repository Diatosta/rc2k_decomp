//! What a mod's editor mode shows and does in the stage editor: the shelf's mode, tools and
//! commands, the sections of the Item panel (the program's widgets and the entries of the
//! document), the popup a command asks for, and the calls of the program that the player's
//! clicks, keys and edits cause. The program is asked in the frame that has the view (`process`);
//! what it answers is ops, checked and applied to the document or carried out here.
//!
//! The document is the editor's, not the program's: undo, redo and the unsaved question are the
//! stage editor's own, one timeline for the stage's edits and the document's.

use super::mode::{Available, OpenMode, Popup, Request};
use super::panel::{Screen, along};
use super::state::{Editor, Mode, Target, Tool};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::Ui;
use crate::programs::interface::EditorCall;
use rc2k_core::programs::editor::ops::decode_ops;
use rc2k_core::programs::editor::queries::{EditorSnapshot, Frame, Revisions, entries_of};
use rc2k_core::programs::editor::ui::{Counts, command_enabled, disabled_reason, section_shown};
use rc2k_core::programs::interface::page::decode_page;
use rc2k_core::stage_edit::corner_picks;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::pick::{Hit, pick};
use rc2k_core::stage_edit::timeline::Owner;
use rc2k_program::editor::calls::{
    ClickIn, CommandIn, EditorCallIn, MenuPickIn, OpenIn, PanelEventIn, PanelIn, ToolEvent, ToolIn,
    TranslateIn,
};
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::keys::{ALT, CTRL, Key, KeyCode, SHIFT};
use rc2k_program::editor::mode::PickMode;
use rc2k_program::editor::ops::{Op, Selection};
use rc2k_program::editor::query::SelectionRecord;
use std::sync::Arc;

/// How far from a place the camera is put to look at it, in units, and how far down it looks.
const LOOK_DISTANCE: f64 = 14.0;
const LOOK_PITCH: f64 = -0.55;
/// The name of the popup a command asks for.
const POPUP: &str = "mod menu";

/// The scan code of a key a mod's tool or command may take (the game's key table).
pub fn scan_code(code: KeyCode) -> Option<usize> {
    const ROWS: [(&[u8], usize); 3] = [
        (b"QWERTYUIOP", 0x10),
        (b"ASDFGHJKL", 0x1E),
        (b"ZXCVBNM", 0x2C),
    ];
    match code {
        KeyCode::Char(c @ b'1'..=b'9') => Some(0x02 + usize::from(c - b'1')),
        KeyCode::Char(b'0') => Some(0x0B),
        KeyCode::Char(c) => ROWS
            .iter()
            .find_map(|(row, first)| row.iter().position(|r| *r == c).map(|k| first + k)),
        KeyCode::Function(n @ 1..=10) => Some(0x3B + usize::from(n - 1)),
        KeyCode::Function(11) => Some(0x57),
        KeyCode::Function(12) => Some(0x58),
        KeyCode::Function(_) => None,
    }
}

/// The modifier bits the keys held make.
pub fn modifier_bits(shift: bool, control: bool, alt: bool) -> u8 {
    (u8::from(shift) * SHIFT) | (u8::from(control) * CTRL) | (u8::from(alt) * ALT)
}

/// What the keys pressed ask of the open mode: the tools and commands whose key is the one pressed
/// with exactly the modifiers held.
pub fn keys_to_requests(
    open: &OpenMode,
    held: u8,
    pressed: impl Fn(usize) -> bool,
) -> Vec<Request> {
    let hit = |key: &Option<Key>| {
        key.is_some_and(|k| k.modifiers == held && scan_code(k.code).is_some_and(&pressed))
    };
    let mut asks = Vec::new();
    for (n, tool) in open.spec.tools.iter().enumerate() {
        if hit(&tool.key) {
            asks.push(Request::Tool(n));
        }
    }
    for (index, command) in open.spec.commands.iter().enumerate() {
        if hit(&command.key) {
            asks.push(Request::Command {
                index,
                modifiers: held,
            });
        }
    }
    asks
}

/// The corner places picked, in the order they were picked, each once. They are the course's places,
/// not the ones shown (a move waiting for its course shows its points moved: the program looks for
/// corners where the course has them).
fn picked_places(editor: &Editor) -> Vec<[i32; 3]> {
    let mut places: Vec<[i32; 3]> = Vec::new();
    for place in editor
        .merge_picks
        .iter()
        .filter_map(|c| editor.image.points.get(c.point as usize).copied())
    {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    places
}

/// What is selected, as the commands and sections are shown by.
pub fn counts(editor: &Editor) -> Counts {
    let faces = match editor.mode {
        Mode::Faces => editor.selected.len(),
        Mode::Corner => usize::from(editor.picked_face().is_some()),
    };
    let places = picked_places(editor);
    Counts {
        faces,
        places: places.len(),
        entries: editor.modes.open.as_ref().map_or(0, |m| m.chosen.len()),
    }
}

impl Editor {
    /// Whether anything the editor would save is unsaved: the stage's edits, the document's or the reference pictures'.
    /// A stage whose save is still being written is not saved yet.
    pub fn unsaved(&self) -> bool {
        self.save_job.writing()
            || self.session.changed()
            || self.road_work_unsaved
            || self.modes.document_dirty()
            || self.refs.dirty
            || self.sections.unsaved()
            || self.pace.unsaved()
            || self.kind_props.unsaved()
            || self.details_unsaved()
            || self.mending_unsaved()
    }

    /// Whether what the Repair window changes itself of a stage being put right (its name, a split
    /// taken off) is not saved.
    fn mending_unsaved(&self) -> bool {
        match (&self.repair, &self.target) {
            (Some(repair), Target::Stage(stage)) => {
                repair.name_unsaved(&stage.display) || repair.split_off().is_some()
            }
            _ => false,
        }
    }

    /// Whether the Stage details typed are not saved: those of a stage of a mod, or of a new stage
    /// not made yet (which is made with them). The details of a stage of the game are not kept
    /// anywhere, so there is nothing of them to save.
    pub fn details_unsaved(&self) -> bool {
        self.program.is_none()
            && (self.blank || matches!(self.target, Target::Stage(_)))
            && self.details.unsaved()
    }

    /// Whether undo has a step to take back: any of the editor's histories has one.
    pub fn can_undo(&self) -> bool {
        self.modes.timeline.next_undo().is_some()
            || self.session.can_undo()
            || self.sections.doc.can_undo()
            || self.kind_props.depth() > 0
            || self.apply_history.undoable() > 0
    }

    /// Whether redo has a step to do again.
    pub fn can_redo(&self) -> bool {
        self.modes.timeline.next_redo().is_some()
            || self.session.can_redo()
            || self.sections.doc.can_redo()
            || self.apply_history.redoable() > 0
    }
}

/// The open mode's document's newest step taken back (or done again); what it was is told in the
/// status line. False: there was none (or no mode is open).
pub(super) fn step_document(editor: &mut Editor, redo: bool) -> bool {
    let step = editor.modes.open.as_mut().and_then(|m| {
        if redo {
            m.document.redo()
        } else {
            m.document.undo()
        }
    });
    let Some(step) = step else {
        return false;
    };
    editor.message = format!(
        "{}: {}",
        if redo { "done again" } else { "undone" },
        step.label
    );
    true
}

/// The document's newest step taken back where it is the newest step of the timeline too (a build
/// that failed because of it): false when it was not or there was none.
pub(super) fn undo_newest_document(editor: &mut Editor) -> bool {
    if editor.modes.timeline.next_undo() != Some(Owner::Document) {
        return false;
    }
    editor.modes.timeline.undo();
    step_document(editor, false)
}

/// The key a mode's target has: the stage the editor is on.
fn target_key(editor: &Editor) -> String {
    match &editor.target {
        super::state::Target::Stage(stage) => {
            let plain: String = stage
                .name
                .to_ascii_lowercase()
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        c
                    } else {
                        '-'
                    }
                })
                .take(rc2k_program::limits::MAX_EDITOR_TARGET_BYTES)
                .collect();
            if plain.is_empty() {
                format!("stage-{}", editor.stage)
            } else {
                plain
            }
        }
        super::state::Target::Edits => format!("stage-{}", editor.stage),
        super::state::Target::Program => editor
            .program
            .as_ref()
            .map_or_else(|| format!("stage-{}", editor.stage), |p| p.target.clone()),
    }
}

/// The editor's state as a call of a program sees it. The document's entries are only the open
/// mode's (`for_mode`).
pub(super) fn snapshot(
    o: &Owners<'static>,
    editor: &mut Editor,
    screen: &Screen,
    selection: u32,
    for_mode: Option<&str>,
) -> EditorSnapshot {
    let units = |m: f64| (m * f64::from(UNIT)).round() as i32;
    let (width, height) = crate::shell::frame::screen_size(o.system);
    // A mode that takes the objects' edits is told the faces picked without them (the objects go the
    // way of objects).
    let objects = editor.mode_takes(rc2k_program::editor::mode::HostEdits::OBJECTS);
    let picked: Vec<u32> = match editor.mode {
        Mode::Faces => editor
            .selected
            .iter()
            .copied()
            .filter(|&f| !(objects && super::host_edits::is_object_face(editor, f)))
            .collect(),
        Mode::Corner => editor.picked_face().into_iter().collect(),
    };
    let places = match editor.mode {
        Mode::Faces => Vec::new(),
        Mode::Corner => picked_places(editor),
    };
    let documents = match (&editor.modes.open, for_mode) {
        (Some(open), Some(mode)) if open.spec.id == mode => {
            entries_of(&open.document, &super::program::waiting_ids(editor))
        }
        _ => Vec::new(),
    };
    let document_revision = match (&editor.modes.open, for_mode) {
        (Some(open), Some(mode)) if open.spec.id == mode => open.document_revision(),
        _ => 0,
    };
    let tool = match editor.tool {
        Tool::Move => "move".to_owned(),
        Tool::Face => "face".to_owned(),
        Tool::Object => "object".to_owned(),
        Tool::Line => "lines".to_owned(),
        Tool::Sculpt => "sculpt".to_owned(),
        Tool::Mod => editor
            .modes
            .open
            .as_ref()
            .and_then(|m| m.tool.and_then(|n| m.spec.tools.get(n)))
            .map_or_else(|| "mod".to_owned(), |t| t.id.clone()),
    };
    let image = editor.modes.course(editor.course_revision, &editor.image);
    EditorSnapshot {
        image,
        sources: editor
            .program
            .as_ref()
            .and_then(|p| p.origins.as_ref())
            .map_or_else(
                || vec!["the stage being edited".to_owned()],
                |o| o.sources.clone(),
            ),
        origins: editor
            .program
            .as_ref()
            .and_then(|p| p.origins.as_ref())
            .map_or_else(Vec::new, |o| o.faces.clone()),
        hidden: editor.view_hidden.clone(),
        revisions: Revisions {
            course: editor.course_revision,
            document: document_revision,
            selection,
        },
        selection: SelectionRecord {
            faces: picked,
            places,
            hover: editor.picked_face(),
            tool,
        },
        frame: Some(Frame {
            projection: screen.projection,
            screen: [width, height],
            place: editor.camera.place.map(units),
            yaw: editor.camera.yaw as f32,
            pitch: editor.camera.pitch as f32,
            speed: super::state::SPEEDS[editor.speed] as f32,
        }),
        documents,
    }
}

/// Why the mode cannot work on the course the editor has, or `None` when it can: a mode on a stage
/// of its own works on the mod's stages, a mode on a built course on the course built for it.
fn blocked_here(editor: &Editor, available: &Available) -> Option<&'static str> {
    use rc2k_core::programs::editor::ui::{OpenCourse, mode_blocked};
    let open = match (&editor.target, &editor.program) {
        (super::state::Target::Program, Some(program)) => OpenCourse::Built {
            mod_id: &program.mod_id,
            mode: &program.mode,
        },
        (super::state::Target::Stage(_), _) => OpenCourse::ModStage {
            mod_id: &editor.mod_id,
        },
        _ => OpenCourse::GameEdits,
    };
    mode_blocked(&available.mod_id, &available.spec, open)
}

/// Whether the mode works on the course the editor has.
pub(super) fn applies(editor: &Editor, available: &Available) -> bool {
    blocked_here(editor, available).is_none()
}

/// Why the mode `available` cannot be opened now, when it cannot (the shelf greys it out with it).
fn open_blocked(editor: &Editor, available: &Available) -> Option<String> {
    if let Some(why) = blocked_here(editor, available) {
        return Some(format!(
            "{}: {} {why}",
            available.mod_name, available.spec.label
        ));
    }
    let open = editor.modes.open.as_ref()?;
    if open.spec.id == available.spec.id {
        return None;
    }
    if editor.program.is_some() {
        return Some("this course is the open mode's: close the editor to leave it".to_owned());
    }
    editor.modes.document_dirty().then(|| {
        "the open mode's document has entries that are not saved: undo them first".to_owned()
    })
}

/// Why the open mode cannot be closed now, when it cannot.
fn close_blocked(editor: &Editor) -> Option<&'static str> {
    if editor.program.is_some() {
        return Some("this course is the mode's: close the editor to leave it");
    }
    editor.modes.document_dirty().then_some(
        "the mode's document has entries that are not saved: undo them, or close the editor and choose Don't save",
    )
}

/// The modes offered on the course now, by their place in `editor.modes.available`.
pub(super) fn offered(editor: &Editor) -> Vec<usize> {
    editor
        .modes
        .available
        .iter()
        .enumerate()
        .filter(|(_, a)| applies(editor, a))
        .map(|(n, _)| n)
        .collect()
}

/// The modes the mods offer, read again when the mods' programs were put again. A mode that was
/// open and is the same is kept (and asked to open again, the document staying); one that is gone
/// or changed is closed with a word.
fn load(o: &Owners<'static>, editor: &mut Editor) -> bool {
    let generation = crate::programs::session::generation();
    if editor.modes.generation == Some(generation) {
        return false;
    }
    editor.modes.generation = Some(generation);
    editor.modes.available = crate::programs::session::editor_modes(*o)
        .into_iter()
        .map(|(mod_id, spec)| Available {
            mod_name: crate::programs::session::mod_name(&mod_id).unwrap_or_else(|| mod_id.clone()),
            mod_id,
            spec,
        })
        .collect();
    let Some(open) = &editor.modes.open else {
        return false;
    };
    let same = editor
        .modes
        .available
        .iter()
        .any(|a| a.mod_id == open.mod_id && a.spec == open.spec);
    if !same {
        let (name, mode) = (open.mod_name.clone(), open.spec.label.clone());
        leave_mode(editor);
        editor.refuse(format!(
            "the mode {mode} of {name} is gone or changed: it was closed, its entries with it"
        ));
        return false;
    }
    true
}

/// The mode closed, its tool let go.
fn leave_mode(editor: &mut Editor) {
    editor.modes.open = None;
    editor.modes.popup = None;
    editor.modes.timeline.forget(Owner::Document);
    if editor.tool == Tool::Mod {
        editor.tool = Tool::Move;
    }
}

/// The ops of a call carried out: the document's changes applied as one undo step each and the rest
/// (selection, camera, status, popup, hide) done here. A refused set is told in the status bar and
/// nothing of it is done.
pub(super) fn carry_out(editor: &mut Editor, ops: Vec<Op>) {
    carry_out_adding(editor, ops);
}

/// `carry_out`, telling the entries the ops added to the document; none when the ops chose entries
/// of the list themselves (or were refused).
fn carry_out_adding(editor: &mut Editor, ops: Vec<Op>) -> Vec<u32> {
    let faces = editor.image.faces.len() as u32;
    let Some(open) = editor.modes.open.as_mut() else {
        return Vec::new();
    };
    let who = open.mod_name.clone();
    let applied = match open.document.apply_ops(&ops, &faces) {
        Ok(applied) => applied,
        Err(why) => {
            if let Some(job) = editor.laying.as_mut() {
                job.failed = true;
            }
            crate::program_log::log(&format!("editor: {who}: the ops were refused: {}", why.0));
            editor.refuse(format!("{who}: refused, {}", why.0));
            return Vec::new();
        }
    };
    if let Some(job) = editor.laying.as_mut() {
        job.entries.extend(&applied.added);
    }
    let mut added = applied.added.clone();
    editor
        .modes
        .timeline
        .made_many(Owner::Document, applied.steps);
    let mut said = false;
    for effect in applied.effects {
        match effect {
            Op::Select(Selection::Faces(faces)) => {
                editor.mode = Mode::Faces;
                editor.selected = faces.iter().copied().collect();
                editor.hits = faces
                    .first()
                    .map(|&face| {
                        vec![Hit {
                            face,
                            distance: 0.0,
                        }]
                    })
                    .unwrap_or_default();
                editor.picked = 0;
                editor.drop_picks();
            }
            Op::Select(Selection::Places(places)) => {
                // The places the program names are the picks, each through a face that uses a
                // point standing there; none picks nothing.
                editor.mode = Mode::Corner;
                editor.drop_picks();
                let standing = corner_picks::standing_at(
                    &editor.image.points,
                    &places,
                    corner_picks::SAME_PLACE,
                );
                for points in standing {
                    let through = points
                        .into_iter()
                        .find_map(|p| Some((editor.face_of_point(p)?, p)));
                    if let Some((face, point)) = through {
                        editor.pick_corner(face, point);
                    }
                }
            }
            Op::Select(Selection::Entries(ids)) => {
                added.clear();
                if let Some(open) = editor.modes.open.as_mut() {
                    open.chosen = ids;
                }
            }
            Op::FocusCamera(place) => focus(editor, place),
            Op::Status { text, refused } => {
                said = true;
                if refused && let Some(job) = editor.laying.as_mut() {
                    job.failed = true;
                }
                if refused {
                    crate::program_log::log(&format!("editor: {who}: refused: {text}"));
                    // What was shown moved is not moved: the program made no entry of it (nor are
                    // the objects shown where the step was to put them: a later step names them
                    // by where they stand).
                    editor.settling = None;
                    editor.moving.clear();
                    editor.follow_objects.clear();
                    editor.points_stale = true;
                    editor.refuse(format!("{who}: {text}"));
                } else {
                    editor.message = format!("{who}: {text}");
                }
            }
            Op::Popup { items } => {
                editor.modes.popup = Some(Popup {
                    items,
                    fresh: true,
                    chosen: None,
                });
            }
            Op::Hide { faces } => {
                editor.view_hidden.extend(faces);
                // Hidden faces are not there to be picked (as the outliner's eye does).
                editor.selected.retain(|f| !editor.view_hidden.contains(f));
                editor.scene_stale = true;
                editor.course_changed();
            }
            _ => {}
        }
    }
    if said
        && applied.steps > 0
        && let Some(open) = editor.modes.open.as_mut()
    {
        open.said_at = Some(
            open.document
                .phase_revision(rc2k_program::editor::entry::Phase::BeforeBuild),
        );
    }
    if applied.steps > 0 {
        // The picks stay: the rebuild that shows the entries keeps the points' numbers, and the
        // picks are made again from it.
        if !said {
            editor.message = format!("{who}: the document changed (Ctrl+Z takes it back)");
        }
    }
    added
}

/// The camera put to look at a place (course units).
pub(super) fn focus(editor: &mut Editor, place: [i32; 3]) {
    let at = place.map(|c| f64::from(c) / f64::from(UNIT));
    editor.camera.pitch = LOOK_PITCH;
    let ahead = super::run::forward(&editor.camera);
    editor.camera.place = std::array::from_fn(|k| at[k] - ahead[k] * LOOK_DISTANCE);
    editor.map = None;
}

/// Asks the open mode's program for `event` and carries out the ops it answers with.
fn call_for_ops(
    o: &Owners<'static>,
    screen: &Screen,
    editor: &mut Editor,
    event: EditorEvent,
    call: EditorCallIn,
) -> bool {
    let Some(open) = editor.modes.open.as_ref() else {
        return false;
    };
    let (mod_id, handler, mode_id, who) = (
        open.mod_id.clone(),
        open.spec.handler,
        open.spec.id.clone(),
        open.mod_name.clone(),
    );
    let selection = editor.mod_overlays.selection_revision();
    let snap = Arc::new(snapshot(o, editor, screen, selection, Some(&mode_id)));
    let result =
        crate::programs::session::call_editor(*o, &mod_id, handler, event, &call, snap, |bytes| {
            decode_ops(event, bytes).map_err(|why| format!("returned ops that {}", why.0))
        });
    match result {
        EditorCall::Done(ops) => {
            let added = carry_out_adding(editor, ops);
            // What a command or a control of the mode's panel added is chosen in the list of
            // entries: the player goes on to set its fields (the editor's own edits, which a
            // mode translates, leave the list alone).
            if matches!(event, EditorEvent::Command | EditorEvent::PanelEvent)
                && !added.is_empty()
                && let Some(open) = editor.modes.open.as_mut()
            {
                open.chosen = added;
            }
            true
        }
        EditorCall::Refused(why) | EditorCall::Skipped(why) => {
            crate::program_log::log(&format!("editor: {who}: its {} {why}", event.name()));
            editor.refuse(format!("{who}: its {} {why}", event.name()));
            false
        }
        EditorCall::Off => {
            editor.refuse(format!("{who}: its editor handler is off"));
            false
        }
    }
}

/// What a click met, as the tool's pick says.
fn click_in(
    editor: &Editor,
    screen: &Screen,
    at: [f32; 2],
    modifiers: u8,
    pick_mode: PickMode,
) -> ClickIn {
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let mut click = ClickIn {
        face: None,
        place: None,
        screen: [game[0].round() as i32, game[1].round() as i32],
        modifiers,
    };
    if pick_mode == PickMode::None {
        return click;
    }
    let Some(ray) = screen.projection.ray(game) else {
        return click;
    };
    let hits = pick(&editor.image, &ray, |f| {
        !editor.view_hidden.contains(&f) && !editor.session.is_removed(f)
    });
    let Some(hit) = hits.first() else {
        return click;
    };
    let at = along(&ray, hit.distance);
    match pick_mode {
        PickMode::None => {}
        PickMode::GroundPoint => click.place = Some(at),
        PickMode::Face => {
            click.face = Some(hit.face);
            click.place = Some(at);
        }
        PickMode::CornerPlace => {
            click.face = Some(hit.face);
            click.place = editor
                .image
                .faces
                .get(hit.face as usize)
                .map(|f| editor.image.face_points(f))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| editor.image.points.get(p as usize).copied())
                .min_by_key(|q| {
                    (0..3)
                        .map(|k| {
                            let d = i128::from(q[k]) - i128::from(at[k]);
                            d * d
                        })
                        .sum::<i128>()
                });
        }
    }
    click
}

/// The tool that is up is let go (the program is told) and the move tool is back.
fn leave_tool(o: &Owners<'static>, screen: &Screen, editor: &mut Editor) {
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let Some(n) = open.tool.take() else {
        return;
    };
    let id = open.spec.tools[n].id.clone();
    editor.tool = Tool::Move;
    call_for_ops(
        o,
        screen,
        editor,
        EditorEvent::Tool,
        EditorCallIn::Tool(ToolIn {
            tool: id,
            event: ToolEvent::Deactivate,
        }),
    );
}

/// One request of the player done.
fn handle(o: &Owners<'static>, screen: &Screen, editor: &mut Editor, request: Request) {
    match request {
        Request::Open(n) => open_mode(o, screen, editor, n),
        Request::Close => {
            if editor.program.is_some() {
                editor.refuse("this course is the mode's: close the editor to leave it");
                return;
            }
            if editor.modes.document_dirty() {
                editor.refuse("the mode's document has entries that are not saved: undo them, or close the editor and choose Don't save");
                return;
            }
            leave_tool(o, screen, editor);
            leave_mode(editor);
            editor.message = "the mod mode is closed".to_owned();
        }
        Request::Tool(n) => {
            let Some(open) = editor.modes.open.as_ref() else {
                return;
            };
            if open.tool == Some(n) {
                return;
            }
            let hint = open.spec.tools.get(n).map(|t| t.hint.clone());
            leave_tool(o, screen, editor);
            let Some(open) = editor.modes.open.as_mut() else {
                return;
            };
            let Some(tool) = open.spec.tools.get(n) else {
                return;
            };
            let id = tool.id.clone();
            open.tool = Some(n);
            editor.tool = Tool::Mod;
            editor.message = hint.unwrap_or_default();
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::Tool,
                EditorCallIn::Tool(ToolIn {
                    tool: id,
                    event: ToolEvent::Activate,
                }),
            );
        }
        Request::Click { .. } | Request::GameClick { .. } => {
            let Some((id, pick_mode)) = tool_of(editor) else {
                return;
            };
            let (at, modifiers) = match request {
                Request::Click { at, modifiers } => (at, modifiers),
                Request::GameClick { at } => {
                    ([at[0] * screen.scale[0], at[1] * screen.scale[1]], 0)
                }
                _ => return,
            };
            let click = click_in(editor, screen, at, modifiers, pick_mode);
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::Tool,
                EditorCallIn::Tool(ToolIn {
                    tool: id,
                    event: ToolEvent::Click(click),
                }),
            );
        }
        Request::Confirm | Request::Cancel => {
            let Some((id, _)) = tool_of(editor) else {
                return;
            };
            let confirm = request == Request::Confirm;
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::Tool,
                EditorCallIn::Tool(ToolIn {
                    tool: id,
                    event: if confirm {
                        ToolEvent::Confirm
                    } else {
                        ToolEvent::Cancel
                    },
                }),
            );
            if !confirm {
                // Escape leaves the tool; the next one closes the editor.
                leave_tool(o, screen, editor);
            }
        }
        Request::Command { index, modifiers } => {
            let Some(open) = editor.modes.open.as_ref() else {
                return;
            };
            let Some(command) = open.spec.commands.get(index) else {
                return;
            };
            let (id, label, rule) = (
                command.id.clone(),
                command.label.clone(),
                command.enabled_when,
            );
            if !command_enabled(rule, counts(editor)) {
                editor.refuse(format!("{label}: {}", disabled_reason(rule)));
                return;
            }
            let entries = editor
                .modes
                .open
                .as_ref()
                .map(|m| m.chosen.clone())
                .unwrap_or_default();
            if let Some(open) = editor.modes.open.as_mut() {
                open.popup_for = Some(id.clone());
            }
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::Command,
                EditorCallIn::Command(CommandIn {
                    command: id,
                    modifiers,
                    entries,
                }),
            );
        }
        Request::PopupPick(token) => {
            let entries = editor
                .modes
                .open
                .as_ref()
                .map(|m| m.chosen.clone())
                .unwrap_or_default();
            let command = editor
                .modes
                .open
                .as_ref()
                .and_then(|m| m.popup_for.clone())
                .unwrap_or_default();
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::MenuPick,
                EditorCallIn::MenuPick(MenuPickIn {
                    command,
                    token,
                    entries,
                }),
            );
        }
        Request::HostEdit(edit) => {
            // A step made of several edits stops at the first the mode refuses: the rest would be
            // undone with it, and their answers would hide its reason.
            if editor.laying.as_ref().is_some_and(|job| job.failed) {
                return;
            }
            let answered = call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::Translate,
                EditorCallIn::Translate(TranslateIn { edit }),
            );
            if !answered && let Some(job) = editor.laying.as_mut() {
                job.failed = true;
            }
        }
        Request::LaidDone => super::host_edits::done(editor),
        Request::Panel {
            section,
            token,
            value,
        } => {
            let Some(id) = editor
                .modes
                .open
                .as_ref()
                .and_then(|m| m.spec.panels.get(section))
                .map(|p| p.id.clone())
            else {
                return;
            };
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::PanelEvent,
                EditorCallIn::PanelEvent(PanelEventIn {
                    section: id,
                    token,
                    value,
                }),
            );
            if let Some(open) = editor.modes.open.as_mut() {
                for s in &mut open.sections {
                    s.made_for = None;
                }
            }
        }
    }
}

/// The id and the pick of the mod tool that is up.
fn tool_of(editor: &Editor) -> Option<(String, PickMode)> {
    let open = editor.modes.open.as_ref()?;
    let tool = open.spec.tools.get(open.tool?)?;
    Some((tool.id.clone(), tool.pick))
}

/// The mode of this number opened on the stage, its document empty.
fn open_mode(o: &Owners<'static>, screen: &Screen, editor: &mut Editor, n: usize) {
    let Some(available) = editor.modes.available.get(n).cloned() else {
        return;
    };
    if let Some(why) = blocked_here(editor, &available) {
        editor.refuse(format!(
            "{}: {} {why}",
            available.mod_name, available.spec.label
        ));
        return;
    }
    if let Some(open) = &editor.modes.open {
        if open.spec.id == available.spec.id {
            return;
        }
        if editor.program.is_some() {
            editor.refuse("this course is the open mode's: close the editor to leave it");
            return;
        }
        if editor.modes.document_dirty() {
            editor
                .refuse("the open mode's document has entries that are not saved: undo them first");
            return;
        }
        leave_tool(o, screen, editor);
        leave_mode(editor);
    }
    let target = target_key(editor);
    match OpenMode::new(&available, target.clone()) {
        Ok(open) => {
            editor.modes.open = Some(open);
            editor.modes.timeline.forget(Owner::Document);
            editor.message = format!("{}: {} is open", available.mod_name, available.spec.label);
            if editor.program.is_some() {
                match super::document_file::load(editor) {
                    Ok(done) => editor.message = format!("{}: {done}", available.mod_name),
                    Err(why) => editor.refuse(format!(
                        "{}: the document's files are not read, it starts empty and is not saved: {why}",
                        available.mod_name
                    )),
                }
                if let Err(why) = super::document_file::load_lines(editor) {
                    if let Some(open) = editor.modes.open.as_mut() {
                        open.unread.get_or_insert_with(|| why.clone());
                    }
                    editor.refuse(format!(
                        "{}: the lines are not read, there are none and they are not saved: {why}",
                        available.mod_name
                    ));
                }
            }
            super::program::first_phase_is_current(editor);
            let faces = editor.image.faces.len() as u32;
            call_for_ops(
                o,
                screen,
                editor,
                EditorEvent::Open,
                EditorCallIn::Open(OpenIn {
                    mode: available.spec.id.clone(),
                    target,
                    faces,
                }),
            );
        }
        Err(why) => editor.refuse(format!("{}: not opened, {}", available.mod_name, why.0)),
    }
}

/// The sections of the Item panel that are shown and whose page is old are asked for again.
fn refresh_sections(o: &Owners<'static>, screen: &Screen, editor: &mut Editor) {
    if !editor.panels.item {
        return;
    }
    let have = counts(editor);
    let selection = editor.mod_overlays.selection_revision();
    let Some(open) = editor.modes.open.as_ref() else {
        return;
    };
    let due: Vec<usize> = open
        .spec
        .panels
        .iter()
        .enumerate()
        .filter(|(n, p)| {
            section_shown(p.when, have)
                && open.sections[*n].made_for.as_ref()
                    != Some(&(open.document_revision(), selection, open.chosen.clone()))
        })
        .map(|(n, _)| n)
        .collect();
    for n in due {
        let Some(open) = editor.modes.open.as_ref() else {
            return;
        };
        let (mod_id, handler, mode_id) =
            (open.mod_id.clone(), open.spec.handler, open.spec.id.clone());
        let document = open.document_revision();
        let entries = open.chosen.clone();
        let id = open.spec.panels[n].id.clone();
        let snap = Arc::new(snapshot(o, editor, screen, selection, Some(&mode_id)));
        let call = EditorCallIn::Panel(PanelIn {
            section: id,
            document_revision: document,
            selection_revision: selection,
            entries: entries.clone(),
        });
        let result = crate::programs::session::call_editor(
            *o,
            &mod_id,
            handler,
            EditorEvent::Panel,
            &call,
            snap,
            |bytes| decode_page(bytes).map_err(|why| format!("returned a panel that {}", why.0)),
        );
        let Some(open) = editor.modes.open.as_mut() else {
            return;
        };
        let section = &mut open.sections[n];
        section.made_for = Some((document, selection, entries));
        match result {
            EditorCall::Done(page) => {
                section.page = Some(page);
                section.failure = None;
            }
            EditorCall::Refused(why) | EditorCall::Skipped(why) => {
                section.page = None;
                section.failure = Some(why);
            }
            EditorCall::Off => {
                section.page = None;
                section.failure = Some("its editor handler is off".to_owned());
            }
        }
    }
}

/// The frame's work with the mods' modes: the modes are read, what the player asked for is done
/// (the program called for it), and the sections that show are asked for.
pub(super) fn process(o: &Owners<'static>, screen: &Screen, editor: &mut Editor) {
    if load(o, editor) {
        // The programs were put again and the mode is the same: it is opened again, the document kept.
        let call = editor.modes.open.as_ref().map(|open| {
            EditorCallIn::Open(OpenIn {
                mode: open.spec.id.clone(),
                target: open.target.clone(),
                faces: editor.image.faces.len() as u32,
            })
        });
        if let Some(call) = call {
            call_for_ops(o, screen, editor, EditorEvent::Open, call);
        }
        // The new programs list their places anew.
        if let Some(open) = editor.modes.open.as_mut() {
            open.places.forget();
        }
    }
    super::panel::sync_timeline(editor);
    if let Some(program) = editor.program.as_mut()
        && program.open_pending
        && let Some(n) = editor
            .modes
            .available
            .iter()
            .position(|a| a.mod_id == program.mod_id && a.spec.id == program.mode)
    {
        program.open_pending = false;
        editor.modes.requests.push(Request::Open(n));
    }
    // A tool of the editor's own was chosen over the mod's: the mod's is let go.
    if editor.tool != Tool::Mod && editor.modes.open.as_ref().is_some_and(|m| m.tool.is_some()) {
        let tool = editor.tool;
        leave_tool(o, screen, editor);
        editor.tool = tool;
    }
    for request in std::mem::take(&mut editor.modes.requests) {
        handle(o, screen, editor, request);
    }
    refresh_sections(o, screen, editor);
    super::mode_places::refresh(o, screen, editor);
}

/// Whether the shelf has a mod mode to offer.
pub(super) fn shelf_has_modes(editor: &Editor) -> bool {
    !editor.modes.available.is_empty()
}

/// The shelf's part: the modes to open, and for the open one its tools and commands.
pub(super) fn shelf(ui: &Ui, editor: &mut Editor, wide: f32) {
    let open_id = editor.modes.open.as_ref().map(|m| m.spec.id.clone());
    let mut asks = Vec::new();
    for n in 0..editor.modes.available.len() {
        let a = &editor.modes.available[n];
        let label = format!("{}##mode{n}", a.spec.label);
        let is_open = open_id.as_deref() == Some(a.spec.id.as_str());
        let off = open_blocked(editor, a);
        let chosen = super::greyed::unless(ui, off.as_deref(), || {
            ui.selectable_config(label).selected(is_open).build()
        });
        if chosen {
            asks.push(Request::Open(n));
        }
        if off.is_none() && ui.is_item_hovered() {
            super::hint::tip(ui, format!("{} ({})", a.mod_name, a.spec.id));
        }
    }
    if let Some(open) = &editor.modes.open {
        let off = close_blocked(editor);
        if super::greyed::unless(ui, off, || {
            ui.button_with_size("Close the mode", [wide, 0.0])
        }) {
            asks.push(Request::Close);
        }
        if !open.spec.tools.is_empty() {
            ui.text(format!("{} - tools", open.mod_name));
            for (n, tool) in open.spec.tools.iter().enumerate() {
                let key = tool
                    .key
                    .map_or_else(String::new, |k| format!("  ({})", k.name()));
                if ui
                    .selectable_config(format!("{}{key}##tool{n}", tool.label))
                    .selected(open.tool == Some(n))
                    .build()
                {
                    asks.push(Request::Tool(n));
                }
                if !tool.tip.is_empty() && ui.is_item_hovered() {
                    super::hint::tip(ui, &tool.tip);
                }
            }
        }
        if !open.spec.commands.is_empty() {
            ui.text(format!("{} - commands", open.mod_name));
            let have = counts(editor);
            for (index, command) in open.spec.commands.iter().enumerate() {
                let enabled = command_enabled(command.enabled_when, have);
                let key = command
                    .key
                    .map_or_else(String::new, |k| format!(" ({})", k.name()));
                let _off = ui.begin_disabled_with_cond(!enabled);
                if ui.button_with_size(format!("{}{key}##cmd{index}", command.label), [wide, 0.0]) {
                    asks.push(Request::Command {
                        index,
                        modifiers: 0,
                    });
                }
                drop(_off);
                if enabled && !command.tip.is_empty() && ui.is_item_hovered() {
                    super::hint::tip(ui, &command.tip);
                }
                if !enabled {
                    ui.text_disabled(format!("  {}", disabled_reason(command.enabled_when)));
                }
            }
        }
    }
    editor.modes.requests.extend(asks);
}

/// The popup a command asked for, at the mouse: a click on an item is the pick, or Enter on the one
/// Up and Down highlight; Left and Escape close it.
pub(super) fn popup(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::commands::{MenuMove, menu_key};
    let Some(shown) = editor.modes.popup.as_mut() else {
        return;
    };
    if std::mem::take(&mut shown.fresh) {
        ui.open_popup(POPUP);
    }
    let items = shown.items.clone();
    let mut picked = None;
    let mut lit = shown.chosen;
    ui.popup(POPUP, || {
        let moved = super::context_menu::mouse_moved(ui);
        for (n, item) in items.iter().enumerate() {
            if ui
                .selectable_config(&item.label)
                .selected(lit == Some(n))
                .build()
            {
                picked = Some(item.token);
            }
            if moved && ui.is_item_hovered() {
                lit = Some(n);
            }
        }
        if let Some(key) = super::context_menu::key_pressed(ui) {
            match menu_key(lit, items.len(), key) {
                MenuMove::Choose(n) => lit = Some(n),
                MenuMove::Run(n) => {
                    picked = Some(items[n].token);
                    ui.close_current_popup();
                }
                MenuMove::Back | MenuMove::Close => ui.close_current_popup(),
                MenuMove::Stay => {}
            }
        }
    });
    shown.chosen = lit;
    if picked.is_some() || !ui.is_popup_open(POPUP) {
        editor.modes.popup = None;
        super::context_menu::closed(editor);
    }
    if let Some(token) = picked {
        editor.modes.requests.push(Request::PopupPick(token));
    }
}

/// The line the status bar shows for the tool that is up: its hint and how to leave it.
pub(super) fn tool_line(editor: &Editor) -> String {
    let hint = editor
        .modes
        .open
        .as_ref()
        .and_then(|m| m.tool.and_then(|n| m.spec.tools.get(n)))
        .map(|t| t.hint.as_str())
        .unwrap_or_default();
    format!(
        "{hint} | Enter confirms | Esc leaves the tool | drag a box chooses faces | Ctrl+Z undo | F1 help"
    )
}

/// The N panel's part for the tool that is up: whose tool it is (its hint is in the panel's fixed
/// row, `tool_row`).
pub(super) fn tool_options(ui: &Ui, editor: &Editor) {
    let Some(open) = &editor.modes.open else {
        return;
    };
    ui.text_disabled(format!("A tool of {}.", open.mod_name));
}

/// The mode's tool's own row of the Item panel's fixed top: the first sentence of its hint, all of
/// it in the hover.
pub(super) fn tool_row(ui: &Ui, editor: &mut Editor) {
    let Some(open) = &editor.modes.open else {
        ui.text_disabled("No mode is open");
        return;
    };
    let Some(tool) = open.tool.and_then(|n| open.spec.tools.get(n)) else {
        ui.text_disabled(super::layout::fitted(
            ui,
            "No tool of the mode is up: choose one in the shelf's Mod modes",
            ui.content_region_avail()[0],
        ));
        return;
    };
    let first = tool.hint.lines().next().unwrap_or_default();
    let short = first.find(". ").map_or(first, |end| &first[..=end]);
    super::hint::note_line(ui, short, &tool.hint);
}

/// The name the Item panel gives the tool that is up.
pub(super) fn tool_name(editor: &Editor) -> String {
    editor
        .modes
        .open
        .as_ref()
        .and_then(|m| m.tool.and_then(|n| m.spec.tools.get(n)))
        .map_or_else(|| "Tool: mod".to_owned(), |t| format!("Tool: {}", t.label))
}

/// The panel's note about the mode and its document, for the stage's summary.
pub(super) fn summary_line(editor: &Editor) -> Option<String> {
    let open = editor.modes.open.as_ref()?;
    Some(format!(
        "{}: {} - {} entr{} in the document{}",
        open.mod_name,
        open.spec.label,
        open.document.len(),
        if open.document.len() == 1 { "y" } else { "ies" },
        if open.document.is_any_dirty() {
            ", not saved"
        } else {
            ""
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::mode::{Available, OpenMode};
    use rc2k_program::editor::mode::{
        CommandSpec, DocumentSpec, HostEdits, ModeSpec, SelectionRule, ToolSpec,
    };

    fn open() -> OpenMode {
        let spec = ModeSpec {
            id: "m:place".into(),
            label: "Place".into(),
            help: String::new(),
            course: rc2k_program::editor::mode::ModeCourse::OwnStage,
            handler: 1,
            documents: vec![DocumentSpec {
                name: "doc".into(),
                template: "doc/{target}.toml".into(),
                max_bytes: 1000,
            }],
            kinds: vec![],
            tools: vec![ToolSpec {
                id: "put".into(),
                label: "Put".into(),
                key: Some(Key::plain(b'J')),
                pick: PickMode::Face,
                hint: String::new(),
                tip: String::new(),
            }],
            commands: vec![
                CommandSpec {
                    id: "plain".into(),
                    label: "Plain".into(),
                    key: Some(Key::plain(b'P')),
                    enabled_when: SelectionRule::Anything,
                    tip: String::new(),
                },
                CommandSpec {
                    id: "ctrl".into(),
                    label: "Control".into(),
                    key: Some(Key::with(KeyCode::Char(b'K'), CTRL)),
                    enabled_when: SelectionRule::Anything,
                    tip: String::new(),
                },
                CommandSpec {
                    id: "f".into(),
                    label: "F".into(),
                    key: Some(Key::with(KeyCode::Function(4), SHIFT)),
                    enabled_when: SelectionRule::Anything,
                    tip: String::new(),
                },
            ],
            panels: vec![],
            overlays: vec![],
            host_edits: HostEdits(0),
            places: None,
        };
        OpenMode::new(
            &Available {
                mod_id: "m".into(),
                mod_name: "M".into(),
                spec,
            },
            "stage-1".into(),
        )
        .unwrap()
    }

    /// Every key the editor reads for itself, with no modifier but Shift, is one a mod's tool
    /// or command may not take (P apart, which the editor gives to a mode that has it; L, F and K are the editor's too).
    #[test]
    fn the_editors_own_plain_keys_are_kept_from_mods() {
        use super::super::run::key;
        use rc2k_program::editor::keys::{Key, reserved_by};
        let own = [
            key::W,
            key::A,
            key::S,
            key::D,
            key::Q,
            key::E,
            key::C,
            key::M,
            key::R,
            key::T,
            key::N,
            key::G,
            key::H,
            key::X,
            key::Y,
            key::Z,
            key::V,
            key::B,
            key::O,
            key::I,
            key::L,
            key::F,
            key::K,
            key::ONE,
            key::TWO,
            key::THREE,
            key::FOUR,
            key::FIVE,
        ];
        for c in (b'A'..=b'Z').chain(b'0'..=b'9') {
            let code = scan_code(KeyCode::Char(c)).unwrap();
            assert_eq!(
                reserved_by(&Key::plain(c)).is_some(),
                own.contains(&code),
                "{}",
                char::from(c)
            );
        }
    }

    #[test]
    fn keys_have_the_scan_codes_of_the_games_table() {
        // The editor's own constants are the table's.
        assert_eq!(
            scan_code(KeyCode::Char(b'J')),
            Some(super::super::run::key::J)
        );
        assert_eq!(
            scan_code(KeyCode::Char(b'O')),
            Some(super::super::run::key::O)
        );
        assert_eq!(
            scan_code(KeyCode::Char(b'Q')),
            Some(super::super::run::key::Q)
        );
        assert_eq!(
            scan_code(KeyCode::Char(b'Z')),
            Some(super::super::run::key::Z)
        );
        assert_eq!(
            scan_code(KeyCode::Char(b'1')),
            Some(super::super::run::key::ONE)
        );
        assert_eq!(scan_code(KeyCode::Char(b'0')), Some(0x0B));
        assert_eq!(
            scan_code(KeyCode::Function(1)),
            Some(super::super::run::key::F1)
        );
        assert_eq!(scan_code(KeyCode::Function(4)), Some(0x3E));
        assert_eq!(scan_code(KeyCode::Function(13)), None);
        // No two keys share a code.
        let mut seen = std::collections::BTreeSet::new();
        for c in (b'A'..=b'Z').chain(b'0'..=b'9') {
            assert!(
                seen.insert(scan_code(KeyCode::Char(c)).unwrap()),
                "{}",
                char::from(c)
            );
        }
        for n in 1..=12 {
            assert!(
                seen.insert(scan_code(KeyCode::Function(n)).unwrap()),
                "F{n}"
            );
        }
    }

    #[test]
    fn a_pressed_key_asks_for_its_tool_or_command_with_exactly_its_modifiers() {
        let open = open();
        let j = scan_code(KeyCode::Char(b'J')).unwrap();
        let k = scan_code(KeyCode::Char(b'K')).unwrap();
        let p = scan_code(KeyCode::Char(b'P')).unwrap();
        let f4 = scan_code(KeyCode::Function(4)).unwrap();
        let only = |code: usize| move |c: usize| c == code;
        assert_eq!(keys_to_requests(&open, 0, only(j)), [Request::Tool(0)]);
        assert_eq!(
            keys_to_requests(&open, CTRL, only(k)),
            [Request::Command {
                index: 1,
                modifiers: CTRL
            }]
        );
        assert_eq!(
            keys_to_requests(&open, 0, only(p)),
            [Request::Command {
                index: 0,
                modifiers: 0
            }]
        );
        // The wrong modifiers, or no key, ask for nothing.
        assert!(keys_to_requests(&open, SHIFT, only(j)).is_empty());
        assert!(keys_to_requests(&open, CTRL | SHIFT, only(k)).is_empty());
        assert!(keys_to_requests(&open, 0, only(f4)).is_empty());
        assert_eq!(keys_to_requests(&open, SHIFT, only(f4)).len(), 1);
        assert!(keys_to_requests(&open, 0, |_| false).is_empty());
        assert_eq!(modifier_bits(true, false, true), SHIFT | ALT);
        assert_eq!(modifier_bits(false, false, false), 0);
    }
}
