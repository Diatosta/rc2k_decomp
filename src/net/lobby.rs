//! Small calls the network code shares: its log lines, the object creation and the callbacks'
//! entry, the frame run between waits, and the record's layout.
//!
//! A player's record is 16 bytes of DirectPlay player data: the state bits (1 ready, 2 waiting,
//! 4 raced, 0x10 host), the car, its colours, the nationality, the stage, its direction, the race
//! number, a random number, the race's time and the total.

use crate::errors::Refused;
use crate::net::shared_id::SharedId;

/// A log line at the given level from a text in hand (up to its NUL or its end).
pub fn log_bytes(text: &[u8], newline: bool, level: u8) {
    let n = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    crate::logfile::write_line::log_text(&text[..n], newline, level);
}

/// A hexadecimal number logged at level 2.
pub fn log_hex(value: u32, newline: bool) {
    crate::logfile::log_hex8::log_hex8(value, newline, 2);
}

/// A number logged at the given level, with a line end.
pub(crate) fn log_int_nl(value: u32, level: u8) {
    crate::logfile::log_int::log_int(value as i32, true, level);
}

/// `CoCreateInstance` (`net::dplay::create_instance`): the object into `out` (0 when none
/// is made), its result.
pub(crate) fn co_create(class: &[u8; 16], interface: &[u8; 16], out: &SharedId) -> u32 {
    match crate::net::dplay::create_instance(class, interface) {
        Ok(made) => {
            out.set(made);
            0
        }
        Err(e) => {
            out.clear();
            e
        }
    }
}

/// `screens::run_frame` with the frame `frame` (`shell::frame::run_frame_now`: the window's
/// messages, then the frame unless the game is quitting).
pub fn run_frame<T>(
    o: crate::owners::Owners<'static>,
    frame: impl FnOnce() -> Result<T, Refused>,
) -> Result<(), Refused> {
    match crate::shell::frame::run_frame_now(o, frame) {
        Some(done) => done.map(|_| ()),
        None => Ok(()),
    }
}

/// A fatal error with no message.
pub const fn fatal(code: u32) -> crate::errors::FatalError {
    crate::errors::FatalError { code, message: "" }
}

// ---- the session layer's callbacks ----

/// Runs a callback where the session layer calls it and gives its answer: a refused input
/// ends the program with its reason, a fatal error is raised (and answers 0 if it comes back).
pub(crate) fn callback_entry(name: &str, rust: impl FnOnce() -> Result<u32, Refused>) -> u32 {
    match rust() {
        Ok(answer) => answer,
        Err(e) => {
            crate::fatal::raise::refused(name, e);
            0
        }
    }
}
