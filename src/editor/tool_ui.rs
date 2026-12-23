//! The tools' own options in the N panel: what the move tool moves and by how much, what a new
//! face or wall looks like and the points picked for it.

use super::browser::surface_words;
use super::panel::{make_new, units_text};
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{ItemHoveredFlags, StyleColor, Ui};
use rc2k_core::stage_edit::build::Corner;
use rc2k_core::stage_edit::thick_wall::Stands;

/// The smallest step or height an input may be set to.
const SMALLEST_STEP: f32 = 0.001;
/// The colour of a warning line.
const WARNING: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// What new faces look like, and the buttons that set it.
pub(super) fn new_look_ui(ui: &Ui, editor: &mut Editor) {
    new_look_summary(ui, editor);
    new_look_copy(ui, editor);
}

/// The line that says what new faces look like.
fn new_look_summary(ui: &Ui, editor: &Editor) {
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
            "New faces: no texture chosen yet (click a texture in the Textures window, or copy the picked face's look)",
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
}

/// The button that gives new faces the picked face's look.
fn new_look_copy(ui: &Ui, editor: &mut Editor) {
    let picked = editor
        .picked_face()
        .and_then(|f| rc2k_core::stage_edit::dropper::Taken::of(&editor.image, f))
        .map(|taken| taken.look);
    let _off = ui.begin_disabled_with_cond(picked.is_none());
    if ui.button("Copy the picked face's look")
        && let Some(l) = picked
    {
        editor.new_look = l;
    }
}

/// The new-face tool's part of the window.
fn face_tool(ui: &Ui, editor: &mut Editor) {
    new_look_ui(ui, editor);
    for (k, corner) in editor.new_corners.iter().enumerate() {
        ui.text(match corner {
            Corner::Point(p) => format!("corner {}: point {p}", k + 1),
            Corner::New(p) => format!("corner {}: new, at {}", k + 1, units_text(*p)),
        });
    }
}

/// The New face tool's own row of the Item panel's fixed top: how a face is made.
pub(super) fn face_row(ui: &Ui, _editor: &mut Editor) {
    super::hint::note_line(
        ui,
        "Choose a texture, click the corners, close the face (Enter).",
        "1. Choose a texture (in the Textures window). 2. Click the ground for each corner in turn, round the edge. 3. Click the \
         first corner again to close the face (three corners make a triangle), or press Enter or Make the face. A corner \
         within a unit of a point the stage has joins it; the first face selected lends its lights. Over empty space a \
         corner lands on a corner or edge a few pixels from the mouse, else on the plane of the corners picked (with \
         fewer than three, the level of the last); a ring marks where.",
    );
}

/// The New object tool's action row of the Item panel's fixed top: the Objects window, where the
/// object to put down is chosen.
pub(super) fn object_actions(ui: &Ui, editor: &mut Editor) {
    let open = editor.objects_window.open;
    let lit = open.then(|| ui.push_style_color(StyleColor::Button, super::layout::LIT));
    if ui.button("Objects window") {
        editor.objects_window.open = !open;
    }
    drop(lit);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Opens or closes the list of objects to choose from (any stage's).",
        );
    }
}

/// The New object tool's own row of the Item panel's fixed top: how an object is put down.
pub(super) fn object_row(ui: &Ui, _editor: &mut Editor) {
    super::hint::note_line(
        ui,
        "Choose an object, turn it, click the ground.",
        "1. Choose an object in the Objects window (any stage's). 2. Turn it: the slider, R and the mouse (Enter or a click keeps \
         it, Esc gives it back, type degrees), or Shift and the wheel; R then X or Z tips it about that axis, R then S sizes \
         it (type how many times the model), or the Lean and Size sliders (a new object starts at its kind's usual size). \
         3. Click the ground: the object stands on the face under the click. Ctrl+Z takes it back.",
    );
}

/// The new-face tool's action row of the Item panel's fixed top.
pub(super) fn face_actions(ui: &Ui, editor: &mut Editor) {
    use super::layout::{row_button, row_widths};
    let count = editor.new_corners.len();
    let labels = ["Make the face (Enter)", "Last corner back", "Clear"];
    let widths = row_widths(ui, &labels);
    if row_button(ui, 0, widths[0], labels[0]) {
        make_new(editor);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Makes the face of the corners picked (Enter).");
    }
    let _off = ui.begin_disabled_with_cond(count == 0);
    if row_button(ui, 1, widths[1], labels[1]) {
        editor.new_corners.pop();
        editor.refusal = None;
        editor.message = format!(
            "{} picked",
            super::words::count(editor.new_corners.len(), "corner")
        );
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, "Takes the last corner picked back.");
    }
    if row_button(ui, 2, widths[2], labels[2]) {
        editor.new_corners.clear();
        editor.refusal = None;
        editor.message = "the corners are cleared".to_owned();
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, "Lets go of every corner picked.");
    }
}

/// The New object tool's part of the window: the object chosen (in the Objects window), the way it is
/// turned.
fn object_tool(ui: &Ui, editor: &mut Editor) {
    use super::objects::{DEGREES_PER_NOTCH, kinds_here};
    editor.objects.catalogue.step();
    if let Some(progress) = editor.objects.catalogue.progress() {
        ui.text(progress);
    }
    let here = kinds_here(editor);
    match editor
        .objects
        .kind
        .and_then(|k| editor.objects.catalogue.entry(k))
    {
        Some(entry) => {
            ui.text(format!(
                "Putting down: {} ({:.1} m across, {:.1} m high)",
                entry.name(),
                entry.size.0,
                entry.size.1
            ));
            ui.text_disabled(format!(
                "{}; {}",
                entry.where_it_is(),
                match here.get(&entry.choice.kind) {
                    Some(n) => format!("{n} in this stage"),
                    None => "none in this stage yet".to_owned(),
                }
            ));
        }
        None => ui.text_disabled("No object chosen yet"),
    }
    let mut degrees = editor.objects.degrees.round() as i32;
    ui.set_next_item_width(ui.current_font_size() * 8.0);
    if ui.slider("Turn (degrees)", 0, 359, &mut degrees) {
        editor.objects.degrees = degrees.clamp(0, 359) as f32;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Turns the new object about its upright axis. R turns it with the mouse.",
        );
    }
    ui.same_line();
    if ui.small_button("-15") {
        editor.objects.turn_by(-DEGREES_PER_NOTCH);
    }
    ui.same_line();
    if ui.small_button("+15") {
        editor.objects.turn_by(DEGREES_PER_NOTCH);
    }
    if editor.objects.turning.is_some() {
        ui.text_colored(
            [1.0, 0.8, 0.2, 1.0],
            super::objects_ui::turning_note(editor),
        );
    } else {
        if ui.button("Turn with the mouse (R)") {
            super::panel::begin_turn(editor);
        }
        let usual = editor
            .objects
            .kind
            .and_then(|k| editor.objects.catalogue.entry(k))
            .map_or(rc2k_core::stage_edit::objects::NATURAL_SIZE, |e| {
                rc2k_core::stage_edit::object_pose::Pose::of(&e.choice.record).size
            });
        super::objects_ui::tool_pose_sliders(ui, editor, usual);
    }
    super::objects_ui::item_part(ui, editor);
}

/// Flies the camera to an object of kind `kind` the stage has, if it has one.
pub(super) fn look_at_kind(editor: &mut Editor, kind: u32) {
    let Some(prefs) = super::objects::stage_prefs(editor) else {
        return;
    };
    let standing: Vec<u32> = editor
        .image
        .faces
        .iter()
        .enumerate()
        .filter(|&(n, f)| {
            rc2k_core::stage_edit::look::is_object(f)
                && prefs.slot_kind(f[1]) == Some(kind)
                && !editor.session.is_removed(n as u32)
        })
        .map(|(n, _)| n as u32)
        .collect();
    // Each right-click shows the next of the kind there is, round and round.
    let next = editor
        .objects
        .shown
        .filter(|&(of, _)| of == kind)
        .and_then(|(_, last)| standing.iter().find(|&&n| n > last))
        .or(standing.first())
        .copied();
    match next {
        Some(face) => {
            editor.objects.shown = Some((kind, face));
            editor.look_at = Some(face);
        }
        None => editor.message = format!("this stage has no object {kind} to show"),
    }
}

/// The options of the tool that is up (the N panel's "Tool" section).
pub(super) fn options(ui: &Ui, editor: &mut Editor) {
    match editor.tool {
        Tool::Move => move_tool(ui, editor),
        Tool::Face => face_tool(ui, editor),
        Tool::Object => object_tool(ui, editor),
        Tool::Line => super::lines::options(ui, editor),
        Tool::Sculpt => super::sculpt::options(ui, editor),
        Tool::Mod => super::mod_ui::tool_options(ui, editor),
    }
}

/// The move tool's part of the window: the step and whether drags snap to it (Tab switches faces and
/// corners, G grabs).
fn move_tool(ui: &Ui, editor: &mut Editor) {
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if ui.input_float("Step (units)", &mut editor.step) {
        editor.step = editor.step.max(SMALLEST_STEP);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The distance a drag moves in one notch when it snaps.");
    }
    ui.checkbox("Snap drags to the step", &mut editor.snap);
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Drags move in whole steps instead of freely.");
    }
    super::hint::note(
        ui,
        "Tab: faces / corners; G grabs.",
        "Tab: faces / corners. G grabs: X, Y or Z locks an axis, then type the distance in metres; the Item panel's coordinates take exact places.",
    );
    super::knife_ui::option(ui);
}

/// What the Thickness fields say, as a tooltip.
pub(super) const THICKNESS_HELP: &str = "How thick the wall is, in metres. 0 is a thin wall: one face seen from both sides. Above 0 it is a solid block with a top and closed ends, and a car stops against its faces. Stands says where the block lies.";

/// The Stands choice of a block: three radio buttons and a small picture of the line (an arrow, drawn \
/// as it is walked from its first point, pointing up) with the block beside it. `automatic` says the \
/// shown choice is the tool's own. The new choice when one is clicked.
pub(super) fn stands_ui(ui: &Ui, now: Stands, automatic: bool) -> Option<Stands> {
    let mut chosen = None;
    ui.text(if automatic {
        "Stands (chosen by the road):"
    } else {
        "Stands:"
    });
    let font = ui.current_font_size();
    let side = font * 3.0;
    let origin = ui.cursor_screen_pos();
    ui.dummy([side, side]);
    ui.same_line();
    ui.group(|| {
        for stands in Stands::ALL {
            if ui.radio_button_bool(stands.label(), now == stands) {
                chosen = Some(stands);
            }
        }
    });
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "As the line is walked from its first point (the arrow): to its left or its right, or centred on it.",
        );
    }
    let list = ui.get_window_draw_list();
    let x = origin[0] + side / 2.0;
    let (top, bottom) = (origin[1] + side * 0.1, origin[1] + side * 0.9);
    // The block: as wide as the picture is wide over two, from the line to one side or across it.
    let wide = side * 0.3;
    let (from, to) = match now {
        Stands::Centred => (x - wide / 2.0, x + wide / 2.0),
        Stands::Left => (x - wide, x),
        Stands::Right => (x, x + wide),
    };
    list.add_rect([from, top + side * 0.1], [to, bottom], BLOCK)
        .filled(true)
        .build();
    list.add_line([x, bottom], [x, top], ARROW)
        .thickness(2.0)
        .build();
    let head = side * 0.15;
    list.add_line([x, top], [x - head, top + head], ARROW)
        .thickness(2.0)
        .build();
    list.add_line([x, top], [x + head, top + head], ARROW)
        .thickness(2.0)
        .build();
    chosen
}

/// The colours of a block's picture and of the line's arrow.
const BLOCK: [f32; 4] = [0.55, 0.55, 0.65, 1.0];
const ARROW: [f32; 4] = [1.0, 0.8, 0.2, 1.0];
