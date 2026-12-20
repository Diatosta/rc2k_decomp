//! The co-driver's calls along a connected rally: each stage's own, the roads' between them, and
//! the room the game's tables have for them.
//!
//! A stage's calls are the codes in its route markers' slots, which the stage's faces carry into
//! the joined course (a stage driven backwards brings its backwards route's markers, and their
//! codes, as the joined route). A stage of a mod with a pace notes file (`stages/<id>/pacenotes.toml`)
//! has the file's notes placed on its routes first, as the game places them when the stage is
//! driven alone (`put_pace_file`, the road kit's `pace_file`).
//!
//! A stage's pace notes end with a call at its finish line (the code `FINISH_CALL`), which says
//! the stage is ending; in a connected rally only the last stage's finish is the drive's end, so
//! the other stages' finish calls are taken out, and a note whose end lay in the run-out after
//! the line is ended where the road begins (`end_open_note`). A stage's own walk of its notes
//! begins two checkpoints after its start line, so what the start line's checkpoint and the next
//! hold is never said in the stage: in the joined route (whose walk runs on through them) it is
//! cleared (`clear_before_walk`).
//!
//! The roads between the stages have the calls the road kit's finder suggests from their shape
//! (`road_calls`: the bends as `auto` corners the game grades itself, squares, hairpins, crests),
//! placed as a pace file's notes are, unless the joins file says `road_calls = "none"`.

use super::BuildError;
use super::course::{CourseImage, TIMED_LINE};
use rc2k_roadkit::pace_file::{
    self, B, D, MOST_NOTES, Note, PaceFile, PlaceError, Route, SLOT_BYTES, SLOTS, TEXT_ROOM,
    phrases_of,
};
use rc2k_roadkit::pace_finder;

/// The face byte that is a checkpoint's timed kind (2: a start line, a split or the finish).
const TIMED_KIND: usize = 0x26;
/// The pace-note code of the finish call: a compound note (the join word, then "finish") that
/// every stage of the game's rallies has in the slots of its finish checkpoint.
pub const FINISH_CALL: u8 = 0x2F;
/// The checkpoints after a start line the game's walk of the notes begins at.
const WALK_FROM_START: usize = 2;
/// The bytes of the game's text a note's words take beyond its codes: a distance word or "into"
/// before them, and the end of its group or a joint after them.
pub const TEXT_BEYOND_CODES: usize = 2;

/// Takes the finish calls out of a stage's route `chain`: every `FINISH_CALL` in its slots (most
/// stages say it alone at the finish line, some after a word of the note before it, "through
/// gate, finish", or in a note that begins a few checkpoints before the line). How many were
/// taken out.
pub fn drop_finish_call(image: &mut CourseImage, chain: &[usize]) -> usize {
    let mut dropped = 0;
    for &face in chain {
        for at in SLOT_BYTES {
            if image.faces[face][at] == FINISH_CALL {
                image.faces[face][at] = 0;
                dropped += 1;
            }
        }
    }
    dropped
}

/// Ends a note of a stage's route `chain` that is still open at its last checkpoint (its end
/// lay beyond the finish line, in the run-out the joined route leaves out) at the first slot of
/// `next`, the checkpoint after it (the road's first, whose slots are empty): else the note would
/// run on into the road's and the next stage's notes. Whether there was one.
pub fn end_open_note(image: &mut CourseImage, chain: &[usize], next: usize) -> bool {
    let Some(start) = chain
        .iter()
        .position(|&face| image.faces[face][TIMED_KIND] == TIMED_LINE)
    else {
        return false;
    };
    let mut open = false;
    for codes in slots_along(image, chain)
        .iter()
        .skip(start + WALK_FROM_START)
    {
        for &c in codes {
            if !open && c != 0 && c != B && c < D {
                open = true;
            } else if open && (c == B || c == D) {
                open = false;
            }
        }
    }
    if open {
        image.faces[next][SLOT_BYTES[0]] = D;
    }
    open
}

/// A mod stage's pace notes file: the stage's id (its folder, `stages/<id>/`) and the file's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaceText {
    pub stage: String,
    pub text: String,
}

/// The codes of each checkpoint's slots along `chain`.
fn slots_along(image: &CourseImage, chain: &[usize]) -> Vec<[u8; SLOTS]> {
    chain
        .iter()
        .map(|&face| SLOT_BYTES.map(|at| image.faces[face][at]))
        .collect()
}

/// Writes `codes` (a checkpoint's slots each) into the slots of the checkpoints of `chain`.
fn put_slots(image: &mut CourseImage, chain: &[usize], codes: &[[u8; SLOTS]]) {
    for (&face, codes) in chain.iter().zip(codes) {
        for (at, &code) in SLOT_BYTES.iter().zip(codes) {
            image.faces[face][*at] = code;
        }
    }
}

/// The route along `chain` as a pace file's notes are placed on it, its start line at `start`.
fn route_along(image: &CourseImage, chain: &[usize], start: Option<usize>) -> Route {
    let ground: Vec<[i32; 2]> = chain
        .iter()
        .map(|&face| {
            let p = image.marker_place(face);
            [p[0], p[2]]
        })
        .collect();
    Route::of_ground(&ground, start)
}

/// Places a mod stage's pace notes file on its course as the game does when the stage is driven
/// alone: every slot of each direction the file lists is replaced by its notes' codes; a direction
/// it does not list keeps the course's own. The notes placed in each listed direction. Refused,
/// with the file and the note: a file the game refuses, notes the route cannot take.
pub fn put_pace_file(
    image: &mut CourseImage,
    pace: &PaceText,
) -> Result<Vec<(pace_file::Direction, usize)>, BuildError> {
    let file = PaceFile::parse(&pace.stage, &pace.text).map_err(BuildError)?;
    let mut placed = Vec::new();
    for direction in pace_file::Direction::ALL {
        let Some(notes) = file.notes(direction) else {
            continue;
        };
        let chain = image.route_of(direction.marker_kind());
        let start = chain
            .iter()
            .position(|&face| image.faces[face][TIMED_KIND] == TIMED_LINE);
        let codes = pace_file::place(notes, &route_along(image, &chain, start)).map_err(
            |e: PlaceError| {
                BuildError::new(format!(
                    "stages/{}/{}: {} {e}",
                    pace.stage,
                    pace_file::FILE,
                    direction.key()
                ))
            },
        )?;
        put_slots(image, &chain, &codes);
        placed.push((direction, notes.len()));
    }
    Ok(placed)
}

/// Clears the slots of the start line's checkpoint of a stage's route `chain` (its first timed
/// one) and of the checkpoint after it, which the stage's own walk never reads. How many codes
/// were cleared.
pub fn clear_before_walk(image: &mut CourseImage, chain: &[usize]) -> usize {
    let Some(start) = chain
        .iter()
        .position(|&face| image.faces[face][TIMED_KIND] == TIMED_LINE)
    else {
        return 0;
    };
    let mut cleared = 0;
    for &face in chain.iter().skip(start).take(WALK_FROM_START) {
        for at in SLOT_BYTES {
            if image.faces[face][at] != 0 {
                image.faces[face][at] = 0;
                cleared += 1;
            }
        }
    }
    cleared
}

/// The notes on a route and the most bytes their words can take in the game's text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub notes: usize,
    pub text: usize,
}

impl Count {
    /// Whether the game's tables hold them.
    pub fn fits(self) -> bool {
        self.notes <= MOST_NOTES && self.text <= TEXT_ROOM as usize
    }
}

/// The notes along `chain` as the game's load finds them: from two checkpoints after the first
/// timed one, a code that starts a note (below 'd', not 'b') to the next 'b' or 'd'.
pub fn notes_along(image: &CourseImage, chain: &[usize]) -> Count {
    let Some(start) = chain
        .iter()
        .position(|&face| image.faces[face][TIMED_KIND] == TIMED_LINE)
    else {
        return Count::default();
    };
    let mut count = Count::default();
    let mut words: Option<usize> = None;
    for codes in slots_along(image, chain)
        .iter()
        .skip(start + WALK_FROM_START)
    {
        for &c in codes {
            match words {
                None if c != 0 && c != B && c < D => words = Some(1),
                Some(n) if c == B || c == D => {
                    count.notes += 1;
                    count.text += n + TEXT_BEYOND_CODES;
                    words = None;
                }
                Some(n) if c != 0 => words = Some(n + 1),
                _ => {}
            }
        }
    }
    // A last note with no end (the game's stages leave their finish call so) is a note too.
    if let Some(n) = words {
        count.notes += 1;
        count.text += n + TEXT_BEYOND_CODES;
    }
    count
}

/// The calls laid on a road.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoadCalls {
    /// What each note laid says, by the finder's reason, in the order driven.
    pub laid: Vec<String>,
    /// The calls the finder suggested that were not laid, each with why.
    pub left_out: Vec<String>,
    /// The bytes the notes' words can take in the game's text.
    pub text: usize,
}

/// Lays the calls the road kit's finder suggests from the shape of a road (`chain`: its
/// checkpoints from the earlier stage's finish line to the later stage's start line) on its
/// checkpoints, placed as a pace file's notes are, at most `room` of them. The slots of the
/// road's checkpoints are replaced; the two lines' are left as they are.
pub fn road_calls(image: &mut CourseImage, chain: &[usize], room: usize) -> RoadCalls {
    let mut out = RoadCalls::default();
    if chain.len() < 2 {
        return out;
    }
    let points: Vec<[i32; 3]> = chain.iter().map(|&face| image.marker_place(face)).collect();
    let found = pace_finder::suggest(
        &pace_finder::Route {
            points: &points,
            start: 0,
            finish: None,
        },
        &[],
    );
    let mut notes: Vec<(Note, String)> = Vec::new();
    for s in found {
        let what = format!("{} at {:.0} m", s.kind.name(), s.at);
        if notes.len() == room {
            out.left_out
                .push(format!("{what}: past the notes the game's tables hold"));
            continue;
        }
        match phrases_of(&s.codes()) {
            Ok((call, then)) => notes.push((
                Note {
                    at: s.at,
                    to: s.to,
                    call,
                    then,
                    apart: false,
                    anchor: None,
                },
                format!("{what} ({})", s.reason),
            )),
            Err(why) => out.left_out.push(format!("{what}: {why}")),
        }
    }
    let route = route_along(image, chain, Some(0));
    // A note the route cannot take is left out, and the rest placed again.
    let codes = loop {
        let list: Vec<Note> = notes.iter().map(|(n, _)| n.clone()).collect();
        match pace_file::place(&list, &route) {
            Ok(codes) => break codes,
            Err(PlaceError { note: Some(n), why }) if n < notes.len() => {
                let (_, what) = notes.remove(n);
                out.left_out.push(format!("{what}: {why}"));
            }
            Err(e) => {
                out.left_out
                    .extend(notes.drain(..).map(|(_, what)| format!("{what}: {e}")));
                return out;
            }
        }
    };
    // The codes go on the road's checkpoints, whose slots are empty but for the end of a note of
    // the earlier stage cut at its finish line (`end_open_note`), which the notes laid here
    // (from the third checkpoint on) never reach; a last note may end at the later stage's
    // start line, whose slots that stage's walk never reads.
    for (&face, codes) in chain.iter().zip(&codes).skip(1) {
        for (at, &code) in SLOT_BYTES.iter().zip(codes) {
            if code != 0 {
                image.faces[face][*at] = code;
            }
        }
    }
    for (note, what) in notes {
        out.text += note.codes().len() + TEXT_BEYOND_CODES;
        out.laid.push(what);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, FaceBytes};
    use rc2k_roadkit::pace_file::C;

    fn image(faces: Vec<FaceBytes>) -> CourseImage {
        CourseImage {
            header: [0; crate::course::HEADER],
            points: Vec::new(),
            faces,
            origin: Vec::new(),
            pictures: Default::default(),
        }
    }

    fn checkpoint(kind: u8, slots: &[(usize, u8)]) -> FaceBytes {
        let mut face = [0u8; FACE];
        face[TIMED_KIND] = kind;
        for &(at, code) in slots {
            face[at] = code;
        }
        face
    }

    #[test]
    fn every_finish_call_of_the_route_goes() {
        let mut stage = image(vec![
            checkpoint(2, &[(0x28, 0x36), (0x29, 0x43), (0x2A, FINISH_CALL)]), // after words
            checkpoint(0, &[(0x28, 0x64)]),
            checkpoint(2, &[(0x28, FINISH_CALL), (0x29, 0x64)]),
            checkpoint(0, &[]),
        ]);
        let chain = [0, 1, 2, 3];
        assert_eq!(drop_finish_call(&mut stage, &chain), 2);
        assert_eq!(stage.faces[0][0x28..0x2B], [0x36, 0x43, 0]);
        assert_eq!(stage.faces[1][0x28], 0x64);
        // The note's end stays, a lone end being skipped by the walk.
        assert_eq!((stage.faces[2][0x28], stage.faces[2][0x29]), (0, 0x64));
    }

    #[test]
    fn a_note_open_at_the_stages_end_is_ended_where_the_road_begins() {
        let mut stage = image(vec![
            checkpoint(2, &[]),
            checkpoint(0, &[]),
            checkpoint(0, &[(0x28, 0x01), (0x29, 0x64)]),
            checkpoint(0, &[(0x28, 0x63)]), // its end was in the run-out
            checkpoint(0, &[]),             // the road's first checkpoint
        ]);
        assert!(end_open_note(&mut stage, &[0, 1, 2, 3], 4));
        assert_eq!(stage.faces[4][0x28], D);
        assert_eq!(notes_along(&stage, &[0, 1, 2, 3, 4]).notes, 2);
        // A stage whose notes all end has nothing to end.
        let mut ended = image(vec![
            checkpoint(2, &[]),
            checkpoint(0, &[]),
            checkpoint(0, &[(0x28, 0x01), (0x29, 0x64)]),
            checkpoint(0, &[]),
        ]);
        assert!(!end_open_note(&mut ended, &[0, 1, 2], 3));
        assert_eq!(ended.faces[3][0x28], 0);
    }

    #[test]
    fn a_stage_without_the_call_is_left_alone() {
        let mut stage = image(vec![checkpoint(2, &[(0x28, 0x64)])]);
        assert_eq!(drop_finish_call(&mut stage, &[0]), 0);
        assert_eq!(stage.faces[0][0x28], 0x64);
    }

    #[test]
    fn the_notes_are_counted_from_two_checkpoints_after_the_start_line() {
        let mut stage = image(vec![
            checkpoint(1, &[(0x28, 0x38), (0x29, 0x64)]), // before the start line: not read
            checkpoint(2, &[(0x28, 0x01), (0x29, 0x64)]), // the start line
            checkpoint(0, &[(0x28, 0x02), (0x29, 0x64)]), // the next
            checkpoint(0, &[(0x28, 0x63), (0x29, 0x32), (0x2A, 0x62)]),
            checkpoint(0, &[(0x28, 0x2F)]), // a last note with no end
        ]);
        let chain = [0, 1, 2, 3, 4];
        assert_eq!(
            notes_along(&stage, &chain),
            Count {
                notes: 2,
                text: 2 + 2 + 1 + 2
            }
        );
        // What the stage's own walk never reads is cleared where a road leads into it.
        assert_eq!(clear_before_walk(&mut stage, &chain), 4);
        assert_eq!(stage.faces[0][0x28], 0x38);
        assert_eq!((stage.faces[1][0x28], stage.faces[2][0x28]), (0, 0));
        assert_eq!(stage.faces[3][0x28], 0x63);
        assert_eq!(notes_along(&stage, &chain).notes, 2);
        assert!(
            Count {
                notes: MOST_NOTES,
                text: 0
            }
            .fits()
        );
        assert!(
            !Count {
                notes: MOST_NOTES + 1,
                text: 0
            }
            .fits()
        );
        assert!(
            !Count {
                notes: 0,
                text: TEXT_ROOM as usize + 1
            }
            .fits()
        );
    }

    /// A route of `n` markers 8 m apart, straight along x, then turning left a quarter over the
    /// 10 checkpoints from `bend`, then straight on; its start line at the first.
    fn bending(n: usize, bend: usize) -> (CourseImage, Vec<usize>) {
        let mut stage = image(Vec::new());
        let (mut x, mut z, mut heading) = (0.0f64, 0.0f64, 0.0f64);
        for k in 0..n {
            stage
                .points
                .push([(x * 65536.0) as i32, 0, (z * 65536.0) as i32]);
            let mut face = checkpoint(if k == 0 { 2 } else { 0 }, &[]);
            face[0] = crate::course::MARKER;
            face[1] = crate::course::CHAIN;
            face[4..8].copy_from_slice(&(k as u32).to_le_bytes());
            face[0x0C..0x10].copy_from_slice(&(k as u32 + 1).to_le_bytes());
            stage.faces.push(face);
            if (bend..bend + 10).contains(&k) {
                heading += std::f64::consts::FRAC_PI_2 / 10.0;
            }
            x += 8.0 * crate::portable::cos(heading);
            z += 8.0 * crate::portable::sin(heading);
        }
        (stage, (0..n).collect())
    }

    #[test]
    fn a_roads_bend_is_called_as_an_auto_corner_and_the_room_is_kept() {
        let (mut road, chain) = bending(60, 20);
        let calls = road_calls(&mut road, &chain, 10);
        assert_eq!(calls.laid.len(), 1, "{calls:?}");
        assert!(calls.laid[0].starts_with("bend at "), "{calls:?}");
        assert!(calls.left_out.is_empty());
        let codes = slots_along(&road, &chain);
        let corner = codes
            .iter()
            .position(|c| c[0] == C)
            .expect("an auto corner");
        assert!((18..=22).contains(&corner), "{corner}");
        assert_eq!(codes.iter().flatten().filter(|&&c| c == D).count(), 1);
        assert_eq!(calls.text, 1 + TEXT_BEYOND_CODES);
        // No room: the bend is left out, and told.
        let (mut road, chain) = bending(60, 20);
        let calls = road_calls(&mut road, &chain, 0);
        assert!(calls.laid.is_empty());
        assert_eq!(calls.left_out.len(), 1);
        assert!(slots_along(&road, &chain).iter().flatten().all(|&c| c == 0));
    }
}
