//! What the co-driver will say of a direction's notes on a course, note by note: the stage editor's
//! "Pace notes" window shows it beside each note. The notes are placed on the route's slots as the
//! game's load places a mod stage's file (`pace_file::place`), and the game's own walk
//! (`race::pace_notes`) is run over them on the route's distances and headings, so what it gives is
//! what the race makes: where each call is heard, the distance word it starts with or "into" joining
//! it to the note before, the grade an `auto` corner is given, and the HUD sign of its corner.

use crate::Invalid;
use crate::race::pace::{
    B, C, D, JOIN, SLOT_PLACES, corner, corner_start, distance_tens, replaces_join,
};
use crate::race::pace_file::CourseRoute;
use crate::race::pace_file::{Corner, Direction, Note, PlaceError, Route, place};
use crate::race::pace_notes::{Course, IMAGE_LEN, Notes, Stage, Table};
use crate::stage_edit::check::route;
use crate::stage_edit::image::{CourseImage, dword};

/// The game's distance words by tens of metres (0 ..= 40): none under 10 m, then "30" .. "400"
/// (`physics::pace_store`'s table).
pub const DISTANCE_WORDS: [u8; 41] = {
    let mut words = [0u8; 41];
    let mut tens = 1;
    while tens < words.len() {
        words[tens] = match tens {
            1..=4 => 0x20,
            5 | 6 => 0x21,
            7..=9 => 0x22,
            10..=14 => 0x23,
            15..=19 => 0x24,
            20..=24 => 0x25,
            25..=29 => 0x26,
            30..=39 => 0x27,
            _ => 0x28,
        };
        tens += 1;
    }
    words
};

/// The distance words' codes and what the co-driver says for each.
const DISTANCE_NAMES: [(u8, &str); 9] = [
    (0x20, "30"),
    (0x21, "50"),
    (0x22, "70"),
    (0x23, "100"),
    (0x24, "150"),
    (0x25, "200"),
    (0x26, "250"),
    (0x27, "300"),
    (0x28, "400"),
];

/// What a distance word's code says ("100").
pub fn distance_name(code: u8) -> Option<&'static str> {
    DISTANCE_NAMES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, name)| *name)
}

/// What a code of a call says: a corner ("long left 3"), a word, a preposition, a distance word or
/// "into".
pub fn code_words(code: u8) -> String {
    if let Some(corner) = crate::race::pace_file::corner_of(code) {
        return match corner {
            Corner::Graded { long: true, .. } => format!("long {}", corner.name()),
            _ => corner.name(),
        };
    }
    if code == JOIN {
        return "into".to_owned();
    }
    distance_name(code).map_or_else(
        || crate::race::pace_file::word_name(code).to_owned(),
        str::to_owned,
    )
}

/// The gap before a note (16.16 metres) past which it is called on its own, not joined with
/// "into" to the note before.
const JOINED_GAP: u32 = 0x1E_0000;

/// The HUD's signs: the right-hand corners' are 0 .. 7, the left-hand ones' 8 .. 15.
pub const SIGNS: u8 = 16;
/// What a left-hand corner's sign adds to the right-hand one's.
const LEFT_SIGNS: u8 = 8;
/// The sign of each kind of corner within a side: grades 1 .. 5, square, hairpin, tight hairpin.
const SIGN_NAMES: [&str; 8] = [
    "1",
    "2",
    "3",
    "4",
    "5",
    "square",
    "hairpin",
    "tight hairpin",
];

/// The HUD sign a code shows when it is called (the game's `LISTED_EVENTS`): a corner's, the long
/// forms the short forms' sign; none for any other code.
pub fn sign_of(code: u8) -> Option<u8> {
    let (side, kind) = match code {
        0x01..=0x08 => (LEFT_SIGNS, code - 1),
        0x09..=0x0D => (LEFT_SIGNS, code - 9),
        0x11..=0x18 => (0, code - 0x11),
        0x19..=0x1D => (0, code - 0x19),
        _ => return None,
    };
    Some(side + kind)
}

/// What sign `sign` (below `SIGNS`) shows: "left 3", "square right", "tight hairpin left".
pub fn sign_name(sign: u8) -> String {
    let side = if sign >= LEFT_SIGNS { "left" } else { "right" };
    match sign % LEFT_SIGNS {
        kind @ 0..=4 => format!("{side} {}", SIGN_NAMES[usize::from(kind)]),
        kind => format!("{} {side}", SIGN_NAMES[usize::from(kind)]),
    }
}

/// Whether sign `sign` is of a corner to the left.
pub fn sign_is_left(sign: u8) -> bool {
    sign >= LEFT_SIGNS
}

/// The kind of corner sign `sign` shows: 0 .. 4 grades 1 .. 5, 5 square, 6 hairpin, 7 tight
/// hairpin.
pub fn sign_kind(sign: u8) -> u8 {
    sign % LEFT_SIGNS
}

/// An `auto` corner as the game grades it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoCorner {
    /// The code it becomes (a graded corner, long or not).
    pub code: u8,
    /// The route's turn over it, in degrees (left less than 0).
    pub degrees: f64,
    /// The length it is graded over, in metres: the note's, at least 60 m.
    pub metres: f64,
}

/// What the co-driver says of one note.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    /// The checkpoints of the route it starts and ends at.
    pub start: usize,
    pub end: usize,
    /// The checkpoint whose passing calls it: the note before's end (its group's, when it is
    /// joined to the note before).
    pub heard_at: usize,
    /// It begins a call of its own (else it is said after the note before, in the same breath).
    pub opens_call: bool,
    /// The distance word its call starts with (a call of its own 10 m or more after the note
    /// before), by code.
    pub distance: Option<u8>,
    /// "into" is said before it (joined to the note before, and its first word does not take the
    /// place of "into").
    pub into: bool,
    /// Its codes as said: an `auto` corner as graded.
    pub codes: Vec<u8>,
    pub auto: Option<AutoCorner>,
    /// The HUD sign its corner shows (below `SIGNS`).
    pub sign: Option<u8>,
}

impl Said {
    /// What the co-driver says for it, in words: the distance word or "into" before its own words
    /// ("100 left 3 tightens", "into right 2").
    pub fn words(&self) -> String {
        self.distance
            .into_iter()
            .chain(self.into.then_some(JOIN))
            .chain(self.codes.iter().copied())
            .map(code_words)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// A whole turn in the headings' units.
const TURN: f64 = 4_294_967_296.0;
/// The least length the game grades a corner over, 16.16.
const LEAST_CORNER: u32 = 0x3C_0000;
/// 16.16 units in a metre.
const METRE: f64 = 65536.0;
/// A face's bytes in the walk's view of the course: one face a checkpoint.
const FACE: u32 = 0x40;
/// The byte of a checkpoint's face whose 2 marks the start line.
const CHECK_BYTE: u32 = 0x26;
const START_LINE: u8 = 2;

/// A direction's route as the game's walk reads it: checkpoint k is face k, its slots the placed
/// codes.
struct Walked<'a> {
    codes: &'a [[u8; 8]],
    route: &'a Route,
    /// As the game's angle table is read: entry k is link k + 1's heading, the last one repeated.
    angles: Vec<u32>,
}

impl Stage for Walked<'_> {
    fn checkpoint_face(&self, k: u32) -> u32 {
        k
    }
    fn distance(&self, k: u32) -> u32 {
        self.route.distances.get(k as usize).copied().unwrap_or(0)
    }
    fn angle(&self, k: u32) -> u32 {
        self.angles.get(k as usize).copied().unwrap_or(0)
    }
    fn slot_offset(&self, slot: u32) -> u32 {
        SLOT_PLACES[slot as usize] as u32
    }
    fn word(&self, tens: u32) -> u8 {
        DISTANCE_WORDS[tens as usize]
    }
    fn face_byte(&self, at: u32) -> u8 {
        let (k, offset) = ((at / FACE) as usize, (at % FACE) as usize);
        if offset == CHECK_BYTE as usize {
            return if Some(k) == self.route.start {
                START_LINE
            } else {
                0
            };
        }
        match SLOT_PLACES.iter().position(|&o| o == offset) {
            Some(slot) => self.codes.get(k).map_or(0, |c| c[slot]),
            None => 0,
        }
    }
}

/// The headings of a route's links as the game's load tables them (`best_line::link_angles`):
/// `heading(dx, dz)` is the game's measure of a link across the ground.
fn angles(ground: &[[i32; 2]], heading: impl Fn(i32, i32) -> u32) -> Vec<u32> {
    let count = ground.len() as u32;
    if count < 2 {
        return Vec::new();
    }
    let (writes, _) = crate::race::best_line::link_angles(
        count,
        |b| {
            let (p, q) = (ground[b as usize - 1], ground[b as usize]);
            heading(q[0].wrapping_sub(p[0]), q[1].wrapping_sub(p[1]))
        },
        || 0,
    );
    let mut table = vec![0u32; count as usize + 2];
    for (place, angle) in writes {
        table[place as usize] = angle;
    }
    table.split_off(2)
}

/// Each checkpoint of a direction's route on the ground (x and z of its marker's first point).
fn ground(image: &CourseImage, direction: Direction) -> Vec<[i32; 2]> {
    route(image, direction.marker_kind())
        .into_iter()
        .map(|face| {
            let p = image
                .points
                .get(dword(&image.faces[face as usize], 4) as usize)
                .copied()
                .unwrap_or_default();
            [p[0], p[2]]
        })
        .collect()
}

fn walk_error(why: Invalid) -> PlaceError {
    PlaceError {
        note: None,
        why: why.0.to_owned(),
    }
}

/// What the co-driver says of each of `notes` (a direction's, in order) on the course `image`;
/// `heading(dx, dz)` is the game's heading of a link across the ground (whole turn 2^32). The note
/// that cannot be placed and why, as the game's load would refuse it.
pub fn said(
    image: &CourseImage,
    direction: Direction,
    notes: &[Note],
    heading: impl Fn(i32, i32) -> u32,
) -> Result<Vec<Said>, PlaceError> {
    let route = Route::of_course(image, direction);
    let codes = place(notes, &route)?;
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    let said = said_on(&codes, &route, &ground(image, direction), heading)?;
    if said.len() != notes.len() {
        return Err(PlaceError {
            note: None,
            why: format!(
                "the game's walk finds {} notes where the file has {}",
                said.len(),
                notes.len()
            ),
        });
    }
    Ok(said)
}

/// What the co-driver says of the calls a course's route of `direction` holds in its own slots
/// (`said_on`); `heading` as for `said`.
pub fn said_of_course(
    image: &CourseImage,
    direction: Direction,
    heading: impl Fn(i32, i32) -> u32,
) -> Result<Vec<Said>, PlaceError> {
    said_on(
        &crate::race::pace_import::codes_of(image, direction),
        &Route::of_course(image, direction),
        &ground(image, direction),
        heading,
    )
}

/// What the co-driver says of the notes a direction's route holds in its slots, as a course holds
/// them: the slots of each checkpoint (`pace_import::codes_of`), the route's distances and start
/// line, and each checkpoint's place on the ground; `heading` as for `said`. Each note's words are
/// its slots' codes from its start up to an empty slot or its end. A last note with no end (the
/// game's stages leave their finish call so) is said all the same, as the game's walk says it.
pub fn said_on(
    codes: &[[u8; 8]],
    route: &Route,
    ground: &[[i32; 2]],
    heading: impl Fn(i32, i32) -> u32,
) -> Result<Vec<Said>, PlaceError> {
    let walked = Walked {
        codes,
        route,
        angles: angles(ground, heading),
    };
    let count = codes.len() as u32;
    let course = Course {
        faces: 0,
        window: (0, count * FACE),
        count,
    };
    let mut walk = Notes::new(0, vec![0; IMAGE_LEN], course, &walked);
    walk.init().map_err(walk_error)?;
    let entry = |table, i: usize| walk.entry(table, i as u32).map_err(walk_error);
    let found = walk.count().map_err(walk_error)? as usize;
    // The words from a place (a checkpoint's slot) to an empty slot, an end or `until`.
    let words = |from: usize, until: usize| -> Vec<u8> {
        (from..until.min(codes.len() * 8))
            .map(|p| codes[p / 8][p % 8])
            .take_while(|&c| c != 0 && c != B as u8 && c != D as u8)
            .collect()
    };
    // The walk's entry 0 is where it starts; its notes are 1 .. found, and a note begun after the
    // last one's end with no end of its own is at entry `found`.
    let trailing = if found == 0 {
        false
    } else {
        entry(Table::Starts, found)? > entry(Table::Ends, found - 1)?
    };
    let mut out = Vec::with_capacity(found);
    let mut heard_at = 0;
    for n in 0..found.saturating_sub(1) + usize::from(trailing) {
        // The game's note n + 1 (its entry 0 is where the walk starts).
        let (before, own) = (n, n + 1);
        let gap = entry(Table::Gaps, before)?;
        let opens_call = n == 0 || gap > JOINED_GAP || entry(Table::Kinds, before)? == B;
        if opens_call {
            heard_at = (entry(Table::Ends, before)? >> 3) as usize;
        }
        let distance =
            Some(DISTANCE_WORDS[distance_tens(gap) as usize]).filter(|&w| opens_call && w != 0);
        let start = entry(Table::Starts, own)?;
        let ended = own < found;
        let end = if ended {
            entry(Table::Ends, own)?
        } else {
            (codes.len() * 8) as u32
        };
        let mut codes = words(start as usize, end as usize);
        let auto = if ended && codes.first() == Some(&(C as u8)) {
            let length = walked
                .distance(end >> 3)
                .wrapping_sub(walked.distance(start >> 3));
            let turn = walked
                .angle(end >> 3)
                .wrapping_sub(walked.angle(corner_start(start)));
            let graded = corner(length, turn);
            let code = graded.code as u8;
            codes[0] = code;
            Some(AutoCorner {
                code,
                degrees: f64::from(turn as i32) / TURN * 360.0,
                metres: f64::from(length.max(LEAST_CORNER)) / METRE,
            })
        } else {
            None
        };
        let into = !opens_call && codes.first().is_some_and(|&c| !replaces_join(c));
        out.push(Said {
            start: (start >> 3) as usize,
            end: (end >> 3) as usize,
            heard_at,
            opens_call,
            distance,
            into,
            sign: codes.first().copied().and_then(sign_of),
            codes,
            auto,
        });
    }
    Ok(out)
}

/// The codes of each call the notes make, as the game's walk writes its groups' texts: the
/// distance word, then each note's codes, "into" between joined notes where it is said.
pub fn calls(said: &[Said]) -> Vec<Vec<u8>> {
    let mut calls: Vec<Vec<u8>> = Vec::new();
    for note in said {
        if note.opens_call {
            calls.push(note.distance.into_iter().collect());
        }
        let Some(call) = calls.last_mut() else {
            continue;
        };
        if note.into {
            call.push(JOIN);
        }
        call.extend(&note.codes);
    }
    calls
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::pace_file::Phrase;
    use crate::stage_edit::check::{CHECK, FIRST, TIMED};
    use crate::stage_edit::image::{CHAIN, MARKER, UNIT};

    /// The game's heading of a link (`x87::angle_scaled3_to_int(dx, dz, 0.5, 65536, 65536)`) in
    /// doubles: the same for the tests' links.
    fn heading(dx: i32, dz: i32) -> u32 {
        let turns = crate::math::portable::atan2(f64::from(dx), f64::from(dz))
            / std::f64::consts::PI
            * 0.5
            * 65536.0
            * 65536.0;
        turns.round_ties_even() as i64 as u32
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

    /// A route of `n` markers 8 m apart along x, its start line at the second, that turns left by
    /// `degrees` (spread evenly) between the markers `bend`.
    fn course(n: usize, bend: std::ops::Range<usize>, degrees: f64) -> CourseImage {
        let mut image = crate::stage_edit::image::tests::straight(n, 0, 0);
        let markers: Vec<usize> = (0..image.faces.len())
            .filter(|&k| image.faces[k][0] == MARKER && image.faces[k][1] == CHAIN)
            .collect();
        image.faces[markers[0]][CHECK] = FIRST;
        image.faces[markers[1]][CHECK] = TIMED;
        let step = degrees.to_radians() / (bend.end - bend.start) as f64;
        let (mut x, mut z, mut yaw) = (0.0f64, 0.0f64, 0.0f64);
        for (k, &face) in markers.iter().enumerate() {
            let at = dword(&image.faces[face], 4) as usize;
            image.points[at] = [
                (x * f64::from(UNIT)) as i32,
                50 * UNIT,
                (z * f64::from(UNIT)) as i32,
            ];
            if bend.contains(&k) {
                yaw += step;
            }
            x += 8.0 * crate::math::portable::cos(yaw);
            z += 8.0 * crate::math::portable::sin(yaw);
        }
        image
    }

    #[test]
    fn the_signs_are_the_games() {
        // `LISTED_EVENTS`: left 1 .. tight hairpin left 8 .. 15, right 0 .. 7, long forms alike.
        assert_eq!(sign_of(0x01), Some(8));
        assert_eq!(sign_of(0x08), Some(15));
        assert_eq!(sign_of(0x0D), Some(12));
        assert_eq!(sign_of(0x11), Some(0));
        assert_eq!(sign_of(0x18), Some(7));
        assert_eq!(sign_of(0x19), Some(0));
        assert_eq!(sign_of(0x1D), Some(4));
        for code in [0x00, 0x0E, 0x0F, 0x10, 0x1E, 0x1F, 0x2F, 0x63] {
            assert_eq!(sign_of(code), None, "{code:#x}");
        }
        assert_eq!(sign_name(8), "left 1");
        assert_eq!(sign_name(5), "square right");
        assert_eq!(sign_name(15), "tight hairpin left");
        assert!(sign_is_left(9) && !sign_is_left(7));
        assert_eq!(sign_kind(14), 6);
    }

    #[test]
    fn the_distance_words_are_the_games() {
        // `physics::pace_store`'s table: a run from tens 1 of "    !!\"\"\"#####..."
        let game = b"    !!\"\"\"#####$$$$$%%%%%&&&&&''''''''''(";
        assert_eq!(DISTANCE_WORDS[0], 0);
        assert_eq!(&DISTANCE_WORDS[1..], &game[..]);
        assert_eq!(distance_name(0x23), Some("100"));
        assert_eq!(distance_name(0x29), None);
    }

    #[test]
    fn what_is_said_is_what_the_walk_writes() {
        // 80 checkpoints, a left bend of 90 degrees over checkpoints 11 .. 17 (48 m).
        let image = course(80, 11..17, 90.0);
        let mut bend = note(80.0, "auto");
        bend.to = Some(128.0);
        let mut crest = note(136.0, "caution");
        crest.then = vec![Phrase::parse("over crest").unwrap()];
        let far = note(400.0, "square right");
        let mut apart = note(410.0, "right 2");
        apart.apart = true;
        let finish = note(420.0, "finish");
        let notes = [bend, crest, far, apart, finish];
        let said = said(&image, Direction::Forward, &notes, heading).unwrap();
        // The bend: heard where the walk starts (two checkpoints after the start line), "50";
        // graded by the game from its turn: left 5.
        let bend = &said[0];
        assert!(bend.opens_call && !bend.into);
        assert_eq!(bend.heard_at, 3);
        assert_eq!(bend.distance, Some(0x21));
        let auto = bend.auto.unwrap();
        assert_eq!(auto.code, 0x05);
        assert!((-91.0..-60.0).contains(&auto.degrees), "{auto:?}");
        assert_eq!(auto.metres, 60.0);
        assert_eq!(bend.sign, Some(12));
        // The crest 8 m after the bend's end: joined, "into" dropped before "caution".
        assert!(!said[1].opens_call && !said[1].into && said[1].distance.is_none());
        assert_eq!(said[1].heard_at, 3);
        // Square right, 264 m on: a call of its own, heard at the crest's end.
        assert!(said[2].opens_call);
        assert_eq!(said[2].distance, Some(0x26));
        assert_eq!(said[2].heard_at, said[1].end);
        assert_eq!(said[2].sign, Some(5));
        assert_eq!(said[0].words(), "50 left 5");
        assert_eq!(said[1].words(), "caution over crest");
        assert_eq!(said[2].words(), "250 square right");
        assert_eq!(said[3].words(), "into right 2");
        // Right 2 joined with "into"; the finish after a note apart is a call of its own.
        assert!(said[3].into);
        assert!(said[4].opens_call && said[4].distance.is_none());
        // The calls are the groups the game's walk wrote, byte for byte.
        let route = Route::of_course(&image, Direction::Forward);
        let codes = place(&notes, &route).unwrap();
        let walked = Walked {
            codes: &codes,
            route: &route,
            angles: angles(&ground(&image, Direction::Forward), heading),
        };
        let count = codes.len() as u32;
        let mut walk = Notes::new(
            0,
            vec![0; IMAGE_LEN],
            Course {
                faces: 0,
                window: (0, count * FACE),
                count,
            },
            &walked,
        );
        walk.init().unwrap();
        let text = walk.text().to_vec();
        let groups: Vec<Vec<u8>> = (0..walk.groups().unwrap())
            .map(|g| {
                let from = walk.entry(Table::GroupTexts, g).unwrap() as usize;
                text[from..]
                    .iter()
                    .copied()
                    .take_while(|&b| b != 0)
                    .collect()
            })
            .collect();
        assert_eq!(calls(&said), groups[..groups.len() - 1]);
    }

    #[test]
    fn gentle_and_long_corners_are_graded_as_the_game_grades_them() {
        // 20 degrees to the left over 128 m: 1 grade, and "long" (120 m or more).
        let image = course(120, 11..27, 20.0);
        let mut gentle = note(80.0, "auto");
        gentle.to = Some(208.0);
        let said = said(&image, Direction::Forward, &[gentle], heading).unwrap();
        let auto = said[0].auto.unwrap();
        assert_eq!(auto.code, 0x09, "{auto:?}");
        assert_eq!(said[0].sign, Some(8));
        assert!(auto.metres >= 120.0);
    }

    #[test]
    fn notes_the_course_cannot_take_are_refused_as_the_load_refuses_them() {
        let image = course(20, 5..6, 0.0);
        let why = said(&image, Direction::Forward, &[note(500.0, "auto")], heading).unwrap_err();
        assert_eq!(why.note, Some(0));
        assert!(
            said(&image, Direction::Forward, &[], heading)
                .unwrap()
                .is_empty()
        );
    }
}
