//! The "Stage details" window (an extra of the shelf): what a stage of a mod sets itself over its
//! base stage's, as its manifest (`stage.toml`) has it: the stage page's description, length, road
//! surfaces and temperature, and the time of day it starts at. A detail left blank is the base
//! stage's. The sky, light, fog and weather along the stage are the Sections window's.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::mods::rally::MOST_DESCRIPTION_LEN;
use rc2k_core::mods::stage::{
    LENGTH_M, SURFACES, StageDetails, TEMPERATURE, parse_start, start_text,
};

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
        }
    }

    /// The details typed; the reason when they are not a stage's.
    pub fn details(&self) -> Result<StageDetails, String> {
        let description = self.description.trim();
        let description = (!description.is_empty()).then(|| description.to_owned());
        let length_m = number(&self.length, "Length", &LENGTH_M)?;
        let typed = self
            .surfaces
            .iter()
            .filter(|t| !t.trim().is_empty())
            .count();
        let surfaces = match typed {
            0 => None,
            4 => {
                let mut shares = [0u32; 4];
                for (k, text) in self.surfaces.iter().enumerate() {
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
        let temperature = number(&self.temperature, "Temperature", &TEMPERATURE)?;
        let start = match self.start.trim() {
            "" => None,
            text => Some(parse_start(text).map_err(|e| format!("Start: {e}"))?),
        };
        Ok(StageDetails {
            description,
            length_m,
            surfaces,
            temperature,
            start,
        })
    }
}

/// The window's body.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    let own = matches!(editor.target, Target::Stage(_));
    ui.text_disabled(format!(
        "A stage of a mod is driven as its base stage (stage {}): its name, map, weather and \
         pictures are the base's. What is set here is the stage's own page; left blank, the base's.",
        editor.stage
    ));
    ui.separator();
    ui.text("Description");
    ui.input_text_multiline(
        "##details_description",
        &mut editor.details.description,
        [-1.0, ui.text_line_height_with_spacing() * 4.0],
    )
    .build();
    let length = editor.details.description.chars().count();
    ui.text_disabled(format!("{length} of {MOST_DESCRIPTION_LEN} characters"));
    ui.separator();
    let hint = "base's";
    ui.input_text("Length (metres)", &mut editor.details.length)
        .hint(hint)
        .build();
    ui.input_text("Temperature (C)", &mut editor.details.temperature)
        .hint(hint)
        .build();
    ui.input_text("Start (16:20)", &mut editor.details.start)
        .hint(hint)
        .build();
    ui.text("Road surface (per cent, adding up to 100)");
    for (k, name) in SURFACES.iter().enumerate() {
        ui.input_text(*name, &mut editor.details.surfaces[k])
            .hint(hint)
            .build();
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
