//! Saving the edits into a mod: the folder `mods/<id>/` (made, with its manifest, when it is not
//! there) gets the stage's edit list, or, for a stage of the mod's own, its course file. A mod that
//! is an archive is refused: archives are read, never written.

use crate::files::write_file::{GroupStep, write_group_atomic};
use rc2k_core::mods::id::ModId;
use rc2k_core::mods::overlay::FOLDER;
use rc2k_core::mods::stage::{self, StageDef, StageDetails};
use rc2k_core::stage_edit::check::course_problem;
use rc2k_core::stage_edit::edits::{EditList, file_name};
use rc2k_core::stage_edit::line_sidecar::Sidecar;
use std::path::PathBuf;

/// A file written whole or not at all, so an interrupted save leaves the old file and not a cut one.
fn write_atomic(path: &std::path::Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    crate::files::write_file::write_whole_atomic(path, bytes.as_ref())
}
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Whether a file of a mod was written or taken away since the mods were last read.
static WROTE: AtomicBool = AtomicBool::new(false);

/// How many times a file of a mod was written or taken away.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// A file of a mod was written or taken away.
fn wrote() {
    WROTE.store(true, Ordering::Relaxed);
    WRITES.fetch_add(1, Ordering::Release);
}

/// How many times the editor changed a mod's files: another number than before, they changed since.
pub(super) fn writes() -> u64 {
    WRITES.load(Ordering::Acquire)
}

/// Whether the editor changed a mod's files since this was last asked: the mods are read again
/// then (`mods::rescan`).
pub fn take_wrote() -> bool {
    WROTE.swap(false, Ordering::Relaxed)
}

/// The mods to switch on when the mods are next read (their ids): those the editor made, being
/// only what the player just made, and those the player asked the editor to switch on.
static SWITCH_ON: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The mod `id` is to be switched on when the mods are next read.
pub(super) fn switch_on_when_read(id: &str) {
    let mut ids = SWITCH_ON
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !ids.iter().any(|m| m == id) {
        ids.push(id.to_owned());
    }
}

/// The mods to switch on, taken: asked once, when the mods are read.
pub fn take_switch_on() -> Vec<String> {
    std::mem::take(
        &mut *SWITCH_ON
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

/// Whether the mod `id` is to be switched on when the mods are next read.
pub(super) fn switch_on_pending(id: &str) -> bool {
    SWITCH_ON
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .any(|m| m == id)
}

/// The most bytes of a mod's own file of play data the editor reads whole (a course).
pub(super) const MOST_FILE_BYTES: u64 = rc2k_core::programs::limits::MAX_FILE_BYTES;

/// The bytes of the plain file `path`, which is measured first: a link, a folder or a file over
/// `most` bytes is an error, and nothing of it is read. The mod's files are the mod author's, not
/// the player's: nothing here trusts how large they are.
pub(super) fn read_limited(path: &std::path::Path, most: u64) -> std::io::Result<Vec<u8>> {
    let refuse = |why: String| std::io::Error::new(std::io::ErrorKind::InvalidData, why);
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(refuse(format!("{} is not a plain file", path.display())));
    }
    if meta.len() > most {
        return Err(refuse(format!(
            "{} is {} bytes, more than the {most} the editor reads",
            path.display(),
            meta.len()
        )));
    }
    std::fs::read(path)
}

/// The same as text.
pub(super) fn read_text_limited(path: &std::path::Path, most: u64) -> std::io::Result<String> {
    String::from_utf8(read_limited(path, most)?).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("{} is not UTF-8 text", path.display()),
        )
    })
}

/// The folder the mods are in.
pub(super) fn mods_root() -> Result<PathBuf, String> {
    crate::mods::new_mod::mods_root()
}

/// The path of the edit list of `stage` in the mod `id`, with the mods folder it is under.
fn list_file(root: &std::path::Path, id: &ModId, stage: u32) -> PathBuf {
    let mut path = root.join(id.to_string());
    path.extend(file_name(stage).split('/'));
    path
}

/// A file of the sections the mod `mod_id` keeps for the game's stage `stage` (`srclvls/level<NN>`),
/// read from its folder whether the mod is switched on or not. `None`: the mod has no such folder
/// (or is an archive); the error: the file cannot be read.
pub(super) fn read_kept_sections_file(
    mod_id: &str,
    stage: u32,
    file: &str,
) -> Option<Result<Vec<u8>, String>> {
    let id = ModId::new(mod_id).ok()?;
    let folder = SectionsPlace::Game(stage).folder(&mods_root().ok()?.join(id.to_string()));
    let path = folder.join(file);
    path.is_file().then(|| {
        read_limited(&path, MOST_FILE_BYTES).map_err(|e| format!("{}: {e}", path.display()))
    })
}

/// The mods were changed by the editor (a file of a mod written): they are read again at its close.
pub(super) fn set_wrote() {
    wrote();
}

/// A mod folder the editor may write into.
pub(super) struct Opened {
    pub(super) id: ModId,
    pub(super) root: PathBuf,
    pub(super) folder: PathBuf,
    /// The folder was made now, with its manifest.
    pub(super) made: bool,
}

/// What a mod the editor makes for a save is described as, until its author says more.
const EDITS_DESCRIPTION: &str = "Stage edits made with the stage editor.";

/// The new mod the editor makes for a save into a mod `id` that is not there: a data mod.
fn new_mod_request(id: &str) -> rc2k_core::mods::new_mod::Request<'_> {
    rc2k_core::mods::new_mod::Request {
        id,
        description: Some(EDITS_DESCRIPTION),
        ..Default::default()
    }
}

/// A mod made on the player's asking (the shelf's "New mod..." window): switched on when the game
/// reads the mods again, as a mod made for a save is.
pub(super) fn make_mod(
    request: &rc2k_core::mods::new_mod::Request<'_>,
) -> Result<crate::mods::new_mod::Made, String> {
    let made = crate::mods::new_mod::make(request, &crate::mods::new_mod::places()?, None)?;
    switch_on_when_read(made.new.id.as_str());
    Ok(made)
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
        let at = crate::mods::new_mod::Places {
            mods_root: root.clone(),
            own_list: crate::mods::own_list::file(),
        };
        crate::mods::new_mod::make(&new_mod_request(id.as_str()), &at, None)?;
        made = true;
        switch_on_when_read(id.as_str());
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
        " (a new mod, switched on: the game sees it when the editor is closed)"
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
            wrote();
        }
        return Ok(format!(
            "no edits left of stage {}: its list in mods/{id} is gone",
            super::words::stage(list.stage)
        ));
    }
    let parent = file.parent().ok_or("the edit list has no folder")?;
    let text = list.to_text_with(&crate::mods::assets()).map_err(|e| e.0)?;
    // A list the stage load could not read back is not written.
    let most = rc2k_core::stage_edit::edits::MOST_BYTES;
    if text.len() >= most {
        return Err(format!(
            "the edits of stage {} make a list of {} bytes, and the game reads lists of less than {most}: make it a stage of the mod instead (New stage of a mod from this one)",
            super::words::stage(list.stage),
            text.len()
        ));
    }
    std::fs::create_dir_all(parent)
        .and_then(|()| write_atomic(&file, text))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    wrote();
    Ok(format!(
        "saved the edits of stage {} in mods/{id}: {} face(s) deleted, {} point(s) moved, {} face(s) and {} point(s) added, {} look(s) changed{}",
        super::words::stage(list.stage),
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
    files: StageFiles<'_>,
    new: bool,
) -> Result<String, String> {
    let StageFiles {
        course,
        lines,
        map,
        details,
        mending,
    } = files;
    let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
    // Checked before anything is written.
    let (manifest, wanted) = checked_manifest(&id, name, display, base, details, course)?;
    let Opened { folder, made, .. } = open_mod(mod_id)?;
    let stage_folder = folder.join("stages").join(name);
    if new && stage_folder.exists() {
        return Err(format!(
            "mods/{id} has a stage {name} already: open it to change it, or give the new one another name"
        ));
    }
    // A save that is refused from here on leaves no folder it made behind (an empty folder of
    // the stage's name would make the next try's stage "there already").
    let mut made_folders = MadeFolders::default();
    made_folders.make(&stage_folder)?;
    // A manifest the player wrote by hand is kept unless what it says differs from the editor's;
    // one that cannot be read is not written over.
    let manifest_file = stage_folder.join(stage::MANIFEST);
    let held = if manifest_file.exists() {
        let text = read_text_limited(&manifest_file, rc2k_core::mods::MOST_TEXT_BYTES as u64)
            .map_err(|e| format!("{}: {e}", manifest_file.display()))?;
        match StageDef::parse(&id, name, &text) {
            Ok(held) => Some(held),
            Err(_) if mending == Some(text.as_str()) => None,
            Err(e) => {
                return Err(format!(
                    "{} is not saved over: {e}",
                    manifest_file.display()
                ));
            }
        }
    } else {
        None
    };
    let lines_folder = folder.join(LINES_FOLDER).join(name);
    // Every file is made beside its place first and they take their places together, the course
    // first: a save that cannot finish changes nothing, and one a rename stops leaves the new
    // course with the old lines, which the next open reports, never new lines with an old course.
    let mut steps = vec![(stage_folder.join(stage::COURSE), GroupStep::Write(course))];
    if held.as_ref() != Some(&wanted) {
        steps.push((
            stage_folder.join(stage::MANIFEST),
            GroupStep::Write(manifest.as_bytes()),
        ));
    }
    let lines_text;
    match lines {
        LinesSave::Write(side) => {
            made_folders.make(&lines_folder)?;
            // The first line is the check number of the course the pair goes with.
            lines_text = format!("# check {}\n{}", side.check, side.list);
            steps.push((lines_folder.join(LINES_BASE), GroupStep::Write(&side.base)));
            steps.push((
                lines_folder.join(LINES_FILE),
                GroupStep::Write(lines_text.as_bytes()),
            ));
            steps.push((
                lines_folder.join(LINES_LAID),
                side.laid
                    .as_deref()
                    .map_or(GroupStep::Remove, GroupStep::Write),
            ));
        }
        LinesSave::Remove => {
            for file in [LINES_BASE, LINES_FILE, LINES_LAID] {
                steps.push((lines_folder.join(file), GroupStep::Remove));
            }
        }
        LinesSave::Keep => {}
    }
    if let Some(map) = map {
        // The stage's own route map (a stage with none is shown the base stage's).
        steps.push((stage_folder.join(stage::MAP), GroupStep::Write(map)));
    }
    let steps: Vec<_> = steps.iter().map(|(p, s)| (p.as_path(), *s)).collect();
    write_group_atomic(&steps).map_err(|e| e.to_string())?;
    made_folders.keep();
    wrote();
    // The sizes are for the log; the line tells the player what was kept.
    crate::program_log::log(&format!(
        "editor: stage {id}:{name} (made from stage {}) saved: course {} bytes, lines {} bytes, map {} bytes",
        super::words::stage(base),
        course.len(),
        match lines {
            LinesSave::Write(l) => l.base.len() + l.list.len(),
            LinesSave::Remove | LinesSave::Keep => 0,
        },
        map.map_or(0, <[u8]>::len)
    ));
    Ok(format!(
        "saved the stage {id}:{name} in mods/{id}{}{}{}",
        match lines {
            LinesSave::Write(_) => ", with its lines kept",
            LinesSave::Remove => "",
            LinesSave::Keep =>
                ", its lines on the disk (which could not be opened) left as they are",
        },
        if map.is_some() {
            if stage_folder.join(stage::MENU_PICTURE).exists() {
                ", and the plain minimap of its roads (Make the map draws the full one again)"
            } else {
                ", and its route map"
            }
        } else {
            ""
        },
        seen_note(made)
    ))
}

/// The stage's manifest as a save writes it, with what the game reads of it, once the stage is
/// one the game takes: the manifest as the game will read it, the course as the game will run
/// it, the clocks of the details for the course's timed places. The reason when it is not.
fn checked_manifest(
    id: &ModId,
    name: &str,
    display: &str,
    base: u32,
    details: &StageDetails,
    course: &[u8],
) -> Result<(String, StageDef), String> {
    let manifest = StageDef::manifest_with(display, base, details);
    let wanted = StageDef::parse(id, name, &manifest)?;
    if let Some(why) = course_problem(course) {
        return Err(why);
    }
    clocks_problem(details, course)?;
    Ok((manifest, wanted))
}

/// Why `save_stage` would refuse the stage for what it is (its names, `details` and `course`),
/// when it would: told before the save's long work is done for nothing.
pub fn stage_problem(
    mod_id: &str,
    name: &str,
    display: &str,
    base: u32,
    details: &StageDetails,
    course: &[u8],
) -> Result<(), String> {
    let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
    checked_manifest(&id, name, display, base, details, course).map(|_| ())
}

/// The folders a save made for its files: taken away again, when they are empty, unless the save
/// went through (`keep`).
#[derive(Default)]
struct MadeFolders(Vec<PathBuf>);

impl MadeFolders {
    /// The folder `folder` made with those above it that are missing; each one made is
    /// remembered, the outermost first.
    fn make(&mut self, folder: &std::path::Path) -> Result<(), String> {
        let mut missing: Vec<&std::path::Path> = folder
            .ancestors()
            .take_while(|path| !path.as_os_str().is_empty() && !path.exists())
            .collect();
        missing.reverse();
        for path in missing {
            std::fs::create_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
            self.0.push(path.to_owned());
        }
        Ok(())
    }

    /// The save went through: its folders stay.
    fn keep(&mut self) {
        self.0.clear();
    }
}

impl Drop for MadeFolders {
    fn drop(&mut self) {
        // The innermost first. Only an empty folder goes: one that holds anything is not this
        // save's to take away, and a folder that stays is told by the next save if it matters.
        for folder in self.0.iter().rev() {
            let _ = std::fs::remove_dir(folder);
        }
    }
}

/// What a save does with the lines kept beside a stage's course.
#[derive(Clone, Copy)]
pub enum LinesSave<'a> {
    /// These lines are written (and replace the earlier ones).
    Write(&'a Sidecar),
    /// The stage has no lines: an earlier pair is taken away.
    Remove,
    /// The lines on the disk could not be opened (the player has not chosen what to do with
    /// them): they are left as they are.
    Keep,
}

/// What a stage of a mod is saved with besides its names.
#[derive(Clone, Copy)]
pub struct StageFiles<'a> {
    /// The whole course file.
    pub course: &'a [u8],
    /// What becomes of the lines kept beside the course.
    pub lines: LinesSave<'a>,
    /// The stage's own route map (`map.sq`), when it has one.
    pub map: Option<&'a [u8]>,
    /// What the stage's manifest sets over its base stage's.
    pub details: &'a StageDetails,
    /// The stage's manifest as it was when the editor opened the stage to put it right (a stage of a
    /// refused mod): the one text the game cannot take that is saved over.
    pub mending: Option<&'a str>,
}

/// The reason the game would refuse the stage for its clocks (`details`' times, arcade clock and
/// measured runs against the timed places of `course`), as the mods' check says it: a save never
/// writes a stage the game then refuses.
fn clocks_problem(details: &StageDetails, course: &[u8]) -> Result<(), String> {
    match rc2k_core::mods::stage_timing::problem(details, course) {
        Some(why) => Err(format!(
            "the game would refuse the stage ({}: {why})",
            stage::MANIFEST
        )),
        None => Ok(()),
    }
}

/// The course of the stage `name` of the mod `mod_id` as it is saved.
pub fn saved_course(mod_id: &str, name: &str) -> Result<Vec<u8>, String> {
    let file = mods_root()?
        .join(mod_id.trim())
        .join("stages")
        .join(name)
        .join(stage::COURSE);
    if !file.is_file() {
        return Err(format!(
            "the stage {name} is not saved in mods/{mod_id} yet: save it first"
        ));
    }
    read_limited(&file, MOST_FILE_BYTES).map_err(|e| format!("{}: {e}", file.display()))
}

/// The details of the stage `name` of the mod `mod_id` written into its manifest, which the stage
/// must have (a stage saved before), checked against its saved course `course`; the line to tell
/// the player.
pub fn save_details(
    mod_id: &str,
    name: &str,
    display: &str,
    base: u32,
    details: &StageDetails,
    course: &[u8],
) -> Result<String, String> {
    let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
    let manifest = StageDef::manifest_with(display, base, details);
    StageDef::parse(&id, name, &manifest)?;
    clocks_problem(details, course)?;
    let Opened { folder, .. } = open_mod(mod_id)?;
    let stage_folder = folder.join("stages").join(name);
    if !stage_folder.is_dir() {
        return Err(format!(
            "the stage {name} is not saved in mods/{mod_id} yet: save it first"
        ));
    }
    let file = stage_folder.join(stage::MANIFEST);
    write_atomic(&file, manifest).map_err(|e| format!("{}: {e}", file.display()))?;
    wrote();
    Ok(format!("saved the details of the stage {id}:{name}"))
}

/// The manifest of the stage `name` of the mod `mod_id` as it is on the disk, if it can be read.
pub(super) fn manifest_text(mod_id: &str, name: &str) -> Option<String> {
    let file = mods_root()
        .ok()?
        .join(mod_id)
        .join("stages")
        .join(name)
        .join(stage::MANIFEST);
    read_text_limited(&file, rc2k_core::mods::MOST_TEXT_BYTES as u64).ok()
}

/// The folder of the mod the lines of a stage are kept in (a stage's own folder takes only the
/// files of a stage), by the stage's name.
const LINES_FOLDER: &str = "stage_lines";
/// The course without what the lines made (the lines of a stage are kept apart from it).
const LINES_BASE: &str = "lines.base";
/// What the road lines laid at their last Apply, before hand work (the stage's lines remember it).
const LINES_LAID: &str = "lines.laid";
/// The file that has the edit list over it, after a first line with the check number of the stage's
/// course.
const LINES_FILE: &str = "lines.toml";

/// The lines file of the stage `name` of the mod `mod_id`, as a path from the game's folder (for
/// the log).
pub fn lines_file_name(mod_id: &str, name: &str) -> String {
    format!("{FOLDER}/{mod_id}/{LINES_FOLDER}/{name}/{LINES_FILE}")
}

/// The lines kept beside the stage `name` of the mod `mod_id`, if it has any. Refused, with the
/// reason, a pair that cannot be read.
pub fn read_lines(mod_id: &str, name: &str) -> Result<Option<Sidecar>, String> {
    let folder = mods_root()?.join(mod_id).join(LINES_FOLDER).join(name);
    let file = folder.join(LINES_FILE);
    if !file.is_file() {
        return Ok(None);
    }
    let text = read_text_limited(&file, rc2k_core::mods::MOST_EDIT_TEXT_BYTES as u64)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let (first, list) = text.split_once('\n').unwrap_or((&text, ""));
    let check = first
        .strip_prefix("# check ")
        .and_then(|n| n.trim().parse::<u32>().ok())
        .ok_or_else(|| format!("{}: its first line is not the check number", file.display()))?;
    let base = read_limited(&folder.join(LINES_BASE), MOST_FILE_BYTES)
        .map_err(|e| format!("{}: {e}", folder.join(LINES_BASE).display()))?;
    let laid_file = folder.join(LINES_LAID);
    let laid = if laid_file.is_file() {
        Some(
            read_limited(&laid_file, MOST_FILE_BYTES)
                .map_err(|e| format!("{}: {e}", laid_file.display()))?,
        )
    } else {
        None
    };
    Ok(Some(Sidecar {
        base,
        list: list.to_owned(),
        check,
        laid,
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
    read_limited(&found, MOST_FILE_BYTES).map_err(|e| format!("{}: {e}", found.display()))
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
    write_atomic(&file, pcx).map_err(|e| format!("{}: {e}", file.display()))?;
    wrote();
    Ok(())
}

/// Whether the stage's folder in the mod `mod_id` holds `file`. Refused: the stage is not saved in the
/// mod yet.
pub fn stage_file_exists(mod_id: &str, stage_name: &str, file: &str) -> Result<bool, String> {
    // Only looked at: a mod that is not there is not made for the question.
    let id = ModId::new(mod_id).map_err(|e| format!("the mod's name: {e}"))?;
    let stage_folder = mods_root()?
        .join(id.to_string())
        .join("stages")
        .join(stage_name);
    if !stage_folder.is_dir() {
        return Err(format!(
            "the stage {stage_name} is not saved in mods/{mod_id} yet: save it first"
        ));
    }
    Ok(stage_folder.join(file).is_file())
}

/// Files of the stage's folder in the mod `mod_id` written together (its menu picture and its route
/// map): all take their places, or none does.
pub fn save_stage_files(
    mod_id: &str,
    stage_name: &str,
    files: &[(&str, &[u8])],
) -> Result<(), String> {
    for (file, _) in files {
        stage_file_exists(mod_id, stage_name, file)?;
    }
    let Opened { folder, .. } = open_mod(mod_id)?;
    let stage_folder = folder.join("stages").join(stage_name);
    let steps: Vec<_> = files
        .iter()
        .map(|(file, bytes)| (stage_folder.join(file), GroupStep::Write(bytes)))
        .collect();
    let steps: Vec<_> = steps.iter().map(|(p, s)| (p.as_path(), *s)).collect();
    write_group_atomic(&steps).map_err(|e| e.to_string())?;
    wrote();
    // The stage page may hold the old picture.
    crate::menu::route_page::forget_menu_pictures();
    Ok(())
}

/// A file of the stage's folder in the mod `mod_id` written (`Some`) or taken away (`None`; nothing
/// happens when it is not there). Refused, with the reason: a stage not saved in the mod yet, a file
/// that cannot be written.
pub fn put_stage_file(
    mod_id: &str,
    stage_name: &str,
    file: &str,
    bytes: Option<&[u8]>,
) -> Result<(), String> {
    stage_file_exists(mod_id, stage_name, file)?;
    let Opened { folder, .. } = open_mod(mod_id)?;
    let path = folder.join("stages").join(stage_name).join(file);
    let step = bytes.map_or(GroupStep::Remove, GroupStep::Write);
    write_group_atomic(&[(path.as_path(), step)]).map_err(|e| e.to_string())?;
    wrote();
    Ok(())
}

/// Where a stage's sections are kept in a mod.
#[derive(Clone, Copy)]
pub enum SectionsPlace<'a> {
    /// A stage of the mod: its folder `stages/<name>`.
    Stage(&'a str),
    /// A stage of the game the mod edits: `srclvls/level<NN>`, beside the edit list.
    Game(u32),
}

impl SectionsPlace<'_> {
    /// The folder, from the mod's.
    fn folder(self, mod_folder: &std::path::Path) -> PathBuf {
        match self {
            SectionsPlace::Stage(name) => mod_folder.join("stages").join(name),
            SectionsPlace::Game(stage) => {
                mod_folder.join("srclvls").join(format!("level{stage:02}"))
            }
        }
    }

    /// How the player's line names the place.
    fn shown(self, mod_id: &str) -> String {
        match self {
            SectionsPlace::Stage(name) => format!("mods/{mod_id}/stages/{name}"),
            SectionsPlace::Game(stage) => format!("mods/{mod_id}/srclvls/level{stage:02}"),
        }
    }
}

/// The stage's sections written into its folder in the mod `mod_id`: `sections.toml` and the look
/// files `saved` names, and the look files nothing names any more taken away. With `saved` none,
/// the sections' file and the look files in `held` (what the folder had) are taken away. The line
/// to tell the player. Refused, with the reason: a stage of the mod not saved in it yet, a file
/// that cannot be written.
pub fn save_sections(
    mod_id: &str,
    place: SectionsPlace<'_>,
    saved: Option<&rc2k_core::stage_edit::sections::Saved>,
    held: &[String],
) -> Result<String, String> {
    use rc2k_core::mods::sections::{FILE, is_look_file};
    let Opened { folder, .. } = open_mod(mod_id)?;
    let stage_folder = place.folder(&folder);
    let shown = place.shown(mod_id);
    match (place, saved.is_some()) {
        (SectionsPlace::Stage(name), _) if !stage_folder.is_dir() => {
            return Err(format!(
                "the stage {name} is not saved in mods/{mod_id} yet: save it first"
            ));
        }
        (SectionsPlace::Game(_), true) => std::fs::create_dir_all(&stage_folder)
            .map_err(|e| format!("{}: {e}", stage_folder.display()))?,
        _ => {}
    }
    let take_away = |file: &str| -> Result<(), String> {
        let path = stage_folder.join(file);
        if (is_look_file(file) || file == FILE) && path.is_file() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    };
    let write = |file: &str, bytes: &[u8]| -> Result<(), String> {
        let path = stage_folder.join(file);
        write_atomic(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    let line = match saved {
        Some(saved) => {
            for (file, bytes) in &saved.looks {
                write(file, bytes)?;
            }
            write(FILE, saved.text.as_bytes())?;
            for file in &saved.gone {
                take_away(file)?;
            }
            format!(
                "{} section(s) saved in {shown} with {} look file(s)",
                saved.text.matches("[[section]]").count(),
                saved.looks.len()
            )
        }
        None => {
            take_away(FILE)?;
            for file in held {
                take_away(file)?;
            }
            format!("no sections now: their files in {shown} are gone")
        }
    };
    wrote();
    Ok(line)
}

/// What a mod's `rallies/` folder holds: each file's rally id and the file's text (or why it
/// could not be read), by id. A mod with no such folder (or that is an archive) has none.
pub(super) fn read_rally_files(mod_id: &str) -> Vec<(String, Result<String, String>)> {
    use rc2k_core::mods::rally::{ENDING, FOLDER};
    let Ok(root) = mods_root() else {
        return Vec::new();
    };
    let folder = root.join(mod_id).join(FOLDER.trim_end_matches('/'));
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, Result<String, String>)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_suffix(ENDING)?.to_owned();
            let text = read_text_limited(&entry.path(), rc2k_core::mods::MOST_TEXT_BYTES as u64)
                .map_err(|e| e.to_string());
            Some((id, text))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// The stages the mod `mod_id` holds in its `stages/` folder, read from the files whether the mod
/// is switched on or not: each stage's name inside the mod and its display name, or why its
/// manifest could not be read.
pub(super) fn read_own_stages(mod_id: &str) -> Vec<(String, Result<String, String>)> {
    let (Ok(id), Ok(root)) = (ModId::new(mod_id), mods_root()) else {
        return Vec::new();
    };
    let folder = root.join(mod_id).join(stage::FOLDER.trim_end_matches('/'));
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, Result<String, String>)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let manifest = entry.path().join(stage::MANIFEST);
            let def = read_text_limited(&manifest, rc2k_core::mods::MOST_TEXT_BYTES as u64)
                .map_err(|e| format!("{}: {e}", manifest.display()))
                .and_then(|text| {
                    StageDef::parse(&id, &name, &text)
                        .map_err(|e| format!("{}: {e}", manifest.display()))
                });
            Some((name, def.map(|def| def.name)))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// The rally `id`'s file, `text`, written into the mod `mod_id` (made, with its manifest, when it
/// is not there): the line to tell the player.
pub(super) fn save_rally(mod_id: &str, id: &str, text: &str) -> Result<String, String> {
    use rc2k_core::mods::rally::{ENDING, FOLDER};
    let Opened { folder, made, .. } = open_mod(mod_id)?;
    let rallies = folder.join(FOLDER.trim_end_matches('/'));
    let file = rallies.join(format!("{id}{ENDING}"));
    std::fs::create_dir_all(&rallies)
        .and_then(|()| write_atomic(&file, text))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    wrote();
    Ok(format!(
        "saved the rally {id} in mods/{mod_id}{}",
        seen_note(made)
    ))
}

/// The rally `id`'s file taken away from the mod `mod_id`.
pub(super) fn delete_rally(mod_id: &str, id: &str) -> Result<String, String> {
    use rc2k_core::mods::rally::{ENDING, FOLDER};
    let Opened { folder, .. } = open_mod(mod_id)?;
    let file = folder
        .join(FOLDER.trim_end_matches('/'))
        .join(format!("{id}{ENDING}"));
    std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    wrote();
    Ok(format!("deleted the rally {id} of mods/{mod_id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_save_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_save_that_is_refused_leaves_no_folder_it_made() {
        let dir = folder("refused");
        let there = dir.join("stages");
        std::fs::create_dir(&there).unwrap();
        {
            let mut made = MadeFolders::default();
            made.make(&there.join("new_stage")).unwrap();
            made.make(&dir.join("stage_lines").join("new_stage"))
                .unwrap();
            assert!(dir.join("stage_lines").join("new_stage").is_dir());
            // Refused: the folders are let go without `keep`.
        }
        assert!(!there.join("new_stage").exists());
        assert!(
            !dir.join("stage_lines").exists(),
            "the folder above, made too"
        );
        assert!(there.is_dir(), "a folder that was there stays");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_that_holds_a_file_or_was_there_before_stays() {
        let dir = folder("kept");
        let stage = dir.join("stages").join("s");
        {
            let mut made = MadeFolders::default();
            made.make(&stage).unwrap();
            // A rename the system stopped half way left the course in its place.
            std::fs::write(stage.join("cdat00c"), b"course").unwrap();
        }
        assert!(stage.join("cdat00c").is_file());
        {
            let mut made = MadeFolders::default();
            made.make(&stage).unwrap();
            std::fs::remove_file(stage.join("cdat00c")).unwrap();
        }
        assert!(
            stage.is_dir(),
            "not made by that save: not its to take away"
        );
        {
            let mut made = MadeFolders::default();
            made.make(&dir.join("stage_lines").join("s")).unwrap();
            made.keep();
        }
        assert!(
            dir.join("stage_lines").join("s").is_dir(),
            "the save went through"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
