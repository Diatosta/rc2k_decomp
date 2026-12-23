//! The files of the mods in force, which stand for the game's files of the same name
//! (`resolve_path`). Put in force when the mods are loaded (`mods::start`) and again whenever
//! the mods in force change in the menus (`mods::apply`): never during a race, so no file of a
//! race is read from one place and then another.

use rc2k_core::mods::overlay::Overlay;
use std::sync::{Arc, RwLock};

static OVERLAY: RwLock<Option<Arc<Overlay>>> = RwLock::new(None);

/// Puts `overlay` in force, in the place of the one before.
pub fn set(overlay: Overlay) {
    *OVERLAY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(overlay));
}

/// The overlay, or none when no mod is in force (the usual case, which a path pays nothing for).
pub fn get() -> Option<Arc<Overlay>> {
    OVERLAY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .filter(|overlay| !overlay.is_empty())
}
