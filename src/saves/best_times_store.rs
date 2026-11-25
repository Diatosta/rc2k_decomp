//! The best times: the six rallies' tables (`RallyTimes`), then the memory the nine other tables
//! are taken on, the two switches and where each table is (`BestTimes`). The nine tables are
//! typed and Rust's own (`saves::best_times`). A rally's table is twenty `BestTime` entries of
//! the core, in a cell of its own; `saves::options_state` moves them in the file's bytes.

use rc2k_core::saves::entries::{BestTime, Entry, TIME_LEN};
use rc2k_core::saves::name_id::NameId;
use std::cell::{Ref, RefCell, RefMut};

/// Where one table is: its address (0, since the tables are typed) and its size in bytes.
#[derive(Clone, Copy, rc2k_derive::PlainRecord)]
pub struct TablePlace {
    pub address: u32,
    pub size: u32,
}

/// What the best times keep besides the tables.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct BestTimesState {
    /// Whether the memory is taken.
    pub allocated: bool,
    /// Whether the tables hold times (the file's or made up).
    pub loaded: bool,
    /// The nine tables' places, in `rc2k_core::saves::tables`' order.
    pub tables: [TablePlace; 9],
}

pub struct BestTimes {
    /// The memory list (a `MemoryList`).
    pub memory: crate::memory::PlainList,
    state: RefCell<BestTimesState>,
}

impl BestTimes {
    pub const fn new() -> Self {
        BestTimes {
            memory: crate::memory::PlainList::empty(),
            state: RefCell::new(BestTimesState {
                allocated: false,
                loaded: false,
                tables: [TablePlace {
                    address: 0,
                    size: 0,
                }; 9],
            }),
        }
    }

    pub fn list(&self) -> &crate::memory::PlainList {
        &self.memory
    }

    /// What the best times keep.
    pub fn state(&self) -> Ref<'_, BestTimesState> {
        self.state.borrow()
    }

    /// What the best times keep, to write: no other borrow may be held.
    pub fn state_mut(&self) -> RefMut<'_, BestTimesState> {
        self.state.borrow_mut()
    }

    /// The state's cell, for the test registry.
    #[cfg(test)]
    pub fn state_cell(&self) -> &RefCell<BestTimesState> {
        &self.state
    }

    /// Whether the memory is taken and the tables hold times.
    pub fn is_ready(&self) -> bool {
        let state = self.state();
        state.allocated && state.loaded
    }
}

/// The six rallies' best times: the six tables' names (addresses of the old layout;
/// `RallyTimes::table_named` makes one real, for `screens::draw_section_best_times` and
/// `saves::default_championship_times`), then the tables, twenty entries each.
pub struct RallyTimes {
    pub tables: [u32; 6],
    pub rallies: [RefCell<[BestTime; 20]>; 6],
}

/// What every entry of the six rallies' tables holds at the start: no player, no name, the
/// slowest time in both time fields, group 0x63 and every checkpoint time at -1.
const EMPTY_ENTRY: BestTime = BestTime {
    head: Entry {
        first: 0,
        player: 0,
        nation: 0,
        name_id: NameId::from_file(0),
        car: 0,
        key: 0x1ffb8,
        rally_time: 0x1ffb8,
        group: 0x63,
        name: [0; 0x20],
        mark: 0,
        figure: 0,
        unread_48: 0,
        entered: 0,
    },
    cheats: 0,
    sealed: [0; 2],
    checkpoints: [u32::MAX; 16],
};

impl RallyTimes {
    pub const fn new() -> Self {
        let mut tables = [0; 6];
        let mut n = 0;
        while n < 6 {
            tables[n] = (Self::FIRST_TABLE + n * (20 * TIME_LEN)) as u32;
            n += 1;
        }
        RallyTimes {
            tables,
            rallies: [const { RefCell::new([EMPTY_ENTRY; 20]) }; 6],
        }
    }
}

impl RallyTimes {
    /// The number of the table the name kept for rally `n` names (its own, when the data is
    /// whole).
    pub fn table_named(&self, n: usize) -> Result<usize, crate::errors::BadInput> {
        let name = self.tables.get(n).ok_or(crate::errors::BadInput(
            "a rally past the six best-times tables",
        ))?;
        let name = *name as usize;
        let table_len = 20 * TIME_LEN;
        if !(Self::START..Self::END).contains(&name) || name < Self::FIRST_TABLE {
            return Err(crate::errors::BadInput(
                "a best-times table off the rallies' tables",
            ));
        }
        let at = name - Self::FIRST_TABLE;
        if !at.is_multiple_of(table_len) || at / table_len >= self.rallies.len() {
            return Err(crate::errors::BadInput(
                "a best-times table off the rallies' tables",
            ));
        }
        Ok(at / table_len)
    }

    /// Rally `n`'s table, when the name kept for it (`table_named`) is that table.
    pub fn table(&self, n: usize) -> Result<&RefCell<[BestTime; 20]>, crate::errors::BadInput> {
        let named = self.table_named(n)?;
        let table = self.rallies.get(n).ok_or(crate::errors::BadInput(
            "a rally past the six best-times tables",
        ))?;
        if named != n {
            return Err(crate::errors::BadInput(
                "a rally's best-times name not at its own table",
            ));
        }
        Ok(table)
    }

    /// Where the first rally's table is in the old layout (the six names follow the piece's start).
    const FIRST_TABLE: usize = 0x742CB0;
    /// The old address of the piece's first byte.
    pub const START: usize = 0x742C98;
    /// The old address of its end.
    pub const END: usize = 0x7475D0;
}

impl RallyTimes {
    /// Rally `n`'s table as the file holds it.
    pub fn table_bytes(&self, n: usize) -> Vec<u8> {
        let mut bytes = vec![0; 20 * TIME_LEN];
        for (entry, at) in self.rallies[n]
            .borrow()
            .iter()
            .zip(bytes.chunks_mut(TIME_LEN))
        {
            entry.write(at);
        }
        bytes
    }

    /// Rally `n`'s table set from the file's bytes (`20 * TIME_LEN` of them).
    pub fn set_table_bytes(&self, n: usize, bytes: &[u8]) {
        for (entry, at) in self.rallies[n]
            .borrow_mut()
            .iter_mut()
            .zip(bytes.chunks(TIME_LEN))
        {
            *entry = BestTime::read(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rally_times_names_resolve() {
        let rally_times = &crate::test_support::own::saves().rally_times;
        // The six names are the tables' places and resolve to them.
        let first = rally_times.tables[0];
        for n in 0..6 {
            let table = 20 * 0x9C * n;
            assert_eq!(rally_times.tables[n] as usize, first as usize + table);
            assert_eq!(rally_times.table_named(n), Ok(n));
        }
        assert!(rally_times.table_named(6).is_err());
    }

    #[test]
    fn table_named_resolves_the_six_names_and_no_more() {
        let times = &crate::test_support::own::saves().rally_times;
        for n in 0..8 {
            assert_eq!(times.table_named(n).is_ok(), n < 6, "rally {n}");
            if n < 6 {
                assert!(times.table(n).is_ok(), "rally {n}");
            }
        }
    }

    /// A table's bytes go in and come out as they were.
    #[test]
    fn a_table_s_bytes_round_trip() {
        let times = RallyTimes::new();
        let bytes: Vec<u8> = (0..20 * TIME_LEN).map(|n| (n * 7 + 3) as u8).collect();
        times.set_table_bytes(2, &bytes);
        assert_eq!(times.table_bytes(2), bytes);
    }

    fn dump(times: &RallyTimes, bt: &BestTimes) -> Vec<u8> {
        let mut out = Vec::new();
        for t in &times.tables {
            out.extend(t.to_le_bytes());
        }
        for n in 0..6 {
            out.extend(times.table_bytes(n));
        }
        let state = bt.state();
        out.extend(u32::from(state.allocated).to_le_bytes());
        out.extend(u32::from(state.loaded).to_le_bytes());
        for t in &state.tables {
            out.extend(t.address.to_le_bytes());
            out.extend(t.size.to_le_bytes());
        }
        out
    }

    /// The record's whole bytes, as a checksum: a wrong dword in a table shows here.
    #[test]
    fn the_best_times_keep_the_bytes_of_the_image() {
        let bytes = dump(&RallyTimes::new(), &BestTimes::new());
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in &bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
        assert_eq!(bytes.len(), 18824);
        assert_eq!(hash, 0x547531a5b118e289);
    }
}
