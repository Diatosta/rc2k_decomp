//! The packed string table and the two string-pointer tables the string functions read.

use crate::errors::BadInput;
use crate::memory::place::Run;
use rc2k_core::strings::table::StringTable;

// The string table pointer is not kept: the table is always read from `Lexicon::published`.

/// The ids of the texts the game keeps in its own variables (the pointer table indexed by the id):
/// The build notice, the screens' text buffers, the drive rows, the installer's languages and the
/// credits.
pub const MADE_TEXT_IDS: core::ops::Range<u32> = 0x1000..0x1040;

/// Which made text it is: the owner holding it and the text's number there. The menus' texts run
/// on to their NUL inside the variable, which may be past the field they start in; the
/// installer's are values of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeText {
    /// The build notice's first text, its second, and the second's second line.
    Notice(NoticeLine),
    /// The stage headings, by number.
    StageHeading(usize),
    /// The page numbers, by number.
    PageNumber(usize),
    /// The drive rows, by number.
    DriveRow(usize),
    /// The installer's languages found, by number.
    Language(usize),
    /// The installer's credits, by number.
    Credit(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLine {
    First,
    Second,
    SecondTail,
}

/// Where the made text of `id` is. An id off `MADE_TEXT_IDS` has no text.
pub fn made_place(id: u32) -> Result<MadeText, BadInput> {
    if !MADE_TEXT_IDS.contains(&id) {
        return Err(BadInput("a string id's text at no place"));
    }
    let n = (id - MADE_TEXT_IDS.start) as usize;
    Ok(match n {
        0 => MadeText::Notice(NoticeLine::First),
        1 => MadeText::Notice(NoticeLine::Second),
        2 => MadeText::Notice(NoticeLine::SecondTail),
        3..=6 => MadeText::StageHeading(n - 3),
        7..=16 => MadeText::PageNumber(n - 7),
        17..=42 => MadeText::DriveRow(n - 17),
        43..=51 => MadeText::Language(n - 43),
        _ => MadeText::Credit(n - 52),
    })
}

impl MadeText {
    /// The menus' text's byte in its variable, counted from the first of the buffers in `chain`;
    /// `None` for an installer's text.
    pub fn offset(self, chain: &[&dyn Run]) -> Option<usize> {
        // The bytes before the chain's buffer `n`.
        let before = |n: usize| chain[..n].iter().map(|buffer| buffer.len()).sum::<usize>();
        match self {
            MadeText::Notice(NoticeLine::First) => Some(0),
            MadeText::Notice(NoticeLine::Second) => Some(before(1)),
            MadeText::Notice(NoticeLine::SecondTail) => Some(before(1) + 0x36),
            MadeText::StageHeading(i) => Some(before(1) * i),
            MadeText::PageNumber(i) => Some(before(5) + 4 * i),
            MadeText::DriveRow(_) | MadeText::Language(_) | MadeText::Credit(_) => None,
        }
    }
}

/// The owner of the variables the menus' made texts live in (the build notice and the screens'
/// text buffers): the front end implements it, so that building the texts does not depend on it.
pub trait MadeTextBuffers {
    /// The buffers of `text` from the one it is counted from, in memory order, a text running on
    /// past its field into the next; `None` when `text` is not in this owner's variables.
    fn chain(&self, text: MadeText) -> Option<Vec<&dyn Run>>;
}

/// The owner of the installer's made texts (the drive rows, the languages found, the credits).
pub trait InstallMadeTexts {
    /// The text of `text`, up to its end; `None` when `text` is not one of the installer's.
    fn text(&self, text: MadeText) -> Option<Vec<u8>>;
}

/// The text of the made text `id`, up to its NUL (left out).
pub fn made_text(
    menus: &dyn MadeTextBuffers,
    install: &dyn InstallMadeTexts,
    id: u32,
) -> Result<Vec<u8>, BadInput> {
    let place = made_place(id)?;
    if let Some(chain) = menus.chain(place) {
        let offset = place.offset(&chain).ok_or(BadInput(
            "a made text with no place in the menus' variables",
        ))?;
        return text_across(&chain, offset);
    }
    install
        .text(place)
        .ok_or(BadInput("a made text in no owner's variables"))
}

/// The bytes from `offset` into the first of `buffers` to the first NUL (left out); the text runs
/// on past the field it starts in, so the buffers that follow one another are the limit.
fn text_across(buffers: &[&dyn Run], offset: usize) -> Result<Vec<u8>, BadInput> {
    let mut text = Vec::new();
    let mut skip = offset;
    for buffer in buffers {
        let len = buffer.len();
        if skip >= len {
            skip -= len;
            continue;
        }
        for at in skip..len {
            match buffer.get(at) {
                0 => return Ok(text),
                byte => text.push(byte),
            }
        }
        skip = 0;
    }
    Err(BadInput("a string without its end in its block"))
}

/// The text in the driver names' block at byte `slot` (a driver name's slot value), up to its NUL
/// (left out).
pub(super) fn driver_name_text(
    strings: &crate::strings::owner::Strings,
    slot: u32,
) -> Result<Vec<u8>, BadInput> {
    use crate::strings::owner::NAMES_SIZE;
    let names = &strings.drivers.names;
    let mut text = Vec::new();
    for at in slot as usize..NAMES_SIZE {
        match names.get(at) {
            0 => return Ok(text),
            b => text.push(b),
        }
    }
    Err(BadInput("a string without its end in its block"))
}

/// The offset in `drivers.names` of the name of driver-name id `id` (`POINTER_IDS`), 0 for none:
/// The pointer slot each id has.
pub(super) fn driver_name_slot(
    strings: &crate::strings::owner::Strings,
    id: u32,
) -> Result<u32, BadInput> {
    let ids = rc2k_core::strings::table::POINTER_IDS;
    if !ids.contains(&id) {
        return Err(BadInput("a driver name's id off the names"));
    }
    let slot = (id - ids.start()) as usize;
    Ok(strings.drivers.names.get_u32(4 * slot))
}

/// The lexicon's room: where `language::compile_lexicon` puts the table.
pub(super) const LEXICON_ROOM: usize = rc2k_core::strings::lexicon::TABLE_ROOM;

/// The lexicon's room, all of it.
pub fn lexicon_bytes(strings: &crate::strings::owner::Strings) -> Result<Vec<u8>, BadInput> {
    strings
        .lexicon
        .room
        .read_at(0, LEXICON_ROOM, "the lexicon's room")
}

/// `table` written from the start of the lexicon's room.
pub fn write_lexicon(
    strings: &crate::strings::owner::Strings,
    table: &[u8],
) -> Result<(), BadInput> {
    strings
        .lexicon
        .room
        .write_at(0, table, "the lexicon's room")
}

/// Makes the room's bytes the table the game reads. Called at most twice, while the language loads
/// (compiled, then corrected), so the copies kept for the program's life stay small.
pub fn publish(strings: &crate::strings::owner::Strings) -> Result<(), BadInput> {
    let copy = lexicon_bytes(strings)?;
    *strings
        .lexicon
        .published
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Vec::leak(copy));
    Ok(())
}

/// The table the game reads, as the core reads it: `None` before the language is loaded.
pub fn table(strings: &crate::strings::owner::Strings) -> Option<StringTable<'static>> {
    strings
        .lexicon
        .published
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .map(StringTable::new)
}
