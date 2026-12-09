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
use rc2k_core::stage_edit::lines_file;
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

/// The text of a document's file as the mod has it, in its folder or in its archive: what a revert
/// goes back to.
fn read_mods_own(mod_id: &str, template: &str, target: &str) -> Result<Option<String>, String> {
    let file = template.replace("{target}", target);
    let folder = super::save::mods_root().and_then(|root| path_of(&root, mod_id, template, target));
    // A mod that is a folder is read from its folder (a file missing is a document with no entries).
    if let Ok(path) = &folder
        && path.parent().is_some_and(|_| mod_is_folder(mod_id))
    {
        return match super::save::read_limited(path, rc2k_core::mods::MOST_EDIT_TEXT_BYTES as u64) {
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
            Err(why) if why.contains(crate::mods::NO_SUCH_FILE) => Ok(None),
            Err(why) => Err(format!("{file}: {why}")),
        },
        Err(_) => Ok(None),
    }
}

/// The text of a document's file, if the mod has one: what the player saved in the store when the
/// mod is an archive, else the file in the mod's folder or archive.
fn read(mod_id: &str, template: &str, target: &str) -> Result<Option<String>, String> {
    let relative = document_path(template, target).map_err(|e| e.to_string())?;
    if !mod_is_folder(mod_id)
        && let Some(bytes) = crate::mods::store::read(mod_id, &relative)?
    {
        return String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| format!("{relative} in the store is not UTF-8 text"));
    }
    read_mods_own(mod_id, template, target)
}

/// Whether a document of the target is already kept anywhere the mode would read it: a copy in the
/// store, or a file of the mod with entries in it (an empty file the mod ships does not count).
pub(super) fn holds_entries(
    mod_id: &str,
    template: &str,
    target: &str,
    spec: &ModeSpec,
    schema: &Schema,
    document: &str,
) -> Result<bool, String> {
    let relative = document_path(template, target).map_err(|e| e.to_string())?;
    if !mod_is_folder(mod_id) && crate::mods::store::read(mod_id, &relative)?.is_some() {
        return Ok(true);
    }
    match read_mods_own(mod_id, template, target)? {
        None => Ok(false),
        Some(text) => parse_text(schema, &spec.id, document, &text, &crate::mods::assets())
            .map(|entries| !entries.is_empty())
            .map_err(|e| format!("{}: {}", template.replace("{target}", target), e.0)),
    }
}

/// Where the lines of the Lines tool are kept beside the document in a mod: the tool's lines
/// (points and settings) and which entries of the document each made, so that a line is edited and
/// applied again in a later session, replacing its own entries.
pub const LINES_TEMPLATE: &str = "programs/lines/{target}.toml";

/// The text of the lines file: the lines and the marks of the entries each made.
fn lines_text(editor: &Editor) -> Result<String, String> {
    let built: lines_file::Built = editor
        .line_entries
        .iter()
        .map(|(line, ids)| {
            let marks = ids
                .iter()
                .filter_map(|&id| editor.modes.open.as_ref()?.document.entry(id))
                .map(|e| lines_file::entry_mark(e.kind, &e.payload))
                .collect();
            (*line, marks)
        })
        .collect();
    lines_file::write(
        editor.stage,
        editor.session.lines(),
        &built,
        &crate::mods::assets(),
    )
    .map_err(|e| e.0)
}

/// The lines of the target put back in the editor, and which of the document's entries each made.
/// Nothing when the mod has no lines file.
pub fn load_lines(editor: &mut Editor) -> Result<usize, String> {
    let Some(open) = editor.modes.open.as_ref() else {
        return Ok(0);
    };
    let (mod_id, target) = (open.mod_id.clone(), open.target.clone());
    let Some(text) = read(&mod_id, LINES_TEMPLATE, &target)? else {
        return Ok(0);
    };
    let (lines, built) = lines_file::read(&text, &crate::mods::assets())
        .map_err(|e| format!("{}: {}", LINES_TEMPLATE.replace("{target}", &target), e.0))?;
    let count = lines.len();
    editor.session.restore_lines(lines);
    editor.line_entries.clear();
    let marks: Vec<(u32, String)> = open_entries(editor)
        .into_iter()
        .map(|(id, kind, payload)| (id, lines_file::entry_mark(kind, &payload)))
        .collect();
    for (line, wanted) in built {
        let ids = editor.line_entries.entry(line).or_default();
        for (id, mark) in &marks {
            if wanted.contains(mark) {
                ids.insert(*id);
            }
        }
    }
    Ok(count)
}

/// The open mode's document's entries as (id, kind, payload).
fn open_entries(editor: &Editor) -> Vec<(u32, u16, Vec<u8>)> {
    editor.modes.open.as_ref().map_or_else(Vec::new, |open| {
        open.document
            .entries()
            .iter()
            .map(|e| (e.id, e.kind, e.payload.clone()))
            .collect()
    })
}

/// `text` kept as the document of the target: in the mod's folder, or in the store for a mod in an
/// archive.
pub(super) fn write_document(
    mod_id: &str,
    template: &str,
    target: &str,
    text: &str,
) -> Result<(), String> {
    if mod_is_folder(mod_id) {
        let root = open_mod(mod_id)?.root;
        write_file(&path_of(&root, mod_id, template, target)?, text)?;
        set_wrote();
        Ok(())
    } else {
        let relative = document_path(template, target).map_err(|e| e.to_string())?;
        crate::mods::store::write(mod_id, &relative, text.as_bytes())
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
            Some(text) if text.len() <= document.max_bytes as usize => parse_text(
                schema,
                &spec.id,
                &document.name,
                &text,
                &crate::mods::assets(),
            )
            .map_err(|e| format!("{}: {}", document.template.replace("{target}", target), e.0))?,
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
    let found = match read_documents(&open.mod_id, &open.target, &open.spec, &schema) {
        Ok(found) => found,
        Err(why) => {
            open.unread = Some(why.clone());
            return Err(why);
        }
    };
    // All of the documents or none: a failure on a later one puts the first back.
    let before = open.document.clone();
    let mut count = 0;
    for (name, entries) in &found {
        if let Err(e) = open.document.load_document(name, entries, &faces) {
            open.document = before;
            open.unread = Some(e.0.clone());
            return Err(e.0);
        }
        count += entries.len();
    }
    Ok(format!("{count} entries read from the mod's files"))
}

/// The dirty documents written into the mod's folder. The line to tell, or the reason nothing (more)
/// was saved.
pub fn save(editor: &mut Editor) -> Result<String, String> {
    // The lines are kept when there are some (or a file of them is there to be emptied).
    let lines = if editor.session.lines().is_empty() {
        None
    } else {
        Some(lines_text(editor)?)
    };
    let faces = editor.image.faces.len() as u32;
    let Some(open) = editor.modes.open.as_mut() else {
        return Err("no mode is open".into());
    };
    if let Some(why) = &open.unread {
        return Err(format!(
            "the mod's files were not read when the mode opened, so nothing is written over them: {why}"
        ));
    }
    let (mod_id, target, mode) = (
        open.mod_id.clone(),
        open.target.clone(),
        open.spec.id.clone(),
    );
    let schema = open.document.schema().clone();
    let assets = crate::mods::assets();
    // A mod in a folder is saved into it (its author's case); a mod in an archive into the store.
    let folder = mod_is_folder(&mod_id);
    let mod_folder = if folder {
        Some(open_mod(&mod_id)?)
    } else {
        None
    };
    let mut saved = Vec::new();
    for spec in open.spec.documents.clone() {
        if !open.document.is_dirty(&spec.name) {
            continue;
        }
        let text = open
            .document
            .checked_text(
                &spec.name,
                |entries| write_text(&schema, &mode, &spec.name, entries, &assets),
                |text| parse_text(&schema, &mode, &spec.name, text, &assets),
                &faces,
            )
            .map_err(|e| e.0)?;
        match &mod_folder {
            Some(mod_folder) => {
                let path = path_of(&mod_folder.root, &mod_id, &spec.template, &target)?;
                write_file(&path, &text)?;
            }
            None => {
                let relative = document_path(&spec.template, &target).map_err(|e| e.to_string())?;
                crate::mods::store::write(&mod_id, &relative, text.as_bytes())?;
            }
        }
        open.document.mark_saved(&spec.name).map_err(|e| e.0)?;
        saved.push(spec.template.replace("{target}", &target));
    }
    if let Some(text) = lines {
        write_document(&mod_id, LINES_TEMPLATE, &target, &text)?;
        saved.push(LINES_TEMPLATE.replace("{target}", &target));
    }
    if saved.is_empty() {
        return Ok("nothing to save: the documents are as the files have them".into());
    }
    if folder {
        set_wrote();
        Ok(format!("saved {} in mods/{mod_id}", saved.join(", ")))
    } else {
        Ok(format!(
            "saved {} in your store for {mod_id}",
            saved.join(", ")
        ))
    }
}

/// The open mode's documents back as the mod's files have them: a store copy of a mod in an archive
/// is taken away, then the documents are read again (the entries and unsaved steps of the player's
/// are gone). The line to tell, or the reason it was not.
pub fn revert(editor: &mut Editor) -> Result<String, String> {
    let Some(open) = editor.modes.open.as_ref() else {
        return Err("no mode is open".into());
    };
    let (mod_id, target) = (open.mod_id.clone(), open.target.clone());
    let templates: Vec<String> = open
        .spec
        .documents
        .iter()
        .map(|d| d.template.clone())
        .collect();
    let folder = mod_is_folder(&mod_id);
    if !folder {
        for template in &templates {
            let relative = document_path(template, &target).map_err(|e| e.to_string())?;
            crate::mods::store::remove(&mod_id, &relative)?;
        }
    }
    let done = load(editor)?;
    // The entries changed, so the places picked are not where they were.
    editor.drop_picks();
    Ok(if folder {
        format!("the documents are as the mod's folder has them: {done}")
    } else {
        format!("your saved copy is gone, the documents are the mod's own: {done}")
    })
}

/// `text` written to `path`: the file there kept as `.bak`, the new one written beside it and moved
/// into its place.
pub(super) fn write_file(path: &std::path::Path, text: &str) -> Result<(), String> {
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
