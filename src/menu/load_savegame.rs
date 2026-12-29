//! The action of a slot on the "load game" menu: reads the saved game, puts its state back into
//! the game and goes on with the event from there.
//!
//! In order: `menu::ready_players`; `read_savegame_slot` on the highlighted slot (page x 10 +
//! item - 1; if that fails: menu sound 8, `menu::go_back`, and that is all); the seven dwords,
//! the four cars and the 180 records go back where `gather_savegame` took them from (between
//! the dwords and the cars `menu::keep_player_settings` runs if `use_savegame_keys` is 0, and
//! `menu::drop_missing_controllers`); `menu::next_record_kind` says where the event stands (4
//! or 5: the next section; 0 or 1: the next stage; 3: nothing more happens here; any other
//! value is a damaged file: the player is told and the menu is back); unless it was 3, the event itself runs
//! (`menu::run_a8_championship` if the event mode is 0x13, else `menu::run_championship`) and
//! `menu::go_back` follows. The players' own records and names are set aside first and put back
//! at the end (`menu::own_settings`).
//!
//! A file that is not a saved game (a corrupt one, a short one) is not a reason to end the
//! game: the player is told (`error_dialog`) and is back at the menu.
//!
//! On a page of the mods' saved states (after the Auto page) the row's entry is picked instead: its
//! program goes on with it (`programs::saved_games`).
//!
//! Refuses, before anything is done: a slot past the list (the 100 and the Auto page's ten), a
//! missing player or a car without its name pointer; later, what its callees refuse.

use crate::errors::{BadInput, Refused};
use crate::menu::go_back;
use crate::menu::loop_store::LoopFlags;
use crate::menu::pages_store::MenuPages;
use crate::owners::Owners;
use crate::saves::gather_savegame::{CAR_LEN, RECORDS_LEN, cars, head};
use crate::saves::read_savegame_slot::read_savegame_slot_in;
use crate::saves::write_savegame_slot::LISTED;
use rc2k_core::menu::modes::EventMode;
use rc2k_core::saves::savegame::{CORRUPT, Resume, resume};

/// Where the saved game starts in the file: what `gather_savegame` wrote.
const PAYLOAD_OFFSET: usize = 0x30;

/// The menu sound of a slot that cannot be read.
const UNREADABLE_SOUND: u32 = 8;

/// The slot the highlighted menu item stands for.
fn highlighted_slot(pages: &MenuPages, loop_flags: &LoopFlags) -> u32 {
    rc2k_core::saves::savegame::slot(pages.read().save_page, loop_flags.read().item)
}

/// The players' own records and names come back when the loaded championship is over or left
/// (`menu::own_settings`).
pub fn load_savegame(o: Owners<'static>) -> Result<(), Refused> {
    let menus = o.menus;
    let page = menus.tables.pages.read().save_page;
    if let Some(k) = rc2k_core::saves::mods_pages::mods_page(page) {
        return pick_mods_entry(o, page, k);
    }
    load_slot(
        o,
        highlighted_slot(&menus.tables.pages, &menus.screens.loop_flags),
    )
}

/// A row of a page of the mods' saved states picked: its entry's program goes on with it. When a
/// race ran the load screen is left, as after a saved game of the game's; when none did (the
/// program or the game said why) the player stays on it. A row with no entry is an empty slot's:
/// its sound, and the screen is left.
fn pick_mods_entry(o: Owners<'static>, page: u32, k: u32) -> Result<(), Refused> {
    use crate::programs::saved_games::{Resumed, count, pick_entry};
    let item = o.menus.screens.loop_flags.read().item;
    let resumed = match rc2k_core::saves::mods_pages::entry_of(page, item, count()) {
        Some(at) => pick_entry(o, at, k)?,
        None => Resumed::NoEntry,
    };
    match resumed {
        Resumed::Stayed => {}
        Resumed::Ran => go_back::go_back(o.menus),
        Resumed::NoEntry => {
            crate::sound::play_menu_sound::play_menu_sound(
                o.sound,
                o.audio,
                o.menus,
                &o.system.session.picture_clock,
                UNREADABLE_SOUND,
            );
            go_back::go_back(o.menus);
        }
    }
    Ok(())
}

/// The saved game in listed slot `slot` loaded and played on, as the load screen's item does it
/// for the slot (a program's `LoadSlot` runs this).
pub fn load_slot(o: Owners<'static>, slot: u32) -> Result<(), Refused> {
    let data = o.data;
    // The players' own cars are named among their own mods' cars, not the saved game's: they are
    // given again once those are back.
    let cars = crate::mods::player_cars(o);
    let played = crate::mods::around_event(o, || {
        crate::menu::own_settings::around_championship(|| load_and_run(o, slot), data)
    });
    // Whether the game was played or not, the player's own mods are in force again.
    let back = crate::mods::leave_menus(o);
    played.and(back)?;
    crate::mods::give_cars_back(o, &cars)
}

fn load_and_run(o: Owners<'static>, slot: u32) -> Result<(), Refused> {
    let data = o.data;
    let (menus, saves) = (o.menus, o.saves);
    if slot >= LISTED {
        return Err(BadInput("slot past the name list").into());
    }
    cars(&data.slots)?;

    crate::menu::ready_players::ready_players(menus, data)?;
    menus.screens.event.write().event_goes_on = true;
    menus.play.champ_view.write().reset_times = false;
    menus.screens.event.write().event_out = 0u32;
    if !read_savegame_slot_in(saves, slot)?.is_taken() {
        crate::sound::play_menu_sound::play_menu_sound(
            o.sound,
            o.audio,
            o.menus,
            &o.system.session.picture_clock,
            UNREADABLE_SOUND,
        );
        go_back::go_back(menus);
        return Ok(());
    }

    // A game played with mods plays with exactly those, whatever is switched on: they are put in
    // force for it (`load_savegame` puts the player's back).
    let made_with = crate::saves::read_savegame_slot::last_read_mods();
    // A saved game's later races are not known: every mod it keeps counts.
    let every = rc2k_core::mods::record::Weigh::Every;
    if let Some(why) = crate::mods::refusal(&made_with, every, rc2k_core::mods::record::SAVED_GAME)
    {
        refused(menus, slot, &why.to_string());
        return Ok(());
    }

    crate::mods::enter_menus(o, &made_with)?;
    match put_back(o)? {
        PutBack::Runs => {}
        PutBack::Over => {
            go_back::go_back(menus);
            return Ok(());
        }
        PutBack::Damaged(why) => return damaged(menus, slot, why),
    }
    // The players' categories have their drivers again, if the file agrees with the cars.
    if let Err(why) = crate::menu::categories::resume(menus, data)? {
        refused(menus, slot, why);
        return Ok(());
    }
    if menus.play.champ_view.read().event_mode == EventMode::A8 {
        crate::menu::run_a8_championship::run_a8_championship_in(o)?;
    } else {
        crate::menu::run_championship::run_championship_in(o)?;
    }
    go_back::go_back(menus);
    Ok(())
}

/// What putting a saved game back came to.
pub(crate) enum PutBack {
    /// The event goes on from where the game was saved.
    Runs,
    /// The game was saved at the event's end: nothing more happens.
    Over,
    /// The file does not hold what a saved game does, for this reason.
    Damaged(&'static str),
}

/// The saved game in the save-games buffer put back into the game, and the event made ready to go
/// on from where it was saved: the next section's start, or the stage after the one saved at.
pub(crate) fn put_back(o: Owners<'static>) -> Result<PutBack, Refused> {
    let menus = o.menus;
    match restore(o) {
        Ok(Resume::NextSection) => {
            menus.screens.event.write().section =
                menus.screens.event.read().section.wrapping_add(1);
            menus.screens.event.write().stage_in_section = 0u32;
        }
        Ok(Resume::NextStage) => {
            menus.screens.event.write().stage_in_section =
                menus.screens.event.read().stage_in_section.wrapping_add(1);
        }
        Ok(Resume::Over) => return Ok(PutBack::Over),
        // A file that is not a saved game's: the player is told and is back at the menu; the
        // game ends only for what is not the file's doing.
        Ok(Resume::Corrupt) => return Ok(PutBack::Damaged("the saved game is corrupt")),
        Err(Refused::BadInput(why)) => return Ok(PutBack::Damaged(why.0)),
        Err(Refused::Fatal(error)) if error.code == CORRUPT => {
            return Ok(PutBack::Damaged(error.message));
        }
        Err(other) => return Err(other),
    }
    menus.screens.event.write().continuing_save = true;
    crate::menu::link_player_names::link_player_names(o.data)?;
    Ok(PutBack::Runs)
}

/// The section a saved game in the save-games buffer was saved in (its head's fourth word).
pub(crate) fn saved_section(o: Owners<'static>) -> Result<u32, Refused> {
    saved_head_word(o, crate::saves::gather_savegame::Head::Section)
}

/// The number of players of the saved game in the slot's file, as its head has it.
pub(crate) fn saved_player_count(o: Owners<'static>) -> Result<u32, Refused> {
    saved_head_word(o, crate::saves::gather_savegame::Head::PlayerCount)
}

/// The kind of event of the saved game in the slot's file, as its head has it.
pub(crate) fn saved_event_kind(
    o: Owners<'static>,
) -> Result<rc2k_core::menu::event::EventKind, Refused> {
    saved_head_word(o, crate::saves::gather_savegame::Head::EventKind)
        .map(rc2k_core::menu::event::EventKind::from_word)
}

fn saved_head_word(
    o: Owners<'static>,
    which: crate::saves::gather_savegame::Head,
) -> Result<u32, Refused> {
    let at = PAYLOAD_OFFSET + 4 * which.index();
    let word = o
        .saves
        .save_games
        .file
        .read_at(at, 4, "the savegame's head")?;
    Ok(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

/// The saved game in the slot's file put back into the game, and where the event stands. A
/// file that does not hold what a saved game does is refused here, before the event runs.
fn restore(o: Owners<'static>) -> Result<Resume, Refused> {
    let data = o.data;
    let (menus, saves) = (o.menus, o.saves);
    let cars = cars(&data.slots)?;
    let made_with = crate::saves::read_savegame_slot::last_read_mods();
    let file = &saves.save_games.file;
    let mut cursor = PAYLOAD_OFFSET;
    for at in head(menus) {
        let word = file.read_at(cursor, 4, "the savegame's head")?;
        at.set(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))?;
        cursor += 4;
    }
    if saves.savegame_preview.use_savegame_keys.get() == 0 {
        crate::menu::keep_player_settings::keep_player_settings(file, cursor, data)?;
    }
    crate::menu::drop_missing_controllers::drop_missing_controllers(o.input, data)?;

    for car in cars {
        let name = car.get().name_number;
        let saved: [u8; CAR_LEN] = file
            .read_at(cursor, CAR_LEN, "a saved car")?
            .try_into()
            .map_err(|_| BadInput("a saved car of another length"))?;
        car.set(rc2k_core::menu::player::Player::from_file_bytes(saved));
        // A game made with mods names the cars they add by their place among the cars in force,
        // which the mods put in force are exactly those it was made with: a car that is not there
        // is a damaged file's, as a replay's car that is not in force is.
        if !made_with.is_empty()
            && car.get().car_number as usize >= crate::race::active_cars::count()
        {
            return Err(BadInput("a saved game's car is not among the cars in force").into());
        }
        // The file's own pointer is not to be trusted: the game's stays (a save's holds the
        // same place, unless the file was damaged).
        car.update(|p| p.name_number = name);
        crate::game_data::player_names::set_name_bytes(
            &data.slots,
            crate::game_data::player_names::name_of(&car.get())?,
            &car.get().name_copy,
        );
        cursor += CAR_LEN;
    }
    let records = file.read_at(cursor, RECORDS_LEN, "the saved drivers")?;
    data.cars.drivers.load_bytes(&records)?;
    menus.screens.flow.write().start_section = cars[0].get().saved_start_section;
    menus.screens.flow.write().start_section_a8 = cars[0].get().saved_start_section_a8;

    Ok(resume(crate::menu::next_record_kind::next_record_kind(
        menus, o.system,
    )?))
}

/// A saved game that does not fit what is installed: logged, the player told why, back at the menu.
fn refused(menus: &crate::menu::owner::Menus, slot: u32, why: &str) {
    crate::program_log::log(&format!("saves::load_savegame: slot {slot} refused: {why}"));
    crate::notices::notice(&format!("This saved game cannot be loaded here: {why}."));
    go_back::go_back(menus);
}

/// A saved game that cannot be loaded: logged, the player told, back at the menu.
fn damaged(menus: &crate::menu::owner::Menus, slot: u32, why: &str) -> Result<(), Refused> {
    crate::program_log::log(&format!(
        "saves::load_savegame: slot {slot} is damaged: {why}"
    ));
    crate::notices::notice(&crate::notices::text_with(
        rc2k_core::strings::own::id::DAMAGED_SAVEGAME,
        &rc2k_core::saves::auto_slots::label(rc2k_core::saves::auto_slots::Kind::Savegame, slot),
    ));
    go_back::go_back(menus);
    Ok(())
}
