//! What the arcade race of a mod's rally (or of one drive of a rally of drives) reads besides the
//! game's level tables and clock: the rally's or drive's own number of computer drivers, their pace
//! shares and the share of the game's clock it gives, when its file sets them
//! (`rc2k_core::mods::rally::ArcadeLevel`). The menus set it before each race of the arcade (none
//! for the game's own levels), and clear it when the race is over, so that no other race reads it.
//! A replay of an arcade race keeps what its race was set up with (`ArcadeRecord`), and the viewer
//! sets it again for the replay's race, then clears it when the replay closes.

use crate::race::vars_store::RaceVars;
use rc2k_core::menu::flow::RaceKind;
use rc2k_core::mods::rally::ArcadeLevel;
use rc2k_core::race::replay_v2::ArcadeRecord;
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

/// What the race of `vars` is set up with besides its replay's header, for the replay: the game's
/// level and stage whose tables it reads, the table shift and the mod's level's settings. None for
/// a race that is not the arcade's.
pub fn record(vars: &RaceVars) -> Option<ArcadeRecord> {
    (vars.run_kind == RaceKind::Arcade.word()).then(|| ArcadeRecord {
        level: vars.race_level,
        stage: vars.race_stage,
        shift: crate::race::arcade_shift::get(),
        own: get(),
    })
}

/// A replay's race set up as its race was (`record`): its level and stage into `vars`, its table
/// shift and its level's settings in force until the replay closes (`clear_for_replay`). A replay
/// that does not keep them (another race's, or a file written before they were kept) is played with
/// the game's tables and clock, at the level and stage the race variables hold.
pub fn set_for_replay(vars: &mut RaceVars, record: Option<ArcadeRecord>) {
    let Some(record) = record else {
        clear_for_replay();
        return;
    };
    vars.race_level = record.level;
    vars.race_stage = record.stage;
    crate::race::arcade_shift::set(record.shift);
    set(record.own);
}

/// The replay is closed: no race after it reads its level's settings.
pub fn clear_for_replay() {
    crate::race::arcade_shift::clear();
    clear();
}
