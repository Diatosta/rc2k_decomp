//! The tools' own options in the N panel: what the move tool moves and by how much, what a new
//! face or wall looks like and the points picked for it.

use super::browser::surface_words;
use super::panel::{make_new, nudge, switch_mode, units_text};
use super::state::{Editor, Mode, Tool};
use crate::platform::ffi::imgui::ui::{MouseButton, Ui};
use rc2k_core::stage_edit::build::{Corner, stands_away_from_road};
use rc2k_core::stage_edit::default_lists::ground_of;
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::look::Look;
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
}

/// The button that gives new faces the picked face's look.
fn new_look_copy(ui: &Ui, editor: &mut Editor) {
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
    if editor.wall_thickness > 0.0 {
        // A block's sides and top have their pickers below.
        new_look_copy(ui, editor);
    } else {
        new_look_ui(ui, editor);
    }
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if ui.input_float("Height (units)", &mut editor.wall_height) {
        editor.wall_height = editor.wall_height.max(SMALLEST_STEP);
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("The first band's height (all of the wall with one band, as at first); more bands go above it, see Bands.");
    }
    ui.same_line();
    ui.checkbox("Solid", &mut editor.wall_solid);
    bands_ui(ui, editor);
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if ui.input_float("Thickness (m)", &mut editor.wall_thickness) {
        editor.wall_thickness = editor.wall_thickness.max(0.0);
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(THICKNESS_HELP);
    }
    if editor.wall_thickness > 0.0 {
        let automatic = editor.wall_stands.is_none();
        let now = wall_stands(editor);
        if let Some(stands) = stands_ui(ui, now, automatic) {
            editor.wall_stands = Some(stands);
        }
        if !automatic && ui.button("Stands: choose by the road again") {
            editor.wall_stands = None;
        }
        {
            let _id = ui.push_id("wall sides");
            let look = Look {
                texture: editor.new_look.texture,
                ..Look::default()
            };
            super::lines::look_picker(ui, editor, "Sides", "none chosen", look, |editor, look| {
                editor.new_look.texture = look.texture;
            });
        }
        {
            let _id = ui.push_id("wall top");
            let look = Look {
                texture: editor.wall_top,
                ..Look::default()
            };
            super::lines::look_picker(ui, editor, "Top", "like the sides", look, |editor, look| {
                editor.wall_top = look.texture;
            });
        }
        let _off = ui.begin_disabled_with_cond(editor.wall_top == 0);
        if ui.button("Top like the sides") {
            editor.wall_top = 0;
        }
    }
    ui.checkbox("Snap to the ground's corners", &mut editor.wall_snap);
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Each click goes to the nearest corner of the ground within the reach, and between two clicks the \
             wall runs along the ground's edges (the way the Lines tool's fences do), so that it cuts no face and \
             stands on the ground's corners, following the road's heights. Off: the nearest corner of the face clicked.",
        );
    }
    if editor.wall_snap
        && let Some(mm) = super::lines::metres_field(ui, "Reach (m)##wallreach", editor.wall_reach)
    {
        editor.wall_reach = mm.clamp(
            rc2k_core::stage_edit::lines_follow::LEAST_REACH,
            rc2k_core::stage_edit::lines_follow::MOST_REACH,
        );
    }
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

/// The colours of the object grid: the chosen object's frame, the hovered one's, a picture not made yet.
const CHOSEN: [f32; 4] = [1.0, 0.8, 0.2, 1.0];
const HOVERED: [f32; 4] = [0.9, 0.9, 1.0, 0.9];
const BACK: [f32; 4] = [0.1, 0.1, 0.12, 1.0];
/// The grid's cell side in pixels at the standard font size, and the room it is given in rows.
const OBJECT_CELL: f32 = 5.2;
const OBJECT_ROWS: f32 = 4.5;

/// The New object tool's part of the window: the objects of the game's stages (a picture and the kind
/// of each), the one chosen, the way it is turned.
fn object_tool(ui: &Ui, editor: &mut Editor) {
    use super::objects::{DEGREES_PER_NOTCH, kinds_here};
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(
            "1. Choose an object below (any stage's). 2. Turn it: the slider, R and the mouse (Enter or a click keeps \
             it, Esc gives it back, type degrees), or Shift and the wheel. 3. Click the ground: the object stands \
             on the face under the click. Ctrl+Z takes it back.",
        );
    }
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
    ui.same_line();
    if ui.small_button("+15") {
        editor.objects.turn_by(DEGREES_PER_NOTCH);
    }
    if let Some(turning) = &editor.objects.turning {
        ui.text_colored(
            [1.0, 0.8, 0.2, 1.0],
            format!(
                "Turning: {:.0} degrees{} (Enter or a click keeps it, Esc gives it back)",
                editor.objects.degrees,
                if turning.typed.is_empty() {
                    String::new()
                } else {
                    format!(", typed \"{}\"", turning.typed)
                }
            ),
        );
    } else if ui.button("Turn with the mouse (R)") {
        super::panel::begin_turn(editor);
    }
    object_grid(ui, editor);
}

/// The grid of the game's objects (a picture each): the one clicked is the chosen object.
pub(super) fn object_grid(ui: &Ui, editor: &mut Editor) {
    let here = super::objects::kinds_here(editor);
    ui.checkbox("Only this stage's objects", &mut editor.objects.only_here);
    ui.separator();
    let cell = ui.current_font_size() * OBJECT_CELL;
    let mut chosen = None;
    let mut fly_to = None;
    ui.child_window("object grid")
        .size([0.0, cell * OBJECT_ROWS])
        .border(true)
        .build(ui, || {
            let origin = ui.cursor_screen_pos();
            let columns = ((ui.content_region_avail_width() / cell) as usize).max(1);
            let side = cell - 4.0;
            let shown = editor.objects.catalogue.entries.iter().filter(|e| {
                !editor.objects.only_here || here.contains_key(&e.choice.kind)
            });
            let mut count = 0;
            for (at, entry) in shown.enumerate() {
                count = at + 1;
                let pos = [
                    origin[0] + (at % columns) as f32 * cell,
                    origin[1] + (at / columns) as f32 * cell,
                ];
                let _id = ui.push_id(at);
                ui.set_cursor_screen_pos(pos);
                match super::thumbs::look_object(entry.choice.kind, &entry.thumb) {
                    super::thumbs::Look::Ready {
                        page,
                        top_left,
                        bottom_right,
                    } => {
                        ui.image_config(page, [side, side])
                            .uv0(top_left)
                            .uv1(bottom_right)
                            .build();
                    }
                    _ => {
                        ui.dummy([side, side]);
                        let (a, b) = (ui.item_rect_min(), ui.item_rect_max());
                        ui.get_window_draw_list()
                            .add_rect(a, b, BACK)
                            .filled(true)
                            .build();
                    }
                }
                ui.set_cursor_screen_pos(pos);
                let pressed = ui.invisible_button("##object", [side, side]);
                let hovered = ui.is_item_hovered();
                let marked = editor.objects.kind == Some(entry.choice.kind);
                if marked || hovered {
                    ui.get_window_draw_list()
                        .add_rect(
                            pos,
                            [pos[0] + side, pos[1] + side],
                            if marked { CHOSEN } else { HOVERED },
                        )
                        .thickness(2.0)
                        .build();
                }
                if hovered {
                    ui.tooltip(|| {
                        ui.text(entry.name());
                        ui.text_disabled(format!(
                            "{:.1} m across, {:.1} m high; {}",
                            entry.size.0,
                            entry.size.1,
                            entry.where_it_is()
                        ));
                        ui.text_disabled(match &entry.from_mod {
                            Some((id, _)) => format!("Added by a mod: {id}"),
                            None => format!(
                                "Drawn with the pictures of stage {} (a stage keeps its own where it has one)",
                                entry.source
                            ),
                        });
                        if let Some(n) = here.get(&entry.choice.kind) {
                            ui.text(format!("{n} in this stage (right-click: show one)"));
                        }
                    });
                }
                if pressed {
                    chosen = Some(entry.choice.kind);
                }
                if hovered && ui.is_mouse_clicked(MouseButton::Right) {
                    fly_to = Some(entry.choice.kind);
                }
            }
            if count == 0 && editor.objects.catalogue.is_ready() {
                ui.text_disabled("No object matches.");
            }
            let rows = count.div_ceil(columns);
            ui.set_cursor_screen_pos([origin[0], origin[1] + rows as f32 * cell - 1.0]);
            ui.dummy([1.0, 1.0]);
        });
    if let Some(kind) = chosen {
        editor.objects.kind = Some(kind);
    }
    if let Some(kind) = fly_to {
        look_at_kind(editor, kind);
    }
    let unreadable = &editor.objects.catalogue.unreadable;
    if !unreadable.is_empty() {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(
            WARNING,
            format!(
                "{} object(s) of the game could not be read (see rc2k.log):",
                unreadable.len()
            ),
        );
        for line in unreadable {
            ui.text_disabled(line);
        }
    }
}

/// Flies the camera to an object of kind `kind` the stage has, if it has one.
fn look_at_kind(editor: &mut Editor, kind: u32) {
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
        Tool::Wall => wall_tool(ui, editor),
        Tool::Object => object_tool(ui, editor),
        Tool::Line => super::lines::options(ui, editor),
        Tool::Sculpt => super::sculpt::options(ui, editor),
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

/// What the Thickness fields say, as a tooltip.
pub(super) const THICKNESS_HELP: &str = "How thick the wall is, in metres. 0 makes one thin face seen from both sides. Above 0 \
     it is a solid block that thick, with a top and two ends, mitred where the line bends. Where the block stands \
     is the choice below: centred on the line, or all to one side of it with its inner face on the line (the ground's \
     wall bits are on the line, so a car meets that face, not the inside of the block).";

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
        ui.tooltip_text(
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

/// The choice of a block's side now: the one picked, else the one the road gives (away from it).
pub(super) fn wall_stands(editor: &Editor) -> Stands {
    editor.wall_stands.unwrap_or_else(|| {
        let class = |texture: u16| {
            editor
                .textures
                .iter()
                .find(|t| t.texture == texture)
                .and_then(|t| ground_of(&t.surfaces))
        };
        stands_away_from_road(&editor.image, &editor.users, &editor.wall_run, &class)
    })
}

/// The colours of a block's picture and of the line's arrow.
const BLOCK: [f32; 4] = [0.55, 0.55, 0.65, 1.0];
const ARROW: [f32; 4] = [1.0, 0.8, 0.2, 1.0];

/// The wall's bands: those above the first (height and texture each), "Add a band" and "Take the
/// bands from the picked wall" (a wall of the stage: its bands' heights and pictures and its flags).
fn bands_ui(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::build::{MOST_BANDS, bands_of_wall};
    use rc2k_core::stage_edit::thick_wall::Band;
    ui.text(format!(
        "Bands above the first: {} (a stack from the ground up, like the game's tree walls)",
        editor.wall_bands.len()
    ));
    let mut remove = None;
    for k in 0..editor.wall_bands.len() {
        let _id = ui.push_id(2000 + k as i32);
        let mut height = editor.wall_bands[k].height as f32;
        ui.set_next_item_width(ui.current_font_size() * 5.0);
        if ui.input_float("high", &mut height) {
            editor.wall_bands[k].height = f64::from(height.max(SMALLEST_STEP));
        }
        ui.same_line();
        let mut texture = i32::from(editor.wall_bands[k].texture);
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        ui.input_int("texture", &mut texture);
        if ui.is_item_deactivated_after_edit() {
            let table = editor.texture_table();
            match u16::try_from(texture)
                .ok()
                .filter(|&t| t != 0 && table.get(usize::from(t)).is_some_and(|&kind| kind != 0))
            {
                Some(t) => editor.wall_bands[k].texture = t,
                None => editor.refuse(format!(
                    "not changed: the stage's list has no texture {texture}"
                )),
            }
        }
        ui.same_line();
        if ui.button("Take away") {
            remove = Some(k);
        }
    }
    if let Some(k) = remove {
        editor.wall_bands.remove(k);
    }
    {
        let _off = ui.begin_disabled_with_cond(editor.wall_bands.len() + 1 >= MOST_BANDS);
        if ui.button("Add a band (with the chosen texture)") {
            let texture = editor
                .chosen_texture
                .filter(|&t| t != 0)
                .unwrap_or(editor.new_look.texture);
            editor.wall_bands.push(Band {
                height: 1.0,
                texture,
            });
        }
    }
    let wall = editor
        .selected
        .iter()
        .next()
        .copied()
        .or_else(|| editor.picked_face());
    let _off = ui.begin_disabled_with_cond(wall.is_none());
    if ui.button("Take the bands from the picked wall") {
        let Some(face) = wall else {
            return;
        };
        match bands_of_wall(&editor.image, &editor.users, face) {
            Ok(found) => {
                editor.new_look = found.look;
                editor.wall_height = found.height as f32;
                editor.wall_bands = found.more;
                editor.refusal = None;
                editor.message = format!(
                    "the bands of face {face} taken: {} band(s) with its picture and flags{}",
                    editor.wall_bands.len() + 1,
                    if found.cut {
                        " (the highest ones were left out: a wall has four bands at most)"
                    } else {
                        ""
                    }
                );
            }
            Err(why) => editor.refuse(format!("no bands taken: {why}")),
        }
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Select a face of a wall (Move tool), then this: the first band's height, picture and flags and the bands \
             above it (faces standing on it) become this wall's. A canopy that leans over is not taken.",
        );
    }
}
