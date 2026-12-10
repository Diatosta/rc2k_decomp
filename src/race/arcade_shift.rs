//! How far the arcade race reads its tables of the best place past the stage's number: 0 for the
//! game's own levels, more for a mod's level of fewer than six stages
//! (`rc2k_core::menu::arcade_event::table_shift`). The menus set it before each race of the arcade.

use std::sync::atomic::{AtomicU32, Ordering};

static SHIFT: AtomicU32 = AtomicU32::new(0);

/// The shift the next arcade race reads its tables with.
pub fn set(shift: u32) {
    SHIFT.store(shift, Ordering::Relaxed);
}

/// The shift the arcade race reads its tables with.
pub fn get() -> u32 {
    SHIFT.load(Ordering::Relaxed)
}
