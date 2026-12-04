//! What a course builder is told when the editor asks for the course (`tags::course_builder`'s
//! `IN_TARGET` and the records after it): the target the mode was opened on, the handler the mode
//! registered, for the second phase the first phase's output, and the document's entries. A program
//! reads it with `EditorBuildIn::parse`; the game writes it (`rc2k_core::programs::output`).

use crate::block::{Block, Fields};
use crate::tags::course_builder as tag;
use alloc::string::String;
use alloc::vec::Vec;

/// An entry of the document as a build is given it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryIn<'a> {
    /// 0 an entry of the first phase's input, 1 one the second phase applies.
    pub phase: u8,
    pub kind: u16,
    /// The entry's number in the document.
    pub id: u32,
    /// The payload as the kind's fields give it (`editor::entry::decode_payload`).
    pub payload: &'a [u8],
}

/// The editor's records of a course builder's input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorBuildIn<'a> {
    pub target: &'a str,
    pub handler: u32,
    /// The first phase's output block, when the second phase is asked for.
    pub base: Option<&'a [u8]>,
    pub entries: Vec<EntryIn<'a>>,
}

impl<'a> EditorBuildIn<'a> {
    /// The editor's records of `input`: `None` for a build that is not the editor's (a race's).
    /// Refused: records that are not what the format says.
    pub fn parse(input: &'a [u8]) -> Result<Option<Self>, String> {
        let block = Block::parse(input).map_err(|e| alloc::format!("the input: {e}"))?;
        let Some(target) = block
            .optional(tag::IN_TARGET)
            .map_err(|e| alloc::format!("the input's target: {e}"))?
        else {
            return Ok(None);
        };
        let target =
            core::str::from_utf8(target).map_err(|_| String::from("the target is not text"))?;
        let handler = block
            .required(tag::IN_HANDLER)
            .map_err(|e| alloc::format!("the input's handler: {e}"))?;
        let handler = Fields::new(handler)
            .u32()
            .ok_or_else(|| String::from("the input's handler is cut short"))?;
        let base = block
            .optional(tag::IN_EDIT_BASE)
            .map_err(|e| alloc::format!("the input's base: {e}"))?;
        let mut entries = Vec::new();
        for data in block.all(tag::IN_ENTRY) {
            let mut f = Fields::new(data);
            let (Some(phase), Some(kind), Some(id)) = (f.u8(), f.u16(), f.u32()) else {
                return Err(String::from("an entry of the input is cut short"));
            };
            let payload = f.bytes(f.left()).unwrap_or_default();
            entries.push(EntryIn {
                phase,
                kind,
                id,
                payload,
            });
        }
        Ok(Some(Self {
            target,
            handler,
            base,
            entries,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockWriter;

    #[test]
    fn the_editor_records_are_read_and_a_race_has_none() {
        let mut block = BlockWriter::new();
        block.record_u32(tag::IN_REVISION, 1);
        assert_eq!(EditorBuildIn::parse(&block.clone().finish()), Ok(None));
        block.record(tag::IN_TARGET, b"plain").unwrap();
        block.record_u32(tag::IN_HANDLER, 7);
        block.record(tag::IN_EDIT_BASE, &[1, 2, 3]).unwrap();
        block
            .record(tag::IN_ENTRY, &[1, 5, 0, 9, 0, 0, 0, 0xAA, 0xBB])
            .unwrap();
        let bytes = block.finish();
        let read = EditorBuildIn::parse(&bytes).unwrap().unwrap();
        assert_eq!((read.target, read.handler), ("plain", 7));
        assert_eq!(read.base, Some(&[1u8, 2, 3][..]));
        assert_eq!(
            read.entries,
            [EntryIn {
                phase: 1,
                kind: 5,
                id: 9,
                payload: &[0xAA, 0xBB]
            }]
        );
    }

    #[test]
    fn records_that_do_not_fit_are_refused() {
        let mut block = BlockWriter::new();
        block.record(tag::IN_TARGET, b"plain").unwrap();
        assert!(EditorBuildIn::parse(&block.clone().finish()).is_err());
        block.record_u32(tag::IN_HANDLER, 7);
        block.record(tag::IN_ENTRY, &[1, 5]).unwrap();
        assert!(EditorBuildIn::parse(&block.finish()).is_err());
    }
}
