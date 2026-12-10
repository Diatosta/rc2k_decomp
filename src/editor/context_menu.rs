//! The right-click menu of the view: a right click that does not drag (the right button held and
//! moved is the camera's turn) opens a menu of what can be done to the selection, at the mouse. The
//! entries are the command table's (`rc2k_core::stage_edit::commands::MENU`) and the open mod mode's
//! commands; a command that cannot be run is greyed with its reason.

use super::commands::{Entry, menu_entries, run_action};
use super::palette::{line, tail_width, text_width};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::right_click::Press;

const MENU: &str = "view menu";

/// The right button's state in the view.
#[derive(Default)]
pub struct State {
    /// The right button went down in the view and is still down.
    pub press: Option<Press>,
    /// The menu is to open at the next frame's draw.
    pub ask: bool,
    /// The menu is open.
    pub open: bool,
}

/// The selection in words, the menu's first line.
fn header(editor: &Editor) -> String {
    let faces = super::panel::faces_to_act_on(editor);
    match faces.as_slice() {
        [] => "nothing picked".to_owned(),
        [one] => format!("face {one} picked"),
        many => format!("{} picked", super::words::count(many.len(), "face")),
    }
}

/// The menu, once a frame: opened when asked, a click on a line runs it.
pub(super) fn draw(ui: &Ui, editor: &mut Editor) {
    if std::mem::take(&mut editor.context.ask) {
        ui.open_popup(MENU);
    }
    let mut run = None;
    let head = header(editor);
    let entries: Vec<Entry> = if ui.is_popup_open(MENU) {
        menu_entries(editor)
    } else {
        Vec::new()
    };
    ui.popup(MENU, || {
        ui.text_disabled(&head);
        ui.separator();
        // The keys line up at the right of the widest line.
        let pad = ui.clone_style().window_padding()[0];
        let gap = ui.current_font_size();
        let wide = entries
            .iter()
            .map(|e| text_width(ui, e) + gap + tail_width(ui, e, false))
            .fold(ui.calc_text_size(&head)[0], f32::max);
        for (n, entry) in entries.iter().enumerate() {
            if line(ui, entry, false, n, pad + wide, false) {
                run = Some(entry.action);
            }
        }
    });
    editor.context.open = ui.is_popup_open(MENU);
    if let Some(action) = run {
        run_action(editor, action);
    }
}
