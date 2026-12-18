//! A course's own calls read back as notes of a pace file: the codes in its route markers' slots
//! (`race::pace`) turned into the phrases `race::pace_file` writes by name, so that a stage copied
//! from one of the game's starts with the calls the game's stage has.
//!
//! The notes are found as the game's load finds them (from two checkpoints after the start line,
//! a code that starts a note to the next 'b' or 'd'; the game's stages leave the last note, the
//! finish, with no end, which their walk calls all the same, so it is read too). Each becomes a note at its first checkpoint,
//! ended where it ended (`to`, when that is further on than its words). A note the file cannot
//! say (a code with no name in it, such as a distance word or one of the game's own comments, a
//! corner after the first phrase, a preposition with no thing after it) is left out and told.

use super::pace::{B, C, SLOT_PLACES, SLOTS};
use super::pace_file::{
    Corner, Direction, MOST_CODES, MOST_NOTES, NOUNS, Note, PREPOSITIONS, PaceFile, Phrase, Route,
    Side, WORDS,
};
use crate::stage_edit::check::route;
use crate::stage_edit::image::CourseImage;

/// The notes of a course's routes, and a line for each one left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    pub file: PaceFile,
    pub left_out: Vec<String>,
}

/// The calls of both routes of `image` as a pace file: each direction whose route has notes is
/// listed with them; one with none is not listed (its course is silent either way).
pub fn import(image: &CourseImage) -> Imported {
    let mut imported = Imported::default();
    for direction in Direction::ALL {
        let (notes, mut left_out) = notes_of(image, direction);
        imported.left_out.append(&mut left_out);
        if !notes.is_empty() {
            *imported.file.notes_mut(direction) = Some(notes);
        }
    }
    imported
}

/// The codes of each checkpoint's slots of a route, in the route's order.
pub fn codes_of(image: &CourseImage, direction: Direction) -> Vec<[u8; SLOTS as usize]> {
    route(image, direction.marker_kind())
        .into_iter()
        .map(|face| SLOT_PLACES.map(|at| image.faces[face as usize][at]))
        .collect()
}

/// `codes` (as `pace_file::place` gives them) written into the slots of a route's checkpoints.
pub fn put_codes(image: &mut CourseImage, direction: Direction, codes: &[[u8; SLOTS as usize]]) {
    for (face, slots) in route(image, direction.marker_kind()).into_iter().zip(codes) {
        for (&at, &code) in SLOT_PLACES.iter().zip(slots) {
            image.faces[face as usize][at] = code;
        }
    }
}

/// The notes of a direction's route and the lines telling of those left out.
pub fn notes_of(image: &CourseImage, direction: Direction) -> (Vec<Note>, Vec<String>) {
    let route_of = Route::of_course(image, direction);
    read_notes(&codes_of(image, direction), &route_of, direction)
}

/// The metres from the start line of checkpoint `k`, down to a whole millimetre (never past the
/// checkpoint, so that the note is placed on it again).
fn metres(route: &Route, k: usize) -> f64 {
    let m = route.metres_at(k).unwrap_or(0.0);
    (m * 1000.0).floor() / 1000.0
}

/// The notes the codes of a route hold (see the module's words).
fn read_notes(
    codes: &[[u8; SLOTS as usize]],
    route: &Route,
    direction: Direction,
) -> (Vec<Note>, Vec<String>) {
    let (mut notes, mut left_out) = (Vec::new(), Vec::new());
    let Some(start) = route.start else {
        return (notes, left_out);
    };
    let slots = SLOTS as usize;
    let code = |place: usize| u32::from(codes[place / slots][place % slots]);
    let count = codes.len() * slots;
    let mut place = (start + 2) * slots;
    // The place after the last note read, as `place` puts it again: a note starts at its
    // checkpoint's first slot, or after the note before when that ends in the same checkpoint.
    let mut free = 0usize;
    while place < count {
        if !crate::race::pace::starts_note(code(place)) {
            place += 1;
            continue;
        }
        let begin = place;
        // The game's stages leave their last note (the finish) with no end: their walk calls its
        // words all the same (its last group reads on past the last note), so it is a note here.
        let found = (begin + 1..count).find(|&p| crate::race::pace::ends_note(code(p)));
        let end = found.unwrap_or(count);
        place = end + 1;
        let at = metres(route, begin / slots);
        let words: Vec<u8> = (begin..end)
            .map(|p| code(p) as u8)
            .take_while(|&c| c != 0)
            .collect();
        let apart = found.is_some_and(|e| code(e) == B);
        let left = |why: String| {
            format!(
                "{} note at {at:.1} m ({}): {why}: left out",
                direction.key(),
                words
                    .iter()
                    .map(|c| format!("{c:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        let (call, then) = match phrases_of(&words) {
            Ok(found) => found,
            Err(why) => {
                left_out.push(left(why));
                continue;
            }
        };
        // Where `place` would end it with no `to`: after the words (and the empty slot of a note
        // apart), from where it puts the note. A later checkpoint is the note's `to`.
        let placed = (begin / slots * slots).max(free);
        let natural = placed + words.len() + usize::from(apart);
        let to = found
            .filter(|e| e / slots > natural / slots)
            .map(|e| metres(route, e / slots));
        let note = Note {
            at,
            to,
            call,
            then,
            apart,
            anchor: None,
        };
        if let Some(why) = super::pace_file::note_problem(&note) {
            left_out.push(left(why));
            continue;
        }
        if notes.len() == MOST_NOTES {
            left_out.push(left(format!(
                "past the {MOST_NOTES} notes a direction holds"
            )));
            continue;
        }
        free = natural.max(found.map_or(0, |e| e / slots * slots)) + 1;
        notes.push(note);
    }
    (notes, left_out)
}

/// The corner a code is, if it is one.
pub(crate) fn corner_of(code: u8) -> Option<Corner> {
    if u32::from(code) == C {
        return Some(Corner::Auto);
    }
    let (side, low) = match code {
        0x01..=0x0D => (Side::Left, code),
        0x11..=0x1D => (Side::Right, code - 0x10),
        _ => return None,
    };
    Some(match low {
        1..=5 => Corner::Graded {
            side,
            grade: low,
            long: false,
        },
        9..=0x0D => Corner::Graded {
            side,
            grade: low - 8,
            long: true,
        },
        6 => Corner::Square(side),
        7 => Corner::Hairpin(side),
        _ => Corner::TightHairpin(side),
    })
}

/// What a code is when the file has no name for it.
fn unnamed(code: u8) -> String {
    let what = match code {
        0x20..=0x28 => "a distance word, which the game makes itself",
        0x29 => "\"into\", which the game makes itself",
        0x50..=0x53 => "one of the co-driver's comments, not a call",
        _ => "a code the file has no word for",
    };
    format!("code {code:02x} is {what}")
}

/// The phrases of a note's codes: the first, and those after it.
pub(crate) fn phrases_of(codes: &[u8]) -> Result<(Phrase, Vec<Phrase>), String> {
    let mut phrases = Vec::new();
    let mut k = 0;
    while k < codes.len() {
        let c = codes[k];
        k += 1;
        if let Some(corner) = corner_of(c) {
            phrases.push(Phrase::Corner(corner));
        } else if PREPOSITIONS.iter().any(|(_, p)| *p == c) {
            match codes.get(k) {
                Some(&noun) if NOUNS.contains(&noun) => {
                    phrases.push(Phrase::Before(c, noun));
                    k += 1;
                }
                _ => {
                    return Err(format!(
                        "code {c:02x} is a preposition with no thing after it"
                    ));
                }
            }
        } else if WORDS.iter().any(|(_, w)| *w == c) {
            phrases.push(Phrase::Word(c));
        } else {
            return Err(unnamed(c));
        }
    }
    if codes.len() > MOST_CODES {
        return Err(format!(
            "it says {} words: a note of the file says at most {MOST_CODES}",
            codes.len()
        ));
    }
    let mut phrases = phrases.into_iter();
    let call = phrases.next().ok_or_else(|| "it has no words".to_owned())?;
    let then: Vec<Phrase> = phrases.collect();
    if let Some(Phrase::Corner(corner)) = then.iter().find(|p| matches!(p, Phrase::Corner(_))) {
        return Err(format!(
            "\"{}\" is a corner after its first phrase: a note of the file has one corner, first",
            corner.name()
        ));
    }
    Ok((call, then))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::pace::D;
    use crate::race::pace_file::place;

    /// A straight route of `n` checkpoints 8 m apart, its start line at checkpoint 0.
    fn straight(n: usize) -> Route {
        Route {
            distances: (0..n as u32).map(|k| k * 8 * 65536).collect(),
            start: Some(0),
        }
    }

    fn note(at: f64, call: &str) -> Note {
        Note {
            at,
            to: None,
            call: Phrase::parse(call).unwrap(),
            then: Vec::new(),
            apart: false,
            anchor: None,
        }
    }

    #[test]
    fn placed_notes_read_back_as_they_were_written() {
        let route = straight(60);
        let mut bend = note(24.0, "auto");
        bend.to = Some(64.0);
        let mut long = note(72.0, "right 3");
        long.call = Phrase::Corner(Corner::Graded {
            side: Side::Right,
            grade: 3,
            long: true,
        });
        long.then = vec![
            Phrase::parse("tightens").unwrap(),
            Phrase::parse("over crest").unwrap(),
        ];
        let mut apart = note(80.0, "square left");
        apart.apart = true;
        apart.then = vec![Phrase::parse("past junction").unwrap()];
        let hairpin = note(120.0, "tight hairpin right");
        let finish = note(400.0, "finish");
        let notes = vec![bend, long, apart, hairpin, finish];
        let codes = place(&notes, &route).unwrap();
        let (read, left_out) = read_notes(&codes, &route, Direction::Forward);
        assert!(left_out.is_empty(), "{left_out:?}");
        assert_eq!(read, notes);
        assert_eq!(place(&read, &route).unwrap(), codes);
    }

    #[test]
    fn codes_the_file_cannot_say_leave_their_note_out() {
        let route = straight(30);
        let mut codes = vec![[0u8; 8]; 30];
        // A distance word, a corner after a word, a preposition before nothing: three notes left
        // out; the fourth is read.
        codes[3][..3].copy_from_slice(&[0x23, 0x01, D as u8]);
        codes[5][..3].copy_from_slice(&[0x38, 0x12, D as u8]);
        codes[7][..3].copy_from_slice(&[0x34, 0x30, D as u8]);
        codes[9][..2].copy_from_slice(&[0x63, B as u8]);
        // Before the walk's first place: not read.
        codes[1][..2].copy_from_slice(&[0x63, D as u8]);
        // The finish with no end, as the game's stages have it: read.
        codes[20][0] = 0x2F;
        let (read, left_out) = read_notes(&codes, &route, Direction::Backward);
        assert_eq!(left_out.len(), 3, "{left_out:?}");
        assert!(
            left_out[0].starts_with("backward note at 24.0 m (23 01): code 23 is a distance word")
        );
        assert!(left_out[1].contains("\"right 2\" is a corner after its first phrase"));
        assert!(left_out[2].contains("a preposition with no thing after it"));
        // The 'b' right after its code: apart, its end where the game had it.
        assert_eq!(read.len(), 2);
        assert_eq!(read[1].call, Phrase::Word(0x2F));
        assert_eq!(
            (read[1].at, read[1].to, read[1].apart),
            (160.0, None, false)
        );
        assert_eq!(read[0].call, Phrase::Corner(Corner::Auto));
        assert!(read[0].apart);
    }

    #[test]
    fn every_corner_code_is_the_corner_that_makes_it() {
        for code in (0x01..=0x0Du8).chain(0x11..=0x1D).chain([C as u8]) {
            let corner = corner_of(code).unwrap();
            assert_eq!(corner.code(), code, "{code:#x}");
        }
        for code in [0x0E, 0x0F, 0x10, 0x1E, 0x1F, 0x20, 0x2F] {
            assert_eq!(corner_of(code), None);
        }
    }

    #[test]
    fn a_course_written_with_a_pace_files_codes_imports_its_notes() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../mods/sample_track/stages/flat");
        let text = std::fs::read_to_string(folder.join(super::super::pace_file::FILE)).unwrap();
        let file = PaceFile::parse("flat", &text).unwrap();
        let (mut image, _) =
            CourseImage::parse_file(&std::fs::read(folder.join("cdat00c")).unwrap()).unwrap();
        // The course itself is silent.
        assert_eq!(import(&image), Imported::default());
        let notes = file.notes(Direction::Forward).unwrap();
        let route = Route::of_course(&image, Direction::Forward);
        let codes = place(notes, &route).unwrap();
        put_codes(&mut image, Direction::Forward, &codes);
        assert_eq!(codes_of(&image, Direction::Forward), codes);
        let imported = import(&image);
        assert!(imported.left_out.is_empty(), "{:?}", imported.left_out);
        assert_eq!(imported.file.notes(Direction::Backward), None);
        let read = imported.file.notes(Direction::Forward).unwrap();
        assert_eq!(read.len(), notes.len());
        // Placed again, the same codes.
        assert_eq!(place(read, &route).unwrap(), codes);
        for (r, n) in read.iter().zip(notes) {
            assert_eq!((r.call, &r.then, r.apart), (n.call, &n.then, n.apart));
        }
    }
}
