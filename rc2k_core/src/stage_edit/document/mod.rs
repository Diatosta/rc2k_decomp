//! The document of an editor mode: the entries a mod's file holds, kept by the game, not by the
//! mod's program. Entries have a kind, an id the game gives and a payload checked against the
//! kind's fields (`schema`); the program changes them only by ops (`apply`), each group of ops one
//! step of undo and redo (`history`). The document counts its changes (to rebuild what depends on
//! them), knows which of its files differ from what was saved, and checks that a file written from
//! the entries reads back as the same entries (`round_trip`).
//!
//! Where a saved document lives is a parameter (`Home`): the mod's own folder for its author, the
//! mod's store for a player. The document itself does not touch a file.

mod apply;
mod history;
pub mod round_trip;
pub mod schema;
pub mod text;
pub mod view;

pub use apply::Applied;
pub use history::Touched;
pub use schema::{CourseFacts, DocumentInfo, Schema};

use super::EditError;
use history::{Change, Step};
use rc2k_program::editor::entry::Phase;
use rc2k_program::editor::ops::ParsedEntry;
use rc2k_program::limits::{
    MAX_DOCUMENT_BYTES, MAX_DOCUMENT_ENTRIES, MAX_DOCUMENT_HISTORY, MAX_DOCUMENT_HISTORY_BYTES,
};

/// An entry of the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Given by the document, never twice in it, never reused.
    pub id: u32,
    pub kind: u16,
    /// A payload in the canonical form (`Schema::validate`).
    pub payload: Vec<u8>,
}

/// Where a saved document is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// The folder of the mod being edited (its author's case).
    ModFolder,
    /// The mod's store of the player's data.
    Store,
}

/// What undo or redo did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stepped {
    /// The step's label.
    pub label: String,
    pub touched: Touched,
}

/// The state a file was saved in, per document.
#[derive(Clone, Copy, Debug)]
enum Saved {
    /// The state after the step of this serial (`base` for none).
    At(u64),
    /// A state the history no longer reaches.
    Lost,
}

/// The entries of a mode's documents with their history.
#[derive(Clone, Debug)]
pub struct Document {
    schema: Schema,
    home: Home,
    entries: Vec<Entry>,
    next_id: u32,
    payload_bytes: usize,
    undo: Vec<Step>,
    redo: Vec<Step>,
    next_serial: u64,
    /// The serial of the state with no step to undo.
    base: u64,
    saved: Vec<Saved>,
    revision: u64,
    phase_revisions: [u64; 2],
}

fn phase_index(phase: Phase) -> usize {
    match phase {
        Phase::BeforeBuild => 0,
        Phase::AfterBuild => 1,
    }
}

impl Document {
    /// An empty document of a mode's schema, saved in `home`.
    pub fn new(schema: Schema, home: Home) -> Document {
        let saved = vec![Saved::At(0); schema.documents().len()];
        Document {
            schema,
            home,
            entries: Vec::new(),
            next_id: 1,
            payload_bytes: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            next_serial: 1,
            base: 0,
            saved,
            revision: 0,
            phase_revisions: [0; 2],
        }
    }

    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    pub fn home(&self) -> Home {
        self.home
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entry(&self, id: u32) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// The entries kept in a document, in order.
    pub fn entries_of<'a>(&'a self, document: &str) -> impl Iterator<Item = &'a Entry> + 'a {
        let index = self.schema.document_index(document);
        self.entries
            .iter()
            .filter(move |e| index.is_some() && self.schema.document_of(e.kind) == index)
    }

    /// How many changes the document has had (a rebuild is due when it moves).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// How many changes had entries of a phase.
    pub fn phase_revision(&self, phase: Phase) -> u64 {
        self.phase_revisions[phase_index(phase)]
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The labels of the steps that can be undone, oldest first.
    pub fn undo_labels(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().map(|s| s.label.as_str())
    }

    /// How many steps the history keeps, and the bytes they hold.
    pub fn history_len(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub fn history_bytes(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Step::bytes).sum()
    }

    /// The bytes of every payload.
    pub fn payload_bytes(&self) -> usize {
        self.payload_bytes
    }

    /// Replaces the entries of one document by what its file parsed to, as a clean start: the
    /// history is gone and the document is saved. Refused (nothing changes): a document the mode
    /// has not, an entry that is not of its kind (as `Schema::validate`), one of another document,
    /// more entries than the limits.
    pub fn load_document(
        &mut self,
        document: &str,
        parsed: &[ParsedEntry],
        course: &dyn CourseFacts,
    ) -> Result<(), EditError> {
        let index = self
            .schema
            .document_index(document)
            .ok_or_else(|| EditError::new(format!("the mode has no document {document:?}")))?;
        let mut loaded = Vec::with_capacity(parsed.len());
        let mut first_id = self.next_id;
        for entry in parsed {
            if self.schema.document_of(entry.kind) != Some(index) {
                return Err(EditError::new(format!(
                    "an entry of kind {} is not of the document {document:?}",
                    entry.kind
                )));
            }
            let payload = self.schema.validate(entry.kind, &entry.payload, course)?;
            let id = first_id;
            first_id = first_id
                .checked_add(1)
                .ok_or_else(|| EditError::new("the document has used every entry id"))?;
            loaded.push(Entry {
                id,
                kind: entry.kind,
                payload,
            });
        }
        let kept: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| self.schema.document_of(e.kind) != Some(index))
            .collect();
        let total = kept.len() + loaded.len();
        let bytes: usize = kept.iter().map(|e| e.payload.len()).sum::<usize>()
            + loaded.iter().map(|e| e.payload.len()).sum::<usize>();
        if total > MAX_DOCUMENT_ENTRIES || bytes > MAX_DOCUMENT_BYTES {
            return Err(EditError::new(format!(
                "the document would have {total} entries of {bytes} bytes, more than the limits"
            )));
        }
        self.check_counts(&loaded)?;
        let mut entries: Vec<Entry> = kept.into_iter().cloned().collect();
        entries.extend(loaded);
        self.entries = entries;
        self.next_id = first_id;
        self.payload_bytes = bytes;
        self.undo.clear();
        self.redo.clear();
        self.base = self.next_serial;
        self.next_serial += 1;
        self.saved = vec![Saved::At(self.base); self.schema.documents().len()];
        self.bump(Touched {
            before_build: true,
            after_build: true,
        });
        Ok(())
    }

    /// Whether the entries loaded keep every kind within its own most.
    fn check_counts(&self, loaded: &[Entry]) -> Result<(), EditError> {
        for kind in self.schema.kinds() {
            let n = loaded.iter().filter(|e| e.kind == kind.id).count();
            if n > kind.max_entries as usize {
                return Err(EditError::new(format!(
                    "the document has {n} entries of {}, more than the {} allowed",
                    kind.name, kind.max_entries
                )));
            }
        }
        Ok(())
    }

    fn bump(&mut self, touched: Touched) {
        self.revision += 1;
        if touched.before_build {
            self.phase_revisions[0] += 1;
        }
        if touched.after_build {
            self.phase_revisions[1] += 1;
        }
    }

    /// The serial of the state the entries are in.
    fn state(&self) -> u64 {
        self.undo.last().map_or(self.base, |s| s.serial)
    }

    /// Whether a document's file differs from what was last saved (or loaded).
    pub fn is_dirty(&self, document: &str) -> bool {
        let Some(index) = self.schema.document_index(document) else {
            return false;
        };
        let Saved::At(saved) = self.saved[index] else {
            return true;
        };
        let state = self.state();
        let reachable = saved == self.base
            || self
                .undo
                .iter()
                .chain(&self.redo)
                .any(|s| s.serial == saved);
        if !reachable {
            return true;
        }
        if saved < state {
            self.undo
                .iter()
                .any(|s| s.serial > saved && s.touches(index))
        } else {
            self.redo
                .iter()
                .any(|s| s.serial > state && s.serial <= saved && s.touches(index))
        }
    }

    /// Whether any document differs from what was saved.
    pub fn is_any_dirty(&self) -> bool {
        self.schema
            .documents()
            .iter()
            .any(|d| self.is_dirty(&d.name))
    }

    /// Notes that a document was saved as it is now. Refused: a document the mode has not.
    pub fn mark_saved(&mut self, document: &str) -> Result<(), EditError> {
        let index = self
            .schema
            .document_index(document)
            .ok_or_else(|| EditError::new(format!("the mode has no document {document:?}")))?;
        self.saved[index] = Saved::At(self.state());
        Ok(())
    }

    /// Undoes the last step. `None`: there is none.
    pub fn undo(&mut self) -> Option<Stepped> {
        let step = self.undo.pop()?;
        for change in step.changes.iter().rev() {
            self.apply_change(&change.inverse());
        }
        let stepped = Stepped {
            label: step.label.clone(),
            touched: step.touched,
        };
        self.redo.push(step);
        self.bump(stepped.touched);
        Some(stepped)
    }

    /// Does the last undone step again. `None`: there is none.
    pub fn redo(&mut self) -> Option<Stepped> {
        let step = self.redo.pop()?;
        for change in &step.changes {
            self.apply_change(change);
        }
        let stepped = Stepped {
            label: step.label.clone(),
            touched: step.touched,
        };
        self.undo.push(step);
        self.bump(stepped.touched);
        Some(stepped)
    }

    /// Puts a change into effect. The changes come from this document's own steps, so an index or
    /// an id that does not fit is a fault of the document, not of any input.
    fn apply_change(&mut self, change: &Change) {
        match change {
            Change::Added { index, entry } => {
                self.payload_bytes += entry.payload.len();
                self.entries.insert(*index, entry.clone());
            }
            Change::Removed { index, entry } => {
                let gone = self.entries.remove(*index);
                debug_assert_eq!(gone.id, entry.id);
                self.payload_bytes -= gone.payload.len();
            }
            Change::Replaced { id, before, after } => {
                let entry = self
                    .entries
                    .iter_mut()
                    .find(|e| e.id == *id)
                    .expect("a step names entries the document has");
                debug_assert_eq!(&entry.payload, before);
                self.payload_bytes = self.payload_bytes - before.len() + after.len();
                entry.payload.clone_from(after);
            }
            Change::Moved { id, from, to } => {
                let entry = self.entries.remove(*from);
                debug_assert_eq!(entry.id, *id);
                self.entries.insert(*to, entry);
            }
        }
    }

    /// Keeps the history inside its limits: the oldest steps go first.
    fn trim_history(&mut self) {
        let mut bytes = self.history_bytes();
        while !self.undo.is_empty()
            && (self.undo.len() > MAX_DOCUMENT_HISTORY || bytes > MAX_DOCUMENT_HISTORY_BYTES)
        {
            let dropped = self.undo.remove(0);
            bytes -= dropped.bytes();
            self.base = dropped.serial;
        }
        let base = self.base;
        for saved in &mut self.saved {
            if matches!(saved, Saved::At(s) if *s < base) {
                *saved = Saved::Lost;
            }
        }
    }
}

#[cfg(test)]
mod tests;
