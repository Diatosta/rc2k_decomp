//! Logs the number as a signed decimal number, padded as `pad` says. The minus sign comes
//! before the padded magnitude.

use crate::logfile::log_int::signed_text;
use rc2k_core::strings::format::Pad;

/// Logs `value` as a signed decimal number padded as `pad`.
pub fn log_int_fmt(value: i32, pad: Pad, newline: bool, level: u8) {
    crate::logfile::write_line::log_text(&signed_text(value, pad), newline, level);
}
