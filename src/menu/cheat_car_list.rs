//! `menu::cheat_car_list`: with cheat bit 1 set, the shown cars list becomes the cheat's
//! (`CarList::every_car`); otherwise it stays.

use crate::menu::lists_store::CarList;

/// The list of every car an event with the list `own` takes, when the cheat is on.
pub fn cheat_car_list(data: &crate::game_data::owner::GameData, own: CarList) -> Option<CarList> {
    let on = rc2k_core::menu::car_lists::cheat_cars(data.cheats.read().cheats);
    on.then(|| own.every_car())
}
