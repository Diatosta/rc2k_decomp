//! A document as the file of a mod holds it: TOML text, one `[[entry]]` for each entry, its kind by
//! number and a key for each field the kind has (the key the kind names it by). A mod need not write
//! a codec: the game writes and reads every document the same way, and checks before a save that
//! the text it wrote reads back as the same entries (`round_trip`).
//!
//! ```toml
//! format = 1
//! mode = "rebuild_test:course"
//! document = "edits"
//!
//! [[entry]]
//! kind = 10          # Hide a face
//! face = 12
//!
//! [[entry]]
//! kind = 13          # Add a quad
//! at = [65536, 3276800, 131072]
//! ```
//!
//! Lengths are thousandths of a metre, places are course units, a choice is its option's name. A model
//! or a picture a mod adds (a `Model` or `Pictures` field) is written as its id, the number it has
//! being the game's own while those mods are in force: `model = "pack/crate"`,
//! `pictures = "18:@pack/checker"`.

use super::schema::Schema;
use crate::mods::added::{Assets, Kind, PICTURE_NUMBERS};
use crate::stage_edit::EditError;
use rc2k_program::editor::entry::{
    EntryKind, Field, FieldType, Value, decode_payload, encode_payload,
};
use rc2k_program::editor::ops::ParsedEntry;
use std::fmt::Write;

/// The file's format number.
pub const FORMAT: u32 = 1;

fn field_of(kind: &EntryKind, tag: u16) -> Result<&Field, EditError> {
    kind.field(tag)
        .ok_or_else(|| EditError::new(format!("{} has no field {tag}", kind.name)))
}

/// The words of a `Pictures` text with the numbers of added pictures written as `@id`.
fn pictures_named(text: &str, assets: &Assets) -> Result<String, EditError> {
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let mut parts = Vec::new();
        for part in word.split(':') {
            parts.push(match part.parse::<u32>() {
                Ok(n) if PICTURE_NUMBERS.contains(&n) => {
                    let id = assets
                        .id_of(Kind::Picture, n)
                        .map_err(EditError::new)?
                        .ok_or_else(|| {
                            EditError::new(format!("picture {n} is held by no mod in force"))
                        })?;
                    format!("@{id}")
                }
                _ => part.to_owned(),
            });
        }
        words.push(parts.join(":"));
    }
    Ok(words.join(" "))
}

/// The numbers a `Pictures` text names by `@id`, turned into the numbers the mods in force give.
fn pictures_numbered(text: &str, assets: &Assets) -> Result<String, EditError> {
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let mut parts = Vec::new();
        for part in word.split(':') {
            parts.push(match part.strip_prefix('@') {
                Some(id) => assets
                    .number_of(Kind::Picture, id)
                    .map_err(EditError::new)?
                    .to_string(),
                None => part.to_owned(),
            });
        }
        words.push(parts.join(":"));
    }
    Ok(words.join(" "))
}

/// A value as TOML text.
fn value_text(field: &Field, value: &Value, assets: &Assets) -> Result<String, EditError> {
    let text = |v: toml::Value| v.to_string();
    Ok(match value {
        Value::Int(n) if field.ty == FieldType::Model => {
            let added = u32::try_from(*n).ok().map(|n| assets.id_of(Kind::Model, n));
            match added {
                Some(Ok(Some(id))) => text(toml::Value::String(id.to_owned())),
                Some(Err(why)) => return Err(EditError::new(why)),
                _ => n.to_string(),
            }
        }
        Value::Milli(n) | Value::Int(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Text(s) if field.ty == FieldType::Pictures => {
            text(toml::Value::String(pictures_named(s, assets)?))
        }
        Value::Text(s) => text(toml::Value::String(s.clone())),
        Value::Choice(n) => {
            let FieldType::Enum { options } = &field.ty else {
                return Err(EditError::new(format!("{} is not a choice", field.key)));
            };
            let name = options.get(usize::from(*n)).ok_or_else(|| {
                EditError::new(format!("{} names an option that is not there", field.key))
            })?;
            text(toml::Value::String(name.clone()))
        }
        Value::Face(f) => f.to_string(),
        Value::Corner { face, corner } => format!("{{ face = {face}, corner = {corner} }}"),
        Value::Place(p) => format!("[{}, {}, {}]", p[0], p[1], p[2]),
    })
}

/// The text of the entries of `document` (given in order).
pub fn write_text(
    schema: &Schema,
    mode: &str,
    document: &str,
    entries: &[ParsedEntry],
    assets: &Assets,
) -> Result<String, EditError> {
    let mut out = String::new();
    let _ = write!(
        out,
        "# The entries of the document {document:?} of the mode {mode}.\nformat = {FORMAT}\nmode = {}\ndocument = {}\n",
        toml::Value::String(mode.to_owned()),
        toml::Value::String(document.to_owned()),
    );
    for entry in entries {
        let kind = schema.kind(entry.kind).ok_or_else(|| {
            EditError::new(format!(
                "an entry of kind {} is not in the mode",
                entry.kind
            ))
        })?;
        let values = decode_payload(kind, &entry.payload)
            .map_err(|e| EditError::new(format!("an entry of {} {e}", kind.name)))?;
        let _ = write!(
            out,
            "\n[[entry]]\nkind = {:<5} # {}\n",
            kind.id,
            kind.name.replace('\n', " ")
        );
        for (tag, value) in &values {
            let field = field_of(kind, *tag)?;
            let _ = writeln!(out, "{} = {}", field.key, value_text(field, value, assets)?);
        }
    }
    Ok(out)
}

fn int(v: &toml::Value, what: &str) -> Result<i32, EditError> {
    v.as_integer()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| EditError::new(format!("{what} is not a whole number that fits")))
}

fn value_of(field: &Field, v: &toml::Value, assets: &Assets) -> Result<Value, EditError> {
    let what = format!("the field {}", field.key);
    Ok(match &field.ty {
        FieldType::Model => match v.as_str() {
            Some(id) => Value::Int(
                i32::try_from(assets.number_of(Kind::Model, id).map_err(EditError::new)?).map_err(
                    |_| EditError::new(format!("{what} names a model past the numbers")),
                )?,
            ),
            None => Value::Int(int(v, &what)?),
        },
        FieldType::Pictures => Value::Text(pictures_numbered(
            v.as_str()
                .ok_or_else(|| EditError::new(format!("{what} is not text")))?,
            assets,
        )?),
        FieldType::Metres { .. } => Value::Milli(int(v, &what)?),
        FieldType::Int { .. } => Value::Int(int(v, &what)?),
        FieldType::Bool => Value::Bool(
            v.as_bool()
                .ok_or_else(|| EditError::new(format!("{what} is not true or false")))?,
        ),
        FieldType::Text { .. } => Value::Text(
            v.as_str()
                .ok_or_else(|| EditError::new(format!("{what} is not text")))?
                .to_owned(),
        ),
        FieldType::Enum { options } => {
            let name = v
                .as_str()
                .ok_or_else(|| EditError::new(format!("{what} is not an option's name")))?;
            let at = options
                .iter()
                .position(|o| o == name)
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| {
                    EditError::new(format!("{what} names {name:?}, which is no option"))
                })?;
            Value::Choice(at)
        }
        FieldType::FaceRef => Value::Face(
            u32::try_from(int(v, &what)?)
                .map_err(|_| EditError::new(format!("{what} is a negative face number")))?,
        ),
        FieldType::CornerRef => {
            let table = v
                .as_table()
                .ok_or_else(|| EditError::new(format!("{what} is not {{ face, corner }}")))?;
            let get = |k: &str| {
                table
                    .get(k)
                    .ok_or_else(|| EditError::new(format!("{what} has no {k}")))
            };
            Value::Corner {
                face: u32::try_from(int(get("face")?, &what)?)
                    .map_err(|_| EditError::new(format!("{what} has a negative face number")))?,
                corner: u8::try_from(int(get("corner")?, &what)?)
                    .map_err(|_| EditError::new(format!("{what} has a corner past 255")))?,
            }
        }
        FieldType::Place => {
            let list = v
                .as_array()
                .filter(|a| a.len() == 3)
                .ok_or_else(|| EditError::new(format!("{what} is not [x, y, z]")))?;
            Value::Place([
                int(&list[0], &what)?,
                int(&list[1], &what)?,
                int(&list[2], &what)?,
            ])
        }
    })
}

/// A document's text with the models and pictures other mods add given by their numbers (what
/// `write_text` writes as ids), for a program that reads the file itself and knows no ids. `None`:
/// the text is no document, or names nothing of the kind.
pub fn numbered(text: &str, assets: &Assets) -> Option<String> {
    if !text.contains("[[entry]]") || !(text.contains('@') || text.contains('/')) {
        return None;
    }
    let mut table: toml::Table = text.parse().ok()?;
    let mut changed = false;
    let Some(toml::Value::Array(entries)) = table.get_mut("entry") else {
        return None;
    };
    for entry in entries.iter_mut().filter_map(toml::Value::as_table_mut) {
        for (_, value) in entry.iter_mut() {
            let toml::Value::String(words) = &*value else {
                continue;
            };
            // A model's id stands alone; a picture's is a word that begins with `@`.
            if let Ok(number) = assets.number_of(Kind::Model, words) {
                *value = toml::Value::Integer(i64::from(number));
                changed = true;
            } else if words.contains('@') {
                let mut found = false;
                let named: Vec<String> = words
                    .split_whitespace()
                    .map(|word| {
                        word.split(':')
                            .map(|part| match part.strip_prefix('@') {
                                Some(id) => assets.number_of(Kind::Picture, id).map_or_else(
                                    |_| part.to_owned(),
                                    |n| {
                                        found = true;
                                        n.to_string()
                                    },
                                ),
                                None => part.to_owned(),
                            })
                            .collect::<Vec<_>>()
                            .join(":")
                    })
                    .collect();
                if found {
                    *value = toml::Value::String(named.join(" "));
                    changed = true;
                }
            }
        }
    }
    changed.then(|| table.to_string())
}

/// The entries a text holds, as `write_text` makes it. Refused, in words: text that is not TOML, a
/// file of another format, mode or document, a kind that is not the mode's, a field that is not the
/// kind's or is not what its type holds. The checks of the values' ranges and of the faces named are
/// the document's (`Document::load_document`).
pub fn parse_text(
    schema: &Schema,
    mode: &str,
    document: &str,
    text: &str,
    assets: &Assets,
) -> Result<Vec<ParsedEntry>, EditError> {
    crate::mods::check_text_size(text, crate::mods::MOST_EDIT_TEXT_BYTES, "the document file")
        .map_err(EditError::new)?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        EditError::new(format!(
            "the file is not TOML: {}",
            crate::mods::toml_error::located(&e, text)
        ))
    })?;
    let keyed = |key: &str| table.get(key).and_then(toml::Value::as_str);
    if table.get("format").and_then(toml::Value::as_integer) != Some(i64::from(FORMAT)) {
        return Err(EditError::new(format!("the file's format is not {FORMAT}")));
    }
    if keyed("mode") != Some(mode) || keyed("document") != Some(document) {
        return Err(EditError::new(format!(
            "the file is not of the document {document:?} of {mode}"
        )));
    }
    let index = schema
        .document_index(document)
        .ok_or_else(|| EditError::new(format!("the mode has no document {document:?}")))?;
    for key in table.keys() {
        if !["format", "mode", "document", "entry"].contains(&key.as_str()) {
            return Err(EditError::new(format!(
                "the file has {key:?}, which it should not"
            )));
        }
    }
    let Some(entries) = table.get("entry") else {
        return Ok(Vec::new());
    };
    let entries = entries
        .as_array()
        .ok_or_else(|| EditError::new("`entry` is not a list of [[entry]]"))?;
    let mut parsed = Vec::with_capacity(entries.len());
    for (n, entry) in entries.iter().enumerate() {
        let at = |why: String| EditError::new(format!("entry {}: {why}", n + 1));
        let table = entry
            .as_table()
            .ok_or_else(|| at("is not a table".into()))?;
        let id = table
            .get("kind")
            .and_then(toml::Value::as_integer)
            .and_then(|k| u16::try_from(k).ok())
            .ok_or_else(|| at("has no kind number".into()))?;
        let kind = schema
            .kind(id)
            .filter(|_| schema.document_of(id) == Some(index))
            .ok_or_else(|| at(format!("is of kind {id}, which {document:?} has not")))?;
        for key in table.keys() {
            if key != "kind" && !kind.fields.iter().any(|f| f.key == *key) {
                return Err(at(format!("has {key:?}, which {} has not", kind.name)));
            }
        }
        let mut values = Vec::new();
        for field in &kind.fields {
            match table.get(&field.key) {
                Some(v) => {
                    values.push((field.tag, value_of(field, v, assets).map_err(|e| at(e.0))?));
                }
                None if field.required => {
                    return Err(at(format!("has no {}", field.key)));
                }
                None => {}
            }
        }
        let payload = encode_payload(&values).map_err(|_| at("does not fit a payload".into()))?;
        parsed.push(ParsedEntry { kind: id, payload });
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::super::schema::tests::{hide, mode, note};
    use super::*;
    use rc2k_program::editor::entry::Phase;
    use rc2k_program::editor::mode::{DocumentFormat, DocumentSpec};

    /// A mode whose one kind has a field of every type.
    fn every_type() -> Schema {
        let field = |tag, key: &str, ty| Field {
            tag,
            key: key.into(),
            label: key.into(),
            ty,
            required: tag != 4,
        };
        let mut m = mode();
        m.documents = vec![DocumentSpec {
            name: "a".into(),
            template: "a/{target}.toml".into(),
            format: DocumentFormat::Text,
            max_bytes: 1000,
        }];
        m.kinds = vec![EntryKind {
            id: 5,
            name: "everything".into(),
            phase: Phase::AfterBuild,
            document: "a".into(),
            fields: vec![
                field(
                    1,
                    "length",
                    FieldType::Metres {
                        min: -9000,
                        max: 9000,
                        decimals: 2,
                    },
                ),
                field(2, "count", FieldType::Int { min: 0, max: 9 }),
                field(3, "on", FieldType::Bool),
                field(4, "name", FieldType::Text { max_chars: 30 }),
                field(
                    5,
                    "colour",
                    FieldType::Enum {
                        options: vec!["red".into(), "blue".into()],
                    },
                ),
                field(6, "face", FieldType::FaceRef),
                field(7, "corner", FieldType::CornerRef),
                field(8, "at", FieldType::Place),
            ],
            face_refs: 2,
            max_entries: 10,
        }];
        Schema::from_mode(&m).unwrap()
    }

    fn everything() -> ParsedEntry {
        ParsedEntry {
            kind: 5,
            payload: encode_payload(&[
                (1, Value::Milli(-1250)),
                (2, Value::Int(7)),
                (3, Value::Bool(true)),
                (4, Value::Text("a \"quoted\"\nname with é".into())),
                (5, Value::Choice(1)),
                (6, Value::Face(12)),
                (7, Value::Corner { face: 3, corner: 2 }),
                (8, Value::Place([65536, -3, 1 << 20])),
            ])
            .unwrap(),
        }
    }

    #[test]
    fn every_field_type_is_written_and_read_back() {
        let schema = every_type();
        let entries = vec![everything(), everything()];
        let text = write_text(&schema, "t:m", "a", &entries, &Assets::default()).unwrap();
        assert!(text.contains("kind = 5"), "{text}");
        assert!(text.contains("colour = \"blue\""), "{text}");
        assert_eq!(
            parse_text(&schema, "t:m", "a", &text, &Assets::default()).unwrap(),
            entries
        );
    }

    #[test]
    fn a_document_of_a_mode_writes_and_reads_through_the_round_trip_check() {
        use super::super::{Document, Home};
        let schema = Schema::from_mode(&mode()).unwrap();
        let mut doc = Document::new(schema.clone(), Home::ModFolder);
        let ops = [
            rc2k_program::editor::ops::Op::Add {
                kind: 1,
                payload: hide(3),
            },
            rc2k_program::editor::ops::Op::Add {
                kind: 2,
                payload: note("hello"),
            },
        ];
        doc.apply_ops(&ops, &50u32).unwrap();
        let text = doc
            .checked_text(
                "a",
                |entries| write_text(&schema, "t:m", "a", entries, &Assets::default()),
                |text| parse_text(&schema, "t:m", "a", text, &Assets::default()),
                &50u32,
            )
            .unwrap();
        let mut fresh = Document::new(schema.clone(), Home::ModFolder);
        let parsed = parse_text(&schema, "t:m", "a", &text, &Assets::default()).unwrap();
        fresh.load_document("a", &parsed, &50u32).unwrap();
        assert_eq!(fresh.len(), 2);
        assert!(!fresh.is_dirty("a"));
    }

    #[test]
    fn text_that_is_not_the_documents_is_refused_with_the_reason() {
        let schema = every_type();
        let good = write_text(&schema, "t:m", "a", &[everything()], &Assets::default()).unwrap();
        assert!(parse_text(&schema, "t:m", "a", &good, &Assets::default()).is_ok());
        for (text, what) in [
            ("= =".to_owned(), "not TOML"),
            (
                "format = 2\nmode = \"t:m\"\ndocument = \"a\"".to_owned(),
                "format",
            ),
            (good.replace("t:m", "t:y"), "not of the document"),
            (
                good.replacen("\n[[entry]]", "\nextra = 1\n[[entry]]", 1),
                "should not",
            ),
            (format!("{good}\n[[entry]]\nkind = 99\n"), "kind 99"),
            (
                format!("{good}\n[[entry]]\nkind = \"x\"\n"),
                "no kind number",
            ),
            (format!("{good}\n[[entry]]\nkind = 5\n"), "has no length"),
            (
                good.replace("colour = \"blue\"", "colour = \"green\""),
                "no option",
            ),
            (
                good.replace("count = 7", "count = \"7\""),
                "not a whole number",
            ),
            (good.replace("at = [", "at = [1, "), "[x, y, z]"),
            (good.replace("on = true", "on = true\nstray = 1"), "stray"),
        ] {
            let why = parse_text(&schema, "t:m", "a", &text, &Assets::default())
                .unwrap_err()
                .0;
            assert!(why.contains(what), "{what}: {why}");
        }
    }

    #[test]
    fn a_text_that_names_nothing_added_is_left_as_it_is() {
        let assets = Assets::default();
        let text = "format = 1\n[[entry]]\nkind = 15\nobject = 146\npictures = \"999\"\n";
        assert_eq!(numbered(text, &assets), None);
        assert_eq!(numbered("not a document @ /", &assets), None);
        // A name no mod in force holds is not a number: the text stays.
        let named = "[[entry]]\nobject = \"pack/crate\"\npictures = \"@pack/checker\"\n";
        assert_eq!(numbered(named, &assets), None);
    }
}
