//! The pace notes' tables and texts. `Notes` works on an image of the tables; the stage
//! (checkpoint faces, distances, angles, slot offsets, distance words, face bytes) comes
//! through `Stage`. Every place read is checked; an out-of-image table place, a checkpoint at
//! `MOST_CHECKPOINTS` or more, or a face outside the course window is refused. The tables lie one after
//! the other in the image, so an entry past a table's end reads the next table's.
//!
//! The tables have room for `NOTE_ROOM` notes and `TEXT_ROOM` bytes of text (`ROOM`), four times
//! the original's 1024 and 0x4000: the original wrote on past its tables' ends, which none of its
//! own stages comes near (397 notes at most), but a connected rally's joined course does (up to
//! 1611 notes). A course with more notes or text than the room is refused, never written past it.
//!
//! Slips kept as is:
//! - the last group is walked from the place after the last note;
//! - the last group's text has no NUL;
//! - a corner after a corner in one walk reads the tables at the first one's division
//!   remainder in place of the note's number (`pending_note` in `write_calls`);
//! - 'b' moves the text on without writing.

use crate::Invalid;
use crate::race::pace::{
    B, C, Corner, D, JOIN, code_place, corner, corner_start, distance_tens, ends_note, next_slot,
    replaces_join, starts_note,
};

/// Room for checkpoints (faces, distances and angles).
pub(crate) const MOST_CHECKPOINTS: u32 = crate::race::checkpoints::MOST_CHECKS;

/// The entries each of the six tables has: the notes (the groups are never more). The longest
/// connected rally of the game's stages, Kielder joined backwards, has 1611 notes; a
/// course of the most checkpoints there is room for (`MOST_CHECKPOINTS`) at the densest of the
/// game's own stages' notes (a note to every ten checkpoints) has about 2460.
pub const NOTE_ROOM: u32 = 0x1000;
/// The bytes the groups' texts have: 16 a note, as the original's 0x4000 for 1024 (the game's
/// stages use about 3 a note; the longest connected rally's calls take 4470 bytes).
pub const TEXT_ROOM: u32 = 0x10000;

/// How much the tables hold: entries a table, bytes of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub notes: u32,
    pub text: u32,
}

/// The game's tables.
pub const ROOM: Room = Room {
    notes: NOTE_ROOM,
    text: TEXT_ROOM,
};

/// The tables' places in their image (byte offsets): the notes' count, the groups' count, then
/// the six tables and the text.
pub const COUNT: u32 = 0x0; // `note_count`
pub const GROUPS: u32 = 0x4; // `group_count`

/// The six tables, in the image's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    /// Each note's start place.
    Starts,
    /// Each note's end place.
    Ends,
    /// Each note's end code.
    Kinds,
    /// Each note's distance to the next one's start.
    Gaps,
    /// Each group's checkpoint.
    GroupCheckpoints,
    /// Each group's text's place.
    GroupTexts,
}

impl Room {
    /// Where a table starts.
    pub const fn table(self, table: Table) -> u32 {
        8 + table as u32 * 4 * self.notes
    }

    /// Where the text starts.
    pub const fn text_at(self) -> u32 {
        8 + 6 * 4 * self.notes
    }

    /// The image's length in bytes.
    pub const fn image_len(self) -> usize {
        (self.text_at() + self.text) as usize
    }
}

/// The game's tables' image length in bytes.
pub const IMAGE_LEN: usize = ROOM.image_len();

/// What the walk asks of the stage; `k` is below `MOST_CHECKPOINTS`, `slot` below 8.
pub trait Stage {
    /// Checkpoint k's face number.
    fn checkpoint_face(&self, k: u32) -> u32;
    /// Checkpoint k's distance along the line.
    fn distance(&self, k: u32) -> u32;
    /// Checkpoint k's angle.
    fn angle(&self, k: u32) -> u32;
    /// A slot's byte offset in the face.
    fn slot_offset(&self, slot: u32) -> u32;
    /// The distance word for `tens` (at most 40).
    fn word(&self, tens: u32) -> u8;
    /// A byte of the course's faces (inside `Course::window`).
    fn face_byte(&self, at: u32) -> u8;
}

/// Where the course is: the faces, the readable window and the checkpoint count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Course {
    pub faces: u32,
    pub window: (u32, u32),
    pub count: u32,
}

/// The pace notes' tables being made: the walk's slot, the tables' image and the text's end.
pub struct Notes<'a, S: Stage> {
    /// The slot the walk is at; kept between calls.
    pub slot: u32,
    /// The tables' image (`IMAGE_LEN` bytes).
    pub image: Vec<u8>,
    /// Where the next text byte goes (offset from the text's start).
    text_end: u32,
    room: Room,
    course: Course,
    stage: &'a S,
}

impl<'a, S: Stage> Notes<'a, S> {
    /// The notes on the game's tables' image (`IMAGE_LEN` bytes).
    pub fn new(slot: u32, image: Vec<u8>, course: Course, stage: &'a S) -> Self {
        Self::with_room(ROOM, slot, image, course, stage)
    }

    /// The notes on an image of tables of another room (`room.image_len()` bytes).
    pub fn with_room(room: Room, slot: u32, image: Vec<u8>, course: Course, stage: &'a S) -> Self {
        assert_eq!(image.len(), room.image_len());
        Self {
            slot,
            image,
            text_end: 0,
            room,
            course,
            stage,
        }
    }

    fn place(&self, at: u32, len: u32) -> Result<usize, Invalid> {
        if at > self.room.image_len() as u32 - len {
            return Err(Invalid("a pace notes table place outside the tables"));
        }
        Ok(at as usize)
    }

    fn word(&self, at: u32) -> Result<u32, Invalid> {
        let o = self.place(at, 4)?;
        Ok(u32::from_le_bytes(self.image[o..o + 4].try_into().unwrap()))
    }

    fn set_word(&mut self, at: u32, v: u32) -> Result<(), Invalid> {
        let o = self.place(at, 4)?;
        self.image[o..o + 4].copy_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn byte(&self, at: u32) -> Result<u8, Invalid> {
        Ok(self.image[self.place(at, 1)?])
    }

    fn set_byte(&mut self, at: u32, v: u8) -> Result<(), Invalid> {
        let o = self.place(at, 1)?;
        self.image[o] = v;
        Ok(())
    }

    /// Entry `i` of `table`, read by place and wrapping (past the table's end, the next table's).
    pub fn entry(&self, table: Table, i: u32) -> Result<u32, Invalid> {
        self.word(self.room.table(table).wrapping_add(i.wrapping_mul(4)))
    }

    fn set_entry(&mut self, table: Table, i: u32, v: u32) -> Result<(), Invalid> {
        self.set_word(self.room.table(table).wrapping_add(i.wrapping_mul(4)), v)
    }

    /// The notes' count plus one (entry 0 is the start).
    pub fn count(&self) -> Result<u32, Invalid> {
        self.word(COUNT)
    }

    /// The groups' count.
    pub fn groups(&self) -> Result<u32, Invalid> {
        self.word(GROUPS)
    }

    /// The text's bytes written so far.
    pub fn text(&self) -> &[u8] {
        let at = self.room.text_at() as usize;
        &self.image[at..at + (self.text_end.min(self.room.text) as usize)]
    }

    /// Writes a byte at the text's end and moves the end on.
    fn push_text(&mut self, byte: u8) -> Result<(), Invalid> {
        self.set_byte(self.text_place()?, byte)?;
        self.text_end = self.text_end.wrapping_add(1);
        Ok(())
    }

    /// The image place of the text's end. Refused at the text's room.
    fn text_place(&self) -> Result<u32, Invalid> {
        if self.text_end >= self.room.text {
            return Err(Invalid("more pace note text than the tables have room for"));
        }
        Ok(self.room.text_at() + self.text_end)
    }

    fn by_checkpoint(&self, k: u32) -> Result<u32, Invalid> {
        if k >= MOST_CHECKPOINTS {
            return Err(Invalid("a pace note place past g_checkpointFaces' room"));
        }
        Ok(k)
    }

    /// Checkpoint k's face: its number and address (number x 0x40 from the faces).
    fn face(&self, k: u32) -> Result<(u32, u32), Invalid> {
        let n = self.stage.checkpoint_face(self.by_checkpoint(k)?);
        Ok((n, (n << 6).wrapping_add(self.course.faces)))
    }

    fn face_byte(&self, at: u32) -> Result<u32, Invalid> {
        let (lo, hi) = self.course.window;
        if at < lo || at >= hi {
            return Err(Invalid("a pace note face outside the course memory"));
        }
        Ok(self.stage.face_byte(at) as u32)
    }

    fn distance(&self, k: u32) -> Result<u32, Invalid> {
        Ok(self.stage.distance(self.by_checkpoint(k)?))
    }

    fn angle(&self, k: u32) -> Result<u32, Invalid> {
        Ok(self.stage.angle(self.by_checkpoint(k)?))
    }

    /// The code in the face at `face` for the current slot.
    fn code(&self, face: u32) -> Result<u32, Invalid> {
        let place = code_place(face, self.slot, |slot| self.stage.slot_offset(slot))?;
        self.face_byte(place)
    }

    /// The code at the current slot of the checkpoint's face.
    fn code_at(&self, checkpoint: u32) -> Result<u32, Invalid> {
        self.code(self.face(checkpoint)?.1)
    }

    /// Writes the distance word for the distance (16.16) in tens, at most 40, unless it is 0.
    fn write_distance_word(&mut self, distance: u32) -> Result<(), Invalid> {
        let word = self.stage.word(distance_tens(distance));
        if word != 0 {
            self.push_text(word)?;
        }
        Ok(())
    }
    /// Writes the codes of the note starting at `start` up to its end (0 or 'd'); 'b' codes move
    /// the text on unwritten and a joint is taken back by the codes that replace one. `previous`
    /// is the note before; a corner reads the tables at its successor.
    fn write_calls(&mut self, start: u32, previous: u32) -> Result<(), Invalid> {
        // Slip kept: a corner leaves its division's remainder where the note's number was, so a
        // second corner in this walk reads the tables at that remainder.
        let mut pending_note = previous;
        let mut place = start;
        loop {
            self.slot = place & 7;
            let mut code = self.code_at(place >> 3)?;
            if code == 0 || code == D {
                return Ok(());
            }
            if code == C {
                let corner = self.corner(pending_note)?;
                pending_note = corner.remainder;
                code = corner.code;
            }
            let byte = code as u8;
            if byte as u32 != B {
                let text = self.room.text_at();
                if replaces_join(byte)
                    && self.byte(text.wrapping_sub(1).wrapping_add(self.text_end))? == JOIN
                {
                    self.text_end = self.text_end.wrapping_sub(1);
                }
                self.set_byte(self.text_place()?, byte)?;
            }
            place = place.wrapping_add(1);
            self.text_end = self.text_end.wrapping_add(1);
        }
    }

    /// A corner: its code from the length and turn of the note after `note`.
    fn corner(&self, note: u32) -> Result<Corner, Invalid> {
        let end = self.entry(Table::Ends, note.wrapping_add(1))? >> 3;
        let start = self.entry(Table::Starts, note.wrapping_add(1))?;
        let length = self.distance(end)?.wrapping_sub(self.distance(start >> 3)?);
        let at_end = self.angle(end)?;
        let turn = at_end.wrapping_sub(self.angle(corner_start(start))?);
        Ok(corner(length, turn))
    }

    /// From checkpoint x 8 + slot on, the next code `wanted` accepts with its place; both move
    /// on past it. `None` at the checkpoint count. Refused: a walk past the count.
    fn next_code(
        &mut self,
        checkpoint: &mut u32,
        wanted: impl Fn(u32) -> bool,
    ) -> Result<Option<(u32, u32)>, Invalid> {
        let count = self.course.count;
        loop {
            let code = self.code_at(*checkpoint)?;
            let place = (*checkpoint << 3).wrapping_add(self.slot);
            (self.slot, *checkpoint) = next_slot(self.slot, *checkpoint);
            if wanted(code) {
                return Ok(Some((code, place)));
            }
            if *checkpoint == count {
                return Ok(None);
            }
            if *checkpoint > count {
                return Err(Invalid(
                    "the pace notes' search past the checkpoints' count",
                ));
            }
        }
    }

    /// Whether some checkpoint's face is of kind 2, where the notes start. A course without one has
    /// no notes (a stage the editor made has none: the game's own stages all have the face).
    fn has_notes_start(&self) -> Result<bool, Invalid> {
        Ok(self.first_of_kind_2()? < self.course.count)
    }

    /// The first checkpoint whose face is of kind 2, or the count.
    fn first_of_kind_2(&self) -> Result<u32, Invalid> {
        let count = self.course.count;
        let mut checkpoint = 0;
        loop {
            let (_, face) = self.face(checkpoint)?;
            if self.face_byte(face.wrapping_add(0x26))? == 2 {
                return Ok(checkpoint);
            }
            checkpoint = checkpoint.wrapping_add(1);
            if checkpoint == count {
                return Ok(checkpoint);
            }
        }
    }

    /// Makes the tables: notes, gaps and groups with their texts.
    pub fn init(&mut self) -> Result<(), Invalid> {
        self.set_word(GROUPS, 0)?;
        self.set_word(COUNT, 0)?;
        if self.course.count < 2 || !self.has_notes_start()? {
            return Ok(());
        }
        self.find_notes()?;
        if self.count()? == 1 {
            // Only the start: no note was found (the tables hold nothing of an earlier stage's
            // for the gaps and groups to read).
            return self.set_word(COUNT, 0);
        }
        self.measure_gaps()?;
        self.write_groups()
    }

    /// The notes: entry 0 is the start (first kind-2 checkpoint + 2); then each note's start,
    /// end and end code, walking the faces' slots. Refused: a note that would leave no entry
    /// after it (the gaps and the last group read the entry after the last note).
    fn find_notes(&mut self) -> Result<(), Invalid> {
        let start = self.first_of_kind_2()?.wrapping_add(2) << 3;
        self.set_entry(Table::Starts, 0, start)?;
        self.set_entry(Table::Ends, 0, start.wrapping_add(1))?;
        let mut checkpoint = start.wrapping_add(1) >> 3;
        self.set_word(GROUPS, 0)?;
        self.set_word(COUNT, 1)?;
        self.slot = 0;
        loop {
            let note = self.count()?;
            let Some((_, start)) = self.next_code(&mut checkpoint, starts_note)? else {
                return Ok(());
            };
            if note.wrapping_add(1) >= self.room.notes {
                return Err(Invalid("more pace notes than the tables have room for"));
            }
            self.set_entry(Table::Starts, note, start)?;
            let Some((code, end)) = self.next_code(&mut checkpoint, ends_note)? else {
                return Ok(());
            };
            self.set_entry(Table::Kinds, note, code)?;
            self.set_entry(Table::Ends, note, end)?;
            let count = self.count()?;
            self.set_word(COUNT, count.wrapping_add(1))?;
        }
    }

    /// Each note's distance from its end to the next note's start (the last one's to the place
    /// after it).
    fn measure_gaps(&mut self) -> Result<(), Invalid> {
        let mut note = 0u32;
        loop {
            let next_start =
                self.distance(self.entry(Table::Starts, note.wrapping_add(1))? >> 3)?;
            let end = self.distance(self.entry(Table::Ends, note)? >> 3)?;
            self.set_entry(Table::Gaps, note, next_start.wrapping_sub(end))?;
            note = note.wrapping_add(1);
            if note == self.count()? {
                return Ok(());
            }
        }
    }

    /// The groups: a note starts a new one when the gap before it exceeds 0x1E0000 or the note
    /// before ended with 'b'; a group's text is the distance word, its notes' calls joined by
    /// ')', and a NUL (not after the last group).
    fn write_groups(&mut self) -> Result<(), Invalid> {
        self.text_end = 0;
        let mut group = 0u32;
        let mut note = 0u32;
        loop {
            let end = self.entry(Table::Ends, note)? >> 3;
            self.set_entry(Table::GroupCheckpoints, group, end)?;
            self.set_entry(Table::GroupTexts, group, self.text_end)?;
            let gap = self.entry(Table::Gaps, note)?;
            self.write_distance_word(gap)?;
            let next_start = self.entry(Table::Starts, note.wrapping_add(1))?;
            self.write_calls(next_start, note)?;
            loop {
                note = note.wrapping_add(1);
                if note == self.count()? {
                    self.set_word(GROUPS, group)?;
                    self.set_word(GROUPS, self.word(GROUPS)?.wrapping_add(1))?;
                    return Ok(());
                }
                if self.entry(Table::Gaps, note)? > 0x1E_0000
                    || self.entry(Table::Kinds, note)? == B
                {
                    break;
                }
                self.push_text(JOIN)?;
                let next_start = self.entry(Table::Starts, note.wrapping_add(1))?;
                self.write_calls(next_start, note)?;
            }
            self.push_text(0)?;
            group = group.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stage of `n` checkpoints: face k is k, 64 bytes each from 0x1000; slot s's byte is s.
    struct Test {
        codes: Vec<[u8; 8]>,
        kinds: Vec<u8>,
    }

    const FACES: u32 = 0x1000;

    impl Stage for Test {
        fn checkpoint_face(&self, k: u32) -> u32 {
            k
        }
        fn distance(&self, k: u32) -> u32 {
            k * 0x10_0000
        }
        fn angle(&self, k: u32) -> u32 {
            k * 0x100
        }
        fn slot_offset(&self, slot: u32) -> u32 {
            slot
        }
        fn word(&self, tens: u32) -> u8 {
            0xA0 + tens as u8
        }
        fn face_byte(&self, at: u32) -> u8 {
            let off = at - FACES;
            let (face, byte) = ((off / 64) as usize, off % 64);
            match byte {
                0..8 => self.codes[face][byte as usize],
                0x26 => self.kinds[face],
                _ => 0,
            }
        }
    }

    fn course(n: u32) -> Course {
        Course {
            faces: FACES,
            window: (FACES, FACES + 64 * n),
            count: n,
        }
    }

    #[test]
    fn tables_and_text() {
        let mut codes = vec![[0u8; 8]; 6];
        codes[2][1] = 0x10; // a note from 2.1 ..
        codes[2][3] = D as u8; // .. to 2.3
        codes[3][0] = 0x20; // a second, joined (gap 0x100000) ..
        codes[3][2] = B as u8; // .. ended by 'b'
        let stage = Test {
            codes,
            kinds: vec![2, 0, 0, 0, 0, 0],
        };
        let mut m = Notes::new(5, vec![0; IMAGE_LEN], course(6), &stage);
        m.init().unwrap();
        // Entry 0 the start (checkpoint 0 + 2, slot 0) and its end (+1).
        assert_eq!(m.entry(Table::Starts, 0).unwrap(), 2 << 3);
        assert_eq!(m.entry(Table::Ends, 0).unwrap(), (2 << 3) + 1);
        assert_eq!(m.count().unwrap(), 3);
        assert_eq!(m.entry(Table::Starts, 1).unwrap(), (2 << 3) + 1);
        assert_eq!(m.entry(Table::Ends, 1).unwrap(), (2 << 3) + 3);
        assert_eq!(m.entry(Table::Kinds, 1).unwrap(), D);
        assert_eq!(m.entry(Table::Starts, 2).unwrap(), 3 << 3);
        assert_eq!(m.entry(Table::Ends, 2).unwrap(), (3 << 3) + 2);
        assert_eq!(m.word(GROUPS).unwrap(), 2);
        // First group: gap word (tens 0), first note's code, ')', second's, NUL; the second group
        // (walked from the place after the last note) only its gap word (wrapped: 40), no NUL.
        assert_eq!(m.entry(Table::GroupTexts, 0).unwrap(), 0);
        assert_eq!(m.entry(Table::GroupTexts, 1).unwrap(), 5);
        assert_eq!(m.entry(Table::GroupCheckpoints, 1).unwrap(), 3);
        assert_eq!(
            &m.image[ROOM.text_at() as usize..][..7],
            &[0xA0, 0x10, JOIN, 0x20, 0, 0xA0 + 40, 0]
        );
    }

    #[test]
    fn refusals() {
        let stage = Test {
            codes: vec![[0x10; 8]; 3],
            kinds: vec![0; 3],
        };
        let mut m = Notes::new(0, vec![0; IMAGE_LEN], course(3), &stage);
        // No kind-2 face: no notes.
        m.init().unwrap();
        assert_eq!((m.count(), m.word(GROUPS)), (Ok(0), Ok(0)));
        assert!(m.word(IMAGE_LEN as u32 - 2).is_err());
        assert!(m.set_byte(u32::MAX, 0).is_err());
        let few = Test {
            codes: vec![[0; 8]],
            kinds: vec![0],
        };
        let mut m = Notes::new(0, vec![0xAA; IMAGE_LEN], course(1), &few);
        m.init().unwrap();
        assert_eq!((m.count(), m.word(GROUPS)), (Ok(0), Ok(0)));
    }

    #[test]
    fn a_course_with_a_start_and_no_notes_leaves_the_stale_tables_unread() {
        // The tables hold an earlier stage's notes; this stage has the start face but no codes.
        let stage = Test {
            codes: vec![[0; 8]; 6],
            kinds: vec![2, 0, 0, 0, 0, 0],
        };
        let mut stale = vec![0u8; IMAGE_LEN];
        let starts = ROOM.table(Table::Starts) as usize;
        stale[starts + 4..starts + 8].copy_from_slice(&0x2_0000u32.to_le_bytes());
        let mut m = Notes::new(0, stale, course(6), &stage);
        m.init().unwrap();
        assert_eq!((m.count(), m.word(GROUPS)), (Ok(0), Ok(0)));
    }

    /// A course of `n` checkpoints after the start with a note on each (a code, then 'd').
    fn noted(n: usize) -> Test {
        let mut codes = vec![[0u8; 8]; n + 3];
        for c in &mut codes[2..n + 2] {
            c[0] = 0x10;
            c[1] = D as u8;
        }
        let mut kinds = vec![0; n + 3];
        kinds[0] = 2;
        Test { codes, kinds }
    }

    #[test]
    fn the_tables_are_the_same_in_any_room_they_fit() {
        let stage = noted(10);
        let n = stage.codes.len() as u32;
        let small = Room {
            notes: 16,
            text: 0x40,
        };
        let mut a = Notes::with_room(small, 0, vec![0; small.image_len()], course(n), &stage);
        let mut b = Notes::new(0, vec![0; IMAGE_LEN], course(n), &stage);
        a.init().unwrap();
        b.init().unwrap();
        assert_eq!(a.count(), Ok(11));
        assert_eq!((a.count(), a.groups()), (b.count(), b.groups()));
        let tables = [
            Table::Starts,
            Table::Ends,
            Table::Kinds,
            Table::Gaps,
            Table::GroupCheckpoints,
            Table::GroupTexts,
        ];
        for table in tables {
            for i in 0..=11 {
                assert_eq!(a.entry(table, i), b.entry(table, i), "{table:?} {i}");
            }
        }
        assert_eq!(a.text(), b.text());
    }

    #[test]
    fn more_notes_or_text_than_the_room_are_refused() {
        let stage = noted(10);
        let n = stage.codes.len() as u32;
        // Ten notes and the start need 12 entries (the last group reads the one after).
        let fits = Room {
            notes: 12,
            text: 0x40,
        };
        let mut m = Notes::with_room(fits, 0, vec![0; fits.image_len()], course(n), &stage);
        assert_eq!(m.init(), Ok(()));
        let notes = Room {
            notes: 11,
            text: 0x40,
        };
        let mut m = Notes::with_room(notes, 0, vec![0; notes.image_len()], course(n), &stage);
        assert_eq!(
            m.init(),
            Err(Invalid("more pace notes than the tables have room for"))
        );
        // The text: a word, then each note's code and a join, 21 bytes and the last group's word.
        let text = Room {
            notes: 16,
            text: 0x10,
        };
        let mut m = Notes::with_room(text, 0, vec![0; text.image_len()], course(n), &stage);
        assert_eq!(
            m.init(),
            Err(Invalid("more pace note text than the tables have room for"))
        );
    }
}
