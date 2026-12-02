//! The editor's panel and what it draws over the scene, with the debug UI's toolkit: what the
//! face under the cursor is, the buttons that take it away and put it back, undo and redo, the
//! save; the picked face's outline and the faint wireframes of the faces taken away. Mouse: a
//! click picks, the right button held turns the camera.

use super::save;
use super::state::{self, Editor, SPEEDS};
use crate::owners::Owners;
use dear_imgui_rs::{Condition, MouseButton, Ui};
use rc2k_core::stage_edit::image::{FaceBytes, Point};
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::session::{Changed, can_remove};
use rc2k_core::stage_edit::view::Projection;

/// How far the mouse turns the camera, in radians for a pixel.
const LOOK: f64 = 0.004;

/// The most faces a click lists, nearest first.
const MOST_HITS: usize = 64;

/// The panel's width on a screen 720 pixels high; it scales with the screen.
const WIDTH: f32 = 420.0;

const PICKED: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const GHOST: [f32; 4] = [0.5, 0.8, 1.0, 0.35];
const GHOST_PICKED: [f32; 4] = [0.5, 0.9, 1.0, 1.0];

/// What a step did, said in a line.
fn said(editor: &mut Editor, did: Option<Changed>, nothing: &str) {
    match did {
        Some(change) => {
            editor.scene_stale = true;
            editor.message = format!(
                "face {} {}",
                change.face,
                if change.removed {
                    "taken away"
                } else {
                    "put back"
                }
            );
        }
        None => editor.message = nothing.to_owned(),
    }
}

/// The picked face taken away, or put back if it is away.
pub(super) fn toggle_removed(editor: &mut Editor) {
    let Some(face) = editor.picked_face() else {
        editor.message = "no face picked".to_owned();
        return;
    };
    if editor.session.is_removed(face) {
        let did = editor.session.restore(&editor.image, face);
        said(editor, did, "nothing to put back");
    } else if editor
        .image
        .faces
        .get(face as usize)
        .is_some_and(can_remove)
    {
        let did = editor.session.remove(&editor.image, face);
        said(editor, did, "nothing taken away");
    } else {
        editor.message = "only drawn faces are taken away in this version".to_owned();
    }
}

pub(super) fn undo(editor: &mut Editor) {
    let did = editor.session.undo(&editor.image);
    said(editor, did, "nothing to undo");
}

pub(super) fn redo(editor: &mut Editor) {
    let did = editor.session.redo(&editor.image);
    said(editor, did, "nothing to redo");
}

/// The edits saved into the mod named in the panel.
pub(super) fn save_now(editor: &mut Editor) {
    editor.message = match save::save(editor.session.list(), &editor.mod_id) {
        Ok(done) => {
            editor.session.saved();
            done
        }
        Err(why) => format!("not saved: {why}"),
    };
    crate::program_log::log(&format!("editor: {}", editor.message));
}

/// The next face the last click met, farther along its line of sight.
pub(super) fn next_hit(editor: &mut Editor) {
    if !editor.hits.is_empty() {
        editor.picked = (editor.picked + 1) % editor.hits.len();
    }
}

/// The view of the last frame, as the screen's pixels turned into the window's.
struct Screen {
    projection: Projection,
    /// The window's pixels for one of the game screen's.
    scale: [f32; 2],
}

impl Screen {
    fn of(o: &Owners<'static>, ui: &Ui) -> Option<Self> {
        let projection = crate::debug::ui::projection()?;
        let [w, h] = ui.io().display_size();
        let (width, height) = crate::shell::frame::screen_size(o.system);
        Some(Self {
            projection,
            scale: [w / width.max(1) as f32, h / height.max(1) as f32],
        })
    }

    fn on_window(&self, p: Point) -> Option<[f32; 2]> {
        let at = self.projection.project(p)?;
        Some([at[0] as f32 * self.scale[0], at[1] as f32 * self.scale[1]])
    }
}

/// A click: the faces under the cursor.
fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let Some(ray) = screen.projection.ray(game) else {
        editor.message = "the view cannot be turned back".to_owned();
        return;
    };
    let mut hits = pick(&editor.image, &ray, |_| true);
    hits.truncate(MOST_HITS);
    editor.picked = 0;
    editor.message = if hits.is_empty() {
        "nothing there".to_owned()
    } else {
        format!("{} face(s) under the cursor (Tab for the next)", hits.len())
    };
    editor.hits = hits;
}

/// A face's outline, in the colour.
fn outline(ui: &Ui, screen: &Screen, editor: &Editor, face: &FaceBytes, colour: [f32; 4]) {
    let corners: Vec<Option<[f32; 2]>> = if face[0] < 0x10 {
        let mut c = editor.image.corners(face);
        // The quad's outline runs 0, 1, 3, 2.
        if c.len() == 4 {
            c.swap(2, 3);
        }
        c.into_iter().map(|p| screen.on_window(p)).collect()
    } else {
        // A marker: a cross where it stands.
        let Some(p) = editor.image.corner(face, 0) else {
            return;
        };
        let Some(at) = screen.on_window(p) else {
            return;
        };
        let list = ui.get_foreground_draw_list();
        let r = ui.current_font_size() * 0.6;
        list.add_line([at[0] - r, at[1]], [at[0] + r, at[1]], colour)
            .thickness(2.0)
            .build();
        list.add_line([at[0], at[1] - r], [at[0], at[1] + r], colour)
            .thickness(2.0)
            .build();
        return;
    };
    let list = ui.get_foreground_draw_list();
    for k in 0..corners.len() {
        if let (Some(a), Some(b)) = (corners[k], corners[(k + 1) % corners.len()]) {
            list.add_line(a, b, colour).thickness(2.0).build();
        }
    }
}

/// The overlay: the faces taken away as ghosts, the face picked outlined.
fn overlay(ui: &Ui, screen: &Screen, editor: &Editor) {
    let picked = editor.picked_face();
    if editor.show_ghosts {
        for &face in editor.session.list().removed.keys() {
            if let Some(bytes) = editor.image.faces.get(face as usize) {
                let colour = if Some(face) == picked {
                    GHOST_PICKED
                } else {
                    GHOST
                };
                outline(ui, screen, editor, bytes, colour);
            }
        }
    }
    if let Some(face) = picked
        && !editor.session.is_removed(face)
        && let Some(bytes) = editor.image.faces.get(face as usize)
    {
        outline(ui, screen, editor, bytes, PICKED);
    }
}

/// The mouse's work on the camera and the picking.
fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    if ui.io().want_capture_mouse() {
        return;
    }
    if ui.is_mouse_down(MouseButton::Right) {
        let [dx, dy] = ui.io().mouse_delta();
        editor.camera.yaw += f64::from(dx) * LOOK;
        editor.camera.pitch -= f64::from(dy) * LOOK;
    }
    if ui.is_mouse_clicked(MouseButton::Left) {
        click(editor, screen, ui.mouse_pos());
    }
}

/// The window.
fn window(ui: &Ui, editor: &mut Editor) {
    let scale = ui.current_font_size() / 13.0;
    ui.window("Stage editor")
        .size([WIDTH * scale, 0.0], Condition::FirstUseEver)
        .position([20.0, 20.0], Condition::FirstUseEver)
        .bg_alpha(0.7)
        .build(|| {
            ui.text(format!(
                "Stage {} - {} face(s) taken away",
                editor.stage,
                editor.session.list().removed.len()
            ));
            ui.separator();
            match &editor.facts {
                Some(facts) => {
                    for line in &facts.lines {
                        let _wrap = ui.push_text_wrap_pos(0.0);
                        ui.text(line);
                    }
                }
                None => ui.text_disabled("Click a face to see what it is."),
            }
            let away = editor.picked_face().is_some_and(|f| editor.session.is_removed(f));
            let picked = editor.picked_face().is_some();
            {
                let _off = ui.begin_disabled_with_cond(!picked);
                if ui.button(if away { "Put back (Del)" } else { "Take away (Del)" }) {
                    toggle_removed(editor);
                }
                ui.same_line();
                if ui.button("Next face under cursor (Tab)") {
                    next_hit(editor);
                }
            }
            {
                let _off = ui.begin_disabled_with_cond(!editor.session.can_undo());
                if ui.button("Undo (Ctrl+Z)") {
                    undo(editor);
                }
            }
            ui.same_line();
            {
                let _off = ui.begin_disabled_with_cond(!editor.session.can_redo());
                if ui.button("Redo (Ctrl+Y)") {
                    redo(editor);
                }
            }
            ui.separator();
            ui.checkbox("Show the faces taken away", &mut editor.show_ghosts);
            if ui.button("Camera behind the car (C)") {
                editor.behind_car = true;
            }
            {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text(format!(
                    "Fly: W A S D, Q down, E up, Shift faster; the right mouse button turns. Speed {} units/s ([ ])",
                    SPEEDS[editor.speed]
                ));
            }
            ui.separator();
            ui.input_text("Mod", &mut editor.mod_id).build();
            if ui.button(if editor.session.changed() {
                "Save into the mod (Ctrl+S) *"
            } else {
                "Save into the mod (Ctrl+S)"
            }) {
                save_now(editor);
            }
            ui.same_line();
            if ui.button("Close (Esc)") {
                editor.close = true;
            }
            if !editor.message.is_empty() {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text_disabled(&editor.message);
            }
        });
}

/// The editor's part of a debug UI frame.
pub fn build(o: &Owners<'static>, ui: &Ui) {
    let mut guard = state::lock();
    let Some(editor) = guard.as_mut() else {
        return;
    };
    if let Some(screen) = Screen::of(o, ui) {
        mouse(ui, &screen, editor);
        overlay(ui, &screen, editor);
    }
    window(ui, editor);
}
