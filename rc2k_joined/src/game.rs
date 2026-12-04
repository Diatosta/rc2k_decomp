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

/// Where `files\m\markinfo` goes in the course info, and how much of it.
pub const MARK_INFO: (usize, usize) = (0x1C_2000, 0x8000);
/// Where the three line feeds go in the texture info.
const LINE_FEEDS_AT: usize = 0x5_BD21;
/// The texture info's tail: its source, its destination and its length, copied last.
const TAIL: (usize, usize, usize) = (0x17_E800, 0x17_F000, 0x800);

/// The course info as the loader lays it from the three info files (`files\a\textinfo`,
/// `files\m\markinfo`, `files\b\textinfo`): each file's first bytes at its place, zero where none
/// reaches, then the texture info's finish (three line feeds and the tail copied: the quirks of the
/// data files, kept).
pub fn course_info(texture_a: &[u8], marks: &[u8], texture_b: &[u8]) -> Vec<u8> {
    let mut info = vec![0u8; INFO_SIZE];
    for (part, file) in [
        (TEXTURE_INFO_A, texture_a),
        (MARK_INFO, marks),
        (TEXTURE_INFO_B, texture_b),
    ] {
        let n = file.len().min(part.1);
        info[part.0..part.0 + n].copy_from_slice(&file[..n]);
    }
    info[LINE_FEEDS_AT..LINE_FEEDS_AT + 3].fill(0x0A);
    let (from, to, len) = TAIL;
    info.copy_within(from..from + len, to);
    info
}

/// The folders of the object models' files (`.ro3`), by the object kinds' ranges: a kind below
/// the first end is in the first folder, below the second end in the second, and so on; kinds
/// from the last end on are in the last folder.
const MODEL_FOLDER_ENDS: [u32; 3] = [0x190, 0x258, 0x320];
const MODEL_FOLDERS: [&str; 4] = ["files/a/", "files/b/", "files/g/frnt/", "files/s/extr/"];

/// The game file (as the overlay names it) of the model of object kind `kind`.
pub fn model_file(kind: u32) -> String {
    let folder = MODEL_FOLDER_ENDS
        .iter()
        .position(|&end| kind < end)
        .unwrap_or(MODEL_FOLDER_ENDS.len());
    // Four characters: thousands, hundreds, tens and units (above 9999 the thousands run past '9').
    let digits = [kind / 1000, kind % 1000 / 100, kind % 100 / 10, kind % 10]
        .map(|digit| char::from((digit as u8).wrapping_add(b'0')));
    format!(
        "{}obj{}.ro3",
        MODEL_FOLDERS[folder],
        digits.iter().collect::<String>()
    )
}
