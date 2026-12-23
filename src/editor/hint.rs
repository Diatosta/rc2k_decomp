//! Explanations kept out of the way: a tooltip that wraps at a fixed width, and the dim one-line
//! notes whose hover holds the rest of an explanation (the topic of the help window has it all).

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

/// A dim line `short`, marked "(?)", whose hover holds the whole explanation `more`.
pub(super) fn note(ui: &Ui, short: impl AsRef<str>, more: impl AsRef<str>) {
    // The compact mode keeps only the mark; its hover has the line and the explanation.
    if super::interface::compact() {
        ui.text_disabled("(?)");
        if ui.is_item_hovered() {
            tip(ui, format!("{}\n{}", short.as_ref(), more.as_ref()));
        }
        return;
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled(format!("{} (?)", short.as_ref()));
    }
    if ui.is_item_hovered() {
        tip(ui, more);
    }
}

/// A dim note `short` of one line, marked "(?)" and cut with dots to the room it has, whose hover
/// holds `short` whole and the explanation `more`: for the fixed rows of a panel, which never grow.
pub(super) fn note_line(ui: &Ui, short: impl AsRef<str>, more: impl AsRef<str>) {
    let marked = format!("{} (?)", short.as_ref());
    let room = ui.content_region_avail()[0];
    ui.text_disabled(super::layout::fitted(ui, &marked, room));
    if ui.is_item_hovered() {
        tip(ui, format!("{}\n{}", short.as_ref(), more.as_ref()));
    }
}
