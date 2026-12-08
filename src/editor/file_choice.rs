//! The "Choose..." button beside a box that asks for a picture file: it opens the system's file
//! picker and puts the chosen path in the box. Where the system has no picker (the handheld) the
//! button is not drawn and the box alone is used.

use crate::platform::ffi::imgui::ui::Ui;
use crate::platform::ffi::sdl_dialog;

/// The pickers' askers: which box a picker's answer belongs to.
#[derive(Clone, Copy)]
pub(super) enum Asker {
    /// The Reference pictures window's file box.
    ReferencePicture = 1,
    /// The browser's box for a texture's picture of one's own.
    TexturePicture = 2,
}

/// The button, under the box drawn just before it (a panel's boxes are narrow); true on the frame the chosen path was
/// put in `text`.
pub(super) fn button(ui: &Ui, asker: Asker, text: &mut String) -> bool {
    if !sdl_dialog::AVAILABLE {
        return false;
    }
    if ui.button(format!("Choose...##{}", asker as u32)) {
        sdl_dialog::ask_for_picture(asker as u32);
    }
    match sdl_dialog::take_answer(asker as u32) {
        Some(Some(path)) => {
            *text = path;
            true
        }
        _ => false,
    }
}
