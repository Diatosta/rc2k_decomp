//! The document's undo and redo: steps of entry changes, each reversible exactly.

use super::Entry;
use rc2k_program::editor::entry::Phase;

/// What a change costs in the history besides its payloads' bytes.
const CHANGE_OVERHEAD_BYTES: usize = 32;

/// One change to the list of entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// An entry inserted at an index.
    Added { index: usize, entry: Entry },
    /// The entry at an index taken out.
    Removed { index: usize, entry: Entry },
    /// An entry's payload replaced.
    Replaced {
        id: u32,
        before: Vec<u8>,
        after: Vec<u8>,
    },
    /// An entry taken from one index and put at another (the index it has in the end).
    Moved { id: u32, from: usize, to: usize },
}

impl Change {
    /// The change that undoes this one.
    pub(super) fn inverse(&self) -> Change {
        match self {
            Change::Added { index, entry } => Change::Removed {
                index: *index,
                entry: entry.clone(),
            },
            Change::Removed { index, entry } => Change::Added {
                index: *index,
                entry: entry.clone(),
            },
            Change::Replaced { id, before, after } => Change::Replaced {
                id: *id,
                before: after.clone(),
                after: before.clone(),
            },
            Change::Moved { id, from, to } => Change::Moved {
                id: *id,
                from: *to,
                to: *from,
            },
        }
    }

    fn bytes(&self) -> usize {
        CHANGE_OVERHEAD_BYTES
            + match self {
                Change::Added { entry, .. } | Change::Removed { entry, .. } => entry.payload.len(),
                Change::Replaced { before, after, .. } => before.len() + after.len(),
                Change::Moved { .. } => 0,
            }
    }
}

/// Which phases a set of changes touched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub before_build: bool,
    pub after_build: bool,
}

impl Touched {
    pub(super) fn add(&mut self, phase: Phase) {
        match phase {
            Phase::BeforeBuild => self.before_build = true,
            Phase::AfterBuild => self.after_build = true,
        }
    }

    pub(super) fn merge(&mut self, other: Touched) {
        self.before_build |= other.before_build;
        self.after_build |= other.after_build;
    }

    pub fn any(self) -> bool {
        self.before_build || self.after_build
    }
}

/// One step of undo: changes made together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Step {
    /// The step's number: never twice in a document, larger the later it was made.
    pub(super) serial: u64,
    pub(super) label: String,
    pub(super) changes: Vec<Change>,
    /// The documents (by index) it changed.
    pub(super) documents: Vec<usize>,
    pub(super) touched: Touched,
}

impl Step {
    pub(super) fn bytes(&self) -> usize {
        self.changes.iter().map(Change::bytes).sum()
    }

    pub(super) fn touches(&self, document: usize) -> bool {
        self.documents.contains(&document)
    }
}
