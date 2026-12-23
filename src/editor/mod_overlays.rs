//! The world drawings the mods' editor modes offer: each is asked of its mod's program when it is
//! switched on and what it was made for has changed (`valid_for`), checked whole, projected with the
//! editor's own view and drawn under the editor's windows. One key (O) hides every mod's overlays
//! at once; the shelf lists them with a box each.
//!
//! A drawing that is still good costs no call at all: it is projected again for the frame. The
//! program asks what it needs through queries, answered from a snapshot of the editor made for
//! the call.

use super::panel::Screen;
use super::state::Editor;
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::Ui;
use crate::programs::interface::OverlayResult;
use rc2k_core::programs::editor::overlay3::{
    Drawn, Overlay3, Stamp, is_mark_line, label_fade, still_good,
};
use rc2k_core::stage_edit::pick::sight_blocked;
use rc2k_program::editor::mode::OverlaySpec;
use rc2k_program::editor::overlay3::{MarkerShape, OverlayIn};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// What a marker of size `s` pixels is: its half-width is this share of `s`.
const HALF: f32 = 0.5;
/// The width of an outline's segments, in pixels.
const OUTLINE_PX: f32 = 1.5;
/// How wide the screen cell is in which labels are drawn as one, in font heights.
const LABEL_CELL_EMS: f32 = 4.0;
/// A label's offset from its place, in pixels.
const LABEL_OFFSET: [f32; 2] = [5.0, -7.0];

/// The metres the eye may move before a label's being hidden by the scene is looked at again.
const SIGHT_MOVE: f64 = 1.0;
/// A label this near the eye is never hidden (the ground it stands on may be under the eye).
const SIGHT_NEAR: f64 = 3.0;
/// The metres a label's place is raised for the look and the metres of ground in front of it that
/// do not hide it: the ground it stands on is not a wall before it.
const SIGHT_LIFT: f64 = 1.0;
const SIGHT_SLACK: f64 = 2.0;
/// The most labels looked at again in a frame; the others keep what they had (hidden when new).
const SIGHTS_PER_FRAME: usize = 3;

/// What was found of a label's being seen from where the eye was.
#[derive(Clone, Copy)]
struct Seen {
    eye: [f64; 3],
    course: u32,
    visible: bool,
}

/// Which labels the scene hides from the eye: tested against the course's faces, a few a frame, and
/// again when the eye has moved or the course has changed.
#[derive(Default)]
struct Sight {
    seen: HashMap<[u64; 3], Seen>,
    looked: usize,
}

impl Sight {
    /// Whether the label anchored at `world` (metres) shows from the editor's camera.
    fn shows(&mut self, editor: &Editor, world: [f64; 3]) -> bool {
        let eye = editor.views.eye_toward(&editor.camera, world);
        let near = (0..3).map(|k| (eye[k] - world[k]).powi(2)).sum::<f64>();
        if near < SIGHT_NEAR * SIGHT_NEAR {
            return true;
        }
        let key = world.map(f64::to_bits);
        let old = self.seen.get(&key).copied();
        if let Some(old) = old
            && old.course == editor.course_revision
            && (0..3).map(|k| (eye[k] - old.eye[k]).powi(2)).sum::<f64>() <= SIGHT_MOVE * SIGHT_MOVE
        {
            return old.visible;
        }
        if self.looked >= SIGHTS_PER_FRAME {
            return old.is_some_and(|o| o.visible);
        }
        self.looked += 1;
        let target = [world[0], world[1] + SIGHT_LIFT, world[2]];
        let visible = !sight_blocked(&editor.image, eye, target, SIGHT_SLACK, |n| {
            !editor.session.is_removed(n) && !editor.view_hidden.contains(&n)
        });
        self.seen.insert(
            key,
            Seen {
                eye,
                course: editor.course_revision,
                visible,
            },
        );
        visible
    }
}

/// One overlay of one mode of one mod.
struct Entry {
    mod_id: String,
    mode_id: String,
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
    sight: Sight,
}

impl Default for ModOverlays {
    fn default() -> Self {
        Self {
            shown: true,
            entries: Vec::new(),
            generation: None,
            selection_revision: 0,
            last_selection: (BTreeSet::new(), Vec::new(), None),
            sight: Sight::default(),
        }
    }
}

impl ModOverlays {
    /// How many times the selection changed since the editor opened.
    pub fn selection_revision(&self) -> u32 {
        self.selection_revision
    }

    /// O: all the mod overlays shown or hidden; the line for the status bar.
    pub fn toggle(&mut self) -> &'static str {
        self.shown = !self.shown;
        if self.shown {
            "mod overlays on"
        } else {
            "mod overlays off"
        }
    }

    /// Whether the mode that is open (`open`, its id) offers an overlay. A mode's overlays belong to
    /// it: with no mode open, or another, they are neither listed nor asked for.
    pub fn any(&self, open: Option<&str>) -> bool {
        self.entries
            .iter()
            .any(|e| Some(e.mode_id.as_str()) == open)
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
                    mode_id: mode.id.clone(),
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

/// The selection counted again at once: a selection the editor itself set (a gift to faces) is seen
/// by the programs asked in the same frame.
pub(super) fn note_selection(editor: &mut Editor) {
    let mut state = std::mem::take(&mut editor.mod_overlays);
    state.watch_selection(editor);
    editor.mod_overlays = state;
}

/// The mod overlays for the frame: the ones switched on are asked for if their drawing is not good
/// any more, then drawn under the windows.
pub(super) fn draw(o: &Owners<'static>, ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let mut state = std::mem::take(&mut editor.mod_overlays);
    state.sight.looked = 0;
    state.load(o);
    state.watch_selection(editor);
    let open = editor.modes.open.as_ref().map(|o| o.spec.id.clone());
    if state.shown
        && state
            .entries
            .iter()
            .any(|e| e.on && Some(&e.mode_id) == open.as_ref())
    {
        let document = editor
            .modes
            .open
            .as_ref()
            .map_or(0, super::mode::OpenMode::document_revision);
        let now = Stamp {
            course: editor.course_revision,
            document,
            selection: state.selection_revision,
            camera: editor.camera.place,
        };
        let selection = state.selection_revision;
        for entry in state
            .entries
            .iter_mut()
            .filter(|e| e.on && Some(&e.mode_id) == open.as_ref())
        {
            let good = entry
                .drawn
                .as_ref()
                .is_some_and(|(at, _)| still_good(entry.spec.valid_for, at, &now));
            if !good {
                let mode = Some(entry.mode_id.as_str());
                let snap = Arc::new(super::mod_ui::snapshot(o, editor, screen, selection, mode));
                let input = OverlayIn {
                    id: entry.spec.id.clone(),
                    course_revision: editor.course_revision,
                    document_revision: document,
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
                    OverlayResult::Skipped(why) => {
                        // Late: this frame keeps what was drawn before, and the next asks again.
                        entry.failure = Some(why);
                        continue_with_old(ui, screen, entry, &mut state.sight, editor);
                        continue;
                    }
                    OverlayResult::Off => {
                        entry.failure = Some("switched off".to_owned());
                        Overlay3::default()
                    }
                };
                entry.drawn = Some((now, drawing));
            }
            if let Some((_, drawing)) = &entry.drawn {
                let drawn = drawing.project(&screen.projection);
                paint(ui, screen, &drawn, &mut state.sight, editor);
            }
        }
    }
    editor.mod_overlays = state;
}

/// Paints what an entry drew before (when its drawing is late).
fn continue_with_old(ui: &Ui, screen: &Screen, entry: &Entry, sight: &mut Sight, editor: &Editor) {
    if let Some((_, drawing)) = &entry.drawn {
        paint(
            ui,
            screen,
            &drawing.project(&screen.projection),
            sight,
            editor,
        );
    }
}

/// The window's pixels of a place of the game's screen, if it is a number the draw list takes.
fn on_window(screen: &Screen, p: [f64; 2]) -> Option<[f32; 2]> {
    let at = [p[0] as f32 * screen.scale[0], p[1] as f32 * screen.scale[1]];
    (at[0].is_finite() && at[1].is_finite()).then_some(at)
}

fn colour(rgba: [u8; 4]) -> [f32; 4] {
    rgba.map(|c| f32::from(c) / 255.0)
}

/// How much of a label's or marker's colour shows at `world` (metres) from the eye.
fn fade_at(editor: &Editor, world: [f64; 3]) -> f32 {
    // An orthographic view has no distance to fade by.
    if editor.views.is_ortho() {
        return label_fade(0.0) as f32;
    }
    let eye = editor.camera.place;
    let metres = (0..3)
        .map(|k| (eye[k] - world[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    label_fade(metres) as f32
}

fn paint(ui: &Ui, screen: &Screen, drawn: &[Drawn], sight: &mut Sight, editor: &Editor) {
    let list = ui.get_background_draw_list();
    let mut labels: Vec<([f32; 2], [f32; 4], &str)> = Vec::new();
    for item in drawn {
        match item {
            Drawn::Line {
                a,
                b,
                world,
                width,
                rgba,
            } => {
                // A short line is a part of a mark (its pole): it fades and hides as the mark does.
                let mut c = colour(*rgba);
                if is_mark_line(world) {
                    // Seen from its upper end, which is where the mark's marker and label are.
                    let top = if world[0][1] >= world[1][1] {
                        world[0]
                    } else {
                        world[1]
                    };
                    let fade = fade_at(editor, top);
                    if fade <= 0.0 || !sight.shows(editor, top) {
                        continue;
                    }
                    c[3] *= fade;
                }
                if let (Some(a), Some(b)) = (on_window(screen, *a), on_window(screen, *b)) {
                    list.add_line(a, b, c).thickness(f32::from(*width)).build();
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
                world,
                shape,
                size,
                rgba,
            } => {
                let fade = fade_at(editor, *world);
                // As a label: far markers are gone before the scene is asked, and the ones it hides
                // stay hidden.
                if fade <= 0.0 {
                    continue;
                }
                let Some(at) = on_window(screen, *at) else {
                    continue;
                };
                if !sight.shows(editor, *world) {
                    continue;
                }
                let r = f32::from(*size) * HALF;
                let mut c = colour(*rgba);
                c[3] *= fade;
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
            Drawn::Label {
                at,
                world,
                text,
                rgba,
            } => {
                let fade = fade_at(editor, *world);
                // Far labels are gone before the scene is asked, and the ones it hides stay hidden.
                if fade > 0.0
                    && let Some(at) = on_window(screen, *at)
                    && sight.shows(editor, *world)
                {
                    let mut c = colour(*rgba);
                    c[3] *= fade;
                    labels.push((at, c, text.as_str()));
                }
            }
        }
    }
    // The labels take the background list again: this one is let go first (two at once panic).
    drop(list);
    draw_labels(ui, &labels);
}

/// The labels, those standing close on the screen as one: "12 laid, 6 deleted" at the first's place,
/// until the view is closer and they stand apart.
fn draw_labels(ui: &Ui, labels: &[([f32; 2], [f32; 4], &str)]) {
    let list = ui.get_background_draw_list();
    let cell = ui.current_font_size() * LABEL_CELL_EMS;
    let mut cells: Vec<((i32, i32), Vec<usize>)> = Vec::new();
    for (n, (at, _, _)) in labels.iter().enumerate() {
        let key = ((at[0] / cell).floor() as i32, (at[1] / cell).floor() as i32);
        match cells.iter_mut().find(|(k, _)| *k == key) {
            Some((_, members)) => members.push(n),
            None => cells.push((key, vec![n])),
        }
    }
    for (_, members) in cells {
        let (at, c, first) = labels[members[0]];
        let text = if members.len() == 1 {
            first.to_owned()
        } else {
            grouped_text(members.iter().map(|&n| labels[n].2))
        };
        list.add_text([at[0] + LABEL_OFFSET[0], at[1] + LABEL_OFFSET[1]], c, text);
    }
}

/// The texts of labels standing together as one line: each distinct text once, with how many there
/// are when more than one, in the order they were first met.
fn grouped_text<'a>(texts: impl Iterator<Item = &'a str>) -> String {
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for text in texts {
        match counted.iter_mut().find(|(t, _)| *t == text) {
            Some((_, n)) => *n += 1,
            None => counted.push((text, 1)),
        }
    }
    counted
        .iter()
        .map(|&(text, n)| {
            if n == 1 {
                text.to_owned()
            } else {
                format!("{n} {text}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The shelf's box of the mod overlays: the master switch and a box for each overlay, with why one
/// failed. Nothing when no mod offers any.
pub(super) fn shelf_box(ui: &Ui, editor: &mut Editor) {
    let open = editor.modes.open.as_ref().map(|o| o.spec.id.clone());
    let overlays = &mut editor.mod_overlays;
    if !overlays.any(open.as_deref()) {
        return;
    }
    ui.separator();
    ui.text("Mod overlays");
    ui.checkbox("Shown (O)", &mut overlays.shown);
    for entry in overlays
        .entries
        .iter_mut()
        .filter(|e| Some(&e.mode_id) == open.as_ref())
    {
        let label = format!(
            "{}##overlay_{}_{}",
            entry.spec.label, entry.mod_id, entry.spec.id
        );
        if ui.checkbox(&label, &mut entry.on) && !entry.on {
            entry.drawn = None;
            entry.failure = None;
        }
        if ui.is_item_hovered() {
            let owner = format!("{} ({})", entry.mod_label, entry.mod_id);
            super::hint::tip(
                ui,
                if entry.spec.tip.is_empty() {
                    owner
                } else {
                    format!("{}\n{owner}", entry.spec.tip)
                },
            );
        }
        if let Some(why) = &entry.failure {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text_disabled(format!("not drawn: {why}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::grouped_text;

    #[test]
    fn labels_standing_together_are_counted_by_text() {
        let texts = ["laid", "deleted", "laid", "laid", "deleted", "older"];
        assert_eq!(grouped_text(texts.into_iter()), "3 laid, 2 deleted, older");
    }
}
