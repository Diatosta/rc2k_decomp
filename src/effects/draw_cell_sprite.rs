//! `effects::draw_cell_sprite`: a ring entry's sprite: the place (x, y, z) turned by the view
//! matrix into the draw work's place (the depth also whole in the ring's `whole`); unless the depth
//! is at or below the nearest depth (a signed compare of the bits): the four vertices' specular
//! `scene::fog_at` of the depth, colour (the alpha's top byte | the entry's car tag), texture
//! places from the cell's entry in the cell places, depth times the depth scale; half the side (the
//! size times the view scale / depth, and that times the cell's corner slope) turned by the sine
//! and cosine tables at the angle; the corners about the projected place; `effects::clip_quad`, and
//! unless all is outside `scene::draw_fan` and the polygon's vertex count 4.
//!
//! The x87 blocks are plain Rust on the x87 model (`math::x87_float`). Refuses, before anything, a
//! cell past 0x40, an angle of 0x1000 or more, a null entry, and the fog's and the clip's refusals.

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::effects::mask_store::Masks;
use crate::effects::ring_store::Ring;
use crate::effects::turn_place::turn_place;
use crate::effects::turn_point::on_screen;
use crate::errors::{BadInput, Refused};
use crate::scene::fog_at::fog_at;

const CELLS: u32 = 0x41;
const ANGLES: u32 = 0x1000;

/// The square, turned, about the projected place. Gives a value kept in the draw work's
/// `DrawWork.sprite_half[1]` cell between its two stores.
fn square(
    front: &crate::scene::polygon_work_store::PolygonWork,
    engine_tables: crate::math::engine_tables::EngineTablesRef,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    k: u32,
    angle: u32,
    effects: &crate::effects::owner::Effects,
) -> u32 {
    square_x87(
        front,
        engine_tables,
        buffer,
        k as usize,
        angle as usize,
        &mut effects.frame.draw_work.borrow_mut(),
        &effects.blocks.corner_slopes.borrow(),
    )
}

/// `cell` is the cell's number, `angle` the turn, `alpha` the colour's top byte, `size` the
/// side, `entry` the ring entry.
#[allow(
    clippy::too_many_arguments,
    reason = "the original's five registers and the cell places, and now the two owners"
)]
pub(super) fn draw_cell_sprite(
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    masks: &Masks,
    ring: &Ring,
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
    cell: u32,
    angle: u32,
    alpha: u32,
    size: u32,
    entry: u32,
    place: [[u8; 10]; 3],
    view: crate::effects::run_frame::EffectsView<'_>,
) -> Result<(), Refused> {
    if cell >= CELLS {
        return Err(BadInput("a mark cell past g_marksCellPlaces").into());
    }
    if angle >= ANGLES {
        return Err(BadInput("an angle past the sine tables").into());
    }
    if entry == 0 {
        return Err(BadInput("a null ring entry").into());
    }
    // The fog's and the clip's refusals, before anything.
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
    let colour =
        (alpha & 0xFF00_0000) | crate::effects::ring_entries::get(ring, entry, |en| en.car_tag)?;
    for item in buffer.write().iter_mut().take(4) {
        item.specular = fogged;
        item.colour = colour;
    }
    effects.frame.draw_work.borrow_mut().sprite_half[0] = size;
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
    square(
        scene.scratch.front_end_polygon(),
        view.engine_tables,
        buffer,
        at,
        angle,
        effects,
    );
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

use crate::effects::blocks_store::CornerSlopes;
use crate::effects::frame_state_store::DrawWork;
use crate::math::engine_tables::{cosine, sine};
use crate::math::x87_float as bh;

/// The float at byte `k` of the slope records, whatever field of a record it falls on.
fn slope_at(cs: &CornerSlopes, k: usize) -> f32 {
    let record = &cs.slopes[k / 0x24];
    match (k % 0x24) / 4 {
        0 => record.slope,
        n => record.values[n - 1],
    }
}

/// A half side `(x, y)` turned by an angle's sine and cosine, as the bits of floats.
fn turned_half(x: bh::X, y: bh::X, sine: bh::X, cosine: bh::X) -> [u32; 2] {
    [
        bh::st(y * cosine + x * sine),
        bh::st(-y * sine + x * cosine),
    ]
}

/// `square`'s arithmetic as plain Rust on the x87 model, in the same order. `k` is the
/// cell's offset in the cell table (16 bytes a cell), which is also added to the corner
/// slopes table (records of 0x24: the float at that byte is read, whatever field it falls
/// on; a slip kept as is), so that read goes through `slope_at`. `angle` is the sine
/// table's cell (the cosine is the cell 0x400 on).
fn square_x87(
    front: &crate::scene::polygon_work_store::PolygonWork,
    engine_tables: crate::math::engine_tables::EngineTablesRef,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    k: usize,
    angle: usize,
    dw: &mut DrawWork,
    cs: &CornerSlopes,
) -> u32 {
    let [x, y, depth] = dw.turned.map(bh::ld);
    let screen = on_screen(&front.window.borrow(), x, y, depth);
    let mut vertices = buffer.write();
    let z = bh::stf(depth * bh::ld(dw.z_k));
    for vertex in vertices.iter_mut().take(4) {
        vertex.z = z;
    }
    // The half side, then the half side times the cell's slope; the second pair is the first
    // turned a quarter (the first's x negated, the second's y kept).
    let side = bh::int(dw.sprite_half[0] as i32) * screen.scale;
    dw.sprite_half[0] = bh::st(side);
    dw.sprite_half[1] = bh::st(side * bh::ld(slope_at(cs, k)));
    let slope_side = dw.sprite_half[1];
    dw.sprite_half[3] = dw.sprite_half[0] ^ 0x8000_0000;
    dw.sprite_half[2] = slope_side;
    let sin = bh::ld(sine(engine_tables, angle));
    let cos = bh::ld(cosine(engine_tables, angle));
    let first = turned_half(
        bh::ld(dw.sprite_half[0]),
        bh::ld(dw.sprite_half[1]),
        sin,
        cos,
    );
    let second = turned_half(
        bh::ld(dw.sprite_half[2]),
        bh::ld(dw.sprite_half[3]),
        sin,
        cos,
    );
    dw.sprite_half = [first[0], first[1], second[0], second[1]];
    let [first_x, first_y, second_x, second_y] = dw.sprite_half.map(bh::ld);
    let (left, right) = (screen.x - first_x, screen.x + first_x);
    let (left_second, right_second) = (screen.x - second_x, screen.x + second_x);
    let (above, below) = (screen.y - first_y, screen.y + first_y);
    let (above_second, below_second) = (screen.y - second_y, screen.y + second_y);
    for (vertex, (x, y)) in vertices.iter_mut().zip([
        (left, above),
        (left_second, above_second),
        (right, below),
        (right_second, below_second),
    ]) {
        vertex.x = bh::stf(x);
        vertex.y = bh::stf(y);
    }
    slope_side
}

#[cfg(test)]
mod tests;
