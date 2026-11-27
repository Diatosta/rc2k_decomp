//! What `audio::is_playing`, `rewind_buffer`, `play_buffer` and `stop_buffer` share: a voice's
//! buffer started, stopped and asked after.

use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};
use crate::platform::sound::{self, Buffer, SoundError};

/// The voice's buffer (a voice asked about its buffer has one).
pub(super) fn buffer(v: &Voice) -> Result<Buffer, Refused> {
    v.buffer
        .ok_or_else(|| BadInput("a voice without its buffer").into())
}

/// A failed sound call goes to the program's log: the sound it was for stays as it was.
pub(super) trait LogFailure {
    fn log_failure(self, what: &str);
}

impl LogFailure for Result<(), SoundError> {
    fn log_failure(self, what: &str) {
        if let Err(error) = self {
            crate::program_log::log(&format!("audio: {what} failed ({error})"));
        }
    }
}

/// Whether the voice's buffer plays.
pub(super) fn is_playing(v: &Voice) -> Result<bool, Refused> {
    Ok(sound::is_playing(buffer(v)?))
}

/// The voice's buffer back at its start.
pub(super) fn rewind_buffer(v: &Voice) -> Result<(), Refused> {
    let b = buffer(v)?;
    sound::set_play_cursor(b, 0).log_failure("rewinding a voice's buffer");
    Ok(())
}

/// The voice's buffer played, looping for a voice of the looping kind.
pub fn play_buffer(v: &Voice) -> Result<(), Refused> {
    let b = buffer(v)?;
    let looping = rc2k_core::audio::buffers::plays_looping(v);
    sound::play(b, looping).log_failure("playing a voice's buffer");
    Ok(())
}

/// The voice's buffer stopped.
pub(super) fn stop_buffer(v: &Voice) -> Result<(), Refused> {
    let b = buffer(v)?;
    sound::stop(b).log_failure("stopping a voice's buffer");
    Ok(())
}
