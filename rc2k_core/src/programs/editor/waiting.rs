//! Which entries of a mode's document the course shown is not built with yet: a course a program
//! builds in two phases is built again for its first phase's entries only when the player asks (the
//! build takes its time), so between a change of such an entry and the build the course shown is
//! the one built before. The editor counts the changes for its notice and tells the program which
//! entries wait, for the drawings that preview them.

use super::super::output::EntryInput;
use std::collections::HashMap;

/// How the document's entries of a phase stand against those the shown course was built with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Waiting {
    /// The document's entries the course was not built with (new ones and changed ones), by id.
    pub ids: Vec<u32>,
    /// How many entries the course was built with that the document no longer has (taken away, or
    /// changed: a changed entry is one taken away and one new).
    pub gone: usize,
    /// The entries are the same ones in another order (which the build may take otherwise).
    pub reordered: bool,
}

impl Waiting {
    /// What the course shown is built with differs from `now`, the document's entries, against
    /// `built`, those the course was built with. Entries are the same when their kind and values
    /// are: an id is the document's own and does not count.
    pub fn of(built: &[EntryInput], now: &[EntryInput]) -> Self {
        let mut left: HashMap<(u16, &[u8]), usize> = HashMap::new();
        for e in built {
            *left.entry((e.kind, e.payload.as_slice())).or_default() += 1;
        }
        let mut ids = Vec::new();
        for e in now {
            match left.get_mut(&(e.kind, e.payload.as_slice())) {
                Some(n) if *n > 0 => *n -= 1,
                _ => ids.push(e.id),
            }
        }
        let gone = left.values().sum();
        let reordered = ids.is_empty()
            && gone == 0
            && built
                .iter()
                .zip(now)
                .any(|(a, b)| a.kind != b.kind || a.payload != b.payload);
        Self {
            ids,
            gone,
            reordered,
        }
    }

    /// How many changes wait for the build: an entry changed counts once, a new or a taken-away one
    /// once, and a new order of the same entries once.
    pub fn changes(&self) -> usize {
        let changed = self.ids.len().min(self.gone);
        self.ids.len() + self.gone - changed + usize::from(self.reordered)
    }

    /// Whether nothing waits.
    pub fn is_empty(&self) -> bool {
        self.changes() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(kind: u16, id: u32, payload: &[u8]) -> EntryInput {
        EntryInput {
            phase: 0,
            kind,
            id,
            payload: payload.to_vec(),
        }
    }

    #[test]
    fn the_same_entries_under_other_ids_wait_for_nothing() {
        let w = Waiting::of(
            &[e(6, 1, b"a"), e(7, 2, b"b")],
            &[e(6, 8, b"a"), e(7, 9, b"b")],
        );
        assert!(w.is_empty());
        assert_eq!(w, Waiting::default());
    }

    #[test]
    fn a_new_a_changed_and_a_taken_away_entry_are_one_change_each() {
        let built = [e(6, 1, b"a"), e(7, 2, b"b"), e(8, 3, b"c")];
        // b changed (to B), c taken away, d new.
        let now = [e(6, 1, b"a"), e(7, 2, b"B"), e(8, 4, b"d")];
        let w = Waiting::of(&built, &now);
        assert_eq!(w.ids, [2, 4]);
        assert_eq!(w.gone, 2);
        assert!(!w.reordered);
        // Two of the document's entries wait and two of the course's are gone: the count pairs a
        // new one with a gone one as one change wherever it can (2 + 2 - 2), so a replaced entry
        // counts as one and the count is never more than the player's changes.
        assert_eq!(w.changes(), 2);
        let only_new = Waiting::of(&built[..2], &[e(6, 1, b"a"), e(7, 2, b"b"), e(9, 5, b"x")]);
        assert_eq!(
            (only_new.ids.as_slice(), only_new.gone),
            ([5].as_slice(), 0)
        );
        assert_eq!(only_new.changes(), 1);
        let only_gone = Waiting::of(&built, &built[..1]);
        assert_eq!((only_gone.ids.len(), only_gone.gone), (0, 2));
        assert_eq!(only_gone.changes(), 2);
    }

    #[test]
    fn a_twin_entry_waits_when_the_course_has_it_once() {
        let w = Waiting::of(&[e(6, 1, b"a")], &[e(6, 1, b"a"), e(6, 2, b"a")]);
        assert_eq!(w.ids, [2]);
        assert_eq!(w.changes(), 1);
    }

    #[test]
    fn a_new_order_of_the_same_entries_is_one_change() {
        let w = Waiting::of(
            &[e(6, 1, b"a"), e(6, 2, b"b")],
            &[e(6, 2, b"b"), e(6, 1, b"a")],
        );
        assert!(w.ids.is_empty() && w.gone == 0 && w.reordered);
        assert_eq!(w.changes(), 1);
    }
}
