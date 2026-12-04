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
use super::state::{Editor, Mode, Tool};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use crate::programs::interface::EditorCall;
use rc2k_core::programs::editor::ops::decode_ops;
use rc2k_core::programs::editor::queries::{EditorSnapshot, Frame, Revisions, entries_of};
use rc2k_core::programs::editor::ui::{
    Counts, command_enabled, disabled_reason, section_header, section_shown,
};
use rc2k_core::programs::interface::page::decode_page;
use rc2k_core::stage_edit::document::view::{
    fields_of, first_place, title, value_text, with_value,
};
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::pick::{Hit, pick};
use rc2k_core::stage_edit::selection::{COINCIDENT, coincident};
use rc2k_core::stage_edit::timeline::Owner;
use rc2k_program::editor::calls::{
    ClickIn, CommandIn, EditorCallIn, MenuPickIn, OpenIn, PanelEventIn, PanelIn, ToolEvent, ToolIn,
};
use rc2k_program::editor::entry::{FieldType, Value};
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::keys::{ALT, CTRL, Key, KeyCode, SHIFT};
use rc2k_program::editor::mode::PickMode;
use rc2k_program::editor::ops::{Op, Selection};
use rc2k_program::editor::query::SelectionRecord;
use rc2k_program::page::{PageValue, Widget};
use std::sync::Arc;

/// The colour of a line about what the mod did, and of what it could not.
const NOTE: [f32; 4] = [0.75, 0.95, 0.8, 1.0];
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];
/// How far from a place the camera is put to look at it, in units, and how far down it looks.
const LOOK_DISTANCE: f64 = 14.0;
const LOOK_PITCH: f64 = -0.55;
/// The name of the popup a command asks for.
const POPUP: &str = "mod menu";
/// The share of a section's width its labels take.
const LABEL_SHARE: f32 = 0.42;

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

/// What is selected, as the commands and sections are shown by.
pub fn counts(editor: &Editor) -> Counts {
    let faces = match editor.mode {
        Mode::Faces => editor.selected.len(),
        Mode::Corner => usize::from(editor.picked_face().is_some()),
    };
    let mut places: Vec<[i32; 3]> = editor
        .corners
        .iter()
        .filter_map(|&p| editor.shown(p))
        .collect();
    places.sort_unstable();
    places.dedup();
    Counts {
        faces,
        places: places.len(),
        entries: editor.modes.open.as_ref().map_or(0, |m| m.chosen.len()),
    }
}

impl Editor {
    /// Whether anything the editor would save is unsaved: the stage's edits or the document's.
    pub fn unsaved(&self) -> bool {
        self.session.changed() || self.modes.document_dirty()
    }

    /// Whether undo has a step to take back.
    pub fn can_undo(&self) -> bool {
        self.session.can_undo() || self.modes.undo_owner() == Some(Owner::Document)
    }

    /// Whether redo has a step to do again.
    pub fn can_redo(&self) -> bool {
        self.session.can_redo() || self.modes.redo_owner() == Some(Owner::Document)
    }
}

/// Undo when the open mode's document has the newest step: it takes the step back. `false`: the
/// stage's edits are next (or no mode is open), and the caller undoes those.
pub(super) fn undo_document(editor: &mut Editor) -> bool {
    editor.modes.track(editor.session.steps());
    match editor.modes.undo_owner() {
        Some(Owner::Document) => {
            editor.modes.timeline.undo();
            let said = match editor.modes.open.as_mut().and_then(|m| m.document.undo()) {
                Some(step) => format!("undone: {}", step.label),
                None => "nothing to undo".to_owned(),
            };
            editor.message = said;
            true
        }
        Some(Owner::Stage) => {
            editor.modes.timeline.undo();
            false
        }
        None => false,
    }
}

/// Redo, as `undo_document`.
pub(super) fn redo_document(editor: &mut Editor) -> bool {
    editor.modes.track(editor.session.steps());
    match editor.modes.redo_owner() {
        Some(Owner::Document) => {
            editor.modes.timeline.redo();
            let said = match editor.modes.open.as_mut().and_then(|m| m.document.redo()) {
                Some(step) => format!("done again: {}", step.label),
                None => "nothing to redo".to_owned(),
            };
            editor.message = said;
            true
        }
        Some(Owner::Stage) => {
            editor.modes.timeline.redo();
            false
        }
        None => false,
    }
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
    let picked: Vec<u32> = match editor.mode {
        Mode::Faces => editor.selected.iter().copied().collect(),
        Mode::Corner => editor.picked_face().into_iter().collect(),
    };
    let places = match editor.mode {
        Mode::Faces => Vec::new(),
        Mode::Corner => editor
            .corners
            .iter()
            .filter_map(|&p| editor.shown(p))
            .collect(),
    };
    let documents = match (&editor.modes.open, for_mode) {
        (Some(open), Some(mode)) if open.spec.id == mode => entries_of(&open.document),
        _ => Vec::new(),
    };
    let document_revision = match (&editor.modes.open, for_mode) {
        (Some(open), Some(mode)) if open.spec.id == mode => open.document_revision(),
        _ => 0,
    };
    let tool = match editor.tool {
        Tool::Move => "move".to_owned(),
        Tool::Face => "face".to_owned(),
        Tool::Wall => "wall".to_owned(),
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
        sources: vec!["the stage being edited".to_owned()],
        origins: Vec::new(),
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
    editor.modes.timeline.clear();
    if editor.tool == Tool::Mod {
        editor.tool = Tool::Move;
    }
}

/// The ops of a call carried out: the document's changes applied as one undo step each and the rest
/// (selection, camera, status, popup, hide) done here. A refused set is told in the status bar and
/// nothing of it is done.
fn carry_out(editor: &mut Editor, ops: Vec<Op>) {
    let faces = editor.image.faces.len() as u32;
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let who = open.mod_name.clone();
    let applied = match open.document.apply_ops(&ops, &faces) {
        Ok(applied) => applied,
        Err(why) => {
            editor.refuse(format!("{who}: refused, {}", why.0));
            return;
        }
    };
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
                editor.corners.clear();
            }
            Op::Select(Selection::Places(places)) => {
                editor.mode = Mode::Corner;
                let mut corners = Vec::new();
                for place in places {
                    corners.extend(coincident(&editor.image.points, place, COINCIDENT));
                }
                corners.sort_unstable();
                corners.dedup();
                editor.corners = corners;
            }
            Op::Select(Selection::Entries(ids)) => {
                if let Some(open) = editor.modes.open.as_mut() {
                    open.chosen = ids;
                }
            }
            Op::FocusCamera(place) => focus(editor, place),
            Op::Status { text, refused } => {
                said = true;
                if refused {
                    editor.refuse(format!("{who}: {text}"));
                } else {
                    editor.message = format!("{who}: {text}");
                }
            }
            Op::Popup { items } => {
                editor.modes.popup = Some(Popup { items, fresh: true });
            }
            Op::Hide { faces } => {
                editor.view_hidden.extend(faces);
                editor.scene_stale = true;
                editor.course_changed();
            }
            _ => {}
        }
    }
    if !said && applied.steps > 0 {
        editor.message = format!("{who}: the document changed (Ctrl+Z takes it back)");
    }
}

/// The camera put to look at a place (course units).
fn focus(editor: &mut Editor, place: [i32; 3]) {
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
            carry_out(editor, ops);
            true
        }
        EditorCall::Refused(why) => {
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
        PickMode::Face | PickMode::Edge => {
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
    if let Some(open) = &editor.modes.open {
        if open.spec.id == available.spec.id {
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
            editor.modes.timeline.clear();
            let steps = editor.session.steps();
            editor.modes.timeline.made_many(Owner::Stage, steps);
            editor.modes.stage_steps = steps;
            editor.message = format!("{}: {} is open", available.mod_name, available.spec.label);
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
            EditorCall::Refused(why) => {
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
    }
    editor.modes.track(editor.session.steps());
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
}

/// The shelf's part: the modes to open, and for the open one its tools and commands.
pub(super) fn shelf(ui: &Ui, editor: &mut Editor, wide: f32) {
    if editor.modes.available.is_empty() {
        return;
    }
    ui.separator();
    ui.text("Mod modes");
    let open_id = editor.modes.open.as_ref().map(|m| m.spec.id.clone());
    let mut asks = Vec::new();
    for (n, a) in editor.modes.available.iter().enumerate() {
        let label = format!("{}##mode{n}", a.spec.label);
        if ui
            .selectable_config(label)
            .selected(open_id.as_deref() == Some(a.spec.id.as_str()))
            .build()
        {
            asks.push(Request::Open(n));
        }
        if ui.is_item_hovered() {
            ui.tooltip_text(format!("{} ({})", a.mod_name, a.spec.id));
        }
    }
    if let Some(open) = &editor.modes.open {
        if ui.button_with_size("Close the mode", [wide, 0.0]) {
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
                if !enabled {
                    ui.text_disabled(format!("  {}", disabled_reason(command.enabled_when)));
                }
            }
        }
    }
    editor.modes.requests.extend(asks);
}

/// The popup a command asked for, at the mouse: a click on an item is the pick.
pub(super) fn popup(ui: &Ui, editor: &mut Editor) {
    let Some(shown) = editor.modes.popup.as_mut() else {
        return;
    };
    if std::mem::take(&mut shown.fresh) {
        ui.open_popup(POPUP);
    }
    let items = shown.items.clone();
    let mut picked = None;
    ui.popup(POPUP, || {
        for item in &items {
            if ui.selectable(&item.label) {
                picked = Some(item.token);
            }
        }
    });
    if picked.is_some() || !ui.is_popup_open(POPUP) {
        editor.modes.popup = None;
    }
    if let Some(token) = picked {
        editor.modes.requests.push(Request::PopupPick(token));
    }
}

/// The Item panel's sections of the open mode: the program's, and the document's entries.
pub(super) fn sections(ui: &Ui, editor: &mut Editor) {
    let Some(open) = editor.modes.open.as_ref() else {
        return;
    };
    ui.separator();
    let have = counts(editor);
    let mut order: Vec<usize> = (0..open.spec.panels.len()).collect();
    order.sort_by_key(|&n| open.spec.panels[n].order);
    let mut asks = Vec::new();
    for n in order {
        let Some(open) = editor.modes.open.as_ref() else {
            return;
        };
        let spec = &open.spec.panels[n];
        if !section_shown(spec.when, have) {
            continue;
        }
        let header = format!("{}##panel{n}", section_header(&open.mod_name, &spec.title));
        if !ui.collapsing_header(header, TreeNodeFlags::DEFAULT_OPEN) {
            continue;
        }
        let section = &open.sections[n];
        if let Some(why) = &section.failure {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_colored(WARNING, format!("not shown: {why}"));
        }
        if let Some(page) = &section.page {
            for (w, widget) in page.widgets.iter().enumerate() {
                let _id = ui.push_id(w as i32);
                if let Some((token, value)) = widget_ui(ui, widget) {
                    asks.push(Request::Panel {
                        section: n,
                        token,
                        value,
                    });
                }
            }
        }
    }
    editor.modes.requests.extend(asks);
    entries_section(ui, editor);
}

/// A widget of a program's page drawn; the change the player made, if one: the token and value.
fn widget_ui(ui: &Ui, widget: &Widget) -> Option<(u32, PageValue)> {
    let wide = ui.content_region_avail()[0];
    match widget {
        Widget::Text(text) => {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text(text);
            None
        }
        Widget::Fact { label, value } => {
            ui.text_disabled(label);
            ui.same_line_with_pos(wide * LABEL_SHARE);
            ui.text(value);
            None
        }
        Widget::List(items) => {
            let mut change = None;
            for (n, item) in items.iter().enumerate() {
                let _id = ui.push_id(n as i32);
                let _off = ui.begin_disabled_with_cond(!item.enabled);
                if ui.selectable(&item.label) {
                    change = Some((item.token, PageValue::Index(n as u32)));
                }
                if !item.value.is_empty() {
                    ui.same_line_with_pos(wide * LABEL_SHARE + 24.0);
                    ui.text_disabled(&item.value);
                }
            }
            change
        }
        Widget::Choice {
            token,
            options,
            selected,
        } => {
            let mut at = *selected as usize;
            ui.set_next_item_width(wide * 0.6);
            (ui.combo_simple_string("##choice", &mut at, options) && at != *selected as usize)
                .then_some((*token, PageValue::Index(at as u32)))
        }
        Widget::Toggle { token, label, on } => {
            let mut now = *on;
            ui.checkbox(label, &mut now)
                .then_some((*token, PageValue::Bool(now)))
        }
        Widget::Number {
            token,
            label,
            min,
            max,
            step: _,
            value,
            decimals,
        } => {
            let scale = 10f64.powi(i32::from(*decimals));
            let mut typed = f64::from(*value) / scale;
            ui.set_next_item_width(wide * 0.5);
            let format = format!("%.{decimals}f");
            if let Ok(field) = ui
                .input_double_config(format!("{label}##number"))
                .try_display_format(format)
            {
                field.build(&mut typed);
            }
            if ui.is_item_deactivated_after_edit() {
                let v = (typed * scale)
                    .round()
                    .clamp(f64::from(*min), f64::from(*max)) as i32;
                if v != *value {
                    return Some((*token, PageValue::Int(v)));
                }
            }
            None
        }
        Widget::Button { token, label } => ui.button(label).then_some((*token, PageValue::None)),
    }
}

/// What the Entries section's widgets asked for.
enum Act {
    Choose(u32, bool),
    Delete(u32),
    GoTo([i32; 3]),
    Set {
        id: u32,
        tag: u16,
        value: Option<Value>,
    },
}

/// The document's entries, listed by the editor from the kinds' fields (no call of the program):
/// choose, edit the numbers in place, delete, go to.
fn entries_section(ui: &Ui, editor: &mut Editor) {
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let header = format!(
        "{}##entries",
        section_header(
            &open.mod_name,
            &format!("Entries ({})", open.document.len())
        )
    );
    if !ui.collapsing_header(header, TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }
    let mut acts = Vec::new();
    if open.document.is_empty() {
        ui.text_disabled("The document has no entries yet.");
    }
    let rows: Vec<(u32, u16, String)> = open
        .document
        .entries()
        .iter()
        .map(|e| {
            let name = open
                .spec
                .kinds
                .iter()
                .find(|k| k.id == e.kind)
                .map_or_else(|| format!("kind {}", e.kind), |k| title(k, &e.payload));
            (e.id, e.kind, name)
        })
        .collect();
    for (id, _, name) in &rows {
        let chosen = open.chosen.contains(id);
        if ui
            .selectable_config(format!("{name}##entry{id}"))
            .selected(chosen)
            .build()
        {
            acts.push(Act::Choose(*id, ui.io().key_ctrl()));
        }
    }
    if let Some(id) = open.chosen.first().copied()
        && let Some(entry) = open.document.entry(id).cloned()
        && let Some(kind) = open.spec.kinds.iter().find(|k| k.id == entry.kind).cloned()
    {
        ui.separator();
        match fields_of(&kind, &entry.payload) {
            Ok(fields) => {
                for f in fields {
                    field_ui(ui, open, id, &f.field, f.value, &mut acts);
                }
            }
            Err(why) => ui.text_colored(WARNING, why.0),
        }
        if let Some(place) = first_place(&kind, &entry.payload)
            && ui.button("Go to")
        {
            acts.push(Act::GoTo(place));
        }
        if first_place(&kind, &entry.payload).is_some() {
            ui.same_line();
        }
        if ui.button("Delete the entry") {
            acts.push(Act::Delete(id));
        }
    }
    for act in acts {
        entry_act(editor, act);
    }
}

/// One field of the chosen entry: a control by its type; a change becomes an `Act::Set`.
fn field_ui(
    ui: &Ui,
    open: &mut OpenMode,
    id: u32,
    field: &rc2k_program::editor::entry::Field,
    value: Option<Value>,
    acts: &mut Vec<Act>,
) {
    let wide = ui.content_region_avail()[0];
    let label = format!("{}##f{id}_{}", field.label, field.tag);
    let Some(value) = value else {
        ui.text_disabled(format!("{}: not set", field.label));
        ui.same_line();
        let fresh = match &field.ty {
            FieldType::Metres { min, .. } => Some(Value::Milli(*min.max(&0))),
            FieldType::Int { min, .. } => Some(Value::Int(*min.max(&0))),
            FieldType::Bool => Some(Value::Bool(false)),
            FieldType::Text { .. } => Some(Value::Text(String::new())),
            FieldType::Enum { .. } => Some(Value::Choice(0)),
            _ => None,
        };
        if let Some(fresh) = fresh
            && ui.button(format!("Set##s{id}_{}", field.tag))
        {
            acts.push(Act::Set {
                id,
                tag: field.tag,
                value: Some(fresh),
            });
        }
        return;
    };
    ui.set_next_item_width(wide * 0.5);
    match (&field.ty, &value) {
        (FieldType::Metres { min, max, decimals }, Value::Milli(v)) => {
            let mut typed = f64::from(*v) / 1000.0;
            let format = format!("%.{decimals}f");
            if let Ok(f) = ui.input_double_config(label).try_display_format(format) {
                f.build(&mut typed);
            }
            if ui.is_item_deactivated_after_edit() {
                let new = (typed * 1000.0)
                    .round()
                    .clamp(f64::from(*min), f64::from(*max)) as i32;
                if new != *v {
                    acts.push(Act::Set {
                        id,
                        tag: field.tag,
                        value: Some(Value::Milli(new)),
                    });
                }
            }
        }
        (FieldType::Int { min, max }, Value::Int(v)) => {
            let mut typed = *v;
            ui.input_int(label, &mut typed);
            if ui.is_item_deactivated_after_edit() {
                let new = typed.clamp(*min, *max);
                if new != *v {
                    acts.push(Act::Set {
                        id,
                        tag: field.tag,
                        value: Some(Value::Int(new)),
                    });
                }
            }
        }
        (FieldType::Bool, Value::Bool(b)) => {
            let mut now = *b;
            if ui.checkbox(label, &mut now) {
                acts.push(Act::Set {
                    id,
                    tag: field.tag,
                    value: Some(Value::Bool(now)),
                });
            }
        }
        (FieldType::Text { max_chars }, Value::Text(t)) => {
            let begin = !matches!(&open.typing, Some((i, tag, _)) if *i == id && *tag == field.tag);
            if begin {
                open.typing = Some((id, field.tag, t.clone()));
            }
            if let Some((_, _, buffer)) = open.typing.as_mut() {
                ui.input_text(label, buffer).build();
                if ui.is_item_deactivated_after_edit() {
                    let new: String = buffer.chars().take(usize::from(*max_chars)).collect();
                    if new != *t {
                        acts.push(Act::Set {
                            id,
                            tag: field.tag,
                            value: Some(Value::Text(new)),
                        });
                    }
                    open.typing = None;
                }
            }
        }
        (FieldType::Enum { options }, Value::Choice(n)) => {
            let mut at = usize::from(*n);
            if ui.combo_simple_string(label, &mut at, options) && at != usize::from(*n) {
                acts.push(Act::Set {
                    id,
                    tag: field.tag,
                    value: Some(Value::Choice(at as u8)),
                });
            }
        }
        (ty, value) => {
            ui.text_disabled(&field.label);
            ui.same_line_with_pos(wide * LABEL_SHARE);
            ui.text(value_text(ty, value));
        }
    }
}

/// One of the Entries section's acts done: a change is an op applied to the document (one undo
/// step), so the program is not asked.
fn entry_act(editor: &mut Editor, act: Act) {
    match act {
        Act::Choose(id, add) => {
            if let Some(open) = editor.modes.open.as_mut() {
                if add {
                    if let Some(at) = open.chosen.iter().position(|c| *c == id) {
                        open.chosen.remove(at);
                    } else {
                        open.chosen.push(id);
                    }
                } else {
                    open.chosen = vec![id];
                }
                open.typing = None;
            }
        }
        Act::GoTo(place) => focus(editor, place),
        Act::Delete(id) => {
            carry_out_host(editor, vec![Op::Remove { id }]);
            if let Some(open) = editor.modes.open.as_mut() {
                open.chosen.retain(|c| *c != id);
            }
        }
        Act::Set { id, tag, value } => {
            let Some(open) = editor.modes.open.as_ref() else {
                return;
            };
            let Some(entry) = open.document.entry(id) else {
                return;
            };
            let Some(kind) = open.spec.kinds.iter().find(|k| k.id == entry.kind) else {
                return;
            };
            match with_value(kind, &entry.payload, tag, value) {
                Ok(payload) => carry_out_host(editor, vec![Op::Replace { id, payload }]),
                Err(why) => editor.refuse(why.0),
            }
        }
    }
}

/// Ops of the editor's own (the Entries section's edits), applied like a program's.
fn carry_out_host(editor: &mut Editor, ops: Vec<Op>) {
    let before = editor.message.clone();
    carry_out(editor, ops);
    if editor.message == before {
        editor.message = "the entry changed (Ctrl+Z takes it back)".to_owned();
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

/// The N panel's part for the tool that is up: its name and hint.
pub(super) fn tool_options(ui: &Ui, editor: &Editor) {
    let Some(open) = &editor.modes.open else {
        return;
    };
    let Some(tool) = open.tool.and_then(|n| open.spec.tools.get(n)) else {
        return;
    };
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_colored(NOTE, &tool.hint);
    ui.text_disabled(format!("A tool of {}.", open.mod_name));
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
