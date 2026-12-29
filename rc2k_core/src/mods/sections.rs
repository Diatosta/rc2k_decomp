//! The sections of a mod's stage: `stages/<id>/sections.toml`; a mod that edits a stage of the game
//! keeps the sections it gives that stage as `srclvls/level<NN>/sections.toml`, its looks beside it.
//!
//! ```text
//! [[section]]
//! name = "Coast"            (optional: shown as "Section 1" when left out)
//! start = 0                 the checkpoint the section begins at; the first one's is 0
//!
//! [[section]]
//! name = "Mountain"
//! start_km = 3.5            or: how far from the start line it begins (at the first checkpoint
//!                           there or after it)
//! blend_km = 0.5            (optional) the look changes from the section before's to this one's
//!                           over this much of the road before the section; with `start` it is
//!                           `blend = [300, 400]`, the two checkpoints; left out, all at once
//! look = "night.look"       (optional) where the section's look comes from (`LookFrom`); left
//!                           out, the stage's own; or a table: `from` one of those, and words
//! sky = 2                   (optional) the object slot of the sky, as the stage's table has it;
//!                           left out, the stage's own sky (slot 1)
//! [section.settings]        (optional) figures of the look, one by one
//! fog_start = 40
//! ```
//!
//! A look is put together in this order, each laid over the one before: the look it comes from, the
//! words (`race::look_settings::WORDS`), the settings (`race::look_settings::SETTINGS`).
//!
//! A stage with no `sections.toml` is one section. The looks are the mod's data files, so they are
//! part of its fingerprint.

use super::rally::{COURSES, MOST_NAME_LEN, track_of_course};
use crate::race::look_settings::{self, Choice, Setting, Value, WORDS};
use crate::race::sections::{Blend, MOST_SECTIONS, OWN_SKY_SLOT, SKY_SLOTS, places_problem};
use crate::race::stage_files::PREFS_SIZE;
use crate::strings::nearest::close;
use serde::Deserialize;

/// The file inside a stage's folder.
pub const FILE: &str = "sections.toml";
/// The ending of a look's file.
pub const LOOK_ENDING: &str = ".look";
/// The most characters of a look's file name before its ending.
const MOST_LOOK_NAME: usize = 24;

/// The folder of a game stage's files, as a mod's key has it (`srclvls/level41/`): the sections a
/// mod gives a stage of the game are kept beside its edit list.
const EDIT_BEFORE: &str = "srclvls/level";

/// The key of the file `file` (`sections.toml` or a look) of the sections a mod gives the game's
/// stage `stage` (`srclvls/level41/sections.toml`).
pub fn edit_key(stage: u32, file: &str) -> String {
    format!("{EDIT_BEFORE}{stage:02}/{file}")
}

/// The game's stage whose sections `key` is the file of (`srclvls/level41/sections.toml`: 41).
pub fn edit_stage_of_key(key: &str) -> Option<u32> {
    let digits = key
        .strip_prefix(EDIT_BEFORE)?
        .strip_suffix(&format!("/{FILE}"))?;
    (digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// Where a section's look comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LookFrom {
    /// The stage's own.
    Own,
    /// A look file beside the sections' file (`"night.look"`).
    File(String),
    /// The settings of a level as RC2KEdit saves it, `srclvls/level<NN>/localdat` (`"level43"`):
    /// the mod's own file.
    Level(u32),
    /// A stage of the mod (`"stages/hills"`), as a race of it looks.
    ModStage(String),
    /// A stage of the game, by its number or name (`43`, `"Myherin"`), as the player's install
    /// has it.
    GameStage(u32),
}

/// A section's look, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookDef {
    pub from: LookFrom,
    /// The words' choices, in the order they are laid over the look.
    words: Vec<&'static Choice>,
    /// The settings, laid over the words.
    settings: Vec<(&'static Setting, Value)>,
    /// The `sky` key.
    sky_slot: u32,
}

impl LookDef {
    /// The stage's own look and sky.
    pub fn own() -> LookDef {
        LookDef {
            from: LookFrom::Own,
            words: Vec::new(),
            settings: Vec::new(),
            sky_slot: OWN_SKY_SLOT,
        }
    }

    /// The look: `prefs`, the preferences it comes from, with the words and then the settings laid
    /// over them, and the slot of its sky.
    pub fn finish(&self, mut prefs: Vec<u8>) -> (Vec<u8>, u32) {
        let mut sky_slot = self.sky_slot;
        for choice in &self.words {
            choice.put(&mut prefs, &mut sky_slot);
        }
        for (setting, value) in &self.settings {
            setting.put(*value, &mut prefs, &mut sky_slot);
        }
        (prefs, sky_slot)
    }
}

/// Where a section begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Checkpoint(u32),
    /// Metres from the start line.
    Metres(u32),
}

/// Over which stretch the look changes to a section's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendDef {
    Checkpoints(Blend),
    /// The metres before the section's start (given in metres too).
    Metres(u32),
}

/// A section, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionDef {
    pub name: Option<String>,
    pub start: Start,
    pub blend: Option<BlendDef>,
    pub look: LookDef,
}

/// A stage's sections, checked as far as the file alone can be (the places against the course
/// and the looks' contents are checked where the course is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionsDef {
    pub sections: Vec<SectionDef>,
}

/// The furthest place a section may name, in kilometres (a course's length at most).
const MOST_KM: f64 = 500.0;
const METRES_IN_KM: f64 = 1000.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    section: Vec<RawSection>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSection {
    name: Option<String>,
    start: Option<u32>,
    start_km: Option<toml::Value>,
    look: Option<toml::Value>,
    sky: Option<u32>,
    blend: Option<[u32; 2]>,
    blend_km: Option<toml::Value>,
    settings: Option<toml::Table>,
}

/// The key of a look's table that names where the look comes from.
const FROM: &str = "from";
/// What a look by its level's folder begins with (`level43`), and one of a stage of the mod.
const LEVEL: &str = "level";
const MOD_STAGE: &str = "stages/";

/// The English name of the game's stage of course number `course`.
fn game_stage_name(course: u32) -> Option<&'static str> {
    /// The game's text of the first stage's name; the others' follow in the stages' order.
    const FIRST_STAGE_TEXT: u32 = 0x3E8;
    crate::menu::launch::english_name(FIRST_STAGE_TEXT + track_of_course(course)?)
}

/// The game's stage of that number, or of that name in English, whatever the case.
fn game_stage(text: &str) -> Option<u32> {
    COURSES.into_iter().find(|&course| {
        text.parse() == Ok(course)
            || game_stage_name(course).is_some_and(|name| name.eq_ignore_ascii_case(text))
    })
}

/// The number of a level's folder (`level43`, `level00`).
fn level_of(text: &str) -> Option<u32> {
    let digits = text.strip_prefix(LEVEL)?;
    (digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

impl LookFrom {
    /// Where the look named `text` comes from. Refused: it names none.
    pub fn named(text: &str) -> Result<LookFrom, String> {
        if is_look_file(text) {
            return Ok(LookFrom::File(text.to_owned()));
        }
        if let Some(level) = level_of(text) {
            return Ok(LookFrom::Level(level));
        }
        if let Some(id) = text.strip_prefix(MOD_STAGE)
            && !id.is_empty()
            && !id.contains(['/', '\\'])
        {
            return Ok(LookFrom::ModStage(id.to_owned()));
        }
        if let Some(course) = game_stage(text) {
            return Ok(LookFrom::GameStage(course));
        }
        let near = close(text, COURSES.into_iter().filter_map(game_stage_name))
            .map_or_else(String::new, |name| format!("; did you mean \"{name}\"?"));
        Err(format!(
            "`look` is `{text}`: a file name of lower-case letters, digits, `_` and `-` ending in {LOOK_ENDING} (\"night{LOOK_ENDING}\"), a level (\"level43\"), a stage of the mod (\"stages/hills\") or a stage of the game (43, \"Myherin\"){near}"
        ))
    }

    /// The same for a value of the file: a text, or the number of a stage of the game.
    fn read(value: &toml::Value) -> Result<LookFrom, String> {
        match value {
            toml::Value::String(text) => Self::named(text),
            toml::Value::Integer(n) => Self::named(&n.to_string()),
            other => Err(format!(
                "`look` is {other}: a name in quotes, the number of a stage of the game, or a table of words is wanted"
            )),
        }
    }
}

/// A section's look read from its keys; what is not right is told in `faults` and left out.
fn read_look(raw: &mut RawSection, faults: &mut Vec<String>) -> LookDef {
    let mut look = LookDef::own();
    let mut told = |read: Result<(), String>| faults.extend(read.err());
    match raw.look.take() {
        None => {}
        Some(toml::Value::Table(mut table)) => {
            if let Some(from) = table.remove(FROM) {
                told(LookFrom::read(&from).map(|from| look.from = from));
            }
            // In the words' own order, whatever the file's; those that say nothing falls first.
            for word in &WORDS {
                let Some(value) = table.remove(word.key) else {
                    continue;
                };
                let name = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                told(look_settings::word(word.key, &name).map(|choice| look.words.push(choice)));
            }
            look.words.sort_by_key(|choice| !choice.is_dry());
            // What is left is no word: a setting written in the wrong table, or a slip.
            for (key, _) in table {
                told(if look_settings::find(&key).is_ok() {
                    Err(format!(
                        "`{key}` is a setting: it goes under [section.settings], not into `look`"
                    ))
                } else {
                    look_settings::word(&key, "").map(drop)
                });
            }
        }
        Some(value) => told(LookFrom::read(&value).map(|from| look.from = from)),
    }
    look.sky_slot = raw.sky.unwrap_or(OWN_SKY_SLOT);
    if !SKY_SLOTS.contains(&look.sky_slot) {
        told(Err(format!(
            "`sky` is {}: an object slot from {} to {}",
            look.sky_slot,
            SKY_SLOTS.start(),
            SKY_SLOTS.end()
        )));
    }
    for (key, value) in raw.settings.take().unwrap_or_default() {
        told(look_settings::find(&key).and_then(|setting| {
            look.settings.push((setting, setting.read(&value)?));
            Ok(())
        }));
    }
    look
}

/// The whole metres of a distance the file gives in kilometres under `key`.
fn metres(key: &str, given: &toml::Value) -> Result<u32, String> {
    let km = given.as_float().or(given.as_integer().map(|n| n as f64));
    match km {
        Some(km) if (0.0..=MOST_KM).contains(&km) => Ok((km * METRES_IN_KM).round() as u32),
        _ => Err(format!(
            "`{key}` is {given}: one distance from 0 to {MOST_KM} kilometres is wanted"
        )),
    }
}

/// Where a section begins and its look comes in, by its keys. Refused: both ways of saying it, or
/// neither.
fn read_place(raw: &RawSection) -> Result<(Start, Option<BlendDef>), String> {
    match (raw.start, &raw.start_km) {
        (Some(_), Some(_)) => {
            Err("both `start` (a checkpoint) and `start_km` (kilometres) are given: one of them is wanted".into())
        }
        (None, None) => Err("neither `start` (a checkpoint) nor `start_km` (kilometres) is given".into()),
        (Some(_), None) if raw.blend_km.is_some() => {
            Err("`blend_km` goes with `start_km`; with `start` it is `blend`, two checkpoints".into())
        }
        (None, Some(_)) if raw.blend.is_some() => {
            Err("`blend` goes with `start`; with `start_km` it is `blend_km`, a distance".into())
        }
        (Some(start), None) => Ok((
            Start::Checkpoint(start),
            raw.blend
                .map(|[from, to]| BlendDef::Checkpoints(Blend { from, to })),
        )),
        (None, Some(km)) => Ok((
            Start::Metres(metres("start_km", km)?),
            raw.blend_km
                .as_ref()
                .map(|km| metres("blend_km", km).map(BlendDef::Metres))
                .transpose()?,
        )),
    }
}

/// The first reason the sections' places are not in order, as far as the file alone tells: all of
/// it when every place is a checkpoint; else what the places in kilometres say of each other (the
/// rest is checked where the course is, `SectionsDef::places`).
fn order_problem(sections: &[SectionDef]) -> Option<String> {
    let at_checkpoints: Option<Vec<(u32, Option<Blend>)>> = sections
        .iter()
        .map(|s| match (s.start, s.blend) {
            (Start::Checkpoint(start), None) => Some((start, None)),
            (Start::Checkpoint(start), Some(BlendDef::Checkpoints(b))) => Some((start, Some(b))),
            _ => None,
        })
        .collect();
    if let Some(places) = at_checkpoints {
        return places_problem(&places);
    }
    if sections.len() > MOST_SECTIONS {
        return Some(format!(
            "{} sections: a course has at most {MOST_SECTIONS}",
            sections.len()
        ));
    }
    let first = sections.first()?;
    if !matches!(first.start, Start::Checkpoint(0) | Start::Metres(0)) {
        return Some("the first section starts at the start: `start = 0` or `start_km = 0`".into());
    }
    if first.blend.is_some() {
        return Some("the first section has nothing to change from: no blend".into());
    }
    let km = |metres: u32| f64::from(metres) / METRES_IN_KM;
    for (n, pair) in sections.windows(2).enumerate() {
        let (Start::Metres(before), Start::Metres(start)) = (pair[0].start, pair[1].start) else {
            continue;
        };
        let which = n + 2;
        if start <= before {
            return Some(format!(
                "section {which} starts at {} km, not after section {} ({} km)",
                km(start),
                which - 1,
                km(before)
            ));
        }
        if let Some(BlendDef::Metres(over)) = pair[1].blend
            && over > start - before
        {
            return Some(format!(
                "section {which}: `blend_km` is {}, longer than section {} ({} km)",
                km(over),
                which - 1,
                km(start - before)
            ));
        }
    }
    None
}

/// Whether `file` is the name of a look's file.
pub fn is_look_file(file: &str) -> bool {
    file.strip_suffix(LOOK_ENDING).is_some_and(|stem| {
        !stem.is_empty()
            && stem.len() <= MOST_LOOK_NAME
            && stem
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    })
}

impl SectionsDef {
    /// The sections `text` (the file `stages/<stage>/sections.toml`) describes; the reason in
    /// words when it is not a table of sections.
    pub fn parse(stage: &str, text: &str) -> Result<SectionsDef, String> {
        let (def, faults) = Self::read(stage, text)?;
        match faults.into_iter().next() {
            Some(why) => Err(why),
            None => Ok(def),
        }
    }

    /// The sections as the file has them, with everything that is not right told. An error when
    /// the text cannot be read as a table of sections at all.
    pub fn read(stage: &str, text: &str) -> Result<(SectionsDef, Vec<String>), String> {
        Self::read_file(&format!("stages/{stage}/{FILE}"), text)
    }

    /// `read` of the file named `file` in the reasons.
    fn read_file(file: &str, text: &str) -> Result<(SectionsDef, Vec<String>), String> {
        let fail = |why: String| format!("{file}: {why}");
        super::check_text_size(text, super::MOST_TEXT_BYTES, "the file").map_err(fail)?;
        let raw: Raw =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::first_line(&e)))?;
        if raw.section.is_empty() {
            return Err(fail(places_problem(&[]).unwrap_or_default()));
        }
        let mut faults = Vec::new();
        let mut sections = Vec::with_capacity(raw.section.len());
        // A section whose place cannot be told: the places are then not checked against each other.
        let mut misplaced = false;
        for (n, mut s) in raw.section.into_iter().enumerate() {
            let which = |why: &str| fail(format!("section {}: {why}", n + 1));
            let name = s.name.take().map(|name| name.trim().to_owned());
            match &name {
                Some(name) if name.is_empty() => faults.push(which("`name` is empty")),
                Some(name) if name.chars().count() > MOST_NAME_LEN => {
                    faults.push(which(&format!(
                        "`name` is longer than {MOST_NAME_LEN} characters"
                    )));
                }
                _ => {}
            }
            if name
                .as_deref()
                .is_some_and(|n| n.chars().any(char::is_control))
            {
                faults.push(which("`name` holds a control character"));
            }
            let mut told = Vec::new();
            let (start, blend) = read_place(&s).unwrap_or_else(|why| {
                told.push(why);
                misplaced = true;
                (Start::Checkpoint(0), None)
            });
            let look = read_look(&mut s, &mut told);
            faults.extend(told.iter().map(|why| which(why)));
            sections.push(SectionDef {
                name,
                start,
                blend,
                look,
            });
        }
        if !misplaced && let Some(why) = order_problem(&sections) {
            faults.push(fail(why));
        }
        Ok((SectionsDef { sections }, faults))
    }

    /// Each section's start and blend as checkpoints of the course whose checkpoints lie
    /// `distances` along its line (in the course's units, `UNITS_IN_METRE` to a metre), the start
    /// line at `start_line`: a place in kilometres is the first checkpoint there or after it.
    /// Refused: a place past the end of the course.
    pub fn places(
        &self,
        distances: &[u64],
        start_line: u64,
    ) -> Result<Vec<(u32, Option<Blend>)>, String> {
        let checkpoint = |n: usize, metres: u32| -> Result<u32, String> {
            // The start itself is the course's first checkpoint, which lies before the line.
            if metres == 0 {
                return Ok(0);
            }
            let wanted = start_line + u64::from(metres) * UNITS_IN_METRE;
            let at = distances.partition_point(|&d| d < wanted);
            if at < distances.len() {
                return Ok(at as u32);
            }
            let whole = distances.last().map_or(0, |d| d.saturating_sub(start_line));
            Err(format!(
                "section {}: {} km from the start is past the end of the course ({:.1} km)",
                n + 1,
                f64::from(metres) / METRES_IN_KM,
                (whole / UNITS_IN_METRE) as f64 / METRES_IN_KM
            ))
        };
        self.sections
            .iter()
            .enumerate()
            .map(|(n, s)| {
                let start = match s.start {
                    Start::Checkpoint(start) => start,
                    Start::Metres(metres) => checkpoint(n, metres)?,
                };
                let blend = match (s.blend, s.start) {
                    (None, _) => None,
                    (Some(BlendDef::Checkpoints(blend)), _) => Some(blend),
                    (Some(BlendDef::Metres(over)), Start::Metres(metres)) => Some(Blend {
                        from: checkpoint(n, metres.saturating_sub(over))?,
                        to: start,
                    }),
                    (Some(BlendDef::Metres(_)), Start::Checkpoint(_)) => {
                        return Err(format!(
                            "section {}: `blend_km` goes with `start_km`",
                            n + 1
                        ));
                    }
                };
                Ok((start, blend))
            })
            .collect()
    }

    /// Where the sections' looks come from, each once, the stage's own left out.
    pub fn looks_from(&self) -> Vec<&LookFrom> {
        let mut found: Vec<&LookFrom> = Vec::new();
        for from in self.sections.iter().map(|s| &s.look.from) {
            if *from != LookFrom::Own && !found.contains(&from) {
                found.push(from);
            }
        }
        found
    }
}

/// The course's units (16.16) in a metre.
pub const UNITS_IN_METRE: u64 = 0x1_0000;

/// A look as the file names it, for the reasons told of it.
pub fn stage_look_name(from: &LookFrom) -> String {
    match from {
        LookFrom::Own => "the stage's own look".to_owned(),
        LookFrom::File(file) => file.clone(),
        LookFrom::Level(level) => format!("{LEVEL}{level:02}"),
        LookFrom::ModStage(id) => format!("{MOD_STAGE}{id}"),
        LookFrom::GameStage(course) => format!(
            "stage {course} ({})",
            game_stage_name(*course).unwrap_or_default()
        ),
    }
}

/// The mod RC2KEdit's test button writes anew at every test.
const TEST_MOD: &str = "rc2k_track_test";

/// The level RC2KEdit tests, when the stage named `name` of the mod `mod_id` is its test's
/// (`Level 43 test`): the level's own folder (`srclvls/level43`) is where the author keeps the
/// sections of a level that is still being made.
pub fn tested_level(mod_id: &str, name: &str) -> Option<u32> {
    if mod_id != TEST_MOD {
        return None;
    }
    let digits = name.strip_prefix("Level ")?.strip_suffix(" test")?;
    level_of(&format!("{LEVEL}{digits}"))
}

/// The key of the settings of level `level` as RC2KEdit saves them.
pub fn level_key(level: u32) -> String {
    edit_key(level, super::stage::PREFS)
}

/// What is wrong with the sections' file `key` (its text in `bytes`): the
/// table's own faults, and each look it names that the mod does not hold as one (`look_key` gives
/// the key of a look's file beside it, `held` the bytes of a file of the mod by its key). An error
/// when the file is no table of sections at all.
pub(super) fn file_faults<'a>(
    key: &str,
    look_key: impl Fn(&str) -> String,
    bytes: &[u8],
    held: impl Fn(&str) -> Option<&'a [u8]>,
) -> Result<Vec<String>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{key} is not UTF-8 text"))?;
    let (def, mut faults) = SectionsDef::read_file(key, text)?;
    for from in def.looks_from() {
        match from {
            LookFrom::Own | LookFrom::GameStage(_) => {}
            LookFrom::File(file) => match held(&look_key(file)) {
                None => faults.push(format!("{key}: the folder has no {file}")),
                Some(look) if look.len() != PREFS_SIZE => faults.push(format!(
                    "{}: {} bytes; a look is a stage's settings file of {PREFS_SIZE}",
                    look_key(file),
                    look.len(),
                )),
                Some(_) => {}
            },
            LookFrom::Level(level) => {
                let settings = level_key(*level);
                match held(&settings) {
                    None => faults.push(format!(
                        "{key}: the look `{LEVEL}{level:02}` is not in the mod ({settings}): RC2KEdit saves it in the game's folder; copy it into the mod, best as a {LOOK_ENDING} file beside {FILE}"
                    )),
                    Some(look) if look.is_empty() || look.len() > PREFS_SIZE => {
                        faults.push(format!(
                            "{settings}: {} bytes; a stage's settings file has 1 to {PREFS_SIZE}",
                            look.len()
                        ));
                    }
                    Some(_) => {}
                }
            }
            LookFrom::ModStage(id) => {
                if held(&super::stage::key(id, super::stage::MANIFEST)).is_none() {
                    faults.push(format!(
                        "{key}: the look `{MOD_STAGE}{id}` names a stage the mod does not have"
                    ));
                }
            }
        }
    }
    Ok(faults)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_stages_sections_are_found_by_their_key() {
        assert_eq!(edit_key(7, "night.look"), "srclvls/level07/night.look");
        assert_eq!(edit_stage_of_key("srclvls/level41/sections.toml"), Some(41));
        for no in [
            "srclvls/level41/night.look",
            "srclvls/level4/sections.toml",
            "stages/flat/sections.toml",
            "srclvls/levelxx/sections.toml",
        ] {
            assert_eq!(edit_stage_of_key(no), None, "{no}");
        }
    }

    const TEXT: &str = r#"
[[section]]
name = "Coast"
start = 0

[[section]]
name = "Mountain"
start = 400
look = "night.look"
sky = 2
blend = [300, 400]
"#;

    #[test]
    fn a_file_of_two_sections_is_read() {
        let def = SectionsDef::parse("hills", TEXT).unwrap();
        assert_eq!(def.sections.len(), 2);
        assert_eq!(def.sections[0].look, LookDef::own());
        let second = &def.sections[1];
        assert_eq!(second.name.as_deref(), Some("Mountain"));
        let night = LookFrom::File("night.look".into());
        assert_eq!((&second.look.from, second.look.sky_slot), (&night, 2));
        assert_eq!(def.looks_from(), [&night]);
        // The places are the file's own, whatever the course; the look is the file's, untouched.
        let blend = Blend { from: 300, to: 400 };
        assert_eq!(def.places(&[], 0), Ok(vec![(0, None), (400, Some(blend))]));
        assert_eq!(
            second.look.finish(vec![7; PREFS_SIZE]),
            (vec![7; PREFS_SIZE], 2)
        );
    }

    #[test]
    fn what_cannot_be_a_course_of_sections_is_refused_naming_the_file() {
        for (text, wanted) in [
            ("", "section"),
            ("[[section]]\nstart = 3\n", "checkpoint 0"),
            ("[[section]]\nstart = 0\nname = \"\"\n", "`name` is empty"),
            ("[[section]]\nstart = 0\nlook = \"../x.look\"\n", "`look`"),
            ("[[section]]\nstart = 0\nlook = \"Night.look\"\n", "`look`"),
            ("[[section]]\nstart = 0\nsky = 0\n", "`sky`"),
            ("[[section]]\nstart = 0\nsky = 64\n", "`sky`"),
            ("[[section]]\nstart = 0\nblend = [0, 1]\n", "no blend"),
            (
                "[[section]]\nstart = 0\n[[section]]\nstart = 0\n",
                "not after",
            ),
            ("[[section]]\nstart = 0\nsize = 3\n", "size"),
            (
                "[[section]]\nstart = 0\n[[section]]\nstart = 9\nblend = [7, 5]\n",
                "backwards",
            ),
        ] {
            let why = SectionsDef::parse("hills", text).unwrap_err();
            assert!(why.starts_with("stages/hills/sections.toml: "), "{why}");
            assert!(why.contains(wanted), "{text:?}: {why}");
        }
    }

    /// The look of the one section of a file, by its `keys`.
    fn look_of(keys: &str) -> Result<LookDef, String> {
        SectionsDef::parse("hills", &format!("[[section]]\nstart = 0\n{keys}"))
            .map(|def| def.sections[0].look.clone())
    }

    #[test]
    fn a_look_comes_from_a_file_a_level_a_stage_of_the_mod_or_of_the_game() {
        for (written, wanted) in [
            ("\"dusk.look\"", LookFrom::File("dusk.look".into())),
            ("\"level43\"", LookFrom::Level(43)),
            ("\"level00\"", LookFrom::Level(0)),
            ("\"stages/hills\"", LookFrom::ModStage("hills".into())),
            ("43", LookFrom::GameStage(43)),
            ("\"43\"", LookFrom::GameStage(43)),
            ("\"port soderick\"", LookFrom::GameStage(21)),
            ("\"Clocaenog Mid\"", LookFrom::GameStage(41)),
            ("\"Fogo\"", LookFrom::GameStage(76)),
            (
                "{ from = \"level43\", time = \"night\" }",
                LookFrom::Level(43),
            ),
        ] {
            assert_eq!(look_of(&format!("look = {written}")).unwrap().from, wanted);
        }
        for (written, wanted) in [
            ("\"Clocanog Mid\"", "Clocaenog Mid"),
            ("47", "a stage of the game"),
            ("true", "a table of words"),
            ("{ tiem = \"night\" }", "the nearest is `time`"),
            ("{ time = \"nigth\" }", "the nearest is \"night\""),
            ("{ fog_start = 4 }", "[section.settings]"),
            ("{ from = \"level4\" }", "`look` is `level4`"),
        ] {
            let why = look_of(&format!("look = {written}")).unwrap_err();
            assert!(why.contains(wanted), "{written}: {why}");
        }
    }

    #[test]
    fn a_word_that_nothing_falls_does_not_stop_what_the_other_says() {
        for (words, falls, amount) in [
            ("rain = \"light\", snow = \"none\"", "rain", 70),
            ("snow = \"heavy\", rain = \"none\"", "snow", 230),
            ("rain = \"none\", snow = \"none\"", "rain", 0),
        ] {
            let look = look_of(&format!("look = {{ {words} }}")).unwrap();
            let (prefs, sky) = look.finish(vec![0; PREFS_SIZE]);
            let value = |key: &str| {
                let setting = look_settings::find(key).unwrap();
                setting.get(&prefs, sky).to_string()
            };
            assert_eq!(value("fall_most"), amount.to_string(), "{words}");
            assert_eq!(value("fall"), format!("\"{falls}\""), "{words}");
        }
    }

    /// The look it comes from, then the words (fog after time, whatever the file's order), then
    /// the settings: a setting wins over a word that sets the same figure.
    #[test]
    fn a_setting_wins_over_a_word_and_a_word_over_the_look() {
        use crate::race::look_settings::find;
        let look = look_of(
            "look = { fog = \"light\", time = \"night\" }\nsky = 3\n[section.settings]\nfog_start = -7\nlight_colour = [1, 2, 3]\n",
        )
        .unwrap();
        let mut base = vec![0; PREFS_SIZE];
        let mut sky = OWN_SKY_SLOT;
        for (key, n) in [("fog_least", 9), ("shadow", 9), ("object_shine", 9)] {
            let value = toml::Value::Integer(n);
            let setting = find(key).unwrap();
            setting.put(setting.read(&value).unwrap(), &mut base, &mut sky);
        }
        let (made, sky) = look.finish(base);
        assert_eq!(sky, 3);
        for (key, wanted) in [
            ("fog_start", "-7"),
            ("light_colour", "[1, 2, 3]"),
            ("fog_least", "40"),
            ("fog_sky", "4000"),
            ("shadow", "128"),
            ("object_shine", "9"),
        ] {
            assert_eq!(
                find(key).unwrap().get(&made, sky).to_string(),
                wanted,
                "{key}"
            );
        }
        // The sky's slot is a setting too, and wins over the section's key.
        let look = look_of("sky = 3\nsettings = { sky = 5 }").unwrap();
        assert_eq!(look.finish(Vec::new()).1, 5);
        for (settings, wanted) in [
            ("shadw = 3", "the nearest is `shadow`"),
            ("shadow = 300", "from 0 to 255"),
        ] {
            let why = look_of(&format!("settings = {{ {settings} }}")).unwrap_err();
            assert!(
                why.starts_with("stages/hills/sections.toml: section 1: "),
                "{why}"
            );
            assert!(why.contains(wanted), "{why}");
        }
    }

    /// A course of a checkpoint every 8 metres, the start line at the third.
    fn every_8_metres(count: u64) -> (Vec<u64>, u64) {
        let line: Vec<u64> = (0..count).map(|n| n * 8 * UNITS_IN_METRE).collect();
        let start = line[2];
        (line, start)
    }

    #[test]
    fn a_place_in_kilometres_is_the_first_checkpoint_there_or_after() {
        let def = SectionsDef::parse(
            "hills",
            "[[section]]\nstart_km = 0\n[[section]]\nstart_km = 0.8\nblend_km = 0.1\n[[section]]\nstart_km = 1\n",
        )
        .unwrap();
        let (line, start) = every_8_metres(200);
        assert_eq!(
            def.places(&line, start),
            Ok(vec![
                (0, None),
                (102, Some(Blend { from: 90, to: 102 })),
                (127, None)
            ])
        );
        let (line, start) = every_8_metres(110);
        let why = def.places(&line, start).unwrap_err();
        assert!(
            why.contains("section 3: 1 km") && why.contains("(0.9 km)"),
            "{why}"
        );
    }

    #[test]
    fn places_that_do_not_fit_together_are_refused() {
        let two = "[[section]]\nstart_km = 0\n[[section]]\n";
        for (text, wanted) in [
            (format!("{two}start = 9\nstart_km = 1\n"), "both `start`"),
            (two.to_owned(), "neither `start`"),
            (
                format!("{two}start_km = 1\nblend = [1, 2]\n"),
                "`blend` goes with `start`",
            ),
            (
                format!("{two}start = 9\nblend_km = 1\n"),
                "`blend_km` goes with `start_km`",
            ),
            (
                format!("{two}start_km = 1\nblend_km = 1.5\n"),
                "longer than section 1",
            ),
            (format!("{two}start_km = 0\n"), "not after section 1"),
            (format!("{two}start_km = -1\n"), "from 0 to 500"),
            (
                "[[section]]\nstart_km = 1\n".to_owned(),
                "starts at the start",
            ),
            (
                "[[section]]\nstart_km = 0\nblend_km = 0\n".to_owned(),
                "no blend",
            ),
        ] {
            let why = SectionsDef::parse("hills", &text).unwrap_err();
            assert!(why.contains(wanted), "{text:?}: {why}");
        }
    }

    #[test]
    fn the_test_of_rc2kedit_names_its_level() {
        assert_eq!(tested_level(TEST_MOD, "Level 00 test"), Some(0));
        assert_eq!(tested_level(TEST_MOD, "Level 43 test"), Some(43));
        for (id, name) in [
            ("hills", "Level 43 test"),
            (TEST_MOD, "Level 4 test"),
            (TEST_MOD, "Hills"),
        ] {
            assert_eq!(tested_level(id, name), None, "{id} {name}");
        }
    }

    #[test]
    fn look_files_are_named_plainly() {
        assert!(is_look_file("night.look"));
        assert!(is_look_file("a_b-1.look"));
        for bad in [
            ".look",
            "night",
            "Night.look",
            "a b.look",
            "a/b.look",
            "night.look.txt",
        ] {
            assert!(!is_look_file(bad), "{bad}");
        }
    }
}
