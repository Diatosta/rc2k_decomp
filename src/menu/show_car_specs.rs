//! `menu::show_car_specs`: the car specifications screen for the kind of event
//! (`event.event_type`): 1 .. 3 the second car list, 4 the championship car list, each through
//! `menu::secret_car_list` (with cheat bit 1 the cheat car list instead), then
//! `menu::car_specs_display_loop` and, unless it was left (`captions.left_by_key` set),
//! `take_shown_car`; 5 the A8 championship car list and the screen alone. Another kind is
//! fatal error 0x80713214, "No GameMode Defined".
//!
//! An item action (a reading: the main menu's "car specifications").

use crate::errors::{FatalError, Refused};
use crate::menu::lists_store::CarList;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};

pub fn show_car_specs(menus: &Menus, entry: &Entry) -> Result<(), Refused> {
    let data = entry.owners.data;
    use rc2k_core::menu::cars::{SpecsList, specs_list};
    let kind: u32 = menus.screens.event.read().event_type;
    let Some((list, choice)) = specs_list(kind) else {
        return Err(FatalError {
            code: 0x8071_3214,
            message: "No GameMode Defined",
        }
        .into());
    };
    let mut cars = match list {
        SpecsList::Events => CarList::Second,
        SpecsList::Kind4 => CarList::Championship,
        SpecsList::Kind5 => CarList::A8,
    };
    let screen = ScreenId::CarSpecsDisplay;
    if !choice {
        { run_screen(screen, &entry.with_list(Some(cars))) }?;
        return Ok(());
    }
    if let Some(cheat) = crate::menu::cheat_car_list::cheat_car_list(data) {
        cars = cheat;
    }
    { run_screen(screen, &entry.with_list(Some(cars))) }?;
    if !menus.tables.captions.read().left_by_key {
        crate::menu::take_shown_car::take_shown_car(menus, Some(cars), data)?;
    }
    Ok(())
}
