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
                let key = found.path.rsplit('.').next().unwrap();
                assert!(
                    key.contains("texture") || key.ends_with("run"),
                    "{}",
                    found.path
                );
            }
        }
    }

    use crate::race::extended_course::{ExtraTexture, Extras};
    use crate::stage_edit::image::{CourseImage, tests::straight};
    use crate::stage_edit::line_sidecar;
    use crate::stage_edit::lines::{LinePoint, Spec, Wall};
    use crate::stage_edit::road_line::Road;
    use crate::stage_edit::road_preset::RoadPreset;
    use crate::stage_edit::wall_preset::{Picture, Slot};

    /// The kinds of a stage's own textures past the first 256, and the stage's table with them.
    fn own_textures(kinds: &[u32]) -> Extras {
        Extras {
            textures: kinds
                .iter()
                .map(|&kind| ExtraTexture {
                    kind,
                    record: None,
                    traits: Default::default(),
                })
                .collect(),
            ..Extras::default()
        }
    }

    fn slots(extras: &Extras) -> Vec<Slot> {
        (0..256)
            .map(Slot::game)
            .chain(extras.textures.iter().map(|t| Slot::game(t.kind)))
            .collect()
    }

    /// A road look's pictures after the first are its section's run: the textures there count as
    /// the line's, as do the columns of a wall's pattern.
    #[test]
    fn a_road_run_and_a_wall_pattern_name_textures() {
        let mut road = Line::new(1, Spec::Road(Road::default()));
        let mut point = LinePoint::new(0, 0);
        let mut section = Road::default().first;
        section.road.texture = 260;
        section.run = crate::stage_edit::road_sections::RoadRun::new(&[261]).unwrap();
        point.section = Some(section);
        road.points = vec![point, LinePoint::new(50_000, 0)];
        // The section at the first point is the road's first.
        road.settle_first_section();
        assert_eq!(road.textures_named(), 262);
        let (at, found) = road.texture_beyond(261).unwrap();
        assert_eq!((at, found.path.as_str()), (Some(1), "section.run"));

        let water = crate::stage_edit::stream::Stream {
            bed_run: crate::stage_edit::road_sections::RoadRun::new(&[270]).unwrap(),
            ..Default::default()
        };
        let water = Line::new(3, Spec::Stream(water));
        assert_eq!(water.textures_named(), 271);
        assert!(
            water
                .texture_beyond(270)
                .unwrap()
                .1
                .path
                .ends_with("bed_run")
        );

        let mut wall = Wall {
            texture: 5,
            ..Default::default()
        };
        wall.pattern.columns = 2;
        wall.pattern.across[0][0] = 300;
        let wall = Line::new(2, Spec::Wall(wall));
        assert_eq!(wall.textures_named(), 301);
        assert_eq!(wall.texture_beyond(300).unwrap().1.path, "pattern.across");
    }

    /// The owner's track: a stage with four textures of its own is given a road look of three
    /// pictures, one of which it has; the two it lacks are added (260 and 261), the road takes 260
    /// and its run 259 and 261. Saved, the course and the lines beside it keep all six, though no
    /// face uses them yet, so the next Apply finds 261 listed.
    #[test]
    fn a_road_look_laid_keeps_every_texture_it_added_through_a_save() {
        let mut extras = own_textures(&[0xAE1, 0xAE4, 0xB60, 0xB62]);
        let preset = RoadPreset {
            name: "Tarmac, painted lettering".to_owned(),
            order: None,
            pictures: [0xB04, 0xB62, 0xB05]
                .into_iter()
                .map(Picture::game)
                .collect(),
        };
        let missing = preset.missing(&slots(&extras));
        assert_eq!(missing, vec![Picture::game(0xB04), Picture::game(0xB05)]);
        extras.textures.extend(missing.iter().map(|p| ExtraTexture {
            kind: p.kind().unwrap(),
            record: None,
            traits: Default::default(),
        }));
        let laid = preset
            .laid_on(Road::default().first, &slots(&extras))
            .unwrap();
        assert_eq!(laid.run.textures(laid.road.texture), [260, 259, 261]);

        let image = straight(4, 0, 0);
        let mut list = EditList::new(21);
        let mut road = Line::new(1, Spec::Road(Road::default()));
        let mut point = LinePoint::new(0, 0);
        point.section = Some(laid);
        road.points = vec![point, LinePoint::new(50_000, 0)];
        road.settle_first_section();
        list.lines.push(road);
        assert_eq!(list.textures_named_by_lines(), 262);

        // The course as the save writes it, and the lines kept beside it.
        let course = image
            .pack_keeping_file_named(
                |_, _| true,
                &extras,
                false,
                0,
                list.textures_named_by_lines(),
            )
            .unwrap()
            .file;
        let (_, saved) = CourseImage::parse_file(&course).unwrap();
        assert_eq!(saved.textures, extras.textures);
        let side = line_sidecar::make(&image, &list, &extras, &course)
            .unwrap()
            .unwrap();
        let (_, opened, _) = line_sidecar::open(&side, &course).unwrap();
        assert_eq!(opened.textures, extras.textures);
    }
}
