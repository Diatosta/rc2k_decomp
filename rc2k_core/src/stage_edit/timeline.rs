//! One undo and redo order for the editor's histories: the stage's own edits (the `Session`), the
//! mod's document, the sections, the object properties, the road line's Apply and the pace notes.
//! Each step is noted as it is made, undo takes back the newest of them whatever kind it is and redo
//! does it again, so the player sees one timeline, not several. A step may be *tied* to the one made
//! before it (the pace notes following their road at an Apply): undo and redo take both at once.

/// Whose step it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The stage's edit list (`session::Session`).
    Stage,
    /// The mod's document (`document::Document`).
    Document,
    /// The stage's sections (`sections::SectionsDoc`).
    Sections,
    /// The properties of an added model's kind.
    Props,
    /// The road line's Apply (the stage is made again from the lines).
    Apply,
    /// The stage's pace notes (`pace_doc::PaceDoc`).
    PaceNotes,
}

/// How many kinds of step there are.
const OWNERS: usize = 6;

impl Owner {
    fn index(self) -> usize {
        match self {
            Owner::Stage => 0,
            Owner::Document => 1,
            Owner::Sections => 2,
            Owner::Props => 3,
            Owner::Apply => 4,
            Owner::PaceNotes => 5,
        }
    }
}

/// A step: whose it is, and whether it is tied to the step made before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Step {
    owner: Owner,
    tied: bool,
}

/// The newest steps first to be undone; redo has the ones undone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timeline {
    done: Vec<Step>,
    undone: Vec<Step>,
    /// How many steps each history had when last looked at (see `see`).
    seen: [usize; OWNERS],
}

/// The most steps kept (the histories themselves keep fewer or as many).
const MOST: usize = 4096;

impl Timeline {
    /// A step of `owner` was made: redo is gone.
    pub fn made(&mut self, owner: Owner) {
        self.undone.clear();
        self.done.push(Step { owner, tied: false });
        if self.done.len() > MOST {
            self.done.remove(0);
            if let Some(first) = self.done.first_mut() {
                first.tied = false;
            }
        }
    }

    /// The newest step was made together with the one before it: undo and redo take both.
    pub fn tie_newest(&mut self) {
        if self.done.len() >= 2
            && let Some(newest) = self.done.last_mut()
        {
            newest.tied = true;
        }
    }

    /// Whether the step undo took back last is tied to the one before it (to be taken back too).
    pub fn undone_tied(&self) -> bool {
        self.undone.last().is_some_and(|s| s.tied)
    }

    /// Whether the step redo would do next is tied to the one it did last (to be done too).
    pub fn next_redo_tied(&self) -> bool {
        self.undone.last().is_some_and(|s| s.tied)
    }

    /// The owners of the steps undo would take back at once: the newest, and those it is tied to.
    pub fn undo_chain(&self) -> Vec<Owner> {
        let mut chain = Vec::new();
        for step in self.done.iter().rev() {
            chain.push(step.owner);
            if !step.tied {
                break;
            }
        }
        chain
    }

    /// The owners of the steps redo would do at once.
    pub fn redo_chain(&self) -> Vec<Owner> {
        let mut chain = Vec::new();
        for (k, step) in self.undone.iter().rev().enumerate() {
            if k > 0 && !step.tied {
                break;
            }
            chain.push(step.owner);
        }
        chain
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
        if self.done[from..].iter().all(|s| s.owner == owner) {
            self.done.truncate(from + 1);
        }
    }

    /// Every step of `owner` is forgotten (its history was started again).
    pub fn forget(&mut self, owner: Owner) {
        // A step tied to one forgotten stands alone. The undone steps are in the reverse order.
        let keep = |steps: &mut Vec<Step>, reversed: bool| {
            if reversed {
                steps.reverse();
            }
            let mut gone_before = false;
            steps.retain_mut(|s| {
                let gone = s.owner == owner;
                if !gone && gone_before {
                    s.tied = false;
                }
                gone_before = gone;
                !gone
            });
            if reversed {
                steps.reverse();
            }
        };
        keep(&mut self.done, false);
        keep(&mut self.undone, true);
        self.seen[owner.index()] = 0;
    }

    /// The history of `owner` has `depth` steps that can be undone now. Steps it gained since the
    /// last look were made (in the order the owners are looked at); a history that is shorter
    /// without an undo of the timeline's was started again, and its steps are forgotten.
    pub fn see(&mut self, owner: Owner, depth: usize) {
        let seen = self.seen[owner.index()];
        if depth > seen {
            self.made_many(owner, depth - seen);
        } else if depth < seen {
            self.forget(owner);
        }
        self.seen[owner.index()] = depth;
    }

    /// The history of `owner` has `depth` steps after the timeline itself undid or did again one
    /// of them: nothing is made or forgotten by it.
    pub fn settle(&mut self, owner: Owner, depth: usize) {
        self.seen[owner.index()] = depth;
    }

    /// Whose step is undone next; it moves to redo.
    pub fn undo(&mut self) -> Option<Owner> {
        let step = self.done.pop()?;
        self.undone.push(step);
        Some(step.owner)
    }

    /// Whose step is done again next; it moves back to undo.
    pub fn redo(&mut self) -> Option<Owner> {
        let step = self.undone.pop()?;
        self.done.push(step);
        Some(step.owner)
    }

    /// Whether a step of `owner` is among those redo can do again.
    pub fn can_redo_of(&self, owner: Owner) -> bool {
        self.undone.iter().any(|s| s.owner == owner)
    }

    /// Whose step undo would take back.
    pub fn next_undo(&self) -> Option<Owner> {
        self.done.last().map(|s| s.owner)
    }

    /// Whose step redo would do again.
    pub fn next_redo(&self) -> Option<Owner> {
        self.undone.last().map(|s| s.owner)
    }

    /// Both histories are gone (the document was loaded, or the stage began again).
    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
        self.seen = [0; OWNERS];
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
        assert!(t.can_redo_of(Owner::Stage) && !t.can_redo_of(Owner::Apply));
        t.made(Owner::Document);
        assert_eq!(t.next_redo(), None);
        assert!(!t.can_redo_of(Owner::Stage));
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

    #[test]
    fn the_stage_steps_before_an_apply_are_kept_and_undone_after_it() {
        // Two edits, then an Apply: the stage's history starts again on the new course (settled at
        // 0, not forgotten), and an edit is made on it.
        let mut t = Timeline::default();
        t.see(Owner::Stage, 2);
        t.made(Owner::Apply);
        t.settle(Owner::Stage, 0);
        t.see(Owner::Stage, 0);
        t.see(Owner::Stage, 1);
        assert_eq!(t.undo(), Some(Owner::Stage));
        t.settle(Owner::Stage, 0);
        // The Apply taken back gives the stage its history as it was: two steps.
        assert_eq!(t.undo(), Some(Owner::Apply));
        t.settle(Owner::Stage, 2);
        t.see(Owner::Stage, 2);
        assert_eq!(t.undo(), Some(Owner::Stage));
        assert_eq!(t.undo(), Some(Owner::Stage));
        assert_eq!(t.undo(), None);
        // Redo goes through them all in order, the Apply among them.
        let redone: Vec<Owner> = std::iter::from_fn(|| t.redo()).collect();
        assert_eq!(
            redone,
            [Owner::Stage, Owner::Stage, Owner::Apply, Owner::Stage]
        );
    }

    #[test]
    fn edits_of_every_kind_undo_in_reverse_and_redo_in_order() {
        // The depths are what each history reports; the timeline takes the steps from them.
        let mut t = Timeline::default();
        let (mut stage, mut sections, mut props) = (0, 0, 0);
        let mut made: Vec<Owner> = Vec::new();
        let script = [
            Owner::Stage,
            Owner::Sections,
            Owner::Props,
            Owner::Stage,
            Owner::Document,
            Owner::Props,
            Owner::Sections,
            Owner::Apply,
            Owner::Stage,
        ];
        for owner in script {
            match owner {
                Owner::Stage => stage += 1,
                Owner::Sections => sections += 1,
                Owner::Props => props += 1,
                Owner::Document => t.made(Owner::Document),
                Owner::Apply | Owner::PaceNotes => t.made(owner),
            }
            t.see(Owner::Stage, stage);
            t.see(Owner::Sections, sections);
            t.see(Owner::Props, props);
            made.push(owner);
        }
        let mut back = Vec::new();
        while let Some(owner) = t.undo() {
            back.push(owner);
        }
        made.reverse();
        assert_eq!(back, made);
        let mut again = Vec::new();
        while let Some(owner) = t.redo() {
            again.push(owner);
        }
        made.reverse();
        assert_eq!(again, made);
    }

    #[test]
    fn a_history_that_began_again_loses_its_steps_and_a_settled_one_loses_none() {
        let mut t = Timeline::default();
        t.see(Owner::Sections, 2);
        t.see(Owner::Stage, 1);
        // The sections were loaded again: their steps are gone, the stage's stay.
        t.see(Owner::Sections, 0);
        assert_eq!(t.undo(), Some(Owner::Stage));
        assert_eq!(t.undo(), None);
        // The timeline's own undo lowers the depth: settled, not forgotten.
        let mut t = Timeline::default();
        t.see(Owner::Props, 2);
        assert_eq!(t.undo(), Some(Owner::Props));
        t.settle(Owner::Props, 1);
        t.see(Owner::Props, 1);
        assert_eq!(t.next_redo(), Some(Owner::Props));
        assert_eq!(t.next_undo(), Some(Owner::Props));
        // A step made after the undo ends redo.
        t.see(Owner::Props, 2);
        assert_eq!(t.next_redo(), None);
    }

    #[test]
    fn a_tied_step_is_undone_and_done_again_with_the_one_before_it() {
        let mut t = Timeline::default();
        t.made(Owner::Stage);
        t.made(Owner::Apply);
        t.made(Owner::PaceNotes);
        t.tie_newest();
        assert_eq!(t.undo_chain(), [Owner::PaceNotes, Owner::Apply]);
        assert_eq!(t.undo(), Some(Owner::PaceNotes));
        assert!(t.undone_tied());
        assert_eq!(t.undo(), Some(Owner::Apply));
        assert!(!t.undone_tied());
        assert_eq!(t.redo_chain(), [Owner::Apply, Owner::PaceNotes]);
        assert_eq!(t.redo(), Some(Owner::Apply));
        assert!(t.next_redo_tied());
        assert_eq!(t.redo(), Some(Owner::PaceNotes));
        assert!(!t.next_redo_tied());
        assert_eq!(t.undo_chain(), [Owner::PaceNotes, Owner::Apply]);
        // The first step is tied to nothing.
        let mut t = Timeline::default();
        t.made(Owner::PaceNotes);
        t.tie_newest();
        assert_eq!(t.undo_chain(), [Owner::PaceNotes]);
    }

    #[test]
    fn a_step_tied_to_one_forgotten_stands_alone() {
        let mut t = Timeline::default();
        t.made(Owner::PaceNotes);
        t.made(Owner::Stage);
        t.made(Owner::PaceNotes);
        t.tie_newest();
        t.forget(Owner::Stage);
        assert_eq!(t.undo_chain(), [Owner::PaceNotes]);
        // The same among the steps undone.
        let mut t = Timeline::default();
        t.made(Owner::Sections);
        t.made(Owner::Stage);
        t.made(Owner::PaceNotes);
        t.tie_newest();
        t.undo();
        t.undo();
        t.undo();
        t.forget(Owner::Stage);
        assert_eq!(t.redo(), Some(Owner::Sections));
        assert_eq!(t.redo_chain(), [Owner::PaceNotes]);
        assert!(!t.next_redo_tied());
    }
}
