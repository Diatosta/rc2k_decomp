//! `effects::draw_pong_box`: one box of the pong game (ball, bat or a score cell) drawn on the
//! squares' frame: its height along the second axis times the flakes' second length into the sides
//! (and times a constant into the second pair), its width along the first times the first length
//! (likewise); the texture places from the pong's constants; its place (along, across) on the frame
//! into the corners; unless the first corner's depth is below the nearest depth: projected, depth
//! times the depth scale, colour -1, `scene::draw_fan`.
//!
//! The x87 runs are plain Rust on the x87 model (`math::x87_float`).

use crate::effects::pong_store::{Pong, PongState};
use crate::effects::tuning_store::MarksFloats;
use crate::effects::turn_point::{corner_in_frame, project_into_vertices};
use crate::effects::windscreen_flakes_store::WindscreenFlakes;
use crate::math::x87;

/// The sides, from the four values; the place's two values (left untouched) popped after.
fn sides(
    pong: &Pong,
    fl: &WindscreenFlakes,
    v: &[[u8; 10]; 4],
    effects: &crate::effects::owner::Effects,
) {
    sides_x87(
        v,
        &mut pong.state.borrow_mut(),
        &effects.setup.floats,
        &mut fl.tables.borrow_mut(),
    );
}

/// The corners, from the place.
fn corners(pong: &Pong, fl: &WindscreenFlakes, v: &[[u8; 10]; 4]) {
    corners_x87(v, &pong.state.borrow(), &mut fl.tables.borrow_mut());
}

/// The corners projected, and their depth.
fn projected(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    fl: &WindscreenFlakes,
) {
    projected_x87(front, buffer, &mut fl.tables.borrow_mut());
}

pub(super) fn draw_pong_box(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    pong: &Pong,
    fl: &WindscreenFlakes,
    v: [[u8; 10]; 4],
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) {
    sides(pong, fl, &v, effects);
    let [pa, pb, pc, pd] = pong.rules.box_places;
    for (n, (u, w)) in [(pa, pb), (pc, pb), (pc, pd), (pa, pd)]
        .into_iter()
        .enumerate()
    {
        buffer.write()[n].u = u;
        buffer.write()[n].v = w;
    }
    corners(pong, fl, &v);
    if x87::compare_status(fl.tables.borrow().corners[0][2], pong.rules.near) == x87::C0 {
        return;
    }
    projected(scene.scratch.front_end_polygon(), buffer, fl);
    for item in buffer.write().iter_mut().take(4) {
        item.colour = 0xFFFF_FFFFu32;
    }
    crate::effects::clip_quad::draw_fan(buffer, scene);
}

use crate::effects::windscreen_flakes_store::WindscreenFlakeTables;
use crate::math::x87_float as bh;

/// `sides`'s arithmetic as plain Rust on the x87 model, in the same order: the second axis
/// scaled by the box's height and the second length, the first by the width and the first length
/// (the first three sides of each pair), and each of those times the half (the last three).
fn sides_x87(
    v: &[[u8; 10]; 4],
    p: &mut PongState,
    f: &MarksFloats,
    sq: &mut WindscreenFlakeTables,
) {
    let width = bh::from_f80(v[1]);
    let height = bh::from_f80(v[0]);
    for k in 0..3 {
        let up = bh::ld(sq.axes[1][k]) * height * bh::ld(sq.lengths[1]);
        p.box_sides[3 + k] = bh::stf(up);
        p.box_sides[9 + k] = bh::stf(up * bh::ld(f.half));
        let across = bh::ld(sq.axes[0][k]) * width * bh::ld(sq.lengths[0]);
        p.box_sides[k] = bh::stf(across);
        p.box_sides[6 + k] = bh::stf(across * bh::ld(f.half));
    }
}

/// `corners`'s arithmetic as plain Rust on the x87 model, in the same order: the first corner
/// from the place along the axes, the others from it by the sides (each step kept at full width,
/// not stored between).
fn corners_x87(v: &[[u8; 10]; 4], p: &PongState, sq: &mut WindscreenFlakeTables) {
    sq.corners[0] = corner_in_frame(sq, bh::from_f80(v[3]), bh::from_f80(v[2]));
    for k in 0..3 {
        let first = bh::ld(sq.corners[0][k]);
        let second = first + bh::ld(p.box_sides[3 + k]);
        sq.corners[1][k] = bh::stf(second);
        let third = second + bh::ld(p.box_sides[k]);
        sq.corners[2][k] = bh::stf(third);
        sq.corners[3][k] = bh::stf(third - bh::ld(p.box_sides[3 + k]));
    }
}

/// `projected`'s arithmetic as plain Rust on the x87 model, in the same order: each corner's
/// place on the screen and its depth times the inverse scale into the four vertices.
fn projected_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    sq: &mut WindscreenFlakeTables,
) {
    let inverse = bh::ld(sq.inverse);
    project_into_vertices(
        &front.window.borrow(),
        &sq.corners,
        &mut *buffer.write(),
        |depth| depth * inverse,
    );
}

#[cfg(test)]
mod tests;
