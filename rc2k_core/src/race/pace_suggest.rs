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

/// Of `taken` (suggested notes a modder took), those that can join a direction's notes
/// `existing` on `route`: each one that overlaps a note already there (from its `at` to its `to`,
/// or its `at` alone; touching at an end is no overlap) is left out, then each the route cannot take among the others (the slots of
/// a crowded checkpoint). The notes to add, and a line for each left out (by its number in `taken`,
/// from 1).
pub fn joinable(existing: &[Note], taken: &[Note], route: &Route) -> (Vec<Note>, Vec<String>) {
    let span = |n: &Note| (n.at, n.to.unwrap_or(n.at));
    let mut left_out = Vec::new();
    let mut new: Vec<(usize, Note)> = Vec::new();
    for (k, note) in taken.iter().enumerate() {
        let (a, b) = span(note);
        let clash = existing.iter().chain(new.iter().map(|(_, n)| n)).find(|e| {
            // Notes that only touch (one ends where the other starts) are not in each other's way.
            let (c, d) = span(e);
            a == c || (a < d && c < b)
        });
        match clash {
            Some(e) => left_out.push(format!(
                "suggestion {} at {:.1} m: overlaps the note at {:.1} m",
                k + 1,
                note.at,
                e.at
            )),
            None => new.push((k, note.clone())),
        }
    }
    loop {
        let mut all: Vec<(Option<usize>, Note)> = existing
            .iter()
            .map(|n| (None, n.clone()))
            .chain(new.iter().map(|(k, n)| (Some(*k), n.clone())))
            .collect();
        all.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
        let notes: Vec<Note> = all.iter().map(|(_, n)| n.clone()).collect();
        let Err(e) = place(&notes, route) else {
            break;
        };
        // The new note at fault, or the first new one after the note at fault.
        let at_fault = e
            .note
            .and_then(|n| all[n..].iter().find_map(|(k, _)| *k))
            .or_else(|| new.last().map(|(k, _)| *k));
        let Some(k) = at_fault else {
            // The notes already there do not fit: nothing is added.
            left_out.push(format!("the notes there do not fit the route: {e}"));
            new.clear();
            break;
        };
        let gone = new.iter().position(|(j, _)| *j == k).map(|i| new.remove(i));
        if let Some((_, note)) = gone {
            left_out.push(format!(
                "suggestion {} at {:.1} m: {}",
                k + 1,
                note.at,
                e.why
            ));
        }
    }
    (new.into_iter().map(|(_, n)| n).collect(), left_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::pace_file::{Corner, Phrase, Side};
    use crate::stage_edit::road_sections::RoadSection;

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

    /// The course of a main road through `points` (metres), the middle ones rounded with a
    /// radius of `radius` m or (none) square junction corners.
    fn course(points: &[[i32; 2]], radius: Option<i32>) -> CourseImage {
        use crate::stage_edit::lines::{Line, LinePoint, Spec};
        use crate::stage_edit::look::Look;
        use crate::stage_edit::road_line::{Road, build};
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        let road = Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            ..Road::default()
        };
        let mut line = Line::new(1, Spec::Road(road));
        let last = points.len() - 1;
        line.points = points
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let mut point = LinePoint::new(p[0] * 1000, p[1] * 1000);
                if k > 0 && k < last {
                    match radius {
                        Some(r) => point.radius = Some(r * 1000),
                        None => point.corner = Some(0),
                    }
                }
                point
            })
            .collect();
        build(&line, &road).unwrap().image
    }

    #[test]
    fn a_rounded_bend_is_an_auto_corner_the_game_takes() {
        let image = course(&[[0, 0], [200, 0], [200, 200]], Some(40));
        let s = suggest(&image, Direction::Forward, &[]);
        assert!(s.left_out.is_empty(), "{:?}", s.left_out);
        let calls: Vec<Phrase> = s.notes.iter().map(|n| n.note.call).collect();
        assert_eq!(
            calls,
            [Phrase::Corner(Corner::Auto), Phrase::Word(0x2F)],
            "{s:?}"
        );
        assert_eq!(s.notes[0].kind, Kind::Bend);
        assert_eq!(s.notes[0].says, "left 4");
        // A quarter turn round 40 m: 63 m of arc and a checkpoint of road each side, about 80
        // m: 1.1 degrees a metre, the game's grade 4.
        assert!(
            s.notes[0].reason.ends_with("left 4"),
            "{}",
            s.notes[0].reason
        );
        let bend = &s.notes[0].note;
        assert!(bend.at > 140.0 && bend.at < 180.0, "{bend:?}");
        let route = Route::of_course(&image, Direction::Forward);
        assert!(place(&s.notes(), &route).is_ok());
    }

    #[test]
    fn a_square_junction_corner_is_a_square_corner() {
        let image = course(&[[0, 0], [200, 0], [200, 200]], None);
        let s = suggest(&image, Direction::Forward, &[]);
        let calls: Vec<Phrase> = s.notes.iter().map(|n| n.note.call).collect();
        let side = s.notes[0].reason.contains("left");
        let side = if side { Side::Left } else { Side::Right };
        assert_eq!(
            calls,
            [Phrase::Corner(Corner::Square(side)), Phrase::Word(0x2F)],
            "{s:?}"
        );
    }

    #[test]
    fn suggestions_that_touch_are_all_taken() {
        // Two bends the other way one after the other: the first note ends where the second
        // starts.
        let image = course(&[[0, 0], [100, 0], [100, 60], [200, 60]], Some(30));
        let route = Route::of_course(&image, Direction::Forward);
        let s = suggest(&image, Direction::Forward, &[]);
        let notes = s.notes();
        assert!(
            notes.windows(2).any(|w| w[0].to == Some(w[1].at)),
            "{notes:?}"
        );
        let (added, left_out) = joinable(&[], &s.notes(), &route);
        assert!(left_out.is_empty(), "{left_out:?}");
        assert_eq!(added, s.notes());
    }

    #[test]
    fn suggestions_overlapping_the_notes_there_are_left_out() {
        let image = course(&[[0, 0], [200, 0], [200, 200]], Some(40));
        let route = Route::of_course(&image, Direction::Forward);
        let s = suggest(&image, Direction::Forward, &[]);
        let bend = s.notes[0].note.clone();
        let mut mine = bend.clone();
        mine.call = Phrase::parse("left 2").unwrap();
        mine.to = None;
        mine.at = bend.at + 4.0;
        let (added, left_out) = joinable(&[mine], &s.notes(), &route);
        assert_eq!(added, vec![s.notes[1].note.clone()]);
        assert_eq!(left_out.len(), 1, "{left_out:?}");
        assert!(left_out[0].starts_with("suggestion 1 "), "{left_out:?}");
    }
}
