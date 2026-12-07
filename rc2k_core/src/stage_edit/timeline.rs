//! One undo and redo order for a mode that has two histories: the stage's own edits (the
//! `Session`) and the mod's document. Each step is noted as it is made, undo takes back the newest
//! of the two and redo does it again, so the player sees one timeline, not two.

/// Whose step it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The stage's edit list (`session::Session`).
    Stage,
    /// The mod's document (`document::Document`).
    Document,
}

/// The newest steps first to be undone; redo has the ones undone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timeline {
    done: Vec<Owner>,
    undone: Vec<Owner>,
}

/// The most steps kept (the histories themselves keep fewer or as many).
const MOST: usize = 4096;

impl Timeline {
    /// A step of `owner` was made: redo is gone.
    pub fn made(&mut self, owner: Owner) {
        self.undone.clear();
        self.done.push(owner);
        if self.done.len() > MOST {
            self.done.remove(0);
        }
    }

    /// `count` steps of `owner` were made.
    pub fn made_many(&mut self, owner: Owner, count: usize) {
        for _ in 0..count {
            self.made(owner);
        }
    }

    /// The newest `count` steps, all of `owner`, were joined into one step (a document's
    /// `join_since`). Nothing changes when the newest steps are not all of `owner`.
    pub fn joined(&mut self, owner: Owner, count: usize) {
        if count < 2 || self.done.len() < count {
            return;
        }
        let from = self.done.len() - count;
        if self.done[from..].iter().all(|&o| o == owner) {
            self.done.truncate(from + 1);
        }
    }

    /// Every step of `owner` is forgotten (its history was started again).
    pub fn forget(&mut self, owner: Owner) {
        self.done.retain(|&o| o != owner);
        self.undone.retain(|&o| o != owner);
    }

    /// Whose step is undone next; it moves to redo.
    pub fn undo(&mut self) -> Option<Owner> {
        let owner = self.done.pop()?;
        self.undone.push(owner);
        Some(owner)
    }

    /// Whose step is done again next; it moves back to undo.
    pub fn redo(&mut self) -> Option<Owner> {
        let owner = self.undone.pop()?;
        self.done.push(owner);
        Some(owner)
    }

    /// Whose step undo would take back.
    pub fn next_undo(&self) -> Option<Owner> {
        self.done.last().copied()
    }

    /// Whose step redo would do again.
    pub fn next_redo(&self) -> Option<Owner> {
        self.undone.last().copied()
    }

    /// Both histories are gone (the document was loaded, or the stage began again).
    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_follow_the_order_the_steps_were_made_in() {
        let mut t = Timeline::default();
        t.made(Owner::Stage);
        t.made(Owner::Document);
        t.made_many(Owner::Document, 2);
        assert_eq!(t.next_undo(), Some(Owner::Document));
        assert_eq!(t.undo(), Some(Owner::Document));
        assert_eq!(t.undo(), Some(Owner::Document));
        assert_eq!(t.undo(), Some(Owner::Document));
        assert_eq!(t.undo(), Some(Owner::Stage));
        assert_eq!(t.undo(), None);
        assert_eq!(t.redo(), Some(Owner::Stage));
        assert_eq!(t.next_redo(), Some(Owner::Document));
        assert_eq!(t.redo(), Some(Owner::Document));
    }

    #[test]
    fn a_new_step_ends_redo() {
        let mut t = Timeline::default();
        t.made(Owner::Stage);
        t.undo();
        assert_eq!(t.next_redo(), Some(Owner::Stage));
        t.made(Owner::Document);
        assert_eq!(t.next_redo(), None);
        assert_eq!(t.redo(), None);
        t.clear();
        assert_eq!(t.next_undo(), None);
    }

    #[test]
    fn the_oldest_steps_go_past_the_most() {
        let mut t = Timeline::default();
        t.made(Owner::Stage);
        t.made_many(Owner::Document, MOST);
        let mut stage = 0;
        while let Some(owner) = t.undo() {
            stage += usize::from(owner == Owner::Stage);
        }
        assert_eq!(stage, 0);
    }

    #[test]
    fn joined_steps_are_one_and_forgotten_ones_are_gone() {
        let mut t = Timeline::default();
        t.made(Owner::Stage);
        t.made_many(Owner::Document, 3);
        t.joined(Owner::Document, 3);
        assert_eq!(t.undo(), Some(Owner::Document));
        assert_eq!(t.undo(), Some(Owner::Stage));
        assert_eq!(t.undo(), None);
        // Steps of another owner among the newest are not joined.
        let mut t = Timeline::default();
        t.made(Owner::Stage);
        t.made(Owner::Document);
        t.joined(Owner::Document, 2);
        assert_eq!(t.undo(), Some(Owner::Document));
        assert_eq!(t.undo(), Some(Owner::Stage));
        let mut t = Timeline::default();
        t.made_many(Owner::Stage, 2);
        t.made(Owner::Document);
        t.forget(Owner::Stage);
        assert_eq!(t.undo(), Some(Owner::Document));
        assert_eq!(t.undo(), None);
    }
}
