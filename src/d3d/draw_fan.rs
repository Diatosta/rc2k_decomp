//! `d3d::draw_fan`: draws the polygon in the vertex buffer, clipped by the device: a triangle fan
//! of transformed and lit vertices, with no flags. The polygon vertex buffer is the drawing part's
//! (`scene::scratch_store::PartScratch`), the number of vertices the polygon's vertex count. The fan is
//! only noted (`d3d::recorder`) and the rasteriser draws it (`d3d::device::draw_fan`, held
//! to the screen); the result is 0.

use crate::d3d::draw_fan_unclipped::with_polygon;

/// Draws the polygon's fan.
pub fn draw_fan(
    part: &crate::scene::scratch_store::PartScratch,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::d3d::vertices_store::PolygonVertices,
) {
    with_polygon(poly, buffer, |vertices| {
        crate::d3d::device::draw_fan(part, vertices);
    });
}
