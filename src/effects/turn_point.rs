//! A point turned by a matrix, on the x87 model (`math::x87_float`): each result is the first
//! term plus the sum of the other two (and then the offset), each product and sum rounded as the
//! x87 rounds. The point's parts stay in the x87's registers (`X`), so a caller keeps the
//! precision of the steps it chains.

use crate::math::x87_float::{X, int, ld};
use crate::scene::view_window::WindowValues;

/// `point` turned by the view matrix's 3x4 part (rows of four: the three columns' factors, then
/// the translation), the translation added last.
pub(super) fn by_view_matrix(matrix: &crate::scene::matrix::Matrix, point: [X; 3]) -> [X; 3] {
    let [x, y, z] = point;
    std::array::from_fn(|column| {
        let through =
            x * ld(matrix[column]) + (y * ld(matrix[4 + column]) + z * ld(matrix[8 + column]));
        through + ld(matrix[12 + column])
    })
}

/// `point` turned by the 3x3 matrix `matrix` (row by row), then moved by the whole numbers
/// `offset`.
pub(super) fn by_columns(matrix: &[f32; 9], point: [X; 3], offset: [u32; 3]) -> [X; 3] {
    let [x, y, z] = point;
    std::array::from_fn(|column| {
        let through =
            x * ld(matrix[column]) + (y * ld(matrix[3 + column]) + z * ld(matrix[6 + column]));
        through + int(offset[column] as i32)
    })
}

/// A point (already in the view's frame) on the screen: the window's scale over the depth, and
/// the place that scale gives the point about the window's centre (y upwards on the screen).
pub(super) struct OnScreen {
    pub scale: X,
    pub x: X,
    pub y: X,
}

/// `x`, `y` at `depth` projected through `window`.
pub(super) fn on_screen(window: &WindowValues, x: X, y: X, depth: X) -> OnScreen {
    let scale = ld(window.view_scale) / depth;
    let across = x * scale;
    let up = y * scale;
    OnScreen {
        scale,
        x: across + ld(window.view_centre[0]),
        y: -up + ld(window.view_centre[1]),
    }
}

/// The length of the vector `v`: the square root of the first square plus the sum of the other
/// two, the squares kept unrounded.
pub(super) fn length(v: [X; 3]) -> X {
    let [x, y, z] = v;
    (x * x + (y * y + z * z)).sqrt()
}
