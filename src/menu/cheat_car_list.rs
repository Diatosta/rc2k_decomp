//! `menu::cheat_car_list`: with cheat bit 1 set, the shown cars list becomes the cheat car list;
//! otherwise it stays.

use crate::menu::lists_store::CarList;

/// The cheat cars' list (`MenuLists.cheat_cars[0]`) when the cheat is on.
pub fn cheat_car_list(data: &crate::game_data::owner::GameData) -> Option<CarList> {
    let on = rc2k_core::menu::car_lists::cheat_cars(data.cheats.read().cheats);
    on.then_some(CarList::Cheat)
}
