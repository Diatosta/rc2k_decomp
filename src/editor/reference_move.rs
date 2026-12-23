//! The reference pictures' files on this machine: the folder of a place (under `var`, never in a
//! mod) and copies of pictures made into it.

use rc2k_core::stage_edit::reference_store::{Slot, safe_name, slot_folder, unique_name};
use std::path::{Path, PathBuf};

/// The most bytes of a picture file read (a larger one is refused: it is not a map to trace).
pub(super) const MOST_FILE: u64 = 192 << 20;

/// The folder of a place's list and pictures for the mod `mod_name`, under the game's `var`.
pub(super) fn folder_for(mod_name: &str, place: &Slot) -> PathBuf {
    let mut path = crate::files::host_path(b"var");
    path.extend(slot_folder(mod_name, place));
    path
}

/// The picture file a path names, as given or else inside the mod's folder, and whether it lies
/// inside the mod's folder. Only for a picture the player chose.
#[cfg(debug_ui)]
pub(super) fn resolve_source(mod_folder: &Path, path: &str) -> Result<(PathBuf, bool), String> {
    let as_given = PathBuf::from(path);
    if as_given.is_file() {
        return Ok((as_given, false));
    }
    let in_mod = mod_folder.join(path);
    if in_mod.is_file() {
        return Ok((in_mod, true));
    }
    Err(format!(
        "{path} is not a file (tried as given and inside the mod's folder)"
    ))
}

/// A copy of the picture `source` in `folder` under a safe name of its own (no copy is
/// overwritten): the copy's name. A file larger than the editor takes is refused.
pub(super) fn copy_into(folder: &Path, source: &Path) -> Result<String, String> {
    let size = std::fs::metadata(source)
        .map_err(|e| format!("{}: {e}", source.display()))?
        .len();
    if size > MOST_FILE {
        return Err(format!("the file is {} MB: too large", size >> 20));
    }
    let bytes = std::fs::read(source).map_err(|e| format!("{}: {e}", source.display()))?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let wanted = safe_name(&source.to_string_lossy());
    let name = unique_name(&wanted, |n| folder.join(n).exists());
    crate::files::write_file::write_whole_atomic(&folder.join(&name), &bytes)
        .map_err(|e| format!("{}: {e}", folder.join(&name).display()))?;
    Ok(name)
}
