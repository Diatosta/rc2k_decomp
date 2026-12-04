//! The shape of a record's contents: a `u16` version first, then the fields.
//!
//! A newer version of a record only appends fields. A reader that knows version N reads the fields
//! of version N and leaves the rest of a newer record alone; an equal or older version has to end
//! exactly where the reader's fields end.

use crate::block::{BlockError, BlockWriter, Fields};
use alloc::vec::Vec;

/// A record's contents being written. A field that does not fit (a text longer than its length
/// field) is remembered and refused when the contents are taken.
#[derive(Clone, Debug)]
pub struct Out {
    bytes: Vec<u8>,
    too_long: bool,
}

impl Out {
    /// Contents that start with `version`.
    pub fn new(version: u16) -> Self {
        Self {
            bytes: version.to_le_bytes().to_vec(),
            too_long: false,
        }
    }

    /// Starts the contents again at `version`, keeping the room already made (a program that writes
    /// many records, as a draw list does, pays for allocations once).
    pub fn reset(&mut self, version: u16) {
        self.bytes.clear();
        self.bytes.extend_from_slice(&version.to_le_bytes());
        self.too_long = false;
    }

    /// The contents so far. Refused: a field that did not fit.
    pub fn bytes(&self) -> Result<&[u8], BlockError> {
        if self.too_long {
            Err(BlockError::TooLong)
        } else {
            Ok(&self.bytes)
        }
    }

    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.bytes.push(v);
        self
    }

    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.u8(u8::from(v))
    }

    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.bytes.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.bytes.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.u32(v as u32)
    }

    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.bytes.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn i64(&mut self, v: i64) -> &mut Self {
        self.u64(v as u64)
    }

    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.u32(v.to_bits())
    }

    /// Text: a `u16` length, then the bytes.
    pub fn text(&mut self, v: &str) -> &mut Self {
        match u16::try_from(v.len()) {
            Ok(n) => {
                self.u16(n);
                self.bytes.extend_from_slice(v.as_bytes());
            }
            Err(_) => self.too_long = true,
        }
        self
    }

    /// A count of items: a `u16`.
    pub fn count(&mut self, n: usize) -> &mut Self {
        match u16::try_from(n) {
            Ok(n) => {
                self.u16(n);
            }
            Err(_) => self.too_long = true,
        }
        self
    }

    /// Raw bytes with a `u32` length in front.
    pub fn blob(&mut self, v: &[u8]) -> &mut Self {
        match u32::try_from(v.len()) {
            Ok(n) => {
                self.u32(n);
                self.bytes.extend_from_slice(v);
            }
            Err(_) => self.too_long = true,
        }
        self
    }

    /// A value that may be absent: a flag byte, then the value.
    pub fn option_u8(&mut self, v: Option<u8>) -> &mut Self {
        self.bool(v.is_some()).u8(v.unwrap_or(0))
    }

    /// The contents. Refused: a field that did not fit.
    pub fn finish(self) -> Result<Vec<u8>, BlockError> {
        if self.too_long {
            Err(BlockError::TooLong)
        } else {
            Ok(self.bytes)
        }
    }
}

impl BlockWriter {
    /// Adds a record whose contents were written with `Out`.
    pub fn record_out(&mut self, tag: u16, out: Out) -> Result<&mut Self, BlockError> {
        self.record(tag, &out.finish()?)
    }
}

/// A record's contents being read: the version, then the fields.
#[derive(Clone, Copy, Debug)]
pub struct Rec<'a> {
    pub version: u16,
    pub fields: Fields<'a>,
}

impl<'a> Rec<'a> {
    /// Opens contents. `None`: no room for the version, or version 0 (there is none).
    pub fn open(data: &'a [u8]) -> Option<Self> {
        let mut fields = Fields::new(data);
        let version = fields.u16()?;
        (version != 0).then_some(Self { version, fields })
    }

    /// Whether the contents end where a reader of `known` version's fields ends: a newer record
    /// may go on, an equal or older one may not.
    pub fn ends(&self, known: u16) -> bool {
        self.version > known || self.fields.is_done()
    }
}

impl<'a> Fields<'a> {
    /// A value written by `Out::option_u8`. The outer `None` is a read that failed; a flag that is
    /// neither 0 nor 1 fails too.
    pub fn option_u8(&mut self) -> Option<Option<u8>> {
        let present = self.u8()?;
        let value = self.u8()?;
        match present {
            0 if value == 0 => Some(None),
            1 => Some(Some(value)),
            _ => None,
        }
    }

    /// A bool: 0 or 1.
    pub fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// Raw bytes written by `Out::blob`.
    pub fn blob(&mut self) -> Option<&'a [u8]> {
        let n = usize::try_from(self.u32()?).ok()?;
        self.bytes(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_round_trip_and_a_newer_record_may_go_on() {
        let mut out = Out::new(2);
        out.u8(7)
            .text("abc")
            .option_u8(Some(5))
            .option_u8(None)
            .blob(&[1, 2]);
        out.f32(1.5).bool(true).u64(9).i64(-3);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(rec.version, 2);
        let f = &mut rec.fields;
        assert_eq!(f.u8(), Some(7));
        assert_eq!(f.text(), Some("abc"));
        assert_eq!(f.option_u8(), Some(Some(5)));
        assert_eq!(f.option_u8(), Some(None));
        assert_eq!(f.blob(), Some(&[1u8, 2][..]));
        assert_eq!(f.f32(), Some(1.5));
        assert_eq!(f.bool(), Some(true));
        assert_eq!(f.u64(), Some(9));
        assert_eq!(f.i64(), Some(-3));
        assert!(rec.ends(2));
        assert!(rec.ends(1), "nothing is left over");
    }

    #[test]
    fn a_record_ends_where_its_version_says() {
        let mut out = Out::new(1);
        out.u8(1).u8(2);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        rec.fields.u8().unwrap();
        assert!(!rec.ends(1), "a trailing byte of a known version");
        assert!(rec.ends(0), "a newer version may go on");
    }

    #[test]
    fn bad_contents_are_refused() {
        assert!(Rec::open(&[]).is_none());
        assert!(Rec::open(&[0, 0]).is_none());
        let mut f = Fields::new(&[2]);
        assert_eq!(f.bool(), None);
        let mut f = Fields::new(&[5, 0, b'a']);
        assert_eq!(f.text(), None);
        let mut f = Fields::new(&[2, 0, 0xFF, 0xFE]);
        assert_eq!(f.text(), None, "not UTF-8");
        let mut f = Fields::new(&[0, 9]);
        assert_eq!(f.option_u8(), None);
        let mut out = Out::new(1);
        out.text(&"x".repeat(70_000));
        assert_eq!(out.finish().unwrap_err(), BlockError::TooLong);
    }
}
