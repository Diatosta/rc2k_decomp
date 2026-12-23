//! The pace notes' work: the distance words, the notes' starts, ends, end codes and gaps, the
//! groups' checkpoints and texts, and the texts' codes. Plain fields, held by the race's
//! physics owner on the game's thread only (`race::owner_physics::Physics::pace`). Names are
//! readings unless taken from the game's own.

use crate::memory::session::with_runs;

/// The entries of each note and group table (`rc2k_core::race::pace_notes::NOTE_ROOM`).
const ROOM: usize = rc2k_core::race::pace_notes::NOTE_ROOM as usize;
/// The bytes of the groups' texts (`rc2k_core::race::pace_notes::TEXT_ROOM`).
const TEXT: usize = rc2k_core::race::pace_notes::TEXT_ROOM as usize;

pub struct PaceNotes {
    /// The distance's word by tens, the first 41 bytes used (`race::pace_notes`).
    pub distance_words: [u8; 0x1034],
    /// How many pace notes there are.
    pub note_count: u32,
    /// The pace note groups (`physics::queue_pace_note`).
    pub group_count: u32,
    /// Each note's start.
    pub note_starts: [u32; ROOM],
    /// Each note's end.
    pub note_ends: [u32; ROOM],
    /// Each note's end code.
    pub note_end_codes: [u32; ROOM],
    /// Each note's gap.
    pub note_gaps: [u32; ROOM],
    /// Each group's checkpoint (`physics::queue_pace_note`).
    pub group_checkpoints: [u32; ROOM],
    /// Each group's place in `text` (`physics::queue_pace_note`).
    pub group_texts: [u32; ROOM],
    /// The groups' codes (`physics::queue_pace_note`).
    pub text: [u8; TEXT],
}

/// The piece, with the first values.
impl PaceNotes {
    pub const fn new() -> Self {
        Self {
            distance_words: with_runs::<0x1034>(&[(
                1,
                b"    !!\"\"\"#####$$$$$%%%%%&&&&&''''''''''((((((((((",
            )]),
            note_count: 0,
            group_count: 0,
            note_starts: [0; ROOM],
            note_ends: [0; ROOM],
            note_end_codes: [0; ROOM],
            note_gaps: [0; ROOM],
            group_checkpoints: [0; ROOM],
            group_texts: [0; ROOM],
            text: [0; TEXT],
        }
    }
}
