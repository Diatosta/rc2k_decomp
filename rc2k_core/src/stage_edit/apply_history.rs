//! The stages kept so that a road line's Apply can be taken back and done again. Each Apply keeps
//! the whole stage as it was (its course file and the lines beside it), which is large: the history
//! is bounded by the bytes it holds (`MOST_BYTES`), and the oldest stages are let go when a new one
//! would take it past that. What was let go is counted, so that the program can say so: no Apply
//! stops being undoable without the player being told.

use std::collections::VecDeque;

/// The most bytes the stages kept for undo and redo take together. The stage of the last Apply is
/// always kept, whatever its size.
pub const MOST_BYTES: usize = 256 << 20;

/// Something kept in the history, with the room it takes.
pub trait Weigh {
    /// The bytes it holds.
    fn bytes(&self) -> usize;
}

/// The stages before each Apply still to be undone (the last one last) and after each Apply taken
/// back (the next to redo last), within a budget of bytes.
#[derive(Clone, Debug)]
pub struct History<T> {
    undo: VecDeque<T>,
    redo: VecDeque<T>,
    most: usize,
    /// How many stages were let go to keep within the budget since the history began.
    dropped: usize,
}

impl<T: Weigh> Default for History<T> {
    fn default() -> Self {
        Self::with_budget(MOST_BYTES)
    }
}

impl<T: Weigh> History<T> {
    /// An empty history that holds `most` bytes.
    pub fn with_budget(most: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: VecDeque::new(),
            most,
            dropped: 0,
        }
    }

    /// The bytes it may hold.
    pub fn budget(&self) -> usize {
        self.most
    }

    /// The bytes it holds.
    pub fn bytes(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Weigh::bytes).sum()
    }

    /// How many Applies can be taken back, and how many done again.
    pub fn undoable(&self) -> usize {
        self.undo.len()
    }

    pub fn redoable(&self) -> usize {
        self.redo.len()
    }

    /// How many stages were let go to keep within the budget since the history began.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// An Apply was done on the stage `before`: it can be taken back, and nothing is left to do
    /// again. Returns what was let go to keep within the budget.
    pub fn applied(&mut self, before: T) -> Dropped {
        self.undo.push_back(before);
        self.redo.clear();
        self.trim()
    }

    /// Takes the last Apply back: the stage before it. `now` is the stage as it is (to do the Apply
    /// again); with `None` (it could not be made) nothing can be done again. With it, what was let
    /// go to keep within the budget. `None` when there is none to take back.
    pub fn undo(&mut self, now: Option<T>) -> Option<(T, Dropped)> {
        let before = self.undo.pop_back()?;
        match now {
            Some(now) => self.redo.push_back(now),
            None => self.redo.clear(),
        }
        Some((before, self.trim()))
    }

    /// Does the last Apply taken back again: the stage after it. `now` is the stage as it is (to
    /// take it back once more); with `None` nothing can be taken back. With it, what was let go to
    /// keep within the budget. `None` when there is none to do again.
    pub fn redo(&mut self, now: Option<T>) -> Option<(T, Dropped)> {
        let after = self.redo.pop_back()?;
        match now {
            Some(now) => self.undo.push_back(now),
            None => self.undo.clear(),
        }
        Some((after, self.trim()))
    }

    /// Lets the oldest stages go until the history is within its budget: the oldest to undo first
    /// (the newest one is kept), then the furthest to redo (the next one is kept).
    fn trim(&mut self) -> Dropped {
        let mut held = self.bytes();
        let mut gone = Dropped::default();
        while held > self.most && self.undo.len() > 1 {
            if let Some(oldest) = self.undo.pop_front() {
                held -= oldest.bytes();
                gone.undo += 1;
            }
        }
        while held > self.most && self.redo.len() > 1 {
            if let Some(furthest) = self.redo.pop_front() {
                held -= furthest.bytes();
                gone.redo += 1;
            }
        }
        // With one stage on each side still over the budget, the one to undo goes: the stage to do
        // again is the one the player has just left.
        if held > self.most && !self.undo.is_empty() && !self.redo.is_empty() {
            self.undo.clear();
            gone.undo += 1;
        }
        self.dropped += gone.undo + gone.redo;
        gone
    }
}

/// The stages let go to keep the history within its budget: how many of the oldest Applies can no
/// longer be taken back, and how many of the furthest taken back can no longer be done again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dropped {
    pub undo: usize,
    pub redo: usize,
}

impl Dropped {
    /// What is added to what an Apply, an undo or a redo says (nothing when none went); `most` is
    /// the history's budget in bytes.
    pub fn note(&self, most: usize) -> String {
        let mut said = String::new();
        if self.undo > 0 {
            said.push_str(&format!(
                "; the oldest {} Apply(s) can no longer be taken back",
                self.undo
            ));
        }
        if self.redo > 0 {
            said.push_str(&format!(
                "; {} Apply(s) taken back can no longer be done again",
                self.redo
            ));
        }
        if !said.is_empty() {
            said.push_str(&format!(
                " (the undo history keeps {} MB of stages)",
                most >> 20
            ));
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stage with its name and the bytes it takes.
    #[derive(Clone, Debug, PartialEq)]
    struct Stage(u32, usize);

    impl Weigh for Stage {
        fn bytes(&self) -> usize {
            self.1
        }
    }

    const NONE: Dropped = Dropped { undo: 0, redo: 0 };

    fn undone(undo: usize) -> Dropped {
        Dropped { undo, redo: 0 }
    }

    #[test]
    fn every_apply_kept_is_taken_back_in_turn_and_done_again() {
        let mut h = History::with_budget(100);
        for n in 0..4 {
            assert_eq!(h.applied(Stage(n, 10)), NONE);
        }
        assert_eq!((h.undoable(), h.redoable(), h.bytes()), (4, 0, 40));
        assert_eq!(h.undo(Some(Stage(4, 10))), Some((Stage(3, 10), NONE)));
        assert_eq!(h.undo(Some(Stage(3, 10))), Some((Stage(2, 10), NONE)));
        assert_eq!((h.undoable(), h.redoable()), (2, 2));
        assert_eq!(h.redo(Some(Stage(2, 10))), Some((Stage(3, 10), NONE)));
        assert_eq!(h.redo(Some(Stage(3, 10))), Some((Stage(4, 10), NONE)));
        assert_eq!(h.redo(Some(Stage(4, 10))), None);
        assert_eq!((h.undoable(), h.redoable(), h.dropped()), (4, 0, 0));
        // A new Apply leaves nothing to do again.
        h.undo(Some(Stage(4, 10)));
        assert_eq!(h.applied(Stage(9, 10)), NONE);
        assert_eq!(h.redoable(), 0);
        let mut empty: History<Stage> = History::default();
        assert_eq!(empty.budget(), MOST_BYTES);
        assert_eq!(empty.undo(None), None);
    }

    #[test]
    fn the_oldest_applies_go_when_the_budget_is_passed_and_are_counted() {
        let mut h = History::with_budget(100);
        assert_eq!(h.applied(Stage(0, 40)), NONE);
        assert_eq!(h.applied(Stage(1, 40)), NONE);
        assert_eq!(h.applied(Stage(2, 40)), undone(1), "the first went");
        assert_eq!((h.undoable(), h.bytes(), h.dropped()), (2, 80, 1));
        assert_eq!(
            h.applied(Stage(3, 90)),
            undone(2),
            "both went for the large one"
        );
        assert_eq!((h.undoable(), h.bytes(), h.dropped()), (1, 90, 3));
        // Every Apply kept can still be taken back.
        assert_eq!(h.undo(Some(Stage(4, 5))), Some((Stage(3, 90), NONE)));
        assert_eq!(h.undo(Some(Stage(3, 5))), None);
    }

    #[test]
    fn the_last_apply_is_kept_whatever_its_size() {
        let mut h = History::with_budget(100);
        assert_eq!(h.applied(Stage(0, 500)), NONE);
        assert_eq!(h.undoable(), 1);
        assert_eq!(h.applied(Stage(1, 500)), undone(1));
        assert_eq!(h.undo(None), Some((Stage(1, 500), NONE)));
    }

    #[test]
    fn taking_back_keeps_the_stage_to_do_again_and_lets_older_ones_go_for_it() {
        let mut h = History::with_budget(100);
        h.applied(Stage(0, 30));
        h.applied(Stage(1, 30));
        h.applied(Stage(2, 30));
        // The stage as it is now is large: the oldest to undo goes to make room.
        assert_eq!(h.undo(Some(Stage(3, 50))), Some((Stage(2, 30), undone(1))));
        assert_eq!((h.undoable(), h.redoable(), h.bytes()), (1, 1, 80));
        // Doing it again from a larger stage still: the older one to undo goes.
        assert_eq!(h.redo(Some(Stage(2, 80))), Some((Stage(3, 50), undone(1))));
        assert_eq!((h.undoable(), h.redoable(), h.bytes()), (1, 0, 80));
        // A stage that could not be kept leaves nothing on the other side.
        h.applied(Stage(5, 10));
        assert_eq!(h.undo(None).map(|u| u.0), Some(Stage(5, 10)));
        assert_eq!(h.redoable(), 0);
        h.undo(Some(Stage(6, 10)));
        assert_eq!(h.redo(None).map(|u| u.0), Some(Stage(6, 10)));
        assert_eq!(h.undoable(), 0);
    }

    #[test]
    fn over_the_budget_with_nothing_older_the_stage_to_do_again_is_the_one_kept() {
        let mut h = History::with_budget(100);
        h.applied(Stage(0, 60));
        h.applied(Stage(1, 30));
        assert_eq!(h.undo(Some(Stage(2, 60))), Some((Stage(1, 30), undone(1))));
        assert_eq!((h.undoable(), h.redoable(), h.bytes()), (0, 1, 60));
        // Two to redo over the budget: the furthest goes, and is told.
        let mut h = History::with_budget(100);
        h.applied(Stage(0, 10));
        h.applied(Stage(1, 10));
        h.undo(Some(Stage(2, 60)));
        assert_eq!(
            h.undo(Some(Stage(1, 60))),
            Some((Stage(0, 10), Dropped { undo: 0, redo: 1 }))
        );
        assert_eq!((h.redoable(), h.dropped()), (1, 1));
        assert_eq!(h.redo(None).map(|u| u.0), Some(Stage(1, 60)));
    }

    #[test]
    fn what_is_said_when_stages_go() {
        assert_eq!(NONE.note(MOST_BYTES), "");
        assert_eq!(
            undone(2).note(MOST_BYTES),
            "; the oldest 2 Apply(s) can no longer be taken back (the undo history keeps 256 MB of stages)"
        );
        assert_eq!(
            Dropped { undo: 1, redo: 3 }.note(64 << 20),
            "; the oldest 1 Apply(s) can no longer be taken back; 3 Apply(s) taken back can no longer be done again (the undo history keeps 64 MB of stages)"
        );
    }
}
