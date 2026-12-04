//! Rounding to the nearest whole number, ties to even, without a library call.
//!
//! The standard library's `round_ties_even` calls the C library's `rint` on a processor without
//! the SSE4.1 rounding instruction (the x86-64 baseline), and the call is a measurable part of a
//! race. The same result takes four instructions with the add-and-subtract trick below.

/// 2^52: from here on every `f64` is a whole number, and adding it to a smaller non-negative
/// value leaves no fraction bits, so the addition itself rounds to the nearest even.
const FIRST_WHOLE_ONLY: f64 = 4_503_599_627_370_496.0;

/// `x` rounded to the nearest whole number, ties to even: the same bits as
/// `f64::round_ties_even` for every value (a result of zero keeps the sign of `x`; infinities
/// and NaN come back as they are).
#[inline]
pub fn round_ties_even(x: f64) -> f64 {
    if cfg!(any(target_feature = "sse4.1", target_arch = "aarch64")) {
        // A single rounding instruction here.
        x.round_ties_even()
    } else {
        round_by_addition(x)
    }
}

/// [`round_ties_even`] for a processor without a rounding instruction.
#[inline]
fn round_by_addition(x: f64) -> f64 {
    let magnitude = x.abs();
    // NaN compares false both ways: it is returned as it is, like the large values.
    if magnitude.is_nan() || magnitude >= FIRST_WHOLE_ONLY {
        return x;
    }
    let rounded = (magnitude + FIRST_WHOLE_ONLY) - FIRST_WHOLE_ONLY;
    rounded.copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same_bits(expected: f64, got: f64) -> bool {
        // NaN: any payload will do, the sign and the quiet bit are what a caller can see.
        if expected.is_nan() {
            got.is_nan()
        } else {
            expected.to_bits() == got.to_bits()
        }
    }

    fn check(x: f64) {
        let expected = x.round_ties_even();
        assert!(
            same_bits(expected, round_by_addition(x)),
            "round_by_addition({x:e}, {:#x}) = {:e}, expected {expected:e}",
            x.to_bits(),
            round_by_addition(x)
        );
        assert!(
            same_bits(expected, round_ties_even(x)),
            "round_ties_even({x:e})"
        );
    }

    #[test]
    fn edges() {
        let two52 = FIRST_WHOLE_ONLY;
        let mut values = vec![
            0.0,
            -0.0,
            0.5,
            -0.5,
            1.5,
            -1.5,
            2.5,
            -2.5,
            0.49999999999999994,
            -0.49999999999999994,
            0.5000000000000001,
            1.0,
            -1.0,
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            5e-324,
            -5e-324,
            f64::MAX,
            f64::MIN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            -f64::NAN,
            2_147_483_647.5,
            -2_147_483_648.5,
            2_147_483_648.5,
        ];
        for centre in [two52, two52 / 2.0, two52 * 2.0] {
            let mut below = centre;
            let mut above = centre;
            for _ in 0..4 {
                values.extend([below, -below, above, -above, below + 0.5, -(below + 0.5)]);
                below = f64::from_bits(below.to_bits() - 1);
                above = f64::from_bits(above.to_bits() + 1);
            }
        }
        for x in values {
            check(x);
        }
    }

    #[test]
    fn halves_around_every_small_whole_number() {
        for n in -5000_i32..=5000 {
            for fraction in [-0.5, -0.25, 0.0, 0.25, 0.5] {
                check(f64::from(n) + fraction);
            }
        }
    }

    #[test]
    fn random_bit_patterns() {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        for _ in 0..2_000_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            check(f64::from_bits(state));
        }
    }

    #[test]
    fn random_values_near_whole_numbers() {
        let mut state = 0x1234_5678_9ABC_DEF1_u64;
        for _ in 0..2_000_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            // A value up to about 2^60 with its fraction bits kept: halves and near-halves.
            let scale = f64::from_bits(0x3FF0_0000_0000_0000 | (state >> 12)) - 1.0;
            let exponent = (state & 0x3F) as i32 - 8;
            check(scale * 2.0_f64.powi(exponent));
            check(-scale * 2.0_f64.powi(exponent));
        }
    }
}
