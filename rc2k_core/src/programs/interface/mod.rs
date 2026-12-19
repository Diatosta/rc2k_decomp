//! What an interface program (menus, pages, the HUD) returns, checked before any other code sees
//! it. Everything from a program is untrusted: every byte count, record count, text, enum code and
//! number is checked against its limit (`rc2k_program::limits`) and refused with its reason, never
//! clamped or skipped. A tag outside the event's own set is refused too: a presentation event
//! cannot even say what a play event says.
//!
//! One decoder per reply: `registration`, `entries`, `action`, `page`, `draw`, and the query's
//! arguments (`query`).

pub mod action;
pub mod calls;
pub mod debug;
pub mod draw;
pub mod entries;
pub mod hud_words;
pub mod page;
pub mod page_rows;
pub mod picker;
pub mod query;
pub mod registration;
pub mod reply;
pub mod screen;
pub mod start;
pub mod text;

use super::Refusal;
use rc2k_program::block::{Block, BlockError};
use rc2k_program::wire::Rec;

/// A handler's answer as a block. No bytes at all are a block with no records: a handler with
/// nothing to say may answer with an empty `Vec`.
pub(crate) fn reply_block(bytes: &[u8]) -> Result<Block<'_>, Refusal> {
    if bytes.is_empty() {
        return Ok(Block::empty());
    }
    Block::parse(bytes).map_err(block_problem)
}

/// Checks `bytes` as a block of at most `most_bytes` whose every record has one of `tags`.
pub(crate) fn open_block<'a>(
    bytes: &'a [u8],
    most_bytes: usize,
    tags: &[u16],
) -> Result<Block<'a>, Refusal> {
    if bytes.len() > most_bytes {
        return Err(Refusal::new(format!(
            "is {} bytes, more than the {most_bytes} allowed",
            bytes.len()
        )));
    }
    let block = reply_block(bytes)?;
    for record in block.records() {
        if !tags.contains(&record.tag) {
            return Err(Refusal::new(format!(
                "has the record {}, which this event does not take",
                rc2k_program::tags::described(record.tag)
            )));
        }
    }
    Ok(block)
}

pub(crate) fn block_problem(e: BlockError) -> Refusal {
    Refusal::new(format!("is a block that {e}"))
}

/// The contents of a record of `tag`, opened: the version and the fields.
pub(crate) fn open_record(tag: u16, data: &[u8]) -> Result<Rec<'_>, Refusal> {
    Rec::open(data).ok_or_else(|| malformed(tag))
}

pub(crate) fn malformed(tag: u16) -> Refusal {
    Refusal::new(format!(
        "has the record {}, which is not what it should be",
        rc2k_program::tags::described(tag)
    ))
}

/// Reads the one value of record `data` with `read`, checking the record ends where its version
/// says (`known` is the newest version the reader knows).
pub(crate) fn read_record<T>(
    tag: u16,
    data: &[u8],
    known: u16,
    read: impl FnOnce(&mut rc2k_program::block::Fields<'_>) -> Option<T>,
) -> Result<T, Refusal> {
    let mut rec = open_record(tag, data)?;
    let value = read(&mut rec.fields).ok_or_else(|| malformed(tag))?;
    if !rec.ends(known) {
        return Err(malformed(tag));
    }
    Ok(value)
}

/// Too many of something.
pub(crate) fn too_many(what: &str, most: usize) -> Refusal {
    Refusal::new(format!("has more {what} than the {most} allowed"))
}
