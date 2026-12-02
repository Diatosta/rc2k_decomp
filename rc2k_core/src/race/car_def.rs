//! A car as data: one `CarDef` per car (its spec record and its row of the kind tables), built for
//! the game's 34 cars from `car_data` and changed by the patches the mods in force bring
//! (`cars/<NN>.toml`, `CarPatch`).
//!
//! ```toml
//! # cars/07.toml: more power for car 07; only what is written changes
//! [spec]
//! engine_top = 9000
//! torque_curve = [0.5, 0.55, 0.65, 0.8, 1.0, 1.0, 1.0, 0.95, 0.7]
//!
//! [flags]
//! lights = 7          # the light record of car 7 (0 ..= 33)
//! gets_mud = false
//! ```
//!
//! A patch changes how the car drives, so the file is one of the mod's data files: part of the
//! mod's fingerprint, and a replay or a saved game made with it is played back only with the same
//! file. Every figure is held to a range the game's own code can use; the reason names the file,
//! the field and the range.

use super::car_data::{KIND_ROWS, SPEC_ROWS};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The cars of the game.
pub const CARS: usize = 34;
/// The dwords of a spec record after its title.
pub const SPEC_WORDS: usize = 38;
/// The folder, in a mod, whose files are car patches.
pub const FOLDER: &str = "cars/";
/// The ending of a patch file.
pub const ENDING: &str = ".toml";

/// One car's row of the kind tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindRow {
    /// The first picture of the kind.
    pub picture: u32,
    /// The kind's object kind.
    pub object: u32,
    /// The first of the two kind tables a car's objects use.
    pub table_10: u32,
    /// The second of the two kind tables a car's objects use.
    pub table_11: u32,
    /// The file number (mud).
    pub file_number: u32,
    /// The index of the car's light record.
    pub light_record: u32,
    /// The icon number.
    pub icon: u32,
    /// Non-zero when the car has views.
    pub has_views: u32,
    /// Non-zero when the car collects mud.
    pub gets_mud: u32,
    /// Non-zero when its hits sound.
    pub hit_sounds: u32,
    /// Non-zero when its parts show.
    pub shows_parts: u32,
}

impl KindRow {
    /// The row's words in the order of the fields, for a checksum.
    pub fn words(&self) -> [u32; 11] {
        [
            self.picture,
            self.object,
            self.table_10,
            self.table_11,
            self.file_number,
            self.light_record,
            self.icon,
            self.has_views,
            self.gets_mud,
            self.hit_sounds,
            self.shows_parts,
        ]
    }
}

/// A car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarDef {
    /// The car's title, padded with spaces, e.g. "00 renault maxi megane".
    pub name: [u8; 24],
    /// The 38 dwords of the spec record after the title (floats by their bits).
    pub spec: [u32; SPEC_WORDS],
    pub kinds: KindRow,
}

/// The game's 34 cars.
pub fn original_cars() -> Vec<CarDef> {
    SPEC_ROWS
        .iter()
        .zip(KIND_ROWS)
        .map(|((name, spec), kinds)| CarDef {
            name: **name,
            spec: *spec,
            kinds,
        })
        .collect()
}

/// What a figure may be.
#[derive(Clone, Copy)]
enum Range {
    /// A whole number, from the first to the second.
    Whole(u32, u32),
    /// A number with a fraction (kept as its bits), from the first to the second.
    Float(f32, f32),
}

/// A spec field a patch may write: its place among the dwords and how many dwords it takes.
struct Field {
    name: &'static str,
    first: usize,
    count: usize,
    range: Range,
}

/// The spec fields a patch may change (the dwords the game does not read are not here).
const SPEC_FIELDS: [Field; 15] = [
    Field {
        name: "drive_kind",
        first: 0,
        count: 1,
        range: Range::Whole(0, 3),
    },
    Field {
        name: "gear_count",
        first: 1,
        count: 1,
        range: Range::Whole(3, 7),
    },
    Field {
        name: "grip_scale",
        first: 3,
        count: 1,
        range: Range::Float(0.1, 4.0),
    },
    Field {
        name: "side_grip_scale",
        first: 4,
        count: 1,
        range: Range::Float(0.1, 4.0),
    },
    Field {
        name: "surface",
        first: 5,
        count: 3,
        range: Range::Float(0.1, 4.0),
    },
    Field {
        name: "weights",
        first: 8,
        count: 2,
        range: Range::Float(0.01, 100.0),
    },
    Field {
        name: "whole_figures",
        first: 10,
        count: 3,
        range: Range::Whole(0, 100_000),
    },
    Field {
        name: "scratch_value",
        first: 17,
        count: 1,
        range: Range::Float(0.0, 10.0),
    },
    Field {
        name: "downforce",
        first: 18,
        count: 1,
        range: Range::Float(0.0, 10.0),
    },
    Field {
        name: "figures",
        first: 19,
        count: 4,
        range: Range::Whole(0, 100_000),
    },
    Field {
        name: "engine_top",
        first: 23,
        count: 1,
        range: Range::Whole(1000, 20_000),
    },
    Field {
        name: "over_top",
        first: 24,
        count: 1,
        range: Range::Whole(0, 100_000),
    },
    Field {
        name: "torque_curve",
        first: 25,
        count: 9,
        range: Range::Float(0.0, 4.0),
    },
    Field {
        name: "ride_height_handling_scale",
        first: 34,
        count: 1,
        range: Range::Float(0.1, 4.0),
    },
    Field {
        name: "shift_points",
        first: 35,
        count: 3,
        range: Range::Float(0.0, 4.0),
    },
];

/// The flags a patch may write, by name.
const FLAGS: [&str; 4] = ["has_views", "gets_mud", "hit_sounds", "shows_parts"];
/// The name of the light record's flag.
const LIGHTS: &str = "lights";

/// One place of a car a patch writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// A dword of the spec record.
    Spec(usize),
    HasViews,
    GetsMud,
    HitSounds,
    ShowsParts,
    LightRecord,
}

/// What a mod's `cars/<NN>.toml` changes: the places of one car and their new values.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CarPatch {
    /// The car's number, 0 ..= 33.
    pub car: usize,
    edits: Vec<(Place, u32)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[serde(default)]
    spec: BTreeMap<String, toml::Value>,
    #[serde(default)]
    flags: BTreeMap<String, toml::Value>,
}

/// The file stem of a key `cars/<stem>.toml` (a file straight in the folder), if it is one.
pub fn stem_of_key(key: &str) -> Option<&str> {
    let stem = key.strip_prefix(FOLDER)?.strip_suffix(ENDING)?;
    (!stem.is_empty() && !stem.contains('/')).then_some(stem)
}

impl CarPatch {
    /// The patch in `text`, the file `cars/<stem>.toml`; or the reason it is not one.
    pub fn parse(stem: &str, text: &str) -> Result<CarPatch, String> {
        let file = format!("{FOLDER}{stem}{ENDING}");
        let fail = |why: String| format!("{file}: {why}");
        let car = match stem.as_bytes() {
            [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
                usize::from(a - b'0') * 10 + usize::from(b - b'0')
            }
            _ => usize::MAX,
        };
        if car >= CARS {
            return Err(fail(
                "the file is named by the car's number, 00 to 33, e.g. cars/07.toml".into(),
            ));
        }
        let raw: Raw = toml::from_str(text).map_err(|e| {
            let message = e.message();
            fail(message.lines().next().unwrap_or(message).to_owned())
        })?;
        let mut edits = Vec::new();
        for (name, value) in &raw.spec {
            let Some(field) = SPEC_FIELDS.iter().find(|f| f.name == name) else {
                let known: Vec<&str> = SPEC_FIELDS.iter().map(|f| f.name).collect();
                return Err(fail(format!(
                    "spec.{name} is not a field of a car's spec (the fields are {})",
                    known.join(", ")
                )));
            };
            let words = field_words(field, value).map_err(|e| fail(format!("spec.{name}: {e}")))?;
            edits.extend(
                words
                    .into_iter()
                    .enumerate()
                    .map(|(n, w)| (Place::Spec(field.first + n), w)),
            );
        }
        for (name, value) in &raw.flags {
            let edit = flag_edit(name, value).map_err(|e| fail(format!("flags.{name}: {e}")))?;
            edits.push(edit);
        }
        edits.sort_unstable();
        if edits.is_empty() {
            return Err(fail(
                "the file changes nothing: it has no `[spec]` or `[flags]` to set".into(),
            ));
        }
        Ok(CarPatch { car, edits })
    }

    /// The patch written into `cars`.
    pub fn apply(&self, cars: &mut [CarDef]) {
        let def = &mut cars[self.car];
        for &(place, value) in &self.edits {
            match place {
                Place::Spec(n) => def.spec[n] = value,
                Place::HasViews => def.kinds.has_views = value,
                Place::GetsMud => def.kinds.gets_mud = value,
                Place::HitSounds => def.kinds.hit_sounds = value,
                Place::ShowsParts => def.kinds.shows_parts = value,
                Place::LightRecord => def.kinds.light_record = value,
            }
        }
    }
}

/// The original cars with `patches` written in the order given (a later patch of the same place
/// wins).
pub fn cars_with(patches: &[CarPatch]) -> Vec<CarDef> {
    let mut cars = original_cars();
    for patch in patches {
        patch.apply(&mut cars);
    }
    cars
}

/// The dwords a field's value stands for.
fn field_words(field: &Field, value: &toml::Value) -> Result<Vec<u32>, String> {
    let items: Vec<&toml::Value> = match value {
        toml::Value::Array(items) if field.count > 1 => items.iter().collect(),
        toml::Value::Array(_) => return Err("one number is expected, not a list".into()),
        single => vec![single],
    };
    if items.len() != field.count {
        return Err(format!(
            "a list of {} numbers is expected, this has {}",
            field.count,
            items.len()
        ));
    }
    items.into_iter().map(|v| word_of(field.range, v)).collect()
}

fn word_of(range: Range, value: &toml::Value) -> Result<u32, String> {
    match range {
        Range::Whole(low, high) => {
            let toml::Value::Integer(n) = value else {
                return Err("a whole number is expected".into());
            };
            match u32::try_from(*n) {
                Ok(n) if (low..=high).contains(&n) => Ok(n),
                _ => Err(format!("{n} is not between {low} and {high}")),
            }
        }
        Range::Float(low, high) => {
            let n = match value {
                toml::Value::Float(f) => *f,
                toml::Value::Integer(i) => *i as f64,
                _ => return Err("a number is expected".into()),
            };
            if n.is_nan() || n < f64::from(low) || n > f64::from(high) {
                return Err(format!("{n} is not between {low} and {high}"));
            }
            Ok((n as f32).to_bits())
        }
    }
}

fn flag_edit(name: &str, value: &toml::Value) -> Result<(Place, u32), String> {
    if name == LIGHTS {
        let toml::Value::Integer(n) = value else {
            return Err("a car's number is expected".into());
        };
        return match u32::try_from(*n) {
            Ok(n) if (n as usize) < CARS => Ok((Place::LightRecord, n)),
            _ => Err(format!("{n} is not a car's number, 0 to {}", CARS - 1)),
        };
    }
    let place = match name {
        "has_views" => Place::HasViews,
        "gets_mud" => Place::GetsMud,
        "hit_sounds" => Place::HitSounds,
        "shows_parts" => Place::ShowsParts,
        _ => {
            return Err(format!(
                "is not a flag of a car (the flags are {}, {LIGHTS})",
                FLAGS.join(", ")
            ));
        }
    };
    let toml::Value::Boolean(on) = value else {
        return Err("`true` or `false` is expected".into());
    };
    Ok((place, u32::from(*on)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv(words: impl IntoIterator<Item = u32>) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for b in words.into_iter().flat_map(u32::to_le_bytes) {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        hash
    }

    /// The kind tables' rows as the game's tables held them (a checksum taken from them before
    /// the cars were data).
    #[test]
    fn the_original_cars_keep_the_kind_tables_bit_for_bit() {
        let cars = original_cars();
        assert_eq!(cars.len(), CARS);
        let hash = fnv(cars.iter().flat_map(|c| c.kinds.words()));
        assert_eq!(hash, 0x274a_59d7_8b87_8285);
    }

    #[test]
    fn the_original_cars_are_named_in_order() {
        for (n, car) in original_cars().iter().enumerate() {
            assert_eq!(&car.name[..2], format!("{n:02}").as_bytes());
        }
    }

    #[test]
    fn a_patch_changes_only_what_it_names() {
        let text = "[spec]\nengine_top = 9000\ntorque_curve = [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5]\n\
                    grip_scale = 1\n[flags]\nlights = 3\ngets_mud = false\n";
        let patch = CarPatch::parse("07", text).unwrap();
        assert_eq!(patch.car, 7);
        let cars = cars_with(&[patch]);
        let old = original_cars();
        for n in 0..CARS {
            if n != 7 {
                assert_eq!(cars[n], old[n]);
            }
        }
        assert_eq!(cars[7].spec[23], 9000);
        assert_eq!(cars[7].spec[25], 0.5_f32.to_bits());
        assert_eq!(cars[7].spec[3], 1.0_f32.to_bits());
        assert_eq!(cars[7].kinds.light_record, 3);
        assert_eq!(cars[7].kinds.gets_mud, 0);
        assert_eq!(cars[7].kinds.has_views, old[7].kinds.has_views);
        let mut same = cars[7];
        same.spec[23] = old[7].spec[23];
        same.spec[25..34].copy_from_slice(&old[7].spec[25..34]);
        same.spec[3] = old[7].spec[3];
        same.kinds = old[7].kinds;
        assert_eq!(same, old[7]);
    }

    #[test]
    fn a_later_patch_wins_the_places_both_write() {
        let a = CarPatch::parse("01", "[spec]\nengine_top = 9000\ngear_count = 5\n").unwrap();
        let b = CarPatch::parse("01", "[spec]\nengine_top = 8000\n").unwrap();
        let cars = cars_with(&[a, b]);
        assert_eq!(cars[1].spec[23], 8000);
        assert_eq!(cars[1].spec[1], 5);
    }

    fn reason(stem: &str, text: &str) -> String {
        CarPatch::parse(stem, text).unwrap_err()
    }

    #[test]
    fn a_patch_is_refused_with_the_reason() {
        assert!(reason("34", "[spec]\ngear_count = 5\n").contains("named by the car's number"));
        assert!(reason("7", "[spec]\ngear_count = 5\n").contains("named by the car's number"));
        assert!(reason("07", "").contains("changes nothing"));
        assert!(reason("07", "[spec]\nspeed = 5\n").contains("spec.speed is not a field"));
        assert!(reason("07", "[stats]\nx = 1\n").contains("07.toml"));
        assert!(
            reason("07", "[spec]\ndrive_kind = 4\n")
                .contains("spec.drive_kind: 4 is not between 0 and 3")
        );
        assert!(reason("07", "[spec]\ngear_count = 2\n").contains("between 3 and 7"));
        assert!(reason("07", "[spec]\nengine_top = 20001\n").contains("between 1000 and 20000"));
        assert!(
            reason("07", "[spec]\ngrip_scale = 9.0\n")
                .contains("spec.grip_scale: 9 is not between")
        );
        assert!(reason("07", "[spec]\ngrip_scale = nan\n").contains("not between"));
        assert!(reason("07", "[spec]\ngear_count = 5.5\n").contains("whole number"));
        assert!(reason("07", "[spec]\nsurface = [1.0, 1.0]\n").contains("3 numbers"));
        assert!(reason("07", "[spec]\ndrive_kind = [1]\n").contains("not a list"));
        assert!(reason("07", "[flags]\ngets_mud = 1\n").contains("`true` or `false`"));
        assert!(reason("07", "[flags]\nlights = 34\n").contains("not a car's number"));
        assert!(reason("07", "[flags]\nwings = true\n").contains("flags.wings"));
        assert!(reason("07", "[spec\n").contains("07.toml"));
    }

    #[test]
    fn the_files_of_the_folder_are_found_by_key() {
        assert_eq!(stem_of_key("cars/07.toml"), Some("07"));
        assert_eq!(stem_of_key("cars/sub/07.toml"), None);
        assert_eq!(stem_of_key("rallies/07.toml"), None);
        assert_eq!(stem_of_key("cars/07.txt"), None);
    }
}
