//! The three-float vector helpers used by the marks.
//!
//! Plain Rust (the x87's arithmetic in `X`, `math/x87_float.rs`); the tests compare against
//! recorded vectors (`data/vectors`).

use crate::math::x87_float::{C0, C0_TO_C2, C2, ONE, compare, dot3, ld, stf};
use crate::math::x87_mem::{Base, cells, fld, fnstsw, fstp80};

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

fn dot(a: impl Base, b: impl Base, o: impl Base) {
    let first = [fld(a, 0x0), fld(a, 0x4), fld(a, 0x8)];
    let second = [fld(b, 0x0), fld(b, 0x4), fld(b, 0x8)];
    fstp80(o, 0x0, dot3(first, second));
}

/// The compare's status that sends the angle back (the cosine is below), and the one that ends the
/// search (as `rc2k_core::math::vector`'s).
const BELOW: u32 = C0 as u32;
const ENDS_SEARCH: u32 = C2 as u32;

/// `fld a; fcos; fcomp b; fstsw`: the status word's C0 .. C2.
fn cosine_against(a: u32, b: u32) -> u32 {
    let mut status = [0u32];
    cosine(&[a][..], &[b][..], cells(&mut status));
    status[0] & u32::from(C0_TO_C2)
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
            ENDS_SEARCH => break,
            BELOW => angle = crate::math::x87::sub(angle, step),
            _ => angle = crate::math::x87::add(angle, step),
        }
        step = crate::math::x87::mul(step, half);
    }
    crate::math::matrix3::extended(angle)
}

#[cfg(test)]
mod tests;
