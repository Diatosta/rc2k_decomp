//! Plain records: the game's state as plain values (`u32`, `f32`, arrays, records of them), held
//! by one owner and copied with `Clone`. `PlainRecord` adds what the stores of cells gave the
//! game beyond that: the field-wise merge of what one copy changed into another (a view's own
//! copy of the cars), and the walk of every field by name that the simulation hash and the
//! tests read. The walk reports the same paths and bytes as a record of cells of the same
//! shape (`Cells::visit`), so a store moved from cells to plain values keeps its hash.
//!
//! `#[derive(rc2k_derive::PlainRecord)]` writes it for a struct, field by field. A field that
//! was a run of byte cells (`Bytes<N>`), reported as one run with no index, is marked
//! `#[plain(bytes)]`.

use crate::memory::cells::CellVisitor;
use rc2k_core::words::{optional_from_word, optional_to_word};

/// A plain record: copied with `Clone`, merged and walked field by field.
#[cfg_attr(
    not(any(test, feature = "remote")),
    allow(
        dead_code,
        reason = "walked only by the simulation hash and the tests so far"
    )
)]
pub trait PlainRecord: Clone {
    /// The fields of `now` that differ from the same fields of `start` set into this record,
    /// the others left as they are: what one copy changed since it was `start`, put into
    /// another. Floats compare by their bits.
    #[allow(
        dead_code,
        reason = "the merge is for the stores still on cells (view copies)"
    )]
    fn merge_changes(&mut self, now: &Self, start: &Self);

    /// Every field set from `bytes` from `at` on, in the order `visit` reports them (a test's
    /// way to write a field it found by path), `at` moved past what was taken.
    fn fill(&mut self, bytes: &[u8], at: &mut usize);

    /// Every primitive run of the record handed to `visitor`, with the field names and array
    /// indices on the way, as `Cells::visit` reports a record of cells of the same shape.
    fn visit(&self, visitor: &mut dyn CellVisitor);

    /// A whole slice of this type reported as one run, when it is a primitive (an array of
    /// them is one run, element 0): `index(0)`, the leaf, `leave`. Says whether it did.
    fn visit_slice(_slice: &[Self], _visitor: &mut dyn CellVisitor) -> bool {
        false
    }
}

/// A primitive: one value whose bytes are its little-endian ones.
macro_rules! primitive {
    ($($t:ty => $same:expr),* $(,)?) => {$(
        impl PlainRecord for $t {
            fn merge_changes(&mut self, now: &Self, start: &Self) {
                let same: fn(&$t, &$t) -> bool = $same;
                if !same(now, start) {
                    *self = *now;
                }
            }

            fn fill(&mut self, bytes: &[u8], at: &mut usize) {
                let n = size_of::<$t>();
                *self = <$t>::from_le_bytes(bytes[*at..*at + n].try_into().expect("a word"));
                *at += n;
            }

            fn visit(&self, visitor: &mut dyn CellVisitor) {
                visitor.leaf(&self.to_le_bytes());
            }

            fn visit_slice(slice: &[Self], visitor: &mut dyn CellVisitor) -> bool {
                visitor.index(0);
                if !slice.is_empty() {
                    let bytes: Vec<u8> = slice.iter().flat_map(|v| v.to_le_bytes()).collect();
                    visitor.leaf(&bytes);
                }
                visitor.leave();
                true
            }
        }
    )*};
}

primitive! {
    u8 => |a, b| a == b,
    u16 => |a, b| a == b,
    u32 => |a, b| a == b,
    i32 => |a, b| a == b,
    f32 => |a, b| a.to_bits() == b.to_bits(),
}

/// A flag: one byte, 0 or 1, as a cell of one byte holds it.
impl PlainRecord for bool {
    fn merge_changes(&mut self, now: &Self, start: &Self) {
        if now != start {
            *self = *now;
        }
    }

    fn fill(&mut self, bytes: &[u8], at: &mut usize) {
        *self = bytes[*at] != 0;
        *at += 1;
    }

    fn visit(&self, visitor: &mut dyn CellVisitor) {
        visitor.leaf(&[u8::from(*self)]);
    }
}

/// A value a record holds as a flag or a state but that the walk and the files know as one
/// 32-bit word (0 / 1 for a flag): what a `#[plain(word)]` field is. The trait is this crate's,
/// so it can stand for the core's own states too (`memory::word_states`); the game's records
/// and states elsewhere implement it for their own types.
pub trait WordValue: Copy + PartialEq {
    /// The word the value stands for.
    fn to_word(self) -> u32;
    /// The value a word stands for.
    fn from_word(word: u32) -> Self;
}

impl WordValue for bool {
    fn to_word(self) -> u32 {
        u32::from(self)
    }

    fn from_word(word: u32) -> Self {
        word != 0
    }
}

/// A field of `WordValue`s (one, or an array of them), walked, merged and filled as words:
/// a record that held `u32` words and keeps flags reports the same paths and bytes.
pub trait WordField: Copy {
    /// The field of `now` set into this one when it differs from `start`'s.
    fn merge_changes(&mut self, now: &Self, start: &Self);
    /// The field set from `bytes` at `at`, `at` moved past it.
    fn fill(&mut self, bytes: &[u8], at: &mut usize);
    /// The field's words handed to `visitor`, an array as one run.
    fn visit(&self, visitor: &mut dyn CellVisitor);
}

impl<T: WordValue> WordField for T {
    fn merge_changes(&mut self, now: &Self, start: &Self) {
        if now != start {
            *self = *now;
        }
    }

    fn fill(&mut self, bytes: &[u8], at: &mut usize) {
        let word = u32::from_le_bytes(bytes[*at..*at + 4].try_into().expect("a word"));
        *self = T::from_word(word);
        *at += 4;
    }

    fn visit(&self, visitor: &mut dyn CellVisitor) {
        visitor.leaf(&self.to_word().to_le_bytes());
    }
}

impl<T: WordValue, const N: usize> WordField for [T; N] {
    fn merge_changes(&mut self, now: &Self, start: &Self) {
        for ((to, now), start) in self.iter_mut().zip(now).zip(start) {
            WordField::merge_changes(to, now, start);
        }
    }

    fn fill(&mut self, bytes: &[u8], at: &mut usize) {
        for element in self.iter_mut() {
            WordField::fill(element, bytes, at);
        }
    }

    fn visit(&self, visitor: &mut dyn CellVisitor) {
        if N == 0 {
            return;
        }
        visitor.index(0);
        let words: Vec<u8> = self
            .iter()
            .flat_map(|v| v.to_word().to_le_bytes())
            .collect();
        visitor.leaf(&words);
        visitor.leave();
    }
}

/// A number that may be none: reported as the word the game keeps, `u32::MAX` for none (so a
/// record that holds an `Option<u32>` where the game held `-1` is walked as before).
impl PlainRecord for Option<u32> {
    fn merge_changes(&mut self, now: &Self, start: &Self) {
        if now != start {
            *self = *now;
        }
    }

    fn fill(&mut self, bytes: &[u8], at: &mut usize) {
        let mut word = 0u32;
        word.fill(bytes, at);
        *self = optional_from_word(word);
    }

    fn visit(&self, visitor: &mut dyn CellVisitor) {
        visitor.leaf(&optional_to_word(*self).to_le_bytes());
    }
}

impl<T: PlainRecord, const N: usize> PlainRecord for [T; N] {
    fn merge_changes(&mut self, now: &Self, start: &Self) {
        for ((to, now), start) in self.iter_mut().zip(now).zip(start) {
            to.merge_changes(now, start);
        }
    }

    fn fill(&mut self, bytes: &[u8], at: &mut usize) {
        for element in self.iter_mut() {
            element.fill(bytes, at);
        }
    }

    fn visit(&self, visitor: &mut dyn CellVisitor) {
        if N == 0 || T::visit_slice(self.as_slice(), visitor) {
            return;
        }
        for (i, element) in self.iter().enumerate() {
            visitor.index(i);
            element.visit(visitor);
            visitor.leave();
        }
    }
}

/// A table whose length is the record's to change (the replay's block places): walked and
/// filled as an array of its present length; merged as an array when the lengths agree, else
/// the table `now` has is taken whole.
impl<T: PlainRecord> PlainRecord for Vec<T> {
    fn merge_changes(&mut self, now: &Self, start: &Self) {
        if self.len() == now.len() && now.len() == start.len() {
            for ((to, now), start) in self.iter_mut().zip(now).zip(start) {
                to.merge_changes(now, start);
            }
        } else if now.len() != start.len() {
            self.clone_from(now);
        }
    }

    fn fill(&mut self, bytes: &[u8], at: &mut usize) {
        for element in self.iter_mut() {
            element.fill(bytes, at);
        }
    }

    fn visit(&self, visitor: &mut dyn CellVisitor) {
        if self.is_empty() || T::visit_slice(self.as_slice(), visitor) {
            return;
        }
        for (i, element) in self.iter().enumerate() {
            visitor.index(i);
            element.visit(visitor);
            visitor.leave();
        }
    }
}

/// A run of bytes reported as one run with no index, as a field of byte cells (`Bytes<N>`) is:
/// what `#[plain(bytes)]` fields are walked with.
#[cfg_attr(
    not(any(test, feature = "remote")),
    allow(
        dead_code,
        reason = "walked only by the simulation hash and the tests so far"
    )
)]
pub fn visit_bytes(bytes: &[u8], visitor: &mut dyn CellVisitor) {
    if !bytes.is_empty() {
        visitor.leaf(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::cells::Cells;
    use crate::memory::plain_floats::PlainFloats;
    use crate::memory::session::{Bytes, PlainFloat};
    use std::cell::Cell;

    /// Every call a walk makes, as text.
    #[derive(Default)]
    struct Trace(Vec<String>);

    impl CellVisitor for Trace {
        fn enter(&mut self, name: &'static str) {
            self.0.push(format!("enter {name}"));
        }
        fn index(&mut self, i: usize) {
            self.0.push(format!("index {i}"));
        }
        fn leave(&mut self) {
            self.0.push("leave".into());
        }
        fn leaf(&mut self, bytes: &[u8]) {
            self.0.push(format!("leaf {bytes:?}"));
        }
    }

    #[derive(rc2k_derive::Cells)]
    struct InCells {
        speed: PlainFloat,
        row: PlainFloats<3>,
        count: Cell<u32>,
        words: [Cell<u32>; 2],
        switches: Bytes<3>,
        pairs: [[Cell<u32>; 2]; 2],
    }

    #[derive(Clone, rc2k_derive::PlainRecord)]
    struct Plain {
        speed: f32,
        row: [f32; 3],
        count: u32,
        words: [u32; 2],
        #[plain(bytes)]
        switches: [u8; 3],
        pairs: [[u32; 2]; 2],
    }

    fn walk_cells(r: &InCells) -> Vec<String> {
        let mut t = Trace::default();
        r.visit(&mut t);
        t.0
    }

    fn walk_plain(r: &Plain) -> Vec<String> {
        let mut t = Trace::default();
        r.visit(&mut t);
        t.0
    }

    #[test]
    fn a_plain_record_walks_as_the_cells_of_its_shape() {
        let cells = InCells {
            speed: PlainFloat::new(1.5),
            row: PlainFloats::from_bits([1.0f32.to_bits(), 2.0f32.to_bits(), 0x7FC0_0001]),
            count: Cell::new(7),
            words: [Cell::new(8), Cell::new(9)],
            switches: Bytes::new([1, 2, 3]),
            pairs: [[Cell::new(1), Cell::new(2)], [Cell::new(3), Cell::new(4)]],
        };
        let plain = Plain {
            speed: 1.5,
            row: [1.0, 2.0, f32::from_bits(0x7FC0_0001)],
            count: 7,
            words: [8, 9],
            switches: [1, 2, 3],
            pairs: [[1, 2], [3, 4]],
        };
        assert_eq!(walk_plain(&plain), walk_cells(&cells));
    }

    #[test]
    fn a_merge_takes_the_changed_fields_only_and_floats_by_bits() {
        let start = Plain {
            speed: 0.0,
            row: [1.0, 2.0, 3.0],
            count: 1,
            words: [1, 2],
            switches: [0; 3],
            pairs: [[0; 2]; 2],
        };
        let mut now = start.clone();
        now.speed = -0.0;
        now.row[1] = 5.0;
        now.words[0] = 9;
        now.switches[2] = 4;
        let mut to = Plain {
            speed: 3.0,
            row: [7.0; 3],
            count: 2,
            words: [3, 4],
            switches: [6; 3],
            pairs: [[5; 2]; 2],
        };
        to.merge_changes(&now, &start);
        assert_eq!(to.speed.to_bits(), (-0.0f32).to_bits());
        assert_eq!(to.row, [7.0, 5.0, 7.0]);
        assert_eq!((to.count, to.words), (2, [9, 4]));
        assert_eq!(to.switches, [6, 6, 4]);
        assert_eq!(to.pairs, [[5; 2]; 2]);
    }

    /// The record as it was named when its hashes were recorded.
    #[derive(rc2k_derive::Cells)]
    struct Before {
        reserved_44: Cell<u32>,
        words: [Cell<u32>; 2],
    }

    /// The same record with the field renamed and its old name kept as the hash path.
    #[derive(Clone, rc2k_derive::PlainRecord)]
    struct Renamed {
        #[hash_path = "reserved_44"]
        padding_before_words: u32,
        words: [u32; 2],
    }

    #[test]
    fn a_renamed_field_with_its_old_hash_path_walks_as_before() {
        let before = Before {
            reserved_44: Cell::new(5),
            words: [Cell::new(6), Cell::new(7)],
        };
        let renamed = Renamed {
            padding_before_words: 5,
            words: [6, 7],
        };
        let mut old = Trace::default();
        before.visit(&mut old);
        let mut new = Trace::default();
        renamed.visit(&mut new);
        assert_eq!(new.0, old.0);
        assert_eq!(new.0[0], "enter reserved_44");
    }
}
