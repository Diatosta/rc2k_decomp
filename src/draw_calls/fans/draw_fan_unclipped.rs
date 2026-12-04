//! `draw_calls::fans::draw_fan_unclipped`: draws the polygon in the vertex buffer: a triangle fan of transformed
//! and lit vertices, not to be clipped, lit or measured. The polygon vertex buffer is the drawing
//! part's (`scene::scratch_store::PartScratch`), the number of vertices the polygon's vertex count. The
//! fan is only noted and the rasteriser draws it (`draw_calls::fans::note_fan::draw_fan`); the result is 0.

use crate::draw_calls::fans::Vertex;
use crate::draw_calls::fans::vertices_store::PolygonVertices;

/// Vertices a polygon holds without the heap: what clipping against the depth and screen edges
/// makes of a face stays under it.
const INLINE_VERTICES: usize = 12;

/// `then` given the polygon as it stands in the buffer (the store's 64 vertices), in the form
/// the drawing layer takes. The vertices are handed to `then` where they are made, not returned:
/// a return would copy them. More vertices than the buffer holds is a count gone wrong: a refusal.
pub fn with_polygon<R>(
    poly: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &PolygonVertices,
    then: impl FnOnce(&[Vertex]) -> R,
) -> R {
    let count = poly.scalars.borrow().polygon_vertex_count as usize;
    let mut wire = smallvec::SmallVec::<[Vertex; INLINE_VERTICES]>::new();
    {
        // The buffer is let go before `then` runs: it may read the buffer itself.
        let vertices = buffer.read();
        if count > vertices.len() {
            crate::program_log::log(&format!(
                "draw_calls::fans::draw_fan_unclipped: a polygon of {count} vertices, the buffer holds {}",
                vertices.len()
            ));
            crate::fatal::raise::end(
                "draw_calls::fans::draw_fan_unclipped",
                crate::errors::BadInput("a polygon of more vertices than its buffer holds"),
            );
        }
        wire.extend(vertices[..count].iter().map(|v| {
            crate::draw_calls::fans::wire_vertex(
                [v.x, v.y, v.z, v.rhw],
                v.colour,
                v.specular,
                [v.u, v.v],
            )
        }));
    }
    then(&wire)
}

/// Draws the polygon's fan.
pub fn draw_fan_unclipped(
    part: &crate::scene::scratch_store::PartScratch,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &PolygonVertices,
) {
    with_polygon(poly, buffer, |vertices| {
        crate::draw_calls::fans::note_fan::draw_fan(part, vertices);
    });
}
