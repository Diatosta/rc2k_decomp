//! The files of the mods in force, which stand for the game's files of the same name
//! (`resolve_path`). Set once at start, when the mods are loaded (`mods::start`): the mods
//! of a run do not change, so no file is read from one place and then another.

use rc2k_core::mods::overlay::Overlay;
use std::sync::OnceLock;

static OVERLAY: OnceLock<Overlay> = OnceLock::new();

/// Puts `overlay` in force; the first call counts (the program starts once).
pub fn set(overlay: Overlay) {
    let _ = OVERLAY.set(overlay);
}

/// The overlay, or none when no mod is in force (the usual case, which a path pays nothing for).
pub fn get() -> Option<&'static Overlay> {
    OVERLAY.get().filter(|overlay| !overlay.is_empty())
}
