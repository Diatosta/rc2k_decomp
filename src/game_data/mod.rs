//! The game's data the front end shows and edits and the simulation reads: the cars and their
//! drivers, the four players, the cheats and the service area's set-ups. Held in one owner
//! (`owner::GameData`) below the front end, so the race, the saves, the service and the network
//! take them without knowing which screens exist.

pub(crate) mod car_lists_store;
pub(crate) mod car_numbers_store;
pub(crate) mod cars_store;
pub(crate) mod cheats_store;
pub(crate) mod drivers_store;
pub(crate) mod names_store;
pub(crate) mod owner;
pub(crate) mod player;
pub(crate) mod player_names;
pub(crate) mod players_store;
