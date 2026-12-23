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
//! start = 400
//! look = "night.look"       (optional) a file of the stage's folder, in the stage settings' format
//!                           (`localdat`): the light, fog, sun, lamps, rain / snow and sky turn
//!                           it holds are the section's look; left out, the stage's own look
//! sky = 2                   (optional) the object slot of the sky, as the stage's table has it;
//!                           left out, the stage's own sky (slot 1)
//! blend = [300, 400]        (optional) the look changes from the section before's to this one's
//!                           between these two checkpoints; left out, all at once at `start`
//! ```
//!
//! A stage with no `sections.toml` is one section. The looks are the mod's data files, so they are
//! part of its fingerprint.

use super::rally::MOST_NAME_LEN;
use crate::race::sections::{Blend, OWN_SKY_SLOT, SKY_SLOTS, places_problem};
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

/// A section, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionDef {
    pub name: Option<String>,
    pub start: u32,
    pub blend: Option<Blend>,
    /// The look's file in the stage's folder.
    pub look: Option<String>,
    pub sky_slot: u32,
}

/// A stage's sections, checked as far as the file alone can be (the checkpoints against the course
/// and the looks' contents are checked where the course is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionsDef {
    pub sections: Vec<SectionDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    section: Vec<RawSection>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSection {
    name: Option<String>,
    start: u32,
    look: Option<String>,
    sky: Option<u32>,
    blend: Option<[u32; 2]>,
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

    /// The sections as the file has them, with everything that is not right told: what the stage
    /// editor opens a refused stage's sections with. An error when the text cannot be read as a
    /// table of sections at all.
    pub fn read(stage: &str, text: &str) -> Result<(SectionsDef, Vec<String>), String> {
        let file = format!("stages/{stage}/{FILE}");
        let fail = |why: String| format!("{file}: {why}");
        super::check_text_size(text, super::MOST_TEXT_BYTES, "the file").map_err(fail)?;
        let raw: Raw =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::first_line(&e)))?;
        if raw.section.is_empty() {
            return Err(fail(places_problem(&[]).unwrap_or_default()));
        }
        let mut faults = Vec::new();
        let mut sections = Vec::with_capacity(raw.section.len());
        for (n, s) in raw.section.into_iter().enumerate() {
            let which = |why: &str| fail(format!("section {}: {why}", n + 1));
            let name = s.name.map(|name| name.trim().to_owned());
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
            if let Some(look) = &s.look
                && !is_look_file(look)
            {
                faults.push(which(&format!(
                    "`look` is `{look}`: a file name of lower-case letters, digits, `_` and `-` ending in {LOOK_ENDING}"
                )));
            }
            let sky_slot = s.sky.unwrap_or(OWN_SKY_SLOT);
            if !SKY_SLOTS.contains(&sky_slot) {
                faults.push(which(&format!(
                    "`sky` is {sky_slot}: an object slot from {} to {}",
                    SKY_SLOTS.start(),
                    SKY_SLOTS.end()
                )));
            }
            sections.push(SectionDef {
                name,
                start: s.start,
                blend: s.blend.map(|[from, to]| Blend { from, to }),
                look: s.look,
                sky_slot,
            });
        }
        let places: Vec<_> = sections.iter().map(|s| (s.start, s.blend)).collect();
        if let Some(why) = places_problem(&places) {
            faults.push(fail(why));
        }
        Ok((SectionsDef { sections }, faults))
    }

    /// The look files the sections name, each once.
    pub fn look_files(&self) -> Vec<&str> {
        let mut files: Vec<&str> = Vec::new();
        for file in self.sections.iter().filter_map(|s| s.look.as_deref()) {
            if !files.contains(&file) {
                files.push(file);
            }
        }
        files
    }
}

/// What is wrong with the sections' file `key` (of the stage `label`, its text in `bytes`): the
/// table's own faults, and each look it names that is not in the folder in the settings' size
/// (`look_key` gives the key of a look's file, `held` the bytes of a file of the folder). An error
/// when the file is no table of sections at all.
pub(super) fn file_faults<'a>(
    label: &str,
    key: &str,
    look_key: impl Fn(&str) -> String,
    bytes: &[u8],
    held: impl Fn(&str) -> Option<&'a [u8]>,
) -> Result<Vec<String>, String> {
    use crate::race::stage_files::PREFS_SIZE;
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{key} is not UTF-8 text"))?;
    let (def, mut faults) = SectionsDef::read(label, text)?;
    for file in def.look_files().into_iter().filter(|f| is_look_file(f)) {
        match held(file) {
            None => faults.push(format!("{key}: the folder has no {file}")),
            Some(look) if look.len() != PREFS_SIZE => faults.push(format!(
                "{}: {} bytes; a look is a stage's settings file of {PREFS_SIZE}",
                look_key(file),
                look.len(),
            )),
            Some(_) => {}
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
        assert_eq!(def.sections[0].sky_slot, OWN_SKY_SLOT);
        assert_eq!(def.sections[0].look, None);
        let second = &def.sections[1];
        assert_eq!(second.name.as_deref(), Some("Mountain"));
        assert_eq!(second.blend, Some(Blend { from: 300, to: 400 }));
        assert_eq!(
            (second.look.as_deref(), second.sky_slot),
            (Some("night.look"), 2)
        );
        assert_eq!(def.look_files(), ["night.look"]);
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
