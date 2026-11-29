//! What `audio::set_buffer_volume`, `set_buffer_pan` and `set_buffer_frequency` share: a voice's
//! settings to its sound buffer.

use crate::audio::buffer_play::{LogFailure, buffer};
use crate::audio::own::AudioOwn;
use crate::audio::voices::*;
use crate::errors::Refused;
use crate::platform::sound;

/// The volume table's entry `n`, in hundredths of a decibel, for the core.
pub fn volumes(state: &AudioOwn, n: u32) -> i32 {
    state.vars().volume_table[n as usize]
}

/// The buffer's volume the volume table has at `volume * volume_factor >> 6` (signed).
pub(super) fn set_buffer_volume(state: &AudioOwn, v: &Voice) -> Result<(), Refused> {
    let level =
        rc2k_core::audio::levels::buffer_volume(v.volume, v.volume_factor, |n| volumes(state, n))?;
    sound::set_volume(buffer(v)?, level).log_failure("setting a voice's volume");
    Ok(())
}

/// The buffer's pan: a pan below 0 is the volume table's `pan + 0x40`, else minus its `0x40 - pan`.
pub(super) fn set_buffer_pan(state: &AudioOwn, v: &Voice) -> Result<(), Refused> {
    let value = rc2k_core::audio::levels::pan(v.pan, |n| volumes(state, n))?;
    sound::set_pan(buffer(v)?, value).log_failure("setting a voice's pan");
    Ok(())
}

/// The buffer's frequency, the voice's shifted right by the format's halvings.
pub(super) fn set_buffer_frequency(v: &Voice) -> Result<(), Refused> {
    let b = buffer(v)?;
    let frequency = rc2k_core::audio::levels::buffer_frequency(v.frequency, v.format);
    sound::set_frequency(b, frequency).log_failure("setting a voice's frequency");
    Ok(())
}
