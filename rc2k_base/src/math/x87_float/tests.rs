use super::*;
use crate::math::x87::{control_word, set_control_word};
use crate::test_support::vectors::{CONTROL_WORDS, Rng};

/// A value as a double: a float's (the edges among them), a whole number, or any bits.
fn value(rng: &mut Rng) -> f64 {
    match rng.below(4) {
        0 => f64::from(f32::from_bits(rng.fl())),
        1 => f64::from(f32::from_bits(rng.moderate())),
        2 => f64::from(rng.small()),
        _ => f64::from_bits(rng.next()),
    }
}

/// `Nearest` is had exactly where `X` rounds to nearest, and there its steps, stores and
/// whole numbers are `X`'s to the bit; `at_rounding!` runs the other words at `Ambient`.
#[test]
fn near_steps_are_x_steps_at_nearest() {
    let _g = crate::test_support::test_lock();
    let saved = control_word();
    let mut rng = Rng::new(87);
    for cw in CONTROL_WORDS.into_iter().chain([0x037F]) {
        set_control_word(cw);
        let nearest = rounds_to_nearest();
        assert_eq!(Nearest::now().is_some(), nearest, "control word {cw:#06X}");
        let took_nearest = at_rounding!(|r| std::any::type_name_of_val(&r).ends_with("Nearest"));
        assert_eq!(took_nearest, nearest, "control word {cw:#06X}");
        let Some(n) = Nearest::now() else { continue };
        for case in 0..200_000 {
            let (a, b) = (value(&mut rng), value(&mut rng));
            let (xa, xb, na, nb) = (X(a), X(b), n.of(a), n.of(b));
            let pairs = [
                ((xa + xb).0, (na + nb).0),
                ((xa - xb).0, (na - nb).0),
                ((xa * xb).0, (na * nb).0),
                ((xa / xb).0, (na / nb).0),
                ((-xa).0, (-na).0),
                (xa.sqrt().0, n.sqrt(na).0),
            ];
            for (k, (x, y)) in pairs.into_iter().enumerate() {
                assert_eq!(
                    x.to_bits(),
                    y.to_bits(),
                    "{cw:#06X} case {case} step {k}: {a:e} {b:e}"
                );
            }
            assert_eq!(st(xa), n.st(na), "{cw:#06X} case {case}: st {a:e}");
            assert_eq!(
                to_int(xa),
                n.to_int(na),
                "{cw:#06X} case {case}: to_int {a:e}"
            );
            assert_eq!(
                compare(xa, xb),
                n.compare(na, nb),
                "{cw:#06X} case {case}: compare"
            );
        }
    }
    set_control_word(saved);
}

/// The directed roundings' step before it was made branch-free: the plain statement of it.
fn reference_directed(mode: Rounding, r: f64, error: f64) -> f64 {
    if !r.is_finite() || error == 0.0 || error.is_nan() {
        return r;
    }
    match mode {
        Rounding::Nearest => r,
        Rounding::Chop if r > 0.0 && error < 0.0 => r.next_down(),
        Rounding::Chop if r < 0.0 && error > 0.0 => r.next_up(),
        Rounding::Down if error < 0.0 => r.next_down(),
        Rounding::Up if error > 0.0 => r.next_up(),
        _ => r,
    }
}

/// `fstp dword` under a directed rounding, stated plainly.
fn reference_st(mode: Rounding, x: f64) -> u32 {
    let n = x as f32;
    let back = f64::from(n);
    if mode == Rounding::Nearest || x.is_nan() || back == x {
        return n.to_bits();
    }
    match mode {
        Rounding::Chop if back.abs() > x.abs() => {
            if n > 0.0 {
                n.next_down()
            } else {
                n.next_up()
            }
        }
        Rounding::Down if back > x => n.next_down(),
        Rounding::Up if back < x => n.next_up(),
        _ => n,
    }
    .to_bits()
}

/// The sum, product, quotient, root and float store at every directed rounding are the plain
/// statement of them (the exact error of the nearest result tells the step), over floats, whole
/// numbers, short significands, the edges and any bits.
#[test]
fn directed_steps_are_the_plain_statement() {
    let _g = crate::test_support::test_lock();
    let saved = control_word();
    let mut rng = Rng::new(88);
    for cw in CONTROL_WORDS {
        set_control_word(cw);
        let mode = rounding();
        if mode == Rounding::Nearest {
            continue;
        }
        for case in 0..300_000 {
            let (a, b) = (value(&mut rng), value(&mut rng));
            let (xa, xb) = (X(a), X(b));
            let sum = a + b;
            let bb = sum - a;
            let sum_error = (a - (sum - bb)) + (b - bb);
            let sum_expected = if sum == 0.0 && a.is_sign_negative() != b.is_sign_negative() {
                if mode == Rounding::Down { -0.0 } else { 0.0 }
            } else {
                reference_directed(mode, sum, sum_error)
            };
            let product = a * b;
            let quotient = a / b;
            let rem = (-quotient).mul_add(b, a);
            let root = a.sqrt();
            let results = [
                ((xa + xb).0, sum_expected),
                (
                    (xa * xb).0,
                    reference_directed(mode, product, a.mul_add(b, -product)),
                ),
                (
                    (xa / xb).0,
                    reference_directed(mode, quotient, if b < 0.0 { -rem } else { rem }),
                ),
                (
                    xa.sqrt().0,
                    reference_directed(mode, root, (-root).mul_add(root, a)),
                ),
            ];
            for (k, (got, want)) in results.into_iter().enumerate() {
                assert_eq!(
                    got.to_bits(),
                    want.to_bits(),
                    "{cw:#06X} case {case} op {k}: {a:e} {b:e}"
                );
            }
            assert_eq!(
                st(xa),
                reference_st(mode, a),
                "{cw:#06X} case {case}: st {a:e}"
            );
        }
    }
    set_control_word(saved);
}
