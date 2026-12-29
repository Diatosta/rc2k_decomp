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
use crate::mods::added::{Assets, Kind};
use crate::stage_edit::EditError;
use rc2k_program::editor::entry::{Field, FieldType, Value, encode_payload};
use rc2k_program::editor::ops::ParsedEntry;

/// The file's format number.
pub const FORMAT: u32 = 1;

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
    use super::*;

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
