//! The Item panel (N, on the right): what the selection is and where, editable in place; the
//! picked face's properties; the texture browser; the options of the tool that is up; the stage.

use super::objects::DEGREES_PER_NOTCH;
use super::panel::{
    Turn, begin_turn, light_corners, move_by, next_hit, selected_objects, switch_selected,
    turn_selected, units_text,
};
use super::program::FirstPhase;
use super::state::{Editor, Mode, Target, Tool};
use super::{browser, stage_ui, tool_ui};
use crate::platform::ffi::imgui::ui::{ItemHoveredFlags, StyleColor, TreeNodeFlags, Ui};
use rc2k_core::stage_edit::build_status::{self, CourseFacts, Status, Tone};
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::handle::{self, Axis};
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::light::{LightEdit, lamp_range, light_range};
use rc2k_core::stage_edit::look::switch;
use rc2k_program::editor::calls::HostEditIn;
use rc2k_program::editor::mode::HostEdits;

/// The colour of a notice.
const NOTICE: [f32; 4] = [0.4, 1.0, 0.5, 0.9];
/// The colour of the mark that edits are unsaved.
const UNSAVED: [f32; 4] = [1.0, 0.75, 0.25, 1.0];
/// The colour of a build that is running.
const WORKING: [f32; 4] = [0.55, 0.85, 1.0, 1.0];
/// The colour of what cannot be built.
const FAILED: [f32; 4] = [1.0, 0.3, 0.3, 1.0];
/// The colour of the faces that move with the selection (as drawn in the scene).
const FOLLOWS: [f32; 4] = [1.0, 0.55, 0.1, 0.9];
/// The most faces named in the line about the faces that follow.
const MOST_LISTED: usize = 12;

/// The panel's contents. Its top is the same rows in the same places whatever is chosen, so no
/// button slips from under the mouse: the build status, what is chosen, the stage, the tool's action
/// row and the tool's own row (for the Lines tool the kinds a new line can be). Under them the body
/// scrolls (a line's tabs, or the sections in a fixed order: the open mod mode's places, the tool's
/// options, the selection, the face's switches, picture and light, a mod's sections, the textures),
/// and at the foot is what comes and goes (a line's attachments and junction offer, the build
/// warnings, a note that the scene is behind), so that nothing above it moves when it appears.
pub(super) fn draw(ui: &Ui, editor: &mut Editor) {
    build_bar(ui, editor);
    header(ui, editor);
    actions(ui, editor);
    tool_row(ui, editor);
    ui.separator();
    let foot = foot_room(ui, editor);
    // A line being edited has tabs under the fixed rows, each scrolling on its own.
    let tabbed = editor.tool == Tool::Line && super::lines::tabs(ui, editor, &mut line_tail, foot);
    if !tabbed {
        ui.child_window("item body")
            .size([0.0, -foot])
            .build(ui, || body(ui, editor));
    }
    foot_part(ui, editor, foot);
}

/// The most of the panel's height its foot takes; a longer foot scrolls in it.
const FOOT_SHARE: f32 = 0.4;
/// The least room kept for the foot: it is drawn every frame (also when it has nothing) to measure it.
const LEAST_FOOT: f32 = 1.0;

/// The room kept under the body for the foot: as high as the foot was the frame before, within its
/// share of the panel, with the spacing between them.
fn foot_room(ui: &Ui, editor: &Editor) -> f32 {
    let avail = ui.content_region_avail()[1];
    let spacing = ui.clone_style().item_spacing()[1];
    editor
        .panels
        .item_foot
        .clamp(LEAST_FOOT, (avail * FOOT_SHARE).max(LEAST_FOOT))
        + spacing
}

/// The foot of the panel: what comes and goes, in a part of its own whose height is measured for the
/// next frame.
fn foot_part(ui: &Ui, editor: &mut Editor, room: f32) {
    let spacing = ui.clone_style().item_spacing()[1];
    let mut used = 0.0;
    ui.child_window("item foot")
        .size([0.0, (room - spacing).max(LEAST_FOOT)])
        .build(ui, || {
            let top = ui.cursor_pos()[1];
            let _wrap = ui.push_text_wrap_pos(0.0);
            if editor.tool == Tool::Line {
                super::lines::foot(ui, editor);
            }
            stale_note(ui, editor);
            let bottom = ui.cursor_pos()[1];
            // Nothing drawn leaves the cursor where it was.
            used = if bottom > top { bottom - top } else { 0.0 };
        });
    editor.panels.item_foot = used;
}

/// The build status of what is being worked on, if there is one: a line of the Lines tool, or the
/// course a mode's program builds (whatever tool is up).
fn build_status(editor: &Editor) -> Option<Status> {
    if editor.tool == Tool::Line {
        return super::lines::build_status(editor);
    }
    super::program::first_phase(editor).map(|phase| {
        build_status::course_status(
            match phase {
                FirstPhase::Current => CourseFacts::Current,
                FirstPhase::Changed(n) => CourseFacts::Changed(n),
                FirstPhase::Building(percent) => CourseFacts::Building(percent),
            },
            super::program::first_refusal(editor),
        )
    })
}

/// The build status as the panel's first line, above everything and outside what scrolls: always
/// one line high, empty while there is no status (nothing under it moves as it changes), its text cut
/// with dots to the width beside the "Show the problem" button, and the whole of a cut text in its
/// hover.
fn build_bar(ui: &Ui, editor: &mut Editor) {
    let status = build_status(editor);
    let _id = ui.push_id("build bar");
    let spot = status.as_ref().is_some_and(|s| s.tone == Tone::Failed)
        && super::problem_spot::has_place(editor);
    let button = format!(
        "Show the problem ({})##build_bar_spot",
        Cmd::ShowProblem.key_name()
    );
    let spacing = ui.clone_style().item_spacing()[0];
    let reserved = if spot {
        ui.calc_text_size(&button)[0] + ui.clone_style().frame_padding()[0] * 2.0 + spacing
    } else {
        0.0
    };
    match &status {
        Some(status) => {
            let room = ui.content_region_avail()[0] - reserved;
            let shown = build_status::fit(&status.text, room, |t| ui.calc_text_size(t)[0]);
            ui.text_colored(tone_colour(ui, status.tone), &shown);
            if shown != status.text && ui.is_item_hovered() {
                super::hint::tip(ui, &status.text);
            }
        }
        // Nothing is being built: the line stays, empty.
        None => ui.dummy([0.0, ui.text_line_height()]),
    }
    if spot {
        ui.same_line();
        if ui.small_button(&button) {
            super::problem_spot::show(editor);
        }
    }
    ui.separator();
}

/// The colour of a build status: a line being laid is in the text's own colour.
fn tone_colour(ui: &Ui, tone: Tone) -> [f32; 4] {
    match tone {
        Tone::Laying => ui.style_color(StyleColor::Text),
        Tone::Done => NOTICE,
        Tone::Pending => UNSAVED,
        Tone::Working => WORKING,
        Tone::Failed => FAILED,
    }
}

/// What follows a line's own settings: the properties of the kind in hand, a mod's sections and the
/// stage.
fn line_tail(ui: &Ui, editor: &mut Editor) {
    super::mode_places::section(ui, editor);
    super::kind_props::section(ui, editor);
    super::mod_panel::sections(ui, editor);
    ui.separator();
    stage_ui::stage_ui(ui, editor);
}

/// The scrolling part. In a mod's mode (the join editor) the mode's places come first, right under
/// the panel's fixed rows: what the mode works on is listed there.
fn body(ui: &Ui, editor: &mut Editor) {
    // The open mode's places first: where to go comes before what to do there.
    super::mode_places::section(ui, editor);
    tool_section(ui, editor);
    if !matches!(editor.tool, Tool::Line | Tool::Sculpt)
        && ui.collapsing_header("Item", TreeNodeFlags::DEFAULT_OPEN)
    {
        selection(ui, editor);
        turn_section(ui, editor);
    }
    super::kind_props::section(ui, editor);
    let faces_apply = face_parts_apply(editor);
    let face_sections = faces_apply && face_sections_apply(editor);
    if face_sections && ui.collapsing_header("Face", TreeNodeFlags::DEFAULT_OPEN) {
        face(ui, editor);
    }
    if face_sections && ui.collapsing_header("Picture", TreeNodeFlags::DEFAULT_OPEN) {
        super::picture_ui::section(ui, editor);
    }
    if face_sections && ui.collapsing_header("Light", TreeNodeFlags::DEFAULT_OPEN) {
        light(ui, editor);
    }
    super::mod_panel::sections(ui, editor);
    if faces_apply
        && editor.tool != Tool::Line
        && ui.collapsing_header("Textures", TreeNodeFlags::DEFAULT_OPEN)
    {
        browser::face_textures(ui, editor);
    }
    ui.separator();
    stage_ui::stage_ui(ui, editor);
}

/// Whether the parts that act on a face's look (light, textures, the picture over a face) can apply:
/// not while the New object or Sculpt tool is up, nor while the selection is only objects.
fn face_parts_apply(editor: &Editor) -> bool {
    if matches!(editor.tool, Tool::Object | Tool::Sculpt) {
        return false;
    }
    let objects = selected_objects(editor).len();
    !(objects > 0 && objects == editor.selected.len())
}

/// Whether the Face and Light sections (the picked face's switches, the light of its corners) are
/// shown: with the Move tool (and a mod's) they are what is worked with; with New face
/// only while faces are selected (the ones just made, or the ones a texture is put on); the Lines,
/// New object and Sculpt tools do not act on faces' looks.
fn face_sections_apply(editor: &Editor) -> bool {
    match editor.tool {
        Tool::Move | Tool::Mod => true,
        Tool::Face => !super::panel::looks_to_change(editor).is_empty(),
        Tool::Object | Tool::Line | Tool::Sculpt => false,
    }
}

/// The section of the tool that is up.
fn tool_section(ui: &Ui, editor: &mut Editor) {
    let tool = match editor.tool {
        Tool::Move => "Tool: Move".to_owned(),
        Tool::Face => "Tool: New face".to_owned(),
        Tool::Object => "Tool: New object".to_owned(),
        Tool::Line => "Tool: Lines".to_owned(),
        Tool::Sculpt => "Tool: Sculpt".to_owned(),
        Tool::Mod => super::mod_ui::tool_name(editor),
    };
    if ui.collapsing_header(format!("{tool}###tool"), TreeNodeFlags::DEFAULT_OPEN) {
        tool_ui::options(ui, editor);
    }
}

/// What is open: the stage (or the mod's stage, or the target of a mod's mode).
fn open_name(editor: &Editor) -> String {
    if let Some(open) = &editor.modes.open {
        return format!("{} - {}", open.target, open.spec.label);
    }
    match &editor.target {
        Target::Stage(stage) => format!(
            "{} (mod {}, look of stage {})",
            stage.display,
            editor.mod_id,
            super::words::stage(editor.stage)
        ),
        Target::Edits | Target::Program => editor.course_title(),
    }
}

/// What is selected, for the tool that is up.
fn selection_line(editor: &Editor) -> String {
    use super::words::count;
    match editor.tool {
        Tool::Line => super::lines::header_text(editor)
            .unwrap_or_else(|| "No line: click the ground to start one".to_owned()),
        Tool::Face => format!(
            "New face: {} picked",
            count(editor.new_corners.len(), "corner")
        ),
        Tool::Object => "New object: click the ground to put it".to_owned(),
        Tool::Sculpt => "Sculpt: drag on the ground".to_owned(),
        Tool::Move | Tool::Mod => {
            let objects = selected_objects(editor).len();
            if objects > 0 && objects == editor.selected.len() {
                return format!("{} selected", count(objects, "object"));
            }
            let points = editor.moving_points();
            match (editor.mode, editor.selected.len(), points.as_slice()) {
                (Mode::Corner, _, [only]) => format!("Corner: point {only}"),
                (Mode::Corner, _, [_, ..]) => format!("{} picked", count(points.len(), "corner")),
                (_, 0, _) => "Nothing selected".to_owned(),
                (_, 1, _) => match editor.picked_face() {
                    Some(face) => format!("Face {face}"),
                    None => "1 face selected".to_owned(),
                },
                (_, n, _) => format!("{} selected", count(n, "face")),
            }
        }
    }
}

/// The two lines under the status: what is chosen, then what is open (with a mark when it has
/// unsaved edits). Each is one line, cut with dots to the panel's width and whole in its hover;
/// hovering the second also tells what has been edited so far.
fn header(ui: &Ui, editor: &mut Editor) {
    let room = ui.content_region_avail()[0];
    let chosen = selection_line(editor);
    let shown = super::layout::fitted(ui, &chosen, room);
    ui.text_colored(NOTICE, &shown);
    if shown != chosen && ui.is_item_hovered() {
        super::hint::tip(ui, &chosen);
    }
    let unsaved = editor.unsaved();
    let name = open_name(editor);
    ui.group(|| {
        // The mark comes first: a long title cannot push it out.
        let mut room = room;
        if unsaved {
            let mark = "unsaved *";
            ui.text_colored(UNSAVED, mark);
            ui.same_line();
            room -= ui.calc_text_size(mark)[0] + ui.clone_style().item_spacing()[0];
        }
        ui.text_disabled(super::layout::fitted(ui, &name, room));
    });
    if ui.is_item_hovered() {
        use super::words::count;
        let list = editor.session.list();
        let mut said = vec![
            name,
            format!(
                "{} taken away, {} moved, {} and {} added, {} and {} changed",
                count(list.removed.len(), "face"),
                count(list.moved.len(), "point"),
                count(list.added_faces.len(), "face"),
                count(list.added_points.len(), "point"),
                count(list.changed.len(), "look"),
                count(list.lit.len(), "light")
            ),
        ];
        said.extend(super::mod_ui::summary_line(editor));
        // A course a program builds is read with the edits of the mods in force: the mods are named.
        if editor.program.is_some() {
            said.extend(crate::race::program_course::chosen_edits_note());
        }
        super::hint::tip(ui, said.join("\n"));
    }
}

/// That the scene is behind the edits, at the panel's foot: it comes and goes.
fn stale_note(ui: &Ui, editor: &mut Editor) {
    // A mod's program course is shown again at once after each change: nothing to wait for or press.
    if editor.stale && editor.program.is_none() {
        ui.text_colored(
            NOTICE,
            "The scene shows these edits a moment after the last one.",
        );
        if ui.button("Load it again now (R)") {
            editor.reload = true;
        }
    }
}

/// The tool's action row, under the header: what ends the task at hand, whatever the body is
/// scrolled to. It is one row high for every tool, greyed while there is nothing to act on.
fn actions(ui: &Ui, editor: &mut Editor) {
    match editor.tool {
        Tool::Move | Tool::Mod => edit_actions(ui, editor),
        Tool::Face => tool_ui::face_actions(ui, editor),
        Tool::Line => super::lines::actions(ui, editor),
        Tool::Object => tool_ui::object_actions(ui, editor),
        Tool::Sculpt => super::sculpt::stroke_row(ui, editor),
    }
}

/// The tool's own row, under the action row: one row high for every tool. With Lines, the kinds a
/// new line can be; with Move, faces or corners; with the others, what the next click does.
fn tool_row(ui: &Ui, editor: &mut Editor) {
    match editor.tool {
        Tool::Line => super::lines::new_line_row(ui, editor),
        Tool::Move => pick_row(ui, editor),
        Tool::Face => tool_ui::face_row(ui, editor),
        Tool::Object => tool_ui::object_row(ui, editor),
        Tool::Sculpt => super::sculpt::hint_row(ui, editor),
        Tool::Mod => super::mod_ui::tool_row(ui, editor),
    }
}

/// What a click picks with the Move tool: faces or corners (Tab switches).
fn pick_row(ui: &Ui, editor: &mut Editor) {
    let label = "Pick:";
    ui.text(label);
    let spacing = ui.clone_style().item_spacing()[0];
    let room = ui.content_region_avail()[0] - ui.calc_text_size(label)[0] - spacing;
    let each = (room - spacing) / 2.0;
    for (n, (mode, name)) in [(Mode::Faces, "Faces"), (Mode::Corner, "Corners")]
        .into_iter()
        .enumerate()
    {
        ui.same_line();
        let on = editor.mode == mode;
        let _lit = on.then(|| ui.push_style_color(StyleColor::Button, super::layout::LIT));
        if ui.button_with_size(format!("{name}##pick_mode"), [each, 0.0]) && !on {
            super::panel::switch_mode(editor);
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                if n == 0 {
                    "A click picks faces (Tab switches to corners)."
                } else {
                    "A click picks corners: Shift+click adds one, Ctrl+J merges them (Tab switches to faces)."
                },
            );
        }
    }
}

/// Take away (or Delete, or Put back) and Hide, for the faces picked.
fn edit_actions(ui: &Ui, editor: &mut Editor) {
    let faces = super::panel::faces_to_act_on(editor);
    // With corners picked, Delete says itself when no face has all its corners picked.
    let picked = !faces.is_empty() || super::panel::corners_decide(editor);
    let _off = ui.begin_disabled_with_cond(!picked);
    let deletes = editor.mode_takes(rc2k_program::editor::mode::HostEdits::HIDE);
    let take = super::commands::label_with_key(editor, Cmd::TakeAway);
    let hide = super::commands::label_with_key(editor, Cmd::Hide);
    let widths = super::layout::row_widths(ui, &[&take, &hide]);
    if super::layout::row_button(ui, 0, widths[0], &take) {
        super::commands::run(editor, Cmd::TakeAway);
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, take_away_tip(deletes));
    }
    if super::layout::row_button(ui, 1, widths[1], &hide) {
        super::commands::run(editor, Cmd::Hide);
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(
            ui,
            "Hides the picked faces in the view only (nothing is edited); Alt+H shows them again.",
        );
    }
}

/// The turn of the objects selected on the course: a slider (the turn is made when it is let go),
/// a notch each way, and R for the turn by the mouse. Nothing when no object is selected or the New
/// object tool is up (its own turn is the tool's).
fn turn_section(ui: &Ui, editor: &mut Editor) {
    if editor.tool == Tool::Object {
        return;
    }
    let objects = selected_objects(editor);
    let Some(&first) = objects.first() else {
        return;
    };
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text(format!(
        "{} selected",
        super::words::count(objects.len(), "object")
    ));
    if editor
        .objects
        .turning
        .as_ref()
        .is_some_and(|t| t.of_selection)
    {
        ui.text_colored(NOTICE, super::objects_ui::turning_note(editor));
        return;
    }
    let now = super::objects::degrees_of(rc2k_core::stage_edit::look::object_yaw(
        &editor.image.faces[first as usize],
    ))
    .round() as i32;
    let mut degrees = editor.objects.slide.unwrap_or(now);
    ui.set_next_item_width(ui.current_font_size() * 8.0);
    if ui.slider("Turn (degrees)##selected", 0, 359, &mut degrees) {
        editor.objects.slide = Some(degrees);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Turns the selected objects about their upright axis.");
    }
    if ui.is_item_deactivated_after_edit() {
        let to = editor.objects.slide.take().unwrap_or(degrees);
        turn_selected(editor, Turn::To(to as f32));
    }
    ui.same_line();
    if ui.small_button("-15##selected") {
        turn_selected(editor, Turn::By(-DEGREES_PER_NOTCH));
    }
    ui.same_line();
    if ui.small_button("+15##selected") {
        turn_selected(editor, Turn::By(DEGREES_PER_NOTCH));
    }
    if ui.button("Turn with the mouse (R)##selected") {
        begin_turn(editor);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Turns them as you move the mouse; Enter or a click keeps it, Esc gives it back.",
        );
    }
    pose_sliders(ui, editor, first);
}

/// The lean, its heading and the size of the selected objects: sliders that start from the first
/// one's and give all of them the value when let go (one step), as the turn's does.
fn pose_sliders(ui: &Ui, editor: &mut Editor, first: u32) {
    use super::objects::PosePart;
    use rc2k_core::stage_edit::object_pose::{Pose, times_of_size};
    let own = Pose::of(&editor.image.faces[first as usize]);
    for part in [PosePart::Lean, PosePart::Heading, PosePart::Size] {
        let mut value = match editor.objects.slide_pose {
            Some((slid, v)) if slid == part => v,
            _ => part.of(own),
        };
        let ((least, most), (label, done)) = (part.range(), part.label());
        ui.set_next_item_width(ui.current_font_size() * 8.0);
        if ui.slider(format!("{label}##selected"), least, most, &mut value) {
            editor.objects.slide_pose = Some((part, value));
        }
        if ui.is_item_deactivated_after_edit() {
            editor.objects.slide_pose = None;
            super::panel::pose_selected(editor, done, |pose| part.set(pose, value));
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, part.tip());
        }
        if part == PosePart::Size {
            ui.same_line();
            ui.text_disabled(format!("x{:.2}", times_of_size(part.set(own, value).size)));
        }
    }
    super::hint::note(
        ui,
        "R then X or Z tips them, R then S sizes them.",
        "The lean is how far the object tips from upright, about a level line of the heading given (0: \
         about the course's x axis). R, then X or Z, tips the selected objects about that axis of the \
         course with the mouse or typed degrees (Y turns them again); R, then S, sizes them (type how \
         many times the model). The race draws and hits them as they stand.",
    );
}

/// The selection's coordinates, each typed in place: a corner's own, or the centre of several
/// corners (a change moves them all by it). Several faces have no one position: only their count
/// is told (the switches and the texture are the sections' to change for all of them).
fn selection(ui: &Ui, editor: &mut Editor) {
    if editor.mode == Mode::Faces && editor.selected.len() > 1 {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(format!("{} faces selected", editor.selected.len()));
        return;
    }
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
            "{}: centre of {}",
            super::words::count(editor.selected.len(), "face"),
            super::words::count(points.len(), "point")
        ),
        _ => format!("{} corners: their centre", points.len()),
    });
    let busy = editor.grab.is_some() || editor.drag.is_some() || editor.turn_scale.is_some();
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
                "{} share these points and move with them (orange): {}{}",
                super::words::count(followers.len(), "other face"),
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

/// What the Take away / Delete button does (it is Delete when the open mode deletes the faces from
/// its document, Take away when the stage's edits list them as taken away).
pub(super) fn take_away_tip(deletes: bool) -> &'static str {
    if deletes {
        "Deletes the picked faces from the mod's document; the course is built again without them. Del does the same."
    } else {
        "Takes the picked faces out of the stage as an edit (the stage's own file keeps them): Del again puts them back."
    }
}

/// The switches of a face the Item panel offers: the name, the bits and what they do.
const SWITCHES: [(&str, u16, &str); 3] = [
    (
        "Solid wall",
        switch::SOLID_WALL,
        "An invisible wall along this face's edges: a car whose wheel crosses one is stopped. The face still draws and can be driven on.",
    ),
    (
        "The car does not drive on it",
        switch::NO_DRIVE,
        "The car does not drive on this face: it is only drawn (a fence, a wall, scenery).",
    ),
    (
        "Wet surface (grip)",
        switch::WET,
        "The wheels grip this face as wet ground, whatever its texture. Only the grip changes, not how it looks.",
    ),
];

/// How a switch stands over several faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    /// All the faces have it.
    On,
    /// None has it.
    Off,
    /// Some have it, some do not.
    Mixed,
}

impl Stand {
    /// The state of the bits `mask` over the faces' switches.
    fn of(switches: &[u16], mask: u16) -> Self {
        Self::of_flags(switches.iter().map(|&s| s & mask == mask))
    }

    /// The state of a flag over faces: `Off` for none at all.
    pub(super) fn of_flags(flags: impl IntoIterator<Item = bool>) -> Self {
        let (mut on, mut all) = (0, 0);
        for flag in flags {
            all += 1;
            on += usize::from(flag);
        }
        match on {
            0 => Self::Off,
            n if n == all => Self::On,
            _ => Self::Mixed,
        }
    }
}

/// The picked face: what it is, taking it away, and its switches. With several faces selected, what
/// they share is edited for all of them at once (a switch they differ in shows "mixed"; a click sets
/// it on all), and the places are not offered.
fn face(ui: &Ui, editor: &mut Editor) {
    let several = editor.selected.len() > 1;
    if several {
        let _wrap = ui.push_text_wrap_pos(0.0);
        let away = editor
            .selected
            .iter()
            .filter(|&&f| editor.session.is_removed(f))
            .count();
        ui.text(format!(
            "{} faces selected{} - what is changed here changes all of them in one step",
            editor.selected.len(),
            if away > 0 {
                format!(" ({away} taken away)")
            } else {
                String::new()
            }
        ));
    } else {
        match &editor.facts {
            Some(facts) => {
                let _wrap = ui.push_text_wrap_pos(0.0);
                for line in &facts.lines {
                    ui.text(line);
                }
                for line in &facts.details {
                    ui.text_disabled(line);
                }
            }
            None => ui.text_disabled("Click a face to see what it is."),
        }
    }
    {
        let _off = ui.begin_disabled_with_cond(super::panel::faces_to_act_on(editor).is_empty());
        if ui.button("Next face under cursor") {
            next_hit(editor, false);
        }
    }
    // The switches of the selected faces.
    let switches: Vec<u16> = super::panel::looks_to_change(editor)
        .iter()
        .filter_map(|&f| editor.image.faces.get(f as usize))
        .map(rc2k_core::stage_edit::image::switches)
        .collect();
    let _off = ui.begin_disabled_with_cond(switches.is_empty());
    for (name, mask, what) in SWITCHES {
        let stand = if switches.is_empty() {
            Stand::Off
        } else {
            Stand::of(&switches, mask)
        };
        let mut on = stand == Stand::On;
        let label = if stand == Stand::Mixed {
            format!("{name} (mixed)##{mask}")
        } else {
            name.to_owned()
        };
        if ui.checkbox(label, &mut on) {
            // A mixed switch is put on all by the first click.
            if on {
                switch_selected(editor, mask, 0);
            } else {
                switch_selected(editor, 0, mask);
            }
        }
        // Also while no face is picked (the switches are then greyed out).
        if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
            super::hint::tip(ui, what);
        }
    }
    drop(_off);
    {
        let _off = ui.begin_disabled_with_cond(super::panel::looks_to_change(editor).is_empty());
        if ui.button("Light shaft") {
            super::light_shaft_ui::make(editor);
        }
        if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
            super::hint::tip(ui, LIGHT_SHAFT_TIP);
        }
    }
}

/// What the Light shaft button says it does.
const LIGHT_SHAFT_TIP: &str = "Makes the selected faces light shafts, like the game's god rays: no picture of their own, a light-adding texture fading from clear at the foot to part of full at the top, and not driven on. Draw the face first (New face), leaning, a few metres wide and tall.";

/// The light the corners picked (Tab picks corners; in face mode every corner of the selected faces)
/// are drawn with: 0 is dark, 255 full. Each is set to a value, or darkened or lightened by a step;
/// every face that uses a corner's point takes it, and one step undoes it.
fn light(ui: &Ui, editor: &mut Editor) {
    let points = editor.moving_points();
    let range = light_range(&editor.image, &editor.users, &points, |f| {
        !editor.session.is_removed(f)
    });
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(match range {
            None => "Pick corners (Tab) or faces to light them.".to_owned(),
            Some((low, high)) if low == high => format!(
                "{}, light {low}",
                super::words::count(points.len(), "point")
            ),
            Some((low, high)) => format!(
                "{}, light mixed {low}..{high}",
                super::words::count(points.len(), "point")
            ),
        });
    }
    // The field shows the light the picked corners have now (the first corner's, when they differ),
    // whenever the pick or their light changes; typing in it changes neither.
    let shown = range.map(|range| {
        let first = points
            .iter()
            .find_map(|&p| {
                light_range(&editor.image, &editor.users, &[p], |f| {
                    !editor.session.is_removed(f)
                })
            })
            .map_or(range.0, |(low, _)| low);
        (points.clone(), range, first)
    });
    if let Some((places, range, first)) = shown {
        if editor.light_seen.as_ref() != Some(&(places.clone(), range)) {
            editor.light_value = i32::from(first);
            editor.light_seen = Some((places, range));
        }
    } else {
        editor.light_seen = None;
    }
    let _off = ui.begin_disabled_with_cond(range.is_none());
    // The slider sets the light when it is let go (typing a value with Ctrl+click and Enter too).
    ui.set_next_item_width(ui.content_region_avail()[0] * 0.5);
    ui.slider("Light##value", 0, 255, &mut editor.light_value);
    if ui.is_item_deactivated_after_edit() {
        light_corners(
            editor,
            LightEdit::Set(editor.light_value.clamp(0, 255) as u8),
        );
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(
            ui,
            "Sets the light of the picked corners when it is let go (0 is dark, 255 full).",
        );
    }
    let step = editor.light_step.clamp(1, 128) as i16;
    if ui.button("Darken") {
        light_corners(editor, LightEdit::Step(-step));
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(
            ui,
            format!("Every picked corner's light goes down by the step ({step}). Key: [."),
        );
    }
    ui.same_line();
    if ui.button("Lighten") {
        light_corners(editor, LightEdit::Step(step));
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(
            ui,
            format!("Every picked corner's light goes up by the step ({step}). Key: ]."),
        );
    }
    ui.same_line();
    ui.set_next_item_width(ui.content_region_avail()[0] * 0.6);
    ui.slider("Step##step", 1, 128, &mut editor.light_step);
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, STEP_TIP);
    }
    if editor.mode_takes(HostEdits::LAMP) {
        lamp(ui, editor, &points);
    }
}

/// The lamp light of the picked corners, where the open mode takes it over (the join editor): set
/// to the field's value, or cleared.
fn lamp(ui: &Ui, editor: &mut Editor, points: &[u32]) {
    ui.separator();
    let range = lamp_range(&editor.image, &editor.users, points, |f| {
        !editor.session.is_removed(f)
    });
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(LAMP_NOTE);
        ui.text_disabled(match range {
            None => "No lamp light to show: pick corners or faces.".to_owned(),
            Some((0, 0)) => "Lamp light: none.".to_owned(),
            Some((low, high)) if low == high => format!("Lamp light {low}."),
            Some((low, high)) => format!("Lamp light mixed {low}..{high}."),
        });
    }
    ui.set_next_item_width(ui.content_region_avail()[0] * 0.5);
    ui.slider("Lamp##lamp_value", 1, 255, &mut editor.lamp_value);
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, LAMP_VALUE_TIP);
    }
    if ui.button("Set lamp light") {
        editor.ask_mode(HostEditIn::LampTo(editor.lamp_value.clamp(1, 255) as u8));
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, SET_LAMP_TIP);
    }
    ui.same_line();
    if ui.button("Clear lamp light") {
        editor.ask_mode(HostEditIn::LampTo(0));
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, CLEAR_LAMP_TIP);
    }
}

/// What the Light section says of lamp light.
const LAMP_NOTE: &str = "Lamp light: the light of a night stage's street lamps. A lamp-lit face adds \
     the stage's lamp colours to the light of its corners, by an amount at each corner (0 none, 255 full). \
     The builder fades it out along a road from a lamp-lit stage end.";
/// What the lamp field's tooltip says.
const LAMP_VALUE_TIP: &str =
    "The lamp light Set lamp light gives the picked corners (1 faint, 255 full).";
/// What the Set lamp light button's tooltip says.
const SET_LAMP_TIP: &str = "Gives the picked corners (in face mode every corner of the selected faces) the lamp light in the field, so the faces are lamp lit. Seen at night, where the stage has lamps.";
/// What the Clear lamp light button's tooltip says.
const CLEAR_LAMP_TIP: &str = "Takes the lamp light off the picked corners (in face mode every corner of the selected faces).";

/// What the step's tooltip says.
const STEP_TIP: &str = "How much Darken and Lighten change the light of the picked corners each press (0 is dark, 255 full).";
