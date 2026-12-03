//! The editor's panel and what it draws over the scene, with the debug UI's toolkit: what the
//! face under the cursor is, the buttons that take it away and put it back, undo and redo, the
//! save, the tools (move, new face, new wall), the textures of the stage; the picked face's outline
//! and the faint wireframes of the faces taken away, the faces that follow a move, the move handle,
//! the corners picked for what is new. Mouse: a click picks (Shift adds a face to the selection), a drag draws a box that chooses the faces or
//! corners inside it (Shift adds, Ctrl takes away) or,
//! with the new-face and wall tools, picks a corner; the handle's axes drag, the right button held
//! turns the camera.

use super::save;
use super::state::{
    self, Boxing, Drag, Editor, Grab, MOST_WIRE, Mode, NewKind, SPEEDS, StageTarget, Target, Tool,
};
use crate::owners::Owners;
use dear_imgui_rs::{Condition, MouseButton, TreeNodeFlags, Ui};
use rc2k_core::race::faces::BYTE_TEXTURES;
use rc2k_core::stage_edit::build::{self, Corner, Plan};
use rc2k_core::stage_edit::check::texture_problem;
use rc2k_core::stage_edit::describe::surface_name;
use rc2k_core::stage_edit::edits::can_remove;
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::{FaceBytes, Point, UNIT, is_drawn};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::pick::{Ray, pick};
use rc2k_core::stage_edit::selection::Combine;
use rc2k_core::stage_edit::session::Changed;
use rc2k_core::stage_edit::view::Projection;
use std::time::Instant;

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

/// How near, in units, a place picked for a new corner must be to a point the stage has to join it.
const SNAP_REACH: f64 = 1.0;

/// The rows the texture list shows without scrolling.
const TEXTURE_ROWS: f32 = 7.0;

/// The smallest step the panel's field takes, in units.
const SMALLEST_STEP: f32 = 0.001;

pub(super) const PICKED: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const FOLLOWS: [f32; 4] = [1.0, 0.55, 0.1, 0.9];
const AXIS_COLOURS: [[f32; 4]; 3] = [
    [1.0, 0.25, 0.25, 1.0],
    [0.3, 1.0, 0.3, 1.0],
    [0.35, 0.55, 1.0, 1.0],
];
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];
const REFUSED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
const STATUS: [f32; 4] = [0.75, 0.95, 0.8, 1.0];
const CORNER: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub(super) const CORNER_CHOSEN: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const NEW: [f32; 4] = [0.4, 1.0, 0.5, 0.9];
const WIRE: [f32; 4] = [0.85, 0.85, 0.85, 0.55];
const GAP: [f32; 4] = [1.0, 0.1, 0.1, 1.0];
const GHOST: [f32; 4] = [0.5, 0.8, 1.0, 0.35];
const GHOST_PICKED: [f32; 4] = [0.5, 0.9, 1.0, 1.0];

/// What a step did, said in a line.
fn said(editor: &mut Editor, did: Option<Changed>, nothing: &str) {
    if did.is_some() {
        editor.last_edit = Instant::now();
        editor.check_structure = true;
        editor.nearby_stale = true;
    }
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
            editor.touched.extend(points.iter().copied());
            editor.message = format!(
                "{} point(s) moved ({} other face(s) follow)",
                points.len(),
                editor.followers().len()
            );
        }
        Some(Changed::Structure) => {
            // Faces were added or deleted: their numbers may have changed, so what was picked is let go.
            editor.users = editor.image.point_users();
            editor.scene_stale = true;
            editor.points_stale = true;
            editor.hits.clear();
            editor.picked = 0;
            editor.selected.clear();
            editor.corners.clear();
            editor.merge_picks.clear();
            editor.message = format!(
                "{} face(s) and {} point(s) added so far",
                editor.session.list().added_faces.len(),
                editor.session.list().added_points.len()
            );
        }
        Some(Changed::Looks(faces)) => {
            editor.looks_dirty.extend(faces.iter().copied());
            editor.message = format!("{} face(s) look different", faces.len());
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
        editor.message = "only drawn faces and objects are taken away".to_owned();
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

/// The edits saved into the mod named in the panel: the edit list of a stage of the game, or the
/// whole course of a stage of the mod's.
pub(super) fn save_now(editor: &mut Editor) -> bool {
    let saved = match &editor.target {
        Target::Edits => save_edits(editor),
        Target::Stage(stage) => {
            let (name, display) = (stage.name.clone(), stage.display.clone());
            save_stage(editor, &name, &display, false)
        }
    };
    let worked = saved.is_ok();
    editor.message = match saved {
        Ok(done) => done,
        Err(why) => format!("not saved: {why}"),
    };
    crate::program_log::log(&format!("editor: {}", editor.message));
    worked
}

/// The edit list saved: without the points no added face uses, with every texture it names in the
/// stage's table.
fn save_edits(editor: &mut Editor) -> Result<String, String> {
    let list = editor.session.list().without_unused_points();
    list.check_textures(&editor.base_table)
        .map_err(|e| {
            format!(
                "{} (an edit list names the textures of the stage's own table: a stage of a mod can have more)",
                e.0
            )
        })?;
    let done = save::save(&list, &editor.mod_id)?;
    editor.session.saved();
    Ok(done)
}

/// The course file the editor's image makes: the faces taken away left out, in the plain format
/// when the textures fit a byte and in the extended one when they do not.
pub(super) fn course_file(editor: &Editor) -> Result<Vec<u8>, String> {
    let removed = &editor.session.list().removed;
    editor
        .image
        .pack_keeping_file(
            |n, _| !removed.contains_key(&(n as u32)),
            &editor.extras_to_save(),
            false,
        )
        .map(|packed| packed.file)
        .map_err(|e| e.0)
}

/// The stage `name` saved into the mod named in the panel, as its whole course; the editor then
/// goes on from the file saved (`run`'s rebase). `new`: the stage must not be in the mod yet.
pub(super) fn save_stage(
    editor: &mut Editor,
    name: &str,
    display: &str,
    new: bool,
) -> Result<String, String> {
    if let Some(why) = texture_problem(&editor.image, &editor.texture_table()) {
        return Err(why);
    }
    let file = course_file(editor)?;
    put_stage(editor, name, display, file, new)
}

/// The course `file` saved as the stage `name` of the mod named in the panel, the editor going on
/// from it.
pub(super) fn put_stage(
    editor: &mut Editor,
    name: &str,
    display: &str,
    file: Vec<u8>,
    new: bool,
) -> Result<String, String> {
    let done = save::save_stage(&editor.mod_id, name, display, editor.stage, &file, new)?;
    editor.target = Target::Stage(StageTarget {
        name: name.to_owned(),
        display: display.to_owned(),
    });
    editor.rebase = Some(file);
    editor.keep_message = true;
    Ok(done)
}

/// The next face the last click met, farther along its line of sight.
pub(super) fn next_hit(editor: &mut Editor) {
    if !editor.hits.is_empty() {
        editor.picked = (editor.picked + 1) % editor.hits.len();
        editor.selected = editor.picked_face().into_iter().collect();
        editor.corners.clear();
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
    editor.corners.clear();
    editor.merge_picks.clear();
    editor.message = match editor.mode {
        Mode::Faces => "picking faces (Tab for corners)".to_owned(),
        Mode::Corner => {
            "picking corners: click the first, then the second (Ctrl+J merges them; Tab for faces)"
                .to_owned()
        }
    };
}

/// A drag that is not finished is given up.
pub(super) fn cancel_drag(editor: &mut Editor) {
    if editor.drag.take().is_some() {
        editor.points_stale = true;
        editor.message = "move cancelled".to_owned();
    }
}

/// The view of the last frame, as the screen's pixels turned into the window's.
pub(super) struct Screen {
    pub(super) projection: Projection,
    /// The window's pixels for one of the game screen's.
    pub(super) scale: [f32; 2],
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

    pub(super) fn on_window(&self, p: Point) -> Option<[f32; 2]> {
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
        editor.refuse("not picked: the view cannot be turned back into a place on the ground");
        return;
    };
    let mut hits = pick(&editor.image, &ray, |_| true);
    hits.truncate(MOST_HITS);
    editor.picked = 0;
    editor.message = if hits.is_empty() {
        "nothing there".to_owned()
    } else {
        format!("{} face(s) under the cursor (N for the next)", hits.len())
    };
    editor.hits = hits;
    editor.corners.clear();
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
    if let Some(point) = found {
        editor.choose_corner(point);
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

/// The wireframe of the faces round the camera and the gaps among them in red.
fn draw_nearby(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(nearby) = &editor.nearby else {
        return;
    };
    let list = ui.get_foreground_draw_list();
    if editor.wireframe {
        for &n in nearby
            .wire
            .iter()
            .filter(|n| !editor.view_hidden.contains(n))
            .take(MOST_WIRE)
        {
            let Some(bytes) = editor.image.faces.get(n as usize) else {
                continue;
            };
            let mut corners = editor.shown_corners(bytes);
            if corners.len() == 4 {
                corners.swap(2, 3);
            }
            let at: Vec<Option<[f32; 2]>> = corners.iter().map(|&p| screen.on_window(p)).collect();
            for k in 0..at.len() {
                if let (Some(a), Some(b)) = (at[k], at[(k + 1) % at.len()]) {
                    list.add_line(a, b, WIRE).build();
                }
            }
        }
    }
    if editor.show_gaps {
        let fixed = |m: [f64; 3]| -> Point { m.map(|v| (v * f64::from(UNIT)) as i32) };
        for g in &nearby.gaps {
            if let (Some(a), Some(b)) = (
                screen.on_window(fixed(g.from)),
                screen.on_window(fixed(g.to)),
            ) {
                list.add_line(a, b, GAP).thickness(3.0).build();
            }
        }
    }
}

/// The overlay: the faces taken away as ghosts, the selection outlined, the faces that follow a
/// move, the corners, the handle, the pad's cursor.
fn overlay(ui: &Ui, screen: &Screen, editor: &Editor) {
    let picked = editor.picked_face();
    draw_nearby(ui, screen, editor);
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
    // The faces added that the scene does not show yet.
    for face in editor.session.base().faces..editor.image.faces.len() as u32 {
        if editor.scene_face(face).is_none()
            && let Some(bytes) = editor.image.faces.get(face as usize)
        {
            outline(ui, screen, editor, bytes, NEW);
        }
    }
    let picks = |ui: &Ui, places: &[Point], closed: bool| {
        let list = ui.get_foreground_draw_list();
        let r = ui.current_font_size() * 0.4;
        let at: Vec<Option<[f32; 2]>> = places.iter().map(|&p| screen.on_window(p)).collect();
        for k in 1..at.len() {
            if let (Some(a), Some(b)) = (at[k - 1], at[k]) {
                list.add_line(a, b, NEW).thickness(2.0).build();
            }
        }
        if closed
            && at.len() > 2
            && let (Some(a), Some(b)) = (at[at.len() - 1], at[0])
        {
            list.add_line(a, b, NEW).thickness(1.0).build();
        }
        for p in at.into_iter().flatten() {
            list.add_circle(p, r, NEW).filled(true).build();
        }
    };
    if !editor.new_corners.is_empty() {
        let places: Vec<Point> = editor
            .new_corners
            .iter()
            .filter_map(|c| match c {
                Corner::New(p) => Some(*p),
                Corner::Point(n) => editor.shown(*n),
            })
            .collect();
        picks(ui, &places, true);
    }
    if !editor.wall_run.is_empty() {
        let places: Vec<Point> = editor
            .wall_run
            .iter()
            .filter_map(|&n| editor.shown(n))
            .collect();
        picks(ui, &places, false);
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
                let colour = if editor.corners.contains(&p) {
                    CORNER_CHOSEN
                } else {
                    CORNER
                };
                list.add_rect([at[0] - r, at[1] - r], [at[0] + r, at[1] + r], colour)
                    .filled(editor.corners.contains(&p))
                    .thickness(2.0)
                    .build();
            }
        }
    }
    if editor.tool == Tool::Move
        && let Some(view) = handle_view(screen, editor)
    {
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

/// The game's screen place of a place in the window's pixels.
fn game_place(screen: &Screen, at: [f32; 2]) -> [f64; 2] {
    [
        f64::from(at[0] / screen.scale[0]),
        f64::from(at[1] / screen.scale[1]),
    ]
}

/// A click in the corner-picking mode: the face under the mouse is picked and its corner nearest the
/// mouse is the corner chosen; it is also the first or the second of the two corners to merge (a
/// third click starts again).
fn pick_merge_corner(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    pick_at(editor, &screen.projection, game_place(screen, at), false);
    let Some(face) = editor.picked_face() else {
        editor.refuse("not picked: no face there, click the ground or a wall");
        return;
    };
    let nearest = editor
        .image
        .faces
        .get(face as usize)
        .map(|f| editor.image.face_points(f))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            let on = screen.on_window(editor.shown(p)?)?;
            let d = (on[0] - at[0]).powi(2) + (on[1] - at[1]).powi(2);
            Some((p, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((point, _)) = nearest else {
        editor.refuse("not picked: that face has no corner in view");
        return;
    };
    editor.choose_corner(point);
    if editor.merge_picks.len() >= 2 {
        editor.merge_picks.clear();
    }
    editor
        .merge_picks
        .push(rc2k_core::stage_edit::weld::Corner { face, point });
    editor.refusal = None;
    editor.message = match editor.merge_picks.len() {
        1 => format!("corner 1: point {point} of face {face}; click the second corner"),
        _ => format!("corner 2: point {point} of face {face}; Ctrl+J merges the two"),
    };
}

/// The merge menu's choice made: the two corners go to the merged place, one step of the session.
fn apply_merge(editor: &mut Editor, at: rc2k_core::stage_edit::weld::Place) {
    let [first, second] = editor.merge_picks[..] else {
        editor.refuse("not merged: pick two corners first (Tab for corners, click the first, then the second)");
        return;
    };
    let (here, there) = (
        editor.image.points.get(first.point as usize).copied(),
        editor.image.points.get(second.point as usize).copied(),
    );
    if here.zip(there).is_some_and(|(a, b)| {
        !rc2k_core::stage_edit::selection::coincident(
            &[a],
            b,
            rc2k_core::stage_edit::selection::COINCIDENT,
        )
        .is_empty()
    }) {
        editor.refuse("not merged: the two corners are at one place already");
        return;
    }
    // Points kept apart at one corner's place go with it: a place counts once.
    let did = rc2k_core::stage_edit::weld::plan(&editor.image, first, second, at)
        .map(|moves| rc2k_core::stage_edit::selection::with_coincident(&editor.image.points, moves))
        .and_then(|moves| editor.session.move_points(&mut editor.image, &moves));
    match did {
        Ok(changed) => {
            said(editor, Some(changed), "");
            editor.merge_picks.clear();
            editor.corners.clear();
            editor.refusal = None;
            editor.message = format!(
                "merged points {} and {}: {}",
                first.point,
                second.point,
                at.name()
            );
        }
        Err(why) => editor.refuse(format!("not merged: {why}")),
    }
}

/// G: the selection (the corner or the faces) grabbed at the mouse.
fn begin_grab(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let points: Vec<(u32, Point)> = editor
        .moving_points()
        .into_iter()
        .filter_map(|p| Some((p, *editor.image.points.get(p as usize)?)))
        .collect();
    let places: Vec<Point> = points.iter().map(|(_, at)| *at).collect();
    let Some(middle) = handle::centre(&places) else {
        editor.refuse("nothing to grab: pick a face (or, picking corners, a corner) first");
        return;
    };
    let origin = handle::in_units(middle);
    let normal = super::run::forward(&editor.camera);
    let start = screen
        .projection
        .ray(game_place(screen, at))
        .and_then(|ray| handle::on_plane(&ray, origin, normal));
    let Some(start) = start else {
        editor.refuse("cannot grab: the selection is behind the view");
        return;
    };
    editor.grab = Some(Grab {
        points,
        origin,
        normal,
        start,
        lock: None,
        offset: [0.0; 3],
    });
    editor.message =
        "grab: move the mouse; X, Y, Z lock an axis; a click or Enter keeps it, Escape or a right click cancels"
            .to_owned();
}

/// The grab followed to the mouse.
fn follow_grab(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let Some(grab) = editor.grab.as_mut() else {
        return;
    };
    let hit = screen
        .projection
        .ray(game_place(screen, at))
        .and_then(|ray| handle::on_plane(&ray, grab.origin, grab.normal));
    if let Some(hit) = hit {
        grab.offset = handle::grab_offset(grab.start, hit, grab.lock);
        editor.points_stale = true;
    }
}

/// The grab kept: the move is a step of the session.
fn keep_grab(editor: &mut Editor) {
    let Some(grab) = editor.grab.take() else {
        return;
    };
    editor.points_stale = true;
    let points: Vec<u32> = grab.points.iter().map(|(p, _)| *p).collect();
    let delta: Point = grab.offset.map(handle::to_fixed);
    if delta == [0; 3] {
        editor.message = "not moved".to_owned();
        return;
    }
    match editor.session.translate(&mut editor.image, &points, delta) {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.refuse(format!("not moved: {why}")),
    }
}

/// H hides the picked faces from view (it edits nothing), Alt+H shows them again.
fn hide_faces(editor: &mut Editor, hide: bool) {
    if hide {
        let faces: Vec<u32> = editor
            .selected
            .iter()
            .copied()
            .chain(editor.picked_face())
            .collect();
        if faces.is_empty() {
            editor.refuse("nothing to hide: pick a face first");
            return;
        }
        editor.view_hidden.extend(faces.iter().copied());
        editor.message = format!(
            "{} face(s) hidden from view (Alt+H shows them)",
            faces.len()
        );
    } else {
        editor.message = format!("{} face(s) shown again", editor.view_hidden.len());
        editor.view_hidden.clear();
    }
    editor.scene_stale = true;
}

/// What the editor's keys asked for (G grab, X Y Z, Enter, H, Ctrl+J), done where the mouse and the view are.
fn blender_keys(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let asks = std::mem::take(&mut editor.asks);
    if let Some(axis) = asks.lock
        && let Some(grab) = editor.grab.as_mut()
    {
        // The same key again lets the lock go.
        grab.lock = (grab.lock != Some(axis)).then_some(axis);
        follow_grab(editor, screen, ui.mouse_pos());
    }
    if asks.keep {
        keep_grab(editor);
    }
    if asks.grab {
        begin_grab(editor, screen, ui.mouse_pos());
    }
    if let Some(hide) = asks.hide {
        hide_faces(editor, hide);
    }
    if asks.merge {
        if editor.merge_picks.len() == 2 {
            editor.merge_ask = true;
        } else {
            editor.refuse("not merged: pick two corners first (Tab for corners, click the first, then the second)");
        }
    }
}

/// The merge menu (Ctrl+J), at the mouse: where the merged corner goes. Escape or a click outside closes it.
fn merge_menu(ui: &Ui, editor: &mut Editor) {
    const MENU: &str = "merge corners";
    if std::mem::take(&mut editor.merge_ask) {
        ui.open_popup(MENU);
    }
    let mut chosen = None;
    ui.popup(MENU, || {
        for place in rc2k_core::stage_edit::weld::Place::ALL {
            if ui.selectable(place.name()) {
                chosen = Some(place);
            }
        }
    });
    editor.merge_open = ui.is_popup_open(MENU);
    if let Some(place) = chosen {
        apply_merge(editor, place);
    }
}

/// The mode of picking and the corners picked to merge, drawn over the scene.
fn picking_marks(ui: &Ui, screen: &Screen, editor: &Editor) {
    let list = ui.get_foreground_draw_list();
    let size = ui.current_font_size();
    let [w, _] = ui.io().display_size();
    list.add_text(
        [w - size * 22.0, size * 0.5],
        STATUS,
        match editor.mode {
            Mode::Faces => "Picking: faces (Tab for corners)",
            Mode::Corner => "Picking: corners (Tab for faces)",
        },
    );
    for (n, pick) in editor.merge_picks.iter().enumerate() {
        let Some(at) = editor.shown(pick.point).and_then(|p| screen.on_window(p)) else {
            continue;
        };
        list.add_circle(at, size * 0.7, CORNER_CHOSEN)
            .thickness(2.0)
            .build();
        list.add_text(
            [at[0] + size * 0.8, at[1] - size * 0.8],
            CORNER_CHOSEN,
            (n + 1).to_string(),
        );
    }
}

/// The mouse's work on the handle, the camera and the picking.
fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let at = ui.mouse_pos();
    if editor.grab.is_some() {
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.cancel_grab();
        } else if ui.is_mouse_clicked(MouseButton::Left) {
            keep_grab(editor);
        } else {
            follow_grab(editor, screen, at);
        }
        return;
    }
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
    if let Some(begun) = editor.boxing {
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.boxing = None;
            editor.message = "box cancelled".to_owned();
        } else if !ui.is_mouse_down(MouseButton::Left) {
            editor.boxing = None;
            let moved = (at[0] - begun.from[0])
                .abs()
                .max((at[1] - begun.from[1]).abs());
            if moved < super::boxsel::LEAST_BOX {
                // Hardly moved: a click where it began.
                if editor.mode == Mode::Corner {
                    pick_merge_corner(editor, screen, begun.from);
                } else {
                    click(editor, screen, begun.from, begun.combine == Combine::Add);
                }
            } else {
                super::boxsel::finish(editor, screen, begun.from, at, begun.combine);
            }
        }
        return;
    }
    if ui.io().want_capture_mouse() {
        return;
    }
    // The wheel moves the camera along the view, a step a notch (a notch comes over several frames).
    let notches = rc2k_core::stage_edit::wheel::steps(&mut editor.wheel_sum, ui.io().mouse_wheel());
    if notches != 0 && editor.map.is_none() {
        let by = rc2k_core::stage_edit::wheel::dolly(
            super::run::forward(&editor.camera),
            SPEEDS[editor.speed],
            notches,
        );
        for k in 0..3 {
            editor.camera.place[k] += by[k];
        }
    }
    if ui.is_mouse_down(MouseButton::Right) {
        let [dx, dy] = ui.io().mouse_delta();
        editor.camera.yaw += f64::from(dx) * LOOK;
        editor.camera.pitch -= f64::from(dy) * LOOK;
    }
    if ui.is_mouse_clicked(MouseButton::Left) {
        let reach = GRAB * ui.current_font_size() / 13.0;
        if editor.tool != Tool::Move {
            let game = [
                f64::from(at[0] / screen.scale[0]),
                f64::from(at[1] / screen.scale[1]),
            ];
            add_corner(editor, &screen.projection, game);
            return;
        }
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
        // A click or a box: which, the release says.
        editor.boxing = Some(Boxing {
            from: at,
            combine: Combine::of_keys(ui.io().key_shift(), ui.io().key_ctrl()),
        });
    }
}

/// The place on a line of sight `distance` along it, in the points' fixed point.
fn along(ray: &Ray, distance: f64) -> Point {
    std::array::from_fn(|k| {
        ((ray.origin[k] + ray.direction[k] * distance) * f64::from(UNIT)).round() as i32
    })
}

/// A corner picked for what is new: the drawn face under a place of the game's screen (not one taken
/// away) gives the place; a wall's takes the face's nearest corner point, a face's joins a point the
/// stage has within reach or makes a new one.
pub(super) fn add_corner(
    editor: &mut Editor,
    projection: &rc2k_core::stage_edit::view::Projection,
    game: [f64; 2],
) {
    let Some(ray) = projection.ray(game) else {
        editor.refuse("not picked: the view cannot be turned back into a place on the ground");
        return;
    };
    let hits = pick(&editor.image, &ray, |f| {
        !editor.session.is_removed(f) && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    });
    let Some(hit) = hits.first() else {
        editor.refuse("not picked: no face there, click the ground or a wall");
        return;
    };
    let at = along(&ray, hit.distance);
    if editor.tool == Tool::Wall {
        let nearest = editor
            .image
            .faces
            .get(hit.face as usize)
            .map(|f| editor.image.face_points(f))
            .unwrap_or_default()
            .into_iter()
            .min_by_key(|&p| {
                let q = editor.image.points[p as usize];
                (0..3)
                    .map(|k| {
                        let d = i128::from(q[k]) - i128::from(at[k]);
                        d * d
                    })
                    .sum::<i128>()
            });
        match nearest {
            Some(p) if editor.wall_run.last() == Some(&p) => {
                editor.refuse(format!(
                    "not picked: point {p} is the wall's last point already, click another place"
                ));
            }
            Some(p) => {
                editor.wall_run.push(p);
                editor.refusal = None;
                editor.message = format!(
                    "point {p} added to the wall ({} points); click the next, or make the wall",
                    editor.wall_run.len()
                );
            }
            None => editor.refuse("not picked: that face has no point to run a wall along"),
        }
    } else {
        let reach = (SNAP_REACH * f64::from(UNIT)) as i32;
        let corner =
            build::nearest_point(&editor.image, at, reach).map_or(Corner::New(at), Corner::Point);
        pick_corner(editor, corner, reach);
    }
}

/// Where a corner picked for a new face lies.
fn corner_place(editor: &Editor, corner: Corner) -> Option<Point> {
    match corner {
        Corner::New(p) => Some(p),
        Corner::Point(n) => editor.shown(n),
    }
}

/// Whether two corners are the same place, within the reach a pick joins a point by.
fn same_corner(editor: &Editor, a: Corner, b: Corner, reach: i32) -> bool {
    if a == b {
        return true;
    }
    let (Some(a), Some(b)) = (corner_place(editor, a), corner_place(editor, b)) else {
        return false;
    };
    let square: i128 = (0..3)
        .map(|k| {
            let d = i128::from(a[k]) - i128::from(b[k]);
            d * d
        })
        .sum();
    square <= i128::from(reach) * i128::from(reach)
}

/// A corner picked for the new face: it joins the corners, unless it is the first one again (the
/// face is then closed and made, from three corners or four), or one that is in the face already
/// (refused, with the reason).
fn pick_corner(editor: &mut Editor, corner: Corner, reach: i32) {
    let count = editor.new_corners.len();
    if count >= 3 && same_corner(editor, editor.new_corners[0], corner, reach) {
        make_new(editor);
        return;
    }
    if let Some(at) =
        (0..count).find(|&k| same_corner(editor, editor.new_corners[k], corner, reach))
    {
        editor.refuse(format!(
            "not picked: that is corner {} already, click another place{}",
            at + 1,
            if count >= 3 {
                " (or the first corner again to close the face)"
            } else {
                ""
            }
        ));
        return;
    }
    if count >= 4 {
        editor.refuse(
            "not picked: a face has four corners at most: click the first corner to close it, or clear the corners",
        );
        return;
    }
    editor.refusal = None;
    editor.message = match corner {
        Corner::Point(p) => format!("corner {}: the stage's point {p}", count + 1),
        Corner::New(p) => format!("corner {}: a new point at {}", count + 1, units_text(p)),
    };
    editor.message.push_str(match count + 1 {
        1 | 2 => "; click the next corner",
        3 => "; click the first corner again to close a triangle, or a fourth corner",
        _ => "; click the first corner again to close the face",
    });
    editor.new_corners.push(corner);
}

/// What the new face or wall is made as, or why it cannot be.
fn new_look(editor: &mut Editor) -> Option<Look> {
    if editor.new_look.texture == 0 {
        editor.refuse(
            "not made: choose a texture for what is new first (the Textures list, or \"Copy the picked face's look\")",
        );
        return None;
    }
    Some(editor.new_look)
}

/// A plan added to the course as one step; what it made is selected.
fn apply_plan(editor: &mut Editor, plan: &Plan, what: &str) {
    let before = editor.image.faces.len();
    match editor
        .session
        .add_with_looks(&mut editor.image, &plan.points, &plan.faces, &plan.looks)
    {
        Ok(changed) => {
            editor
                .looks_dirty
                .extend(plan.looks.iter().map(|(f, _)| *f));
            said(editor, Some(changed), "");
            editor.selected = (before as u32..editor.image.faces.len() as u32).collect();
            editor.new_corners.clear();
            editor.wall_run.clear();
            editor.refusal = None;
            let notes = if plan.notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", plan.notes.join("; "))
            };
            editor.message = format!(
                "{what}: {} face(s), {} new point(s), {} ground face(s) made solid{notes}",
                plan.faces.len(),
                plan.points.len(),
                plan.looks.len()
            );
        }
        Err(why) => editor.refuse(format!("not added: {why}")),
    }
}

/// The new face made of the corners picked, or the new wall of the points picked (whichever tool is up).
pub(super) fn make_new(editor: &mut Editor) {
    match editor.tool {
        Tool::Move => editor.refuse("nothing made: pick the New face or the New wall tool first"),
        Tool::Face => {
            let count = editor.new_corners.len();
            if !(3..=4).contains(&count) {
                editor.refuse(format!(
                    "not made: a face needs three or four corners, {count} picked: click the ground for each corner"
                ));
                return;
            }
            let Some(look) = new_look(editor) else {
                return;
            };
            // The face the corners are picked on first lends its lights.
            let like = editor
                .selected
                .iter()
                .next()
                .and_then(|&f| editor.image.faces.get(f as usize))
                .filter(|f| is_drawn(f))
                .copied();
            match build::ground_face(&editor.image, &editor.new_corners, look, like.as_ref()) {
                Ok(plan) => apply_plan(editor, &plan, "a face added"),
                Err(why) => editor.refuse(format!("not added: {why}")),
            }
        }
        Tool::Wall => {
            let count = editor.wall_run.len();
            if count < 2 {
                editor.refuse(format!(
                    "not made: a wall needs two points at least, {count} picked: click the ground along the wall"
                ));
                return;
            }
            let Some(look) = new_look(editor) else {
                return;
            };
            match build::wall(
                &editor.image,
                &editor.users,
                &editor.wall_run,
                f64::from(editor.wall_height),
                look,
                editor.wall_solid,
            ) {
                Ok(plan) => apply_plan(editor, &plan, "a wall added"),
                Err(why) => editor.refuse(format!("not added: {why}")),
            }
        }
    }
}

/// The faces selected that a look can be changed on (drawn, there).
fn looks_to_change(editor: &Editor) -> Vec<u32> {
    editor
        .selected
        .iter()
        .copied()
        .filter(|&f| {
            !editor.session.is_removed(f)
                && editor.image.faces.get(f as usize).is_some_and(is_drawn)
        })
        .collect()
}

/// The texture put on the selected faces.
fn retexture_selected(editor: &mut Editor, texture: u16) {
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.message = "select a drawn face first".to_owned();
        return;
    }
    match editor
        .session
        .change_looks(&mut editor.image, &faces, |l| l.with_texture(texture))
    {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not changed: {why}"),
    }
}

/// The surfaces the stage's textures have, once each in order.
fn stage_surfaces(editor: &Editor) -> Vec<u8> {
    let mut kinds: Vec<u8> = editor
        .textures
        .iter()
        .flat_map(|t| t.surfaces.iter().copied())
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

/// The surfaces as words.
fn surface_words(kinds: &[u8]) -> String {
    if kinds.is_empty() {
        "unknown".to_owned()
    } else {
        kinds
            .iter()
            .map(|&k| surface_name(k))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The texture picker: the textures the stage's faces use, filtered by surface (a face's surface is the
/// one its texture has, so a surface is chosen by choosing a texture of it).
fn textures_ui(ui: &Ui, editor: &mut Editor) {
    let kinds = stage_surfaces(editor);
    let mut names: Vec<String> = vec!["every surface".to_owned()];
    names.extend(kinds.iter().map(|&k| surface_name(k).to_owned()));
    let mut at = editor
        .surface_filter
        .and_then(|k| kinds.iter().position(|&x| x == k))
        .map_or(0, |p| p + 1);
    ui.set_next_item_width(ui.current_font_size() * 9.0);
    if ui.combo_simple_string("Surface", &mut at, &names) {
        editor.surface_filter = at.checked_sub(1).map(|p| kinds[p]);
    }
    let shown: Vec<_> = editor
        .textures
        .iter()
        .filter(|t| {
            editor
                .surface_filter
                .is_none_or(|k| t.surfaces.contains(&k))
        })
        .cloned()
        .collect();
    ui.child_window("textures")
        .size([0.0, ui.text_line_height_with_spacing() * TEXTURE_ROWS])
        .border(true)
        .build(ui, || {
            for t in &shown {
                let label = format!(
                    "texture {}: {}, {} face(s)##texture{}",
                    t.texture,
                    surface_words(&t.surfaces),
                    t.faces,
                    t.texture
                );
                if ui
                    .selectable_config(&label)
                    .selected(editor.chosen_texture == Some(t.texture))
                    .build()
                {
                    editor.chosen_texture = Some(t.texture);
                }
            }
        });
    let chosen = editor.chosen_texture;
    let selected = looks_to_change(editor).len();
    {
        let _off = ui.begin_disabled_with_cond(chosen.is_none() || selected == 0);
        if ui.button(format!("Put on the {selected} selected face(s)"))
            && let Some(t) = chosen
        {
            retexture_selected(editor, t);
        }
    }
    ui.same_line();
    {
        let _off = ui.begin_disabled_with_cond(chosen.is_none());
        if ui.button("Use for new faces")
            && let Some(t) = chosen
        {
            editor.new_look.texture = t;
        }
        ui.same_line();
        if ui.button("Show a face with it") {
            editor.look_at = chosen
                .and_then(|t| editor.textures.iter().find(|e| e.texture == t))
                .map(|e| e.example);
        }
    }
    ui.separator();
    ui.text(format!(
        "{} texture(s) in the stage's table ({} past the first {BYTE_TEXTURES})",
        editor.texture_table().iter().filter(|&&k| k != 0).count(),
        editor.extras.textures.len()
    ));
    ui.set_next_item_width(ui.current_font_size() * 5.0);
    ui.input_int("Add: stage", &mut editor.add_from.0);
    ui.same_line();
    ui.set_next_item_width(ui.current_font_size() * 5.0);
    ui.input_int("texture", &mut editor.add_from.1);
    ui.same_line();
    if ui.button("Add to the stage") {
        let (stage, texture) = editor.add_from;
        editor.add_texture = Some((stage.max(0) as u32, texture.max(0) as u32));
    }
    ui.set_next_item_width(ui.current_font_size() * 14.0);
    ui.input_text("Picture file", &mut editor.picture_path)
        .build();
    ui.same_line();
    {
        let _off = ui.begin_disabled_with_cond(
            editor.chosen_texture.is_none() || !matches!(editor.target, Target::Stage(_)),
        );
        if ui.button("Add it as a texture") {
            editor.add_picture = Some(editor.picture_path.clone());
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(
        "Your own picture (a PCX or PNG, at most 256 x 256, named as given or inside the mod's folder) \
         becomes a texture of a stage of the mod, with the surface of the texture chosen in the list. \
         A face's surface (tarmac, gravel, grass ...) is the one its texture has: put another texture on it to \
         change it. The scene shows a new texture at once. A stage of a mod may have more than 256 textures \
         (it is then saved in the extended course format): add one from another stage's table, then put it on \
         faces.",
    );
}

/// What new faces look like, and the buttons that set it.
fn new_look_ui(ui: &Ui, editor: &mut Editor) {
    let look = editor.new_look;
    let surfaces = editor
        .textures
        .iter()
        .find(|t| t.texture == look.texture)
        .map(|t| surface_words(&t.surfaces));
    let _wrap = ui.push_text_wrap_pos(0.0);
    if look.texture == 0 {
        ui.text_colored(
            WARNING,
            "New faces: no texture chosen yet (open \"Textures of the stage\" and choose one, or copy the picked face's look)",
        );
    } else {
        ui.text(format!(
            "New faces: texture {} ({}), type {}, switches {:#06x}",
            look.texture,
            surfaces.unwrap_or_else(|| "its surface is not known".to_owned()),
            look.kind,
            look.switches
        ));
    }
    let picked = editor
        .picked_face()
        .and_then(|f| editor.image.faces.get(f as usize))
        .filter(|f| is_drawn(f))
        .map(Look::of);
    let _off = ui.begin_disabled_with_cond(picked.is_none());
    if ui.button("Copy the picked face's look")
        && let Some(l) = picked
    {
        editor.new_look = l;
    }
}

/// The new-face tool's part of the window.
fn face_tool(ui: &Ui, editor: &mut Editor) {
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "1. Choose a texture (below). 2. Click the ground for each corner in turn, round the edge. 3. Click the \
             first corner again to close the face (three corners make a triangle), or press Make the face. A corner \
             within a unit of a point the stage has joins it; the first face selected lends its lights.",
        );
    }
    new_look_ui(ui, editor);
    for (k, corner) in editor.new_corners.iter().enumerate() {
        ui.text(match corner {
            Corner::Point(p) => format!("corner {}: point {p}", k + 1),
            Corner::New(p) => format!("corner {}: new, at {}", k + 1, units_text(*p)),
        });
    }
    let count = editor.new_corners.len();
    if ui.button("Make the face") {
        make_new(editor);
    }
    ui.same_line();
    {
        let _off = ui.begin_disabled_with_cond(count == 0);
        if ui.button("Take the last corner back") {
            editor.new_corners.pop();
            editor.refusal = None;
            editor.message = format!("{} corner(s) picked", editor.new_corners.len());
        }
        ui.same_line();
        if ui.button("Clear the corners") {
            editor.new_corners.clear();
            editor.refusal = None;
            editor.message = "the corners are cleared".to_owned();
        }
    }
}

/// The wall tool's part of the window.
fn wall_tool(ui: &Ui, editor: &mut Editor) {
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "1. Choose a texture (below). 2. Click the ground near each point the wall runs along, in order (the \
             nearest corner of the face is taken). 3. Set the height, then press Make the wall. The wall is upright \
             two-sided faces from the points up to the height; solid, it also marks the ground faces on its two sides, \
             so that a car crossing the line meets a wall.",
        );
    }
    new_look_ui(ui, editor);
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if ui.input_float("Height (units)", &mut editor.wall_height) {
        editor.wall_height = editor.wall_height.max(SMALLEST_STEP);
    }
    ui.same_line();
    ui.checkbox("Solid", &mut editor.wall_solid);
    let run: Vec<String> = editor.wall_run.iter().map(u32::to_string).collect();
    ui.text(if run.is_empty() {
        "No points picked yet".to_owned()
    } else {
        format!("Points: {}", run.join(", "))
    });
    let count = editor.wall_run.len();
    if ui.button("Make the wall") {
        make_new(editor);
    }
    ui.same_line();
    let _off = ui.begin_disabled_with_cond(count == 0);
    if ui.button("Take the last point back") {
        editor.wall_run.pop();
        editor.refusal = None;
        editor.message = format!("{} point(s) picked", editor.wall_run.len());
    }
    ui.same_line();
    if ui.button("Clear the points") {
        editor.wall_run.clear();
        editor.refusal = None;
        editor.message = "the points are cleared".to_owned();
    }
}

/// The tools' radio buttons and the part of the window of the tool that is up.
fn tools(ui: &Ui, editor: &mut Editor) {
    ui.text("Tool");
    for (tool, name) in [
        (Tool::Move, "Move"),
        (Tool::Face, "New face"),
        (Tool::Wall, "New wall"),
    ] {
        ui.same_line();
        if ui.radio_button_bool(name, editor.tool == tool) && editor.tool != tool {
            editor.tool = tool;
        }
    }
    match editor.tool {
        Tool::Move => move_tool(ui, editor),
        Tool::Face => face_tool(ui, editor),
        Tool::Wall => wall_tool(ui, editor),
    }
    status_ui(ui, editor);
}

/// What the last action did, or why it was refused: under the tool's buttons, where it is seen.
fn status_ui(ui: &Ui, editor: &Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    // A refusal shows until something else is said (the message then differs from it).
    if let Some(why) = editor
        .refusal
        .as_ref()
        .filter(|why| **why == editor.message)
    {
        ui.text_colored(REFUSED, why);
    } else if !editor.message.is_empty() {
        ui.text_colored(STATUS, &editor.message);
    }
}

/// The stage of a mod: what the editor saves as, and the form for a new stage from the one open.
fn stage_ui(ui: &Ui, editor: &mut Editor) {
    if let Target::Stage(stage) = &editor.target {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(format!(
            "A stage of the mod {}: {} (the game's stage {}). Saving writes its whole course.",
            editor.mod_id, stage.name, editor.stage
        ));
        return;
    }
    if std::mem::take(&mut editor.form.show) {
        ui.set_next_item_open(true);
    }
    if !ui.collapsing_header("New stage of a mod from this one", TreeNodeFlags::empty()) {
        return;
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "Makes a stage in the mod named below (its field is further down), with this stage's texts, map, pictures and \
             settings. It is raced from a rally of the mod (rallies/<name>.toml) once the editor is closed.",
        );
    }
    let mut kind = usize::from(editor.form.kind == NewKind::Copy);
    if ui.combo_simple_string(
        "Made of",
        &mut kind,
        &[
            "Flat ground with a straight road",
            "A copy of this stage as it is now",
        ],
    ) {
        editor.form.kind = if kind == 0 {
            NewKind::Flat
        } else {
            NewKind::Copy
        };
    }
    ui.input_text("Stage name", &mut editor.form.name).build();
    ui.input_text("Shown as", &mut editor.form.display).build();
    if editor.form.kind == NewKind::Flat {
        ui.input_int("Checkpoints of road", &mut editor.form.span);
    }
    if ui.button("Create the stage in the mod") {
        editor.form.create = true;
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
            let chosen = editor.corners.contains(&p);
            if ui.radio_button_bool(format!("corner {} (point {p})##corner{k}", k + 1), chosen) {
                editor.choose_corner(p);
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
/// The steps of "How to": each a short heading and what to do (the wiki's "How to" says the same).
const HOW_TO: [(&str, &str); 10] = [
    (
        "Fly",
        "W A S D fly, E up, Q down, Shift four times faster; the keypad + and - change the speed (it is shown in the keys list below), the mouse wheel moves the camera forward and back along the view; hold the right mouse button and move the mouse to turn. C puts the camera behind the car.",
    ),
    (
        "The whole stage",
        "M (or the button) shows every face of the stage at once from above, with no draw distance: drag to pan, the wheel zooms, the right button turns and tilts, R fits the stage again, M goes back to the camera. Editing waits for the camera.",
    ),
    (
        "Pick",
        "Click a face: the panel says what it is (type, texture, surface). Shift+click adds to the selection, a drag draws a box that chooses every face (or corner) inside it that is not hidden behind others (Shift+drag adds, Ctrl+drag takes away), N picks the next face under the cursor, Tab switches between picking faces and corners.",
    ),
    (
        "Take away",
        "With a face picked press Del (or the button) to take it away, again to put it back. Objects taken away show when the stage is loaded again.",
    ),
    (
        "Move",
        "Drag an axis of the handle, or nudge with the arrow keys (x, z) and Page Up / Down (y); Shift makes ten steps. The move tool's mode picks faces or one corner.",
    ),
    (
        "Add a face or a wall",
        "New face: 1. pick the New face tool. 2. Choose a texture (Textures of the stage, or copy the picked face's look). 3. Click the ground for each corner round the edge. 4. Click the first corner again to close the face (or press Make the face); three corners make a triangle. New wall: 1. pick the New wall tool. 2. Choose a texture and a height. 3. Click the ground along the wall, point after point. 4. Press Make the wall. The line under the buttons says what each click did, or why it was refused. Undo (Ctrl+Z) takes a new face or wall away whole.",
    ),
    (
        "Textures",
        "Under \"Textures of the stage\" choose a texture and put it on the selected faces, or use it for new faces. A stage of a mod may add textures of other stages or of your own pictures.",
    ),
    (
        "Save",
        "Name the mod and press Save (Ctrl+S). The edits go into the mod as an edit list, or, for a stage of the mod's own, as the whole course. The game sees it when the editor is closed.",
    ),
    (
        "New stage",
        "On the advanced page open the list of stages and choose \"new stage\", name it in the form, and create it: flat ground with a straight road, or a copy of the stage it was looked from. It is saved in the mod at once.",
    ),
    (
        "Race it",
        "Close the editor (Esc), switch the mod on in the advanced options and choose the stage (or a rally of the mod) in the stage choice; a new stage is raced like any other.",
    ),
];

/// The collapsible "How to".
fn how_to_ui(ui: &Ui) {
    if !ui.collapsing_header("How to use the editor", TreeNodeFlags::empty()) {
        return;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    for (n, (heading, text)) in HOW_TO.iter().enumerate() {
        ui.text(format!("{}. {heading}: {text}", n + 1));
    }
}

fn window(ui: &Ui, editor: &mut Editor) {
    let scale = ui.current_font_size() / 13.0;
    let height = ui.io().display_size()[1] * TALL;
    ui.window("Stage editor")
        .size([WIDTH * scale, height], Condition::FirstUseEver)
        .position([20.0, 20.0], Condition::FirstUseEver)
        .bg_alpha(0.7)
        .build(|| {
            how_to_ui(ui);
            let list = editor.session.list();
            {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text(format!(
                    "Stage {} - {} taken away, {} point(s) moved, {} face(s) and {} point(s) added, {} look(s) changed",
                    editor.stage,
                    list.removed.len(),
                    list.moved.len(),
                    list.added_faces.len(),
                    list.added_points.len(),
                    list.changed.len()
                ));
            }
            if editor.stale {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text_colored(
                    NEW,
                    "The scene shows some of these edits after the stage is loaded again (a moment after the last edit).",
                );
                if ui.button("Load it again now (R)") {
                    editor.reload = true;
                }
            }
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
                if ui.button("Next face under cursor (N)") {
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
            tools(ui, editor);
            ui.separator();
            stage_ui(ui, editor);
            ui.separator();
            if ui.collapsing_header("Textures of the stage", TreeNodeFlags::empty()) {
                textures_ui(ui, editor);
            }
            ui.separator();
            ui.checkbox("Show the faces taken away", &mut editor.show_ghosts);
            if ui.checkbox("Wireframe (Z)", &mut editor.wireframe) {
                editor.nearby_stale = true;
            }
            ui.same_line();
            if ui.checkbox("Gaps (red) (V)", &mut editor.show_gaps) {
                editor.nearby = None;
            }
            if ui.button("Camera behind the car (C)") {
                editor.behind_car = true;
            }
            ui.same_line();
            if ui.button(if editor.map.is_some() {
                "Back to the camera (M)"
            } else {
                "The whole stage (M)"
            }) {
                editor.toggle_map();
            }
            {
                let _wrap = ui.push_text_wrap_pos(0.0);
                let [x, y, z] = editor.camera.place;
                ui.text(format!(
                    "Flying speed {} units/s (keypad + and -; Shift four times faster; the mouse wheel moves the camera along the view). Camera at {x:.1}, {y:.1}, {z:.1}",
                    SPEEDS[editor.speed]
                ));
            }
            if editor.pad_seen {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text_disabled(
                    "Pad: A pick, B take away / put back, X next face, Y faces / corner (with the new face or wall tool: make it), \
                     shoulders undo / redo, D-pad and stick presses nudge, Start saves, Back and Start close.",
                );
            }
            if ui.collapsing_header("Keys and gamepad", TreeNodeFlags::empty()) {
                let _wrap = ui.push_text_wrap_pos(0.0);
                ui.text(format!(
                    "Fly: W A S D, Q down, E up, Shift four times faster; the right mouse button turns. Speed {} units/s (keypad + and -); the mouse wheel moves the camera forward and back.",
                    SPEEDS[editor.speed]
                ));
                ui.text(
                    "Whole stage: M. Left button pans, wheel zooms, right button turns and tilts; W A S D pan, \
                     Q E zoom, the arrows turn and tilt, R fits the stage again.",
                );
                ui.text(
                    "Blender keys: Tab switches picking faces and corners (shown at the top right); G grabs the \
                     selection and moves it with the mouse (X, Y, Z lock an axis, the same key lets it go; a click or \
                     Enter keeps the move, Escape or a right click cancels it; one undo step); H hides the picked faces, \
                     Alt+H shows them; Z shows the wireframe round the camera, V the gaps in red (edges no other face covers); Shift+click adds to the selection; drag a box to choose what is inside (Shift adds, Ctrl takes away); N picks the next face under the cursor. \
                     Merge: picking corners, click the first corner and then the second, press Ctrl+J and choose At \
                     first, At second or At middle (the end edges of two walls merge top with top, foot with foot).",
                );
                ui.text(
                    "Move: drag a handle axis, or nudge by the step with the arrow keys (x, z) and Page Up / Down (y), \
                     Shift for ten steps. Shift+click adds a face to the selection.",
                );
                ui.text(
                    "New faces and walls: pick the tool, click the ground for each corner or point, then make it; \
                     undo takes it away again. Taking an object away shows after the stage is loaded again.",
                );
                ui.text(
                    "Gamepad: the left stick flies, the right stick turns, the triggers go down / up, A picks at the cross, \
                     B takes away, X next face, Y faces / corner (or makes the new face or wall), the shoulders undo / redo, the D-pad nudges x / z, \
                     the stick presses y, Back the speed, Start saves, Back and Start together close.",
                );
            }
            ui.separator();
            ui.input_text("Mod", &mut editor.mod_id).build();
            let what = match editor.target {
                Target::Edits => "Save into the mod",
                Target::Stage(_) => "Save the stage",
            };
            if ui.button(if editor.session.changed() {
                format!("{what} (Ctrl+S) *")
            } else {
                format!("{what} (Ctrl+S)")
            }) {
                save_now(editor);
            }
            ui.same_line();
            if ui.button("Close (Esc)") {
                editor.request_close();
            }
        });
}

/// The editor's part of a debug UI frame.
pub fn build(o: &Owners<'static>, ui: &Ui) {
    let mut guard = state::lock();
    let Some(editor) = guard.as_mut() else {
        return;
    };
    if editor.map.is_some() {
        match super::overview::draw(ui, editor, &mut |face| {
            super::run::first_surface(o.race, face)
        }) {
            Some(Ok(place)) => editor.jump_to(place),
            Some(Err(why)) => editor.refuse(why),
            None => {}
        }
    } else if let Some(screen) = Screen::of(o, ui) {
        blender_keys(ui, &screen, editor);
        mouse(ui, &screen, editor);
        overlay(ui, &screen, editor);
        picking_marks(ui, &screen, editor);
        super::boxsel::draw(ui, &screen, editor);
    }
    window(ui, editor);
    merge_menu(ui, editor);
    close_question(ui, editor);
}

/// The question asked when a way out is taken with edits unsaved: Save (then close), Don't save
/// (close) or Cancel (stay; Escape is Cancel too).
fn close_question(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::closing::{Answer, follow};
    const TITLE: &str = "Unsaved changes";
    if editor.confirm_close && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let mut answer = None;
    let asked = editor.confirm_close;
    ui.modal_popup(TITLE, || {
        if !asked {
            // Escape answered it (Cancel) elsewhere: the popup goes.
            ui.close_current_popup();
            return;
        }
        ui.text("The stage has edits that are not saved.");
        if ui.button("Save") {
            answer = Some(Answer::Save);
        }
        ui.same_line();
        if ui.button("Don't save") {
            answer = Some(Answer::DontSave);
        }
        ui.same_line();
        if ui.button("Cancel") || ui.is_key_pressed(dear_imgui_rs::Key::Escape) {
            answer = Some(Answer::Cancel);
        }
        if answer.is_some() {
            ui.close_current_popup();
        }
    });
    if editor.confirm_close && answer.is_none() && !ui.is_popup_open(TITLE) {
        // Closed by the popup's own Escape.
        answer = Some(Answer::Cancel);
        editor.escape_eaten = true;
    }
    let Some(answer) = answer else { return };
    editor.confirm_close = false;
    editor.escape_eaten = answer == Answer::Cancel;
    let (save, close) = follow(answer);
    let saved = !save || save_now(editor);
    editor.close = close && saved;
}
