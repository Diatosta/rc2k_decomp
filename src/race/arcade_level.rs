//! What the arcade race of a mod's rally (or of one drive of a rally of drives) reads besides the
//! game's level tables and clock: the rally's or drive's own number of computer drivers, their pace
//! shares and the share of the game's clock it gives, when its file sets them
//! (`rc2k_core::mods::rally::ArcadeLevel`). The menus set it before each race of the arcade (none
//! for the game's own levels), and clear it when the race is over, so that no other race reads it.

use rc2k_core::mods::rally::ArcadeLevel;
use std::sync::Mutex;

static SET: Mutex<ArcadeLevel> = Mutex::new(ArcadeLevel {
    rivals: None,
    pace: None,
    clock: None,
});

fn lock() -> std::sync::MutexGuard<'static, ArcadeLevel> {
    SET.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the next arcade race reads.
pub fn set(level: ArcadeLevel) {
    *lock() = level;
}

/// What the arcade race reads.
pub fn get() -> ArcadeLevel {
    *lock()
}

/// Back to the game's own tables and clock: the race the menus set it for is over.
pub fn clear() {
    set(ArcadeLevel::default());
}
