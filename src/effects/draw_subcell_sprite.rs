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
use crate::effects::ring_store::RingWork;
use crate::errors::{BadInput, Refused};
use crate::scene::fog_at::fog_at;

/// The sub-cell places in the surface's table. The bursts, the only entries drawn this way,
/// number theirs below 0x3F7.
const SUBCELLS: u32 = 0x400;

/// The place turned by the view.
fn turn(
    view_matrix: &crate::scene::matrix::Matrix,
    ring: &Ring,
    p: &[[u8; 10]; 3],
    effects: &crate::effects::owner::Effects,
) {
    turn_x87(
        view_matrix,
        p,
        &mut ring.work.borrow_mut(),
        &mut effects.frame.draw_work.borrow_mut(),
    );
}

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
    turn(&view.view_matrix, ring, &place, effects);
    if crate::math::x87::bits_at_or_below(
        effects.frame.draw_work.borrow().turned[2],
        effects.frame.draw_work.borrow().near,
    ) {
        return Ok(());
    }
    let fogged = fog_at(view.fog, ring.work.borrow().whole)?;
    let colour = crate::effects::ring_entries::entry(ring, entry)?.car_tag | 0xFF00_0000;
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
use crate::math::x87_float::ld;

/// `turn`'s arithmetic as plain Rust on the x87 model, in the same order.
fn turn_x87(
    view_matrix: &crate::scene::matrix::Matrix,
    p: &[[u8; 10]; 3],
    w: &mut RingWork,
    dw: &mut DrawWork,
) {
    let t0 = bh::from_f80(p[2]);
    let t1 = bh::from_f80(p[1]);
    let t2 = bh::from_f80(p[0]);
    let t3 = bh::ld(view_matrix[0]);
    let t4 = t3 * t2;
    let t5 = bh::ld(view_matrix[4]);
    let t6 = t5 * t1;
    let t7 = bh::ld(view_matrix[8]);
    let t8 = t7 * t0;
    let t9 = t6 + t8;
    let t10 = t4 + t9;
    let t11 = t10 + bh::ld(view_matrix[12]);
    let t12 = bh::ld(view_matrix[1]);
    let t13 = t12 * t2;
    let t14 = bh::ld(view_matrix[5]);
    let t15 = t14 * t1;
    let t16 = bh::ld(view_matrix[9]);
    let t17 = t16 * t0;
    let t18 = t15 + t17;
    let t19 = t13 + t18;
    let t20 = t19 + bh::ld(view_matrix[13]);
    let t21 = bh::ld(view_matrix[2]);
    let t22 = t2 * t21;
    let t23 = bh::ld(view_matrix[6]);
    let t24 = t1 * t23;
    let t25 = bh::ld(view_matrix[10]);
    let t26 = t0 * t25;
    let t27 = t26 + t24;
    let t28 = t22 + t27;
    let t29 = t28 + bh::ld(view_matrix[14]);
    dw.turned[0] = bh::stf(t11);
    dw.turned[1] = bh::stf(t20);
    w.whole = bh::to_int(t29) as u32;
    dw.turned[2] = bh::stf(t29);
}

/// `square`'s arithmetic as plain Rust on the x87 model, in the same order.
fn square_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    dw: &mut DrawWork,
) {
    let t0 = ld(front.window.borrow().view_scale);
    let t1 = t0 / bh::ld(dw.turned[2]);
    let t2 = bh::ld(dw.turned[2]);
    let t3 = t2 * bh::ld(dw.z_k);
    buffer.write()[0].z = f32::from_bits(bh::st(t3));
    buffer.write()[1].z = f32::from_bits(bh::st(t3));
    buffer.write()[2].z = f32::from_bits(bh::st(t3));
    buffer.write()[3].z = f32::from_bits(bh::st(t3));
    let t4 = bh::ld(dw.half[0]);
    let t5 = t4 * t1;
    dw.half[0] = bh::stf(t5);
    dw.half[1] = bh::stf(t5);
    let t6 = t1 * bh::ld(dw.turned[0]);
    let t7 = t1 * bh::ld(dw.turned[1]);
    let t8 = -t7;
    let t9 = t8 + crate::math::x87_float::ld(front.window.borrow().view_centre[1]);
    let t10 = t9 - bh::ld(dw.half[1]);
    buffer.write()[0].y = f32::from_bits(bh::st(t10));
    let t11 = t9 - bh::ld(dw.half[1]);
    buffer.write()[1].y = f32::from_bits(bh::st(t11));
    let t12 = t9 + bh::ld(dw.half[1]);
    buffer.write()[2].y = f32::from_bits(bh::st(t12));
    let t13 = t9 + bh::ld(dw.half[1]);
    buffer.write()[3].y = f32::from_bits(bh::st(t13));
    let t14 = t6 + crate::math::x87_float::ld(front.window.borrow().view_centre[0]);
    let t15 = t14 - bh::ld(dw.half[0]);
    buffer.write()[0].x = f32::from_bits(bh::st(t15));
    let t16 = t14 + bh::ld(dw.half[0]);
    buffer.write()[1].x = f32::from_bits(bh::st(t16));
    let t17 = t14 + bh::ld(dw.half[0]);
    buffer.write()[2].x = f32::from_bits(bh::st(t17));
    let t18 = t14 - bh::ld(dw.half[0]);
    buffer.write()[3].x = f32::from_bits(bh::st(t18));
}

#[cfg(test)]
mod tests;
