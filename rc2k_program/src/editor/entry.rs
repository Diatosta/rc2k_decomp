//! The entries of a mode's documents: their kinds, their fields, and the values an entry holds.
//!
//! An **entry** is one item of a document: a marker, a face taken away, a join of two stages. Its
//! **kind** ([`EntryKind`]) says what fields it has, as a mode declares them; its **payload** holds
//! the values of those fields. A program makes a payload with [`encode_payload`] when it adds or
//! changes an entry ([`Op::Add`](super::ops::Op::Add), [`Op::Replace`](super::ops::Op::Replace)),
//! and reads one with [`decode_payload`] when it asks for the document's entries
//! ([`EditorQuery::Document`](super::query::EditorQuery::Document)).
//!
//! A payload holds each value under its field's tag. There are no floats in it: a length is a whole
//! number of thousandths of a metre, a place is three coordinates in course units (65 536 to a
//! metre). The game checks every payload a program gives against its kind, and refuses an op list
//! with one that does not fit.
//!
//! ```
//! use rc2k_program::editor::entry::{
//!     EntryKind, Field, FieldType, Phase, Value, decode_payload, encode_payload,
//! };
//!
//! /// The tags of the fields of a marker: the mod's own numbers.
//! const NAME: u16 = 1;
//! const HEIGHT: u16 = 2;
//!
//! // A marker: a name, and a height from 0.5 m to 20 m shown with one decimal.
//! let mut marker = EntryKind::new(1, "Marker", Phase::AfterBuild, "markers", 500);
//! marker.fields = vec![
//!     Field::new(NAME, "name", "Name", FieldType::Text { max_chars: 32 }, true),
//!     Field::new(HEIGHT, "height", "Height", FieldType::Metres { min: 500, max: 20_000, decimals: 1 }, false),
//! ];
//!
//! // A marker named "Start", 3 m tall.
//! let payload = encode_payload(&[(NAME, Value::Text("Start".into())), (HEIGHT, Value::Milli(3000))])
//!     .expect("a short name fits a payload");
//! let values = decode_payload(&marker, &payload).expect("the payload is a marker's");
//! assert_eq!(values[1], (HEIGHT, Value::Milli(3000)));
//! ```

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// When the entries of a kind take part in building a mode's course, on a course a builder makes
/// ([`ModeCourse`](super::mode::ModeCourse)). On a stage of the mod's own the phase changes
/// nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Phase {
    /// An input of the whole build, the first phase: a change of such an entry shows the next
    /// time the editor opens the course.
    BeforeBuild,
    /// Applied to the finished course by the builder's second phase: a change shows at once.
    /// Only a mode whose course is built in two phases
    /// ([`ModeCourse::BuiltInTwoPhases`](super::mode::ModeCourse::BuiltInTwoPhases)) may have
    /// such kinds.
    AfterBuild,
}

impl Phase {
    /// The phase's code.
    #[doc(hidden)]
    pub const fn code(self) -> u8 {
        match self {
            Phase::BeforeBuild => 0,
            Phase::AfterBuild => 1,
        }
    }

    /// The phase of a code.
    #[doc(hidden)]
    pub const fn from_code(code: u8) -> Option<Phase> {
        match code {
            0 => Some(Phase::BeforeBuild),
            1 => Some(Phase::AfterBuild),
            _ => None,
        }
    }
}

/// What a field holds, and the [`Value`] that holds it in a payload.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum FieldType {
    /// A length in thousandths of a metre, from `min` to `max` (both in), shown with `decimals`
    /// decimals (0 to [`MAX_EDITOR_DECIMALS`](crate::limits::MAX_EDITOR_DECIMALS)).
    /// [`Value::Milli`].
    Metres {
        /// The least value, in thousandths of a metre.
        min: i32,
        /// The greatest value, in thousandths of a metre; not less than `min`.
        max: i32,
        /// How many decimals the editor shows.
        decimals: u8,
    },
    /// A whole number from `min` to `max` (both in). [`Value::Int`].
    Int {
        /// The least value.
        min: i32,
        /// The greatest value; not less than `min`.
        max: i32,
    },
    /// Yes or no. [`Value::Bool`].
    Bool,
    /// Plain text of at most `max_chars` characters. [`Value::Text`].
    Text {
        /// The most characters, 1 to
        /// [`MAX_EDITOR_TEXT_FIELD_CHARS`](crate::limits::MAX_EDITOR_TEXT_FIELD_CHARS).
        max_chars: u16,
    },
    /// One of a list of options, by its place in the list from 0. [`Value::Choice`]. The file
    /// keeps the option's words.
    Enum {
        /// The options' words: 1 to [`MAX_EDITOR_ENUM_OPTIONS`](crate::limits::MAX_EDITOR_ENUM_OPTIONS)
        /// different ones, each 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
        /// characters.
        options: Vec<String>,
    },
    /// A face of the course, by its number. [`Value::Face`].
    FaceRef,
    /// A corner of a face of the course: the face's number and the corner, 0 to 3.
    /// [`Value::Corner`].
    CornerRef,
    /// A place on the course: x, y (up) and z in course units, each within
    /// [`MAX_EDITOR_COORDINATE`](crate::limits::MAX_EDITOR_COORDINATE) either way.
    /// [`Value::Place`].
    Place,
    /// An object kind (a model): a whole number from 1 to [`MOST_MODEL_KIND`]. [`Value::Int`]. A
    /// model a mod adds has a number that depends on the mods in force; the file keeps the
    /// model's id.
    Model,
    /// Plain text of at most [`MOST_PICTURES_CHARS`] characters: words that name pictures by
    /// number (`3000`, `18:3001`: any number may follow a colon). [`Value::Text`]. A picture a mod
    /// adds has a number that depends on the mods in force; the file keeps the picture's id.
    Pictures,
}

/// The highest object kind a [`FieldType::Model`] holds.
pub const MOST_MODEL_KIND: i32 = 9999;
/// The most characters of a [`FieldType::Pictures`] text.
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

/// One field of an entry kind: a value each entry of the kind may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Field {
    /// The number the field's value is kept under in a payload: the mod's choice, not 0, once in
    /// the kind.
    pub tag: u16,
    /// The field's name in the document's file: 1 to [`MAX_NAME_BYTES`](crate::limits::MAX_NAME_BYTES)
    /// letters, digits, `_` and `-`, once in the kind.
    pub key: String,
    /// The field's name in the editor, 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
    /// characters.
    pub label: String,
    /// What the field holds.
    pub ty: FieldType,
    /// Whether every entry of the kind must have a value for the field. A payload without a
    /// required field is refused.
    pub required: bool,
}

impl Field {
    /// The field `tag`, named `key` in the file and `label` in the editor, holding `ty`;
    /// `required` says whether every entry must have it.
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

/// A kind of entry a mode's documents hold: what its entries are called, where they are kept and
/// what fields they have.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntryKind {
    /// The kind's number: the mod's choice, once in the mode. The document's file keeps it with
    /// each entry, so a number is never given to another kind once files hold it.
    pub id: u16,
    /// The kind's name in the editor, 1 to [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS)
    /// characters.
    pub name: String,
    /// When the kind's entries take part in building the course.
    pub phase: Phase,
    /// The name of the mode's document ([`DocumentSpec::name`](super::mode::DocumentSpec::name))
    /// that keeps the kind's entries.
    pub document: String,
    /// The kind's fields, at most [`MAX_EDITOR_FIELDS`](crate::limits::MAX_EDITOR_FIELDS).
    pub fields: Vec<Field>,
    /// The most entries of the kind a document holds, 1 to
    /// [`MAX_DOCUMENT_ENTRIES`](crate::limits::MAX_DOCUMENT_ENTRIES).
    pub max_entries: u32,
}

impl EntryKind {
    /// The kind `id`, named `name` in the editor, taking part in `phase`, kept in the document
    /// `document`, at most `max_entries` of them; no field yet. Set the fields to change them.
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
            max_entries,
        })
    }

    /// The kind's field whose tag is `tag`.
    pub fn field(&self, tag: u16) -> Option<&Field> {
        self.fields.iter().find(|f| f.tag == tag)
    }
}

/// The value of one field in a payload. Which one a field holds is its [`FieldType`]'s.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Value {
    /// A length in thousandths of a metre ([`FieldType::Metres`]).
    Milli(i32),
    /// A whole number ([`FieldType::Int`], [`FieldType::Model`]).
    Int(i32),
    /// Yes or no ([`FieldType::Bool`]).
    Bool(bool),
    /// Text ([`FieldType::Text`], [`FieldType::Pictures`]).
    Text(String),
    /// An option, by its place in the field's list from 0 ([`FieldType::Enum`]).
    Choice(u8),
    /// A face's number ([`FieldType::FaceRef`]).
    Face(u32),
    /// A corner of a face ([`FieldType::CornerRef`]).
    Corner {
        /// The face's number.
        face: u32,
        /// The corner, 0 to 3.
        corner: u8,
    },
    /// A place in course units, x, y (up) and z ([`FieldType::Place`]).
    Place([i32; 3]),
}

/// Why a value is not what its field holds ([`PayloadError::BadValue`]).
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

impl core::error::Error for ValueError {}

/// Why a payload is not an entry of its kind: what [`decode_payload`] refuses. Each names the
/// field by its tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PayloadError {
    /// The bytes are not a payload at all.
    Block(BlockError),
    /// A value under this tag, which is no field of the kind.
    UnknownField(u16),
    /// Two values for this field.
    Duplicate(u16),
    /// No value for this required field.
    Missing(u16),
    /// The value of this field is not what the field holds.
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

impl core::error::Error for PayloadError {}

/// The values of a payload, each with its field's tag, in the order of `kind`'s fields (a field the
/// payload has no value for is left out).
///
/// Refused: bytes that are not a payload, a value under a tag that is no field of the kind, a field
/// twice, a required field missing, a value that is not its field's type or is outside its range.
/// What the game checks beyond this: that a text is plain text and that a face is on the course.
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

/// The payload of `values`, each kept under its field's tag, in the order given.
///
/// Nothing is checked against a kind here; the game checks the payload when the op that carries it
/// comes back. Refused: a text too long to be kept.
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
