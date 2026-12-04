//! The arcade start menu's level items (five of the game's, six for the mods' rallies): a level not yet open (the unlock cheat off and its
//! opened byte not 1) plays the closed sound; an open one is started at its first stage and the
//! arcade event runs.

use crate::errors::Refused;
use crate::owners::Owners;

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

/// Whether the level item `item` (7 to 12) is one of the mods' that has no rally.
pub(super) fn mod_level_hidden(item: u32) -> bool {
    item - rc2k_core::menu::arcade::FIRST_MOD_LEVEL
        > crate::mods::rally_count().min(rc2k_core::menu::arcade::MOST_MOD_LEVELS) as u32
}

/// The level of the mods' rally `n` (1 .. 6, the menu's items 7 to 12): open from the start, with
/// no secret car. Refused when there is no such rally (the item is left out of the menu, so no
/// move reaches it).
pub fn mod_arcade(o: Owners<'static>, n: u32) -> Result<(), Refused> {
    use rc2k_core::menu::arcade::FIRST_MOD_LEVEL;
    if mod_level_hidden(n + FIRST_MOD_LEVEL) {
        return Err(
            crate::errors::BadInput("an arcade level of a mod rally that is not there").into(),
        );
    }
    o.menus.play.arcade.start_level(FIRST_MOD_LEVEL + n - 1);
    crate::menu::take_player1_units::take_player1_units(o.strings, o.data)?;
    crate::menu::arcade_event::arcade_event(o)
}

/// The level whose rival and start-share tables the race of arcade level `level` is read by: the
/// game's own, or for a mod's level the game's level of its first stage's rally.
pub(super) fn race_level(o: Owners<'static>, level: u32) -> u32 {
    let Some(k) = rc2k_core::menu::arcade::mod_rally_of_level(level) else {
        return level;
    };
    // The level was started from a rally of the mods in force, which cannot change during the event.
    let stages = &*o.system.records().stage_tables();
    let table = stages.mod_rally(k);
    rc2k_core::menu::arcade::rival_level(table.original_slots[table.first_in_arcade()])
}

/// Before a mod level's race: each stage is driven the way its rally says, the other way round
/// with the cheat that turns the arcade's stages round.
pub(super) fn set_mod_direction(o: Owners<'static>) -> Result<(), Refused> {
    let (level, stage) = o.menus.play.arcade.position();
    if rc2k_core::menu::arcade::mod_rally_of_level(level).is_none() {
        return Ok(());
    }
    let stages = &*o.system.records().stage_tables();
    let record = crate::records::stages_store::row(stages, stages.level_table(level)?, stage)?;
    let cheat = o.data.cheats.read().cheats & rc2k_core::menu::arcade_event::CHEAT != 0;
    o.race.shared.state.data_mut().settings.direction =
        stages.direction_of(record, 1) ^ u32::from(cheat);
    Ok(())
}

/// The stage group an arcade level's stages are driven as: the second (backwards), the other way
/// round with the cheat that turns the arcade's stages round.
pub(crate) fn arcade_group(o: Owners<'static>) -> u32 {
    let cheat = o.data.cheats.read().cheats & rc2k_core::menu::arcade_event::CHEAT != 0;
    1 ^ u32::from(cheat)
}

/// Before a mod level's race: the course its rally's program builds, when it names one (the race
/// then asks the program for it, as a single rally's does).
pub(super) fn choose_course(o: Owners<'static>) -> Result<(), Refused> {
    let (level, stage) = o.menus.play.arcade.position();
    if rc2k_core::menu::arcade::mod_rally_of_level(level).is_none() {
        return Ok(());
    }
    let stages = &*o.system.records().stage_tables();
    let record = crate::records::stages_store::row(stages, stages.level_table(level)?, stage)?;
    crate::race::program_course::choose(stages.mod_course_of(record, arcade_group(o))?);
    Ok(())
}

/// The stage the race's arcade tables are read by (the best place the player can reach in it):
/// the game's stage itself, or for a level of one drive the last of six, so that one drive can
/// climb the whole field to the first place, as the six stages of a level do together.
pub(super) fn race_stage(o: Owners<'static>, stage: u32) -> u32 {
    let (level, _) = o.menus.play.arcade.position();
    if o.system.records().stage_tables().stages_in_level(level) == 1 {
        rc2k_core::menu::arcade_event::STAGES as u32
    } else {
        stage
    }
}
