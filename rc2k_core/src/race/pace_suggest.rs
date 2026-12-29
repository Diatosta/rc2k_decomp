//! Co-driver calls suggested from a course's road, as notes of a pace file (`race::pace_file`)
//! with the reason for each, for a modder to review and take: the bends (an `auto` corner each,
//! which the game grades as the stage loads), the square corners and hairpins, the bends that
//! tighten or open, the crests and jumps, the things the stage's builder knows are on the road
//! (junctions, fords, bridges) and the finish.
//!
//! The finding is the road kit's (`rc2k_roadkit::pace_finder`, shared with the connected rally's
//! builder); this module reads the route out of the course, turns the finder's phrases into the
//! file's, and keeps only notes the game takes: each suggestion is placed on the route as the
//! game's load places it (`pace_file::place`), and one it cannot place is left out and told.

use super::pace_file::{Direction, Note, Route, notes_problem, place};
use crate::race::pace_file::CourseRoute;
use crate::stage_edit::check::{CHECK, TIMED, route};
use crate::stage_edit::image::{CourseImage, dword};
use rc2k_roadkit::pace_finder::{self as finder};
pub use rc2k_roadkit::pace_finder::{Feature, Kind, Thing};

/// A suggested note: the note as the file would say it, what made it and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggested {
    pub note: Note,
    pub kind: Kind,
    pub reason: String,
    /// What the co-driver says, an `auto` corner as the game will grade it ("long right 3").
    pub says: String,
}

/// The suggestions for a route, and a line for each one left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suggestions {
    pub notes: Vec<Suggested>,
    pub left_out: Vec<String>,
}

impl Suggestions {
    /// The notes alone, as a direction's list.
    pub fn notes(&self) -> Vec<Note> {
        self.notes.iter().map(|s| s.note.clone()).collect()
    }
}

/// The checkpoints of a direction's route as the finder reads them: each one's ground point (its
/// marker's first point), the start line (the first timed checkpoint) and the finish (the last
/// timed one, when it is after the start).
pub fn route_points(
    image: &CourseImage,
    direction: Direction,
) -> (Vec<[i32; 3]>, Option<usize>, Option<usize>) {
    let chain = route(image, direction.marker_kind());
    let points = chain
        .iter()
        .map(|&face| {
            image
                .points
                .get(dword(&image.faces[face as usize], 4) as usize)
                .copied()
                .unwrap_or_default()
        })
        .collect();
    let timed = |face: &u32| image.faces[*face as usize][CHECK] == TIMED;
    let start = chain.iter().position(timed);
    let finish = chain
        .iter()
        .rposition(timed)
        .filter(|&f| start.is_some_and(|s| f > s));
    (points, start, finish)
}

/// The calls suggested for the route `direction` of `image`, `features` being what the stage's
/// builder knows is on the road (metres from the start line along this route). None on a route
/// with no start line (the game calls nothing there).
pub fn suggest(image: &CourseImage, direction: Direction, features: &[Feature]) -> Suggestions {
    let (points, start, finish) = route_points(image, direction);
    let Some(start) = start else {
        return Suggestions::default();
    };
    let found = finder::suggest(
        &finder::Route {
            points: &points,
            start,
            finish,
        },
        features,
    );
    fitted(found, &Route::of_course(image, direction), direction)
}

/// The finder's suggestions as notes of the file, those the route cannot take left out.
fn fitted(found: Vec<finder::Suggestion>, route: &Route, direction: Direction) -> Suggestions {
    let mut out = Suggestions::default();
    for s in found {
        let codes = s.codes();
        let (call, then) = match super::pace_file::phrases_of(&codes) {
            Ok(phrases) => phrases,
            Err(why) => {
                out.left_out.push(format!(
                    "{} {} at {:.1} m: {why}",
                    direction.key(),
                    s.kind.name(),
                    s.at
                ));
                continue;
            }
        };
        let head = match s.phrases.first() {
            Some(finder::Phrase::Bend { side, grade, long }) => {
                format!(
                    "{}{} {grade}",
                    if *long { "long " } else { "" },
                    side.name()
                )
            }
            _ => call.name(),
        };
        let says = std::iter::once(head)
            .chain(then.iter().map(|p| p.name()))
            .collect::<Vec<_>>()
            .join(" ");
        out.notes.push(Suggested {
            note: Note {
                at: s.at,
                to: s.to,
                call,
                then,
                apart: false,
                anchor: None,
            },
            kind: s.kind,
            reason: s.reason,
            says,
        });
    }
    // Each note the file cannot hold or the route cannot take (the slots of a crowded checkpoint)
    // is left out, until the rest fit.
    while let Some(e) = {
        let notes = out.notes();
        notes_problem(&notes).or_else(|| place(&notes, route).err())
    } {
        let Some(n) = e.note.filter(|&n| n < out.notes.len()) else {
            out.left_out.push(format!("{}: {}", direction.key(), e.why));
            out.notes.clear();
            break;
        };
        let gone = out.notes.remove(n);
        out.left_out.push(format!(
            "{} {} at {:.1} m: {}",
            direction.key(),
            gone.kind.name(),
            gone.note.at,
            e.why
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The finder's grade is the game's (`race::pace::corner`), over lengths and turns of every
    /// size and sign.
    #[test]
    fn the_finders_grade_is_the_games() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        for round in 0..200_000u32 {
            let length = if round % 2 == 0 {
                next() % 0x0400_0000
            } else {
                next()
            };
            let turn = next();
            let game = crate::race::pace::corner(length, turn);
            let (side, grade, long) = finder::grade(length, turn);
            let code = u32::from(grade)
                + if long { 8 } else { 0 }
                + if side == finder::Side::Right { 0x10 } else { 0 };
            assert_eq!(code, game.code, "{length:#x} {turn:#x}");
        }
    }
}
