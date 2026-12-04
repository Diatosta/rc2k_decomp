//! The world drawings the mods' editor modes offer: each is asked of its mod's program when it is
//! switched on and what it was made for has changed (`valid_for`), checked whole, projected with the
//! editor's own view and drawn under the editor's windows. One key (O) hides every mod's overlays
//! at once; the shelf lists them with a box each.
//!
//! A drawing that is still good costs no call at all: it is projected again for the frame. The
//! program asks what it needs through queries, answered from a snapshot of the editor made for
//! the call.

use super::panel::Screen;
use super::state::{Editor, Mode, SPEEDS, Tool};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::Ui;
use crate::programs::interface::OverlayResult;
use rc2k_core::programs::editor::overlay3::{Drawn, Overlay3, Stamp, still_good};
use rc2k_core::programs::editor::queries::{EditorSnapshot, Frame, Revisions};
use rc2k_core::stage_edit::image::UNIT;
use rc2k_program::editor::mode::OverlaySpec;
use rc2k_program::editor::overlay3::{MarkerShape, OverlayIn};
use rc2k_program::editor::query::SelectionRecord;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a marker of size `s` pixels is: its half-width is this share of `s`.
const HALF: f32 = 0.5;
/// The width of an outline's segments, in pixels.
const OUTLINE_PX: f32 = 1.5;
/// A label's offset from its place, in pixels.
const LABEL_OFFSET: [f32; 2] = [5.0, -7.0];

/// One overlay of one mode of one mod.
struct Entry {
    mod_id: String,
    mod_label: String,
    handler: u32,
    spec: OverlaySpec,
    on: bool,
    /// What was last drawn, and what it was made at.
    drawn: Option<(Stamp, Overlay3)>,
    /// Why the last call came to nothing, for the shelf.
    failure: Option<String>,
}

/// The mod overlays of the open editor.
pub struct ModOverlays {
    /// The master switch (O): when false none is drawn or asked for.
    shown: bool,
    entries: Vec<Entry>,
    /// Which put of the mods' programs the entries are of.
    generation: Option<u64>,
    selection_revision: u32,
    last_selection: (BTreeSet<u32>, Vec<u32>, Option<u32>),
}

impl Default for ModOverlays {
    fn default() -> Self {
        Self {
            shown: true,
            entries: Vec::new(),
            generation: None,
            selection_revision: 0,
            last_selection: (BTreeSet::new(), Vec::new(), None),
        }
    }
}

impl ModOverlays {
    /// O: all the mod overlays shown or hidden; the line for the status bar.
    pub fn toggle(&mut self) -> &'static str {
        self.shown = !self.shown;
        if self.shown {
            "mod overlays on"
        } else {
            "mod overlays off"
        }
    }

    /// Whether any mod offers an overlay.
    pub fn any(&self) -> bool {
        !self.entries.is_empty()
    }

    /// The entries made again when the mods' programs were put again; a switch kept for an overlay
    /// that is still there.
    fn load(&mut self, o: &Owners<'static>) {
        let generation = crate::programs::session::generation();
        if self.generation == Some(generation) {
            return;
        }
        self.generation = Some(generation);
        let before = std::mem::take(&mut self.entries);
        for (mod_id, mode) in crate::programs::session::editor_modes(*o) {
            for spec in mode.overlays {
                let kept = before
                    .iter()
                    .find(|e| e.mod_id == mod_id && e.spec.id == spec.id)
                    .map(|e| e.on);
                self.entries.push(Entry {
                    mod_label: mode.label.clone(),
                    on: kept.unwrap_or(spec.default_on),
                    mod_id: mod_id.clone(),
                    handler: mode.handler,
                    spec,
                    drawn: None,
                    failure: None,
                });
            }
        }
    }

    /// The selection changed since the last frame: its count goes up.
    fn watch_selection(&mut self, editor: &Editor) {
        let now = (
            editor.selected.clone(),
            editor.corners.clone(),
            editor.picked_face(),
        );
        if now != self.last_selection {
            self.last_selection = now;
            self.selection_revision = self.selection_revision.wrapping_add(1);
        }
    }
}

/// The snapshot of the editor an overlay's queries are answered from.
fn snapshot(
    o: &Owners<'static>,
    editor: &Editor,
    screen: &Screen,
    selection: u32,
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
    EditorSnapshot {
        image: Arc::new(editor.image.clone()),
        sources: vec!["the stage being edited".to_owned()],
        origins: Vec::new(),
        hidden: editor.view_hidden.clone(),
        revisions: Revisions {
            course: editor.course_revision,
            document: 0,
            selection,
        },
        selection: SelectionRecord {
            faces: picked,
            places,
            hover: editor.picked_face(),
            tool: match editor.tool {
                Tool::Move => "move",
                Tool::Face => "face",
                Tool::Wall => "wall",
            }
            .to_owned(),
        },
        frame: Some(Frame {
            projection: screen.projection,
            screen: [width, height],
            place: editor.camera.place.map(units),
            yaw: editor.camera.yaw as f32,
            pitch: editor.camera.pitch as f32,
            speed: SPEEDS[editor.speed] as f32,
        }),
        documents: Vec::new(),
    }
}

/// The mod overlays for the frame: the ones switched on are asked for if their drawing is not good
/// any more, then drawn under the windows.
pub(super) fn draw(o: &Owners<'static>, ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let mut state = std::mem::take(&mut editor.mod_overlays);
    state.load(o);
    state.watch_selection(editor);
    if state.shown && state.entries.iter().any(|e| e.on) {
        let now = Stamp {
            course: editor.course_revision,
            document: 0,
            selection: state.selection_revision,
            camera: editor.camera.place,
        };
        let mut made: Option<Arc<EditorSnapshot>> = None;
        let selection = state.selection_revision;
        for entry in state.entries.iter_mut().filter(|e| e.on) {
            let good = entry
                .drawn
                .as_ref()
                .is_some_and(|(at, _)| still_good(entry.spec.valid_for, at, &now));
            if !good {
                let snap = made
                    .get_or_insert_with(|| Arc::new(snapshot(o, editor, screen, selection)))
                    .clone();
                let input = OverlayIn {
                    id: entry.spec.id.clone(),
                    course_revision: editor.course_revision,
                    document_revision: 0,
                    selection_revision: selection,
                };
                let result = crate::programs::session::call_overlay(
                    *o,
                    &entry.mod_id,
                    entry.handler,
                    &input,
                    snap,
                );
                let drawing = match result {
                    OverlayResult::Drawing(drawing) => {
                        entry.failure = None;
                        drawing
                    }
                    OverlayResult::Refused(why) => {
                        entry.failure = Some(why);
                        Overlay3::default()
                    }
                    OverlayResult::Off => {
                        entry.failure = Some("switched off".to_owned());
                        Overlay3::default()
                    }
                };
                entry.drawn = Some((now, drawing));
            }
            if let Some((_, drawing)) = &entry.drawn {
                paint(ui, screen, &drawing.project(&screen.projection));
            }
        }
    }
    editor.mod_overlays = state;
}

/// The window's pixels of a place of the game's screen, if it is a number the draw list takes.
fn on_window(screen: &Screen, p: [f64; 2]) -> Option<[f32; 2]> {
    let at = [p[0] as f32 * screen.scale[0], p[1] as f32 * screen.scale[1]];
    (at[0].is_finite() && at[1].is_finite()).then_some(at)
}

fn colour(rgba: [u8; 4]) -> [f32; 4] {
    rgba.map(|c| f32::from(c) / 255.0)
}

fn paint(ui: &Ui, screen: &Screen, drawn: &[Drawn]) {
    let list = ui.get_background_draw_list();
    for item in drawn {
        match item {
            Drawn::Line { a, b, width, rgba } => {
                if let (Some(a), Some(b)) = (on_window(screen, *a), on_window(screen, *b)) {
                    list.add_line(a, b, colour(*rgba))
                        .thickness(f32::from(*width))
                        .build();
                }
            }
            Drawn::Outline { segments, rgba } => {
                for (a, b) in segments {
                    if let (Some(a), Some(b)) = (on_window(screen, *a), on_window(screen, *b)) {
                        list.add_line(a, b, colour(*rgba))
                            .thickness(OUTLINE_PX)
                            .build();
                    }
                }
            }
            Drawn::Fill { corners, rgba } => {
                let points: Vec<[f32; 2]> = corners
                    .iter()
                    .filter_map(|c| on_window(screen, *c))
                    .collect();
                if points.len() >= 3 {
                    list.add_polyline(points, colour(*rgba))
                        .filled(true)
                        .build();
                }
            }
            Drawn::Marker {
                at,
                shape,
                size,
                rgba,
            } => {
                let Some(at) = on_window(screen, *at) else {
                    continue;
                };
                let r = f32::from(*size) * HALF;
                let c = colour(*rgba);
                match shape {
                    MarkerShape::Cross => {
                        list.add_line([at[0] - r, at[1]], [at[0] + r, at[1]], c)
                            .thickness(2.0)
                            .build();
                        list.add_line([at[0], at[1] - r], [at[0], at[1] + r], c)
                            .thickness(2.0)
                            .build();
                    }
                    MarkerShape::Square => {
                        list.add_rect([at[0] - r, at[1] - r], [at[0] + r, at[1] + r], c)
                            .thickness(2.0)
                            .build();
                    }
                    MarkerShape::Circle => {
                        list.add_circle(at, r, c).thickness(2.0).build();
                    }
                    MarkerShape::Diamond => {
                        let corners = vec![
                            [at[0], at[1] - r],
                            [at[0] + r, at[1]],
                            [at[0], at[1] + r],
                            [at[0] - r, at[1]],
                        ];
                        list.add_polyline(corners, c)
                            .thickness(2.0)
                            .closed(true)
                            .build();
                    }
                }
            }
            Drawn::Label { at, text, rgba } => {
                if let Some(at) = on_window(screen, *at) {
                    list.add_text(
                        [at[0] + LABEL_OFFSET[0], at[1] + LABEL_OFFSET[1]],
                        colour(*rgba),
                        text,
                    );
                }
            }
        }
    }
}

/// The shelf's box of the mod overlays: the master switch and a box for each overlay, with why one
/// failed. Nothing when no mod offers any.
pub(super) fn shelf_box(ui: &Ui, editor: &mut Editor) {
    let overlays = &mut editor.mod_overlays;
    if !overlays.any() {
        return;
    }
    ui.separator();
    ui.text("Mod overlays");
    ui.checkbox("Shown (O)", &mut overlays.shown);
    for entry in &mut overlays.entries {
        let label = format!(
            "{}##overlay_{}_{}",
            entry.spec.label, entry.mod_id, entry.spec.id
        );
        if ui.checkbox(&label, &mut entry.on) && !entry.on {
            entry.drawn = None;
            entry.failure = None;
        }
        if ui.is_item_hovered() {
            ui.tooltip_text(format!("{} ({})", entry.mod_label, entry.mod_id));
        }
        if let Some(why) = &entry.failure {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_disabled(format!("not drawn: {why}"));
        }
    }
}
