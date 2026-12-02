//! A rally a mod adds, made of stages the game already has: `rallies/<id>.toml` in the mod.
//!
//! ```toml
//! name = "Grand Tour"          # what the stage choice shows
//!
//! [[stage]]                    # exactly six, in the order they are driven
//! course = 41                  # the stage's number in the game's files (level41)
//! direction = "forward"        # or "reverse"; forward when left out
//!
//! [[stage]]
//! stage = "flat"               # or a stage a mod adds: its own (`stages/flat/`) or `mod:flat`
//! ```
//!
//! The stage's own texts, map and pictures are the original stage's (a mod's stage has the ones
//! of its base stage, `super::stage`). The file is one of the
//! mod's data files, so it is part of the mod's fingerprint: a replay or a saved game made in
//! the rally is played back only with the same rally.

use super::id::{ContentId, ModId};
use serde::Deserialize;

/// The stages of a rally.
pub const STAGES: usize = 6;
/// The longest name (what the stage choice's title has room for), in characters.
pub const MOST_NAME_LEN: usize = 28;
/// The folder, in a mod, whose files are rallies.
pub const FOLDER: &str = "rallies/";
/// The ending of a rally file.
pub const ENDING: &str = ".toml";

/// The course numbers of the game's 36 stages, in the order of its stage table (a stage's place
/// here is its track number).
pub const COURSES: [u32; 36] = [
    41, 42, 43, 44, 45, 46, 61, 62, 63, 64, 65, 66, 31, 32, 33, 34, 35, 36, 71, 72, 73, 74, 75, 76,
    51, 52, 53, 54, 55, 56, 21, 22, 23, 24, 25, 26,
];

/// The track (the place in the game's stage table) of a course number.
pub fn track_of_course(course: u32) -> Option<u32> {
    COURSES.iter().position(|&c| c == course).map(|n| n as u32)
}

/// Which way a stage is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Reverse,
}

impl Direction {
    /// The stage group (the stage choice's set) the game drives that way: 0 forward, 1 reverse.
    pub fn group(self) -> u32 {
        match self {
            Direction::Forward => 0,
            Direction::Reverse => 1,
        }
    }
}

/// Which stage a rally's stage is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// One of the game's 36.
    Game {
        course: u32,
        /// The place in the game's stage table (`track_of_course`).
        track: u32,
    },
    /// A stage a mod adds (`super::stage`): which one is known when the mods are put together.
    Mod(ContentId),
}

/// One stage of a rally.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub place: Place,
    pub direction: Direction,
}

/// A rally, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rally {
    /// The file's name without its ending: the rally's name inside its mod.
    pub id: String,
    pub name: String,
    pub stages: [Stage; STAGES],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStage {
    course: Option<u32>,
    stage: Option<String>,
    direction: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    #[serde(default)]
    stage: Vec<RawStage>,
}

/// The rally's name when `key` (a file's key in the mod, `overlay::key`) is a rally file.
pub fn id_of_key(key: &str) -> Option<&str> {
    key.strip_prefix(FOLDER)?
        .strip_suffix(ENDING)
        .filter(|id| !id.contains('/'))
}

impl Rally {
    /// The rally `text` holds, named `id` in mod `mod_id`; the reason in words when it is not
    /// one this program can run.
    pub fn parse(mod_id: &ModId, id: &str, text: &str) -> Result<Rally, String> {
        let file = format!("{FOLDER}{id}{ENDING}");
        let fail = |why: String| format!("{file}: {why}");
        ContentId::new(mod_id.clone(), id).map_err(|e| fail(format!("the rally's name: {e}")))?;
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
        if raw.stage.len() != STAGES {
            return Err(fail(format!(
                "a rally has {STAGES} stages; this one has {}",
                raw.stage.len()
            )));
        }
        let mut stages = Vec::with_capacity(STAGES);
        for (n, s) in raw.stage.iter().enumerate() {
            let place = match (s.course, &s.stage) {
                (Some(course), None) => Place::Game {
                    course,
                    track: track_of_course(course).ok_or_else(|| {
                        fail(format!(
                            "stage {}: course {course} is not one of the game's 36 stages",
                            n + 1
                        ))
                    })?,
                },
                (None, Some(name)) => {
                    let named = match name.split_once(':') {
                        Some(_) => name.parse::<ContentId>(),
                        None => ContentId::new(mod_id.clone(), name),
                    };
                    Place::Mod(
                        named.map_err(|e| {
                            fail(format!("stage {}: the stage `{name}`: {e}", n + 1))
                        })?,
                    )
                }
                _ => {
                    return Err(fail(format!(
                        "stage {}: it has either `course` (a stage of the game) or `stage` (a stage of a mod), not both and not neither",
                        n + 1
                    )));
                }
            };
            let direction = match s.direction.as_deref() {
                None | Some("forward") => Direction::Forward,
                Some("reverse") => Direction::Reverse,
                Some(other) => {
                    return Err(fail(format!(
                        "stage {}: direction `{other}` is neither `forward` nor `reverse`",
                        n + 1
                    )));
                }
            };
            stages.push(Stage { place, direction });
        }
        Ok(Rally {
            id: id.to_owned(),
            name,
            stages: stages.try_into().expect("six stages"),
        })
    }

    /// The first stage of the rally that is a stage of a mod not among `held`: its place in the
    /// rally (from 1) and its content id.
    pub fn first_missing_stage(&self, held: &[ContentId]) -> Option<(usize, &ContentId)> {
        self.stages
            .iter()
            .enumerate()
            .find_map(|(n, stage)| match &stage.place {
                Place::Mod(named) if !held.contains(named) => Some((n + 1, named)),
                _ => None,
            })
    }

    /// The rally's content id.
    pub fn content_id(&self, mod_id: &ModId) -> ContentId {
        ContentId::new(mod_id.clone(), &self.id).expect("checked when parsed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "name = \"Grand Tour\"\n\
        [[stage]]\ncourse = 41\n\
        [[stage]]\ncourse = 66\ndirection = \"reverse\"\n\
        [[stage]]\ncourse = 31\n[[stage]]\ncourse = 71\n[[stage]]\ncourse = 51\n[[stage]]\ncourse = 21\n";

    fn modid() -> ModId {
        ModId::new("tours").unwrap()
    }

    #[test]
    fn the_36_courses_are_all_different_and_in_six_tens() {
        let mut sorted = COURSES;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] < w[1]));
        for rally in COURSES.chunks(6) {
            assert!(rally.iter().all(|c| c / 10 == rally[0] / 10), "{rally:?}");
        }
        assert_eq!(track_of_course(41), Some(0));
        assert_eq!(track_of_course(26), Some(35));
        assert_eq!(track_of_course(40), None);
    }

    #[test]
    fn a_rally_is_read_with_its_order_and_directions() {
        let r = Rally::parse(&modid(), "grand", GOOD).unwrap();
        assert_eq!(r.name, "Grand Tour");
        assert_eq!(r.content_id(&modid()).to_string(), "tours:grand");
        let seen: Vec<_> = r
            .stages
            .iter()
            .map(|s| match s.place {
                Place::Game { course, track } => (course, track, s.direction.group()),
                Place::Mod(_) => unreachable!("the good rally has the game's stages only"),
            })
            .collect();
        assert_eq!(
            seen,
            [
                (41, 0, 0),
                (66, 11, 1),
                (31, 12, 0),
                (71, 18, 0),
                (51, 24, 0),
                (21, 30, 0)
            ]
        );
    }

    #[test]
    fn a_bad_rally_is_refused_with_the_reason() {
        let with = |from: &str, to: &str| GOOD.replacen(from, to, 1);
        let cases = [
            (with("course = 41", "course = 40"), "course 40"),
            (with("reverse", "sideways"), "sideways"),
            (with("name = \"Grand Tour\"", "name = \"\""), "empty"),
            (with("Grand Tour", &"x".repeat(MOST_NAME_LEN + 1)), "longer"),
            (with("Grand Tour", "Gr\u{e4}nd"), "ASCII"),
            (with("name", "label"), "label"),
            (GOOD.replacen("[[stage]]\ncourse = 21\n", "", 1), "has 5"),
            (format!("{GOOD}[[stage]]\ncourse = 21\n"), "has 7"),
            (with("course = 41", "course = 41\nspeed = 3"), "speed"),
            ("name = \"x\"".to_owned(), "has 0"),
        ];
        for (text, want) in cases {
            let e = Rally::parse(&modid(), "grand", &text).unwrap_err();
            assert!(e.contains(want) && e.contains("rallies/grand.toml"), "{e}");
        }
        let e = Rally::parse(&modid(), "Grand", GOOD).unwrap_err();
        assert!(e.contains("rally's name"), "{e}");
    }

    #[test]
    fn a_stage_of_a_mod_is_named_by_its_content_id() {
        let text = GOOD
            .replacen("course = 41", "stage = \"flat\"", 1)
            .replacen("course = 66", "stage = \"other:hills\"", 1);
        let r = Rally::parse(&modid(), "grand", &text).unwrap();
        assert_eq!(
            r.stages[0].place,
            Place::Mod(ContentId::new(modid(), "flat").unwrap())
        );
        assert_eq!(
            r.stages[1].place,
            Place::Mod("other:hills".parse::<ContentId>().unwrap())
        );
        assert_eq!(r.stages[1].direction, Direction::Reverse);
        let held = [ContentId::new(modid(), "flat").unwrap()];
        assert_eq!(r.first_missing_stage(&held[..0]).unwrap().0, 1);
        let hills: ContentId = "other:hills".parse().unwrap();
        assert_eq!(r.first_missing_stage(&held), Some((2, &hills)));
        assert_eq!(
            r.first_missing_stage(&[held[0].clone(), hills.clone()]),
            None
        );
        for (bad, want) in [
            (
                GOOD.replacen("course = 41", "course = 41\nstage = \"a\"", 1),
                "not both",
            ),
            (
                GOOD.replacen("course = 41", "direction = \"forward\"", 1),
                "not neither",
            ),
            (
                GOOD.replacen("course = 41", "stage = \"Flat\"", 1),
                "the stage `Flat`",
            ),
        ] {
            let e = Rally::parse(&modid(), "grand", &bad).unwrap_err();
            assert!(e.contains(want), "{e}");
        }
    }

    #[test]
    fn rally_files_are_found_by_their_keys() {
        assert_eq!(id_of_key("rallies/grand.toml"), Some("grand"));
        assert_eq!(id_of_key("rallies/sub/grand.toml"), None);
        assert_eq!(id_of_key("rallies/grand.txt"), None);
        assert_eq!(id_of_key("files/grand.toml"), None);
    }
}
