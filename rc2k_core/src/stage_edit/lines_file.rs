//! The file a mod keeps beside a mode's document for the Lines tool: the tool's lines (points and
//! settings, as an edit list's text holds them) and, for each line, the marks of the document's
//! entries it made, so that a line is edited and applied again in a later session and replaces its
//! own entries.

use super::EditError;
use super::edits::EditList;
use super::lines::Line;
use super::road_network::PlaceOverride;
use crate::mods::added::Assets;

/// The file's format number.
pub const FORMAT: i64 = 1;

/// The marks of the entries a line made.
pub type Built = Vec<(u32, Vec<String>)>;

/// What a lines file holds.
#[derive(Debug, Default, PartialEq)]
pub struct Stored {
    pub lines: Vec<Line>,
    /// The marks of the entries each line made.
    pub built: Built,
    /// The roads the places where roads meet were told run through them.
    pub junctions: Vec<PlaceOverride>,
    /// What reading the file found to tell (`EditList::read_notes`).
    pub read_notes: Vec<super::road_file::ReadNote>,
}

/// The check number of an entry (its kind and payload): how a line's entries are found again, their
/// ids being the session's.
pub fn entry_mark(kind: u16, payload: &[u8]) -> String {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for byte in kind.to_le_bytes().iter().chain(payload) {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3);
    }
    format!("{hash:016x}")
}

/// The file's text for `lines` of stage `stage`, the entries each made (`built`) and the places'
/// overrides (`junctions`).
pub fn write(
    stage: u32,
    lines: &[Line],
    built: &Built,
    junctions: &[PlaceOverride],
    assets: &Assets,
) -> Result<String, EditError> {
    let mut list = EditList::new(stage);
    list.lines = lines.to_vec();
    list.junctions = junctions.to_vec();
    for line in &mut list.lines {
        line.owned.clear();
        line.replaced.clear();
    }
    let mut table = toml::Table::new();
    table.insert("format".into(), toml::Value::Integer(FORMAT));
    table.insert(
        "edits".into(),
        toml::Value::String(list.to_text_with(assets)?),
    );
    let rows: Vec<toml::Value> = built
        .iter()
        .filter(|(line, marks)| !marks.is_empty() && lines.iter().any(|l| l.id == *line))
        .map(|(line, marks)| {
            let mut row = toml::Table::new();
            row.insert("line".into(), toml::Value::Integer(i64::from(*line)));
            row.insert(
                "entries".into(),
                toml::Value::Array(marks.iter().cloned().map(toml::Value::String).collect()),
            );
            toml::Value::Table(row)
        })
        .collect();
    if !rows.is_empty() {
        table.insert("built".into(), toml::Value::Array(rows));
    }
    Ok(format!(
        "# The lines of the Lines tool for this target, and the entries of the document each made.\n{table}"
    ))
}

/// What a file holds: the lines, the marks of the entries each made and the places' overrides.
/// Refused, in words: text that is not TOML, a file of another format, edits that do not read.
pub fn read(text: &str, assets: &Assets) -> Result<Stored, EditError> {
    crate::mods::check_text_size(text, crate::mods::MOST_EDIT_TEXT_BYTES, "the lines file")
        .map_err(EditError::new)?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        EditError::new(format!(
            "is not TOML: {}",
            crate::mods::toml_error::located(&e, text)
        ))
    })?;
    if table.get("format").and_then(toml::Value::as_integer) != Some(FORMAT) {
        return Err(EditError::new("is of a format this game does not read"));
    }
    let edits = table
        .get("edits")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| EditError::new("has no edits"))?;
    let list = EditList::parse_with(edits, assets)?;
    let mut built = Vec::new();
    for row in table
        .get("built")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(line) = row
            .get("line")
            .and_then(toml::Value::as_integer)
            .and_then(|n| u32::try_from(n).ok())
        else {
            return Err(EditError::new("has a built line with no number"));
        };
        let marks = row
            .get("entries")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().map(str::to_owned))
            .collect();
        built.push((line, marks));
    }
    Ok(Stored {
        lines: list.lines,
        built,
        junctions: list.junctions,
        read_notes: list.read_notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::lines::{LinePoint, Spec, Wall};

    #[test]
    fn lines_and_the_entries_they_made_are_written_and_read_back() {
        let mut line = Line::new(3, Spec::Wall(Wall::default()));
        line.points = vec![LinePoint::new(1000, 2000), LinePoint::new(5000, 2000)];
        let built = vec![(3, vec![entry_mark(16, &[1, 2, 3])]), (9, vec!["x".into()])];
        let text = write(41, &[line.clone()], &built, &[], &Assets::default()).unwrap();
        let stored = read(&text, &Assets::default()).unwrap();
        assert_eq!(stored.lines, [line]);
        // A line that is gone has no entries kept.
        assert_eq!(stored.built, [built[0].clone()]);
        assert!(stored.junctions.is_empty());
        assert!(read("format = 2", &Assets::default()).is_err());
        assert!(read("not toml = = =", &Assets::default()).is_err());
    }

    #[test]
    fn the_places_overrides_are_written_and_read_back_in_order() {
        use super::super::road_network::PlaceKey;
        let told = [
            PlaceOverride {
                at: PlaceKey {
                    road: 4,
                    way_mm: 120_500,
                },
                runs_through: 7,
            },
            PlaceOverride {
                at: PlaceKey {
                    road: 2,
                    way_mm: -3,
                },
                runs_through: 2,
            },
        ];
        let text = write(41, &[], &Vec::new(), &told, &Assets::default()).unwrap();
        assert!(text.contains("[[junction]]"));
        let stored = read(&text, &Assets::default()).unwrap();
        assert_eq!(stored.junctions, told);
        // Written again, the same text.
        let again = write(41, &[], &Vec::new(), &stored.junctions, &Assets::default()).unwrap();
        assert_eq!(again, text);
    }

    #[test]
    fn an_entry_mark_follows_the_kind_and_the_payload() {
        assert_eq!(entry_mark(1, &[1]), entry_mark(1, &[1]));
        assert_ne!(entry_mark(1, &[1]), entry_mark(2, &[1]));
        assert_ne!(entry_mark(1, &[1]), entry_mark(1, &[2]));
    }
}
