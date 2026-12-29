//! The saved game of this project's own format, written beside the original's (`svgameNN`) as
//! `svgameNN.rc2s`, and the one read back. Where the original's file is one fixed block, this one is
//! a head and sections, so what a saved game needs besides the state (the mods the game was
//! played with) has a place:
//!
//! - the head, 0x30 bytes: "RC2S", 0, the version (`VERSION`, or `VERSION_MODDED`), the time
//!   written (the original's packed minute), the slot's name (0x20 bytes);
//! - sections of (tag, length, bytes), each padded to a dword, so that a later version can add
//!   sections and an older reader skips what it does not know: `GAME` (the saved state, as
//!   `saves::savegame` has it, `savegame::LEN` bytes), `REST` (what the original's file holds
//!   after the state, only when any of it is not zero) and `MODS` (the mods in force, only when
//!   there were any) and `RALY` (the content id of the mod's rally the game was played in, only
//!   when it was one).
//!
//! A game played with no mod that changes play fits the original's format too: the original's
//! file is written as well and the two hold the same game (`OwnSave::from_original` and
//! `OwnSave::to_original` are each other's inverse). A game played with such a mod is written
//! in this format only, as a program that does not know mods would load it with the wrong
//! content.

use super::kept::{SAVEGAME, SAVEGAME_VERSION, slot_head};
use super::savegame::LEN;
use crate::mods::id::ContentId;
use crate::mods::record::{self, ModRecord};

/// The first four bytes of the file.
pub const MAGIC: [u8; 4] = *b"RC2S";
/// The head's version of a game played with no mod that changes play, and of one played with such a
/// mod.
pub const VERSION: u32 = 0x0001_0000;
pub const VERSION_MODDED: u32 = 0x0001_0001;
/// The head's length.
pub const HEAD_LEN: usize = 0x30;
/// The original's file: its length and where its state starts.
pub const ORIGINAL_LEN: usize = 0x8000;
const STATE_AT: usize = 0x30;
/// What the original's file holds after the state.
const REST_LEN: usize = ORIGINAL_LEN - STATE_AT - LEN;
/// A slot's name.
pub const NAME_LEN: usize = 0x20;
/// The file name's ending after the original's name.
pub const SUFFIX: &str = ".rc2s";

const TAG_GAME: [u8; 4] = *b"GAME";
const TAG_REST: [u8; 4] = *b"REST";
const TAG_MODS: [u8; 4] = *b"MODS";
const TAG_RALLY: [u8; 4] = *b"RALY";

/// A saved game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnSave {
    /// The time written, packed to the minute.
    pub time: u32,
    pub name: [u8; NAME_LEN],
    /// The state (`savegame::LEN` bytes).
    pub state: Vec<u8>,
    /// What follows the state in the original's file (`REST_LEN` bytes).
    pub rest: Vec<u8>,
    /// The mods in force while the game was played.
    pub mods: Vec<ModRecord>,
    /// The rally a mod adds that the game was played in (none: the game's own events).
    pub rally: Option<ContentId>,
}

fn put_section(out: &mut Vec<u8>, tag: [u8; 4], body: &[u8]) {
    out.extend(tag);
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out.resize(out.len().next_multiple_of(4), 0);
}

impl OwnSave {
    /// The saved game of an original file (`ORIGINAL_LEN` bytes with the original's head); none
    /// for anything else.
    pub fn from_original(file: &[u8]) -> Option<Self> {
        let name = super::kept::slot_name(file, SAVEGAME, SAVEGAME_VERSION)?;
        if file.len() != ORIGINAL_LEN {
            return None;
        }
        Some(OwnSave {
            time: u32::from_le_bytes(file[0xC..0x10].try_into().ok()?),
            name,
            state: file[STATE_AT..STATE_AT + LEN].to_vec(),
            rest: file[STATE_AT + LEN..].to_vec(),
            mods: Vec::new(),
            rally: None,
        })
    }

    /// The original's file of this game, as it was written (or would be).
    pub fn to_original(&self) -> Vec<u8> {
        let mut out = slot_head(SAVEGAME, SAVEGAME_VERSION, self.time, &self.name).to_vec();
        out.extend(&self.state);
        out.extend(&self.rest);
        out.resize(ORIGINAL_LEN, 0);
        out
    }

    /// Whether a mod that changes how the game plays was in force.
    pub fn changes_play(&self) -> bool {
        self.mods.iter().any(ModRecord::changes_play)
    }

    /// Whether the original's format can hold the game: no mod changed how it plays.
    pub fn fits_original(&self) -> bool {
        !self.changes_play()
    }

    /// The file's version.
    pub fn version(&self) -> u32 {
        if self.changes_play() {
            VERSION_MODDED
        } else {
            VERSION
        }
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(ORIGINAL_LEN);
        out.extend(MAGIC);
        out.extend(0u32.to_le_bytes());
        out.extend(self.version().to_le_bytes());
        out.extend(self.time.to_le_bytes());
        out.extend(self.name);
        put_section(&mut out, TAG_GAME, &self.state);
        if self.rest.iter().any(|&b| b != 0) {
            put_section(&mut out, TAG_REST, &self.rest);
        }
        if !self.mods.is_empty() {
            put_section(&mut out, TAG_MODS, &record::to_bytes(&self.mods));
        }
        if let Some(rally) = &self.rally {
            put_section(&mut out, TAG_RALLY, &record::rally_to_bytes(rally));
        }
        out
    }

    /// The saved game of a file's bytes: the sections it knows read, the others skipped; none for
    /// a file of another kind or version, or one whose state is missing or damaged.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let head = bytes.get(..HEAD_LEN)?;
        let word = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().expect("4 bytes"));
        if head[..4] != MAGIC || !matches!(word(8), VERSION | VERSION_MODDED) {
            return None;
        }
        let (mut state, mut rest, mut mods, mut rally) =
            (None, vec![0u8; REST_LEN], Vec::new(), None);
        let mut at = HEAD_LEN;
        while at + 8 <= bytes.len() {
            let tag: [u8; 4] = bytes[at..at + 4].try_into().ok()?;
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
            let body = bytes.get(at + 8..at + 8 + len)?;
            at += 8 + len.next_multiple_of(4);
            match tag {
                TAG_GAME => state = (body.len() == LEN).then(|| body.to_vec()),
                TAG_REST => {
                    if body.len() != REST_LEN {
                        return None;
                    }
                    rest = body.to_vec();
                }
                TAG_MODS => mods = record::from_bytes(body)?,
                TAG_RALLY => rally = Some(record::rally_from_bytes(body)?),
                _ => {}
            }
        }
        Some(OwnSave {
            time: word(0xC),
            name: head[0x10..HEAD_LEN].try_into().ok()?,
            state: state?,
            rest,
            mods,
            rally,
        })
    }
}

/// Which of the two files of a slot is the game to take: the own one, unless the original's is
/// from a later minute (a program that does not know this format wrote it after).
pub fn newer_is_original(own_time: u32, original_time: u32) -> bool {
    original_time > own_time
}

/// The time and name of the game a slot's two files stand for, from each file's head (none: no
/// such file, or not a saved game): the own one's, unless the original's is from a later minute.
pub fn head_to_take<Name>(
    original: Option<(u32, Name)>,
    own: Option<(u32, Name)>,
) -> Option<(u32, Name)> {
    match (original, own) {
        (Some(original), Some(own)) if newer_is_original(own.0, original.0) => Some(original),
        (original, own) => own.or(original),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slots_head_is_its_own_files_unless_the_original_is_later() {
        assert_eq!(head_to_take::<u8>(None, None), None);
        // A game saved with mods has only the own file.
        assert_eq!(head_to_take(None, Some((5, 'o'))), Some((5, 'o')));
        assert_eq!(head_to_take(Some((5, 'g')), None), Some((5, 'g')));
        assert_eq!(head_to_take(Some((5, 'g')), Some((5, 'o'))), Some((5, 'o')));
        assert_eq!(head_to_take(Some((6, 'g')), Some((5, 'o'))), Some((6, 'g')));
    }
    use crate::mods::fingerprint::{Area, Fingerprint};
    use crate::mods::id::ModId;
    use crate::mods::manifest::Version;

    /// An original file with every byte different, as a game's state is.
    fn original(rest: u8) -> Vec<u8> {
        let mut f = slot_head(SAVEGAME, SAVEGAME_VERSION, 0x0F8A_1234, &[b'x'; NAME_LEN]).to_vec();
        f.extend((0..LEN).map(|n| (n.wrapping_mul(2_654_435_761) >> 11) as u8));
        f.extend(vec![rest; REST_LEN]);
        f
    }

    fn mod_of(areas: &[Area]) -> ModRecord {
        ModRecord {
            id: ModId::new("wales").unwrap(),
            version: Version {
                major: 1,
                minor: 0,
                patch: 0,
            },
            fingerprint: Fingerprint(5),
            areas: ModRecord::area_bits(areas.iter().copied()),
            settings: Vec::new(),
        }
    }

    #[test]
    fn the_sizes_agree() {
        assert_eq!(STATE_AT + LEN + REST_LEN, ORIGINAL_LEN);
        assert_eq!(REST_LEN, 0xD74);
    }

    /// Every field of the original's file survives the trip to this format and back: the head, the
    /// name, the time, the whole state and what follows it.
    #[test]
    fn an_original_file_goes_to_the_own_format_and_back_byte_for_byte() {
        for rest in [0, 0x5A] {
            let file = original(rest);
            let own = OwnSave::from_original(&file).expect("an original file");
            assert_eq!(own.time, 0x0F8A_1234);
            assert_eq!(own.name, [b'x'; NAME_LEN]);
            let read = OwnSave::parse(&own.to_bytes()).expect("reads");
            assert_eq!(read, own);
            assert_eq!(read.to_original(), file, "rest {rest:#x}");
        }
    }

    #[test]
    fn a_game_without_mods_has_no_mods_section_and_the_first_version() {
        let own = OwnSave::from_original(&original(0)).unwrap();
        let bytes = own.to_bytes();
        assert_eq!(&bytes[..4], b"RC2S");
        assert_eq!(&bytes[8..12], &VERSION.to_le_bytes());
        assert!(!bytes.windows(4).any(|w| w == b"MODS" || w == b"REST"));
        assert!(own.fits_original());
    }

    #[test]
    fn mods_are_kept_and_one_that_changes_play_keeps_the_game_out_of_the_original() {
        let mut own = OwnSave::from_original(&original(0)).unwrap();
        own.mods = vec![mod_of(&[Area::Pictures])];
        assert!(own.fits_original() && own.version() == VERSION);
        assert_eq!(OwnSave::parse(&own.to_bytes()), Some(own.clone()));
        own.mods.push(mod_of(&[Area::Courses]));
        assert!(!own.fits_original());
        assert_eq!(own.version(), VERSION_MODDED);
        assert_eq!(OwnSave::parse(&own.to_bytes()), Some(own));
    }

    #[test]
    fn the_mods_rally_is_kept_by_its_content_id() {
        let mut own = OwnSave::from_original(&original(0)).unwrap();
        assert!(!own.to_bytes().windows(4).any(|w| w == b"RALY"));
        own.mods = vec![mod_of(&[Area::Tables])];
        own.rally = Some("wales:tour".parse().unwrap());
        let bytes = own.to_bytes();
        let at = bytes.windows(4).position(|w| w == b"RALY").unwrap();
        assert_eq!(&bytes[at + 8..at + 18], b"wales:tour");
        assert_eq!(OwnSave::parse(&bytes), Some(own));
    }

    #[test]
    fn a_later_section_is_skipped_and_a_damaged_file_is_not_read() {
        let own = OwnSave::from_original(&original(0)).unwrap();
        let mut bytes = own.to_bytes();
        bytes.extend(*b"NEWS");
        bytes.extend(3u32.to_le_bytes());
        bytes.extend([1, 2, 3, 0]);
        assert_eq!(OwnSave::parse(&bytes), Some(own.clone()));
        let good = own.to_bytes();
        assert!(OwnSave::parse(&good[..good.len() - 1]).is_none());
        assert!(OwnSave::parse(&good[..0x20]).is_none());
        let mut wrong = good.clone();
        wrong[0] = b'X';
        assert!(OwnSave::parse(&wrong).is_none());
        let mut version = good;
        version[8] = 9;
        assert!(OwnSave::parse(&version).is_none());
        // No state, no game.
        let mut none = good_head(&own);
        none.extend(*b"NEWS");
        none.extend(0u32.to_le_bytes());
        assert!(OwnSave::parse(&none).is_none());
    }

    fn good_head(own: &OwnSave) -> Vec<u8> {
        own.to_bytes()[..HEAD_LEN].to_vec()
    }

    #[test]
    fn a_file_that_is_not_the_originals_is_not_converted() {
        let mut short = original(0);
        short.pop();
        assert!(OwnSave::from_original(&short).is_none());
        let mut wrong = original(0);
        wrong[8] = 0;
        assert!(OwnSave::from_original(&wrong).is_none());
    }

    #[test]
    fn the_later_file_is_the_game() {
        assert!(newer_is_original(5, 6));
        assert!(!newer_is_original(5, 5));
        assert!(!newer_is_original(6, 5));
    }
}
