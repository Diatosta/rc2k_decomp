//! The editor's windows, laid out as Blender lays out its own: a tool shelf on the left (T), the Item
//! panel on the right (N), a status bar along the bottom, the mode at the top right of the view,
//! and the help in a window of its own (F1). The windows keep to the display's size and the
//! places they are given are remembered by the debug UI's own settings.

use super::panel::{
    Screen, blender_keys, close_question, merge_menu, mouse, overlay, picking_marks, redo,
    save_now, toggle_removed, undo,
};
use super::state::{self, Editor, Target, Tool};
use super::{help, item_panel};
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::{Condition, ItemHoveredFlags, Ui, WindowFlags};
use rc2k_core::stage_edit::camera_view;
use rc2k_core::stage_edit::weld::MergeKind;
use rc2k_program::editor::mode::HostEdits;

/// The Item panel's and the shelf's widths, and the help's, at the font size the layout was made
/// for (13 pixels); they grow with the font and never take more than a share of the display.
const ITEM_WIDTH: f32 = 340.0;
const SHELF_WIDTH: f32 = 190.0;
const ITEM_SHARE: f32 = 0.42;
const SHELF_SHARE: f32 = 0.26;
/// The texture browser's window, in font heights: its height, and the least width it is docked with.
const BROWSER_EMS: f32 = 17.0;
const BROWSER_LEAST_EMS: f32 = 30.0;
/// The look of the window's background.
const BACKGROUND: f32 = 0.92;
/// The colour of a refusal, of an ordinary line of the status bar and of the tool's keys.
const REFUSED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
const STATUS: [f32; 4] = [0.75, 0.95, 0.8, 1.0];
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
    /// held by its title bar, or was found outside the display).
    pub(super) fn place(
        &self,
        float: &super::float::Float,
        ui: &Ui,
        first: [f32; 2],
        when: Condition,
    ) -> ([f32; 2], Condition) {
        match float.forced(ui, [self.width, self.height], self.bar) {
            Some(at) => (at, Condition::Always),
            None => (first, when),
        }
    }

    /// The size a window is given: `first` as `when` says, cut to the display when it is larger.
    pub(super) fn sized(
        &self,
        float: &super::float::Float,
        first: [f32; 2],
        when: Condition,
    ) -> ([f32; 2], Condition) {
        match float.cut([self.width, self.height], self.bar) {
            Some(size) => (size, Condition::Always),
            None => (first, when),
        }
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
        overlay(ui, &screen, editor);
        super::hover::update(ui, &screen, editor);
        super::road_job::poll(editor);
        super::road_preview::refresh(editor);
        super::road_preview::draw(ui, &screen, editor);
        super::lines::frame(ui, &screen, editor);
        super::ghost::draw(ui, &screen, editor);
        super::sculpt::draw(ui, &screen, editor);
        super::paint::draw(ui, &screen, editor);
        picking_marks(ui, &screen, editor);
        super::boxsel::draw(ui, &screen, editor);
        super::status::draw_rings(ui, &screen, editor);
    }
    super::details_ui::refresh_base(o, editor);
    super::overview_map::prepare(o, editor);
    super::status::track(editor);
    windows(ui, editor);
    super::status::draw_toast(ui, editor);
    merge_menu(ui, editor);
    super::mod_ui::popup(ui, editor);
    super::mod_panel::revert_question(ui, editor);
    super::foreign_mod::question(ui, editor);
    super::road_job::question(ui, editor);
    close_question(ui, editor);
}

/// All the editor's windows.
fn windows(ui: &Ui, editor: &mut Editor) {
    editor.preview.clear();
    let frame = Frame::of(ui);
    // A display of another size (or a window found outside it) puts the windows back at their
    // first places.
    let display = [frame.width, frame.height];
    let refit = std::mem::take(&mut editor.panels.refit) || editor.panels.placed_for != display;
    editor.panels.placed_for = display;
    if editor.panels.shelf {
        shelf(ui, editor, &frame, refit);
    }
    // The browser comes before the Item panel: a texture clicked for a "Pick..." button there is
    // taken by the button in the same frame.
    if editor.tool != Tool::Line {
        editor.texture_pick.disarm();
    }
    super::browser::window(ui, editor, &frame, refit);
    if editor.panels.item {
        item(ui, editor, &frame, refit);
    }
    editor.texture_pick.forget_given();
    super::paint::window(ui, editor);
    status_bar(ui, editor, &frame);
    if editor.sections.open {
        sections(ui, editor, &frame, refit);
    }
    if editor.details.open {
        details(ui, editor, &frame, refit);
    }
    if editor.overview_map.open {
        super::overview_map::window(ui, editor, &frame);
    }
    if editor.panels.help {
        help::window(ui, editor, &frame);
    }
    super::stage_ui::window(ui, editor, &frame);
    super::status::window(ui, editor, &frame);
}

/// The tool shelf: the tools, the edits and views, the mod to save into.
fn shelf(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let mut open = true;
    let (at, put) = frame.place(&editor.panels.shelf_at, ui, [frame.gap, frame.top], when);
    let (size, grown) = frame.sized(
        &editor.panels.shelf_at,
        [frame.shelf_width(), frame.panel_height()],
        when,
    );
    let drawn = ui
        .window("Tools##edit_shelf")
        .opened(&mut open)
        .flags(editor.panels.shelf_at.flags())
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.shelf_at.track(ui);
            let wide = ui.content_region_avail()[0];
            for (tool, name, key) in [
                (Tool::Move, "Move", "1"),
                (Tool::Face, "New face", "2"),
                (Tool::Object, "New object", "3"),
                (Tool::Line, "Lines", "4"),
                (Tool::Sculpt, "Sculpt", "5"),
            ] {
                let off = (tool == Tool::Sculpt
                    && editor.program.is_some()
                    && !editor.mode_takes(HostEdits::MOVE_CORNERS))
                .then_some(
                    "a course a mod's program builds is changed by the mode's own entries, not by moving its points",
                );
                let chosen = super::greyed::unless(ui, off, || {
                    ui.selectable_config(format!("{name}  ({key})"))
                        .selected(editor.tool == tool)
                        .build()
                });
                if chosen {
                    editor.tool = tool;
                }
            }
            super::mod_ui::shelf(ui, editor, wide);
            ui.separator();
            ui.text("Edit");
            let picked = editor.picked_face();
            {
                let _off = ui.begin_disabled_with_cond(picked.is_none());
                let deletes = editor.mode_takes(rc2k_program::editor::mode::HostEdits::HIDE);
                let away = !deletes && picked.is_some_and(|f| editor.session.is_removed(f));
                if ui.button_with_size(
                    if deletes {
                        "Delete (Del)"
                    } else if away {
                        "Put back (Del)"
                    } else {
                        "Take away (Del)"
                    },
                    [wide, 0.0],
                ) {
                    toggle_removed(editor);
                }
                if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
                    super::hint::tip(ui, super::item_panel::take_away_tip(deletes));
                }
                if ui.button_with_size("Hide (H)", [wide, 0.0]) {
                    editor.asks.hide = Some(true);
                }
            }
            if ui.button_with_size("Show hidden (Alt+H)", [wide, 0.0]) {
                editor.asks.hide = Some(false);
            }
            {
                let _off = ui.begin_disabled_with_cond(editor.merge_picks.len() < 2);
                if ui.button_with_size("Merge corners (Ctrl+J)", [wide, 0.0]) {
                    editor.asks.merge = Some(MergeKind::Corners);
                }
            }
            {
                let _off = ui.begin_disabled_with_cond(editor.merge_picks.len() < 4);
                if ui.button_with_size("Merge in pairs (Ctrl+Shift+J)", [wide, 0.0]) {
                    editor.asks.merge = Some(MergeKind::Pairs);
                }
                if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
                    super::panel::show_pairs(editor, MergeKind::Pairs);
                    super::hint::tip(ui,
                        "Two rows of corners picked: each corner of the row picked first meets the corner across, and the faces left with no area are taken away.",
                    );
                }
            }
            {
                let _off = ui.begin_disabled_with_cond(editor.selected.is_empty());
                if ui.button_with_size("Collapse the faces", [wide, 0.0]) {
                    editor.asks.merge = Some(MergeKind::Collapse);
                }
                if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
                    super::panel::show_pairs(editor, MergeKind::Collapse);
                    super::hint::tip(ui,
                        "A strip of faces picked: each shorter edge collapses to its top, its bottom or its middle, and the strip's faces are taken away.",
                    );
                }
            }
            {
                let _off = ui.begin_disabled_with_cond(editor.selected.len() < 2);
                if ui.button_with_size("Copy picture (Ctrl+T)", [wide, 0.0]) {
                    super::panel::copy_picture(editor);
                }
                if ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED) {
                    super::hint::tip(ui,
                        "The face clicked last gives its own picture to the other selected faces.",
                    );
                }
            }
            {
                let _off = ui.begin_disabled_with_cond(!editor.can_undo());
                if ui.button_with_size("Undo (Ctrl+Z)", [wide, 0.0]) {
                    undo(editor);
                }
            }
            {
                let _off = ui.begin_disabled_with_cond(!editor.can_redo());
                if ui.button_with_size("Redo (Ctrl+Y)", [wide, 0.0]) {
                    redo(editor);
                }
            }
            ui.text_disabled("G grabs with the mouse");
            ui.separator();
            ui.text("View");
            ui.checkbox("Faces taken away", &mut editor.show_ghosts);
            super::panel::taken_away_list(ui, editor);
            if ui.checkbox("Wireframe (Z)", &mut editor.wireframe) {
                editor.nearby_stale = true;
            }
            if ui.checkbox("Gaps in red (V)", &mut editor.show_gaps) {
                editor.nearby = None;
            }
            super::overlaps::section(ui, editor, wide);
            super::mod_overlays::shelf_box(ui, editor);
            ui.separator();
            if ui.button_with_size("Behind the car (C)", [wide, 0.0]) {
                editor.behind_car = true;
            }
            if ui.button_with_size(
                if editor.placing {
                    "Leave place mode (P)"
                } else {
                    "Place the car (P)"
                },
                [wide, 0.0],
            ) {
                super::place_car::toggle(editor);
            }
            if ui.button_with_size(
                if editor.map.is_some() {
                    "Back to the camera (M)"
                } else {
                    "The whole stage (M)"
                },
                [wide, 0.0],
            ) {
                editor.toggle_map();
            }
            if ui.button_with_size(
                if editor.overview_map.open {
                    "Close the map window (Shift+M)"
                } else {
                    "Map window (Shift+M)"
                },
                [wide, 0.0],
            ) {
                editor.overview_map.toggle();
            }
            view_buttons(ui, editor);
            super::reference_images::section(ui, editor);
            {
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
            if matches!(editor.target, Target::Program) {
                // The page and the looks of a course a mod's program builds come from the stages it
                // joins: there is no stage of its own to hold them.
                ui.separator();
                ui.text("Extras");
                for (label, why) in [
                    (
                        "Sections (look along the stage)",
                        "this course is built by a mod's program: its sky, light and weather along the route are those of the stages it joins, one section to a stage",
                    ),
                    (
                        "Stage details",
                        "this course is built by a mod's program: its page (length, surfaces, description) is worked out from the stages it joins",
                    ),
                ] {
                    super::greyed::unless(ui, Some(why), || {
                        ui.button_with_size(label, [wide, 0.0])
                    });
                }
            } else {
                ui.separator();
                ui.text("Extras");
                if ui.button_with_size(
                    if editor.sections.open {
                        "Close the sections"
                    } else {
                        "Sections (look along the stage)"
                    },
                    [wide, 0.0],
                ) {
                    editor.sections.open = !editor.sections.open;
                }
                if ui.button_with_size(
                    if editor.details.open {
                        "Close the stage details"
                    } else {
                        "Stage details"
                    },
                    [wide, 0.0],
                ) {
                    editor.details.open = !editor.details.open;
                }
            }
            ui.separator();
            ui.text("Mod");
            ui.set_next_item_width(wide);
            ui.input_text("##mod", &mut editor.mod_id).build();
            if super::stage_ui::form_applies(editor)
                && ui.button_with_size("New stage...", [wide, 0.0])
            {
                editor.form.show = !editor.form.show;
            }
            let what = match editor.target {
                Target::Edits => "Save",
                Target::Stage(_) => "Save stage",
                Target::Program => "Save the document",
            };
            let save_off = super::panel::save_unavailable(editor);
            let save_label = if editor.unsaved() {
                format!("{what} (Ctrl+S) *")
            } else {
                format!("{what} (Ctrl+S)")
            };
            if super::greyed::unless(ui, save_off, || {
                ui.button_with_size(save_label, [wide, 0.0])
            }) {
                save_now(editor);
            }
            if ui.button_with_size("Close (Esc)", [wide, 0.0]) {
                editor.request_close();
            }
            if ui.button_with_size("Help (F1)", [wide, 0.0]) {
                editor.panels.help = !editor.panels.help;
                if editor.panels.help {
                    editor.panels.help_topic = super::help::topic_of_tool(editor);
                }
            }
        });
    editor.panels.shelf_at.collapsed = drawn.is_none();
    editor.panels.shelf = open;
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
    let first = [frame.width - width - frame.gap, frame.top];
    let (at, put) = frame.place(&editor.panels.item_at, ui, first, when);
    let (size, grown) = frame.sized(&editor.panels.item_at, [width, frame.panel_height()], when);
    let drawn = ui
        .window("Item##edit_item")
        .opened(&mut open)
        .flags(
            editor.panels.item_at.flags()
                | WindowFlags::NO_SCROLLBAR
                | WindowFlags::NO_SCROLL_WITH_MOUSE,
        )
        .size(size, grown)
        .position(at, put)
        .bg_alpha(BACKGROUND)
        .build(|| {
            editor.panels.item_at.track(ui);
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
    let first = [(frame.width - width) / 2.0, frame.top];
    let (at, put) = frame.place(&editor.panels.sections_at, ui, first, when);
    let (size, grown) = frame.sized(
        &editor.panels.sections_at,
        [width, (frame.panel_height() * 0.9).min(frame.above_dock())],
        when,
    );
    let mut open = true;
    let drawn = ui
        .window("Sections##edit_sections")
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
    let when = if refit {
        Condition::Always
    } else {
        Condition::FirstUseEver
    };
    let width = frame.item_width() * 1.2;
    let first = [(frame.width - width) / 2.0, frame.top];
    let (at, put) = frame.place(&editor.panels.details_at, ui, first, when);
    let (size, grown) = frame.sized(
        &editor.panels.details_at,
        [width, (frame.panel_height() * 0.7).min(frame.above_dock())],
        when,
    );
    let mut open = true;
    let drawn = ui
        .window("Stage details##edit_details")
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

/// The views along an axis, as buttons (the keypad's 1, 3, 7, 5 and 9 do the same): for a keyboard
/// with no keypad.
fn view_buttons(ui: &Ui, editor: &mut Editor) {
    use rc2k_core::stage_edit::ortho::Side;
    ui.text(format!("View: {}", editor.views.name(&editor.camera)));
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
    let wide = ui.content_region_avail()[0];
    let label = if editor.views.is_ortho() {
        "Perspective (keypad 5)"
    } else {
        "Orthographic (keypad 5)"
    };
    if ui.button_with_size(label, [wide, 0.0]) {
        editor.views.toggle(&mut editor.camera);
    }
    if ui.button_with_size("Opposite side (keypad 9)", [wide, 0.0]) {
        editor.views.flip(&mut editor.camera);
    }
}

/// What a line of the status bar is cut to when it is too long for the bar: the end, with dots.
fn fitted(ui: &Ui, text: &str, width: f32) -> String {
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
    match editor.tool {
        Tool::Move | Tool::Mod => {
            "Click picks | Shift+click adds | Ctrl+click picks a row | drag a box | Alt+click next face | G grab | Del take away | P place the car | H hide | Tab faces / corners | arrows, Page Up / Down nudge (Shift: ten) | [ ] darken / lighten | L lay from above | , . turn the picture | F frame | Ctrl+J merge | F1 help"
        }
        Tool::Face => {
            "Click the ground for each corner | click the first corner again or Enter closes the face | drag a box chooses faces | Ctrl+Z undo | F1 help"
        }
        Tool::Line => {
            "Click the ground: a point of the line | click the curve: a point into it | drag a point | box chooses points | Delete | Enter applies | Esc lets go | Ctrl+Z undo | F1 help"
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
            let (line, colour) = match refused {
                Some(why) => (why.as_str(), REFUSED),
                None => (editor.message.as_str(), STATUS),
            };
            let line = if line.is_empty() { "Ready" } else { line };
            let mark = "unsaved *";
            let room = if editor.unsaved() {
                wide - ui.calc_text_size(mark)[0] - ui.current_font_size()
            } else {
                wide
            };
            let shown = fitted(ui, line, room);
            ui.text_colored(colour, &shown);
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
                    ui.text_disabled("Click: the messages so far");
                });
            }
            let opened = ui.is_item_clicked();
            if editor.unsaved() {
                ui.same_line_with_pos(wide - ui.calc_text_size(mark)[0]);
                ui.text_colored(UNSAVED, mark);
            }
            if opened {
                editor.status.window = !editor.status.window;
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
