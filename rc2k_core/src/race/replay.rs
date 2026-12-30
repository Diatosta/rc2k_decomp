//! The replay file's rules: when a replay is recorded, frames in blocks of 100, the blocks'
//! places in the index, chunks packed by runs when smaller, and the header's sealed part. Also
//! the race settings in the replay's car header.

/// The frames a block holds.
pub(crate) const BLOCK_FRAMES: u32 = 100;
/// A frame's bytes (smaller pieces are put in without counting).
pub const FRAME_BYTES: u32 = 0x10;
/// The blocks the first format's index holds.
pub const MOST_BLOCKS: u32 = 0x708;
/// The free room (KB) a replay needs on the disc.
pub(crate) const NEEDED_KB: u32 = 0x7800;
/// The header's first dword, "REPL".
pub(crate) const HEADER_MAGIC: u32 = 0x4C50_4552;
/// The header's version.
pub(crate) const HEADER_VERSION: u32 = 0x50400;
/// The header's version of a replay with the extra tape (the inputs of cars 2 and 3 after
/// each block's frame, `drive::replay_frames::EXTRA_TAPE_BYTES`): written only for a race of
/// more than two players, so every earlier replay and every one- or two-player replay keeps
/// `HEADER_VERSION`, and a build that does not know the tape refuses the file as it refuses
/// any other version.
pub const HEADER_VERSION_EXTRA_TAPE: u32 = 0x50401;

/// The header's version for a replay with or without the extra tape.
pub(crate) fn header_version(extra_tape: bool) -> u32 {
    if extra_tape {
        HEADER_VERSION_EXTRA_TAPE
    } else {
        HEADER_VERSION
    }
}

/// Whether a header's version is one this program reads, and whether the replay has the
/// extra tape.
pub fn read_version(version: u32) -> Option<bool> {
    match version {
        HEADER_VERSION => Some(false),
        HEADER_VERSION_EXTRA_TAPE => Some(true),
        v if crate::race::replay_v2::is_own_version(v) => Some(true),
        _ => None,
    }
}

/// The header's name, "tmpreplay" with its NUL, as three dwords.
pub const HEADER_NAME: [u32; 3] = [0x7270_6D74, 0x616C_7065, 0x79];
/// The index's first dword, "RCIB".
pub const INDEX_MAGIC: u32 = 0x4249_4352;
/// The sealed part's version byte.
pub const SEAL_VERSION: u8 = 6;
/// The sealed part's key, "halfmoon".
pub const SEAL_KEY: [u32; 2] = [0x666C_6168, 0x6E6F_6F6D];

/// Whether replays are recorded: the settings file does not turn them off (`noreplay`) and the
/// race's own switch (`no_replay`) is not set. A network race records too.
pub fn replays_on(file_no_replay: bool, race_no_replay: bool) -> bool {
    !file_no_replay && !race_no_replay
}

/// Whether the disc has room for a replay (KB free, unsigned).
pub fn room_for_replay(free_kb: u32) -> bool {
    free_kb >= NEEDED_KB
}

/// What a piece put into the block does: whether it counts as a frame and whether the block
/// is then full.
pub fn frame_added(bytes: u32, in_block: u32) -> (u32, bool) {
    let n = if bytes == FRAME_BYTES {
        in_block.wrapping_add(1)
    } else {
        in_block
    };
    (n, n >= BLOCK_FRAMES)
}

/// Whether `dwords` more fit in the block at `cursor` (bytes from its start; `room` its size).
pub fn fits(cursor: u32, dwords: u32, room: u32) -> bool {
    cursor <= room && dwords <= (room - cursor) / 4
}

/// A block written: the size taken in the file (a packed one's negated) and whether the
/// index is then full.
pub fn block_written(written: u32, block: u32, most: u32) -> (u32, bool) {
    let size = if (written as i32) < 0 {
        written.wrapping_neg()
    } else {
        written
    };
    (size, block + 1 == most)
}

/// The last block's frame count at the close: 100, or for the last block the frames modulo
/// 100 plus one; with the two leftover values (the second only for the last block).
pub fn closing_frames(last_block: u32, blocks: u32, frames: u32) -> (u32, u32, Option<u32>) {
    let next = last_block.wrapping_add(1);
    if next == blocks {
        let rest = frames % BLOCK_FRAMES;
        (rest + 1, frames / BLOCK_FRAMES, Some(rest))
    } else {
        (BLOCK_FRAMES, next, None)
    }
}

/// How a chunk is written: packed size rounded up to a dword, used when below the plain size.
pub fn packed_size(packed: u32, plain: u32) -> Option<u32> {
    let rounded = packed.wrapping_add(3) & !3;
    (rounded < plain).then_some(rounded)
}

/// The sealed part's checksum: its dwords from the second on, each added then the sum
/// turned left by 5.
pub fn seal_checksum(dwords: &[u32]) -> u32 {
    dwords
        .iter()
        .fold(0u32, |sum, &d| sum.wrapping_add(d).rotate_left(5))
}

/// A block's cipher input: its two dwords xored with the block sealed before (0, 0 first).
pub fn chained(block: [u32; 2], before: [u32; 2]) -> [u32; 2] {
    [block[0] ^ before[0], block[1] ^ before[1]]
}

/// Where the sealed part keeps its version byte, the front end's chosen stage and the way it is
/// driven (bytes of the part).
pub const SEALED_VERSION_AT: usize = 4;
pub const SEALED_STAGE_AT: usize = 0x33;
pub const SEALED_DIRECTION_AT: usize = 0x34;

/// The sealed part opened: each block of two dwords opened by `open` (the cipher run backwards
/// with the part's key) and xored with the sealed block before it (0, 0 first), undoing
/// `chained`.
pub fn opened(sealed: &[u32; 64], mut open: impl FnMut([u32; 2]) -> [u32; 2]) -> [u32; 64] {
    let mut plain = [0u32; 64];
    let mut before = [0u32; 2];
    for (&block, to) in sealed
        .as_chunks::<2>()
        .0
        .iter()
        .zip(plain.as_chunks_mut::<2>().0)
    {
        *to = chained(open(block), before);
        before = block;
    }
    plain
}

/// The stage the front end had chosen and the way it was to be driven (0 forward, 1 reverse), as
/// the sealed part keeps them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SealedChoice {
    pub stage: u8,
    pub direction: u8,
}

/// The choice an opened sealed part keeps; none when it is not one the game sealed: its
/// checksum or its version differs, or the way is neither forward nor reverse.
pub fn sealed_choice(plain: &[u32; 64]) -> Option<SealedChoice> {
    let byte = |at: usize| plain[at / 4].to_le_bytes()[at % 4];
    let choice = SealedChoice {
        stage: byte(SEALED_STAGE_AT),
        direction: byte(SEALED_DIRECTION_AT),
    };
    (plain[0] == seal_checksum(&plain[1..])
        && byte(SEALED_VERSION_AT) == SEAL_VERSION
        && choice.direction <= 1)
        .then_some(choice)
}

/// Where the opened sealed part keeps the player's name, and its room.
const SEALED_PLAYER: std::ops::Range<usize> = 0xD..0x2D;

/// The player's name an opened sealed part keeps, up to its end mark; empty when it is not one
/// the game sealed.
pub fn sealed_player(plain: &[u32; 64]) -> Vec<u8> {
    if sealed_choice(plain).is_none() {
        return Vec::new();
    }
    SEALED_PLAYER
        .map(|at| plain[at / 4].to_le_bytes()[at % 4])
        .take_while(|&b| b != 0)
        .collect()
}

/// Which way a replay's stage is driven (0 forward, 1 reverse; the race's `direction`, before a
/// stage's own turn): the way the file records (a file written since it was kept), else the way
/// of the front end's choice its sealed part keeps when that choice is the stage the replay was
/// driven on (`header_stage`). A network race's stage is the host's: a player who joined had
/// chosen some other stage, whose way says nothing of this one. Refused with the reason when the
/// way is not known.
pub fn replay_direction(
    recorded: Option<u32>,
    sealed: Option<SealedChoice>,
    header_stage: u32,
) -> Result<u32, &'static str> {
    match (recorded, sealed) {
        (Some(direction @ 0..=1), _) => Ok(direction),
        (Some(_), _) => Err(
            "This replay records a way of driving its stage that is neither forward nor reverse.",
        ),
        (None, Some(choice)) if u32::from(choice.stage) == header_stage & 0xFF => {
            Ok(u32::from(choice.direction))
        }
        (None, Some(_)) => Err(
            "This replay does not say which way its stage was driven (a network race's, recorded before the way was kept).",
        ),
        (None, None) => Err(
            "This replay does not say which way its stage was driven: its sealed header is damaged.",
        ),
    }
}

/// A race setting the replay's car header keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// The arcade's noise seed.
    Seed,
    /// The arcade's start place.
    StartPlace,
    /// The arcade's cars.
    ArcadeCars,
    /// The stage number.
    Stage,
    /// The game mode.
    Mode,
    /// The players.
    Players,
    /// The race's cars.
    Cars,
    /// Car n's kind (read back also into the race's car kinds).
    Kind(u32),
    /// Player n's game-over flag.
    GameOver(u32),
}

impl Setting {
    /// Its place in the car header.
    pub fn offset(self) -> u32 {
        match self {
            Setting::Stage => 0,
            Setting::Mode => 4,
            Setting::Players => 8,
            Setting::Cars => 0xC,
            Setting::Kind(n) => 0x10 + 4 * n,
            Setting::StartPlace => 0x2C,
            Setting::ArcadeCars => 0x30,
            Setting::Seed => 0x34,
            Setting::GameOver(n) => 0x38 + 4 * n,
        }
    }
}

/// The settings the header records and reads back, in order.
pub const HEADER_SETTINGS: [Setting; 13] = [
    Setting::Seed,
    Setting::StartPlace,
    Setting::ArcadeCars,
    Setting::Stage,
    Setting::Mode,
    Setting::Players,
    Setting::Cars,
    Setting::Kind(0),
    Setting::Kind(1),
    Setting::Kind(2),
    Setting::Kind(3),
    Setting::GameOver(0),
    Setting::GameOver(1),
];

/// What the viewed replay's random numbers start from (which roadside objects light up, the
/// camera cuts, the mud, the particles): the header's seed mixed with a constant so that a header
/// without one (0) still gives a state the generator runs from. The same replay, the same numbers.
pub fn viewing_seed(header_seed: u32) -> u32 {
    const SALT: u32 = 0x5EED_0001;
    match header_seed ^ SALT {
        0 => SALT,
        seed => seed,
    }
}

/// The settings logged when a header is read (all but the seed), in order.
pub fn read_logged() -> &'static [Setting] {
    &HEADER_SETTINGS[1..]
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN_PACKED_LEN: usize = 6107;
    const PLAIN_PACKED_HASH: u64 = 13_287_960_318_591_659_994;

    /// A sealed part made of `bytes` (version, stage, way set) with its checksum.
    fn plain_part(stage: u8, direction: u8) -> [u32; 64] {
        let mut bytes = [0u8; 0x100];
        bytes[SEALED_VERSION_AT] = SEAL_VERSION;
        bytes[SEALED_STAGE_AT] = stage;
        bytes[SEALED_DIRECTION_AT] = direction;
        bytes[0x40] = 9;
        let mut plain: [u32; 64] = std::array::from_fn(|n| {
            u32::from_le_bytes(bytes[4 * n..4 * n + 4].try_into().unwrap())
        });
        plain[0] = seal_checksum(&plain[1..]);
        plain
    }

    #[test]
    fn an_opened_sealed_part_is_the_plain_one() {
        let plain = plain_part(22, 1);
        // A stand-in cipher: any block function with its inverse.
        let seal = |b: [u32; 2]| [b[1].rotate_left(3) ^ 0x5A5A, b[0].wrapping_add(7)];
        let open = |b: [u32; 2]| [b[1].wrapping_sub(7), (b[0] ^ 0x5A5A).rotate_right(3)];
        let mut sealed = [0u32; 64];
        let mut before = [0u32; 2];
        for n in 0..32 {
            let block = seal(chained([plain[2 * n], plain[2 * n + 1]], before));
            sealed[2 * n..2 * n + 2].copy_from_slice(&block);
            before = block;
        }
        assert_eq!(opened(&sealed, open), plain);
        // A name goes up to its end mark; a part that is not the game's names nobody.
        let mut named = plain;
        named[3] |= u32::from(b'A') << 8 | u32::from(b'n') << 16;
        assert!(sealed_player(&named).is_empty());
        named[0] = seal_checksum(&named[1..]);
        assert_eq!(sealed_player(&named), b"An");
        assert_eq!(
            sealed_choice(&plain),
            Some(SealedChoice {
                stage: 22,
                direction: 1
            })
        );
    }

    #[test]
    fn a_sealed_choice_is_refused_when_damaged() {
        let mut bad_sum = plain_part(5, 0);
        bad_sum[0] ^= 1;
        assert_eq!(sealed_choice(&bad_sum), None);
        assert_eq!(sealed_choice(&plain_part(5, 2)), None);
        let mut old_version = plain_part(5, 0);
        old_version[1] ^= 1;
        old_version[0] = seal_checksum(&old_version[1..]);
        assert_eq!(sealed_choice(&old_version), None);
    }

    #[test]
    fn a_replays_way_is_the_recorded_one_else_the_sealed_choice_of_its_stage() {
        let choice = |stage, direction| Some(SealedChoice { stage, direction });
        assert_eq!(replay_direction(Some(1), choice(3, 0), 3), Ok(1));
        assert_eq!(replay_direction(Some(0), None, 3), Ok(0));
        assert!(replay_direction(Some(2), None, 3).is_err());
        assert_eq!(replay_direction(None, choice(22, 1), 22), Ok(1));
        assert_eq!(replay_direction(None, choice(22, 0), 22), Ok(0));
        // The stage is compared by its byte, as the sealed part keeps it.
        assert_eq!(replay_direction(None, choice(4, 1), 0x104), Ok(1));
        // A network race's joiner had chosen another stage.
        assert!(replay_direction(None, choice(7, 0), 22).is_err());
        assert!(replay_direction(None, None, 22).is_err());
    }

    #[test]
    fn a_viewing_seed_follows_the_header_and_is_never_zero() {
        assert_eq!(viewing_seed(7), viewing_seed(7));
        assert_ne!(viewing_seed(7), viewing_seed(8));
        assert_ne!(viewing_seed(0), 0);
        assert_ne!(viewing_seed(0x5EED_0001), 0);
    }

    #[test]
    fn recording() {
        assert!(replays_on(false, false));
        assert!(!replays_on(true, false) && !replays_on(false, true));
        assert!(room_for_replay(0x7800) && !room_for_replay(0x77FF));
        assert_eq!(frame_added(0x10, 98), (99, false));
        assert_eq!(frame_added(0x10, 99), (100, true));
        assert_eq!(frame_added(8, 99), (99, false));
        assert!(fits(0x2800, 4, 0x2810) && !fits(0x2800, 5, 0x2810) && !fits(0x2814, 0, 0x2810));
        assert_eq!(
            block_written((-0x100i32) as u32, 3, MOST_BLOCKS),
            (0x100, false)
        );
        assert_eq!(
            block_written(0x2810, MOST_BLOCKS - 1, MOST_BLOCKS),
            (0x2810, true)
        );
        assert_eq!(closing_frames(4, 5, 437), (38, 4, Some(37)));
        assert_eq!(closing_frames(2, 5, 437), (100, 3, None));
        assert_eq!(packed_size(0x101, 0x2810), Some(0x104));
        assert_eq!(packed_size(0x280E, 0x2810), None);
    }

    #[test]
    fn versions() {
        assert_eq!(header_version(false), 0x50400);
        assert_eq!(header_version(true), 0x50401);
        assert_eq!(read_version(0x50400), Some(false));
        assert_eq!(read_version(0x50401), Some(true));
        assert_eq!(read_version(0x50402), None);
        assert_eq!(read_version(0), None);
    }

    /// A block's bytes as a recording of cars `0..cars` fills them: the frame, and with the extra
    /// tape the inputs of cars 2 and 3 after it.
    fn block(extra_tape: bool) -> Vec<u8> {
        use crate::drive::replay_frames::{EXTRA_TAPE_DWORDS, ReplayFrame};
        let mut frame = ReplayFrame::new();
        let mut x = 0x1234_5678u32;
        let mut next = move || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // Runs and noise, as a packed block has them.
            if x >> 28 < 6 { 0 } else { x >> 8 }
        };
        frame.cars.iter_mut().flatten().for_each(|d| *d = next());
        frame.tape.fill_with(&mut next);
        let mut bytes = frame.to_bytes();
        if extra_tape {
            bytes.extend((0..EXTRA_TAPE_DWORDS).flat_map(|_| next().to_le_bytes()));
        }
        bytes
    }

    use crate::checksum::fnv1a as fnv;

    /// The block of a one- or two-player race is what it was; a block with the extra tape is the
    /// same bytes and the tape after them, and both pack and unpack whole.
    #[test]
    fn blocks_with_and_without_the_extra_tape() {
        use crate::drive::replay_frames::{EXTENDED_FRAME_BYTES, FRAME_BYTES, block_bytes};
        let plain = block(false);
        let extended = block(true);
        assert_eq!(
            (plain.len(), extended.len()),
            (FRAME_BYTES, EXTENDED_FRAME_BYTES)
        );
        assert_eq!(plain.len(), block_bytes(false));
        assert_eq!(extended.len(), block_bytes(true));
        assert_eq!(extended[..FRAME_BYTES], plain[..]);
        // The old file's block packs to the bytes it always did (frozen).
        let packed = crate::race::seal::pack_runs(&plain);
        assert_eq!(
            (packed.len(), fnv(&packed)),
            (PLAIN_PACKED_LEN, PLAIN_PACKED_HASH)
        );
        for bytes in [&plain, &extended] {
            let packed = crate::race::seal::pack_runs(bytes);
            let mut out = vec![0u8; bytes.len()];
            let written =
                crate::drive::rle::unpack_rle(&packed[..], |at, b| out[at as usize] = b).unwrap();
            assert_eq!(written as usize, bytes.len());
            assert_eq!(&out, bytes);
            assert!(packed_size(packed.len() as u32, bytes.len() as u32).is_some());
        }
    }

    #[test]
    fn sealing() {
        assert_eq!(seal_checksum(&[1]), 1 << 5);
        assert_eq!(seal_checksum(&[1, 1]), ((1u32 << 5) + 1) << 5);
        assert_eq!(seal_checksum(&[0x8000_0000]), 0x10);
        assert_eq!(chained([1, 2], [3, 3]), [2, 1]);
        assert_eq!(&SEAL_KEY.map(u32::to_le_bytes).concat(), b"halfmoon");
        assert_eq!(
            &HEADER_NAME.map(u32::to_le_bytes).concat()[..10],
            b"tmpreplay\0"
        );
    }

    #[test]
    fn car_header() {
        let offsets: Vec<u32> = HEADER_SETTINGS.iter().map(|s| s.offset()).collect();
        assert_eq!(
            offsets,
            [
                0x34, 0x2C, 0x30, 0, 4, 8, 0xC, 0x10, 0x14, 0x18, 0x1C, 0x38, 0x3C
            ]
        );
        assert_eq!(read_logged().len(), 12);
        assert_eq!(read_logged()[0], Setting::StartPlace);
    }
}
