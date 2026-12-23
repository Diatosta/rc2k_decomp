//! The work light an editor draws its picture under (`rc2k_core::scene::work_light`), read where
//! the light tables (`scene::fill_light_tables`) and the views' fog (`race::fog_table`) are made.
//! Only an editor puts one on, and it takes it off when it closes: a race, a test drive included,
//! is drawn in the stage's own light.

use rc2k_core::scene::work_light::WorkLight;
use std::sync::atomic::{AtomicU8, Ordering};

/// The brightness shown, in percent; `OFF` when there is no work light.
static SHOWN: AtomicU8 = AtomicU8::new(OFF);

/// No work light (below the least brightness a work light has).
const OFF: u8 = 0;

/// The work light drawn under, if one is on.
pub fn shown() -> Option<WorkLight> {
    match SHOWN.load(Ordering::Relaxed) {
        OFF => None,
        percent => Some(WorkLight::new(percent)),
    }
}

#[cfg(debug_ui)]
/// `light` drawn under from now on (`None`: the stage's own light). Whether that is a change: the
/// light tables made before it are then to be made again.
pub fn set(light: Option<WorkLight>) -> bool {
    let percent = light.map_or(OFF, WorkLight::percent);
    SHOWN.swap(percent, Ordering::Relaxed) != percent
}
