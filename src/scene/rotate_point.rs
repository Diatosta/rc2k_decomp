//! `scene::rotate_point`: the point (three 80-bit values) turned and placed by the matrix (rows
//! 0x10 bytes apart, the place in the fourth row), left there unrounded.
//!
//! Plain Rust: the x87's arithmetic in `X` (`math/x87_float.rs`), the point and the result as
//! 80-bit values (exact for what `X` holds). The tests compare against recorded vectors
//! (`reference_vectors`). Refuses a null matrix.

use crate::math::x87_float::{Rounds, at_rounding};
use crate::math::x87_mem::{Base, fld_with, fld80_with, fstp80_with};

/// `p` the point's three 80-bit values, the result the same way.
pub fn rotate_point(m: &[f32], p: [[u8; 10]; 3]) -> [[u8; 10]; 3] {
    let mut out = [[0u8; 10]; 3];
    let m: [u32; 15] = std::array::from_fn(|n| m[n].to_bits());
    rotate(
        &p[..],
        &m[..],
        std::cell::Cell::from_mut(&mut out[..]).as_slice_of_cells(),
    );
    out
}

/// `fld tbyte` x3, the three rows' sums of products plus the place, `fstp tbyte` x3.
fn rotate(p: impl Base, m: impl Base, o: impl Base) {
    at_rounding!(|r| {
        let point = [0x0, 0xA, 0x14].map(|off| fld80_with(r, p, off));
        let [t12, t22, t32] = turned(r, m, point);
        fstp80_with(r, o, 0x0, t12);
        fstp80_with(r, o, 0xA, t22);
        fstp80_with(r, o, 0x14, t32);
    });
}

/// The point's three rows' sums of products plus the place, each with the x87's order, at
/// the rounding `r`.
pub(crate) fn turned<R: Rounds>(r: R, m: impl Base, point: [R::Reg; 3]) -> [R::Reg; 3] {
    [0x0, 0x4, 0x8].map(|column| turned_row(r, m, column, point))
}

/// One result value: the matrix column `column` (bytes) times the point, plus the place.
/// Products and sums are commutative, so the third column's swapped operands give the same bits.
fn turned_row<R: Rounds>(r: R, m: impl Base, column: usize, [x, y, z]: [R::Reg; 3]) -> R::Reg {
    let fld = |row: usize| fld_with(r, m, column + row);
    let first = fld(0x0) * x;
    let second = fld(0x10) * y;
    let third = fld(0x20) * z;
    let place = fld(0x30);
    (first + (second + third)) + place
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::vectors::{Differential, Kind, differential, put_t80};

    #[test]
    fn rotate_matches_the_assembly() {
        // bytes 0 .. 30 the point, 32 .. 92 the matrix (15 dwords), 96 .. 126 the result
        let test = Differential {
            name: "scene.rotate_point.rotate",
            cases: 6000,
            seed: 2,
            kinds: [Kind::Exact; 32],
            fill: &|rng, m| {
                m.fill(0xAAAA_AAAA);
                for k in 0..3 {
                    put_t80(m, 10 * k, rng.fl());
                }
                for d in m.iter_mut().skip(8).take(15) {
                    *d = rng.fl();
                }
            },
            plain: &|c| rotate(c, &c[8..], &c[24..]),
        };
        differential(test);
    }
}
