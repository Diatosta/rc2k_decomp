//! The length of a vector of three floats, left on the x87 stack: the square root of x x plus (y y
//! plus z z), not rounded to a float.

use crate::math::x87::length_80;

/// The length as it is left in st(0).
pub fn vector_length(v: &[f32; 3]) -> [u8; 10] {
    length_80(v.map(f32::to_bits))
}
