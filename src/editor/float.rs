//! A window of the editor that the player moves by its title bar and that stays on the display:
//! dragged past an edge it stops there (it is put back inside the same frame, so it never shows
//! outside), and a display that became smaller brings it back in.

use crate::platform::ffi::imgui::ui::{MouseButton, Ui};
use rc2k_core::stage_edit::window_fit::{contains, fitted};

/// What is known of one floating window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Float {
    /// The window's place and size as last drawn.
    last: Option<([f32; 2], [f32; 2])>,
    /// Where in the window the title bar was taken (the mouse is that far from its corner).
    grab: Option<[f32; 2]>,
}

impl Float {
    /// The place the window is put at this frame, if the editor decides it: where the mouse takes
    /// it while its title bar is held, else back inside the display when it is not. `bottom` is the
    /// height at the bottom of the display (the status bar) the window keeps off.
    pub fn forced(&self, ui: &Ui, display: [f32; 2], bottom: f32) -> Option<[f32; 2]> {
        let (at, size) = self.last?;
        if let Some(held) = self.grab {
            let mouse = ui.mouse_pos();
            return Some(fitted(
                [mouse[0] - held[0], mouse[1] - held[1]],
                size,
                display,
                bottom,
            ));
        }
        let inside = fitted(at, size, display, bottom);
        (inside != at).then_some(inside)
    }

    /// The size the window is cut to, if it is larger than the display (less `bottom`): after the
    /// display got smaller.
    pub fn cut(&self, display: [f32; 2], bottom: f32) -> Option<[f32; 2]> {
        let (_, size) = self.last?;
        let room = [display[0], (display[1] - bottom).max(1.0)];
        (size[0] > room[0] || size[1] > room[1])
            .then(|| [size[0].min(room[0]), size[1].min(room[1])])
    }

    /// Called inside the window: takes note of where it stands, and of a press on its title bar
    /// (the window cannot be moved by the toolkit, which would not stop it at the edge).
    pub fn track(&mut self, ui: &Ui) {
        let (at, size) = (ui.window_pos(), ui.window_size());
        self.last = Some((at, size));
        if !ui.is_mouse_down(MouseButton::Left) {
            self.grab = None;
        } else if self.grab.is_none() && ui.is_mouse_clicked(MouseButton::Left) {
            let title = ui.frame_height();
            let mouse = ui.mouse_pos();
            // Not on the close button at the right, and the window the mouse is over.
            let bar = ([at[0], at[1]], [size[0] - title, title]);
            if ui.is_window_hovered() && contains(bar.0, bar.1, mouse) {
                self.grab = Some([mouse[0] - at[0], mouse[1] - at[1]]);
            }
        }
    }
}
