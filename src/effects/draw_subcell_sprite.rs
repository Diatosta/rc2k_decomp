//! `effects::draw_subcell_sprite`: a ring entry's square sprite from a subcell: the place
//! (x, y, z) turned by the view matrix into the draw work's place (the depth also whole in
//! the ring's `whole`); unless the depth is at or below the nearest depth (a signed compare
//! of the bits): the four vertices' specular `scene::fog_at` of the depth, colour the
//! entry's car tag | 0xFF000000, texture places from the subcell's entry in the subcell
//! places, depth times the depth scale; half the side (the size's bits as a float, times
//! the view scale / depth); the corners about the projected place; `effects::clip_quad`,
//! and unless all is outside `scene::draw_fan` and the polygon's vertex count 4.
//!
//! The x87 blocks are plain Rust on the x87 model (`math::x87_float`). Refuses, before anything, a
//! subcell past the table's 0x400, a null entry, and the fog's and the clip's refusals.

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::effects::mask_store::Masks;
use crate::effects::ring_store::Ring;
use crate::effects::turn_place::turn_place;
use crate::effects::turn_point::on_screen;
use crate::errors::{BadInput, Refused};
use crate::scene::fog_at::fog_at;

/// The sub-cell places in the surface's table. The bursts, the only entries drawn this way,
/// number theirs below 0x3F7.
const SUBCELLS: u32 = 0x400;

/// The square about the projected place.
fn square(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    effects: &crate::effects::owner::Effects,
) {
    square_x87(front, buffer, &mut effects.frame.draw_work.borrow_mut());
}

/// `subcell` is the subcell's number, `size` a float's bits, `entry` the ring entry.
#[allow(
    clippy::too_many_arguments,
    reason = "the original's registers, the effects' groups and the owners"
)]
pub(super) fn draw_subcell_sprite(
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    subcell: u32,
    size: u32,
    entry: u32,
    place: [[u8; 10]; 3],
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<(), Refused> {
    if subcell >= SUBCELLS {
        return Err(BadInput("a mark subcell past g_marksSubcellPlaces").into());
    }
    if entry == 0 {
        return Err(BadInput("a null ring entry").into());
    }
    fog_at(view.fog, 0)?;
    if effects.setup.settings.is_set.get() == 0 {
        return Err(BadInput("no marks settings").into());
    }
    turn_place(&view.view_matrix, ring, &place, effects);
    if crate::math::x87::bits_at_or_below(
        effects.frame.draw_work.borrow().turned[2],
        effects.frame.draw_work.borrow().near,
    ) {
        return Ok(());
    }
    let fogged = fog_at(view.fog, ring.work.borrow().whole)?;
    let colour = crate::effects::ring_entries::get(ring, entry, |en| en.car_tag)? | 0xFF00_0000;
    for item in buffer.write().iter_mut().take(4) {
        item.specular = fogged;
        item.colour = colour;
    }
    effects.frame.draw_work.borrow_mut().half[0] = f32::from_bits(size);
    let at = subcell << 4;
    let place = |n: usize| {
        f32::from_bits(
            masks
                .surface
                .borrow()
                .places
                .get_u32(0x400 + at as usize + 4 * n),
        )
    };
    let [u0, v0, u1, v1] = [place(0), place(1), place(2), place(3)];
    for (n, (u, v)) in [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]
        .into_iter()
        .enumerate()
    {
        buffer.write()[n].u = u;
        buffer.write()[n].v = v;
    }
    square(scene.scratch.front_end_polygon(), buffer, effects);
    if clip_quad(buffer, scene, effects)? {
        return Ok(());
    }
    draw_fan(buffer, scene);
    scene
        .scratch
        .front_end_polygon()
        .scalars
        .borrow_mut()
        .polygon_vertex_count = 4;
    Ok(())
}

use crate::effects::frame_state_store::DrawWork;
use crate::math::x87_float as bh;

/// `square`'s arithmetic as plain Rust on the x87 model, in the same order: the turned place
/// projected, the half side scaled by the depth, and the four vertices' corners about the place.
fn square_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    dw: &mut DrawWork,
) {
    let [x, y, depth] = dw.turned.map(bh::ld);
    let screen = on_screen(&front.window.borrow(), x, y, depth);
    let mut vertices = buffer.write();
    let z = bh::stf(depth * bh::ld(dw.z_k));
    for vertex in vertices.iter_mut().take(4) {
        vertex.z = z;
    }
    let half = bh::stf(bh::ld(dw.half[0]) * screen.scale);
    dw.half = [half; 2];
    let half = bh::ld(half);
    let (left, right) = (screen.x - half, screen.x + half);
    let (above, below) = (screen.y - half, screen.y + half);
    for (vertex, (x, y)) in
        vertices
            .iter_mut()
            .zip([(left, above), (right, above), (right, below), (left, below)])
    {
        vertex.x = bh::stf(x);
        vertex.y = bh::stf(y);
    }
}

#[cfg(test)]
mod tests;
