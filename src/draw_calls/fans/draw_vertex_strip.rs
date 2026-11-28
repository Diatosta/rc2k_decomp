//! `draw_calls::fans::draw_vertex_strip`: draws a triangle strip of the given transformed and lit vertices, not
//! clipped, with no lighting and no extents. The strip is only noted (`draw_calls::fans::recorder`) and the
//! rasteriser draws it (`draw_calls::fans::note_fan::draw_strip`); the result is 0.

use crate::draw_calls::fans::Vertex;
use crate::draw_calls::fans::recorder::{Call, note};
use crate::errors::BadInput;

/// Direct3D takes at most this many vertices in one primitive.
const MOST: u32 = 0x400;

fn vertices(
    at: &[crate::draw_calls::fans::vertices_store::Vertex],
    count: u32,
) -> Result<Vec<Vertex>, BadInput> {
    let count = count.min(MOST) as usize;
    let held = at
        .get(..count)
        .ok_or(BadInput("a vertex strip past its buffer"))?;
    Ok(held
        .iter()
        .map(crate::draw_calls::fans::vertices_store::Vertex::words)
        .collect())
}

/// Draws the strip of `count` vertices at the start of `at`.
pub fn draw_vertex_strip(
    part: &crate::scene::scratch_store::PartScratch,
    at: &[crate::draw_calls::fans::vertices_store::Vertex],
    count: u32,
) -> Result<(), BadInput> {
    let vertices = vertices(at, count)?;
    let swallowed = note(|| Call::Fan(vertices.clone()));
    if !swallowed {
        crate::draw_calls::fans::note_fan::draw_strip(part, &vertices);
    }
    Ok(())
}
