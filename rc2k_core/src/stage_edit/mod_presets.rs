//! The wall and road presets a mod ships (`presets.toml` in the mod), which the stage editor lists
//! under the mod's name beside the ready-made ones and the player's own. The file's presets are
//! written as the player's files write theirs (`wall_preset`, `road_preset`), with a heading of each
//! kind:
//!
//! ```toml
//! format = 1
//!
//! [[wall]]
//! name = "Mod hedge"
//! make = "fence"
//! spacing = 8000
//!
//! [[wall.layer]]
//! height = 1500
//! columns = [{ texture = "added:mymod/hedge" }]
//!
//! [[stream]]
//! name = "Mod brook"
//! water = [{ texture = "added:mymod/water" }]
//! bed = [{ texture = "added:mymod/water" }]
//! banks = [{ texture = "added:mymod/moss" }, { texture = "game:5824" }]
//!
//! [[road]]
//! name = "Mod gravel"
//! pictures = [{ texture = "added:mymod/gravel1" }, { texture = "added:mymod/gravel2" }]
//! ```
//!
//! A mod is not trusted: the file is read within its limits (its size, the presets of each kind) and
//! one preset that cannot be laid refuses the whole file, with the reason.

use super::EditError;
use super::road_preset::{self, RoadPreset, RoadText};
use super::stream_look::{self, StreamLook, StreamText};
use super::wall_preset::{self, Preset, PresetText};
use serde::{Deserialize, Serialize};

/// The file's name in a mod's folder.
pub const FILE: &str = "presets.toml";
/// The file's format.
pub const FORMAT: u32 = 1;
/// The most bytes of the file and presets of each kind a mod may ship.
pub const MOST_BYTES: usize = 256 << 10;
pub const MOST_PER_KIND: usize = 64;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    wall: Vec<PresetText>,
    #[serde(default)]
    road: Vec<RoadText>,
    #[serde(default)]
    stream: Vec<StreamText>,
}

/// The presets a mod ships.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModPresets {
    pub walls: Vec<Preset>,
    pub roads: Vec<RoadPreset>,
    pub streams: Vec<StreamLook>,
}

impl ModPresets {
    /// The file's text read, or why it is refused (too large, damaged, another format, more
    /// presets than a mod may ship, a name twice in one kind, a preset that cannot be laid).
    pub fn parse(text: &str) -> Result<Self, EditError> {
        let named = |why: &str| EditError::new(format!("{FILE}: {why}"));
        if text.len() > MOST_BYTES {
            return Err(named(&format!("larger than {} KiB", MOST_BYTES >> 10)));
        }
        let file: FileText = toml::from_str(text)
            .map_err(|e| named(&crate::mods::toml_error::located(&e, text).to_string()))?;
        if file.format != FORMAT {
            return Err(named(&format!(
                "format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.wall.len() > MOST_PER_KIND
            || file.road.len() > MOST_PER_KIND
            || file.stream.len() > MOST_PER_KIND
        {
            return Err(named(&format!(
                "more than {MOST_PER_KIND} wall, road or stream presets"
            )));
        }
        let mut out = Self::default();
        for p in file.wall {
            let preset = wall_preset::read_preset(p).map_err(|e| named(&e.0))?;
            if out.walls.iter().any(|k| k.name == preset.name) {
                return Err(named(&format!(
                    "the wall preset \"{}\" is there twice",
                    preset.name
                )));
            }
            out.walls.push(preset);
        }
        for p in file.road {
            let preset = road_preset::read_preset(p).map_err(|e| named(&e.0))?;
            if out.roads.iter().any(|k| k.name == preset.name) {
                return Err(named(&format!(
                    "the road preset \"{}\" is there twice",
                    preset.name
                )));
            }
            out.roads.push(preset);
        }
        for p in file.stream {
            let look = stream_look::read_look(p).map_err(|e| named(&e.0))?;
            if out.streams.iter().any(|k| k.name == look.name) {
                return Err(named(&format!(
                    "the stream preset \"{}\" is there twice",
                    look.name
                )));
            }
            out.streams.push(look);
        }
        Ok(out)
    }

    /// The file's text.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            wall: self.walls.iter().map(wall_preset::preset_text).collect(),
            road: self.roads.iter().map(road_preset::preset_text).collect(),
            stream: self.streams.iter().map(stream_look::look_text).collect(),
        };
        toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the presets cannot be written as text: {e}")))
    }

    /// Whether the mod ships nothing.
    pub fn is_empty(&self) -> bool {
        self.walls.is_empty() && self.roads.is_empty() && self.streams.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
format = 1

[[wall]]
name = "Mod hedge"
make = "fence"
spacing = 8000

[[wall.layer]]
height = 1500
columns = [{ texture = "added:sample/hedge" }]

[[road]]
name = "Mod gravel"
pictures = [{ texture = "added:sample/gravel1" }, { texture = "added:sample/gravel2" }, { texture = "game:1000" }]

[[stream]]
name = "Mod brook"
water = [{ texture = "added:sample/water" }]
bed = [{ texture = "added:sample/water" }]
banks = [{ texture = "added:sample/moss" }, { texture = "game:5824" }]
"#;

    #[test]
    fn a_mods_presets_are_read_with_their_ids_and_written_back() {
        let ships = ModPresets::parse(GOOD).unwrap();
        assert_eq!(
            (ships.walls.len(), ships.roads.len(), ships.streams.len()),
            (1, 1, 1)
        );
        assert_eq!(ships.streams[0].banks.len(), 2);
        assert_eq!(
            ships.roads[0].pictures[0].texture.to_string(),
            "added:sample/gravel1"
        );
        assert_eq!(ModPresets::parse(&ships.to_text().unwrap()).unwrap(), ships);
        assert!(ModPresets::parse("format = 1\n").unwrap().is_empty());
    }

    #[test]
    fn a_mods_file_is_refused_when_bad_oversized_or_over_the_limits() {
        let cases = [
            (GOOD.replace("format = 1", "format = 7"), "format 7"),
            (
                GOOD.replace("spacing = 8000", "spacing = 1"),
                "post spacing",
            ),
            (
                GOOD.replace("added:sample/gravel1", "mod:a:b:2"),
                "stage's own",
            ),
            (GOOD.replace("[[road]]", "[[road]]\nflavour = 1"), "flavour"),
            (
                format!(
                    "{GOOD}\n[[road]]\nname = \"Mod gravel\"\npictures = [{{ texture = \"game:9\" }}]\n"
                ),
                "twice",
            ),
            (
                GOOD.replace("added:sample/moss", "mod:a:b:2"),
                "stage's own",
            ),
            (
                format!(
                    "{GOOD}\n[[stream]]\nname = \"Mod brook\"\nwater = [{{ texture = \"game:9\" }}]\nbed = [{{ texture = \"game:9\" }}]\nbanks = [{{ texture = \"game:9\" }}]\n"
                ),
                "twice",
            ),
            ("format = 1\n[[unknown]]\n".to_owned(), "unknown"),
        ];
        for (bad, why) in cases {
            let got = ModPresets::parse(&bad).unwrap_err().0;
            assert!(got.starts_with("presets.toml: "), "{got}");
            assert!(got.contains(why), "wanted {why:?}: {got}");
        }
        let mut many = String::from("format = 1\n");
        for n in 0..=MOST_PER_KIND {
            many.push_str(&format!(
                "[[road]]\nname = \"r{n}\"\npictures = [{{ texture = \"game:9\" }}]\n"
            ));
        }
        assert!(
            ModPresets::parse(&many)
                .unwrap_err()
                .0
                .contains("more than 64")
        );
        let big = format!("format = 1\n# {}\n", "x".repeat(MOST_BYTES));
        assert!(
            ModPresets::parse(&big)
                .unwrap_err()
                .0
                .contains("larger than")
        );
    }
}
