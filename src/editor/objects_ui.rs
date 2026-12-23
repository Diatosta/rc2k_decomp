//! The Objects window, built like the Textures window: a filter, the groups (This stage's, All,
//! Trees, Buildings, Vehicles, Signs, People, Animals, Others and the groups mods name) and a grid of the objects' pictures with their names. A
//! click chooses the object the New object tool puts down (or a line of poles stands). The objects
//! the game's files could not give are named once in the Messages window.

use super::objects::Entry;
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{Condition, MouseButton, Ui, WindowFlags};
use rc2k_core::stage_edit::object_groups;

/// The colours of the chosen object's frame, a hovered one's and a picture not yet made.
const CHOSEN: [f32; 4] = [1.0, 0.8, 0.2, 1.0];
const HOVERED: [f32; 4] = [0.9, 0.9, 1.0, 0.9];
const BACK: [f32; 4] = [0.1, 0.1, 0.12, 1.0];
/// The grid's cell side in font heights, the room under a picture for its name, and the filter's width.
const CELL_EMS: f32 = 5.2;
const FILTER_EMS: f32 = 11.0;

/// What the window offers: the objects of the stage being edited, all of them, or a group.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    ThisStage,
    All,
    /// A group's tab, by the name it is shown with.
    Group(String),
}

impl Tab {
    fn label(&self) -> &str {
        match self {
            Tab::ThisStage => "This stage's",
            Tab::All => "All",
            Tab::Group(name) => name,
        }
    }
}

/// The window's state.
pub struct ObjectsWindow {
    /// Whether the window is open.
    pub open: bool,
    text: String,
    tab: Tab,
    /// The unreadable objects were named in the Messages window already.
    told: bool,
}

impl Default for ObjectsWindow {
    fn default() -> Self {
        Self {
            open: true,
            text: String::new(),
            tab: Tab::default(),
            told: false,
        }
    }
}

/// Whether the window is of use with the tool that is up: objects are put down by the New object
/// tool, and a line of poles stands one.
pub(super) fn wanted(editor: &Editor) -> bool {
    editor.tool == Tool::Object || (editor.tool == Tool::Line && super::lines::poles_up(editor))
}

/// The window, docked under the view by default as the Textures window is.
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &super::layout::Frame, refit: bool) {
    if !editor.objects_window.open || !wanted(editor) {
        return;
    }
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let (dock_at, dock_size) = frame.browser_place(editor.panels.shelf, editor.panels.item);
    let (first_at, first_size) = frame.first_of("objects", dock_at, dock_size);
    let (at, put) = frame.place(&editor.panels.objects_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.objects_at, first_size, when);
    let flags = editor.panels.objects_at.flags()
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_SCROLL_WITH_MOUSE;
    let mut open = true;
    let drawn = ui
        .window("Objects##edit_objects")
        .opened(&mut open)
        .flags(flags)
        .size(size, grown)
        .position(at, put)
        .bg_alpha(1.0)
        .build(|| {
            editor.panels.objects_at.track(ui);
            body(ui, editor);
        });
    editor.panels.objects_at.collapsed = drawn.is_none();
    editor.objects_window.open = open;
}

/// The Item panel's part: what is chosen, and the button that opens the window.
pub(super) fn item_part(ui: &Ui, editor: &mut Editor) {
    editor.objects.catalogue.step();
    if let Some(progress) = editor.objects.catalogue.progress() {
        ui.text(progress);
    }
    let label = if editor.objects_window.open {
        "Close the Objects window"
    } else {
        "Open the Objects window"
    };
    if ui.button(label) {
        editor.objects_window.open = !editor.objects_window.open;
    }
}

/// The stages and models that could not be read, named once in the Messages window when the list
/// is complete.
fn tell_unreadable(editor: &mut Editor) {
    let window = &mut editor.objects_window;
    let catalogue = &editor.objects.catalogue;
    if window.told || !catalogue.is_ready() {
        return;
    }
    window.told = true;
    if catalogue.unreadable.is_empty() {
        return;
    }
    editor.message = format!(
        "The Objects window lists no objects from what could not be read: {}",
        catalogue.unreadable.join("; ")
    );
}

/// The window's contents: the filter and the groups, then the grid.
fn body(ui: &Ui, editor: &mut Editor) {
    editor.objects.catalogue.step();
    tell_unreadable(editor);
    let em = ui.current_font_size();
    ui.set_next_item_width(em * FILTER_EMS);
    ui.input_text("Filter", &mut editor.objects_window.text)
        .build();
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Shows only the objects whose names contain this text.");
    }
    ui.same_line();
    if let Some(progress) = editor.objects.catalogue.progress() {
        ui.text_disabled(progress);
    }
    let here = super::objects::kinds_here(editor);
    let tabs = group_tabs(editor);
    let tab = editor.objects_window.tab.clone();
    let text = editor.objects_window.text.trim().to_lowercase();
    let shown: Vec<&Entry> = editor
        .objects
        .catalogue
        .entries
        .iter()
        .filter(|e| match &tab {
            Tab::ThisStage => here.contains_key(&e.choice.kind),
            Tab::All => true,
            Tab::Group(name) => group_of(e).eq_ignore_ascii_case(name),
        })
        .filter(|e| matches(e, &text))
        .collect();
    let mut chosen_tab = tab;
    if let Some(_bar) = ui.tab_bar("##object_groups") {
        let all = [Tab::ThisStage, Tab::All]
            .into_iter()
            .chain(tabs.into_iter().map(Tab::Group));
        for each in all {
            if ui.tab_item(each.label()).is_some() {
                chosen_tab = each;
            }
        }
    }
    editor.objects_window.tab = chosen_tab;
    let mut chosen = None;
    let mut fly_to = None;
    grid(ui, editor, &shown, &here, &mut chosen, &mut fly_to);
    if let Some(kind) = chosen {
        editor.objects.kind = Some(kind);
    }
    if let Some(kind) = fly_to {
        super::tool_ui::look_at_kind(editor, kind);
    }
}

/// The group tabs: the game's, then the names the mods in force gave their objects.
fn group_tabs(editor: &Editor) -> Vec<String> {
    object_groups::tab_names(
        editor
            .objects
            .catalogue
            .entries
            .iter()
            .filter_map(|e| e.group.as_deref()),
    )
}

/// The group an object is listed in, by its name (a mod's own spelling for a name it made).
fn group_of(entry: &Entry) -> String {
    if let Some(name) = &entry.group {
        return object_groups::Group::named(name)
            .map_or_else(|| name.clone(), |g| g.label().to_owned());
    }
    if entry.from_mod.is_some() {
        // A mod's model that names no group: the table is of the game's objects only.
        return object_groups::Group::Others.label().to_owned();
    }
    object_groups::group_of_game_object(entry.choice.kind)
        .label()
        .to_owned()
}

/// Whether the filter text `text` (lower case; empty matches all) is in the object's name, its group,
/// or where it stands.
fn matches(entry: &Entry, text: &str) -> bool {
    text.is_empty()
        || [entry.name(), group_of(entry), entry.where_it_is()]
            .iter()
            .any(|part| part.to_lowercase().contains(text))
}

/// The grid of the objects' pictures, each with its name under it; only the rows in view are drawn.
fn grid(
    ui: &Ui,
    editor: &Editor,
    shown: &[&Entry],
    here: &std::collections::BTreeMap<u32, usize>,
    chosen: &mut Option<u32>,
    fly_to: &mut Option<u32>,
) {
    let em = ui.current_font_size();
    let side = em * CELL_EMS;
    let name_room = ui.text_line_height_with_spacing();
    let cell = [side + 4.0, side + name_room + 4.0];
    ui.child_window("object grid")
        .size([0.0, ui.content_region_avail()[1].max(cell[1])])
        .border(true)
        .build(ui, || {
            if shown.is_empty() {
                ui.text_disabled(if editor.objects.catalogue.is_ready() {
                    "No object matches."
                } else {
                    "Reading the objects..."
                });
            }
            let origin = ui.cursor_screen_pos();
            let columns = ((ui.content_region_avail_width() / cell[0]) as usize).max(1);
            let rows = shown.len().div_ceil(columns);
            let view = ui.window_size()[1];
            let first_row = (ui.scroll_y() / cell[1]) as usize;
            let last_row = (((ui.scroll_y() + view) / cell[1]) as usize + 1).min(rows);
            for row in first_row..last_row {
                for column in 0..columns {
                    let at = row * columns + column;
                    let Some(entry) = shown.get(at) else {
                        break;
                    };
                    let pos = [
                        origin[0] + column as f32 * cell[0],
                        origin[1] + row as f32 * cell[1],
                    ];
                    let _id = ui.push_id(at);
                    object_cell(ui, editor, entry, here, pos, side, chosen, fly_to);
                }
            }
            // The rows past the ones drawn are the grid's room, for the scrollbar.
            ui.set_cursor_screen_pos([origin[0], origin[1] + rows as f32 * cell[1] - 1.0]);
            ui.dummy([1.0, 1.0]);
        });
}

/// One object's picture at `pos`, its frame and name, and what a click or right click on it asked.
#[allow(clippy::too_many_arguments)] // The cell's place and the two answers it gives back.
fn object_cell(
    ui: &Ui,
    editor: &Editor,
    entry: &Entry,
    here: &std::collections::BTreeMap<u32, usize>,
    pos: [f32; 2],
    side: f32,
    chosen: &mut Option<u32>,
    fly_to: &mut Option<u32>,
) {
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
    let name = fitted_name(ui, &short_name(entry), side);
    ui.set_cursor_screen_pos([pos[0], pos[1] + side + 1.0]);
    ui.text_disabled(name);
    if hovered {
        ui.tooltip(|| {
            ui.text(entry.name());
            ui.text_disabled(format!(
                "{}; {:.1} m across, {:.1} m high; {}",
                group_of(entry),
                entry.size.0,
                entry.size.1,
                entry.where_it_is()
            ));
            ui.text_disabled(match &entry.from_mod {
                Some((id, _)) => format!("Added by a mod: {id}"),
                None => format!(
                    "Drawn with the pictures of stage {} (a stage keeps its own where it has one)",
                    super::words::stage(entry.source)
                ),
            });
            if let Some(n) = here.get(&entry.choice.kind) {
                ui.text(format!("{n} in this stage (right-click: show one)"));
            }
        });
    }
    if pressed {
        *chosen = Some(entry.choice.kind);
    }
    if hovered && ui.is_mouse_clicked(MouseButton::Right) {
        *fly_to = Some(entry.choice.kind);
    }
}

/// What is written under the picture: the object's number, or a mod's model's title.
fn short_name(entry: &Entry) -> String {
    match &entry.from_mod {
        Some((_, title)) => title.clone(),
        None => entry.choice.kind.to_string(),
    }
}

/// `name` cut with dots to fit `width`.
fn fitted_name(ui: &Ui, name: &str, width: f32) -> String {
    if ui.calc_text_size(name)[0] <= width {
        return name.to_owned();
    }
    let mut cut: Vec<char> = name.chars().collect();
    while cut.pop().is_some() {
        let shorter = cut.iter().collect::<String>() + "...";
        if ui.calc_text_size(&shorter)[0] <= width {
            return shorter;
        }
    }
    String::new()
}

/// What the change of an object being turned, tipped or sized (R) is at, for the panels.
pub(super) fn turning_note(editor: &Editor) -> String {
    use super::objects::Axis;
    let tool = &editor.objects;
    let Some(turning) = &tool.turning else {
        return String::new();
    };
    let now = match turning.axis {
        Axis::Upright => format!("{:.0} degrees", tool.degrees),
        Axis::Level(_) if turning.absolute => format!("tip set to {:.0} degrees", turning.amount),
        Axis::Level(_) => format!("{:.0} degrees more", turning.amount),
        Axis::Size => format!(
            "x{:.2}",
            rc2k_core::stage_edit::object_pose::times_of_size(turning.amount.round() as u8)
        ),
    };
    let typed = if turning.typed.is_empty() {
        String::new()
    } else {
        format!(", typed \"{}\"", turning.typed)
    };
    let mut what = turning.axis.what().to_owned();
    if let Some(first) = what.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    format!(
        "{what}: {now}{typed} (X, Z tip, Y turns, S sizes; Enter or a click keeps it, Esc gives it back)"
    )
}

/// The New object tool's lean, heading and size: sliders, and the kind's usual size again.
pub(super) fn tool_pose_sliders(ui: &Ui, editor: &mut Editor, usual: u8) {
    use super::objects::PosePart;
    use rc2k_core::stage_edit::object_pose::times_of_size;
    let tool = &mut editor.objects;
    let pose = tool.record_pose(usual);
    for part in [PosePart::Lean, PosePart::Heading, PosePart::Size] {
        let mut value = part.of(pose);
        let ((least, most), (label, _)) = (part.range(), part.label());
        ui.set_next_item_width(ui.current_font_size() * 8.0);
        if ui.slider(label, least, most, &mut value) {
            let set = part.set(pose, value);
            tool.lean = set.lean;
            tool.lean_heading = set.lean_heading;
            if part == PosePart::Size {
                tool.size = Some(set.size);
            }
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, part.tip());
        }
        if part == PosePart::Size {
            ui.same_line();
            ui.text_disabled(format!("x{:.2}", times_of_size(pose.size)));
        }
    }
    if tool.size.is_some() {
        if ui.small_button("Usual size") {
            tool.size = None;
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, "Goes back to the kind's usual size.");
        }
    }
}
