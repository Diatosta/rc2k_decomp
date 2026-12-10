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
use rc2k_core::mods::stage_times::StageTimes;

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
    /// The computer drivers' times the stage sets (edited in the times section).
    pub times: StageTimes,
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
            times: details.times.clone(),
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
            times: self.times.clone(),
        })
    }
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
            editor.stage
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
    ui.text_disabled(
        "Sky, light, fog and weather along the stage: the Sections window. The map picture is the \
         base stage's.",
    );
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
        }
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
