//! `race::save_last_replay`: the last race's replay saved as a replay slot: opened
//! (`race::open_viewed_replay`, 222), saved and closed (`race::close_viewed_replay`), and
//! the mods that were in force put back (`mods::leave_race`).
//!
//! Takes the slot; `save_last_replay_auto` takes the auto replay's file and name instead.

use crate::errors::Refused;
use crate::race::owner::Race;
use crate::race::viewer::LAST_RACE;
use crate::system::owner::System;

/// `slot` the slot to save the last race's replay into. Whether it was saved.
pub fn save_last_replay(race: &Race, system: &System, slot: u32) -> Result<bool, Refused> {
    with_last_race(race, system, || {
        crate::race::save_viewed_replay::save_viewed_replay(race, system, slot)
    })
}

/// The last race's replay saved as auto replay `file`, carrying `name`. Whether it was saved.
pub fn save_last_replay_auto(
    race: &Race,
    system: &System,
    file: usize,
    name: &[u8],
) -> Result<bool, Refused> {
    with_last_race(race, system, || {
        crate::race::save_viewed_replay::save_viewed_replay_auto(race, system, file, name)
    })
}

/// The last race's replay opened, `save` done on it, and closed again; `save` is not done when
/// there is no replay to open. Opening it puts the replay's own mods in force: those in force before
/// are back when this ends, however it ends, for the event may go on after the save.
fn with_last_race(
    race: &Race,
    system: &System,
    save: impl FnOnce() -> Result<bool, Refused>,
) -> Result<bool, Refused> {
    let saved = open_and_save(race, system, save);
    let closed = crate::race::close_viewed_replay::close_viewed_replay(race);
    crate::mods::leave_race()?;
    closed.and(saved)
}

fn open_and_save(
    race: &Race,
    system: &System,
    save: impl FnOnce() -> Result<bool, Refused>,
) -> Result<bool, Refused> {
    if crate::race::open_viewed_replay::open_viewed_replay(race, system, LAST_RACE)?.failed() {
        return Ok(false);
    }
    save()
}
