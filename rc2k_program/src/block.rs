//! The block: the binary format every input and every answer between the game and a program
//! travels in.
//!
//! A program written with [`Handlers`](crate::handlers::Handlers) or
//! [`course_builder!`](crate::course_builder) never sees a block: the crate reads the game's
//! input into the event's record and writes the handler's answer. This module is for what is
//! left: a program that keeps bytes of its own in the block format, a test that looks at what a
//! handler answers, and a program written in another language.
//!
//! # The format
//!
//! A block is a header of [`HEADER_BYTES`] bytes and then records, one after the other to the
//! block's end:
//!
//! | Bytes | Holds |
//! | --- | --- |
//! | 4 | [`MAGIC`], the letters `RC2P` |
//! | 4 | the format's version, a little-endian `u32`: [`VERSION`] |
//! | 2 | a record's tag, a little-endian `u16`: what the record holds |
//! | 4 | the record's length in bytes, a little-endian `u32` |
//! | length | the record's contents |
//!
//! and so on for every record. What a tag stands for, and so what the record's contents are, is
//! the input's or the answer's the block is. The contents are fields one after the other, read in order with
//! [`Fields`]: integers little-endian, floats as their IEEE bits, text as a `u16` length and
//! that many bytes of UTF-8.
//!
//! A reader skips a record whose tag it does not know, so a later version of the game may add
//! records to a block and an older program still reads it. [`Block::parse`] checks the whole
//! chain of records before it hands any out.
//!
//! # Example
//!
//! A block of two records, written and read back:
//!
//! ```
//! use rc2k_program::block::{Block, BlockError, BlockWriter, Fields};
//!
//! /// The tags of this example's records (a real block's tags are the game's).
//! const NAME: u16 = 1;
//! const LAPS: u16 = 2;
//!
//! fn example() -> Result<(), BlockError> {
//!     let mut writer = BlockWriter::new();
//!     writer.record(NAME, "Pikes Peak".as_bytes())?;
//!     writer.record_u32(LAPS, 3);
//!     let bytes = writer.finish();
//!
//!     let block = Block::parse(&bytes)?;
//!     assert_eq!(block.required(NAME)?, "Pikes Peak".as_bytes());
//!     let mut laps = Fields::new(block.required(LAPS)?);
//!     assert_eq!(laps.u32(), Some(3));
//!     Ok(())
//! }
//! # example().unwrap();
//! ```

use alloc::vec::Vec;
use core::fmt;

/// The first four bytes of every block: the letters `RC2P`.
pub const MAGIC: [u8; 4] = *b"RC2P";
/// The version of the block format, the second four bytes of a block: 1. A block of version 0,
/// or of a version newer than this, is refused ([`BlockError::Version`]).
pub const VERSION: u32 = 1;
/// The bytes of a block's header: [`MAGIC`] and the version.
pub const HEADER_BYTES: usize = 8;
/// The bytes of a record's header: its tag (`u16`) and its length (`u32`).
pub const RECORD_HEADER_BYTES: usize = 6;
/// The most records a block may hold: 1 048 576. [`Block::parse`] refuses a block of more
/// ([`BlockError::TooManyRecords`]).
pub const MOST_RECORDS: usize = 1 << 20;

/// Why bytes are not a block, or why a block has not what was asked of it. Its text (by
/// `Display`) names the record by its tag; a handler that returns one as a
/// [`Failure`](crate::guest::Failure) gives the player that text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum BlockError {
    /// Fewer bytes than a block's header ([`HEADER_BYTES`]).
    TooShort,
    /// The first four bytes are not [`MAGIC`].
    BadMagic,
    /// A version of the format this reader does not know: 0, or newer than [`VERSION`].
    Version(u32),
    /// A record whose header or contents run past the end of the bytes: the place of the
    /// record's first byte, counted from the block's start.
    Truncated(usize),
    /// More than [`MOST_RECORDS`] records.
    TooManyRecords,
    /// A record of this tag, which may be in the block once, is there twice
    /// ([`Block::optional`], [`Block::required`]).
    Duplicate(u16),
    /// A record of this tag, which must be in the block, is not ([`Block::required`]).
    Missing(u16),
    /// The contents of a record of this tag are not what the tag holds. The block itself
    /// never gives it: a reader of the record's fields does.
    BadRecord(u16),
    /// Contents longer than a record's length can say (4 GiB or more), or more than the
    /// answer they are for may hold.
    TooLong,
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlockError::TooShort => f.write_str("shorter than a block's header"),
            BlockError::BadMagic => f.write_str("does not start as a block does"),
            BlockError::Version(v) => write!(f, "a block of version {v}, which is not understood"),
            BlockError::Truncated(at) => write!(f, "a record runs past the end (at byte {at})"),
            BlockError::TooManyRecords => write!(f, "more than {MOST_RECORDS} records"),
            BlockError::Duplicate(tag) => {
                write!(f, "record {} occurs twice", crate::tags::described(*tag))
            }
            BlockError::Missing(tag) => {
                write!(f, "record {} is missing", crate::tags::described(*tag))
            }
            BlockError::BadRecord(tag) => write!(
                f,
                "record {} is not what it should be",
                crate::tags::described(*tag)
            ),
            BlockError::TooLong => f.write_str("a record too long for its length"),
        }
    }
}

/// Writes a block, record by record.
///
/// [`new`](BlockWriter::new) writes the header; each [`record`](BlockWriter::record) adds one
/// record after the last; [`finish`](BlockWriter::finish) gives the bytes.
#[derive(Clone, Debug)]
pub struct BlockWriter {
    bytes: Vec<u8>,
}

impl Default for BlockWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockWriter {
    /// A writer whose block has its header and no records yet.
    pub fn new() -> Self {
        let mut bytes = Vec::with_capacity(HEADER_BYTES);
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        Self { bytes }
    }

    /// Makes room for about `bytes` more bytes of records at once: for a writer that knows about
    /// how much it writes, so that the block does not grow a step at a time.
    pub fn reserve(&mut self, bytes: usize) {
        self.bytes.reserve(bytes);
    }

    /// Adds a record of the tag `tag` holding `data`, after the records already written.
    /// Refused ([`BlockError::TooLong`]): `data` of 4 GiB or more, which a record's length
    /// cannot say.
    pub fn record(&mut self, tag: u16, data: &[u8]) -> Result<&mut Self, BlockError> {
        let length = u32::try_from(data.len()).map_err(|_| BlockError::TooLong)?;
        self.bytes.extend_from_slice(&tag.to_le_bytes());
        self.bytes.extend_from_slice(&length.to_le_bytes());
        self.bytes.extend_from_slice(data);
        Ok(self)
    }

    /// Adds `record`, a whole record (its header with it) written by the crate, after the records
    /// already written.
    pub(crate) fn record_bytes(&mut self, record: &[u8]) {
        self.bytes.extend_from_slice(record);
    }

    /// Adds the records of a finished block, in their order, after the records already written:
    /// for a block the program made earlier and kept. The block's header is checked
    /// ([`BlockError::TooShort`], [`BlockError::BadMagic`]) and its records are not read again,
    /// so the block must be one a `BlockWriter` made.
    pub fn append_block(&mut self, block: &[u8]) -> Result<&mut Self, BlockError> {
        let header = block.get(..HEADER_BYTES).ok_or(BlockError::TooShort)?;
        if header[..MAGIC.len()] != MAGIC {
            return Err(BlockError::BadMagic);
        }
        self.bytes.extend_from_slice(&block[HEADER_BYTES..]);
        Ok(self)
    }

    /// Adds a record of the tag `tag` holding one little-endian `u32`, `value`.
    pub fn record_u32(&mut self, tag: u16, value: u32) -> &mut Self {
        self.record(tag, &value.to_le_bytes())
            .expect("four bytes fit a length");
        self
    }

    /// The block's bytes: the header and every record written.
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
}

/// One record of a block, as [`Block::records`] gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record<'a> {
    /// The record's tag: what it holds.
    pub tag: u16,
    /// The record's contents, without its header.
    pub data: &'a [u8],
}

/// A block's bytes, checked: every record's header and contents are inside the bytes. Made by
/// [`Block::parse`]; borrows the bytes it was made of.
#[derive(Clone, Copy, Debug)]
pub struct Block<'a> {
    records: &'a [u8],
    count: usize,
}

impl Block<'static> {
    /// A block with no records, made of no bytes.
    pub const fn empty() -> Self {
        Self {
            records: &[],
            count: 0,
        }
    }
}

impl<'a> Block<'a> {
    /// Checks `bytes` as a block: the header, and every record's length against what is left.
    /// Bytes after the last whole record are refused too ([`BlockError::Truncated`]): they
    /// would be a record cut short. The records' contents are not read; that is the reader of
    /// each record's.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, BlockError> {
        let Some((header, records)) = bytes.split_at_checked(HEADER_BYTES) else {
            return Err(BlockError::TooShort);
        };
        if header[..4] != MAGIC {
            return Err(BlockError::BadMagic);
        }
        let version = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        if version == 0 || version > VERSION {
            return Err(BlockError::Version(version));
        }
        let mut count = 0;
        let mut rest = records;
        while !rest.is_empty() {
            let at = HEADER_BYTES + records.len() - rest.len();
            let (_, after) = split_record(rest).ok_or(BlockError::Truncated(at))?;
            count += 1;
            if count > MOST_RECORDS {
                return Err(BlockError::TooManyRecords);
            }
            rest = after;
        }
        Ok(Self { records, count })
    }

    /// How many records the block holds, of every tag.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether the block holds no record.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Every record, in the order they are in the block.
    pub fn records(&self) -> Records<'a> {
        Records { rest: self.records }
    }

    /// The contents of every record of the tag `tag`, in the order they are in the block.
    pub fn all(&self, tag: u16) -> impl Iterator<Item = &'a [u8]> {
        self.records().filter(move |r| r.tag == tag).map(|r| r.data)
    }

    /// The contents of the one record of the tag `tag`, or `None` when there is no such record.
    /// Refused ([`BlockError::Duplicate`]): two or more of them.
    pub fn optional(&self, tag: u16) -> Result<Option<&'a [u8]>, BlockError> {
        let mut found = self.all(tag);
        let first = found.next();
        if found.next().is_some() {
            return Err(BlockError::Duplicate(tag));
        }
        Ok(first)
    }

    /// The contents of the one record of the tag `tag`. Refused: none
    /// ([`BlockError::Missing`]), or two or more ([`BlockError::Duplicate`]).
    pub fn required(&self, tag: u16) -> Result<&'a [u8], BlockError> {
        self.optional(tag)?.ok_or(BlockError::Missing(tag))
    }
}

/// The first record of `bytes` and what follows it, if its contents are all there.
fn split_record(bytes: &[u8]) -> Option<(Record<'_>, &[u8])> {
    let (header, rest) = bytes.split_at_checked(RECORD_HEADER_BYTES)?;
    let tag = u16::from_le_bytes([header[0], header[1]]);
    let length = u32::from_le_bytes([header[2], header[3], header[4], header[5]]);
    let (data, rest) = rest.split_at_checked(usize::try_from(length).ok()?)?;
    Some((Record { tag, data }, rest))
}

/// The records of a block, in their order: the iterator of [`Block::records`].
#[derive(Clone, Debug)]
pub struct Records<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for Records<'a> {
    type Item = Record<'a>;

    fn next(&mut self) -> Option<Record<'a>> {
        let (record, rest) = split_record(self.rest)?;
        self.rest = rest;
        Some(record)
    }
}

/// Reads the fields of a record's contents one after the other, from the first byte.
///
/// Each method reads the next field and moves past it. It answers `None` when fewer bytes are
/// left than the field needs (or, for [`text`](Fields::text), when they are not UTF-8): the
/// record is then not one the reader takes, and it reads no more of it.
/// [`is_done`](Fields::is_done) says whether a record was read to its end.
#[derive(Clone, Copy, Debug)]
pub struct Fields<'a> {
    rest: &'a [u8],
}

impl<'a> Fields<'a> {
    /// A reader of `data`, a record's contents, at its first byte.
    pub fn new(data: &'a [u8]) -> Self {
        Self { rest: data }
    }

    /// How many bytes are left to read.
    pub fn left(&self) -> usize {
        self.rest.len()
    }

    /// The next `n` bytes, as they are.
    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.rest.split_at_checked(n)?;
        self.rest = rest;
        Some(head)
    }

    /// The next byte.
    pub fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    /// The next two bytes, as a little-endian `u16`.
    pub fn u16(&mut self) -> Option<u16> {
        let b = self.bytes(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    /// The next four bytes, as a little-endian `u32`.
    pub fn u32(&mut self) -> Option<u32> {
        let b = self.bytes(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The next four bytes, as a little-endian `i32` (two's complement).
    pub fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }

    /// The next eight bytes, as a little-endian `u64`.
    pub fn u64(&mut self) -> Option<u64> {
        let b = self.bytes(8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// The next eight bytes, as a little-endian `i64` (two's complement).
    pub fn i64(&mut self) -> Option<i64> {
        self.u64().map(|v| v as i64)
    }

    /// The next four bytes, as the IEEE bits of an `f32` (little-endian).
    pub fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    /// Text: a little-endian `u16` length, then that many bytes of UTF-8. `None` also for bytes
    /// that are not UTF-8.
    pub fn text(&mut self) -> Option<&'a str> {
        let length = usize::from(self.u16()?);
        core::str::from_utf8(self.bytes(length)?).ok()
    }

    /// The next eight bytes, as the IEEE bits of an `f64` (little-endian).
    pub fn f64(&mut self) -> Option<f64> {
        self.u64().map(f64::from_bits)
    }

    /// Whether every byte was read: a reader that is done with a record's fields checks it, so
    /// that a record with more bytes than it should have is not taken.
    pub fn is_done(&self) -> bool {
        self.rest.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn sample() -> Vec<u8> {
        let mut w = BlockWriter::new();
        w.record(1, b"abc").unwrap();
        w.record_u32(2, 0xAABB_CCDD);
        w.record(1, b"").unwrap();
        w.finish()
    }

    #[test]
    fn a_finished_block_is_appended_record_by_record() {
        let mut w = BlockWriter::new();
        w.record(9, b"first").unwrap();
        w.append_block(&sample()).unwrap();
        w.append_block(&BlockWriter::new().finish()).unwrap();
        let bytes = w.finish();
        let block = Block::parse(&bytes).unwrap();
        let tags: Vec<u16> = block.records().map(|r| r.tag).collect();
        assert_eq!(tags, vec![9, 1, 2, 1]);
        // What is not a block is refused.
        assert_eq!(
            BlockWriter::new().append_block(b"abc").err(),
            Some(BlockError::TooShort)
        );
        assert_eq!(
            BlockWriter::new().append_block(b"nope1234").err(),
            Some(BlockError::BadMagic)
        );
    }

    #[test]
    fn a_block_round_trips() {
        let bytes = sample();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.len(), 3);
        let all: Vec<_> = block.records().map(|r| (r.tag, r.data.to_vec())).collect();
        assert_eq!(
            all,
            [
                (1, b"abc".to_vec()),
                (2, 0xAABB_CCDDu32.to_le_bytes().to_vec()),
                (1, vec![])
            ]
        );
        assert_eq!(block.all(1).count(), 2);
        assert_eq!(block.required(2).unwrap(), &0xAABB_CCDDu32.to_le_bytes());
        assert_eq!(block.optional(9), Ok(None));
        assert_eq!(block.required(9), Err(BlockError::Missing(9)));
        assert_eq!(block.optional(1), Err(BlockError::Duplicate(1)));
    }

    #[test]
    fn an_empty_block_is_a_block() {
        let bytes = BlockWriter::new().finish();
        assert!(Block::parse(&bytes).unwrap().is_empty());
    }

    #[test]
    fn unknown_tags_are_skipped_by_asking_only_for_the_known() {
        let mut w = BlockWriter::new();
        w.record(0xFFFF, &[1, 2, 3]).unwrap();
        w.record_u32(7, 5);
        let bytes = w.finish();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.required(7).unwrap(), &5u32.to_le_bytes());
    }

    #[test]
    fn a_bad_header_is_refused() {
        assert_eq!(Block::parse(&[]).unwrap_err(), BlockError::TooShort);
        assert_eq!(
            Block::parse(b"RC2P\x01\0\0").unwrap_err(),
            BlockError::TooShort
        );
        assert_eq!(
            Block::parse(b"RC2Q\x01\0\0\0").unwrap_err(),
            BlockError::BadMagic
        );
        assert_eq!(
            Block::parse(b"RC2P\0\0\0\0").unwrap_err(),
            BlockError::Version(0)
        );
        assert_eq!(
            Block::parse(b"RC2P\x02\0\0\0").unwrap_err(),
            BlockError::Version(2)
        );
    }

    #[test]
    fn every_cut_of_a_block_is_refused_or_ends_on_a_record() {
        let bytes = sample();
        for cut in 0..bytes.len() {
            let result = Block::parse(&bytes[..cut]);
            let on_record_end =
                cut == HEADER_BYTES || cut == HEADER_BYTES + 9 || cut == HEADER_BYTES + 19;
            assert_eq!(result.is_ok(), on_record_end, "cut at {cut}");
        }
    }

    #[test]
    fn a_length_past_the_end_is_refused() {
        let mut bytes = BlockWriter::new().finish();
        bytes.extend_from_slice(&[1, 0]);
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        bytes.push(0);
        assert_eq!(
            Block::parse(&bytes).unwrap_err(),
            BlockError::Truncated(HEADER_BYTES)
        );
    }

    #[test]
    fn fields_read_in_order_and_refuse_a_short_record() {
        let mut data = Vec::new();
        data.push(7u8);
        data.extend_from_slice(&0x0203u16.to_le_bytes());
        data.extend_from_slice(&(-5i32).to_le_bytes());
        data.extend_from_slice(&1.5f32.to_bits().to_le_bytes());
        data.extend_from_slice(&(-2.25f64).to_bits().to_le_bytes());
        data.extend_from_slice(&u64::MAX.to_le_bytes());
        let mut f = Fields::new(&data);
        assert_eq!(f.u8(), Some(7));
        assert_eq!(f.u16(), Some(0x0203));
        assert_eq!(f.i32(), Some(-5));
        assert_eq!(f.f32(), Some(1.5));
        assert_eq!(f.f64(), Some(-2.25));
        assert_eq!(f.i64(), Some(-1));
        assert!(f.is_done());
        assert_eq!(f.u8(), None);
        assert_eq!(f.bytes(1), None);
        let mut short = Fields::new(&[1, 2, 3]);
        assert_eq!(short.u32(), None);
        assert_eq!(short.left(), 3);
    }
}
