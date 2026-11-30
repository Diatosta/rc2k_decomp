//! What the platform crate asks of the program (`platform::ffi::process::Handlers`): how to end on
//! a refusal, the game's clock speed (`clock::game_speed`) and the test driver's stand-ins for the
//! display's rate and the sound's peak. The program's start registers the set; the two that end the
//! program (and report a fault) come from there, the rest from the game's own doors below.

use crate::platform::ffi::process::Handlers;

/// The handlers to register: `finish` and `report_fault` as given, the others the program's own.
pub fn handlers(
    finish: fn(&str, u32) -> !,
    report_fault: fn(usize, usize, bool, usize) -> !,
) -> Handlers {
    Handlers {
        finish,
        report_fault,
        refuse: crate::fatal::raise::end,
        refresh_rate: crate::remote::refresh_rate,
        speed: crate::clock::game_speed::speed,
        scaled_millis: crate::clock::game_speed::scaled_millis,
        note_sound_peak: crate::remote::note_sound_peak,
        stick_at_start: crate::remote::stick_at_start,
    }
}
