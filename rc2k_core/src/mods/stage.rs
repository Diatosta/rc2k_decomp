//! A stage a mod adds: `stages/<id>/` in the mod.
//!
//! ```text
//! stages/<id>/stage.toml   name = "Flat Test"   and   base = 41
//! stages/<id>/cdat00c      the course, unpacked, in the game's own file format
//! stages/<id>/localdat     (optional) the stage's settings laid over the base stage's
//! stages/<id>/sections.toml  (optional) the stage cut into sections (`mods::sections`)
//! stages/<id>/<name>.look  (optional) a section's look, in the settings' format
//! stages/<id>/pacenotes.toml (optional) the co-driver's calls (`race::pace_file`)
//! ```
//!
//! `description`, `length_m`, `surfaces`, `temperature` and `start` are optional: what the stage's page
//! shows and the time of day it starts; a stage without them has its base stage's.
//!
//! `base` is one of the game's 36 stages: the new stage is driven with that stage's number, so its
//! texts, map, pictures, settings (`localdat`: textures, objects, light, fog and sky) and class
//! times are the base stage's, and only the course (and, when the mod has one, the settings laid
//! over the base's) are the mod's. The co-driver's calls are the stage's own: those its
//! `pacenotes.toml` gives a direction it lists, otherwise the pace-note codes of the course's route
//! markers (none on a road the editor laid, so its co-driver is silent; a copy of a game stage
//! keeps the copy's). The files are the mod's data files, so they are
//! part of its fingerprint: a replay or a saved game made on the stage is played back only with
//! the same stage.

use super::id::{ContentId, ModId};
use super::rally::{MOST_NAME_LEN, checked_description, track_of_course};
use serde::Deserialize;

/// The folder, in a mod, whose folders are stages.
pub const FOLDER: &str = "stages/";
/// The manifest of a stage inside its folder.
pub const MANIFEST: &str = "stage.toml";
/// The course inside the stage's folder: the file the game reads as `srclvls\levelNN\cdat00c`.
pub const COURSE: &str = "cdat00c";
/// The settings inside the stage's folder: the file the game lays over the base stage's
/// `localdat`.
pub const PREFS: &str = "localdat";

/// The stage's own route map inside its folder: the file the game reads as `files\maps\mapNN.sq`
/// (NN the base stage's number) while the stage is selected.
pub const MAP: &str = "map.sq";

/// The stage's own menu picture inside its folder: a 401 x 502 PNG with alpha (the stage editor's
/// "Make the menu picture" writes it) that the stage page lays over its picture of the country in
/// place of the base stage's overlay while the stage is chosen.
pub const MENU_PICTURE: &str = "menu.png";

/// The reference pictures the stage editor kept for a stage inside its folder (the game never read
/// it). They are no longer kept in a mod (`stage_edit::reference_store`): a mod that holds the file
/// is refused, and the editor moves it out.
pub const VIEWS: &str = "views.toml";

/// The files a stage's folder may hold besides its pictures (`picture_number`) and its sections'
/// looks (`super::sections::is_look_file`).
const FILES: [&str; 7] = [
    MANIFEST,
    COURSE,
    PREFS,
    MAP,
    MENU_PICTURE,
    super::sections::FILE,
    crate::race::pace_file::FILE,
];

/// The first and the last picture number a stage's own pictures may have: numbers of the game's
/// first picture folder that the game has no picture for (and that a picture's alpha partner,
/// one higher, is never another of the stage's: only even numbers).
pub const PICTURES: std::ops::RangeInclusive<u32> = 902..=988;

/// The file of the stage's own picture `number` in its folder (the file the game reads as
/// `files\a\tx<number>.pcx` while the stage is selected).
pub fn picture_file(number: u32) -> String {
    format!("tx{number:04}.pcx")
}

/// The number of the stage's own picture a file's name is, if it is one.
pub fn picture_number(file: &str) -> Option<u32> {
    let digits = file.strip_prefix("tx")?.strip_suffix(".pcx")?;
    let number: u32 = digits.parse().ok()?;
    (digits.len() == 4 && number.is_multiple_of(2) && PICTURES.contains(&number)).then_some(number)
}

/// The number of the stage's own picture the game's file key (`overlay::key`) asks for, if it is
/// one.
pub fn picture_number_of_key(key: &str) -> Option<u32> {
    picture_number(key.strip_prefix("files/a/")?)
}

/// A stage, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageDef {
    /// The folder's name: the stage's name inside its mod.
    pub id: String,
    pub name: String,
    /// The game stage it is driven as (a course number of the game's 36).
    pub base_course: u32,
    /// That stage's place in the game's stage table.
    pub base_track: u32,
    /// What the stage sets itself, over its base stage's.
    pub details: StageDetails,
    /// The directions (`pace_file::Direction::key`) whose pace notes do not fit the stage's route
    /// and are left out: the stage is driven with its course's own there.
    pub pace_notes_left_out: Vec<String>,
    /// Why the stage's times made for each timed place were left out (made for other splits):
    /// the stage is driven with its fitted times, and the stage editor says so.
    pub times_left_out: Option<String>,
}

/// What a stage's manifest may set over its base stage's: what the stage's page shows and the time
/// of day it starts. A detail left out is the base's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StageDetails {
    /// The stage page's description (up to `MOST_DESCRIPTION_LEN` characters, lines joined by `\n`);
    /// an empty one shows no text, where one that is left out shows the base stage's.
    pub description: Option<String>,
    /// The stage's length in metres.
    pub length_m: Option<u32>,
    /// The shares of the road's surfaces, in per cent: tarmac, gravel, mud and snow (they add up
    /// to 100).
    pub surfaces: Option<[u32; 4]>,
    /// The temperature the page shows, in degrees Celsius.
    pub temperature: Option<i32>,
    /// The time of day the stage starts at, as hours * 100 + minutes.
    pub start: Option<u32>,
    /// The stage's total time in minutes (the page's "total", and the finish is the start plus
    /// it); none is made from the stage's class times (`duration_minutes`).
    pub duration: Option<u32>,
    /// The computer drivers' times the stage sets itself (`stage_times`); none set is the base's,
    /// fitted to the stage's length.
    pub times: super::stage_times::StageTimes,
    /// The arcade's clock the stage sets itself (`stage_arcade`); none set is the base's line
    /// fitted to the stage's legs.
    pub arcade: Option<super::stage_arcade::StageArcade>,
    /// What the computer driver took on the stage when the editor last measured it
    /// (`stage_measure`): the baseline the times were filled from, kept so it is not run again.
    pub measured: Option<super::stage_measure::Measured>,
}

/// The shortest and the longest length a stage may have, in metres.
pub const LENGTH_M: std::ops::RangeInclusive<u32> = 100..=500_000;
/// The coldest and the hottest temperature the page may show, in degrees Celsius.
pub const TEMPERATURE: std::ops::RangeInclusive<i32> = -40..=60;
/// The length a stage that sets no `length_m` has: its route's, from the start line to the finish
/// (`metres`), rounded to whole metres and kept within `LENGTH_M`.
pub fn route_length_m(metres: f64) -> u32 {
    (metres.round().max(0.0) as u32).clamp(*LENGTH_M.start(), *LENGTH_M.end())
}

/// The fewest and the most minutes a stage's total time may be (under a day).
pub const DURATION: std::ops::RangeInclusive<u32> = 1..=1439;
/// The names of the four surfaces, in the order of `StageDetails::surfaces`.
pub const SURFACES: [&str; 4] = ["Tarmac", "Gravel", "Mud", "Snow"];

/// A stage's length in metres from the hundredths of a mile the game's stage table keeps it in.
pub fn metres_of_hundredths_of_a_mile(hundredths: u32) -> u32 {
    const METRES_PER_MILE: f64 = 1609.344;
    (f64::from(hundredths) * METRES_PER_MILE / 100.0).round() as u32
}

/// A length in metres in the hundredths of a mile the game's pages show lengths in.
pub fn hundredths_of_a_mile_of_metres(metres: u32) -> u32 {
    const METRES_PER_MILE: f64 = 1609.344;
    (f64::from(metres) / METRES_PER_MILE * 100.0).round() as u32
}

/// The stage page's description as the editor edits it: the game's text on one line (runs of
/// white space and control characters are one space), cut at `MOST_DESCRIPTION_LEN` characters.
pub fn editable_description(text: &str) -> String {
    let mut out = String::new();
    for word in text.split(|c: char| c.is_whitespace() || c.is_control()) {
        if word.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    let cut: String = out
        .chars()
        .take(super::rally::MOST_DESCRIPTION_LEN)
        .collect();
    cut.trim_end().to_owned()
}

/// A time of day as the editor shows it (`16:20`), from hours * 100 + minutes.
pub fn start_text(hhmm: u32) -> String {
    format!("{}:{:02}", hhmm / 100, hhmm % 100)
}

/// A time of day typed as `16:20` (or `9:05`), as hours * 100 + minutes; the reason it is not one.
pub fn parse_start(text: &str) -> Result<u32, String> {
    let text = text.trim();
    let bad = || format!("\"{text}\" is not a time of day (hours:minutes, like 16:20)");
    let (hours, minutes) = text.split_once(':').ok_or_else(bad)?;
    let digits = |t: &str, most: u32| {
        (!t.is_empty() && t.len() <= 2 && t.chars().all(|c| c.is_ascii_digit()))
            .then(|| t.parse::<u32>().ok().filter(|&n| n <= most))
            .flatten()
    };
    let (hours, minutes) = (
        digits(hours, 23).ok_or_else(bad)?,
        digits(minutes, 59).ok_or_else(bad)?,
    );
    Ok(hours * 100 + minutes)
}

/// A total time typed as `1:30` (or `0:07`) in hours and minutes, or as whole minutes; in minutes,
/// the reason it is not one a stage may have.
pub fn parse_duration(text: &str) -> Result<u32, String> {
    let text = text.trim();
    let bad = || format!("\"{text}\" is not a time (hours:minutes, like 1:30, or whole minutes)");
    let digits = |t: &str| {
        (!t.is_empty() && t.len() <= 4 && t.chars().all(|c| c.is_ascii_digit()))
            .then(|| t.parse::<u32>().ok())
            .flatten()
    };
    let minutes = match text.split_once(':') {
        Some((hours, minutes)) => {
            let (hours, minutes) = (
                digits(hours).ok_or_else(bad)?,
                digits(minutes).filter(|&m| m <= 59).ok_or_else(bad)?,
            );
            hours * 60 + minutes
        }
        None => digits(text).ok_or_else(bad)?,
    };
    if DURATION.contains(&minutes) {
        Ok(minutes)
    } else {
        Err(format!(
            "{text} is {minutes} minutes: a stage's total is {} to {} minutes",
            DURATION.start(),
            DURATION.end()
        ))
    }
}

/// A total time in minutes as the editor shows it (`1:30`).
pub fn duration_text(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// The slowest class's pace as a share of the total time the game's stages allow: the 36 stages'
/// totals are the slowest class time divided by about 0.66.
const TOTAL_PER_PACE: f64 = 1.5;

/// The stage's total time in minutes: its own, else made from its class times the way the game's
/// stages' totals follow them (the slowest class time, over about two thirds), never under a
/// minute. `class` is in hundredths of a second.
pub fn duration_minutes(own: Option<u32>, class: [u32; 4]) -> u32 {
    own.unwrap_or_else(|| {
        let slowest = f64::from(class.into_iter().max().unwrap_or(0));
        let minutes = (slowest * TOTAL_PER_PACE / 6000.0).round() as u32;
        minutes.clamp(*DURATION.start(), *DURATION.end())
    })
}

/// A stage's total time as its manifest writes it: text, or whole minutes.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawDuration {
    Minutes(u32),
    Text(String),
}

impl RawDuration {
    /// The time as text: what is written, or the minutes' digits.
    fn text(&self) -> String {
        match self {
            RawDuration::Minutes(minutes) => minutes.to_string(),
            RawDuration::Text(text) => text.clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    base: u32,
    description: Option<String>,
    length_m: Option<u32>,
    surfaces: Option<[u32; 4]>,
    temperature: Option<i32>,
    start: Option<String>,
    duration: Option<RawDuration>,
    times: Option<super::stage_times::Raw>,
    arcade: Option<super::stage_arcade::Raw>,
    measured: Option<super::stage_measure::Raw>,
}

/// The part of a stage's manifest something is wrong with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The stage's name.
    Name,
    /// One of its details.
    Details,
}

/// A stage's manifest read with everything that is wrong in it told: what the stage editor opens a
/// refused stage with. The game takes only a manifest with no fault (`StageDef::parse`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The stage as the manifest has it. What a fault is about is as it is written (a start or a
    /// total time that is not a time is left out here, and is in `start` or `duration`).
    pub def: StageDef,
    /// Everything that is not right, each with the reason a refusal gives (the file named first).
    pub faults: Vec<(Part, String)>,
    /// The start and the total time as they are written.
    pub start: Option<String>,
    pub duration: Option<String>,
}

/// The details a manifest's `raw` sets, and in `faults` the reason each one that is not right is
/// refused. An error: a table no one reading of which is right (a rival's times written twice).
fn details_of(raw: &mut Raw, faults: &mut Vec<String>) -> Result<StageDetails, String> {
    // An empty description is a setting too: the stage's page then shows no text (a description
    // left out shows the base stage's).
    let description = match raw.description.as_deref() {
        Some(text) if text.trim().is_empty() => Some(String::new()),
        other => checked_description(other, "").unwrap_or_else(|why| {
            faults.push(why);
            other.map(str::to_owned)
        }),
    };
    if let Some(length) = raw.length_m
        && !LENGTH_M.contains(&length)
    {
        faults.push(format!(
            "`length_m` is {length}: a stage is between {} and {} metres long",
            LENGTH_M.start(),
            LENGTH_M.end()
        ));
    }
    if let Some(shares) = raw.surfaces {
        // Summed wide: the shares are a file's numbers.
        let total: u64 = shares.iter().map(|&n| u64::from(n)).sum();
        if shares.iter().any(|&n| n > 100) || total != 100 {
            faults.push(format!(
                "`surfaces` (tarmac, gravel, mud, snow, per cent) add up to {total}, not 100"
            ));
        }
    }
    if let Some(degrees) = raw.temperature
        && !TEMPERATURE.contains(&degrees)
    {
        faults.push(format!(
            "`temperature` is {degrees}: between {} and {} degrees Celsius",
            TEMPERATURE.start(),
            TEMPERATURE.end()
        ));
    }
    let start = raw.start.as_deref().and_then(|text| {
        parse_start(text)
            .map_err(|e| faults.push(format!("`start`: {e}")))
            .ok()
    });
    let duration = raw.duration.as_ref().and_then(|written| {
        parse_duration(&written.text())
            .map_err(|e| faults.push(format!("`duration`: {e}")))
            .ok()
    });
    let times = match raw.times.take() {
        Some(times) => super::stage_times::StageTimes::unchecked(times)
            .map_err(|e| format!("`[times]`: {e}"))?,
        None => Default::default(),
    };
    if let Err(e) = times.clone().checked() {
        faults.push(format!("`[times]`: {e}"));
    }
    let arcade = raw
        .arcade
        .take()
        .map(super::stage_arcade::StageArcade::unchecked);
    if let Some(Err(e)) = arcade
        .clone()
        .map(super::stage_arcade::StageArcade::checked)
    {
        faults.push(format!("`[arcade]`: {e}"));
    }
    let measured = raw
        .measured
        .take()
        .map(super::stage_measure::Measured::unchecked);
    if let Some(Err(e)) = measured
        .clone()
        .map(super::stage_measure::Measured::checked)
    {
        faults.push(format!("`[measured]`: {e}"));
    }
    Ok(StageDetails {
        description,
        length_m: raw.length_m,
        surfaces: raw.surfaces,
        temperature: raw.temperature,
        start,
        duration,
        times,
        arcade,
        measured,
    })
}

/// The first reason `name` is not a stage's name, if it is not one.
pub fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("`name` is empty".into());
    }
    if name.chars().count() > MOST_NAME_LEN {
        return Some(format!("`name` is longer than {MOST_NAME_LEN} characters"));
    }
    (name.chars().any(char::is_control) || !name.is_ascii()).then(|| {
        "`name` holds a character the game's menus cannot draw (plain ASCII only)".to_owned()
    })
}

/// The key of a stage's file `file` (`stages/<id>/<file>`).
pub fn key(id: &str, file: &str) -> String {
    format!("{FOLDER}{id}/{file}")
}

/// The stage's name when `key` is the key of a stage's manifest.
pub fn id_of_manifest_key(key: &str) -> Option<&str> {
    let (id, file) = key.strip_prefix(FOLDER)?.split_once('/')?;
    (file == MANIFEST).then_some(id)
}

/// The stage and the file in it that `key` is a file of (`None` for a key outside `stages/` or
/// not inside a stage's folder).
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let (id, file) = key.strip_prefix(FOLDER)?.split_once('/')?;
    Some((id, file))
}

/// The first reason the keys of a mod's stage files are not a stage's files: a file a stage
/// does not have, a stage without its course or manifest. `None` when they are all right.
pub fn files_problem<'a>(keys: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut stages: Vec<(&str, [bool; 2])> = Vec::new();
    for k in keys {
        if super::fingerprint::is_reference_list(k) {
            return Some(crate::stage_edit::reference_store::refusal(k));
        }
        if !k.starts_with(FOLDER) {
            continue;
        }
        let Some((id, file)) = split_key(k) else {
            return Some(format!(
                "{k} is not inside a stage's folder (stages/<name>/...)"
            ));
        };
        if !FILES.contains(&file)
            && picture_number(file).is_none()
            && !super::sections::is_look_file(file)
        {
            return Some(format!(
                "{k} is not a file of a stage (a stage has {}, looks `name{}` and pictures tx0902.pcx, tx0904.pcx ... tx0988.pcx)",
                FILES.join(", "),
                super::sections::LOOK_ENDING
            ));
        }
        let place = match stages.iter().position(|(s, _)| *s == id) {
            Some(place) => place,
            None => {
                stages.push((id, [false; 2]));
                stages.len() - 1
            }
        };
        match file {
            MANIFEST => stages[place].1[0] = true,
            COURSE => stages[place].1[1] = true,
            _ => {}
        }
    }
    stages.into_iter().find_map(|(id, [manifest, course])| {
        if !manifest {
            Some(format!("the stage {id} has no {MANIFEST}"))
        } else if !course {
            Some(format!("the stage {id} has no {COURSE}"))
        } else {
            None
        }
    })
}

impl StageDef {
    /// The stage `text` describes, named `id` in mod `mod_id`; the reason in words when it is
    /// not one this program can run.
    pub fn parse(mod_id: &ModId, id: &str, text: &str) -> Result<StageDef, String> {
        let written = Self::read(mod_id, id, text)?;
        match written.faults.into_iter().next() {
            Some((_, why)) => Err(why),
            None => Ok(written.def),
        }
    }

    /// The same with every fault told (`Written`); an error when the text cannot be read as a
    /// stage's manifest at all.
    pub fn read(mod_id: &ModId, id: &str, text: &str) -> Result<Written, String> {
        let file = key(id, MANIFEST);
        let fail = |why: String| format!("{file}: {why}");
        ContentId::new(mod_id.clone(), id).map_err(|e| fail(format!("the stage's name: {e}")))?;
        super::check_text_size(text, super::MOST_TEXT_BYTES, "the file").map_err(fail)?;
        let mut raw: Raw =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::first_line(&e)))?;
        let name = raw.name.trim().to_owned();
        let mut faults = Vec::new();
        if let Some(why) = name_problem(&name) {
            faults.push((Part::Name, fail(why)));
        }
        let base_track = track_of_course(raw.base).ok_or_else(|| {
            fail(format!(
                "`base` {} is not one of the game's 36 stages",
                raw.base
            ))
        })?;
        let mut wrong = Vec::new();
        let details = details_of(&mut raw, &mut wrong).map_err(fail)?;
        faults.extend(wrong.into_iter().map(|why| (Part::Details, fail(why))));
        Ok(Written {
            def: StageDef {
                id: id.to_owned(),
                name,
                base_course: raw.base,
                base_track,
                details,
                pace_notes_left_out: Vec::new(),
                times_left_out: None,
            },
            faults,
            start: raw.start,
            duration: raw.duration.map(|written| written.text()),
        })
    }

    /// The text of the manifest of a stage called `name` (plain, with no quote or backslash in it)
    /// made from the game's stage `base`: what the tests parse.
    #[cfg(test)]
    pub fn manifest_text(name: &str, base: u32) -> String {
        format!("name = \"{name}\"\nbase = {base}\n")
    }

    /// The text of the manifest of a stage called `name` made from the game's stage `base`, with
    /// the `details` it sets itself.
    pub fn manifest_with(name: &str, base: u32, details: &StageDetails) -> String {
        let quoted = |text: &str| toml::Value::String(text.to_owned()).to_string();
        let mut text = format!("name = {}\nbase = {base}\n", quoted(name));
        if let Some(description) = &details.description {
            text.push_str(&format!("description = {}\n", quoted(description)));
        }
        if let Some(length) = details.length_m {
            text.push_str(&format!("length_m = {length}\n"));
        }
        if let Some([a, b, c, d]) = details.surfaces {
            text.push_str(&format!("surfaces = [{a}, {b}, {c}, {d}]\n"));
        }
        if let Some(degrees) = details.temperature {
            text.push_str(&format!("temperature = {degrees}\n"));
        }
        if let Some(start) = details.start {
            text.push_str(&format!("start = \"{}\"\n", start_text(start)));
        }
        if let Some(minutes) = details.duration {
            text.push_str(&format!("duration = \"{}\"\n", duration_text(minutes)));
        }
        text.push_str(&details.times.manifest_text());
        if let Some(arcade) = &details.arcade {
            text.push_str(&arcade.manifest_text());
        }
        if let Some(measured) = &details.measured {
            text.push_str(&measured.manifest_text());
        }
        text
    }

    /// The stage's content id.
    pub fn content_id(&self, mod_id: &ModId) -> ContentId {
        ContentId::new(mod_id.clone(), &self.id).expect("checked when parsed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modid() -> ModId {
        ModId::new("flats").unwrap()
    }

    #[test]
    fn a_length_goes_to_metres_and_back_to_the_same_hundredths() {
        for hundredths in [0, 1, 250, 1234, 31_000] {
            let metres = metres_of_hundredths_of_a_mile(hundredths);
            let back = (f64::from(metres) / 1609.344 * 100.0).round() as u32;
            assert_eq!(back, hundredths);
        }
    }

    #[test]
    fn a_description_is_edited_on_one_line() {
        assert_eq!(editable_description("a  b\n\tc \r\n"), "a b c");
        let long = "x ".repeat(500);
        let cut = editable_description(&long);
        assert!(cut.chars().count() <= super::super::rally::MOST_DESCRIPTION_LEN);
        assert!(cut.ends_with('x'));
    }

    #[test]
    fn a_stage_may_hold_its_own_pictures() {
        assert_eq!(picture_number("tx0950.pcx"), Some(950));
        assert_eq!(picture_file(902), "tx0902.pcx");
        for bad in [
            "tx0951.pcx",
            "tx0990.pcx",
            "tx0900.pcx",
            "tx950.pcx",
            "tx0950.png",
            "x.pcx",
        ] {
            assert_eq!(picture_number(bad), None, "{bad}");
        }
        let keys = [
            "stages/a/stage.toml",
            "stages/a/cdat00c",
            "stages/a/tx0902.pcx",
        ];
        assert_eq!(files_problem(keys), None);
        assert!(files_problem([keys[0], keys[1], "stages/a/tx0903.pcx"]).is_some());
    }

    #[test]
    fn a_stage_is_read_with_its_base() {
        let s = StageDef::parse(&modid(), "flat", "name = \"Flat Test\"\nbase = 41\n").unwrap();
        assert_eq!(s.name, "Flat Test");
        assert_eq!((s.base_course, s.base_track), (41, 0));
        assert_eq!(s.content_id(&modid()).to_string(), "flats:flat");
        let made = StageDef::manifest_text("Flat Test", 41);
        assert_eq!(StageDef::parse(&modid(), "flat", &made).unwrap(), s);
    }

    #[test]
    fn a_stage_sets_its_times_and_they_are_written_back() {
        let text = "name = \"x\"\nbase = 41\n\n[times]\nclass = [4727, 5100, 5300, 5500]\nfastest = [1500, 3100, 4727]\ngap = 20\n\n[[times.rival]]\nrival = 12\nat = [1700, 3500, 5200]\n";
        let s = StageDef::parse(&modid(), "flat", text).unwrap();
        assert_eq!(s.details.times.gap, Some(20));
        let made = StageDef::manifest_with("x", 41, &s.details);
        assert_eq!(StageDef::parse(&modid(), "flat", &made).unwrap(), s);
        let bad = "name = \"x\"\nbase = 41\n[times]\nfastest = [900, 800]\n";
        let why = StageDef::parse(&modid(), "flat", bad).unwrap_err();
        assert!(
            why.contains("stages/flat/stage.toml: `[times]`: `fastest`"),
            "{why}"
        );
    }

    #[test]
    fn a_stage_sets_its_arcade_clock_and_it_is_written_back() {
        let text = "name = \"x\"\nbase = 21\n\n[arcade]\nstart = 70\nextensions = [45, 60]\n";
        let s = StageDef::parse(&modid(), "flat", text).unwrap();
        assert_eq!(
            s.details.arcade.as_ref().unwrap().numbers(),
            vec![70, 45, 60]
        );
        let made = StageDef::manifest_with("x", 21, &s.details);
        assert_eq!(StageDef::parse(&modid(), "flat", &made).unwrap(), s);
        let bad = "name = \"x\"\nbase = 21\n[arcade]\nstart = 0\n";
        let why = StageDef::parse(&modid(), "flat", bad).unwrap_err();
        assert!(
            why.contains("stages/flat/stage.toml: `[arcade]`: `start` is 0"),
            "{why}"
        );
    }

    /// Extreme numbers in `[times]` and `[arcade]` end in a reason naming the file and the table,
    /// never in a panic or a wrapped number; the largest the tables take are taken.
    #[test]
    fn the_times_and_the_arcade_clock_hold_extreme_numbers_to_their_limits() {
        let parse = |tables: &str| {
            StageDef::parse(
                &modid(),
                "flat",
                &format!("name = \"x\"\nbase = 21\n{tables}"),
            )
        };
        let mut bad = vec![
            "[times]\nclass = [4294967295, 4294967295, 4294967295, 4294967295]".to_owned(),
            "[times]\nclass = [0, 0, 0, 0]".to_owned(),
            "[times]\nclass = [-1, 5, 6, 7]".to_owned(),
            "[times]\nclass = [4294967296, 5, 6, 7]".to_owned(),
            "[times]\nfastest = [8640001]".to_owned(),
            "[times]\nfastest = [100, 100]".to_owned(),
            "[times]\nfastest = []".to_owned(),
            "[times]\ngap = 60001".to_owned(),
            "[times]\ngap = 4294967295".to_owned(),
            "[times]\nfastest = [1e9]".to_owned(),
            "[[times.rival]]\nrival = 4294967295\nat = [100]".to_owned(),
            "[[times.rival]]\nrival = 90\nat = [100]".to_owned(),
            "[[times.rival]]\nrival = 1\nat = []".to_owned(),
            "[arcade]\nstart = 0".to_owned(),
            "[arcade]\nstart = 1000".to_owned(),
            "[arcade]\nstart = 4294967295".to_owned(),
            "[arcade]\nstart = 70\nextensions = [0]".to_owned(),
            "[arcade]\nstart = 70\nextensions = [4294967295]".to_owned(),
        ];
        // More times than a stage has timed places.
        let many: Vec<String> = (1..=16).map(|n| (n * 100).to_string()).collect();
        bad.push(format!("[times]\nfastest = [{}]", many.join(", ")));
        bad.push(format!(
            "[arcade]\nstart = 70\nextensions = [{}]",
            vec!["30"; 64].join(", ")
        ));
        for tables in &bad {
            let why = parse(tables).unwrap_err();
            assert!(
                why.starts_with("stages/flat/stage.toml"),
                "{tables:?}: {why}"
            );
        }
        let top: Vec<String> = (1..=15).map(|n| (n * 570_000).to_string()).collect();
        assert!(
            parse(&format!(
                "[times]\nclass = [100, 4000000, 6000000, 8640000]\nfastest = [{}]\ngap = 60000",
                top.join(", ")
            ))
            .is_ok()
        );
        assert!(parse("[arcade]\nstart = 999\nextensions = [999, 999]").is_ok());
    }

    #[test]
    fn a_stage_sets_its_own_details() {
        let details = StageDetails {
            description: Some("A flat test.\nTwo \"lines\".".to_owned()),
            length_m: Some(960),
            surfaces: Some([90, 10, 0, 0]),
            temperature: Some(-3),
            start: Some(905),
            duration: Some(95),
            times: Default::default(),
            arcade: None,
            measured: Some(crate::mods::stage_measure::Measured {
                class: vec![vec![1500, 3100]; 4],
                cars: vec![0; 4],
                arcade: vec![1400, 3000],
            }),
        };
        let made = StageDef::manifest_with("Flat Test", 41, &details);
        let s = StageDef::parse(&modid(), "flat", &made).unwrap();
        assert_eq!(s.details, details);
        // What is left out is the base's.
        let some = "name = \"x\"\nbase = 41\ntemperature = 20\n";
        let s = StageDef::parse(&modid(), "flat", some).unwrap();
        assert_eq!(s.details.temperature, Some(20));
        assert_eq!(s.details.description, None);
        let plain = StageDef::manifest_with("x", 41, &StageDetails::default());
        assert_eq!(plain, StageDef::manifest_text("x", 41));
    }

    #[test]
    fn an_empty_description_is_kept_as_a_setting_that_shows_no_text() {
        let details = StageDetails {
            description: Some(String::new()),
            ..StageDetails::default()
        };
        let made = StageDef::manifest_with("x", 41, &details);
        assert!(made.contains("description = \"\""), "{made}");
        assert_eq!(
            StageDef::parse(&modid(), "flat", &made).unwrap().details,
            details
        );
    }

    #[test]
    fn a_stage_with_no_length_has_its_routes_within_the_stage_range() {
        assert_eq!(route_length_m(1968.947), 1969);
        assert_eq!(route_length_m(12.0), 100);
        assert_eq!(route_length_m(f64::MAX), 500_000);
        assert_eq!(route_length_m(f64::NAN), 100);
    }

    #[test]
    fn a_total_time_is_typed_as_hours_and_minutes_or_minutes() {
        assert_eq!(parse_duration("1:30"), Ok(90));
        assert_eq!(parse_duration(" 0:07 "), Ok(7));
        assert_eq!(parse_duration("12"), Ok(12));
        for bad in ["", "0:00", "0", "1:60", "24:00", "x", "1:2:3", "-5", "1.5"] {
            assert!(parse_duration(bad).is_err(), "{bad}");
        }
        assert_eq!(duration_text(95), "1:35");
        let s = StageDef::parse(&modid(), "f", "name = \"x\"\nbase = 41\nduration = 25\n").unwrap();
        assert_eq!(s.details.duration, Some(25));
        let s = StageDef::parse(
            &modid(),
            "f",
            "name = \"x\"\nbase = 41\nduration = \"0:25\"\n",
        )
        .unwrap();
        assert_eq!(s.details.duration, Some(25));
        let why = StageDef::parse(
            &modid(),
            "f",
            "name = \"x\"\nbase = 41\nduration = \"0:00\"\n",
        )
        .unwrap_err();
        assert!(why.contains("`duration`"), "{why}");
    }

    #[test]
    fn a_total_time_follows_the_class_times_as_the_games_do() {
        // The game's stages: (total minutes, class times).
        for (total, class) in [
            (14, [50903, 53115, 54300, 55783]),
            (31, [113260, 121830, 124338, 125447]),
            (23, [78274, 88988, 93792, 91519]),
            (3, [9287, 10004, 10545, 10823]),
            (5, [17921, 20454, 21456, 21402]),
            (30, [103000, 110400, 115500, 120000]),
        ] {
            assert_eq!(duration_minutes(None, class), total);
        }
        assert_eq!(duration_minutes(Some(40), [1; 4]), 40);
        assert_eq!(duration_minutes(None, [1; 4]), 1);
    }

    #[test]
    fn times_of_day_are_typed_and_shown() {
        assert_eq!(parse_start("16:20"), Ok(1620));
        assert_eq!(parse_start(" 9:05 "), Ok(905));
        assert_eq!(start_text(905), "9:05");
        assert_eq!(parse_start(&start_text(1620)), Ok(1620));
        for bad in [
            "", "16", "24:00", "12:60", "a:b", "1:2:3", "123:00", "-1:00",
        ] {
            assert!(parse_start(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn bad_details_are_refused_with_the_reason() {
        let cases = [
            ("length_m = 5", "length_m"),
            ("surfaces = [50, 40, 0, 0]", "90"),
            ("surfaces = [1, 2, 3]", "length 4"),
            ("temperature = 99", "temperature"),
            ("start = \"25:00\"", "start"),
        ];
        for (extra, want) in cases {
            let text = format!("name = \"x\"\nbase = 41\n{extra}\n");
            let e = StageDef::parse(&modid(), "flat", &text).unwrap_err();
            assert!(
                e.contains(want) && e.contains("stages/flat/stage.toml"),
                "{e}"
            );
        }
    }

    #[test]
    fn a_bad_stage_is_refused_with_the_reason() {
        let cases = [
            ("name = \"x\"\nbase = 40\n", "40"),
            ("name = \"\"\nbase = 41\n", "empty"),
            ("name = \"x\"\n", "base"),
            ("name = \"x\"\nbase = 41\nspeed = 3\n", "speed"),
            ("name = \"Gr\u{e4}\"\nbase = 41\n", "ASCII"),
        ];
        for (text, want) in cases {
            let e = StageDef::parse(&modid(), "flat", text).unwrap_err();
            assert!(
                e.contains(want) && e.contains("stages/flat/stage.toml"),
                "{e}"
            );
        }
        let e = StageDef::parse(&modid(), "Flat", "name = \"x\"\nbase = 41\n").unwrap_err();
        assert!(e.contains("stage's name"), "{e}");
    }

    #[test]
    fn stage_files_are_found_by_their_keys() {
        assert_eq!(id_of_manifest_key("stages/flat/stage.toml"), Some("flat"));
        assert_eq!(id_of_manifest_key("stages/flat/cdat00c"), None);
        assert_eq!(id_of_manifest_key("files/stages/flat/stage.toml"), None);
        assert_eq!(split_key("stages/flat/cdat00c"), Some(("flat", "cdat00c")));
        assert_eq!(split_key("stages/loose"), None);
        assert_eq!(key("flat", COURSE), "stages/flat/cdat00c");
    }

    #[test]
    fn the_files_of_a_stage_are_checked() {
        let ok = [
            "stages/a/stage.toml",
            "stages/a/cdat00c",
            "stages/a/localdat",
            "files/x",
        ];
        assert_eq!(files_problem(ok), None);
        assert_eq!(files_problem(["files/x"]), None);
        let why = files_problem(["stages/a/stage.toml"]).unwrap();
        assert!(why.contains("no cdat00c"), "{why}");
        let why = files_problem(["stages/a/cdat00c"]).unwrap();
        assert!(why.contains("no stage.toml"), "{why}");
        let why =
            files_problem(["stages/a/stage.toml", "stages/a/cdat00c", "stages/a/cdat00"]).unwrap();
        assert!(why.contains("not a file of a stage"), "{why}");
        // The editor's reference pictures are kept on the player's machine, not in a mod.
        for key in [
            "stages/a/views.toml",
            "srclvls/level41/cdat00c.views.toml",
            "editor/joins/wales.views.toml",
        ] {
            let why = files_problem(["stages/a/stage.toml", "stages/a/cdat00c", key]).unwrap();
            assert!(why.contains("var/editor/reference"), "{why}");
        }
        let why = files_problem(["stages/loose.txt"]).unwrap();
        assert!(why.contains("not inside a stage's folder"), "{why}");
    }
}
