//! `effects::draw_windscreen_flake`: one windscreen flake item drawn on the windscreen flakes'
//! frame. The four vertices' texture places from `places` (u a, c, c, a; v b, b, d, d) plus the
//! item's `texture_u` / `texture_v`; its place (the across share times `lengths[0]`, the along
//! share times `lengths[1]`) along the two axes from the frame's place into `corners`; less
//! `half_axes`; the four corners (plus, less the scaled axes) into `corners`; unless the first
//! corner's depth is at or below 4096.0 (a signed compare of the bits): projected (the view scale
//! over each depth, the view's centre), depth (plus the kind float, times `inverse`), colour,
//! `scene::draw_fan`.
//!
//! The x87 runs are plain Rust on the x87 model (`math::x87_float`).

use crate::effects::tuning_store::MarksKindFloats;
use crate::effects::turn_point::{corner_in_frame, project_into_vertices};
use crate::effects::windscreen_flakes_store::WindscreenFlakes;

const FAR_ENOUGH: f32 = 4096.0;

/// The item's texture shift added to the places.
fn shifted_places(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    item: &WindscreenFlakeItem,
) {
    shifted_places_x87(buffer, item);
}

/// The corners, from the two values on the x87 stack.
fn corners(fl: &WindscreenFlakes, v: &[[u8; 10]; 2]) {
    corners_x87(v, &mut fl.tables.borrow_mut());
}

/// The corners projected, and their depth.
fn projected(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    fl: &WindscreenFlakes,
    effects: &crate::effects::owner::Effects,
) {
    projected_x87(
        front,
        buffer,
        &effects.setup.kind_floats.borrow(),
        &mut fl.tables.borrow_mut(),
    );
}

/// Draws `item` in `colour`.
pub(super) fn draw_windscreen_flake(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    fl: &WindscreenFlakes,
    item: &WindscreenFlakeItem,
    colour: u32,
    shares: [[u8; 10]; 2],
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) {
    let [a, pb, c, d] = fl.state.borrow().places;
    for (n, (u, v)) in [(a, pb), (c, pb), (c, d), (a, d)].into_iter().enumerate() {
        buffer.write()[n].u = u;
        buffer.write()[n].v = v;
    }
    shifted_places(buffer, item);
    corners(fl, &shares);
    if crate::math::x87::bits_at_or_below(fl.tables.borrow().corners[0][2], FAR_ENOUGH) {
        return;
    }
    projected(scene.scratch.front_end_polygon(), buffer, fl, effects);
    for item in buffer.write().iter_mut().take(4) {
        item.colour = colour;
    }
    crate::effects::clip_quad::draw_fan(buffer, scene);
}

use crate::effects::windscreen_flakes_store::{WindscreenFlakeItem, WindscreenFlakeTables};
use crate::math::x87_float as bh;

/// `shifted_places`'s arithmetic as plain Rust on the x87 model, in the same order: the item's
/// texture shift added to each of the four vertices' places.
fn shifted_places_x87(
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    item: &WindscreenFlakeItem,
) {
    let mut vertices = buffer.write();
    for vertex in vertices.iter_mut().take(4) {
        vertex.u = bh::stf(bh::ld(item.texture_u) + bh::ld(vertex.u));
    }
    for vertex in vertices.iter_mut().take(4) {
        vertex.v = bh::stf(bh::ld(item.texture_v) + bh::ld(vertex.v));
    }
}

/// `corners`'s arithmetic as plain Rust on the x87 model, in the same order: the first corner
/// from the place along the axes less the half axes, the others from it by the scaled axes (each
/// step kept at full width, not stored between).
fn corners_x87(v: &[[u8; 10]; 2], sq: &mut WindscreenFlakeTables) {
    sq.corners[0] = corner_in_frame(sq, bh::from_f80(v[1]), bh::from_f80(v[0]));
    for k in 0..3 {
        let first =
            bh::ld(sq.corners[0][k]) - bh::ld(sq.half_axes[0][k]) - bh::ld(sq.half_axes[1][k]);
        sq.corners[0][k] = bh::stf(first);
        let second = first + bh::ld(sq.scaled_by_radius[1][k]);
        sq.corners[1][k] = bh::stf(second);
        let third = second + bh::ld(sq.scaled_by_radius[0][k]);
        sq.corners[2][k] = bh::stf(third);
        sq.corners[3][k] = bh::stf(third - bh::ld(sq.scaled_by_radius[1][k]));
    }
}

/// `projected`'s arithmetic as plain Rust on the x87 model, in the same order: each corner's
/// place on the screen and its depth (plus the kind float, times the inverse scale) into the four
/// vertices.
fn projected_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    k: &MarksKindFloats,
    sq: &mut WindscreenFlakeTables,
) {
    let (kind_float, inverse) = (bh::ld(k.kind_float), bh::ld(sq.inverse));
    project_into_vertices(
        &front.window.borrow(),
        &sq.corners,
        &mut *buffer.write(),
        |depth| (depth + kind_float) * inverse,
    );
}

#[cfg(test)]
mod tests;
