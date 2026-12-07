//! Applying a program's ops to the document: every op is checked again as it is applied, against
//! the document and the course as they are then, and a call's ops are all applied or none are.

use super::history::{Change, Step, Touched};
use super::{CourseFacts, Document, Entry};
use crate::stage_edit::EditError;
use rc2k_program::editor::ops::{Op, Selection};
use rc2k_program::limits::{MAX_DOCUMENT_BYTES, MAX_DOCUMENT_ENTRIES, MAX_EDITOR_OPS};

/// What a call's ops did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The ids of the entries the call added, in order.
    pub added: Vec<u32>,
    /// The steps of undo it made.
    pub steps: usize,
    /// The ops that do not change the document (a selection, a status line, a popup, faces to
    /// hide), checked, in order: the editor carries them out.
    pub effects: Vec<Op>,
    /// The phases of the entries it changed.
    pub touched: Touched,
}

/// The changes of the step being made.
#[derive(Default)]
struct Pending {
    changes: Vec<Change>,
    documents: Vec<usize>,
    touched: Touched,
}

impl Pending {
    fn finish(self, label: &str) -> Option<Step> {
        (!self.changes.is_empty()).then(|| Step {
            serial: 0,
            label: label.to_owned(),
            changes: self.changes,
            documents: self.documents,
            touched: self.touched,
        })
    }
}

fn op_name(op: &Op) -> &'static str {
    match op {
        Op::Add { .. } => "add an entry",
        Op::Replace { .. } => "change an entry",
        Op::Remove { .. } => "remove an entry",
        Op::Move { .. } => "move an entry",
        _ => "edit",
    }
}

impl Document {
    /// Applies the ops a handler returned for one call. All or nothing: a refused op (one that
    /// names an entry, a face or a kind that is not there, a payload that is not of its kind, a
    /// limit passed, a group in a group) undoes the ops before it and the document is as it was.
    /// An op that changes the document is one step of undo, a group one step for all its ops.
    pub fn apply_ops(
        &mut self,
        ops: &[Op],
        course: &dyn CourseFacts,
    ) -> Result<Applied, EditError> {
        let weight: usize = ops.iter().map(Op::weight).sum();
        if weight > MAX_EDITOR_OPS {
            return Err(EditError::new(format!(
                "{weight} ops in one call, more than the {MAX_EDITOR_OPS} allowed"
            )));
        }
        let next_id = self.next_id;
        let mut steps: Vec<Step> = Vec::new();
        let mut applied = Applied {
            added: Vec::new(),
            steps: 0,
            effects: Vec::new(),
            touched: Touched::default(),
        };
        if let Err(e) = self.apply_each(ops, course, &mut steps, &mut applied) {
            for change in steps.iter().rev().flat_map(|s| s.changes.iter().rev()) {
                self.apply_change(&change.inverse());
            }
            self.next_id = next_id;
            return Err(e);
        }
        applied.steps = steps.len();
        if steps.is_empty() {
            return Ok(applied);
        }
        for mut step in steps {
            step.serial = self.next_serial;
            self.next_serial += 1;
            applied.touched.merge(step.touched);
            self.undo.push(step);
        }
        self.redo.clear();
        self.bump(applied.touched);
        self.trim_history();
        Ok(applied)
    }

    /// The serial the next step will have: a mark for `join_since`.
    pub fn next_serial(&self) -> u64 {
        self.next_serial
    }

    /// The steps made since `mark` (a `next_serial`) made one step of undo, labelled `label`: what a
    /// tool that tells its edit in several calls leaves, so that one undo takes all of it back.
    /// Returns how many steps were joined (steps no longer in the history are not counted).
    pub fn join_since(&mut self, mark: u64, label: &str) -> usize {
        let from = self
            .undo
            .iter()
            .rposition(|step| step.serial < mark)
            .map_or(0, |at| at + 1);
        let tail = self.undo.split_off(from);
        let count = tail.len();
        let mut joined: Option<Step> = None;
        for step in tail {
            match joined.as_mut() {
                None => joined = Some(step),
                Some(whole) => {
                    whole.serial = step.serial;
                    whole.changes.extend(step.changes);
                    for document in step.documents {
                        if !whole.documents.contains(&document) {
                            whole.documents.push(document);
                        }
                    }
                    whole.touched.merge(step.touched);
                }
            }
        }
        if let Some(mut whole) = joined {
            if count > 1 {
                label.clone_into(&mut whole.label);
            }
            self.undo.push(whole);
        }
        count
    }

    fn apply_each(
        &mut self,
        ops: &[Op],
        course: &dyn CourseFacts,
        steps: &mut Vec<Step>,
        applied: &mut Applied,
    ) -> Result<(), EditError> {
        for (n, op) in ops.iter().enumerate() {
            let at = |e: EditError| EditError::new(format!("op {}: {}", n + 1, e.0));
            let mut pending = Pending::default();
            let (label, result) = match op {
                Op::Group { label, ops } => (
                    label.as_str(),
                    ops.iter()
                        .try_for_each(|inner| self.apply_one(inner, course, &mut pending, applied)),
                ),
                _ => (
                    op_name(op),
                    self.apply_one(op, course, &mut pending, applied),
                ),
            };
            // Kept even when the op failed: the changes it made are rolled back with the rest.
            steps.extend(pending.finish(label));
            result.map_err(at)?;
        }
        Ok(())
    }

    /// Records a change and puts it into effect.
    fn change(&mut self, pending: &mut Pending, change: Change, kind: u16) {
        self.apply_change(&change);
        if let Some(document) = self.schema.document_of(kind)
            && !pending.documents.contains(&document)
        {
            pending.documents.push(document);
        }
        if let Some(phase) = self.schema.phase_of(kind) {
            pending.touched.add(phase);
        }
        pending.changes.push(change);
    }

    fn index_of(&self, id: u32) -> Result<usize, EditError> {
        self.entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| EditError::new(format!("there is no entry {id}")))
    }

    fn apply_one(
        &mut self,
        op: &Op,
        course: &dyn CourseFacts,
        pending: &mut Pending,
        applied: &mut Applied,
    ) -> Result<(), EditError> {
        match op {
            Op::Add { kind, payload } => {
                let payload = self.schema.validate(*kind, payload, course)?;
                let spec = self.schema.kind(*kind).expect("validate knows the kind");
                let of_kind = self.entries.iter().filter(|e| e.kind == *kind).count();
                if of_kind >= spec.max_entries as usize {
                    return Err(EditError::new(format!(
                        "the document has {of_kind} entries of {}, the most it may have",
                        spec.name
                    )));
                }
                self.check_room(payload.len(), 0, 1)?;
                let id = self.next_id;
                self.next_id = id
                    .checked_add(1)
                    .ok_or_else(|| EditError::new("the document has used every entry id"))?;
                let index = self.entries.len();
                let entry = Entry {
                    id,
                    kind: *kind,
                    payload,
                };
                self.change(pending, Change::Added { index, entry }, *kind);
                applied.added.push(id);
            }
            Op::Replace { id, payload } => {
                let index = self.index_of(*id)?;
                let kind = self.entries[index].kind;
                let payload = self.schema.validate(kind, payload, course)?;
                let before = self.entries[index].payload.clone();
                if before == payload {
                    return Ok(());
                }
                self.check_room(payload.len(), before.len(), 0)?;
                let change = Change::Replaced {
                    id: *id,
                    before,
                    after: payload,
                };
                self.change(pending, change, kind);
            }
            Op::Remove { id } => {
                let index = self.index_of(*id)?;
                let entry = self.entries[index].clone();
                let kind = entry.kind;
                self.change(pending, Change::Removed { index, entry }, kind);
            }
            Op::Move { id, position } => {
                let from = self.index_of(*id)?;
                let to = usize::try_from(*position).unwrap_or(usize::MAX);
                if to >= self.entries.len() {
                    return Err(EditError::new(format!(
                        "position {position} is not in a document of {} entries",
                        self.entries.len()
                    )));
                }
                if from != to {
                    let kind = self.entries[from].kind;
                    self.change(pending, Change::Moved { id: *id, from, to }, kind);
                }
            }
            Op::Group { .. } => return Err(EditError::new("a group holds a group")),
            Op::Select(selection) => {
                match selection {
                    Selection::Faces(faces) => self.check_faces(faces, course)?,
                    Selection::Entries(ids) => {
                        ids.iter().try_for_each(|id| self.index_of(*id).map(drop))?;
                    }
                    Selection::Places(_) => {}
                }
                applied.effects.push(op.clone());
            }
            Op::Hide { faces } => {
                self.check_faces(faces, course)?;
                applied.effects.push(op.clone());
            }
            Op::FocusCamera(_) | Op::Status { .. } | Op::Popup { .. } => {
                applied.effects.push(op.clone());
            }
        }
        Ok(())
    }

    fn check_faces(&self, faces: &[u32], course: &dyn CourseFacts) -> Result<(), EditError> {
        match faces.iter().find(|f| !course.has_face(**f)) {
            Some(face) => Err(EditError::new(format!("the course has no face {face}"))),
            None => Ok(()),
        }
    }

    /// Whether a change of `new` payload bytes in place of `old`, and `more` entries, fits.
    fn check_room(&self, new: usize, old: usize, more: usize) -> Result<(), EditError> {
        if self.entries.len() + more > MAX_DOCUMENT_ENTRIES {
            return Err(EditError::new(format!(
                "the document may not have more than {MAX_DOCUMENT_ENTRIES} entries"
            )));
        }
        if self.payload_bytes + new - old > MAX_DOCUMENT_BYTES {
            return Err(EditError::new(format!(
                "the document may not hold more than {MAX_DOCUMENT_BYTES} bytes of entries"
            )));
        }
        Ok(())
    }
}
