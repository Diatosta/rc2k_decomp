//! The service area's repair tables as plain values: which items are chosen, which are marked,
//! and which of the repair times an item's time is.
//!
//! The menu's lists read on from one field into the next over their end (`menu::lists_store`),
//! so the tables also answer as runs of dwords the way the 1999 layout held them: a flag as 0 or
//! 1, then the -1 that ended the table; nothing writes them through that reading.

use crate::errors::BadInput;
use crate::memory::session::Run;
use crate::system::checked_reads::refuse;
use rc2k_core::service::repairs::{ITEMS, Table};
use std::cell::Cell;

/// The dword that ended each table in the 1999 layout.
const END_MARK: u32 = u32::MAX;

/// A table of one bool an item (the flags, or the marks): the game thread's.
pub struct RepairTable(Cell<Table>);

impl RepairTable {
    pub const fn new() -> Self {
        RepairTable(Cell::new([false; ITEMS]))
    }

    /// The whole table.
    pub fn all(&self) -> Table {
        self.0.get()
    }

    pub fn store(&self, table: &Table) {
        self.0.set(*table);
    }

    /// Every item off.
    pub fn clear(&self) {
        self.0.set([false; ITEMS]);
    }

    /// Whether `item` is set; an item past the table is refused.
    pub fn get(&self, item: usize) -> bool {
        *self
            .0
            .get()
            .get(item)
            .unwrap_or_else(|| refuse(BadInput("a repair item past the flag table")))
    }

    /// Sets `item`; an item past the table is refused.
    pub fn set(&self, item: usize, on: bool) {
        let mut table = self.0.get();
        *table
            .get_mut(item)
            .unwrap_or_else(|| refuse(BadInput("a repair item past the flag table"))) = on;
        self.0.set(table);
    }
}

impl Run for RepairTable {
    fn count(&self) -> usize {
        ITEMS + 1
    }
    fn bits(&self, i: usize) -> u32 {
        match self.0.get().get(i) {
            Some(&on) => u32::from(on),
            None => END_MARK,
        }
    }
    fn set_bits(&self, _: usize, _: u32) {
        refuse(BadInput("a list entry written into the repair tables"));
    }
}

/// The repair time each item with one has: its place among the repair times (items 0, 1, 0x10
/// and 0x11 have none).
const TIME_OF_ITEM: [Option<usize>; 23] = [
    None,
    None,
    Some(0),
    Some(1),
    Some(2),
    Some(3),
    Some(4),
    Some(5),
    Some(6),
    Some(7),
    Some(8),
    Some(9),
    Some(10),
    Some(11),
    Some(12),
    Some(13),
    None,
    None,
    Some(14),
    Some(15),
    None,
    None,
    None,
];

/// Which of the repair times is each item's. Constant: the table is never written.
pub struct RepairTimeHandles;

impl RepairTimeHandles {
    /// The place of `item`'s time among the repair times (None: it has none); an item past the
    /// table is refused.
    pub fn time_of(&self, item: usize) -> Option<usize> {
        *TIME_OF_ITEM
            .get(item)
            .unwrap_or_else(|| refuse(BadInput("an item past the repair times' pointers")))
    }
}

impl Run for RepairTimeHandles {
    fn count(&self) -> usize {
        TIME_OF_ITEM.len() + 1
    }
    /// The handle the 1999 layout held: the time's place + 1, 0 for none, then the end mark.
    fn bits(&self, i: usize) -> u32 {
        match TIME_OF_ITEM.get(i) {
            Some(Some(place)) => *place as u32 + 1,
            Some(None) => 0,
            None => END_MARK,
        }
    }
    fn set_bits(&self, _: usize, _: u32) {
        refuse(BadInput(
            "a list entry written into the repair times' pointers",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_read_as_the_old_dwords() {
        let flags = RepairTable::new();
        flags.set(3, true);
        let words: Vec<u32> = (0..flags.count()).map(|i| flags.bits(i)).collect();
        assert_eq!(words.len(), 21);
        assert_eq!(
            (words[2], words[3], words[19], words[20]),
            (0, 1, 0, u32::MAX)
        );
    }

    #[test]
    fn the_handles_read_as_the_old_dwords() {
        let handles = RepairTimeHandles;
        let words: Vec<u32> = (0..handles.count()).map(|i| handles.bits(i)).collect();
        assert_eq!(
            words,
            [
                0,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                11,
                12,
                13,
                14,
                0,
                0,
                15,
                16,
                0,
                0,
                0,
                u32::MAX
            ]
        );
        assert_eq!(handles.time_of(2), Some(0));
        assert_eq!(handles.time_of(0x10), None);
    }
}
