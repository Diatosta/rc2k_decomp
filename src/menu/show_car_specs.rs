//! `menu::show_car_specs`: the car specifications screen for the kind of event
//! (`event.event_type`): the single rally's and the time trial's the second car list, the
//! championship's the championship car list, each through `menu::secret_car_list` (with cheat bit
//! 1 the cheat car list instead), then `menu::car_specs_display_loop` and, unless it was left
//! (`captions.left_by_key` set), `take_shown_car`; the A8 championship's car list and the screen
//! alone. (The original refuses any other kind, "No GameMode Defined"; the game sets no other.)
//!
//! An item action (a reading: the main menu's "car specifications").

use crate::errors::Refused;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};

pub fn show_car_specs(menus: &Menus, entry: &Entry) -> Result<(), Refused> {
    let data = entry.owners.data;
    use rc2k_core::menu::cars::specs_list;
    let specs = specs_list(menus.screens.event.read().event_type);
    let mut cars = specs.list;
    let screen = ScreenId::CarSpecsDisplay;
    if !specs.choosing {
        { run_screen(screen, &entry.with_list(Some(cars))) }?;
        return Ok(());
    }
    if let Some(cheat) = crate::menu::cheat_car_list::cheat_car_list(data, cars) {
        cars = cheat;
    }
    { run_screen(screen, &entry.with_list(Some(cars))) }?;
    if !menus.tables.captions.read().left_by_key {
        crate::menu::take_shown_car::take_shown_car(menus, Some(cars), data)?;
    }
    Ok(())
}
