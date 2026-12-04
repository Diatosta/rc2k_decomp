//! The files a mode's documents are kept in, in the mod's own folder: read when the editor opens a
//! course a program builds (what it reads is what the next build is given), written when the player
//! saves. The text is the game's (`rc2k_core::stage_edit::document::text`); before a file is written
//! the text is read back and must be the same entries, the old file is kept as `.bak`, and the new one
//! is written beside it and moved into its place, so a failed save never leaves half a file.

use super::save::{open_mod, set_wrote};
use super::state::Editor;
use rc2k_core::programs::editor::registration::document_path;
use rc2k_core::stage_edit::document::Schema;
use rc2k_core::stage_edit::document::text::{parse_text, write_text};
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::editor::ops::ParsedEntry;
use std::path::PathBuf;

/// The suffixes of the file kept before a save and of the one written first.
const BACKUP: &str = ".bak";
const TEMPORARY: &str = ".tmp";

/// The path of a document's file under the mod's folder: the template with the target in it, both
/// checked again here (a plain relative path that cannot climb out of the mod's folder).
fn path_of(
    root: &std::path::Path,
    mod_id: &str,
    template: &str,
    target: &str,
) -> Result<PathBuf, String> {
    let relative = document_path(template, target).map_err(|e| e.to_string())?;
    let mut path = root.join(mod_id);
    path.extend(relative.split('/'));
    Ok(path)
}

/// Whether the mod `mod_id` is a folder of the mods folder (not an archive).
fn mod_is_folder(mod_id: &str) -> bool {
    super::save::mods_root().is_ok_and(|root| root.join(mod_id).join("mod.toml").is_file())
}

/// The text of a document's file, if the mod has one: from its folder, or from its archive.
fn read(mod_id: &str, template: &str, target: &str) -> Result<Option<String>, String> {
    let file = template.replace("{target}", target);
    let folder = super::save::mods_root().and_then(|root| path_of(&root, mod_id, template, target));
    // A mod that is a folder is read from its folder (a file missing is a document with no entries).
    if let Ok(path) = &folder
        && path.parent().is_some_and(|_| mod_is_folder(mod_id))
    {
        return match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| format!("{file} is not UTF-8 text")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{file}: {e}")),
        };
    }
    // A mod in an archive is read, never written.
    match crate::mods::course_builder(mod_id) {
        Ok(program) => match (program.own)(&file) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| format!("{file} is not UTF-8 text")),
            Err(_) => Ok(None),
        },
        Err(_) => Ok(None),
    }
}

/// The entries of every document of `spec` the mod's files hold, in the order of the documents:
/// `(document's name, entries)`. A document with no file is empty. Refused, with the reason: a file
/// that is not what the mode's document reads.
pub fn read_documents(
    mod_id: &str,
    target: &str,
    spec: &ModeSpec,
    schema: &Schema,
) -> Result<Vec<(String, Vec<ParsedEntry>)>, String> {
    let mut found = Vec::new();
    for document in &spec.documents {
        let entries = match read(mod_id, &document.template, target)? {
            Some(text) if text.len() <= document.max_bytes as usize => {
                parse_text(schema, &spec.id, &document.name, &text).map_err(|e| {
                    format!("{}: {}", document.template.replace("{target}", target), e.0)
                })?
            }
            Some(text) => {
                return Err(format!(
                    "{} is {} bytes, more than the {} the mode allows",
                    document.template.replace("{target}", target),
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

/// The open mode's documents loaded into its document as a clean start. The line to tell, or the
/// reason it was not (the document then starts empty).
pub fn load(editor: &mut Editor) -> Result<String, String> {
    let faces = editor.image.faces.len() as u32;
    let Some(open) = editor.modes.open.as_mut() else {
        return Err("no mode is open".into());
    };
    let schema = open.document.schema().clone();
    let found = read_documents(&open.mod_id, &open.target, &open.spec, &schema)?;
    let mut count = 0;
    for (name, entries) in &found {
        open.document
            .load_document(name, entries, &faces)
            .map_err(|e| e.0)?;
        count += entries.len();
    }
    Ok(format!("{count} entries read from the mod's files"))
}

/// The dirty documents written into the mod's folder. The line to tell, or the reason nothing (more)
/// was saved.
pub fn save(editor: &mut Editor) -> Result<String, String> {
    let faces = editor.image.faces.len() as u32;
    let Some(open) = editor.modes.open.as_mut() else {
        return Err("no mode is open".into());
    };
    let (mod_id, target, mode) = (
        open.mod_id.clone(),
        open.target.clone(),
        open.spec.id.clone(),
    );
    let schema = open.document.schema().clone();
    let mod_folder = open_mod(&mod_id)?;
    let mut saved = Vec::new();
    for spec in open.spec.documents.clone() {
        if !open.document.is_dirty(&spec.name) {
            continue;
        }
        let text = open
            .document
            .checked_text(
                &spec.name,
                |entries| write_text(&schema, &mode, &spec.name, entries),
                |text| parse_text(&schema, &mode, &spec.name, text),
                &faces,
            )
            .map_err(|e| e.0)?;
        let path = path_of(&mod_folder.root, &mod_id, &spec.template, &target)?;
        write_file(&path, &text)?;
        open.document.mark_saved(&spec.name).map_err(|e| e.0)?;
        saved.push(spec.template.replace("{target}", &target));
    }
    if saved.is_empty() {
        return Ok("nothing to save: the documents are as the files have them".into());
    }
    set_wrote();
    Ok(format!("saved {} in mods/{mod_id}", saved.join(", ")))
}

/// `text` written to `path`: the file there kept as `.bak`, the new one written beside it and moved
/// into its place.
fn write_file(path: &std::path::Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let parent = path.parent().ok_or("the document has no folder")?;
    std::fs::create_dir_all(parent).map_err(fail)?;
    let beside = |suffix: &str| {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        path.with_file_name(name)
    };
    let temporary = beside(TEMPORARY);
    std::fs::write(&temporary, text).map_err(fail)?;
    if path.exists() {
        std::fs::copy(path, beside(BACKUP)).map_err(fail)?;
    }
    std::fs::rename(&temporary, path).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_documents_path_is_its_template_with_the_target_under_the_mod() {
        let root = std::path::Path::new("/mods");
        assert_eq!(
            path_of(root, "markers", "markers/course-{target}.toml", "plain-1"),
            Ok(std::path::PathBuf::from(
                "/mods/markers/markers/course-plain-1.toml"
            ))
        );
        assert!(path_of(root, "markers", "../{target}.toml", "plain-1").is_err());
        assert!(path_of(root, "markers", "edits/{target}.toml", "../up").is_err());
    }

    #[test]
    fn a_save_keeps_the_old_file_and_leaves_no_half_written_one() {
        let dir = std::env::temp_dir().join(format!("rc2k_document_file_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("edits").join("plain.toml");
        write_file(&path, "first").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
        assert!(!path.with_file_name("plain.toml.bak").exists());
        write_file(&path, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        assert_eq!(
            std::fs::read_to_string(path.with_file_name("plain.toml.bak")).unwrap(),
            "first"
        );
        assert!(!path.with_file_name("plain.toml.tmp").exists());
        // A file that cannot be made (a folder is in its place) is told, and the old one stays.
        let blocked = dir.join("edits").join("blocked.toml");
        std::fs::create_dir_all(&blocked).unwrap();
        assert!(write_file(&blocked, "x").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
