//! The editor's windows, laid out as Blender lays out its own: a tool shelf on the left (T), the Item
//! panel on the right (N), a status bar along the bottom, the mode at the top right of the view,
//! and the help in a window of its own (F1). The windows keep to the display's size and the
//! places they are given are remembered by the debug UI's own settings.

use super::commands;
use super::panel::{
    Screen, blender_keys, close_question, merge_menu, mouse, overlay, picking_marks, redo,
    save_now, undo,
};
use super::state::{self, Editor, Target, Tool};
use super::{help, item_panel};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::{
    Condition, ItemHoveredFlags, MouseButton, StyleColor, TreeNodeFlags, Ui, WindowFlags,
};
use rc2k_core::stage_edit::camera_view;
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::weld::MergeKind;
use rc2k_core::stage_edit::window_fit::first_place;
use rc2k_core::stage_edit::window_places;
use rc2k_program::editor::mode::HostEdits;

/// The Item panel's and the shelf's widths, and the help's, at the font size the layout was made
/// for (13 pixels); they grow with the font and never take more than a share of the display (a
/// side panel at most a third, `window_places::SIDE_SHARE`, also when the player widens it).
const ITEM_WIDTH: f32 = 340.0;
const SHELF_WIDTH: f32 = 190.0;
const ITEM_SHARE: f32 = window_places::SIDE_SHARE;
const SHELF_SHARE: f32 = 0.26;
/// The texture browser's window, in font heights: its height, and the least width it is docked with.
const BROWSER_EMS: f32 = 17.0;
const BROWSER_LEAST_EMS: f32 = 30.0;
/// The outliner's width at first, as a share of the Item panel's, and how far each window that opens
/// centred in the view steps from the one before, in font heights.
const OUTLINER_SHARE: f32 = 0.8;
const CASCADE_EMS: f32 = 2.0;
/// The look of the window's background.
const BACKGROUND: f32 = 1.0;
/// The colour of a refusal, of an ordinary line of the status bar and of the tool's keys.
pub(super) const REFUSED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
const STATUS: [f32; 4] = [0.75, 0.95, 0.8, 1.0];
/// The colour of a lit button (the tool that is up, a window that is open).
pub(super) const LIT: [f32; 4] = [0.25, 0.45, 0.75, 1.0];
/// The colour of a mark that edits are unsaved.
const UNSAVED: [f32; 4] = [1.0, 0.75, 0.25, 1.0];

/// The display as the windows are laid out in it.
pub(super) struct Frame {
    pub width: f32,
    pub height: f32,
    /// The font size over the one the sizes above are for.
    pub scale: f32,
    /// Where the panels start from the top (under the mode's line).
    top: f32,
    /// The status bar's height.
    bar: f32,
    /// The space between a window and what is next to it.
    gap: f32,
    /// The font size, the unit the docked windows' sizes are given in.
    em: f32,
}

impl Frame {
    fn of(ui: &Ui) -> Self {
        let [width, height] = ui.io().display_size();
        let size = ui.current_font_size();
        Self {
            width,
            height,
            scale: size / 13.0,
            top: size * 2.3,
            bar: ui.text_line_height_with_spacing() * 2.0 + size * 1.1,
            gap: size * 0.4,
            em: size,
        }
    }

    /// Where a window is put: `first` as `when` says, unless the editor decides its place (it is
    /// held by its title bar, or was found outside the display) and the windows are not being put
    /// back at their first places (`when` is `Always`).
    pub(super) fn place(
        &self,
        float: &super::float::Float,
        ui: &Ui,
        first: [f32; 2],
        when: Condition,
    ) -> ([f32; 2], Condition) {
        // Put back at the first places (a display of another size): the window's place of the
        // frame before, made for the other display, does not count.
        if matches!(when, Condition::Always) {
            return (first, when);
        }
        match float.forced(ui, [self.width, self.height], self.bar) {
            Some(at) => (at, Condition::Always),
            None => (first, when),
        }
    }

    /// Where the window `name` opens and how large: where the player left it (kept on the display),
    /// else the layout's `at` and `size`.
    pub(super) fn first_of(
        &self,
        name: &str,
        at: [f32; 2],
        size: [f32; 2],
    ) -> ([f32; 2], [f32; 2]) {
        super::interface::opening(name, (at, size), [self.width, self.height], self.bar)
    }

    /// Where the side panel `name` (the tool shelf, the Item panel) opens and how large: as
    /// `first_of`, its width a share of the display (at most a third).
    fn first_of_side(&self, name: &str, at: [f32; 2], size: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        super::interface::side_opening(name, (at, size), [self.width, self.height], self.bar)
    }

    /// The least and the most size of a side panel: it is never widened past its share.
    fn side_limits(&self) -> ([f32; 2], [f32; 2]) {
        (
            [window_places::LEAST_SIDE, window_places::LEAST_SIDE],
            [window_places::side_widest(self.width), self.height],
        )
    }

    /// The size a window is given: `first` as `when` says, cut to the display when it is larger
    /// (unless the windows are being put back at their first places).
    pub(super) fn sized(
        &self,
        float: &super::float::Float,
        first: [f32; 2],
        when: Condition,
    ) -> ([f32; 2], Condition) {
        if matches!(when, Condition::Always) {
            return (first, when);
        }
        match float.cut([self.width, self.height], self.bar) {
            Some(size) => (size, Condition::Always),
            None => (first, when),
        }
    }

    /// The font size, the unit the notes' sizes are given in.
    pub(super) fn em(&self) -> f32 {
        self.em
    }

    /// The tall panels' height: from under the mode's line to the status bar.
    fn panel_height(&self) -> f32 {
        (self.height - self.top - self.bar - self.gap).max(self.bar)
    }

    /// Where the texture browser is docked at first, and how big: under the view, between the shelf
    /// and the Item panel (whichever are shown), above the status bar.
    pub(super) fn browser_place(&self, shelf: bool, item: bool) -> ([f32; 2], [f32; 2]) {
        let left = if shelf {
            self.gap * 2.0 + self.shelf_width()
        } else {
            self.gap
        };
        let right = if item {
            self.width - self.item_width() - self.gap * 2.0
        } else {
            self.width - self.gap
        };
        let wide = (right - left).max(BROWSER_LEAST_EMS * self.em);
        let high = (BROWSER_EMS * self.em).min(self.panel_height());
        (
            [left, self.height - self.bar - self.gap - high],
            [wide, high],
        )
    }

    /// The part of the display the scene shows through: between the shelf and the Item panel
    /// (whichever are shown), from under the mode's line to above the status bar.
    pub(super) fn free_area(&self, shelf: bool, item: bool) -> rc2k_core::stage_edit::inset::Rect {
        let left = if shelf {
            self.gap * 2.0 + self.shelf_width()
        } else {
            self.gap
        };
        let right = if item {
            self.width - self.item_width() - self.gap * 2.0
        } else {
            self.width - self.gap
        };
        let bottom = self.height - self.bar - self.gap;
        rc2k_core::stage_edit::inset::Rect::new(
            left,
            self.top,
            (right - left).max(1.0),
            (bottom - self.top).max(1.0),
        )
    }

    /// The part of the display between the side panels as they stand this frame (wherever the player
    /// put them, laid anew each frame), from under the mode's line to above the status bar.
    pub(super) fn between_panels(
        &self,
        panels: &super::state::Panels,
    ) -> rc2k_core::stage_edit::inset::Rect {
        let mut edges = Vec::new();
        if panels.shelf {
            edges.push(match panels.shelf_at.last_drawn() {
                Some((at, size)) => (at[0], at[0] + size[0]),
                None => (self.gap, self.gap + self.shelf_width()),
            });
        }
        if panels.item {
            edges.push(match panels.item_at.last_drawn() {
                Some((at, size)) => (at[0], at[0] + size[0]),
                None => (
                    self.width - self.item_width() - self.gap,
                    self.width - self.gap,
                ),
            });
        }
        let (left, right) =
            rc2k_core::stage_edit::window_fit::between(self.width, &edges, self.gap);
        let bottom = self.height - self.bar - self.gap;
        rc2k_core::stage_edit::inset::Rect::new(
            left,
            self.top,
            (right - left).max(1.0),
            (bottom - self.top).max(1.0),
        )
    }

    /// The outliner's first size and place: at the top left of the view, beside the shelf.
    fn outliner_rect(&self, shelf: bool, item: bool) -> rc2k_core::stage_edit::inset::Rect {
        let free = self.free_area(shelf, item);
        rc2k_core::stage_edit::inset::Rect::new(
            free.x,
            free.y,
            self.item_width() * OUTLINER_SHARE,
            (self.panel_height() * 0.6).min(self.above_dock()),
        )
    }

    /// Where a window of `size` that opens over the view stands at first: centred in the view
    /// between the panels, beside the outliner's column when there is room for both.
    /// Windows opened together step down and right by `slot` title bars, so that none hides
    /// another's title.
    fn view_place(&self, shelf: bool, item: bool, size: f32, slot: u8) -> [f32; 2] {
        let at = first_place(
            self.free_area(shelf, item),
            [size, 0.0],
            Some(self.outliner_rect(shelf, item)),
            self.gap,
        );
        let step = f32::from(slot) * self.em * CASCADE_EMS;
        [at[0] + step, at[1] + step]
    }

    /// Where the windows under the mode's line start.
    pub(super) fn top(&self) -> f32 {
        self.top
    }

    /// The height from under the mode's line to the docked texture browser: the room the windows
    /// that open over the view have at first.
    pub(super) fn above_dock(&self) -> f32 {
        (self.height - self.bar - self.gap * 2.0 - BROWSER_EMS * self.em - self.top).max(self.bar)
    }

    fn item_width(&self) -> f32 {
        (ITEM_WIDTH * self.scale).min(self.width * ITEM_SHARE)
    }

    fn shelf_width(&self) -> f32 {
        (SHELF_WIDTH * self.scale).min(self.width * SHELF_SHARE)
    }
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
    } else if super::run::scene_live()
        // While the stage loads the screen shows the loading, not the editor's scene: nothing is
        // drawn over it and the mouse picks nothing.
        && let Some(screen) = Screen::of(o, ui)
    {
        #[cfg(feature = "remote")]
        super::probe::serve(o, &screen, editor);
        blender_keys(ui, &screen, editor);
        super::sculpt::prepare(o, editor);
        if !super::paint::frame(ui, &screen, editor) {
            mouse(ui, &screen, editor);
        }
        super::mod_ui::process(o, &screen, editor);
        super::reference_scene::ask(editor);
        super::reference_images::draw(ui, &screen, editor);
        super::mod_overlays::draw(o, ui, &screen, editor);
        super::sections_ui::overlay(ui, &screen, editor);
        super::pace_notes_ui::overlay(ui, &screen, editor);
        overlay(ui, &screen, editor);
        super::hover::update(ui, &screen, editor);
        super::road_job::poll(editor);
        super::road_preview::refresh(editor);
        super::network_overlay::refresh(editor);
        super::network_overlay::draw(ui, &screen, editor);
        super::road_preview::draw(ui, &screen, editor);
        super::lines::frame(ui, &screen, editor);
        super::point_box::track(&screen, editor);
        super::point_box::marks(ui, &screen, editor);
        super::ghost::draw(ui, &screen, editor);
        super::sculpt::draw(ui, &screen, editor);
        super::paint::draw(ui, &screen, editor);
        picking_marks(ui, &screen, editor);
        super::boxsel::draw(ui, &screen, editor);
        super::knife_ui::draw(ui, editor);
        super::face_copy_ui::draw(ui, &screen, editor);
        super::turn_scale_ui::draw(ui, &screen, editor);
        super::inset::marks(ui, &screen, editor);
        super::status::draw_rings(ui, &screen, editor);
        super::problem_spot::draw(ui, &screen, editor);
    }
    super::pace_notes_ui::tick(o, editor);
    super::game_road_looks::tick(o, editor);
    super::game_walls::tick(o, editor);
    super::details_ui::refresh_base(o, editor);
    super::overview_map::prepare(o, editor);
    super::status::track(editor);
    windows(ui, editor);
    super::status::draw_toast(ui, editor);
    merge_menu(ui, editor);
    super::context_menu::draw(ui, editor);
    super::palette::draw(ui, editor);
    super::mod_ui::popup(ui, editor);
    super::mod_panel::revert_question(ui, editor);
    super::foreign_mod::question(ui, editor);
    super::new_mod_ui::window(ui, editor);
    super::menu_picture::question(ui, editor);
    super::road_job::question(ui, editor);
    super::lines::bare_question(ui, editor);
    close_question(ui, editor);
}

/// All the editor's windows.
fn windows(ui: &Ui, editor: &mut Editor) {
    editor.preview.clear();
    let frame = Frame::of(ui);
    // The compact mode's spacing holds for every window of the frame.
    let _compact = super::interface::CompactStyles::push(ui);
    // A display of another size, a text of another size (the interface settings) or a window found
    // outside the display puts the windows back at their first places.
    let display = [frame.width, frame.height];
    let refit = std::mem::take(&mut editor.panels.refit)
        || editor.panels.placed_for != display
        || (editor.panels.placed_em - frame.em).abs() > 0.01;
    editor.panels.placed_for = display;
    editor.panels.placed_em = frame.em;
    if editor.panels.shelf {
        shelf(ui, editor, &frame, refit);
    }
    // The browser comes before the Item panel: a texture clicked for a "Pick..." button there is
    // taken by the button in the same frame.
    if editor.tool != Tool::Line {
        editor.texture_pick.disarm();
    }
    super::browser::window(ui, editor, &frame, refit);
    super::objects_ui::window(ui, editor, &frame, refit);
    if editor.panels.item {
        item(ui, editor, &frame, refit);
    }
    super::steps::window(ui, editor, &frame);
    editor.texture_pick.forget_given();
    super::paint::window(ui, editor);
    // The point's box stays in the part of the view no panel or the status bar covers.
    let free = [
        frame.gap,
        frame.top,
        if editor.panels.item {
            frame.width - frame.item_width() - frame.gap * 2.0
        } else {
            frame.width - frame.gap
        },
        frame.height - frame.bar - frame.gap,
    ];
    super::point_box::windows(ui, editor, free);
    super::network_overlay::window(ui, editor);
    status_bar(ui, editor, &frame);
    waiting_banner(ui, editor, &frame);
    // A course a mod's program builds has no sections or page of its own: the windows left open
    // from a stage are not shown over it (their buttons are greyed with the reason).
    let own_stage = !matches!(editor.target, Target::Program);
    if editor.sections.open && own_stage {
        sections(ui, editor, &frame, refit);
    }
    if editor.details.open && own_stage {
        details(ui, editor, &frame, refit);
    }
    if editor.outliner.open {
        outliner(ui, editor, &frame, refit);
    }
    if editor.rallies.open {
        rallies(ui, editor, &frame, refit);
    }
    if editor.repair.is_some() {
        repair(ui, editor, &frame, refit);
    }
    if editor.pace.window.open {
        pace_notes(ui, editor, &frame, refit);
    }
    if editor.overview_map.open {
        super::overview_map::window(ui, editor, &frame);
    }
    super::inset::window(ui, editor, &frame);
    if editor.panels.help {
        help::window(ui, editor, &frame);
    }
    super::tour::window(ui, editor, &frame);
    super::stage_ui::window(ui, editor, &frame);
    super::status::window(ui, editor, &frame, refit);
    super::interface::remember(editor);
    super::interface::remember_places(editor);
}

/// The tool shelf: a short bar that never scrolls (the tools, then Save, Undo, Redo, Help and Close) and
/// under it collapsible groups of the rest.
fn shelf(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let mut open = true;
    let (first_at, first_size) = frame.first_of_side(
        "shelf",
        [frame.gap, frame.top],
        [frame.shelf_width(), frame.panel_height()],
    );
    let (least, most) = frame.side_limits();
    let (at, put) = frame.place(&editor.panels.shelf_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.shelf_at, first_size, when);
    let drawn = ui
        .window("Tools##edit_shelf")
        .opened(&mut open)
        .flags(
            editor.panels.shelf_at.flags()
                | WindowFlags::NO_SCROLLBAR
                | WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .size(size, grown)
        .size_constraints(least, most)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.shelf_at.track(ui);
            tool_bar(ui, editor);
            ui.separator();
            ui.child_window("shelf body")
                .size([0.0, 0.0])
                .build(ui, || shelf_groups(ui, editor));
        });
    editor.panels.shelf_at.collapsed = drawn.is_none();
    editor.panels.shelf = open;
}

/// A button of a row of `count` sharing `full` (the room the row has), `on` lit, on the same line
/// as the one before (`n` > 0).
fn bar_button(ui: &Ui, full: f32, n: usize, count: usize, label: &str, on: bool) -> bool {
    if n > 0 {
        ui.same_line();
    }
    let spacing = ui.clone_style().item_spacing()[0];
    let width = (full - spacing * (count as f32 - 1.0)) / count as f32;
    let _lit = on.then(|| ui.push_style_color(StyleColor::Button, LIT));
    ui.button_with_size(label, [width, 0.0])
}

/// The widths of a row of buttons with `labels` sharing the room the row has: each its label's width
/// and an equal share of what is left, or, where the row is narrower than the labels, each cut in
/// proportion (the row never runs past its window).
pub(super) fn row_widths(ui: &Ui, labels: &[&str]) -> Vec<f32> {
    let style = ui.clone_style();
    let spacing = style.item_spacing()[0];
    let padding = style.frame_padding()[0] * 2.0;
    let room = ui.content_region_avail()[0] - spacing * (labels.len().saturating_sub(1)) as f32;
    let natural: Vec<f32> = labels
        .iter()
        .map(|l| ui.calc_text_size(l)[0] + padding)
        .collect();
    let total: f32 = natural.iter().sum();
    if total <= room {
        let extra = (room - total) / labels.len().max(1) as f32;
        natural.iter().map(|w| w + extra).collect()
    } else {
        natural.iter().map(|w| w * room / total).collect()
    }
}

/// A button of a row laid by `row_widths`, on the same line as the one before (`n` > 0).
pub(super) fn row_button(ui: &Ui, n: usize, width: f32, label: &str) -> bool {
    if n > 0 {
        ui.same_line();
    }
    ui.button_with_size(label, [width, 0.0])
}

/// What a tool is for, for the bar's tooltip.
fn tool_purpose(tool: Tool) -> &'static str {
    match tool {
        Tool::Move => "pick faces and corners and move them",
        Tool::Face => "draw a new face or wall",
        Tool::Object => "put objects on the ground",
        Tool::Line => "draw roads, walls, fences and streams as lines",
        Tool::Sculpt => "raise and lower the ground",
        Tool::Mod => "work in the open mod mode",
    }
}

/// The bar: the tools in two rows, then Save, Undo and Redo, then Help and Close.
fn tool_bar(ui: &Ui, editor: &mut Editor) {
    let full = ui.content_region_avail()[0];
    let tools = [
        (Tool::Move, "Move", "1"),
        (Tool::Face, "Face", "2"),
        (Tool::Object, "Object", "3"),
        (Tool::Line, "Lines", "4"),
        (Tool::Sculpt, "Sculpt", "5"),
    ];
    for (row, per_row) in [(0..3, 3), (3..5, 3)] {
        for (n, (tool, name, key)) in tools[row].iter().enumerate() {
            let off = (*tool == Tool::Sculpt
                && editor.program.is_some()
                && !editor.mode_takes(HostEdits::MOVE_CORNERS))
            .then_some(
                "a course a mod's program builds is changed by the mode's own entries, not by moving its points",
            );
            let chosen = super::greyed::unless(ui, off, || {
                bar_button(ui, full, n, per_row, name, editor.tool == *tool)
            });
            if off.is_none() && ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    format!("{name} tool: {} (key {key})", tool_purpose(*tool)),
                );
            }
            if chosen {
                editor.tool = *tool;
            }
        }
    }
    let what = match editor.target {
        Target::Edits => "Save",
        Target::Stage(_) => "Save stage",
        Target::Program => "Save the document",
    };
    let save_off = super::panel::save_unavailable(editor);
    let unsaved = editor.unsaved();
    let save_label = if unsaved { "Save *" } else { "Save" };
    if super::greyed::unless(ui, save_off, || {
        bar_button(ui, full, 0, 3, save_label, unsaved)
    }) {
        save_now(editor);
    }
    editor.tour.anchors.save = Some(super::tour::corners_of_item(ui));
    if save_off.is_none() && ui.is_item_hovered() {
        super::hint::tip(ui, format!("{what} ({})", Cmd::Save.key_name()));
    }
    let can_undo = editor.can_undo();
    {
        let _off = ui.begin_disabled_with_cond(!can_undo);
        if bar_button(ui, full, 1, 3, "Undo", false) {
            undo(editor);
        }
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, Cmd::Undo.label_with_key());
    }
    let can_redo = editor.can_redo();
    {
        let _off = ui.begin_disabled_with_cond(!can_redo);
        if bar_button(ui, full, 2, 3, "Redo", false) {
            redo(editor);
        }
    }
    if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
        super::hint::tip(ui, Cmd::Redo.label_with_key());
    }
    if bar_button(ui, full, 0, 2, "Help", editor.panels.help) {
        commands::run(editor, Cmd::Help);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, Cmd::Help.label_with_key());
    }
    if bar_button(ui, full, 1, 2, "Close", false) {
        editor.request_close();
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Closes the editor (Esc)");
    }
    super::format_ui::line(ui, editor);
}

/// A full-width button of a group, with its key in the label when both fit, else in the tooltip with
/// `tip`. Returns whether it was pressed and whether it is hovered (also while greyed out).
fn group_button(ui: &Ui, label: &str, key: &str, tip: Option<&str>, on: bool) -> (bool, bool) {
    let wide = ui.content_region_avail()[0];
    let with_key = format!("{label} ({key})");
    let fits = !key.is_empty() && ui.calc_text_size(&with_key)[0] + ui.frame_height() <= wide;
    let _lit = on.then(|| ui.push_style_color(StyleColor::Button, LIT));
    let pressed = ui.button_with_size(if fits { &with_key } else { label }, [wide, 0.0]);
    let hovered = ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED);
    if hovered {
        let key_note = (!fits && !key.is_empty()).then(|| format!("Key: {key}"));
        let words: Vec<&str> = tip.into_iter().chain(key_note.as_deref()).collect();
        if !words.is_empty() {
            super::hint::tip(ui, words.join("  "));
        }
    }
    (pressed, hovered)
}

/// The groups under the bar, each folded or open as the player left it.
fn shelf_groups(ui: &Ui, editor: &mut Editor) {
    // The stage's own menu comes first (it is the most used), then the mode and layout groups, then
    // the ones that act on what is shown.
    if group_header(ui, "Stage and mod") {
        stage_group(ui, editor);
    }
    if super::mod_ui::shelf_has_modes(editor) && group_header(ui, "Mod modes") {
        let wide = ui.content_region_avail()[0];
        super::mod_ui::shelf(ui, editor, wide);
    }
    if group_header(ui, "Workspaces") {
        super::workspace_ui::group(ui, editor);
    }
    if group_header(ui, "Edit") {
        edit_group(ui, editor);
    }
    if group_header(ui, "View") {
        view_group(ui, editor);
    }
    if group_header(ui, "Camera") {
        camera_group(ui, editor);
    }
    if group_header(ui, "Reference pictures") {
        super::reference_images::section(ui, editor);
    }
    if group_header(ui, "Interface") {
        super::interface::group(ui);
        command_button(ui, editor, Cmd::ResetWindows, None, false);
    }
}

/// A shelf group's header, unfolded or folded as the interface settings have it; a click on it is
/// kept there.
fn group_header(ui: &Ui, title: &str) -> bool {
    let was = super::interface::group_open(title);
    ui.set_next_item_open(was);
    let open = ui.collapsing_header(title, TreeNodeFlags::empty());
    if open != was {
        super::interface::set_group_open(title, open);
    }
    open
}

/// A full-width button of the table's command: its label and key from the table, greyed with the
/// reason (on hover) when the command cannot be run now. Returns whether it was pressed and whether
/// it is hovered.
fn command_button(
    ui: &Ui,
    editor: &mut Editor,
    cmd: Cmd,
    tip: Option<&str>,
    on: bool,
) -> (bool, bool) {
    let why = commands::why_not(editor, cmd);
    let label = commands::label(editor, cmd);
    let off = ui.begin_disabled_with_cond(why.is_some());
    // A button with no tooltip of its own says what the command does, as the palette does.
    let said = sentence(cmd.info().help);
    let (pressed, hovered) = group_button(ui, &label, &cmd.key_name(), tip.or(Some(&said)), on);
    drop(off);
    if hovered && let Some(why) = &why {
        super::hint::tip(ui, format!("Not now: {why}"));
    }
    if pressed {
        commands::run(editor, cmd);
    }
    (pressed, hovered)
}

/// `text` with its first letter a capital, to stand as a sentence.
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// Show hidden, the merges and the picture copy (taking away and hiding are the Item panel's).
fn edit_group(ui: &Ui, editor: &mut Editor) {
    command_button(ui, editor, Cmd::ShowHidden, None, false);
    command_button(ui, editor, Cmd::MergeCorners, None, false);
    let (_, hovered) = command_button(
        ui,
        editor,
        Cmd::MergePairs,
        Some(
            "Merges two picked rows of corners: each corner of the first row meets the one across, and faces left with no area go.",
        ),
        false,
    );
    if hovered {
        super::panel::show_pairs(editor, MergeKind::Pairs);
    }
    let (_, hovered) = command_button(
        ui,
        editor,
        Cmd::Collapse,
        Some(
            "Collapses a picked strip of faces: each shorter edge becomes a point (its top, bottom or middle), and the strip's faces go.",
        ),
        false,
    );
    if hovered {
        super::panel::show_pairs(editor, MergeKind::Collapse);
    }
    command_button(
        ui,
        editor,
        Cmd::CopyPicture,
        Some("The face clicked last gives its picture to the other selected faces."),
        false,
    );
    command_button(
        ui,
        editor,
        Cmd::Extrude,
        Some(
            "Carries the picked face's nearest edge on as a new copy of the face; the mouse places its far edge.",
        ),
        false,
    );
    command_button(
        ui,
        editor,
        Cmd::Duplicate,
        Some("Copies the picked faces; the mouse places the copies."),
        false,
    );
    command_button(
        ui,
        editor,
        Cmd::Split,
        Some(
            "Gives the picked faces points of their own where they share corners with other faces, so moving them leaves the others where they are.",
        ),
        false,
    );
    command_button(
        ui,
        editor,
        Cmd::Knife,
        Some(
            "Draw a line over the view (two clicks or a drag): the selected faces it crosses (or the faces under it, when none is selected) are cut in two along it.",
        ),
        false,
    );
    ui.text_disabled("G grabs with the mouse (Ctrl+Space: every command)");
}

/// What is drawn: the faces taken away, the wireframe, gaps, overlaps and a mod's overlays.
fn view_group(ui: &Ui, editor: &mut Editor) {
    let wide = ui.content_region_avail()[0];
    ui.checkbox("Deleted faces", &mut editor.show_ghosts);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Draws the faces you deleted as faint ghosts, so you can see what is gone.",
        );
    }
    super::panel::taken_away_list(ui, editor);
    if ui.checkbox("Wireframe (Z)", &mut editor.wireframe) {
        editor.nearby_stale = true;
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Draws the stage as lines.");
    }
    if ui.checkbox("Gaps in red (V)", &mut editor.show_gaps) {
        editor.nearby = None;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Marks in red the places where faces leave a gap you could see through.",
        );
    }
    super::overlaps::section(ui, editor, wide);
    super::work_light::section(ui, editor);
    super::network_overlay::section(ui, editor);
    super::mod_overlays::shelf_box(ui, editor);
}

/// The camera: where it is, the views along an axis, its speed and the view as text.
fn camera_group(ui: &Ui, editor: &mut Editor) {
    let wide = ui.content_region_avail()[0];
    command_button(ui, editor, Cmd::BehindCar, None, false);
    let placing = editor.placing;
    command_button(ui, editor, Cmd::PlaceCar, None, placing);
    let map = editor.map.is_some();
    command_button(ui, editor, Cmd::WholeStage, None, map);
    let window = editor.overview_map.open;
    command_button(ui, editor, Cmd::MapWindow, None, window);
    view_buttons(ui, editor);
    // The numbers (speed, the view as text, going to a view) are folded at first.
    if !group_header(ui, "Camera numbers") {
        return;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(format!(
        "Flying {} units/s (keypad + and -)",
        state::SPEEDS[editor.speed]
    ));
    let view = camera_view::text(
        editor.camera.place,
        editor.camera.yaw.to_degrees(),
        editor.camera.pitch.to_degrees(),
    );
    ui.text_disabled(format!("View (x y z yaw pitch): {view}"));
    if ui.button_with_size("Copy view", [wide, 0.0]) {
        let copied = crate::platform::ffi::sdl_clipboard::set_text(&view);
        editor.message = if copied {
            format!("view copied: {view}")
        } else {
            "the view could not be copied".to_owned()
        };
    }
    ui.set_next_item_width(wide);
    ui.input_text("##goto", &mut editor.goto_view)
        .hint("paste x y z yaw pitch")
        .build();
    if ui.button_with_size("Go to view", [wide, 0.0]) {
        let text = if editor.goto_view.trim().is_empty() {
            crate::platform::ffi::sdl_clipboard::text().unwrap_or_default()
        } else {
            editor.goto_view.clone()
        };
        match camera_view::parse(&text) {
            Some((place, yaw, pitch)) => {
                editor.views.leave();
                editor.camera.place = place;
                editor.camera.yaw = yaw.to_radians();
                editor.camera.pitch = pitch.to_radians();
                editor.map = None;
                editor.message = "the camera is at that view".to_owned();
            }
            None => {
                editor.refuse("not a view: five numbers expected (x y z yaw pitch)");
            }
        }
    }
}

/// The stage's own windows (sections, details, the textures) and the mod it is saved into.
fn stage_group(ui: &Ui, editor: &mut Editor) {
    if matches!(editor.target, Target::Program) {
        // The page and the looks of a course a mod's program builds come from the stages it
        // joins: there is no stage of its own to hold them.
        for (label, why) in [
            (
                "Sections",
                "this course is built by a mod's program: its sky, light and weather along the route are those of the stages it joins, one section to a stage",
            ),
            (
                "Stage details",
                "this course is built by a mod's program: its page (length, surfaces, description) is worked out from the stages it joins",
            ),
        ] {
            super::greyed::unless(ui, Some(why), || group_button(ui, label, "", None, false));
        }
    } else {
        if group_button(
            ui,
            "Sections",
            "",
            Some("The stage's look along its route"),
            editor.sections.open,
        )
        .0
        {
            editor.sections.open = !editor.sections.open;
        }
        if group_button(
            ui,
            "Stage details",
            "",
            Some("The stage's page: its name, length, surfaces and description"),
            editor.details.open,
        )
        .0
        {
            editor.details.open = !editor.details.open;
        }
    }
    let pace_why = super::pace_notes_ui::why_not(editor);
    super::greyed::unless(ui, pace_why, || {
        if group_button(
            ui,
            "Pace notes",
            "",
            Some("The co-driver's calls along the route: place, words, the sign and the grade the game gives"),
            editor.pace.window.open,
        )
        .0
        {
            super::pace_notes_ui::toggle(editor);
        }
    });
    if group_button(
        ui,
        "Textures",
        "K",
        Some("The texture browser's window"),
        editor.panels.browser,
    )
    .0
    {
        editor.panels.browser = !editor.panels.browser;
    }
    if group_button(
        ui,
        "Objects",
        "",
        Some("The window of objects to put down: a filter and groups (this stage's, trees, buildings, signs, people)"),
        editor.objects_window.open,
    )
    .0
    {
        editor.objects_window.open = !editor.objects_window.open;
    }
    if group_button(
        ui,
        "Outliner",
        "F4",
        Some(
            "Everything made, by group: click selects it and brings it into view, an eye hides it",
        ),
        editor.outliner.open,
    )
    .0
    {
        super::outliner::toggle(editor);
    }
    if group_button(
        ui,
        "Rallies",
        "",
        Some("The rallies of the mod: the stages of each, in order"),
        editor.rallies.open,
    )
    .0
    {
        super::rallies_ui::toggle(editor);
    }
    ui.text("Mod");
    ui.set_next_item_width(ui.content_region_avail()[0]);
    ui.input_text("##mod", &mut editor.mod_id).build();
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The mod new stages are made in.");
    }
    super::new_mod_ui::button(ui, editor);
    if super::stage_ui::form_applies(editor)
        && ui.button_with_size("New stage...", [ui.content_region_avail()[0], 0.0])
    {
        editor.form.show = !editor.form.show;
    }
}

/// The Item panel (N).
fn item(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let width = frame.item_width();
    let mut open = true;
    let (first_at, first_size) = frame.first_of_side(
        "item",
        [frame.width - width - frame.gap, frame.top],
        [width, frame.panel_height()],
    );
    let (least, most) = frame.side_limits();
    let (at, put) = frame.place(&editor.panels.item_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.item_at, first_size, when);
    let drawn = ui
        .window("Item##edit_item")
        .opened(&mut open)
        .flags(
            editor.panels.item_at.flags()
                | WindowFlags::NO_SCROLLBAR
                | WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .size(size, grown)
        .size_constraints(least, most)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.item_at.track(ui);
            editor.tour.anchors.item = Some((ui.window_pos(), {
                let [x, y] = ui.window_pos();
                let [w, h] = ui.window_size();
                [x + w, y + h]
            }));
            item_panel::draw(ui, editor);
        });
    editor.panels.item_at.collapsed = drawn.is_none();
    editor.panels.item = open;
}

/// The Sections window (an extra of the shelf): the stage's looks along its route.
fn sections(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    super::sections_ui::begin_frame(ui, editor);
    let width = frame.item_width() * 1.3;
    let first = frame.view_place(editor.panels.shelf, editor.panels.item, width, 0);
    let (first_at, first_size) = frame.first_of(
        "sections",
        first,
        [width, (frame.panel_height() * 0.9).min(frame.above_dock())],
    );
    let (at, put) = frame.place(&editor.panels.sections_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.sections_at, first_size, when);
    let mut open = true;
    let drawn = ui
        .window(super::repair_ui::SECTIONS_WINDOW)
        .opened(&mut open)
        .flags(editor.panels.sections_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.sections_at.track(ui);
            super::sections_ui::body(ui, editor);
        });
    editor.panels.sections_at.collapsed = drawn.is_none();
    editor.sections.open = open;
    if !open {
        editor.sections.cancel_picking();
    }
}

/// The Stage details window (an extra of the shelf): what the stage sets over its base stage's.
fn details(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    // Each time it opens it is put at the place below (the one the player left it at, or the
    // layout's), not where the toolkit last had it: that may be over the Item panel or past the
    // bottom of a smaller display.
    let when = if refit {
        Condition::Always
    } else {
        Condition::Appearing
    };
    // Between the panels where they stand, the whole height down to the status bar (or to the
    // docked texture browser while it is open): whole on the display and over neither panel.
    // Under the steps strip when it is drawn, so neither covers the other.
    let span = frame.between_panels(&editor.panels);
    let top = span.y.max(editor.panels.strip_bottom + frame.gap);
    let width = (frame.item_width() * 1.2).min(span.width);
    let bottom = if editor.panels.browser {
        frame.top + frame.above_dock()
    } else {
        span.y + span.height
    };
    let high = (bottom - top).max(frame.bar);
    let first = [span.x + (span.width - width) / 2.0, top];
    let (first_at, first_size) = frame.first_of("details", first, [width, high]);
    // A kept place reaching up under the strip is put below it, shorter by as much.
    let (first_at, first_size) = if first_at[1] < top {
        let lower = (first_size[1] - (top - first_at[1])).max(frame.bar);
        ([first_at[0], top], [first_size[0], lower])
    } else {
        (first_at, first_size)
    };
    // A place kept from a wider display is moved off the Item panel when there is room for it.
    let first_at = if first_at[0] + first_size[0] > span.right() && first_size[0] <= span.width {
        [span.right() - first_size[0], first_at[1]]
    } else {
        first_at
    };
    let (at, put) = frame.place(&editor.panels.details_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.details_at, first_size, when);
    let mut open = true;
    let drawn = ui
        .window(super::repair_ui::DETAILS_WINDOW)
        .opened(&mut open)
        .flags(editor.panels.details_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.details_at.track(ui);
            super::details_ui::body(ui, editor);
        });
    editor.panels.details_at.collapsed = drawn.is_none();
    editor.details.open = open;
}

/// The outliner: everything the player made, by group (F4).
fn outliner(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let kept = frame.outliner_rect(editor.panels.shelf, editor.panels.item);
    let (first_at, first_size) =
        frame.first_of("outliner", [kept.x, kept.y], [kept.width, kept.height]);
    let (at, put) = frame.place(&editor.panels.outliner_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.outliner_at, first_size, when);
    let mut open = true;
    let drawn = ui
        .window("Outline##edit_outline")
        .opened(&mut open)
        .flags(editor.panels.outliner_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.outliner_at.track(ui);
            super::outliner::body(ui, editor);
        });
    editor.panels.outliner_at.collapsed = drawn.is_none();
    editor.outliner.open = open;
}

/// The Rallies window: the rallies of the mod the edits are saved into.
fn rallies(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let width = frame.item_width() * 1.3;
    let first = frame.view_place(editor.panels.shelf, editor.panels.item, width, 2);
    let (first_at, first_size) = frame.first_of(
        "rallies",
        first,
        [width, frame.panel_height().min(frame.above_dock())],
    );
    let (at, put) = frame.place(&editor.panels.rallies_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.rallies_at, first_size, when);
    let mut open = true;
    let drawn = ui
        .window(super::repair_ui::RALLIES_WINDOW)
        .opened(&mut open)
        .flags(editor.panels.rallies_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.rallies_at.track(ui);
            super::rallies_ui::body(ui, editor);
        });
    editor.panels.rallies_at.collapsed = drawn.is_none();
    editor.rallies.open = open;
}

/// The Repair window's first width as a share of the Item panel's.
const REPAIR_SHARE: f32 = 0.75;

/// The Repair window: what is wrong with the refused mod the stage is of. It has no close button
/// while anything is.
fn repair(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    // At the view's right side, against the Item panel: over no panel, and still in sight beside
    // the windows its buttons open, which stand in the view's middle.
    let free = frame.between_panels(&editor.panels);
    let width = (frame.item_width() * REPAIR_SHARE).min(free.width);
    let first = [
        free.right() - width,
        free.y.max(editor.panels.strip_bottom + frame.gap),
    ];
    let (first_at, first_size) =
        frame.first_of("repair", first, [width, frame.panel_height() * 0.45]);
    let (at, put) = frame.place(&editor.panels.repair_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.repair_at, first_size, when);
    let faulty = editor
        .repair
        .as_ref()
        .is_some_and(|r| !r.faults().is_empty());
    let mut open = true;
    let window = ui.window(super::repair_ui::WINDOW);
    let window = if faulty {
        window
    } else {
        window.opened(&mut open)
    };
    let drawn = window
        .flags(editor.panels.repair_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.repair_at.track(ui);
            super::repair_ui::body(ui, editor);
        });
    editor.panels.repair_at.collapsed = drawn.is_none();
    if let Some(window) = editor
        .repair
        .as_mut()
        .and_then(super::repair_ui::State::front_now)
    {
        ui.set_window_focus(Some(window));
    }
    if !open {
        editor.repair = None;
    }
}

/// The Pace notes window: the co-driver's calls of a mod's stage.
fn pace_notes(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let width = frame.item_width() * 2.0;
    let first = frame.view_place(editor.panels.shelf, editor.panels.item, width, 3);
    let (first_at, first_size) = frame.first_of(
        "pacenotes",
        first,
        [width, frame.panel_height().min(frame.above_dock())],
    );
    let (at, put) = frame.place(&editor.panels.pace_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.pace_at, first_size, when);
    let mut open = true;
    let mut window = ui
        .window("Pace notes##edit_pace")
        .opened(&mut open)
        .flags(editor.panels.pace_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND);
    if let Some(fold) = editor.pace.window.fold.take() {
        window = window.collapsed(fold, Condition::Always);
    }
    let drawn = window.build(|| {
        editor.panels.pace_at.track(ui);
        super::pace_notes_ui::body(ui, editor);
    });
    editor.panels.pace_at.collapsed = drawn.is_none();
    if !open {
        super::pace_notes_ui::toggle(editor);
    }
}

/// The views along an axis, as buttons (the keypad's 1, 3, 7, 5 and 9 do the same): for a keyboard
/// with no keypad.
fn view_buttons(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::ortho::Side;
    for row in [
        [Side::Front, Side::Right, Side::Top],
        [Side::Back, Side::Left, Side::Bottom],
    ] {
        for (n, side) in row.into_iter().enumerate() {
            if n > 0 {
                ui.same_line();
            }
            if ui.button(side.name()) {
                editor.map = None;
                editor.views.go_to(&mut editor.camera, side);
            }
        }
    }
    let label = if editor.views.is_ortho() {
        "Perspective"
    } else {
        "Orthographic"
    };
    if group_button(ui, label, "keypad 5", None, false).0 {
        editor.views.toggle(&mut editor.camera);
    }
    if group_button(ui, "Opposite side", "keypad 9", None, false).0 {
        editor.views.flip(&mut editor.camera);
    }
}

/// What a line of the status bar is cut to when it is too long for the bar: the end, with dots.
pub(super) fn fitted(ui: &Ui, text: &str, width: f32) -> String {
    if ui.calc_text_size(text)[0] <= width {
        return text.to_owned();
    }
    let mut cut: Vec<char> = text.chars().collect();
    while !cut.is_empty() {
        cut.pop();
        let shorter: String = cut.iter().collect::<String>() + "...";
        if ui.calc_text_size(&shorter)[0] <= width {
            return shorter;
        }
    }
    String::new()
}

/// The keys of the tool that is up, in one line.
fn tool_keys(editor: &Editor) -> String {
    if editor.placing {
        return "Click the ground or the road puts the car there | P or Escape leaves place mode | C camera behind the car | F1 help".to_owned();
    }
    if editor.tool == Tool::Mod {
        return super::mod_ui::tool_line(editor);
    }
    if editor.tool == Tool::Sculpt && editor.sculpt.mode == super::sculpt::Mode::Bumps {
        return super::sculpt_bumps::keys(editor).to_owned();
    }
    match editor.tool {
        Tool::Move | Tool::Mod => {
            "Click picks | Shift+click adds | Ctrl+click picks a row | drag a box | Alt+click next face | G grab | Del delete | P place the car | H hide | Tab faces / corners | right click: menu (arrows, Enter) | [ ] darken / lighten | L lay from above | , . turn the picture | F frame | Ctrl+J merge | F1 help"
        }
        Tool::Face => {
            "Click the ground for each corner (over empty space: the ring shows where it lands) | click the first corner again or Enter closes the face | drag a box chooses faces | Ctrl+Z undo | F1 help"
        }
        Tool::Line => {
            "Click the ground: a point of the line | click the curve: a point into it | drag a point | G grab (X Y Z lock, type a distance) | box chooses points | Delete | Enter applies | F2 fields at the point | Esc lets go | Ctrl+Z undo | F1 help"
        }
        Tool::Sculpt => {
            "Drag (or hold) on the ground | wheel sets the radius, Shift+wheel finer | Ctrl+wheel moves the camera | Ctrl+left lowers (brush) | right button cancels the stroke | Ctrl+Z undo | F1 help"
        }
        Tool::Object => {
            "Click the ground to put the object there | R then the mouse turns it (type degrees, Enter keeps, Esc gives back) | Shift+wheel turns 15 degrees | Ctrl+Z undo | F1 help"
        }
    }
    .to_owned()
}

/// The colour of the banner over the view while changes wait for the course's build.
const BANNER_FILL: [f32; 4] = [0.30, 0.20, 0.02, 0.92];

/// While entries the course is built from have changed and the course is not built again, a banner
/// at the top of the view says so, with the button that builds it: what the view shows may be out
/// of date.
fn waiting_banner(ui: &Ui, editor: &mut Editor, frame: &Frame) {
    let Some(notice) = super::program::waiting_notice(editor) else {
        return;
    };
    let button = "Build the course again";
    // In the middle of the view's part between the tool shelf and the Item panel, as they were last
    // drawn (either may have been moved or made wider).
    let style = ui.clone_style();
    let wide = ui.calc_text_size(&notice)[0]
        + ui.calc_text_size(button)[0]
        + style.frame_padding()[0] * 2.0
        + style.item_spacing()[0]
        + style.window_padding()[0] * 2.0;
    let mut left = frame.gap;
    let mut right = frame.width - frame.gap;
    let shown = [
        (editor.panels.shelf, editor.panels.shelf_at.last_drawn()),
        (editor.panels.item, editor.panels.item_at.last_drawn()),
    ];
    for ([x, _], [w, _]) in shown.into_iter().filter_map(|(on, at)| at.filter(|_| on)) {
        if x + w / 2.0 < frame.width / 2.0 {
            left = left.max(x + w + frame.gap);
        } else {
            right = right.min(x - frame.gap);
        }
    }
    let room = (right - left).max(frame.em * 10.0);
    // Too narrow a view part for the line: the words wrap and the button goes under them.
    let narrow = wide > room;
    let x = (left + (room - wide.min(room)) / 2.0).max(left);
    let mut flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::NO_RESIZE
        | WindowFlags::NO_MOVE
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_COLLAPSE
        | WindowFlags::NO_SAVED_SETTINGS;
    if !narrow {
        flags |= WindowFlags::ALWAYS_AUTO_RESIZE;
    }
    let fill = ui.push_style_color(StyleColor::WindowBg, BANNER_FILL);
    let mut build = false;
    let mut window = ui
        .window("Not built##waiting_banner")
        .flags(flags)
        .position([x, frame.top + frame.gap], Condition::Always);
    if narrow {
        window = window.size([room, 0.0], Condition::Always);
    }
    window.build(|| {
        if narrow {
            let colour = ui.push_style_color(StyleColor::Text, UNSAVED);
            ui.text_wrapped(&notice);
            drop(colour);
        } else {
            ui.text_colored(UNSAVED, &notice);
            ui.same_line();
        }
        build = ui.small_button(button);
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Builds the course from the document as it is now (it can take a while; you can go on working). Until then the course shown is the one built before these changes.",
            );
        }
    });
    drop(fill);
    if build {
        super::program::ask_first_phase(editor);
    }
}

/// The status bar's mark while the mod of the stage being put right is refused.
const REFUSED_MARK: &str = "mod refused";

/// The status bar along the bottom: the last message (a refusal in red) and the tool's keys.
fn status_bar(ui: &Ui, editor: &mut Editor, frame: &Frame) {
    let flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::NO_RESIZE
        | WindowFlags::NO_MOVE
        | WindowFlags::NO_SCROLLBAR
        | WindowFlags::NO_COLLAPSE
        | WindowFlags::NO_SAVED_SETTINGS;
    ui.window("Status##edit_bar")
        .flags(flags)
        .size([frame.width, frame.bar], Condition::Always)
        .position([0.0, frame.height - frame.bar], Condition::Always)
        .bg_alpha(BACKGROUND)
        .build(|| {
            let wide = ui.content_region_avail()[0];
            // A refusal shows until something else is said (the message then differs from it).
            let refused = editor
                .refusal
                .as_ref()
                .filter(|why| **why == editor.message);
            // With nothing to tell, why the mod being put right is still refused: no window covers
            // the bar.
            let repair = super::repair_ui::why_refused(editor);
            let (line, colour) = match (refused, &repair) {
                (Some(why), _) => (why.as_str(), REFUSED),
                (None, Some(why)) if editor.message.is_empty() => (why.as_str(), REFUSED),
                (None, _) => (editor.message.as_str(), STATUS),
            };
            let line = if line.is_empty() { "Ready" } else { line };
            // A save being written is told in the unsaved mark's place.
            let mark = if editor.save_job.writing() {
                "Saving..."
            } else {
                "unsaved *"
            };
            // The changes the course shown is not built with yet, while they wait for its build.
            let waiting = super::program::waiting_note(editor);
            let marks = [
                repair.is_some().then_some(REFUSED_MARK),
                waiting.as_deref(),
                editor.unsaved().then_some(mark),
            ];
            let marks_wide: f32 = marks
                .iter()
                .flatten()
                .map(|m| ui.calc_text_size(m)[0] + ui.current_font_size())
                .sum();
            let room = wide - marks_wide;
            let shown = fitted(ui, line, room);
            ui.text_colored(colour, &shown);
            // A refusal that names a place on a road line: a click shows it, a right click opens
            // the history (any other message: a click opens the history).
            let place = refused.and(editor.status.place);
            let shown_place = place.is_some();
            // The whole line on hover when it was cut; a click opens the history.
            if ui.is_item_hovered() {
                let cut = shown != line;
                let full = line.to_owned();
                ui.tooltip(|| {
                    let _wrap = ui.push_text_wrap_pos(ui.current_font_size() * 40.0);
                    if cut {
                        ui.text(&full);
                        ui.separator();
                    }
                    if shown_place {
                        ui.text_disabled(
                            "Click: show the problem | right click: the messages so far",
                        );
                    } else {
                        ui.text_disabled("Click: the messages so far");
                    }
                });
            }
            let show = shown_place && ui.is_item_clicked();
            let opened = if shown_place {
                ui.is_item_hovered() && ui.is_mouse_clicked(MouseButton::Right)
            } else {
                ui.is_item_clicked()
            };
            let mut right = wide;
            for m in marks.iter().rev().flatten() {
                right -= ui.calc_text_size(m)[0];
                ui.same_line_with_pos(right);
                let of_the_mod = *m == REFUSED_MARK;
                ui.text_colored(if of_the_mod { REFUSED } else { UNSAVED }, m);
                if of_the_mod && ui.is_item_hovered() {
                    super::hint::tip(ui, repair.as_deref().unwrap_or_default());
                } else if *m != mark && ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "The course shown is the one built before these changes of the entries it is built from: what the view shows may be out of date. \"Build the course again\" in the Entries section (or over the view) builds it.",
                    );
                }
                right -= ui.current_font_size();
            }
            if opened {
                editor.status.window = !editor.status.window;
            }
            if show && let Some(place) = place {
                super::problem_spot::show_again(editor, place);
            }
            // The place under the mouse and the chosen road point at the right, the keys in the rest.
            let place = super::hover::text(editor);
            let room = if place.is_empty() {
                wide
            } else {
                (wide - ui.calc_text_size(&place)[0] - ui.current_font_size() * 2.0).max(0.0)
            };
            ui.text_disabled(fitted(ui, &tool_keys(editor), room));
            if !place.is_empty() {
                ui.same_line_with_pos((wide - ui.calc_text_size(&place)[0]).max(0.0));
                // The place is the view's: with the mouse over a window it is only the last one.
                if ui.io().want_capture_mouse() {
                    ui.text_disabled(place);
                } else {
                    ui.text_colored(STATUS, place);
                }
            }
        });
}
