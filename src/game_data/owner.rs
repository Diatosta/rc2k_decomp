//! The game data's owner: the cars, the players, the cheats and the service area's state in one
//! struct. `Owners` hands it down, beside the menus that edit it and the simulation that reads it.

use crate::game_data::car_lists_store::CarLists;
use crate::game_data::car_numbers_store::CarNumbers;
use crate::game_data::cars_store::CarTable;
use crate::game_data::cheats_store::Cheats;
use crate::game_data::drivers_store::DriverTable;
use crate::game_data::players_store::PlayerSlots;
use crate::service::owner::Service;

/// The cars, their numbers and the drivers.
pub struct Cars {
    pub table: CarTable,
    pub numbers: CarNumbers,
    pub drivers: DriverTable,
    pub lists: CarLists,
}

impl Cars {
    pub const fn new() -> Self {
        Cars {
            table: CarTable::new(),
            numbers: CarNumbers::new(),
            drivers: DriverTable::new(),
            lists: CarLists::new(),
        }
    }
}

/// The game's data.
pub struct GameData {
    pub cars: Cars,
    /// The four players: their records and names.
    pub slots: PlayerSlots,
    pub cheats: Cheats,
    /// The service area's set-ups, repair flags and times.
    pub service: Service,
}

impl GameData {
    pub const fn new() -> Self {
        GameData {
            cars: Cars::new(),
            slots: PlayerSlots::new(),
            cheats: Cheats::new(),
            service: Service::new(),
        }
    }
}
