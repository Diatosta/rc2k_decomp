//! The reference pictures' files on this machine: the folder of a place (under `var`, never in a
//! mod), copies of pictures made into it, and the lists an older version kept inside a mod moved
//! out to it (when a stage is opened in the editor, and when a mod's folder is scanned, so that a
//! mod that still holds one is not stuck refused).

use rc2k_core::stage_edit::reference_store::{
    LIST_FILE, MOVED_STEM, Slot, move_list, moved_text, safe_name, slot_folder, unique_name,
};
use rc2k_core::stage_edit::references::{MOST_BYTES, References};
use std::path::{Path, PathBuf};

/// The most bytes of a picture file read (a larger one is refused: it is not a map to trace).
pub(super) const MOST_FILE: u64 = 192 << 20;

/// The folder of a place's list and pictures for the mod `mod_name`, under the game's `var`.
pub(super) fn folder_for(mod_name: &str, place: &Slot) -> PathBuf {
    let mut path = crate::files::host_path(b"var");
    path.extend(slot_folder(mod_name, place));
    path
}

/// The picture file a path of an older list names, only when it lies inside the mod's own folder
/// (a relative path with no `..`, no link leading out): what a move out of a mod may read by
/// itself. Anything else, an absolute path above all, is never read without the player's choice.
fn resolve_inside(mod_folder: &Path, path: &str) -> Result<PathBuf, &'static str> {
    use std::path::Component;
    const OUTSIDE: &str = "outside the mod's folder";
    let relative = Path::new(path);
    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(OUTSIDE);
    }
    let file = mod_folder.join(relative);
    let (Ok(root), Ok(real)) = (mod_folder.canonicalize(), file.canonicalize()) else {
        return Err("not a file inside the mod's folder");
    };
    if !real.starts_with(&root) {
        return Err(OUTSIDE);
    }
    if real.is_file() {
        Ok(real)
    } else {
        Err("not a file inside the mod's folder")
    }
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

/// The text of a list file: a plain file of at most `MOST_BYTES`.
fn read_list(file: &Path) -> std::io::Result<String> {
    let refuse = |why: String| std::io::Error::new(std::io::ErrorKind::InvalidData, why);
    let meta = std::fs::symlink_metadata(file)?;
    if !meta.is_file() {
        return Err(refuse(format!("{} is not a plain file", file.display())));
    }
    if meta.len() > MOST_BYTES as u64 {
        return Err(refuse(format!(
            "{} is more than the {MOST_BYTES} bytes a list may have",
            file.display()
        )));
    }
    String::from_utf8(std::fs::read(file)?)
        .map_err(|_| refuse(format!("{} is not UTF-8 text", file.display())))
}

/// The older list `old` (a file inside the mod at `mod_folder`) moved to `folder` with copies of its
/// pictures, and taken out of the mod: the line that says what was done (also when it could not
/// be), `None` when there is no such file. Only pictures inside the mod's folder are copied; the
/// others stay named in the list as not copied, for the player to choose again. An own list already in the folder is never overwritten:
/// the mod's is saved beside it. The rest still moves.
pub(super) fn move_old_list(old: &Path, folder: &Path, mod_folder: &Path) -> Option<String> {
    let text = match read_list(old) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(format!("{}: {e}; it was left in the mod", old.display())),
    };
    let list = match References::parse(&text) {
        Ok(list) => list,
        Err(why) => {
            return Some(format!(
                "{}: {}; it was left in the mod",
                old.display(),
                why.0
            ));
        }
    };
    if let Err(e) = std::fs::create_dir_all(folder) {
        return Some(format!(
            "{}: {e}; the reference pictures were left in the mod",
            folder.display()
        ));
    }
    let own_exists = folder.join(LIST_FILE).exists();
    let list_name = if own_exists {
        unique_name(&format!("{MOVED_STEM}.toml"), |n| folder.join(n).exists())
    } else {
        LIST_FILE.to_owned()
    };
    let mut inside = Vec::new();
    let moved = move_list(&list, |source| {
        let file = resolve_inside(mod_folder, source).map_err(str::to_owned)?;
        inside.push(safe_name(source));
        // No path of any machine goes into a message.
        copy_into(folder, &file).map_err(|_| "it could not be read".to_owned())
    });
    let written = moved
        .list
        .to_text()
        .map_err(|e| e.0)
        .and_then(|text| {
            let target = folder.join(&list_name);
            crate::files::write_file::write_whole_atomic(&target, text.as_bytes())
                .map_err(|e| format!("{}: {e}", target.display()))
        })
        .and_then(|()| std::fs::remove_file(old).map_err(|e| format!("{}: {e}", old.display())));
    if let Err(why) = written {
        return Some(format!(
            "reference pictures could not be moved out of the mod: {why}"
        ));
    }
    let mut told = moved_text(&moved, &list_name, own_exists);
    if !inside.is_empty() {
        told.push_str(&format!(
            "; the originals {} are still inside the mod's folder: take them out before the mod is shared",
            inside.join(", ")
        ));
    }
    Some(told)
}

/// Every older list a mod's folder holds moved out of it (what `move_old_list` does for each),
/// each result logged. The editor does the same for the place it opens; this is for a mod that is
/// refused for holding one, which the player cannot open in the editor.
pub fn move_lists_out(mod_folder: &Path, mod_name: &str) {
    let mut places: Vec<(Slot, PathBuf)> = Vec::new();
    let mut add = |key: String| {
        if let Some(place) = Slot::from_old_file(&key) {
            places.push((place, mod_folder.join(&key)));
        }
    };
    let names = |folder: &Path| -> Vec<String> {
        std::fs::read_dir(folder)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    for stage in names(&mod_folder.join("stages")) {
        add(format!("stages/{stage}/{}", rc2k_core::mods::stage::VIEWS));
    }
    for level in names(&mod_folder.join("srclvls")) {
        add(format!("srclvls/{level}/cdat00c.views.toml"));
    }
    for mode in names(&mod_folder.join("editor")) {
        for file in names(&mod_folder.join("editor").join(&mode)) {
            add(format!("editor/{mode}/{file}"));
        }
    }
    for (place, old) in places {
        if !old.is_file() {
            continue;
        }
        let folder = folder_for(mod_name, &place);
        if let Some(told) = move_old_list(&old, &folder, mod_folder) {
            crate::program_log::log(&format!("mods: {mod_name}: {told}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_refmove_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn list_text(paths: &[&str]) -> String {
        let mut text = "format = 1\n".to_owned();
        for (path, side) in paths.iter().zip(["top", "front", "left"]) {
            text.push_str(&format!(
                "\n[[reference]]\nside = \"{side}\"\npath = \"{path}\"\ncentre = [0.0, 0.0]\nwidth = 10.0\n"
            ));
        }
        text
    }

    #[test]
    fn an_old_list_moves_with_its_pictures_and_leaves_the_mod() {
        let root = scratch("move");
        let (mod_folder, folder) = (root.join("mod"), root.join("var"));
        std::fs::create_dir_all(mod_folder.join("maps")).unwrap();
        std::fs::create_dir_all(mod_folder.join("stages/a")).unwrap();
        std::fs::write(mod_folder.join("maps/in mod.png"), b"inside").unwrap();
        let outside = root.join("Outside Map.PNG");
        std::fs::write(&outside, b"outside").unwrap();
        let old = mod_folder.join("stages/a/views.toml");
        let outside_text = outside.to_string_lossy().replace('\\', "/");
        std::fs::write(
            &old,
            list_text(&[&outside_text, "maps/in mod.png", "maps/gone.png"]),
        )
        .unwrap();

        let told = move_old_list(&old, &folder, &mod_folder).unwrap();
        assert!(!old.exists(), "the mod keeps no list");
        assert!(told.contains("1 picture(s) copied"), "{told}");
        assert!(told.contains("Outside_Map.png not copied"), "{told}");
        assert!(told.contains("gone.png not copied"), "{told}");
        assert!(
            !told.contains(&root.to_string_lossy().into_owned()),
            "{told}"
        );
        assert!(
            !folder.join("Outside_Map.png").exists(),
            "outside files are not read"
        );
        assert!(told.contains("in_mod.png are still inside"), "{told}");
        assert_eq!(std::fs::read(folder.join("in_mod.png")).unwrap(), b"inside");
        let kept = std::fs::read_to_string(folder.join(LIST_FILE)).unwrap();
        assert!(
            !kept.contains(&root.to_string_lossy().into_owned()),
            "{kept}"
        );
        assert!(kept.contains("path = \"Outside_Map.png\""), "{kept}");
        assert!(kept.contains("path = \"in_mod.png\""), "{kept}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_own_list_is_never_overwritten() {
        let root = scratch("own");
        let (mod_folder, folder) = (root.join("mod"), root.join("var"));
        std::fs::create_dir_all(&mod_folder).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(LIST_FILE), "mine").unwrap();
        std::fs::write(folder.join("pic.png"), b"mine").unwrap();
        std::fs::write(mod_folder.join("pic.png"), b"theirs").unwrap();
        let old = mod_folder.join("views.toml");
        std::fs::write(&old, list_text(&["pic.png"])).unwrap();

        let told = move_old_list(&old, &folder, &mod_folder).unwrap();
        assert!(told.contains("references-from-mod.toml"), "{told}");
        assert_eq!(
            std::fs::read_to_string(folder.join(LIST_FILE)).unwrap(),
            "mine"
        );
        assert_eq!(std::fs::read(folder.join("pic.png")).unwrap(), b"mine");
        assert_eq!(std::fs::read(folder.join("pic-2.png")).unwrap(), b"theirs");
        assert!(folder.join("references-from-mod.toml").is_file());
        assert!(!old.exists());
        // Nothing to move: no line.
        assert_eq!(move_old_list(&old, &folder, &mod_folder), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_path_leading_out_of_the_mod_is_never_read() {
        let root = scratch("out");
        let (mod_folder, folder) = (root.join("mod"), root.join("var"));
        std::fs::create_dir_all(&mod_folder).unwrap();
        std::fs::write(root.join("secret.png"), b"secret").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("secret.png"), mod_folder.join("link.png")).unwrap();
        for path in [
            root.join("secret.png").to_string_lossy().into_owned(),
            "../secret.png".to_owned(),
            "link.png".to_owned(),
        ] {
            let before = std::fs::read_dir(&folder).map(Iterator::count).unwrap_or(0);
            let old = mod_folder.join("views.toml");
            std::fs::write(&old, list_text(&[&path])).unwrap();
            // `..` is refused by the list's own parse; a link and an absolute path by the move.
            let told = move_old_list(&old, &folder, &mod_folder).unwrap();
            let after = std::fs::read_dir(&folder).map(Iterator::count).unwrap_or(0);
            if told.contains("left in the mod") {
                assert!(old.exists(), "{told}");
                std::fs::remove_file(&old).unwrap();
                continue;
            }
            assert!(
                told.contains("secret.png not copied") || told.contains("link.png not copied"),
                "{told}"
            );
            assert!(told.contains("choose the picture again"), "{told}");
            assert!(
                !told.contains(&root.to_string_lossy().into_owned()),
                "{told}"
            );
            // Only the list was written: no picture came with it.
            assert!(!folder.join("secret.png").exists());
            assert!(after <= before + 2, "{before} {after}");
            let kept = std::fs::read_to_string(folder.join(LIST_FILE)).unwrap();
            assert!(!kept.contains("../") && !kept.contains(&root.to_string_lossy().into_owned()));
            std::fs::remove_file(folder.join(LIST_FILE)).ok();
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_list_that_cannot_be_read_is_left_in_the_mod() {
        let root = scratch("bad");
        let old = root.join("views.toml");
        std::fs::write(&old, "format = 99\n").unwrap();
        let told = move_old_list(&old, &root.join("var"), &root).unwrap();
        assert!(told.contains("left in the mod"), "{told}");
        assert!(old.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
