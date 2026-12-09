//! Explanations kept out of the way: a tooltip that wraps at a fixed width,.

use crate::platform::ffi::imgui::ui::Ui;

/// How wide a tooltip is, in font heights.
pub(super) const TIP_EMS: f32 = 30.0;

/// The tooltip `text` for the item hovered now, wrapped at `TIP_EMS` (call it while the item is
/// hovered).
pub(super) fn tip(ui: &Ui, text: impl AsRef<str>) {
    ui.tooltip(|| {
        let _wrap = ui.push_text_wrap_pos(ui.current_font_size() * TIP_EMS);
        ui.text(text.as_ref());
    });
}
