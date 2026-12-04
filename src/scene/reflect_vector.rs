//! `scene::reflect_vector`: a direction mirrored at a surface and turned by a matrix. Returns
//! the matrix `SceneMatrices.view_back_matrix`.
//!
//! v = the three floats at `SceneMatrices.reflect_vector`, n = the three at
//! `SceneMatrices.reflect_normal`: d = v . n (the first and second products added first, then the
//! third); v = v * d, each rounded to a float; v = v + v - n; then v through the matrix
//! `SceneMatrices.view_back_matrix` (`scene::rotate_point`, inlined) and back to its place. d stays
//! unrounded between its uses. Plain Rust (the x87's arithmetic in `X`, `math/x87_float.rs`); the
//! tests compare against recorded vectors (`data/vectors`).
use crate::math::x87_float::{Rounds, at_rounding};
use crate::math::x87_mem::{Base, cells, fld_with, fstp_with};
use crate::scene::rotate_point::turned;

/// The vector `vector` mirrored at the normal `normal` and turned by `view_back` (the bits of
/// three floats each).
pub fn reflect_vector(vector: [u32; 3], normal: [u32; 3], view_back: &[f32; 16]) -> [u32; 3] {
    // The vector, the normal, d.
    let mut w = [
        vector[0], vector[1], vector[2], normal[0], normal[1], normal[2], 0,
    ];
    // The matrix is only read: a copy of its bits.
    let back = view_back.map(f32::to_bits);
    reflect(cells(&mut w), &back[..]);
    [w[0], w[1], w[2]]
}

/// The block's arithmetic: `w` the vector, the normal, d; `m` the matrix.
fn reflect(w: impl Base, m: impl Base) {
    at_rounding!(|r| reflect_with(r, w, m));
}

/// `reflect` at the rounding `r`.
fn reflect_with<R: Rounds>(r: R, w: impl Base, m: impl Base) {
    let load = |offset| fld_with(r, w, offset);
    // d = v . n: the third parts' product, then the sum of the second's and the first's.
    let dot = load(0x8) * load(0x14) + (load(0x4) * load(0x10) + load(0x0) * load(0xC));
    for offset in [0x8, 0x4, 0x0] {
        fstp_with(r, w, offset, load(offset) * dot);
    }
    fstp_with(r, w, 0x18, dot);
    for (vector, normal) in [(0x0, 0xC), (0x4, 0x10), (0x8, 0x14)] {
        let scaled = load(vector);
        fstp_with(r, w, vector, scaled + scaled - load(normal));
    }
    let mirrored = [load(0x0), load(0x4), load(0x8)];
    let [x, y, z] = turned(r, m, mirrored);
    fstp_with(r, w, 0x0, x);
    fstp_with(r, w, 0x4, y);
    fstp_with(r, w, 0x8, z);
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::vectors::{Differential, Kind, differential};

    #[test]
    fn reflect_matches_the_assembly() {
        // dwords 0 .. 7 the vector, the normal, d; 8 .. 23 the matrix
        let test = Differential {
            name: "scene.reflect_vector.reflect",
            cases: 8000,
            seed: 12,
            kinds: [Kind::Float; 23],
            fill: &|rng, m| {
                let moderate = rng.below(2) == 0;
                for d in m.iter_mut() {
                    *d = if moderate { rng.moderate() } else { rng.fl() };
                }
                m[6] = 0xAAAA_AAAA;
                m[7] = 0xAAAA_AAAA;
            },
            plain: &|c| reflect(c, &c[8..]),
        };
        differential(test);
    }
}
