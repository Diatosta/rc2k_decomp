//! `menu::take_shown_car`: the car shown on the car choice given to the current player.
//!
//! The current player (`event.current_player`) gets the entry `event.shown.car` of the list: its car number
//! as `car_number` and its class as `class`. Refuses a current player past the four (it
//! would read past the players) and no list of cars.

use crate::errors::{BadInput, Refused};
use crate::game_data::player::{PLAYERS, player};
use crate::menu::lists_store::{CarList, CarListParts};
use crate::menu::owner::Menus;

pub fn take_shown_car(
    menus: &Menus,
    list: Option<CarList>,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let list = list.ok_or(BadInput("no list of cars"))?;
    let current: u32 = menus.screens.event.read().current_player;
    if current >= PLAYERS {
        return Err(BadInput("a current player past the four").into());
    }
    let shown: u32 = menus.screens.event.read().shown.car;
    {
        let entry = menus
            .lists
            .car_entry(CarListParts::of(menus, data), list, shown)?;
        // The entry is a description's handle (`cars_store::car_handle`).
        let description = crate::game_data::cars_store::description(&data.cars.table, entry)?;
        let (number, class) = (description.car, description.class);
        player(&data.slots, current)
            .ok_or(crate::errors::BadInput("a current player past the four"))?
            .update(|p| p.take_car(number, class));
    }
    Ok(())
}
