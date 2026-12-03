//! What leaves items out of a menu. The item stays in the tables (every other item keeps its
//! number); it is not drawn, the moves along its links pass it by, and the carousel has no entry
//! for it:
//! - without network play (the web build) the main menu's network item;
//! - the arcade's level choice has six items for the mods' rallies, and those past the rallies
//!   there are.

use crate::platform::caps;
use rc2k_core::menu::arcade::{FIRST_MOD_LEVEL, MOST_MOD_LEVELS};
use rc2k_core::menu::tables::MenuItem;
use rc2k_core::menu::tables_data::ItemFn;

/// The main menu's number for the network item.
const NETWORK_ITEM: u32 = 3;

/// Whether the item is left out of its menu.
pub fn hidden(item: &MenuItem) -> bool {
    match item.action {
        ItemFn::NetworkRallyLoop => !caps::NETWORK,
        ItemFn::ModArcade(n) => usize::from(n) > crate::mods::rally_count().min(MOST_MOD_LEVELS),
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
/// each of the mods' levels before it that has no rally.
pub(super) fn arcade_entry(item: u32) -> u32 {
    let rallies = crate::mods::rally_count().min(MOST_MOD_LEVELS) as u32;
    // The mods' items are 7 to 12, their rally's number their place from 1 in them.
    let first = FIRST_MOD_LEVEL + 1;
    let hidden_before = (first..item.min(first + MOST_MOD_LEVELS as u32))
        .filter(|id| id - FIRST_MOD_LEVEL > rallies)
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
