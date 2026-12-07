//! What a document's entries may be: the kinds of a mode, and the check of a payload against its
//! kind.

use crate::programs::interface::text::check_text;
use crate::stage_edit::EditError;
use rc2k_program::editor::entry::{
    EntryKind, FieldType, Phase, Value, decode_payload, encode_payload,
};
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::limits::MAX_ENTRY_PAYLOAD_BYTES;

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

    pub fn kinds(&self) -> &[EntryKind] {
        &self.kinds
    }

    pub fn documents(&self) -> &[DocumentInfo] {
        &self.documents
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

    /// Checks a payload against its kind and returns it in the canonical form (the kind's
    /// fields' order). Refused: no such kind, a payload too big, one that is not of the kind
    /// (`decode_payload`), a text with characters that may not be shown, a face the course has not.
    pub fn validate(
        &self,
        kind: u16,
        payload: &[u8],
        course: &dyn CourseFacts,
    ) -> Result<Vec<u8>, EditError> {
        let spec = self
            .kind(kind)
            .ok_or_else(|| EditError::new(format!("there is no entry kind {kind} in this mode")))?;
        let name = &spec.name;
        if payload.len() > MAX_ENTRY_PAYLOAD_BYTES {
            return Err(EditError::new(format!(
                "an entry of {name} is {} bytes, more than the {MAX_ENTRY_PAYLOAD_BYTES} allowed",
                payload.len()
            )));
        }
        let values = decode_payload(spec, payload)
            .map_err(|e| EditError::new(format!("an entry of {name} {e}")))?;
        for (tag, value) in &values {
            let field = spec
                .field(*tag)
                .expect("decode_payload keeps to the kind's fields");
            let bad =
                |why: String| EditError::new(format!("an entry of {name}: {} {why}", field.key));
            match value {
                Value::Text(text) => {
                    let max = match field.ty {
                        FieldType::Text { max_chars } => usize::from(max_chars),
                        FieldType::Pictures => {
                            usize::from(rc2k_program::editor::entry::MOST_PICTURES_CHARS)
                        }
                        _ => 0,
                    };
                    check_text(&field.key, text, max, false, true).map_err(|e| bad(e.0))?;
                }
                Value::Face(face) | Value::Corner { face, .. } if !course.has_face(*face) => {
                    return Err(bad(format!(
                        "names the face {face}, which the course has not"
                    )));
                }
                _ => {}
            }
        }
        encode_payload(&values).map_err(|_| EditError::new("a payload does not fit its record"))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rc2k_program::editor::entry::Field;
    use rc2k_program::editor::mode::{DocumentFormat, DocumentSpec, HostEdits};

    /// A mode with two documents: `a` (kind 1: a face and a length, kind 2: free text, limited to
    /// three entries) and `b` (kind 3, before the build: a number).
    pub(crate) fn mode() -> ModeSpec {
        let field = |tag, key: &str, ty, required| Field {
            tag,
            key: key.into(),
            label: key.into(),
            ty,
            required,
        };
        let kind = |id, name: &str, phase, document: &str, fields, max_entries| EntryKind {
            id,
            name: name.into(),
            phase,
            document: document.into(),
            fields,
            face_refs: 0,
            max_entries,
        };
        let doc = |name: &str| DocumentSpec {
            name: name.into(),
            template: format!("{name}/{{target}}.toml"),
            format: DocumentFormat::Text,
            max_bytes: 1000,
        };
        ModeSpec {
            id: "t:m".into(),
            label: "T".into(),
            help: String::new(),
            course_handler: 1,
            edit_handler: None,
            handler: 2,
            documents: vec![doc("a"), doc("b")],
            kinds: vec![
                kind(
                    1,
                    "hide",
                    Phase::AfterBuild,
                    "a",
                    vec![
                        field(1, "face", FieldType::FaceRef, true),
                        field(
                            2,
                            "height",
                            FieldType::Metres {
                                min: -1000,
                                max: 1000,
                                decimals: 2,
                            },
                            false,
                        ),
                    ],
                    8000,
                ),
                kind(
                    2,
                    "note",
                    Phase::AfterBuild,
                    "a",
                    vec![field(1, "text", FieldType::Text { max_chars: 20 }, true)],
                    3,
                ),
                kind(
                    3,
                    "ground",
                    Phase::BeforeBuild,
                    "b",
                    vec![field(1, "n", FieldType::Int { min: 0, max: 99 }, true)],
                    100,
                ),
            ],
            tools: vec![],
            commands: vec![],
            panels: vec![],
            overlays: vec![],
            host_edits: HostEdits(0),
        }
    }

    pub(crate) fn hide(face: u32) -> Vec<u8> {
        encode_payload(&[(1, Value::Face(face))]).unwrap()
    }

    pub(crate) fn note(text: &str) -> Vec<u8> {
        encode_payload(&[(1, Value::Text(text.into()))]).unwrap()
    }

    pub(crate) fn ground(n: i32) -> Vec<u8> {
        encode_payload(&[(1, Value::Int(n))]).unwrap()
    }

    #[test]
    fn a_schema_knows_its_kinds_and_documents() {
        let schema = Schema::from_mode(&mode()).unwrap();
        assert_eq!(schema.document_of(1), Some(0));
        assert_eq!(schema.document_of(3), Some(1));
        assert_eq!(schema.document_of(9), None);
        assert_eq!(schema.phase_of(3), Some(Phase::BeforeBuild));
        let mut twice = mode();
        twice.kinds.push(twice.kinds[0].clone());
        assert!(Schema::from_mode(&twice).is_err());
        let mut lost = mode();
        lost.kinds[0].document = "c".into();
        assert!(Schema::from_mode(&lost).is_err());
    }

    #[test]
    fn a_payload_is_checked_and_kept_in_the_canonical_form() {
        let schema = Schema::from_mode(&mode()).unwrap();
        assert_eq!(schema.validate(1, &hide(4), &10).unwrap(), hide(4));
        // The same fields in another order come back in the kind's.
        let swapped = encode_payload(&[(2, Value::Milli(5)), (1, Value::Face(4))]).unwrap();
        let canonical = encode_payload(&[(1, Value::Face(4)), (2, Value::Milli(5))]).unwrap();
        assert_eq!(schema.validate(1, &swapped, &10).unwrap(), canonical);
        for (kind, payload, why) in [
            (9, hide(1), "no entry kind"),
            (1, hide(10), "face 10"),
            (1, vec![1, 2, 3], "block"),
            (1, vec![0; MAX_ENTRY_PAYLOAD_BYTES + 1], "bytes"),
            (2, note("a\u{202E}b"), "U+202E"),
            (3, ground(100), "range"),
            (
                1,
                encode_payload(&[(2, Value::Milli(1))]).unwrap(),
                "required",
            ),
        ] {
            let e = schema.validate(kind, &payload, &10).unwrap_err().0;
            assert!(e.contains(why), "{e}");
        }
        assert!(schema.validate(2, &note(&"x".repeat(21)), &10).is_err());
    }
}
