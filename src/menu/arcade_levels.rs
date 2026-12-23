//! The arcade start menu's level items (five of the game's, then one that stands for each of the
//! mods' levels in turn, `rc2k_core::menu::mode_ring`): a level not yet open (the unlock cheat off
//! and its opened byte not 1) plays the closed sound; an open one is started at its first stage
//! and the arcade event runs.

use crate::errors::Refused;
use crate::owners::Owners;
use rc2k_core::menu::mode_ring::Ring;
use rc2k_core::menu::tables_data::ItemFn;

/// Arcade level `level` (1 .. 5).
pub fn arcade_level(o: Owners<'static>, level: u32) -> Result<(), Refused> {
    let data = o.data;
    let (_menus, play) = (o.menus, &o.menus.play);
    use rc2k_core::menu::arcade::{CLOSED_SOUND, level_open};
    let open = level_open(data.cheats.read().cheats, || {
        play.arcade.opened(level as usize - 1)
    });
    if !open {
        crate::sound::play_menu_sound::play_menu_sound(
            o.sound,
            o.audio,
            o.menus,
            &o.system.session.picture_clock,
            CLOSED_SOUND,
        );
        return Ok(());
    }
    play.arcade.start_level(level);
    crate::menu::take_player1_units::take_player1_units(o.strings, data)?;
    crate::menu::arcade_event::arcade_event(o)
}

/// The level choice's carousel for the mods in force: the game's levels, then every mod level,
/// then the way back.
pub(super) fn ring() -> Ring {
    rc2k_core::menu::arcade::level_ring(crate::mods::arcade_level_count())
}

/// Whether the mods' item is left out of the level choice: the mods make no level.
pub(super) fn mods_item_hidden() -> bool {
    crate::mods::arcade_level_count() == 0
}

/// Whether the mods in force make the arcade level `level` (the game's numbering: 6 on).
pub(super) fn mod_level_exists(level: u32) -> bool {
    rc2k_core::menu::arcade::mod_level_of(level)
        .is_some_and(|n| n < crate::mods::arcade_level_count())
}

/// The carousel's entry of the level choice's item `item` (`mode_ring::Ring::carousel_entry`).
pub(super) fn carousel_entry(item: u32) -> u32 {
    ring().carousel_entry(item, crate::mods::arcade_front())
}

/// The item a remembered item stands for now (`mode_ring::Ring::kept_item`): a mod level the mods
/// no longer make is the first item.
pub(super) fn kept_item(item: u32) -> u32 {
    ring().kept_item(item, crate::mods::arcade_front())
}

/// A sideways move (`right`) from an item of action `action`: the mods' level the mods' item stands
/// for after it, when the move stays on the item (from one level to the next); none when the move
/// leaves the item, or the item is not the mods'.
pub(super) fn step_on_item(action: ItemFn, right: bool) -> Option<usize> {
    (action == ItemFn::ModArcade)
        .then(|| ring().step(crate::mods::arcade_front(), right))
        .flatten()
}

/// A sideways move (`right`) landed on an item of action `action`: on the mods' item it stands for
/// the first mods' level (from the left) or the last (from the right).
pub(super) fn arrived(action: ItemFn, right: bool) {
    if action == ItemFn::ModArcade {
        crate::mods::set_arcade_front(ring().arrival(right));
    }
}

/// The mods' level that the level choice's mods' item stands for: open from the start, with no
/// secret car. Refused when there is no such level (the item is left out of the menu then, so no
/// move reaches it).
pub fn mod_arcade(o: Owners<'static>) -> Result<(), Refused> {
    use rc2k_core::menu::arcade::FIRST_MOD_LEVEL;
    let level = crate::mods::arcade_front();
    if level >= crate::mods::arcade_level_count() {
        return Err(crate::errors::BadInput("an arcade level of a mod that is not there").into());
    }
    o.menus
        .play
        .arcade
        .start_level(FIRST_MOD_LEVEL + level as u32);
    crate::menu::take_player1_units::take_player1_units(o.strings, o.data)?;
    crate::menu::arcade_event::arcade_event(o)
}

/// The level whose rival and start-share tables the race of arcade level `level` is read by: the
/// game's own, or for a mod's level the game's level of its first stage's rally.
pub(super) fn race_level(o: Owners<'static>, level: u32) -> u32 {
    use rc2k_core::menu::arcade::ModLevel;
    let Some(n) = rc2k_core::menu::arcade::mod_level_of(level) else {
        return level;
    };
    // The level was started from a level of the mods in force, which cannot change during the event.
    let stages = &*o.system.records().stage_tables();
    let Some(mod_level) = stages.mod_levels().get(n).copied() else {
        return level;
    };
    let (table, first) = match mod_level {
        ModLevel::Rally(k) => (stages.mod_rally(k), stages.mod_rally(k).first_in_arcade()),
        ModLevel::Drive { rally, drive, .. } => (stages.mod_rally(rally), drive),
    };
    rc2k_core::menu::arcade::rival_level(table.original_slots[first])
}

/// Before a mod level's race: each stage is driven the other way from its rally's file (the arcade
/// is the second stage set), the way round again with the cheat that turns the arcade's stages round.
pub(super) fn set_mod_direction(o: Owners<'static>) -> Result<(), Refused> {
    set_table_shift(o);
    let (level, stage) = o.menus.play.arcade.position();
    if rc2k_core::menu::arcade::mod_level_of(level).is_none() {
        return Ok(());
    }
    let stages = &*o.system.records().stage_tables();
    let record = crate::records::stages_store::row(stages, stages.level_table(level)?, stage)?;
    o.race.shared.state.data_mut().settings.direction =
        stages.direction_of(record, arcade_group(o));
    Ok(())
}

/// The stage group an arcade level's stages are driven as: the second (backwards), the other way
/// round with the cheat that turns the arcade's stages round.
pub(crate) fn arcade_group(o: Owners<'static>) -> u32 {
    let cheat = o.data.cheats.read().cheats & rc2k_core::menu::arcade_event::CHEAT != 0;
    1 ^ u32::from(cheat)
}

/// Before a mod level's race: the stage of the mod the race is driven on, when the level's stage
/// is one a mod adds (`mods::stage_redirect`), and the course its rally's program builds, when it
/// names one (the race then asks the program for it, as a single rally's does).
pub(super) fn choose_course(o: Owners<'static>) -> Result<(), Refused> {
    let (level, stage) = o.menus.play.arcade.position();
    if rc2k_core::menu::arcade::mod_level_of(level).is_none() {
        return Ok(());
    }
    let stages = &*o.system.records().stage_tables();
    let record = crate::records::stages_store::row(stages, stages.level_table(level)?, stage)?;
    stages.select_race_stage(record);
    crate::race::program_course::choose(stages.mod_course_of(record, arcade_group(o))?);
    Ok(())
}

/// The stage the race's arcade tables are read by (the best place the player can reach in it):
/// the game's stage itself, or for a level of one drive (a course a program builds) the last of
/// six, so that one drive can climb the whole field to the first place, as the six stages of a
/// level do together.
pub(super) fn race_stage(o: Owners<'static>, stage: u32) -> u32 {
    let (level, _) = o.menus.play.arcade.position();
    let stages = &*o.system.records().stage_tables();
    if stages.stages_in_level(level) == 1 && stages.is_course_level(level) {
        rc2k_core::menu::arcade_event::STAGES as u32
    } else {
        stage
    }
}

/// Before a level's race: how far the race reads its arcade tables past the stage number
/// (`rc2k_core::menu::arcade_event::table_shift`): a mod's level of fewer than six stages made of
/// stages of its own is read back from the last of six, every other level as its stage.
fn set_table_shift(o: Owners<'static>) {
    let (level, _) = o.menus.play.arcade.position();
    let stages = &*o.system.records().stage_tables();
    let shift = if rc2k_core::menu::arcade::mod_level_of(level).is_none()
        || stages.is_course_level(level)
    {
        0
    } else {
        rc2k_core::menu::arcade_event::table_shift(stages.stages_in_level(level))
    };
    crate::race::arcade_shift::set(shift);
    // The rivals and clock the rally's file sets for its level, a drive's own over its rally's
    // (none for the game's own levels).
    let own = rc2k_core::menu::arcade::mod_level_of(level)
        .and_then(|n| stages.mod_levels().get(n).copied())
        .map(|mod_level| {
            use rc2k_core::menu::arcade::ModLevel;
            match mod_level {
                ModLevel::Rally(k) => stages.mod_rally(k).rally.rally.arcade,
                ModLevel::Drive { rally, drive, .. } => {
                    let rally = &stages.mod_rally(rally).rally.rally;
                    rally
                        .drives
                        .get(drive)
                        .map_or(rally.arcade, |d| d.arcade.over(rally.arcade))
                }
            }
        })
        .unwrap_or_default();
    crate::race::arcade_level::set(own);
}
