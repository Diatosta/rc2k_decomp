//! The "Driving" tab: the computer at the players' wheels and the game's clock speed, each
//! switched at any moment of a race. Their keys (`debug::overlay`) do the same.

use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::system::game_speed::{MAX_SPEED, MIN_SPEED};

/// A note in the dimmed colour, wrapped at the window's edge.
fn note(ui: &Ui, text: &str) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_disabled(text);
}

/// The tab.
pub fn tab(ui: &Ui) {
    ui.text("Computer drives (Ctrl+F9)");
    let mut on = crate::drive::pilot::on();
    if ui.checkbox("The players' cars are driven by the computer", &mut on) {
        crate::drive::pilot::set_on(on);
    }
    note(
        ui,
        "Off gives the keys back at once. The inputs it gives are recorded, so the race replays \
         as driven. A race it drove at any moment does not count: the player gets no time, no \
         record figure and no split times from it.",
    );
    for (car, name) in [(0, "first"), (1, "second")] {
        if !crate::drive::pilot::counts(car) {
            ui.text(format!(
                "The computer drove the {name} car in this race, or a tool moved or froze it: it does \
                 not count"
            ));
        }
    }
    ui.separator();
    ui.text("Game speed (Ctrl+F10 doubles it)");
    let mut speed = crate::clock::game_speed::speed().clamp(MIN_SPEED, MAX_SPEED) as i32;
    if ui.slider_i32(
        "times the wall clock",
        &mut speed,
        MIN_SPEED as i32,
        MAX_SPEED as i32,
    ) {
        crate::clock::game_speed::set_speed(speed as u32);
    }
    if ui.button("1x") {
        crate::clock::game_speed::set_speed(MIN_SPEED);
    }
    note(
        ui,
        "The same ticks, more of them each second: the game's clock runs on from where it was, \
         and its waits shorten. The sound goes on at its own pace.",
    );
}
