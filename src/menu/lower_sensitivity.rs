//! `menu::lower_sensitivity`: the player's controller sensitivity down by one.
//!
//! `controller_sensitivity` - 1, held at 0 (signed). An action of the four players' details pages.

use crate::errors::Refused;
use crate::game_data::player::Player;
use crate::menu::owner::Menus;
use crate::menu::player_settings::*;

fn field(player: &mut Player) -> &mut u32 {
    &mut player.controller_sensitivity
}

pub fn lower_sensitivity(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    change(
        menus,
        field,
        |value| {
            rc2k_core::menu::player::stepped(
                rc2k_core::menu::player::Setting::Sensitivity,
                value,
                false,
            )
        },
        data,
    )
}
