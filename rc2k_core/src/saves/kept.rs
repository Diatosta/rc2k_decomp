//! The files the game keeps between runs, each beginning with a 0x10-byte head (four letters, 0,
//! the version, the time written): `var\ral.dat` ("R5CI", 0x50004: 69 option pieces and
//! "####"), `var\hst.dat` ("R5HS": the six best-times tables), car setups ("CRSU", 0x50000:
//! 0x48 bytes), saved games ("R5SG", 0x51122) and replay heads ("REPL", 0x50400). Setups, saves
//! and replays carry the slot's name at +0x10.

use crate::Invalid;

/// The options' file.
pub const OPTIONS: [u8; 4] = *b"R5CI";
/// The best times' file.
pub const BEST_TIMES: [u8; 4] = *b"R5HS";
pub const VERSION: u32 = 0x50004;
pub const HEAD_LEN: usize = 0x10;
/// What ends the options' file.
pub const END_MARK: [u8; 4] = *b"####";

/// A file's head.
pub fn head(letters: [u8; 4], time: u32) -> [u8; HEAD_LEN] {
    let mut h = [0u8; HEAD_LEN];
    h[..4].copy_from_slice(&letters);
    h[8..12].copy_from_slice(&VERSION.to_le_bytes());
    h[12..].copy_from_slice(&time.to_le_bytes());
    h
}

/// Whether `block` begins with a head of these letters and the version (the 0 and the time not
/// looked at).
pub fn head_ok(block: &[u8], letters: [u8; 4]) -> bool {
    block.len() >= HEAD_LEN && block[..4] == letters && block[8..12] == VERSION.to_le_bytes()
}

/// The options' pieces of the given sizes after the head, and whether "####" follows them
/// (else fatal error 0x80ACFF01 "ral.dat out of date"). Refused: a block too short.
pub fn pieces<'a>(block: &'a [u8], sizes: &[usize]) -> Result<(Vec<&'a [u8]>, bool), Invalid> {
    let total: usize = sizes.iter().sum();
    if block.len() < HEAD_LEN + total + 4 {
        return Err(Invalid("an options block too short for its pieces"));
    }
    let mut at = HEAD_LEN;
    let mut out = Vec::with_capacity(sizes.len());
    for &len in sizes {
        out.push(&block[at..at + len]);
        at += len;
    }
    Ok((out, block[at..at + 4] == END_MARK))
}

/// The options' file: its head, the pieces, "####".
pub fn options_file(time: u32, pieces: &[&[u8]]) -> Vec<u8> {
    let mut file = head(OPTIONS, time).to_vec();
    for p in pieces {
        file.extend_from_slice(p);
    }
    file.extend_from_slice(&END_MARK);
    file
}

/// A car setup's file.
pub(crate) const SETUP: [u8; 4] = *b"CRSU";
pub(crate) const SETUP_VERSION: u32 = 0x5_0000;
pub const SETUP_LEN: usize = 0x48;
pub(crate) const SETUP_NAME_LEN: usize = 0x20;

/// A head of these letters and version.
pub(crate) fn head_with(letters: [u8; 4], version: u32, time: u32) -> [u8; HEAD_LEN] {
    let mut h = head(letters, time);
    h[8..12].copy_from_slice(&version.to_le_bytes());
    h
}

/// Whether `block` begins with a head of these letters and version.
pub(crate) fn head_ok_with(block: &[u8], letters: [u8; 4], version: u32) -> bool {
    block.len() >= HEAD_LEN && block[..4] == letters && block[8..12] == version.to_le_bytes()
}

/// A car setup's file: the head, the slot's name, the tyre, brake balance, ride height,
/// suspension stiffness, steering sensitivity and gear ratio.
pub fn setup_file(time: u32, name: &[u8; SETUP_NAME_LEN], values: [u32; 6]) -> [u8; SETUP_LEN] {
    let mut f = [0u8; SETUP_LEN];
    f[..0x30].copy_from_slice(&slot_head(SETUP, SETUP_VERSION, time, name));
    for (n, v) in values.into_iter().enumerate() {
        f[0x30 + 4 * n..0x34 + 4 * n].copy_from_slice(&v.to_le_bytes());
    }
    f
}

/// A saved game's file.
pub const SAVEGAME: [u8; 4] = *b"R5SG";
pub const SAVEGAME_VERSION: u32 = 0x5_1122;
/// A replay's file.
pub const REPLAY: [u8; 4] = *b"REPL";
pub(crate) const REPLAY_VERSION: u32 = 0x5_0400;

/// The slot's name (at +0x10), if the head has these letters and version.
pub fn slot_name(file: &[u8], letters: [u8; 4], version: u32) -> Option<[u8; SETUP_NAME_LEN]> {
    (file.len() >= 0x30 && head_ok_with(file, letters, version))
        .then(|| file[0x10..0x30].try_into().unwrap())
}

/// A replay's name (at +0x10), if the head is a replay's of a version this program reads (with
/// or without the extra tape).
pub fn replay_name(file: &[u8]) -> Option<[u8; SETUP_NAME_LEN]> {
    slot_name(file, REPLAY, REPLAY_VERSION)
        .or_else(|| slot_name(file, REPLAY, crate::race::replay::HEADER_VERSION_EXTRA_TAPE))
        .or_else(|| {
            [
                crate::race::replay_v2::VERSION,
                crate::race::replay_v2::VERSION_MODDED,
                crate::race::replay_v2::VERSION_RULES,
            ]
            .into_iter()
            .find_map(|version| {
                slot_name(file, crate::race::replay_v2::MAGIC.to_le_bytes(), version)
            })
        })
}

/// Why a kept file is damaged, for the log.
pub mod why {
    /// The read or the close failed.
    pub const UNREADABLE: &str = "the file could not be read";
    /// The file is shorter than a whole one.
    pub const CUT_SHORT: &str = "the file is cut short";
    /// The head is not a file of its kind's.
    pub const WRONG_KIND: &str = "the file does not begin as a file of its kind does";
    /// The end mark is missing after the pieces.
    pub const UNENDED: &str = "the file does not end as it should (out of date?)";
}

/// What reading a kept file (a saved game, replay, set-up, the options or the best times) came
/// to, for the callers that go on by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptRead {
    /// The file was whole and its contents are in the game.
    Taken,
    /// There is no such file: nothing was read, and nothing is wrong.
    Absent,
    /// The file is there and cannot be used (the reason has gone to the log).
    Damaged,
}

impl KeptRead {
    /// Whether the file's contents are in the game.
    pub fn is_taken(self) -> bool {
        self == KeptRead::Taken
    }
}

/// What a slot's file turned out to be (a saved game's, a replay's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotFile {
    /// There is no such file: an empty slot.
    Absent,
    /// A file that cannot be used, and why (for the log).
    Damaged(&'static str),
    /// A file of the right kind and length, with this name.
    Named([u8; SETUP_NAME_LEN]),
}

/// What a slot's file read says about it: `bytes_read` is what the read gave (`None` when the
/// file could not be opened), `read_worked` whether the read and the close succeeded, `whole`
/// the length a good file has at least, and `name` the slot's name when the head is right.
pub fn judge_slot(
    bytes_read: Option<u32>,
    read_worked: bool,
    whole: usize,
    name: Option<[u8; SETUP_NAME_LEN]>,
) -> SlotFile {
    let Some(bytes_read) = bytes_read else {
        return SlotFile::Absent;
    };
    if !read_worked {
        return SlotFile::Damaged(why::UNREADABLE);
    }
    if (bytes_read as usize) < whole {
        return SlotFile::Damaged(why::CUT_SHORT);
    }
    match name {
        Some(name) => SlotFile::Named(name),
        None => SlotFile::Damaged(why::WRONG_KIND),
    }
}

/// What a file of a head and pieces (the options') turned out to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PiecesFile<'a> {
    /// There is no such file.
    Absent,
    /// A file that cannot be used, and why (for the log).
    Damaged(&'static str),
    /// The pieces of a whole file of the right kind, its end mark in place.
    Whole(Vec<&'a [u8]>),
}

/// What a read of the options' file says about it: `block` holds what the read left in its
/// buffer (only its first `bytes_read` bytes are the file's), `letters` are the file's kind and
/// `sizes` the pieces after the head.
pub fn judge_pieces<'a>(
    bytes_read: Option<u32>,
    read_worked: bool,
    block: &'a [u8],
    letters: [u8; 4],
    sizes: &[usize],
) -> PiecesFile<'a> {
    let Some(bytes_read) = bytes_read else {
        return PiecesFile::Absent;
    };
    if !read_worked {
        return PiecesFile::Damaged(why::UNREADABLE);
    }
    let file = &block[..block.len().min(bytes_read as usize)];
    if file.len() < HEAD_LEN + sizes.iter().sum::<usize>() + END_MARK.len() {
        return PiecesFile::Damaged(why::CUT_SHORT);
    }
    if !head_ok(file, letters) {
        return PiecesFile::Damaged(why::WRONG_KIND);
    }
    match pieces(file, sizes) {
        Ok((pieces, true)) => PiecesFile::Whole(pieces),
        Ok((_, false)) => PiecesFile::Damaged(why::UNENDED),
        Err(_) => PiecesFile::Damaged(why::CUT_SHORT),
    }
}

/// A slot's head and name, the first 48 bytes of its file.
pub fn slot_head(
    letters: [u8; 4],
    version: u32,
    time: u32,
    name: &[u8; SETUP_NAME_LEN],
) -> [u8; 0x30] {
    let mut h = [0u8; 0x30];
    h[..HEAD_LEN].copy_from_slice(&head_with(letters, version, time));
    h[0x10..].copy_from_slice(name);
    h
}

/// The name of a car setup's file, if its head is right.
pub fn setup_name(file: &[u8; SETUP_LEN]) -> Option<[u8; SETUP_NAME_LEN]> {
    slot_name(file, SETUP, SETUP_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replay of the own format is listed by its name whether or not a mod that changes play was
    /// used for it, or rules the original does not have.
    #[test]
    fn a_replay_of_any_own_version_has_its_name() {
        for version in [
            crate::race::replay_v2::VERSION,
            crate::race::replay_v2::VERSION_MODDED,
            crate::race::replay_v2::VERSION_RULES,
        ] {
            let head = slot_head(
                crate::race::replay_v2::MAGIC.to_le_bytes(),
                version,
                1,
                &[b'r'; SETUP_NAME_LEN],
            );
            assert_eq!(replay_name(&head), Some([b'r'; SETUP_NAME_LEN]));
        }
        let other = slot_head(
            crate::race::replay_v2::MAGIC.to_le_bytes(),
            crate::race::replay_v2::VERSION_RULES + 1,
            1,
            &[b'r'; SETUP_NAME_LEN],
        );
        assert_eq!(replay_name(&other), None);
    }

    #[test]
    fn files() {
        let file = options_file(7, &[b"ab", b"cde"]);
        assert!(head_ok(&file, OPTIONS) && !head_ok(&file, BEST_TIMES));
        assert_eq!(file.len(), HEAD_LEN + 5 + 4);
        let (p, ended) = pieces(&file, &[2, 3]).unwrap();
        assert_eq!((p, ended), (vec![&b"ab"[..], &b"cde"[..]], true));
        assert!(!pieces(&file, &[2, 2]).unwrap().1);
        assert!(pieces(&file, &[2, 9]).is_err());
        assert_eq!(&head(BEST_TIMES, 9)[12..], &9u32.to_le_bytes());
        let f = setup_file(1, &[b'n'; 0x20], [1, 2, 3, 4, 5, 6]);
        assert_eq!((setup_name(&f), f[0x44]), (Some([b'n'; 0x20]), 6));
    }

    #[test]
    fn only_a_taken_file_is_taken() {
        assert!(KeptRead::Taken.is_taken());
        assert!(!KeptRead::Absent.is_taken() && !KeptRead::Damaged.is_taken());
    }

    /// The heads and setup file of varied values, as first kept (a checksum of each).
    #[test]
    fn heads_and_setup_file_are_unchanged() {
        let checksum = crate::checksum::fnv1a;
        let name: [u8; SETUP_NAME_LEN] = std::array::from_fn(|i| (i * 7 + 3) as u8);
        let values = [0x0102_0304, 0x8000_0000, 7, 0xFFFF_FFFF, 0, 0x55AA_55AA];
        assert_eq!(
            [
                checksum(&head(OPTIONS, 0x1234_5678)),
                checksum(&head(BEST_TIMES, 0x1234_5678)),
                checksum(&setup_file(0x1234_5678, &name, values)),
                checksum(&slot_head(SAVEGAME, SAVEGAME_VERSION, 0x1234_5678, &name)),
                checksum(&slot_head(REPLAY, REPLAY_VERSION, 0x1234_5678, &name)),
            ],
            [
                13_824_365_985_292_676_889,
                17_151_801_396_817_505_696,
                9_670_309_141_967_143_030,
                12_529_019_643_460_802_094,
                5_800_007_505_835_171_205,
            ]
        );
    }

    #[test]
    fn a_slot_file_is_judged_by_its_length_and_head() {
        let name = Some([b'n'; SETUP_NAME_LEN]);
        assert_eq!(judge_slot(None, false, 0x30, None), SlotFile::Absent);
        assert_eq!(
            judge_slot(Some(0x30), true, 0x30, name),
            SlotFile::Named([b'n'; SETUP_NAME_LEN])
        );
        // A file longer than needed is as good.
        assert!(matches!(
            judge_slot(Some(0x40), true, 0x30, name),
            SlotFile::Named(_)
        ));
        // Cut short, even with a head that reads (the rest is what an earlier file left).
        assert!(matches!(
            judge_slot(Some(0x2F), true, 0x30, name),
            SlotFile::Damaged(_)
        ));
        assert!(matches!(
            judge_slot(Some(0), true, 0x30, None),
            SlotFile::Damaged(_)
        ));
        assert!(matches!(
            judge_slot(Some(0x30), false, 0x30, name),
            SlotFile::Damaged(_)
        ));
        assert!(matches!(
            judge_slot(Some(0x30), true, 0x30, None),
            SlotFile::Damaged(_)
        ));
    }

    #[test]
    fn an_options_file_is_judged_whole_or_damaged() {
        let file = options_file(7, &[b"ab", b"cde"]);
        fn judge(len: Option<u32>, worked: bool, block: &[u8]) -> PiecesFile<'_> {
            judge_pieces(len, worked, block, OPTIONS, &[2, 3])
        }
        let mut stale = file.clone();
        stale.resize(0x40, 0xEE);
        let all = Some(file.len() as u32);
        assert_eq!(judge(None, false, &stale), PiecesFile::Absent);
        assert_eq!(
            judge(all, true, &stale),
            PiecesFile::Whole(vec![&b"ab"[..], &b"cde"[..]])
        );
        // Cut: the bytes after the cut are the buffer's, not the file's.
        for cut in [0, 5, HEAD_LEN, file.len() - 1] {
            assert!(matches!(
                judge(Some(cut as u32), true, &stale),
                PiecesFile::Damaged(_)
            ));
        }
        assert!(matches!(judge(all, false, &stale), PiecesFile::Damaged(_)));
        let mut wrong = stale.clone();
        wrong[0] = b'X';
        assert!(matches!(judge(all, true, &wrong), PiecesFile::Damaged(_)));
        let mut unended = stale.clone();
        unended[file.len() - 1] = 0;
        assert!(matches!(judge(all, true, &unended), PiecesFile::Damaged(_)));
    }
}
