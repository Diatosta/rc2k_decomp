//! The ghost of the object the New object tool puts down: its model drawn translucent on the ground
//! under the mouse, in the pose the tool has (turned, leant, sized), so that a click puts it where and
//! as it is seen; the same ghost on the selected objects while they are being turned, tipped or
//! sized; and the outline of the object a click would pick under the cursor.

use super::panel::{Screen, along, game_place};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::image::{Point, is_drawn};
use rc2k_core::stage_edit::object_pose::Pose;
use rc2k_core::stage_edit::objects::{Model, Stance};
use rc2k_core::stage_edit::pick::pick;

/// The ghost's colour (red, green, blue) and how much of it shows.
const COLOUR: [f32; 3] = [0.45, 0.8, 1.0];
const FILL: f32 = 0.42;
const EDGE: f32 = 0.9;
/// The colour of the outline of the object under the cursor.
const HOVER: [f32; 4] = [1.0, 0.85, 0.3, 0.9];
/// How dark a face turned from the light is (of full).
const LEAST_LIGHT: f32 = 0.55;
/// The light's direction, in the window's view (right, up, away).
const LIGHT: [f64; 3] = [-0.4, 0.7, -0.6];

/// Draws the ghosts: the New object tool's object where the mouse is on the ground, when the tool
/// is up with an object chosen and the mouse is over the picture (not over a panel); and the
/// selected objects at the turn being made.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    turning(ui, screen, editor);
    hover_outline(ui, screen, editor);
    if editor.tool != Tool::Object || ui.io().want_capture_mouse() {
        return;
    }
    let Some(entry) = editor
        .objects
        .kind
        .and_then(|kind| editor.objects.catalogue.entry(kind))
    else {
        return;
    };
    let Some(ray) = screen.projection.ray(game_place(screen, ui.mouse_pos())) else {
        return;
    };
    let Some(ground) = pick(&editor.image, &ray, |f| {
        !editor.session.is_removed(f)
            && !editor.view_hidden.contains(&f)
            && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    })
    .into_iter()
    .next() else {
        return;
    };
    let at = along(&ray, ground.distance);
    // As the object will stand: the record it is put with, in the tool's pose.
    let record = &entry.choice.record;
    let posed = editor
        .objects
        .record_pose(Pose::of(record).size)
        .put(record);
    let stance = Stance::of(&posed);
    model_ghost(ui, screen, &entry.thumb.model, at, &stance);
}

/// The selected objects drawn as ghosts in the pose that is being made (R), where they stand.
fn turning(ui: &Ui, screen: &Screen, editor: &Editor) {
    if !editor
        .objects
        .turning
        .as_ref()
        .is_some_and(|t| t.of_selection)
    {
        return;
    }
    let Some(prefs) = super::objects::stage_prefs(editor) else {
        return;
    };
    for face in super::panel::selected_objects(editor) {
        let Some(record) = editor.image.faces.get(face as usize) else {
            continue;
        };
        let (Some(at), Some(kind)) = (
            editor.shown_place(record),
            prefs.slot_kind(record[1]).filter(|&k| k != 0),
        ) else {
            continue;
        };
        if let Some(entry) = editor.objects.catalogue.entry(kind) {
            model_ghost(
                ui,
                screen,
                &entry.thumb.model,
                at,
                &Stance::of(&editor.objects.preview(Pose::of(record)).put(record)),
            );
        }
    }
}

/// The outline of the object a click would pick under the cursor (with a tool that picks): every
/// edge of its model as it stands.
fn hover_outline(ui: &Ui, screen: &Screen, editor: &Editor) {
    let busy = editor.objects.turning.is_some() || editor.grab.is_some() || editor.drag.is_some();
    if busy || !matches!(editor.tool, Tool::Move | Tool::Mod) || ui.io().want_capture_mouse() {
        return;
    }
    let Some((record, toward)) = editor
        .hover
        .object
        .and_then(|(face, toward)| Some((editor.image.faces.get(face as usize)?, toward)))
    else {
        return;
    };
    let (Some((model, facing)), Some(at)) = (
        editor.object_shapes.model_of(record),
        editor.shown_place(record),
    ) else {
        return;
    };
    let placed = model.placed_facing(at, &Stance::of(record), facing, toward);
    let list = ui.get_background_draw_list();
    for face in &model.faces {
        let corners: Vec<Point> = face
            .corners
            .iter()
            .filter_map(|&(p, _)| placed.get(p).copied())
            .collect();
        for (k, &a) in corners.iter().enumerate() {
            let b = corners[(k + 1) % corners.len()];
            if let Some((from, to)) = screen.segment(a, b) {
                list.add_line(from, to, HOVER).thickness(1.5).build();
            }
        }
    }
}

/// `model` drawn as a ghost standing at `at` as `stance` stands it (where a race draws it).
fn model_ghost(ui: &Ui, screen: &Screen, model: &Model, at: Point, stance: &Stance) {
    let placed = model.placed(at, stance);
    // Each face as the window sees it, far ones first so that near ones cover them.
    let mut shown: Vec<(f64, Vec<[f32; 2]>, f32)> = Vec::new();
    for face in &model.faces {
        let seen: Option<Vec<[f64; 3]>> = face
            .corners
            .iter()
            .map(|&(point, _)| screen.projection.project_deep(placed[point]))
            .collect();
        let Some(seen) = seen.filter(|s| s.len() >= 3) else {
            continue;
        };
        let depth = seen.iter().map(|p| p[2]).sum::<f64>() / seen.len() as f64;
        let corners = seen
            .iter()
            .map(|p| [p[0] as f32 * screen.scale[0], p[1] as f32 * screen.scale[1]])
            .collect();
        shown.push((depth, corners, shade(&seen)));
    }
    shown.sort_by(|a, b| b.0.total_cmp(&a.0));
    let list = ui.get_background_draw_list();
    for (_, corners, light) in &shown {
        let fill = [
            COLOUR[0] * light,
            COLOUR[1] * light,
            COLOUR[2] * light,
            FILL,
        ];
        for k in 1..corners.len() - 1 {
            list.add_triangle(corners[0], corners[k], corners[k + 1], fill)
                .filled(true)
                .build();
        }
        list.add_polyline(corners.clone(), [COLOUR[0], COLOUR[1], COLOUR[2], EDGE])
            .closed(true)
            .thickness(1.0)
            .build();
    }
}

/// How lit a face seen as `corners` (the window's x and y, and the depth) is: its normal against the
/// light, from either side.
fn shade(corners: &[[f64; 3]]) -> f32 {
    let [a, b, c] = [corners[0], corners[1], corners[2]];
    let (u, v) = (
        [b[0] - a[0], -(b[1] - a[1]), b[2] - a[2]],
        [c[0] - a[0], -(c[1] - a[1]), c[2] - a[2]],
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    let dot = (n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]) / length;
    LEAST_LIGHT + (1.0 - LEAST_LIGHT) * dot.abs().min(1.0) as f32
}
