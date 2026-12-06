//! Saving the edits into a mod: the folder `mods/<id>/` (made, with its manifest, when it is not
//! there) gets the stage's edit list, or, for a stage of the mod's own, its course file. A mod that
//! is an archive is refused: archives are read, never written.

use rc2k_core::mods::id::ModId;
use rc2k_core::mods::overlay::FOLDER;
use rc2k_core::mods::stage::{self, StageDef};
use rc2k_core::stage_edit::check::course_problem;
use rc2k_core::stage_edit::edits::{EditList, file_name};
use rc2k_core::stage_edit::line_sidecar::Sidecar;
use rc2k_core::stage_edit::mod_folder::manifest_text;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether a file of a mod was written or taken away since the mods were last read.
static WROTE: AtomicBool = AtomicBool::new(false);

/// Whether the editor changed a mod's files since this was last asked: the mods are read again
/// then (`mods::rescan`).
pub fn take_wrote() -> bool {
    WROTE.swap(false, Ordering::Relaxed)
}

/// The folder the mods are in.
pub(super) fn mods_root() -> Result<PathBuf, String> {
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

/// The mods were changed by the editor (a file of a mod written): they are read again at its close.
pub(super) fn set_wrote() {
    WROTE.store(true, Ordering::Relaxed);
}

/// A mod folder the editor may write into.
pub(super) struct Opened {
    pub(super) id: ModId,
    pub(super) root: PathBuf,
    pub(super) folder: PathBuf,
    /// The folder was made now, with its manifest.
    pub(super) made: bool,
}

/// The mod `mod_id`'s folder, made with a manifest when it is not there. Refused, with the
/// reason: a name that is not a mod's, an archive, a folder that is not a mod's, a folder that
/// cannot be made.
pub(super) fn open_mod(mod_id: &str) -> Result<Opened, String> {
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
    Ok(Opened {
        id,
        root,
        folder,
        made,
    })
}

/// What the player is told after a save, about when the game sees it.
fn seen_note(made: bool) -> &'static str {
    if made {
        " (a new mod: switch it on in the advanced options; the game sees it when the editor is closed)"
    } else {
        " (the game sees it when the editor is closed)"
    }
}

/// Writes `list` into the mod `mod_id`: the line to tell the player. A list with nothing in it
/// takes the mod's file away. Refused, with the reason: a name that is not a mod's, an archive,
/// a folder that is not a mod's, a file that cannot be written.
pub fn save(list: &EditList, mod_id: &str) -> Result<String, String> {
    let Opened { id, root, made, .. } = open_mod(mod_id)?;
    let file = list_file(&root, &id, list.stage);
    if list.is_empty() {
        if file.exists() {
            std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            WROTE.store(true, Ordering::Relaxed);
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
    WROTE.store(true, Ordering::Relaxed);
    Ok(format!(
        "saved the edits of stage {} in mods/{id}: {} face(s) taken away, {} point(s) moved, {} face(s) and {} point(s) added, {} look(s) changed{}",
        list.stage,
        list.removed.len(),
        list.moved.len(),
        list.added_faces.len(),
        list.added_points.len(),
        list.changed.len(),
        seen_note(made)
    ))
}

/// A whole stage written into the mod `mod_id`: `stages/<name>/cdat00c` is `course`, and the
/// manifest `stages/<name>/stage.toml` is made when the stage is not there (`display` and `base`
/// are for it). With `new` the stage must not be there yet. Refused, with the reason, a course the
/// game cannot run as a stage or a stage that is there when it is to be new.
pub fn save_stage(
    mod_id: &str,
    name: &str,
    display: &str,
    base: u32,
    course: &[u8],
    new: bool,
    lines: Option<&Sidecar>,
) -> Result<String, String> {
    let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
    // Checked before anything is written: the manifest as the game will read it, the course as the
    // game will run it.
    let manifest = StageDef::manifest_text(display, base);
    StageDef::parse(&id, name, &manifest)?;
    if let Some(why) = course_problem(course) {
        return Err(why);
    }
    let Opened { folder, made, .. } = open_mod(mod_id)?;
    let stage_folder = folder.join("stages").join(name);
    if new && stage_folder.exists() {
        return Err(format!(
            "mods/{id} has a stage {name} already: open it to change it, or give the new one another name"
        ));
    }
    std::fs::create_dir_all(&stage_folder)
        .and_then(|()| std::fs::write(stage_folder.join(stage::COURSE), course))
        .map_err(|e| format!("{}: {e}", stage_folder.display()))?;
    let manifest_file = stage_folder.join(stage::MANIFEST);
    if !manifest_file.exists() {
        std::fs::write(&manifest_file, manifest)
            .map_err(|e| format!("{}: {e}", manifest_file.display()))?;
    }
    write_lines(&folder.join(LINES_FOLDER).join(name), lines)?;
    WROTE.store(true, Ordering::Relaxed);
    Ok(format!(
        "saved the stage {id}:{name} (made from stage {base}) in mods/{id}, {} bytes{}{}",
        course.len(),
        lines.map_or_else(String::new, |l| format!(
            ", with its lines kept ({} bytes beside it)",
            l.base.len() + l.list.len()
        )),
        seen_note(made)
    ))
}

/// What the lines of a stage are kept in, apart from its course: the course without what they made
/// and a file that has the edit list over it, after a first line with the check number of the stage's
/// course.
/// The folder of the mod they are in (a stage's own folder takes only the files of a stage), by
/// the stage's name.
const LINES_FOLDER: &str = "stage_lines";
const LINES_BASE: &str = "lines.base";
const LINES_FILE: &str = "lines.toml";

/// The lines of a stage written into its folder, or an earlier pair taken away when there are none.
fn write_lines(stage_folder: &std::path::Path, lines: Option<&Sidecar>) -> Result<(), String> {
    let (base, file) = (stage_folder.join(LINES_BASE), stage_folder.join(LINES_FILE));
    let Some(side) = lines else {
        for path in [&base, &file] {
            if path.exists() {
                std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        return Ok(());
    };
    // The first line is the check number of the course the pair goes with; the rest is the list.
    let text = format!("# check {}\n{}", side.check, side.list);
    std::fs::create_dir_all(stage_folder)
        .and_then(|()| std::fs::write(&base, &side.base))
        .and_then(|()| std::fs::write(&file, text))
        .map_err(|e| format!("{}: {e}", stage_folder.display()))
}

/// The lines kept beside the stage `name` of the mod `mod_id`, if it has any. Refused, with the
/// reason, a pair that cannot be read.
pub fn read_lines(mod_id: &str, name: &str) -> Result<Option<Sidecar>, String> {
    let folder = mods_root()?.join(mod_id).join(LINES_FOLDER).join(name);
    let file = folder.join(LINES_FILE);
    if !file.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let (first, list) = text.split_once('\n').unwrap_or((&text, ""));
    let check = first
        .strip_prefix("# check ")
        .and_then(|n| n.trim().parse::<u32>().ok())
        .ok_or_else(|| format!("{}: its first line is not the check number", file.display()))?;
    let base = std::fs::read(folder.join(LINES_BASE))
        .map_err(|e| format!("{}: {e}", folder.join(LINES_BASE).display()))?;
    Ok(Some(Sidecar {
        base,
        list: list.to_owned(),
        check,
    }))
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

/// The bytes of the picture file `path` the player named: as a path from the game's folder, else
/// in the mod's folder `mods/<mod_id>`. Refused, with the reason: a name that is no file, one that
/// cannot be read.
pub fn read_picture_file(mod_id: &str, path: &str) -> Result<Vec<u8>, String> {
    let as_given = PathBuf::from(path);
    let in_mod = mods_root().ok().map(|root| root.join(mod_id).join(path));
    let found = [Some(as_given.clone()), in_mod]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            format!("{path} is not a file (tried it as given and inside mods/{mod_id})")
        })?;
    std::fs::read(&found).map_err(|e| format!("{}: {e}", found.display()))
}

/// The stage's own picture `number` written into the stage's folder in the mod `mod_id` (a PCX).
pub fn save_stage_picture(
    mod_id: &str,
    stage_name: &str,
    number: u32,
    pcx: &[u8],
) -> Result<(), String> {
    let Opened { folder, .. } = open_mod(mod_id)?;
    let stage_folder = folder.join("stages").join(stage_name);
    if !stage_folder.is_dir() {
        return Err(format!(
            "the stage {stage_name} is not saved in mods/{mod_id} yet: save it first"
        ));
    }
    let file = stage_folder.join(stage::picture_file(number));
    std::fs::write(&file, pcx).map_err(|e| format!("{}: {e}", file.display()))?;
    WROTE.store(true, Ordering::Relaxed);
    Ok(())
}
