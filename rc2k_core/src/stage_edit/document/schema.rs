//! What a document's entries may be: the kinds of a mode, and the check of a payload against its
//! kind.

use crate::stage_edit::EditError;
use rc2k_program::editor::entry::{EntryKind, Phase};
use rc2k_program::editor::mode::ModeSpec;

/// What the course has that an entry may name.
pub trait CourseFacts {
    /// Whether the course has a face of this number.
    fn has_face(&self, face: u32) -> bool;
}

/// A course of this many faces, numbered from 0.
impl CourseFacts for u32 {
    fn has_face(&self, face: u32) -> bool {
        face < *self
    }
}

/// A document of a mode: its name and the most bytes of its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentInfo {
    pub name: String,
    pub max_bytes: u32,
}

/// The entry kinds and documents of one mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    kinds: Vec<EntryKind>,
    documents: Vec<DocumentInfo>,
}

impl Schema {
    /// The schema of a mode (which `programs::editor::registration::check_mode` has accepted).
    /// Refused: a kind twice, or of a document the mode has not.
    pub fn from_mode(mode: &ModeSpec) -> Result<Schema, EditError> {
        let documents: Vec<DocumentInfo> = mode
            .documents
            .iter()
            .map(|d| DocumentInfo {
                name: d.name.clone(),
                max_bytes: d.max_bytes,
            })
            .collect();
        for (n, kind) in mode.kinds.iter().enumerate() {
            if mode.kinds[..n].iter().any(|k| k.id == kind.id) {
                return Err(EditError::new(format!(
                    "the kind {} is twice in the mode",
                    kind.id
                )));
            }
            if !documents.iter().any(|d| d.name == kind.document) {
                return Err(EditError::new(format!(
                    "the kind {} is of the document {:?}, which the mode has not",
                    kind.name, kind.document
                )));
            }
        }
        Ok(Schema {
            kinds: mode.kinds.clone(),
            documents,
        })
    }

    pub fn kind(&self, id: u16) -> Option<&EntryKind> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// The position of a document by name.
    pub fn document_index(&self, name: &str) -> Option<usize> {
        self.documents.iter().position(|d| d.name == name)
    }

    /// The position of the document an entry kind is kept in.
    pub fn document_of(&self, kind: u16) -> Option<usize> {
        self.document_index(&self.kind(kind)?.document)
    }

    pub fn phase_of(&self, kind: u16) -> Option<Phase> {
        self.kind(kind).map(|k| k.phase)
    }
}
