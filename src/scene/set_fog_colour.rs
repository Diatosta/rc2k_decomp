//! `scene::set_fog_colour`: the fog's colour: kept as the fade start and given to Direct3D (render
//! state 0x22 = the colour with its top byte set, through `draw_calls::states::set_render_state`).

// Logic: `rc2k_core::scene::render_states::fog_colour`
pub fn set_fog_colour(
    colour: u32,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    part: &crate::scene::scratch_store::PartScratch,
) {
    poly.scalars.borrow_mut().fade_from = colour;
    let s = rc2k_core::scene::render_states::fog_colour(colour);
    crate::draw_calls::states::set_render_state::set_render_state(part, s.value, s.state);
}
