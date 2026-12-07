//! A stage a mod adds: `stages/<id>/` in the mod.
//!
//! ```text
//! stages/<id>/stage.toml   name = "Flat Test"   and   base = 41
//! stages/<id>/cdat00c      the course, unpacked, in the game's own file format
//! stages/<id>/localdat     (optional) the stage's settings laid over the base stage's
//! stages/<id>/sections.toml  (optional) the stage cut into sections (`mods::sections`)
//! stages/<id>/<name>.look  (optional) a section's look, in the settings' format
//! ```
//!
//! `base` is one of the game's 36 stages: the new stage is driven with that stage's number, so its
//! texts, map, pictures, co-driver, settings (`localdat`: textures, objects, light, fog and sky)
//! and class times are the base stage's, and only the course (and, when the mod has one, the
//! settings laid over the base's) are the mod's. The files are the mod's data files, so they are
//! part of its fingerprint: a replay or a saved game made on the stage is played back only with
//! the same stage.

use super::id::{ContentId, ModId};
use super::rally::{MOST_NAME_LEN, track_of_course};
use serde::Deserialize;

/// The folder, in a mod, whose folders are stages.
pub const FOLDER: &str = "stages/";
/// The manifest of a stage inside its folder.
pub const MANIFEST: &str = "stage.toml";
/// The course inside the stage's folder: the file the game reads as `srclvls\levelNN\cdat00c`.
pub const COURSE: &str = "cdat00c";
/// The settings inside the stage's folder: the file the game lays over the base stage's
/// `localdat`.
pub const PREFS: &str = "localdat";

/// The stage's own route map inside its folder: the file the game reads as `files\maps\mapNN.sq`
/// (NN the base stage's number) while the stage is selected.
pub const MAP: &str = "map.sq";

/// The files a stage's folder may hold besides its pictures (`picture_number`) and its sections'
/// looks (`super::sections::is_look_file`).
const FILES: [&str; 5] = [MANIFEST, COURSE, PREFS, MAP, super::sections::FILE];

/// The first and the last picture number a stage's own pictures may have: numbers of the game's
/// first picture folder that the game has no picture for (and that a picture's alpha partner,
/// one higher, is never another of the stage's: only even numbers).
pub const PICTURES: std::ops::RangeInclusive<u32> = 902..=988;

/// The file of the stage's own picture `number` in its folder (the file the game reads as
/// `files\a\tx<number>.pcx` while the stage is selected).
pub fn picture_file(number: u32) -> String {
    format!("tx{number:04}.pcx")
}

/// The number of the stage's own picture a file's name is, if it is one.
pub fn picture_number(file: &str) -> Option<u32> {
    let digits = file.strip_prefix("tx")?.strip_suffix(".pcx")?;
    let number: u32 = digits.parse().ok()?;
    (digits.len() == 4 && number.is_multiple_of(2) && PICTURES.contains(&number)).then_some(number)
}

/// The number of the stage's own picture the game's file key (`overlay::key`) asks for, if it is
/// one.
pub fn picture_number_of_key(key: &str) -> Option<u32> {
    picture_number(key.strip_prefix("files/a/")?)
}

/// A stage, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageDef {
    /// The folder's name: the stage's name inside its mod.
    pub id: String,
    pub name: String,
    /// The game stage it is driven as (a course number of the game's 36).
    pub base_course: u32,
    /// That stage's place in the game's stage table.
    pub base_track: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    base: u32,
}

/// The key of a stage's file `file` (`stages/<id>/<file>`).
pub fn key(id: &str, file: &str) -> String {
    format!("{FOLDER}{id}/{file}")
}

/// The stage's name when `key` is the key of a stage's manifest.
pub fn id_of_manifest_key(key: &str) -> Option<&str> {
    let (id, file) = key.strip_prefix(FOLDER)?.split_once('/')?;
    (file == MANIFEST).then_some(id)
}

/// The stage and the file in it that `key` is a file of (`None` for a key outside `stages/` or
/// not inside a stage's folder).
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let (id, file) = key.strip_prefix(FOLDER)?.split_once('/')?;
    Some((id, file))
}

/// The first reason the keys of a mod's stage files are not a stage's files: a file a stage
/// does not have, a stage without its course or manifest. `None` when they are all right.
pub fn files_problem<'a>(keys: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut stages: Vec<(&str, [bool; 2])> = Vec::new();
    for k in keys {
        if !k.starts_with(FOLDER) {
            continue;
        }
        let Some((id, file)) = split_key(k) else {
            return Some(format!(
                "{k} is not inside a stage's folder (stages/<name>/...)"
            ));
        };
        if !FILES.contains(&file)
            && picture_number(file).is_none()
            && !super::sections::is_look_file(file)
        {
            return Some(format!(
                "{k} is not a file of a stage (a stage has {}, looks `name{}` and pictures tx0902.pcx, tx0904.pcx ... tx0988.pcx)",
                FILES.join(", "),
                super::sections::LOOK_ENDING
            ));
        }
        let place = match stages.iter().position(|(s, _)| *s == id) {
            Some(place) => place,
            None => {
                stages.push((id, [false; 2]));
                stages.len() - 1
            }
        };
        match file {
            MANIFEST => stages[place].1[0] = true,
            COURSE => stages[place].1[1] = true,
            _ => {}
        }
    }
    stages.into_iter().find_map(|(id, [manifest, course])| {
        if !manifest {
            Some(format!("the stage {id} has no {MANIFEST}"))
        } else if !course {
            Some(format!("the stage {id} has no {COURSE}"))
        } else {
            None
        }
    })
}

impl StageDef {
    /// The stage `text` describes, named `id` in mod `mod_id`; the reason in words when it is
    /// not one this program can run.
    pub fn parse(mod_id: &ModId, id: &str, text: &str) -> Result<StageDef, String> {
        let file = key(id, MANIFEST);
        let fail = |why: String| format!("{file}: {why}");
        ContentId::new(mod_id.clone(), id).map_err(|e| fail(format!("the stage's name: {e}")))?;
        let raw: Raw = toml::from_str(text).map_err(|e| {
            let message = e.message();
            fail(message.lines().next().unwrap_or(message).to_owned())
        })?;
        let name = raw.name.trim().to_owned();
        if name.is_empty() {
            return Err(fail("`name` is empty".into()));
        }
        if name.chars().count() > MOST_NAME_LEN {
            return Err(fail(format!(
                "`name` is longer than {MOST_NAME_LEN} characters"
            )));
        }
        if name.chars().any(char::is_control) || !name.is_ascii() {
            return Err(fail(
                "`name` holds a character the game's menus cannot draw (plain ASCII only)".into(),
            ));
        }
        let base_track = track_of_course(raw.base).ok_or_else(|| {
            fail(format!(
                "`base` {} is not one of the game's 36 stages",
                raw.base
            ))
        })?;
        Ok(StageDef {
            id: id.to_owned(),
            name,
            base_course: raw.base,
            base_track,
        })
    }

    /// The text of the manifest of a stage called `name` made from the game's stage `base`.
    pub fn manifest_text(name: &str, base: u32) -> String {
        format!("name = \"{name}\"\nbase = {base}\n")
    }

    /// The stage's content id.
    pub fn content_id(&self, mod_id: &ModId) -> ContentId {
        ContentId::new(mod_id.clone(), &self.id).expect("checked when parsed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modid() -> ModId {
        ModId::new("flats").unwrap()
    }

    #[test]
    fn a_stage_may_hold_its_own_pictures() {
        assert_eq!(picture_number("tx0950.pcx"), Some(950));
        assert_eq!(picture_file(902), "tx0902.pcx");
        for bad in [
            "tx0951.pcx",
            "tx0990.pcx",
            "tx0900.pcx",
            "tx950.pcx",
            "tx0950.png",
            "x.pcx",
        ] {
            assert_eq!(picture_number(bad), None, "{bad}");
        }
        let keys = [
            "stages/a/stage.toml",
            "stages/a/cdat00c",
            "stages/a/tx0902.pcx",
        ];
        assert_eq!(files_problem(keys), None);
        assert!(files_problem([keys[0], keys[1], "stages/a/tx0903.pcx"]).is_some());
    }

    #[test]
    fn a_stage_is_read_with_its_base() {
        let s = StageDef::parse(&modid(), "flat", "name = \"Flat Test\"\nbase = 41\n").unwrap();
        assert_eq!(s.name, "Flat Test");
        assert_eq!((s.base_course, s.base_track), (41, 0));
        assert_eq!(s.content_id(&modid()).to_string(), "flats:flat");
        let made = StageDef::manifest_text("Flat Test", 41);
        assert_eq!(StageDef::parse(&modid(), "flat", &made).unwrap(), s);
    }

    #[test]
    fn a_bad_stage_is_refused_with_the_reason() {
        let cases = [
            ("name = \"x\"\nbase = 40\n", "40"),
            ("name = \"\"\nbase = 41\n", "empty"),
            ("name = \"x\"\n", "base"),
            ("name = \"x\"\nbase = 41\nspeed = 3\n", "speed"),
            ("name = \"Gr\u{e4}\"\nbase = 41\n", "ASCII"),
        ];
        for (text, want) in cases {
            let e = StageDef::parse(&modid(), "flat", text).unwrap_err();
            assert!(
                e.contains(want) && e.contains("stages/flat/stage.toml"),
                "{e}"
            );
        }
        let e = StageDef::parse(&modid(), "Flat", "name = \"x\"\nbase = 41\n").unwrap_err();
        assert!(e.contains("stage's name"), "{e}");
    }

    #[test]
    fn stage_files_are_found_by_their_keys() {
        assert_eq!(id_of_manifest_key("stages/flat/stage.toml"), Some("flat"));
        assert_eq!(id_of_manifest_key("stages/flat/cdat00c"), None);
        assert_eq!(id_of_manifest_key("files/stages/flat/stage.toml"), None);
        assert_eq!(split_key("stages/flat/cdat00c"), Some(("flat", "cdat00c")));
        assert_eq!(split_key("stages/loose"), None);
        assert_eq!(key("flat", COURSE), "stages/flat/cdat00c");
    }

    #[test]
    fn the_files_of_a_stage_are_checked() {
        let ok = [
            "stages/a/stage.toml",
            "stages/a/cdat00c",
            "stages/a/localdat",
            "files/x",
        ];
        assert_eq!(files_problem(ok), None);
        assert_eq!(files_problem(["files/x"]), None);
        let why = files_problem(["stages/a/stage.toml"]).unwrap();
        assert!(why.contains("no cdat00c"), "{why}");
        let why = files_problem(["stages/a/cdat00c"]).unwrap();
        assert!(why.contains("no stage.toml"), "{why}");
        let why =
            files_problem(["stages/a/stage.toml", "stages/a/cdat00c", "stages/a/cdat00"]).unwrap();
        assert!(why.contains("not a file of a stage"), "{why}");
        let why = files_problem(["stages/loose.txt"]).unwrap();
        assert!(why.contains("not inside a stage's folder"), "{why}");
    }
}
