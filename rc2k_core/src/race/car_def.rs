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
//! A car a mod adds is a file `cars/<id>.toml` (`NewCar`, `CarFile`): its model, its name and the
//! figures it changes in its model's spec and flags. It takes the first free number from 34 on.
//!
//! A patch may also give its car another model, icon, sounds and menu pictures (`[model]`, `[car] icon`,
//! `[sounds]`, `[pictures]`): the car keeps its place and its name. A car another mod adds is patched
//! by a file `cars/<mod>/<car>.toml` (`Patched::Added`), which does nothing while that mod is off.
//!
//! A patch or a new car changes how the game plays, so the file is one of the mod's data files: part
//! of the mod's fingerprint, and a replay or a saved game made with it is played back only with the same
//! file. Every figure is held to a range the game's own code can use; the reason names the file,
//! the field and the range.

use super::car_class::Group;
use super::car_data::{KIND_ROWS, SPEC_ROWS};
use super::car_media::{CarMedia, RawPictures, RawSounds, Slot};
use super::car_model::{ModelSpec, OwnModel, RawModel};
use super::car_sheet::{RawSheet, Sheet};
use crate::mods::id::{BadName, ContentId, ModId};
use crate::programs::hud::text::first_unsupported;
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
    /// The original car whose model, pictures, lights and sounds the car uses: its own number for
    /// the game's cars, the chosen original for a car a mod adds.
    pub model: usize,
    /// The car's model of its own, when a mod gave it one.
    pub own: Option<OwnModel>,
    /// The car's HUD icon pictures, when a mod gave it some (none: the model's icon).
    pub icon: Option<IconPictures>,
}

/// The pictures of a new car's HUD icon, by the numbers the mods in force gave them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconPictures {
    /// The colour sheet: the icon is its top left `ICON_SIZE`.
    pub picture: u32,
    /// The mask sheet, as the game's masks are: black where the icon is.
    pub mask: u32,
}

/// The names a car's file gives its HUD icon pictures (`[car] icon`, `icon_mask`): pictures of the
/// mod's own `assets.toml`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IconSpec {
    pub picture: String,
    pub mask: String,
}

impl IconSpec {
    /// The ids of the icon's picture and mask, which are the mod `mod_id`'s own.
    pub fn asset_ids(&self, mod_id: &crate::mods::id::ModId) -> [String; 2] {
        [&self.picture, &self.mask].map(|name| format!("{mod_id}/{name}"))
    }
}

/// The size of a HUD icon, in pixels: the part of the top left of an icon picture that is drawn.
pub const ICON_SIZE: [u32; 2] = [82, 42];
/// The side of an icon picture (and its mask): the size of the game's icon sheets.
pub const ICON_SHEET: u32 = 256;

/// Whether the PCX file's head says a picture of `ICON_SHEET` by `ICON_SHEET` pixels; or the reason.
pub fn check_icon_sheet(head: &[u8]) -> Result<(), String> {
    let word = |at: usize| {
        head.get(at..at + 2)
            .map(|w| u32::from(u16::from_le_bytes([w[0], w[1]])))
    };
    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (word(4), word(6), word(8), word(10)) else {
        return Err("a PCX picture needs a head of 128 bytes".to_owned());
    };
    let (width, height) = ((x1 + 1).saturating_sub(x0), (y1 + 1).saturating_sub(y0));
    if (width, height) != (ICON_SHEET, ICON_SHEET) {
        return Err(format!(
            "it is {width} x {height} pixels and an icon picture is {ICON_SHEET} x {ICON_SHEET} (the icon in its top left {} x {})",
            ICON_SIZE[0], ICON_SIZE[1]
        ));
    }
    Ok(())
}

impl CarDef {
    /// The place of the car's light record among the models' records: its base car's, or the car's own.
    pub fn shape(&self) -> u32 {
        self.own.map_or(self.model as u32, |own| own.record)
    }
}

/// The game's 34 cars.
pub fn original_cars() -> Vec<CarDef> {
    SPEC_ROWS
        .iter()
        .zip(KIND_ROWS)
        .enumerate()
        .map(|(model, ((name, spec), kinds))| CarDef {
            name: **name,
            spec: *spec,
            kinds,
            model,
            own: None,
            icon: None,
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
        range: Range::Whole(0, 1),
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
        name: "gearbox_figures",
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

/// The car a patch changes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Patched {
    /// One of the game's, by its number (0 ..= 33): the file `cars/<NN>.toml`.
    Game(usize),
    /// One a mod adds: the file `cars/<mod>/<car>.toml`.
    Added(ContentId),
}

impl Patched {
    /// The car `text` names: `game:<0 .. 33>`, or a mod's car as `<mod>:<car>`.
    pub fn read(text: &str) -> Result<Self, String> {
        if let Some(number) = text.strip_prefix("game:") {
            return number
                .parse()
                .ok()
                .filter(|n| *n < CARS)
                .map(Self::Game)
                .ok_or_else(|| format!("a car of the game is game:0 to game:{}", CARS - 1));
        }
        text.parse().map(Self::Added).map_err(|why: BadName| {
            format!(
                "a car is <mod>:<car>, or game:<number> for one of the game's: {}",
                why.0
            )
        })
    }
}

/// What a mod's `cars/<NN>.toml` or `cars/<mod>/<car>.toml` changes of a car.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CarPatch {
    pub car: Patched,
    /// The places of the car the file writes and their new values.
    edits: Vec<(Place, u32)>,
    /// The model the car gets in place of its own (`[model]`).
    pub own: Option<ModelSpec>,
    /// The pictures of the HUD icon the car gets (`icon`, `icon_mask` of `[car]`).
    pub icon: Option<IconSpec>,
    /// The sounds and menu pictures the car gets (`[sounds]`, `[pictures]`).
    pub media: CarMedia,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[serde(default)]
    car: RawPatchedCar,
    #[serde(default)]
    spec: BTreeMap<String, toml::Value>,
    #[serde(default)]
    flags: BTreeMap<String, toml::Value>,
    model: Option<RawModel>,
    #[serde(default)]
    sounds: RawSounds,
    #[serde(default)]
    pictures: RawPictures,
}

/// The `[car]` of a patch: the car keeps its name and what it is made from.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPatchedCar {
    icon: Option<String>,
    icon_mask: Option<String>,
}

/// The stem of a key `cars/<stem>.toml`, if it is a car's file: a name straight in the folder, or
/// `<mod>/<car>`, the car another mod adds.
pub fn stem_of_key(key: &str) -> Option<&str> {
    let stem = key.strip_prefix(FOLDER)?.strip_suffix(ENDING)?;
    let mut parts = stem.split('/');
    let named = parts.by_ref().take(2).all(|part| !part.is_empty());
    (named && parts.next().is_none()).then_some(stem)
}

/// The car's number a stem of two digits gives, whether or not there is such a car.
fn number_of_stem(stem: &str) -> Option<usize> {
    match stem.as_bytes() {
        [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
            Some(usize::from(a - b'0') * 10 + usize::from(b - b'0'))
        }
        _ => None,
    }
}

/// The model of a car's file (`[model]`) with the edits of the file; or the reason they do not go
/// together.
fn own_model(
    raw: Option<RawModel>,
    edits: &[(Place, u32)],
    media: &CarMedia,
) -> Result<Option<ModelSpec>, String> {
    let own = raw.map(ModelSpec::from_raw).transpose()?;
    if own.is_some() && edits.contains(&(Place::GetsMud, 1)) && media.file(Slot::Mud).is_none() {
        return Err(
            "flags.gets_mud: a car with a model of its own gathers mud where its `[pictures] mud` says, and it names none (the game's mud maps fit the game's pictures)"
                .into(),
        );
    }
    Ok(own)
}

impl CarPatch {
    /// The patch in `text`, the file `cars/<stem>.toml`; or the reason it is not one.
    pub fn parse(stem: &str, text: &str) -> Result<CarPatch, String> {
        let file = format!("{FOLDER}{stem}{ENDING}");
        let fail = |why: String| format!("{file}: {why}");
        let car = match stem.split_once('/') {
            Some((mod_id, car)) => Patched::Added(
                mod_id
                    .parse::<ModId>()
                    .map_err(|e| e.to_string())
                    .and_then(|id| ContentId::new(id, car).map_err(|e| e.to_string()))
                    .map_err(|why| {
                        fail(format!(
                            "{why} (a car another mod adds is changed by a file named by the mod's id and the car's, e.g. cars/other_mod/its_car.toml)"
                        ))
                    })?,
            ),
            None => Patched::Game(number_of_stem(stem).filter(|&n| n < CARS).ok_or_else(|| {
                fail("the file is named by the car's number, 00 to 33, e.g. cars/07.toml".into())
            })?),
        };
        let raw: Raw =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::first_line(&e)))?;
        let edits = edits_of(&raw.spec, &raw.flags).map_err(fail)?;
        let icon = icon_spec(raw.car.icon, raw.car.icon_mask).map_err(fail)?;
        let media = CarMedia::from_raw(raw.sounds, raw.pictures).map_err(fail)?;
        let own = own_model(raw.model, &edits, &media).map_err(fail)?;
        if edits.is_empty() && own.is_none() && icon.is_none() && media.is_empty() {
            return Err(fail(
                "the file changes nothing: it has no `[spec]`, `[flags]`, `[model]`, `[sounds]`, `[pictures]` or icon to set".into(),
            ));
        }
        Ok(CarPatch {
            car,
            edits,
            own,
            icon,
            media,
        })
    }

    /// The file's stem: the car's number, or the mod's id and the car's.
    pub fn stem(&self) -> String {
        match &self.car {
            Patched::Game(number) => format!("{number:02}"),
            Patched::Added(id) => format!("{}/{}", id.mod_id, id.name()),
        }
    }

    /// The file's key in its mod's folder.
    pub fn key(&self) -> String {
        format!("{FOLDER}{}{ENDING}", self.stem())
    }

    /// The names the game asks for the patch's sounds and pictures by, the patch being of the mod
    /// `mod_id`, and the mod's files read for them.
    pub fn aliases(&self, mod_id: &ModId) -> Vec<(String, String)> {
        self.media.aliases(&self.media_home(mod_id))
    }

    fn media_home(&self, mod_id: &ModId) -> String {
        format!("{mod_id}/{}", self.stem())
    }
}

/// A patch a mod in force brings, with the numbers the mods in force gave what it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModPatch {
    pub mod_id: ModId,
    pub patch: CarPatch,
    /// The model the patch gives, as the mods in force numbered it (its record is set by the car).
    pub own: Option<OwnModel>,
    /// The icon's pictures.
    pub icon: Option<IconPictures>,
}

impl ModPatch {
    /// The patch laid on its car `def`, whose own model has the record `record`.
    fn lay_on(&self, def: &mut CarDef, record: u32) {
        if let Some(own) = self.own {
            lay_model(def, OwnModel { record, ..own });
        }
        def.icon = self.icon.or(def.icon);
        write_figures(def, &self.patch.media, &self.patch.edits);
    }
}

/// The car given the model `own`, in place of the one it had.
fn lay_model(def: &mut CarDef, own: OwnModel) {
    def.own = Some(own);
    def.kinds.object = own.kinds[0];
    def.kinds.table_10 = own.kinds[1];
    def.kinds.table_11 = own.kinds[2];
    def.kinds.picture = own.pictures[0];
    def.kinds.light_record = own.record;
}

/// The figures a car's file writes: a car it gives a mud picture gathers mud, unless its flags say no.
fn write_figures(def: &mut CarDef, media: &CarMedia, edits: &[(Place, u32)]) {
    if media.file(Slot::Mud).is_some() {
        def.kinds.gets_mud = 1;
    }
    for &(place, value) in edits {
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

/// The first place of the light records of the game's cars a mod gave another model: car `n` has the
/// `n`th. The place after the game's 34 is the one a kind that is none of the known ones is read from.
pub const FIRST_REPLACED_RECORD: u32 = CARS as u32 + 1;
/// The first place of the light records of the models of their own the cars mods add have: one a
/// car that has one, in the cars' order, as many as there are.
pub const FIRST_OWN_RECORD: u32 = FIRST_REPLACED_RECORD + CARS as u32;
/// The longest name of a new car, without its class's mark: what the menus' rows have room for.
pub const NAME_LENGTH: usize = 32;
/// The longest id of a new car.
const ID_LENGTH: usize = 32;

/// A car a mod adds: the file `cars/<id>.toml`.
///
/// ```toml
/// # cars/my_rally_car.toml
/// [car]
/// name = "My Rally Car"   # up to 32 printable ASCII characters
/// category = "N2000"      # the class or category it races in; left out: the class of car 7
/// model = 7               # the original car whose model, pictures, lights and sounds it uses
///
/// [spec]                  # the spec of car 7 with these figures written over
/// engine_top = 9000
/// ```
///
/// The car takes the first free slot from 34 on when the mods are loaded; the id, not the slot,
/// is what a replay or a saved game names it by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NewCar {
    /// The id: the file's stem.
    pub id: String,
    /// The name shown in the menus.
    pub name: String,
    /// The original car (0 ..= 33) it is made from.
    pub model: usize,
    /// The class or the category the car says it races in (`category`); none: its model's class.
    pub category: Option<Group>,
    /// The lines of the car's description on its spec page (`DESCRIPTION_LINES` at most); none:
    /// the model's own.
    pub description: Vec<String>,
    /// What its engine, transmission and vehicle pages say in place of the model's (`[sheet]`).
    pub sheet: Sheet,
    /// The car's own model (`[model]`), when it has one.
    pub own: Option<ModelSpec>,
    /// The pictures of the car's HUD icon (`icon`, `icon_mask` of `[car]`), when it names them.
    pub icon: Option<IconSpec>,
    /// The sounds and menu pictures the car's file names (`[sounds]`, `[pictures]`).
    pub media: CarMedia,
    edits: Vec<(Place, u32)>,
}

/// The lines of a car's description on its spec page.
pub const DESCRIPTION_LINES: usize = 7;
/// The longest line of a new car's description, in characters.
pub const DESCRIPTION_WIDTH: usize = 48;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNew {
    car: RawCar,
    #[serde(default)]
    spec: BTreeMap<String, toml::Value>,
    #[serde(default)]
    flags: BTreeMap<String, toml::Value>,
    model: Option<RawModel>,
    #[serde(default)]
    sounds: RawSounds,
    #[serde(default)]
    pictures: RawPictures,
    #[serde(default)]
    sheet: RawSheet,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCar {
    name: String,
    model: i64,
    category: Option<String>,
    #[serde(default)]
    description: Vec<String>,
    icon: Option<String>,
    icon_mask: Option<String>,
}

/// The icon pictures a car file names, each checked as a picture's name; both or neither.
fn icon_spec(icon: Option<String>, mask: Option<String>) -> Result<Option<IconSpec>, String> {
    let (picture, mask) = match (icon, mask) {
        (None, None) => return Ok(None),
        (Some(picture), Some(mask)) => (picture, mask),
        (Some(_), None) => return Err("car.icon: the icon needs its icon_mask too".to_owned()),
        (None, Some(_)) => return Err("car.icon_mask: a mask needs the car's icon".to_owned()),
    };
    for (key, name) in [("icon", &picture), ("icon_mask", &mask)] {
        crate::mods::id::check_name(name).map_err(|e| {
            format!(
                "car.{key}: {}: {e} (a picture of the mod's own)",
                crate::mods::clip(name)
            )
        })?;
    }
    Ok(Some(IconSpec { picture, mask }))
}

/// Whether a car's pages can show `text`: at most `most` characters, each one the game's fonts have.
pub(super) fn fits_page(text: &str, most: usize) -> bool {
    text.chars().count() <= most && first_unsupported(text).is_none()
}

/// What a file of the folder `cars/` is.
// A file is read once and held briefly: boxing the new car would only add an indirection.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CarFile {
    /// A change to one of the game's cars (`cars/<NN>.toml`) or of another mod's
    /// (`cars/<mod>/<car>.toml`).
    Patch(CarPatch),
    /// A car the mod adds (`cars/<id>.toml`).
    New(NewCar),
}

impl CarFile {
    /// The file `cars/<stem>.toml` in `text`: a patch when its stem is two digits or a mod's id and
    /// a car's, else a new car.
    pub fn parse(stem: &str, text: &str) -> Result<CarFile, String> {
        Self::parse_with(stem, text, &|text| Ok(text.to_owned()))
    }

    /// The same, a new car's name and description lines put through `resolve` first (a mod's
    /// texts in the player's language) and then held to the rules of a plain text.
    pub fn parse_with(
        stem: &str,
        text: &str,
        resolve: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<CarFile, String> {
        if number_of_stem(stem).is_some() || stem.contains('/') {
            CarPatch::parse(stem, text).map(CarFile::Patch)
        } else {
            NewCar::parse_with(stem, text, resolve).map(CarFile::New)
        }
    }
}

impl NewCar {
    /// The car's id as a content id of the mod `mod_id` (`mod:car`), the name a replay or a saved
    /// game keeps it by.
    pub fn content_id(&self, mod_id: &ModId) -> ContentId {
        ContentId::new(mod_id.clone(), &self.id).expect("a car id is a content name")
    }

    /// The file's key in its mod's folder.
    pub fn key(&self) -> String {
        format!("{FOLDER}{}{ENDING}", self.id)
    }

    /// The names the game asks for the car's sounds and pictures by, the car being of the mod `mod_id`,
    /// and the mod's files read for them.
    pub fn aliases(&self, mod_id: &ModId) -> Vec<(String, String)> {
        self.media.aliases(&self.media_home(mod_id))
    }

    /// What the car races in, its model being of the class `model_class`.
    pub fn group(&self, model_class: u32) -> Group {
        self.category.clone().unwrap_or(Group::Class(model_class))
    }

    /// The class of the game the car counts as wherever only those are known: the one it says,
    /// else its model's (`model_class`).
    pub fn class(&self, model_class: u32) -> u32 {
        match self.category {
            Some(Group::Class(class)) => class,
            _ => model_class,
        }
    }

    fn media_home(&self, mod_id: &ModId) -> String {
        format!("{mod_id}/{}", self.id)
    }

    /// The car in `text`, the file `cars/<stem>.toml` (a stem that is not two digits); or the reason
    /// it is not one.
    pub fn parse(stem: &str, text: &str) -> Result<NewCar, String> {
        Self::parse_with(stem, text, &|text| Ok(text.to_owned()))
    }

    /// The same, the name and description lines put through `resolve` first.
    pub fn parse_with(
        stem: &str,
        text: &str,
        resolve: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<NewCar, String> {
        let file = format!("{FOLDER}{stem}{ENDING}");
        let fail = |why: String| format!("{file}: {why}");
        let id_ok = !stem.is_empty()
            && stem.len() <= ID_LENGTH
            && stem
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
            && !stem.bytes().all(|b| b.is_ascii_digit());
        if !id_ok {
            return Err(fail(format!(
                "a new car's file is named by an id of lower-case letters, digits, _ and - \
                 (at most {ID_LENGTH}, not only digits: those name the game's cars), e.g. \
                 cars/my_rally_car.toml"
            )));
        }
        let mut raw: RawNew =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::first_line(&e)))?;
        raw.car.name = resolve(&raw.car.name).map_err(&fail)?;
        raw.car.description = raw
            .car
            .description
            .iter()
            .map(|line| resolve(line))
            .collect::<Result<_, _>>()
            .map_err(&fail)?;
        let name = raw.car.name;
        if name.is_empty()
            || name.len() > NAME_LENGTH
            || !name.bytes().all(|b| (b' '..=b'~').contains(&b))
            || name.starts_with(' ')
            || name.ends_with(' ')
        {
            return Err(fail(format!(
                "car.name: 1 to {NAME_LENGTH} printable ASCII characters, none of them a space at either end"
            )));
        }
        let model = match usize::try_from(raw.car.model) {
            Ok(n) if n < CARS => n,
            _ => {
                return Err(fail(format!(
                    "car.model: {} is not an original car's number, 0 to {}",
                    raw.car.model,
                    CARS - 1
                )));
            }
        };
        let category = raw
            .car
            .category
            .map(|name| Group::parse(&name))
            .transpose()
            .map_err(|why| fail(format!("car.category: {why}")))?;
        let description = raw.car.description;
        if description.len() > DESCRIPTION_LINES
            || !description.iter().all(|l| fits_page(l, DESCRIPTION_WIDTH))
        {
            return Err(fail(format!(
                "car.description: at most {DESCRIPTION_LINES} lines of at most {DESCRIPTION_WIDTH} characters, letters with accents (Latin-1) among them"
            )));
        }
        let icon = icon_spec(raw.car.icon, raw.car.icon_mask).map_err(&fail)?;
        let media = CarMedia::from_raw(raw.sounds, raw.pictures).map_err(&fail)?;
        let sheet = Sheet::from_raw(raw.sheet, resolve).map_err(&fail)?;
        let edits = edits_of(&raw.spec, &raw.flags).map_err(fail)?;
        let own = own_model(raw.model, &edits, &media).map_err(fail)?;
        Ok(NewCar {
            sheet,
            id: stem.to_owned(),
            name,
            model,
            category,
            description,
            own,
            icon,
            media,
            edits,
        })
    }

    /// The car as data for slot `slot`: the model's car with the file's figures written over, the
    /// title "<slot> <name>" (as much of it as a title holds). A car without a model, an icon of its own has its model's as `games`
    /// (the game's cars as the patches left them) has them.
    fn def(
        &self,
        slot: usize,
        games: &[CarDef],
        own: Option<OwnModel>,
        icon: Option<IconPictures>,
    ) -> CarDef {
        let mut def = games[self.model];
        def.icon = icon.or(def.icon);
        if let Some(own) = own {
            lay_model(&mut def, own);
        }
        // The record's title, which no page shows, has the start of a long name.
        def.name = [b' '; 24];
        for (kept, byte) in def
            .name
            .iter_mut()
            .zip(format!("{slot:02} {}", self.name).bytes())
        {
            *kept = byte;
        }
        write_figures(&mut def, &self.media, &self.edits);
        def
    }
}

/// A car a mod in force adds: the car's file and its content id (`mod:car`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModCar {
    pub id: ContentId,
    pub car: NewCar,
    /// The car's model of its own with the object kinds and picture numbers the mods in force gave it
    /// (none for a car without one); its record is set by its place among the cars.
    pub own: Option<OwnModel>,
    /// The car's icon pictures with the numbers the mods in force gave them (none for a car without).
    pub icon: Option<IconPictures>,
}

impl ModCar {
    /// The names the game asks for the car's sounds and pictures by, and the mod's files read for them.
    pub fn aliases(&self) -> Vec<(String, String)> {
        self.car.aliases(&self.id.mod_id)
    }
}

/// The cars with `patches` and then `added` after the game's 34, in the order given: the car of
/// `added[k]` is car `34 + k`, however many there are. Two cars of one content id are refused. A
/// patch of a car that is not there does nothing.
pub fn cars_with_new(patches: &[ModPatch], added: &[ModCar]) -> Result<Vec<CarDef>, String> {
    let mut ids = std::collections::BTreeSet::new();
    if let Some(twin) = added.iter().find(|car| !ids.insert(&car.id)) {
        return Err(format!("two new cars have the id {}", twin.id));
    }
    let files = media_with_new(patches, added);
    let mut cars = cars_with(patches);
    // A new car starts from the original as the patches left it.
    let games = cars.clone();
    let mut own_models = 0;
    for (k, car) in added.iter().enumerate() {
        let changes = patches_of(patches, &car.id);
        // The record of the car's own model, given to a car that has one.
        let record = FIRST_OWN_RECORD + own_models;
        if car.own.is_some() || changes.clone().any(|p| p.own.is_some()) {
            own_models += 1;
        }
        let own = car.own.map(|own| OwnModel { record, ..own });
        let mut def = car.car.def(CARS + k, &games, own, car.icon);
        changes.for_each(|p| p.lay_on(&mut def, record));
        cars.push(with_mud_it_can_show(def, &files[CARS + k]));
    }
    Ok(cars)
}

/// The patches of the added car `id`, in their order.
fn patches_of<'a>(
    patches: &'a [ModPatch],
    id: &'a ContentId,
) -> impl Iterator<Item = &'a ModPatch> + Clone {
    patches
        .iter()
        .filter(move |p| matches!(&p.patch.car, Patched::Added(car) if car == id))
}

/// `def`, whose files are `files`, which gathers no mud when it has a model of its own and no mud picture:
/// the game's mud maps fit the game's pictures. (Another mod's patch of the car may ask for mud.)
fn with_mud_it_can_show(mut def: CarDef, files: &[(Slot, String)]) -> CarDef {
    if def.own.is_some() && !files.iter().any(|(slot, _)| *slot == Slot::Mud) {
        def.kinds.gets_mud = 0;
    }
    def
}

/// The files the mods in force gave each car's sounds and menu pictures (the names the game reads them
/// by), by the car's number: a car's own over its model's, a later patch's over both. A file that gives
/// another model takes the mud picture of the one before away: it fits that one's pictures.
pub fn media_with_new(patches: &[ModPatch], added: &[ModCar]) -> Vec<Vec<(Slot, String)>> {
    type Files = Vec<(Slot, String)>;
    let lay = |files: &mut Files, media: &CarMedia, home: &str, new_model: bool| {
        if new_model {
            files.retain(|(s, _)| *s != Slot::Mud);
        }
        for (slot, _) in media.files() {
            files.retain(|(s, _)| s != slot);
            files.extend(media.game_key(home, *slot).map(|key| (*slot, key)));
        }
    };
    let lay_patch = |files: &mut Files, p: &ModPatch| {
        let home = p.patch.media_home(&p.mod_id);
        lay(files, &p.patch.media, &home, p.patch.own.is_some());
    };
    let mut cars: Vec<Files> = vec![Files::new(); CARS];
    for p in patches {
        if let Patched::Game(number) = p.patch.car {
            lay_patch(&mut cars[number], p);
        }
    }
    for car in added {
        let mut files = cars[car.car.model].clone();
        lay(
            &mut files,
            &car.car.media,
            &car.car.media_home(&car.id.mod_id),
            car.car.own.is_some(),
        );
        patches_of(patches, &car.id).for_each(|p| lay_patch(&mut files, p));
        cars.push(files);
    }
    cars
}

/// The places the `[spec]` and `[flags]` tables of a car file write, sorted; or the reason one is
/// refused.
fn edits_of(
    spec: &BTreeMap<String, toml::Value>,
    flags: &BTreeMap<String, toml::Value>,
) -> Result<Vec<(Place, u32)>, String> {
    let mut edits = Vec::new();
    for (name, value) in spec {
        let Some(field) = SPEC_FIELDS.iter().find(|f| f.name == name) else {
            let known: Vec<&str> = SPEC_FIELDS.iter().map(|f| f.name).collect();
            return Err(format!(
                "spec.{name} is not a field of a car's spec (the fields are {})",
                known.join(", ")
            ));
        };
        let words = field_words(field, value).map_err(|e| format!("spec.{name}: {e}"))?;
        edits.extend(
            words
                .into_iter()
                .enumerate()
                .map(|(n, w)| (Place::Spec(field.first + n), w)),
        );
    }
    for (name, value) in flags {
        edits.push(flag_edit(name, value).map_err(|e| format!("flags.{name}: {e}"))?);
    }
    edits.sort_unstable();
    Ok(edits)
}

/// The original cars with `patches` laid on in the order given (a later patch of the same place
/// wins).
pub fn cars_with(patches: &[ModPatch]) -> Vec<CarDef> {
    let mut cars = original_cars();
    for patch in patches {
        if let Patched::Game(number) = patch.patch.car {
            patch.lay_on(&mut cars[number], FIRST_REPLACED_RECORD + number as u32);
        }
    }
    let files = media_with_new(patches, &[]);
    cars.into_iter()
        .zip(&files)
        .map(|(def, files)| with_mud_it_can_show(def, files))
        .collect()
}

/// The Clio of the game's update disc: an edition without the disc has none of its files.
pub const CLIO: usize = 33;
/// The car whose looks stand for the Clio's there: the same maker's, of the same class.
pub const CLIO_STAND_IN: usize = 0;

/// The cars of a game without the Clio's files: every car with its model has `CLIO_STAND_IN`'s in
/// its place, with the figures it had. Another player's Clio, or a replay's, is then drawn and
/// heard as that car and drives as itself.
pub fn without_clio(cars: &mut [CarDef]) {
    let looks = cars[CLIO_STAND_IN];
    for car in cars {
        if car.model == CLIO && car.own.is_none() {
            car.model = looks.model;
            car.own = looks.own;
            car.icon = car.icon.or(looks.icon);
            car.kinds = looks.kinds;
        }
    }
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
            // Compared as the figure the car keeps: a bound written in a file (0.1) is the
            // bound itself, not a hair under it.
            let kept = n as f32;
            if n.is_nan() || kept < low || kept > high {
                return Err(format!("{n} is not between {low} and {high}"));
            }
            Ok(kept.to_bits())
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

    fn mod_car(mod_id: &str, car: NewCar) -> ModCar {
        ModCar {
            id: car.content_id(&mod_id.parse().unwrap()),
            car,
            own: None,
            icon: None,
        }
    }

    /// The patch `text` of the mod `mod_id` for the car of `stem`, its `[model]` (when it has one) given
    /// the object kinds from `kind` on.
    fn mod_patch(mod_id: &str, stem: &str, text: &str, kind: u32) -> ModPatch {
        let patch = CarPatch::parse(stem, text).unwrap();
        ModPatch {
            mod_id: mod_id.parse().unwrap(),
            own: patch.own.as_ref().map(|spec| {
                OwnModel::new(
                    spec,
                    [kind, kind + 1, kind + 2],
                    [kind + 1000; 8],
                    [kind + 1000; 8],
                )
            }),
            icon: None,
            patch,
        }
    }

    const MODEL: &str = "[model]\nbody = \"b\"\nhull = \"h\"\n\
        pictures = [\"p\", \"p\", \"p\", \"p\", \"p\", \"p\", \"p\", \"p\"]\n\
        [model.wheels]\ntrack = 0.8\nfront = 1.3\nrear = 1.3\nheight = 0.3\n";

    /// Without the Clio's files its car keeps its own figures and has the stand-in's looks; a Clio a
    /// mod gave a model of its own keeps that, and no other car changes.
    #[test]
    fn a_missing_clio_borrows_only_the_looks() {
        let whole = cars_with(&[]);
        let mut cars = whole.clone();
        without_clio(&mut cars);
        assert_eq!(cars[CLIO].spec, whole[CLIO].spec);
        assert_eq!(cars[CLIO].name, whole[CLIO].name);
        assert_eq!(cars[CLIO].kinds, whole[CLIO_STAND_IN].kinds);
        assert_eq!(cars[CLIO].model, CLIO_STAND_IN);
        assert_eq!(cars[..CLIO], whole[..CLIO]);
        let mut own = cars_with(&[mod_patch("m", "33", MODEL, 700)]);
        assert!(own[CLIO].own.is_some());
        let kept = own.clone();
        without_clio(&mut own);
        assert_eq!(own, kept);
    }

    #[test]
    fn a_patch_gives_a_car_of_the_game_another_model_in_its_own_place() {
        let mud = mod_patch("a", "07", "[flags]\ngets_mud = true\n", 0);
        let model = mod_patch("b", "07", MODEL, 700);
        let cars = cars_with(&[model.clone(), mud]);
        let old = original_cars();
        let own = cars[7].own.unwrap();
        assert_eq!(own.record, FIRST_REPLACED_RECORD + 7);
        assert_eq!((cars[7].shape(), cars[7].model), (own.record, 7));
        let kinds = cars[7].kinds;
        assert_eq!(
            [kinds.object, kinds.table_10, kinds.table_11],
            [700, 701, 702]
        );
        assert_eq!((kinds.picture, kinds.light_record), (1700, own.record));
        // No mud, whatever another mod asks for; the rest is the car's.
        assert_eq!(kinds.gets_mud, 0);
        assert_eq!((cars[7].name, cars[7].spec), (old[7].name, old[7].spec));
        assert_eq!(cars[8], old[8]);
        // A later model wins.
        let later = mod_patch("c", "07", MODEL, 800);
        assert_eq!(cars_with(&[model, later])[7].kinds.object, 800);
    }

    #[test]
    fn a_model_gathers_mud_where_its_own_mud_picture_says() {
        let mud = "[pictures]\nmud = \"m.pcx\"\n";
        let muddy = mod_patch("a", "24", &format!("{MODEL}{mud}"), 700);
        let gets = |patches: &[ModPatch]| {
            let files = media_with_new(patches, &[]);
            let named = files[24].iter().any(|(slot, _)| *slot == Slot::Mud);
            (cars_with(patches)[24].kinds.gets_mud, named)
        };
        // Car 24 gathers none by itself.
        assert_eq!(gets(&[]), (0, false));
        assert_eq!(gets(std::slice::from_ref(&muddy)), (1, true));
        // A later model has other pictures: the mud of the one before does not fit them.
        let clean = mod_patch("b", "24", MODEL, 800);
        assert_eq!(gets(&[muddy.clone(), clean]), (0, false));
        let off = mod_patch("b", "24", "[flags]\ngets_mud = false\n", 0);
        assert_eq!(gets(&[muddy.clone(), off]), (0, true));
        // A new car made from it, with its model and with one of its own.
        let new = NEW.replace("model = 7", "model = 24");
        let plain = mod_car("m", NewCar::parse("one", &new).unwrap());
        let mut own = mod_car("m", NewCar::parse("two", &format!("{new}{MODEL}")).unwrap());
        own.own = muddy.own;
        let cars = cars_with_new(&[muddy], &[plain, own]).unwrap();
        assert_eq!([CARS, CARS + 1].map(|n| cars[n].kinds.gets_mud), [1, 0]);
    }

    #[test]
    fn a_patch_changes_a_car_another_mod_adds_and_waits_for_it() {
        let car = |id: &str| mod_car("m", NewCar::parse(id, NEW).unwrap());
        let patch = mod_patch(
            "p",
            "m/two",
            &format!("[spec]\nengine_top = 7000\n{MODEL}"),
            700,
        );
        let patches = [patch];
        let cars = cars_with_new(&patches, &[car("one"), car("two")]).unwrap();
        assert_eq!((cars[CARS].spec[23], cars[CARS + 1].spec[23]), (9000, 7000));
        assert_eq!(cars[CARS].own, None);
        // The first added car with a model of its own.
        assert_eq!(cars[CARS + 1].own.unwrap().record, FIRST_OWN_RECORD);
        assert_eq!(&cars[..CARS], &original_cars()[..]);
        // The car is not there: nothing changes.
        let cars = cars_with_new(&patches, &[car("one")]).unwrap();
        assert_eq!(cars, cars_with_new(&[], &[car("one")]).unwrap());
    }

    #[test]
    fn a_new_car_looks_like_its_model_as_the_mods_left_it() {
        let patches = [mod_patch("p", "07", MODEL, 700)];
        let plain = mod_car("m", NewCar::parse("one", NEW).unwrap());
        let mut own = mod_car("m", NewCar::parse("two", NEW).unwrap());
        own.own = Some(OwnModel {
            kinds: [900; 3],
            ..patches[0].own.unwrap()
        });
        let cars = cars_with_new(&patches, &[plain, own]).unwrap();
        assert_eq!(cars[CARS].own, cars[7].own);
        let own = cars[CARS + 1].own.unwrap();
        assert_eq!((own.kinds, own.record), ([900; 3], FIRST_OWN_RECORD));
    }

    #[test]
    fn any_number_of_cars_come_in_each_with_a_light_record_of_its_own() {
        const ADDED: usize = 300;
        let mut patches: Vec<ModPatch> = (0..CARS)
            .map(|n| mod_patch("p", &format!("{n:02}"), MODEL, 700))
            .collect();
        let added: Vec<ModCar> = (0..ADDED)
            .map(|k| mod_car("m", NewCar::parse(&format!("c{k:03}"), NEW).unwrap()))
            .collect();
        for k in 0..ADDED {
            patches.push(mod_patch("p", &format!("m/c{k:03}"), MODEL, 800));
        }
        let cars = cars_with_new(&patches, &added).unwrap();
        assert_eq!(cars.len(), CARS + ADDED);
        let records: Vec<u32> = cars.iter().map(|car| car.own.unwrap().record).collect();
        let expected: Vec<u32> = (0..(CARS + ADDED) as u32)
            .map(|n| FIRST_REPLACED_RECORD + n)
            .collect();
        assert_eq!(records, expected);
        assert_eq!(&cars[CARS + ADDED - 1].name[..3], b"333");
    }

    #[test]
    fn a_cars_files_are_its_own_over_its_models_and_a_later_patchs_over_both() {
        let sound = |slot: &str| format!("[sounds]\n{slot} = \"s.wav\"\n");
        let both = format!("{}throttle = \"t.wav\"\n", sound("revs"));
        let patches = [
            mod_patch("p", "07", &both, 0),
            mod_patch("q", "m/one", &sound("revs"), 0),
        ];
        let one = mod_car("m", NewCar::parse("one", NEW).unwrap());
        let files = media_with_new(&patches, &[one]);
        let of = |car: usize, slot: Slot| {
            let found = files[car].iter().find(|(s, _)| *s == slot);
            found.map(|(_, key)| key.as_str())
        };
        assert_eq!(of(7, Slot::Revs), Some("files/s/extr/car/p/07/revs.wav"));
        assert_eq!(
            of(CARS, Slot::Revs),
            Some("files/s/extr/car/q/m/one/revs.wav")
        );
        assert_eq!(
            of(CARS, Slot::Throttle),
            Some("files/s/extr/car/p/07/throttle.wav")
        );
        assert_eq!(of(8, Slot::Revs), None);
        // The names the game asks for are those the mod's files are given.
        let q = &patches[1];
        let aliases = q.patch.aliases(&q.mod_id);
        assert_eq!(
            aliases,
            [(
                "files/s/extr/car/q/m/one/revs.wav".to_owned(),
                "s.wav".to_owned()
            )]
        );
    }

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
    fn a_car_names_its_icon_and_its_mask_together() {
        let text = |extra: &str| format!("[car]\nname = \"X\"\nmodel = 3\n{extra}\n");
        let none = NewCar::parse("x", &text("")).unwrap();
        assert_eq!(none.icon, None);
        let both = NewCar::parse("x", &text("icon = \"i\"\nicon_mask = \"m\"")).unwrap();
        assert_eq!(
            both.icon,
            Some(IconSpec {
                picture: "i".into(),
                mask: "m".into()
            })
        );
        let why = NewCar::parse("x", &text("icon = \"i\"")).unwrap_err();
        assert!(why.contains("icon_mask"), "{why}");
        let why = NewCar::parse("x", &text("icon_mask = \"m\"")).unwrap_err();
        assert!(why.contains("car.icon_mask"), "{why}");
        // The pictures are the mod's own.
        let why = NewCar::parse("x", &text("icon = \"pack/i\"")).unwrap_err();
        assert!(why.contains("car.icon"), "{why}");
    }

    #[test]
    fn an_icon_picture_is_a_whole_sheet() {
        let head = |w: u16, h: u16| {
            let mut head = vec![0u8; 128];
            head[8..10].copy_from_slice(&(w - 1).to_le_bytes());
            head[10..12].copy_from_slice(&(h - 1).to_le_bytes());
            head
        };
        assert_eq!(check_icon_sheet(&head(256, 256)), Ok(()));
        let why = check_icon_sheet(&head(82, 42)).unwrap_err();
        assert!(why.contains("82 x 42"), "{why}");
        assert!(check_icon_sheet(&[0; 4]).is_err());
    }

    #[test]
    fn a_new_cars_icon_is_in_its_row_and_the_games_cars_have_none() {
        let icon = IconPictures {
            picture: 3000,
            mask: 3001,
        };
        let car = NewCar::parse("x", "[car]\nname = \"X\"\nmodel = 3\n").unwrap();
        let added = ModCar {
            id: car.content_id(&"m".parse().unwrap()),
            car,
            own: None,
            icon: Some(icon),
        };
        let cars = cars_with_new(&[], &[added]).unwrap();
        assert_eq!(cars[CARS].icon, Some(icon));
        assert!(cars[..CARS].iter().all(|c| c.icon.is_none()));
    }

    #[test]
    fn the_original_cars_keep_the_kind_tables_bit_for_bit() {
        let mut cars = original_cars();
        assert_eq!(cars.len(), CARS);
        // But for the MF Boyota's inside views, which the original left off.
        assert_eq!(cars[24].kinds.has_views, 1);
        cars[24].kinds.has_views = 0;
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
        assert_eq!(patch.car, Patched::Game(7));
        assert_eq!(patch.key(), "cars/07.toml");
        let cars = cars_with(&[mod_patch("m", "07", text, 0)]);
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
        let a = mod_patch("a", "01", "[spec]\nengine_top = 9000\ngear_count = 5\n", 0);
        let b = mod_patch("b", "01", "[spec]\nengine_top = 8000\n", 0);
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
        assert!(reason("07", "[car]\nname = \"X\"\n").contains("name"));
        assert!(reason("07", "[car]\nicon = \"i\"\n").contains("icon_mask"));
        assert!(reason("07", &format!("{MODEL}[flags]\ngets_mud = true\n")).contains("names none"));
        let mud = "[pictures]\nmud = \"m.pcx\"\n";
        assert!(CarPatch::parse("07", &format!("{MODEL}[flags]\ngets_mud = true\n{mud}")).is_ok());
        assert!(
            reason("Mod A/x", "[spec]\ngear_count = 5\n").contains("cars/other_mod/its_car.toml")
        );
        assert!(reason("07", "[spec]\nspeed = 5\n").contains("spec.speed is not a field"));
        assert!(reason("07", "[stats]\nx = 1\n").contains("07.toml"));
        assert!(
            reason("07", "[spec]\ndrive_kind = 2\n")
                .contains("spec.drive_kind: 2 is not between 0 and 1")
        );
        assert!(reason("07", "[spec]\ngear_count = 2\n").contains("between 3 and 7"));
        assert!(reason("07", "[spec]\nengine_top = 20001\n").contains("between 1000 and 20000"));
        assert!(
            reason("07", "[spec]\ngrip_scale = 9.0\n")
                .contains("spec.grip_scale: 9 is not between")
        );
        assert!(reason("07", "[spec]\ngrip_scale = nan\n").contains("not between"));
        // The bounds themselves are taken, as they are written in a file.
        assert!(CarPatch::parse("07", "[spec]\ngrip_scale = 0.1\n").is_ok());
        assert!(CarPatch::parse("07", "[spec]\ngrip_scale = 4.0\n").is_ok());
        assert!(reason("07", "[spec]\ngrip_scale = 0.09\n").contains("not between"));
        assert!(reason("07", "[spec]\ngear_count = 5.5\n").contains("whole number"));
        assert!(reason("07", "[spec]\nsurface = [1.0, 1.0]\n").contains("3 numbers"));
        assert!(reason("07", "[spec]\ndrive_kind = [1]\n").contains("not a list"));
        assert!(reason("07", "[flags]\ngets_mud = 1\n").contains("`true` or `false`"));
        assert!(reason("07", "[flags]\nlights = 34\n").contains("not a car's number"));
        assert!(reason("07", "[flags]\nwings = true\n").contains("flags.wings"));
        assert!(reason("07", "[spec\n").contains("07.toml"));
    }

    const NEW: &str = "[car]\nname = \"My Rally Car\"\nmodel = 7\n[spec]\nengine_top = 9000\n";

    #[test]
    fn a_new_car_is_its_model_with_its_own_name_and_figures() {
        let car = NewCar::parse("my_rally_car", NEW).unwrap();
        assert_eq!((car.id.as_str(), car.model), ("my_rally_car", 7));
        let cars = cars_with_new(&[], &[mod_car("m", car)]).unwrap();
        let old = original_cars();
        assert_eq!(&cars[..CARS], &old[..]);
        assert_eq!(cars.len(), CARS + 1);
        let new = cars[CARS];
        assert_eq!(&new.name, b"34 My Rally Car         ");
        let long = "n".repeat(NAME_LENGTH);
        let named = NewCar::parse("x", &NEW.replace("My Rally Car", &long)).unwrap();
        assert_eq!(named.name, long);
        let cars = cars_with_new(&[], &[mod_car("m", named)]).unwrap();
        assert_eq!(&cars[CARS].name, b"34 nnnnnnnnnnnnnnnnnnnnn");
        assert_eq!(new.model, 7);
        assert_eq!(new.kinds, old[7].kinds);
        assert_eq!(new.spec[23], 9000);
        assert_eq!(new.spec[24], old[7].spec[24]);
    }

    #[test]
    fn a_new_car_starts_from_the_original_as_the_patches_left_it() {
        let patch = mod_patch("p", "07", "[spec]\ngear_count = 5\n", 0);
        let car = NewCar::parse("x1", NEW).unwrap();
        let cars = cars_with_new(&[patch], &[mod_car("m", car)]).unwrap();
        assert_eq!(cars[CARS].spec[1], 5);
    }

    #[test]
    fn new_cars_take_the_slots_in_order_and_are_limited() {
        let a = NewCar::parse("a", NEW).unwrap();
        let b = NewCar::parse("b", NEW).unwrap();
        let cars = cars_with_new(&[], &[mod_car("m", a.clone()), mod_car("m", b.clone())]).unwrap();
        assert_eq!(&cars[CARS + 1].name[..5], b"35 My");
        assert!(
            cars_with_new(&[], &[mod_car("m", a.clone()), mod_car("m", a.clone())])
                .unwrap_err()
                .contains("id m:a")
        );
        // The same file name in two mods is two cars.
        assert!(cars_with_new(&[], &[mod_car("m", a.clone()), mod_car("n", a)]).is_ok());
    }

    /// The Blender add-on's form shows a base car's figures from a list of its own.
    #[test]
    fn the_blender_add_ons_list_of_the_cars_figures_is_the_games() {
        let mut list = "# The driving figures of the game's 34 cars, in their order, for the form \"How it drives\" (rc2k_drive.py).\n\
                        # A test of rc2k_core (car_def) writes this file when RC2K_WRITE_CARS is set, and else compares it.\n"
            .to_owned();
        for car in original_cars() {
            let title = String::from_utf8_lossy(&car.name[3..])
                .trim_end()
                .to_owned();
            list += &format!("\n[[car]]\nname = \"{title}\"\n");
            for field in &SPEC_FIELDS {
                let figures: Vec<String> = car.spec[field.first..field.first + field.count]
                    .iter()
                    .map(|&word| match field.range {
                        Range::Whole(..) => word.to_string(),
                        Range::Float(..) => f32::from_bits(word).to_string(),
                    })
                    .collect();
                list += &match figures.as_slice() {
                    [one] => format!("{} = {one}\n", field.name),
                    all => format!("{} = [{}]\n", field.name, all.join(", ")),
                };
            }
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tools/blender/rc2k_cars.toml"
        );
        if std::env::var_os("RC2K_WRITE_CARS").is_some() {
            std::fs::write(path, &list).unwrap();
        }
        // A checkout on Windows may have the lines ended its way.
        let kept = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        assert!(
            kept == list,
            "{path} differs: run this test with RC2K_WRITE_CARS=1"
        );
    }

    #[test]
    fn a_new_car_may_have_its_own_description_lines() {
        let with = |lines: &str| format!("[car]\nname = \"X\"\nmodel = 3\ndescription = {lines}\n");
        assert!(NewCar::parse("x1", NEW).unwrap().description.is_empty());
        let car = NewCar::parse("x1", &with("[\"One\", \"Two\"]")).unwrap();
        assert_eq!(car.description, ["One", "Two"]);
        // Counted in characters, not bytes.
        let accents = format!("[\"{}\"]", "\u{e9}".repeat(DESCRIPTION_WIDTH));
        assert!(NewCar::parse("x1", &with(&accents)).is_ok());
        let eight = format!("[{}]", ["\"a\""; 8].join(","));
        let long = format!("[\"{}\"]", "a".repeat(DESCRIPTION_WIDTH + 1));
        for bad in [
            eight.as_str(),
            long.as_str(),
            "[\"\u{436}\"]",
            "[\"a\\tb\"]",
        ] {
            let why = NewCar::parse("x1", &with(bad)).unwrap_err();
            assert!(why.contains("car.description"), "{why}");
        }
    }

    #[test]
    fn a_new_car_is_refused_with_the_reason() {
        let bad = |stem: &str, text: &str| NewCar::parse(stem, text).unwrap_err();
        assert!(bad("07", NEW).contains("named by an id"));
        assert!(bad("My Car", NEW).contains("named by an id"));
        assert!(bad("", NEW).contains("named by an id"));
        assert!(bad("x", "[spec]\nengine_top = 9000\n").contains("x.toml"));
        assert!(bad("x", "[car]\nname = \"\"\nmodel = 1\n").contains("car.name"));
        assert!(bad("x", "[car]\nname = \"a\\u00e9\"\nmodel = 1\n").contains("car.name"));
        assert!(bad("x", "[car]\nname = \" a\"\nmodel = 1\n").contains("car.name"));
        let long = "n".repeat(NAME_LENGTH + 1);
        assert!(bad("x", &format!("[car]\nname = \"{long}\"\nmodel = 1\n")).contains("car.name"));
        assert!(bad("x", "[car]\nname = \"a\"\nmodel = 34\n").contains("car.model: 34"));
        assert!(bad("x", "[car]\nname = \"a\"\nmodel = -1\n").contains("car.model"));
        assert!(
            bad(
                "x",
                "[car]\nname = \"a\"\nmodel = 1\n[spec]\ngear_count = 9\n"
            )
            .contains("spec.gear_count")
        );
        assert!(bad("x", "[car]\nname = \"a\"\nmodel = 1\nlook = 2\n").contains("x.toml"));
    }

    #[test]
    fn the_files_of_the_folder_are_found_by_key() {
        assert_eq!(stem_of_key("cars/07.toml"), Some("07"));
        assert_eq!(stem_of_key("cars/other/kart.toml"), Some("other/kart"));
        assert_eq!(stem_of_key("cars/a/b/c.toml"), None);
        assert_eq!(stem_of_key("cars//c.toml"), None);
        assert_eq!(stem_of_key("rallies/07.toml"), None);
        assert_eq!(stem_of_key("cars/07.txt"), None);
    }
}
