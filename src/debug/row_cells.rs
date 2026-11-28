//! Rows of the debug pages read through the field they show; the row's address is only its
//! label and identity.

use crate::memory::session::{Float, PlainFloat};

/// A cell of the game's state as the pages read it.
pub trait Raw {
    /// Its 32 bits.
    fn raw(&self) -> u32;
}

/// A row of cells as the pages read its element `i`.
pub trait RawAt {
    /// Element `i`'s 32 bits.
    fn raw_at(&self, i: usize) -> u32;
}

impl<T: Raw, const N: usize> RawAt for [T; N] {
    fn raw_at(&self, i: usize) -> u32 {
        self[i].raw()
    }
}

impl<const N: usize> RawAt for crate::memory::plain_floats::PlainFloats<N> {
    fn raw_at(&self, i: usize) -> u32 {
        self.bits_at(i)
    }
}

impl Raw for Float {
    fn raw(&self) -> u32 {
        self.bits()
    }
}

impl Raw for std::sync::atomic::AtomicU32 {
    fn raw(&self) -> u32 {
        self.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl Raw for crate::memory::session::SharedWord {
    fn raw(&self) -> u32 {
        self.get()
    }
}

impl Raw for std::cell::Cell<u32> {
    fn raw(&self) -> u32 {
        self.get()
    }
}

impl Raw for PlainFloat {
    fn raw(&self) -> u32 {
        self.bits()
    }
}

impl Raw for u32 {
    fn raw(&self) -> u32 {
        *self
    }
}

impl Raw for bool {
    fn raw(&self) -> u32 {
        u32::from(*self)
    }
}

impl Raw for Option<rc2k_core::physics::gearbox::GearChange> {
    fn raw(&self) -> u32 {
        rc2k_core::physics::gearbox::GearChange::word(*self)
    }
}

impl Raw for rc2k_core::race::cars::DriverKind {
    fn raw(&self) -> u32 {
        self.word()
    }
}

impl Raw for rc2k_core::physics::gearbox::GearboxKind {
    fn raw(&self) -> u32 {
        self.word()
    }
}

impl Raw for rc2k_core::physics::parts::PartsLeft {
    fn raw(&self) -> u32 {
        self.word()
    }
}

impl Raw for Option<u32> {
    fn raw(&self) -> u32 {
        rc2k_core::words::optional_to_word(*self)
    }
}

impl Raw for rc2k_core::race::outcome::RaceOutcome {
    fn raw(&self) -> u32 {
        self.word()
    }
}

impl Raw for i32 {
    fn raw(&self) -> u32 {
        *self as u32
    }
}

impl Raw for f32 {
    fn raw(&self) -> u32 {
        self.to_bits()
    }
}

/// A figure worked out for the pages (`debug::frame_figures`).
/// The cell of field `$field` of car block `$block` (or of its element `$i`).
macro_rules! car_cell {
    ($block:literal, $field:ident) => {{
        fn cell<'a>(o: &$crate::owners::Owners<'a>) -> u32 {
            $crate::debug::row_cells::Raw::raw(&o.race.car_blocks().cars[$block].$field)
        }
        cell
    }};
    ($block:literal, $field:ident[$i:literal]) => {{
        fn cell<'a>(o: &$crate::owners::Owners<'a>) -> u32 {
            $crate::debug::row_cells::RawAt::raw_at(&o.race.car_blocks().cars[$block].$field, $i)
        }
        cell
    }};
}
pub(super) use car_cell;

/// The cell of field `$field` of car `$block`'s drawing state (`race::car_parts_store`).
macro_rules! car_part_cell {
    ($block:literal, $field:ident) => {{
        fn cell<'a>(o: &$crate::owners::Owners<'a>) -> u32 {
            $crate::debug::row_cells::Raw::raw(&o.race.car_parts().cars[$block].$field)
        }
        cell
    }};
}
pub(super) use car_part_cell;

/// The cell `$home` (a store of one cell), or its field at path `$field`.
macro_rules! store_cell {
    (|$o:ident| $home:expr) => {{
        fn cell<'a>($o: &$crate::owners::Owners<'a>) -> u32 {
            $crate::debug::row_cells::Raw::raw(&$home)
        }
        cell
    }};
    (|$o:ident| $home:expr, $($field:tt)+) => {{
        fn cell<'a>($o: &$crate::owners::Owners<'a>) -> u32 {
            $crate::debug::row_cells::Raw::raw(&$home.$($field)+)
        }
        cell
    }};
}
pub(super) use store_cell;

/// The cell at path `$field` (with indices) of the store `$home`.
macro_rules! indexed_cell {
    (|$o:ident| $home:expr, $($field:tt)+) => {{
        fn cell<'a>($o: &$crate::owners::Owners<'a>) -> u32 {
            $crate::debug::row_cells::Raw::raw(&$home.$($field)+)
        }
        cell
    }};
}
pub(super) use indexed_cell;

/// The cell at path `$field` of the store `$home`, an optional value the pages show as `$none`
/// when there is none.
macro_rules! optional_cell {
    ($none:expr, |$o:ident| $home:expr, $($field:tt)+) => {{
        fn cell<'a>($o: &$crate::owners::Owners<'a>) -> u32 {
            $home.$($field)+.unwrap_or($none)
        }
        cell
    }};
}
pub(super) use optional_cell;
