//! The car's parts repaired whole: for each of five parts a run of the current player's car's
//! dwords (as `service::apply_repairs` zeroes them) and its damage dword zeroed, and
//! `service::repair_car`, which does all of them and more.

use crate::errors::BadInput;
use crate::game_data::players_store::PlayerSlots;
use crate::menu::owner::Menus;
use crate::service::state::current_player;
use rc2k_core::menu::player::Player;

pub fn player<'a>(
    menus: &Menus,
    data: &'a crate::game_data::owner::GameData,
) -> Result<crate::game_data::players_store::PlayerCell<'a>, BadInput> {
    current_player(menus, data).ok_or(BadInput(
        "no current player object: the original writes through null",
    ))
}

/// The current player's record changed by `f` (read, changed, written back whole).
pub fn with_player(
    menus: &Menus,
    f: impl FnOnce(&mut Player),
    data: &crate::game_data::owner::GameData,
) -> Result<(), BadInput> {
    player(menus, data)?.update(f);
    Ok(())
}

/// The current car as new: the damage dwords, the body, the tyres' wear, the gearbox, the
/// brakes, the lights, the suspension, the tyres' wear again, the flags -1 and eight more
/// dwords.
pub fn repair_car_in(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), BadInput> {
    repair_car_of(&data.slots, menus.screens.event.read().current_player)
}

/// `repair_car_in` for a caller that holds the players' slots and the current player's number.
pub fn repair_car_of(slots: &PlayerSlots, current_player: u32) -> Result<(), BadInput> {
    slots
        .records
        .get(current_player as usize)
        .ok_or(BadInput(
            "no current player object: the original writes through null",
        ))?
        .update(Player::repair_car);
    Ok(())
}
