//! How a document names a stage. A stage of the game is named by its course number (`41`), as the
//! documents always did. A stage of a mod is named by its own id (`night`), never by the number
//! the builder gives it for the run (its place in the course), so a reordered or edited rally
//! file cannot make saved hand work point at another stage. A stage driven again is its name and
//! `#` and how many times it came before (`night#1`; an id has no `#`).
//!
//! The builder's numbers are what the rest of the crate works with. Between a document's text and
//! those numbers stands the table of the course in hand (`StageNames`), put in force for the
//! thread while a document is read or written (`StageNames::in_force`). A text that names a mod
//! stage the course does not have, or a mod stage's number, is refused, never read as another
//! stage.

use crate::course_joins::{self, REPEAT_STEP, identity_of};
use std::cell::RefCell;

/// The first number a stage of a mod has in a route's documents: its place in the course (from 1)
/// after this. The game's own stages are numbered 1 to 99, so no number is two stages'.
pub const MOD_STAGE_NUMBER_FROM: u32 = 100;

/// The longest id of a stage (a content name's longest).
const MOST_ID_LEN: usize = 48;

/// The longest text a stage is named by (an id's longest, a `#` and a repeat count).
pub const MOST_STAGE_TEXT_CHARS: u16 = 52;

/// The separator between a stage's id and how many times it came before: not a character an id
/// can hold (an id is lower-case letters, digits, `_` and `-`).
const REPEAT_MARK: char = '#';

/// Whether a stage's own number (without the repeat step) is a mod stage's.
pub fn is_mod_number(identity: u32) -> bool {
    identity > MOD_STAGE_NUMBER_FROM
}

/// The mod stages of a course: their numbers for this run and their ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StageNames {
    mods: Vec<(u32, String)>,
}

thread_local! {
    static IN_FORCE: RefCell<StageNames> = RefCell::new(StageNames::default());
}

impl StageNames {
    /// The table of mod stages given as `(number, id)`. Refused: a number that is no mod stage's,
    /// a number or an id twice, an id that is not a stage's name.
    pub fn new(mods: Vec<(u32, String)>) -> Result<Self, String> {
        for (n, (number, id)) in mods.iter().enumerate() {
            if !is_mod_number(*number) || *number >= REPEAT_STEP {
                return Err(format!("{number} is not the number of a mod's stage"));
            }
            if !is_stage_id(id) {
                return Err(format!(
                    "`{id}` is not a stage's id (lower-case letters, digits, `_` and `-`)"
                ));
            }
            if mods[..n].iter().any(|(m, i)| m == number || i == id) {
                return Err(format!("the stage `{id}` ({number}) is listed twice"));
            }
        }
        Ok(Self { mods })
    }

    /// The table of a course whose stages in the order driven are `course`: `None` for a stage of
    /// the game, the id for a stage of a mod. A mod stage's number is
    /// `MOD_STAGE_NUMBER_FROM` and the place (from 1) of its first occurrence: what the builder
    /// numbers them for a run, and what documents named them by before they were named by id.
    pub fn of_course(course: &[Option<&str>]) -> Result<Self, String> {
        let mut mods: Vec<(u32, String)> = Vec::new();
        for (place, id) in course.iter().enumerate() {
            if let Some(id) = id
                && !mods.iter().any(|(_, i)| i == id)
            {
                mods.push((MOD_STAGE_NUMBER_FROM + place as u32 + 1, (*id).to_owned()));
            }
        }
        Self::new(mods)
    }

    /// The id of the mod stage numbered `identity`.
    pub fn id_of(&self, identity: u32) -> Option<&str> {
        self.mods
            .iter()
            .find(|(n, _)| *n == identity)
            .map(|(_, id)| id.as_str())
    }

    /// The number of the mod stage called `id`.
    fn number_of(&self, id: &str) -> Option<u32> {
        self.mods.iter().find(|(_, i)| i == id).map(|(n, _)| *n)
    }

    /// Puts this table in force for the thread, for good (until another is put): a program that
    /// learns of its course call by call (the editor's) keeps the course's latest.
    pub fn put_in_force(self) {
        IN_FORCE.with(|t| *t.borrow_mut() = self);
    }

    /// Runs `f` with this table in force for the thread, and puts the previous one back after.
    pub fn in_force<R>(self, f: impl FnOnce() -> R) -> R {
        let before = IN_FORCE.with(|t| std::mem::replace(&mut *t.borrow_mut(), self));
        let result = f();
        IN_FORCE.with(|t| *t.borrow_mut() = before);
        result
    }

    /// The table of the mod stages the sources' labels name (`course_joins::stage_label`): what an
    /// editor program learns of the course it edits.
    pub fn of_labels<'a>(labels: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut mods: Vec<(u32, String)> = Vec::new();
        for label in labels {
            if let (Some((tag, _)), Some(id)) = (
                course_joins::parse_label(label),
                course_joins::label_id(label),
            ) {
                let number = identity_of(tag);
                if !mods.iter().any(|(n, _)| *n == number) {
                    mods.push((number, id.to_owned()));
                }
            }
        }
        Self::new(mods)
    }

    /// The text a stage is named by in a document: the number of a stage of the game, the id of a
    /// mod's (with the repeat when `tag` is a later occurrence). `tag` is the stage's own number
    /// or its tag (`course_joins::tags_of`).
    pub fn text_of(&self, tag: u32) -> Result<String, String> {
        let identity = identity_of(tag);
        if !is_mod_number(identity) {
            return Ok(tag.to_string());
        }
        let id = self.id_of(identity).ok_or_else(|| {
            format!("the stage numbered {identity} is no stage of a mod in this course")
        })?;
        Ok(match tag / REPEAT_STEP {
            0 => id.to_owned(),
            again => format!("{id}{REPEAT_MARK}{again}"),
        })
    }

    /// The number (or tag) a document's text for a stage stands for. A mod stage's number is
    /// refused: it is named by its id.
    pub fn tag_of(&self, text: &str) -> Result<u32, String> {
        if text.bytes().all(|b| b.is_ascii_digit()) && !text.is_empty() {
            let tag: u32 = text
                .parse()
                .map_err(|_| format!("`{text}` is not a stage's number"))?;
            if is_mod_number(identity_of(tag)) {
                return Err(format!(
                    "`{text}` is the number of a stage of a mod: name the stage by its id"
                ));
            }
            return Ok(tag);
        }
        let (id, again) = match text.split_once(REPEAT_MARK) {
            Some((id, again)) => (
                id,
                again
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| (1..=99).contains(&n))
                    .ok_or_else(|| {
                        format!("`{text}`: the count after `{REPEAT_MARK}` is 1 to 99")
                    })?,
            ),
            None => (text, 0),
        };
        if !is_stage_id(id) {
            return Err(format!("`{text}` is not a stage's number or id"));
        }
        let number = self
            .number_of(id)
            .ok_or_else(|| format!("the course has no stage of a mod called `{id}`"))?;
        Ok(number + REPEAT_STEP * again)
    }
}

/// Whether `id` is the name a mod's stage has (as `rc2k_core::mods::id` names content).
fn is_stage_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MOST_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// The id of the mod stage numbered `identity` under the table in force.
pub fn id_in_force(identity: u32) -> Option<String> {
    IN_FORCE.with(|t| t.borrow().id_of(identity).map(str::to_owned))
}

/// The text a stage is named by under the table in force.
pub fn text_of(tag: u32) -> Result<String, String> {
    IN_FORCE.with(|t| t.borrow().text_of(tag))
}

/// The number a text stands for under the table in force.
pub fn tag_of(text: &str) -> Result<u32, String> {
    IN_FORCE.with(|t| t.borrow().tag_of(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> StageNames {
        StageNames::new(vec![(101, "night".into()), (103, "lake-2".into())]).unwrap()
    }

    #[test]
    fn a_stage_of_the_game_is_its_number_and_a_stage_of_a_mod_its_id() {
        let n = names();
        assert_eq!(n.text_of(41).unwrap(), "41");
        assert_eq!(n.text_of(1041).unwrap(), "1041");
        assert_eq!(n.text_of(101).unwrap(), "night");
        assert_eq!(n.text_of(2103).unwrap(), "lake-2#2");
        for tag in [41, 1041, 101, 103, 2103] {
            assert_eq!(n.tag_of(&n.text_of(tag).unwrap()).unwrap(), tag);
        }
    }

    #[test]
    fn the_same_names_make_other_numbers_when_the_course_is_ordered_otherwise() {
        let other = StageNames::new(vec![(102, "night".into())]).unwrap();
        let text = names().text_of(101).unwrap();
        assert_eq!(other.tag_of(&text).unwrap(), 102);
    }

    #[test]
    fn what_names_no_stage_is_refused_never_taken_for_another() {
        let n = names();
        assert!(n.tag_of("101").unwrap_err().contains("by its id"));
        assert!(n.tag_of("1102").unwrap_err().contains("by its id"));
        assert!(n.tag_of("day").unwrap_err().contains("no stage"));
        assert!(n.tag_of("night#0").is_err());
        assert!(n.tag_of("night#").is_err());
        assert!(n.tag_of("Night").is_err());
        assert!(n.tag_of("").is_err());
        assert!(n.text_of(102).unwrap_err().contains("no stage"));
        assert!(StageNames::default().text_of(101).is_err());
    }

    #[test]
    fn a_course_numbers_a_mod_stage_by_the_place_of_its_first_occurrence() {
        let n = StageNames::of_course(&[None, Some("night"), None, Some("lake"), Some("night")])
            .unwrap();
        assert_eq!(n.text_of(102).unwrap(), "night");
        assert_eq!(n.text_of(104).unwrap(), "lake");
        assert_eq!(n.tag_of("night#1").unwrap(), 1102);
    }

    #[test]
    fn a_table_is_checked() {
        assert!(StageNames::new(vec![(41, "a".into())]).is_err());
        assert!(StageNames::new(vec![(101, "A".into())]).is_err());
        assert!(StageNames::new(vec![(101, "a#1".into())]).is_err());
        assert!(StageNames::new(vec![(101, "a".into()), (101, "b".into())]).is_err());
        assert!(StageNames::new(vec![(101, "a".into()), (102, "a".into())]).is_err());
    }

    #[test]
    fn the_table_in_force_is_the_threads_for_the_time_of_the_call() {
        assert!(text_of(101).is_err());
        let seen = names().in_force(|| text_of(101).unwrap());
        assert_eq!(seen, "night");
        assert!(text_of(101).is_err(), "put back after");
    }
}
