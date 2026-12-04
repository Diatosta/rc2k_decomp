//! Appends an unsigned decimal number, padded as `pad` says.

use rc2k_core::strings::format::{Pad, decimal};

pub fn format_u32(value: u32, pad: Pad) -> Vec<u8> {
    decimal(value, pad)
}
