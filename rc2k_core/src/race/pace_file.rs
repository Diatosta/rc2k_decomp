//! A mod stage's pace notes: the co-driver's calls written by name in `stages/<id>/pacenotes.toml`,
//! placed on the route's markers where the stage loads.
//!
//! ```text
//! [[forward]]                 the route driven forwards; [[backward]] the reversed route
//! at = 412.0                  metres along the route from the start line: the note's start
//! to = 448.0                  (optional) metres: its end; left out, just after its words
//! call = "auto"               the first phrase (a corner, a word, or a preposition and a noun)
//! long = false                (optional) "long" before a graded corner (`left 1` .. `right 5`)
//! then = ["tightens"]         (optional) the phrases after it (no corner)
//! apart = false               (optional) true: never joined to the next note with "into"
//! anchor = { point = 7, from = 12500 }   (optional) the stage editor's: a main-road point and
//!                             millimetres along the road from it; the game only checks it
//! ```
//!
//! A file that lists a direction replaces all of that route's calls (`forward = []` silences it);
//! a direction it does not list keeps the course's own. The words are the ones the game has
//! recordings for (`PHRASES`); "into" and the distances ("100", "50") are never written: the game
//! makes them from the gaps between the notes, as for its own stages.
//!
//! The placing (`place`) turns a direction's notes into the codes of each checkpoint's eight
//! slots (`race::pace`): a note's codes in the slots from the first slot of the first checkpoint at
//! or after `at` (or the next free slot of that checkpoint), then its end ('d', or 'b' after an
//! empty slot for a note `apart`) at the first checkpoint at or after `to`, or just after the
//! codes when they run past it. Everything after that is the game's own walk (`race::pace_notes`):
//! the groups, "into", the distance words and the grades of `auto` corners.

use crate::race::pace::{B, C, D, SLOTS};
use crate::race::pace_notes::NOTE_ROOM;
use crate::stage_edit::check::{CHECK, TIMED, route};
use crate::stage_edit::image::{CHAIN, CHAIN_BACK, CourseImage, dword};
use serde::Deserialize;

/// The file inside a stage's folder.
pub const FILE: &str = "pacenotes.toml";

/// The most notes a direction may have: the game's tables hold the start's entry, the notes and
/// an entry after the last (`race::pace_notes`).
pub const MOST_NOTES: usize = NOTE_ROOM as usize - 2;

/// The most codes a note's phrases may make (a graded corner is one, a preposition and its noun
/// two).
pub const MOST_CODES: usize = 12;

/// The longest a note may run, in metres from `at` to `to`.
pub const MOST_SPAN_M: f64 = 2000.0;

/// One metre in the route's distances (16.16).
const METRE: f64 = 65536.0;

// The longest text the notes can make fits the game's tables: each note's codes, a distance word
// before it and a joint or a group's end after it.
const _: () = assert!(
    MOST_NOTES * (MOST_CODES + 2) <= crate::race::pace_notes::TEXT_ROOM as usize,
    "the notes' words fit the pace notes' text"
);

/// Which way the route is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// The stage's own way (route markers of kind `CHAIN`).
    Forward,
    /// The reversed race (route markers of kind `CHAIN_BACK`).
    Backward,
}

impl Direction {
    /// Both, in the file's order.
    pub const ALL: [Direction; 2] = [Direction::Forward, Direction::Backward];

    /// The table's name in the file.
    pub fn key(self) -> &'static str {
        match self {
            Direction::Forward => "forward",
            Direction::Backward => "backward",
        }
    }

    /// The way the other route is driven.
    pub fn other(self) -> Direction {
        match self {
            Direction::Forward => Direction::Backward,
            Direction::Backward => Direction::Forward,
        }
    }

    /// The route markers' kind (the face's second byte) of this direction's route.
    pub fn marker_kind(self) -> u8 {
        match self {
            Direction::Forward => CHAIN,
            Direction::Backward => CHAIN_BACK,
        }
    }

    /// The direction whose route markers are of `kind`.
    pub fn of_marker_kind(kind: u8) -> Option<Direction> {
        Direction::ALL.into_iter().find(|d| d.marker_kind() == kind)
    }
}

/// The side a corner turns to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }

    /// What a right-hand corner's code adds to the left-hand one's.
    fn code_offset(self) -> u8 {
        match self {
            Side::Left => 0,
            Side::Right => 0x10,
        }
    }
}

/// The sharpest grade: the game's grades run from 1 (the gentlest) to 5.
pub const MOST_GRADE: u8 = 5;

/// What "long" adds to a graded corner's code.
const LONG: u8 = 8;

/// A corner: the note's turn, which the HUD shows a sign for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    /// Graded by the game from the route's turn over the note's length (`race::pace::corner`).
    Auto,
    /// `left 1` .. `right 5`, "long" before it or not.
    Graded {
        side: Side,
        grade: u8,
        long: bool,
    },
    Square(Side),
    Hairpin(Side),
    TightHairpin(Side),
}

impl Corner {
    /// The code in the route's slots.
    pub fn code(self) -> u8 {
        match self {
            Corner::Auto => C as u8,
            Corner::Graded { side, grade, long } => {
                grade + side.code_offset() + if long { LONG } else { 0 }
            }
            Corner::Square(side) => 0x06 + side.code_offset(),
            Corner::Hairpin(side) => 0x07 + side.code_offset(),
            Corner::TightHairpin(side) => 0x08 + side.code_offset(),
        }
    }

    /// The corner's name in the file (without "long", which is a key of its own).
    pub fn name(self) -> String {
        match self {
            Corner::Auto => AUTO.to_owned(),
            Corner::Graded { side, grade, .. } => format!("{} {grade}", side.name()),
            Corner::Square(side) => format!("square {}", side.name()),
            Corner::Hairpin(side) => format!("hairpin {}", side.name()),
            Corner::TightHairpin(side) => format!("tight hairpin {}", side.name()),
        }
    }

    /// The corner a name (without "long") is, if it is one.
    fn parse(name: &str) -> Option<Corner> {
        if name == AUTO {
            return Some(Corner::Auto);
        }
        let side = |word: &str| match word {
            "left" => Some(Side::Left),
            "right" => Some(Side::Right),
            _ => None,
        };
        let words: Vec<&str> = name.split(' ').collect();
        match words.as_slice() {
            ["square", s] => Some(Corner::Square(side(s)?)),
            ["hairpin", s] => Some(Corner::Hairpin(side(s)?)),
            ["tight", "hairpin", s] => Some(Corner::TightHairpin(side(s)?)),
            [s, g] => {
                let grade = match g.as_bytes() {
                    [d @ b'1'..=b'5'] => d - b'0',
                    _ => return None,
                };
                Some(Corner::Graded {
                    side: side(s)?,
                    grade,
                    long: false,
                })
            }
            _ => None,
        }
    }
}

/// The corner the game grades itself.
const AUTO: &str = "auto";

/// The words said alone, with their codes: each is a recording of the game's
/// (`files\<language>speech\m\...`; "finish" says "over, finish, to stop").
pub const WORDS: [(&str, u8); 25] = [
    ("long", 0x1E),
    ("straight", 0x1F),
    ("finish", 0x2F),
    ("opens", 0x30),
    ("narrows", 0x31),
    ("tightens", 0x32),
    ("don't cut", 0x33),
    ("caution", 0x38),
    ("ice", 0x39),
    ("logs", 0x3A),
    ("loose gravel", 0x3B),
    ("road dips", 0x3C),
    ("rocks", 0x3D),
    ("rough surface", 0x3E),
    ("slippery surface", 0x3F),
    ("chicane", 0x40),
    ("crest", 0x41),
    ("jump", 0x42),
    ("gate", 0x43),
    ("junction", 0x44),
    ("water", 0x45),
    ("bank", 0x46),
    ("bridge", 0x47),
    ("ditch", 0x48),
    ("hay bales", 0x49),
];

/// The prepositions, each said before a noun (`NOUNS`): "over crest".
pub const PREPOSITIONS: [(&str, u8); 4] = [
    ("over", 0x34),
    ("under", 0x35),
    ("through", 0x36),
    ("past", 0x37),
];

/// The codes of the words a preposition may come before: the things on the road (ice .. hay bales).
pub const NOUNS: std::ops::RangeInclusive<u8> = 0x39..=0x49;

/// A phrase of a note: a corner, a word, or a preposition and its noun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phrase {
    Corner(Corner),
    /// A word of `WORDS`, by its code.
    Word(u8),
    /// A preposition of `PREPOSITIONS` and a noun of `NOUNS`, by their codes.
    Before(u8, u8),
}

pub(crate) fn word_name(code: u8) -> &'static str {
    WORDS
        .iter()
        .chain(&PREPOSITIONS)
        .find(|(_, c)| *c == code)
        .map_or("?", |(name, _)| name)
}

fn word_code(name: &str) -> Option<u8> {
    WORDS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

impl Phrase {
    /// The phrase's name in the file.
    pub fn name(self) -> String {
        match self {
            Phrase::Corner(corner) => corner.name(),
            Phrase::Word(code) => word_name(code).to_owned(),
            Phrase::Before(preposition, noun) => {
                format!("{} {}", word_name(preposition), word_name(noun))
            }
        }
    }

    /// The codes it makes in the route's slots.
    pub fn codes(self) -> Vec<u8> {
        match self {
            Phrase::Corner(corner) => vec![corner.code()],
            Phrase::Word(code) => vec![code],
            Phrase::Before(preposition, noun) => vec![preposition, noun],
        }
    }

    /// The phrase a name is; the reason in words when it is none.
    pub fn parse(name: &str) -> Result<Phrase, String> {
        if let Some(corner) = Corner::parse(name) {
            return Ok(Phrase::Corner(corner));
        }
        if let Some(code) = word_code(name) {
            return Ok(Phrase::Word(code));
        }
        if let Some((first, rest)) = name.split_once(' ')
            && let Some(&(_, preposition)) = PREPOSITIONS.iter().find(|(n, _)| *n == first)
        {
            return match word_code(rest) {
                Some(noun) if NOUNS.contains(&noun) => Ok(Phrase::Before(preposition, noun)),
                _ => Err(format!(
                    "\"{}\" is not a thing \"{first}\" can come before ({})",
                    crate::mods::clip(rest),
                    noun_names().join(", ")
                )),
            };
        }
        Err(format!(
            "\"{}\" is not a phrase the co-driver has (a corner: auto, left 1 .. left 5, right 1 .. right 5, square left, hairpin right, tight hairpin left ...; a word: {}; or over, under, through, past before a thing on the road)",
            crate::mods::clip(name),
            WORDS.map(|(n, _)| n).join(", ")
        ))
    }
}

/// Every phrase a note may say, in the order the editor offers them: the corners (auto, then each
/// side's graded, square, hairpin and tight hairpin), the words, then each preposition before each
/// thing on the road. A note's first phrase may be any; the phrases after it are the ones that
/// are not corners.
pub fn phrases() -> Vec<Phrase> {
    let sides = [Side::Left, Side::Right];
    let mut all = vec![Phrase::Corner(Corner::Auto)];
    for side in sides {
        all.extend((1..=MOST_GRADE).map(|grade| {
            Phrase::Corner(Corner::Graded {
                side,
                grade,
                long: false,
            })
        }));
    }
    for corner in [Corner::Square, Corner::Hairpin, Corner::TightHairpin] {
        all.extend(sides.map(|side| Phrase::Corner(corner(side))));
    }
    all.extend(WORDS.iter().map(|&(_, code)| Phrase::Word(code)));
    for &(_, preposition) in &PREPOSITIONS {
        all.extend(NOUNS.map(|noun| Phrase::Before(preposition, noun)));
    }
    all
}

fn noun_names() -> Vec<&'static str> {
    WORDS
        .iter()
        .filter(|(_, c)| NOUNS.contains(c))
        .map(|(n, _)| *n)
        .collect()
}

/// Where the stage editor keeps a note on its road: a main-road point and millimetres along the
/// road from it. The game only checks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub point: u32,
    pub from: u32,
}

/// A note, as the file says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Metres along the route from the start line.
    pub at: f64,
    /// Metres along the route of the end, when the file sets one.
    pub to: Option<f64>,
    /// The first phrase.
    pub call: Phrase,
    /// The phrases after it.
    pub then: Vec<Phrase>,
    /// Ended by 'b': never joined to the next note.
    pub apart: bool,
    pub anchor: Option<Anchor>,
}

impl Note {
    /// The codes the note's phrases make, in order (without its end).
    pub fn codes(&self) -> Vec<u8> {
        std::iter::once(self.call)
            .chain(self.then.iter().copied())
            .flat_map(Phrase::codes)
            .collect()
    }

    /// The code that ends it.
    pub fn end_code(&self) -> u8 {
        if self.apart { B as u8 } else { D as u8 }
    }
}

/// A stage's pace notes: each direction the file lists, with its notes in the order driven.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaceFile {
    pub forward: Option<Vec<Note>>,
    pub backward: Option<Vec<Note>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    forward: Option<Vec<RawNote>>,
    backward: Option<Vec<RawNote>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNote {
    at: f64,
    to: Option<f64>,
    call: String,
    long: Option<bool>,
    then: Option<Vec<String>>,
    apart: Option<bool>,
    anchor: Option<Anchor>,
}

impl PaceFile {
    /// The notes `text` (the file `stages/<stage>/pacenotes.toml`) describes, checked as far as
    /// the file alone can be (`place` checks them against a route); the reason in words when it is
    /// not right.
    pub fn parse(stage: &str, text: &str) -> Result<PaceFile, String> {
        let file = format!("stages/{stage}/{FILE}");
        let fail = |why: String| format!("{file}: {why}");
        crate::mods::check_text_size(text, crate::mods::MOST_TEXT_BYTES, "the file")
            .map_err(fail)?;
        let raw: Raw =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::located(&e, text)))?;
        let mut parsed = PaceFile::default();
        for (direction, notes) in [
            (Direction::Forward, raw.forward),
            (Direction::Backward, raw.backward),
        ] {
            let Some(notes) = notes else { continue };
            let checked =
                checked_notes(notes).map_err(|why| fail(format!("{} {why}", direction.key())))?;
            *parsed.notes_mut(direction) = Some(checked);
        }
        Ok(parsed)
    }

    /// The notes of a direction, when the file lists it.
    pub fn notes(&self, direction: Direction) -> Option<&[Note]> {
        match direction {
            Direction::Forward => self.forward.as_deref(),
            Direction::Backward => self.backward.as_deref(),
        }
    }

    /// The notes of a direction to change (`None`: the file does not list it).
    pub fn notes_mut(&mut self, direction: Direction) -> &mut Option<Vec<Note>> {
        match direction {
            Direction::Forward => &mut self.forward,
            Direction::Backward => &mut self.backward,
        }
    }

    /// The file's text: what `parse` reads back as this (written afresh, without comments:
    /// `race::pace_text` keeps an earlier file's).
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        // A direction listed with no note: a key, which must come before the tables.
        for direction in Direction::ALL {
            if self.notes(direction).is_some_and(<[Note]>::is_empty) {
                out.push_str(&empty_list_line(direction));
            }
        }
        for direction in Direction::ALL {
            for note in self.notes(direction).unwrap_or_default() {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&table_line(direction));
                for (key, value) in note_fields(note) {
                    out.push_str(&format!("{key} = {value}\n"));
                }
            }
        }
        out
    }
}

/// The notes a text holds, each read alone (its places and phrases) but not checked against the
/// others or the room (`parse` checks those): what a file that is being rewritten says.
pub(crate) fn read_unchecked(text: &str) -> Result<PaceFile, String> {
    let raw: Raw = toml::from_str(text).map_err(|e| e.to_string())?;
    let read = |notes: Option<Vec<RawNote>>| {
        notes
            .map(|n| n.into_iter().map(note_of).collect::<Result<Vec<_>, _>>())
            .transpose()
    };
    Ok(PaceFile {
        forward: read(raw.forward)?,
        backward: read(raw.backward)?,
    })
}

/// The line that lists a direction with no note.
pub(crate) fn empty_list_line(direction: Direction) -> String {
    format!("{} = []\n", direction.key())
}

/// The line that begins a note of a direction.
pub(crate) fn table_line(direction: Direction) -> String {
    format!("[[{}]]\n", direction.key())
}

/// The keys of a note in the file, in their order.
pub(crate) const NOTE_KEYS: [&str; 7] = ["at", "to", "call", "long", "then", "apart", "anchor"];

/// A note's keys as the file writes them, each with its value's text, in `NOTE_KEYS`' order; a
/// key the note leaves at its default is not written.
pub(crate) fn note_fields(note: &Note) -> Vec<(&'static str, String)> {
    NOTE_KEYS
        .iter()
        .filter_map(|&key| note_field(note, key).map(|value| (key, value)))
        .collect()
}

/// The text of one key's value of a note, `None` when the key is left out.
pub(crate) fn note_field(note: &Note, key: &str) -> Option<String> {
    match key {
        "at" => Some(format!("{:?}", note.at)),
        "to" => note.to.map(|to| format!("{to:?}")),
        "call" => Some(format!("\"{}\"", note.call.name())),
        "long" => matches!(note.call, Phrase::Corner(Corner::Graded { long: true, .. }))
            .then(|| "true".to_owned()),
        "then" => (!note.then.is_empty()).then(|| {
            let then: Vec<String> = note
                .then
                .iter()
                .map(|p| format!("\"{}\"", p.name()))
                .collect();
            format!("[{}]", then.join(", "))
        }),
        "apart" => note.apart.then(|| "true".to_owned()),
        "anchor" => note
            .anchor
            .map(|Anchor { point, from }| format!("{{ point = {point}, from = {from} }}")),
        _ => None,
    }
}

/// The notes of a direction checked: each alone, then each against the one before.
fn checked_notes(raw: Vec<RawNote>) -> Result<Vec<Note>, String> {
    if raw.len() > MOST_NOTES {
        return Err(too_many(raw.len()));
    }
    let notes = raw
        .into_iter()
        .enumerate()
        .map(|(n, r)| note_of(r).map_err(|why| format!("note {}: {why}", n + 1)))
        .collect::<Result<Vec<_>, _>>()?;
    match notes_problem(&notes) {
        Some(problem) => Err(problem.to_string()),
        None => Ok(notes),
    }
}

fn too_many(count: usize) -> String {
    format!("has {count} notes: the game's tables hold {MOST_NOTES} a direction")
}

/// The first thing wrong with a direction's notes as a file holds them (each alone, then each
/// against the one before), naming the note; what `parse` refuses of notes it could read.
pub fn notes_problem(notes: &[Note]) -> Option<PlaceError> {
    if notes.len() > MOST_NOTES {
        return Some(PlaceError::all(too_many(notes.len())));
    }
    for (n, note) in notes.iter().enumerate() {
        if let Some(why) = note_problem(note) {
            return Some(PlaceError::of(n, why));
        }
        let Some(before) = n.checked_sub(1).map(|b| &notes[b]) else {
            continue;
        };
        if note.at < before.at {
            return Some(PlaceError::of(
                n,
                format!(
                    "`at` {} m is before note {}'s {} m: list the notes in the order driven",
                    note.at, n, before.at
                ),
            ));
        }
        if let Some(to) = before.to
            && note.at < to
        {
            return Some(PlaceError::of(
                n,
                format!(
                    "`at` {} m is inside note {n}, which runs to {to} m: notes may not overlap",
                    note.at
                ),
            ));
        }
    }
    None
}

/// For each of `notes` alone, why the route cannot take it, whatever the notes around it: wrong in
/// itself, before the first place a note can start or past the route's end (`place` with that note
/// only). What a road made again can do to a note that fitted before.
pub fn alone_problems(notes: &[Note], route: &Route) -> Vec<Option<String>> {
    notes
        .iter()
        .map(|note| {
            note_problem(note).or_else(|| {
                place(std::slice::from_ref(note), route)
                    .err()
                    .map(|e| e.why)
            })
        })
        .collect()
}

/// A note as the file says it, its phrases read.
fn note_of(r: RawNote) -> Result<Note, String> {
    // The places first: a note's measure is what is wrong before its words.
    places_problem(r.at, r.to).map_or(Ok(()), Err)?;
    let mut call = Phrase::parse(&r.call).map_err(|why| format!("`call`: {why}"))?;
    if r.long == Some(true) {
        match &mut call {
            Phrase::Corner(Corner::Graded { long, .. }) => *long = true,
            _ => {
                return Err(format!(
                    "`long` is set, but \"{}\" is not a graded corner (left 1 .. right 5; an auto corner is called long by the game when it is 120 m or more)",
                    call.name()
                ));
            }
        }
    }
    let then = r
        .then
        .unwrap_or_default()
        .iter()
        .map(|name| Phrase::parse(name).map_err(|why| format!("`then`: {why}")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Note {
        at: r.at,
        to: r.to,
        call,
        then,
        apart: r.apart.unwrap_or(false),
        anchor: r.anchor,
    })
}

/// What is wrong with a note's `at` and `to`, if anything.
fn places_problem(at: f64, to: Option<f64>) -> Option<String> {
    if !at.is_finite() || at < 0.0 {
        return Some(format!(
            "`at` is {at}: metres along the route from the start line, 0 or more"
        ));
    }
    let to = to?;
    if !to.is_finite() || to < at {
        return Some(format!(
            "`to` is {to}: the note's end, at or after its `at` ({at} m)"
        ));
    }
    (to - at > MOST_SPAN_M).then(|| {
        format!(
            "`to` is {} m after `at`: a note runs at most {MOST_SPAN_M} m",
            to - at
        )
    })
}

/// What is wrong with a note alone, if anything: its places, a corner after its first phrase, more
/// words than a note says.
pub fn note_problem(note: &Note) -> Option<String> {
    if let Some(why) = places_problem(note.at, note.to) {
        return Some(why);
    }
    if let Some(Phrase::Corner(corner)) = note.then.iter().find(|p| matches!(p, Phrase::Corner(_)))
    {
        return Some(format!(
            "`then`: \"{}\" is a corner: a note has one corner, its `call`; give the next corner a note of its own",
            corner.name()
        ));
    }
    let codes = note.codes().len();
    (codes > MOST_CODES)
        .then(|| format!("its phrases make {codes} words: a note says at most {MOST_CODES}"))
}

/// Why a direction's notes cannot be written or placed: the note at fault (its index in the
/// direction's list, from 0), when one is, and the reason in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceError {
    pub note: Option<usize>,
    pub why: String,
}

impl PlaceError {
    fn of(note: usize, why: String) -> Self {
        PlaceError {
            note: Some(note),
            why,
        }
    }

    fn all(why: String) -> Self {
        PlaceError { note: None, why }
    }
}

impl std::fmt::Display for PlaceError {
    /// The reason, after the note's number (from 1) when there is one: `note 3: ...`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.note {
            Some(n) => write!(f, "note {}: {}", n + 1, self.why),
            None => f.write_str(&self.why),
        }
    }
}

/// A route as the placing needs it: the checkpoints' distances and where the start line is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// Each checkpoint's way along the route from the first one (16.16 metres; never falling),
    /// as the game's distance table holds it.
    pub distances: Vec<u32>,
    /// The start line: the first timed checkpoint, if the route has one.
    pub start: Option<usize>,
}

/// The length of a link between two route markers, as the game measures it: the distance across
/// the ground (x and z) between their first points, worked out in doubles and rounded to a whole
/// 1/65536 m, ties to even; a length past an `i32`'s room is the conversion's "indefinite" value,
/// 0x8000_0000, as the game's.
pub fn link_length(a: [i32; 2], b: [i32; 2]) -> u32 {
    /// The first whole number past an `i32`'s room.
    const PAST_I32: f64 = 2_147_483_648.0;
    let dx = f64::from(b[0].wrapping_sub(a[0]));
    let dz = f64::from(b[1].wrapping_sub(a[1]));
    let root = (dx * dx + dz * dz).sqrt().round_ties_even();
    if root < PAST_I32 {
        root as u32
    } else {
        0x8000_0000
    }
}

impl Route {
    /// The route of the direction `direction` of a course: its markers chained as the game chains
    /// them, the distances along them and the first timed one.
    pub fn of_course(image: &CourseImage, direction: Direction) -> Route {
        let chain = route(image, direction.marker_kind());
        let ground = |face: u32| {
            let face = &image.faces[face as usize];
            let point = image
                .points
                .get(dword(face, 4) as usize)
                .copied()
                .unwrap_or_default();
            [point[0], point[2]]
        };
        let mut distances = Vec::with_capacity(chain.len());
        let mut sum = 0u32;
        for (k, &face) in chain.iter().enumerate() {
            if k > 0 {
                sum = sum.wrapping_add(link_length(ground(chain[k - 1]), ground(face)));
            }
            distances.push(sum);
        }
        let start = chain
            .iter()
            .position(|&face| image.faces[face as usize][CHECK] == TIMED);
        Route { distances, start }
    }

    /// Metres from the start line to checkpoint `k` (less than 0 before it), when the route has a
    /// start line and the checkpoint.
    pub fn metres_at(&self, k: usize) -> Option<f64> {
        let start = self.start?;
        let k = self.distances.get(k)?;
        Some((f64::from(*k) - f64::from(self.distances[start])) / METRE)
    }

    /// Metres from the start line to checkpoint `k` (16.16).
    fn along(&self, start: usize, k: usize) -> u64 {
        u64::from(self.distances[k].wrapping_sub(self.distances[start]))
    }

    /// The first checkpoint from `from` (the start line or after it) on at or past `metres` from
    /// the start line.
    fn checkpoint_at(&self, start: usize, from: usize, metres: f64) -> Option<usize> {
        let units = (metres * METRE).round() as u64;
        (from..self.distances.len()).find(|&k| self.along(start, k) >= units)
    }

    /// The route's length from the start line to its last checkpoint, in metres.
    fn length_m(&self, start: usize) -> f64 {
        self.along(start, self.distances.len() - 1) as f64 / METRE
    }
}

/// The first checkpoint after the start line a note may begin at: the game's walk starts two
/// checkpoints after it (`race::pace_notes`).
const FIRST_AFTER_START: usize = 2;

/// The codes of a direction's notes on its route: each checkpoint's eight slots, in the order of
/// `race::pace::SLOTS` (every slot of every checkpoint: the course's own codes are replaced). The
/// note that does not fit and why, when one does not.
pub fn place(notes: &[Note], route: &Route) -> Result<Vec<[u8; SLOTS as usize]>, PlaceError> {
    let slots = SLOTS as usize;
    let count = route.distances.len();
    let mut codes = vec![[0u8; SLOTS as usize]; count];
    if notes.is_empty() {
        return Ok(codes);
    }
    let Some(start) = route.start else {
        return Err(PlaceError::all(
            "has notes, but its route has no start line (no timed checkpoint): the game calls none"
                .to_owned(),
        ));
    };
    let first = start + FIRST_AFTER_START;
    let first_m = if first < count {
        route.along(start, first) as f64 / METRE
    } else {
        f64::INFINITY
    };
    let length = route.length_m(start);
    // The place (checkpoint x 8 + slot) after the last note's end, and the checkpoint the last
    // note began at (the notes are in the order driven: the search for the next goes on from it).
    let (mut free, mut from) = (0usize, start);
    for (n, note) in notes.iter().enumerate() {
        let which = |why: String| PlaceError::of(n, why);
        let past_end = |what: &str, metres: f64| {
            which(format!(
                "`{what}` {metres} m is past the route's end, {length:.1} m from the start line"
            ))
        };
        let at = route
            .checkpoint_at(start, from, note.at)
            .ok_or_else(|| past_end("at", note.at))?;
        from = at;
        if at < first {
            return Err(which(format!(
                "`at` {} m is before the first place a note can start, the second checkpoint after the start line ({first_m:.1} m)",
                note.at
            )));
        }
        let begin = (at * slots).max(free);
        if begin / slots != at {
            return Err(which(format!(
                "`at` {} m is at checkpoint {at}, whose slots note {n}'s words and end already fill (a checkpoint, about 8 m, has {slots} slots): move it on",
                note.at
            )));
        }
        let words = note.codes();
        // A note ended by 'b' has an empty slot before its end: the game's walk of its words
        // stops there and never reads the 'b'.
        let gap = usize::from(note.apart);
        let mut end = begin + words.len() + gap;
        if let Some(to) = note.to {
            let to_at = route
                .checkpoint_at(start, at, to)
                .ok_or_else(|| past_end("to", to))?;
            end = end.max(to_at * slots);
        }
        if end >= count * slots {
            return Err(which(format!(
                "its words and end run past the route's last checkpoint ({length:.1} m from the start line)"
            )));
        }
        for (i, &code) in words.iter().enumerate() {
            let place = begin + i;
            codes[place / slots][place % slots] = code;
        }
        codes[end / slots][end % slots] = note.end_code();
        free = end + 1;
    }
    Ok(codes)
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

    fn parse(text: &str) -> Result<PaceFile, String> {
        PaceFile::parse("hills", text)
    }

    fn refusal(text: &str) -> String {
        let why = parse(text).unwrap_err();
        assert!(why.starts_with("stages/hills/pacenotes.toml: "), "{why}");
        why
    }

    #[test]
    fn every_phrase_reads_back_by_its_name_and_its_codes_are_the_games() {
        let mut names: Vec<String> = WORDS.iter().map(|(n, _)| (*n).to_owned()).collect();
        for side in ["left", "right"] {
            for grade in 1..=MOST_GRADE {
                names.push(format!("{side} {grade}"));
            }
            for kind in ["square", "hairpin", "tight hairpin"] {
                names.push(format!("{kind} {side}"));
            }
        }
        names.push(AUTO.to_owned());
        for (p, _) in PREPOSITIONS {
            for noun in noun_names() {
                names.push(format!("{p} {noun}"));
            }
        }
        for name in &names {
            let phrase = Phrase::parse(name).unwrap();
            assert_eq!(&phrase.name(), name);
            // Every code is one the co-driver has words for: below the game's bad data (0x54),
            // not a distance or "into" (the load writes those), or the auto corner.
            for code in phrase.codes() {
                assert!(
                    code == C as u8 || (code < 0x54 && !(0x20..=0x29).contains(&code)),
                    "{name}: {code:#x}"
                );
            }
        }
        assert_eq!(Phrase::parse("left 1").unwrap().codes(), [0x01]);
        assert_eq!(Phrase::parse("right 5").unwrap().codes(), [0x15]);
        assert_eq!(Phrase::parse("square right").unwrap().codes(), [0x16]);
        assert_eq!(Phrase::parse("hairpin left").unwrap().codes(), [0x07]);
        assert_eq!(
            Phrase::parse("tight hairpin right").unwrap().codes(),
            [0x18]
        );
        assert_eq!(Phrase::parse("over crest").unwrap().codes(), [0x34, 0x41]);
        assert_eq!(
            Phrase::parse("past junction").unwrap().codes(),
            [0x37, 0x44]
        );
        assert_eq!(Phrase::parse("finish").unwrap().codes(), [0x2F]);
        assert_eq!(Phrase::parse("auto").unwrap().codes(), [0x63]);
        let long = Corner::Graded {
            side: Side::Right,
            grade: 3,
            long: true,
        };
        assert_eq!(long.code(), 0x1B);
    }

    const SAMPLE: &str = r#"
backward = []

[[forward]]
at = 40
call = "auto"

[[forward]]
at = 120.5
to = 160
call = "left 3"
long = true
then = ["tightens", "don't cut", "over crest"]
apart = true
anchor = { point = 7, from = 12500 }

[[forward]]
at = 300
call = "finish"
"#;

    #[test]
    fn a_file_reads_and_writes_back_the_same() {
        let file = parse(SAMPLE).unwrap();
        let forward = file.notes(Direction::Forward).unwrap();
        assert_eq!(forward.len(), 3);
        assert_eq!(file.notes(Direction::Backward), Some(&[][..]));
        let second = &forward[1];
        assert_eq!(second.at, 120.5);
        assert_eq!(second.to, Some(160.0));
        assert_eq!(second.codes(), [0x0B, 0x32, 0x33, 0x34, 0x41]);
        assert_eq!(second.end_code(), B as u8);
        assert_eq!(
            second.anchor,
            Some(Anchor {
                point: 7,
                from: 12500
            })
        );
        let text = file.to_text();
        assert_eq!(parse(&text).unwrap(), file, "{text}");
        // A file of one direction leaves the other out.
        let one = PaceFile {
            forward: None,
            backward: Some(vec![note(20.0, "right 2")]),
        };
        let back = parse(&one.to_text()).unwrap();
        assert_eq!(back, one);
        assert_eq!(back.notes(Direction::Forward), None);
        assert_eq!(parse("").unwrap(), PaceFile::default());
    }

    #[test]
    fn what_the_file_alone_refuses() {
        let cases: &[(&str, &str)] = &[
            (
                "[[forward]]\nat = 1\ncall = \"auto\"\nsay = 1\n",
                "unknown field",
            ),
            ("[[sideways]]\nat = 1\ncall = \"auto\"\n", "unknown field"),
            ("[[forward]]\ncall = \"auto\"\n", "missing field `at`"),
            (
                "[[forward]]\nat = 1\ncall = \"left 6\"\n",
                "\"left 6\" is not a phrase",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"into\"\n",
                "\"into\" is not a phrase",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"100\"\n",
                "\"100\" is not a phrase",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"over caution\"\n",
                "is not a thing \"over\"",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"auto\"\nthen = [\"left 2\"]\n",
                "is a corner: a note has one corner",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"crest\"\nlong = true\n",
                "is not a graded corner",
            ),
            ("[[forward]]\nat = -1\ncall = \"auto\"\n", "`at` is -1"),
            ("[[forward]]\nat = nan\ncall = \"auto\"\n", "`at` is NaN"),
            (
                "[[forward]]\nat = 10\nto = 9\ncall = \"auto\"\n",
                "`to` is 9",
            ),
            (
                "[[forward]]\nat = 10\nto = 2011\ncall = \"auto\"\n",
                "a note runs at most 2000 m",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"auto\"\nanchor = { point = -1, from = 0 }\n",
                "line 4: invalid value: integer `-1`, expected u32",
            ),
            (
                "[[forward]]\nat = 50\ncall = \"auto\"\n[[forward]]\nat = 40\ncall = \"auto\"\n",
                "note 2: `at` 40 m is before note 1's 50 m",
            ),
            (
                "[[backward]]\nat = 50\nto = 90\ncall = \"auto\"\n[[backward]]\nat = 80\ncall = \"auto\"\n",
                "backward note 2: `at` 80 m is inside note 1",
            ),
            (
                "[[forward]]\nat = 1\ncall = \"caution\"\nthen = [\"over crest\", \"over bridge\", \"over water\", \"over ditch\", \"over bank\", \"past gate\"]\n",
                "make 13 words",
            ),
        ];
        for (text, words) in cases {
            let why = refusal(text);
            assert!(why.contains(words), "{text}: {why}");
        }
        let many = "[[forward]]\nat = 1\ncall = \"auto\"\n".repeat(MOST_NOTES + 1);
        assert!(refusal(&many).contains("has 4095 notes: the game's tables hold 4094"));
        assert!(parse(&"[[forward]]\nat = 1\ncall = \"auto\"\n".repeat(MOST_NOTES)).is_ok());
        let big = format!("# {}\n", "x".repeat(crate::mods::MOST_TEXT_BYTES));
        assert!(refusal(&big).contains("longer than"));
    }

    #[test]
    fn notes_are_placed_from_their_checkpoints_first_slot() {
        // Checkpoints 8 m apart, the start line at 3: notes from checkpoint 5 (16 m) on.
        let route = straight(40, 8, Some(3));
        let mut crest = note(16.0, "auto");
        crest.then = vec![Phrase::parse("over crest").unwrap()];
        let mut long = note(40.0, "hairpin left");
        long.to = Some(70.0);
        long.apart = true;
        let mut finish = note(100.0, "finish");
        finish.to = Some(100.0);
        let codes = place(&[crest, long, finish], &route).unwrap();
        assert_eq!(codes[5], [0x63, 0x34, 0x41, D as u8, 0, 0, 0, 0]);
        // 40 m is checkpoint 5 (16 m) + 3: checkpoint 8; its end at 70 m: checkpoint 12 (72 m).
        assert_eq!(codes[8], [0x07, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(codes[12], [B as u8, 0, 0, 0, 0, 0, 0, 0]);
        // An end at the start's own checkpoint comes just after the words.
        assert_eq!(codes[16], [0x2F, D as u8, 0, 0, 0, 0, 0, 0]);
        let used: Vec<usize> = (0..40).filter(|&k| codes[k] != [0; 8]).collect();
        assert_eq!(used, [5, 8, 12, 16]);
        // A note that is apart, ended just after its words, has an empty slot before its 'b'.
        let mut apart = note(16.0, "left 2");
        apart.apart = true;
        assert_eq!(
            place(&[apart], &route).unwrap()[5],
            [0x02, 0, B as u8, 0, 0, 0, 0, 0]
        );
        // No note at all: every slot empty.
        assert_eq!(place(&[], &route).unwrap(), vec![[0; 8]; 40]);
    }

    #[test]
    fn notes_at_one_checkpoint_share_its_slots_and_long_words_run_on() {
        let route = straight(20, 8, Some(0));
        let mut first = note(17.0, "left 1");
        first.then = vec![
            Phrase::parse("over crest").unwrap(),
            Phrase::parse("past junction").unwrap(),
        ];
        // 20 m is the same checkpoint as 17 m (checkpoint 3, 24 m): it takes the free slots after.
        let second = note(20.0, "right 2");
        let codes = place(&[first, second], &route).unwrap();
        assert_eq!(
            codes[3],
            [0x01, 0x34, 0x41, 0x37, 0x44, D as u8, 0x12, D as u8]
        );
        // One word more and the second note's start would run on into the next checkpoint.
        let mut fuller = note(17.0, "left 1");
        fuller.then = vec![
            Phrase::parse("over crest").unwrap(),
            Phrase::parse("past junction").unwrap(),
            Phrase::parse("caution").unwrap(),
            Phrase::parse("rocks").unwrap(),
        ];
        let why = place(&[fuller.clone(), note(20.0, "right 2")], &route)
            .unwrap_err()
            .to_string();
        assert!(
            why.starts_with("note 2: `at` 20 m is at checkpoint 3, whose slots note 1's"),
            "{why}"
        );
        // Alone, its words run on into the next checkpoint's slots.
        let codes = place(&[fuller], &route).unwrap();
        assert_eq!(
            codes[3],
            [0x01, 0x34, 0x41, 0x37, 0x44, 0x38, 0x3D, D as u8]
        );
        let mut seven = note(17.0, "caution");
        seven.then = vec![Phrase::parse("over crest").unwrap(); 4];
        let codes = place(&[seven], &route).unwrap();
        assert_eq!(codes[3], [0x38, 0x34, 0x41, 0x34, 0x41, 0x34, 0x41, 0x34]);
        assert_eq!(codes[4], [0x41, D as u8, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn what_the_route_refuses() {
        let route = straight(20, 8, Some(2));
        let one = |n: Note| place(&[n], &route).unwrap_err().to_string();
        // The first place is two checkpoints after the start line, 16 m: a note at 8 m is at the
        // first checkpoint after the line; one past 8 m at the second.
        let why = one(note(8.0, "auto"));
        assert!(
            why.starts_with("note 1: `at` 8 m is before the first place a note can start"),
            "{why}"
        );
        assert!(why.contains("(16.0 m)"), "{why}");
        assert!(place(&[note(8.0001, "auto")], &route).is_ok());
        // The route runs 17 x 8 = 136 m after the start line.
        let why = one(note(136.5, "auto"));
        assert!(
            why.contains("`at` 136.5 m is past the route's end, 136.0 m from the start line"),
            "{why}"
        );
        let mut far = note(100.0, "auto");
        far.to = Some(140.0);
        assert!(one(far).contains("`to` 140 m is past the route's end"));
        // A note at the last checkpoint has no slot left for its end after its words.
        let mut last = note(136.0, "caution");
        last.then = vec![Phrase::parse("over crest").unwrap(); 4];
        assert!(one(last).contains("run past the route's last checkpoint"));
        assert!(place(&[note(136.0, "finish")], &route).is_ok());
        let no_start = straight(20, 8, None);
        assert!(
            place(&[note(20.0, "auto")], &no_start)
                .unwrap_err()
                .to_string()
                .starts_with("has notes, but its route has no start line")
        );
        assert!(place(&[], &no_start).is_ok());
    }

    #[test]
    fn every_phrase_offered_reads_back_as_itself() {
        let all = phrases();
        assert_eq!(
            all.len(),
            1 + 10 + 6 + WORDS.len() + PREPOSITIONS.len() * NOUNS.count()
        );
        for phrase in &all {
            assert_eq!(Phrase::parse(&phrase.name()).as_ref(), Ok(phrase));
        }
        let distinct: std::collections::HashSet<String> = all.iter().map(|p| p.name()).collect();
        assert_eq!(distinct.len(), all.len());
    }

    #[test]
    fn link_lengths_round_to_the_nearest() {
        assert_eq!(link_length([0, 0], [3, 4]), 5);
        assert_eq!(link_length([0, 0], [1, 1]), 1); // 1.414
        assert_eq!(link_length([0, 0], [1, 2]), 2); // 2.236
        assert_eq!(link_length([0, 0], [2, 3]), 4); // 3.606
        assert_eq!(link_length([10, 10], [10, 10]), 0);
        assert_eq!(link_length([0, 0], [8 << 16, 0]), 8 << 16);
        // Coordinates far apart wrap as the game's sum does.
        assert_eq!(link_length([i32::MIN, 0], [i32::MAX, 0]), 1);
        // Past an i32's room: the conversion's indefinite value.
        assert_eq!(link_length([i32::MIN, i32::MIN], [0, 0]), 0x8000_0000);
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
        let called = codes
            .iter()
            .flatten()
            .filter(|&&c| c == D as u8 || c == B as u8);
        assert_eq!(called.count(), notes.len());
    }
}
