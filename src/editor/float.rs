//! A window of the editor that the player moves by its title bar and that stays on the display:
//! dragged past an edge it stops there (it is put back inside the same frame, so it never shows
//! outside), and a display that became smaller brings it back in.

use crate::platform::ffi::imgui::ui::{MouseButton, Ui, WindowFlags};
use rc2k_core::stage_edit::window_fit::{contains, fitted};
use rc2k_core::stage_edit::window_places::Place;

/// What is known of one floating window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Float {
    /// The window's place and size as last drawn.
    last: Option<([f32; 2], [f32; 2])>,
    /// Where in the window the title bar was taken (the mouse is that far from its corner).
    grab: Option<[f32; 2]>,
    /// Whether the window was folded up to its title bar when last drawn (it then draws nothing and
    /// the toolkit moves it, since `track` does not run).
    pub collapsed: bool,
    /// The player moved or resized the window and has not let go yet.
    touched: bool,
    /// Where the player left the window, once they let go: taken to be remembered.
    settled: Option<Place>,
}

impl Float {
    /// The window's flags: the editor moves it (so it stops at the display's edge) while it is
    /// open; folded up, the toolkit moves it by its title bar. It folds up by the arrow at the
    /// left of the title bar or a double click on the bar.
    pub fn flags(&self) -> WindowFlags {
        if self.collapsed {
            WindowFlags::empty()
        } else {
            WindowFlags::NO_MOVE
        }
    }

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

    /// The place the player just left the window at, once (to be remembered).
    pub fn take_settled(&mut self) -> Option<Place> {
        self.settled.take()
    }

    /// Forgets a move not yet taken (the windows were put back at their first places).
    pub fn forget_settled(&mut self) {
        self.touched = false;
        self.settled = None;
    }

    /// The window's place and size as last drawn (`None`: not drawn yet).
    pub fn last_drawn(&self) -> Option<([f32; 2], [f32; 2])> {
        self.last
    }

    /// Called inside the window: takes note of where it stands, and of a press on its title bar
    /// (the window cannot be moved by the toolkit, which would not stop it at the edge).
    pub fn track(&mut self, ui: &Ui) {
        let (at, size) = (ui.window_pos(), ui.window_size());
        let before = self.last.replace((at, size));
        let down = ui.is_mouse_down(MouseButton::Left);
        // Only a window that really changed while the button was held counts as moved by the
        // player (a click on the title bar, or the layout's own placing, does not).
        if down
            && before.is_some_and(|(was_at, was_size)| {
                was_size != size || (self.grab.is_some() && was_at != at)
            })
        {
            self.touched = true;
        }
        if !down && std::mem::take(&mut self.touched) {
            self.settled = Some(Place {
                at,
                size,
                seen: Some(ui.io().display_size()),
            });
        }
        if !down {
            self.grab = None;
        } else if self.grab.is_none() && ui.is_mouse_clicked(MouseButton::Left) {
            let title = ui.frame_height();
            let mouse = ui.mouse_pos();
            // Not on the fold arrow at the left nor the close button at the right, and the window the
            // mouse is over.
            let bar = ([at[0] + title, at[1]], [size[0] - 2.0 * title, title]);
            if ui.is_window_hovered() && contains(bar.0, bar.1, mouse) {
                self.grab = Some([mouse[0] - at[0], mouse[1] - at[1]]);
            }
        }
    }
}
