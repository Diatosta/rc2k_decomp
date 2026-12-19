//! `scene::fill_light_tables`: the five tables of colours the lighting picks from.
//!
//! With `scene_set_up` and the stage's `lit_b` both 0 (the plain way): the light table a ramp
//! between the two `plain_light_colours`, and the four lamp tables that first colour scaled. Else:
//! the light table a ramp between the stage's `dark_colour` and `lit_colour`, and the four lamp
//! tables the stage's lamp colours scaled.

use crate::scene::light_tables::{fill_light_ramp, fill_light_scale};

/// `RC2K_DAY_LIGHT` (a switch for review pictures, never the game's look): every scene is lit
/// by the plain colours, whatever the stage's own, so that what stands in a night stage can be
/// seen in a picture of it.
fn day_light_asked() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("RC2K_DAY_LIGHT").is_some_and(|v| v != "0"))
}

// Logic: `rc2k_core::scene::lamps::plain_light`
/// The values of a run of the stage's prefs cells.
pub fn fill_light_tables(
    scene: &crate::scene::owner::Scene,
    race: &crate::race::owner::Race,
) -> Result<(), crate::errors::BadInput> {
    let course = &race.course;
    let mut guard = scene.light_tables.borrow_mut();
    // Through the guard once, so that the tables below borrow apart.
    let t = &mut *guard;
    let prefs = course.stage_prefs.borrow().clone();
    let plain = day_light_asked()
        || rc2k_core::scene::lamps::plain_light(race.shared.switches.borrow().scene_set_up, || {
            prefs.lit_b
        });
    // The plain colours are two (the light and the dark); the stage's are two (the dark one
    // and the lit).
    let p = &crate::scene::light_work_store::PLAIN_LIGHT_COLOURS;
    let ramp: [u32; 6] = if plain {
        std::array::from_fn(|k| p[k])
    } else {
        // The dark colour and the lit colour, one after the other.
        let (dark, lit) = (prefs.dark_colour, prefs.lit_colour);
        [dark[0], dark[1], dark[2], lit[0], lit[1], lit[2]]
    };
    fill_light_ramp(ramp, &mut t.light_table);
    // An editor's work light lifts the light table only: the lamps' and the cars' lights are added
    // to it as they are.
    if let Some(work) = crate::scene::work_light::shown() {
        let plain = rc2k_core::scene::light::ramp([p[0], p[1], p[2]], [p[3], p[4], p[5]]);
        t.light_table = work.light_table(&t.light_table, &plain);
    }
    // The four lamp tables and, the other way, their colours.
    for (table, colour) in [
        (&mut t.lamp_table_a, prefs.lamp_table_a),
        (&mut t.lamp_table_b, prefs.lamp_table_b),
        (&mut t.car_light_table, prefs.car_light_table),
    ] {
        let colour = if plain { [p[0], p[1], p[2]] } else { colour };
        fill_light_scale(colour, table);
    }
    Ok(())
}
