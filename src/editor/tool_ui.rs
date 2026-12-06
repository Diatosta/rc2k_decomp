//! The tools' own options in the N panel: what the move tool moves and by how much, what a new
//! face or wall looks like and the points picked for it.

use super::browser::surface_words;
use super::panel::{make_new, nudge, switch_mode, units_text};
use super::state::{Editor, Mode, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::build::Corner;
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::look::Look;

/// The smallest step or height an input may be set to.
const SMALLEST_STEP: f32 = 0.001;
/// The colour of a warning line.
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// What new faces look like, and the buttons that set it.
pub(super) fn new_look_ui(ui: &Ui, editor: &mut Editor) {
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
            "New faces: no texture chosen yet (click a texture in the Textures section, or copy the picked face's look)",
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
             first corner again to close the face (three corners make a triangle), or press Enter or Make the face. A corner \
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
    if ui.button("Make the face (Enter)") {
        make_new(editor);
    }
    {
        let _off = ui.begin_disabled_with_cond(count == 0);
        if ui.button("Take the last corner back") {
            editor.new_corners.pop();
            editor.refusal = None;
            editor.message = format!("{} corner(s) picked", editor.new_corners.len());
        }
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
    if ui.button("Make the wall (Enter)") {
        make_new(editor);
    }
    let _off = ui.begin_disabled_with_cond(count == 0);
    if ui.button("Take the last point back") {
        editor.wall_run.pop();
        editor.refusal = None;
        editor.message = format!("{} point(s) picked", editor.wall_run.len());
    }
    if ui.button("Clear the points") {
        editor.wall_run.clear();
        editor.refusal = None;
        editor.message = "the points are cleared".to_owned();
    }
}

/// The New object tool's part of the window: the kinds of object the stage has (a new object is a
/// copy of one the stage has, so the stage's pictures are the ones it draws with), the way the object
/// is turned.
fn object_tool(ui: &Ui, editor: &mut Editor) {
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "1. Choose a slot below (Show one flies the camera to an object of it; with the Move tool, pick an object \
             and use its slot). 2. Set the turn ([ and ] turn by a sixteenth). 3. Click the ground: the object stands \
             on the face under the click. Ctrl+Z takes it back.",
        );
    }
    let slots = rc2k_core::stage_edit::build::object_slots(&editor.image);
    let picked_slot = editor
        .picked_face()
        .and_then(|f| editor.image.faces.get(f as usize))
        .filter(|f| rc2k_core::stage_edit::look::is_object(f))
        .map(|f| f[1]);
    {
        let _off = ui.begin_disabled_with_cond(picked_slot.is_none());
        if ui.button("Use the picked object's slot")
            && let Some(slot) = picked_slot
        {
            editor.object_slot = Some(slot);
        }
    }
    match editor.object_slot {
        Some(slot) => ui.text(format!("Putting down: slot {slot}")),
        None => ui.text_disabled("No slot chosen yet"),
    }
    let mut degrees = i32::from(editor.object_yaw) * 360 / 256;
    ui.set_next_item_width(ui.current_font_size() * 8.0);
    if ui.slider("Turn (degrees)", 0, 359, &mut degrees) {
        editor.object_yaw = (degrees.clamp(0, 359) * 256 / 360) as u8;
    }
    ui.separator();
    ui.text(format!("{} slot(s) with objects in the stage", slots.len()));
    for entry in &slots {
        let chosen = editor.object_slot == Some(entry.slot);
        if ui
            .selectable_config(format!(
                "slot {} ({} in the stage)##object{}",
                entry.slot, entry.count, entry.slot
            ))
            .selected(chosen)
            .build()
        {
            editor.object_slot = Some(entry.slot);
        }
        ui.same_line();
        if ui.small_button(format!("Show one##show{}", entry.slot)) {
            editor.look_at = Some(entry.first);
        }
    }
}

/// The options of the tool that is up (the N panel's "Tool" section).
pub(super) fn options(ui: &Ui, editor: &mut Editor) {
    match editor.tool {
        Tool::Move => move_tool(ui, editor),
        Tool::Face => face_tool(ui, editor),
        Tool::Wall => wall_tool(ui, editor),
        Tool::Object => object_tool(ui, editor),
        Tool::Mod => super::mod_ui::tool_options(ui, editor),
    }
}

/// The move tool's part of the window.
fn move_tool(ui: &Ui, editor: &mut Editor) {
    ui.text("Moves");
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
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if ui.input_float("Step (units)", &mut editor.step) {
        editor.step = editor.step.max(SMALLEST_STEP);
    }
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
