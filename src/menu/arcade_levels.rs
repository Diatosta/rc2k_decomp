//! The arcade start menu's level items (five of the game's, the mods' levels six at a time): a level not yet open (the unlock cheat off and its
//! opened byte not 1) plays the closed sound; an open one is started at its first stage and the
//! arcade event runs.

use crate::errors::Refused;
use crate::owners::Owners;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// Set when the page changed and the level choice has to be set up again with it.
static PAGE_TURNED: AtomicBool = AtomicBool::new(false);

/// The page of the level choice, kept to the pages the mods in force make.
pub(super) fn page() -> usize {
    crate::mods::arcade_page()
}

/// The mods' level (from 0) that the level choice's item `item` (7 to 12) stands for on the page
/// shown, if there is one.
pub(super) fn level_of_item(item: u32) -> Option<usize> {
    let slot = item.checked_sub(rc2k_core::menu::arcade::FIRST_MOD_LEVEL + 1)?;
    rc2k_core::menu::arcade::level_of_slot(page(), slot as usize, crate::mods::arcade_level_count())
}

/// Whether the level item `item` (7 to 12) is one of the mods' that has no level on this page.
pub(super) fn mod_level_hidden(item: u32) -> bool {
    level_of_item(item).is_none()
}

/// Whether the mods in force make the arcade level `level` (the game's numbering: 6 on).
pub(super) fn mod_level_exists(level: u32) -> bool {
    rc2k_core::menu::arcade::mod_level_of(level)
        .is_some_and(|n| n < crate::mods::arcade_level_count())
}

/// The level choice goes to the page after or before (round the ends), keeping the highlight on
/// the same item, or the last that has a level on the new page. Nothing with one page.
pub(super) fn turn_page(o: Owners<'static>, up: bool) {
    use rc2k_core::menu::arcade::{
        FIRST_MOD_LEVEL, LEVELS_PER_PAGE, items_on_page, level_pages, step_page,
    };
    let count = crate::mods::arcade_level_count();
    if level_pages(count) < 2 {
        return;
    }
    let was = page();
    let now = step_page(was, count, up);
    crate::mods::set_arcade_page(now);
    PAGE_TURNED.store(true, Ordering::Relaxed);
    let screens = &o.menus.screens;
    let item = screens.loop_flags.read().item;
    let first = FIRST_MOD_LEVEL + 1;
    if (first..first + LEVELS_PER_PAGE as u32).contains(&item) {
        let last = items_on_page(now, count).max(1) as u32 - 1;
        let item = first + (item - first).min(last);
        screens.loop_flags.write().item = item;
        screens.items.set_current(
            crate::menu::screen_items_store::slot::ARCADE_SELECT_LEVEL,
            item,
        );
    }
    crate::sound::play_menu_sound::play_menu_sound(
        o.sound,
        o.audio,
        o.menus,
        &o.system.session.picture_clock,
        1,
    );
}

/// Page Up or Page Down on a menu: the arcade's level choice turns its page, any other menu has
/// none.
pub(super) fn page_key(o: Owners<'static>, up: bool) {
    if o.menus.screens.carousel.read().menu
        == rc2k_core::scene::carousel::CarouselMenu::ArcadeSelectLevel
    {
        turn_page(o, up);
    }
}

/// Whether the page was turned since the level choice was set up: it is set up again, once.
pub(super) fn take_page_turned() -> bool {
    PAGE_TURNED.swap(false, Ordering::Relaxed)
}

/// The mods' level that item `n` (1 .. 6) of the level choice's page stands for: open from the
/// start, with no secret car. Refused when there is no such level (the item is left out of the menu,
/// so no move reaches it).
pub fn mod_arcade(o: Owners<'static>, n: u32) -> Result<(), Refused> {
    use rc2k_core::menu::arcade::FIRST_MOD_LEVEL;
    let Some(level) = level_of_item(n + FIRST_MOD_LEVEL) else {
        return Err(crate::errors::BadInput("an arcade level of a mod that is not there").into());
    };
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
