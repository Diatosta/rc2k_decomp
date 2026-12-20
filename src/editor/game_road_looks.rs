//! The ready-made road looks of the game's own stages, read from the player's install
//! (`rc2k_core::stage_edit::game_road_looks`): the stages' courses, texture tables and the game's
//! texture records are read on a thread of their own the first time a list of road looks is shown,
//! the looks kept in `var/rc2k_game_road_looks.toml` and read from there while the game's files are
//! as they were. The looks are named by the game's text (the stage names) when they come in.

use super::state::Editor;
use crate::owners::Owners;
use crate::programs::game_files::unpacked;
use rc2k_core::files::ansi::ansi_text;
use rc2k_core::gfx::big_picture::{BigPicture, decode};
use rc2k_core::mods::rally::COURSES;
use rc2k_core::programs::host::FileError;
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::race::stage_files::{KIND_RECORD, PREFS_SIZE, StagePrefsFile};
use rc2k_core::stage_edit::default_lists::surfaces_of;
use rc2k_core::stage_edit::game_road_looks::{
    GameLook, Group, MOST_BYTES, StageRoute, cache_text, gather, grouped, install_key, read_cache,
    see_through,
};
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::road_preset::built_in;
use rc2k_core::stage_edit::road_scan::route_steps;
use rc2k_core::stage_edit::thumbnail::region;
use rc2k_core::stage_edit::wall_preset::Slot;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

/// The cache of the looks, in the game's own path form.
const CACHE: &[u8] = b"var\\rc2k_game_road_looks.toml";

/// Where the looks are.
#[derive(Default)]
enum State {
    /// Not asked for yet.
    #[default]
    Idle,
    /// Being read on a thread of their own.
    Reading(Receiver<Result<Vec<GameLook>, String>>, Instant),
    /// Read, not named yet (the names need the game's text, on the editor's own thread).
    Read(Vec<GameLook>),
    /// Named and grouped by region, ready to be listed.
    Ready(Vec<Group>),
    /// Why they could not be read.
    Failed(String),
}

/// The game's road looks as the editor has them.
#[derive(Default)]
pub struct GameLooks {
    state: State,
}

/// What a list of looks shows of the game's.
pub(super) enum Shown<'a> {
    /// Being read: the note to show.
    Reading,
    Ready(&'a [Group]),
    Failed(&'a str),
}

impl GameLooks {
    /// The looks as they are now; asks for them the first time.
    pub(super) fn shown(&mut self) -> Shown<'_> {
        if matches!(self.state, State::Idle) {
            self.start();
        }
        match &self.state {
            State::Ready(groups) => Shown::Ready(groups),
            State::Failed(why) => Shown::Failed(why),
            _ => Shown::Reading,
        }
    }

    /// The looks, once read and named.
    #[cfg(feature = "remote")]
    pub(super) fn groups(&self) -> &[Group] {
        match &self.state {
            State::Ready(groups) => groups,
            _ => &[],
        }
    }

    fn start(&mut self) {
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // The editor may have closed meanwhile: nobody to tell is no fault.
            let _ = send.send(read_or_scan());
        });
        self.state = State::Reading(receive, Instant::now());
    }
}

/// Takes in the looks when the thread has read them, and names them by the game's text; once a frame.
pub(super) fn tick(o: &Owners<'static>, editor: &mut Editor) {
    let game = &mut editor.lines.road_presets.game;
    if let State::Reading(receive, started) = &game.state {
        let answer = match receive.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("the reading of the game's stages ended without an answer".to_owned())
            }
        };
        crate::program_log::log(&format!(
            "editor: the game's road looks: {} ({} ms)",
            match &answer {
                Ok(looks) => format!("{} read", looks.len()),
                Err(why) => format!("not read: {why}"),
            },
            started.elapsed().as_millis()
        ));
        game.state = match answer {
            Ok(looks) => State::Read(looks),
            Err(why) => State::Failed(why),
        };
    }
    if let State::Read(looks) = &game.state {
        let o = *o;
        let name = |course: u32| match super::list::stage_name(o, course) {
            Ok(bytes) => ansi_text(&bytes),
            Err(why) => {
                crate::program_log::log(&format!(
                    "editor: stage {course}'s name is not in the game's text: {}",
                    why.0
                ));
                super::words::stage(course)
            }
        };
        let favourites: Vec<_> = built_in().into_iter().map(|b| b.preset).collect();
        game.state = State::Ready(grouped(looks, &name, &favourites));
    }
}

/// A file of the game's own that the looks are read from (never a mod's), as the disk has it.
fn host(path: &str) -> Result<std::path::PathBuf, String> {
    let resolved = crate::files::resolve_path::resolve_game_own(path.as_bytes())
        .map_err(|e| format!("{path}: {}", e.0))?;
    Ok(crate::files::host_path(&resolved))
}

/// The game's files the looks are read from: each stage's course and settings, and the texture
/// records.
fn sources() -> Vec<String> {
    let mut paths: Vec<String> = COURSES
        .iter()
        .flat_map(|course| {
            [
                format!("files\\levels\\level{course:02}\\cdat00c.sq"),
                format!("files\\levels\\level{course:02}\\localdat"),
            ]
        })
        .collect();
    paths.extend(
        crate::mods::road_surfaces::TEXTURE_INFO_FILES
            .iter()
            .map(|(path, _)| ansi_text(path)),
    );
    paths
}

/// The key of the game's files as the disk has them now (`install_key`).
pub(super) fn key_now(paths: &[String]) -> u64 {
    let facts: Vec<(String, Option<(u64, u64)>)> = paths
        .iter()
        .map(|path| {
            let facts = host(path)
                .ok()
                .and_then(|at| std::fs::metadata(at).ok())
                .map(|m| {
                    let time = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_nanos() as u64);
                    (m.len(), time)
                });
            (path.clone(), facts)
        })
        .collect();
    install_key(&facts)
}

/// The looks: from the cache when the game's files are as they were when it was written, else read
/// from the files and the cache written again.
fn read_or_scan() -> Result<Vec<GameLook>, String> {
    let paths = sources();
    let key = key_now(&paths);
    let cache = crate::files::host_path(CACHE);
    match std::fs::read_to_string(&cache) {
        Ok(text) => match read_cache(&text, key) {
            Ok(Some(looks)) => return Ok(looks),
            Ok(None) => {}
            Err(why) => crate::program_log::log(&format!(
                "editor: var/rc2k_game_road_looks.toml is made again: {}",
                why.0
            )),
        },
        Err(e) if crate::files::is_no_such_file(&e) => {}
        Err(e) => crate::program_log::log(&format!(
            "editor: var/rc2k_game_road_looks.toml is made again: {e}"
        )),
    }
    let looks = scan()?;
    let written = cache_text(key, &looks)
        .map_err(|e| e.0)
        .and_then(|text| {
            (text.len() <= MOST_BYTES)
                .then_some(text)
                .ok_or_else(|| "the looks are too many for the cache file".to_owned())
        })
        .and_then(|text| {
            crate::files::write_file::write_whole_atomic(&cache, text.as_bytes())
                .map_err(|e| e.to_string())
        });
    if let Err(why) = written {
        crate::program_log::log(&format!(
            "editor: var/rc2k_game_road_looks.toml is not written: {why}"
        ));
    }
    Ok(looks)
}

/// The looks read from the game's stages. A stage whose files are not there (an install without
/// it) is left out; one that is there and does not read is the reason the looks are not read.
pub fn scan() -> Result<Vec<GameLook>, String> {
    let info = {
        let mut files = Vec::new();
        for (path, _) in crate::mods::road_surfaces::TEXTURE_INFO_FILES {
            let path = ansi_text(path);
            files.push(std::fs::read(host(&path)?).map_err(|e| format!("{path}: {e}"))?);
        }
        crate::mods::road_surfaces::texture_info_of(&files[0], &files[1])
            .ok_or("the game's texture records do not read")?
    };
    let mut routes = Vec::new();
    for &course in &COURSES {
        if let Some(route) = stage_route(course)? {
            routes.push(route);
        }
    }
    let surfaces = |kind: u32| record_of(&info, kind).map(surfaces_of).unwrap_or_default();
    let sheets: RefCell<HashMap<u32, Option<BigPicture>>> = RefCell::new(HashMap::new());
    let clear = |kind: u32| {
        let Some(record) = record_of(&info, kind) else {
            return false;
        };
        let picture = kind / 16;
        let mut sheets = sheets.borrow_mut();
        let Some(sheet) = sheets
            .entry(picture)
            .or_insert_with(|| read_picture(picture))
        else {
            return false;
        };
        let Some(part) = region(record, (sheet.width, sheet.height)) else {
            return false;
        };
        see_through((part.y..part.y + part.height).flat_map(|y| {
            let row = (y * sheet.width) as usize;
            sheet.pixels[row + part.x as usize..row + (part.x + part.width) as usize]
                .iter()
                .copied()
        }))
    };
    Ok(gather(&routes, &surfaces, &clear))
}

/// The game's texture record of `kind` in the records `info`.
fn record_of(info: &[u8], kind: u32) -> Option<&[u8]> {
    usize::try_from(kind)
        .ok()
        .and_then(|k| k.checked_mul(KIND_RECORD))
        .and_then(|at| info.get(at..at.checked_add(KIND_RECORD)?))
}

/// The game's own picture `number` as the game reads it (a replacement PNG first), when there is one
/// that decodes.
fn read_picture(number: u32) -> Option<BigPicture> {
    super::thumbs::picture_paths(number)
        .iter()
        .find_map(|path| {
            let path = ansi_text(path);
            let bytes = std::fs::read(host(&path).ok()?).ok()?;
            decode(&bytes).ok()
        })
}

/// The route of the game's stage `course` from its files; none when the stage is not in the
/// install.
fn stage_route(course: u32) -> Result<Option<StageRoute>, String> {
    let Some((image, table)) = stage_course(course)? else {
        return Ok(None);
    };
    let kinds: Vec<u32> = table.iter().map(|s| s.kind).collect();
    Ok(Some(StageRoute {
        course,
        steps: route_steps(&image, &kinds),
    }))
}

/// The course of the game's stage `course` and its texture table (each texture's kind, and the
/// record the stage gives it when it does), from its files; none when the stage is not in the
/// install.
pub(super) fn stage_course(course: u32) -> Result<Option<(CourseImage, Vec<Slot>)>, String> {
    let course_path = format!("files\\levels\\level{course:02}\\cdat00c.sq");
    let packed = match std::fs::read(host(&course_path)?) {
        Ok(bytes) => bytes,
        Err(e) if crate::files::is_no_such_file(&e) => return Ok(None),
        Err(e) => return Err(format!("{course_path}: {e}")),
    };
    let bytes = unpacked(&packed, &course_path, MAX_FILE_BYTES).map_err(|e| match e {
        FileError::Failed(why) => why,
        FileError::TooBig => format!("{course_path} unpacks to more than a course may be"),
        FileError::NotFound => format!("{course_path} is not a packed file"),
    })?;
    let (image, extras) =
        CourseImage::parse_file(&bytes).map_err(|e| format!("{course_path}: {}", e.0))?;
    let prefs_path = format!("files\\levels\\level{course:02}\\localdat");
    let prefs = std::fs::read(host(&prefs_path)?).map_err(|e| format!("{prefs_path}: {e}"))?;
    let mut settings = StagePrefsFile::from_held(&[0; PREFS_SIZE]).map_err(|e| e.0.to_owned())?;
    settings.overlay(&prefs);
    let table: Vec<Slot> = settings
        .texture_kinds()
        .into_iter()
        .map(Slot::game)
        .chain(extras.textures.iter().map(|t| Slot {
            kind: t.kind,
            record: t.record.as_deref().copied(),
            added: None,
        }))
        .collect();
    Ok(Some((image, table)))
}
