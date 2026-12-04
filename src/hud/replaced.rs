//! Which pieces of the game's own HUD a mod's HUD piece replaces (`programs::hud::replaces`): the
//! game's piece is then not drawn, and the mod's is, after the game's HUD.

use rc2k_core::programs::hud::replace::Replaceable;

/// Whether a mod replaces the progress bar along the top: its strip, parts, markers and (on a
/// course a program built) the thin bar of the whole course under it are not drawn.
pub(super) fn progress_bar() -> bool {
    crate::programs::hud::replaces(Replaceable::ProgressBar)
}
