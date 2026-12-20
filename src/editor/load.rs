//! A stage's edit lists applied as the stage loads (`race::course_data::load_level`): the files
//! `srclvls\levelNN\cdat00c.edit.toml` of the mods in force, put together by the mods' registry
//! (`mods::edit_list`: in the mods' order, a mod that overlaps an earlier one refused at start).
//! A stage no mod has a list for loads as the game has it. The stage editor asks for the course
//! as the file holds it (`hold_raw`), with the edits left for it to show, and keeps the bytes it
//! was given (`take_raw`).

use crate::errors::{BadInput, Recover, Refused};
use rc2k_core::stage_edit::check::TEXTURES;
#[cfg(debug_ui)]
use rc2k_core::stage_edit::edits::{EditList, MOST_BYTES};
#[cfg(debug_ui)]
use std::sync::Mutex;
#[cfg(debug_ui)]
use std::sync::atomic::{AtomicBool, Ordering};

/// The suffix of the edit list's name after the course file's.
#[cfg(debug_ui)]
const SUFFIX: &[u8] = b".edit.toml";

/// What the player is told when a stage's edit list cannot be applied.
const NOT_APPLIED: Recover =
    Recover("The edit list of the stage does not fit its course file (see rc2k.log).");

/// The editor is open: courses load as their files hold them.
#[cfg(debug_ui)]
static RAW: AtomicBool = AtomicBool::new(false);

/// The course file last loaded while `RAW` was on.
#[cfg(debug_ui)]
static LOADED: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// The course file the editor has made for the next load (its edits in it): loaded in the place of the
/// stage's own while `RAW` is on.
#[cfg(debug_ui)]
static ENGINE_FILE: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// The next stage load, while the editor is open, reads this course file in place of the stage's own.
#[cfg(debug_ui)]
pub fn give_engine_file(file: Option<Vec<u8>>) {
    *ENGINE_FILE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = file;
}

/// The courses load as their files hold them (the editor is open), or as the game plays them.
#[cfg(debug_ui)]
pub fn hold_raw(on: bool) {
    RAW.store(on, Ordering::Relaxed);
    if !on {
        *LOADED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        give_engine_file(None);
    }
}

/// The course file last loaded as it is (once).
#[cfg(debug_ui)]
pub fn take_raw() -> Option<Vec<u8>> {
    LOADED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// The course a program built, as the next load reads it. While the editor is open the load keeps it
/// as it is (`take_raw`) and reads the editor's own course in its place when it has made one
/// (`give_engine_file`).
pub fn program_course(built: &[u8]) -> Vec<u8> {
    #[cfg(debug_ui)]
    if RAW.load(Ordering::Relaxed) {
        *LOADED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(built.to_vec());
        let given = ENGINE_FILE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(given) = given {
            return given;
        }
    }
    built.to_vec()
}

/// The path of the edit list of the course at `course_path` (the game's own style of path).
#[cfg(debug_ui)]
pub fn list_path(course_path: &[u8]) -> Vec<u8> {
    [course_path, SUFFIX].concat()
}

/// Reads the edit list at `path`: `None` where there is no file.
#[cfg(debug_ui)]
pub fn read_list(path: &[u8]) -> Result<Option<EditList>, Refused> {
    if !crate::files::file_exists::file_exists(path)? {
        return Ok(None);
    }
    let mut bytes = vec![0u8; MOST_BYTES];
    let read = crate::files::read_file::read_file_into(path, &mut bytes, 0)?;
    let (true, Some(count)) = (read.ok, read.bytes_read) else {
        return Err(refuse(&String::from_utf8_lossy(path), "it cannot be read"));
    };
    if count as usize >= MOST_BYTES {
        return Err(refuse(&String::from_utf8_lossy(path), "it is too large"));
    }
    let text = std::str::from_utf8(&bytes[..count as usize])
        .map_err(|_| refuse(&String::from_utf8_lossy(path), "it is not UTF-8 text"))?;
    EditList::parse_with(text, &crate::mods::assets())
        .map(Some)
        .map_err(|e| refuse(&String::from_utf8_lossy(path), &e.0))
}

fn refuse(what: &str, why: &str) -> Refused {
    crate::program_log::log(&format!("editor: the edit list {what}: {why}"));
    NOT_APPLIED.into()
}

/// The stage's settings as its files give them: the game's `localdat`, then the one in `srclvls`
/// laid over it, as the stage load reads them.
pub fn stage_prefs_file(
    stage: u32,
) -> Result<rc2k_core::race::stage_files::StagePrefsFile, Refused> {
    use rc2k_core::race::stage_files::{PREFS_SIZE, StagePrefsFile};
    let mut prefs = StagePrefsFile::from_held(&[0; PREFS_SIZE])?;
    for folder in ["files\\levels", "srclvls"] {
        let path = format!("{folder}\\level{stage:02}\\localdat").into_bytes();
        let mut file = vec![0u8; PREFS_SIZE];
        let read = crate::files::read_whole_file::read_whole_file_len(&path, &mut file)?;
        prefs.overlay(&file[..read]);
    }
    Ok(prefs)
}

/// The stage's texture table as its settings files give it.
pub fn texture_table(stage: u32) -> Result<[u32; TEXTURES], Refused> {
    Ok(stage_prefs_file(stage)?.texture_kinds())
}

/// The stage a course file's path is of (`srclvls\level41\cdat00c`: 41).
fn stage_of(course_path: &[u8]) -> Result<u32, Refused> {
    const AT: usize = 13;
    let digits = course_path
        .get(AT..AT + 2)
        .filter(|d| d.iter().all(u8::is_ascii_digit))
        .ok_or(BadInput("a course file's path without its stage's number"))?;
    Ok(u32::from(digits[0] - b'0') * 10 + u32::from(digits[1] - b'0'))
}

/// The course file `file` of the game's stage `stage` with `list` applied, as a race applies it.
/// The reason when the list does not fit the course or names a texture the stage does not have.
fn edit(
    stage: u32,
    list: &rc2k_core::stage_edit::edits::EditList,
    file: &[u8],
) -> Result<Vec<u8>, String> {
    let table =
        texture_table(stage).map_err(|_| "the stage's textures are not known".to_owned())?;
    list.check_textures(&table).map_err(|e| e.0)?;
    list.apply_to_file_with(file, &crate::mods::assets())
        .map_err(|e| e.0)
}

/// The course file of the game's stage `stage` as it will be raced: `file` with the edit lists of
/// the mods in force applied, in the same order and under the same rules as a race applies them
/// (`file` itself when no mod has a list for the stage). A course builder reads stages through this.
/// The reason when the lists do not fit the course.
pub fn raced_course(stage: u32, file: Vec<u8>) -> Result<Vec<u8>, String> {
    match crate::mods::edit_list(stage) {
        Some(list) => edit(stage, &list, &file),
        None => Ok(file),
    }
}

/// `file` made `course` followed by zeros up to the room it had (as a course file is read into its
/// room), or `course` whole where it is longer: its length. Refused: a course larger than the
/// game's room for a mod's course.
fn put(file: &mut Vec<u8>, course: &[u8], what: &str) -> Result<usize, Refused> {
    use rc2k_core::race::loading::MOD_COURSE_ROOM;
    if course.len() > MOD_COURSE_ROOM {
        return Err(refuse(
            what,
            &format!(
                "the edited course is {} bytes, larger than the game's room for a course ({MOD_COURSE_ROOM})",
                course.len()
            ),
        ));
    }
    let room = file.len().max(course.len());
    file.clear();
    file.extend_from_slice(course);
    file.resize(room, 0);
    Ok(course.len())
}

/// The course file in `file[..length]` with its stage's edit list applied, if a mod has one: the
/// file is changed in place (grown past its room when the edits make it longer) and its new length
/// given. Refused (the stage does not load): a list that does not fit the course, or the edited
/// course larger than the game's room for a mod's course.
pub fn apply(course_path: &[u8], file: &mut Vec<u8>, length: usize) -> Result<usize, Refused> {
    #[cfg(debug_ui)]
    if RAW.load(Ordering::Relaxed) {
        *LOADED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(file[..length].to_vec());
        let given = ENGINE_FILE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let Some(given) = given else {
            return Ok(length);
        };
        return put(
            file,
            &given,
            &format!("of stage {}", stage_of(course_path)?),
        );
    }
    // A stage of a mod is a course of its own: the lists are for the game's stage of that number.
    if crate::mods::stage_redirect::current().is_some() {
        crate::race::sections::note_game_stage(None);
        return Ok(length);
    }
    let stage = stage_of(course_path)?;
    crate::race::sections::note_game_stage(Some(stage));
    let Some(list) = crate::mods::edit_list(stage) else {
        return Ok(length);
    };
    let what = format!("of stage {stage}");
    let edited = edit(stage, &list, &file[..length]).map_err(|why| refuse(&what, &why))?;
    let length = put(file, &edited, &what)?;
    crate::program_log::log(&format!(
        "editor: stage {stage}: by the mods' edit lists {} face(s) taken away, {} point(s) moved, \
         {} face(s) and {} point(s) added, {} face(s) changed",
        list.removed.len(),
        list.moved.len(),
        list.added_faces.len(),
        list.added_points.len(),
        list.changed.len()
    ));
    Ok(length)
}
