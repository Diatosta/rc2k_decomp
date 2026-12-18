//! The documents of a mod's stage editor modes, read as a course build is given them: the editor's
//! opening and a race on a drive whose document has entries read the same files the same way, so
//! that the course raced is the course edited.

use rc2k_core::programs::editor::registration::document_path;
use rc2k_core::programs::output::EntryInput;
use rc2k_core::stage_edit::document::Schema;
use rc2k_core::stage_edit::document::text::parse_text;
use rc2k_program::editor::entry::Phase;
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::editor::ops::ParsedEntry;

/// Reads the text of a document's file by its path in the mod (`markers/course-sample_fwd.toml`):
/// `None` when the mod has no such file.
pub(crate) type ReadText<'a> = &'a mut dyn FnMut(&str) -> Result<Option<String>, String>;

/// The entries of every document of `spec` for `target`, in the order of the documents:
/// `(document's name, entries)`. A document with no file is empty. Refused, with the reason: a file
/// larger than the mode allows, or one that is not what the mode's document reads.
pub(crate) fn read_documents(
    target: &str,
    spec: &ModeSpec,
    schema: &Schema,
    read: ReadText<'_>,
) -> Result<Vec<(String, Vec<ParsedEntry>)>, String> {
    let mut found = Vec::new();
    for document in &spec.documents {
        let path = document_path(&document.template, target).map_err(|e| e.to_string())?;
        let entries = match read(&path)? {
            Some(text) if text.len() <= document.max_bytes as usize => parse_text(
                schema,
                &spec.id,
                &document.name,
                &text,
                &crate::mods::assets(),
            )
            .map_err(|e| format!("{path}: {}", e.0))?,
            Some(text) => {
                return Err(format!(
                    "{path} is {} bytes, more than the {} the mode allows",
                    text.len(),
                    document.max_bytes
                ));
            }
            None => Vec::new(),
        };
        found.push((document.name.clone(), entries));
    }
    Ok(found)
}

/// The entries of a build, by the phase they are inputs of.
#[derive(Default)]
pub(crate) struct PhaseEntries {
    pub before: Vec<EntryInput>,
    pub after: Vec<EntryInput>,
}

impl PhaseEntries {
    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.after.is_empty()
    }
}

/// The entries of `spec`'s documents for `target` as a build is given them: numbered from 1 in the
/// documents' order (the numbers a build names an entry it leaves out by), split by their kinds'
/// phases. Refused as `read_documents`.
pub(crate) fn phase_entries(
    target: &str,
    spec: &ModeSpec,
    read: ReadText<'_>,
) -> Result<PhaseEntries, String> {
    let schema = Schema::from_mode(spec).map_err(|e| e.0)?;
    let mut entries = PhaseEntries::default();
    let mut id = 0u32;
    for (_, parsed) in read_documents(target, spec, &schema, read)? {
        for entry in parsed {
            id += 1;
            let Some(phase) = schema.phase_of(entry.kind) else {
                continue;
            };
            let input = EntryInput {
                phase: phase.code(),
                kind: entry.kind,
                id,
                payload: entry.payload,
            };
            match phase {
                Phase::BeforeBuild => entries.before.push(input),
                Phase::AfterBuild => entries.after.push(input),
            }
        }
    }
    Ok(entries)
}
