//! The old files of the player's that a mod reads once (`legacy_import` in its manifest): the first
//! time the editor opens one of the mod's modes, each file of the game's `var` folder it names is read
//! (if it is there, of a size the game allows), and for each of the targets the manifest lists the
//! mod's own reader (the `editor.doc_parse` call) is given the text and answers with the entries of
//! that target's document. The game checks the entries as it checks any document's, and keeps them
//! as that document's file (in the mod's folder, or in the store for a mod in an archive) unless the
//! target already has a document with entries: what the player has is never overwritten. A note in
//! the store says the file was read, so it is read once. The mod never sees a path.

use super::document_file::{holds_entries, write_document};
use super::mod_ui::snapshot;
use super::state::Editor;
use crate::owners::Owners;
use rc2k_core::mods::manifest::{LegacyImport, MOST_LEGACY_BYTES};
use rc2k_core::programs::editor::codec::decode_entries;
use rc2k_core::stage_edit::document::text::{parse_text, write_text};
use rc2k_program::editor::calls::{DocParseIn, EditorCallIn};
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::ops::ParsedEntry;
use std::sync::Arc;

/// The store's note that a file was read, so that it is read once.
fn note_name(file: &str) -> String {
    format!("legacy-{file}.txt")
}

/// The old file's text, if it is there: a plain file of `var`, at most `MOST_LEGACY_BYTES`.
fn read_file(file: &str) -> Result<Option<String>, String> {
    let path = crate::files::host_path(format!("var\\{file}").as_bytes());
    let meta = match std::fs::metadata(&path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if !meta.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    if meta.len() > MOST_LEGACY_BYTES {
        return Err(format!(
            "{} is {} bytes, more than the {MOST_LEGACY_BYTES} the game reads",
            path.display(),
            meta.len()
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| format!("{} is not UTF-8 text", path.display()))
}

/// Reads the old files the open mode's mod names, once each. Said in the log, and in the editor's
/// message when something was kept.
pub(super) fn run(o: &Owners<'static>, screen: &super::panel::Screen, editor: &mut Editor) {
    let Some(open) = editor.modes.open.as_ref() else {
        return;
    };
    let mod_id = open.mod_id.clone();
    for import in crate::mods::legacy_imports(&mod_id) {
        match one(o, screen, editor, &mod_id, &import) {
            Ok(Some(done)) => {
                crate::program_log::log(&format!("editor: {mod_id}: {done}"));
                editor.message = format!("{mod_id}: {done}");
            }
            Ok(None) => {}
            Err(why) => crate::program_log::log(&format!(
                "editor: {mod_id}: the old file var/{} is not read: {why}",
                import.file
            )),
        }
    }
}

fn one(
    o: &Owners<'static>,
    screen: &super::panel::Screen,
    editor: &mut Editor,
    mod_id: &str,
    import: &LegacyImport,
) -> Result<Option<String>, String> {
    let note = note_name(&import.file);
    if crate::mods::store::read(mod_id, &note)?.is_some() {
        return Ok(None);
    }
    let Some(text) = read_file(&import.file)? else {
        return Ok(None);
    };
    let Some(open) = editor.modes.open.as_ref() else {
        return Err("no mode is open".into());
    };
    let (spec, handler, schema) = (
        open.spec.clone(),
        open.spec.handler,
        open.document.schema().clone(),
    );
    let Some(document) = spec.documents.first().cloned() else {
        return Err("the mode has no document".into());
    };
    let (mut kept, mut left) = (0usize, 0usize);
    for target in &import.targets {
        let taken = holds_entries(
            mod_id,
            &document.template,
            target,
            &spec,
            &schema,
            &document.name,
        )?;
        if taken {
            left += 1;
            continue;
        }
        let selection = editor.mod_overlays.selection_revision();
        let snap = Arc::new(snapshot(o, editor, screen, selection, Some(&spec.id)));
        let call = EditorCallIn::DocParse(DocParseIn {
            document: document.name.clone(),
            target: target.clone(),
            text: text.clone().into_bytes(),
        });
        let result = crate::programs::session::call_editor(
            *o,
            mod_id,
            handler,
            EditorEvent::DocParse,
            &call,
            snap,
            |bytes| decode_entries(bytes).map_err(|e| e.to_string()),
        );
        let entries: Vec<ParsedEntry> = match result {
            crate::programs::interface::EditorCall::Done(entries) => entries,
            crate::programs::interface::EditorCall::Refused(why)
            | crate::programs::interface::EditorCall::Skipped(why) => {
                return Err(format!("the mod's reader refused {target}: {why}"));
            }
            crate::programs::interface::EditorCall::Off => {
                return Err("the mod's reader is off".into());
            }
        };
        if entries.is_empty() {
            continue;
        }
        // Checked as any document is: the text the game writes must read back as the same entries.
        let written = write_text(
            &schema,
            &spec.id,
            &document.name,
            &entries,
            &crate::mods::assets(),
        )
        .map_err(|e| e.0)?;
        let again = parse_text(
            &schema,
            &spec.id,
            &document.name,
            &written,
            &crate::mods::assets(),
        )
        .map_err(|e| e.0)?;
        if again != entries {
            return Err(format!("the entries of {target} do not read back the same"));
        }
        if written.len() > document.max_bytes as usize {
            return Err(format!("the document of {target} would be too large"));
        }
        write_document(mod_id, &document.template, target, &written)?;
        kept += entries.len();
    }
    crate::mods::store::write(
        mod_id,
        &note,
        format!("read once: {kept} entries kept, {left} target(s) already had entries\n")
            .as_bytes(),
    )?;
    Ok(Some(format!(
        "the old file var/{} was read once: {kept} entries kept in the documents ({left} targets already had entries)",
        import.file
    )))
}
