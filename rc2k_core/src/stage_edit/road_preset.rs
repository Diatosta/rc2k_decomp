//! Looks of roads kept by name (the Lines tool's road presets): a run of pictures laid one after
//! another along a road section's road and round again (`road_sections::RoadRun`), the way the
//! game's dirt roads lay theirs.
//!
//! A stage numbers its textures its own way, so a preset names each picture by what it is, as the
//! wall presets do (`wall_preset`): `game:` and the game's texture number (the picture's number
//! times 16 and its place on the sheet), or `added:` and the id of a picture a mod adds
//! (`mod/picture`). Laying a preset in a stage looks for a texture of the stage with each picture
//! and names the ones it lacks so that the editor can add them. The player's own presets are kept
//! in `var/rc2k_road_presets.toml`:
//!
//! ```toml
//! format = 1
//!
//! [[preset]]
//! name = "Dirt road"
//! order = 1                   # optional: how every picture lies on a face, 0 to 7
//! pictures = [{ texture = "game:1234" }, { texture = "game:1235" }, { texture = "added:mymod/gravel" }]
//! ```

use super::EditError;
use super::placement::Record;
use super::preset_list::{self, Named};
use super::road_sections::{MOST_RUN, RoadRun, RoadSection};
use super::texture_sets::TextureId;
use super::wall_pattern::ORDERS;
pub use super::wall_preset::{MOST_BYTES, MOST_PRESETS};
use super::wall_preset::{Picture, PictureText, Slot, check_name, check_picture, find_slot};
use serde::{Deserialize, Serialize};

/// The file's format.
pub const FORMAT: u32 = 1;

/// A look of a road: the pictures of its run, in order along the road.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadPreset {
    pub name: String,
    /// How every picture lies on a face (the order, 0 to 7), when the look says; `None` leaves the
    /// section's own.
    pub order: Option<u8>,
    /// The pictures along the road, 1 to `MOST_RUN`.
    pub pictures: Vec<Picture>,
}

impl Named for RoadPreset {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
    }
}

impl RoadPreset {
    /// Why the preset is not one that can be kept or laid, if it is not.
    pub fn check(&self) -> Result<(), EditError> {
        check_name(&self.name)?;
        let bad = |why: String| Err(EditError::new(format!("preset \"{}\": {why}", self.name)));
        if self.pictures.is_empty() || self.pictures.len() > MOST_RUN {
            return bad(format!("a road's run has 1 to {MOST_RUN} pictures"));
        }
        if let Some(order) = self.order
            && order >= ORDERS
        {
            return bad(format!(
                "the order is {order}, 0 to {} are the orders",
                ORDERS - 1
            ));
        }
        for picture in &self.pictures {
            check_picture(&self.name, picture)?;
            if picture.order != 0 {
                return bad(
                    "a road's pictures lie as the preset's order says, not one by one".to_owned(),
                );
            }
        }
        Ok(())
    }

    /// The pictures of the preset that `table` has no texture for, each once.
    pub fn missing(&self, table: &[Slot]) -> Vec<Picture> {
        super::wall_preset::missing_of(self.pictures.iter(), table)
    }

    /// The stage's textures of the preset's pictures, in order (for a run laid along a stream).
    /// Refused, naming the picture, when `table` lacks one (add it first: `missing`).
    pub fn textures_in(&self, table: &[Slot]) -> Result<Vec<u16>, EditError> {
        self.check()?;
        self.pictures
            .iter()
            .map(|picture| {
                find_slot(table, picture).ok_or_else(|| {
                    EditError::new(format!(
                        "preset \"{}\": the stage has no texture for {}",
                        self.name, picture.texture
                    ))
                })
            })
            .collect()
    }

    /// `base` with the road laid as the preset says (its first picture the road's own, the rest
    /// its run), the pictures numbered by `table`. Refused, naming the picture, when `table` lacks one
    /// (add it first: `missing`).
    pub fn laid_on(&self, base: RoadSection, table: &[Slot]) -> Result<RoadSection, EditError> {
        self.check()?;
        let mut textures = Vec::with_capacity(self.pictures.len());
        for picture in &self.pictures {
            textures.push(find_slot(table, picture).ok_or_else(|| {
                EditError::new(format!(
                    "preset \"{}\": the stage has no texture for {}",
                    self.name, picture.texture
                ))
            })?);
        }
        let (first, run) = RoadRun::of_textures(&textures).map_err(EditError::new)?;
        let mut road = base.road;
        road.texture = first;
        if let Some(order) = self.order {
            road.kind = super::placement::kind_with_order(road.kind, order);
        }
        Ok(RoadSection { road, run, ..base })
    }

    /// The preset the road of `section` is, called `name`: `picture_of` says what a texture of the
    /// stage is (its kind and record), or why it cannot be kept.
    pub fn of_section(
        name: &str,
        section: &RoadSection,
        picture_of: &dyn Fn(u16) -> Result<(TextureId, Option<Record>), String>,
    ) -> Result<Self, EditError> {
        let order = Some(section.road.kind & 7);
        Self::of_textures(
            name,
            &section.run.textures(section.road.texture),
            order,
            picture_of,
        )
    }

    /// The preset of the stage's `textures` in order, called `name`.
    pub fn of_textures(
        name: &str,
        textures: &[u16],
        order: Option<u8>,
        picture_of: &dyn Fn(u16) -> Result<(TextureId, Option<Record>), String>,
    ) -> Result<Self, EditError> {
        let mut pictures = Vec::with_capacity(textures.len());
        for &texture in textures {
            let (id, record) = picture_of(texture).map_err(EditError::new)?;
            pictures.push(Picture {
                texture: id,
                record,
                order: 0,
            });
        }
        let preset = Self {
            name: name.to_owned(),
            order,
            pictures,
        };
        preset.check()?;
        Ok(preset)
    }

    /// A short description for a list.
    pub fn describe(&self) -> String {
        format!("a run of {} picture(s) along the road", self.pictures.len())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    preset: Vec<RoadText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RoadText {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    order: Option<u8>,
    pictures: Vec<PictureText>,
}

/// The preset a file's text holds, checked.
pub(super) fn read_preset(p: RoadText) -> Result<RoadPreset, EditError> {
    let preset = RoadPreset {
        pictures: p
            .pictures
            .iter()
            .map(|c| c.read(&p.name))
            .collect::<Result<_, EditError>>()?,
        order: p.order,
        name: p.name,
    };
    preset.check()?;
    Ok(preset)
}

/// The text of `p` as a file keeps it.
pub(super) fn preset_text(p: &RoadPreset) -> RoadText {
    RoadText {
        name: p.name.clone(),
        order: p.order,
        pictures: p.pictures.iter().map(PictureText::of).collect(),
    }
}

/// A preset the program brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    pub preset: RoadPreset,
}

/// A run of the game's pictures (kinds, in order along the road), laid with `order`.
fn game_run(name: &str, order: u8, kinds: &[u32]) -> BuiltIn {
    BuiltIn {
        preset: RoadPreset {
            name: name.to_owned(),
            order: Some(order),
            pictures: kinds.iter().map(|&k| Picture::game(k)).collect(),
        },
    }
}

/// The game's own looks of roads that repeat a run of pictures along them, found by scanning the
/// routes of the 36 stages (`road_scan`: a pattern of two to eight faces that goes round at least
/// three times, over a stretch of 40 faces or more, or in two stages or more), each named by what
/// it looks like when laid, with the order the stages lay its pictures in. Each picture is the game's
/// own texture, which a stage lacking it gets added.
pub fn built_in() -> Vec<BuiltIn> {
    vec![
        // Stage 23, Curraghs: eight faces to a round, the dirt road with grass beside its tracks.
        game_run(
            "Dirt road, Curraghs",
            3,
            &[2785, 2788, 2788, 2788, 2788, 2789, 2788, 2788],
        ),
        // Stages 36, 43, 54 and 66: the same dirt road in two pieces.
        game_run("Dirt road, two pieces", 3, &[2785, 2788]),
        // Stages 61 and 64: two ruts and a grass strip.
        game_run("Dirt ruts and grass strip", 7, &[6160, 6164]),
        // Stage 25: 586 faces of one stretch.
        game_run("Pale tarmac, dashed line", 7, &[9216, 9252]),
        // Stages 21 and 26.
        game_run("Grey tarmac, dashed line", 4, &[9956, 9973]),
        // Stages 44 and 45.
        game_run("Snow tracks", 7, &[7616, 7697]),
        // Stage 73: 280 faces of one stretch.
        game_run("Tarmac, painted lettering", 7, &[2820, 2821]),
    ]
}

/// The player's road presets, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoadPresetFile {
    pub presets: Vec<RoadPreset>,
}

impl RoadPresetFile {
    /// The file's text read, or why it is refused (damaged, too large, another format, a name
    /// twice, a preset that cannot be laid).
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the road presets file is too large"));
        }
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the road presets file: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the road presets file is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.preset.len() > MOST_PRESETS {
            return Err(EditError::new(format!(
                "the road presets file has more than {MOST_PRESETS} presets"
            )));
        }
        let mut presets: Vec<RoadPreset> = Vec::with_capacity(file.preset.len());
        for p in file.preset {
            let preset = read_preset(p)?;
            if presets.iter().any(|k| k.name == preset.name) {
                return Err(EditError::new(format!(
                    "the road presets file has the preset \"{}\" twice",
                    preset.name
                )));
            }
            presets.push(preset);
        }
        Ok(Self { presets })
    }

    /// The file's text. An error is returned, never an empty text that would be written over the
    /// player's file.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            preset: self.presets.iter().map(preset_text).collect(),
        };
        let mut text = String::from("# The stage editor's own road presets (the Lines tool).\n");
        let body = toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the presets cannot be written as text: {e}")))?;
        text.push_str(&body);
        Ok(text)
    }

    /// `preset` kept (a new name). Refused when the name is taken, the file is full or the preset
    /// is not valid.
    pub fn add(&mut self, preset: RoadPreset) -> Result<(), EditError> {
        preset.check()?;
        preset_list::add(&mut self.presets, preset, MOST_PRESETS)
    }

    /// Preset `at` called `name`.
    pub fn rename(&mut self, at: usize, name: &str) -> Result<(), EditError> {
        preset_list::rename(&mut self.presets, at, name)
    }

    /// Preset `at` taken away.
    pub fn delete(&mut self, at: usize) -> Result<RoadPreset, EditError> {
        preset_list::delete(&mut self.presets, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::look::Look;
    use crate::stage_edit::road_line::Road;

    fn table(kinds: &[u32]) -> Vec<Slot> {
        std::iter::once(0)
            .chain(kinds.iter().copied())
            .map(Slot::game)
            .collect()
    }

    fn dirt() -> RoadPreset {
        RoadPreset {
            name: "Dirt".to_owned(),
            order: Some(2),
            pictures: [1000, 1001, 1002, 1003]
                .into_iter()
                .map(Picture::game)
                .collect(),
        }
    }

    fn section() -> RoadSection {
        RoadSection::of_road(&Road {
            road: Look {
                kind: 0x44,
                texture: 9,
                ..Look::default()
            },
            verge: Look {
                texture: 8,
                ..Look::default()
            },
            ..Road::default()
        })
    }

    #[test]
    fn a_preset_is_laid_with_the_stages_own_texture_numbers_as_a_run() {
        let stage = table(&[1003, 7, 1000, 1002, 1001]);
        let laid = dirt().laid_on(section(), &stage).unwrap();
        assert_eq!(laid.road.texture, 3);
        assert_eq!(laid.run.more(), &[5, 4, 1]);
        // The picture's turn is the preset's order in the type byte's low bits, the rest is kept.
        assert_eq!(laid.road.kind, 0x42);
        assert_eq!(laid.verge.texture, 8);
        // A preset with no order leaves the section's.
        let mut free = dirt();
        free.order = None;
        assert_eq!(free.laid_on(section(), &stage).unwrap().road.kind, 0x44);
    }

    #[test]
    fn a_picture_the_stage_lacks_is_named_and_never_replaced() {
        let preset = dirt();
        let stage = table(&[1000, 1001, 1003]);
        assert_eq!(preset.missing(&stage), vec![Picture::game(1002)]);
        let why = preset.laid_on(section(), &stage).unwrap_err().0;
        assert!(why.contains("game:1002"), "{why}");
    }

    #[test]
    fn a_run_of_one_picture_is_a_road_with_no_run() {
        let one = RoadPreset {
            pictures: vec![Picture::game(1000)],
            ..dirt()
        };
        let laid = one.laid_on(section(), &table(&[1000])).unwrap();
        assert!(laid.run.is_empty());
    }

    #[test]
    fn a_section_becomes_a_preset_and_back_by_what_its_pictures_are() {
        let stage = table(&[1000, 1001, 1002, 1003]);
        let picture_of = |t: u16| -> Result<_, String> {
            let slot = &stage[usize::from(t)];
            Ok((TextureId::Game(slot.kind), slot.record))
        };
        let laid = dirt().laid_on(section(), &stage).unwrap();
        let kept = RoadPreset::of_section("Kept", &laid, &picture_of).unwrap();
        assert_eq!(kept.pictures, dirt().pictures);
        assert_eq!(kept.order, Some(2));
        assert_eq!(kept.laid_on(section(), &stage).unwrap(), laid);
        // A texture the stage does not have cannot be kept.
        let refused = RoadPreset::of_textures("Bad", &[1, 99], None, &|t| {
            if t == 99 {
                Err("texture 99 is not in the stage's table".to_owned())
            } else {
                picture_of(t)
            }
        });
        assert!(refused.unwrap_err().0.contains("texture 99"));
    }

    #[test]
    fn the_file_round_trips_and_keeps_pictures_a_mod_adds_by_their_ids() {
        let mut file = RoadPresetFile::default();
        file.add(dirt()).unwrap();
        file.add(RoadPreset {
            name: "Mod gravel".to_owned(),
            order: None,
            pictures: vec![Picture::added("sample/gravel"), Picture::game(1000)],
        })
        .unwrap();
        let text = file.to_text().unwrap();
        assert!(text.contains("added:sample/gravel"), "{text}");
        assert_eq!(RoadPresetFile::parse(&text).unwrap(), file);
        // A texture of the added picture is found by its id, not by its number.
        let mut stage = table(&[1000]);
        stage.push(Slot {
            added: Some("sample/gravel".to_owned()),
            ..Slot::game(3000 * 16)
        });
        let laid = file.presets[1].laid_on(section(), &stage).unwrap();
        assert_eq!((laid.road.texture, laid.run.more()), (2, &[1][..]));
        // Another picture's copy is not it.
        stage[2].added = Some("other/gravel".to_owned());
        let why = file.presets[1].laid_on(section(), &stage).unwrap_err().0;
        assert!(why.contains("added:sample/gravel"), "{why}");
    }

    #[test]
    fn rename_and_delete_keep_the_names_apart() {
        let mut file = RoadPresetFile::default();
        file.add(dirt()).unwrap();
        assert!(file.add(dirt()).unwrap_err().0.contains("already"));
        let other = RoadPreset {
            name: "Other".to_owned(),
            ..dirt()
        };
        file.add(other).unwrap();
        assert!(file.rename(1, "Dirt").unwrap_err().0.contains("already"));
        file.rename(1, "Gravel").unwrap();
        assert_eq!(file.delete(0).unwrap().name, "Dirt");
        assert_eq!(file.presets.len(), 1);
        assert!(file.delete(5).is_err());
    }

    #[test]
    fn bad_and_oversized_files_are_refused_with_their_reasons() {
        let text = dirt_text();
        assert!(RoadPresetFile::parse(&text).is_ok());
        let cases = [
            (text.replace("format = 1", "format = 2"), "format 2"),
            (
                text.replace("name = \"Dirt\"", "name = \"\""),
                "needs a name",
            ),
            (text.replace("order = 2", "order = 9"), "order is 9"),
            (
                text.replace("game:1000", "game:0"),
                "game:0 is not a picture",
            ),
            (text.replace("game:1000", "mod:m:s:2"), "stage's own"),
            (
                text.replace("game:1000", "nonsense"),
                "does not name a texture",
            ),
            (
                text.replace(
                    "pictures = [",
                    "pictures = [{ texture = \"game:9\", order = 1 }, ",
                ),
                "lie as the preset's order",
            ),
            (
                text.replace("order = 2", "order = 2\nsurprise = 1"),
                "surprise",
            ),
            (
                format!(
                    "{text}\n[[preset]]\nname = \"Dirt\"\npictures = [{{ texture = \"game:9\" }}]\n"
                ),
                "twice",
            ),
            (
                "format = 1\n[[preset]]\nname = \"E\"\npictures = []\n".to_owned(),
                "1 to 8 pictures",
            ),
            (
                text.replace("game:1000", "added:no slash"),
                "does not name a texture",
            ),
        ];
        for (bad, why) in cases {
            let got = RoadPresetFile::parse(&bad).unwrap_err().0;
            assert!(got.contains(why), "wanted {why:?}: {got}\n{bad}");
        }
        // Nine pictures are one more than a run has.
        let nine: Vec<String> = (0..9)
            .map(|k| format!("{{ texture = \"game:{}\" }}", 100 + k))
            .collect();
        let long = format!(
            "format = 1\n[[preset]]\nname = \"Long\"\npictures = [{}]\n",
            nine.join(", ")
        );
        assert!(
            RoadPresetFile::parse(&long)
                .unwrap_err()
                .0
                .contains("1 to 8 pictures")
        );
        // Too many presets, and a file too large.
        let mut many = String::from("format = 1\n");
        for n in 0..=MOST_PRESETS {
            many.push_str(&format!(
                "[[preset]]\nname = \"p{n}\"\npictures = [{{ texture = \"game:9\" }}]\n"
            ));
        }
        assert!(
            RoadPresetFile::parse(&many)
                .unwrap_err()
                .0
                .contains("more than 256")
        );
        let big = format!("format = 1\n# {}\n", "x".repeat(MOST_BYTES));
        assert!(
            RoadPresetFile::parse(&big)
                .unwrap_err()
                .0
                .contains("too large")
        );
        assert!(RoadPresetFile::parse("not toml [").is_err());
    }

    fn dirt_text() -> String {
        "format = 1\n\n[[preset]]\nname = \"Dirt\"\norder = 2\npictures = [{ texture = \"game:1000\" }, { texture = \"game:1001\" }]\n"
            .to_owned()
    }

    #[test]
    fn every_built_in_road_look_is_valid_and_named_once_and_runs_of_the_games_pictures() {
        let all = built_in();
        assert!(all.len() >= 6);
        for b in &all {
            let p = &b.preset;
            p.check().unwrap_or_else(|e| panic!("{}: {}", p.name, e.0));
            assert!(p.pictures.len() >= 2, "{}", p.name);
            assert!(
                p.pictures
                    .iter()
                    .all(|x| x.kind().is_some() && x.record.is_none())
            );
        }
        let mut names: Vec<&str> = all.iter().map(|b| b.preset.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
        // Curraghs' dirt road is eight faces to a round.
        let curraghs = all
            .iter()
            .find(|b| b.preset.name == "Dirt road, Curraghs")
            .unwrap();
        assert_eq!(curraghs.preset.pictures.len(), 8);
        // And they all lay in a stage that has their pictures, as one run.
        for b in &all {
            let kinds: Vec<u32> = b.preset.pictures.iter().filter_map(Picture::kind).collect();
            let stage = table(&kinds);
            let laid = b.preset.laid_on(section(), &stage).unwrap();
            assert_eq!(laid.run.textures(laid.road.texture).len(), kinds.len());
        }
    }

    #[test]
    fn a_file_with_no_presets_is_empty_and_writes_a_file_that_reads_back() {
        let none = RoadPresetFile::parse("format = 1\n").unwrap();
        assert!(none.presets.is_empty());
        assert_eq!(
            RoadPresetFile::parse(&none.to_text().unwrap()).unwrap(),
            none
        );
    }
}
