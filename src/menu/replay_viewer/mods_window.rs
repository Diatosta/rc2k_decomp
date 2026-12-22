//! The replay checker: the window the viewer's "mods" button opens. It says whether the replay
//! is unmodified or which mods it was made with (version, whether each changes looks only or how the
//! game plays and in which areas), whether this install has the same (the mods installed, switched on or not: the replay plays with
//! its own), the rally of a mod it was made in, and what is missing or different. The rules and the words are `rc2k_core::mods::record`.

use crate::race::owner::Race;

/// The window's text for the replay being viewed.
fn text(race: &Race) -> String {
    let (rally, stage) = race
        .replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .map(|e| (e.rally.clone(), e.stage.clone()))
        .unwrap_or_default();
    let (made_with, uses, needed_only) =
        crate::race::open_viewed_replay::weigh_of(race, race.replay_work().header_stage);
    let report = crate::mods::report(
        &made_with,
        rc2k_core::mods::record::Weigh::Race {
            uses: &uses,
            needed_only,
        },
    );
    let rally = rally.map(|id| {
        let installed = crate::mods::rally_installed(&id);
        (id, installed)
    });
    let mut lines =
        rc2k_core::mods::record::describe(&report, rally.as_ref().map(|(id, here)| (id, *here)));
    if let Some(stage) = stage {
        lines.push(format!(
            "Made on the stage {stage} of a mod ({}).",
            if crate::mods::stage_installed(&stage) {
                "installed here"
            } else {
                "not installed here"
            }
        ));
    }
    lines.join("\n")
}

/// Shows the window and waits for it to be dismissed.
pub(crate) fn show(race: &Race) {
    crate::notices::notice(&text(race));
}
