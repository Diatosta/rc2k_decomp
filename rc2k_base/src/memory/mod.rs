//! The game's memory: the allocator's blocks on lists and the figures it keeps about them, and the
//! typed cells the game's data lives in (`cells`, `session`, `place`, `part_cell`,
//! `shared_memory`).

use std::sync::atomic::Ordering::Relaxed;

pub mod cells;
pub mod draw_order;
pub mod drawn_table;
pub mod first_cells;
pub mod free_list;
pub mod host_hooks;
pub mod owned;
pub mod part_cell;
pub mod place;
pub mod plain_buffer;
pub mod plain_floats;
pub mod plain_place;
pub mod plain_record;
pub mod plain_run;
pub mod session;
pub mod shared_memory;
pub mod shared_record;
pub mod shared_table;
pub mod take_from_list;
pub mod word_states;

/// A list of blocks: what `allocate` adds to and `free_list` gives back in one go. Every
/// user of the allocator has one of its own. (`rc2k_core::memory::List`, laid out as the
/// game's.)
pub type MemoryList = rc2k_core::memory::List;

/// A `MemoryList` a store keeps as one plain value: read and written whole, only by the game's
/// thread.
pub struct PlainList(std::cell::Cell<MemoryList>);

impl PlainList {
    pub const fn new(list: MemoryList) -> Self {
        Self(std::cell::Cell::new(list))
    }

    /// A copy of the list.
    pub fn get(&self) -> MemoryList {
        self.0.get()
    }

    /// The list put in whole.
    pub fn set(&self, list: MemoryList) {
        self.0.set(list);
    }

    /// An empty list.
    pub const fn empty() -> Self {
        Self::new(MemoryList {
            head: 0,
            total: 0,
            cursor: 0,
            remaining: 0,
        })
    }
}

/// A `MemoryList` held in a store: what the allocator's functions take.
pub trait HeldList {
    /// A copy of the list.
    fn get(&self) -> MemoryList;
    /// The list put in whole.
    fn set(&self, list: MemoryList);
}

impl HeldList for PlainList {
    fn get(&self) -> MemoryList {
        PlainList::get(self)
    }
    fn set(&self, list: MemoryList) {
        PlainList::set(self, list);
    }
}

/// A record that holds a list (or is one): a store keeps it in a `RefCell`, which then is a
/// `HeldList`.
pub trait ListHolder {
    /// A copy of the list.
    fn list(&self) -> MemoryList;
    /// The list put in whole.
    fn set_list(&mut self, list: MemoryList);
}

impl ListHolder for MemoryList {
    fn list(&self) -> MemoryList {
        *self
    }
    fn set_list(&mut self, list: MemoryList) {
        *self = list;
    }
}

/// A list a store keeps in a `RefCell`, alone or among a record's fields.
impl<T: ListHolder> HeldList for std::cell::RefCell<T> {
    fn get(&self) -> MemoryList {
        self.borrow().list()
    }
    fn set(&self, list: MemoryList) {
        self.borrow_mut().set_list(list);
    }
}

/// A list kept as four plain dwords inside a byte-viewed record (head, total, cursor, remaining).
impl HeldList for [std::cell::Cell<u32>; 4] {
    fn get(&self) -> MemoryList {
        MemoryList {
            head: self[0].get(),
            total: self[1].get(),
            cursor: self[2].get(),
            remaining: self[3].get(),
        }
    }
    fn set(&self, list: MemoryList) {
        self[0].set(list.head);
        self[1].set(list.total);
        self[2].set(list.cursor);
        self[3].set(list.remaining);
    }
}

/// A `MemoryList` shared by threads: read and written whole, under a lock.
pub struct SharedList(std::sync::Mutex<MemoryList>);

impl SharedList {
    pub const fn new(list: MemoryList) -> Self {
        Self(std::sync::Mutex::new(list))
    }

    /// An empty list.
    pub const fn empty() -> Self {
        Self::new(MemoryList {
            head: 0,
            total: 0,
            cursor: 0,
            remaining: 0,
        })
    }
}

impl HeldList for SharedList {
    fn get(&self) -> MemoryList {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    fn set(&self, list: MemoryList) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = list;
    }
}

/// Before each block's memory: +0 the block taken before it on the same list, +4 the bytes
/// asked for; the rest is not used.
pub const HEADER_LEN: u32 = rc2k_core::memory::HEADER_LEN;

/// The allocator's counters. Atomics: any thread allocates.
pub mod state {

    /// The most bytes held at once.
    pub static MOST_HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    /// The bytes held now.
    pub static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    /// All bytes ever asked for ("MEM: memory turnover= .. maximum load= .."
    /// in the game's log).
    pub static TURNOVER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
}

/// `bytes` of Rust's memory counted on `list` as `allocate` counts a block it takes (the
/// list's total, the figures), for a user whose blocks are Rust's own; the
/// list's `free_list` gives them back. The list holds no block of the game's for them.
pub fn count_owned(list: &PlainList, bytes: u32) {
    let mut held = list.get();
    held.total = held.total.wrapping_add(bytes);
    list.set(held);
    with_figures(|f| f.taken(bytes));
}

/// The figures now (tests put them back).
#[cfg(any(test, feature = "test-support"))]
pub fn figures() -> rc2k_core::memory::Figures {
    rc2k_core::memory::Figures {
        most_held: state::MOST_HELD.load(Relaxed),
        held: state::HELD.load(Relaxed),
        turnover: state::TURNOVER.load(Relaxed),
    }
}

/// The three figures loaded from the game, changed by `f`, stored back (only those that
/// changed are written).
pub fn with_figures(f: impl FnOnce(&mut rc2k_core::memory::Figures)) {
    use state::{HELD, MOST_HELD, TURNOVER};

    let before = rc2k_core::memory::Figures {
        most_held: MOST_HELD.load(Relaxed),
        held: HELD.load(Relaxed),
        turnover: TURNOVER.load(Relaxed),
    };
    let mut after = before;
    f(&mut after);
    for (at, old, new) in [
        (&TURNOVER, before.turnover, after.turnover),
        (&HELD, before.held, after.held),
        (&MOST_HELD, before.most_held, after.most_held),
    ] {
        if old != new {
            at.store(new, Relaxed);
        }
    }
}
