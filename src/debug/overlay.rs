//! The debug pages' keys: with Ctrl held, F9 puts the computer at the players' wheels or gives
//! them back (`drive::pilot`), F10 doubles the game's clock speed up to 16x and back to 1x
//! (`clock::game_speed`), F11 shows or hides the debug UI (`debug::ui`), F12
//! freezes the race or lets it go (`drive::race_step` skips its physics ticks). `input::end_frame`
//! clears the freeze every frame, so it is kept here and put back there (`words`); the page
//! stays 0 (the developers' pages are the UI's tabs now).

use core::sync::atomic::{AtomicU32, Ordering};
use rc2k_core::input::scan_codes;

/// The keys, as indexes of the key tables: Ctrl, F11, F12.
const CONTROL_KEY: usize = scan_codes::LEFT_CTRL as usize;
const DRIVE_KEY: usize = scan_codes::F9 as usize;
const SPEED_KEY: usize = scan_codes::F10 as usize;
const UI_KEY: usize = scan_codes::F11 as usize;
const FREEZE_KEY: usize = scan_codes::F12 as usize;

/// 1 while the race is frozen.
static FROZEN: AtomicU32 = AtomicU32::new(0);

/// Whether the race is frozen.
pub fn frozen() -> bool {
    FROZEN.load(Ordering::Relaxed) != 0
}

/// The race frozen or let go.
pub(super) fn set_frozen(on: bool) {
    FROZEN.store(on as u32, Ordering::Relaxed);
    crate::program_log::log(&format!("debug: race frozen {}", on as u32));
}

/// Ctrl+F11 (`platform`, from the window's events).
pub fn toggle_ui() {
    let open = crate::debug::imgui_sdl::toggle();
    crate::program_log::log(&format!(
        "debug: the UI {}",
        if open { "shown" } else { "hidden" }
    ));
}

/// The keys, once a frame (`input::update`, before the game reads the frame's keys): with
/// Ctrl down, F9 pressed the computer's driving switched, F10 the game speed doubled, F11 the UI
/// shown or hidden, F12 the race frozen or going; and all taken out of the key tables, so that the
/// game does not see them (F12 is its map).
pub fn take_keys(devices: &crate::input::store::Devices) {
    if !devices.keys_now.is_down(CONTROL_KEY) {
        return;
    }
    let pressed = |key| devices.keys_pressed.byte(key) & 1 != 0;
    let freeze = pressed(FREEZE_KEY);
    #[cfg(debug_ui)]
    {
        if pressed(DRIVE_KEY) {
            crate::drive::pilot::set_on(!crate::drive::pilot::on());
        }
        if pressed(SPEED_KEY) {
            use crate::clock::game_speed::{set_speed, speed};
            set_speed(rc2k_core::system::game_speed::cycled_speed(speed()));
        }
    }
    for key in [DRIVE_KEY, SPEED_KEY, UI_KEY, FREEZE_KEY] {
        devices.keys_down.release(key);
        devices.keys_now.release(key);
        devices.keys_pressed.release(key);
    }
    if freeze {
        set_frozen(!frozen());
    }
}

/// What `input::end_frame` leaves in the debug page and freeze words: 0 and the freeze.
pub fn words() -> [u32; 2] {
    [0, FROZEN.load(Ordering::Relaxed)]
}
