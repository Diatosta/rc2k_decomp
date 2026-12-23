//! Controls laid out in a row that breaks where the window runs out: each control is asked whether
//! it fits on the line so far (and goes on the same line when it does), so a narrow window stacks
//! what a wide one puts side by side, and no label is cut at the edge.

use crate::platform::ffi::imgui::ui::Ui;

/// The space the toolkit leaves between two controls, in font heights.
const SPACING_EMS: f32 = 0.62;

/// The line being filled.
#[derive(Clone, Copy, Debug)]
pub struct Flow {
    /// The room a line has.
    total: f32,
    /// What the line holds so far (0 for a new line).
    used: f32,
    /// The space between two controls.
    spacing: f32,
}

impl Flow {
    /// A flow over `total` pixels, with `spacing` between controls.
    pub fn new(total: f32, spacing: f32) -> Self {
        Self {
            total,
            used: 0.0,
            spacing,
        }
    }

    /// A flow over the room left in the window now.
    pub fn of_window(ui: &Ui) -> Self {
        Self::new(
            ui.content_region_avail()[0],
            ui.current_font_size() * SPACING_EMS,
        )
    }

    /// Whether a control `width` wide goes on the line so far (true) or starts a new one (false);
    /// either way it is counted in.
    pub fn fits(&mut self, width: f32) -> bool {
        let same = self.used > 0.0 && self.used + self.spacing + width <= self.total;
        self.used = if same {
            self.used + self.spacing + width
        } else {
            width
        };
        same
    }

    /// Makes room for a control `width` wide: the cursor goes on the same line when it fits.
    pub fn next(&mut self, ui: &Ui, width: f32) {
        if self.fits(width) {
            ui.same_line();
        }
    }

    /// Makes room for a button or a line of text with this label.
    pub fn next_label(&mut self, ui: &Ui, label: &str) {
        let width = label_width(ui, label);
        self.next(ui, width);
    }

    /// Makes room for a button with this label, by its exact width: for a row that just fits.
    pub fn next_button(&mut self, ui: &Ui, label: &str) {
        let shown = label.split("##").next().unwrap_or(label);
        let padding = ui.clone_style().frame_padding()[0] * 2.0;
        self.next(ui, ui.calc_text_size(shown)[0] + padding);
    }

    /// Makes room for a line of text, by its exact width.
    pub fn next_text(&mut self, ui: &Ui, text: &str) {
        self.next(ui, ui.calc_text_size(text)[0]);
    }
}

/// The width of a button labelled `label`, and of a checkbox or a radio button with it.
pub fn label_width(ui: &Ui, label: &str) -> f32 {
    let shown = label.split("##").next().unwrap_or(label);
    ui.calc_text_size(shown)[0] + ui.frame_height() * 1.6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_go_on_a_line_until_it_is_full() {
        let mut flow = Flow::new(100.0, 10.0);
        assert!(!flow.fits(40.0));
        assert!(flow.fits(40.0));
        assert!(!flow.fits(20.0));
        assert!(flow.fits(20.0));
    }

    #[test]
    fn a_control_wider_than_the_line_has_a_line_to_itself() {
        let mut flow = Flow::new(50.0, 4.0);
        assert!(!flow.fits(80.0));
        assert!(!flow.fits(10.0));
    }
}
