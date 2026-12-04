//! A point turned by a matrix, on the x87 model (`math::x87_float`): each result is the first
//! term plus the sum of the other two (and then the offset), each product and sum rounded as the
//! x87 rounds. The point's parts stay in the x87's registers (`X`), so a caller keeps the
//! precision of the steps it chains.

use crate::math::x87_float::{X, int, ld, stf};
use crate::scene::view_window::WindowValues;

/// `point` turned by the view matrix's 3x3 part (rows of four, the fourth cell unused): each
/// result is the first term plus the sum of the other two.
pub(super) fn by_view_rotation(matrix: &crate::scene::matrix::Matrix, point: [X; 3]) -> [X; 3] {
    let [x, y, z] = point;
    std::array::from_fn(|column| {
        x * ld(matrix[column]) + (y * ld(matrix[4 + column]) + z * ld(matrix[8 + column]))
    })
}

/// `point` turned by the view matrix's 3x4 part (rows of four: the three columns' factors, then
/// the translation), the translation added last.
pub(super) fn by_view_matrix(matrix: &crate::scene::matrix::Matrix, point: [X; 3]) -> [X; 3] {
    let turned = by_view_rotation(matrix, point);
    std::array::from_fn(|column| turned[column] + ld(matrix[12 + column]))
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

/// `vector` turned by the 3x3 `matrix`, row by row, left unrounded: the first two rows are the
/// first part's term plus the sum of the other two, the third row (the order the game's code has
/// it) the middle part's term plus the sum of the first's and the last's.
pub(super) fn by_rows_wide(matrix: &[f32; 9], vector: [X; 3]) -> [X; 3] {
    let [x, y, z] = vector;
    let cell = |n: usize| ld(matrix[n]);
    [
        x * cell(0) + (y * cell(1) + z * cell(2)),
        x * cell(3) + (y * cell(4) + z * cell(5)),
        y * cell(7) + (x * cell(6) + z * cell(8)),
    ]
}

/// `by_rows_wide` of a float vector, each result stored as a float.
pub(super) fn by_rows(matrix: &[f32; 9], vector: [f32; 3]) -> [f32; 3] {
    by_rows_wide(matrix, vector.map(ld)).map(stf)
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

/// Every corner of a quad (x, y, depth) put on the screen through `window`: its x and y become
/// the screen's, the depth stays.
pub(super) fn project_corners(window: &WindowValues, corners: &mut [[f32; 3]; 4]) {
    for corner in corners {
        let [x, y, depth] = corner.map(ld);
        let screen = on_screen(window, x, y, depth);
        corner[0] = stf(screen.x);
        corner[1] = stf(screen.y);
    }
}

/// The four `corners` (x, y, depth) put on the screen through `window` into the first four of
/// `vertices` (x and y); each vertex's z is `depth_to_z` of its corner's depth.
pub(super) fn project_into_vertices(
    window: &WindowValues,
    corners: &[[f32; 3]; 4],
    vertices: &mut [crate::draw_calls::fans::vertices_store::Vertex],
    depth_to_z: impl Fn(X) -> X,
) {
    for (vertex, corner) in vertices.iter_mut().zip(corners) {
        let [x, y, depth] = corner.map(ld);
        let screen = on_screen(window, x, y, depth);
        vertex.x = stf(screen.x);
        vertex.y = stf(screen.y);
        vertex.z = stf(depth_to_z(depth));
    }
}

/// The place of a flake-frame quad's first corner: `across_share` of the first axis's length
/// along the first axis plus `up_share` of the second's along the second axis, from the frame's
/// place, stored as floats.
pub(super) fn corner_in_frame(
    tables: &crate::effects::windscreen_flakes_store::WindscreenFlakeTables,
    across_share: X,
    up_share: X,
) -> [f32; 3] {
    let across = across_share * ld(tables.lengths[0]);
    let up = up_share * ld(tables.lengths[1]);
    std::array::from_fn(|k| {
        stf(across * ld(tables.axes[0][k]) + up * ld(tables.axes[1][k]) + ld(tables.place[k]))
    })
}
