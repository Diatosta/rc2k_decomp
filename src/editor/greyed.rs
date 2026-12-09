//! Widgets that cannot work here, greyed out with the reason on hover, instead of a refusal after
//! the click.

use crate::platform::ffi::imgui::ui::{ItemHoveredFlags, Ui};

/// What `add` draws, greyed out (and not clickable) when `reason` is given; hovering it says why.
/// `add` is one widget, so the hover is about it.
pub(super) fn unless<R>(ui: &Ui, reason: Option<&str>, add: impl FnOnce() -> R) -> R {
    let off = ui.begin_disabled_with_cond(reason.is_some());
    let result = add();
    drop(off);
    if let Some(why) = reason
        && ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED)
    {
        super::hint::tip(ui, why);
    }
    result
}
