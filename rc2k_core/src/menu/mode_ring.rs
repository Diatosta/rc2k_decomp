//! A menu's ring with any number of entries on one item: the rally modes menu's entries of the
//! mods' programs, and the arcade level choice's levels of the mods' rallies.
//!
//! The menu's table has the game's own items, one item for the entries and the way back after it.
//! All the entries share that one item: it stands for the entry in front on the ring, and a
//! sideways move from it steps to the next entry (the ring turns, the item stays) until it reaches
//! the first or the last entry; only then does the move leave the item for its neighbour. So the
//! ring holds as many entries as there are, and turns through them one at a time, as it turns
//! through the game's own objects.
//!
//! A program's own ring of objects (`GameScreen::Ring`) is the rally modes menu with the game's
//! five items left out: the ring is then the program's entries and the way back.

/// The rally modes menu's item that the programs' entries share.
pub const ENTRY_ITEM: u32 = 6;

/// The rally modes menu's way back, after the entries' item.
pub const BACK_ITEM: u32 = ENTRY_ITEM + 1;

/// The game's own item whose caption the way back shows: the way back was the menu's sixth item
/// before the entries' item stood in its place.
const BACK_CAPTION_ITEM: u32 = 6;

/// How many places a menu's ring has: the carousel's table of objects.
pub const RING_PLACES: usize = 256;

/// How many entries the programs may have on the rally modes menu in all: every place of the ring
/// after the game's five objects and before the way back's.
pub const MOST_ENTRIES: usize = RING_PLACES - crate::menu::places::RALLY_MODES.len() - 1;

/// What the ring is made of: how many of the game's own objects stand before the entries (none
/// on a program's own ring), the item the entries share (the game's items are the ones before it,
/// the way back the one after it) and how many entries there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    pub game_objects: u32,
    pub entry_item: u32,
    pub entries: usize,
}

impl Ring {
    /// The place on the ring (the carousel's entry) of the menu's item `item` while the entries'
    /// item stands for the entry `front` (from 0): the game's items are in their order, the
    /// entries after them, the way back after the last entry.
    pub fn carousel_entry(self, item: u32, front: usize) -> u32 {
        if item == self.entry_item {
            self.game_objects + front as u32
        } else if item == self.back_item() {
            self.game_objects + self.entries as u32
        } else {
            item.wrapping_sub(1)
        }
    }

    /// The menu's way back, after the entries' item.
    pub fn back_item(self) -> u32 {
        self.entry_item + 1
    }

    /// The item to highlight when the menu opens on `item` (the one last chosen) with the entries'
    /// item standing for `front`: an entry that is not there any more, an item past the menu's,
    /// or one of the game's items on a ring that has none of them, is the first there is.
    pub fn kept_item(self, item: u32, front: usize) -> u32 {
        let entry_gone = item == self.entry_item && front >= self.entries;
        let game_gone = self.game_objects == 0 && item < self.entry_item;
        if item == 0 || item > self.back_item() || entry_gone || game_gone {
            self.first_item()
        } else {
            item
        }
    }

    /// The first item of the ring: the game's first, else the entries' item, else the way back.
    pub fn first_item(self) -> u32 {
        if self.game_objects > 0 {
            1
        } else if self.entries > 0 {
            self.entry_item
        } else {
            self.back_item()
        }
    }

    /// A sideways move (`right`) on the entries' item while it stands for the entry `front`: the
    /// entry it stands for next when the move stays on the item; none when the move leaves it (from
    /// the last entry to the right, from the first to the left).
    pub fn step(self, front: usize, right: bool) -> Option<usize> {
        if right {
            let next = front + 1;
            (next < self.entries).then_some(next)
        } else {
            front.checked_sub(1).filter(|_| front < self.entries)
        }
    }

    /// The entry the entries' item stands for when a sideways move (`right`) arrives on it from its
    /// neighbour: the first entry from the left, the last from the right.
    pub fn arrival(self, right: bool) -> usize {
        if right {
            0
        } else {
            self.entries.saturating_sub(1)
        }
    }
}

/// The item whose caption the game shows for the menu's item `item` (the entries have their own
/// labels): the way back shows the caption it had as the menu's sixth item.
pub fn caption_item(item: u32) -> u32 {
    if item == BACK_ITEM {
        BACK_CAPTION_ITEM
    } else {
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: u32 = crate::menu::places::RALLY_MODES.len() as u32;

    #[test]
    fn with_no_entry_the_ring_is_the_games_own() {
        let ring = Ring {
            game_objects: MODES,
            entry_item: ENTRY_ITEM,
            entries: 0,
        };
        for item in 1..=5 {
            assert_eq!(ring.carousel_entry(item, 0), item - 1);
        }
        // The way back is the sixth object, as in the game's own menu, with the sixth caption.
        assert_eq!(ring.carousel_entry(BACK_ITEM, 0), 5);
        assert_eq!(caption_item(BACK_ITEM), 6);
        assert_eq!(ring.kept_item(ENTRY_ITEM, 0), 1);
        assert_eq!(ring.kept_item(BACK_ITEM, 0), BACK_ITEM);
        assert_eq!(ring.step(0, true), None);
        assert_eq!(ring.step(0, false), None);
    }

    #[test]
    fn any_number_of_entries_share_one_item_and_turn_one_at_a_time() {
        for entries in [1, 3, 6, 10, MOST_ENTRIES] {
            let ring = Ring {
                game_objects: MODES,
                entry_item: ENTRY_ITEM,
                entries,
            };
            // From the time trial to the right: the first entry; on to the last; then the way back.
            let mut front = ring.arrival(true);
            assert_eq!(front, 0);
            let mut places = vec![ring.carousel_entry(ENTRY_ITEM, front)];
            while let Some(next) = ring.step(front, true) {
                front = next;
                places.push(ring.carousel_entry(ENTRY_ITEM, front));
            }
            assert_eq!(front, entries - 1);
            assert_eq!(places, (5..5 + entries as u32).collect::<Vec<_>>());
            assert_eq!(ring.carousel_entry(BACK_ITEM, 0), 5 + entries as u32);
            // From the way back to the left: the last entry; back to the first; then the time trial.
            let mut front = ring.arrival(false);
            assert_eq!(front, entries - 1);
            while let Some(next) = ring.step(front, false) {
                front = next;
            }
            assert_eq!(front, 0);
            // An entry kept from before is kept while it is there.
            assert_eq!(ring.kept_item(ENTRY_ITEM, entries - 1), ENTRY_ITEM);
            assert_eq!(ring.kept_item(ENTRY_ITEM, entries), 1);
        }
    }

    #[test]
    fn a_programs_own_ring_has_only_its_entries_and_the_way_back() {
        let ring = Ring {
            game_objects: 0,
            entry_item: ENTRY_ITEM,
            entries: 4,
        };
        assert_eq!(ring.carousel_entry(ENTRY_ITEM, 0), 0);
        assert_eq!(ring.carousel_entry(ENTRY_ITEM, 3), 3);
        assert_eq!(ring.carousel_entry(BACK_ITEM, 0), 4);
        assert_eq!(ring.first_item(), ENTRY_ITEM);
        assert_eq!(ring.kept_item(2, 0), ENTRY_ITEM);
        assert_eq!(ring.kept_item(9, 0), ENTRY_ITEM);
        let empty = Ring {
            game_objects: 0,
            entry_item: ENTRY_ITEM,
            entries: 0,
        };
        assert_eq!(empty.first_item(), BACK_ITEM);
    }

    #[test]
    fn the_ring_has_a_place_for_every_entry_it_takes() {
        assert_eq!(MOST_ENTRIES, 250);
        let ring = Ring {
            game_objects: MODES,
            entry_item: ENTRY_ITEM,
            entries: MOST_ENTRIES,
        };
        assert_eq!(ring.carousel_entry(BACK_ITEM, 0) as usize, RING_PLACES - 1);
    }
}
