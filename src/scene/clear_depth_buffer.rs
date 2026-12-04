//! `scene::clear_depth_buffer`: clears the depth buffer over the whole screen.
//!
//! Only with `ObjectTables.d3d_drawing_on` not 0: the rectangle `SceneDraw.cleared_rectangle` = 0,
//! 0, the screen's width and height, and `draw_calls::states::scene_layer::clear_viewport` (the viewport's depth-buffer clear
//! over that one rectangle).

// ---- game data ----

/// The depth buffer cleared over the whole screen (`draw_calls::states::scene_layer::clear_viewport`), unless there
/// is no 3D.
pub fn clear_depth_buffer(
    scene: &crate::scene::owner::Scene,
    system: &crate::system::owner::System,
    part: &crate::scene::scratch_store::PartScratch,
    polygons: &crate::scene::polygon_work_store::PolygonWork,
) {
    let session = &system.session;
    if scene.objects.tables.borrow().d3d_drawing_on == 0 {
        return;
    }
    let (width, height): (u32, u32) = (
        session.screen.copied().width,
        session.screen.copied().height,
    );
    let own = [0, 0, width, height];
    polygons.scalars.borrow_mut().cleared_rectangle = own;
    crate::draw_calls::states::scene_layer::clear_viewport(part, own);
}
