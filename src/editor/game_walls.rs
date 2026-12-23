//! The wall presets read from the game's own stages (`rc2k_core::stage_edit::game_walls`), from the
//! player's install: each stage's course and texture table are read on a thread of their own the
//! first time the wall looks are shown, the walls kept in `var/rc2k_game_walls.toml` and read from
//! there while the game's files are as they were. They are named by the game's text (the stage
//! names) when they come in. The stage being edited (a mod's stage too) has its walls read when
//! asked, from the editor's own course.

use super::game_road_looks::{key_now, stage_course};
use super::state::Editor;
use crate::owners::Owners;
use rc2k_core::files::ansi::ansi_text;
use rc2k_core::mods::rally::COURSES;
use rc2k_core::stage_edit::game_road_looks::region_of;
use rc2k_core::stage_edit::game_walls::{
    Fit, MOST_BYTES, StageEntry, StageWalls, cache_text, fit_name, read_cache, scan as scan_course,
};
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::wall_preset::{Picture, Preset, Slot};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

/// The cache of the walls, in the game's own path form.
const CACHE: &[u8] = b"var\\rc2k_game_walls.toml";

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Reading(Receiver<Result<Vec<StageEntry>, String>>, Instant),
    Read(Vec<StageEntry>),
    Ready(Vec<Region>),
    Failed(String),
}

/// A stage's walls as the list shows them.
pub(super) struct Stage {
    pub(super) course: u32,
    pub(super) name: String,
    /// The presets, named by the stage and the kind.
    pub(super) presets: Vec<Preset>,
    /// How near each preset comes (`None`: as the stage has it), in the presets' order.
    pub(super) near: Vec<Option<Vec<String>>>,
    /// The kinds no wall line lays, with why.
    pub(super) not: Vec<(String, String)>,
}

/// The stages of one of the game's regions.
pub(super) struct Region {
    pub(super) name: &'static str,
    pub(super) stages: Vec<Stage>,
}

/// The game's walls as the editor has them, and the edited stage's own when read.
#[derive(Default)]
pub struct GameWalls {
    state: State,
    /// The walls of the stage being edited, once asked for.
    pub(super) here: Option<Result<Stage, String>>,
}

pub(super) enum Shown<'a> {
    Reading,
    Ready(&'a [Region]),
    Failed(&'a str),
}

impl GameWalls {
    /// The walls as they are now; asks for them the first time.
    pub(super) fn shown(&mut self) -> Shown<'_> {
        if matches!(self.state, State::Idle) {
            let (send, receive) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                // The editor may have closed meanwhile: nobody to tell is no fault.
                let _ = send.send(read_or_scan());
            });
            self.state = State::Reading(receive, Instant::now());
        }
        match &self.state {
            State::Ready(regions) => Shown::Ready(regions),
            State::Failed(why) => Shown::Failed(why),
            _ => Shown::Reading,
        }
    }

    /// Every preset listed: the game's stages', then the edited stage's.
    pub(super) fn all(&self) -> Vec<Preset> {
        let mut out: Vec<Preset> = match &self.state {
            State::Ready(regions) => regions
                .iter()
                .flat_map(|r| r.stages.iter())
                .flat_map(|s| s.presets.iter().cloned())
                .collect(),
            _ => Vec::new(),
        };
        if let Some(Ok(here)) = &self.here {
            out.extend(here.presets.iter().cloned());
        }
        out
    }
}

/// Takes in the walls when the thread has read them, and names them by the game's text; once a
/// frame.
pub(super) fn tick(o: &Owners<'static>, editor: &mut Editor) {
    let game = &mut editor.lines.presets.game;
    if let State::Reading(receive, started) = &game.state {
        let answer = match receive.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("the reading of the game's stages ended without an answer".to_owned())
            }
        };
        crate::program_log::log(&format!(
            "editor: the game's walls: {} ({} ms)",
            match &answer {
                Ok(stages) => format!(
                    "{} kinds in {} stages read",
                    stages.iter().map(|s| s.walls.len()).sum::<usize>(),
                    stages.len()
                ),
                Err(why) => format!("not read: {why}"),
            },
            started.elapsed().as_millis()
        ));
        game.state = match answer {
            Ok(stages) => State::Read(stages),
            Err(why) => State::Failed(why),
        };
    }
    if let State::Read(stages) = &game.state {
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
        let regions = by_region(stages, &name);
        game.state = State::Ready(regions);
    }
}

/// The stages' walls listed by region, each preset named by its stage's name and its kind's words
/// (one name each in the whole list).
pub(super) fn by_region(stages: &[StageEntry], name: &dyn Fn(u32) -> String) -> Vec<Region> {
    let mut regions: Vec<Region> = rc2k_core::stage_edit::game_road_looks::REGIONS
        .iter()
        .map(|&(_, name)| Region {
            name,
            stages: Vec::new(),
        })
        .collect();
    let mut taken: Vec<String> = Vec::new();
    for entry in stages {
        let Some(region) = region_of(entry.course) else {
            continue;
        };
        let stage = listed(entry, &name(entry.course), &mut taken);
        if stage.presets.is_empty() && stage.not.is_empty() {
            continue;
        }
        if let Some(r) = regions.iter_mut().find(|r| r.name == region) {
            r.stages.push(stage);
        }
    }
    regions.retain(|r| !r.stages.is_empty());
    regions
}

/// A stage's walls as listed, their names not among `taken` (and added to it).
fn listed(entry: &StageEntry, stage: &str, taken: &mut Vec<String>) -> Stage {
    let mut out = Stage {
        course: entry.course,
        name: stage.to_owned(),
        presets: Vec::new(),
        near: Vec::new(),
        not: Vec::new(),
    };
    for wall in &entry.walls {
        match (&wall.preset, &wall.fit) {
            (Some(preset), fit) => {
                let mut n = 1;
                let mut name = fit_name(stage, &wall.words, n);
                while taken.contains(&name) {
                    n += 1;
                    name = fit_name(stage, &wall.words, n);
                }
                taken.push(name.clone());
                out.presets.push(Preset {
                    name,
                    ..preset.clone()
                });
                out.near.push(match fit {
                    Fit::Near(why) => Some(why.clone()),
                    _ => None,
                });
            }
            (None, Fit::No(why)) => out.not.push((wall.words.clone(), why.clone())),
            (None, _) => {}
        }
    }
    out
}

/// The game's files the walls are read from: each stage's course and settings.
fn sources() -> Vec<String> {
    COURSES
        .iter()
        .flat_map(|course| {
            [
                format!("files\\levels\\level{course:02}\\cdat00c.sq"),
                format!("files\\levels\\level{course:02}\\localdat"),
            ]
        })
        .collect()
}

/// The walls: from the cache when the game's files are as they were when it was written, else read
/// from the files and the cache written again.
fn read_or_scan() -> Result<Vec<StageEntry>, String> {
    let key = key_now(&sources());
    let cache = crate::files::host_path(CACHE);
    match std::fs::read_to_string(&cache) {
        Ok(text) => match read_cache(&text, key) {
            Ok(Some(stages)) => return Ok(stages),
            Ok(None) => {}
            Err(why) => crate::program_log::log(&format!(
                "editor: var/rc2k_game_walls.toml is made again: {}",
                why.0
            )),
        },
        Err(e) if crate::files::is_no_such_file(&e) => {}
        Err(e) => crate::program_log::log(&format!(
            "editor: var/rc2k_game_walls.toml is made again: {e}"
        )),
    }
    let stages = scan()?;
    let written = cache_text(key, &stages)
        .map_err(|e| e.0)
        .and_then(|text| {
            (text.len() <= MOST_BYTES)
                .then_some(text)
                .ok_or_else(|| "the walls are too many for the cache file".to_owned())
        })
        .and_then(|text| {
            crate::files::write_file::write_whole_atomic(&cache, text.as_bytes())
                .map_err(|e| e.to_string())
        });
    if let Err(why) = written {
        crate::program_log::log(&format!(
            "editor: var/rc2k_game_walls.toml is not written: {why}"
        ));
    }
    Ok(stages)
}

/// What texture `texture` of a table is, for a preset: the game's picture with the record the stage
/// gave it.
fn picture_in(table: &[Slot], texture: u16) -> Result<Picture, String> {
    let slot = table
        .get(usize::from(texture))
        .filter(|s| s.kind != 0)
        .ok_or_else(|| format!("texture {texture} is not in the stage's table"))?;
    Ok(Picture {
        record: slot.record,
        ..Picture::game(slot.kind)
    })
}

/// For each texture of a table, the first that is the same picture laid the same way: a stage may
/// have one several times, and its walls take now one, now another.
pub(super) fn first_alike(table: &[Slot]) -> Vec<u16> {
    let mut first: HashMap<&Slot, u16> = HashMap::new();
    table
        .iter()
        .enumerate()
        // A table has fewer textures than a face's texture number can say.
        .map(|(n, slot)| match slot.kind {
            0 => n as u16,
            _ => *first.entry(slot).or_insert(n as u16),
        })
        .collect()
}

/// The walls of `image`, whose textures are `table`'s.
pub(super) fn walls_of(image: &CourseImage, table: &[Slot]) -> StageWalls {
    let first = first_alike(table);
    scan_course(image, &|t| first.get(usize::from(t)).copied().unwrap_or(t))
}

/// The walls read from the game's stages. A stage whose files are not there (an install without
/// it) is left out; one that is there and does not read is the reason the walls are not read.
pub fn scan() -> Result<Vec<StageEntry>, String> {
    let mut out = Vec::new();
    for &course in &COURSES {
        let Some((image, table)) = stage_course(course)? else {
            continue;
        };
        let found = walls_of(&image, &table);
        out.push(StageEntry::of(course, &found, &|t| picture_in(&table, t)));
    }
    Ok(out)
}

/// The walls of the stage being edited, its pictures as a preset names them.
pub(super) fn scan_here(editor: &Editor) -> Result<Stage, String> {
    let found = walls_of(&editor.image, &super::preset_pictures::slot_table(editor));
    let entry = StageEntry::of(0, &found, &|t| {
        super::preset_pictures::picture_of(editor, t).map(|(texture, record)| Picture {
            texture,
            record,
            order: 0,
        })
    });
    let mut taken = Vec::new();
    Ok(listed(&entry, "This stage", &mut taken))
}
