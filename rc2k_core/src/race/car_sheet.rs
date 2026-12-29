//! What a new car's pages say of it (`[sheet]` of its file): the engine, transmission and vehicle
//! pages' figures and words. They are only shown: how the car drives is `[spec]`, so a sheet is not
//! part of what replays, saved games and records compare of a mod (`played_bytes`).
//!
//! ```toml
//! [sheet]                      # each optional: one left out is the model's; a figure of 0 shows "n/a"
//! capacity = 1998              # cubic centimetres
//! engine = "4 in line"
//! power = 210                  # brake horsepower
//! length = 4200                # millimetres
//! weight = 980                 # kilograms
//! ```

use std::borrow::Cow;

use serde::Deserialize;

use super::car_def::fits_page;
use crate::screens::car_pages::CarDescription;

/// The words of a sheet, in the order of their text ids.
pub const TEXTS: usize = 9;
/// The longest word of a sheet, in characters: what fits beside its label on the page.
pub const TEXT_WIDTH: usize = 24;
/// The table's head in the car's file.
const HEAD: &str = "[sheet]";

/// The longest length, in millimetres: past it the game takes some lengths for one not known.
const MOST_LENGTH: f64 = 5900.0;

/// A new car's sheet: what is none is the model's.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sheet {
    /// The figures in the description's own units, by `FIGURES`.
    figures: [Option<u32>; FIGURES.len()],
    texts: [Option<String>; TEXTS],
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSheet {
    capacity: Option<f64>,
    engine: Option<String>,
    power: Option<f64>,
    power_rpm: Option<f64>,
    torque: Option<f64>,
    torque_rpm: Option<f64>,
    bore: Option<f64>,
    stroke: Option<f64>,
    compression: Option<String>,
    transmission: Option<String>,
    drive: Option<String>,
    steering: Option<String>,
    front_brake_size: Option<f64>,
    front_brakes: Option<String>,
    rear_brake_size: Option<f64>,
    rear_brakes: Option<String>,
    front_suspension: Option<String>,
    rear_suspension: Option<String>,
    length: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    wheelbase: Option<f64>,
    front_track: Option<f64>,
    rear_track: Option<f64>,
    weight: Option<f64>,
}

/// A figure of the sheet: its key, the most it may be, how many of the description's units one of
/// the file's is, and its place in the description.
struct Kind {
    key: &'static str,
    most: f64,
    scale: f64,
    place: fn(&mut CarDescription) -> &mut u32,
}

/// Millimetres in hundredths of a yard, a tenth of one the least shown.
const LENGTH: f64 = 10.0 / 0.9144;
/// Newton metres in tenths of a pound foot.
const TORQUE: f64 = 10.0 / 1.355_818;
/// Kilograms in tenths of a pound.
const WEIGHT: f64 = 10.0 / 0.4536;

const fn kind(
    key: &'static str,
    most: f64,
    scale: f64,
    place: fn(&mut CarDescription) -> &mut u32,
) -> Kind {
    Kind {
        key,
        most,
        scale,
        place,
    }
}

const FIGURES: [Kind; 16] = [
    kind("capacity", 20_000.0, 1.0, |d| &mut d.capacity),
    kind("power", 5_000.0, 10.0, |d| &mut d.power),
    kind("power_rpm", 30_000.0, 1.0, |d| &mut d.power_rpm),
    kind("torque", 5_000.0, TORQUE, |d| &mut d.torque),
    kind("torque_rpm", 30_000.0, 1.0, |d| &mut d.torque_rpm),
    kind("bore", MOST_LENGTH, LENGTH, |d| &mut d.bore),
    kind("stroke", MOST_LENGTH, LENGTH, |d| &mut d.stroke),
    kind("front_brake_size", MOST_LENGTH, LENGTH, |d| {
        &mut d.front_brake_size
    }),
    kind("rear_brake_size", MOST_LENGTH, LENGTH, |d| {
        &mut d.rear_brake_size
    }),
    kind("length", MOST_LENGTH, LENGTH, |d| &mut d.length),
    kind("width", MOST_LENGTH, LENGTH, |d| &mut d.width),
    kind("height", MOST_LENGTH, LENGTH, |d| &mut d.height),
    kind("wheelbase", MOST_LENGTH, LENGTH, |d| &mut d.wheelbase),
    kind("front_track", MOST_LENGTH, LENGTH, |d| &mut d.front_track),
    kind("rear_track", MOST_LENGTH, LENGTH, |d| &mut d.rear_track),
    kind("weight", 20_000.0, WEIGHT, |d| &mut d.weight),
];

impl Sheet {
    /// The sheet of the file's table, its words put through `resolve` first; or the reason one is
    /// not usable.
    pub(super) fn from_raw(
        raw: RawSheet,
        resolve: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<Sheet, String> {
        let given = [
            raw.capacity,
            raw.power,
            raw.power_rpm,
            raw.torque,
            raw.torque_rpm,
            raw.bore,
            raw.stroke,
            raw.front_brake_size,
            raw.rear_brake_size,
            raw.length,
            raw.width,
            raw.height,
            raw.wheelbase,
            raw.front_track,
            raw.rear_track,
            raw.weight,
        ];
        let mut sheet = Sheet::default();
        for ((kind, value), kept) in FIGURES.iter().zip(given).zip(&mut sheet.figures) {
            let Some(value) = value else { continue };
            if !(0.0..=kind.most).contains(&value) {
                return Err(format!("sheet.{}: 0 to {}", kind.key, kind.most));
            }
            *kept = Some((value * kind.scale).round() as u32);
        }
        let texts = [
            ("engine", raw.engine),
            ("compression", raw.compression),
            ("transmission", raw.transmission),
            ("drive", raw.drive),
            ("steering", raw.steering),
            ("front_brakes", raw.front_brakes),
            ("rear_brakes", raw.rear_brakes),
            ("front_suspension", raw.front_suspension),
            ("rear_suspension", raw.rear_suspension),
        ];
        for ((key, text), kept) in texts.into_iter().zip(&mut sheet.texts) {
            let Some(text) = text else { continue };
            let text = resolve(&text)?;
            if text.is_empty() || !fits_page(&text, TEXT_WIDTH) {
                return Err(format!(
                    "sheet.{key}: 1 to {TEXT_WIDTH} characters, letters with accents (Latin-1) among them"
                ));
            }
            *kept = Some(text);
        }
        Ok(sheet)
    }

    /// Lays the sheet over `description`, its words by their ids, the first of them `first_text`.
    pub fn lay_over(&self, description: &mut CarDescription, first_text: u32) {
        for (kind, value) in FIGURES.iter().zip(self.figures) {
            if let Some(value) = value {
                *(kind.place)(description) = value;
            }
        }
        let d = description;
        let places = [
            &mut d.engine_type,
            &mut d.compression,
            &mut d.transmission,
            &mut d.drive,
            &mut d.steering,
            &mut d.front_brakes,
            &mut d.rear_brakes,
            &mut d.front_suspension,
            &mut d.rear_suspension,
        ];
        for ((id, place), text) in (first_text..).zip(places).zip(&self.texts) {
            if text.is_some() {
                *place = id;
            }
        }
    }

    /// The figures of `description` in a sheet's file's units, whole: each key and its figure.
    pub fn figures_of(mut description: CarDescription) -> [(&'static str, u32); FIGURES.len()] {
        FIGURES.each_ref().map(|kind| {
            let held = f64::from(*(kind.place)(&mut description));
            (kind.key, (held / kind.scale).round() as u32)
        })
    }

    /// Word `n` of the sheet, when it has it.
    pub fn text(&self, n: usize) -> Option<&str> {
        self.texts.get(n)?.as_deref()
    }
}

/// The bytes of a car's file that decide how it plays: all but its sheet, with the empty lines
/// before it. A file without one is all of it, so a car that gets a sheet stays the car its
/// replays were made with.
pub fn played_bytes(file: &[u8]) -> Cow<'_, [u8]> {
    let mut kept: Vec<u8> = Vec::new();
    // Where in `kept` the empty lines before the line looked at begin.
    let mut gap = 0;
    let (mut inside, mut found) = (false, false);
    for line in file.split_inclusive(|&b| b == b'\n') {
        let bare = line.trim_ascii();
        if bare.starts_with(b"[") {
            inside = bare == HEAD.as_bytes();
            if inside {
                found = true;
                kept.truncate(gap);
            }
        }
        if !inside {
            kept.extend_from_slice(line);
            if !bare.is_empty() {
                gap = kept.len();
            }
        }
    }
    if found {
        Cow::Owned(kept)
    } else {
        Cow::Borrowed(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::units::{self, Units};

    fn sheet(text: &str) -> Result<Sheet, String> {
        Sheet::from_raw(toml::from_str(text).unwrap(), &|t| Ok(t.to_owned()))
    }

    #[test]
    fn a_sheet_is_laid_over_the_models_figures() {
        let sheet = sheet(
            "capacity = 1998\nengine = \"One box\"\npower = 210\ntorque = 250\nlength = 4200\n\
             weight = 980.5\nrear_suspension = \"None\"\nbore = 0",
        )
        .unwrap();
        let mut d = CarDescription {
            car: 40,
            width: 7,
            drive: 9,
            bore: 5,
            ..CarDescription::default()
        };
        sheet.lay_over(&mut d, 0x3000);
        assert_eq!((d.car, d.width, d.drive, d.bore), (40, 7, 9, 0));
        assert_eq!((d.engine_type, d.rear_suspension), (0x3000, 0x3008));
        assert_eq!(
            (sheet.text(0), sheet.text(1), sheet.text(8), sheet.text(9)),
            (Some("One box"), None, Some("None"), None)
        );
        // As the page shows them in metric units.
        assert_eq!(d.capacity, 1998);
        assert_eq!(units::power(d.power, Units::Imperial).text, b"210");
        assert_eq!(units::length(d.length, Units::Metric).text, b"4200.0");
        assert_eq!(units::weight(d.weight, Units::Metric).text, b"980");
        // 250 Nm: 184 lb.ft, 25.5 kg.m.
        assert_eq!(units::torque(d.torque, Units::Imperial).text, b"184");
        assert_eq!(units::torque(d.torque, Units::Metric).text, b"25.5");
    }

    #[test]
    fn a_descriptions_figures_are_those_its_sheet_gave() {
        let mut d = CarDescription::default();
        sheet("power = 210\ntorque = 250\nlength = 4200\nweight = 981")
            .unwrap()
            .lay_over(&mut d, 0);
        let given = Sheet::figures_of(d).into_iter().filter(|&(_, f)| f != 0);
        assert!(given.eq([
            ("power", 210),
            ("torque", 250),
            ("length", 4200),
            ("weight", 981)
        ]));
    }

    #[test]
    fn every_length_a_sheet_takes_is_shown() {
        for mm in 1..=MOST_LENGTH as u32 {
            let sheet = sheet(&format!("length = {mm}")).unwrap();
            let shown = units::length(sheet.figures[9].unwrap(), Units::Metric).text;
            assert_eq!(shown, format!("{mm}.0").into_bytes());
        }
    }

    #[test]
    fn a_word_may_be_a_key_of_the_mods_texts() {
        let raw = toml::from_str("front_brakes = \"text:card\"").unwrap();
        let read = Sheet::from_raw(raw, &|t| Ok(t.replace("text:card", "cart\u{e3}o"))).unwrap();
        assert_eq!(read.text(5), Some("cart\u{e3}o"));
    }

    #[test]
    fn a_figure_out_of_range_and_a_long_word_are_refused() {
        for (text, key) in [
            ("length = 6000", "sheet.length"),
            ("power = -1", "sheet.power"),
            ("weight = nan", "sheet.weight"),
            ("engine = \"\"", "sheet.engine"),
            ("steering = \"\u{436}\"", "sheet.steering"),
            (
                "drive = \"a line of more than 24 characters\"",
                "sheet.drive",
            ),
        ] {
            let why = sheet(text).unwrap_err();
            assert!(why.contains(key), "{why}");
        }
        assert!(toml::from_str::<RawSheet>("colour = 1").is_err());
    }

    #[test]
    fn a_sheet_is_no_part_of_what_is_played() {
        let plain = "[car]\nname = \"X\"\nmodel = 3\n\n[spec]\nengine_top = 9000\n";
        assert!(matches!(played_bytes(plain.as_bytes()), Cow::Borrowed(_)));
        let last = format!("{plain}\n[sheet]\npower = 5 # [bhp]\n\nweight = 9\n");
        assert_eq!(*played_bytes(last.as_bytes()), *plain.as_bytes());
        let between = plain.replace("\n[spec]", "\n[sheet]\npower = 5\n[spec]");
        let without = plain.replace("\n\n[spec]", "\n[spec]");
        assert_eq!(*played_bytes(between.as_bytes()), *without.as_bytes());
        // What follows it still counts.
        let other = between.replace("9000", "9001");
        assert_ne!(
            played_bytes(other.as_bytes()),
            played_bytes(between.as_bytes())
        );
    }
}
