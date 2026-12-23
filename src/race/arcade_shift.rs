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

    /// (One test with the one above: both use the same state.) A replay of a mod level's arcade
    /// race is set up again as the race was, though the menus cleared the level after the race
    /// and the race variables hold another race's level and stage; it leaves nothing behind when
    /// it closes, and a replay that keeps none is played with the game's tables.
    #[test]
    fn a_replay_sets_its_arcade_race_up_as_it_was() {
        use crate::race::arcade_level;
        use crate::race::vars_store::RaceVars;
        use rc2k_core::mods::rally::ArcadeLevel;
        a_mod_level_leaves_no_shift_or_level_behind();
        let own = ArcadeLevel {
            rivals: Some(85),
            pace: Some((990, 700)),
            clock: Some(840),
        };
        let mut race = RaceVars::new();
        race.run_kind = 2;
        race.race_level = 0;
        race.race_stage = 5;
        super::set(2);
        arcade_level::set(own);
        let kept = arcade_level::record(&race).expect("an arcade race's set-up");
        super::clear();
        arcade_level::clear();
        let mut viewed = RaceVars::new();
        viewed.race_level = 3;
        viewed.race_stage = 1;
        arcade_level::set_for_replay(&mut viewed, Some(kept));
        assert_eq!((viewed.race_level, viewed.race_stage), (0, 5));
        assert_eq!((super::get(), arcade_level::get()), (2, own));
        arcade_level::clear_for_replay();
        assert_eq!(
            (super::get(), arcade_level::get()),
            (0, ArcadeLevel::default())
        );
        super::set(2);
        arcade_level::set(own);
        arcade_level::set_for_replay(&mut viewed, None);
        assert_eq!(
            (super::get(), arcade_level::get()),
            (0, ArcadeLevel::default())
        );
        race.run_kind = 0;
        assert_eq!(arcade_level::record(&race), None);
    }
}
