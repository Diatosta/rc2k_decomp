//! The joins of a course, named by stage and end: a course is a list of stages, each driven
//! forwards or reversed, and between two neighbours lies a join that leaves the first stage at one
//! of its ends and enters the second at one of its ends.
//!
//! A stage driven forwards is entered at its start and left at its finish; a reversed one is
//! entered at its finish and left at its start. A join is named by the two stages and the two ends
//! (`41 finish -> 42 start`, `41 start -> 42 start`). The same two ends of the same two stages are
//! the same join wherever they occur in the course: a stage may be driven more than once, and
//! each occurrence of a join is built from the one set of entries.
//!
//! A stage that occurs again is another copy of its files in the course, so each occurrence has a
//! **tag**, a number of its own: the stage's own number the first time, and `REPEAT_STEP` more for
//! each later one. The documents name stages by their own number (the identity); the builder's
//! faces carry the tag.

use crate::Direction;

/// What a later occurrence of a stage adds to its number for its tag: the stage's numbers are
/// below this (1 to 99 for the game's, `program::MOD_STAGE_NUMBER_FROM` and up for a mod's).
pub const REPEAT_STEP: u32 = 1000;

/// One end of a stage's route.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    Start,
    Finish,
}

impl End {
    /// The word the documents use.
    pub fn word(self) -> &'static str {
        match self {
            End::Start => "start",
            End::Finish => "finish",
        }
    }

    /// The end a stage driven `way` is left at (the join's first end).
    pub fn left_by(way: Direction) -> End {
        match way {
            Direction::Forward => End::Finish,
            Direction::Backward => End::Start,
        }
    }

    /// The end a stage driven `way` is entered at (the join's second end).
    pub fn entered_by(way: Direction) -> End {
        match way {
            Direction::Forward => End::Start,
            Direction::Backward => End::Finish,
        }
    }
}

/// The ends of a join: the end of the first stage it leaves at, the end of the second it enters at.
pub type Ends = [End; 2];

/// The ends of the join between two neighbours driven the ways `first` and `second`.
pub fn ends_of(first: Direction, second: Direction) -> Ends {
    [End::left_by(first), End::entered_by(second)]
}

/// The ends a join has when a document names it by its first stage alone (the documents before
/// joins were named by their ends): in a document driven forwards the first stage's finish and
/// the second's start, in one driven backwards (each stage reversed) the first's start and the
/// second's finish.
pub fn legacy_ends(way: Direction) -> Ends {
    ends_of(way, way)
}

/// The words of a pair of ends, as a document writes them (`finish_start`).
pub fn ends_word(ends: Ends) -> String {
    format!("{}_{}", ends[0].word(), ends[1].word())
}

/// The ends a document's words name. None: not one of the four pairs.
pub fn ends_from_word(word: &str) -> Option<Ends> {
    let (a, b) = word.split_once('_')?;
    let end = |w: &str| match w {
        "start" => Some(End::Start),
        "finish" => Some(End::Finish),
        _ => None,
    };
    Some([end(a)?, end(b)?])
}

/// The four pairs of ends in the order a document's choice lists them.
pub const ALL_ENDS: [Ends; 4] = [
    [End::Finish, End::Start],
    [End::Start, End::Finish],
    [End::Finish, End::Finish],
    [End::Start, End::Start],
];

/// A join: two stages (by their own numbers) and the ends it joins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JoinId {
    pub stages: [u32; 2],
    pub ends: Ends,
}

impl JoinId {
    /// The join in words, as the editor shows it: `41 finish -> 42 start`.
    pub fn words(&self) -> String {
        format!(
            "{} {} -> {} {}",
            self.stages[0],
            self.ends[0].word(),
            self.stages[1],
            self.ends[1].word()
        )
    }
}

/// The stage's own number a tag stands for.
pub fn identity_of(tag: u32) -> u32 {
    tag % REPEAT_STEP
}

/// The tag of each occurrence in a course of the stages `ids` (in the order driven): the stage's
/// number the first time it occurs, `REPEAT_STEP` more for each time after.
pub fn tags_of(ids: &[u32]) -> Vec<u32> {
    ids.iter()
        .enumerate()
        .map(|(n, &id)| id + REPEAT_STEP * ids[..n].iter().filter(|&&p| p == id).count() as u32)
        .collect()
}

/// The join at each place between neighbours of a course of the stages `ids` driven the ways
/// `ways` (one fewer than the stages).
pub fn joins_of(ids: &[u32], ways: &[Direction]) -> Vec<JoinId> {
    ids.windows(2)
        .zip(ways.windows(2))
        .map(|(stages, ways)| JoinId {
            stages: [stages[0], stages[1]],
            ends: ends_of(ways[0], ways[1]),
        })
        .collect()
}

/// For each join of the course, the first place (from 0) that has the same join: the place itself
/// for a join that does not occur earlier. A join that occurs again is built as a copy of the
/// first.
pub fn first_of_each(joins: &[JoinId]) -> Vec<usize> {
    joins
        .iter()
        .enumerate()
        .map(|(n, join)| joins[..=n].iter().position(|j| j == join).unwrap_or(n))
        .collect()
}

/// Whether a course needs its stages' ways told in the labels of where its faces came from: it
/// takes a stage more than once, or its stages do not all go one way. A course of each stage once,
/// all going one way, has the labels it always had, and its join is named by its first stage alone
/// where the editor writes one (`legacy_ends`).
pub fn is_extended(ids: &[u32], ways: &[Direction]) -> bool {
    ids.iter().enumerate().any(|(n, id)| ids[..n].contains(id))
        || ways.iter().any(|&w| w != ways[0])
}

/// The label of the faces that came from the stage at a place of the course (`stage 41`; a stage
/// of a mod has its id after the number, `stage 101 (night)`; in an extended course a stage driven
/// backwards has ` reversed` after it).
pub fn stage_label(tag: u32, id: Option<&str>, way: Direction, extended: bool) -> String {
    let mut label = format!("stage {tag}");
    if let Some(id) = id {
        label.push_str(&format!(" ({id})"));
    }
    if extended && way == Direction::Backward {
        label.push_str(REVERSED);
    }
    label
}

/// What a label of a reversed stage has after it.
const REVERSED: &str = " reversed";

/// What a label of a stage that is not driven in the course has after the stage's number: faces
/// of such a stage may still be in the course (a join's corrections name them), and the places
/// of the course are the labels listed without it.
const OUTSIDE: &str = " outside the course";

/// The label of the faces that came from stage `tag`, which the course does not drive
/// (`stage 41 outside the course`).
pub fn outside_label(tag: u32) -> String {
    format!("stage {tag}{OUTSIDE}")
}

/// The stage's tag and way a label names (`stage_label`, `outside_label`). None: not a stage's label.
pub fn parse_label(label: &str) -> Option<(u32, Direction)> {
    let (rest, way) = split_label(label)?;
    let (tag, _) = split_id(rest);
    Some((tag.parse().ok()?, way))
}

/// The id of the mod stage a label names (`stage 101 (night)`). None: a stage of the game, or not a
/// stage's label.
pub fn label_id(label: &str) -> Option<&str> {
    let (rest, _) = split_label(label)?;
    split_id(rest).1
}

/// The part of a label after `stage ` without the endings, and the way the ending says.
fn split_label(label: &str) -> Option<(&str, Direction)> {
    let label = label.strip_suffix(OUTSIDE).unwrap_or(label);
    let rest = label.strip_prefix("stage ")?;
    Some(match rest.strip_suffix(REVERSED) {
        Some(rest) => (rest, Direction::Backward),
        None => (rest, Direction::Forward),
    })
}

/// A label's tag text and the id in brackets after it, if it has one.
fn split_id(rest: &str) -> (&str, Option<&str>) {
    match rest.split_once(" (") {
        Some((tag, id)) => (tag, id.strip_suffix(')')),
        None => (rest, None),
    }
}

/// The place a label stands for in the course driven (`stage_label`): None for a label of a stage
/// the course does not drive, and for any other label.
pub fn course_place(label: &str) -> Option<(u32, Direction)> {
    if label.ends_with(OUTSIDE) {
        return None;
    }
    parse_label(label)
}

/// Refused, in words: a course in which a stage follows itself (the join's two ends would be one
/// stage's, and a face named by its stage would be at either).
pub fn check_neighbours(ids: &[u32]) -> Result<(), String> {
    match ids.windows(2).position(|w| w[0] == w[1]) {
        Some(n) => Err(format!(
            "stage {} follows itself (stages {} and {}): a join joins two different stages",
            ids[n],
            n + 1,
            n + 2
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::{Backward, Forward};

    #[test]
    fn the_ends_of_a_join_follow_the_ways_of_its_stages() {
        assert_eq!(
            ends_of(Forward, Forward),
            [End::Finish, End::Start],
            "41 finish -> 42 start"
        );
        assert_eq!(ends_of(Backward, Backward), [End::Start, End::Finish]);
        assert_eq!(ends_of(Forward, Backward), [End::Finish, End::Finish]);
        assert_eq!(ends_of(Backward, Forward), [End::Start, End::Start]);
        assert_eq!(legacy_ends(Forward), ALL_ENDS[0]);
        assert_eq!(legacy_ends(Backward), ALL_ENDS[1]);
    }

    #[test]
    fn ends_are_written_and_read_as_words() {
        for ends in ALL_ENDS {
            assert_eq!(ends_from_word(&ends_word(ends)), Some(ends));
        }
        assert_eq!(ends_from_word("middle_start"), None);
        assert_eq!(ends_from_word("start"), None);
    }

    #[test]
    fn a_stage_that_occurs_again_has_a_tag_of_its_own() {
        assert_eq!(tags_of(&[41, 42, 41, 42, 41]), [41, 42, 1041, 1042, 2041]);
        assert_eq!(identity_of(2041), 41);
        assert_eq!(identity_of(42), 42);
        // A course with every stage once is tagged by the stages' own numbers.
        assert_eq!(tags_of(&[41, 42, 43]), [41, 42, 43]);
    }

    #[test]
    fn the_same_join_is_the_same_wherever_it_occurs() {
        let ids = [41, 42, 41, 42];
        let joins = joins_of(&ids, &[Forward; 4]);
        assert_eq!(joins[0].words(), "41 finish -> 42 start");
        assert_eq!(joins[1].words(), "42 finish -> 41 start");
        assert_eq!(joins[2], joins[0]);
        assert_eq!(first_of_each(&joins), [0, 1, 0]);
        // The same stages driven the other way are other joins.
        let ways = [Forward, Forward, Backward, Forward];
        let mixed = joins_of(&ids, &ways);
        assert_eq!(mixed[1].words(), "42 finish -> 41 finish");
        assert_eq!(mixed[2].words(), "41 start -> 42 start");
        assert_eq!(first_of_each(&mixed), [0, 1, 2]);
    }

    #[test]
    fn labels_say_the_way_of_a_stage_only_in_a_course_that_needs_it() {
        assert!(!is_extended(&[41, 42, 43], &[Backward; 3]));
        assert!(is_extended(&[41, 42, 41], &[Forward; 3]));
        assert!(is_extended(&[41, 42, 43], &[Forward, Backward, Forward]));
        assert_eq!(stage_label(41, None, Backward, false), "stage 41");
        assert_eq!(
            stage_label(1041, None, Backward, true),
            "stage 1041 reversed"
        );
        assert_eq!(stage_label(42, None, Forward, true), "stage 42");
        let own = stage_label(1101, Some("night"), Backward, true);
        assert_eq!(own, "stage 1101 (night) reversed");
        assert_eq!(parse_label(&own), Some((1101, Backward)));
        assert_eq!(label_id(&own), Some("night"));
        assert_eq!(label_id("stage 41"), None);
        assert_eq!(
            parse_label(&format!(
                "{}{OUTSIDE}",
                stage_label(101, Some("a"), Forward, false)
            )),
            Some((101, Forward))
        );
        for (tag, way) in [(41, Forward), (1041, Backward)] {
            assert_eq!(
                parse_label(&stage_label(tag, None, way, true)),
                Some((tag, way))
            );
        }
        assert_eq!(parse_label("made by the builder"), None);
        assert_eq!(parse_label("stage x"), None);
        // A stage the course does not drive names its faces, but is no place of the course.
        assert_eq!(parse_label(&outside_label(43)), Some((43, Forward)));
        assert_eq!(course_place(&outside_label(43)), None);
        assert_eq!(course_place("stage 43 reversed"), Some((43, Backward)));
    }

    #[test]
    fn a_stage_may_not_follow_itself() {
        assert!(check_neighbours(&[41, 42, 41]).is_ok());
        assert!(check_neighbours(&[41, 41, 42]).is_err());
    }
}
