//! A turn of the game's mixer into the primary buffer: the bytes the play cursor moved since the
//! last turn (at most 40 ms; more are cut and the write cursor put that far ahead) are mixed
//! (`audio::mix_channels`), the buffer locked at the write cursor, filled (`audio::write_mix`) and
//! unlocked. A failing call ends it with failure.

use crate::audio::own::AudioOwn;
use crate::errors::Refused;

/// True for no failure.
pub fn mix(state: &AudioOwn) -> Result<bool, Refused> {
    use crate::platform::sound as ds;
    {
        let primary = state.vars().primary_buffer;
        let old = state.vars().play_cursor;
        match ds::current_position(primary) {
            Ok((play, _)) => state.vars_mut().play_cursor = play,
            Err(_) => return Ok(false),
        }
        use rc2k_core::audio::streams::{cursor_moved, round};
        let size = state.vars().primary_size;
        let Some((bytes, write_at)) =
            cursor_moved(old, state.vars().play_cursor, size, state.vars().mix_most)
        else {
            return Ok(true);
        };
        if let Some(at) = write_at {
            state.vars_mut().write_cursor = at;
        }
        crate::audio::mix_channels::mix_used_channels(state, bytes)?;
        let write_cursor = state.vars().write_cursor;
        match ds::lock(primary, write_cursor, bytes, 0) {
            Ok(parts) => {
                state.vars_mut().locked_parts = parts;
            }
            Err(_) => return Ok(false),
        }
        // Read before the write borrow: the right side's borrow would last the whole statement.
        let cursor = state.vars().write_cursor;
        state.vars_mut().write_cursor = round(bytes.wrapping_add(cursor), size);
        crate::audio::write_mix::write_mix_to_primary(state)?;
        let r = ds::unlock(primary, state.vars().locked_parts);
        if r != 0 {
            return Ok(false);
        }
    }
    Ok(true)
}
