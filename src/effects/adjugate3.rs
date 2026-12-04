//! `effects::adjugate3`: the adjugate of the 3 x 3 matrix (rows 12 bytes apart) into the
//! result: each entry a difference of two products, rounded as written (so an output over
//! the input reads back what was written).
//!
//! The arithmetic is plain Rust on the x87 model (`math::x87_float`).

/// `s` the matrix, `d` the result (another array).
pub fn adjugate3(s: &[f32; 9], d: &mut [f32; 9]) {
    adjugate3_x87(s, d);
}

use crate::math::x87_float::{ld, stf};

/// One entry of the adjugate: `first.0 * first.1 - second.0 * second.1` over the matrix's
/// entries at those indices.
struct Cofactor {
    first: (usize, usize),
    second: (usize, usize),
}

/// The adjugate's nine entries, in the order they are written.
const COFACTORS: [Cofactor; 9] = [
    Cofactor {
        first: (4, 8),
        second: (5, 7),
    },
    Cofactor {
        first: (2, 7),
        second: (1, 8),
    },
    Cofactor {
        first: (1, 5),
        second: (2, 4),
    },
    Cofactor {
        first: (5, 6),
        second: (3, 8),
    },
    Cofactor {
        first: (0, 8),
        second: (2, 6),
    },
    Cofactor {
        first: (2, 3),
        second: (0, 5),
    },
    Cofactor {
        first: (3, 7),
        second: (4, 6),
    },
    Cofactor {
        first: (1, 6),
        second: (0, 7),
    },
    Cofactor {
        first: (0, 4),
        second: (1, 3),
    },
];

/// `adjugate3`'s x87 block as plain Rust on the x87 model, in the same order and over the
/// same memory places.
fn adjugate3_x87(s: &[f32; 9], d: &mut [f32; 9]) {
    for (entry, cofactor) in d.iter_mut().zip(&COFACTORS) {
        let positive = ld(s[cofactor.first.0]) * ld(s[cofactor.first.1]);
        let negative = ld(s[cofactor.second.0]) * ld(s[cofactor.second.1]);
        *entry = stf(positive - negative);
    }
}

#[cfg(test)]
mod tests;
