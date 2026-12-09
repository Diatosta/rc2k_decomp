//! An entry as the editor shows it and edits it by its kind's fields: each field's value in
//! words, a value replaced in the payload, where the entry is (for "go to"). The mod is not
//! asked: the kinds' fields say all of it.

use crate::stage_edit::EditError;
use crate::stage_edit::image::UNIT;
use rc2k_program::editor::entry::{
    EntryKind, Field, FieldType, Value, decode_payload, encode_payload,
};

/// A field of an entry with its value, if the entry has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldView {
    pub field: Field,
    pub value: Option<Value>,
}

/// The fields of the kind with the values of `payload`, in the kind's order. Refused: a payload
/// that is not of the kind.
pub fn fields_of(kind: &EntryKind, payload: &[u8]) -> Result<Vec<FieldView>, EditError> {
    let values =
        decode_payload(kind, payload).map_err(|e| EditError::new(format!("the entry {e}")))?;
    Ok(kind
        .fields
        .iter()
        .map(|field| FieldView {
            field: field.clone(),
            value: values
                .iter()
                .find(|(tag, _)| *tag == field.tag)
                .map(|(_, v)| v.clone()),
        })
        .collect())
}

/// What a value is, in words: a length in metres with the field's decimals, a place in the
/// course's units.
pub fn value_text(ty: &FieldType, value: &Value) -> String {
    match (ty, value) {
        (FieldType::Metres { decimals, .. }, Value::Milli(v)) => {
            format!("{:.*} m", usize::from(*decimals), f64::from(*v) / 1000.0)
        }
        (FieldType::Enum { options }, Value::Choice(n)) => options
            .get(usize::from(*n))
            .cloned()
            .unwrap_or_else(|| format!("option {n}")),
        (_, Value::Milli(v)) | (_, Value::Int(v)) => v.to_string(),
        (_, Value::Bool(b)) => if *b { "yes" } else { "no" }.to_owned(),
        (_, Value::Text(t)) => t.clone(),
        (_, Value::Choice(n)) => format!("option {n}"),
        (_, Value::Face(f)) => format!("face {f}"),
        (_, Value::Corner { face, corner }) => {
            format!("face {face}, corner {}", u16::from(*corner) + 1)
        }
        (_, Value::Place(p)) => place_text(*p),
    }
}

/// A place in the course's units, three numbers.
pub fn place_text(p: [i32; 3]) -> String {
    let u = |c: i32| f64::from(c) / f64::from(UNIT);
    format!("{:.3}, {:.3}, {:.3}", u(p[0]), u(p[1]), u(p[2]))
}

/// The payload with the field `tag` set to `value` (or without it for `None`): in the canonical
/// order of the kind's fields. Not checked against the field's range here: the document does that
/// when the payload is applied.
pub fn with_value(
    kind: &EntryKind,
    payload: &[u8],
    tag: u16,
    value: Option<Value>,
) -> Result<Vec<u8>, EditError> {
    if kind.field(tag).is_none() {
        return Err(EditError::new(format!(
            "the kind {} has no field {tag}",
            kind.name
        )));
    }
    let current =
        decode_payload(kind, payload).map_err(|e| EditError::new(format!("the entry {e}")))?;
    let mut values = Vec::new();
    for field in &kind.fields {
        let v = if field.tag == tag {
            value.clone()
        } else {
            current
                .iter()
                .find(|(t, _)| *t == field.tag)
                .map(|(_, v)| v.clone())
        };
        if let Some(v) = v {
            values.push((field.tag, v));
        }
    }
    encode_payload(&values).map_err(|e| EditError::new(format!("the entry does not fit: {e:?}")))
}

/// The first place an entry has (a place field's value, or the first corner's face is not a
/// place), where "go to" takes the camera.
pub fn first_place(kind: &EntryKind, payload: &[u8]) -> Option<[i32; 3]> {
    decode_payload(kind, payload)
        .ok()?
        .into_iter()
        .find_map(|(_, v)| match v {
            Value::Place(p) => Some(p),
            _ => None,
        })
}

/// The entry in a line: its kind and its first text or number, to tell it from others in a list.
pub fn title(kind: &EntryKind, payload: &[u8]) -> String {
    let lead = fields_of(kind, payload).ok().and_then(|fields| {
        fields
            .into_iter()
            .find_map(|f| match (&f.field.ty, f.value) {
                (FieldType::Text { .. }, Some(v)) => Some(value_text(&f.field.ty, &v)),
                _ => None,
            })
    });
    match lead {
        Some(text) if !text.is_empty() => format!("{}: {text}", kind.name),
        _ => kind.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::editor::entry::Phase;

    fn kind() -> EntryKind {
        let field = |tag, key: &str, ty, required| Field {
            tag,
            key: key.into(),
            label: key.into(),
            ty,
            required,
        };
        EntryKind {
            id: 1,
            name: "marker".into(),
            phase: Phase::AfterBuild,
            document: "markers".into(),
            fields: vec![
                field(1, "name", FieldType::Text { max_chars: 16 }, true),
                field(2, "at", FieldType::Place, true),
                field(
                    3,
                    "height",
                    FieldType::Metres {
                        min: 0,
                        max: 50_000,
                        decimals: 2,
                    },
                    false,
                ),
                field(
                    4,
                    "colour",
                    FieldType::Enum {
                        options: vec!["red".into(), "blue".into()],
                    },
                    false,
                ),
            ],
            face_refs: 0,
            max_entries: 10,
        }
    }

    fn payload() -> Vec<u8> {
        encode_payload(&[
            (1, Value::Text("start".into())),
            (2, Value::Place([UNIT, 2 * UNIT, -UNIT / 2])),
        ])
        .unwrap()
    }

    #[test]
    fn fields_show_their_values_in_words() {
        let k = kind();
        let fields = fields_of(&k, &payload()).unwrap();
        assert_eq!(fields.len(), 4);
        assert_eq!(
            value_text(&fields[0].field.ty, fields[0].value.as_ref().unwrap()),
            "start"
        );
        assert_eq!(
            value_text(&fields[1].field.ty, fields[1].value.as_ref().unwrap()),
            "1.000, 2.000, -0.500"
        );
        assert!(fields[2].value.is_none());
        assert_eq!(
            value_text(&k.fields[2].ty, &Value::Milli(12_500)),
            "12.50 m"
        );
        assert_eq!(value_text(&k.fields[3].ty, &Value::Choice(1)), "blue");
        assert_eq!(title(&k, &payload()), "marker: start");
        assert_eq!(
            first_place(&k, &payload()),
            Some([UNIT, 2 * UNIT, -UNIT / 2])
        );
    }

    #[test]
    fn a_value_set_or_removed_keeps_the_kinds_order() {
        let k = kind();
        let with = with_value(&k, &payload(), 3, Some(Value::Milli(1500))).unwrap();
        let fields = fields_of(&k, &with).unwrap();
        assert_eq!(fields[2].value, Some(Value::Milli(1500)));
        let fresh = encode_payload(&[
            (1, Value::Text("start".into())),
            (2, Value::Place([UNIT, 2 * UNIT, -UNIT / 2])),
            (3, Value::Milli(1500)),
        ])
        .unwrap();
        assert_eq!(with, fresh);
        let without = with_value(&k, &with, 3, None).unwrap();
        assert_eq!(without, payload());
        assert!(with_value(&k, &payload(), 9, None).is_err());
        assert!(with_value(&k, &[1, 2, 3], 3, None).is_err());
        assert!(fields_of(&k, &[1, 2, 3]).is_err());
    }
}
