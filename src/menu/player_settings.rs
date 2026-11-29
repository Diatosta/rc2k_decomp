use crate::errors::{BadInput, Refused};
use crate::game_data::player::Player;
use crate::menu::owner::Menus;

/// The current player's record, or a refusal.
pub fn current<'a>(
    menus: &Menus,
    data: &'a crate::game_data::owner::GameData,
) -> Result<crate::menu::standings::PlayerCell<'a>, Refused> {
    let index: u32 = menus.screens.event.read().current_player;
    crate::game_data::player::player(&data.slots, index)
        .ok_or_else(|| BadInput("no current player").into())
}

/// One step of a setting: `field` picks it, `step` makes the next value.
pub fn change(
    menus: &Menus,
    field: fn(&mut Player) -> &mut u32,
    step: fn(u32) -> u32,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    current(menus, data)?.update(|player| {
        let value = field(player);
        *value = step(*value);
    });
    Ok(())
}
