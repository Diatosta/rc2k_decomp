//! The files a race's sections are read from: which folder holds the `sections.toml` of the stage
//! being driven, the looks it names (`rc2k_core::mods::sections::LookFrom`), and both read again
//! when they are saved while the stage is driven.
//!
//! The file is the one of the mod stage being driven (`stages/<id>/`), the one a mod in force
//! gives a stage of the game (`srclvls/level<NN>/` in the mod), or, in the test of a level RC2KEdit
//! starts, the one beside the level (`srclvls/level<NN>/` in the game's folder): RC2KEdit writes the
//! test's mod anew each time, so what the author writes stands where the level itself is kept.
//!
//! In a test drive (`may_change`) the files are looked at twice a second and read again once one
//! has changed: the new table takes the place of the old one from the next tick on, and the drive
//! no longer counts for the records. Files that are not right leave the last good table in force,
//! with the reason in the log and the debug window.

use crate::race::owner::Race;
use rc2k_core::mods::rally::COURSES;
use rc2k_core::mods::sections::{
    FILE, LookFrom, SectionsDef, edit_key, level_key, stage_look_name, tested_level,
};
use rc2k_core::mods::stage::{self, StageDef};
use rc2k_core::race::look::laid_over;
use rc2k_core::race::sections::{Look, Section, Sections};
use rc2k_core::race::stage_files::{PREFS_SIZE, StagePrefsFile};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// How often the files of a test drive are looked at.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// The race's modes a test drive has: a single rally's stage, and free play.
const TEST_DRIVE_MODES: [u32; 2] = [0, 4];

/// Where a race's sections are read from.
#[derive(Clone, Debug)]
pub(super) struct Files {
    /// The stage, for the reasons in the log.
    label: String,
    folder: Folder,
    /// The folder of the mod whose sections they are, as a path from the game's folder; none for
    /// the test of a level, whose looks are looked for in the game's own folder.
    mod_home: Option<String>,
}

/// Where the sections' file and the look files beside it are.
#[derive(Clone, Debug)]
enum Folder {
    /// A folder as a path from the game's folder, ending with `\`.
    At(String),
    /// The files a mod in force has for the game's stage of this number.
    GameStage(u32),
}

/// What became of the files since the race began, for the debug window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Watch {
    /// The race has no sections' file.
    NoFile,
    /// The files are not looked at again in this race, for this reason.
    Kept(&'static str),
    /// The files are looked at; they were read again this many times.
    Watched { again: u32 },
    /// The files as they are now are not right, for this reason; the last good ones are in force.
    Wrong(String),
}

/// A file looked at: its path and what it was when last read (none: not there).
type Seen = (PathBuf, Option<(SystemTime, u64)>);

struct State {
    files: Option<Files>,
    seen: Vec<Seen>,
    next_look: Option<Instant>,
    again: u32,
    watch: Watch,
}

static STATE: Mutex<State> = Mutex::new(State {
    files: None,
    seen: Vec::new(),
    next_look: None,
    again: 0,
    watch: Watch::NoFile,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Nothing of a race's files.
pub(super) fn clear() {
    *state() = State {
        files: None,
        seen: Vec::new(),
        next_look: None,
        again: 0,
        watch: Watch::NoFile,
    };
}

/// What became of the race's files since it began.
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the debug window's Look tab shows it")
)]
pub fn watch() -> Watch {
    state().watch.clone()
}

/// The files the race's sections are read from, if its stage has any: the mod stage being
/// driven's, else those a mod gives the game's stage `game_stage`.
pub(super) fn of_race(game_stage: Option<u32>) -> Option<Files> {
    if let Some(stage) = crate::mods::stage_redirect::current() {
        if stage.has_sections() {
            return Some(Files {
                label: stage.def.id.clone(),
                folder: Folder::At(stage.folder().to_owned()),
                mod_home: Some(stage.mod_home().to_owned()),
            });
        }
        let level = tested_level(stage.content_id.mod_id.as_str(), &stage.def.name)?;
        return of_tested_level(level);
    }
    let game = game_stage?;
    let holder = crate::mods::edit_sections_holder(game)?;
    Some(Files {
        label: format!("stage {game}"),
        folder: Folder::GameStage(game),
        mod_home: crate::mods::home_of(&holder),
    })
}

/// The files beside the level RC2KEdit tests, when the author keeps sections there.
fn of_tested_level(level: u32) -> Option<Files> {
    let key = edit_key(level, FILE);
    let folder = key.trim_end_matches(FILE).replace('/', "\\");
    let files = Files {
        label: format!("level {level:02}"),
        folder: Folder::At(folder),
        mod_home: None,
    };
    let there = files
        .resolved(FILE)
        .is_ok_and(|path| crate::files::host_path(&path).is_file());
    crate::program_log::log(&if there {
        format!("race::sections: the test of level {level:02} takes the sections of {key}")
    } else {
        format!("race::sections: the test of level {level:02} has no sections (no {key})")
    });
    there.then_some(files)
}

/// The path the game opens for `path` (from the game's folder), whatever the mods in force hold.
fn plain(path: &str) -> Result<Vec<u8>, String> {
    let path = path.replace('/', "\\");
    crate::files::resolve_path::resolve_unmodded(path.as_bytes())
        .map_err(|e| format!("{path}: {}", e.0))
}

/// The whole file `path` (from the game's folder), whatever the mods in force hold.
fn read_plain(path: &str) -> Result<Vec<u8>, String> {
    crate::files::read_game_file(&plain(path)?).map_err(|e| format!("{path}: {e}"))
}

impl Files {
    /// The path the game opens for `file` of the folder.
    fn resolved(&self, file: &str) -> Result<Vec<u8>, String> {
        match &self.folder {
            Folder::At(folder) => plain(&format!("{folder}{file}")),
            Folder::GameStage(stage) => crate::files::resolve_path::resolve(
                edit_key(*stage, file).replace('/', "\\").as_bytes(),
            )
            .map_err(|e| format!("{file}: {}", e.0)),
        }
    }

    fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        crate::files::read_game_file(&self.resolved(file)?).map_err(|e| format!("{file}: {e}"))
    }

    /// The path from the game's folder of the file with the key `key` in the mod whose sections
    /// they are (in the game's folder for the test of a level).
    fn of_mod(&self, key: &str) -> String {
        format!("{}{key}", self.mod_home.as_deref().unwrap_or_default())
    }

    /// The preferences a section's look comes from, laid over the stage's own `own`.
    fn look(&self, from: &LookFrom, own: &[u8]) -> Result<Vec<u8>, String> {
        let told = |why: String| format!("{}/{}: {why}", self.label, stage_look_name(from));
        let prefs = match from {
            LookFrom::Own => return Ok(own.to_vec()),
            LookFrom::File(file) => self
                .read(file)
                .map_err(|why| format!("{}: {why}", self.label))?,
            LookFrom::Level(level) => over(
                own,
                &read_plain(&self.of_mod(&level_key(*level))).map_err(told)?,
            )?,
            LookFrom::GameStage(course) => game_stage_look(*course, &read_plain).map_err(told)?,
            LookFrom::ModStage(id) => self.mod_stage_look(id).map_err(told)?,
        };
        laid_over(own, &prefs).map_err(told)
    }

    /// The preferences of the stage `id` of the mod, as a race of it reads them: its own file,
    /// when it has one, over its base stage's.
    fn mod_stage_look(&self, id: &str) -> Result<Vec<u8>, String> {
        let not_a_mod = || "a level's test has no other stages".to_owned();
        let home = self.mod_home.as_deref().ok_or_else(not_a_mod)?;
        let manifest = read_plain(&format!("{home}{}", stage::key(id, stage::MANIFEST)))?;
        let manifest = String::from_utf8(manifest).map_err(|_| "its stage.toml is not text")?;
        // The id is only part of the names the stage would have in the menus: the base is wanted.
        let any_mod = "look".parse().map_err(|_| "no id for the stage")?;
        let base = StageDef::parse(&any_mod, id, &manifest)?.base_course;
        let mut prefs = game_stage_look(base, &read_plain)?;
        let own = format!("{home}{}", stage::key(id, stage::PREFS));
        if is_there(&own) {
            prefs = over(&prefs, &read_plain(&own)?)?;
        }
        Ok(prefs)
    }

    /// The files on the disk the sections `def` are made of, as they are now (those inside a mod's
    /// archive never change under a running game, and the game's own stages are not looked at). A
    /// file in `before`, looked at before the files were read, keeps what it was then: one saved
    /// while they were read is seen as changed the next time.
    fn seen(&self, def: Option<&SectionsDef>, before: &[Seen]) -> Vec<Seen> {
        let looks = def.map(SectionsDef::looks_from).unwrap_or_default();
        let paths =
            std::iter::once(self.resolved(FILE)).chain(looks.into_iter().filter_map(|from| {
                match from {
                    LookFrom::File(file) => Some(self.resolved(file)),
                    LookFrom::Level(level) => Some(plain(&self.of_mod(&level_key(*level)))),
                    LookFrom::ModStage(id) => {
                        Some(plain(&self.of_mod(&stage::key(id, stage::PREFS))))
                    }
                    LookFrom::Own | LookFrom::GameStage(_) => None,
                }
            }));
        paths
            .filter_map(Result::ok)
            .filter(|path| !crate::mods::read_archived_is(path))
            .map(|path| {
                let path = crate::files::host_path(&path);
                let was = before.iter().find(|(known, _)| *known == path);
                let now = was.map_or_else(|| stamp(&path), |(_, was)| *was);
                (path, now)
            })
            .collect()
    }

    /// The table the files describe for the race's course, each look laid over the stage's own
    /// `own`; and the file read, when it could be, whatever is wrong with the rest.
    fn table(&self, race: &Race, own: &[u8]) -> (Option<SectionsDef>, Result<Sections, String>) {
        let label = &self.label;
        let read = || {
            let text = self.read(FILE).map_err(|e| format!("{label}: {e}"))?;
            let text =
                String::from_utf8(text).map_err(|_| format!("{label}: {FILE} is not text"))?;
            SectionsDef::parse(label, &text)
        };
        match read() {
            Err(why) => (None, Err(why)),
            Ok(def) => {
                let made = self.make(race, own, &def);
                (Some(def), made)
            }
        }
    }

    fn make(&self, race: &Race, own: &[u8], def: &SectionsDef) -> Result<Sections, String> {
        let places = race
            .shared
            .checkpoints()
            .read(|t| def.places(&t.wide_distances, start_line(race, &t.wide_distances)))?;
        // A look several sections share is read once.
        let mut looks: Vec<(&LookFrom, Vec<u8>)> = Vec::new();
        let mut sections = Vec::with_capacity(def.sections.len());
        for (s, (start, blend)) in def.sections.iter().zip(places) {
            let from = &s.look.from;
            let read = match looks.iter().find(|(known, _)| *known == from) {
                Some((_, prefs)) => prefs.clone(),
                None => {
                    let prefs = self.look(from, own)?;
                    looks.push((from, prefs.clone()));
                    prefs
                }
            };
            let (prefs, sky_slot) = s.look.finish(read);
            sections.push(Section {
                name: s.name.clone(),
                start,
                blend,
                look: Look { prefs, sky_slot },
            });
        }
        Sections::new(sections, race.shared.vars().last_checkpoint)
    }
}

/// How far along the line, whose checkpoints are at `distances`, the start line is: where the
/// distance the screen shows is counted from.
pub fn start_line(race: &Race, distances: &[u64]) -> u64 {
    let tables = race.physics.split_tables();
    if tables.split_colour_count == 0 {
        // A course with no timed checkpoints lists no start.
        return 0;
    }
    distances
        .get(tables.checkpoints[0] as usize)
        .copied()
        .unwrap_or(0)
}

/// `file`, a stage's settings (of a shorter form too, as some of the game's are), laid over
/// `under`.
fn over(under: &[u8], file: &[u8]) -> Result<Vec<u8>, String> {
    if file.is_empty() || file.len() > PREFS_SIZE {
        return Err(format!(
            "{} bytes; a stage's settings file has 1 to {PREFS_SIZE}",
            file.len()
        ));
    }
    let mut prefs = StagePrefsFile::from_held(under)
        .map_err(|_| "the settings to lay it over are not a stage's".to_owned())?;
    prefs.overlay(file);
    Ok(prefs.bytes().to_vec())
}

/// A stage's settings file whole: a shorter form of it, as some of the game's are, with zeros
/// after its end.
pub(crate) fn padded(file: &[u8]) -> Result<Vec<u8>, String> {
    over(&[0; PREFS_SIZE], file)
}

/// The settings of the game's stage `course` as the game's own files have them, whatever the mods
/// in force hold (`read` reads a file by its path from the game's folder).
pub(crate) fn game_stage_look(
    course: u32,
    read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    if !COURSES.contains(&course) {
        return Err(format!("{course} is not one of the game's stages"));
    }
    let file = read(&format!("files/levels/level{course:02}/{}", stage::PREFS))?;
    let laid = padded(&file)?;
    let mut prefs = StagePrefsFile::from_held(&laid)
        .map_err(|_| "the settings are not a stage's".to_owned())?;
    prefs.tweak_stage(course);
    Ok(prefs.bytes().to_vec())
}

fn is_there(path: &str) -> bool {
    plain(path).is_ok_and(|path| {
        crate::mods::read_archived(&path).is_some_and(|read| read.is_ok())
            || crate::files::host_path(&path).is_file()
    })
}

/// When a file was last written and how long it is; none when it is not there.
fn stamp(path: &std::path::Path) -> Option<(SystemTime, u64)> {
    let about = std::fs::metadata(path).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// The table of the race's files, which are kept to be looked at again.
pub(super) fn take(race: &Race, files: Files, own: &[u8]) -> Result<Sections, String> {
    let before = files.seen(None, &[]);
    let (def, table) = files.table(race, own);
    let mut kept = state();
    kept.seen = files.seen(def.as_ref(), &before);
    kept.watch = match &table {
        Ok(_) => Watch::Watched { again: 0 },
        Err(why) => Watch::Wrong(why.clone()),
    };
    kept.files = Some(files);
    table
}

/// Whether the race goes on without its sections, whose files are not right as it loads (`why`):
/// a test drive, whose player is told, and which takes the files up once they are saved right; and
/// any replay, as a look never moves a car.
pub(super) fn does_without(race: &Race, networked: bool, why: &str) -> bool {
    if plays_a_replay(race) {
        crate::program_log::log(&format!(
            "race::sections: the replay plays with the stage's own look: {why}"
        ));
        return true;
    }
    let test_drive = kept_because(race, networked).is_none();
    if test_drive {
        super::dialogs::notice(rc2k_core::strings::own::id::SECTIONS_LEFT_OUT, why);
    }
    test_drive
}

fn plays_a_replay(race: &Race) -> bool {
    use rc2k_core::drive::replay_frames::{PLAYING, plays_inputs};
    let mode = race.course.replay_mode();
    plays_inputs(mode) || mode == PLAYING
}

/// Why the files of the race that runs are not read again; none in a test drive.
fn kept_because(race: &Race, networked: bool) -> Option<&'static str> {
    let mode = race.shared.vars().run_kind;
    if plays_a_replay(race) {
        Some("a replay plays")
    } else if networked {
        Some("the race is online")
    } else if crate::programs::race_setup::is_running() {
        Some("the race is a mod program's")
    } else if !TEST_DRIVE_MODES.contains(&mode) {
        Some("only a single rally or free play is a test drive")
    } else {
        None
    }
}

/// Before each tick of the race: the files looked at, when it is time, and read again if one of
/// them was saved since.
pub fn look_again(race: &Race, networked: bool) {
    let (files, seen) = {
        let mut kept = state();
        let Some(files) = kept.files.as_ref() else {
            return;
        };
        let now = Instant::now();
        if kept.next_look.is_some_and(|at| now < at) {
            return;
        }
        let files = files.clone();
        kept.next_look = Some(now + LOOK_EVERY);
        if let Some(why) = kept_because(race, networked) {
            kept.watch = Watch::Kept(why);
            return;
        }
        if let Watch::Kept(_) = kept.watch {
            kept.watch = Watch::Watched { again: kept.again };
        }
        (files, kept.seen.clone())
    };
    let now: Vec<Seen> = seen
        .iter()
        .map(|(path, _)| (path.clone(), stamp(path)))
        .collect();
    if now == seen {
        return;
    }
    let own = super::sections::own_prefs();
    let (def, table) = files.table(race, &own);
    let looked = match &def {
        Some(def) => files.seen(Some(def), &now),
        // The looks it names are not known: those of the last good file are looked at still.
        None => now,
    };
    let done = table.and_then(|table| super::sections::replace(race, table));
    let mut kept = state();
    kept.seen = looked;
    match done {
        Ok(()) => {
            kept.again += 1;
            kept.watch = Watch::Watched { again: kept.again };
            drop(kept);
            crate::program_log::log("race::sections: the sections were saved and read again");
            for car in 0..race.shared.view().players {
                crate::drive::pilot::note_uncounted(car, "the sections were changed for");
            }
        }
        Err(why) => {
            crate::program_log::log(&format!(
                "race::sections: the saved files are not right, the last good ones stay: {why}"
            ));
            kept.watch = Watch::Wrong(why);
        }
    }
}
