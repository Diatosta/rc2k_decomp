//! The "Teleport" tab: the line of checkpoints drawn on the plan with the car on it; a click puts
//! the player's car on the nearest checkpoint, at rest and facing along the line. Also a
//! checkpoint number and the start of the stage. The mods that have a say on the race's course add
//! their own section: buttons for checkpoints and marks on the plan (`programs::debug_section`). A
//! teleported race does not count; its replay keeps where the car was put (`drive::teleport`).

use std::sync::atomic::{AtomicI32, Ordering};

use rc2k_core::drive::teleport::nearest_checkpoint;

use crate::debug::ui_plot::Plot;
use crate::platform::ffi::imgui::ui::Ui;
use crate::race::owner::Race;

/// One metre in the points' 16.16 fixed point.
const UNIT: f64 = 65536.0;

/// The plan's widest, and its shortest and tallest, in pixels.
const MOST_WIDE: f32 = 640.0;
const MOST_SHORT: f32 = 160.0;
const MOST_TALL: f32 = 380.0;

/// The height left below the plan for the lines and buttons, in pixels.
const CONTROLS_HEIGHT: f32 = 170.0;

/// The checkpoint number typed in the field.
static TYPED: AtomicI32 = AtomicI32::new(0);

/// A note in the dimmed colour, wrapped at the window's edge.
fn note(ui: &Ui, text: &str) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(text);
}

/// The places of the line's checkpoints on the plan, in metres.
fn places(race: &Race) -> Option<Vec<(f64, f64)>> {
    let raw = crate::race::start_place::checkpoint_places(&race.shared, &race.course).ok()?;
    Some(
        raw.iter()
            .map(|&(x, z)| (f64::from(x) / UNIT, f64::from(z) / UNIT))
            .collect(),
    )
}

/// A button asking for a checkpoint, laid out four to a row.
fn ask(ui: &Ui, n: &mut usize, label: &str, checkpoint: u32) {
    if !n.is_multiple_of(4) {
        ui.same_line();
    }
    *n += 1;
    if ui.button(label) {
        crate::drive::teleport::request(checkpoint);
    }
}

/// The tab.
pub fn tab(o: &crate::owners::Owners<'static>, race: &Race, ui: &Ui) {
    let Some(places) = places(race).filter(|p| p.len() > 1) else {
        ui.text_disabled("No race on the line (no checkpoints).");
        return;
    };
    let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for p in &places {
        low = (low.0.min(p.0), low.1.min(p.1));
        high = (high.0.max(p.0), high.1.max(p.1));
    }
    // The same scale on both axes, the line centred with a margin of a tenth.
    let margin = ((high.0 - low.0).max(high.1 - low.1) * 0.1).max(10.0);
    let (span_x, span_z) = (high.0 - low.0 + 2.0 * margin, high.1 - low.1 + 2.0 * margin);
    let avail = ui.content_region_avail();
    let width = avail[0].clamp(100.0, MOST_WIDE);
    let height = (avail[1] - CONTROLS_HEIGHT).clamp(MOST_SHORT, MOST_TALL);
    let per_pixel = (span_x / f64::from(width)).max(span_z / f64::from(height));
    let (half_x, half_z) = (
        per_pixel * f64::from(width) / 2.0,
        per_pixel * f64::from(height) / 2.0,
    );
    let (centre_x, centre_z) = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0);
    let (x, z) = (
        [(centre_x - half_x) as f32, (centre_x + half_x) as f32],
        [(centre_z - half_z) as f32, (centre_z + half_z) as f32],
    );
    let plot = Plot::new(ui, [width, height], x, z);
    let clicked = ui.is_item_clicked();
    let line: Vec<(f32, f32)> = places.iter().map(|p| (p.0 as f32, p.1 as f32)).collect();
    plot.path(ui, &line, [0.45, 0.6, 0.9, 1.0]);
    let sections = crate::programs::debug_section::sections(*o, places.len() as u32);
    for section in sections.iter() {
        for mark in &section.section.marks {
            let [r, g, b, a] = mark.color.map(|c| f32::from(c) / 255.0);
            if let Some(place) = place_of(&line, mark.checkpoint) {
                plot.dot(ui, place, 4.0, [r, g, b, a]);
            }
        }
    }
    let at = race.shared.car().position.map(|c| c.to_bits() as i32);
    let car = (at[0] as f32 / UNIT as f32, at[2] as f32 / UNIT as f32);
    plot.dot(ui, car, 4.0, [1.0, 1.0, 1.0, 1.0]);
    let under = plot
        .value_at(ui.mouse_pos())
        .and_then(|(px, pz)| nearest_checkpoint(&places, (f64::from(px), f64::from(pz))));
    if let Some(n) = under {
        if let Some(place) = place_of(&line, n) {
            plot.dot(ui, place, 5.0, [1.0, 0.85, 0.2, 1.0]);
        }
        ui.text(format!("Click: checkpoint {n} of {}", places.len()));
        if clicked {
            crate::drive::teleport::request(n);
        }
    } else {
        ui.text(format!(
            "{} checkpoints; the car at checkpoint {}",
            places.len(),
            race.shared.car().checkpoint
        ));
    }
    ui.separator();
    let mut typed = TYPED.load(Ordering::Relaxed);
    if ui.input_int("checkpoint", &mut typed) {
        TYPED.store(typed.clamp(0, places.len() as i32 - 1), Ordering::Relaxed);
    }
    ui.same_line();
    if ui.button("Go") {
        crate::drive::teleport::request(typed.max(0) as u32);
    }
    let mut n = 0;
    ask(ui, &mut n, "Start of the stage", 0);
    for section in sections.iter() {
        ui.separator();
        let title = if section.section.title.is_empty() {
            &section.mod_name
        } else {
            &section.section.title
        };
        ui.text(format!("{} ({})", title, section.mod_name));
        let mut n = 0;
        for (k, button) in section.section.buttons.iter().enumerate() {
            ask(
                ui,
                &mut n,
                &format!("{}##{}{k}", button.label, section.mod_name),
                button.checkpoint,
            );
        }
        for mark in &section.section.marks {
            let [r, g, b, a] = mark.color.map(|c| f32::from(c) / 255.0);
            ui.text_colored(
                [r, g, b, a],
                format!("{}: checkpoint {}", mark.label, mark.checkpoint),
            );
        }
    }
    if crate::drive::teleport::teleported() {
        ui.text("A car was teleported in this race: it does not count.");
    }
    note(
        ui,
        "White: the car. The car is put on the line \
         at rest, at its last step before the replay's next second (at most a second later); \
         time, splits and the co-driver go on from there, but the race gives no time or record.",
    );
}

/// Where checkpoint `checkpoint` is on the plot's line; none for a checkpoint the line does not
/// have (a mod's mark made for another course is not drawn).
fn place_of(line: &[(f32, f32)], checkpoint: u32) -> Option<(f32, f32)> {
    line.get(usize::try_from(checkpoint).ok()?).copied()
}

#[cfg(test)]
mod tests {
    use super::place_of;

    #[test]
    fn a_mark_past_the_line_has_no_place() {
        let line = [(0.0, 0.0), (1.0, 2.0)];
        assert_eq!(place_of(&line, 1), Some((1.0, 2.0)));
        assert_eq!(place_of(&line, 2), None);
        assert_eq!(place_of(&line, u32::MAX), None);
    }
}
