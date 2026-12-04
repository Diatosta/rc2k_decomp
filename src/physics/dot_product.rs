//! The dot product of two vectors, x x' + (y y' + z z'), left unrounded on the x87 stack. The
//! same operations as `scene::dot_product3`, whose version (`scene::vector3::dot_product3`) it
//! uses.

use crate::scene::vector3::*;

/// The product as it is left in st(0).
pub(super) fn dot_product(a: &[f32; 3], b: &[f32; 3]) -> [u8; 10] {
    dot_product3(a.map(f32::to_bits), b.map(f32::to_bits))
}
