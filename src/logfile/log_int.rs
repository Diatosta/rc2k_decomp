//! Logs the number as a signed decimal number.

use rc2k_core::strings::format::Pad;

/// The text of a signed number, padded as `pad` says.
pub(super) fn signed_text(value: i32, pad: Pad) -> Vec<u8> {
    rc2k_core::files::log::signed(value, pad)
}

/// Logs `value` as a signed decimal number.
pub fn log_int(value: i32, newline: bool, level: u8) {
    crate::logfile::write_line::log_text(&signed_text(value, Pad::None), newline, level);
}
