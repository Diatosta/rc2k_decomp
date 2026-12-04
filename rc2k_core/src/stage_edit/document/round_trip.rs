//! The check before a document is saved: the text the mod's `write` makes from the entries must
//! read back, by the mod's `parse`, as the same entries. A mod whose codec loses or changes an
//! entry cannot damage the file: the save is refused and the old file stays.

use super::{Document, Entry};
use crate::stage_edit::EditError;
use rc2k_program::editor::ops::ParsedEntry;

/// The entries of a document as the codec takes them: kind and payload, in order.
pub fn parsed_of(entries: &[&Entry]) -> Vec<ParsedEntry> {
    entries
        .iter()
        .map(|e| ParsedEntry {
            kind: e.kind,
            payload: e.payload.clone(),
        })
        .collect()
}

impl Document {
    /// Makes the text of a document with the mod's `write`, reads it back with the mod's `parse`
    /// and returns the text when the entries are the same ones, in the same order (payloads
    /// compared in the canonical form, so a field order the parse chose does not matter).
    /// Refused: a document the mode has not, a text over the document's limit, an error of
    /// either function, a difference (the first one is told).
    pub fn checked_text(
        &self,
        document: &str,
        write: impl FnOnce(&[ParsedEntry]) -> Result<String, EditError>,
        parse: impl FnOnce(&str) -> Result<Vec<ParsedEntry>, EditError>,
        course: &dyn super::CourseFacts,
    ) -> Result<String, EditError> {
        let index = self
            .schema
            .document_index(document)
            .ok_or_else(|| EditError::new(format!("the mode has no document {document:?}")))?;
        let entries: Vec<&Entry> = self.entries_of(document).collect();
        let before = parsed_of(&entries);
        let text = write(&before)?;
        let limit = self.schema.documents()[index].max_bytes as usize;
        if text.len() > limit {
            return Err(EditError::new(format!(
                "the document {document} would be {} bytes, more than the {limit} allowed",
                text.len()
            )));
        }
        if text.contains('\0') {
            return Err(EditError::new(format!(
                "the document {document} would have a NUL in it"
            )));
        }
        let mut after = parse(&text)?;
        for entry in &mut after {
            if self.schema.document_of(entry.kind) != Some(index) {
                return Err(EditError::new(format!(
                    "reading the document {document} back gives an entry of kind {}, which is of another document",
                    entry.kind
                )));
            }
            entry.payload = self.schema.validate(entry.kind, &entry.payload, course)?;
        }
        if after.len() != before.len() {
            return Err(EditError::new(format!(
                "reading the document {document} back gives {} entries, not {}",
                after.len(),
                before.len()
            )));
        }
        if let Some(n) = before.iter().zip(&after).position(|(a, b)| a != b) {
            return Err(EditError::new(format!(
                "reading the document {document} back changes its entry {}",
                n + 1
            )));
        }
        Ok(text)
    }
}
