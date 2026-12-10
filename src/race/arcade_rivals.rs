//! What the arcade race of a mod's rally reads of its rivals besides the game's level tables: the
//! rally's own number of computer drivers and their pace shares, when its file sets them
//! (`rc2k_core::mods::rally::ArcadeRivals`). The menus set it before each race of the arcade (none
//! for the game's own levels), and the race's set-up reads it.

use rc2k_core::mods::rally::ArcadeRivals;
use std::sync::Mutex;

static SET: Mutex<ArcadeRivals> = Mutex::new(ArcadeRivals {
    rivals: None,
    pace: None,
});

fn lock() -> std::sync::MutexGuard<'static, ArcadeRivals> {
    SET.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the next arcade race reads.
pub fn set(rivals: ArcadeRivals) {
    *lock() = rivals;
}

/// What the arcade race reads.
pub fn get() -> ArcadeRivals {
    *lock()
}
