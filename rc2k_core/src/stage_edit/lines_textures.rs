//! The textures a line names: its walls' and roads' pictures, found by name in what the lines
//! file would write, so that a picture added to a line's settings later is counted without a
//! line here. A stage must list the kind of every texture its lines name, whether or not the
//! faces use it yet (the lines are applied later), so the save keeps them.

use super::lines::{Line, LinePoint};

/// The keys of the lines file whose numbers are textures (alone or in a list).
fn names_texture(key: &str) -> bool {
    key.ends_with("texture") || key.ends_with("textures")
}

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
                path.push(key.clone());
                highest(inner, names_texture(key), path, best);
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
        let mut best: Option<(Option<usize>, Found)> = found_in(&self.spec).map(|f| (None, f));
        for (k, point) in self.points.iter().enumerate() {
            if let Some(found) = found_in::<LinePoint>(point)
                && best.as_ref().is_none_or(|(_, b)| found.texture > b.texture)
            {
                best = Some((Some(k + 1), found));
            }
        }
        best
    }

    /// The texture past a table of `count` textures (numbered 0 to `count - 1`) the line names,
    /// the highest, if any.
    pub fn texture_beyond(&self, count: usize) -> Option<(Option<usize>, Found)> {
        self.highest_texture()
            .filter(|(_, found)| usize::from(found.texture) >= count)
    }

    /// One more than the highest texture the line names (0 when it names none).
    pub fn textures_named(&self) -> usize {
        self.highest_texture()
            .map_or(0, |(_, found)| usize::from(found.texture) + 1)
    }
}

#[cfg(test)]
mod tests {
    use crate::stage_edit::edits::EditList;
    use crate::stage_edit::lines::Line;

    #[test]
    fn the_textures_a_line_names_are_found_in_its_points_and_settings() {
        let text = include_str!("testdata/owner_track_1213_lines.toml");
        let list = EditList::parse(text).unwrap();
        let named: Vec<usize> = list.lines.iter().map(Line::textures_named).collect();
        assert!(named.iter().any(|&n| n > 1), "{named:?}");
        for line in &list.lines {
            let n = line.textures_named();
            assert_eq!(line.texture_beyond(n), None);
            if n > 0 {
                let (_, found) = line.texture_beyond(n - 1).unwrap();
                assert_eq!(usize::from(found.texture) + 1, n);
                assert!(found.path.contains("texture"), "{}", found.path);
            }
        }
    }
}
