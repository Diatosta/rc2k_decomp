//! The sizes and tables of the game's own files that the builder reads: the layout of a stage's
//! preferences file and of the course info, and a few tables of the picture format.

/// A stage's preferences file's size (`LOCALDAT`).
pub const PREFS_SIZE: usize = 0x206C;
/// The course info's size, and the bytes of one texture kind's record in it.
pub const INFO_SIZE: usize = 0x40_0000;
pub const KIND_RECORD: usize = 0x80;
/// Where the two halves of the course info come from in the picture sets' files: (start, length).
pub const TEXTURE_INFO_A: (usize, usize) = (0, 0x1F_4000);
pub const TEXTURE_INFO_B: (usize, usize) = (0x1F_4000, 0x1F_4000);

/// The corner texture offsets, four by order (a face's kind's low three bits): the offset in the
/// texture's info record of the corner whose picture position face corner `k` takes.
pub const CORNER_UV_OFFSETS: [u32; 32] = [
    0, 4, 8, 0xC, 4, 0, 0xC, 8, 8, 0xC, 0, 4, 0xC, 8, 4, 0, 8, 0, 0xC, 4, 0xC, 4, 8, 0, 0, 8, 4,
    0xC, 4, 0xC, 0, 8,
];

/// How many split times a drive's record holds, and how many drives a stage's table keeps.
pub const CHECKPOINTS: usize = 16;
pub const PER_LIST: usize = 10;
