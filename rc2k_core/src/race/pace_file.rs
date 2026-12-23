//! A mod stage's pace notes file (`stages/<id>/pacenotes.toml`): the format, its checks and the
//! placing onto a route's slots are the road kit's (`rc2k_roadkit::pace_file`), shared with the
//! course builders; here a route is read from a course as the game's load reads it.

pub use rc2k_roadkit::pace_file::*;

use crate::race::pace::{B as GAME_B, C as GAME_C, D as GAME_D, SLOT_PLACES, SLOTS as GAME_SLOTS};
use crate::race::pace_notes::{NOTE_ROOM as GAME_NOTE_ROOM, TEXT_ROOM as GAME_TEXT_ROOM};
use crate::stage_edit::check::{CHECK, TIMED, route};
use crate::stage_edit::image::{
    CHAIN as GAME_CHAIN, CHAIN_BACK as GAME_CHAIN_BACK, CourseImage, dword,
};

// The file's codes and room are the game's walk's and tables'.
const _: () = assert!(
    B as u32 == GAME_B
        && C as u32 == GAME_C
        && D as u32 == GAME_D
        && SLOTS == GAME_SLOTS as usize
        && SLOTS == SLOT_PLACES.len()
        && slot_bytes_are_the_games()
        && NOTE_ROOM == GAME_NOTE_ROOM
        && TEXT_ROOM == GAME_TEXT_ROOM,
    "the pace file's codes and room are the game's"
);
const _: () = assert!(
    rc2k_roadkit::course::CHAIN == GAME_CHAIN
        && rc2k_roadkit::course::CHAIN_BACK == GAME_CHAIN_BACK,
    "the route markers' kinds are the game's"
);

/// Whether the file's slot bytes are the game's (`race::pace::SLOT_PLACES`).
const fn slot_bytes_are_the_games() -> bool {
    let mut k = 0;
    while k < SLOTS {
        if SLOT_BYTES[k] != SLOT_PLACES[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// A route read from a course.
pub trait CourseRoute {
    /// The route of the direction `direction` of a course: its markers chained as the game chains
    /// them, the distances along them and the first timed one.
    fn of_course(image: &CourseImage, direction: Direction) -> Route;
}

impl CourseRoute for Route {
    fn of_course(image: &CourseImage, direction: Direction) -> Route {
        let chain = route(image, direction.marker_kind());
        let ground: Vec<[i32; 2]> = chain
            .iter()
            .map(|&face| {
                let face = &image.faces[face as usize];
                let point = image
                    .points
                    .get(dword(face, 4) as usize)
                    .copied()
                    .unwrap_or_default();
                [point[0], point[2]]
            })
            .collect();
        let start = chain
            .iter()
            .position(|&face| image.faces[face as usize][CHECK] == TIMED);
        Route::of_ground(&ground, start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::pace_notes::{Course, IMAGE_LEN, Notes, Stage, Table};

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

    /// A straight route of `n` checkpoints `metres` apart, its start line at `start`.
    fn straight(n: usize, metres: u32, start: Option<usize>) -> Route {
        Route {
            distances: (0..n as u32).map(|k| k * metres * 65536).collect(),
            start,
        }
    }

    /// A route as the game's walk asks it: checkpoint k's face is k, its slots the placed codes.
    struct Placed {
        codes: Vec<[u8; 8]>,
        route: Route,
        turns: Vec<u32>,
    }

    const OFFSETS: [u32; 8] = [40, 41, 42, 43, 25, 26, 27, 32];

    impl Stage for Placed {
        fn checkpoint_face(&self, k: u32) -> u32 {
            k
        }
        fn distance(&self, k: u32) -> u32 {
            self.route.distances[k as usize]
        }
        fn angle(&self, k: u32) -> u32 {
            self.turns[k as usize]
        }
        fn slot_offset(&self, slot: u32) -> u32 {
            OFFSETS[slot as usize]
        }
        fn word(&self, tens: u32) -> u8 {
            // The game's distance words by tens (`physics::pace_store`), as the survey gives them.
            match tens {
                0 => 0,
                1..=4 => 0x20,
                5 | 6 => 0x21,
                7..=9 => 0x22,
                10..=14 => 0x23,
                15..=19 => 0x24,
                20..=24 => 0x25,
                25..=29 => 0x26,
                30..=39 => 0x27,
                _ => 0x28,
            }
        }
        fn face_byte(&self, at: u32) -> u8 {
            let (k, offset) = ((at / 0x40) as usize, at % 0x40);
            if offset == 0x26 {
                return if Some(k) == self.route.start { 2 } else { 0 };
            }
            let slot = OFFSETS.iter().position(|&o| o == offset).unwrap();
            self.codes[k][slot]
        }
    }

    /// The groups' texts the game's walk makes of the placed notes.
    fn walked(placed: &Placed) -> Vec<Vec<u8>> {
        let count = placed.route.distances.len() as u32;
        let course = Course {
            faces: 0,
            window: (0, count * 0x40),
            count,
        };
        let mut notes = Notes::new(0, vec![0; IMAGE_LEN], course, placed);
        notes.init().unwrap();
        let groups = notes.groups().unwrap();
        let text = notes.text().to_vec();
        (0..groups)
            .map(|g| {
                let from = notes.entry(Table::GroupTexts, g).unwrap() as usize;
                text[from..]
                    .iter()
                    .copied()
                    .take_while(|&b| b != 0)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_games_walk_reads_the_placed_notes_as_written() {
        // 8 m checkpoints, start line at 0; a left turn of a quarter (a whole turn is 2^32) spread
        // over checkpoints 10 .. 16, straight elsewhere.
        const QUARTER: u32 = 0x4000_0000;
        let route = straight(80, 8, Some(0));
        let turns: Vec<u32> = (0..80u32)
            .map(|k| ((k.clamp(10, 16) - 10) * (QUARTER / 6)).wrapping_neg())
            .collect();
        let mut bend = note(80.0, "auto");
        bend.to = Some(128.0);
        let mut crest = note(136.0, "caution");
        crest.then = vec![Phrase::parse("over crest").unwrap()];
        let far = note(400.0, "square right");
        let mut apart = note(410.0, "right 2");
        apart.apart = true;
        let finish = note(420.0, "finish");
        let notes = [bend, crest, far, apart, finish];
        let placed = Placed {
            codes: place(&notes, &route).unwrap(),
            route,
            turns,
        };
        let groups = walked(&placed);
        // The bend: 64 m from the walk's start (checkpoint 2), so "50"; graded by the game from
        // its turn, 90 degrees over 48 m (counted as 60): left 5.
        assert_eq!(&groups[0][..2], [0x21, 0x05]);
        // The crest note is 8 m after the bend's end: joined, "into" dropped before "caution".
        assert_eq!(&groups[0][2..], [0x38, 0x34, 0x41]);
        // Square right 400 m on: a group of its own with "250" (264 m from the crest's end).
        assert_eq!(groups[1], [0x26, 0x16, 0x29, 0x12]);
        // The note apart is not joined to the finish (8 m on: no distance word).
        assert_eq!(groups[2], [0x2F]);
        // The game's walk ends with a group read past the last note (a slip of its own).
        assert_eq!(groups.len(), 4);
    }
}

#[cfg(test)]
mod sample_tests {
    use super::*;

    /// The sample mod's stage's pace notes fit its course, and the reversed race is left to it.
    #[test]
    fn the_sample_stages_pace_notes_fit_its_course() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../mods/sample_track/stages/flat");
        let text = std::fs::read_to_string(folder.join(FILE)).unwrap();
        let file = PaceFile::parse("flat", &text).unwrap();
        assert_eq!(file.notes(Direction::Backward), None);
        let course = std::fs::read(folder.join("cdat00c")).unwrap();
        let (image, _) = CourseImage::parse_file(&course).unwrap();
        let route = Route::of_course(&image, Direction::Forward);
        let notes = file.notes(Direction::Forward).unwrap();
        let codes = place(notes, &route).unwrap();
        let called = codes.iter().flatten().filter(|&&c| c == D || c == B);
        assert_eq!(called.count(), notes.len());
    }
}
