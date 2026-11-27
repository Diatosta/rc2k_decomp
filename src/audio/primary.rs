//! The primary buffer made: `audio::make_primary` and its parts `volume_index`,
//! `set_primary_format`.

use crate::audio::own::AudioOwn;
use crate::errors::Refused;

/// The first index of the volume table whose volume is at least `volume` (signed), or 0x40.
pub fn volume_index(state: &AudioOwn, volume: i32) -> u32 {
    let table: [i32; 0x40] = std::array::from_fn(|n| state.vars().volume_table[n] as i32);
    rc2k_core::audio::samples::volume_index(volume, &table)
}

/// `describe_wave_format` for the mode and `rate`, then `SetFormat`. False when there is no
/// primary buffer or it failed.
pub(super) fn set_primary_format(state: &AudioOwn, mode: u32, rate: u32) -> Result<bool, Refused> {
    {
        let p = state.vars().primary_buffer;
        if p == 0 {
            return Ok(false);
        }
        crate::audio::describe_wave_format::describe_wave_format(state, mode, rate)?;
        let format = crate::audio::describe_wave_format::platform_format(state);
        Ok(crate::platform::sound::set_format(p, format) == 0)
    }
}

/// No DirectSound or a failed create: false. The buffer description is zeroed, size 0x14, flags
/// 0x81; the primary buffer is created, its volume kept; the format set; a master volume past
/// 0x40 becomes `volume_index` of the kept one; it is shown and set.
pub fn make_primary(audio: &crate::audio::own::AudioThread) -> Result<bool, Refused> {
    use crate::audio::make_buffer::BufferDescription;
    let state = &audio.state;
    let ds = state.vars().direct_sound;
    if ds == 0 {
        return Ok(false);
    }
    use rc2k_core::audio::device::{PRIMARY_FLAGS, master_volume};
    state.buffer_description.set(BufferDescription {
        size: 0x14,
        flags: PRIMARY_FLAGS,
        ..BufferDescription::default()
    });
    let description = state.buffer_description.get();
    // (Its format is 0: the device's own.)
    state.vars_mut().primary_buffer =
        crate::platform::sound::create_sound_buffer(description.flags, description.bytes, None);
    let primary = state.vars().primary_buffer;
    if let Ok(volume) = crate::platform::sound::volume(primary) {
        state.vars_mut().primary_volume_kept = volume as u32;
    }
    crate::audio::sound_device::set_primary_format(state, state.sound_mode.get())?;
    let (volume, stored) = master_volume(state.master_volume.get(), || {
        volume_index(state, state.vars().primary_volume_kept as i32)
    });
    if stored {
        state.master_volume.set(volume);
    }
    audio.levels.general_volume.set(volume);
    crate::audio::set_master_volume::set_master_volume(state, volume);
    Ok(true)
}
