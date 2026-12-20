//! What leaves items out of a menu. The item stays in the tables (every other item keeps its
//! number); it is not drawn, the moves along its links pass it by, and the carousel has no entry
//! for it:
//! - without network play (the web build) the main menu's network item;
//! - the rally modes menu's item for the entries of the mods' programs, when there is none; and
//!   the game's five modes, when the menu shows a program's own ring;
//! - the single rally's numbers of players a program's choice of players does not offer;
//! - the review menu's first item ("choose another stage") on a program's review with no next
//!   race;
//! - the arcade's level choice has six items for the mods' levels, a page at a time, and those past
//!   the levels of the page shown.

use crate::platform::caps;
use rc2k_core::menu::arcade::{FIRST_MOD_LEVEL, LEVELS_PER_PAGE};
use rc2k_core::menu::tables::{EventStart, MenuItem};
use rc2k_core::menu::tables_data::ItemFn;

/// The main menu's number for the network item.
const NETWORK_ITEM: u32 = 3;

/// Whether the item is left out of its menu.
pub fn hidden(item: &MenuItem) -> bool {
    match item.action {
        ItemFn::NetworkRallyLoop => !caps::NETWORK,
        ItemFn::ModArcade(n) => {
            crate::menu::arcade_levels::mod_level_hidden(FIRST_MOD_LEVEL + u32::from(n))
        }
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

/// The arcade level choice's carousel entry of an item: its number less one, and less another for
/// each of the mods' items before it that has no level on the page.
pub(super) fn arcade_entry(item: u32) -> u32 {
    // The mods' items are 7 to 12, one for each of the page's levels.
    let first = FIRST_MOD_LEVEL + 1;
    let hidden_before = (first..item.min(first + LEVELS_PER_PAGE as u32))
        .filter(|&id| crate::menu::arcade_levels::mod_level_hidden(id))
        .count() as u32;
    item.wrapping_sub(1 + hidden_before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arcade_choice_has_an_entry_for_each_level_there_is() {
        // With no rally of a mod, the way back (item 13) is entry 6, as in the game's own menu.
        assert_eq!(arcade_entry(1), 0);
        assert_eq!(arcade_entry(6), 5);
        assert_eq!(arcade_entry(7), 6);
        assert_eq!(arcade_entry(13), 6);
    }
}
