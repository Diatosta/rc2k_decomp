//! A ring entry's place (three 80-bit floats) turned by the view matrix, as the cell and subcell
//! sprites need it: the turned place goes to the draw work, and the depth also, whole, to the
//! ring's `whole`.

use crate::effects::frame_state_store::DrawWork;
use crate::effects::ring_store::{Ring, RingWork};
use crate::effects::turn_point::by_view_matrix;
use crate::math::x87_float as bh;

/// The place turned by the view.
pub(super) fn turn_place(
    view_matrix: &crate::scene::matrix::Matrix,
    ring: &Ring,
    place: &[[u8; 10]; 3],
    effects: &crate::effects::owner::Effects,
) {
    turn_place_x87(
        view_matrix,
        place,
        &mut ring.work.borrow_mut(),
        &mut effects.frame.draw_work.borrow_mut(),
    );
}

/// `turn_place`'s arithmetic as plain Rust on the x87 model.
fn turn_place_x87(
    view_matrix: &crate::scene::matrix::Matrix,
    place: &[[u8; 10]; 3],
    ring_work: &mut RingWork,
    draw_work: &mut DrawWork,
) {
    let [x, y, z] = [place[0], place[1], place[2]].map(bh::from_f80);
    let [turned_x, turned_y, depth] = by_view_matrix(view_matrix, [x, y, z]);
    draw_work.turned[0] = bh::stf(turned_x);
    draw_work.turned[1] = bh::stf(turned_y);
    ring_work.whole = bh::to_int(depth) as u32;
    draw_work.turned[2] = bh::stf(depth);
}

#[cfg(test)]
mod tests;
