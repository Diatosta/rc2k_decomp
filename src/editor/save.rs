//! Saving the edits into a mod: the folder `mods/<id>/` (made, with its manifest, when it is not
//! there) gets the stage's edit list. A mod that is an archive is refused: archives are read,
//! never written.

use rc2k_core::mods::id::ModId;
use rc2k_core::mods::overlay::FOLDER;
use rc2k_core::stage_edit::edits::{EditList, file_name};
use rc2k_core::stage_edit::mod_folder::manifest_text;
use std::path::PathBuf;

/// The folder the mods are in.
fn mods_root() -> Result<PathBuf, String> {
    let unmodded = crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
        .map_err(|e| format!("the mods folder is not known: {}", e.0))?;
    Ok(crate::files::host_path(&unmodded))
}

/// The path of the edit list of `stage` in the mod `id`, with the mods folder it is under.
fn list_file(root: &std::path::Path, id: &ModId, stage: u32) -> PathBuf {
    let mut path = root.join(id.to_string());
    path.extend(file_name(stage).split('/'));
    path
}

/// Writes `list` into the mod `mod_id`: the line to tell the player. A list with nothing in it
/// takes the mod's file away. Refused, with the reason: a name that is not a mod's, an archive,
/// a folder that is not a mod's, a file that cannot be written.
pub fn save(list: &EditList, mod_id: &str) -> Result<String, String> {
    let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
    let root = mods_root()?;
    let folder = root.join(id.to_string());
    if root.join(format!("{id}.zip")).exists() {
        return Err(format!(
            "{id}.zip is an archive: edits are saved into a folder"
        ));
    }
    let manifest = folder.join("mod.toml");
    let mut made = false;
    if folder.exists() {
        if !manifest.is_file() {
            return Err(format!(
                "the folder mods/{id} has no mod.toml, so it is not a mod"
            ));
        }
    } else {
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&manifest, manifest_text(&id)))
            .map_err(|e| format!("mods/{id} cannot be made: {e}"))?;
        made = true;
    }
    let file = list_file(&root, &id, list.stage);
    if list.is_empty() {
        if file.exists() {
            std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        return Ok(format!(
            "no edits left of stage {}: its list in mods/{id} is gone",
            list.stage
        ));
    }
    let parent = file.parent().ok_or("the edit list has no folder")?;
    std::fs::create_dir_all(parent)
        .and_then(|()| std::fs::write(&file, list.to_text()))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let note = if made {
        " (a new mod: switch it on in the advanced options, and start again)"
    } else {
        " (start again for the game to see it)"
    };
    Ok(format!(
        "saved the edits of stage {} in mods/{id}: {} face(s) taken away, {} point(s) moved, {} face(s) and {} point(s) added, {} look(s) changed{note}",
        list.stage,
        list.removed.len(),
        list.moved.len(),
        list.added_faces.len(),
        list.added_points.len(),
        list.changed.len()
    ))
}

/// The mod whose edit list of `stage` the game would read now, if the path it resolves to is
/// in a mod's folder: that is the mod the editor saves into first.
pub fn holder(stage: u32) -> Option<String> {
    let path =
        crate::files::resolve_path::resolve(file_name(stage).replace('/', "\\").as_bytes()).ok()?;
    let text = String::from_utf8_lossy(&path).replace('\\', "/");
    let after = text.split_once(&format!("{FOLDER}/"))?.1;
    let id = after.split('/').next()?;
    Some(id.trim_end_matches(".zip").to_owned())
}
