//! The editor's panel and what it draws over the scene, with the debug UI's toolkit: what the
//! face under the cursor is, the buttons that take it away and put it back, undo and redo, the
//! save, the move tool; the picked face's outline and the faint wireframes of the faces taken
//! away, the faces that follow a move, the move handle. Mouse: a click picks (Shift adds a face
//! to the selection), the handle's axes drag, the right button held turns the camera.

use super::save;
use super::state::{self, Drag, Editor, Mode, SPEEDS};
use crate::owners::Owners;
use dear_imgui_rs::{Condition, MouseButton, TreeNodeFlags, Ui};
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::{FaceBytes, Point, UNIT};
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::session::{Changed, can_remove};
use rc2k_core::stage_edit::view::Projection;

/// How far the mouse turns the camera, in radians for a pixel.
const LOOK: f64 = 0.004;

/// The most faces a click lists, nearest first.
const MOST_HITS: usize = 64;

/// The panel's width on a screen 720 pixels high; it scales with the screen.
const WIDTH: f32 = 560.0;

/// The panel's height as a share of the window's, at first (it scrolls when the content is longer).
const TALL: f32 = 0.85;

/// The handle's axes on the game's screen, in pixels.
const HANDLE_PIXELS: f64 = 90.0;

/// How near, in window pixels at the panel's usual font size, the mouse must be to grab an axis or
/// a corner.
const GRAB: f32 = 9.0;

/// How near, in the game's pixels, the gamepad's cross must be to a corner to choose it.
const PAD_REACH: f64 = 40.0;

/// The most followers the panel lists by number.
const MOST_LISTED: usize = 12;

/// The smallest step the panel's field takes, in units.
const SMALLEST_STEP: f32 = 0.001;

const PICKED: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const FOLLOWS: [f32; 4] = [1.0, 0.55, 0.1, 0.9];
const AXIS_COLOURS: [[f32; 4]; 3] = [
    [1.0, 0.25, 0.25, 1.0],
    [0.3, 1.0, 0.3, 1.0],
    [0.35, 0.55, 1.0, 1.0],
];
const CORNER: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const CORNER_CHOSEN: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const GHOST: [f32; 4] = [0.5, 0.8, 1.0, 0.35];
const GHOST_PICKED: [f32; 4] = [0.5, 0.9, 1.0, 1.0];

/// What a step did, said in a line.
fn said(editor: &mut Editor, did: Option<Changed>, nothing: &str) {
    match did {
        Some(Changed::Face { face, removed }) => {
            editor.scene_stale = true;
            editor.message = format!(
                "face {face} {}",
                if removed { "taken away" } else { "put back" }
            );
        }
        Some(Changed::Points(points)) => {
            editor.points_stale = true;
            editor.message = format!(
                "{} point(s) moved ({} other face(s) follow)",
                points.len(),
                editor.followers().len()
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
        let did = editor.session.restore(&mut editor.image, face);
        said(editor, did, "nothing to put back");
    } else if editor
        .image
        .faces
        .get(face as usize)
        .is_some_and(can_remove)
    {
        let did = editor.session.remove(&mut editor.image, face);
        said(editor, did, "nothing taken away");
    } else {
        editor.message = "only drawn faces are taken away in this version".to_owned();
    }
}

pub(super) fn undo(editor: &mut Editor) {
    let did = editor.session.undo(&mut editor.image);
    said(editor, did, "nothing to undo");
}

pub(super) fn redo(editor: &mut Editor) {
    let did = editor.session.redo(&mut editor.image);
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
        editor.selected = editor.picked_face().into_iter().collect();
        editor.corner = None;
    }
}

/// The selected faces' (or the corner's) points nudged one step along `direction` (each part -1, 0
/// or 1), `coarse` ten steps.
pub(super) fn nudge(editor: &mut Editor, direction: [i32; 3], coarse: bool) {
    let points = editor.moving_points();
    if points.is_empty() {
        editor.message = match editor.mode {
            Mode::Faces => "pick a face to move".to_owned(),
            Mode::Corner => "pick a corner of the face to move".to_owned(),
        };
        return;
    }
    let step = f64::from(editor.step) * if coarse { 10.0 } else { 1.0 };
    let delta: Point = std::array::from_fn(|k| handle::to_fixed(f64::from(direction[k]) * step));
    let did = editor.session.translate(&mut editor.image, &points, delta);
    match did {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not moved: {why}"),
    }
}

/// The move tool's mode switched (faces or one corner).
pub(super) fn switch_mode(editor: &mut Editor) {
    editor.mode = match editor.mode {
        Mode::Faces => Mode::Corner,
        Mode::Corner => Mode::Faces,
    };
    editor.corner = None;
}

/// A drag that is not finished is given up.
pub(super) fn cancel_drag(editor: &mut Editor) {
    if editor.drag.take().is_some() {
        editor.points_stale = true;
        editor.message = "move cancelled".to_owned();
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

/// A click: the faces under the cursor (the window's pixels). `add`: the nearest joins the selection
/// instead of replacing it.
fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2], add: bool) {
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    pick_at(editor, &screen.projection, game, add);
}

/// The faces under a place of the game's screen are listed; the nearest is picked and selected.
pub(super) fn pick_at(editor: &mut Editor, projection: &Projection, game: [f64; 2], add: bool) {
    let Some(ray) = projection.ray(game) else {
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
    editor.corner = None;
    match (editor.picked_face(), add) {
        (Some(face), true) => {
            if !editor.selected.remove(&face) {
                editor.selected.insert(face);
            }
        }
        (Some(face), false) => editor.selected = std::iter::once(face).collect(),
        (None, true) => {}
        (None, false) => editor.selected.clear(),
    }
}

/// The corner point of the picked face whose place on the screen (`place_of`) is nearest `target` and
/// within `reach` of it.
fn corner_nearest(
    editor: &Editor,
    place_of: impl Fn(Point) -> Option<[f64; 2]>,
    target: [f64; 2],
    reach: f64,
) -> Option<u32> {
    editor
        .picked_points()
        .into_iter()
        .filter_map(|p| {
            let on = place_of(editor.shown(p)?)?;
            let d = ((on[0] - target[0]).powi(2) + (on[1] - target[1]).powi(2)).sqrt();
            (d <= reach).then_some((p, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

/// The corner nearest the middle of the game's screen (the gamepad's cursor), chosen if one is near.
pub(super) fn corner_at_centre(
    editor: &mut Editor,
    projection: &Projection,
    game: [f64; 2],
) -> bool {
    let found = corner_nearest(editor, |p| projection.project(p), game, PAD_REACH);
    if found.is_some() {
        editor.corner = found;
    }
    found.is_some()
}

/// A face's outline, in the colour.
fn outline(ui: &Ui, screen: &Screen, editor: &Editor, face: &FaceBytes, colour: [f32; 4]) {
    let corners: Vec<Option<[f32; 2]>> = if face[0] < 0x10 {
        let mut c = editor.shown_corners(face);
        // The quad's outline runs 0, 1, 3, 2.
        if c.len() == 4 {
            c.swap(2, 3);
        }
        c.into_iter().map(|p| screen.on_window(p)).collect()
    } else {
        // A marker: a cross where it stands.
        let Some(p) = editor.shown_place(face) else {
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

/// The handle where it is: the middle of the points that move, with the window's places of the ends
/// of its three axes.
struct HandleView {
    /// The middle, in units.
    origin: [f64; 3],
    at: [f32; 2],
    ends: [[f32; 2]; 3],
}

fn handle_view(screen: &Screen, editor: &Editor) -> Option<HandleView> {
    let places: Vec<Point> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| editor.shown(p))
        .collect();
    let middle = handle::centre(&places)?;
    let length = screen.projection.units_for_pixels(middle, HANDLE_PIXELS)?;
    let origin = handle::in_units(middle);
    let at = screen.on_window(middle)?;
    let mut ends = [[0.0f32; 2]; 3];
    for axis in Axis::ALL {
        let mut end = middle;
        end[axis.index()] = end[axis.index()].saturating_add(handle::to_fixed(length));
        ends[axis.index()] = screen.on_window(end)?;
    }
    Some(HandleView { origin, at, ends })
}

/// The handle drawn: each axis a line with its letter, the one dragged or about to be lit up.
fn draw_handle(ui: &Ui, view: &HandleView, lit: Option<Axis>) {
    let list = ui.get_foreground_draw_list();
    let size = ui.current_font_size();
    for axis in Axis::ALL {
        let end = view.ends[axis.index()];
        let mut colour = AXIS_COLOURS[axis.index()];
        let thick = if lit == Some(axis) {
            colour[3] = 1.0;
            5.0
        } else {
            colour[3] = 0.85;
            3.0
        };
        list.add_line(view.at, end, colour).thickness(thick).build();
        list.add_circle(end, size * 0.4, colour)
            .filled(true)
            .build();
        list.add_text(
            [end[0] + size * 0.5, end[1] - size * 0.5],
            colour,
            match axis {
                Axis::X => "x",
                Axis::Y => "y",
                Axis::Z => "z",
            },
        );
    }
    list.add_circle(view.at, size * 0.3, [1.0, 1.0, 1.0, 1.0])
        .filled(true)
        .build();
}

/// The overlay: the faces taken away as ghosts, the selection outlined, the faces that follow a
/// move, the corners, the handle, the pad's cursor.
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
    for face in editor.followers() {
        if let Some(bytes) = editor.image.faces.get(face as usize) {
            outline(ui, screen, editor, bytes, FOLLOWS);
        }
    }
    let chosen: Vec<u32> = match editor.mode {
        Mode::Faces => editor.selected.iter().copied().collect(),
        Mode::Corner => picked.into_iter().collect(),
    };
    for face in chosen {
        if !editor.session.is_removed(face)
            && let Some(bytes) = editor.image.faces.get(face as usize)
        {
            outline(ui, screen, editor, bytes, PICKED);
        }
    }
    if editor.mode == Mode::Corner {
        let list = ui.get_foreground_draw_list();
        let r = ui.current_font_size() * 0.4;
        for p in editor.picked_points() {
            if let Some(at) = editor.shown(p).and_then(|q| screen.on_window(q)) {
                let colour = if editor.corner == Some(p) {
                    CORNER_CHOSEN
                } else {
                    CORNER
                };
                list.add_rect([at[0] - r, at[1] - r], [at[0] + r, at[1] + r], colour)
                    .filled(editor.corner == Some(p))
                    .thickness(2.0)
                    .build();
            }
        }
    }
    if let Some(view) = handle_view(screen, editor) {
        let lit = editor.drag.as_ref().map(|d| d.axis).or_else(|| {
            let mouse = ui.mouse_pos();
            let at = [f64::from(mouse[0]), f64::from(mouse[1])];
            let ends = view.ends.map(|e| [f64::from(e[0]), f64::from(e[1])]);
            handle::grabbed(
                [f64::from(view.at[0]), f64::from(view.at[1])],
                ends,
                at,
                f64::from(GRAB * ui.current_font_size() / 13.0),
            )
        });
        draw_handle(ui, &view, lit);
    }
    if editor.pad_seen {
        // The pad's cursor, at the middle of the screen.
        let [w, h] = ui.io().display_size();
        let list = ui.get_foreground_draw_list();
        let r = ui.current_font_size();
        let (x, y) = (w / 2.0, h / 2.0);
        for colour in [[0.0, 0.0, 0.0, 0.8], [1.0, 1.0, 1.0, 0.9]] {
            let width = if colour[0] == 0.0 { 4.0 } else { 2.0 };
            list.add_line([x - r, y], [x - r * 0.35, y], colour)
                .thickness(width)
                .build();
            list.add_line([x + r * 0.35, y], [x + r, y], colour)
                .thickness(width)
                .build();
            list.add_line([x, y - r], [x, y - r * 0.35], colour)
                .thickness(width)
                .build();
            list.add_line([x, y + r * 0.35], [x, y + r], colour)
                .thickness(width)
                .build();
        }
    }
}

/// A drag of the handle begun at the mouse on `axis`, if the line of sight can say where along it.
fn begin_drag(editor: &mut Editor, screen: &Screen, view: &HandleView, axis: Axis, at: [f32; 2]) {
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let points: Vec<(u32, Point)> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| Some((p, *editor.image.points.get(p as usize)?)))
        .collect();
    let start = screen
        .projection
        .ray(game)
        .and_then(|ray| handle::along_axis(&ray, view.origin, axis));
    let Some(start) = start else {
        editor.message =
            "that axis points at the camera: turn the view to drag along it".to_owned();
        return;
    };
    editor.drag = Some(Drag {
        axis,
        points,
        origin: view.origin,
        start,
        amount: 0.0,
    });
}

/// The drag followed to the mouse.
fn follow_drag(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let snap = editor.snap.then_some(f64::from(editor.step));
    let Some(drag) = editor.drag.as_mut() else {
        return;
    };
    let game = [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ];
    let along = screen
        .projection
        .ray(game)
        .and_then(|ray| handle::along_axis(&ray, drag.origin, drag.axis));
    if let Some(along) = along {
        let amount = along - drag.start;
        drag.amount = snap.map_or(amount, |step| handle::snap(amount, step));
        editor.points_stale = true;
    }
}

/// The drag ends where it is: the move is a step of the session.
fn end_drag(editor: &mut Editor) {
    let Some(drag) = editor.drag.take() else {
        return;
    };
    editor.points_stale = true;
    let points: Vec<u32> = drag.points.iter().map(|(p, _)| *p).collect();
    let delta = handle::delta(drag.axis, drag.amount);
    if delta == [0; 3] {
        editor.message = "not moved".to_owned();
        return;
    }
    match editor.session.translate(&mut editor.image, &points, delta) {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not moved: {why}"),
    }
}

/// The mouse's work on the handle, the camera and the picking.
fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let at = ui.mouse_pos();
    if editor.drag.is_some() {
        if ui.is_mouse_clicked(MouseButton::Right) {
            cancel_drag(editor);
        } else if ui.is_mouse_down(MouseButton::Left) {
            follow_drag(editor, screen, at);
        } else {
            end_drag(editor);
        }
        return;
    }
    if ui.io().want_capture_mouse() {
        return;
    }
    if ui.is_mouse_down(MouseButton::Right) {
        let [dx, dy] = ui.io().mouse_delta();
        editor.camera.yaw += f64::from(dx) * LOOK;
        editor.camera.pitch -= f64::from(dy) * LOOK;
    }
    if ui.is_mouse_clicked(MouseButton::Left) {
        let reach = GRAB * ui.current_font_size() / 13.0;
        if let Some(view) = handle_view(screen, editor) {
            let ends = view.ends.map(|e| [f64::from(e[0]), f64::from(e[1])]);
            let grabbed = handle::grabbed(
                [f64::from(view.at[0]), f64::from(view.at[1])],
                ends,
                [f64::from(at[0]), f64::from(at[1])],
                f64::from(reach),
            );
            if let Some(axis) = grabbed {
                begin_drag(editor, screen, &view, axis, at);
                return;
            }
        }
        if editor.mode == Mode::Corner
            && let Some(p) = corner_nearest(
                editor,
                |p| screen.on_window(p).map(|w| w.map(f64::from)),
                [f64::from(at[0]), f64::from(at[1])],
                f64::from(reach),
            )
        {
            editor.corner = Some(p);
            editor.message = format!("corner point {p} chosen");
            return;
        }
        click(editor, screen, at, ui.io().key_shift());
    }
}

/// A place in units as the panel writes it.
fn units_text(p: Point) -> String {
    let u = |v: i32| f64::from(v) / f64::from(UNIT);
    format!("{:.3}, {:.3}, {:.3}", u(p[0]), u(p[1]), u(p[2]))
}

/// The move tool's part of the window.
fn move_tool(ui: &Ui, editor: &mut Editor) {
    ui.text("Move");
    ui.same_line();
    if ui.radio_button_bool(
        format!("faces selected ({})", editor.selected.len()),
        editor.mode == Mode::Faces,
    ) && editor.mode != Mode::Faces
    {
        switch_mode(editor);
    }
    ui.same_line();
    if ui.radio_button_bool("one corner", editor.mode == Mode::Corner)
        && editor.mode != Mode::Corner
    {
        switch_mode(editor);
    }
    if editor.mode == Mode::Corner {
        let numbers = editor.picked_points();
        if numbers.is_empty() {
            ui.text_disabled("Pick a face, then one of its corners.");
        }
        for (k, p) in numbers.into_iter().enumerate() {
            let chosen = editor.corner == Some(p);
            if ui.radio_button_bool(format!("corner {} (point {p})##corner{k}", k + 1), chosen) {
                editor.corner = Some(p);
            }
            if k % 2 == 0 {
                ui.same_line();
            }
        }
    }
    let points = editor.moving_points();
    if points.is_empty() {
        ui.text_disabled("Nothing to move yet.");
    } else {
        let shown: Vec<Point> = points.iter().filter_map(|&p| editor.shown(p)).collect();
        let _wrap = ui.push_text_wrap_pos(0.0);
        if let [only] = shown.as_slice() {
            ui.text(format!(
                "Point {} at {} (x, y up, z)",
                points[0],
                units_text(*only)
            ));
        } else if let Some(middle) = handle::centre(&shown) {
            ui.text(format!(
                "{} points, handle at {}",
                points.len(),
                units_text(middle)
            ));
        }
        let followers = editor.followers();
        if followers.is_empty() {
            ui.text_disabled("No other face uses these points.");
        } else {
            let list: Vec<String> = followers
                .iter()
                .take(MOST_LISTED)
                .map(u32::to_string)
                .collect();
            ui.text_colored(
                FOLLOWS,
                format!(
                    "{} other face(s) share these points and move with them (orange): {}{}",
                    followers.len(),
                    list.join(", "),
                    if followers.len() > MOST_LISTED {
                        ", ..."
                    } else {
                        ""
                    }
                ),
            );
        }
    }
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if ui.input_float("Step (units)", &mut editor.step) {
        editor.step = editor.step.max(SMALLEST_STEP);
    }
    ui.same_line();
    ui.checkbox("Snap drags to the step", &mut editor.snap);
    let _off = ui.begin_disabled_with_cond(points.is_empty());
    for (name, direction) in [
        ("x-", [-1, 0, 0]),
        ("x+", [1, 0, 0]),
        ("y-", [0, -1, 0]),
        ("y+", [0, 1, 0]),
        ("z-", [0, 0, -1]),
        ("z+", [0, 0, 1]),
    ] {
        if ui.button(name) {
            nudge(editor, direction, ui.io().key_shift());
        }
        ui.same_line();
    }
    ui.text("nudge");
}

/// The window.
fn window(ui: &Ui, editor: &mut Editor) {
    let scale = ui.current_font_size() / 13.0;
    let height = ui.io().display_size()[1] * TALL;
    ui.window("Stage editor")
        .size([WIDTH * scale, height], Condition::FirstUseEver)
        .position([20.0, 20.0], Condition::FirstUseEver)
        .bg_alpha(0.7)
        .build(|| {
            ui.text(format!(
                "Stage {} - {} face(s) taken away, {} point(s) moved",
                editor.stage,
                editor.session.list().removed.len(),
                editor.session.list().moved.len()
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
            move_tool(ui, editor);
            ui.separator();
            ui.checkbox("Show the faces taken away", &mut editor.show_ghosts);
            if ui.button("Camera behind the car (C)") {
                editor.behind_car = true;
            }
            if editor.pad_seen {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text_disabled(
                    "Pad: A pick, B take away / put back, X next face, Y faces / corner, shoulders undo / redo, \
                     D-pad and stick presses nudge, Start saves, Back and Start close.",
                );
            }
            if ui.collapsing_header("Keys and gamepad", TreeNodeFlags::empty()) {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text(format!(
                    "Fly: W A S D, Q down, E up, Shift faster; the right mouse button turns. Speed {} units/s ([ ]).",
                    SPEEDS[editor.speed]
                ));
                ui.text(
                    "Move: drag a handle axis, or nudge by the step with the arrow keys (x, z) and Page Up / Down (y), \
                     Shift for ten steps. Shift+click adds a face to the selection.",
                );
                ui.text(
                    "Gamepad: the left stick flies, the right stick turns, the triggers go down / up, A picks at the cross, \
                     B takes away, X next face, Y faces / corner, the shoulders undo / redo, the D-pad nudges x / z, \
                     the stick presses y, Back the speed, Start saves, Back and Start together close.",
                );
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
