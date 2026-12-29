//! The textures a line names: its walls' and roads' pictures, found by name in what the lines
//! file would write, so that a picture added to a line's settings later is counted without a
//! line here. A stage must list the kind of every texture its lines name, whether or not the
//! faces use it yet (the lines are applied later), so the save keeps them.

use super::lines::{Line, LinePoint};

/// The keys of the lines file whose numbers are textures (alone or in a list): those named for a
/// texture, the runs of pictures laid in turn (`RUN`: a road section's `run`, a stream's `water_run`,
/// `bed_run`, `banks_run`) and the pictures of a wall pattern's columns after the first
/// (`PATTERN_COLUMNS` under `PATTERN`). `parent` is the key of the table the key is in.
fn names_texture(parent: Option<&str>, key: &str) -> bool {
    key.ends_with("texture")
        || key.ends_with("textures")
        || key == RUN
        || key.strip_suffix(RUN).is_some_and(|k| k.ends_with('_'))
        || (parent == Some(PATTERN) && key == PATTERN_COLUMNS)
}

/// The key of a run of pictures, alone or after a part's name and `_`.
const RUN: &str = "run";
/// A wall's pattern's key, and the key of the pictures of its columns after the first.
const PATTERN: &str = "pattern";
const PATTERN_COLUMNS: &str = "across";

/// The highest texture a value names, with its key's path.
fn highest(value: &toml::Value, named: bool, path: &mut Vec<String>, best: &mut Option<Found>) {
    match value {
        toml::Value::Integer(n) if named => {
            if let Ok(texture) = u16::try_from(*n)
                && texture != 0
                && best.as_ref().is_none_or(|b| texture > b.texture)
            {
                *best = Some(Found {
                    texture,
                    path: path.join("."),
                });
            }
        }
        toml::Value::Array(items) => {
            for item in items {
                highest(item, named, path, best);
            }
        }
        toml::Value::Table(table) => {
            for (key, inner) in table {
                let named = names_texture(path.last().map(String::as_str), key);
                path.push(key.clone());
                highest(inner, named, path, best);
                path.pop();
            }
        }
        _ => {}
    }
}

/// A texture a line names, and where in the line's settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub texture: u16,
    /// The setting, as the lines file names it (`section.road.texture`).
    pub path: String,
}

/// The highest texture `value` (a point's or the settings' serialised form) names.
fn found_in<T: serde::Serialize>(item: &T) -> Option<Found> {
    let value = toml::Value::try_from(item).ok()?;
    let mut best = None;
    highest(&value, false, &mut Vec::new(), &mut best);
    best
}

impl Line {
    /// The highest texture the line's points (their sections) and its settings name, and where
    /// (`point` is the point's number from 1, none for the settings).
    pub fn highest_texture(&self) -> Option<(Option<usize>, Found)> {
        // As the file writes them: a road's first section is its first point's.
        let (spec, points) = super::road_file::spec_text(&self.spec, &self.points);
        let mut best: Option<(Option<usize>, Found)> = found_in(&spec).map(|f| (None, f));
        for (k, point) in points.iter().enumerate() {
            if let Some(found) = found_in::<LinePoint>(point)
                && best.as_ref().is_none_or(|(_, b)| found.texture > b.texture)
            {
                best = Some((Some(k + 1), found));
            }
        }
        best
    }

    /// One more than the highest texture the line names (0 when it names none).
    pub fn textures_named(&self) -> usize {
        self.highest_texture()
            .map_or(0, |(_, found)| usize::from(found.texture) + 1)
    }
}
