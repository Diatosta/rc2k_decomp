//! The view's matrices and the functions that make them: shared by their eight functions.
//!
//! The three fine turnings take an angle of 32 bits a turn and work the sine and
//! cosine out (`fsincos`), where `scene::set_turn_x` and `_y` look sixteen bits up in
//! tables; the first two write the same matrices as those.

use crate::math::x87;
use crate::math::x87_float as bh;
use crate::race::owner_course::CourseReads;
use crate::scene::matrix;
use crate::scene::matrix::Matrix;
use crate::scene::view_matrices::ViewMatrices;

/// Which of the three turnings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The fine turn (32 bits a turn) about `axis`.
pub fn set_fine_turn(course: CourseReads<'_>, matrices: &ViewMatrices, axis: Axis, angle: u32) {
    let (sine, cosine) = x87::sine_cosine(
        angle as i32,
        course.numbers.k65536.get(),
        course.numbers.one_over_two_pi.get(),
    );
    let [sine, cosine] = [sine, cosine].map(f32::from_bits);
    let negated = -sine;
    // The work pair, then where the cosine, the sine, the sine negated and the
    // cosine go in the matrix.
    // The work pair, then where the cosine, the sine, the sine negated and the
    // cosine go in the matrix.
    let mut kept = matrices.borrow_mut();
    let kept = &mut *kept;
    let (work, rows, places): (&mut [f32; 2], &mut Matrix, [usize; 4]) = match axis {
        Axis::X => (
            &mut kept.turn_x_work,
            &mut kept.turn_x_matrix,
            [5, 6, 9, 10],
        ),
        Axis::Y => (
            &mut kept.turn_y_work,
            &mut kept.turn_y_matrix,
            [0, 8, 2, 10],
        ),
        Axis::Z => (&mut kept.turn_z_work, &mut kept.turn_z_matrix, [0, 1, 4, 5]),
    };
    *work = [sine, cosine];
    for (place, value) in places.into_iter().zip([cosine, sine, negated, cosine]) {
        rows[place] = value;
    }
}

/// `scene::unit_vector`: three floats made one long; all 0 when their length compares equal to
/// `Numbers.zero` (0, or no number). Minus zero made zero. Returns the vector and the length.
pub fn unit_vector(course: CourseReads<'_>, from: [f32; 3]) -> ([f32; 3], u32) {
    // `x87::length`: sqrt(x x + (y y + z z)).
    let [x, y, z] = from.map(bh::ld);
    let length = bh::st((x * x + (y * y + z * z)).sqrt());
    if x87::equal_or_unordered(length, course.numbers.zero.get()) {
        return ([0.0; 3], length);
    }
    let unit = from.map(|part| {
        let value = x87::div(part, length);
        if value == 0.0 && value.is_sign_negative() {
            0.0
        } else {
            value
        }
    });
    (unit, length)
}

/// `b` x `c` as three floats, each part a product less a product.
pub fn cross_of(b: &[f32], c: &[f32]) -> [f32; 3] {
    let part = |x: usize, y: usize| x87::product_difference(c[x], b[y], b[x], c[y]);
    [part(2, 1), part(0, 2), part(1, 0)]
}

/// `scene::square_matrix`: a turning's three rows made one long and at right angles again, from its
/// third row and its second; the fourth row and column come out 0. Returns the second
/// `unit_vector`'s length.
pub fn square_matrix(course: CourseReads<'_>, at: &mut [f32; 16]) -> u32 {
    let mut squared = [0.0f32; 16];
    let third = unit_vector(course, [at[8], at[9], at[10]]).0;
    let first = cross_of(&[at[4], at[5], at[6]], &third);
    let (first, length) = unit_vector(course, first);
    let second = cross_of(&third, &first);
    squared[0..3].copy_from_slice(&first);
    squared[4..7].copy_from_slice(&second);
    squared[8..11].copy_from_slice(&third);
    *at = squared;
    length
}

/// `scene::invert_turn`: the turning `from` undone, into `out`: its nine floats' cofactors laid
/// out the other way round, then squared. Returns `square_matrix`'s length.
pub fn invert_turn(course: CourseReads<'_>, from: &[f32], out: &mut [f32; 16]) -> u32 {
    let mut m = [0f32; 9];
    for (n, value) in m.iter_mut().enumerate() {
        *value = x87::loaded(from[(n / 3) * 4 + n % 3]);
    }
    let [a, b, c, d, e, f, g, h, i] = m;
    let plain = x87::product_difference;
    let negated = |a, b, c, d| x87::negated(plain(a, b, c, d));
    let made = [
        plain(e, i, f, h),
        negated(b, i, c, h),
        plain(b, f, c, e),
        negated(d, i, f, g),
        plain(a, i, c, g),
        negated(a, f, c, d),
        plain(d, h, e, g),
        negated(a, h, b, g),
        plain(a, e, b, d),
    ];
    for (n, value) in made.into_iter().enumerate() {
        out[(n / 3) * 4 + n % 3] = x87::loaded(value);
    }
    square_matrix(course, out)
}

/// `invert_turn` on matrices as values: the turning of `from` undone (every float of the result
/// is set, so the result does not depend on what the matrix it replaces held).
pub fn inverted_turn(course: CourseReads<'_>, from: &matrix::Matrix) -> matrix::Matrix {
    let mut out = [0.0f32; 16];
    invert_turn(course, from, &mut out);
    out
}

/// `scene::set_view_matrices`, working in `scratch` (the front end's).
pub fn set_view_matrices(
    course: CourseReads<'_>,
    frame: &crate::race::owner_frame::Frame,
    scratch: &ViewMatrices,
) {
    let old_view_matrix = frame.view_kept.borrow().view_matrix;
    let [a0, a1, a2, ..] = frame.view_and_records.borrow().view_vars.view_angles;
    let angles = [a0, a1, a2];
    set_fine_turn(course, scratch, Axis::Y, angles[0].wrapping_neg());
    set_fine_turn(course, scratch, Axis::X, angles[1].wrapping_neg());
    set_fine_turn(course, scratch, Axis::Z, angles[2].wrapping_neg());
    let place = frame
        .view_and_records
        .borrow()
        .view_vars
        .view_place
        .map(u32::wrapping_neg);
    let (view_turn, view_place_matrix, view_matrix) = {
        let mut kept = scratch.borrow_mut();
        let v = &mut *kept;
        matrix::multiply_matrices(&v.turn_y_matrix, &v.turn_x_matrix, &mut v.lit_matrix);
        // The turn starts as the identity, its fourth column kept by the product.
        let view_turn = matrix::product(
            &v.lit_matrix,
            &v.turn_z_matrix,
            crate::race::matrices_store::identity_matrix(),
        );
        matrix::set_place(&mut v.placed_matrix, place);
        let view_place_matrix = v.placed_matrix;
        let view_matrix = matrix::product(&view_place_matrix, &view_turn, old_view_matrix);
        (view_turn, view_place_matrix, view_matrix)
    };
    let view_back_matrix = inverted_turn(course, &view_turn);
    {
        let mut kept = frame.view_kept.borrow_mut();
        kept.view_turn_matrix = view_turn;
        kept.view_place_matrix = view_place_matrix;
        kept.view_matrix = view_matrix;
        kept.view_back_matrix = view_back_matrix;
    }
    // The front end's own (its drawing reads them).
    let mut kept = scratch.borrow_mut();
    kept.view_turn_matrix = view_turn;
    kept.view_place_matrix = view_place_matrix;
    kept.view_matrix = view_matrix;
    kept.view_back_matrix = view_back_matrix;
}

// ---- the converted versions (`rc2k_core::scene::matrices`) ----
