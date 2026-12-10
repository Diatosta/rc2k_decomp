//! The second view (F3): a small picture of the scene in a corner of the view, perspective while the
//! main view is orthographic and the other way round, so that a road's heights and a wall's look
//! are seen while the points are drawn in the Top view. It looks at the spot the editor works at
//! (the chosen road point, else the selection, else what the main view looks at); the mouse over it
//! turns it (drag) and moves it nearer (wheel); its header takes it to another corner (drag), and
//! its free corner resizes it. Shift+F3 swaps the two views. The rules are
//! `rc2k_core::stage_edit::inset`.
//!
//! The picture is the scene's own second pass (`race::draw_inset_view`): this module tells it, once
//! a frame, where to draw and from where (`publish`), and draws the window over it with the header,
//! the frame and the mouse's work (`window`).

use super::layout::Frame;
use super::panel::Screen;
use super::state::{Camera, Editor, Tool};
use super::views::Views;
use crate::platform::ffi::imgui::ui::{
    Condition, MouseButton, StyleColor, StyleVar, Ui, WindowFlags,
};
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::inset::{
    Dock, Look, Looks, MARGIN, Main, Pass, Rect, Shares, swapped, top_look,
};
use rc2k_core::stage_edit::ortho::view_name;
use rc2k_core::stage_edit::ui_scale::UiSettings;
use std::sync::Mutex;

/// The farthest the faces of a selection are looked at for the spot the second view looks at.
const MOST_FACES: usize = 200;
/// How far the orthographic second view looks from, as an equivalent distance, when it is first
/// shown (metres).
const FIRST_TOP_DISTANCE: f64 = 70.0;

/// The header's, the frame's and the drop mark's colours.
const HEADER: [f32; 4] = [0.08, 0.1, 0.16, 0.82];
const FRAME: [f32; 4] = [0.45, 0.65, 0.95, 1.0];
const FRAME_HELD: [f32; 4] = [0.95, 0.75, 0.3, 1.0];
/// The colour of the marks in the main view.
const MARK: [f32; 4] = [0.45, 0.65, 0.95, 0.9];
const DROP: [f32; 4] = [0.95, 0.75, 0.3, 0.8];

/// What the mouse holds of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    /// The header: the window follows the mouse to a corner.
    Header,
    /// The free corner: the window's size follows the mouse.
    Handle,
}

/// The second view's state.
pub struct State {
    /// Whether it is shown.
    pub on: bool,
    /// Where it is and how large.
    pub dock: Dock,
    /// The way the perspective picture looks (when the main view is orthographic).
    pub look: Look,
    /// The way the orthographic picture looks (when the main view is perspective).
    pub top: Look,
    grab: Option<Grab>,
    /// The wheel's values not yet taken for a step.
    wheel: f32,
    /// Where the scene is told to draw it, as shares of the display; `None` while it is not drawn.
    shares: Option<Shares>,
    /// The window's rectangle as last drawn, in the display's pixels.
    pub(super) rect: Option<Rect>,
}

impl State {
    /// The state of an editor just opened: shown and placed as the interface settings say.
    pub fn from_settings(settings: UiSettings) -> Self {
        Self {
            on: settings.inset,
            dock: settings.dock,
            look: Look::default(),
            top: top_look(0.0, FIRST_TOP_DISTANCE),
            grab: None,
            wheel: 0.0,
            shares: None,
            rect: None,
        }
    }
}

/// What the scene's next second pass is told (`None`: none is drawn).
static PASS: Mutex<Option<Pass>> = Mutex::new(None);

/// The pass the scene draws now.
pub fn pass() -> Option<Pass> {
    *PASS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn set_pass(pass: Option<Pass>) {
    *PASS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = pass;
}

/// The editor is closing: no second pass is left asked for.
pub(super) fn finish() {
    set_pass(None);
}

/// The camera of the second view's pass put on the car the pass is drawn from (as `run::show_camera`
/// does the main view's).
pub fn aim(car: &mut crate::physics::car_store::ViewCar, pass: &Pass) {
    let unit = f64::from(UNIT);
    for (k, v) in pass.place.iter().enumerate() {
        car.camera_position[k] = f32::from_bits((v * unit).round() as i32 as u32);
    }
    car.camera_heading = super::run::engine_turn(pass.yaw);
    car.camera_pitch = super::run::engine_turn(super::run::PITCH_SIGN * pass.pitch);
    car.camera_roll_turn = 0;
    car.camera_offset_turns = [0.0; 3];
}

/// Shown or hidden (F3). The choice is kept in the interface settings.
pub(super) fn toggle(editor: &mut Editor) {
    editor.inset.on = !editor.inset.on;
    if editor.inset.on {
        // An orthographic picture starts looking the way the camera does; a perspective one looks
        // up the main view's picture from its foot.
        editor.inset.top = top_look(editor.camera.yaw, editor.inset.top.distance);
        if editor.views.is_ortho() {
            editor.inset.look.yaw = editor.camera.yaw;
        }
        editor.message =
            "second view shown (F3 hides it, Shift+F3 swaps it with the main view)".to_owned();
    } else {
        editor.message = "second view hidden".to_owned();
    }
    keep(editor);
}

/// The inset's place and whether it is shown kept in the settings.
fn keep(editor: &Editor) {
    super::interface::change(UiSettings {
        inset: editor.inset.on,
        dock: editor.inset.dock,
        ..super::interface::settings()
    });
}

/// The spot the second view looks at, in metres: the chosen road points' middle in the Lines tool,
/// else the selected faces' middle, else what the main view looks at.
pub(super) fn focus(editor: &Editor) -> [f64; 3] {
    chosen_points(editor)
        .or_else(|| selected_faces(editor))
        .unwrap_or_else(|| editor.views.looked_at(&editor.camera))
}

fn middle_of(points: &[[f64; 3]]) -> Option<[f64; 3]> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    Some(std::array::from_fn(|k| {
        points.iter().map(|p| p[k]).sum::<f64>() / n
    }))
}

/// The middle of the chosen points of the line being edited.
fn chosen_points(editor: &Editor) -> Option<[f64; 3]> {
    if editor.tool != Tool::Line || editor.lines.selected.is_empty() {
        return None;
    }
    let line = super::lines::current(editor)?;
    let ground = super::lines::ground_of_ref(editor);
    let shown = super::lines::shown_points(editor, line);
    let unit = f64::from(UNIT);
    let places: Vec<[f64; 3]> = editor
        .lines
        .selected
        .iter()
        .filter_map(|&k| shown.get(k))
        .map(|p| super::lines::world(&ground, p, 0.0).map(|v| f64::from(v) / unit))
        .collect();
    middle_of(&places)
}

/// The middle of the corners of the selected faces (the first `MOST_FACES`).
fn selected_faces(editor: &Editor) -> Option<[f64; 3]> {
    let unit = f64::from(UNIT);
    let mut places = Vec::new();
    for &face in editor.selected.iter().take(MOST_FACES) {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        let mut corners = editor.shown_corners(bytes);
        if corners.is_empty() {
            corners.extend(editor.shown_place(bytes));
        }
        places.extend(corners.iter().map(|c| c.map(|v| f64::from(v) / unit)));
    }
    middle_of(&places)
}

/// The scene's second pass for this frame, from the editor's state: told to the scene (the next
/// frame draws it) or none.
pub(super) fn publish(editor: &Editor) {
    let Some(shares) = editor.inset.shares.filter(|_| editor.inset.on) else {
        set_pass(None);
        return;
    };
    let focus = focus(editor);
    let pass = if editor.views.is_ortho() {
        let look = editor.inset.look;
        Pass {
            shares,
            place: look.eye(focus, look.distance),
            yaw: look.yaw,
            pitch: look.pitch,
            ortho_distance: 0.0,
        }
    } else {
        let look = editor.inset.top;
        Pass {
            shares,
            place: look.eye(focus, editor.views.eye_back()),
            yaw: look.yaw,
            pitch: look.pitch,
            ortho_distance: look.distance,
        }
    };
    set_pass(Some(pass));
}

/// What the second view looks at and from where, drawn in the main view when that is orthographic: a
/// ring at the spot and a line to where the second view's eye is.
pub(super) fn marks(ui: &Ui, screen: &Screen, editor: &Editor) {
    if !editor.inset.on || !editor.views.is_ortho() {
        return;
    }
    let focus = focus(editor);
    let look = editor.inset.look;
    let fixed = |p: [f64; 3]| p.map(|v| (v * f64::from(UNIT)).round() as i32);
    let (Some(at), Some(eye)) = (
        screen.on_window(fixed(focus)),
        screen.on_window(fixed(look.eye(focus, look.distance))),
    ) else {
        return;
    };
    let em = ui.current_font_size();
    let list = ui.get_foreground_draw_list();
    list.add_line(eye, at, MARK).thickness(em * 0.12).build();
    list.add_circle(at, em * 0.6, MARK)
        .thickness(em * 0.16)
        .build();
    list.add_circle(eye, em * 0.3, MARK).filled(true).build();
}

/// The views swapped (Shift+F3): the main view looks the way the second did, and the second looks
/// the way the main did.
pub(super) fn swap(editor: &mut Editor) {
    if !editor.inset.on {
        editor.message = "no second view to swap with (F3 shows it)".to_owned();
        return;
    }
    let focus = focus(editor);
    let Editor {
        camera,
        views,
        inset,
        ..
    } = editor;
    swap_views(camera, views, inset, focus);
    editor.message = "views swapped".to_owned();
}

fn swap_views(camera: &mut Camera, views: &mut Views, inset: &mut State, focus: [f64; 3]) {
    let main = Main {
        place: camera.place,
        yaw: camera.yaw,
        pitch: camera.pitch,
        ortho: views.ortho,
    };
    let looks = Looks {
        persp: inset.look,
        top: inset.top,
    };
    let (main, looks) = swapped(main, looks, focus, views.screen_scale(), views.eye_back());
    camera.place = main.place;
    camera.yaw = main.yaw;
    camera.pitch = main.pitch;
    views.ortho = main.ortho;
    inset.look = looks.persp;
    inset.top = looks.top;
}

/// The wheel and the mouse's drag over the picture turn and move the second view.
fn orbit(ui: &Ui, editor: &mut Editor, ortho_main: bool) {
    let hovered = ui.is_item_hovered();
    let delta = ui.io().mouse_delta();
    if ui.is_item_active() && ui.is_mouse_dragging(MouseButton::Left) {
        let state = &mut editor.inset;
        if ortho_main {
            state.look = state.look.turned(delta);
        } else {
            state.top = state.top.turned(delta);
        }
    }
    if hovered {
        let notches =
            rc2k_core::stage_edit::wheel::steps(&mut editor.inset.wheel, ui.io().mouse_wheel());
        if notches != 0 {
            let state = &mut editor.inset;
            if ortho_main {
                state.look = state.look.zoomed(notches);
            } else {
                state.top = state.top.zoomed(notches);
            }
        }
    }
}

/// The window: over the picture the scene draws at its place. `refit`ing is not needed: its place
/// is worked out from the display each frame.
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &Frame) {
    if !editor.inset.on || editor.map.is_some() || !super::run::scene_live() {
        editor.inset.shares = None;
        editor.inset.rect = None;
        return;
    }
    let free = frame.free_area(editor.panels.shelf, editor.panels.item);
    let margin = MARGIN * frame.scale;
    let aspect = frame.height / frame.width.max(1.0);
    let mouse = ui.mouse_pos();
    // A held corner decides the size at once; a held header only shows where it would dock.
    let mut dock = editor.inset.dock;
    if editor.inset.grab == Some(Grab::Handle) && ui.is_mouse_down(MouseButton::Left) {
        dock = dock.dragged_to(free, margin, mouse);
    }
    let rect = dock.rect(free, aspect, margin);
    editor.inset.rect = Some(rect);
    editor.inset.shares = Some(Shares::of(rect, [frame.width, frame.height]));
    let ortho_main = editor.views.is_ortho();
    let name = if ortho_main {
        view_name(false, editor.inset.look.yaw, editor.inset.look.pitch)
    } else {
        view_name(true, editor.inset.top.yaw, editor.inset.top.pitch)
    };
    let grab = editor.inset.grab;
    let mut next_grab = grab;
    let mut action = None;
    let flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::NO_RESIZE
        | WindowFlags::NO_MOVE
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_COLLAPSE
        | WindowFlags::NO_SAVED_SETTINGS;
    let _padding = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
    let _border = ui.push_style_var(StyleVar::WindowBorderSize(0.0));
    ui.window("Second view##edit_inset")
        .flags(flags)
        .size([rect.width, rect.height], Condition::Always)
        .position([rect.x, rect.y], Condition::Always)
        .bg_alpha(0.0)
        .build(|| {
            let header = ui.frame_height();
            let at = ui.cursor_screen_pos();
            {
                let list = ui.get_window_draw_list();
                list.add_rect(at, [at[0] + rect.width, at[1] + header], HEADER)
                    .filled(true)
                    .build();
            }
            let style = ui.clone_style();
            let spacing = style.item_spacing()[0];
            // The title and the drag area take what the buttons leave.
            let buttons: f32 = BUTTONS
                .iter()
                .map(|(label, ..)| ui.calc_text_size(label)[0] + style.frame_padding()[0] * 2.0 + spacing)
                .sum();
            let title_width = (rect.width - buttons).max(1.0);
            ui.invisible_button("##inset_header", [title_width, header]);
            if ui.is_item_active() && ui.is_mouse_dragging(MouseButton::Left) {
                next_grab = Some(Grab::Header);
            }
            if ui.is_item_hovered() && grab.is_none() {
                super::hint::tip(
                    ui,
                    "Drag the header to another corner. Drag the picture to turn it, the wheel moves it nearer or farther. Drag the corner away from the dock to resize.",
                );
            }
            // The whole title when it fits beside the buttons, else the view's name.
            let full = format!("Second view: {name}");
            let title = if ui.calc_text_size(&full)[0] + spacing <= title_width {
                full
            } else {
                name.clone()
            };
            ui.get_window_draw_list().add_text(
                [at[0] + spacing, at[1] + (header - ui.text_line_height()) / 2.0],
                [0.9, 0.95, 1.0, 1.0],
                title,
            );
            let _button = ui.push_style_color(StyleColor::Button, [0.2, 0.25, 0.35, 0.9]);
            for (label, tip, what) in BUTTONS {
                ui.same_line();
                if ui.small_button(label) {
                    action = Some(what);
                }
                if ui.is_item_hovered() {
                    super::hint::tip(ui, tip);
                }
            }
            // The picture under the header: the mouse turns and moves the view over it.
            ui.set_cursor_screen_pos([at[0], at[1] + header]);
            ui.invisible_button("##inset_view", [rect.width, (rect.height - header).max(1.0)]);
            orbit(ui, editor, ortho_main);
        });
    // The free corner: a press on its square holds it.
    let handle = dock.handle(&rect);
    let square = ui.current_font_size() * 1.1;
    let on_handle =
        (mouse[0] - handle[0]).abs() <= square && (mouse[1] - handle[1]).abs() <= square;
    if on_handle && grab.is_none() && ui.is_mouse_clicked(MouseButton::Left) {
        next_grab = Some(Grab::Handle);
    }
    {
        let held = next_grab.is_some();
        let list = ui.get_foreground_draw_list();
        let tone = if held { FRAME_HELD } else { FRAME };
        list.add_rect([rect.x, rect.y], [rect.right(), rect.bottom()], tone)
            .thickness(2.0)
            .build();
        let h = [handle[0], handle[1]];
        list.add_rect(
            [h[0] - square / 2.0, h[1] - square / 2.0],
            [h[0] + square / 2.0, h[1] + square / 2.0],
            tone,
        )
        .filled(on_handle || held)
        .build();
        if next_grab == Some(Grab::Header) {
            // Where it would dock if let go now.
            let target = dock.dropped_at(free, mouse).rect(free, aspect, margin);
            list.add_rect(
                [target.x, target.y],
                [target.right(), target.bottom()],
                DROP,
            )
            .thickness(3.0)
            .build();
        }
    }
    if next_grab.is_some() && ui.is_mouse_released(MouseButton::Left) {
        match next_grab {
            Some(Grab::Header) => dock = dock.dropped_at(free, mouse),
            Some(Grab::Handle) => dock = dock.dragged_to(free, margin, mouse),
            None => {}
        }
        editor.inset.dock = dock;
        next_grab = None;
        keep(editor);
    }
    editor.inset.grab = next_grab;
    match action {
        Some(Action::Swap) => swap(editor),
        Some(Action::Smaller) => {
            editor.inset.dock = editor.inset.dock.stepped(-1);
            keep(editor);
        }
        Some(Action::Bigger) => {
            editor.inset.dock = editor.inset.dock.stepped(1);
            keep(editor);
        }
        Some(Action::Hide) => toggle(editor),
        None => {}
    }
}

/// What a header button asks for.
#[derive(Clone, Copy)]
enum Action {
    Swap,
    Smaller,
    Bigger,
    Hide,
}

/// The header's buttons, left to right: label, tooltip, what it asks for.
const BUTTONS: [(&str, &str, Action); 4] = [
    (
        "Swap",
        "Swaps this view with the main one (Shift+F3)",
        Action::Swap,
    ),
    ("-", "Smaller", Action::Smaller),
    ("+", "Bigger", Action::Bigger),
    ("x", "Hides the second view (F3)", Action::Hide),
];

/// The state in words, for a test.
#[cfg(feature = "remote")]
pub(super) fn describe(editor: &Editor) -> String {
    let state = &editor.inset;
    format!(
        "inset {} dock {} share {:.2} look yaw {:.2} pitch {:.2} distance {:.1} top yaw {:.2} distance {:.1}{}",
        if state.on { "on" } else { "off" },
        state.dock.corner.name(),
        state.dock.share,
        state.look.yaw,
        state.look.pitch,
        state.look.distance,
        state.top.yaw,
        state.top.distance,
        state.rect.map_or_else(String::new, |r| format!(
            " rect {:.0} {:.0} {:.0} {:.0}",
            r.x, r.y, r.width, r.height
        )),
    )
}
