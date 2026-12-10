//! The "Stage details" window (an extra of the shelf): what a stage of a mod sets itself over its
//! base stage's, as its manifest (`stage.toml`) has it: the stage page's description, length, road
//! surfaces and temperature, and the time of day it starts at. A detail left blank is the base
//! stage's. The sky, light, fog and weather along the stage are the Sections window's.
//!
//! The fields hold what the stage shows: its own values, and where it sets none the base stage's
//! (from the game's stage tables), so the window is never a page of empty boxes. A value that
//! differs from the base's is marked; a value equal to the base's is not a setting and is not
//! saved.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{InputTextMultilineFlags, StyleColor, Ui};
use rc2k_core::files::ansi::ansi_text;
use rc2k_core::mods::drive_figures::DESCRIPTION_LINES;
use rc2k_core::mods::rally::MOST_DESCRIPTION_LEN;
use rc2k_core::mods::stage::{
    LENGTH_M, SURFACES, StageDetails, TEMPERATURE, parse_start, start_text,
};
use rc2k_core::mods::stage_arcade::{self, StageArcade};
use rc2k_core::mods::stage_times::{self, StageTimes};
use std::collections::BTreeMap;

/// The colour of what differs from the base stage's.
const EDITED: [f32; 4] = [1.0, 0.8, 0.35, 1.0];

/// The base stage's details as the fields show them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Base {
    pub description: String,
    pub length: String,
    pub surfaces: [String; 4],
    pub temperature: String,
    pub start: String,
    /// The base stage's four class times and its length (hundredths of a mile), which the stage's
    /// times are fitted from.
    pub class: [u32; 4],
    pub hundredths: u32,
    /// The base stage's line of arcade numbers (the start time, then each split's extension).
    pub numbers: Vec<u32>,
}

/// The window's state: what the player has typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub open: bool,
    pub description: String,
    pub length: String,
    /// The four surfaces' shares, in the order of `SURFACES`.
    pub surfaces: [String; 4],
    pub temperature: String,
    pub start: String,
    /// The four class times as typed (blank: the base's, fitted to the length).
    pub class: [String; 4],
    /// The fastest rival's time at each timed place as typed (all blank: none set).
    pub fastest: Vec<String>,
    /// The step between two rivals as typed (blank: the default).
    pub gap: String,
    /// The rivals whose times are set by hand, by rival.
    pub hand: BTreeMap<u32, Vec<u32>>,
    /// The arcade clock as typed: the start time, then each split's extension (none typed: the
    /// base's pace over each leg).
    pub arcade: Vec<String>,
    /// Whether the table of all the rivals' times is shown, and the row being typed in it.
    pub table: bool,
    pub editing: Option<(u32, Vec<String>)>,
    /// The base stage's values the fields were filled from, and the stage they are those of.
    pub base: Option<(u32, Base)>,
}

/// `field` is `base`'s value, or blank.
fn is_base(field: &str, base: &str) -> bool {
    let field = field.trim();
    field.is_empty() || field == base
}

/// A whole number typed in `range`, none when it is blank; the reason when it is not one.
fn number<T>(
    text: &str,
    what: &str,
    range: &std::ops::RangeInclusive<T>,
) -> Result<Option<T>, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display,
{
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let value: T = text
        .parse()
        .map_err(|_| format!("{what}: \"{text}\" is not a whole number"))?;
    if range.contains(&value) {
        Ok(Some(value))
    } else {
        Err(format!(
            "{what}: {value} is outside {} to {}",
            range.start(),
            range.end()
        ))
    }
}

impl State {
    /// The window for a stage whose own details are `details`.
    pub fn of(details: &StageDetails) -> Self {
        Self {
            open: false,
            description: details.description.clone().unwrap_or_default(),
            length: details.length_m.map_or_else(String::new, |m| m.to_string()),
            surfaces: std::array::from_fn(|k| {
                details
                    .surfaces
                    .map_or_else(String::new, |shares| shares[k].to_string())
            }),
            temperature: details
                .temperature
                .map_or_else(String::new, |t| t.to_string()),
            start: details.start.map_or_else(String::new, start_text),
            class: std::array::from_fn(|k| {
                details
                    .times
                    .class
                    .map_or_else(String::new, |c| c[k].to_string())
            }),
            fastest: details
                .times
                .fastest
                .as_ref()
                .map_or_else(Vec::new, |f| f.iter().map(u32::to_string).collect()),
            gap: details
                .times
                .gap
                .map_or_else(String::new, |g| g.to_string()),
            hand: details
                .times
                .rivals
                .iter()
                .map(|r| (r.rival, r.at.clone()))
                .collect(),
            arcade: details.arcade.as_ref().map_or_else(Vec::new, |a| {
                a.numbers().iter().map(u32::to_string).collect()
            }),
            table: false,
            editing: None,
            base: None,
        }
    }

    /// The fields filled from the base stage `stage`'s values `base`: a blank field, and a field
    /// that still has the previous base's value, take the new one; what was typed stays.
    pub fn follow_base(&mut self, stage: u32, base: Base) {
        let old = self.base.take().map(|(_, b)| b).unwrap_or_default();
        let fill = |field: &mut String, was: &str, now: &str| {
            if is_base(field, was) {
                *field = now.to_owned();
            }
        };
        fill(&mut self.description, &old.description, &base.description);
        fill(&mut self.length, &old.length, &base.length);
        fill(&mut self.temperature, &old.temperature, &base.temperature);
        fill(&mut self.start, &old.start, &base.start);
        for k in 0..4 {
            fill(&mut self.surfaces[k], &old.surfaces[k], &base.surfaces[k]);
        }
        self.base = Some((stage, base));
    }

    /// The field's text as a setting: blank when it is the base's.
    fn setting<'a>(&self, field: &'a str, base: impl Fn(&Base) -> &str) -> &'a str {
        match &self.base {
            Some((_, b)) if field.trim() == base(b) => "",
            _ => field,
        }
    }

    /// The computer drivers' times typed; the reason when they are not a stage's.
    fn times(&self) -> Result<StageTimes, String> {
        let whole = |what: String, text: &str| -> Result<u32, String> {
            text.trim()
                .parse::<u32>()
                .map_err(|_| format!("{what}: \"{}\" is not a whole number", text.trim()))
        };
        let typed = self.class.iter().filter(|t| !t.trim().is_empty()).count();
        let class = match typed {
            0 => None,
            4 => {
                let mut times = [0u32; 4];
                for (k, text) in self.class.iter().enumerate() {
                    times[k] = whole(format!("Class {}", k + 1), text)?;
                }
                Some(times)
            }
            n => {
                return Err(format!(
                    "{n} of the four class times are typed: type all four, or none to have the base's fitted to the length"
                ));
            }
        };
        let typed = self.fastest.iter().filter(|t| !t.trim().is_empty()).count();
        let fastest = if typed == 0 {
            None
        } else if typed == self.fastest.len() {
            let mut times = Vec::new();
            for (k, text) in self.fastest.iter().enumerate() {
                times.push(whole(format!("Fastest, place {}", k + 1), text)?);
            }
            Some(times)
        } else {
            return Err("The fastest times: type one for each timed place, or none".into());
        };
        let gap = match self.gap.trim() {
            "" => None,
            text => Some(whole("Gap".to_owned(), text)?),
        };
        let rivals = self
            .hand
            .iter()
            .map(|(&rival, at)| stage_times::RivalTimes {
                rival,
                at: at.clone(),
            })
            .collect();
        StageTimes {
            class,
            fastest,
            gap,
            rivals,
        }
        .checked()
    }

    /// The arcade clock typed (none when none is); the reason when it is not a clock.
    fn arcade(&self) -> Result<Option<StageArcade>, String> {
        let typed = self.arcade.iter().filter(|t| !t.trim().is_empty()).count();
        if typed == 0 {
            return Ok(None);
        }
        if typed != self.arcade.len() {
            return Err(
                "The arcade clock: type the start time and one extension for each split, or none"
                    .into(),
            );
        }
        let mut numbers = Vec::new();
        for (k, text) in self.arcade.iter().enumerate() {
            let what = if k == 0 {
                "Arcade start".to_owned()
            } else {
                format!("Arcade split {k}")
            };
            numbers.push(
                text.trim()
                    .parse::<u32>()
                    .map_err(|_| format!("{what}: \"{}\" is not a whole number", text.trim()))?,
            );
        }
        let (&start, extensions) = numbers.split_first().expect("typed numbers");
        StageArcade {
            start,
            extensions: extensions.to_vec(),
        }
        .checked()
        .map(Some)
        .map_err(|e| format!("Arcade clock: {e}"))
    }

    /// The details typed; the reason when they are not a stage's.
    pub fn details(&self) -> Result<StageDetails, String> {
        let description = self.setting(&self.description, |b| &b.description).trim();
        let description = (!description.is_empty()).then(|| description.to_owned());
        let length_m = number(
            self.setting(&self.length, |b| &b.length),
            "Length",
            &LENGTH_M,
        )?;
        // The four surfaces are one setting: all equal to the base's is none.
        let own_surfaces = !self.base.as_ref().is_some_and(|(_, b)| {
            self.surfaces
                .iter()
                .zip(&b.surfaces)
                .all(|(field, base)| field.trim() == base)
        });
        let surfaces_typed: [&str; 4] = std::array::from_fn(|k| {
            if own_surfaces {
                self.surfaces[k].as_str()
            } else {
                ""
            }
        });
        let typed = surfaces_typed
            .iter()
            .filter(|t| !t.trim().is_empty())
            .count();
        let surfaces = match typed {
            0 => None,
            4 => {
                let mut shares = [0u32; 4];
                for (k, text) in surfaces_typed.iter().enumerate() {
                    shares[k] = number(text, SURFACES[k], &(0..=100))?.unwrap_or(0);
                }
                let total: u32 = shares.iter().sum();
                if total != 100 {
                    return Err(format!("The surfaces add up to {total}, not 100"));
                }
                Some(shares)
            }
            n => {
                return Err(format!(
                    "{n} of the four surfaces are typed: type all four (adding up to 100), or none to have the base stage's"
                ));
            }
        };
        let temperature = number(
            self.setting(&self.temperature, |b| &b.temperature),
            "Temperature",
            &TEMPERATURE,
        )?;
        let start = match self.setting(&self.start, |b| &b.start).trim() {
            "" => None,
            text => Some(parse_start(text).map_err(|e| format!("Start: {e}"))?),
        };
        Ok(StageDetails {
            description,
            length_m,
            surfaces,
            temperature,
            start,
            times: self.times()?,
            arcade: self.arcade()?,
        })
    }
}

/// The details typed, checked against the course: the arcade clock must give one extension for each
/// split of the stage's route. The reason when they are not a stage's.
pub(super) fn details_of(editor: &Editor) -> Result<StageDetails, String> {
    let details = editor.details.details()?;
    if let (Some(arcade), Some(ways)) = (
        &details.arcade,
        rc2k_core::stage_edit::check::timing(&editor.image),
    ) {
        stage_arcade::fits(arcade.numbers().len(), ways.len() - 1)?;
    }
    Ok(details)
}

/// The base stage `course`'s details from the game's stage tables, as the fields show them; none
/// for a course the stage table does not have.
fn base_of(o: &crate::owners::Owners<'static>, course: u32) -> Option<Base> {
    use crate::records::stages_store::TrackField;
    let track = rc2k_core::mods::rally::track_of_course(course)? as usize;
    let tables = &o.system.records().stage_tables();
    let entry = tables.trak_pak.tracks.get(track)?;
    let per_set = rc2k_core::mods::rally::STAGES;
    // The forward set's record: its start time is the stage's.
    let record = &tables.events.get(track / per_set + 6)?.records[1 + track % per_set];
    let text = crate::screens::draw_stage_heading::string_bytes(
        o.string_owners(),
        entry.get(TrackField::Description),
    )
    .map(|bytes| rc2k_core::mods::stage::editable_description(&ansi_text(&bytes)))
    .unwrap_or_default();
    Some(Base {
        description: text,
        length: rc2k_core::mods::stage::metres_of_hundredths_of_a_mile(
            entry.get(TrackField::Length),
        )
        .to_string(),
        surfaces: TrackField::SURFACES.map(|f| entry.get(f).to_string()),
        temperature: (entry.get(TrackField::Temperature) as i32).to_string(),
        start: start_text(record.hhmm()),
        class: record.class_times(),
        hundredths: entry.get(TrackField::Length),
        numbers: crate::race::tables_store::base_car_numbers(course),
    })
}

/// The fields filled with the base stage's values when the window is open and the base is not the
/// one they were filled from (the stage looked from can change while the window is open).
pub(super) fn refresh_base(o: &crate::owners::Owners<'static>, editor: &mut Editor) {
    if !editor.details.open || editor.details.base.as_ref().map(|(c, _)| *c) == Some(editor.stage) {
        return;
    }
    if let Some(base) = base_of(o, editor.stage) {
        editor.details.follow_base(editor.stage, base);
    }
}

/// An input line that marks itself, with the base's value in its label, when its value is not the
/// base's.
fn field(ui: &Ui, label: &str, text: &mut String, base: Option<&str>) {
    let edited = base.filter(|b| {
        let t = text.trim();
        !t.is_empty() && t != *b
    });
    let colour = edited.map(|_| ui.push_style_color(StyleColor::Text, EDITED));
    let shown = match edited {
        Some(b) => format!("{label} (base {b})###{label}"),
        None => format!("{label}###{label}"),
    };
    ui.input_text(shown, text).hint("base's").build();
    drop(colour);
}

/// The window's body.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    let own = matches!(editor.target, Target::Stage(_));
    super::hint::note(
        ui,
        "A stage of a mod is driven as its base stage.",
        format!(
            "A stage of a mod is driven as its base stage (stage {}): its name, map, weather and \
         pictures are the base's. The boxes hold what the stage page shows: the base's values, \
         and in colour what this stage sets itself. A value left as the base's is not saved \
         (blank is the base's too).",
            super::words::stage(editor.stage)
        ),
    );
    ui.separator();
    let base = editor.details.base.clone().map(|(_, b)| b);
    let basis = base.as_ref();
    let differs = basis.is_some_and(|b| {
        let t = editor.details.description.trim();
        !t.is_empty() && t != b.description
    });
    ui.text_colored(
        if differs { EDITED } else { [1.0; 4] },
        if differs {
            "Description (not the base's)"
        } else {
            "Description"
        },
    );
    ui.input_text_multiline(
        "##details_description",
        &mut editor.details.description,
        // The stage page shows this many lines; the box holds as many, with a line's room for its
        // own padding.
        [
            -1.0,
            ui.text_line_height_with_spacing() * (DESCRIPTION_LINES as f32 + 0.5),
        ],
    )
    .flags(InputTextMultilineFlags::WORD_WRAP)
    .build();
    let length = editor.details.description.chars().count();
    ui.text_disabled(format!("{length} of {MOST_DESCRIPTION_LEN} characters"));
    ui.separator();
    field(
        ui,
        "Length (metres)",
        &mut editor.details.length,
        basis.map(|b| b.length.as_str()),
    );
    field(
        ui,
        "Temperature (C)",
        &mut editor.details.temperature,
        basis.map(|b| b.temperature.as_str()),
    );
    field(
        ui,
        "Start (16:20)",
        &mut editor.details.start,
        basis.map(|b| b.start.as_str()),
    );
    ui.text("Road surface (per cent, adding up to 100)");
    for (k, name) in SURFACES.iter().enumerate() {
        field(
            ui,
            name,
            &mut editor.details.surfaces[k],
            basis.map(|b| b.surfaces[k].as_str()),
        );
    }
    ui.separator();
    times_section(ui, editor);
    ui.separator();
    arcade_section(ui, editor);
    ui.separator();
    ui.text_disabled(
        "Sky, light, fog and weather along the stage: the Sections window. The map picture is the \
         base stage's unless the stage has a map of its own.",
    );
    if own {
        pictures_section(ui, editor);
    }
    match editor.details.details() {
        Err(why) => {
            ui.text_colored([1.0, 0.5, 0.4, 1.0], why);
        }
        Ok(_) if own => {
            if ui.button("Save the details") {
                editor.details_save = true;
            }
        }
        Ok(_) => {
            ui.text_disabled("They are saved with the stage when it is created (the Item panel).");
        }
    }
}

/// The map the editor draws of the stage from above: the race's minimap and the stage page's picture,
/// one map made two ways. Shown first, and written into the mod only when the player says so.
fn pictures_section(ui: &Ui, editor: &mut Editor) {
    ui.separator();
    ui.text("The stage's map");
    if ui.button("Make the map") {
        editor.pictures.ask = true;
    }
    ui.text_disabled(
        "Draws the stage from above as the game's maps are drawn (paper land, water, side roads \
         yellow with a black casing, the route red with a glow) and shows it. Saved in the mod as \
         the race's minimap (map.sq) and as the stage page's picture (menu.png), which is the same \
         map fitted to the page with a fading edge; the stage must be saved first. Needs the places \
         a road line's route carries.",
    );
}

/// The seconds a time of hundredths is, as the section writes it beside the number.
fn seconds(hundredths: u32) -> String {
    format!("{}.{:02} s", hundredths / 100, hundredths % 100)
}

/// A whole number field of `text` (a time in hundredths of a second), with `hint` in it while blank.
fn time_field(ui: &Ui, label: &str, text: &mut String, hint: &str, width: f32) {
    ui.set_next_item_width(ui.current_font_size() * width);
    ui.input_text(label, text).hint(hint).build();
    text.truncate(8);
}

/// The computer drivers' times: the class times, the fastest rival's time at each timed place with
/// the step between rivals (the quick mode), and the table of all the rivals' times at each place
/// with the rows set by hand marked (the full mode). Blank is what the base stage's pace over the
/// stage's length makes (`rc2k_core::mods::stage_times`).
fn times_section(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text("Computer drivers' times (hundredths of a second)");
    let Some((_, base)) = editor.details.base.clone() else {
        return;
    };
    let ways = rc2k_core::stage_edit::check::timing(&editor.image).unwrap_or_default();
    let route = ways.last().copied();
    let length_text = editor.details.length.trim().to_owned();
    let length_m = length_text.parse::<u32>().ok();
    let fitted = stage_times::class_times(
        &StageTimes::default(),
        base.class,
        base.hundredths,
        length_m,
    );
    match route {
        Some(m) => {
            ui.text_disabled(format!(
                "The route is {m:.0} m with {} timed places (the splits and the finish). The times are fitted from the length above ({}).",
                ways.len(),
                length_m.map_or_else(|| "none".to_owned(), |l| format!("{l} m"))
            ));
            if ui.small_button("Use the route's length##details_route_length") {
                editor.details.length = format!("{}", m.round().max(100.0));
            }
        }
        None => ui.text_disabled("The course has no route yet."),
    }
    ui.text("Class times");
    for k in 0..4 {
        let _id = ui.push_id(k as i32);
        if k > 0 {
            ui.same_line();
        }
        time_field(
            ui,
            "##details_class",
            &mut editor.details.class[k],
            &fitted[k].to_string(),
            5.0,
        );
    }
    ui.text_disabled(format!(
        "Fitted: {}. Blank is the fitted time; type all four to set them.",
        fitted.map(seconds).join(", ")
    ));
    ui.separator();
    ui.text("Quick mode: the fastest rival at each timed place");
    if editor.details.fastest.len() != ways.len() && !ways.is_empty() {
        let typed = editor.details.fastest.iter().any(|t| !t.trim().is_empty());
        if !typed {
            editor.details.fastest = vec![String::new(); ways.len()];
        }
    }
    let class0 = editor.details.class[0]
        .trim()
        .parse::<u32>()
        .unwrap_or(fitted[0]);
    let hints = stage_times::default_fastest(class0, &ways);
    for k in 0..editor.details.fastest.len() {
        let _id = ui.push_id(1000 + k as i32);
        if k > 0 && k % 5 != 0 {
            ui.same_line();
        }
        let hint = hints.get(k).map_or_else(String::new, u32::to_string);
        time_field(
            ui,
            "##details_fastest",
            &mut editor.details.fastest[k],
            &hint,
            5.0,
        );
    }
    let finish = editor
        .details
        .fastest
        .last()
        .and_then(|t| t.trim().parse::<u32>().ok())
        .or_else(|| hints.last().copied())
        .unwrap_or(class0);
    time_field(
        ui,
        "Gap between rivals##details_gap",
        &mut editor.details.gap,
        &stage_times::default_gap(finish).to_string(),
        6.0,
    );
    if ui.button("Fill the fastest times from the class time##details_fill") && !ways.is_empty() {
        editor.details.fastest = hints.iter().map(u32::to_string).collect();
    }
    ui.same_line();
    if ui.button("Clear the fastest times##details_clear") {
        editor.details.fastest = vec![String::new(); ways.len()];
        editor.details.gap.clear();
        editor.details.hand.clear();
        editor.details.editing = None;
    }
    ui.text_disabled(
        "With the fastest times set, every rival has them at each timed place plus the gap for each place down the field (the game's own rivals have a twelfth of the finish time). The place's times must rise along the stage.",
    );
    ui.separator();
    if ui.checkbox(
        "Full mode: every rival at every place##details_table",
        &mut editor.details.table,
    ) && !editor.details.table
    {
        editor.details.editing = None;
    }
    if editor.details.table {
        table(ui, editor, ways.len());
    }
    if let Some(m) = route
        && !editor.details.fastest.is_empty()
        && editor.details.fastest.len() != ways.len()
    {
        ui.text_colored(
            [1.0, 0.5, 0.4, 1.0],
            format!(
                "The times are for {} places, the course has {} ({m:.0} m).",
                editor.details.fastest.len(),
                ways.len()
            ),
        );
    }
}

/// The arcade's clock: the start time and the time each split gives, in seconds. Blank is the base
/// stage's pace over the length of each leg of the stage's route
/// (`rc2k_core::mods::stage_arcade`).
fn arcade_section(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text("Arcade clock (seconds)");
    let Some((_, base)) = editor.details.base.clone() else {
        return;
    };
    let Some(ways) = rc2k_core::stage_edit::check::timing(&editor.image) else {
        ui.text_disabled("The course has no route yet.");
        return;
    };
    let legs = stage_arcade::legs_of(&ways);
    let fitted = stage_arcade::derived(
        &base.numbers,
        f64::from(rc2k_core::mods::stage::metres_of_hundredths_of_a_mile(
            base.hundredths,
        )),
        &legs,
    )
    .unwrap_or_default();
    ui.text_disabled(format!(
        "The route has {} split(s): the clock is the start time and one extension for each split, the time given for the way to the next place ({}). Blank is the base's pace over each leg; the difficulty adds its share to the start time.",
        legs.len() - 1,
        legs.iter()
            .map(|m| format!("{m:.0} m"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    let typed = editor.details.arcade.iter().any(|t| !t.trim().is_empty());
    if !typed && editor.details.arcade.len() != legs.len() {
        editor.details.arcade = vec![String::new(); legs.len()];
    }
    for k in 0..editor.details.arcade.len() {
        let _id = ui.push_id(2000 + k as i32);
        if k > 0 && k % 5 != 0 {
            ui.same_line();
        }
        let hint = fitted.get(k).map_or_else(String::new, u32::to_string);
        time_field(
            ui,
            "##details_arcade",
            &mut editor.details.arcade[k],
            &hint,
            4.0,
        );
    }
    if ui.button("Fill from the base's pace##details_arcade_fill") && !fitted.is_empty() {
        editor.details.arcade = fitted.iter().map(u32::to_string).collect();
    }
    ui.same_line();
    if ui.button("Clear the clock##details_arcade_clear") {
        editor.details.arcade = vec![String::new(); legs.len()];
    }
    if typed && editor.details.arcade.len() != legs.len() {
        ui.text_colored(
            [1.0, 0.5, 0.4, 1.0],
            format!(
                "The clock has {} numbers, the stage needs {}: the start time and one for each of its {} split(s).",
                editor.details.arcade.len(),
                legs.len(),
                legs.len() - 1
            ),
        );
    }
}

/// The rivals by timed place: the quick mode's times, a row typed in by hand marked and given a
/// reset.
fn table(ui: &Ui, editor: &mut Editor, places: usize) {
    let quick = StageTimes {
        fastest: editor
            .details
            .fastest
            .iter()
            .map(|t| t.trim().parse::<u32>().ok())
            .collect::<Option<Vec<u32>>>()
            .filter(|f| f.len() == places && places > 0),
        gap: editor.details.gap.trim().parse().ok(),
        ..StageTimes::default()
    };
    let Ok(Some(rows)) = stage_times::rival_table(&quick, places) else {
        ui.text_disabled(
            "Set the fastest times first (all of them, rising): the table is made from them.",
        );
        return;
    };
    let line = ui.text_line_height_with_spacing();
    ui.child_window("##details_times_table")
        .size([0.0, line * 12.0])
        .border(true)
        .build(ui, || {
            for (r, quick_row) in rows.iter().enumerate() {
                let rival = r as u32;
                let _id = ui.push_id(2000 + r as i32);
                let by_hand = editor.details.hand.contains_key(&rival);
                let colour = by_hand.then(|| ui.push_style_color(StyleColor::Text, EDITED));
                ui.text(format!("{:>2}", r + 1));
                drop(colour);
                ui.same_line();
                if let Some((n, texts)) = editor.details.editing.as_mut()
                    && *n == rival
                {
                    for (k, text) in texts.iter_mut().enumerate() {
                        let _cell = ui.push_id(k as i32);
                        time_field(ui, "##cell", text, "", 5.0);
                        ui.same_line();
                    }
                    let parsed: Option<Vec<u32>> =
                        texts.iter().map(|t| t.trim().parse().ok()).collect();
                    if ui.small_button("Set") {
                        if let Some(values) = parsed {
                            editor.details.hand.insert(rival, values);
                            editor.details.editing = None;
                        }
                    } else {
                        ui.same_line();
                        if ui.small_button("Cancel") {
                            editor.details.editing = None;
                        }
                    }
                    continue;
                }
                let shown = editor.details.hand.get(&rival).unwrap_or(quick_row);
                let text: Vec<String> = shown.iter().map(u32::to_string).collect();
                ui.text(text.join("  "));
                ui.same_line();
                if ui.small_button("Edit") {
                    editor.details.editing =
                        Some((rival, shown.iter().map(u32::to_string).collect()));
                }
                if by_hand {
                    ui.same_line();
                    if ui.small_button("Back to the quick mode") {
                        editor.details.hand.remove(&rival);
                    }
                }
            }
        });
    ui.text_disabled("A row in colour is set by hand: the quick mode keeps it when the fastest times or the gap change.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(length: &str) -> Base {
        Base {
            description: "A road.".to_owned(),
            length: length.to_owned(),
            surfaces: ["70", "30", "0", "0"].map(str::to_owned),
            temperature: "12".to_owned(),
            start: "9:30".to_owned(),
            ..Base::default()
        }
    }

    #[test]
    fn typed_times_become_the_stages_times_or_are_refused_with_the_reason() {
        let own = StageDetails {
            times: StageTimes {
                class: Some([4727, 5100, 5300, 5500]),
                fastest: Some(vec![1500, 3100, 4727]),
                gap: Some(20),
                rivals: vec![stage_times::RivalTimes {
                    rival: 12,
                    at: vec![1700, 3500, 5200],
                }],
            },
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        assert_eq!(state.details().unwrap(), own);
        // Three class times of four typed.
        state.class[3].clear();
        assert!(state.details().unwrap_err().contains("3 of the four"));
        state.class[3] = "5500".to_owned();
        // A time out of its order along the stage.
        state.fastest[1] = "1400".to_owned();
        assert!(
            state
                .details()
                .unwrap_err()
                .contains("rise along the stage")
        );
        state.fastest[1] = "3100".to_owned();
        // A row of another length.
        state.hand.insert(3, vec![1000, 2000]);
        assert!(state.details().unwrap_err().contains("every row"));
        state.hand.remove(&3);
        // No fastest times: no gap, no times at all.
        state.fastest = vec![String::new(); 3];
        assert!(state.details().unwrap_err().contains("after `fastest`"));
        state.gap.clear();
        state.hand.clear();
        assert_eq!(state.details().unwrap().times.fastest, None);
    }

    #[test]
    fn blank_details_show_the_base_and_save_as_none() {
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        assert_eq!(state.length, "5000");
        assert_eq!(state.surfaces[1], "30");
        assert_eq!(state.details(), Ok(StageDetails::default()));
    }

    #[test]
    fn an_own_value_stays_and_is_saved_while_the_rest_follow_the_base() {
        let own = StageDetails {
            length_m: Some(1234),
            surfaces: Some([10, 20, 30, 40]),
            ..StageDetails::default()
        };
        let mut state = State::of(&own);
        state.follow_base(7, base("5000"));
        assert_eq!(state.length, "1234");
        assert_eq!(state.temperature, "12");
        let made = state.details().unwrap();
        assert_eq!(made.length_m, Some(1234));
        assert_eq!(made.surfaces, Some([10, 20, 30, 40]));
        assert_eq!(made.temperature, None);
        assert_eq!(made.start, None);
    }

    #[test]
    fn a_changed_base_replaces_the_values_that_were_the_old_base() {
        let mut state = State::of(&StageDetails::default());
        state.follow_base(7, base("5000"));
        state.length = "99999".to_owned();
        state.follow_base(8, base("6000"));
        assert_eq!(state.length, "99999");
        assert_eq!(state.temperature, "12");
        state.surfaces[0] = "50".to_owned();
        state.surfaces[1] = "50".to_owned();
        assert_eq!(state.details().unwrap().surfaces, Some([50, 50, 0, 0]));
    }
}
