//! A turn of the game's mixer into the primary buffer: the bytes the play cursor moved since the
//! last turn (at most 40 ms; more are cut and the write cursor put that far ahead) are mixed
//! (`audio::mix_channels`), then clipped into the primary buffer at the write cursor
//! (`audio::write_mix`). A turn without a primary buffer, or one the sound output refuses, is
//! left out.

use crate::audio::own::AudioOwn;
use crate::errors::Refused;

pub fn mix(state: &AudioOwn) -> Result<(), Refused> {
    use crate::platform::sound as output;
    use rc2k_core::audio::streams::{cursor_moved, round};
    let Some(primary) = state.vars().primary_buffer else {
        return Ok(());
    };
    let old = state.vars().play_cursor;
    let Ok(play) = output::play_cursor(primary) else {
        return Ok(());
    };
    state.vars_mut().play_cursor = play;
    let size = state.vars().primary_size;
    let Some((bytes, write_at)) = cursor_moved(old, play, size, state.vars().mix_most) else {
        return Ok(());
    };
    if let Some(at) = write_at {
        state.vars_mut().write_cursor = at;
    }
    crate::audio::mix_channels::mix_used_channels(state, bytes)?;
    let write_cursor = state.vars().write_cursor;
    let Ok(ring) = output::ring(primary, write_cursor, bytes) else {
        return Ok(());
    };
    state.vars_mut().write_cursor = round(bytes.wrapping_add(write_cursor), size);
    crate::audio::write_mix::write_mix_to_primary(state, primary, ring)
}
