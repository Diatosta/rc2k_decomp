//! The open mod mode's places (the spots its program lists: the joins of a connected course,
//! markers): asked of the program when the document or the course changed, listed in the Item
//! panel with a go button each, marked on the map window, and gone to by PageDown and PageUp.
//! Going to one puts the camera behind it and above, looking along its way; the place gone to last
//! on each course is kept in `var` and gone to again when the mode opens on that course.

use super::mod_ui::snapshot;
use super::panel::Screen;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{DrawListMut, TreeNodeFlags, Ui};
use crate::programs::interface::EditorCall;
use rc2k_core::programs::editor::places::decode_places;
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::mode_places::{LastPlaces, mark_at, step, view_of};
use rc2k_program::editor::calls::EditorCallIn;
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::places::{ModePlace, PlacesIn};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The file that keeps the place gone to last on each course, in the game's own path form.
const LAST_FILE: &[u8] = b"var\\rc2k_editor_places.toml";
/// How long the course must be left alone before the places are asked for again (a drag changes it
/// every frame).
const QUIET: Duration = Duration::from_millis(350);
/// How many rows of places the Item panel shows before the list scrolls.
const MOST_ROWS: f32 = 6.0;
/// A mark on the map: its radius and the reach of a click on it, in pixels at the layout's font.
const MARK_RADIUS: f32 = 5.0;
const MARK_REACH: f32 = 10.0;
/// How long the tick that shows a mark's way is, in pixels at the layout's font.
const MARK_TICK: f32 = 12.0;
const MARK: [f32; 4] = [1.0, 0.78, 0.16, 1.0];
const MARK_CURRENT: [f32; 4] = [0.3, 1.0, 0.45, 1.0];
const MARK_TEXT: [f32; 4] = [1.0, 0.95, 0.8, 1.0];
const NOTE: [f32; 4] = [0.62, 0.66, 0.72, 1.0];
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// The places of the open mode, as its program last gave them.
#[derive(Debug)]
pub struct Places {
    pub list: Vec<ModePlace>,
    /// The document's and the course's revisions the list was asked for.
    made_for: Option<(u32, u32)>,
    /// The revisions seen to differ, and since when (the list is asked again once they are quiet).
    wanted: Option<((u32, u32), Instant)>,
    /// Why the last call came to nothing.
    failure: Option<String>,
    /// The place gone to last, by its number in the list.
    current: Option<usize>,
    /// The mode was just opened: the first list goes to the place gone to last on this course.
    restore: bool,
    /// Where the marks were drawn on the map in the last frame, in the window's pixels.
    on_map: Vec<[f32; 2]>,
}

impl Default for Places {
    fn default() -> Self {
        Places {
            list: Vec::new(),
            made_for: None,
            wanted: None,
            failure: None,
            current: None,
            restore: true,
            on_map: Vec::new(),
        }
    }
}

impl Places {
    /// The list asked for again at the next frame (the mode's program was put again).
    pub fn forget(&mut self) {
        self.made_for = None;
    }
}

/// The places asked for again when the open mode has them and its document or the course changed
/// (at once the first time, then once the changes are quiet).
pub(super) fn refresh(o: &crate::owners::Owners<'static>, screen: &Screen, editor: &mut Editor) {
    let course = editor.course_revision;
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    if open.spec.places.is_none() {
        return;
    }
    let key = (open.document_revision(), course);
    let places = &mut open.places;
    if places.made_for == Some(key) {
        places.wanted = None;
        return;
    }
    let now = Instant::now();
    match places.wanted {
        Some((wanted, _)) if wanted == key => {}
        _ => places.wanted = Some((key, now)),
    }
    let waited = places.wanted.map_or(QUIET, |(_, since)| now - since);
    if places.made_for.is_some() && waited < QUIET {
        return;
    }
    let (mod_id, handler, mode_id) = (open.mod_id.clone(), open.spec.handler, open.spec.id.clone());
    let selection = editor.mod_overlays.selection_revision();
    let snap = Arc::new(snapshot(o, editor, screen, selection, Some(&mode_id)));
    let call = EditorCallIn::Places(PlacesIn {
        document_revision: key.0,
        course_revision: key.1,
    });
    let result = crate::programs::session::call_editor(
        *o,
        &mod_id,
        handler,
        EditorEvent::Places,
        &call,
        snap,
        |bytes| {
            decode_places(bytes).map_err(|why| format!("returned a list of places that {}", why.0))
        },
    );
    let (list, failure) = match result {
        EditorCall::Done(list) => (list, None),
        EditorCall::Refused(why) | EditorCall::Skipped(why) => (Vec::new(), Some(why)),
        EditorCall::Off => (Vec::new(), Some("its editor handler is off".to_owned())),
    };
    // The status bar says it once: the list may be closed or scrolled away.
    let news = editor.modes.open.as_ref().and_then(|open| {
        let why = failure
            .as_ref()
            .filter(|_| failure != open.places.failure)?;
        let title = open.spec.places.as_ref().map(|spec| spec.title.as_str())?;
        Some(format!("{title}: not listed: {why}"))
    });
    if let Some(why) = news {
        crate::program_log::log(&format!("editor: {mod_id}: {why}"));
        editor.refuse(why);
    }
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let places = &mut open.places;
    places.made_for = Some(key);
    places.wanted = None;
    places.failure = failure;
    // The place gone to last keeps its mark by its name, wherever the new list has it.
    let current = places
        .current
        .and_then(|n| places.list.get(n))
        .and_then(|old| list.iter().position(|p| p.name == old.name));
    places.list = list;
    places.current = current;
    if std::mem::take(&mut places.restore) && !places.list.is_empty() {
        let last = read_last();
        let found = last
            .get(&open.spec.id, &open.target)
            .and_then(|name| places.list.iter().position(|p| p.name == name));
        if let Some(n) = found {
            go(editor, n);
        }
    }
}

/// The camera put at the open mode's place `n`, and the place kept as the one gone to last.
pub(super) fn go(editor: &mut Editor, n: usize) {
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let Some(place) = open.places.list.get(n) else {
        return;
    };
    let metres = |p: [i32; 3]| p.map(|c| f64::from(c) / f64::from(UNIT));
    let view = view_of(metres(place.at), metres(place.toward), editor.camera.yaw);
    let name = place.name.clone();
    open.places.current = Some(n);
    let (mode, target) = (open.spec.id.clone(), open.target.clone());
    editor.views.leave();
    editor.camera.place = view.place;
    editor.camera.yaw = view.yaw;
    editor.camera.pitch = view.pitch;
    editor.map = None;
    editor.message = format!("the camera is at {name}");
    keep_last(&mode, &target, &name);
}

/// The camera put at the next place of the open mode's list (`forward`) or the one before; with none
/// listed the status bar says why.
pub(super) fn go_next(editor: &mut Editor, forward: bool) {
    if let Some(why) = why_not(editor) {
        editor.refuse(why);
        return;
    }
    let Some(places) = editor.modes.open.as_ref().map(|m| &m.places) else {
        return;
    };
    if let Some(n) = step(places.list.len(), places.current, forward) {
        go(editor, n);
    }
}

/// Why the next and previous place cannot be gone to now.
pub(super) fn why_not(editor: &Editor) -> Option<String> {
    let listing = editor
        .modes
        .open
        .as_ref()
        .filter(|open| open.spec.places.is_some());
    let Some(open) = listing else {
        return Some("no open mod mode lists places".to_owned());
    };
    if !open.places.list.is_empty() {
        return None;
    }
    Some(match &open.places.failure {
        Some(why) => format!("the open mod mode's places are not listed: {why}"),
        None => "the open mod mode lists no places now".to_owned(),
    })
}

/// The Item panel's list of the open mode's places, under the title the mode gave: the first
/// section of its scrolling part.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    let Some(open) = editor.modes.open.as_ref() else {
        return;
    };
    let Some(spec) = open.spec.places.as_ref() else {
        return;
    };
    let places = &open.places;
    let header = format!("{} ({})###mode_places", spec.title, places.list.len());
    if !ui.collapsing_header(header, TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }
    if let Some(why) = &places.failure {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(WARNING, format!("not listed: {why}"));
    }
    let mut chosen = None;
    if ui.small_button("Previous") {
        chosen = step(places.list.len(), places.current, false);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, Cmd::PreviousPlace.label_with_key());
    }
    ui.same_line();
    if ui.small_button("Next") {
        chosen = step(places.list.len(), places.current, true);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, Cmd::NextPlace.label_with_key());
    }
    // A row is a small button beside text: one text line high, with its spacing.
    let line = ui.text_line_height_with_spacing();
    let rows = (places.list.len() as f32).clamp(1.0, MOST_ROWS);
    let padding = ui.clone_style().window_padding()[1];
    ui.child_window("##mode_places_rows")
        .size([0.0, line * rows + padding * 2.0])
        .border(true)
        .build(ui, || {
            for (n, place) in places.list.iter().enumerate() {
                let _id = ui.push_id(n as i32);
                if ui.small_button("go") {
                    chosen = Some(n);
                }
                ui.same_line();
                if ui
                    .selectable_config(&place.name)
                    .selected(places.current == Some(n))
                    .build()
                {
                    chosen = Some(n);
                }
                if !place.note.is_empty() {
                    ui.same_line();
                    ui.text_colored(NOTE, &place.note);
                }
            }
        });
    if let Some(n) = chosen {
        go(editor, n);
    }
}

/// The open mode's places marked on the map: a dot, a tick its way and its name (the place gone
/// to last in green). `screen` turns metres on the plan (x, z) into the window's pixels.
pub(super) fn map_marks(
    ui: &Ui,
    list: &DrawListMut<'_>,
    editor: &mut Editor,
    screen: &dyn Fn([f64; 2]) -> [f32; 2],
) {
    let Some(open) = editor.modes.open.as_mut() else {
        return;
    };
    let places = &mut open.places;
    places.on_map.clear();
    let scale = ui.current_font_size() / 13.0;
    let metres = |p: [i32; 3]| [f64::from(p[0]), f64::from(p[2])].map(|c| c / f64::from(UNIT));
    for (n, place) in places.list.iter().enumerate() {
        let at = screen(metres(place.at));
        let ahead = screen(metres(place.toward));
        let colour = if places.current == Some(n) {
            MARK_CURRENT
        } else {
            MARK
        };
        let (dx, dy) = (ahead[0] - at[0], ahead[1] - at[1]);
        let length = (dx * dx + dy * dy).sqrt();
        if length > f32::EPSILON {
            let reach = MARK_TICK * scale / length;
            let tip = [at[0] + dx * reach, at[1] + dy * reach];
            list.add_line(at, tip, colour).thickness(2.0).build();
        }
        list.add_circle(at, MARK_RADIUS * scale, colour)
            .filled(true)
            .build();
        list.add_circle(at, MARK_RADIUS * scale, [0.0, 0.0, 0.0, 1.0])
            .build();
        list.add_text(
            [
                at[0] + MARK_RADIUS * scale + 3.0,
                at[1] - ui.current_font_size() * 0.5,
            ],
            MARK_TEXT,
            &place.name,
        );
        places.on_map.push(at);
    }
}

/// A click on the map at `at` (the window's pixels): on a place's mark it goes there. Whether it
/// was on one.
pub(super) fn map_click(ui: &Ui, editor: &mut Editor, at: [f32; 2]) -> bool {
    let reach = MARK_REACH * ui.current_font_size() / 13.0;
    let hit = editor
        .modes
        .open
        .as_ref()
        .and_then(|open| mark_at(&open.places.on_map, at, reach));
    if let Some(n) = hit {
        go(editor, n);
    }
    hit.is_some()
}

/// The places gone to last. A file that cannot be read keeps none (it only remembers where the
/// player was; the next place gone to writes it anew), and the log says why.
fn read_last() -> LastPlaces {
    let why = match std::fs::read_to_string(crate::files::host_path(LAST_FILE)) {
        Ok(text) => match LastPlaces::parse(&text) {
            Ok(last) => return last,
            Err(why) => why,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LastPlaces::default(),
        Err(e) => e.to_string(),
    };
    crate::program_log::log(&format!(
        "editor: rc2k_editor_places.toml is not read: {why}"
    ));
    LastPlaces::default()
}

/// Keeps `name` as the place gone to last on the course `target` of the mode `mode`.
fn keep_last(mode: &str, target: &str, name: &str) {
    let mut last = read_last();
    if !last.set(mode, target, name) {
        return;
    }
    if let Err(e) = crate::files::write_file::write_whole_atomic(
        &crate::files::host_path(LAST_FILE),
        last.text().as_bytes(),
    ) {
        crate::program_log::log(&format!("editor: the place gone to last is not kept: {e}"));
    }
}
