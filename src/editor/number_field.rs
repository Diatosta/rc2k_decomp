//! A field for a whole number that is taken when the typing is done, not at every key: with a "-"
//! and a "+" beside it that change it by one at once.

use crate::platform::ffi::imgui::ui::{StyleVar, Ui};

/// The field, `label` after it (its part after "##" is not shown). The number asked for: what was
/// typed, once the field is left, or one less or more than `value`, when a button beside it is
/// pressed. The field, the buttons and the label are one item for a tip.
pub(super) fn input(ui: &Ui, label: &str, value: i32) -> Option<i32> {
    let shown = label.split("##").next().unwrap_or(label);
    let side = ui.frame_height();
    let gap = ui.clone_style().item_inner_spacing()[0];
    let field = (ui.calc_item_width() - 2.0 * (side + gap)).max(1.0);
    let _id = ui.push_id(label);
    let _gap = ui.push_style_var(StyleVar::ItemSpacing([gap, gap]));
    ui.group(|| {
        let mut typed = value;
        ui.set_next_item_width(field);
        ui.input_int_config("##number").step(0).build(&mut typed);
        let mut asked = ui.is_item_deactivated_after_edit().then_some(typed);
        ui.same_line();
        if ui.button_with_size("-", [side, side]) {
            asked = Some(value.saturating_sub(1));
        }
        ui.same_line();
        if ui.button_with_size("+", [side, side]) {
            asked = Some(value.saturating_add(1));
        }
        if !shown.is_empty() {
            ui.same_line();
            ui.text(shown);
        }
        asked
    })
}
