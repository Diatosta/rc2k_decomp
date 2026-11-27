//! What `audio::is_playing`, `rewind_buffer`, `play_buffer` and `stop_buffer` share: a voice's
//! buffer started, stopped and asked after, one COM call each.

use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};

fn buffer(v: &Voice) -> Result<u32, Refused> {
    if v.buffer == 0 {
        return Err(BadInput("a voice without its buffer").into());
    }
    Ok(v.buffer)
}

/// A play that failed goes to the program's log: the sound it was for stays silent.
pub(super) fn log_failed_play(what: &str, result: i32) {
    crate::program_log::log(&format!(
        "audio: playing {what} failed (result {:#x})",
        result as u32
    ));
}

/// Whether the voice's buffer plays.
pub(super) fn is_playing(v: &Voice) -> Result<bool, Refused> {
    let b = buffer(v)?;
    Ok(crate::platform::sound::is_playing(b))
}

/// `SetCurrentPosition` with 0.
pub(super) fn rewind_buffer(v: &Voice) -> Result<i32, Refused> {
    let b = buffer(v)?;
    Ok(crate::platform::sound::set_current_position(b, 0))
}

/// `Play` with 0, 0 and the looping flag for a looping voice (kind 1). A failure is logged.
/// Returns the result code and whether it failed.
pub fn play_buffer(v: &Voice) -> Result<(i32, bool), Refused> {
    let b = buffer(v)?;
    let flags = rc2k_core::audio::buffers::play_flags(v);
    let r = crate::platform::sound::play(b, flags);
    if r != 0 {
        log_failed_play("a voice's buffer", r);
    }
    Ok((r, r != 0))
}

/// `Stop`.
pub(super) fn stop_buffer(v: &Voice) -> Result<i32, Refused> {
    let b = buffer(v)?;
    Ok(crate::platform::sound::stop(b))
}
