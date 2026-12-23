//! The command palette (Ctrl+Space): a box to type in, and under it the editor's commands and the
//! open mod mode's that match, best first. Enter runs the one chosen, Up and Down choose, Escape
//! closes; a command that cannot be run now says why in red and does nothing. The star at the right
//! of a line (or Ctrl+F on the chosen one) makes the command a favourite, listed first in the
//! right-click menu where it is about what was clicked (`rc2k_core::stage_edit::favourites`).

use super::commands::{Entry, palette_entries, run_action};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{
    Condition, FocusedFlags, Key, SelectableFlags, Ui, WindowFlags,
};
use rc2k_core::stage_edit::commands::{Candidate, PALETTE_KEY, filter, step_choice};
use rc2k_core::stage_edit::favourites::Favourite;

/// The lines the list shows before it scrolls.
const LINES: f32 = 12.0;
/// The box's width in text heights, and its share of the window.
const WIDTH_EMS: f32 = 44.0;
const WIDTH_SHARE: f32 = 0.9;
/// How far down the window the box's top is.
const TOP_SHARE: f32 = 0.16;
/// The colour of a command's reason and of its key.
pub(super) const REASON: [f32; 4] = [1.0, 0.5, 0.45, 1.0];

/// The palette's state.
#[derive(Default)]
pub struct State {
    pub open: bool,
    query: String,
    chosen: usize,
    moved: bool,
}

impl State {
    /// Opens it with nothing typed, or closes it.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.query.clear();
        self.chosen = 0;
        self.moved = true;
    }
}

/// How wide the text of an entry is: its label and, when it cannot be run, the reason after it.
pub(super) fn text_width(ui: &Ui, entry: &Entry) -> f32 {
    let gap = ui.calc_text_size("  ")[0];
    let reason = entry
        .why
        .as_ref()
        .map_or(0.0, |why| gap + ui.calc_text_size(why)[0]);
    ui.calc_text_size(&entry.label)[0] + reason
}

/// What is written at the right of an entry: its group (the palette's) and its key.
fn tail_of(entry: &Entry, with_group: bool) -> String {
    match (with_group, entry.key.is_empty()) {
        (true, true) => entry.group.clone(),
        (true, false) => format!("{}   {}", entry.group, entry.key),
        (false, _) => entry.key.clone(),
    }
}

/// How wide the tail is.
pub(super) fn tail_width(ui: &Ui, entry: &Entry, with_group: bool) -> f32 {
    ui.calc_text_size(tail_of(entry, with_group))[0]
}

/// One line of a list: the label, the reason in red when it cannot be run, the key at the right
/// (`right`: where the tail ends, in the window's own pixels). Returns whether it was clicked (a
/// greyed one never is).
pub(super) fn line(
    ui: &Ui,
    entry: &Entry,
    chosen: bool,
    id: usize,
    right: f32,
    with_group: bool,
) -> bool {
    let off = ui.begin_disabled_with_cond(entry.why.is_some());
    // The palette's star sits over the line's right end and takes its own clicks.
    let clicked = ui
        .selectable_config(format!("{}##entry{id}", entry.label))
        .selected(chosen)
        .flags(SelectableFlags::ALLOW_OVERLAP)
        .build();
    drop(off);
    if let Some(why) = &entry.why {
        ui.same_line();
        ui.text_colored(REASON, why);
    }
    let tail = tail_of(entry, with_group);
    if !tail.is_empty() {
        let width = ui.calc_text_size(&tail)[0];
        ui.same_line_with_pos((right - width).max(0.0));
        ui.text_disabled(tail);
    }
    clicked
}

/// The star of a line of the palette, at `right` (the window's own pixels): filled for a favourite.
/// Returns whether it was clicked.
fn star(ui: &Ui, on: bool, id: usize, right: f32) -> bool {
    let side = ui.text_line_height();
    ui.same_line_with_pos(right - side);
    let at = ui.cursor_screen_pos();
    let clicked = ui.invisible_button(format!("##star{id}"), [side, side]);
    let hovered = ui.is_item_hovered();
    super::browser::draw_star(
        ui,
        [at[0] + side / 2.0, at[1] + side / 2.0],
        side * 0.45,
        on,
        hovered,
    );
    if hovered {
        ui.tooltip_text(if on {
            "A favourite: first in the right-click menu (click to take the star off)"
        } else {
            "Make it a favourite: first in the right-click menu where it applies (Ctrl+F)"
        });
    }
    clicked
}

/// The favourite starred, or its star taken off, said in the status line.
fn toggle_star(editor: &mut Editor, favourite: &Favourite, label: &str) {
    match super::interface::toggle_favourite(favourite) {
        Ok(true) => editor.message = format!("{label} is a favourite now"),
        Ok(false) => editor.message = format!("{label} is not a favourite any more"),
        Err(why) => editor.refuse(format!("{label}: {why}")),
    }
}

/// The palette, when it is open.
pub(super) fn draw(ui: &Ui, editor: &mut Editor) {
    if !editor.palette.open {
        return;
    }
    let entries = palette_entries(editor);
    let candidates: Vec<Candidate<'_>> = entries
        .iter()
        .map(|e| Candidate {
            label: &e.label,
            group: &e.group,
            enabled: e.why.is_none(),
        })
        .collect();
    let query = editor.palette.query.trim_start().to_owned();
    let shown = filter(&query, &candidates);
    let count = shown.len();
    let step =
        i32::from(ui.is_key_pressed(Key::DownArrow)) - i32::from(ui.is_key_pressed(Key::UpArrow));
    if step != 0 {
        editor.palette.chosen = step_choice(editor.palette.chosen, step, count);
        editor.palette.moved = true;
    }
    editor.palette.chosen = editor.palette.chosen.min(count.saturating_sub(1));
    let [display_w, display_h] = ui.io().display_size();
    let em = ui.current_font_size();
    let width = (em * WIDTH_EMS).min(display_w * WIDTH_SHARE);
    let mut close = false;
    let mut run = None;
    let mut starred: Option<(Favourite, String)> = None;
    ui.window("Do what?##command_palette")
        .flags(
            WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_RESIZE
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_MOVE,
        )
        .position(
            [(display_w - width) / 2.0, display_h * TOP_SHARE],
            Condition::Always,
        )
        .size([width, 0.0], Condition::Always)
        .build(|| {
            ui.set_keyboard_focus_here();
            ui.set_next_item_width(-1.0);
            let before = editor.palette.query.clone();
            ui.input_text("##palette_query", &mut editor.palette.query)
                .hint(format!("type a command ({})", PALETTE_KEY.name()))
                .build();
            if editor.palette.query != before {
                editor.palette.chosen = 0;
                editor.palette.moved = true;
            }
            let right = ui.window_width() - ui.clone_style().window_padding()[0] * 2.0;
            let favourites = super::interface::favourites();
            // The tails end before the stars' column.
            let star_column = ui.text_line_height() + ui.clone_style().item_spacing()[0];
            ui.child_window("##palette_list")
                .size([0.0, ui.frame_height_with_spacing() * LINES])
                .build(ui, || {
                    for (row, &at) in shown.iter().enumerate() {
                        let entry = &entries[at];
                        let here = row == editor.palette.chosen;
                        if line(ui, entry, here, at, right - star_column, true) {
                            run = Some(entry.action);
                        }
                        if let Some(favourite) = &entry.favourite
                            && star(ui, favourites.has(favourite), at, right)
                        {
                            starred = Some((favourite.clone(), entry.label.clone()));
                        }
                        if here && std::mem::take(&mut editor.palette.moved) {
                            ui.set_scroll_here_y(0.5);
                        }
                    }
                    if shown.is_empty() {
                        ui.text_disabled("no command matches");
                    }
                });
            let chosen = shown.get(editor.palette.chosen).map(|&at| &entries[at]);
            if let Some(entry) = chosen {
                let note = if entry.help.is_empty() {
                    ""
                } else {
                    &entry.help
                };
                ui.text_disabled(note);
            }
            ui.separator();
            ui.text_disabled(format!(
                "{} of {} commands | Enter does it | Up / Down chooses | Ctrl+F stars | Esc closes",
                count,
                entries.len()
            ));
            if ui.is_key_pressed(Key::Enter) || ui.is_key_pressed(Key::KeypadEnter) {
                match chosen {
                    Some(entry) if entry.why.is_none() => run = Some(entry.action),
                    Some(entry) => {
                        let why = entry.why.clone().unwrap_or_default();
                        editor.refuse(format!("{}: {why}", entry.label));
                    }
                    None => {}
                }
            }
            if ui.is_key_pressed(Key::Escape) {
                close = true;
            }
            // Ctrl+F is the palette's only while it has the keyboard (the help window's search
            // takes it when that window has).
            if ui.is_window_focused_with_flags(FocusedFlags::ROOT_AND_CHILD_WINDOWS)
                && ui.io().key_ctrl()
                && ui.is_key_pressed(Key::F)
                && let Some(entry) = chosen
            {
                match &entry.favourite {
                    Some(favourite) => starred = Some((favourite.clone(), entry.label.clone())),
                    None => editor.refuse(format!(
                        "{}: a mode's tool cannot be a favourite",
                        entry.label
                    )),
                }
            }
        });
    if let Some((favourite, label)) = starred {
        toggle_star(editor, &favourite, &label);
    }
    if let Some(action) = run {
        editor.palette.open = false;
        run_action(editor, action);
    }
    if close {
        editor.palette.open = false;
    }
}
