//! Which pieces of the game's own HUD a mod's HUD piece replaces in the frame being drawn
//! (`programs::hud::begin_frame`): the game's piece is then not drawn in that view, and the mod's
//! is, after the game's HUD.

pub(crate) use rc2k_core::programs::hud::replace::Replaceable;

/// Whether a mod replaces the game's piece `piece` in view `view` (0 to 3) of this frame.
pub(crate) fn is(piece: Replaceable, view: usize) -> bool {
    crate::programs::hud::replaced_now().has(piece, view)
}

/// Whether a mod replaces the progress bar along the top: its strip, parts, markers and (on a
/// course a program built) the thin bar of the whole course under it are not drawn. The bar is
/// one for the screen: replaced in any view, it is not drawn.
pub(crate) fn progress_bar() -> bool {
    (0..rc2k_core::programs::hud::replace::VIEWS).any(|view| is(Replaceable::ProgressBar, view))
}

/// Whether the game draws its piece `piece` in view `view`: the player has it switched on (`bit`
/// of the view's HUD `flags`, `rc2k_core::hud::pieces`) and no mod's piece stands in its place.
pub(crate) fn shows(flags: u32, bit: u32, piece: Replaceable, view: usize) -> bool {
    rc2k_core::hud::pieces::has(flags, bit) && !is(piece, view)
}

/// Whether a mod replaces the clocks on the progress bar's end caps (the rivals behind and ahead).
/// They are the screen's, as the bar is: replaced in any view, they are not drawn.
pub(crate) fn splits() -> bool {
    (0..rc2k_core::programs::hud::replace::VIEWS).any(|view| is(Replaceable::Splits, view))
}
