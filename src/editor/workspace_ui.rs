//! Workspaces: named window layouts the editor puts on with one key (F5 to F8) or one button of the
//! shelf's "Workspaces" group. Three come with the editor; the player saves the current layout under
//! a name of their own into `var/rc2k_editor_workspaces.toml`. The rules and the file's format are
//! `rc2k_core::stage_edit::workspaces`; this puts a workspace on the editor and reads the editor
//! into one.

use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{StyleColor, Ui};
use rc2k_core::stage_edit::ortho::Side;
use rc2k_core::stage_edit::workspaces::{KEYS, WorkTool, WorkView, Workspace, Workspaces};
use rc2k_program::editor::mode::HostEdits;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// The file the saved workspaces are kept in, in the game's own path form.
const FILE: &[u8] = b"var\\rc2k_editor_workspaces.toml";
const FILE_NAME: &str = "var/rc2k_editor_workspaces.toml";
/// The scan code of F1; the function keys follow it one by one.
const F1_CODE: usize = 0x3B;
/// The colour of a lit button (the workspace that is on).
const LIT: [f32; 4] = [0.25, 0.45, 0.75, 1.0];

/// What the group keeps between frames.
struct Store {
    sets: Workspaces,
    /// Why the file was not read: the saved ones are none, and the file is not written over.
    refused: Option<String>,
    /// The name typed for the layout to save, and the key chosen for it (0: none, else F4 + n).
    name: String,
    key_at: usize,
    /// What the last save, take-away or file problem said.
    note: String,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn path() -> PathBuf {
    crate::files::host_path(FILE)
}

fn read() -> Store {
    let (sets, refused) = match crate::files::capped_read::read_text_capped(
        &path(),
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => match Workspaces::parse(&text) {
            Ok(sets) => (sets, None),
            Err(why) => (
                Workspaces::default(),
                Some(format!("{FILE_NAME}: {}", why.0)),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Workspaces::default(), None),
        Err(e) => (
            Workspaces::default(),
            Some(format!("{FILE_NAME} cannot be read: {e}")),
        ),
    };
    if let Some(why) = &refused {
        crate::program_log::log(&format!("editor: {why}"));
    }
    Store {
        sets,
        refused,
        name: String::new(),
        key_at: 0,
        note: String::new(),
    }
}

fn store() -> MutexGuard<'static, Option<Store>> {
    let mut guard = STORE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.get_or_insert_with(read);
    guard
}

impl Store {
    /// The workspaces written, unless the file was refused when it was read.
    fn write(&mut self) {
        if self.refused.is_some() {
            self.note =
                "not saved: the workspaces file is not one this program reads (fix or delete it)"
                    .to_owned();
            return;
        }
        let written = self.sets.to_text().map_err(|e| e.0).and_then(|text| {
            crate::files::write_file::write_whole_atomic(&path(), text.as_bytes())
                .map_err(|e| e.to_string())
        });
        if let Err(why) = written {
            crate::program_log::log(&format!("editor: {FILE_NAME}: {why}"));
            self.note = format!("the workspaces were not written: {why}");
        }
    }
}

fn tool_of(tool: WorkTool) -> Tool {
    match tool {
        WorkTool::Move => Tool::Move,
        WorkTool::Face => Tool::Face,
        WorkTool::Object => Tool::Object,
        WorkTool::Lines => Tool::Line,
        WorkTool::Sculpt => Tool::Sculpt,
    }
}

/// The tool a workspace names for the tool up (a mod's own tool is not one a workspace holds).
fn work_tool(tool: Tool) -> Option<WorkTool> {
    match tool {
        Tool::Move => Some(WorkTool::Move),
        Tool::Face => Some(WorkTool::Face),
        Tool::Object => Some(WorkTool::Object),
        Tool::Line => Some(WorkTool::Lines),
        Tool::Sculpt => Some(WorkTool::Sculpt),
        Tool::Mod => None,
    }
}

fn side_of(view: WorkView) -> Option<Side> {
    match view {
        WorkView::Perspective => None,
        WorkView::Front => Some(Side::Front),
        WorkView::Back => Some(Side::Back),
        WorkView::Right => Some(Side::Right),
        WorkView::Left => Some(Side::Left),
        WorkView::Top => Some(Side::Top),
        WorkView::Bottom => Some(Side::Bottom),
    }
}

fn work_view(side: Option<Side>, ortho: bool) -> WorkView {
    match (side, ortho) {
        (Some(Side::Front), true) => WorkView::Front,
        (Some(Side::Back), true) => WorkView::Back,
        (Some(Side::Right), true) => WorkView::Right,
        (Some(Side::Left), true) => WorkView::Left,
        (Some(Side::Top), true) => WorkView::Top,
        (Some(Side::Bottom), true) => WorkView::Bottom,
        _ => WorkView::Perspective,
    }
}

/// The view the camera is in now.
fn current_view(editor: &Editor) -> WorkView {
    let ortho = editor.views.is_ortho();
    work_view(editor.views.side(&editor.camera), ortho)
}

/// The reference picture of the view the camera is in, when the stage has one for it.
fn reference_shown(editor: &Editor) -> Option<bool> {
    let side = editor.views.side(&editor.camera)?;
    editor
        .refs
        .list
        .get(side)
        .filter(|r| !r.path.is_empty())
        .map(|r| r.visible)
}

/// Why the editor cannot have `tool` up now, when it cannot (the shelf greys the same button).
fn tool_refused(editor: &Editor, tool: Tool) -> Option<&'static str> {
    (tool == Tool::Sculpt
        && editor.program.is_some()
        && !editor.mode_takes(HostEdits::MOVE_CORNERS))
    .then_some("the Sculpt tool is not for a course a mod's program builds")
}

/// The editor's layout as a workspace named `name`, on `key`.
fn capture(editor: &Editor, name: &str, key: Option<u8>) -> Workspace {
    Workspace {
        name: name.to_owned(),
        key,
        tool: work_tool(editor.tool),
        view: Some(current_view(editor)),
        wireframe: Some(editor.wireframe),
        gaps: Some(editor.show_gaps),
        overlaps: Some(editor.show_overlaps),
        item: Some(editor.panels.item),
        shelf: Some(editor.panels.shelf),
        browser: Some(editor.panels.browser),
        reference: reference_shown(editor),
    }
}

/// Whether the editor is laid out as `workspace` says (what it leaves alone does not count).
fn is_on(editor: &Editor, w: &Workspace) -> bool {
    let same = |wanted: Option<bool>, now: bool| wanted.is_none_or(|v| v == now);
    w.tool.is_none_or(|t| work_tool(editor.tool) == Some(t))
        && w.view.is_none_or(|v| v == current_view(editor))
        && same(w.wireframe, editor.wireframe)
        && same(w.gaps, editor.show_gaps)
        && same(w.overlaps, editor.show_overlaps)
        && same(w.item, editor.panels.item)
        && same(w.shelf, editor.panels.shelf)
        && same(w.browser, editor.panels.browser)
        && w.reference
            .is_none_or(|v| reference_shown(editor).is_none_or(|now| now == v))
}

/// The editor laid out as `workspace` says.
fn apply(editor: &mut Editor, w: &Workspace) {
    let mut left_out = Vec::new();
    if let Some(tool) = w.tool.map(tool_of) {
        match tool_refused(editor, tool) {
            Some(why) => left_out.push(why),
            None => editor.tool = tool,
        }
    }
    if let Some(view) = w.view {
        match side_of(view) {
            Some(side) => editor.views.go_to(&mut editor.camera, side),
            None if editor.views.is_ortho() => editor.views.toggle(&mut editor.camera),
            None => {}
        }
    }
    if let Some(on) = w.wireframe {
        editor.wireframe = on;
        editor.nearby_stale = true;
    }
    if let Some(on) = w.gaps {
        editor.show_gaps = on;
        editor.nearby = None;
    }
    if let Some(on) = w.overlaps
        && on != editor.show_overlaps
    {
        super::overlaps::toggle(editor);
    }
    if let Some(on) = w.item {
        editor.panels.item = on;
    }
    if let Some(on) = w.shelf {
        editor.panels.shelf = on;
    }
    if let Some(on) = w.browser {
        editor.panels.browser = on;
    }
    if let Some(on) = w.reference
        && let Some(side) = editor.views.side(&editor.camera)
        && let Some(picture) = editor
            .refs
            .list
            .get_mut(side)
            .filter(|r| !r.path.is_empty())
        && picture.visible != on
    {
        picture.visible = on;
        editor.refs.dirty = true;
    }
    editor.message = if left_out.is_empty() {
        format!("workspace {}", w.name)
    } else {
        format!("workspace {} (without: {})", w.name, left_out.join("; "))
    };
}

/// F5 to F8: the workspace on the key put on. Not while a grab, a drag or a turn is in progress.
pub(super) fn take_keys(editor: &mut Editor, pressed: &dyn Fn(usize) -> bool) {
    if editor.grab.is_some()
        || editor.drag.is_some()
        || editor.objects.turning.is_some()
        || editor.turn_scale.is_some()
    {
        return;
    }
    for number in KEYS {
        if pressed(F1_CODE + usize::from(number) - 1)
            && let Some(w) = store().as_ref().and_then(|s| s.sets.by_key(number))
        {
            apply(editor, &w);
        }
    }
}

/// The key a workspace is shown with.
fn key_name(w: &Workspace) -> String {
    w.key.map_or_else(String::new, |k| format!("F{k}"))
}

/// The shelf's "Workspaces" group.
pub(super) fn group(ui: &Ui, editor: &mut Editor) {
    let mut guard = store();
    let Some(store) = guard.as_mut() else {
        return;
    };
    let list = store.sets.list();
    let wide = ui.content_region_avail()[0];
    let cross = ui.frame_height();
    let mut chosen = None;
    let mut taken_away = None;
    for w in &list {
        let saved = store.sets.is_saved(&w.name);
        let room = if saved {
            wide - cross - ui.clone_style().item_spacing()[0]
        } else {
            wide
        };
        let label = if w.key.is_some() {
            format!("{} ({})##ws_{}", w.name, key_name(w), w.name)
        } else {
            format!("{}##ws_{}", w.name, w.name)
        };
        let lit = is_on(editor, w).then(|| ui.push_style_color(StyleColor::Button, LIT));
        if ui.button_with_size(&label, [room, 0.0]) {
            chosen = Some(w.clone());
        }
        drop(lit);
        if ui.is_item_hovered() {
            super::hint::tip(ui, describe(w));
        }
        if saved {
            ui.same_line();
            if ui.button_with_size(format!("x##ws_drop_{}", w.name), [cross, 0.0]) {
                taken_away = Some(w.name.clone());
            }
            if ui.is_item_hovered() {
                let builtin = rc2k_core::stage_edit::workspaces::builtin()
                    .iter()
                    .any(|b| b.is_named(&w.name));
                super::hint::tip(
                    ui,
                    if builtin {
                        "Takes the saved layout away and gives the built-in back"
                    } else {
                        "Takes the saved layout away"
                    },
                );
            }
        }
    }
    if let Some(w) = chosen {
        apply(editor, &w);
    }
    if let Some(name) = taken_away {
        store.sets.remove(&name);
        store.write();
        store.note = format!("workspace {name} taken away");
    }
    ui.separator();
    ui.set_next_item_width(wide);
    ui.input_text("##ws_name", &mut store.name)
        .hint("name for this layout")
        .build();
    let mut names = vec!["no key".to_owned()];
    names.extend(KEYS.map(|k| format!("F{k}")));
    ui.set_next_item_width(wide * 0.45);
    ui.combo_simple_string("##ws_key", &mut store.key_at, &names);
    ui.same_line();
    let exists = store.sets.list().iter().any(|w| w.is_named(&store.name));
    let label = if exists {
        "Save over it"
    } else {
        "Save layout"
    };
    if ui.button(label) {
        let key = store.key_at.checked_sub(1).map(|n| KEYS.start() + n as u8);
        let name = store.name.trim().to_owned();
        let made = store.sets.save(capture(editor, &name, key));
        match made {
            Ok(()) => {
                store.write();
                store.note = format!("layout saved as {name}");
            }
            Err(why) => store.note = why.0,
        }
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Saves the tool, the view, the overlays and the windows as they are now. A key (F5 to F8) puts the layout on at once; a key another layout has is taken from it. A name of the built-in ones replaces that one.",
        );
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    if let Some(why) = &store.refused {
        ui.text_colored(super::layout::REFUSED, why);
    }
    if !store.note.is_empty() {
        ui.text_disabled(&store.note);
    }
}

/// What a workspace puts on, as a tooltip.
fn describe(w: &Workspace) -> String {
    let mut parts = Vec::new();
    if let Some(t) = w.tool {
        parts.push(format!("{t:?} tool"));
    }
    if let Some(v) = w.view {
        parts.push(format!("{v:?} view"));
    }
    for (name, on) in [
        ("wireframe", w.wireframe),
        ("gaps", w.gaps),
        ("overlaps", w.overlaps),
        ("Item panel", w.item),
        ("tool shelf", w.shelf),
        ("texture browser", w.browser),
        ("reference picture", w.reference),
    ] {
        if let Some(on) = on {
            parts.push(format!("{name} {}", if on { "on" } else { "off" }));
        }
    }
    format!("{}: {}", w.name, parts.join(", "))
}
