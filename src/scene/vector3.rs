//! The three-float vector helpers used by the marks.
//!
//! Plain Rust (the x87's arithmetic in `X`, `math/x87_float.rs`); the tests compare against
//! recorded vectors (`data/vectors`).

use crate::math::x87_float::{ONE, compare, ld, stf};
use crate::math::x87_mem::{Base, cells, fld, fnstsw, fstp80};
use std::ops::{Add, Mul};

/// `scene::normalise_vector3`: the three floats each times 1 over their length (the root of the
/// squares, the last two added first).
pub fn normalise(v: &mut [f32; 3]) {
    let f = |k: usize| ld(v[k]);
    let (x, y, z) = (f(0), f(1), f(2));
    let length = (x * x + (y * y + z * z)).sqrt();
    let inverse_length = ONE / length;
    let (x, y, z) = (
        f(0) * inverse_length,
        f(1) * inverse_length,
        f(2) * inverse_length,
    );
    v[2] = stf(z);
    v[1] = stf(y);
    v[0] = stf(x);
}

/// `scene::dot_product3`: the dot product x x' + (y y' + z z'), unrounded.
pub fn dot_product3(a: [u32; 3], b: [u32; 3]) -> [u8; 10] {
    let out = [std::cell::Cell::new([0u8; 10])];
    dot(&a[..], &b[..], &out[..]);
    out[0].get()
}

/// The dot product of two vectors held in registers: the first parts' product plus the sum of
/// the second parts' and the third parts' (each product and sum rounded as the registers round).
pub(crate) fn dot3<Reg: Copy + Add<Output = Reg> + Mul<Output = Reg>>(
    a: [Reg; 3],
    b: [Reg; 3],
) -> Reg {
    a[0] * b[0] + (a[1] * b[1] + a[2] * b[2])
}

fn dot(a: impl Base, b: impl Base, o: impl Base) {
    let first = [fld(a, 0x0), fld(a, 0x4), fld(a, 0x8)];
    let second = [fld(b, 0x0), fld(b, 0x4), fld(b, 0x8)];
    fstp80(o, 0x0, dot3(first, second));
}

/// `fld a; fcos; fcomp b; fstsw`: the status word's C0 .. C2 (0x700).
fn cosine_against(a: u32, b: u32) -> u32 {
    let mut status = [0u32];
    cosine(&[a][..], &[b][..], cells(&mut status));
    status[0] & 0x700
}

fn cosine(a: impl Base, b: impl Base, s: impl Base) {
    let cosine = fld(a, 0x0).cos();
    let status = compare(cosine, fld(b, 0x0));
    fnstsw(s, 0x0, status); // status word C3 C2 C0 (TOP not modelled)
}

/// `angle_between_vectors` on plain float vectors.
pub fn angle_between_vectors_plain(
    a: &mut [f32; 3],
    b: &mut [f32; 3],
    work: &std::cell::RefCell<crate::effects::work_store::MarksWork>,
) -> [u8; 10] {
    let mut angle = crate::math::x87::loaded(work.borrow().cosine_start);
    let mut step = crate::math::x87::loaded(work.borrow().cosine_step);
    normalise(b);
    normalise(a);
    let dot = crate::math::matrix3::rounded(dot_product3(a.map(f32::to_bits), b.map(f32::to_bits)));
    let half: u32 = work.borrow().cosine_half;
    for _ in 0..16 {
        let status = cosine_against(angle.to_bits(), dot);
        work.borrow_mut().fpu_status = status;
        match status {
            0x400 => break,
            0x100 => angle = crate::math::x87::sub(angle, step),
            _ => angle = crate::math::x87::add(angle, step),
        }
        step = crate::math::x87::mul(step, half);
    }
    crate::math::matrix3::extended(angle)
}

#[cfg(test)]
mod tests;
