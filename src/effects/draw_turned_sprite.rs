//! `effects::draw_turned_sprite`: a square sprite at a place already in the view's frame (x, y, z,
//! rounded into the draw work's place), turned by the angle. Unless the depth is at or below the
//! nearest depth (a signed compare of the bits): the four vertices' colour | 0xFFFFFF, texture
//! places from the sprite's four (u, v) pairs, depth times the depth scale; half the side (the size
//! times the view scale / depth) and its turned corners (the sine and cosine tables at the angle);
//! the corners around the projected place; `effects::clip_quad` on the polygon vertices, and unless
//! all is outside `scene::draw_fan` and the polygon's vertex count 4.
//!
//! Refuses an angle of 0x1000 or more (the tables' size) and null marks settings (`clip_quad`'s
//! refusal), before anything.

use crate::effects::clip_quad::{clip_quad, draw_fan};
use crate::errors::{BadInput, Refused};
use crate::math::matrix3::rounded_value;
use crate::math::x87;

const ANGLES: u32 = 0x1000;

/// `angle` turns the sprite, `colour` has its low three bytes made 0xFF, `size` is the
/// side, `place` the place (x, y, z), `engine_tables` the sine tables it turns by.
#[allow(
    clippy::too_many_arguments,
    reason = "the original's registers, the sine tables and the owners"
)]
pub fn draw_turned_sprite(
    engine_tables: crate::math::engine_tables::EngineTablesRef,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
    angle: u32,
    colour: u32,
    size: u32,
    place: [[u8; 10]; 3],
    scene: &crate::scene::owner::Scene,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    if angle >= ANGLES {
        return Err(BadInput("an angle past the sine tables").into());
    }
    {
        let place = place.map(rounded_value);
        let near = effects.frame.draw_work.borrow().near;
        // clip_quad's refusal (no settings) before anything is written.
        if !x87::bits_at_or_below(place[2], near) && effects.setup.settings.is_set.get() == 0 {
            return Err(BadInput("no marks settings").into());
        }
        for (n, v) in place.into_iter().enumerate() {
            effects.frame.draw_work.borrow_mut().turned[n] = v;
        }
        if x87::bits_at_or_below(place[2], near) {
            return Ok(());
        }
        let colour = colour | 0xFF_FFFF;
        let k = effects
            .frame
            .draw_work
            .borrow()
            .view_k(scene.scratch.front_end_polygon());
        let sin = crate::math::engine_tables::sine(engine_tables, angle as usize);
        let cos = crate::math::engine_tables::cosine(engine_tables, angle as usize);
        let sq = x87::turned_sprite_floats(place, k, size as i32, sin, cos);
        for n in 0..4 {
            let mut vertices = buffer.write();
            let v = &mut vertices[n];
            v.colour = colour;
            v.u = x87::loaded(SPRITE_UV.uv[2 * n]);
            v.v = x87::loaded(SPRITE_UV.uv[2 * n + 1]);
            v.z = sq[1];
            v.x = sq[10 + n];
            v.y = sq[6 + n];
        }
        // The half sides as floats in the cells that hold whole numbers for the other sprites.
        for (n, v) in sq[2..6].iter().enumerate() {
            effects.frame.draw_work.borrow_mut().sprite_half[n] = v.to_bits();
        }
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

/// The turned sprite's texture places.
struct SpriteUv {
    /// Four (u, v) pairs, one per corner
    pub uv: [f32; 8],
}

/// The turned sprite's first texture places.
static SPRITE_UV: SpriteUv = SpriteUv {
    uv: [0.0, 0.0, 0.9999, 0.0, 0.9999, 0.9999, 0.0, 0.9999],
};
