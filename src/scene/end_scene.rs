//! `scene::end_scene`: the 3D part of a frame ends: a call of `draw_calls::states::scene_layer::end_layer` (Direct3D's
//! EndScene) and nothing more.

/// The 3D part of a frame ended: true when a scene was open.
pub fn end_scene(draw_calls: &crate::draw_calls::owner::DrawCalls) -> bool {
    crate::draw_calls::states::scene_layer::end_layer(draw_calls)
}
