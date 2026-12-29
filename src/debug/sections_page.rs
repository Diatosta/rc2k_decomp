//! The "Sections" tab: where the player's car is on the stage (kilometres from the start line, as
//! `start_km` counts them, and the checkpoint), the section whose look is in force there, whether
//! the files the sections come from are read again as they are saved, and the figures of the look
//! drawn now, named as `[section.settings]` names them.

use crate::platform::ffi::imgui::ui::Ui;
use crate::race::owner::Race;
use crate::race::section_files::{Watch, start_line, watch};
use rc2k_core::race::look_settings::SETTINGS;
use rc2k_core::race::sections::{OWN_SKY_SLOT, Sections};

/// The course's units in a kilometre.
const UNITS_IN_KM: f64 = rc2k_core::mods::sections::UNITS_IN_METRE as f64 * 1000.0;

/// The colour of a reason the files are not right.
const WRONG: [f32; 4] = [1.0, 0.45, 0.35, 1.0];

/// How far the car's checkpoint is from the start line, in kilometres.
fn kilometres(race: &Race, checkpoint: u32) -> Option<f64> {
    race.shared.checkpoints().read(|t| {
        let at = *t.wide_distances.get(checkpoint as usize)?;
        let start = start_line(race, &t.wide_distances);
        Some((at as f64 - start as f64) / UNITS_IN_KM)
    })
}

/// The section whose look is in force at `checkpoint`, in words.
fn place_in(table: &Sections, checkpoint: u32) -> String {
    let mix = table.look_at(checkpoint);
    if mix.from == mix.to {
        format!(
            "Section: {} ({} of {})",
            table.name(mix.from),
            mix.from + 1,
            table.len()
        )
    } else {
        format!(
            "Section: {}, {:.0} % of the way to {}",
            table.name(mix.from),
            mix.t * 100.0,
            table.name(mix.to)
        )
    }
}

fn tell_watch(ui: &Ui) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    match watch() {
        Watch::NoFile => {}
        Watch::Kept(why) => {
            ui.text_disabled(format!("A saved file is not read again now: {why}."));
        }
        Watch::Watched { again: 0 } => {
            ui.text_disabled("Save the sections' file or a look of it to see it here at once.");
        }
        Watch::Watched { again } => ui.text(format!(
            "The files were read again {again} time(s); this drive does not count."
        )),
        Watch::Wrong(why) => ui.text_colored(
            WRONG,
            format!("The saved files are not right; the last good ones stay. {why}"),
        ),
    }
}

/// The tab.
pub fn tab(race: &Race, ui: &Ui) {
    let checkpoint = race.shared.car().checkpoint;
    match kilometres(race, checkpoint) {
        Some(km) => ui.text(format!("The car: km {km:.2}, checkpoint {checkpoint}")),
        None => {
            ui.text_disabled("No race on the line (no checkpoints).");
            return;
        }
    }
    match crate::race::sections::table() {
        Some(table) => ui.text(place_in(&table, checkpoint)),
        None => ui.text_disabled("The stage has no sections: one look from start to finish."),
    }
    tell_watch(ui);
    ui.separator();
    ui.text("The look now:");
    let prefs = race.course.stage_prefs.borrow().to_le_bytes();
    for setting in &SETTINGS {
        let value = setting.get(&prefs, OWN_SKY_SLOT);
        // The slot of the sky's pictures is each section's own, not one of the look's figures.
        if setting.form != rc2k_core::race::look_settings::Form::Sky {
            ui.text(format!("{} = {value}", setting.key));
        }
    }
}
