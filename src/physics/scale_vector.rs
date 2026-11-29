//! The three floats of a vector each times the value on top of the x87 stack (x, y, z), which is
//! left as it was.

use crate::math::x87::scale_by_80;

/// The vector `v` times the 80-bit `factor`.
pub(super) fn scale_vector(v: &mut [f32; 3], factor: [u8; 10]) {
    *v = scale_by_80(v.map(f32::to_bits), factor).map(f32::from_bits);
}
