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

/// Back to the game's own tables: the race the menus set it for is over.
pub fn clear() {
    set(0);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_mod_level_leaves_no_shift_or_level_behind() {
        super::set(3);
        crate::race::arcade_level::set(rc2k_core::mods::rally::ArcadeLevel {
            rivals: Some(5),
            pace: Some((400, 900)),
            clock: Some(500),
        });
        super::clear();
        crate::race::arcade_level::clear();
        assert_eq!(super::get(), 0);
        assert_eq!(
            crate::race::arcade_level::get(),
            rc2k_core::mods::rally::ArcadeLevel::default()
        );
    }
}
