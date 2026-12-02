//! The replay checker: the window the viewer's "mods" button opens. It says whether the replay
//! is unmodified or which mods it was made with (version, whether each changes looks only or how the
//! game plays and in which areas), whether this install has the same, and what is missing or
//! different. The rules and the words are `rc2k_core::mods::record`.

use crate::race::owner::Race;

/// The window's text for the replay being viewed.
fn text(race: &Race) -> String {
    let made_with = race
        .replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .map(|e| e.mods.clone())
        .unwrap_or_default();
    let report = rc2k_core::mods::record::check(&made_with, &crate::mods::records());
    rc2k_core::mods::record::describe(&report).join("\n")
}

/// Shows the window and waits for it to be dismissed.
pub(crate) fn show(race: &Race) {
    crate::error_dialog::notice(&text(race));
}
