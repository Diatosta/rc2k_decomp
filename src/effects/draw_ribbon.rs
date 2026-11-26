//! `effects::draw_ribbon`: a ribbon piece between two places already in the view's frame: half the
//! width (the width shifted right once, whole) kept, the four vertices' colour (alpha << 24) |
//! colour and texture places from the cell's entry in the cell places table; unless either depth is
//! at or below the nearest depth (a signed compare of the bits): both projected (each with its own
//! scale), the way between them made one long and turned a quarter, the sides that times the half
//! width and each scale, the four corners, the depths times the depth scale; `effects::clip_quad`,
//! and unless all is outside `scene::draw_fan` and the polygon's vertex count 4.
//!
//! The x87 block is plain Rust on the x87 model (`math::x87_float`). Refuses, before anything, a
//! cell past 0x40 and null marks settings (the clip's refusal).

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::effects::mask_store::Masks;
use crate::errors::{BadInput, Refused};
use crate::math::x87;

const CELLS: u32 = 0x41;

/// The two places projected and the ribbon's corners.
fn ribbon(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    effects: &crate::effects::owner::Effects,
) {
    let frame = &effects.frame;
    ribbon_x87(
        front,
        buffer,
        &mut frame.draw_work.borrow_mut(),
        &mut frame.view_vars.borrow_mut(),
    );
}

/// Draws a ribbon piece of `colour` and `alpha` and `width`, with the texture places of
/// `cell`.
#[allow(
    clippy::too_many_arguments,
    reason = "the effects' groups, the owners and the vertex buffer"
)]
pub(super) fn draw_ribbon(
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    masks: &Masks,
    cell: u32,
    alpha: u32,
    width: u32,
    colour: u32,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    if cell >= CELLS {
        return Err(BadInput("a mark cell past g_marksCellPlaces").into());
    }
    {
        if effects.setup.settings.is_set.get() == 0 {
            return Err(BadInput("no marks settings").into());
        }
        // A whole number in the float cell.
        effects.frame.draw_work.borrow_mut().half[0] = f32::from_bits(width >> 1);
        let colour = (alpha << 24) | colour;
        for item in buffer.write().iter_mut().take(4) {
            item.colour = colour;
        }
        let at = cell << 4;
        let place =
            |n: usize| f32::from_bits(masks.surface.borrow().places.get_u32(at as usize + 4 * n));
        let [u0, v0, u1, v1] = [place(0), place(1), place(2), place(3)];
        for (n, (u, v)) in [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]
            .into_iter()
            .enumerate()
        {
            buffer.write()[n].u = u;
            buffer.write()[n].v = v;
        }
        for depth in [
            effects.frame.draw_work.borrow().turned[2],
            effects.frame.draw_work.borrow().second[2],
        ] {
            if x87::bits_at_or_below(depth, effects.frame.draw_work.borrow().near) {
                return Ok(());
            }
        }
        ribbon(scene.scratch.front_end_polygon(), buffer, effects);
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
    }
    Ok(())
}

use crate::effects::frame_state_store::{DrawWork, ViewVars};
use crate::effects::turn_point::on_screen;
use crate::math::x87_float as bh;

/// `ribbon`'s arithmetic as plain Rust on the x87 model, in the same order.
fn ribbon_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    dw: &mut DrawWork,
    vv: &mut ViewVars,
) {
    let window = *front.window.borrow();
    let first = on_screen(
        &window,
        bh::ld(dw.turned[0]),
        bh::ld(dw.turned[1]),
        bh::ld(dw.turned[2]),
    );
    dw.turned[1] = bh::stf(first.y);
    dw.turned[0] = bh::stf(first.x);
    dw.ends_scale[0] = bh::stf(first.scale);
    let second = on_screen(
        &window,
        bh::ld(dw.second[0]),
        bh::ld(dw.second[1]),
        bh::ld(dw.second[2]),
    );
    dw.second[1] = bh::stf(second.y);
    dw.second[0] = bh::stf(second.x);
    dw.ends_scale[1] = bh::stf(second.scale);
    let way_x = bh::ld(dw.second[0]) - bh::ld(dw.turned[0]);
    vv.ribbon_way[0] = bh::stf(way_x);
    let way_y = bh::ld(dw.second[1]) - bh::ld(dw.turned[1]);
    vv.ribbon_way[1] = bh::stf(way_y);
    let way_x = bh::ld(vv.ribbon_way[0]);
    let way_x_squared = way_x * way_x;
    let way_y = bh::ld(vv.ribbon_way[1]);
    let way_y_squared = way_y * way_y;
    let inverse_length = bh::ONE / (way_x_squared + way_y_squared).sqrt();
    let way_x = bh::ld(vv.ribbon_way[0]);
    let way_y = bh::ld(vv.ribbon_way[1]);
    let side_x = way_y * inverse_length;
    vv.ribbon_way[0] = bh::stf(side_x);
    let side_y = -(inverse_length * way_x);
    vv.ribbon_way[1] = bh::stf(side_y);
    let half_width = bh::int(dw.half[0].to_bits() as i32);
    let [first_sides, second_sides] = [0, 1].map(|end| {
        let scale = bh::ld(dw.ends_scale[end]);
        [0, 1].map(|axis| bh::stf(bh::ld(vv.ribbon_way[axis]) * half_width * scale))
    });
    vv.first_end_half_width = first_sides;
    vv.second_end_half_width = second_sides;
    let first_x = bh::ld(dw.turned[0]);
    let first_y = bh::ld(dw.turned[1]);
    let second_x = bh::ld(dw.second[0]);
    let second_y = bh::ld(dw.second[1]);
    buffer.write()[0].x = bh::stf(first_x - bh::ld(vv.first_end_half_width[0]));
    buffer.write()[0].y = bh::stf(first_y - bh::ld(vv.first_end_half_width[1]));
    buffer.write()[1].x = bh::stf(first_x + bh::ld(vv.first_end_half_width[0]));
    buffer.write()[1].y = bh::stf(first_y + bh::ld(vv.first_end_half_width[1]));
    buffer.write()[2].x = bh::stf(second_x + bh::ld(vv.second_end_half_width[0]));
    buffer.write()[2].y = bh::stf(second_y + bh::ld(vv.second_end_half_width[1]));
    buffer.write()[3].x = bh::stf(second_x - bh::ld(vv.second_end_half_width[0]));
    buffer.write()[3].y = bh::stf(second_y - bh::ld(vv.second_end_half_width[1]));
    let first_depth = bh::ld(dw.turned[2]) * bh::ld(dw.z_k);
    buffer.write()[0].z = bh::stf(first_depth);
    buffer.write()[1].z = bh::stf(first_depth);
    let second_depth = bh::ld(dw.second[2]) * bh::ld(dw.z_k);
    buffer.write()[2].z = bh::stf(second_depth);
    buffer.write()[3].z = bh::stf(second_depth);
}

#[cfg(test)]
mod tests;
