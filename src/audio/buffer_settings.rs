//! What `audio::set_buffer_volume`, `set_buffer_pan` and `set_buffer_frequency` share: a voice's
//! settings to its DirectSound buffer (one COM call each).

use crate::audio::own::AudioOwn;
use crate::audio::voices::*;
use crate::errors::{BadInput, Refused};

/// The volume table's entry `n`, for the core.
pub fn volumes(state: &AudioOwn, n: u32) -> u32 {
    state.vars().volume_table[n as usize]
}

fn buffer(v: &Voice) -> Result<u32, Refused> {
    if v.buffer == 0 {
        return Err(BadInput("a voice without its buffer").into());
    }
    Ok(v.buffer)
}

/// `SetVolume` with the volume table at `volume * volume_factor >> 6` (signed). Returns the result
/// code.
pub(super) fn set_buffer_volume(state: &AudioOwn, v: &Voice) -> Result<i32, Refused> {
    let level =
        rc2k_core::audio::levels::buffer_volume(v.volume, v.volume_factor, |n| volumes(state, n))?;
    let b = buffer(v)?;
    Ok(crate::platform::sound::set_volume(b, level as i32))
}

/// `SetPan`: a pan below 0 is the volume table's `pan + 0x40`, else minus its `0x40 - pan`.
/// Returns the result code.
pub(super) fn set_buffer_pan(state: &AudioOwn, v: &Voice) -> Result<i32, Refused> {
    let value = rc2k_core::audio::levels::pan(v.pan, |n| volumes(state, n))?;
    let b = buffer(v)?;
    Ok(crate::platform::sound::set_pan(b, value as i32))
}

/// `SetFrequency` with the frequency shifted right by the format's halvings.
pub(super) fn set_buffer_frequency(v: &Voice) -> Result<i32, Refused> {
    let b = buffer(v)?;
    let frequency = rc2k_core::audio::levels::buffer_frequency(v.frequency, v.format);
    Ok(crate::platform::sound::set_frequency(b, frequency))
}
