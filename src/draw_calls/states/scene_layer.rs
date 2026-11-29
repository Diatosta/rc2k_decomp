//! The layer's own states at a scene's beginning and end, and the depth buffer's clearing.

use crate::draw_calls::fans::noted::flush;
use crate::draw_calls::texture_store::NO_TEXTURE;

/// The layer's own states at a scene's beginning: (value, state).
const BEGIN_STATES: [(u32, u32); 12] = [
    (1, 0x1F),
    (1, 0x07),
    (1, 0x0E),
    (2, 0x09),
    (4, 0x17),
    (1, 0x0F),
    (0, 0x18),
    (5, 0x19),
    (1, 0x04),
    (2, 0x11),
    (2, 0x12),
    (0, 0x23),
];

/// The layer's states at a scene's beginning, no
/// texture set (in drawing part `part`'s cache). It cannot fail.
pub fn begin_layer(
    draw_calls: &crate::draw_calls::owner::DrawCalls,
    part: &crate::scene::scratch_store::PartScratch,
) {
    draw_calls.settings.get().in_scene.set(true);
    for (value, state) in BEGIN_STATES
        .into_iter()
        .chain([(draw_calls.settings.get().fog_state.get(), 0x1A)])
    {
        crate::draw_calls::states::set_render_state::set_render_state(part, value, state);
    }
    // No texture is the current one, then none is set.
    crate::draw_calls::states::render_cache::set_texture(part, 0xFFFF_FC44u32);
    crate::draw_calls::states::set_texture::set_texture(part, NO_TEXTURE);
}

/// True when a scene was open and is ended.
pub fn end_layer(draw_calls: &crate::draw_calls::owner::DrawCalls) -> bool {
    flush();
    {
        if draw_calls.settings.get().in_scene.get() {
            draw_calls.settings.get().in_scene.set(false);
            return true;
        }
    }
    false
}

/// The depth buffer cleared over the rectangle `own` (left, top, right, bottom), noted in drawing
/// part `part`'s drawing.
pub fn clear_viewport(part: &crate::scene::scratch_store::PartScratch, own: [u32; 4]) {
    let [left, top, right, bottom] = own.map(|v| v as i32);
    let c = |v: i32| v.max(0) as usize;
    crate::draw_calls::fans::noted::note_clear(part, [c(left), c(top), c(right), c(bottom)]);
}
