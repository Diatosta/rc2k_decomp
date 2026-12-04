//! `effects::draw_flare_part`: one part of the lens flare drawn as a screen square. Its centre (x,
//! y) rounded into the polygon vertex buffer's fifth vertex; the four vertices'
//! colour (alpha << 24) | colour; their texture places from the mark corner (its words times
//! `uv_k`: 0/2, 4/6, 0xC/0xE, 8/0xA); the side: the size (`half`) by the size times the corner's
//! height over its width (the words' differences, 16-bit, made positive), times two constants into
//! `sides`; the corners (0, side) less those, turned by the sine and cosine tables at (angle >> 20)
//! about the centre; depth `near` (as a float) times `z_k`; `cleared` plus 1; `effects::clip_quad`,
//! and unless all is outside `scene::draw_fan`.
//!
//! Refuses a corner past the mark corners table (0x100 or more) and null marks settings
//! (`clip_quad`'s refusal), before anything.

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::errors::{BadInput, Refused};
use crate::math::matrix3::rounded_value;
use crate::math::x87;

const CORNERS: u32 = 0x100;
/// Each vertex's texture place: the corner entry's word offsets (u, v).
const UV_WORDS: [(u32, u32); 4] = [(0, 2), (4, 6), (0xC, 0xE), (8, 0xA)];

/// A 16-bit difference made positive, the high half 0.
fn abs16(a: u32, b: u32) -> u32 {
    let d = (a as u16).wrapping_sub(b as u16);
    (if (d as i16) < 0 { d.wrapping_neg() } else { d }) as u32
}

/// `corner` is the mark corner's number, `angle` the turn (<< 20), `alpha` and `colour` the
/// vertices' colour, `size` the side, `centre` the square's centre (x, y).
#[allow(
    clippy::too_many_arguments,
    reason = "the original's registers, the effects' groups and the owners"
)]
pub fn draw_flare_part(
    engine_tables: crate::math::engine_tables::EngineTablesRef,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
    corner: u32,
    angle: u32,
    alpha: u32,
    size: u32,
    colour: u32,
    centre: [[u8; 10]; 2],
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    if corner >= CORNERS {
        return Err(BadInput("a flare corner past g_marksCorners").into());
    }
    {
        if !effects.setup.settings.is_set.get() {
            return Err(BadInput("no marks settings").into());
        }
        let scales = effects.frame.flare_scales.borrow().scale;
        for (n, scale) in scales.into_iter().enumerate() {
            let side = x87::loaded(scale);
            effects.frame.draw_work.borrow_mut().sides[n] = side;
        }
        let colour = (alpha << 24) | colour;
        for item in buffer.write().iter_mut().take(4) {
            item.colour = colour;
        }
        let entry = &effects.blocks.corners.corners[corner as usize];
        let word = |off: u32| u32::from(entry.words[off as usize / 2].get());
        let uv_k = effects.frame.draw_work.borrow().uv_k;
        for (n, (u, v)) in UV_WORDS.into_iter().enumerate() {
            let mut vertices = buffer.write();
            let vertex = &mut vertices[n];
            vertex.u = x87::int_times(word(u) as i32, uv_k);
            vertex.v = x87::int_times(word(v) as i32, uv_k);
        }
        let [cx, cy] = centre.map(rounded_value);
        buffer.write()[4].x = cx;
        buffer.write()[4].y = cy;
        let across = abs16(word(4), word(0));
        let along = abs16(word(0xA), word(2));
        let ratio = x87::int_ratio(along as i32, across as i32);
        let width = x87::from_int(size as i32);
        let height = x87::int_times(size as i32, ratio);
        effects.frame.draw_work.borrow_mut().half[0] = width;
        effects.frame.draw_work.borrow_mut().half[1] = height;
        let turn = angle >> 20;
        let sw = x87::mul(width, effects.frame.draw_work.borrow().sides[0]);
        let sh = x87::mul(height, effects.frame.draw_work.borrow().sides[1]);
        effects.frame.draw_work.borrow_mut().sides[0] = sw;
        effects.frame.draw_work.borrow_mut().sides[1] = sh;
        let corners = [
            (x87::sub(0, sw), x87::sub(0, sh)),
            (x87::sub(width, sw), x87::sub(0, sh)),
            (x87::sub(width, sw), x87::sub(height, sh)),
            (x87::sub(0, sw), x87::sub(height, sh)),
        ];
        let sin = crate::math::engine_tables::sine(engine_tables, turn as usize);
        let cos = crate::math::engine_tables::cosine(engine_tables, turn as usize);
        let depth = x87::mul(
            effects.frame.draw_work.borrow().near,
            effects.frame.draw_work.borrow().z_k,
        );
        for (n, (x, y)) in corners.into_iter().enumerate() {
            let mut vertices = buffer.write();
            let vertex = &mut vertices[n];
            let [tx, ty] = x87::turn_about(x, y, sin, cos, cx, cy);
            vertex.x = tx;
            vertex.y = ty;
            vertex.z = depth;
        }
        let cleared = effects.frame.view_vars.borrow().cleared.wrapping_add(1);
        effects.frame.view_vars.borrow_mut().cleared = cleared;
        if clip_quad(buffer, scene, effects)? {
            return Ok(());
        }
        draw_fan(buffer, scene);
    }
    Ok(())
}
