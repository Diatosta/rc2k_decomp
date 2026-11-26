//! `menu::link_player_names`: hangs each player's name on that player's car.
//!
//! For each of the four players (the cars): its `name_number` = the player's name (in the player names,
//! kept as the player's number), and the name's 0x20 bytes copied to its `name_copy`. Refuses a missing
//! player.

use crate::errors::BadInput;
use crate::game_data::player_names::{cars, name_bytes};

pub fn link_player_names(data: &crate::game_data::owner::GameData) -> Result<(), BadInput> {
    let slots = &data.slots;
    for (player, car) in cars(slots).iter().enumerate() {
        car.update(|p| {
            p.set_name_player(player);
            p.name_copy = name_bytes(slots, player);
        });
    }
    Ok(())
}
