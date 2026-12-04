//! `draw_calls::states::set_render_state`: sets one of Direct3D's render states, if it is not set to that
//! already. Takes the value and the state. The value last set is kept per state; only a new one
//! is stored. 38 callers, and `scene::set_render_state` (208 callers) is a call of it. The
//! state is only noted (`draw_calls/recorder.rs`); the value is kept and nothing more.

/// The states the game uses are all below this.
const STATES: u32 = 0x40;

/// Render state `state` set to `value` in drawing part `part`'s cache.
pub fn set_render_state(part: &crate::scene::scratch_store::PartScratch, value: u32, state: u32) {
    if state < STATES {
        // Noted for the drawing threads' runs whether or not it changes (`run_states`).
        crate::draw_calls::states::run_states::note_set(part, state as usize);
        if crate::draw_calls::states::render_cache::kept(part, state as usize) != value {
            crate::draw_calls::states::render_cache::set_kept(part, state as usize, value);
            crate::draw_calls::fans::noted::forget_states(part);
        }
    }
}
