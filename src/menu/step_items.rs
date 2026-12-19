//! The left / right items of the menus' pages: each steps one setting a direction (`forward` is
//! the right arrow).

use crate::errors::Refused;
use crate::menu::car_buttons::{Which, make_call, press};
use crate::menu::option_steps::{StartPick, step_start_pick};
use crate::menu::owner::Menus;
use crate::menu::owner::Tables;
use crate::menu::player_settings::current;
use crate::owners::Owners;
use rc2k_core::menu::player::{Setting, stepped};
use rc2k_core::saves::auto_slots::ListUse;

/// The current player's `setting` (nationality, view, second view, race number) one step on
/// or back (see `rc2k_core::menu::player::stepped`).
pub(super) fn player_setting(
    menus: &Menus,
    setting: Setting,
    forward: bool,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    current(menus, data)?.update(|player| {
        let value = player.setting(setting);
        *value = stepped(setting, *value, forward);
    });
    Ok(())
}

/// An options page's colour pick one step on or back.
pub fn colour(tables: &Tables, colour: StartPick<'_>, forward: bool) -> Result<(), Refused> {
    step_start_pick(tables, colour, forward);
    Ok(())
}

/// A button of the car specification (the car, its page, the slideshow's car or picture).
pub(super) fn car_button(o: Owners<'static>, button: Which) -> Result<(), Refused> {
    let data = o.data;
    press(o.menus, button, &mut |call| make_call(o, call), data)
}

/// The saved games' list one page on or back (`up`), on a screen for `using`: a loading screen
/// has the mods' saved states' pages after its Auto page.
pub(super) fn step_savegame_page(tables: &Tables, up: bool, using: ListUse) {
    let page = tables.pages.read().save_page;
    tables.pages.write().save_page = rc2k_core::saves::mods_pages::step_page(
        page,
        up,
        using,
        crate::programs::saved_games::count(),
    );
}
