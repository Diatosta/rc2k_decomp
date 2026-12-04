//! The Item panel (N, on the right): what the selection is and where, editable in place; the
//! picked face's properties; the texture browser; the options of the tool that is up; the stage.

use super::panel::{move_by, next_hit, switch_selected, toggle_removed, units_text};
use super::state::{Editor, Mode, Tool};
use super::{browser, stage_ui, tool_ui};
use crate::platform::ffi::imgui::ui::{ItemHoveredFlags, TreeNodeFlags, Ui};
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::look::switch;

/// The colour of a notice.
const NOTICE: [f32; 4] = [0.4, 1.0, 0.5, 0.9];
/// The colour of the faces that move with the selection (as drawn in the scene).
const FOLLOWS: [f32; 4] = [1.0, 0.55, 0.1, 0.9];
/// The most faces named in the line about the faces that follow.
const MOST_LISTED: usize = 12;

/// The panel's contents.
pub(super) fn draw(ui: &Ui, editor: &mut Editor) {
    summary(ui, editor);
    ui.separator();
    if ui.collapsing_header("Item", TreeNodeFlags::DEFAULT_OPEN) {
        selection(ui, editor);
    }
    if ui.collapsing_header("Face", TreeNodeFlags::DEFAULT_OPEN) {
        face(ui, editor);
    }
    // A mod's sections come before the long texture list, where they are seen.
    super::mod_panel::sections(ui, editor);
    if ui.collapsing_header("Textures", TreeNodeFlags::DEFAULT_OPEN) {
        browser::section(ui, editor);
    }
    let tool = match editor.tool {
        Tool::Move => "Tool: Move".to_owned(),
        Tool::Face => "Tool: New face".to_owned(),
        Tool::Wall => "Tool: New wall".to_owned(),
        Tool::Mod => super::mod_ui::tool_name(editor),
    };
    if ui.collapsing_header(format!("{tool}##tool"), TreeNodeFlags::DEFAULT_OPEN) {
        tool_ui::options(ui, editor);
    }
    ui.separator();
    stage_ui::stage_ui(ui, editor);
}

/// The stage and what has been edited in it, and the notice that the scene lags the edits.
fn summary(ui: &Ui, editor: &mut Editor) {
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
    if let Some(line) = super::mod_ui::summary_line(editor) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(line);
    }
    // A mod's program course is shown again at once after each change: nothing to wait for or press.
    if editor.stale && editor.program.is_none() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            NOTICE,
            "The scene shows some of these edits after the stage is loaded again (a moment after the last edit).",
        );
        if ui.button("Load it again now (R)") {
            editor.reload = true;
        }
    }
}

/// The selection's coordinates, each typed in place: a corner's own, or the centre of several
/// (a change moves them all by it).
fn selection(ui: &Ui, editor: &mut Editor) {
    let points = editor.moving_points();
    let shown: Vec<Point> = points.iter().filter_map(|&p| editor.shown(p)).collect();
    let _wrap = ui.push_text_wrap_pos(0.0);
    let Some(centre) = handle::centre(&shown) else {
        ui.text_disabled(match editor.mode {
            Mode::Faces => "Nothing selected: click a face (Tab picks corners).",
            Mode::Corner => "Nothing selected: click a face, then one of its corners.",
        });
        return;
    };
    ui.text(match (editor.mode, points.as_slice()) {
        (Mode::Corner, [only]) => format!("Corner: point {only}"),
        (Mode::Faces, _) => format!(
            "{} face(s): centre of {} point(s)",
            editor.selected.len(),
            points.len()
        ),
        _ => format!("{} corners: their centre", points.len()),
    });
    let busy = editor.grab.is_some() || editor.drag.is_some();
    let _off = ui.begin_disabled_with_cond(busy);
    let units = handle::in_units(centre);
    for axis in Axis::ALL {
        let mut typed = units[axis.index()];
        ui.set_next_item_width(ui.content_region_avail()[0] * 0.7);
        if let Ok(field) = ui
            .input_double_config(format!("{}##coord", axis.name()))
            .try_display_format("%.3f")
        {
            field.build(&mut typed);
        }
        // The value is taken when the field is left after typing (Enter, Tab or a click elsewhere).
        if ui.is_item_deactivated_after_edit() {
            let delta = handle::move_to(centre, axis, typed);
            if delta != [0; 3] {
                move_by(editor, &points, delta);
            }
        }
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
    ui.text_disabled(format!("Centre {}", units_text(centre)));
}

/// How wide a switch's tooltip is, in font heights.
const TIP_EMS: f32 = 30.0;

/// The switches of a face the Item panel offers: the name, the bits and what they do.
const SWITCHES: [(&str, u16, &str); 3] = [
    (
        "Solid wall",
        switch::SOLID_WALL,
        "An invisible wall: a car whose wheel crosses the edge of this face, onto another face or back from one, \
         meets a wall there and is stopped. The face still draws and can be driven on as it is. \
         (Both wall bits of the face; the game's own walls have one bit on each of two faces.)",
    ),
    (
        "The car does not drive on it",
        switch::NO_DRIVE,
        "The car does not drive on this face: it is only drawn (a fence, a wall, scenery).",
    ),
    (
        "Wet surface (grip)",
        switch::WET,
        "The wheels take this face as a wet surface, whatever its texture is: the grip is that of wet \
         ground. Only the grip changes, not how the face looks.",
    ),
];

/// The picked face: what it is, taking it away, and its switches.
fn face(ui: &Ui, editor: &mut Editor) {
    match &editor.facts {
        Some(facts) => {
            let _wrap = ui.push_text_wrap_pos(0.0);
            for line in &facts.lines {
                ui.text(line);
            }
        }
        None => ui.text_disabled("Click a face to see what it is."),
    }
    let picked = editor.picked_face().is_some();
    let away = editor
        .picked_face()
        .is_some_and(|f| editor.session.is_removed(f));
    {
        let _off = ui.begin_disabled_with_cond(!picked);
        if ui.button(if away {
            "Put back (Del)"
        } else {
            "Take away (Del)"
        }) {
            toggle_removed(editor);
        }
        ui.same_line();
        if ui.button("Next face under cursor") {
            next_hit(editor);
        }
    }
    // The switches of the selected faces (the first of them shows their state).
    let first = super::panel::looks_to_change(editor)
        .first()
        .and_then(|&f| editor.image.faces.get(f as usize))
        .map(rc2k_core::stage_edit::image::switches);
    let _off = ui.begin_disabled_with_cond(first.is_none());
    let bits = first.unwrap_or(0);
    for (name, mask, what) in SWITCHES {
        let mut on = bits & mask == mask;
        if ui.checkbox(name, &mut on) {
            if on {
                switch_selected(editor, mask, 0);
            } else {
                switch_selected(editor, 0, mask);
            }
        }
        // Also while no face is picked (the switches are then greyed out).
        if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
            ui.tooltip(|| {
                let _wrap = ui.push_text_wrap_pos(ui.current_font_size() * TIP_EMS);
                ui.text(what);
            });
        }
    }
}
