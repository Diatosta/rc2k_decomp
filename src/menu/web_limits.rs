//! What leaves items out of a menu. The item stays in the tables (every other item keeps its
//! number); it is not drawn, the moves along its links pass it by, and the carousel has no entry
//! for it:
//! - without network play (the web build) the main menu's network item;
//! - the rally modes menu's item for the entries of the mods' programs, when there is none; and
//!   the game's five modes, when the menu shows a program's own ring;
//! - the single rally's numbers of players a program's choice of players does not offer;
//! - the review menu's first item ("choose another stage") on a program's review with no next
//!   race;
//! - the arcade's level choice's item for the mods' levels, when the mods make none;
//! - the car choice's row of categories, unless the advanced page's switch put it there.

use crate::platform::caps;
use rc2k_core::menu::tables::{EventStart, MenuItem};
use rc2k_core::menu::tables_data::ItemFn;

/// The main menu's number for the network item.
const NETWORK_ITEM: u32 = 3;

/// Whether the item is left out of its menu.
pub fn hidden(item: &MenuItem) -> bool {
    // The row's action is that of the choice's other rows: its keys tell it.
    if item.on_key.contains(&ItemFn::NextCarCategory) {
        return !crate::menu::car_categories::is_open();
    }
    match item.action {
        ItemFn::NetworkRallyLoop => !caps::NETWORK,
        ItemFn::ModArcade => crate::menu::arcade_levels::mods_item_hidden(),
        ItemFn::ModRallyMode => crate::menu::rally_modes::hidden(),
        // A program's own ring on the rally modes menu has none of the game's modes.
        ItemFn::SimpleSelectPlayersLoop
        | ItemFn::ChampionshipNewSimulationLoop
        | ItemFn::NewSimulationIfUnlocked
        | ItemFn::ArcadeSelectLevelLoop
        | ItemFn::TimeTrialSelectPlayersLoop => crate::menu::program_screen::ring_open(),
        // A program's choice of players offers its own numbers.
        ItemFn::StartEvent(EventStart::SingleRally, seats) => {
            crate::menu::program_screen::seats_hidden(seats)
        }
        // A program's review with no next race has no first item.
        ItemFn::GoBack => crate::menu::program_screen::review_item_hidden(item),
        _ => false,
    }
}

/// The main menu's carousel entry of an item: its number less one, and less another for the
/// items after the hidden one, which has no entry.
pub(super) fn carousel_entry(item: u32) -> u32 {
    let entry = item.wrapping_sub(1);
    if !caps::NETWORK && item > NETWORK_ITEM {
        entry - 1
    } else {
        entry
    }
}
