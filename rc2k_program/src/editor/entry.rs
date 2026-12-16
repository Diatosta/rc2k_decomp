//! The entries of a mod's editor document: their kinds (what fields an entry has) and their
//! payloads (the values of the fields, as a block).
//!
//! An entry's payload is a block whose records are named by the kind's field tags; each record is
//! one value (`Value`), written as the field's type says. There are no floats: a length in metres
//! is a count of thousandths. The game checks every payload against its kind (`decode_payload`)
//! and keeps the canonical form (`encode_payload`: records in the order of the kind's fields).

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// When an entry takes part in building the course.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Phase {
    /// An input of the heavy build: a change builds it again.
    BeforeBuild,
    /// Applied to the finished course: a change runs only the second phase.
    AfterBuild,
}

impl Phase {
    pub const fn code(self) -> u8 {
        match self {
            Phase::BeforeBuild => 0,
            Phase::AfterBuild => 1,
        }
    }

    pub const fn from_code(code: u8) -> Option<Phase> {
        match code {
            0 => Some(Phase::BeforeBuild),
            1 => Some(Phase::AfterBuild),
            _ => None,
        }
    }
}

/// What a field holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum FieldType {
    /// A length in thousandths of a metre, within `min ..= max`, shown with `decimals` decimals.
    Metres {
        min: i32,
        max: i32,
        decimals: u8,
    },
    /// A whole number within `min ..= max`.
    Int {
        min: i32,
        max: i32,
    },
    Bool,
    /// Text of at most `max_chars` characters.
    Text {
        max_chars: u16,
    },
    /// One of the options, by its number.
    Enum {
        options: Vec<String>,
    },
    /// A face of the course, by its number.
    FaceRef,
    /// A corner (0 to 3) of a face of the course.
    CornerRef,
    /// A place in the course: three coordinates in course units.
    Place,
    /// An object kind (a model): a whole number 1 to `MOST_MODEL_KIND`. A model a mod adds has a
    /// number that depends on the mods in force; the game writes it into a file as the model's id.
    Model,
    /// Text of at most `MOST_PICTURES_CHARS` characters of words that name pictures by number
    /// (`3000`, `18:3001`: any number may follow a colon). A picture a mod adds has a number that
    /// depends on the mods in force; the game writes it into a file as the picture's id.
    Pictures,
}

/// The highest object kind a `FieldType::Model` holds, and the longest `FieldType::Pictures` text.
pub const MOST_MODEL_KIND: i32 = 9999;
pub const MOST_PICTURES_CHARS: u16 = 256;

impl FieldType {
    fn write(&self, out: &mut Out) {
        match self {
            FieldType::Metres { min, max, decimals } => {
                out.u8(0).i32(*min).i32(*max).u8(*decimals);
            }
            FieldType::Int { min, max } => {
                out.u8(1).i32(*min).i32(*max);
            }
            FieldType::Bool => {
                out.u8(2);
            }
            FieldType::Text { max_chars } => {
                out.u8(3).u16(*max_chars);
            }
            FieldType::Enum { options } => {
                out.u8(4).count(options.len());
                for option in options {
                    out.text(option);
                }
            }
            FieldType::FaceRef => {
                out.u8(5);
            }
            FieldType::CornerRef => {
                out.u8(6);
            }
            FieldType::Place => {
                out.u8(7);
            }
            FieldType::Model => {
                out.u8(8);
            }
            FieldType::Pictures => {
                out.u8(9);
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<FieldType> {
        Some(match f.u8()? {
            0 => FieldType::Metres {
                min: f.i32()?,
                max: f.i32()?,
                decimals: f.u8()?,
            },
            1 => FieldType::Int {
                min: f.i32()?,
                max: f.i32()?,
            },
            2 => FieldType::Bool,
            3 => FieldType::Text {
                max_chars: f.u16()?,
            },
            4 => {
                let n = usize::from(f.u16()?);
                // Each option takes two bytes at least: a count past what is left is refused
                // before anything is reserved.
                if n * 2 > f.left() {
                    return None;
                }
                let mut options = Vec::with_capacity(n);
                for _ in 0..n {
                    options.push(String::from(f.text()?));
                }
                FieldType::Enum { options }
            }
            5 => FieldType::FaceRef,
            6 => FieldType::CornerRef,
            7 => FieldType::Place,
            8 => FieldType::Model,
            9 => FieldType::Pictures,
            _ => return None,
        })
    }
}

/// One field of an entry kind.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Field {
    /// The record tag of the field's value in a payload (not 0, not twice in a kind).
    pub tag: u16,
    pub key: String,
    pub label: String,
    pub ty: FieldType,
    /// Whether a payload must have the field.
    pub required: bool,
}

impl Field {
    /// A field with its record tag, its key, the words `label` and its type; `required` says
    /// whether a payload must have it.
    pub fn new(
        tag: u16,
        key: impl Into<String>,
        label: impl Into<String>,
        ty: FieldType,
        required: bool,
    ) -> Field {
        Field {
            tag,
            key: key.into(),
            label: label.into(),
            ty,
            required,
        }
    }
}

impl Field {
    fn write(&self, out: &mut Out) {
        out.u16(self.tag).text(&self.key).text(&self.label);
        self.ty.write(out);
        out.bool(self.required);
    }

    fn read(f: &mut Fields<'_>) -> Option<Field> {
        Some(Field {
            tag: f.u16()?,
            key: String::from(f.text()?),
            label: String::from(f.text()?),
            ty: FieldType::read(f)?,
            required: f.bool()?,
        })
    }
}

/// A kind of entry a mode's documents hold.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntryKind {
    /// The kind's number: the mod's choice, never reused for another meaning.
    pub id: u16,
    pub name: String,
    pub phase: Phase,
    /// The name of the document (of the mode's) that keeps the kind's entries.
    pub document: String,
    pub fields: Vec<Field>,
    /// How many faces an entry names (to show them).
    pub face_refs: u8,
    /// The most entries of the kind a document has.
    pub max_entries: u32,
}

impl EntryKind {
    /// A kind with the number `id` and the name `name`, applied in `phase`, whose entries the
    /// document `document` keeps, at most `max_entries` of them: no field yet, and its entries
    /// name no face. Set the fields to change it.
    pub fn new(
        id: u16,
        name: impl Into<String>,
        phase: Phase,
        document: impl Into<String>,
        max_entries: u32,
    ) -> EntryKind {
        EntryKind {
            id,
            name: name.into(),
            phase,
            document: document.into(),
            fields: Vec::new(),
            face_refs: 0,
            max_entries,
        }
    }
}

impl EntryKind {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u16(self.id)
            .text(&self.name)
            .u8(self.phase.code())
            .text(&self.document)
            .u8(self.face_refs)
            .u32(self.max_entries)
            .count(self.fields.len());
        for field in &self.fields {
            field.write(out);
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<EntryKind> {
        let id = f.u16()?;
        let name = String::from(f.text()?);
        let phase = Phase::from_code(f.u8()?)?;
        let document = String::from(f.text()?);
        let face_refs = f.u8()?;
        let max_entries = f.u32()?;
        let n = usize::from(f.u16()?);
        // A field takes ten bytes at least.
        if n * 10 > f.left() {
            return None;
        }
        let mut fields = Vec::with_capacity(n);
        for _ in 0..n {
            fields.push(Field::read(f)?);
        }
        Some(EntryKind {
            id,
            name,
            phase,
            document,
            fields,
            face_refs,
            max_entries,
        })
    }

    /// The field with this record tag.
    pub fn field(&self, tag: u16) -> Option<&Field> {
        self.fields.iter().find(|f| f.tag == tag)
    }
}

/// A field's value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Value {
    /// Thousandths of a metre.
    Milli(i32),
    Int(i32),
    Bool(bool),
    Text(String),
    /// The number of an option.
    Choice(u8),
    Face(u32),
    Corner {
        face: u32,
        corner: u8,
    },
    Place([i32; 3]),
}

/// Why a value is not what its field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ValueError {
    /// Fewer bytes than the type needs, or bytes left over.
    Malformed,
    /// A number outside the field's range (or a coordinate outside the course's bounds).
    OutOfRange,
    /// A text longer than the field allows.
    TooLong,
    /// An option that does not exist.
    NoSuchOption,
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ValueError::Malformed => "is not the shape of its field",
            ValueError::OutOfRange => "is outside the range of its field",
            ValueError::TooLong => "is longer than its field allows",
            ValueError::NoSuchOption => "is an option the field does not have",
        })
    }
}

impl Value {
    /// The value as a record's contents.
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self {
            Value::Milli(v) | Value::Int(v) => {
                out.i32(*v);
            }
            Value::Bool(v) => {
                out.bool(*v);
            }
            Value::Text(v) => {
                out.text(v);
            }
            Value::Choice(v) => {
                out.u8(*v);
            }
            Value::Face(v) => {
                out.u32(*v);
            }
            Value::Corner { face, corner } => {
                out.u32(*face).u8(*corner);
            }
            Value::Place([x, y, z]) => {
                out.i32(*x).i32(*y).i32(*z);
            }
        }
    }

    /// Reads the value of a field of type `ty`, checked against the type's range and the
    /// coordinates' bounds. Not checked here: that a text has no forbidden characters, that a
    /// face exists.
    #[doc(hidden)]
    pub fn read(ty: &FieldType, f: &mut Fields<'_>) -> Result<Value, ValueError> {
        let short = ValueError::Malformed;
        Ok(match ty {
            FieldType::Metres { min, max, .. } => {
                let v = f.i32().ok_or(short)?;
                in_range(v, *min, *max)?;
                Value::Milli(v)
            }
            FieldType::Int { min, max } => {
                let v = f.i32().ok_or(short)?;
                in_range(v, *min, *max)?;
                Value::Int(v)
            }
            FieldType::Model => {
                let v = f.i32().ok_or(short)?;
                in_range(v, 1, MOST_MODEL_KIND)?;
                Value::Int(v)
            }
            FieldType::Bool => Value::Bool(f.bool().ok_or(short)?),
            FieldType::Text { max_chars } => {
                let text = f.text().ok_or(short)?;
                if text.chars().count() > usize::from(*max_chars) {
                    return Err(ValueError::TooLong);
                }
                Value::Text(String::from(text))
            }
            FieldType::Pictures => {
                let text = f.text().ok_or(short)?;
                if text.chars().count() > usize::from(MOST_PICTURES_CHARS) {
                    return Err(ValueError::TooLong);
                }
                Value::Text(String::from(text))
            }
            FieldType::Enum { options } => {
                let v = f.u8().ok_or(short)?;
                if usize::from(v) >= options.len() {
                    return Err(ValueError::NoSuchOption);
                }
                Value::Choice(v)
            }
            FieldType::FaceRef => Value::Face(f.u32().ok_or(short)?),
            FieldType::CornerRef => {
                let face = f.u32().ok_or(short)?;
                let corner = f.u8().ok_or(short)?;
                if corner > 3 {
                    return Err(ValueError::OutOfRange);
                }
                Value::Corner { face, corner }
            }
            FieldType::Place => {
                let mut p = [0i32; 3];
                for c in &mut p {
                    *c = f.i32().ok_or(short)?;
                    in_range(
                        *c,
                        -crate::limits::MAX_EDITOR_COORDINATE,
                        crate::limits::MAX_EDITOR_COORDINATE,
                    )?;
                }
                Value::Place(p)
            }
        })
    }
}

fn in_range(v: i32, min: i32, max: i32) -> Result<(), ValueError> {
    if (min..=max).contains(&v) {
        Ok(())
    } else {
        Err(ValueError::OutOfRange)
    }
}

/// Why a payload is not an entry of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PayloadError {
    /// Not a block, or a value that did not fit a record.
    Block(BlockError),
    /// A record the kind has no field for.
    UnknownField(u16),
    /// A field given twice.
    Duplicate(u16),
    /// A required field that is not there.
    Missing(u16),
    /// A field's value that is refused.
    BadValue(u16, ValueError),
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PayloadError::Block(e) => write!(f, "is a block that {e}"),
            PayloadError::UnknownField(t) => {
                write!(f, "has field {t:#06x}, which the kind has not")
            }
            PayloadError::Duplicate(t) => write!(f, "has field {t:#06x} twice"),
            PayloadError::Missing(t) => write!(f, "lacks the required field {t:#06x}"),
            PayloadError::BadValue(t, e) => write!(f, "has a field {t:#06x} that {e}"),
        }
    }
}

/// Reads a payload as the values of `kind`'s fields, in the order of the kind's fields. Refused: a
/// record that is no field of the kind, a field twice, a required field missing, a value outside
/// its field's range.
pub fn decode_payload(kind: &EntryKind, bytes: &[u8]) -> Result<Vec<(u16, Value)>, PayloadError> {
    let block = Block::parse(bytes).map_err(PayloadError::Block)?;
    for record in block.records() {
        if kind.field(record.tag).is_none() {
            return Err(PayloadError::UnknownField(record.tag));
        }
    }
    let mut values = Vec::new();
    for field in &kind.fields {
        let data = block
            .optional(field.tag)
            .map_err(|_| PayloadError::Duplicate(field.tag))?;
        let Some(data) = data else {
            if field.required {
                return Err(PayloadError::Missing(field.tag));
            }
            continue;
        };
        let mut rec =
            Rec::open(data).ok_or(PayloadError::Block(BlockError::BadRecord(field.tag)))?;
        let value = Value::read(&field.ty, &mut rec.fields)
            .map_err(|e| PayloadError::BadValue(field.tag, e))?;
        if !rec.ends(1) {
            return Err(PayloadError::BadValue(field.tag, ValueError::Malformed));
        }
        values.push((field.tag, value));
    }
    Ok(values)
}

/// A payload from values: one record each, in the order given. Refused: a value too long for a
/// record.
pub fn encode_payload(values: &[(u16, Value)]) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    for (tag, value) in values {
        let mut out = Out::new(1);
        value.write(&mut out);
        block.record_out(*tag, out)?;
    }
    Ok(block.finish())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use alloc::vec;

    pub(crate) fn sample_kind() -> EntryKind {
        let field = |tag, key: &str, ty, required| Field {
            tag,
            key: key.into(),
            label: key.into(),
            ty,
            required,
        };
        EntryKind {
            id: 7,
            name: "corner".into(),
            phase: Phase::AfterBuild,
            document: "joins".into(),
            fields: vec![
                field(1, "face", FieldType::FaceRef, true),
                field(
                    2,
                    "height",
                    FieldType::Metres {
                        min: -5000,
                        max: 5000,
                        decimals: 2,
                    },
                    true,
                ),
                field(3, "count", FieldType::Int { min: 0, max: 9 }, false),
                field(4, "on", FieldType::Bool, false),
                field(5, "note", FieldType::Text { max_chars: 5 }, false),
                field(
                    6,
                    "place",
                    FieldType::Enum {
                        options: vec!["first".into(), "last".into()],
                    },
                    false,
                ),
                field(7, "corner", FieldType::CornerRef, false),
                field(8, "at", FieldType::Place, false),
            ],
            face_refs: 1,
            max_entries: 100,
        }
    }

    #[test]
    fn a_kind_round_trips_and_every_cut_is_refused() {
        let kind = sample_kind();
        let mut out = Out::new(1);
        kind.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(EntryKind::read(&mut rec.fields), Some(kind));
        assert!(rec.ends(1));
        for cut in 2..bytes.len() {
            let mut rec = Rec::open(&bytes[..cut]).unwrap();
            assert_eq!(EntryKind::read(&mut rec.fields), None, "cut at {cut}");
        }
    }

    #[test]
    fn a_payload_round_trips_in_the_kinds_order() {
        let kind = sample_kind();
        let values = vec![
            (1, Value::Face(12)),
            (2, Value::Milli(-1500)),
            (3, Value::Int(4)),
            (4, Value::Bool(true)),
            (5, Value::Text("héllo".into())),
            (6, Value::Choice(1)),
            (7, Value::Corner { face: 3, corner: 2 }),
            (8, Value::Place([1, -2, 3])),
        ];
        let bytes = encode_payload(&values).unwrap();
        assert_eq!(decode_payload(&kind, &bytes).unwrap(), values);
        // The same records in another order read the same.
        let mut shuffled = values.clone();
        shuffled.reverse();
        let other = encode_payload(&shuffled).unwrap();
        assert_ne!(other, bytes);
        assert_eq!(decode_payload(&kind, &other).unwrap(), values);
    }

    #[test]
    fn a_payload_that_is_not_of_its_kind_is_refused() {
        let kind = sample_kind();
        let ok = |extra: Vec<(u16, Value)>| {
            let mut v = vec![(1u16, Value::Face(1)), (2, Value::Milli(0))];
            v.extend(extra);
            encode_payload(&v).unwrap()
        };
        assert!(decode_payload(&kind, &ok(vec![])).is_ok());
        assert_eq!(
            decode_payload(&kind, &encode_payload(&[(1, Value::Face(1))]).unwrap()),
            Err(PayloadError::Missing(2))
        );
        assert_eq!(
            decode_payload(&kind, &ok(vec![(9, Value::Bool(true))])),
            Err(PayloadError::UnknownField(9))
        );
        assert_eq!(
            decode_payload(&kind, &ok(vec![(3, Value::Int(1)), (3, Value::Int(2))])),
            Err(PayloadError::Duplicate(3))
        );
        for (tag, value, error) in [
            (3, Value::Int(10), ValueError::OutOfRange),
            (5, Value::Text("toolong".into()), ValueError::TooLong),
            (6, Value::Choice(2), ValueError::NoSuchOption),
            (
                7,
                Value::Corner { face: 0, corner: 4 },
                ValueError::OutOfRange,
            ),
            (
                8,
                Value::Place([crate::limits::MAX_EDITOR_COORDINATE + 1, 0, 0]),
                ValueError::OutOfRange,
            ),
            (4, Value::Int(1), ValueError::Malformed),
        ] {
            assert_eq!(
                decode_payload(&kind, &ok(vec![(tag, value)])),
                Err(PayloadError::BadValue(tag, error))
            );
        }
        assert!(matches!(
            decode_payload(&kind, &[1, 2, 3]),
            Err(PayloadError::Block(_))
        ));
        // A bool that is neither 0 nor 1.
        let mut w = BlockWriter::new();
        w.record(1, &[1, 0, 1, 0, 0, 0]).unwrap();
        w.record(2, &[1, 0, 0, 0, 0, 0]).unwrap();
        w.record(4, &[1, 0, 2]).unwrap();
        assert_eq!(
            decode_payload(&kind, &w.finish()),
            Err(PayloadError::BadValue(4, ValueError::Malformed))
        );
    }
}
