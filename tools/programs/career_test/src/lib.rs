//! Career test: a sample mod that is a small career on the interface programs' API. It is not a
//! game of its own: it shows that the pieces a career needs work together.
//!
//! - the program's own store keeps the player's money, car, upgrades and the damage the car
//!   carries from race to race, so "Continue" finds them again;
//! - the entries of the mod's page in the Mods list are the career's screens (the list is asked
//!   for again after each pick, so the labels follow the state);
//! - a race is started with the car's upgrades (power, grip and brakes modifiers), the damage of
//!   the last race as its start state, and a field of rivals whose skill rises with the event;
//! - the race events charge the entry fee when the race starts and pay the prize when it ends.
//!
//! `rules` holds the career's arithmetic (prices, prizes, places, repair costs) and is tested on
//! the host; `program` is the part that talks to the game and builds only as WebAssembly.
#![deny(unsafe_code)]

pub mod rules;

// The program's glue is the only user of the API crate, and it builds only as WebAssembly.
#[cfg(not(target_arch = "wasm32"))]
use rc2k_program as _;

#[cfg(target_arch = "wasm32")]
mod career;
#[cfg(target_arch = "wasm32")]
mod program;
