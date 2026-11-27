//! The x87's registers in plain Rust: `X`, an `f64` whose arithmetic rounds as this
//! thread's (emulated) control word says, the way the x87 does at double precision.
//!
//! With rounding to nearest (the usual) an `X` operation is the `f64` operation itself.
//! For chop, down and up the exact error of the nearest result (an error-free
//! transformation: two-sum, an fma, the remainder of a division or a root) tells which
//! way the result steps. `st` is `fstp dword`, `to_int` is `fistp`, `ld` and `int` are
//! `fld dword` and `fild`. Every helper of `x87.rs`, `x87/run.rs`, `x87/load.rs` and
//! `normalise_vector.rs` is written with these, so it rounds as the x87 does under
//! whatever control word is set.
//!
//! Limits: the precision bits are not modelled (53, the game's threads' start; after the
//! game's `finit` the x87 would use 64 bits), the exponent range is the double's, an
//! 80-bit value with more than 53 significant bits is rounded to nearest when loaded, and
//! `fsin`, `fcos`, `fpatan` are libm's (within the last bit of the double).

use crate::math::x87::{Rounding, rounding, rounds_to_nearest};
use rc2k_core::math::portable;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

/// What the x87 holds in a register: an `f64` whose arithmetic rounds as the (emulated)
/// control word says, as the x87 does.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct X(pub f64);

/// `fld1`.
pub const ONE: X = X(1.0);

/// The result `r`, rounded to nearest, moved one step where the rounding `mode` asks for the
/// neighbour: `error` has the sign of (exact result - `r`).
///
/// An exact result (error 0, which is nearly always the case for the sum of two floats) is
/// answered first. Whether the neighbour is wanted for the others depends on the data, so the
/// usual case (`r` a nonzero finite number) is worked out without a branch on it: the step is
/// added to `r`'s bits.
#[inline]
fn directed(mode: Rounding, r: f64, error: f64) -> X {
    if error == 0.0 {
        return X(r);
    }
    if r == 0.0 || !r.is_finite() {
        return directed_edge(mode, r, error);
    }
    // an error of NaN is neither below nor above 0: no step
    let (below, above) = (error < 0.0, error > 0.0);
    let (positive, negative) = (r > 0.0, r < 0.0);
    let (step_down, step_up) = match mode {
        Rounding::Nearest => (false, false),
        Rounding::Down => (below, false),
        Rounding::Up => (false, above),
        Rounding::Chop => (positive & below, negative & above),
    };
    // a step up adds 1 to the bits of a positive number and takes 1 off a negative one's
    let toward_up = i64::from(step_up) - i64::from(step_down);
    let bits_per_step = 1 - 2 * i64::from(negative);
    X(f64::from_bits(
        r.to_bits().wrapping_add_signed(toward_up * bits_per_step),
    ))
}

/// `directed` for a zero, an infinity or a NaN `r`.
fn directed_edge(mode: Rounding, r: f64, error: f64) -> X {
    if !r.is_finite() {
        return X(r);
    }
    X(match mode {
        Rounding::Nearest => r,
        Rounding::Chop if r > 0.0 && error < 0.0 => r.next_down(),
        Rounding::Chop if r < 0.0 && error > 0.0 => r.next_up(),
        Rounding::Down if error < 0.0 => r.next_down(),
        Rounding::Up if error > 0.0 => r.next_up(),
        _ => r,
    })
}

/// The number of significant bits of `x`: its significand without the trailing zeros (an
/// infinity, a NaN or a subnormal gets at most the count its bits would give as a normal one,
/// a zero none).
#[inline]
fn significant_bits(x: f64) -> u32 {
    if x == 0.0 {
        return 0;
    }
    let fraction = x.to_bits() & ((1 << 52) - 1);
    53 - fraction.trailing_zeros().min(52)
}

// The directed roundings' entry points are cold (out of line): only the windscreen flakes round
// other than to nearest, and their code inlined into every operation slows all the others.

/// A sum under the directed rounding `mode` (`r` is the sum rounded to nearest).
#[cold]
fn add_directed(mode: Rounding, a: f64, b: f64, r: f64) -> X {
    if r == 0.0 && a.is_sign_negative() != b.is_sign_negative() {
        // a sum of opposites is +0, but -0 when rounding down
        return X(if mode == Rounding::Down { -0.0 } else { 0.0 });
    }
    let bb = r - a;
    directed(mode, r, (a - (r - bb)) + (b - bb))
}

/// A product under the directed rounding `mode`.
#[cold]
fn mul_directed(mode: Rounding, a: f64, b: f64, r: f64) -> X {
    // Two operands whose significant bits fit together in a double's make an exact product (unless
    // it is subnormal): nearly all products of floats, and the cost of the fused multiply-add
    // that finds the error is then not paid.
    if r.abs() >= f64::MIN_POSITIVE && significant_bits(a) + significant_bits(b) <= 53 {
        return X(r);
    }
    directed(mode, r, a.mul_add(b, -r))
}

/// A quotient under the directed rounding `mode`.
#[cold]
fn div_directed(mode: Rounding, a: f64, b: f64, r: f64) -> X {
    // the remainder of the division has the sign of the error times the divisor's
    let rem = (-r).mul_add(b, a);
    directed(mode, r, rem * if b < 0.0 { -1.0 } else { 1.0 })
}

impl Add for X {
    type Output = X;
    #[inline]
    fn add(self, o: X) -> X {
        let r = self.0 + o.0;
        match rounding() {
            Rounding::Nearest => X(r),
            mode => add_directed(mode, self.0, o.0, r),
        }
    }
}
impl Sub for X {
    type Output = X;
    #[inline]
    fn sub(self, o: X) -> X {
        self + -o
    }
}
impl Mul for X {
    type Output = X;
    #[inline]
    fn mul(self, o: X) -> X {
        let r = self.0 * o.0;
        match rounding() {
            Rounding::Nearest => X(r),
            mode => mul_directed(mode, self.0, o.0, r),
        }
    }
}
impl Div for X {
    type Output = X;
    #[inline]
    fn div(self, o: X) -> X {
        let r = self.0 / o.0;
        match rounding() {
            Rounding::Nearest => X(r),
            mode => div_directed(mode, self.0, o.0, r),
        }
    }
}
impl AddAssign for X {
    #[inline]
    fn add_assign(&mut self, o: X) {
        *self = *self + o;
    }
}
impl SubAssign for X {
    #[inline]
    fn sub_assign(&mut self, o: X) {
        *self = *self - o;
    }
}
impl DivAssign for X {
    #[inline]
    fn div_assign(&mut self, o: X) {
        *self = *self / o;
    }
}
impl MulAssign for X {
    #[inline]
    fn mul_assign(&mut self, o: X) {
        *self = *self * o;
    }
}
impl Neg for X {
    type Output = X;
    fn neg(self) -> X {
        X(-self.0)
    }
}

/// The low part of `fldpi`'s 64-bit pi over `f64`'s `PI`, in units of 2^-62: the constant is
/// 0xC90FDAA22168C235 (one less when the rounding is down or chop).
fn pi_low() -> f64 {
    let units = match rounding() {
        Rounding::Down | Rounding::Chop => 564.0,
        _ => 565.0,
    };
    units * 2f64.powi(-62)
}

/// A sine or cosine of magnitude 1 that is not exactly 1 (the argument is not 0 for a
/// cosine): the x87 rounds the extended result by the control word, so towards zero (chop,
/// or down for a positive one, up for a negative one) it is one extended step short of 1;
/// libm's 1.0 is stepped one double toward zero, which every later 53-bit rounding sees as
/// the same value. Any other result is libm's.
fn toward_zero_below_one(r: f64, inexact: bool) -> f64 {
    if r.abs() != 1.0 || !inexact {
        return r;
    }
    let toward_zero = match rounding() {
        Rounding::Nearest => false,
        Rounding::Chop => true,
        Rounding::Down => r > 0.0,
        Rounding::Up => r < 0.0,
    };
    if toward_zero {
        if r > 0.0 { r.next_down() } else { r.next_up() }
    } else {
        r
    }
}

impl X {
    pub fn abs(self) -> X {
        X(self.0.abs())
    }

    /// `fprem` for a complete reduction: the remainder with the quotient truncated.
    pub fn fprem(self, o: X) -> X {
        X(self.0 % o.0)
    }

    /// `fsqrt`.
    pub fn sqrt(self) -> X {
        let r = self.0.sqrt();
        match rounding() {
            Rounding::Nearest => X(r),
            mode => directed(mode, r, (-r).mul_add(r, self.0)),
        }
    }

    /// The length of the two parts `self` and `other`: the root of the sum of their squares,
    /// the squares kept unrounded.
    pub fn root_of_squares(self, other: X) -> X {
        (self * self + other * other).sqrt()
    }

    /// The length of the vector `v`: the root of the first square plus the sum of the other two,
    /// the squares kept unrounded.
    pub fn length_of(v: [X; 3]) -> X {
        dot3(v, v).sqrt()
    }

    /// `self` moved toward `to` by `weight`: `self + (to - self) * weight`.
    pub fn blend_to(self, to: X, weight: X) -> X {
        self + (to - self) * weight
    }

    /// `frndint`: rounded to a whole number as the control word says (exact).
    pub fn rint(self) -> X {
        X(crate::math::x87::round_f64(self.0))
    }

    /// `fsin` (libm's: within the last bit of the double, the same on every machine).
    pub fn sin(self) -> X {
        X(toward_zero_below_one(portable::sin(self.0), true))
    }

    /// `fcos` (libm's).
    pub fn cos(self) -> X {
        X(toward_zero_below_one(portable::cos(self.0), self.0 != 0.0))
    }

    /// `fsincos` (libm's): the sine and the cosine.
    pub fn sin_cos(self) -> (X, X) {
        (self.sin(), self.cos())
    }

    /// `fpatan` (libm's `atan2`): the angle of (`x`, `self`), `atan2(self, x)`.
    pub fn atan2(self, x: X) -> X {
        X(portable::atan2(self.0, x.0))
    }

    /// `fldpi; fmulp`: `self` times `fldpi`'s 64-bit pi, rounded once.
    pub fn times_pi(self) -> X {
        let r = self.0 * std::f64::consts::PI;
        if !r.is_finite() {
            return X(r);
        }
        let error = self.0.mul_add(std::f64::consts::PI, -r) + self.0 * pi_low();
        X(r) + X(error)
    }

    /// `fldpi; fdivrp`: `self` over `fldpi`'s 64-bit pi, rounded once.
    pub fn over_pi(self) -> X {
        let q = self.0 / std::f64::consts::PI;
        if !q.is_finite() {
            return X(q);
        }
        let rem = (-q).mul_add(std::f64::consts::PI, self.0);
        X(q) + X((rem - q * pi_low()) / std::f64::consts::PI)
    }

    /// `fldpi; fdiv`: `fldpi`'s 64-bit pi over `self`, rounded once.
    pub fn pi_over(self) -> X {
        let q = std::f64::consts::PI / self.0;
        if !q.is_finite() {
            return X(q);
        }
        let rem = (-q).mul_add(self.0, std::f64::consts::PI);
        X(q) + X((rem + pi_low()) / self.0)
    }
}

/// pi to 128 bits: 0xC90FDAA2_2168C234_C4C6628B_80DC1CD1 times 2^-126 (the digits that follow
/// are not all zero, so every rounding of a multiple of pi below knows it is above this).
const PI128: u128 = 0xC90F_DAA2_2168_C234_C4C6_628B_80DC_1CD1;

/// `n pi / 4` (n 1 ..= 4) as the x87 holds it after `fpatan` (for `negative`) or `fldpi`
/// (n = 4, positive): rounded to 64 bits as the control word says. Gives the 64-bit
/// significand and the exponent of its lowest bit.
fn quarter_pis(n: u32, negative: bool) -> (u128, i32) {
    let t = u128::from(n) * (PI128 >> 2);
    let lz = t.leading_zeros();
    let t = t << lz;
    let mut mant = t >> 64;
    let tail = t & ((1u128 << 64) - 1);
    // the exact value is above `t` (the digits cut off are not zero)
    let up = match rounding() {
        Rounding::Nearest => tail >= 1 << 63,
        Rounding::Chop => false,
        Rounding::Up => !negative,
        Rounding::Down => negative,
    };
    if up {
        mant += 1;
    }
    (mant, -60 - lz as i32)
}

/// `atan2(self, x) / pi` for the angles that are a whole number of quarter turns of
/// the half circle (the axes and the diagonals: `fpatan`'s result is `n pi / 4` rounded to
/// 64 bits, and `fldpi` is pi rounded to 64 bits, so the quotient is not exactly n / 4 when
/// the rounding directions differ); the angle's sign is `self`'s. Gives `None` for the others.
fn exact_angle_over_pi(y: f64, x: f64) -> Option<X> {
    let n = if y == 0.0 {
        if x < 0.0 { 4 } else { return Some(X(y)) }
    } else if x == 0.0 {
        2
    } else if x.abs() == y.abs() {
        if x > 0.0 { 1 } else { 3 }
    } else {
        return None;
    };
    let negative = y.is_sign_negative();
    let (me, ee) = quarter_pis(n, negative);
    let (mp, ep) = quarter_pis(4, false);
    // the quotient of the significands, to 63 fraction bits and a remainder
    let numerator = me << 63;
    let (q, rem) = (numerator / mp, numerator % mp);
    let drop = 128 - q.leading_zeros() - 53;
    let kept = q >> drop;
    let cut = q & ((1u128 << drop) - 1);
    let half = 1u128 << (drop - 1);
    let sticky = rem != 0;
    let inexact = cut != 0 || sticky;
    let up = match rounding() {
        Rounding::Nearest => cut > half || (cut == half && (sticky || kept & 1 == 1)),
        Rounding::Chop => false,
        Rounding::Up => inexact && !negative,
        Rounding::Down => inexact && negative,
    };
    let kept = kept + u128::from(up);
    let exponent = drop as i32 - 63 + ee - ep;
    let magnitude = (kept as f64) * 2f64.powi(exponent);
    Some(X(if negative { -magnitude } else { magnitude }))
}

impl X {
    /// `fpatan; fldpi; fdivp`: the angle of (`x`, `self`) over pi.
    pub fn atan2_over_pi(self, x: X) -> X {
        exact_angle_over_pi(self.0, x.0).unwrap_or_else(|| self.atan2(x).over_pi())
    }
}

/// What `fld dword` can load: a float, or a float given as its bits.
pub trait Loadable {
    fn value(self) -> f32;
}

impl Loadable for f32 {
    fn value(self) -> f32 {
        self
    }
}

impl Loadable for u32 {
    fn value(self) -> f32 {
        f32::from_bits(self)
    }
}

/// What `fstp dword` can store into: a float, or a dword holding the float's bits.
pub trait Stored {
    fn stored(x: X) -> Self;
}

impl Stored for f32 {
    fn stored(x: X) -> Self {
        stf(x)
    }
}

impl Stored for u32 {
    fn stored(x: X) -> Self {
        st(x)
    }
}

/// `fld dword`: a float, or a float given as its bits.
pub fn ld(value: impl Loadable) -> X {
    X(f64::from(value.value()))
}

/// `fstp dword`, as a float (`st`, as bits, is the same store).
pub fn stf(x: X) -> f32 {
    f32::from_bits(st(x))
}

/// `fild dword`: a whole number.
pub fn int(i: i32) -> X {
    X(f64::from(i))
}

/// `fistp dword` (or `fist`) of `x`.
pub fn to_int(x: X) -> i32 {
    crate::math::x87::round_to_int(x.0)
}

/// `fstp dword`: the value rounded to a float as the control word says, as its bits.
#[inline]
pub fn st(x: X) -> u32 {
    let n = x.0 as f32;
    match rounding() {
        Rounding::Nearest => n.to_bits(),
        mode => st_directed(mode, x.0, n),
    }
}

/// `st` under the directed rounding `mode`: `n` is `x` rounded to a float to nearest. As in
/// `directed`, the usual case (`n` a nonzero finite float) is worked out without a branch on the
/// data.
#[cold]
fn st_directed(mode: Rounding, x: f64, n: f32) -> u32 {
    // `n` is `x` rounded to nearest: above `x` when the difference is positive
    let off = f64::from(n) - x;
    if off == 0.0 {
        return n.to_bits();
    }
    if n == 0.0 || !n.is_finite() {
        return st_edge(mode, x, n);
    }
    let (above, below) = (off > 0.0, off < 0.0);
    let (positive, negative) = (n > 0.0, n < 0.0);
    // (a NaN `x` makes `off` NaN: no step)
    let (step_down, step_up) = match mode {
        Rounding::Nearest => (false, false),
        Rounding::Down => (above, false),
        Rounding::Up => (false, below),
        // a larger magnitude steps toward zero
        Rounding::Chop => (positive & above, negative & below),
    };
    let toward_up = i32::from(step_up) - i32::from(step_down);
    let bits_per_step = 1 - 2 * i32::from(negative);
    n.to_bits().wrapping_add_signed(toward_up * bits_per_step)
}

/// `st_directed` for a zero, an infinity or a NaN `n`.
fn st_edge(mode: Rounding, x: f64, n: f32) -> u32 {
    let back = f64::from(n);
    // a NaN or an exact value stays as it is
    if x.is_nan() || back == x {
        return n.to_bits();
    }
    let r = match mode {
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
    };
    r.to_bits()
}

/// `fstp tbyte`: the value as the 80-bit extended format, little-endian (8 bytes of
/// significand, then sign and exponent). Exact for every double; a NaN comes out quiet.
pub fn f80(x: X) -> [u8; 10] {
    let bits = x.0.to_bits();
    let sign = ((bits >> 63) as u16) << 15;
    let e = ((bits >> 52) & 0x7FF) as i32;
    let frac = bits & 0x000F_FFFF_FFFF_FFFF;
    let (exp, mant): (u16, u64) = if e == 0x7FF {
        if frac == 0 {
            (0x7FFF, 0x8000_0000_0000_0000)
        } else {
            (0x7FFF, 0xC000_0000_0000_0000 | (frac << 11))
        }
    } else if e == 0 {
        if frac == 0 {
            (0, 0)
        } else {
            let lead = frac.leading_zeros() as i32 - 11; // shift that puts the top bit at bit 52
            let m = frac << (lead + 11);
            ((16383 - 1022 - lead) as u16, m)
        }
    } else {
        (
            (e - 1023 + 16383) as u16,
            0x8000_0000_0000_0000 | (frac << 11),
        )
    };
    let mut out = [0u8; 10];
    out[..8].copy_from_slice(&mant.to_le_bytes());
    out[8..].copy_from_slice(&(sign | exp).to_le_bytes());
    out
}

/// `fld tbyte`: the 80-bit extended value, rounded to nearest even to 53 bits where it
/// has more (exact for what `f80` made); out of the double's range it becomes an
/// infinity or a denormal.
pub fn from_f80(v: [u8; 10]) -> X {
    let mant = u64::from_le_bytes(v[..8].try_into().unwrap());
    let se = u16::from_le_bytes([v[8], v[9]]);
    let sign = u64::from(se >> 15) << 63;
    let e = i32::from(se & 0x7FFF);
    if e == 0x7FFF {
        if mant << 1 == 0 {
            return X(f64::from_bits(sign | (0x7FF << 52)));
        }
        return X(f64::from_bits(
            sign | (0x7FF << 52) | (1 << 51) | ((mant << 1) >> 12),
        ));
    }
    if mant == 0 {
        return X(f64::from_bits(sign));
    }
    let lz = mant.leading_zeros();
    let m = mant << lz;
    let exp2 = e.max(1) - 16383 - lz as i32;
    if exp2 > 1023 {
        return X(f64::from_bits(sign | (0x7FF << 52)));
    }
    let round = |value: u128, shift: u32| -> u64 {
        if shift > 127 {
            return 0;
        }
        let q = value >> shift;
        let rem = value & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        let up = rem > half || (rem == half && q & 1 == 1);
        (q + u128::from(up)) as u64
    };
    if exp2 >= -1022 {
        let frac = round(u128::from(m), 11);
        // a carry out of the significand (1 << 53) moves the exponent up by one
        let bits = (((exp2 + 1023) as u64) << 52) + (frac - (1 << 52));
        if bits >= 0x7FF << 52 {
            return X(f64::from_bits(sign | (0x7FF << 52)));
        }
        X(f64::from_bits(sign | bits))
    } else {
        let shift = 11 + (-1022 - exp2) as u32;
        X(f64::from_bits(sign | round(u128::from(m), shift)))
    }
}

/// The x87 status word's condition bit C0: after a compare, the first operand is below the
/// second (or one is no number).
pub const C0: u16 = 0x0100;
/// The condition bit C1 (not set by a compare).
const C1: u16 = 0x0200;
/// The condition bit C2: after a compare, one of the operands is no number.
pub const C2: u16 = 0x0400;
/// The condition bit C3: after a compare, the operands are equal (or one is no number).
pub const C3: u16 = 0x4000;
/// C0, C1 and C2 together: the part of a compare's status that tells below, above or no number
/// (equal sets only C3, which this mask leaves out).
pub const C0_TO_C2: u16 = C0 | C1 | C2;

/// Whether a compare's status says the first operand is below the second, or one is no number.
pub const fn status_below(status: u16) -> bool {
    status & C0 != 0
}

/// Whether a compare's status says the operands are equal, or one is no number.
pub const fn status_equal(status: u16) -> bool {
    status & C3 != 0
}

/// Whether a compare's status says the first operand is above the second (no condition bit
/// set that a number can set).
pub const fn status_above(status: u16) -> bool {
    status & (C0 | C3) == 0
}

/// `fcom` / `fcomp`: the status word's C3, C2 and C0 for `x` against `y`: `x` above none,
/// below C0, equal C3, no number all three.
pub fn compare(x: X, y: X) -> u16 {
    let (x, y) = (x.0, y.0);
    if x.is_nan() || y.is_nan() {
        C3 | C2 | C0
    } else if x > y {
        0
    } else if x < y {
        C0
    } else {
        C3
    }
}

// ---- the rounding read once ----
//
// Every `X` operation asks this thread's control word how to round (`rounds_to_nearest`, a
// thread-local read). Where a helper does many operations and nothing in it sets the control
// word, it can ask once: written over a `Rounds` (`r.ld(..)`, `r.int(..)`, `r.st(..)`, the
// operators on `R::Reg`), it is run with `at_rounding!`, which reads the control word and
// runs it at `Nearest` (plain `f64` steps, `Near`) or else at `Ambient` (`X`, every step
// asking as before). The `Near` steps are what `X`'s give when the control word rounds to
// nearest, so the results are the same either way.

/// Where a helper's rounding comes from: `Ambient` (the control word, at every step) or
/// `Nearest` (known to round to nearest). Its register type is what the x87 holds.
pub trait Rounds: Copy {
    type Reg: Copy
        + PartialOrd
        + Add<Output = Self::Reg>
        + Sub<Output = Self::Reg>
        + Mul<Output = Self::Reg>
        + Div<Output = Self::Reg>
        + Neg<Output = Self::Reg>
        + AddAssign
        + SubAssign
        + MulAssign
        + DivAssign;

    /// A value as the x87 holds it (a constant, `fld1`, `fldz`, ...).
    fn of(self, value: f64) -> Self::Reg;
    /// What the register holds.
    fn value(self, x: Self::Reg) -> f64;
    /// `fstp dword`, as the float's bits.
    fn st(self, x: Self::Reg) -> u32;
    /// `fistp dword`.
    fn to_int(self, x: Self::Reg) -> i32;
    /// `fsqrt`.
    fn sqrt(self, x: Self::Reg) -> Self::Reg;

    /// `fld dword`.
    #[inline]
    fn ld(self, value: impl Loadable) -> Self::Reg {
        self.of(f64::from(value.value()))
    }
    /// `fild dword`.
    #[inline]
    fn int(self, i: i32) -> Self::Reg {
        self.of(f64::from(i))
    }
    /// `fstp dword`, as a float.
    #[inline]
    fn stf(self, x: Self::Reg) -> f32 {
        f32::from_bits(self.st(x))
    }
    /// `fcom`'s condition bits (`compare`).
    #[inline]
    fn compare(self, x: Self::Reg, y: Self::Reg) -> u16 {
        compare(X(self.value(x)), X(self.value(y)))
    }
}

/// Rounding as this thread's control word says, asked at every step: `X`.
#[derive(Clone, Copy, Debug)]
pub struct Ambient;

impl Rounds for Ambient {
    type Reg = X;
    #[inline]
    fn of(self, value: f64) -> X {
        X(value)
    }
    #[inline]
    fn value(self, x: X) -> f64 {
        x.0
    }
    #[inline]
    fn st(self, x: X) -> u32 {
        st(x)
    }
    #[inline]
    fn to_int(self, x: X) -> i32 {
        to_int(x)
    }
    #[inline]
    fn sqrt(self, x: X) -> X {
        x.sqrt()
    }
}

/// Rounding to nearest, as this thread's control word was seen to say (`Nearest::now`): made
/// only there, and good for as long as nothing sets the control word.
#[derive(Clone, Copy, Debug)]
pub struct Nearest(());

impl Nearest {
    /// `Nearest` when this thread's control word rounds to nearest (bits 10 .. 11 clear, as
    /// `X`'s operations ask), else `None`.
    #[inline]
    pub fn now() -> Option<Nearest> {
        rounds_to_nearest().then_some(Nearest(()))
    }
}

/// What the x87 holds at rounding to nearest: plain `f64` steps, `X`'s own when the control
/// word rounds to nearest.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Near(f64);

impl Rounds for Nearest {
    type Reg = Near;
    #[inline]
    fn of(self, value: f64) -> Near {
        Near(value)
    }
    #[inline]
    fn value(self, x: Near) -> f64 {
        x.0
    }
    /// `st` at nearest: the conversion itself.
    #[inline]
    fn st(self, x: Near) -> u32 {
        (x.0 as f32).to_bits()
    }
    #[inline]
    fn to_int(self, x: Near) -> i32 {
        crate::math::x87::round_to_int_nearest(x.0)
    }
    #[inline]
    fn sqrt(self, x: Near) -> Near {
        Near(x.0.sqrt())
    }
}

impl Add for Near {
    type Output = Near;
    #[inline]
    fn add(self, o: Near) -> Near {
        Near(self.0 + o.0)
    }
}
impl Sub for Near {
    type Output = Near;
    /// `X`'s `a + -b`: the same `f64` difference.
    #[inline]
    fn sub(self, o: Near) -> Near {
        Near(self.0 + -o.0)
    }
}
impl Mul for Near {
    type Output = Near;
    #[inline]
    fn mul(self, o: Near) -> Near {
        Near(self.0 * o.0)
    }
}
impl Div for Near {
    type Output = Near;
    #[inline]
    fn div(self, o: Near) -> Near {
        Near(self.0 / o.0)
    }
}
impl Neg for Near {
    type Output = Near;
    #[inline]
    fn neg(self) -> Near {
        Near(-self.0)
    }
}
impl AddAssign for Near {
    #[inline]
    fn add_assign(&mut self, o: Near) {
        *self = *self + o;
    }
}
impl SubAssign for Near {
    #[inline]
    fn sub_assign(&mut self, o: Near) {
        *self = *self - o;
    }
}
impl MulAssign for Near {
    #[inline]
    fn mul_assign(&mut self, o: Near) {
        *self = *self * o;
    }
}
impl DivAssign for Near {
    #[inline]
    fn div_assign(&mut self, o: Near) {
        *self = *self / o;
    }
}

/// `$body` with `$r` this thread's rounding, read once: `Nearest` when the control word
/// rounds to nearest, else `Ambient`. The body is the helper's whole run, and nothing in it
/// may set the control word (`set_control_word`, `set_chop`, `finit`).
#[macro_export]
macro_rules! at_rounding {
    (|$r:ident| $body:expr) => {
        match $crate::math::x87_float::Nearest::now() {
            Some($r) => $body,
            None => {
                let $r = $crate::math::x87_float::Ambient;
                $body
            }
        }
    };
}
pub use crate::at_rounding;

#[cfg(test)]
mod tests;

/// The dot product of two vectors held in registers: the first parts' product plus the sum of
/// the second parts' and the third parts' (each product and sum rounded as the registers round).
pub fn dot3<Reg: Copy + Add<Output = Reg> + Mul<Output = Reg>>(a: [Reg; 3], b: [Reg; 3]) -> Reg {
    a[0] * b[0] + (a[1] * b[1] + a[2] * b[2])
}
