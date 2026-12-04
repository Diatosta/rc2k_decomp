//! The developers' keypad switches as the debug UI's tab: each key cycled one variable. Key 2's
//! variable has no reader, so it is only named. Key 9 also set a stage-loading flag, which
//! nothing reads. What each does is read from its readers, and marked as such in the tab's
//! texts. These are the game's own variables: the race's settings copy (`race::settings_copy`)
//! and a stage's load may put them back.

use crate::platform::ffi::imgui::ui::Ui;
use crate::race::owner::Race;

/// A tick box over a switch of 0 and 1, with the key it had and what it does.
fn tick(ui: &Ui, key: u32, name: &str, value: &mut u32, about: &str) {
    let mut on = *value != 0;
    if ui.checkbox(format!("{key}: {name}"), &mut on) {
        *value = u32::from(on);
    }
    ui.same_line();
    ui.text_disabled(about);
}

/// The tab.
pub fn tab(race: &Race, ui: &Ui) {
    let shared = &race.shared;
    let mut graphics = shared.vars().graphics;
    let mut mip_setting = shared.vars().mip_setting;
    let graphics_before = graphics;
    let mip_before = mip_setting;
    ui.text_disabled("Numbered by the keypad key each had");
    tick(
        ui,
        1,
        "Mipmaps' setting",
        &mut mip_setting,
        "the mipmaps: the software rasteriser and the OpenGL renderer read smaller texture levels when on (the GPU API renderer draws alike)",
    );
    ui.text_disabled("2: a switch nothing reads");
    ui.text_disabled("3: the processor's extensions: one path now, nothing to switch");
    tick(
        ui,
        4,
        "Car shadows",
        &mut graphics.car_shadows,
        "race::car_shadow",
    );
    tick(
        ui,
        5,
        "Faces' shine",
        &mut graphics.reflections,
        "scene::draw_object_face, a reading",
    );
    tick(
        ui,
        6,
        "Setting 0",
        &mut graphics.lens_flare,
        "the lens flare: `listener_figures[0]` gates and fades `draw_lens_flare`",
    );
    ui.text("7: See-through windows: none, the viewed car, all cars");
    for (name, value) in [("0", 0), ("1", 1), ("2", 2)] {
        ui.same_line();
        if ui.radio_button_bool(name, graphics.car_detail == value) {
            graphics.car_detail = value;
        }
    }
    ui.same_line();
    ui.text_disabled("light_word: 1 and 2 differ only with other cars");
    tick(
        ui,
        8,
        "All cars' lamps light objects",
        &mut graphics.headlights,
        "scene::add_car_lights: only other cars' lamps change; needs rivals, at night",
    );
    let marks_before = u32::from(shared.switches.borrow().view_marks_on);
    let mut view_marks_on = marks_before;
    tick(
        ui,
        9,
        "View marks",
        &mut view_marks_on,
        "the effects on the view (race::frame_views); a stage's load sets it on",
    );
    if view_marks_on != marks_before {
        shared.switches.borrow_mut().view_marks_on = view_marks_on != 0;
    }
    if graphics != graphics_before || mip_setting != mip_before {
        let mut vars = shared.vars_mut();
        vars.graphics = graphics;
        vars.mip_setting = mip_setting;
    }
    let clear = &crate::scene::set_object_light::CLEAR_KIND_2_STRENGTH;
    let mut on = clear.load(std::sync::atomic::Ordering::Relaxed);
    if ui.checkbox("O: Light kind 2 without its strength", &mut on) {
        clear.store(on, std::sync::atomic::Ordering::Relaxed);
    }
    ui.same_line();
    ui.text_disabled("scene::set_object_light: those objects lit as kind 1 (the key O held, once)");
}
