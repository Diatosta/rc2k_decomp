use crate::scene::owner::Scene;
/// Draws the polygon's fan while the draw switch is on.
pub fn draw_fan(
    part: &crate::scene::scratch_store::PartScratch,
    scene: &Scene,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    buffer: &crate::draw_calls::fans::vertices_store::PolygonVertices,
) {
    if scene.objects.tables.borrow().d3d_drawing_on == 0 {
        return;
    }
    crate::draw_calls::fans::draw_fan::draw_fan(part, poly, buffer);
}
