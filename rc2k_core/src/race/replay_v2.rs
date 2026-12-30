//! The replay format of this project (version 2), beside the first format's: up to eight cars, every
//! one of them recorded. A file is
//!
//! - the first format's `HEADER_LEN` (0x430) header with its own magic ("RC2R") and version
//!   (`VERSION`), the same settings, sealed part and physics switches; its dword at `EXT_LEN_AT`
//!   (a place the first format leaves zero) says how long the extension is;
//! - the extension at 0x430: sections of (tag, length, bytes), each padded to a dword, so that a
//!   later version can add sections and an older reader skips what it does not know: `CARS`
//!   (the cars: model, kind, how recorded, name), `BLKS` (the layout of a block), `NEXT` (what
//!   playback of sound for more than two cars and of a split screen will need), and, only for a
//!   race made with mods, `MODS` (each mod in force: `rc2k_core::mods::record`) and, when it was a
//!   rally a mod adds, `RALY` (its content id). A race made with a
//!   mod that changes how the game plays has the version `VERSION_MODDED`, so a program that
//!   does not know mods refuses it; a race made with no mod is written as it always was;
//! - the blocks, one second each, as in the first format's file: the first format's block of
//!   `EXTENDED_FRAME_BYTES` (cars 0 .. 3 as their state at the second's start, the loose parts, the
//!   computer driver's state, and the inputs of cars 0 .. 3 for the second's hundred steps), then
//!   the **tail** (`TAIL_BYTES`): the state of cars 4 .. 7 at the second's start, their inputs,
//!   and the **states**: for the cars not driven on the machine that recorded (a network game's
//!   other players and bots, which that machine saw glided to the host's places) their
//!   motion at each of the second's steps, as that machine showed it;
//! - the index at the file's end, as the first format's (`RCIB`), with room for `BASE_BLOCKS` blocks
//!   (90 minutes); a replay of more blocks has an index of exactly its blocks followed by the
//!   trailer (`LONG_TAG`: its block count, then the tag), so a replay is as long as the disk and
//!   the 31-bit places of the blocks allow, and a file of up to `BASE_BLOCKS` blocks is as it always was.
//!
//! The blocks are packed by runs and indexed as the first format's are, so the viewer's cutting,
//! pasting and camera editing work on them unchanged.

use crate::drive::replay_frames::TENTHS;
use crate::drive::teleport::{TeleportTo, lands_on_step, place_units};
use crate::mods::id::ContentId;
use crate::mods::rally::ArcadeLevel;
use crate::mods::record::{self, ModRecord};
use crate::programs::race_setup::PlayRecord;
use crate::programs::record::ProgramRecord;
use crate::race::checkpoints::MOST_CHECKS;
use crate::race::layouts;
use crate::race::lights::PlayerCars;
use crate::race::replay::HEADER_MAGIC;

/// The header's first dword of a replay of this format, "RC2R".
pub const MAGIC: u32 = 0x5232_4352;
/// The header's version (the first format's are 0x50400 and 0x50401).
pub const VERSION: u32 = 0x0002_0000;
/// The header's version of a replay made with a mod that changes how the game plays: a program that
/// does not know mods refuses the file instead of playing it with the wrong content.
pub const VERSION_MODDED: u32 = 0x0002_0001;
/// The header's version of a replay of a race played by rules the original game does not have
/// (ghost mode, other opponents), with or without mods: a program that does not know the rules
/// refuses the file instead of playing another race.
pub const VERSION_RULES: u32 = 0x0002_0002;

/// Whether `version` is one of this format's.
pub fn is_own_version(version: u32) -> bool {
    version == VERSION || version == VERSION_MODDED || version == VERSION_RULES
}
/// Where the header keeps its magic.
pub const MAGIC_AT: usize = 0;
/// Where the header keeps its version.
pub const VERSION_AT: usize = 8;
/// Where the header keeps the date the replay was made (packed local time).
pub const DATE_AT: usize = 0xC;
/// Where the header keeps the replay's name.
pub const NAME_AT: usize = 0x10;
/// Where the header keeps the cars' header (`viewer_flow::CAR_HEADER_LEN` bytes of the race's
/// settings, the sealed part and the physics switches).
pub const CARS_AT: usize = 0x30;
/// Where the header keeps the extension's length (the first format's header has zero there).
pub const EXT_LEN_AT: usize = 0x1B0;
/// The header's bytes before the extension.
pub const HEADER_LEN: usize = 0x430;
/// The most cars a replay holds.
pub const MAX_CARS: usize = 8;
/// The cars the first format's block holds the state of.
pub const HEAD_CARS: usize = 4;
/// The cars whose state the tail holds (4 .. 7).
pub const TAIL_CARS: usize = MAX_CARS - HEAD_CARS;
/// Steps in a block.
pub const STEPS: usize = 100;
/// The blocks the own format's usual index has room for: 90 minutes (the first format's holds 1800,
/// 30 minutes). A replay of more has the long index.
pub const BASE_BLOCKS: u32 = 5400;
/// The most blocks a replay holds (about 290 hours): far past what the file's 31-bit places allow;
/// a count past it in a file is damage.
pub const MOST_BLOCKS: u32 = 1 << 20;
/// The own format's usual index at a file's end: the first format's four head dwords and a (place,
/// size) pair for each of `BASE_BLOCKS` blocks.
pub const OWN_INDEX_LEN: usize = 16 + 8 * BASE_BLOCKS as usize;
/// The tag a replay of more than `BASE_BLOCKS` blocks ends with ("RCLN"), after the dword with its
/// block count.
pub const LONG_TAG: u32 = u32::from_le_bytes(*b"RCLN");
/// The trailer's bytes: the block count and `LONG_TAG`.
pub const TRAILER_LEN: usize = 8;
/// The index's bytes before its (place, size) pairs: "RCIB", the seal, the block count and the frame
/// count.
pub const INDEX_HEAD_LEN: usize = 16;

/// The blocks a replay's tables grow by.
const GROW_STEP: usize = 1024;

/// The blocks the tables of a replay of `blocks` blocks have room for in memory (the index's, the
/// cameras', the undo's and the clipboard's): one past the blocks (a frame at the end reads its
/// marks there), at least `BASE_BLOCKS`, in steps so that a recording does not copy a table at every
/// block.
pub fn table_room(blocks: u32) -> usize {
    (blocks as usize + 1)
        .max(BASE_BLOCKS as usize)
        .next_multiple_of(GROW_STEP)
}

/// The most bytes a replay file has: the blocks' places are signed 32-bit (the viewer seeks to
/// them so), and so is the distance back from the end to the index.
pub const MOST_FILE_BYTES: u32 = i32::MAX as u32;

/// Whether a file whose blocks end at `offset`, `blocks` of them, still has room for one block
/// more: the most it takes (an unpacked one) and the index after it.
pub fn room_after(offset: u32, blocks: u32) -> bool {
    let most_next = BLOCK_BYTES as u64;
    u64::from(offset) + most_next + own_index_len(blocks + 1) as u64 <= u64::from(MOST_FILE_BYTES)
}

/// The bytes of the own format's index of a replay of `blocks` blocks, trailer included.
pub fn own_index_len(blocks: u32) -> usize {
    if blocks <= BASE_BLOCKS {
        OWN_INDEX_LEN
    } else {
        INDEX_HEAD_LEN + 8 * blocks as usize + TRAILER_LEN
    }
}

/// Where the own format's index begins in the file `data` and how many blocks its pairs have room
/// for: the usual index's place, or the long one's when the file ends with the trailer. None when
/// the file is too short for it, or the trailer says a count that is not a long replay's.
pub fn own_index_place(data: &[u8]) -> Option<(usize, usize)> {
    let end = data.len().checked_sub(4)?;
    if dword_at(data, end)? == LONG_TAG {
        let blocks = dword_at(data, end.checked_sub(4)?)?;
        if blocks <= BASE_BLOCKS || blocks > MOST_BLOCKS {
            return None;
        }
        let blocks = blocks as usize;
        Some((
            data.len()
                .checked_sub(INDEX_HEAD_LEN + 8 * blocks + TRAILER_LEN)?,
            blocks,
        ))
    } else {
        Some((data.len().checked_sub(OWN_INDEX_LEN)?, BASE_BLOCKS as usize))
    }
}

/// The blocks a replay's last eight bytes say its index is of, when they are the trailer: its index
/// then is `own_index_len(blocks)` bytes (the trailer the last of them).
pub fn trailer_blocks(last: [u8; TRAILER_LEN]) -> Option<u32> {
    let blocks = u32::from_le_bytes(last[..4].try_into().ok()?);
    let tag = u32::from_le_bytes(last[4..].try_into().ok()?);
    (tag == LONG_TAG && blocks > BASE_BLOCKS && blocks <= MOST_BLOCKS).then_some(blocks)
}

/// The own format's index of a replay of `blocks` blocks as the file holds it: the head, the pairs
/// of `places` (at least two dwords a block; those past the blocks are as given, zeros for a
/// replay of the usual index's room) and, for a long replay, the trailer.
pub fn own_index_bytes(head: [u32; 4], blocks: u32, places: &[u32]) -> Vec<u8> {
    let pairs = 2 * blocks.max(BASE_BLOCKS) as usize;
    let mut out = Vec::with_capacity(own_index_len(blocks));
    out.extend(head.iter().flat_map(|w| w.to_le_bytes()));
    out.extend(
        places
            .iter()
            .copied()
            .chain(std::iter::repeat(0))
            .take(pairs)
            .flat_map(u32::to_le_bytes),
    );
    if blocks > BASE_BLOCKS {
        out.extend(blocks.to_le_bytes());
        out.extend(LONG_TAG.to_le_bytes());
    }
    out
}

/// The words of a car's state in a block (the first 0x684 bytes of its record).
pub use crate::drive::replay_frames::CAR_DWORDS;

/// The tail's first part: the state of cars 4 .. 7.
pub(crate) const TAIL_KEY_BYTES: usize = TAIL_CARS * CAR_DWORDS * 4;
/// The tail's second part: the inputs of cars 4 .. 7, 8 bytes a car and step.
pub(crate) const TAIL_TAPE_BYTES: usize = STEPS * TAIL_CARS * 8;
/// Where the states begin in the tail: their length (a dword), then their bytes.
pub(crate) const STATES_AT: usize = TAIL_KEY_BYTES + TAIL_TAPE_BYTES;
/// The most bytes the states of one block take; a second that needs more is held at its last
/// step that fits (the file's size stays bounded).
pub(crate) const STATES_CAP: usize = 42_000;
/// The tail's bytes.
pub(crate) const TAIL_BYTES: usize = STATES_AT + 4 + STATES_CAP;
/// The dwords of the tail.
pub const TAIL_DWORDS: usize = TAIL_BYTES / 4;
/// A block's bytes once unpacked.
pub const BLOCK_BYTES: usize = crate::drive::replay_frames::EXTENDED_FRAME_BYTES + TAIL_BYTES;
const _: () = assert!(TAIL_BYTES.is_multiple_of(4));

#[cfg(test)]
/// Whether a header's first dword is this format's.
pub(crate) fn is_magic(word: u32) -> bool {
    word == MAGIC
}

/// Whether a header's first dword is one of the two formats' (the first format's or this one).
pub(crate) fn is_replay_magic(word: u32) -> bool {
    word == HEADER_MAGIC || word == MAGIC
}

// ---- the state a recorded car keeps at each step ----

/// The dwords of a car's state (as the 0x684 bytes of a block keep them: file offset / 4) that
/// are recorded at each step for a car this machine did not drive: its place, orientation and
/// motion, the wheels' and the steering's turn, and the engine's and the sound's speeds.
pub const STATE_AT: [usize; STATE_WORDS] = {
    let mut at = [0usize; STATE_WORDS];
    let runs: [(usize, usize); 12] = [
        (0x134 / 4, 3), // position
        (0xB4 / 4, 16), // orientation (4 x 4)
        (0x198 / 4, 3), // velocity
        (0x1A4 / 4, 3), // velocity along the car
        (0x1C4 / 4, 1), // speed
        (0x1D4 / 4, 1), // gear
        (0x1D8 / 4, 1), // engine revs
        (0x1E4 / 4, 1), // revs the sound follows
        (0x1F8 / 4, 2), // the driven wheels' turn
        (0x288 / 4, 4), // slip and the sound's levels
        (0x64C / 4, 2), // steering angle, and as drawn
        (0x184 / 4, 3), // spin
    ];
    let (mut n, mut r) = (0, 0);
    while r < runs.len() {
        let mut k = 0;
        while k < runs[r].1 {
            at[n] = runs[r].0 + k;
            n += 1;
            k += 1;
        }
        r += 1;
    }
    at
};
/// The dwords recorded of a car at each step.
pub(crate) const STATE_WORDS: usize = 3 + 16 + 3 + 3 + 1 + 1 + 1 + 1 + 2 + 4 + 2 + 3;

/// What is recorded of a car at one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarState {
    pub words: [u32; STATE_WORDS],
}

impl CarState {
    /// The recorded words of a car's state in a block's layout.
    pub fn of(car: &[u32; CAR_DWORDS]) -> Self {
        CarState {
            words: STATE_AT.map(|at| car[at]),
        }
    }

    /// The state of the car standing where it is, as it is turned, its engine off.
    pub fn at_rest(&self) -> CarState {
        CarState {
            words: std::array::from_fn(|n| match KINDS[n] {
                Kind::Place | Kind::Pose => self.words[n],
                Kind::Motion => 0,
            }),
        }
    }

    /// The state with its motion (`motion`) and its orientation (`pose`) those of `before`; the
    /// place, the wheels' turn and the steering are always its own.
    pub(crate) fn holding(&self, before: &CarState, motion: bool, pose: bool) -> CarState {
        CarState {
            words: std::array::from_fn(|n| {
                let held = match KINDS[n] {
                    Kind::Place => false,
                    Kind::Pose => pose,
                    Kind::Motion => motion,
                };
                if held { before.words[n] } else { self.words[n] }
            }),
        }
    }

    /// The words put into a car's state in a block's layout.
    pub fn put(&self, car: &mut [u32; CAR_DWORDS]) {
        for (&at, &w) in STATE_AT.iter().zip(&self.words) {
            car[at] = w;
        }
    }
}

/// What a block records of the cars driven elsewhere: for each step, the state of each car in
/// the block's mask.
pub type Tick = [Option<CarState>; MAX_CARS];

/// What a recorded word says of the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Where the car is, how far its wheels have turned and how they are steered.
    Place,
    /// How the car is turned.
    Pose,
    /// How it moves, and what its engine does.
    Motion,
}

/// The kind of each recorded word, in `STATE_AT`'s order.
const KINDS: [Kind; STATE_WORDS] = {
    use Kind::{Motion, Place, Pose};
    let runs: [(Kind, usize); 7] = [
        (Place, 3),   // position
        (Pose, 16),   // orientation
        (Motion, 10), // velocities, speed, gear, revs
        (Place, 2),   // the driven wheels' turn
        (Motion, 4),  // slip and the sound's levels
        (Place, 2),   // steering angle, and as drawn
        (Motion, 3),  // spin
    ];
    let mut out = [Motion; STATE_WORDS];
    let (mut n, mut r) = (0, 0);
    while r < runs.len() {
        let mut k = 0;
        while k < runs[r].1 {
            out[n] = runs[r].0;
            n += 1;
            k += 1;
        }
        r += 1;
    }
    assert!(n == STATE_WORDS);
    out
};

/// How a recorded word is coded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Code {
    /// A float, kept to its sign, exponent and 13 bits of its mantissa; the difference to the step
    /// before.
    Float,
    /// A whole number; the difference to the step before.
    Step,
    /// A whole number that moves steadily (a place, a wheel's turn); the difference to what the
    /// two steps before predict (the step before plus the change that step made).
    Steady,
}

/// The code of each recorded word, in `STATE_AT`'s order.
const CODES: [Code; STATE_WORDS] = {
    use Code::{Float, Steady, Step};
    let runs: [(Code, usize); 12] = [
        (Steady, 3), // position
        (Float, 16), // orientation
        (Float, 3),  // velocity
        (Float, 3),  // velocity along the car
        (Float, 1),  // speed
        (Step, 1),   // gear
        (Float, 1),  // engine revs
        (Step, 1),   // the revs the sound follows
        (Steady, 2), // the driven wheels' turn
        (Float, 4),  // slip and the sound's levels
        (Step, 2),   // steering angle, and as drawn
        (Float, 3),  // spin
    ];
    let mut out = [Float; STATE_WORDS];
    let (mut n, mut r) = (0, 0);
    while r < runs.len() {
        let mut k = 0;
        while k < runs[r].1 {
            out[n] = runs[r].0;
            n += 1;
            k += 1;
        }
        r += 1;
    }
    out
};

/// The low bits of a float's mantissa that are not kept (a car's orientation to 1 in 8000).
const FLOAT_DROPPED: u32 = 10;

/// A word in the domain the differences are taken in.
fn coded(code: Code, w: u32) -> u32 {
    match code {
        Code::Float => w.wrapping_add(1 << (FLOAT_DROPPED - 1)) >> FLOAT_DROPPED,
        Code::Step | Code::Steady => w,
    }
}

/// The word a coded value is.
fn uncoded(code: Code, c: u32) -> u32 {
    match code {
        Code::Float => c << FLOAT_DROPPED,
        Code::Step | Code::Steady => c,
    }
}

impl CarState {
    #[cfg(test)]
    /// The state as a recorded one reads back: the floats kept to their coded bits.
    pub(crate) fn as_recorded(&self) -> CarState {
        CarState {
            words: std::array::from_fn(|n| uncoded(CODES[n], coded(CODES[n], self.words[n]))),
        }
    }
}

fn put_varint(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_varint(bytes: &[u8], at: &mut usize) -> Option<u32> {
    let mut v = 0u32;
    for shift in (0..35).step_by(7) {
        let b = *bytes.get(*at)?;
        *at += 1;
        v |= u32::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn zigzag(d: i32) -> u32 {
    ((d << 1) ^ (d >> 31)) as u32
}

fn unzigzag(z: u32) -> i32 {
    ((z >> 1) as i32) ^ -((z & 1) as i32)
}

/// What the difference of a word is taken from: the word at the step before and at the one
/// before that, in the coded domain.
#[derive(Clone, Copy)]
struct History {
    last: [u32; STATE_WORDS],
    before: [u32; STATE_WORDS],
}

impl History {
    fn of(state: &CarState) -> Self {
        let last = std::array::from_fn(|n| coded(CODES[n], state.words[n]));
        History { last, before: last }
    }

    fn predicted(&self, n: usize) -> u32 {
        match CODES[n] {
            Code::Steady => self.last[n]
                .wrapping_add(self.last[n])
                .wrapping_sub(self.before[n]),
            _ => self.last[n],
        }
    }

    fn push(&mut self, coded: [u32; STATE_WORDS]) {
        self.before = self.last;
        self.last = coded;
    }
}

/// The states of a block's steps for the cars in `mask` (bit n: car n), each word as the
/// difference to what the steps before give (`Code`; the first step's to the car's state at
/// the second's start, `bases`), the differences as varints. The steps from the first that does
/// not fit in `cap` bytes are left out. A car of the mask missing at a step keeps its last
/// state.
pub(crate) fn encode_states(
    bases: &[CarState; MAX_CARS],
    ticks: &[Tick],
    mask: u8,
    cap: usize,
) -> Vec<u8> {
    let mut out = vec![0u8];
    let mut history: [History; MAX_CARS] = std::array::from_fn(|c| History::of(&bases[c]));
    let mut done = 0u8;
    for tick in ticks.iter().take(STEPS) {
        let mark = out.len();
        let mut now = history;
        for car in (0..MAX_CARS).filter(|c| mask >> c & 1 == 1) {
            let h = &history[car];
            let state = tick[car];
            let target: [u32; STATE_WORDS] = match state {
                Some(s) => std::array::from_fn(|n| coded(CODES[n], s.words[n])),
                None => h.last,
            };
            for (n, &t) in target.iter().enumerate() {
                put_varint(&mut out, zigzag(t.wrapping_sub(h.predicted(n)) as i32));
            }
            now[car].push(target);
        }
        if out.len() > cap {
            out.truncate(mark);
            break;
        }
        history = now;
        done += 1;
    }
    out[0] = done;
    out
}

/// Whether the states of every step of `ticks` for the cars in `mask` fit in a block.
pub(crate) fn states_fit(bases: &[CarState; MAX_CARS], ticks: &[Tick], mask: u8) -> bool {
    let bytes = encode_states(bases, ticks, mask, STATES_CAP);
    usize::from(bytes[0]) == ticks.len().min(STEPS)
}

/// What `encode_states` made, back into the steps (the floats as recorded: `as_recorded`); none
/// for damaged bytes.
pub(crate) fn decode_states(
    bases: &[CarState; MAX_CARS],
    bytes: &[u8],
    mask: u8,
) -> Option<Vec<Tick>> {
    let steps = *bytes.first()? as usize;
    if steps > STEPS {
        return None;
    }
    let mut at = 1;
    let mut history: [History; MAX_CARS] = std::array::from_fn(|c| History::of(&bases[c]));
    let mut out = Vec::with_capacity(steps);
    for _ in 0..steps {
        let mut tick: Tick = [None; MAX_CARS];
        for car in (0..MAX_CARS).filter(|c| mask >> c & 1 == 1) {
            let h = &mut history[car];
            let mut coded_now = [0u32; STATE_WORDS];
            for (n, c) in coded_now.iter_mut().enumerate() {
                let d = unzigzag(get_varint(bytes, &mut at)?);
                *c = h.predicted(n).wrapping_add(d as u32);
            }
            h.push(coded_now);
            tick[car] = Some(CarState {
                words: std::array::from_fn(|n| uncoded(CODES[n], coded_now[n])),
            });
        }
        out.push(tick);
    }
    Some(out)
}

// ---- the tail ----

/// A block's tail: the state of cars 4 .. 7 at the second's start, their inputs at each step
/// (the two words a car's entry holds, as the first format's tape does), and the recorded states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail {
    pub keyframes: [[u32; CAR_DWORDS]; TAIL_CARS],
    /// `[step][car - 4]`: the keys word and the packed analogue words.
    pub tape: [[[u32; 2]; TAIL_CARS]; STEPS],
    pub states: Vec<Tick>,
}

impl Tail {
    pub fn new() -> Self {
        Tail {
            keyframes: [[0; CAR_DWORDS]; TAIL_CARS],
            tape: [[[0; 2]; TAIL_CARS]; STEPS],
            states: Vec::new(),
        }
    }

    /// The cars' states at the second's start: the head's four, then the tail's four.
    pub fn bases(&self, head: &[[u32; CAR_DWORDS]; HEAD_CARS]) -> [CarState; MAX_CARS] {
        std::array::from_fn(|c| {
            if c < HEAD_CARS {
                CarState::of(&head[c])
            } else {
                CarState::of(&self.keyframes[c - HEAD_CARS])
            }
        })
    }

    /// The tail's bytes (`TAIL_BYTES`).
    pub fn to_bytes(&self, head: &[[u32; CAR_DWORDS]; HEAD_CARS], mask: u8) -> Vec<u8> {
        let mut out = Vec::with_capacity(TAIL_BYTES);
        out.extend(
            self.keyframes
                .iter()
                .flatten()
                .flat_map(|d| d.to_le_bytes()),
        );
        out.extend(
            self.tape
                .iter()
                .flatten()
                .flatten()
                .flat_map(|d| d.to_le_bytes()),
        );
        let states = encode_states(&self.bases(head), &self.states, mask, STATES_CAP);
        out.extend((states.len() as u32).to_le_bytes());
        out.extend(&states);
        out.resize(TAIL_BYTES, 0);
        out
    }

    /// The tail from its bytes; none unless they are `TAIL_BYTES` with sound states.
    pub fn from_bytes(
        bytes: &[u8],
        head: &[[u32; CAR_DWORDS]; HEAD_CARS],
        mask: u8,
    ) -> Option<Self> {
        if bytes.len() != TAIL_BYTES {
            return None;
        }
        let dword = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4"));
        let mut tail = Tail::new();
        for (n, d) in tail.keyframes.iter_mut().flatten().enumerate() {
            *d = dword(4 * n);
        }
        for (n, d) in tail.tape.iter_mut().flatten().flatten().enumerate() {
            *d = dword(TAIL_KEY_BYTES + 4 * n);
        }
        let len = dword(STATES_AT) as usize;
        let states = bytes.get(STATES_AT + 4..STATES_AT + 4 + len.min(STATES_CAP))?;
        if len > STATES_CAP {
            return None;
        }
        tail.states = if mask == 0 || len == 0 {
            Vec::new()
        } else {
            decode_states(&tail.bases(head), states, mask)?
        };
        Some(tail)
    }
}

impl Default for Tail {
    fn default() -> Self {
        Self::new()
    }
}

// ---- the extension ----

/// The car's entry flags.
pub mod flag {
    /// A human player's car.
    pub const PLAYER: u32 = 1;
    /// A computer-driven car.
    pub const COMPUTER: u32 = 2;
    /// Driven on the machine that recorded (its inputs or its driver's state are in the file).
    pub const LOCAL: u32 = 4;
    /// Not driven there: the car's motion is recorded at each step (`Tail::states`).
    pub const STATES: u32 = 8;
    /// The car of the machine that recorded.
    pub const OWN: u32 = 16;
}

/// One car of the replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarEntry {
    /// The car model (0 .. 33): for a car a mod adds, the game's car it is made from.
    pub kind: u32,
    /// The car a mod adds that this is (`kind` is its model), kept in the `CARX` section; none for
    /// one of the game's cars.
    pub added: Option<ContentId>,
    pub flags: u32,
    /// The driver's name, at most `NAME_LEN` bytes.
    pub name: Vec<u8>,
}

/// A car's name in the file.
pub const NAME_LEN: usize = 0x20;
/// A car's entry in the file.
pub const ENTRY_LEN: usize = 0x30;

impl CarEntry {
    pub fn is_player(&self) -> bool {
        self.flags & flag::PLAYER != 0
    }

    pub(crate) fn is_recorded_by_states(&self) -> bool {
        self.flags & flag::STATES != 0
    }
}

/// The extension: the cars and what the layout of a block is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extension {
    pub cars: Vec<CarEntry>,
    /// The mods the race was made with, in their order (none: the game's own files): those it
    /// needed (`needed_only`), or in an older file every mod in force.
    pub mods: Vec<ModRecord>,
    /// Whether `mods` holds only the mods the race needed (`mods::race_uses::needed`): its files
    /// and settings decided the race. False for a file written before, whose `mods` holds every
    /// mod that was in force, used or not.
    pub needed_only: bool,
    /// The stage of a mod the race was driven on (`mod:stage`): the stage is the game's stage of
    /// the header with that stage's course in its place. None for a stage of the game.
    pub stage: Option<ContentId>,
    /// The rally of a mod the race was made in (none: a rally of the game's, or a stage chosen by
    /// itself).
    pub rally: Option<ContentId>,
    /// The course program that built the race's course (`PROG`): none for a stage's own files.
    pub program: Option<ProgramRecord>,
    /// The rivals a split's place was ranked against in the race (`RIVL`); none in a file
    /// written before it was kept.
    pub rivals: Option<Vec<Rival>>,
    /// The league table a split's time was compared against in the race (`LEAG`); none in a
    /// file written before it was kept.
    pub league: Option<LeagueTable>,
    /// What a program that started the race changed of its cars' play (`PLAY`): none for a race
    /// whose cars are the game's.
    pub play: Option<PlayRecord>,
    /// Which way the race's stage was driven (`DIRN`: 0 forward, 1 reverse, before a stage's own
    /// turn); none in a file written before it was kept.
    pub direction: Option<u32>,
    /// What an arcade race was set up with besides its header (`ARCD`): none for any other race,
    /// and in a file written before it was kept.
    pub arcade: Option<ArcadeRecord>,
    /// The cars teleported in the race, in their order (`TELE`): none in a race without one, and
    /// in a file written before teleports waited for a frame (whose viewer does not put cars).
    pub teleports: Vec<TeleportRecord>,
    /// The rules the race was played by that the original game does not have (`RULE`): none for
    /// a race played by the original's, and in a file written before there were any.
    pub rules: Option<RaceRules>,
    /// What each car's own run was, in a replay made of several (`RUNS`,
    /// `race::replays_together`); none in any other.
    pub runs: Vec<RunRecord>,
}

/// A car's run in a replay made of several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunRecord {
    /// The steps of the race its replay lasted: after them the car stands where it was.
    pub steps: u32,
    /// The number on its doors.
    pub race_number: u32,
}

impl RunRecord {
    /// The runs from their section's body: one for each of the `cars` cars; none for any other
    /// number.
    fn list_from_bytes(body: &[u8], cars: usize) -> Option<Vec<Self>> {
        let (runs, []) = body.as_chunks::<8>() else {
            return None;
        };
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("four bytes"));
        (runs.len() == cars).then(|| {
            runs.iter()
                .map(|run| RunRecord {
                    steps: word(&run[..4]),
                    race_number: word(&run[4..]),
                })
                .collect()
        })
    }
}

/// The rules of a race that the original game does not have: its opponents' settings and ghost
/// mode. A replay played by other rules plays another race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaceRules {
    /// How many different cars the computer drivers have, and which.
    pub opponents: crate::race::opponents::Rules,
    /// The race's cars pass through each other.
    pub ghost: bool,
}

/// The dwords of a `RULE` section: the opponents' two (`opponents::Rules::words`), ghost mode
/// (0 or 1).
const RULES_DWORDS: usize = 3;

impl RaceRules {
    /// Whether these are the original game's rules, which a replay does not keep.
    pub fn is_original(self) -> bool {
        self == RaceRules::default()
    }

    fn to_bytes(self) -> Vec<u8> {
        let [kinds, which] = self.opponents.words();
        [kinds, which, u32::from(self.ghost)]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    /// The rules from their section's body; none when it is damaged or names rules this
    /// program does not know.
    fn from_bytes(body: &[u8]) -> Option<Self> {
        if body.len() != 4 * RULES_DWORDS {
            return None;
        }
        let w = |k: usize| u32::from_le_bytes(body[4 * k..4 * k + 4].try_into().expect("4"));
        let ghost = match w(2) {
            0 => false,
            1 => true,
            _ => return None,
        };
        Some(Self {
            opponents: crate::race::opponents::Rules::from_words([w(0), w(1)])?,
            ghost,
        })
    }
}

/// A car teleported in the race: on the step of the car's clock `clock` (one
/// `drive::teleport::lands_on_step` takes), the car `car` was put at `to` before its controls
/// were read. The viewer puts it there on the same step, so the replay plays the race that was
/// driven; the frame after it holds the car where it was put.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeleportRecord {
    pub clock: u32,
    pub car: u32,
    pub to: TeleportTo,
}

// The places are whole numbers of bits in the file: a record compares by them.
impl Eq for TeleportRecord {}

/// The dwords of a teleport in the `TELE` section: the clock, the car, the kind (`TELE_CHECKPOINT`,
/// `TELE_PLACE`), then eight: the checkpoint and seven zeros, or the place's four `f64`.
const TELEPORT_DWORDS: usize = 11;
const TELE_CHECKPOINT: u32 = 0;
const TELE_PLACE: u32 = 1;

impl TeleportRecord {
    fn to_bytes(self) -> Vec<u8> {
        let mut out: Vec<u8> = [self.clock, self.car]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        match self.to {
            TeleportTo::Checkpoint(n) => {
                out.extend(TELE_CHECKPOINT.to_le_bytes());
                out.extend(n.to_le_bytes());
                out.resize(4 * TELEPORT_DWORDS, 0);
            }
            TeleportTo::Place(place) => {
                out.extend(TELE_PLACE.to_le_bytes());
                out.extend(place.iter().flat_map(|v| v.to_bits().to_le_bytes()));
            }
        }
        out
    }

    /// What of this record no recording of `cars` cars can hold, in words; none when the viewer can
    /// put the car as it says. (A checkpoint is checked against the line when the car is put: the
    /// course is not read yet.)
    fn problem(&self, cars: usize) -> Option<String> {
        let Self { clock, car, to } = *self;
        if car as usize >= cars {
            return Some(format!("a teleport of car {car} in a race of {cars}"));
        }
        // The clock is not held to the file's own blocks: a replay cut in the viewer keeps its
        // teleports' clocks, and one past its end is never met.
        if !lands_on_step(clock) || clock / TENTHS >= MOST_BLOCKS {
            return Some(format!(
                "a teleport on step {clock}, which no replay's teleport is on"
            ));
        }
        match to {
            TeleportTo::Checkpoint(at) if at >= MOST_CHECKS => {
                Some(format!("a teleport to checkpoint {at}, past any stage's"))
            }
            TeleportTo::Place([x, y, z, heading])
                if place_units([x, y, z]).is_none() || !heading.is_finite() =>
            {
                Some(format!(
                    "a teleport to {x}, {y}, {z}, heading {heading}: no place of a stage"
                ))
            }
            _ => None,
        }
    }

    /// The records of a `TELE` section's body; none when it is damaged.
    fn list_from_bytes(body: &[u8]) -> Option<Vec<Self>> {
        let (entries, rest) = body.as_chunks::<{ 4 * TELEPORT_DWORDS }>();
        if !rest.is_empty() {
            return None;
        }
        entries
            .iter()
            .map(|entry| {
                let w =
                    |k: usize| u32::from_le_bytes(entry[4 * k..4 * k + 4].try_into().expect("4"));
                let f = |k: usize| {
                    f64::from_bits(u64::from_le_bytes(
                        entry[4 * k..4 * k + 8].try_into().expect("8"),
                    ))
                };
                let to = match w(2) {
                    TELE_CHECKPOINT if (4..TELEPORT_DWORDS).all(|k| w(k) == 0) => {
                        TeleportTo::Checkpoint(w(3))
                    }
                    TELE_PLACE => TeleportTo::Place([f(3), f(5), f(7), f(9)]),
                    _ => return None,
                };
                Some(Self {
                    clock: w(0),
                    car: w(1),
                    to,
                })
            })
            .collect()
    }
}

/// What an arcade race reads at its set-up besides the replay's header: the game's level and
/// stage whose tables it reads, how far past the stage it reads the best place (a short level of
/// a mod), and what a mod's level sets of its rivals, their pace and the clock. A replay set up
/// with other values plays another race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArcadeRecord {
    /// The game's arcade level whose tables the race reads (0 .. 5).
    pub level: u32,
    /// The stage of that level (from 0).
    pub stage: u32,
    /// How far past the stage the race reads its tables of the best place.
    pub shift: u32,
    /// What the mod's level sets (all none for the game's own levels).
    pub own: ArcadeLevel,
}

/// The dwords of an `ARCD` section: level, stage, shift, rivals, first pace, last pace, clock
/// (each of the last four 0 when the level leaves it to the game; none of them can be 0 when set).
const ARCADE_DWORDS: usize = 7;

impl ArcadeRecord {
    fn to_bytes(self) -> Vec<u8> {
        let (first, last) = self.own.pace.unwrap_or((0, 0));
        [
            self.level,
            self.stage,
            self.shift,
            self.own.rivals.unwrap_or(0),
            first,
            last,
            self.own.clock.unwrap_or(0),
        ]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
    }

    /// The record from its section's body; none when it is damaged.
    fn from_bytes(body: &[u8]) -> Option<Self> {
        if body.len() != 4 * ARCADE_DWORDS {
            return None;
        }
        let w = |k: usize| u32::from_le_bytes(body[4 * k..4 * k + 4].try_into().expect("4"));
        let set = |v: u32| (v != 0).then_some(v);
        let pace = match (w(4), w(5)) {
            (0, 0) => None,
            (first, last) if first != 0 && last != 0 => Some((first, last)),
            _ => return None,
        };
        Some(Self {
            level: w(0),
            stage: w(1),
            shift: w(2),
            own: ArcadeLevel {
                rivals: set(w(3)),
                pace,
                clock: set(w(6)),
            },
        })
    }
}

/// The ten drivers a car's time at a split is compared against (a time trial's or a
/// championship's): their names (as the best-times files number them) and, for each of the
/// sixteen splits, their ten times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeagueTable {
    pub names: [u32; LEAGUE_DRIVERS],
    pub rows: [u32; LEAGUE_DRIVERS * LEAGUE_SPLITS],
    /// Whether a car was compared with the drives of its own car class only (`LGCL`); not in a
    /// file written before the race did so, whose cars were compared with all ten.
    pub by_class: bool,
}

/// The league table's drivers.
pub const LEAGUE_DRIVERS: usize = 10;
/// The league table's splits.
pub const LEAGUE_SPLITS: usize = 16;

/// One of the rivals a car's time at a split is ranked against: its name (as the best-times
/// files number it), car and time over the stage in hundredths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rival {
    pub name: u32,
    pub car: u32,
    pub time: u32,
}

/// The most rivals a file's table holds.
pub const MOST_RIVALS: usize = 0x5A;

const TAG_CARS: [u8; 4] = *b"CARS";
const TAG_BLKS: [u8; 4] = *b"BLKS";
const TAG_NEXT: [u8; 4] = *b"NEXT";
const TAG_MODS: [u8; 4] = *b"MODS";
/// The `MODS` section keeps only the mods the race needed (`mods::race_uses`): present or not, no
/// body. A file without it keeps every mod that was in force.
const TAG_MODS_NEEDED: [u8; 4] = *b"MNED";
const TAG_STAGE: [u8; 4] = *b"STGE";
const TAG_RALLY: [u8; 4] = *b"RALY";
const TAG_PROGRAM: [u8; 4] = *b"PROG";
const TAG_ADDED: [u8; 4] = *b"CARX";
/// A car a mod adds in the `CARX` section: its place among the cars, then its content id padded
/// with zeros.
const ADDED_ID_LEN: usize = 96;
const TAG_RIVL: [u8; 4] = *b"RIVL";
const TAG_LEAG: [u8; 4] = *b"LEAG";
/// The league table was compared by car class: present or not, no body.
const TAG_LEAGUE_BY_CLASS: [u8; 4] = *b"LGCL";
const TAG_PLAY: [u8; 4] = *b"PLAY";
const TAG_DIRECTION: [u8; 4] = *b"DIRN";
const TAG_ARCADE: [u8; 4] = *b"ARCD";
const TAG_TELEPORTS: [u8; 4] = *b"TELE";
const TAG_RULES: [u8; 4] = *b"RULE";
const TAG_RUNS: [u8; 4] = *b"RUNS";

/// What the sound for more than two cars and the split-screen replay use, in words: kept in the
/// file as the `NEXT` section so that a reader sees it. Every car's engine, gear and speed
/// words are in its state (`STATE_AT`) at each step for a car recorded by states, and in the
/// state at each second's start with its inputs for the others: sound for each is derived the
/// same way. The split screen is the layout `SPLIT_LAYOUT` of the head byte of a block.
const NEXT_TEXT: &[u8] = b"sound: every car's gear, engine revs and speeds are in STATE_AT; split screen: layout 10 shows every local player";

fn put_section(out: &mut Vec<u8>, tag: [u8; 4], body: &[u8]) {
    out.extend(tag);
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out.resize(out.len().next_multiple_of(4), 0);
}

impl Extension {
    /// The extension's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cars = vec![];
        cars.extend((self.cars.len() as u32).to_le_bytes());
        for car in &self.cars {
            cars.extend(car.kind.to_le_bytes());
            cars.extend(car.flags.to_le_bytes());
            let mut name = car.name.clone();
            name.resize(NAME_LEN, 0);
            cars.extend(&name);
            cars.resize(cars.len() + (ENTRY_LEN - 8 - NAME_LEN), 0);
        }
        put_section(&mut out, TAG_CARS, &cars);
        let mut blks = vec![];
        for v in [
            BLOCK_BYTES as u32,
            HEAD_CARS as u32,
            STEPS as u32,
            u32::from(self.state_mask()),
            STATES_CAP as u32,
            BASE_BLOCKS,
        ] {
            blks.extend(v.to_le_bytes());
        }
        put_section(&mut out, TAG_BLKS, &blks);
        if let Some(rivals) = &self.rivals {
            let mut body = (rivals.len() as u32).to_le_bytes().to_vec();
            for r in rivals {
                for v in [r.name, r.car, r.time] {
                    body.extend(v.to_le_bytes());
                }
            }
            put_section(&mut out, TAG_RIVL, &body);
        }
        if let Some(league) = &self.league {
            let body: Vec<u8> = league
                .names
                .iter()
                .chain(&league.rows)
                .flat_map(|v| v.to_le_bytes())
                .collect();
            put_section(&mut out, TAG_LEAG, &body);
            if league.by_class {
                put_section(&mut out, TAG_LEAGUE_BY_CLASS, &[]);
            }
        }
        put_section(&mut out, TAG_NEXT, NEXT_TEXT);
        if let Some(direction) = self.direction {
            put_section(&mut out, TAG_DIRECTION, &direction.to_le_bytes());
        }
        if let Some(arcade) = self.arcade {
            put_section(&mut out, TAG_ARCADE, &arcade.to_bytes());
        }
        if !self.teleports.is_empty() {
            let body: Vec<u8> = self.teleports.iter().flat_map(|t| t.to_bytes()).collect();
            put_section(&mut out, TAG_TELEPORTS, &body);
        }
        if let Some(rules) = self.rules.filter(|r| !r.is_original()) {
            put_section(&mut out, TAG_RULES, &rules.to_bytes());
        }
        if !self.runs.is_empty() {
            let body: Vec<u8> = self
                .runs
                .iter()
                .flat_map(|r| [r.steps, r.race_number])
                .flat_map(u32::to_le_bytes)
                .collect();
            put_section(&mut out, TAG_RUNS, &body);
        }
        if let Some(play) = self.play.as_ref().filter(|p| p.changes_play()) {
            put_section(&mut out, TAG_PLAY, &play.to_bytes());
        }
        if !self.mods.is_empty() {
            put_section(&mut out, TAG_MODS, &record::to_bytes(&self.mods));
            if self.needed_only {
                put_section(&mut out, TAG_MODS_NEEDED, &[]);
            }
        }
        if let Some(stage) = &self.stage {
            put_section(&mut out, TAG_STAGE, stage.to_string().as_bytes());
        }
        if let Some(rally) = &self.rally {
            put_section(&mut out, TAG_RALLY, &record::rally_to_bytes(rally));
        }
        if let Some(program) = &self.program {
            put_section(&mut out, TAG_PROGRAM, &program.to_bytes());
        }
        let added: Vec<(usize, &ContentId)> = self
            .cars
            .iter()
            .enumerate()
            .filter_map(|(n, c)| Some((n, c.added.as_ref()?)))
            .collect();
        if !added.is_empty() {
            let mut body = (added.len() as u32).to_le_bytes().to_vec();
            for (n, id) in added {
                body.extend((n as u32).to_le_bytes());
                let mut text = id.to_string().into_bytes();
                text.resize(ADDED_ID_LEN, 0);
                body.extend(text);
            }
            put_section(&mut out, TAG_ADDED, &body);
        }
        out
    }

    /// The header's version a file with this extension has: `VERSION_RULES` when the race was
    /// played by rules the original game does not have, `VERSION_MODDED` when a mod changed how
    /// the game plays.
    pub fn version(&self) -> u32 {
        if self.rules.is_some_and(|r| !r.is_original()) {
            VERSION_RULES
        } else if self.stage.is_some()
            || self.program.is_some()
            || self.play.as_ref().is_some_and(PlayRecord::changes_play)
            || self.mods.iter().any(ModRecord::changes_play)
        {
            VERSION_MODDED
        } else {
            VERSION
        }
    }

    /// The extension from its bytes: the sections it knows, the others skipped; none when the
    /// cars are missing or damaged, or the block's layout is not this program's.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let mut at = 0;
        let (mut cars, mut layout_ok, mut mods, mut stage, mut rally) =
            (None, false, Vec::new(), None, None);
        let mut program = None;
        let (mut rivals, mut league) = (None, None);
        let mut play = None;
        let mut direction = None;
        let mut arcade = None;
        let mut teleports = Vec::new();
        let mut rules = None;
        let mut runs = None;
        let mut league_by_class = false;
        let mut needed_only = false;
        let mut added = Vec::new();
        while at + 8 <= bytes.len() {
            let tag: [u8; 4] = bytes[at..at + 4].try_into().ok()?;
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
            let body = bytes.get(at + 8..at + 8 + len)?;
            at += 8 + len.next_multiple_of(4);
            match tag {
                TAG_CARS => cars = Some(parse_cars(body)?),
                TAG_MODS => mods = record::from_bytes(body)?,
                TAG_MODS_NEEDED => needed_only = true,
                TAG_STAGE => stage = Some(std::str::from_utf8(body).ok()?.parse().ok()?),
                TAG_RALLY => rally = Some(record::rally_from_bytes(body)?),
                // A record this game cannot read is not skipped: the course it names would be
                // another one.
                TAG_PROGRAM => program = Some(ProgramRecord::from_bytes(body)?),
                TAG_ADDED => added = parse_added(body)?,
                TAG_BLKS => {
                    let w = |k: usize| {
                        u32::from_le_bytes(body[4 * k..4 * k + 4].try_into().expect("4"))
                    };
                    layout_ok = body.len() >= 24
                        && w(5) == BASE_BLOCKS
                        && w(0) as usize == BLOCK_BYTES
                        && w(1) as usize == HEAD_CARS
                        && w(2) as usize == STEPS
                        && w(4) as usize == STATES_CAP;
                }
                // A damaged table is left out: the race's own rivals are used, as for an older file.
                TAG_RIVL => rivals = parse_rivals(body),
                TAG_LEAG => league = parse_league(body),
                TAG_LEAGUE_BY_CLASS => league_by_class = true,
                // Changed figures this game cannot read are not skipped: the race would play
                // with the car's own.
                TAG_PLAY => play = Some(PlayRecord::from_bytes(body).ok()?),
                // A damaged way is left out: the viewer then takes the sealed header's.
                TAG_DIRECTION => direction = body.try_into().ok().map(u32::from_le_bytes),
                // A damaged record is not skipped: the race would be set up as another one.
                TAG_ARCADE => arcade = Some(ArcadeRecord::from_bytes(body)?),
                // A damaged list is not skipped: the viewer would drive another race.
                TAG_TELEPORTS => teleports = TeleportRecord::list_from_bytes(body)?,
                // Damaged rules are not skipped: the race would be played by the original's.
                TAG_RULES => rules = Some(RaceRules::from_bytes(body)?),
                TAG_RUNS => runs = Some(body),
                _ => {}
            }
        }
        let mut cars: Vec<CarEntry> = cars?;
        if let Some(league) = league.as_mut() {
            league.by_class = league_by_class;
        }
        for (n, id) in added {
            cars.get_mut(n)?.added = Some(id);
        }
        // A teleport the race cannot have had is not skipped, as a damaged list is not.
        if teleports.iter().any(|t| t.problem(cars.len()).is_some()) {
            return None;
        }
        // Damaged runs are not skipped: a car whose run is over would drive on.
        let runs = match runs {
            Some(body) => RunRecord::list_from_bytes(body, cars.len())?,
            None => Vec::new(),
        };
        let ext = Extension {
            cars,
            mods,
            stage,
            rally,
            program,
            rivals,
            league,
            play,
            direction,
            arcade,
            teleports,
            rules,
            runs,
            needed_only,
        };
        layout_ok.then_some(ext)
    }

    /// Why an extension that does not parse is refused, when the reason is its record of what a
    /// program changed of the race (`PLAY`): a version this game does not read, or a record that
    /// is damaged. None when that record reads or is not there (the extension fails elsewhere).
    pub fn play_problem(bytes: &[u8]) -> Option<String> {
        PlayRecord::from_bytes(section_body(bytes, TAG_PLAY)?).err()
    }

    /// Why an extension that does not parse is damaged, when the reason is a teleport (`TELE`) the
    /// race cannot have had. None when there is none such, or the sections do not read that far.
    pub fn teleport_problem(bytes: &[u8]) -> Option<String> {
        let cars = parse_cars(section_body(bytes, TAG_CARS)?)?.len();
        TeleportRecord::list_from_bytes(section_body(bytes, TAG_TELEPORTS)?)?
            .iter()
            .find_map(|t| t.problem(cars))
    }

    /// Whether the run of car `car` is over at the step `clock` of the race (`RunRecord`): the car
    /// stands where it was.
    pub fn run_is_over(&self, car: usize, clock: u32) -> bool {
        self.runs.get(car).is_some_and(|run| clock >= run.steps)
    }

    /// The cars recorded by states, bit n for car n.
    pub fn state_mask(&self) -> u8 {
        self.cars
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_recorded_by_states())
            .fold(0, |m, (n, _)| m | 1 << n)
    }

    /// A network race's (one with cars recorded by their states: driven on other machines) human
    /// players' cars, bit n for car n (at most `MAX_CARS`, as read); none for a race of one
    /// machine.
    pub fn network_players(&self) -> Option<PlayerCars> {
        (self.state_mask() != 0)
            .then(|| PlayerCars(self.player_cars().into_iter().fold(0, |m, n| m | 1 << n)))
    }

    /// The car numbers of the human players, in order.
    pub fn player_cars(&self) -> Vec<usize> {
        self.cars
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_player())
            .map(|(n, _)| n)
            .collect()
    }

    /// The cars' models when every car of the replay is heard (each with a sound object of its
    /// own): a replay of more than two cars that the first format's format could not hold (three or
    /// four players, or cars of other machines). A replay the first format's format holds sounds as
    /// the first format's does.
    pub fn heard_kinds(&self) -> Option<Vec<u32>> {
        (self.cars.len() > 2 && !self.old_format_holds())
            .then(|| self.cars.iter().map(|c| c.kind).collect())
    }

    /// How many players the first group of a split-screen replay shows at once (each in a part
    /// of the screen as in the race): the players of a replay of three to eight, up to four, when
    /// the players come first among the cars (the views show the cars of the same numbers, as in
    /// the race); else none. Players on other machines (cars recorded by their motion) are shown
    /// together too.
    pub fn split_players(&self) -> u32 {
        let players = self.player_cars();
        let first = players.iter().enumerate().all(|(k, &n)| k == n);
        if (layouts::GROUP_LEAST..=MAX_CARS).contains(&players.len()) && first {
            players.len().min(layouts::GROUP_MOST) as u32
        } else {
            0
        }
    }

    /// Whether the first format's format can hold the race: at most two players, none of them
    /// elsewhere, and no car recorded by its states.
    pub fn old_format_holds(&self) -> bool {
        self.player_cars().len() <= 2 && self.state_mask() == 0
    }

    /// Whether the first format's file can hold the race and what it was made with: as
    /// `old_format_holds`, made with no mod (that format has no place for them, and its files
    /// are read by programs that do not know mods), with no car teleported (its viewer would
    /// not put the car) and played by the original's rules (its viewer knows no others).
    pub fn fits_old_format(&self) -> bool {
        self.old_format_holds()
            && self.rules.is_none_or(RaceRules::is_original)
            && self.teleports.is_empty()
            && self.mods.is_empty()
            && self.stage.is_none()
            && self.program.is_none()
    }

    /// Whether the viewer has more than one layout to choose from: two players or more.
    pub fn layouts_choosable(&self) -> bool {
        self.player_cars().len() >= 2
    }

    /// What `layout` shows of this replay's players (`layouts::shown`); the groups only where
    /// the players can be split (`split_players`).
    pub fn shows(&self, layout: u8) -> Option<layouts::Shown> {
        let shown = layouts::shown(layout, self.player_cars().len())?;
        let group = matches!(shown, layouts::Shown::Group { .. });
        (!group || self.split_players() != 0).then_some(shown)
    }

    /// The layout after `old` in the cycle the viewer's car item goes through (`layouts::CYCLE`,
    /// the layouts this replay shows): each player alone, for a replay of two players the two
    /// together (2 side by side, 3 one above the other), and after the single players the first
    /// group of players in each of its arrangements (10, 13, 14, 15), then the players after the
    /// fourth: a pair side by side and one above the other when they are two (11, 12), a group in
    /// each arrangement when they are three or four (11, 16, 17, 18); never a computer car. Wraps
    /// to the first; a byte of no layout goes to the first.
    pub fn next_layout(&self, old: u8) -> u8 {
        let after = layouts::CYCLE
            .iter()
            .position(|&l| l == old)
            .map_or(0, |at| at + 1);
        let (before, rest) = layouts::CYCLE.split_at(after);
        rest.iter()
            .chain(before)
            .copied()
            .find(|&l| self.shows(l).is_some())
            .unwrap_or(0)
    }
}

/// The head byte (layout) that shows the first group of players (every player of a local
/// split-screen race of three or four) at once, each in a part of the screen, in the default
/// arrangement (a race records the arrangement it is split in: `layouts::Shown::layout`).
pub const SPLIT_LAYOUT: u32 = layouts::FIRST_GROUP as u32;

/// The head byte (layout) that shows player `k` alone: 0 and 1 the first two players, then 4 on
/// (the same numbers as the extra tape's replays use for the third and fourth car).
pub fn layout_of_player(k: u32) -> u32 {
    u32::from(layouts::layout_of_player(k as usize))
}

/// `len` bytes of `data` from `place`: the file supplies both numbers, so the end is not added
/// up (it would wrap), and `None` is what runs past the data.
fn bytes_at(data: &[u8], place: usize, len: usize) -> Option<&[u8]> {
    data.get(place..)?.get(..len)
}

fn parse_rivals(body: &[u8]) -> Option<Vec<Rival>> {
    let n = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
    if n > MOST_RIVALS || body.len() < 4 + 12 * n {
        return None;
    }
    let dword = |at: usize| u32::from_le_bytes(body[at..at + 4].try_into().expect("4"));
    Some(
        (0..n)
            .map(|k| Rival {
                name: dword(4 + 12 * k),
                car: dword(8 + 12 * k),
                time: dword(12 + 12 * k),
            })
            .collect(),
    )
}

fn parse_league(body: &[u8]) -> Option<LeagueTable> {
    let (words, rest) = body.as_chunks::<4>();
    let words: Vec<u32> = words.iter().map(|w| u32::from_le_bytes(*w)).collect();
    if !rest.is_empty() || words.len() != LEAGUE_DRIVERS * (1 + LEAGUE_SPLITS) {
        return None;
    }
    Some(LeagueTable {
        names: words[..LEAGUE_DRIVERS].try_into().ok()?,
        rows: words[LEAGUE_DRIVERS..].try_into().ok()?,
        by_class: false,
    })
}

/// The cars a mod adds in a `CARX` section: each car's place and content id.
fn parse_added(body: &[u8]) -> Option<Vec<(usize, ContentId)>> {
    let n = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
    if n > MAX_CARS || body.len() != 4 + n * (4 + ADDED_ID_LEN) {
        return None;
    }
    (0..n)
        .map(|k| {
            let at = 4 + k * (4 + ADDED_ID_LEN);
            let place = u32::from_le_bytes(body[at..at + 4].try_into().ok()?) as usize;
            let text = &body[at + 4..at + 4 + ADDED_ID_LEN];
            let end = text.iter().position(|&b| b == 0).unwrap_or(ADDED_ID_LEN);
            let id = std::str::from_utf8(&text[..end]).ok()?.parse().ok()?;
            (text[end..].iter().all(|&b| b == 0) && place < MAX_CARS).then_some((place, id))
        })
        .collect()
}

/// The body of the first section of tag `wanted` in the extension `bytes`; none without one, or when
/// a section before it runs past the end.
fn section_body(bytes: &[u8], wanted: [u8; 4]) -> Option<&[u8]> {
    let mut at = 0;
    while at + 8 <= bytes.len() {
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let body = bytes.get(at + 8..at + 8 + len)?;
        if bytes[at..at + 4] == wanted {
            return Some(body);
        }
        at += 8 + len.next_multiple_of(4);
    }
    None
}

fn parse_cars(body: &[u8]) -> Option<Vec<CarEntry>> {
    let n = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
    if n > MAX_CARS {
        return None;
    }
    let mut cars = Vec::with_capacity(n);
    for k in 0..n {
        let e = body.get(4 + k * ENTRY_LEN..4 + (k + 1) * ENTRY_LEN)?;
        let dword = |at: usize| u32::from_le_bytes(e[at..at + 4].try_into().expect("4"));
        let name = &e[8..8 + NAME_LEN];
        let name = name[..name.iter().position(|&b| b == 0).unwrap_or(NAME_LEN)].to_vec();
        cars.push(CarEntry {
            kind: dword(0),
            added: None,
            flags: dword(4),
            name,
        });
    }
    Some(cars)
}

// ---- whole files ----

/// The first format's index at a file's end: its bytes.
pub const INDEX_LEN: usize = 0x3850;

/// Which format a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFormat {
    /// The first format's, with or without the extra tape.
    Original { extra_tape: bool },
    /// This project's own.
    Own,
}

/// A replay file read: its header, its extension (the own format's) and its blocks unpacked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayFile {
    pub format: FileFormat,
    pub header: Vec<u8>,
    pub extension: Option<Extension>,
    pub blocks: Vec<Vec<u8>>,
}

fn dword_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes_at(data, at, 4)?.try_into().ok()?))
}

/// The block places of a table of (place, size) pairs moved by `by` bytes, the first `blocks`
/// pairs': a file whose blocks were moved so. None (nothing moved) when the table is shorter or a
/// place would leave a file's room.
pub fn move_places(pairs: &mut [u32], blocks: usize, by: i64) -> Option<()> {
    let moved: Vec<u32> = pairs
        .get(..2 * blocks)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            u32::try_from(i64::from(pair[0]) + by)
                .ok()
                .filter(|&p| p <= MOST_FILE_BYTES)
        })
        .collect::<Option<_>>()?;
    for (pair, place) in pairs.as_chunks_mut::<2>().0.iter_mut().zip(moved) {
        pair[0] = place;
    }
    Some(())
}

/// The own format's file `data` with its extension replaced by `extension`: the header's length
/// of it set, the blocks after it as they were, and the index's places moved with them. For a
/// recording, whose extension was written before the race added to it. None when `data` is not a
/// whole file of the own format.
pub fn with_extension(data: &[u8], extension: &[u8]) -> Option<Vec<u8>> {
    if dword_at(data, MAGIC_AT)? != MAGIC || !is_own_version(dword_at(data, VERSION_AT)?) {
        return None;
    }
    let old_len = dword_at(data, EXT_LEN_AT)? as usize;
    let blocks_at = HEADER_LEN.checked_add(old_len)?;
    let (index, room) = own_index_place(data)?;
    if bytes_at(data, index, 4)? != b"RCIB" || index < blocks_at {
        return None;
    }
    let count = dword_at(data, index + 8)? as usize;
    if count > room {
        return None;
    }
    let mut pairs: Vec<u32> = data[index + INDEX_HEAD_LEN..index + INDEX_HEAD_LEN + 8 * room]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    move_places(&mut pairs, count, extension.len() as i64 - old_len as i64)?;
    let mut out = Vec::with_capacity(data.len() + extension.len());
    out.extend(&data[..HEADER_LEN]);
    out[EXT_LEN_AT..EXT_LEN_AT + 4].copy_from_slice(&(extension.len() as u32).to_le_bytes());
    out.extend(extension);
    out.extend(&data[blocks_at..index + INDEX_HEAD_LEN]);
    out.extend(pairs.iter().flat_map(|w| w.to_le_bytes()));
    out.extend(&data[index + INDEX_HEAD_LEN + 8 * room..]);
    (out.len() as u64 <= u64::from(MOST_FILE_BYTES)).then_some(out)
}

impl ReplayFile {
    /// A file read as the viewer reads it: the header, the extension the header names, the
    /// index at the end and each block it lists, unpacked to the size its format has. None for
    /// anything that is not a whole replay of either format.
    pub fn parse(data: &[u8]) -> Option<Self> {
        let header = data.get(..HEADER_LEN)?.to_vec();
        let (format, block_len) = match (dword_at(data, 0)?, dword_at(data, 8)?) {
            (HEADER_MAGIC, 0x50400) => (
                FileFormat::Original { extra_tape: false },
                crate::drive::replay_frames::FRAME_BYTES,
            ),
            (HEADER_MAGIC, 0x50401) => (
                FileFormat::Original { extra_tape: true },
                crate::drive::replay_frames::EXTENDED_FRAME_BYTES,
            ),
            (MAGIC, v) if is_own_version(v) => (FileFormat::Own, BLOCK_BYTES),
            _ => return None,
        };
        let extension = if format == FileFormat::Own {
            let len = dword_at(data, EXT_LEN_AT)? as usize;
            Some(Extension::parse(bytes_at(data, HEADER_LEN, len)?)?)
        } else {
            None
        };
        let (index, most) = match format {
            FileFormat::Own => own_index_place(data)?,
            FileFormat::Original { .. } => (
                data.len().checked_sub(INDEX_LEN)?,
                crate::race::replay::MOST_BLOCKS as usize,
            ),
        };
        if bytes_at(data, index, 4)? != b"RCIB" {
            return None;
        }
        let count = dword_at(data, index + 8)? as usize;
        if count == 0 || count > most {
            return None;
        }
        let mut blocks = Vec::with_capacity(count);
        for k in 0..count {
            let place = dword_at(data, index + 16 + 8 * k)? as usize;
            let size = dword_at(data, index + 20 + 8 * k)? as i32;
            let block = if size < 0 {
                let packed = bytes_at(data, place, size.unsigned_abs() as usize)?;
                let mut out = vec![0u8; block_len];
                let n = crate::drive::rle::unpack_rle(&packed, |at, b| {
                    if let Some(slot) = out.get_mut(at as usize) {
                        *slot = b;
                    }
                })
                .ok()?;
                (n as usize == block_len).then_some(out)?
            } else {
                bytes_at(data, place, size as usize)
                    .filter(|b| b.len() == block_len)?
                    .to_vec()
            };
            blocks.push(block);
        }
        Some(ReplayFile {
            format,
            header,
            extension,
            blocks,
        })
    }

    /// The file's bytes as the game writes them (`file_bytes`).
    pub fn to_bytes(&self) -> Vec<u8> {
        file_bytes(
            self.format,
            &self.header,
            self.extension.as_ref(),
            &self.blocks,
        )
    }
}

/// A replay file's bytes as the game writes them: the header (its extension length set for the
/// own format, zero for the first format's), the extension, each of `blocks` packed when that is
/// smaller, and the index. The blocks are taken one at a time.
pub fn file_bytes<B: AsRef<[u8]>>(
    format: FileFormat,
    header: &[u8],
    extension: Option<&Extension>,
    blocks: impl IntoIterator<Item = B>,
) -> Vec<u8> {
    let extension = extension.map(Extension::to_bytes).unwrap_or_default();
    let mut out = header.to_vec();
    out[EXT_LEN_AT..EXT_LEN_AT + 4].copy_from_slice(&(extension.len() as u32).to_le_bytes());
    out.extend(&extension);
    let mut places = Vec::new();
    for block in blocks {
        let block = block.as_ref();
        places.push(out.len() as u32);
        let packed = crate::race::seal::pack_runs(block);
        match crate::race::replay::packed_size(packed.len() as u32, block.len() as u32) {
            Some(size) => {
                let mut p = packed;
                p.resize(size as usize, 0);
                places.push((size as i32).wrapping_neg() as u32);
                out.extend(p);
            }
            None => {
                places.push(block.len() as u32);
                out.extend(block);
            }
        }
    }
    let blocks = (places.len() / 2) as u32;
    let head = [crate::race::replay::INDEX_MAGIC, 0, blocks, 100 * blocks];
    if format == FileFormat::Own {
        out.extend(own_index_bytes(head, blocks, &places));
    } else {
        let mut index: Vec<u8> = head.iter().flat_map(|w| w.to_le_bytes()).collect();
        index.extend(places.iter().flat_map(|p| p.to_le_bytes()));
        index.resize(INDEX_LEN, 0);
        out.extend(index);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(seed: u32) -> CarState {
        CarState {
            words: std::array::from_fn(|n| {
                seed.wrapping_mul(2_654_435_761)
                    .wrapping_add((n as u32).wrapping_mul(40503))
                    >> (n % 7)
            }),
        }
    }

    fn entry(kind: u32, flags: u32, name: &str) -> CarEntry {
        CarEntry {
            kind,
            added: None,
            flags,
            name: name.as_bytes().to_vec(),
        }
    }

    #[test]
    fn the_state_words_are_distinct_and_inside_a_car() {
        let mut seen = STATE_AT.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), STATE_WORDS);
        assert!(STATE_AT.iter().all(|&a| a < CAR_DWORDS));
    }

    #[test]
    fn a_state_goes_in_and_out_of_a_car() {
        let mut car = [0u32; CAR_DWORDS];
        let s = state(5);
        s.put(&mut car);
        assert_eq!(CarState::of(&car), s);
        assert!(car.iter().filter(|&&d| d != 0).count() <= STATE_WORDS);
    }

    #[test]
    fn states_round_trip_for_the_cars_of_the_mask() {
        let bases: [CarState; MAX_CARS] = std::array::from_fn(|c| state(c as u32));
        let mask = 0b1011_0100u8;
        let ticks: Vec<Tick> = (0..STEPS as u32)
            .map(|t| {
                std::array::from_fn(|c| {
                    (mask >> c & 1 == 1).then(|| {
                        let mut s = bases[c];
                        for (n, w) in s.words.iter_mut().enumerate() {
                            *w = w.wrapping_add(t * (n as u32 + 1) * 3);
                        }
                        s
                    })
                })
            })
            .collect();
        let bytes = encode_states(&bases, &ticks, mask, STATES_CAP);
        let recorded: Vec<Tick> = ticks
            .iter()
            .map(|t| t.map(|s| s.map(|s| s.as_recorded())))
            .collect();
        assert_eq!(decode_states(&bases, &bytes, mask), Some(recorded));
        // A mask of nothing makes an empty second.
        assert_eq!(
            decode_states(&bases, &encode_states(&bases, &ticks, 0, 99), 0)
                .unwrap()
                .len(),
            STEPS
        );
    }

    /// A car driving smoothly (a steady place, a slowly turning body) takes a few bytes a step.
    #[test]
    fn a_smooth_drive_is_cheap() {
        let mut base = CarState {
            words: [0; STATE_WORDS],
        };
        for (n, w) in base.words.iter_mut().enumerate() {
            *w = (1.0f32 + n as f32).to_bits();
        }
        for w in &mut base.words[..3] {
            *w = 1_000_000;
        }
        let bases = [base; MAX_CARS];
        let ticks: Vec<Tick> = (0..STEPS)
            .map(|t| {
                let mut s = base;
                for w in &mut s.words[..3] {
                    *w = w.wrapping_add(19_000 * (t as u32 + 1));
                }
                for (n, w) in s.words[3..19].iter_mut().enumerate() {
                    *w = (0.5 + 0.001 * t as f32 + 0.01 * n as f32).to_bits();
                }
                let mut tick: Tick = [None; MAX_CARS];
                tick[3] = Some(s);
                tick
            })
            .collect();
        let bytes = encode_states(&bases, &ticks, 0b1000, STATES_CAP);
        assert!(bytes.len() < STEPS * 60, "{} bytes", bytes.len());
        assert_eq!(decode_states(&bases, &bytes, 0b1000).unwrap().len(), STEPS);
    }

    #[test]
    fn steps_that_do_not_fit_are_left_out_whole() {
        let bases: [CarState; MAX_CARS] = std::array::from_fn(|c| state(c as u32));
        let ticks: Vec<Tick> = (0..STEPS as u32)
            .map(|t| std::array::from_fn(|c| (c == 2).then(|| state(1000 + t))))
            .collect();
        let bytes = encode_states(&bases, &ticks, 0b100, 300);
        assert!(bytes.len() <= 300);
        let back = decode_states(&bases, &bytes, 0b100).unwrap();
        assert!(back.len() < STEPS && !back.is_empty());
        let recorded: Vec<Tick> = ticks[..back.len()]
            .iter()
            .map(|t| t.map(|s| s.map(|s| s.as_recorded())))
            .collect();
        assert_eq!(back, recorded);
    }

    #[test]
    fn a_tail_round_trips_through_its_bytes() {
        let head: [[u32; CAR_DWORDS]; HEAD_CARS] =
            std::array::from_fn(|c| std::array::from_fn(|n| (c * 31 + n) as u32));
        let mut tail = Tail::new();
        tail.keyframes[1][7] = 0xABCD;
        tail.keyframes[3][CAR_DWORDS - 1] = 9;
        tail.tape[99][3] = [5, 6];
        tail.tape[0][0] = [1, 2];
        let mask = 0b0000_0110;
        let bases = tail.bases(&head);
        tail.states = (0..STEPS as u32)
            .map(|t| {
                std::array::from_fn(|c| {
                    (mask >> c & 1 == 1).then(|| {
                        let mut s = bases[c];
                        s.words[0] = s.words[0].wrapping_add(t * 7);
                        s.words[20] = f32::to_bits(t as f32 * 0.25);
                        s
                    })
                })
            })
            .collect();
        let bytes = tail.to_bytes(&head, mask);
        assert_eq!(bytes.len(), TAIL_BYTES);
        let mut recorded = tail.clone();
        recorded.states = tail
            .states
            .iter()
            .map(|t| t.map(|s| s.map(|s| s.as_recorded())))
            .collect();
        assert_eq!(Tail::from_bytes(&bytes, &head, mask), Some(recorded));
        assert_eq!(Tail::from_bytes(&bytes[1..], &head, mask), None);
    }

    #[test]
    fn the_extension_round_trips_and_skips_what_it_does_not_know() {
        let ext = Extension {
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            cars: vec![
                entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann"),
                entry(7, flag::PLAYER | flag::STATES, "Bob"),
                entry(9, flag::COMPUTER | flag::STATES, "Computer 1"),
            ],
        };
        let bytes = ext.to_bytes();
        assert_eq!(bytes.len() % 4, 0);
        assert_eq!(Extension::parse(&bytes), Some(ext.clone()));
        // A section added later is skipped.
        let mut more = bytes.clone();
        more.extend(*b"ZZZZ");
        more.extend(5u32.to_le_bytes());
        more.extend([1, 2, 3, 4, 5, 0, 0, 0]);
        assert_eq!(Extension::parse(&more), Some(ext.clone()));
        assert_eq!(ext.state_mask(), 0b110);
        assert_eq!(ext.player_cars(), vec![0, 1]);
        // A network race: its players' cars, not the computer's.
        assert_eq!(ext.network_players(), Some(PlayerCars(0b11)));
        assert!(!ext.old_format_holds());
        assert_eq!(Extension::parse(&bytes[..bytes.len() - 40]), None);
    }

    #[test]
    fn the_rival_tables_round_trip_and_a_damaged_one_is_left_out() {
        let rivals: Vec<Rival> = (0..MOST_RIVALS as u32)
            .map(|c| Rival {
                name: 0x5A5 + c,
                car: c % 23,
                time: 5000 + 7 * c,
            })
            .collect();
        let ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: Some(rivals),
            league: Some(LeagueTable {
                names: std::array::from_fn(|n| 0x5A5 + n as u32),
                rows: std::array::from_fn(|n| 1000 + n as u32),
                by_class: true,
            }),
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        let bytes = ext.to_bytes();
        assert_eq!(Extension::parse(&bytes), Some(ext.clone()));
        // A file written before the cars were compared by class: its table compared all ten.
        let mut all_ten = ext.clone();
        all_ten.league.as_mut().unwrap().by_class = false;
        assert_eq!(Extension::parse(&all_ten.to_bytes()), Some(all_ten));
        // A file without the table (written before it was kept) has none.
        let without = Extension {
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            ..ext.clone()
        };
        assert_eq!(Extension::parse(&without.to_bytes()), Some(without.clone()));
        // A count past the table's room: the table is left out, the rest is read.
        let mut damaged = bytes.clone();
        let at = damaged.windows(4).position(|w| w == b"RIVL").expect("RIVL") + 8;
        damaged[at..at + 4].copy_from_slice(&(MOST_RIVALS as u32 + 1).to_le_bytes());
        assert_eq!(Extension::parse(&damaged).map(|e| e.rivals), Some(None));
        // A league table of the wrong size: left out too.
        let mut short = without.to_bytes();
        put_section(&mut short, TAG_LEAG, &[0; 8]);
        assert_eq!(Extension::parse(&short), Some(without));
    }

    #[test]
    fn a_layout_names_the_player_never_a_computer_car() {
        let ext = Extension {
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            cars: vec![
                entry(1, flag::COMPUTER | flag::LOCAL, "C"),
                entry(2, flag::PLAYER | flag::LOCAL, "A"),
                entry(3, flag::COMPUTER, "D"),
                entry(4, flag::PLAYER, "B"),
                entry(4, flag::PLAYER, "E"),
            ],
        };
        // The players are cars 1, 3 and 4 (a layout names the player, not the car); three
        // players have the layouts of the first three alone, not a fourth's.
        assert_eq!(ext.player_cars(), [1, 3, 4]);
        assert_eq!(ext.shows(0), Some(layouts::Shown::Player(0)));
        assert_eq!(ext.shows(1), Some(layouts::Shown::Player(1)));
        assert_eq!(ext.shows(4), Some(layouts::Shown::Player(2)));
        assert_eq!(ext.shows(5), None);
        // Three players who are not the first cars: each alone, round and round (no group, as
        // the views show cars by number, and from three players no pair either).
        let three = Extension {
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            cars: vec![
                entry(1, flag::PLAYER, "a"),
                entry(1, flag::COMPUTER, "x"),
                entry(1, flag::PLAYER, "b"),
                entry(1, flag::PLAYER, "c"),
            ],
        };
        let mut l = 0u8;
        let mut seen = vec![l];
        for _ in 0..5 {
            l = three.next_layout(l);
            seen.push(l);
        }
        assert_eq!(seen, [0, 1, 4, 0, 1, 4]);
        assert_eq!(ext.next_layout(0), 1);
        assert!(three.layouts_choosable());
        assert_eq!(
            (0..8).map(layout_of_player).collect::<Vec<_>>(),
            [0, 1, 4, 5, 6, 7, 8, 9]
        );
        assert!(!ext.old_format_holds() || ext.player_cars().len() <= 2);
    }

    #[test]
    fn a_local_split_screen_race_has_a_layout_that_shows_every_player() {
        let local = |players: usize, computers: usize| Extension {
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            cars: (0..players)
                .map(|n| entry(n as u32, flag::PLAYER | flag::LOCAL, "p"))
                .chain((0..computers).map(|n| entry(n as u32, flag::COMPUTER | flag::LOCAL, "c")))
                .collect(),
        };
        let four = local(4, 2);
        assert_eq!(four.split_players(), 4);
        assert_eq!(local(3, 0).split_players(), 3);
        // Two players have no such layout; players on other machines have it too.
        assert_eq!(local(2, 3).split_players(), 0);
        let mut net = local(3, 1);
        net.cars[1].flags = flag::PLAYER | flag::STATES;
        assert_eq!(net.split_players(), 3);
        assert_eq!(net.network_players(), Some(PlayerCars(0b111)));
        assert_eq!(four.network_players(), None);
        // Players that are not the first cars cannot be split (the views show cars by number).
        net.cars.swap(0, 3);
        assert_eq!(net.split_players(), 0);
        net.cars.swap(0, 3);
        let mut l = 0u8;
        let mut seen = vec![l];
        for _ in 0..8 {
            l = four.next_layout(l);
            seen.push(l);
        }
        // The first two together only in the group, with the third and fourth: in each of the
        // group's three arrangements, the default first.
        assert_eq!(seen, [0, 1, 4, 5, 10, 13, 14, 0, 1]);
        assert_eq!(four.next_layout(5), SPLIT_LAYOUT as u8);
        // Three players: the group in four arrangements.
        let three = local(3, 0);
        let mut l = 0u8;
        let mut seen = vec![l];
        for _ in 0..7 {
            l = three.next_layout(l);
            seen.push(l);
        }
        assert_eq!(seen, [0, 1, 4, 10, 13, 14, 15, 0]);
        // A byte of no layout goes to the first; one of a layout this replay has not (the fourth
        // arrangement, three players' only) to the next it has.
        assert_eq!(four.next_layout(0xFF), 0);
        assert_eq!(four.next_layout(15), 0);
        assert_eq!(three.next_layout(2), 4);
        // Every car of a replay of more than two that the first format's format cannot hold is
        // heard; one it holds sounds as before.
        assert_eq!(four.heard_kinds().map(|k| k.len()), Some(6));
        assert_eq!(local(2, 3).heard_kinds(), None);
        assert!(net.heard_kinds().is_some());
        assert_eq!(local(2, 0).heard_kinds(), None);
    }

    #[test]
    fn five_to_eight_players_have_a_second_split() {
        let players = |n: usize| Extension {
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            cars: (0..n)
                .map(|k| entry(k as u32, flag::PLAYER | flag::STATES, "p"))
                .collect(),
        };
        let cycle = |ext: &Extension| {
            let mut l = 0u8;
            let mut seen = vec![l];
            loop {
                l = ext.next_layout(l);
                if l == 0 {
                    return seen;
                }
                seen.push(l);
            }
        };
        // Five: the singles and the first group of four in its three arrangements (the fifth has
        // nobody to split with; the first two are together only in the group); six: also the
        // fifth and sixth as a pair, side by side (11) and stacked (12); seven: a group of three
        // in its four arrangements (11, 16, 17, 18); eight: of four in its three.
        let first_four = [10, 13, 14];
        let singles = |n: u8| (0..n).map(|k| if k < 2 { k } else { k + 2 });
        let expected = |n: u8, second: &[u8]| -> Vec<u8> {
            singles(n)
                .chain(first_four)
                .chain(second.iter().copied())
                .collect()
        };
        assert_eq!(cycle(&players(5)), expected(5, &[]));
        assert_eq!(cycle(&players(6)), expected(6, &[11, 12]));
        assert_eq!(cycle(&players(7)), expected(7, &[11, 16, 17, 18]));
        assert_eq!(cycle(&players(8)), expected(8, &[11, 16, 17]));
        use crate::race::view::Split;
        let group = |first, count, split| {
            Some(layouts::Shown::Group {
                first,
                count,
                split,
            })
        };
        assert_eq!(players(8).shows(11), group(4, 4, Split::Quarters));
        assert_eq!(players(8).shows(17), group(4, 4, Split::Columns));
        assert_eq!(players(7).shows(11), group(4, 3, Split::WideTop));
        assert_eq!(players(7).shows(18), group(4, 3, Split::Quarters));
        assert_eq!(players(5).shows(14), group(0, 4, Split::Columns));
        assert_eq!(
            players(6).shows(12),
            Some(layouts::Shown::Pair {
                first: 4,
                stacked: true
            })
        );
        assert_eq!(players(5).shows(11), None);
        assert_eq!(players(7).shows(12), None);
        // Two players: just the singles and the pair.
        assert_eq!(cycle(&players(2)), [0, 1, 2, 3]);
    }

    /// A block of `len` bytes with runs and noise in it, as a block's are.
    fn block(len: usize, seed: u32) -> Vec<u8> {
        (0..len)
            .map(|n| {
                if n % 997 < 600 {
                    0
                } else {
                    (n as u32).wrapping_mul(2_654_435_761).wrapping_add(seed) as u8
                }
            })
            .collect()
    }

    fn header(magic: u32, version: u32) -> Vec<u8> {
        let mut h = vec![0u8; HEADER_LEN];
        h[..4].copy_from_slice(&magic.to_le_bytes());
        h[8..12].copy_from_slice(&version.to_le_bytes());
        h[0x10..0x16].copy_from_slice(b"a name");
        h
    }

    #[test]
    fn a_file_of_the_own_format_round_trips_with_every_section() {
        let extension = Extension {
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
            cars: vec![
                entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann"),
                entry(7, flag::PLAYER | flag::STATES, "Bob"),
                entry(9, flag::COMPUTER | flag::STATES, "Computer 1"),
            ],
        };
        let file = ReplayFile {
            format: FileFormat::Own,
            header: header(MAGIC, VERSION),
            extension: Some(extension),
            blocks: (0..5).map(|k| block(BLOCK_BYTES, k)).collect(),
        };
        let bytes = file.to_bytes();
        let back = ReplayFile::parse(&bytes).expect("the file reads back");
        assert_eq!(back.format, FileFormat::Own);
        assert_eq!(back.extension, file.extension);
        assert_eq!(back.blocks, file.blocks);
        // The header is as written but for the extension's length.
        assert_eq!(back.header[..0x1B0], file.header[..0x1B0]);
        assert!(dword_at(&back.header, EXT_LEN_AT).unwrap() > 0);
        // A file cut short or with a wrong magic does not read.
        assert_eq!(ReplayFile::parse(&bytes[..bytes.len() - 1]), None);
        assert_eq!(ReplayFile::parse(&bytes[..0x500]), None);
    }

    #[test]
    fn the_races_own_rules_are_kept_only_when_not_the_originals() {
        use crate::race::opponents::{Rules, Which};
        let plain = one_car(Vec::new());
        assert!(!plain.to_bytes().windows(4).any(|w| w == b"RULE"));
        assert_eq!(plain.version(), VERSION);
        // The original's rules written out are no section either: the file is as it always was.
        let original = Extension {
            rules: Some(RaceRules::default()),
            ..plain.clone()
        };
        assert_eq!(original.to_bytes(), plain.to_bytes());
        assert_eq!(original.version(), VERSION);
        let rules = RaceRules {
            opponents: Rules::held(5, Which::Any),
            ghost: true,
        };
        let ghost = Extension {
            rules: Some(rules),
            ..plain.clone()
        };
        assert_eq!(ghost.version(), VERSION_RULES);
        // The original's format has no place for the rules.
        assert!(plain.fits_old_format() && original.fits_old_format());
        assert!(!ghost.fits_old_format());
        let bytes = ghost.to_bytes();
        assert_eq!(Extension::parse(&bytes), Some(ghost));
        // Rules this program does not know are not skipped.
        let at = bytes.windows(4).position(|w| w == b"RULE").expect("RULE") + 8;
        let mut unknown = bytes.clone();
        unknown[at + 8] = 2;
        assert_eq!(Extension::parse(&unknown), None);
        let mut unknown = bytes;
        unknown[at + 4] = 4;
        assert_eq!(Extension::parse(&unknown), None);
    }

    fn one_car(teleports: Vec<TeleportRecord>) -> Extension {
        Extension {
            runs: Vec::new(),
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: Some(0),
            arcade: None,
            teleports,
            rules: None,
            needed_only: false,
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
        }
    }

    fn two_teleports() -> Vec<TeleportRecord> {
        vec![
            TeleportRecord {
                clock: 1299,
                car: 0,
                to: TeleportTo::Checkpoint(812),
            },
            TeleportRecord {
                clock: 4099,
                car: 0,
                to: TeleportTo::Place([-12.5, 3.25, 1e4 / 3.0, 271.0]),
            },
        ]
    }

    /// The cars teleported come back as written, to the bit; a race without one is written as
    /// before (no section), and a damaged list is not read (the viewer would drive another race).
    /// A teleported race is not held by the first format.
    #[test]
    fn the_teleports_come_back() {
        let ext = one_car(two_teleports());
        let read = Extension::parse(&ext.to_bytes()).expect("reads");
        assert_eq!(read.teleports, ext.teleports);
        assert_eq!(ext.version(), VERSION);
        assert!(!ext.fits_old_format());
        assert!(one_car(vec![]).fits_old_format());
        let plain = one_car(vec![]).to_bytes();
        assert!(!plain.windows(4).any(|w| w == b"TELE"));
        assert!(
            Extension::parse(&plain)
                .expect("reads")
                .teleports
                .is_empty()
        );
        let bytes = ext.to_bytes();
        let at = bytes.windows(4).position(|w| w == b"TELE").expect("TELE");
        // A kind that is not known.
        let mut damaged = bytes.clone();
        damaged[at + 8 + 8..at + 8 + 12].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(Extension::parse(&damaged), None);
        // A checkpoint's spare words not zero.
        let mut damaged = bytes.clone();
        damaged[at + 8 + 20] = 1;
        assert_eq!(Extension::parse(&damaged), None);
        // A body that is not whole records.
        let mut damaged = bytes;
        damaged[at + 4..at + 8].copy_from_slice(&40u32.to_le_bytes());
        assert_eq!(Extension::parse(&damaged), None);
    }

    /// A teleport no race of the file's cars can have had refuses the file, and why is told; the
    /// ends of each range read.
    #[test]
    fn a_teleport_out_of_range_is_refused() {
        let read = |t: TeleportRecord| {
            let bytes = one_car(vec![two_teleports()[0], t]).to_bytes();
            (
                Extension::parse(&bytes).is_some(),
                Extension::teleport_problem(&bytes),
            )
        };
        let good = two_teleports()[0];
        let place = |place| TeleportRecord {
            to: TeleportTo::Place(place),
            ..good
        };
        let last_step = MOST_BLOCKS * TENTHS - 1;
        for t in [
            TeleportRecord { clock: 99, ..good },
            TeleportRecord {
                clock: last_step,
                ..good
            },
            TeleportRecord {
                to: TeleportTo::Checkpoint(MOST_CHECKS - 1),
                ..good
            },
            place([-32768.0, 32767.0, 0.0, -720.0]),
        ] {
            assert_eq!(read(t), (true, None), "{t:?}");
        }
        for (t, told) in [
            (TeleportRecord { car: 1, ..good }, "car 1 in a race of 1"),
            (
                TeleportRecord {
                    car: u32::MAX,
                    ..good
                },
                "car 4294967295",
            ),
            (TeleportRecord { clock: 100, ..good }, "step 100"),
            (
                TeleportRecord {
                    clock: last_step + TENTHS,
                    ..good
                },
                "step 104857699",
            ),
            (
                TeleportRecord {
                    to: TeleportTo::Checkpoint(MOST_CHECKS),
                    ..good
                },
                "checkpoint 24576",
            ),
            (place([0.0, 0.0, 32768.0, 0.0]), "no place of a stage"),
            (place([f64::NAN, 0.0, 0.0, 0.0]), "no place of a stage"),
            (place([0.0, 0.0, 0.0, f64::INFINITY]), "no place of a stage"),
        ] {
            let (reads, why) = read(t);
            assert!(!reads, "{t:?}");
            let why = why.expect("the reason");
            assert!(why.contains(told), "{why}");
        }
        assert_eq!(
            Extension::teleport_problem(&one_car(vec![]).to_bytes()),
            None
        );
        assert_eq!(Extension::teleport_problem(&[]), None);
    }

    /// A recording's file with its extension replaced (the teleports added at its end) reads as
    /// the same blocks with the new extension, and the places a viewer's table holds move with
    /// them; a file of another format or a damaged one is not changed.
    #[test]
    fn an_extension_replaced_keeps_the_blocks() {
        for count in [1usize, 3] {
            let file = ReplayFile {
                format: FileFormat::Own,
                header: header(MAGIC, VERSION),
                extension: Some(one_car(vec![])),
                blocks: (0..count).map(|k| block(BLOCK_BYTES, k as u32)).collect(),
            };
            let bytes = file.to_bytes();
            let longer = one_car(two_teleports());
            let spliced = with_extension(&bytes, &longer.to_bytes()).expect("spliced");
            let back = ReplayFile::parse(&spliced).expect("reads");
            assert_eq!(back.extension, Some(longer.clone()));
            assert_eq!(back.blocks, file.blocks);
            assert_eq!(back.header[..EXT_LEN_AT], file.header[..EXT_LEN_AT]);
            // And back: the file as it was.
            let again = with_extension(&spliced, &one_car(vec![]).to_bytes()).expect("spliced");
            assert_eq!(again, bytes);
            // A table of places moves as the file's did.
            let by = (longer.to_bytes().len() - one_car(vec![]).to_bytes().len()) as i64;
            let (index, room) = own_index_place(&bytes).expect("index");
            let pairs = |data: &[u8], at: usize| -> Vec<u32> {
                (0..2 * room)
                    .map(|k| dword_at(data, at + INDEX_HEAD_LEN + 4 * k).expect("pair"))
                    .collect()
            };
            let mut table = pairs(&bytes, index);
            move_places(&mut table, count, by).expect("moved");
            let (new_index, _) = own_index_place(&spliced).expect("index");
            assert_eq!(table, pairs(&spliced, new_index));
        }
        let original = ReplayFile {
            format: FileFormat::Original { extra_tape: true },
            header: header(HEADER_MAGIC, 0x50401),
            extension: None,
            blocks: vec![block(crate::drive::replay_frames::EXTENDED_FRAME_BYTES, 1)],
        };
        assert_eq!(with_extension(&original.to_bytes(), &[]), None);
        assert_eq!(with_extension(&[0u8; 0x500], &[]), None);
        // A place moved before the file's start is refused, nothing moved.
        let mut table = vec![10, 5, 20, 5];
        assert_eq!(move_places(&mut table, 2, -15), None);
        assert_eq!(table, vec![10, 5, 20, 5]);
        assert_eq!(move_places(&mut table, 3, 1), None);
    }

    /// A stage of 50 minutes (3000 blocks, past the first format's 1800) reads in the own format and
    /// is refused in the first format's.
    #[test]
    fn a_long_stage_fits_the_own_index_only() {
        let one = ReplayFile {
            format: FileFormat::Own,
            header: header(MAGIC, VERSION),
            extension: Some(Extension {
                mods: vec![],
                stage: None,
                rally: None,
                program: None,
                rivals: None,
                league: None,
                play: None,
                direction: None,
                arcade: None,
                teleports: Vec::new(),
                runs: Vec::new(),
                rules: None,
                needed_only: false,
                cars: vec![entry(5, flag::PLAYER | flag::LOCAL, "Ann")],
            }),
            blocks: vec![vec![0u8; BLOCK_BYTES]],
        };
        let mut bytes = one.to_bytes();
        let index = bytes.len() - OWN_INDEX_LEN;
        let (place, size) = (
            u32::from_le_bytes(bytes[index + 16..index + 20].try_into().unwrap()),
            u32::from_le_bytes(bytes[index + 20..index + 24].try_into().unwrap()),
        );
        for k in 0..3000usize {
            let at = index + 16 + 8 * k;
            bytes[at..at + 4].copy_from_slice(&place.to_le_bytes());
            bytes[at + 4..at + 8].copy_from_slice(&size.to_le_bytes());
        }
        bytes[index + 8..index + 12].copy_from_slice(&3000u32.to_le_bytes());
        let back = ReplayFile::parse(&bytes).expect("3000 blocks read");
        assert_eq!(back.blocks.len(), 3000);
        // More than the usual index holds is refused.
        bytes[index + 8..index + 12].copy_from_slice(&(BASE_BLOCKS + 1).to_le_bytes());
        assert_eq!(ReplayFile::parse(&bytes), None);
        assert_eq!(OWN_INDEX_LEN, 43_216);
        const { assert!(BASE_BLOCKS > crate::race::replay::MOST_BLOCKS * 2) };
    }

    /// A replay of more blocks than the usual index holds has the long index: its pairs and the
    /// trailer, read back whole; a file of up to `BASE_BLOCKS` blocks keeps the usual index.
    #[test]
    fn a_replay_past_the_usual_index_has_the_long_one() {
        let one = ReplayFile {
            format: FileFormat::Own,
            header: header(MAGIC, VERSION),
            extension: Some(Extension {
                mods: vec![],
                stage: None,
                rally: None,
                program: None,
                rivals: None,
                league: None,
                play: None,
                direction: None,
                arcade: None,
                teleports: Vec::new(),
                runs: Vec::new(),
                rules: None,
                needed_only: false,
                cars: vec![entry(5, flag::PLAYER | flag::LOCAL, "Ann")],
            }),
            blocks: vec![vec![0u8; BLOCK_BYTES]],
        };
        let usual = one.to_bytes();
        assert_eq!(
            own_index_place(&usual),
            Some((usual.len() - OWN_INDEX_LEN, 5400))
        );
        let (place, size) = {
            let index = usual.len() - OWN_INDEX_LEN;
            (
                u32::from_le_bytes(usual[index + 16..index + 20].try_into().unwrap()),
                u32::from_le_bytes(usual[index + 20..index + 24].try_into().unwrap()),
            )
        };
        for blocks in [BASE_BLOCKS, BASE_BLOCKS + 1] {
            let mut bytes = usual[..usual.len() - OWN_INDEX_LEN].to_vec();
            let places: Vec<u32> = (0..blocks).flat_map(|_| [place, size]).collect();
            let index = own_index_bytes(
                [crate::race::replay::INDEX_MAGIC, 0, blocks, 100 * blocks],
                blocks,
                &places,
            );
            assert_eq!(index.len(), own_index_len(blocks));
            bytes.extend(&index);
            let at = bytes.len() - index.len();
            assert_eq!(
                own_index_place(&bytes),
                Some((at, blocks.max(BASE_BLOCKS) as usize))
            );
            let back = ReplayFile::parse(&bytes).expect("the blocks read");
            assert_eq!(back.blocks.len(), blocks as usize);
            // The first block, written again as the file's writer does, is the same bytes.
            assert_eq!(back.blocks[0], one.blocks[0]);
            // A count in the trailer that is not the pairs' is damage, as a missing trailer.
            if blocks > BASE_BLOCKS {
                let mut cut = bytes.clone();
                cut.truncate(cut.len() - 1);
                assert_eq!(ReplayFile::parse(&cut), None);
                let n = bytes.len();
                bytes[n - 8..n - 4].copy_from_slice(&(BASE_BLOCKS).to_le_bytes());
                assert_eq!(ReplayFile::parse(&bytes), None);
            }
        }
        assert_eq!(table_room(0), 6144);
        assert_eq!(table_room(6143), 6144);
        assert_eq!(table_room(6144), 7168);
        assert_eq!(own_index_len(BASE_BLOCKS), OWN_INDEX_LEN);
        assert_eq!(own_index_len(BASE_BLOCKS + 1), 16 + 8 * 5401 + 8);
        assert_eq!(trailer_blocks([0, 0, 0, 0, b'R', b'C', b'L', b'N']), None);
        assert_eq!(
            trailer_blocks([0x19, 0x15, 0, 0, b'R', b'C', b'L', b'N']),
            Some(5401)
        );
    }

    /// A replay made by `to_bytes` of more blocks than the usual index holds reads back.
    #[test]
    fn a_long_replay_written_reads_back() {
        let mut file = ReplayFile {
            format: FileFormat::Own,
            header: header(MAGIC, VERSION),
            extension: Some(Extension {
                mods: vec![],
                stage: None,
                rally: None,
                program: None,
                rivals: None,
                league: None,
                play: None,
                direction: None,
                arcade: None,
                teleports: Vec::new(),
                runs: Vec::new(),
                rules: None,
                needed_only: false,
                cars: vec![entry(5, flag::PLAYER | flag::LOCAL, "Ann")],
            }),
            blocks: vec![],
        };
        let total = BASE_BLOCKS as usize + 3;
        for k in 0..total {
            let mut b = vec![0u8; BLOCK_BYTES];
            b[..4].copy_from_slice(&(k as u32).to_le_bytes());
            file.blocks.push(b);
        }
        let bytes = file.to_bytes();
        let back = ReplayFile::parse(&bytes).expect("a long replay reads");
        assert_eq!(back.blocks.len(), total);
        assert_eq!(
            back.blocks[total - 1][..4],
            (total as u32 - 1).to_le_bytes()
        );
    }

    #[test]
    fn the_originals_files_are_still_read_both_versions() {
        use crate::drive::replay_frames::{EXTENDED_FRAME_BYTES, FRAME_BYTES};
        for (version, len, extra_tape) in [
            (0x50400, FRAME_BYTES, false),
            (0x50401, EXTENDED_FRAME_BYTES, true),
        ] {
            let file = ReplayFile {
                format: FileFormat::Original { extra_tape },
                header: header(HEADER_MAGIC, version),
                extension: None,
                blocks: (0..3).map(|k| block(len, k)).collect(),
            };
            let bytes = file.to_bytes();
            // The first format's header is untouched: nothing at the extension's place.
            assert_eq!(dword_at(&bytes, EXT_LEN_AT), Some(0));
            assert_eq!(bytes[..HEADER_LEN], file.header[..]);
            assert_eq!(ReplayFile::parse(&bytes), Some(file));
        }
    }

    #[test]
    fn the_magics_differ() {
        assert!(is_magic(MAGIC) && !is_magic(HEADER_MAGIC));
        assert!(is_replay_magic(HEADER_MAGIC) && is_replay_magic(MAGIC));
        assert_eq!(&MAGIC.to_le_bytes(), b"RC2R");
        assert_eq!(BLOCK_BYTES, 0x2E50 + TAIL_BYTES);
    }

    fn mod_record(id: &str, areas: &[crate::mods::fingerprint::Area]) -> ModRecord {
        ModRecord {
            id: crate::mods::id::ModId::new(id).unwrap(),
            version: crate::mods::manifest::Version {
                major: 1,
                minor: 2,
                patch: 3,
            },
            fingerprint: crate::mods::fingerprint::Fingerprint(0x0123_4567_89AB_CDEF),
            areas: ModRecord::area_bits(areas.iter().copied()),
            settings: Vec::new(),
        }
    }

    /// A race made with no mod is written as it always was (no section, the first version).
    #[test]
    fn a_vanilla_extension_has_no_mods_section_and_the_old_version() {
        let ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        let bytes = ext.to_bytes();
        assert!(!bytes.windows(4).any(|w| w == b"MODS"));
        assert_eq!(ext.version(), VERSION);
        assert_eq!(Extension::parse(&bytes), Some(ext));
    }

    #[test]
    fn the_mods_rally_is_kept_by_its_content_id() {
        use crate::mods::fingerprint::Area;
        let mut ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL, "Ann")],
            mods: vec![mod_record("wales", &[Area::Tables])],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        assert!(!ext.to_bytes().windows(4).any(|w| w == b"RALY"));
        ext.rally = Some("wales:tour".parse().unwrap());
        let bytes = ext.to_bytes();
        let at = bytes.windows(4).position(|w| w == b"RALY").unwrap();
        assert_eq!(&bytes[at + 8..at + 18], b"wales:tour");
        assert_eq!(Extension::parse(&bytes).unwrap().rally, ext.rally);
        // A rally that is not a content id damages the extension.
        let mut bad = bytes.clone();
        bad[at + 8] = b'W';
        assert!(Extension::parse(&bad).is_none());
    }

    #[test]
    fn a_car_a_mod_adds_is_kept_beside_its_model_by_its_content_id() {
        use crate::mods::fingerprint::Area;
        let mut ext = Extension {
            cars: vec![
                entry(5, flag::PLAYER | flag::LOCAL, "Ann"),
                entry(7, flag::COMPUTER | flag::LOCAL, "Computer 1"),
            ],
            mods: vec![mod_record("wales", &[Area::Tables])],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        // Nothing but the game's cars: no section, so the file is as it always was.
        assert!(!ext.to_bytes().windows(4).any(|w| w == b"CARX"));
        ext.cars[0].added = Some("wales:fast_one".parse().unwrap());
        let bytes = ext.to_bytes();
        let at = bytes.windows(4).position(|w| w == b"CARX").unwrap();
        assert_eq!(&bytes[at + 8 + 8..at + 8 + 8 + 14], b"wales:fast_one");
        let back = Extension::parse(&bytes).unwrap();
        assert_eq!(back, ext);
        // The model stays where the game keeps it.
        assert_eq!(back.cars[0].kind, 5);
        assert_eq!(back.cars[1].added, None);
        // A car that does not exist, or an id that is none, damages the extension.
        let mut bad = bytes.clone();
        bad[at + 8 + 4] = 9;
        assert!(Extension::parse(&bad).is_none());
        let mut bad = bytes.clone();
        bad[at + 8 + 8] = b'W';
        assert!(Extension::parse(&bad).is_none());
    }

    #[test]
    fn the_mods_section_round_trips_and_the_version_follows_the_behaviour() {
        use crate::mods::fingerprint::Area;
        let mut ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![mod_record("skins", &[Area::Pictures, Area::Sounds])],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        // Looks only: the first version stays, so an older program still plays it.
        assert_eq!(ext.version(), VERSION);
        assert_eq!(Extension::parse(&ext.to_bytes()), Some(ext.clone()));
        ext.mods.push(mod_record("wales", &[Area::Courses]));
        assert_eq!(ext.version(), VERSION_MODDED);
        let back = Extension::parse(&ext.to_bytes()).expect("reads");
        assert_eq!(back, ext);
        // A damaged section refuses the whole extension.
        let mut bytes = ext.to_bytes();
        let at = bytes.windows(4).position(|w| w == b"MODS").unwrap();
        bytes[at + 8] = 200;
        assert_eq!(Extension::parse(&bytes), None);
    }

    #[test]
    fn a_file_says_when_its_mods_are_only_those_the_race_needed() {
        use crate::mods::fingerprint::Area;
        let mut ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![mod_record("wales", &[Area::Courses])],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        // An older file (every mod in force) has no mark.
        assert!(!ext.to_bytes().windows(4).any(|w| w == b"MNED"));
        ext.needed_only = true;
        let bytes = ext.to_bytes();
        assert!(bytes.windows(4).any(|w| w == b"MNED"));
        assert_eq!(Extension::parse(&bytes), Some(ext.clone()));
        // No mod needed: nothing is written, the file is the game's own.
        ext.mods.clear();
        assert!(
            !ext.to_bytes()
                .windows(4)
                .any(|w| w == b"MNED" || w == b"MODS")
        );
        assert_eq!(ext.version(), VERSION);
    }

    /// A race on a course a program built keeps the program's record, and its file is of the modded
    /// version; a record this game cannot read refuses the extension (its course would be
    /// another one).
    #[test]
    fn the_program_of_a_course_round_trips_and_makes_the_file_modded() {
        use crate::programs::key::{Digest, HOST_REVISION};
        let program = ProgramRecord {
            mod_id: "connected".into(),
            rally: "connected:wales".into(),
            module: Digest::of(b"m"),
            api: 1,
            host_revision: HOST_REVISION,
            args: vec![("seed".into(), 7)],
            stages: vec![crate::programs::output::StageInput::game(41, false)],
            document: Some("wales_fwd".into()),
            course: Digest::of(b"course"),
            rules: crate::mods::rally::ResolvedRules {
                damage: crate::mods::rally::Damage::AsStage,
                tyres: false,
            },
        };
        let mut ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: Some(program),
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        assert_eq!(ext.version(), VERSION_MODDED);
        assert!(!ext.fits_old_format());
        assert_eq!(Extension::parse(&ext.to_bytes()), Some(ext.clone()));
        let mut bytes = ext.to_bytes();
        let at = bytes.windows(4).position(|w| w == b"PROG").unwrap();
        bytes[at + 8] = 9;
        assert_eq!(Extension::parse(&bytes), None);
        ext.program = None;
        assert_eq!(ext.version(), VERSION);
        assert!(!ext.to_bytes().windows(4).any(|w| w == b"PROG"));
    }

    /// A race on a mod's stage keeps the stage's content id, and its file is of the modded version,
    /// which a program that does not know the section refuses.
    #[test]
    fn the_stage_of_a_mod_round_trips_and_makes_the_file_modded() {
        let mut ext = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: Some("flats:flat".parse().unwrap()),
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        assert_eq!(ext.version(), VERSION_MODDED);
        assert!(!ext.fits_old_format());
        assert_eq!(Extension::parse(&ext.to_bytes()), Some(ext.clone()));
        ext.stage = None;
        assert_eq!(ext.version(), VERSION);
        // A stage name that is not an id damages the section.
        let mut bytes = Extension {
            stage: Some("flats:flat".parse().unwrap()),
            ..ext
        }
        .to_bytes();
        let at = bytes.windows(4).position(|w| w == b"STGE").unwrap();
        bytes[at + 8] = b'F';
        assert_eq!(Extension::parse(&bytes), None);
    }

    #[test]
    fn a_modded_file_has_its_own_version_and_reads_back() {
        use crate::mods::fingerprint::Area;
        let extension = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL, "Ann")],
            mods: vec![mod_record("wales", &[Area::Courses])],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        let file = ReplayFile {
            format: FileFormat::Own,
            header: header(MAGIC, extension.version()),
            extension: Some(extension),
            blocks: vec![block(BLOCK_BYTES, 1)],
        };
        let back = ReplayFile::parse(&file.to_bytes()).expect("reads");
        assert_eq!(dword_at(&back.header, 8), Some(VERSION_MODDED));
        assert_eq!(back.extension, file.extension);
        assert!(is_own_version(VERSION_MODDED) && !is_own_version(0x0002_0003));
        assert!(is_own_version(VERSION_RULES));
    }

    /// A file whose index points past its end (or whose numbers would wrap when added) is
    /// refused, whatever its place and size.
    #[test]
    fn an_index_entry_past_the_file_is_refused() {
        let one = ReplayFile {
            format: FileFormat::Own,
            header: header(MAGIC, VERSION),
            extension: Some(Extension {
                rivals: None,
                league: None,
                play: None,
                direction: None,
                arcade: None,
                teleports: Vec::new(),
                runs: Vec::new(),
                rules: None,
                needed_only: false,
                mods: vec![],
                stage: None,
                rally: None,
                program: None,
                cars: vec![entry(5, flag::PLAYER | flag::LOCAL, "Ann")],
            }),
            blocks: vec![vec![0u8; BLOCK_BYTES]],
        };
        let good = one.to_bytes();
        assert!(ReplayFile::parse(&good).is_some());
        let index = good.len() - OWN_INDEX_LEN;
        for (place, size) in [
            (u32::MAX, 1u32),
            (u32::MAX, u32::MAX),
            (u32::MAX, (-1i32) as u32),
            (0, i32::MAX as u32),
            (0, i32::MIN as u32 + 1),
            (good.len() as u32, 1),
        ] {
            let mut bytes = good.clone();
            bytes[index + 16..index + 20].copy_from_slice(&place.to_le_bytes());
            bytes[index + 20..index + 24].copy_from_slice(&size.to_le_bytes());
            assert_eq!(ReplayFile::parse(&bytes), None, "{place:#x} {size:#x}");
        }
        // An extension longer than the file.
        let mut bytes = good.clone();
        bytes[EXT_LEN_AT..EXT_LEN_AT + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(ReplayFile::parse(&bytes), None);
    }

    #[test]
    fn a_race_with_changed_cars_keeps_them_and_a_damaged_record_refuses_the_file() {
        use crate::programs::race_setup::Boosts;
        let plain = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        let record = |boosts: Boosts| PlayRecord {
            boosts: vec![boosts],
            look: None,
            fall: None,
        };
        assert_eq!(plain.version(), VERSION);
        assert!(!plain.to_bytes().windows(4).any(|w| w == b"PLAY"));
        // A record that changes nothing is not written, so an old reader reads the file.
        let neutral = Extension {
            play: Some(record(Boosts::NEUTRAL)),
            ..plain.clone()
        };
        assert_eq!(neutral.version(), VERSION);
        assert_eq!(neutral.to_bytes(), plain.to_bytes());
        let boosted = Extension {
            play: Some(record(Boosts {
                power: 1200,
                brakes: 900,
                ..Boosts::NEUTRAL
            })),
            ..plain.clone()
        };
        // A program that does not know the section must not play the race as the game's own.
        assert_eq!(boosted.version(), VERSION_MODDED);
        let bytes = boosted.to_bytes();
        assert_eq!(Extension::parse(&bytes), Some(boosted));
        assert_eq!(Extension::play_problem(&bytes), None);
        let at = bytes.windows(4).position(|w| w == b"PLAY").expect("PLAY") + 8;
        let mut damaged = bytes.clone();
        // A record of a version this game does not read: the file is refused, and why is told.
        damaged[at] = 0xFF;
        assert_eq!(Extension::parse(&damaged), None);
        let why = Extension::play_problem(&damaged).expect("the reason");
        assert!(
            why.contains("version 255") && why.contains("newer"),
            "{why}"
        );
        assert_eq!(Extension::play_problem(&plain.to_bytes()), None);
    }

    /// The way the stage was driven comes back as written; a file without it, or with a damaged
    /// one, has none.
    #[test]
    fn the_stages_way_comes_back() {
        let ext = |direction| Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        for way in [Some(0), Some(1), None] {
            let read = Extension::parse(&ext(way).to_bytes()).expect("reads");
            assert_eq!(read.direction, way);
            assert_eq!(ext(way).version(), VERSION);
        }
        let mut damaged = ext(Some(1)).to_bytes();
        let at = damaged.windows(4).position(|w| w == b"DIRN").expect("DIRN") + 4;
        // A body of two bytes (still padded to the dword the value took).
        damaged[at..at + 4].copy_from_slice(&2u32.to_le_bytes());
        let read = Extension::parse(&damaged).expect("reads");
        assert_eq!(read.direction, None);
    }

    /// An arcade race's set-up comes back as written, a mod's level's own settings with it; a
    /// file without it has none, and a damaged one is not read (the race would be another).
    #[test]
    fn an_arcade_races_set_up_comes_back() {
        let ext = |arcade| Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: Some(1),
            arcade,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        let game = ArcadeRecord {
            level: 2,
            stage: 4,
            shift: 0,
            own: ArcadeLevel::default(),
        };
        let modded = ArcadeRecord {
            level: 0,
            stage: 5,
            shift: 3,
            own: ArcadeLevel {
                rivals: Some(85),
                pace: Some((990, 700)),
                clock: Some(840),
            },
        };
        for arcade in [Some(game), Some(modded), None] {
            let read = Extension::parse(&ext(arcade).to_bytes()).expect("reads");
            assert_eq!(read.arcade, arcade);
            assert_eq!(read.direction, Some(1));
        }
        let mut damaged = ext(Some(modded)).to_bytes();
        let at = damaged.windows(4).position(|w| w == b"ARCD").expect("ARCD") + 4;
        damaged[at..at + 4].copy_from_slice(&8u32.to_le_bytes());
        assert_eq!(Extension::parse(&damaged), None);
        let mut half_pace = ext(Some(modded)).to_bytes();
        let pace_last = half_pace
            .windows(4)
            .position(|w| w == b"ARCD")
            .expect("ARCD")
            + 8
            + 20;
        half_pace[pace_last..pace_last + 4].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(Extension::parse(&half_pace), None);
    }

    #[test]
    fn a_durable_car_alone_makes_the_replay_a_changed_one_and_comes_back() {
        use crate::programs::race_setup::Boosts;
        let durable = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: Some(PlayRecord {
                boosts: vec![Boosts {
                    durability: 250,
                    ..Boosts::NEUTRAL
                }],
                look: None,
                fall: None,
            }),
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        assert_eq!(durable.version(), VERSION_MODDED);
        let read = Extension::parse(&durable.to_bytes()).expect("reads");
        assert_eq!(read.play.expect("PLAY").boosts[0].durability, 250);
    }

    #[test]
    fn a_replay_with_the_first_version_of_the_changed_cars_plays_them_as_durable_as_they_are() {
        use crate::programs::race_setup::Boosts;
        let boosts = Boosts {
            power: 1200,
            grip: 1000,
            brakes: 900,
            durability: 1000,
        };
        let now = Extension {
            cars: vec![entry(5, flag::PLAYER | flag::LOCAL | flag::OWN, "Ann")],
            mods: vec![],
            stage: None,
            rally: None,
            program: None,
            rivals: None,
            league: None,
            play: Some(PlayRecord {
                boosts: vec![boosts],
                look: None,
                fall: None,
            }),
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        };
        // The same extension as a game before the durability wrote it: the section's body is the
        // version 1, one car, three boosts.
        let mut old = Extension {
            play: None,
            ..now.clone()
        }
        .to_bytes();
        let mut body = Vec::new();
        for word in [1u32, 1] {
            body.extend(word.to_le_bytes());
        }
        for boost in [1200u16, 1000, 900] {
            body.extend(boost.to_le_bytes());
        }
        put_section(&mut old, TAG_PLAY, &body);
        assert_eq!(Extension::parse(&old), Some(now));
    }
}
