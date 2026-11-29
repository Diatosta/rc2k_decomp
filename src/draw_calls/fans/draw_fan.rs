//! `draw_calls::fans::draw_fan`: draws the polygon in the vertex buffer, clipped by the device: a triangle fan
//! of transformed and lit vertices, with no flags. The polygon vertex buffer is the drawing part's
//! (`scene::scratch_store::PartScratch`), the number of vertices the polygon's vertex count. The fan is
//! only noted (`draw_calls::fans::recorder`) and the rasteriser draws it (`draw_calls::fans::note_fan::draw_fan`, held
//! to the screen); the result is 0.

use crate::draw_calls::fans::draw_fan_unclipped::with_polygon;

/// Draws the polygon's fan.
pub fn draw_fan(
    part: &crate::scene::scratch_store::PartScratch,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
) {
    with_polygon(poly, buffer, |vertices| {
        crate::draw_calls::fans::note_fan::draw_fan(part, vertices);
    });
}
